//! Cliente de la WebUI de qBittorrent (API v2), síncrono.
//!
//! Diseñado para ejecutarse dentro del hilo de cada instancia: mantiene la
//! cookie SID, reintenta el login cuando la sesión caduca y tolera proxies
//! inversos con subruta y autenticación básica.

use std::time::Duration;

pub struct QbtClient {
    http: reqwest::blocking::Client,
    pub base: String,
    user: String,
    pass: String,
    /// Nombre y valor de la cookie de sesión. qBittorrent 5.x usa
    /// `QBT_SID_<puerto>`; las versiones anteriores, `SID`.
    cookie: Option<(String, String)>,
    proxy_user: String,
    proxy_pass: String,
    referer: String,
    /// WebUI con «bypass authentication» para subredes de confianza: no se
    /// envía login y se llama a la API directamente.
    no_auth: bool,
}

/// Normaliza la URL base: añade esquema si falta y quita la barra final.
pub fn normalize_base(input: &str) -> String {
    let mut s = input.trim().trim_end_matches('/').to_string();
    if s.is_empty() {
        return s;
    }
    if !s.starts_with("http://") && !s.starts_with("https://") {
        s = format!("http://{}", s);
    }
    // Acepta que el usuario pegue la URL completa de la WebUI.
    if let Some(idx) = s.find("/#/") {
        s.truncate(idx);
    }
    while s.ends_with('/') {
        s.pop();
    }
    s
}

impl QbtClient {
    pub fn new(
        base_url: &str,
        user: &str,
        pass: &str,
        insecure: bool,
        proxy_user: &str,
        proxy_pass: &str,
        cert_pem: &str,
    ) -> Result<Self, String> {
        let base = normalize_base(base_url);
        if base.is_empty() {
            return Err("URL vacía".into());
        }
        let mut builder = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(8))
            .danger_accept_invalid_certs(insecure)
            .user_agent("Torrentio/0.1");
        let pem_path = cert_pem.trim();
        if !pem_path.is_empty() {
            let pem = std::fs::read(pem_path)
                .map_err(|e| format!("no se pudo leer el certificado {pem_path}: {e}"))?;
            let cert = reqwest::Certificate::from_pem(&pem)
                .map_err(|e| format!("certificado PEM no válido en {pem_path}: {e}"))?;
            builder = builder.add_root_certificate(cert);
        }
        let http = builder
            .build()
            .map_err(|e| format!("cliente HTTP: {e}"))?;
        let no_auth = user.trim().is_empty() && pass.is_empty();
        Ok(Self {
            http,
            referer: format!("{}/", base),
            base,
            user: user.trim().to_string(),
            pass: pass.trim_end_matches(['\r', '\n']).to_string(),
            cookie: None,
            proxy_user: proxy_user.to_string(),
            proxy_pass: proxy_pass.to_string(),
            no_auth,
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v2/{}", self.base, path.trim_start_matches('/'))
    }

    fn req(&self, method: reqwest::Method, path: &str) -> reqwest::blocking::RequestBuilder {
        let mut rb = self
            .http
            .request(method, self.url(path))
            .header(reqwest::header::REFERER, &self.referer)
            .header(reqwest::header::ORIGIN, &self.base);
        if let Some((name, value)) = &self.cookie {
            rb = rb.header(reqwest::header::COOKIE, format!("{name}={value}"));
        }
        if !self.proxy_user.is_empty() {
            rb = rb.basic_auth(&self.proxy_user, Some(&self.proxy_pass));
        }
        rb
    }

    /// Login con usuario/contraseña. Deja la cookie SID lista.
    ///
    /// Sin credenciales se asume acceso anónimo (subred de confianza) y solo se
    /// comprueba que la WebUI responda a la API sin sesión.
    pub fn login(&mut self) -> Result<(), String> {
        if self.no_auth {
            let resp = self
                .req(reqwest::Method::GET, "app/version")
                .send()
                .map_err(map_err)?;
            let status = resp.status();
            if status.is_success() {
                return Ok(());
            }
            if status == reqwest::StatusCode::FORBIDDEN || status == reqwest::StatusCode::UNAUTHORIZED {
                return Err(
                    "La WebUI exige autenticación para esta IP: indica usuario y contraseña                      o añade el equipo a la lista de subredes de confianza en qBittorrent"
                        .into(),
                );
            }
            return Err(format!("La WebUI respondió HTTP {}", status.as_u16()));
        }

        let resp = self
            .req(reqwest::Method::POST, "auth/login")
            .form(&[
                ("username", self.user.as_str()),
                ("password", self.pass.as_str()),
            ])
            .send()
            .map_err(map_err)?;

        let status = resp.status();
        if status == reqwest::StatusCode::FORBIDDEN {
            return Err("Demasiados intentos fallidos: la WebUI ha bloqueado la IP temporalmente".into());
        }
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err("La URL no parece ser una WebUI de qBittorrent (404)".into());
        }

        // La cookie de sesión puede llamarse SID (4.x) o QBT_SID_<puerto> (5.x).
        let mut cookie: Option<(String, String)> = None;
        for value in resp.headers().get_all(reqwest::header::SET_COOKIE) {
            if let Ok(s) = value.to_str() {
                if let Some((name, val)) = s.split(';').next().and_then(|kv| kv.split_once('=')) {
                    let name = name.trim();
                    let val = val.trim();
                    let is_session = name == "SID" || name.starts_with("QBT_SID");
                    if is_session && !val.is_empty() && val != "deleted" && name.len() < 40 {
                        cookie = Some((name.to_string(), val.to_string()));
                    }
                }
            }
        }

        let body = resp.text().unwrap_or_default();
        if body.trim().eq_ignore_ascii_case("ok.") || status == reqwest::StatusCode::NO_CONTENT {
            if cookie.is_some() {
                self.cookie = cookie;
                return Ok(());
            }
            return Err(format!(
                "login aceptado pero sin cookie de sesión (HTTP {})",
                status.as_u16()
            ));
        }
        if body.trim().eq_ignore_ascii_case("fails.") {
            // Puede que la WebUI tenga «bypass» para esta subred y no haga falta
            // sesión: si la API responde sin cookie, seguimos en modo anónimo.
            if self.can_access_anonymously() {
                self.no_auth = true;
                self.cookie = None;
                return Ok(());
            }
            return Err("Usuario o contraseña incorrectos".into());
        }
        if cookie.is_some() {
            self.cookie = cookie;
            return Ok(());
        }
        Err(format!(
            "login rechazado ({}) {}",
            status.as_u16(),
            body.chars().take(120).collect::<String>()
        ))
    }

    /// ¿Responde la API sin sesión? (WebUI con bypass de autenticación).
    fn can_access_anonymously(&self) -> bool {
        let mut req = self
            .http
            .get(self.url("app/version"))
            .header(reqwest::header::REFERER, &self.referer)
            .header(reqwest::header::ORIGIN, &self.base);
        if !self.proxy_user.is_empty() {
            req = req.basic_auth(&self.proxy_user, Some(&self.proxy_pass));
        }
        req.send()
            .map(|r| r.status().is_success())
            .unwrap_or(false)
    }

    fn authed(&mut self) -> Result<(), String> {
        if self.no_auth {
            return Ok(());
        }
        if self.cookie.is_none() {
            self.login()?;
        }
        Ok(())
    }

    pub fn get_json(&mut self, path: &str) -> Result<serde_json::Value, String> {
        self.authed()?;
        let mut resp = self
            .req(reqwest::Method::GET, path)
            .send()
            .map_err(map_err)?;
        if resp.status() == reqwest::StatusCode::FORBIDDEN && !self.no_auth {
            self.login()?;
            resp = self.req(reqwest::Method::GET, path).send().map_err(map_err)?;
        }
        if !resp.status().is_success() {
            return Err(format!("{path}: HTTP {}", resp.status().as_u16()));
        }
        resp.json::<serde_json::Value>()
            .map_err(|e| format!("{path}: respuesta no válida ({e})"))
    }

    pub fn get_text(&mut self, path: &str) -> Result<String, String> {
        self.authed()?;
        let mut resp = self
            .req(reqwest::Method::GET, path)
            .send()
            .map_err(map_err)?;
        if resp.status() == reqwest::StatusCode::FORBIDDEN && !self.no_auth {
            self.login()?;
            resp = self.req(reqwest::Method::GET, path).send().map_err(map_err)?;
        }
        if !resp.status().is_success() {
            return Err(format!("{path}: HTTP {}", resp.status().as_u16()));
        }
        resp.text().map_err(|e| e.to_string())
    }

    pub fn post_form(
        &mut self,
        path: &str,
        form: &[(&str, String)],
    ) -> Result<(), String> {
        self.authed()?;
        let pairs: Vec<(&str, &str)> = form
            .iter()
            .map(|(k, v)| (*k, v.as_str()))
            .collect();
        let mut resp = self
            .req(reqwest::Method::POST, path)
            .form(&pairs)
            .send()
            .map_err(map_err)?;
        if resp.status() == reqwest::StatusCode::FORBIDDEN && !self.no_auth {
            self.login()?;
            resp = self
                .req(reqwest::Method::POST, path)
                .form(&pairs)
                .send()
                .map_err(map_err)?;
        }
        if !resp.status().is_success() {
            let body = resp.text().unwrap_or_default();
            return Err(format!(
                "{}: HTTP {} {}",
                path,
                body.chars().take(200).collect::<String>(),
                ""
            ));
        }
        Ok(())
    }

    pub fn post_json(&mut self, path: &str, body: &serde_json::Value) -> Result<(), String> {
        self.authed()?;
        let mut resp = self
            .req(reqwest::Method::POST, path)
            .form(&[("json", serde_json::to_string(body).unwrap_or_default())])
            .send()
            .map_err(map_err)?;
        if resp.status() == reqwest::StatusCode::FORBIDDEN && !self.no_auth {
            self.login()?;
            resp = self
                .req(reqwest::Method::POST, path)
                .form(&[("json", serde_json::to_string(body).unwrap_or_default())])
                .send()
                .map_err(map_err)?;
        }
        if !resp.status().is_success() {
            return Err(format!("{path}: HTTP {}", resp.status().as_u16()));
        }
        Ok(())
    }

    pub fn sync(&mut self, rid: i64) -> Result<serde_json::Value, String> {
        self.get_json(&format!("sync/maindata?rid={rid}"))
    }

    pub fn app_version(&mut self) -> Result<String, String> {
        Ok(self.get_text("app/version")?.trim().to_string())
    }

    pub fn api_version(&mut self) -> Result<String, String> {
        Ok(self.get_text("app/webapiVersion")?.trim().to_string())
    }

    /// Sube un fichero .torrent (multipart) y devuelve el cuerpo de respuesta.
    pub fn add_torrent_file(
        &mut self,
        bytes: Vec<u8>,
        filename: &str,
        save_path: &str,
        category: &str,
        tags: &str,
        paused: bool,
        sequential: bool,
        skip_checking: bool,
    ) -> Result<(), String> {
        self.authed()?;
        let part = reqwest::blocking::multipart::Part::bytes(bytes)
            .file_name(filename.to_string())
            .mime_str("application/x-bittorrent")
            .map_err(|e| e.to_string())?;
        let mut form = reqwest::blocking::multipart::Form::new()
            .part("torrents", part)
            .text("savepath", save_path.to_string())
            .text("category", category.to_string())
            .text("tags", tags.to_string())
            .text("paused", if paused { "true" } else { "false" })
            .text("sequentialDownload", if sequential { "true" } else { "false" })
            .text("firstLastPiecePrio", if sequential { "true" } else { "false" })
            .text("skip_checking", if skip_checking { "true" } else { "false" });
        if save_path.is_empty() {
            form = form.text("savepath", String::new());
        }
        let resp = self
            .req(reqwest::Method::POST, "torrents/add")
            .multipart(form)
            .send()
            .map_err(map_err)?;
        let status = resp.status();
        let body = resp.text().unwrap_or_default();
        if !status.is_success() {
            return Err(format!("HTTP {}: {body}", status.as_u16()));
        }
        if body.trim().eq_ignore_ascii_case("fails.") {
            return Err("qBittorrent rechazó el .torrent".into());
        }
        Ok(())
    }
}

/// Convierte un error de reqwest en un mensaje accionable (incluye destino y causa).
fn map_err(e: reqwest::Error) -> String {
    let detail = format!("{e}");
    if e.is_timeout() {
        format!("Tiempo de espera agotado ({detail})")
    } else if e.is_connect() {
        format!("No se puede conectar: {detail}")
    } else {
        detail
    }
}

/// Un paso del diagnóstico de conexión.
#[derive(Clone, Debug)]
pub struct DiagStep {
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

/// Diagnóstico por etapas: URL → host/puerto → TCP → login → versión.
/// Sirve para distinguir un puerto cerrado de una contraseña mala o de un
/// servidor que habla HTTPS en un puerto HTTP.
/// Extrae (host, puerto) de una URL base ya normalizada.
pub fn host_port(base: &str) -> (String, u16) {
    let https = base.starts_with("https://");
    let rest = base.split("://").nth(1).unwrap_or("");
    let hostport = rest.split('/').next().unwrap_or("");
    match hostport.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().unwrap_or(80)),
        None => (hostport.to_string(), if https { 443 } else { 80 }),
    }
}

pub fn diagnose(url: &str, user: &str, pass: &str, insecure: bool) -> Vec<DiagStep> {
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Instant;

    let mut steps = Vec::new();
    let base = normalize_base(url);
    let ok_url = !base.is_empty();
    steps.push(DiagStep {
        label: "URL normalizada".into(),
        ok: ok_url,
        detail: if ok_url { base.clone() } else { "vacía o inválida".into() },
    });
    if !ok_url {
        return steps;
    }

    let https = base.starts_with("https://");
    let rest = base.split("://").nth(1).unwrap_or("");
    let hostport = rest.split('/').next().unwrap_or("");
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().unwrap_or(80)),
        None => (hostport.to_string(), if https { 443 } else { 80 }),
    };
    steps.push(DiagStep {
        label: "Destino".into(),
        ok: true,
        detail: format!("{host}:{port} ({})", if https { "https" } else { "http" }),
    });

    let addr = format!("{host}:{port}");
    let mut tcp_ok = false;
    match addr.to_socket_addrs() {
        Ok(mut addrs) => match addrs.next() {
            Some(sa) => {
                let t0 = Instant::now();
                match TcpStream::connect_timeout(&sa, std::time::Duration::from_secs(5)) {
                    Ok(_) => {
                        tcp_ok = true;
                        steps.push(DiagStep {
                            label: "Conexión TCP".into(),
                            ok: true,
                            detail: format!("{sa} en {} ms", t0.elapsed().as_millis()),
                        });
                    }
                    Err(e) => steps.push(DiagStep {
                        label: "Conexión TCP".into(),
                        ok: false,
                        detail: format!("{sa}: {e}"),
                    }),
                }
            }
            None => steps.push(DiagStep {
                label: "Resolución DNS".into(),
                ok: false,
                detail: format!("{host} no resuelve a ninguna dirección"),
            }),
        },
        Err(e) => steps.push(DiagStep {
            label: "Resolución DNS".into(),
            ok: false,
            detail: format!("{host}: {e}"),
        }),
    }

    if !tcp_ok {
        steps.push(DiagStep {
            label: "Pista".into(),
            ok: false,
            detail: "El puerto no acepta conexiones: comprueba la IP, el puerto de la WebUI,                      que esté escuchando en la red (no solo en 127.0.0.1) y el cortafuegos."
                .into(),
        });
        return steps;
    }

    let mut client = match QbtClient::new(&base, user, pass, insecure, "", "", "") {
        Ok(c) => c,
        Err(e) => {
            steps.push(DiagStep {
                label: "Cliente HTTP".into(),
                ok: false,
                detail: e,
            });
            return steps;
        }
    };

    let anon = user.trim().is_empty() && pass.is_empty();
    steps.push(DiagStep {
        label: "Autenticación".into(),
        ok: true,
        detail: if anon {
            "sin credenciales (subred de confianza)".to_string()
        } else {
            format!("usuario «{user}»")
        },
    });

    match client.login() {
        Ok(()) => {
            steps.push(DiagStep {
                label: if anon { "Acceso API".into() } else { "Login".into() },
                ok: true,
                detail: if anon {
                    "la WebUI responde sin sesión".to_string()
                } else {
                    format!("sesión iniciada como {user}")
                },
            });
            match client.app_version() {
                Ok(v) => steps.push(DiagStep {
                    label: "WebUI".into(),
                    ok: true,
                    detail: format!("qBittorrent {v} · API {}", client.api_version().unwrap_or_default()),
                }),
                Err(e) => steps.push(DiagStep {
                    label: "WebUI".into(),
                    ok: false,
                    detail: e,
                }),
            }
        }
        Err(e) => {
            steps.push(DiagStep {
                label: "Login".into(),
                ok: false,
                detail: e.clone(),
            });
            if e.contains("conectar") || e.contains("espera") {
                steps.push(DiagStep {
                    label: "Pista".into(),
                    ok: false,
                    detail: "El puerto está abierto pero no responde como WebUI: revisa si el                              servidor usa HTTPS, o si hay un proxy inverso en esa ruta."
                        .into(),
                });
            }
        }
    }
    steps
}

/// Extrae los infohashes v1 de un .torrent (formato bencode) sin dependencias
/// externas: busca la clave `info` y calcula SHA-1 de su contenido.
pub fn torrent_infohash(bytes: &[u8]) -> Option<String> {
    // Parser bencode mínimo.
    fn skip(b: &[u8], i: usize) -> Option<usize> {
        match *b.get(i)? {
            b'i' => {
                let mut j = i + 1;
                while *b.get(j)? != b'e' {
                    j += 1;
                }
                Some(j + 1)
            }
            b'l' | b'd' => {
                let mut j = i + 1;
                loop {
                    match *b.get(j)? {
                        b'e' => return Some(j + 1),
                        _ => j = skip(b, j)?,
                    }
                }
            }
            b'0'..=b'9' => {
                let mut j = i;
                while b.get(j)?.is_ascii_digit() {
                    j += 1;
                }
                if *b.get(j)? != b':' {
                    return None;
                }
                let len: usize = std::str::from_utf8(&b[i..j]).ok()?.parse().ok()?;
                Some(j + 1 + len)
            }
            _ => None,
        }
    }

    if *bytes.first()? != b'd' {
        return None;
    }
    let mut i = 1;
    while *bytes.get(i)? != b'e' {
        let key_end = skip(bytes, i)?;
        let colon = bytes[i..key_end].iter().position(|b| *b == b':')? + i;
        let key = &bytes[colon + 1..key_end];
        let val_start = key_end;
        let val_end = skip(bytes, val_start)?;
        if key == b"info" {
            let info = &bytes[val_start..val_end];
            return Some(hex(&sha1(info)));
        }
        i = val_end;
    }
    None
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-1 (solo para infohash de .torrent).
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_normalization() {
        assert_eq!(normalize_base("192.168.1.5:8080"), "http://192.168.1.5:8080");
        assert_eq!(
            normalize_base("https://nas.local/qbt/"),
            "https://nas.local/qbt"
        );
        assert_eq!(
            normalize_base("http://host:8080/#/downloads"),
            "http://host:8080"
        );
    }

    #[test]
    fn sha1_vectors() {
        assert_eq!(
            hex(&sha1(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(hex(&sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
    }

    #[test]
    fn infohash_from_torrent() {
        // .torrent mínimo: d8:announce3:url4:infod4:name1:a6:pieces20:..........ee
        let mut t = Vec::new();
        t.extend_from_slice(b"d8:announce3:url4:infod4:name1:a6:pieces20:");
        t.extend_from_slice(&[0u8; 20]);
        t.extend_from_slice(b"ee");
        let ih = torrent_infohash(&t).unwrap();
        assert_eq!(ih.len(), 40);
    }
}
