//! Synology Download Station (DSM ≥ 6): API web `SYNO.API.Auth` + `SYNO.DownloadStation.Task`.

use super::{Backend, base_of, http_client_with_cert, unsupported};
use crate::config::{ClientKind, InstanceCfg};
use crate::model::{Snapshot, TState, Torrent};
use crate::worker::Cmd;
use serde_json::{Value, json};

pub struct Synology {
    http: reqwest::blocking::Client,
    base: String,
    account: String,
    password: String,
    sid: String,
    version: String,
}

fn with_query(url: &str, params: &[(&str, &str)]) -> String {
    let q: Vec<String> = params
        .iter()
        .map(|(k, v)| format!("{k}={}", urlencoding::encode(v)))
        .collect();
    format!("{url}?{}", q.join("&"))
}

impl Synology {
    pub fn new(cfg: &InstanceCfg, password: &str) -> Result<Self, String> {
        Ok(Self {
            http: http_client_with_cert(cfg.insecure_tls, &cfg.cert_pem)?,
            base: base_of(&cfg.base_url),
            account: cfg.username.trim().to_string(),
            password: password.trim_end_matches(['\r', '\n']).to_string(),
            sid: String::new(),
            version: String::new(),
        })
    }

    fn api(&self, name: &str) -> String {
        format!("{}/webapi/{name}", self.base)
    }

    fn login_request(&mut self) -> Result<(), String> {
        let url = self.api("auth.cgi");
        let params = [
            ("api", "SYNO.API.Auth"),
            ("version", "6"),
            ("method", "login"),
            ("account", self.account.as_str()),
            ("passwd", self.password.as_str()),
            ("session", "DownloadStation"),
            ("format", "sid"),
        ];
        let resp = self
            .http
            .get(with_query(&url, &params))
            .send()
            .map_err(|e| format!("conexión: {e}"))?;
        let code = resp.status().as_u16();
        if code == 404 {
            return Err("no se encontró /webapi/auth.cgi (¿es un DSM?)".into());
        }
        let v: Value = resp.json().map_err(|e| format!("respuesta: {e}"))?;
        if v["success"].as_bool() != Some(true) {
            let c = v["error"]["code"].as_i64().unwrap_or(0);
            return Err(match c {
                400 => "usuario o contraseña incorrectos (400)".into(),
                401 => "cuenta deshabilitada".into(),
                403 => "se requiere verificación en dos pasos".into(),
                404 => "cuenta o contraseña incorrectos".into(),
                _ => format!("DSM rechazó el login (código {c})"),
            });
        }
        self.sid = v["data"]["sid"].as_str().unwrap_or("").to_string();
        if self.sid.is_empty() {
            return Err("DSM no devolvió el identificador de sesión".into());
        }
        Ok(())
    }

    fn task_call(&self, method: &str, extra: &[(&str, &str)]) -> Result<Value, String> {
        let url = self.api("entry.cgi");
        let mut params: Vec<(&str, &str)> = vec![
            ("api", "SYNO.DownloadStation.Task"),
            ("version", "1"),
            ("method", method),
            ("_sid", self.sid.as_str()),
        ];
        params.extend_from_slice(extra);
        if method == "list" {
            params.push(("additional", "detail,transfer,file"));
        }
        let resp = self
            .http
            .get(with_query(&url, &params))
            .send()
            .map_err(|e| format!("conexión: {e}"))?;
        let code = resp.status().as_u16();
        if code == 401 {
            return Err("sesión de DSM caducada".into());
        }
        let v: Value = resp.json().map_err(|e| format!("respuesta: {e}"))?;
        if v["success"].as_bool() != Some(true) {
            let c = v["error"]["code"].as_i64().unwrap_or(0);
            return Err(format!("Download Station: error {c} en {method}"));
        }
        Ok(v["data"].clone())
    }

    fn state_of(status: &str, progress: f64) -> TState {
        match status {
            "downloading" | "extracting" => TState::Downloading,
            "seeding" | "finished" => TState::Uploading,
            "paused" => {
                if progress >= 1.0 {
                    TState::PausedUp
                } else {
                    TState::PausedDl
                }
            }
            "hash_checking" | "finishing" => TState::CheckingDl,
            "waiting" => TState::QueuedDl,
            "error" => TState::Error,
            _ => TState::Unknown,
        }
    }
}

impl Backend for Synology {
    fn kind(&self) -> ClientKind {
        ClientKind::Synology
    }

    fn base(&self) -> String {
        self.base.clone()
    }

    fn client_version(&self) -> (String, String) {
        (self.version.clone(), String::new())
    }

    fn login(&mut self) -> Result<(), String> {
        self.login_request()?;
        self.version = "Download Station".into();
        Ok(())
    }

    fn poll(&mut self, snap: &mut Snapshot) -> Result<(), String> {
        if self.sid.is_empty() {
            self.login_request()?;
        }
        let data = self.task_call("list", &[])?;
        let tasks = data["tasks"].as_array().cloned().unwrap_or_default();
        let mut torrents = std::collections::BTreeMap::new();
        let mut total_dl = 0u64;
        let mut total_up = 0u64;
        for t in tasks {
            let id = t["id"].as_str().unwrap_or("").to_string();
            if id.is_empty() {
                continue;
            }
            let title = t["title"].as_str().unwrap_or("").to_string();
            let size = t["size"].as_u64().unwrap_or(0);
            let tr = &t["additional"]["transfer"];
            let done = tr["size_downloaded"].as_u64().unwrap_or(0);
            let up_bytes = tr["size_uploaded"].as_u64().unwrap_or(0);
            let dl = tr["speed_download"].as_u64().unwrap_or(0);
            let up = tr["speed_upload"].as_u64().unwrap_or(0);
            total_dl += dl;
            total_up += up;
            let progress = if size > 0 {
                (done as f64 / size as f64).min(1.0)
            } else {
                0.0
            };
            let status = t["status"].as_str().unwrap_or("");
            let dest = t["additional"]["detail"]["destination"]
                .as_str()
                .unwrap_or("")
                .to_string();
            let uri = t["additional"]["detail"]["uri"]
                .as_str()
                .unwrap_or("")
                .to_string();
            let state = Self::state_of(status, progress);
            let hash = if uri.contains("urn:btih:") {
                uri.split("urn:btih:").nth(1).unwrap_or("").to_string()
            } else {
                id.clone()
            };
            let torrent = Torrent {
                hash: hash.clone(),
                name: title,
                size,
                total_size: size,
                progress,
                dlspeed: dl,
                upspeed: up,
                eta: -1,
                ratio: if done > 0 {
                    up_bytes as f64 / done as f64
                } else {
                    0.0
                },
                state,
                save_path: dest,
                uploaded: up_bytes,
                downloaded: done,
                amount_left: size.saturating_sub(done),
                tracker: if uri.starts_with("magnet:") { uri } else { String::new() },
                ..Default::default()
            };
            torrents.insert(hash, torrent);
        }
        snap.torrents = torrents;
        snap.categories = Default::default();
        snap.tags = Vec::new();
        snap.server.dl_info_speed = total_dl;
        snap.server.up_info_speed = total_up;
        Ok(())
    }

    fn act(&mut self, cmd: &Cmd) -> Result<(), String> {
        let ids = |hashes: &[String]| hashes.join(",");
        match cmd {
            Cmd::Pause(hashes) => {
                let id = ids(hashes);
                self.task_call("pause", &[("id", &id)])?;
                Ok(())
            }
            Cmd::Resume(hashes) => {
                let id = ids(hashes);
                self.task_call("resume", &[("id", &id)])?;
                Ok(())
            }
            Cmd::Delete { hashes, .. } => {
                let id = ids(hashes);
                self.task_call("delete", &[("id", &id), ("force_complete", "false")])?;
                Ok(())
            }
            Cmd::AddTorrent { urls, file, .. } => {
                if file.is_some() {
                    return Err(
                        "Download Station necesita subir el .torrent desde su interfaz; \
                         desde Torrentio usa el enlace magnet"
                            .into(),
                    );
                }
                for u in urls {
                    self.task_call("create", &[("uri", u)])?;
                }
                if urls.is_empty() {
                    return Err("nada que añadir".into());
                }
                Ok(())
            }
            other => Err(unsupported(ClientKind::Synology, other.what())),
        }
    }
}

/// El identificador de tarea de Download Station no es un infohash: se muestra en
/// los mensajes para que el usuario reconozca la tarea.
#[allow(dead_code)]
fn _id_note() -> Value {
    json!(null)
}
