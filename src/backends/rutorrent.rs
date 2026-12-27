//! rTorrent / ruTorrent por XML-RPC (`<base>/RPC2` o `<base>/xmlrpc`).
//!
//! ruTorrent expone el XML-RPC de rTorrent en `/xmlrpc` y rTorrent lo sirve en
//! `/RPC2` a través de su servidor SCGI/HTTP. Se acepta cualquiera de los dos.

use super::{Backend, base_of, http_client_with_cert, unsupported};
use crate::config::{ClientKind, InstanceCfg};
use crate::model::{Details, Snapshot, TState, Torrent};
use crate::worker::Cmd;

pub struct RTorrent {
    http: reqwest::blocking::Client,
    base: String,
    user: String,
    pass: String,
    version: String,
}

impl RTorrent {
    pub fn new(cfg: &InstanceCfg, password: &str) -> Result<Self, String> {
        Ok(Self {
            http: http_client_with_cert(cfg.insecure_tls, &cfg.cert_pem)?,
            base: base_of(&cfg.base_url),
            user: cfg.username.trim().to_string(),
            pass: password.trim_end_matches(['\r', '\n']).to_string(),
            version: String::new(),
        })
    }

    fn endpoint(&self) -> String {
        let b = &self.base;
        if b.ends_with("/RPC2") || b.ends_with("/xmlrpc") {
            b.clone()
        } else {
            format!("{b}/RPC2")
        }
    }

    fn rpc(&mut self, method: &str, params: &[RVal]) -> Result<RVal, String> {
        let body = build_request(method, params);
        let mut last = String::new();
        for url in [self.endpoint(), format!("{}/xmlrpc", self.base)] {
            let mut rb = self
                .http
                .post(&url)
                .header("Content-Type", "text/xml")
                .body(body.clone());
            if !self.user.is_empty() || !self.pass.is_empty() {
                rb = rb.basic_auth(&self.user, Some(&self.pass));
            }
            let resp = match rb.send() {
                Ok(r) => r,
                Err(e) => {
                    last = format!("conexión: {e}");
                    continue;
                }
            };
            let code = resp.status().as_u16();
            if code == 401 || code == 403 {
                return Err("usuario o contraseña incorrectos (HTTP 401)".into());
            }
            if code == 404 {
                last = "no se encontró el XML-RPC (prueba /RPC2 o /xmlrpc)".into();
                continue;
            }
            if !(200..300).contains(&code) {
                last = format!("HTTP {code} en {url}");
                continue;
            }
            let text = resp.text().map_err(|e| format!("respuesta: {e}"))?;
            if text.contains("<fault>") {
                let msg = text
                    .split("<name>faultString</name>")
                    .nth(1)
                    .and_then(|rest| rest.split("<string>").nth(1))
                    .and_then(|rest| rest.split("</string>").next())
                    .unwrap_or("fallo XML-RPC");
                return Err(format!("{method}: {}", unescape(msg)));
            }
            return parse_response(&text).ok_or_else(|| "respuesta XML-RPC ilegible".to_string());
        }
        Err(last)
    }

    fn simple(&mut self, method: &str, hash: &str) -> Result<(), String> {
        self.rpc(method, &[RVal::Str(hash.to_string())]).map(|_| ())
    }
}

impl Backend for RTorrent {
    fn kind(&self) -> ClientKind {
        ClientKind::Rutorrent
    }

    fn base(&self) -> String {
        self.endpoint()
    }

    fn client_version(&self) -> (String, String) {
        (self.version.clone(), String::new())
    }

    fn login(&mut self) -> Result<(), String> {
        let v = self
            .rpc("system.client_version", &[])
            .map_err(|e| format!("login: {e}"))?;
        let ver = v.as_str();
        self.version = if ver.is_empty() { "rTorrent".into() } else { ver };
        Ok(())
    }

    fn poll(&mut self, snap: &mut Snapshot) -> Result<(), String> {
        const F: [&str; 19] = [
            "d.hash=",
            "d.name=",
            "d.size_bytes=",
            "d.completed_bytes=",
            "d.down.rate=",
            "d.up.rate=",
            "d.state=",
            "d.complete=",
            "d.ratio=",
            "d.eta=",
            "d.peers_complete=",
            "d.peers_accounted=",
            "d.directory=",
            "d.load_date=",
            "d.tracker_focus=",
            "d.up.total=",
            "d.down.total=",
            "d.custom1=",
            "d.left_bytes=",
        ];
        let mut params = vec![RVal::Str(String::new()), RVal::Str("main".into())];
        params.extend(F.iter().map(|f| RVal::Str((*f).to_string())));
        let r = self.rpc("d.multicall2", &params)?;
        let mut torrents = std::collections::BTreeMap::new();
        let mut tags: std::collections::BTreeSet<String> = Default::default();
        let mut total_dl = 0;
        let mut total_up = 0;
        for row in r.as_array() {
            let g = |i: usize| row.get(i).cloned().unwrap_or(RVal::Nil);
            let hash = g(0).as_str().to_lowercase();
            if hash.is_empty() {
                continue;
            }
            let size = g(2).as_u64();
            let done = g(3).as_u64();
            let progress = if size > 0 {
                done as f64 / size as f64
            } else {
                0.0
            };
            let dl = g(4).as_u64();
            let up = g(5).as_u64();
            total_dl += dl;
            total_up += up;
            let active = g(6).as_u64() != 0;
            let complete = g(7).as_u64() != 0 || progress >= 1.0;
            let state = match (active, complete) {
                (false, true) => TState::PausedUp,
                (false, false) => TState::PausedDl,
                (true, true) => {
                    if up == 0 {
                        TState::StalledUp
                    } else {
                        TState::Uploading
                    }
                }
                (true, false) => {
                    if dl == 0 {
                        TState::StalledDl
                    } else {
                        TState::Downloading
                    }
                }
            };
            let label = g(17).as_str();
            let tags_v: Vec<String> = if label.is_empty() {
                Vec::new()
            } else {
                tags.insert(label.clone());
                vec![label]
            };
            let eta_raw = g(9).as_i64();
            let eta = if eta_raw <= 0 || eta_raw > 30 * 24 * 3600 {
                -1
            } else {
                eta_raw
            };
            let t = Torrent {
                hash: hash.clone(),
                name: g(1).as_str(),
                size,
                total_size: size,
                progress,
                dlspeed: dl,
                upspeed: up,
                eta,
                // rTorrent devuelve el ratio en milésimas (250 = 0,25).
                ratio: (g(8).as_i64() as f64) / 1000.0,
                state,
                tags: tags_v,
                num_seeds: g(10).as_u64() as u32,
                num_leechs: g(11).as_u64() as u32,
                save_path: g(12).as_str(),
                added_on: g(13).as_i64(),
                tracker: g(14).as_str(),
                uploaded: g(15).as_u64(),
                downloaded: g(16).as_u64(),
                amount_left: g(18).as_u64(),
                ..Default::default()
            };
            torrents.insert(hash, t);
        }
        snap.torrents = torrents;
        snap.categories = Default::default();
        snap.tags = tags.into_iter().collect();
        snap.server.dl_info_speed = total_dl;
        snap.server.up_info_speed = total_up;
        Ok(())
    }

    fn act(&mut self, cmd: &Cmd) -> Result<(), String> {
        match cmd {
            Cmd::Pause(hashes) => {
                for h in hashes {
                    self.simple("d.stop", h)?;
                }
                Ok(())
            }
            Cmd::Resume(hashes) => {
                for h in hashes {
                    self.simple("d.start", h)?;
                }
                Ok(())
            }
            Cmd::Delete { hashes, files } => {
                for h in hashes {
                    self.simple("d.stop", h)?;
                    self.simple("d.erase", h)?;
                }
                let _ = files; // rTorrent no borra los datos por XML-RPC
                Ok(())
            }
            Cmd::SetLocation { hashes, location } => {
                for h in hashes {
                    self.rpc(
                        "d.directory.set",
                        &[RVal::Str(h.clone()), RVal::Str(location.clone())],
                    )?;
                }
                Ok(())
            }
            Cmd::AddTorrent { urls, file, paused, .. } => {
                let mut sent = 0;
                for u in urls {
                    let m = if *paused { "load.normal" } else { "load.start" };
                    self.rpc(m, &[RVal::Str(String::new()), RVal::Str(u.clone())])?;
                    sent += 1;
                }
                if file.is_some() {
                    return Err(
                        "rTorrent no admite subir .torrent por XML-RPC: usa el enlace magnet o \
                         súbelo desde ruTorrent"
                            .into(),
                    );
                }
                if sent == 0 {
                    return Err("nada que añadir".into());
                }
                Ok(())
            }
            Cmd::GlobalLimits { dl, up } => {
                if let Some(d) = dl {
                    self.rpc(
                        "throttle.global_down.max_rate.set_kb",
                        &[RVal::Str(String::new()), RVal::Int(d / 1024)],
                    )?;
                }
                if let Some(u) = up {
                    self.rpc(
                        "throttle.global_up.max_rate.set_kb",
                        &[RVal::Str(String::new()), RVal::Int(u / 1024)],
                    )?;
                }
                Ok(())
            }
            other => Err(unsupported(ClientKind::Rutorrent, other.what())),
        }
    }

    fn details(&mut self, hash: &str) -> Result<Details, String> {
        let mut d = Details {
            hash: hash.to_string(),
            ..Default::default()
        };
        let get = |this: &mut Self, m: &str| -> Option<RVal> {
            this.rpc(m, &[RVal::Str(hash.to_string())]).ok()
        };
        let name = get(self, "d.name").map(|v| v.as_str()).unwrap_or_default();
        if name.is_empty() {
            return Err("rTorrent no conoce ese torrent".into());
        }
        d.name = name;
        let mut prop = |k: &str, v: String| d.properties.push((k.to_string(), v));
        if let Some(v) = get(self, "d.size_bytes") {
            prop("Tamaño", crate::format::bytes(v.as_u64()));
        }
        if let Some(v) = get(self, "d.completed_bytes") {
            prop("Descargado", crate::format::bytes(v.as_u64()));
        }
        if let Some(v) = get(self, "d.up.total") {
            prop("Subido", crate::format::bytes(v.as_u64()));
        }
        if let Some(v) = get(self, "d.directory") {
            prop("Ruta", v.as_str());
        }
        if let Some(v) = get(self, "d.hashing") {
            prop("Comprobando", if v.as_u64() != 0 { "sí" } else { "no" }.into());
        }
        if let Some(v) = get(self, "d.load_date") {
            prop("Añadido", crate::format::date(v.as_i64()));
        }
        if let Some(v) = get(self, "d.tracker_focus") {
            let t = v.as_str();
            if !t.is_empty() {
                prop("Tracker", t);
            }
        }
        Ok(d)
    }
}

// ------------------------------------------------------------------ XML-RPC mínimo

#[derive(Clone, Debug, PartialEq)]
pub enum RVal {
    Str(String),
    Int(i64),
    Bool(bool),
    Arr(Vec<RVal>),
    Nil,
}

impl RVal {
    pub fn as_str(&self) -> String {
        match self {
            RVal::Str(s) => s.clone(),
            RVal::Int(i) => i.to_string(),
            RVal::Bool(b) => b.to_string(),
            RVal::Nil => String::new(),
            RVal::Arr(_) => String::new(),
        }
    }

    pub fn as_i64(&self) -> i64 {
        match self {
            RVal::Int(i) => *i,
            RVal::Str(s) => s.trim().parse().unwrap_or(0),
            RVal::Bool(b) => *b as i64,
            _ => 0,
        }
    }

    pub fn as_u64(&self) -> u64 {
        self.as_i64().max(0) as u64
    }

    pub fn as_array(&self) -> &[RVal] {
        match self {
            RVal::Arr(v) => v,
            _ => &[],
        }
    }

    pub fn get(&self, i: usize) -> Option<&RVal> {
        self.as_array().get(i)
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

pub fn build_request(method: &str, params: &[RVal]) -> String {
    let mut out = String::from("<?xml version=\"1.0\"?><methodCall><methodName>");
    out.push_str(&esc(method));
    out.push_str("</methodName><params>");
    for p in params {
        out.push_str("<param><value>");
        match p {
            RVal::Str(s) => {
                out.push_str("<string>");
                out.push_str(&esc(s));
                out.push_str("</string>")
            }
            RVal::Int(i) => out.push_str(&format!("<i8>{i}</i8>")),
            RVal::Bool(b) => out.push_str(&format!("<boolean>{}</boolean>", *b as u8)),
            RVal::Nil => out.push_str("<nil/>"),
            RVal::Arr(_) => out.push_str("<string></string>"),
        }
        out.push_str("</value></param>");
    }
    out.push_str("</params></methodCall>");
    out
}

/// Extrae todos los `<value>` del nivel superior de una respuesta.
pub fn parse_response(xml: &str) -> Option<RVal> {
    // Busca el primer <value> tras <param> o dentro de <param>; devuelve su valor.
    let idx = xml.find("<value>")?;
    let (v, _) = parse_value(&xml[idx..])?;
    Some(v)
}

fn take_element<'a>(s: &'a str, tag: &str) -> Option<(&'a str, usize)> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let ob = open.as_bytes();
    let cb = close.as_bytes();
    let bytes = s.as_bytes();
    if !s.starts_with(&open) {
        return None;
    }
    let mut depth = 1usize;
    let mut i = ob.len();
    while i < bytes.len() {
        if bytes[i..].starts_with(ob) {
            depth += 1;
            i += ob.len();
        } else if bytes[i..].starts_with(cb) {
            depth -= 1;
            i += cb.len();
            if depth == 0 {
                return Some((&s[ob.len()..i - cb.len()], i));
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Parsea un elemento `<value>…</value>` completo.
fn parse_value(s: &str) -> Option<(RVal, usize)> {
    const OPEN: &str = "<value>";
    const CLOSE: &str = "</value>";
    if !s.starts_with(OPEN) {
        return None;
    }
    let after = &s[OPEN.len()..];
    let bytes = after.as_bytes();
    let mut depth = 1usize;
    let mut i = 0usize;
    while i + CLOSE.len() <= bytes.len() {
        if bytes[i..].starts_with(OPEN.as_bytes()) {
            depth += 1;
            i += OPEN.len();
        } else if bytes[i..].starts_with(CLOSE.as_bytes()) {
            depth -= 1;
            i += CLOSE.len();
            if depth == 0 {
                let inner = &after[..i - CLOSE.len()];
                return Some((parse_inner(inner)?, OPEN.len() + i));
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Contenido de un `<value>`: texto suelto o un elemento tipado.
fn parse_inner(inner: &str) -> Option<RVal> {
    let t = inner.trim();
    if t.is_empty() {
        return Some(RVal::Str(String::new()));
    }
    if !t.starts_with('<') {
        return Some(RVal::Str(unescape(t)));
    }
    if t.starts_with("<nil") {
        return Some(RVal::Nil);
    }
    for (tag, kind) in [
        ("string", 0u8),
        ("base64", 0),
        ("dateTime.iso8601", 0),
        ("i8", 1),
        ("i4", 1),
        ("int", 1),
        ("boolean", 2),
        ("double", 3),
        ("array", 4),
    ] {
        let open = format!("<{tag}>");
        let empty = format!("<{tag}/>");
        if t.starts_with(&empty) {
            return Some(match kind {
                4 => RVal::Arr(Vec::new()),
                1 | 3 => RVal::Int(0),
                2 => RVal::Bool(false),
                _ => RVal::Str(String::new()),
            });
        }
        if t.starts_with(&open) {
            let (content, _) = take_element(t, tag)?;
            return Some(match kind {
                0 => RVal::Str(unescape(content)),
                1 => RVal::Int(content.trim().parse().unwrap_or(0)),
                2 => RVal::Bool(content.trim() == "1"),
                3 => RVal::Int(content.trim().parse::<f64>().unwrap_or(0.0) as i64),
                4 => {
                    let data = content
                        .trim()
                        .strip_prefix("<data>")
                        .and_then(|d| d.strip_suffix("</data>"))
                        .unwrap_or(content);
                    let mut items = Vec::new();
                    let mut cur = data;
                    while let Some(pos) = cur.find("<value>") {
                        let slice = &cur[pos..];
                        match parse_value(slice) {
                            Some((v, n)) if n > 0 => {
                                items.push(v);
                                cur = &slice[n..];
                            }
                            _ => break,
                        }
                    }
                    RVal::Arr(items)
                }
                _ => RVal::Nil,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peticion_bien_formada() {
        let x = build_request("d.stop", &[RVal::Str("abc".into())]);
        assert!(x.contains("<methodName>d.stop</methodName>"));
        assert!(x.contains("<string>abc</string>"));
    }

    #[test]
    fn parsea_multicall() {
        let xml = r#"<?xml version="1.0"?>
        <methodResponse><params><param><value><array><data>
          <value><array><data>
            <value><string>HASH1</string></value>
            <value><i8>1234</i8></value>
            <value><string>Mi &amp; torrent</string></value>
          </data></array></value>
          <value><array><data>
            <value><string>HASH2</string></value>
            <value><i8>0</i8></value>
            <value><string>Otro</string></value>
          </data></array></value>
        </data></array></value></param></params></methodResponse>"#;
        let v = parse_response(xml).expect("respuesta");
        let rows = v.as_array();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].get(0).unwrap().as_str(), "HASH1");
        assert_eq!(rows[0].get(1).unwrap().as_i64(), 1234);
        assert_eq!(rows[0].get(2).unwrap().as_str(), "Mi & torrent");
        assert_eq!(rows[1].get(0).unwrap().as_str(), "HASH2");
    }

    #[test]
    fn parsea_cadena_simple() {
        let xml = r#"<methodResponse><params><param><value><string>0.9.8</string></value></param></params></methodResponse>"#;
        assert_eq!(parse_response(xml).unwrap().as_str(), "0.9.8");
        // Los <fault> se detectan por texto en `rpc()` antes de parsear; aquí el
        // lector devuelve None porque no entiende <struct>.
        let fault = r#"<methodResponse><fault><value><struct><member><name>faultString</name><value><string>Could not find info-hash</string></value></member></struct></value></fault></methodResponse>"#;
        assert!(parse_response(fault).is_none());
    }
}
