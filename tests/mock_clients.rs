//! Servidores simulados de Transmission, Deluge y rTorrent para probar los
//! backends sin depender de instancias reales.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use torrentio::config::{ClientKind, InstanceCfg};
use torrentio::model::{Snapshot, TState};
use torrentio::worker::Cmd;

type Handler = dyn Fn(&str, &str) -> (u16, Vec<(String, String)>, String) + Send + Sync;

/// Servidor HTTP mínimo: pasa (método+ruta, cuerpo) al manejador y devuelve la
/// respuesta. Registra las peticiones recibidas para poder inspeccionarlas.
fn serve(handler: Arc<Handler>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen2 = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { break };
            let mut buf = Vec::new();
            let mut tmp = [0u8; 4096];
            let mut head_end = None;
            let mut content_length = 0usize;
            loop {
                let n = match s.read(&mut tmp) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                buf.extend_from_slice(&tmp[..n]);
                if head_end.is_none() {
                    if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        head_end = Some(p + 4);
                        let head = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                        for line in head.lines() {
                            if let Some(v) = line.strip_prefix("content-length:") {
                                content_length = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                }
                if let Some(he) = head_end {
                    if buf.len() >= he + content_length {
                        break;
                    }
                }
            }
            let text = String::from_utf8_lossy(&buf).to_string();
            let (head, body) = match text.find("\r\n\r\n") {
                Some(p) => (text[..p].to_string(), text[p + 4..].to_string()),
                None => (text.clone(), String::new()),
            };
            let first = head.lines().next().unwrap_or("").to_string();
            seen2.lock().unwrap().push(format!("{first}\n{body}"));
            let path = first.split_whitespace().nth(1).unwrap_or("/").to_string();
            let (code, headers, out) = handler(&path, &body);
            let mut resp = format!("HTTP/1.1 {code} X\r\n");
            for (k, v) in headers {
                resp.push_str(&format!("{k}: {v}\r\n"));
            }
            resp.push_str(&format!(
                "Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                out.len(),
                out
            ));
            let _ = s.write_all(resp.as_bytes());
        }
    });
    (format!("http://{addr}"), seen)
}

fn cfg(kind: ClientKind, url: &str, user: &str) -> InstanceCfg {
    InstanceCfg {
        kind,
        base_url: url.to_string(),
        username: user.to_string(),
        ..Default::default()
    }
}

#[test]
fn transmission_login_sync_y_pausa() {
    let handler: Arc<Handler> = Arc::new(|_path, body| {
        if body.contains("session-get") {
            return (
                200,
                vec![("Content-Type".into(), "application/json".into())],
                r#"{"result":"success","arguments":{"version":"4.0.5","alt-speed-enabled":false}}"#.into(),
            );
        }
        if body.contains("torrent-get") {
            return (
                200,
                vec![("Content-Type".into(), "application/json".into())],
                r#"{"result":"success","arguments":{"torrents":[
                    {"id":7,"hashString":"ABCDEF0123","name":"Debian.iso","totalSize":1000,
                     "percentDone":0.5,"rateDownload":100,"rateUpload":20,"eta":60,
                     "uploadRatio":0.3,"status":4,"error":0,"peersSendingToUs":3,
                     "peersGettingFromUs":1,"peersConnected":5,"addedDate":1700000000,
                     "downloadDir":"/data","leftUntilDone":500,"uploadedEver":300,
                     "downloadedEver":500,"labels":["iso"],"trackers":[{"announce":"udp://t.example:1337"}]}
                ]}}"#.into(),
            );
        }
        if body.contains("torrent-stop") {
            return (
                200,
                vec![("Content-Type".into(), "application/json".into())],
                r#"{"result":"success","arguments":{}}"#.into(),
            );
        }
        (
            200,
            vec![("Content-Type".into(), "application/json".into())],
            r#"{"result":"success","arguments":{}}"#.into(),
        )
    });
    let (url, seen) = serve(handler);
    let mut b = torrentio::backends::build(&cfg(ClientKind::Transmission, &url, "u"), "p").unwrap();
    b.login().unwrap();
    assert_eq!(b.client_version().0, "4.0.5");

    let mut snap = Snapshot::default();
    b.poll(&mut snap).unwrap();
    let t = snap.torrents.get("abcdef0123").expect("torrent con hash en minúsculas");
    assert_eq!(t.name, "Debian.iso");
    assert_eq!(t.state, TState::Downloading);
    assert!((t.progress - 0.5).abs() < 1e-6);
    assert_eq!(t.tags, vec!["iso".to_string()]);
    assert_eq!(t.tracker, "udp://t.example:1337");

    b.act(&Cmd::Pause(vec!["abcdef0123".into()])).unwrap();
    let log = seen.lock().unwrap().join("\n");
    assert!(log.contains("torrent-stop"), "no se envió la pausa: {log}");
    assert!(log.contains("7"), "la pausa debe usar el id numérico de Transmission");
}

#[test]
fn transmission_pide_la_sesion_y_reintenta() {
    // Primer intento sin cabecera → 409 con el identificador; el cliente debe reintentar.
    let handler: Arc<Handler> = Arc::new(|_p, _b| {
        (
            409,
            vec![("X-Transmission-Session-Id".into(), "sesion-123".into())],
            String::new(),
        )
    });
    let (url, _) = serve(handler);
    let mut b = torrentio::backends::build(&cfg(ClientKind::Transmission, &url, "u"), "p").unwrap();
    let err = b.login().unwrap_err();
    assert!(
        err.contains("sesión") || err.contains("409"),
        "error inesperado: {err}"
    );
}

#[test]
fn deluge_login_sync_y_estados() {
    let handler: Arc<Handler> = Arc::new(|_path, body| {
        if body.contains("auth.login") {
            return (
                200,
                vec![
                    ("Content-Type".into(), "application/json".into()),
                    ("Set-Cookie".into(), "_session_id=abc; Path=/".into()),
                ],
                r#"{"id":1,"result":true,"error":null}"#.into(),
            );
        }
        if body.contains("daemon.info") {
            return (
                200,
                vec![("Content-Type".into(), "application/json".into())],
                r#"{"id":2,"result":"2.1.1","error":null}"#.into(),
            );
        }
        if body.contains("web.connected") {
            return (
                200,
                vec![("Content-Type".into(), "application/json".into())],
                r#"{"id":3,"result":true,"error":null}"#.into(),
            );
        }
        if body.contains("web.update_ui") {
            return (
                200,
                vec![("Content-Type".into(), "application/json".into())],
                r#"{"id":4,"result":{"torrents":{
                    "111122223333": {"name":"Ubuntu.iso","state":"Downloading","progress":42.0,
                     "total_wanted":2000,"download_payload_rate":50,"upload_payload_rate":5,
                     "eta":120,"ratio":0.1,"num_seeds":2,"total_seeds":4,"num_peers":3,
                     "total_peers":6,"tracker_host":"t.example","save_path":"/dl",
                     "time_added":1700000000,"seeding_time":0,"total_done":840,
                     "total_uploaded":84,"message":"","label":""}
                }},"error":null}"#.into(),
            );
        }
        (
            200,
            vec![("Content-Type".into(), "application/json".into())],
            r#"{"id":9,"result":null,"error":null}"#.into(),
        )
    });
    let (url, _) = serve(handler);
    let mut b = torrentio::backends::build(&cfg(ClientKind::Deluge, &url, ""), "secreta").unwrap();
    b.login().unwrap();
    assert_eq!(b.client_version().0, "2.1.1");

    let mut snap = Snapshot::default();
    b.poll(&mut snap).unwrap();
    let t = snap.torrents.get("111122223333").unwrap();
    assert_eq!(t.name, "Ubuntu.iso");
    assert_eq!(t.state, TState::Downloading);
    assert!((t.progress - 0.42).abs() < 1e-6);
    assert_eq!(t.tracker, "t.example");
    assert_eq!(snap.server.dl_info_speed, 50);
}

#[test]
fn deluge_password_incorrecta() {
    let handler: Arc<Handler> = Arc::new(|_p, _b| {
        (
            200,
            vec![("Content-Type".into(), "application/json".into())],
            r#"{"id":1,"result":false,"error":null}"#.into(),
        )
    });
    let (url, _) = serve(handler);
    let mut b = torrentio::backends::build(&cfg(ClientKind::Deluge, &url, ""), "mala").unwrap();
    let e = b.login().unwrap_err();
    assert!(e.contains("contraseña"), "error inesperado: {e}");
}

#[test]
fn rutorrent_login_y_multicall() {
    let handler: Arc<Handler> = Arc::new(|_path, body| {
        if body.contains("system.client_version") {
            return (
                200,
                vec![("Content-Type".into(), "text/xml".into())],
                r#"<?xml version="1.0"?><methodResponse><params><param><value><string>0.9.8</string></value></param></params></methodResponse>"#.into(),
            );
        }
        if body.contains("d.multicall2") {
            return (
                200,
                vec![("Content-Type".into(), "text/xml".into())],
                r#"<?xml version="1.0"?><methodResponse><params><param><value><array><data>
                <value><array><data>
                  <value><string>AABBCCDD</string></value>
                  <value><string>Arch Linux</string></value>
                  <value><i8>4000</i8></value>
                  <value><i8>1000</i8></value>
                  <value><i8>120</i8></value>
                  <value><i8>30</i8></value>
                  <value><i8>1</i8></value>
                  <value><i8>0</i8></value>
                  <value><i8>250</i8></value>
                  <value><i8>300</i8></value>
                  <value><i8>5</i8></value>
                  <value><i8>2</i8></value>
                  <value><string>/data</string></value>
                  <value><i8>1700000000</i8></value>
                  <value><string>udp://tracker.example:80</string></value>
                  <value><i8>10</i8></value>
                  <value><i8>20</i8></value>
                  <value><string>linux</string></value>
                  <value><i8>3000</i8></value>
                </data></array></value>
                </data></array></value></param></params></methodResponse>"#.into(),
            );
        }
        (
            200,
            vec![("Content-Type".into(), "text/xml".into())],
            r#"<?xml version="1.0"?><methodResponse><params><param><value><i8>0</i8></value></param></params></methodResponse>"#.into(),
        )
    });
    let (url, seen) = serve(handler);
    let mut b = torrentio::backends::build(&cfg(ClientKind::Rutorrent, &url, ""), "").unwrap();
    b.login().unwrap();
    assert_eq!(b.client_version().0, "0.9.8");

    let mut snap = Snapshot::default();
    b.poll(&mut snap).unwrap();
    let t = snap.torrents.get("aabbccdd").unwrap();
    assert_eq!(t.name, "Arch Linux");
    assert!((t.progress - 0.25).abs() < 1e-6);
    assert_eq!(t.state, TState::Downloading);
    assert_eq!(t.tags, vec!["linux".to_string()]);
    assert_eq!(t.tracker, "udp://tracker.example:80");
    assert!((t.ratio - 0.25).abs() < 1e-6);

    b.act(&Cmd::Resume(vec!["aabbccdd".into()])).unwrap();
    let log = seen.lock().unwrap().join("\n");
    assert!(log.contains("d.start"), "no se envió d.start: {log}");
}

#[test]
fn utorrent_token_listado_y_pausa() {
    let handler: Arc<Handler> = Arc::new(|path, _body| {
        if path.starts_with("/gui/token.html") {
            return (
                200,
                vec![("Content-Type".into(), "text/html".into())],
                "<div id='token' style='display:none;'>TOK123</div>".into(),
            );
        }
        if path.contains("list=1") {
            return (
                200,
                vec![("Content-Type".into(), "application/json".into())],
                r#"{"build":58000,"torrents":[[
                    "AABBCC",1,"Ubuntu 24.04",5000,400,2000,1000,500,50,300,120,"linux",
                    4,3,9,7,800,1,3000]]}"#
                    .into(),
            );
        }
        (
            200,
            vec![("Content-Type".into(), "application/json".into())],
            r#"{"build":58000}"#.into(),
        )
    });
    let (url, seen) = serve(handler);
    let mut b = torrentio::backends::build(&cfg(ClientKind::Utorrent, &url, "u"), "p").unwrap();
    b.login().unwrap();
    assert_eq!(b.client_version().0, "build 58000");

    let mut snap = Snapshot::default();
    b.poll(&mut snap).unwrap();
    let t = snap.torrents.get("aabbcc").unwrap();
    assert_eq!(t.name, "Ubuntu 24.04");
    assert!((t.progress - 0.4).abs() < 1e-6);
    assert_eq!(t.state, TState::Downloading);
    assert!((t.ratio - 0.5).abs() < 1e-6);
    assert_eq!(t.tags, vec!["linux".to_string()]);
    assert_eq!(t.num_seeds, 7);

    b.act(&Cmd::Pause(vec!["aabbcc".into()])).unwrap();
    let log = seen.lock().unwrap().join("\n");
    assert!(log.contains("token=TOK123"), "el token debe viajar en la petición");
    assert!(log.contains("action=stop"), "no se envió la pausa: {log}");
}

#[test]
fn synology_login_listado_y_pausa() {
    let handler: Arc<Handler> = Arc::new(|path, _body| {
        // La petición llega con la query ya incluida en el path.
        if path.starts_with("/webapi/auth.cgi") {
            if path.contains("passwd=mal") {
                return (
                    200,
                    vec![("Content-Type".into(), "application/json".into())],
                    r#"{"success":false,"error":{"code":400}}"#.into(),
                );
            }
            return (
                200,
                vec![("Content-Type".into(), "application/json".into())],
                r#"{"success":true,"data":{"sid":"SID1"}}"#.into(),
            );
        }
        if path.starts_with("/webapi/entry.cgi") && path.contains("method=list") {
            return (
                200,
                vec![("Content-Type".into(), "application/json".into())],
                r#"{"success":true,"data":{"tasks":[{
                    "id":"dbid_1","title":"Debian 13","size":1000,"status":"downloading",
                    "additional":{"transfer":{"size_downloaded":250,"size_uploaded":50,
                        "speed_download":77,"speed_upload":11},
                        "detail":{"destination":"/volume1/downloads",
                                  "uri":"magnet:?xt=urn:btih:ABCDEF1234"}}}]}}"#
                    .into(),
            );
        }
        (
            200,
            vec![("Content-Type".into(), "application/json".into())],
            r#"{"success":true,"data":{}}"#.into(),
        )
    });
    let (url, seen) = serve(handler);
    let mut b = torrentio::backends::build(&cfg(ClientKind::Synology, &url, "carlos"), "secreta").unwrap();
    b.login().unwrap();

    let mut snap = Snapshot::default();
    b.poll(&mut snap).unwrap();
    let t = snap
        .torrents
        .values()
        .next()
        .expect("debería haber un torrent");
    assert_eq!(t.name, "Debian 13");
    assert_eq!(t.state, TState::Downloading);
    assert!((t.progress - 0.25).abs() < 1e-6);
    assert_eq!(t.dlspeed, 77);
    assert_eq!(t.save_path, "/volume1/downloads");
    assert!(t.hash.starts_with("ABCDEF") || t.hash.starts_with("abcdef"));

    b.act(&Cmd::Pause(vec![t.hash.clone()])).unwrap();
    let log = seen.lock().unwrap().join("\n");
    assert!(log.contains("method=pause"), "no se envió la pausa: {log}");
    assert!(log.contains("_sid=SID1"), "la sesión debe viajar en la petición");
}

#[test]
fn synology_password_incorrecta() {
    let handler: Arc<Handler> = Arc::new(|_p, _b| {
        (
            200,
            vec![("Content-Type".into(), "application/json".into())],
            r#"{"success":false,"error":{"code":400}}"#.into(),
        )
    });
    let (url, _) = serve(handler);
    let mut b = torrentio::backends::build(&cfg(ClientKind::Synology, &url, "c"), "mal").unwrap();
    let e = b.login().unwrap_err();
    assert!(e.contains("incorrect"), "error inesperado: {e}");
}
