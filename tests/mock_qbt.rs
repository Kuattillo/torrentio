//! Pruebas de integración contra un servidor qBittorrent simulado.
//!
//! El mock implementa el subconjunto de la API v2 que usa el cliente y permite
//! verificar de punta a punta: login con SID, sync incremental, reautenticación
//! tras un 403 y envío de comandos.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone)]
struct Seen {
    requests: Vec<String>,
    poison_403: usize, // nº de peticiones que responden 403 antes de autorizar
    allow_anon: bool,   // WebUI con bypass de autenticación por subred
    cookie_name: String, // SID (4.x) o QBT_SID_<puerto> (5.x)
    login_204: bool,     // qBittorrent 5.x responde 204 sin cuerpo
}

struct Mock {
    base: String,
    seen: Arc<Mutex<Seen>>,
}

fn json_str(s: &str) -> &'static str {
    // El mock solo sirve JSON fijo, no necesita escape.
    let _ = s;
    ""
}

fn handle(mut stream: TcpStream, seen: Arc<Mutex<Seen>>, counter: Arc<Mutex<usize>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let mut parts = line.trim().split(' ');
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();

    let mut content_len = 0usize;
    let mut has_cookie = false;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).is_err() {
            return;
        }
        let t = h.trim();
        if t.is_empty() {
            break;
        }
        let lower = t.to_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            content_len = v.trim().parse().unwrap_or(0);
        }
        if lower.starts_with("cookie:") && lower.contains("sid") && lower.contains('=') {
            has_cookie = true;
        }
    }
    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        let _ = reader.read_exact(&mut body);
    }
    let body = String::from_utf8_lossy(&body).to_string();

    let mut seen = seen.lock().unwrap();
    seen.requests.push(format!("{method} {target} {body}"));

    let path = target.split('?').next().unwrap_or("").to_string();
    let query = target.split_once('?').map(|(_, q)| q.to_string()).unwrap_or_default();

    // Autenticación
    if path == "/api/v2/auth/login" {
        let ok = body.contains("username=admin") && body.contains("password=secret");
        if ok {
            let resp = if seen.login_204 {
                format!(
                    "HTTP/1.1 204 No Content\r\nSet-Cookie: {}=mocksid; path=/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    seen.cookie_name
                )
            } else {
                format!(
                    "HTTP/1.1 200 OK\r\nSet-Cookie: {}=mocksid; path=/\r\nContent-Length: 4\r\nConnection: close\r\nContent-Type: text/plain\r\n\r\nOk.",
                    seen.cookie_name
                )
            };
            let _ = stream.write_all(resp.as_bytes());
        } else {
            let resp = "HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nFails.\r\n";
            let _ = stream.write_all(resp.as_bytes());
        }
        return;
    }

    // Reautenticación: las primeras peticiones autenticadas devuelven 403.
    if (!has_cookie && !seen.allow_anon) || seen.poison_403 > 0 {
        if seen.poison_403 > 0 {
            seen.poison_403 -= 1;
        }
        let resp = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    let (status, content_type, payload) = match path.as_str() {
        "/api/v2/app/version" => ("200 OK", "text/plain", "v5.1.2".to_string()),
        "/api/v2/app/webapiVersion" => ("200 OK", "text/plain", "2.9.3".to_string()),
        "/api/v2/sync/maindata" => {
            let mut n = counter.lock().unwrap();
            *n += 1;
            if query.contains("rid=0") {
                (
                    "200 OK",
                    "application/json",
                    r#"{
                        "rid": 1,
                        "full_update": true,
                        "torrents": {
                            "aaaa": {"name":"Debian 13.iso","size":1000,"progress":1.0,"state":"stalledUP",
                                     "dlspeed":0,"upspeed":1200,"eta":8640000,"ratio":2.5,"num_seeds":5,
                                     "num_leechs":1,"category":"SO","tags":"linux, iso","tracker":"udp://t.org:1337"},
                            "bbbb": {"name":"Fedora.iso","size":2000,"progress":0.5,"state":"downloading",
                                     "dlspeed":7000,"upspeed":100,"eta":60,"ratio":0.1,"num_seeds":9,
                                     "num_leechs":4,"category":"","tags":"","tracker":"udp://t.org:1337"}
                        },
                        "categories": {"SO": {"name":"SO","savePath":"/data/so"}},
                        "tags": ["iso","linux"],
                        "server_state": {"dl_info_speed":7000,"up_info_speed":1300,"free_space_on_disk":1099511627776,
                                         "dht_nodes":120,"connection_status":"connected","global_ratio":"1.20",
                                         "use_alt_speed_limits":false,"dl_rate_limit":0,"up_rate_limit":0}
                    }"#
                    .to_string(),
                )
            } else {
                // Actualización incremental: solo cambia el progreso de bbbb.
                (
                    "200 OK",
                    "application/json",
                    r#"{"rid": 2, "torrents": {"bbbb": {"progress": 0.75}}}"#.to_string(),
                )
            }
        }
        "/api/v2/torrents/pause" | "/api/v2/torrents/resume" | "/api/v2/torrents/delete" => {
            ("200 OK", "text/plain", String::new())
        }
        "/api/v2/torrents/properties" => (
            "200 OK",
            "application/json",
            r#"{"save_path":"/data/so","total_size":1000,"total_downloaded":900,
                "total_uploaded":2300,"share_ratio":2.5,"pieces_num":10,"pieces_have":10,
                "nb_connections":6,"addition_date":1700000000,"seeding_time":3600,
                "infohash_v1":"aaaa","dl_limit":0,"up_limit":0}"#
                .to_string(),
        ),
        "/api/v2/torrents/trackers" => (
            "200 OK",
            "application/json",
            r#"[{"url":"** [DHT] **","status":2,"tier":0},
                {"url":"udp://t.org:1337","status":2,"msg":"","num_peers":5,"num_seeds":3,
                 "num_leeches":2,"num_downloaded":10,"tier":1}]"#
                .to_string(),
        ),
        "/api/v2/torrents/files" => (
            "200 OK",
            "application/json",
            r#"[{"index":0,"name":"debian.iso","size":1000,"progress":1.0,"priority":1}]"#.to_string(),
        ),
        "/api/v2/sync/torrentPeers" => (
            "200 OK",
            "application/json",
            r#"{"peers":{"1.2.3.4:6881":{"client":"qBittorrent 5.1","progress":0.9,"dl_speed":100,
                 "up_speed":50,"flags":"D","connection":"µTP","country":"ES"}}}"#
                .to_string(),
        ),
        _ => ("404 Not Found", "text/plain", String::new()),
    };

    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = json_str("");
}

fn start_mock() -> Mock {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Seen {
        cookie_name: "QBT_SID_9865".into(),
        ..Default::default()
    }));
    let counter = Arc::new(Mutex::new(0usize));
    let seen2 = seen.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            if let Ok(s) = conn {
                let seen = seen2.clone();
                let counter = counter.clone();
                std::thread::spawn(move || handle(s, seen, counter));
            }
        }
    });
    Mock {
        base: format!("http://127.0.0.1:{port}"),
        seen,
    }
}

#[test]
fn login_sync_y_comandos() {
    let mock = start_mock();
    let mut c = torrentio::api::QbtClient::new(&mock.base, "admin", "secret", false, "", "", "").unwrap();
    c.login().expect("login");
    assert_eq!(c.app_version().unwrap(), "v5.1.2");

    // Sync completo
    let v = c.sync(0).expect("sync");
    let mut snap = torrentio::model::Snapshot::default();
    snap.apply_sync(&v);
    assert_eq!(snap.torrents.len(), 2);
    let deb = &snap.torrents["aaaa"];
    assert_eq!(deb.name, "Debian 13.iso");
    assert_eq!(deb.progress, 1.0);
    assert_eq!(deb.category, "SO");
    assert_eq!(deb.tags, vec!["linux".to_string(), "iso".to_string()]);
    assert_eq!(deb.num_seeds, 5);
    assert!(snap.categories.contains_key("SO"));
    assert_eq!(snap.server.free_space_on_disk, 1099511627776);

    // Sync incremental: solo llega el campo cambiado y se fusiona
    let v2 = c.sync(snap.rid).unwrap();
    snap.apply_sync(&v2);
    assert_eq!(snap.torrents["bbbb"].progress, 0.75);
    assert_eq!(snap.torrents["bbbb"].name, "Fedora.iso"); // campo no enviado, conservado
    assert_eq!(snap.rid, 2);

    // Comando
    c.post_form(
        "torrents/pause",
        &[("hashes", "aaaa|bbbb".to_string())],
    )
    .expect("pause");
    let seen = mock.seen.lock().unwrap();
    assert!(seen
        .requests
        .iter()
        .any(|r| r.starts_with("POST /api/v2/torrents/pause")
            && (r.contains("aaaa|bbbb") || r.contains("hashes=aaaa%7Cbbbb"))));
}

#[test]
fn login_204_con_qbt_sid() {
    // Comportamiento real de qBittorrent 5.x: 204 sin cuerpo + cookie QBT_SID_puerto.
    let mock = start_mock();
    {
        let mut seen = mock.seen.lock().unwrap();
        seen.login_204 = true;
    }
    let mut c = torrentio::api::QbtClient::new(&mock.base, "admin", "secret", false, "", "", "").unwrap();
    c.login().expect("login 204");
    assert_eq!(c.sync(0).unwrap()["rid"], 1);
    assert_eq!(c.app_version().unwrap(), "v5.1.2");
}

#[test]
fn cookie_legacy_sid() {
    let mock = start_mock();
    mock.seen.lock().unwrap().cookie_name = "SID".into();
    let mut c = torrentio::api::QbtClient::new(&mock.base, "admin", "secret", false, "", "", "").unwrap();
    c.login().expect("login con cookie SID clásica");
    assert_eq!(c.sync(0).unwrap()["rid"], 1);
}

#[test]
fn acceso_sin_credenciales() {
    let mock = start_mock();
    mock.seen.lock().unwrap().allow_anon = true;
    let mut c = torrentio::api::QbtClient::new(&mock.base, "", "", false, "", "", "").unwrap();
    c.login().expect("acceso anónimo");
    let v = c.sync(0).expect("sync sin sesión");
    let mut snap = torrentio::model::Snapshot::default();
    snap.apply_sync(&v);
    assert_eq!(snap.torrents.len(), 2);
    // No debe haberse intentado un login por formulario.
    assert!(!mock
        .seen
        .lock()
        .unwrap()
        .requests
        .iter()
        .any(|r| r.contains("auth/login")));
}

#[test]
fn anonimo_sin_permiso_da_error_claro() {
    let mock = start_mock();
    let mut c = torrentio::api::QbtClient::new(&mock.base, "", "", false, "", "", "").unwrap();
    let err = c.login().unwrap_err();
    assert!(err.contains("exige autenticación"), "error inesperado: {err}");
}

#[test]
fn credenciales_malas_caen_a_acceso_anonimo() {
    let mock = start_mock();
    mock.seen.lock().unwrap().allow_anon = true;
    let mut c = torrentio::api::QbtClient::new(&mock.base, "admin", "mala", false, "", "", "").unwrap();
    // El login falla, pero la API responde sin sesión: se usa modo anónimo.
    c.login().expect("debería caer a anónimo");
    assert_eq!(c.sync(0).unwrap()["rid"], 1);
}

#[test]
fn reautentica_tras_403() {
    let mock = start_mock();
    mock.seen.lock().unwrap().poison_403 = 1;
    let mut c = torrentio::api::QbtClient::new(&mock.base, "admin", "secret", false, "", "", "").unwrap();
    c.login().unwrap();
    // La primera petición autenticada recibirá 403 y el cliente debe reloguear.
    let v = c.sync(0).expect("sync tras 403");
    assert_eq!(v["rid"], 1);
    assert!(mock
        .seen
        .lock()
        .unwrap()
        .requests
        .iter()
        .filter(|r| r.contains("auth/login"))
        .count()
        >= 2);
}

#[test]
fn credenciales_invalidas_dan_error_claro() {
    let mock = start_mock();
    let mut c = torrentio::api::QbtClient::new(&mock.base, "admin", "mala", false, "", "", "").unwrap();
    let err = c.login().unwrap_err();
    assert!(err.contains("incorrectos"), "error inesperado: {err}");
}

#[test]
fn worker_end_to_end() {
    let mock = start_mock();
    let cfg = torrentio::config::InstanceCfg {
        id: "t".into(),
        name: "mock".into(),
        base_url: mock.base.clone(),
        username: "admin".into(),
        password: "secret".into(),
        poll_ms: 300,
        ..Default::default()
    };
    // El worker recibe la contraseña ya descifrada.
    let worker = torrentio::worker::Worker::spawn(cfg, "secret".into());

    let mut ok = false;
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let v = worker.view();
        if v.conn == torrentio::worker::Conn::Online && v.snap.torrents.len() == 2 {
            ok = true;
            break;
        }
    }
    assert!(ok, "el worker no llegó a estar en línea con 2 torrents");

    worker.send(torrentio::worker::Cmd::Pause(vec!["aaaa".into()]));
    let mut paused = false;
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if mock
            .seen
            .lock()
            .unwrap()
            .requests
            .iter()
            .any(|r| r.contains("torrents/pause") && r.contains("aaaa"))
        {
            paused = true;
            break;
        }
    }
    assert!(paused, "el comando de pausa no llegó al servidor");

    // Detalles
    worker.send(torrentio::worker::Cmd::LoadDetails("aaaa".into()));
    let mut with_details = false;
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let v = worker.view();
        if v.details.is_some() {
            let d = v.details.unwrap();
            assert_eq!(d.trackers.len(), 1); // se filtra la entrada DHT (tier 0)
            assert_eq!(d.files.len(), 1);
            assert_eq!(d.peers.len(), 1);
            assert!(!d.properties.is_empty());
            with_details = true;
            break;
        }
    }
    assert!(with_details, "no se cargaron los detalles");
}
