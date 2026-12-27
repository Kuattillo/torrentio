//! µTorrent: WebUI clásica (`/gui/`), con token de seguridad y cookie GUID.
//!
//! Login: GET `/gui/token.html` con Basic auth → el token se reenvía en cada
//! petición. Listado: `/gui/?list=1` devuelve un array posicional por torrent.

use super::{Backend, base_of, http_client_with_cert, unsupported};
use crate::config::{ClientKind, InstanceCfg};
use crate::model::{Snapshot, TState, Torrent};
use crate::worker::Cmd;
use serde_json::Value;

pub struct Utorrent {
    http: reqwest::blocking::Client,
    base: String,
    user: String,
    pass: String,
    token: String,
    version: String,
}

impl Utorrent {
    pub fn new(cfg: &InstanceCfg, password: &str) -> Result<Self, String> {
        Ok(Self {
            http: http_client_with_cert(cfg.insecure_tls, &cfg.cert_pem)?,
            base: base_of(&cfg.base_url),
            user: cfg.username.trim().to_string(),
            pass: password.trim_end_matches(['\r', '\n']).to_string(),
            token: String::new(),
            version: String::new(),
        })
    }

    fn gui(&self, query: &str) -> String {
        let base = if self.base.ends_with("/gui") {
            self.base.clone()
        } else {
            format!("{}/gui", self.base)
        };
        format!("{base}/?token={}&{}", urlencoding::encode(&self.token), query)
    }

    fn fetch_token(&mut self) -> Result<(), String> {
        let base = if self.base.ends_with("/gui") {
            self.base.clone()
        } else {
            format!("{}/gui", self.base)
        };
        let resp = self
            .http
            .get(format!("{base}/token.html"))
            .basic_auth(&self.user, Some(&self.pass))
            .send()
            .map_err(|e| format!("conexión: {e}"))?;
        let code = resp.status().as_u16();
        if code == 401 || code == 403 {
            return Err("usuario o contraseña incorrectos (HTTP 401)".into());
        }
        if code == 404 {
            return Err("no se encontró /gui/token.html en esa URL".into());
        }
        let text = resp.text().map_err(|e| format!("respuesta: {e}"))?;
        // <div id='token' style='display:none;'>TOKEN</div>
        let token = text
            .split("id='token'")
            .nth(1)
            .and_then(|rest| rest.split('>').nth(1))
            .and_then(|rest| rest.split('<').next())
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if token.is_empty() {
            return Err("µTorrent no devolvió el token de la WebUI".into());
        }
        self.token = token;
        Ok(())
    }

    fn action(&mut self, params: &str) -> Result<(), String> {
        if self.token.is_empty() {
            self.fetch_token()?;
        }
        let url = self.gui(params);
        let resp = self
            .http
            .get(&url)
            .basic_auth(&self.user, Some(&self.pass))
            .send()
            .map_err(|e| format!("conexión: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("µTorrent respondió HTTP {}", resp.status().as_u16()));
        }
        Ok(())
    }

    fn status_to_state(status: u64, percent: f64) -> TState {
        if status & 16 != 0 {
            return TState::Error;
        }
        if status & 2 != 0 || status & 4 != 0 {
            return TState::CheckingDl;
        }
        if status & 32 != 0 {
            return if percent >= 1.0 {
                TState::PausedUp
            } else {
                TState::PausedDl
            };
        }
        if status & 1 != 0 {
            return if percent >= 1.0 {
                TState::Uploading
            } else {
                TState::Downloading
            };
        }
        if status & 64 != 0 {
            return TState::QueuedDl;
        }
        TState::Unknown
    }
}

impl Backend for Utorrent {
    fn kind(&self) -> ClientKind {
        ClientKind::Utorrent
    }

    fn base(&self) -> String {
        self.base.clone()
    }

    fn client_version(&self) -> (String, String) {
        (self.version.clone(), String::new())
    }

    fn login(&mut self) -> Result<(), String> {
        self.fetch_token()?;
        let url = self.gui("list=1");
        let resp = self
            .http
            .get(&url)
            .basic_auth(&self.user, Some(&self.pass))
            .send()
            .map_err(|e| format!("conexión: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("µTorrent respondió HTTP {}", resp.status().as_u16()));
        }
        let text = resp.text().map_err(|e| format!("respuesta: {e}"))?;
        let v: Value = serde_json::from_str(&text)
            .map_err(|_| "µTorrent no devolvió JSON (¿token caducado?)".to_string())?;
        self.version = v["build"]
            .as_u64()
            .map(|b| format!("build {b}"))
            .unwrap_or_else(|| "µTorrent".into());
        Ok(())
    }

    fn poll(&mut self, snap: &mut Snapshot) -> Result<(), String> {
        if self.token.is_empty() {
            self.fetch_token()?;
        }
        let url = self.gui("list=1");
        let resp = self
            .http
            .get(&url)
            .basic_auth(&self.user, Some(&self.pass))
            .send()
            .map_err(|e| format!("conexión: {e}"))?;
        let text = resp.text().map_err(|e| format!("respuesta: {e}"))?;
        let v: Value = serde_json::from_str(&text)
            .map_err(|_| "respuesta no JSON de µTorrent".to_string())?;
        let mut torrents = std::collections::BTreeMap::new();
        let mut tags: std::collections::BTreeSet<String> = Default::default();
        let mut total_dl = 0u64;
        let mut total_up = 0u64;
        for row in v["torrents"].as_array().cloned().unwrap_or_default() {
            let s = |i: usize| row.get(i);
            let hash = s(0).and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
            if hash.is_empty() {
                continue;
            }
            let num = |i: usize| s(i).and_then(|x| x.as_u64()).unwrap_or(0);
            let percent = num(4) as f64 / 1000.0;
            let dl = num(9);
            let up = num(8);
            total_dl += dl;
            total_up += up;
            let label = s(11).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let tags_v: Vec<String> = if label.is_empty() {
                Vec::new()
            } else {
                tags.insert(label.clone());
                vec![label]
            };
            let eta = s(10).and_then(|x| x.as_i64()).unwrap_or(-1);
            let t = Torrent {
                hash: hash.clone(),
                name: s(2).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                size: num(3),
                total_size: num(3),
                progress: percent,
                dlspeed: dl,
                upspeed: up,
                eta: if eta > 604_800 { -1 } else { eta },
                ratio: num(7) as f64 / 1000.0,
                state: Self::status_to_state(num(1), percent),
                tags: tags_v,
                num_leechs: num(12) as u32,
                num_seeds: num(15) as u32,
                num_complete: num(14) as u32,
                num_incomplete: num(12) as u32,
                uploaded: num(6),
                downloaded: num(5),
                amount_left: num(18),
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
                    self.action(&format!("action=stop&hash={h}"))?;
                }
                Ok(())
            }
            Cmd::Resume(hashes) => {
                for h in hashes {
                    self.action(&format!("action=start&hash={h}"))?;
                }
                Ok(())
            }
            Cmd::Delete { hashes, files } => {
                let act = if *files { "removedata" } else { "remove" };
                for h in hashes {
                    self.action(&format!("action={act}&hash={h}"))?;
                }
                Ok(())
            }
            Cmd::AddTorrent { urls, file, paused, .. } => {
                let mut sent = 0;
                for u in urls {
                    let q = if *paused {
                        format!("action=add-url&s={}", urlencoding::encode(u))
                    } else {
                        format!("action=add-url&s={}", urlencoding::encode(u))
                    };
                    self.action(&q)?;
                    sent += 1;
                }
                if let Some((name, bytes)) = file {
                    if self.token.is_empty() {
                        self.fetch_token()?;
                    }
                    let url = self.gui("action=add-file");
                    let part = reqwest::blocking::multipart::Part::bytes(bytes.clone())
                        .file_name(name.clone());
                    let form = reqwest::blocking::multipart::Form::new().part("torrent_file", part);
                    let resp = self
                        .http
                        .post(&url)
                        .basic_auth(&self.user, Some(&self.pass))
                        .multipart(form)
                        .send()
                        .map_err(|e| format!("conexión: {e}"))?;
                    if !resp.status().is_success() {
                        return Err(format!("µTorrent respondió HTTP {}", resp.status().as_u16()));
                    }
                    sent += 1;
                }
                if sent == 0 {
                    return Err("nada que añadir".into());
                }
                Ok(())
            }
            other => Err(unsupported(ClientKind::Utorrent, other.what())),
        }
    }
}
