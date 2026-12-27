//! Deluge: API de la WebUI (JSON-RPC 2.0 sobre `<base>/json`).
//!
//! Se autentica con `auth.login` usando la contraseña de la WebUI; la cookie de
//! sesión la gestiona el cliente HTTP. Si el demonio no está conectado, se
//! conecta al primer host conocido (`web.get_hosts` + `web.connect`).

use super::{Backend, base_of, http_client_with_cert, unsupported};
use crate::config::{ClientKind, InstanceCfg};
use crate::model::{Details, FileEntry, Peer, Snapshot, TState, Torrent, Tracker};
use crate::worker::Cmd;
use serde_json::{Value, json};

pub struct Deluge {
    http: reqwest::blocking::Client,
    base: String,
    password: String,
    rpc_id: u64,
    version: String,
    daemon_connected: bool,
}

const FIELDS: &[&str] = &[
    "name",
    "state",
    "progress",
    "total_wanted",
    "download_payload_rate",
    "upload_payload_rate",
    "eta",
    "ratio",
    "num_seeds",
    "total_seeds",
    "num_peers",
    "total_peers",
    "tracker_host",
    "save_path",
    "time_added",
    "seeding_time",
    "total_done",
    "total_uploaded",
    "message",
    "label",
];

impl Deluge {
    pub fn new(cfg: &InstanceCfg, password: &str) -> Result<Self, String> {
        Ok(Self {
            http: http_client_with_cert(cfg.insecure_tls, &cfg.cert_pem)?,
            base: base_of(&cfg.base_url),
            password: password.trim_end_matches(['\r', '\n']).to_string(),
            rpc_id: 1,
            version: String::new(),
            daemon_connected: false,
        })
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let url = format!("{}/json", self.base);
        let id = self.rpc_id;
        self.rpc_id += 1;
        let body = json!({ "id": id, "method": method, "params": params });
        let resp = self
            .http
            .post(&url)
            .header("Content-Type", "application/json")
            .body(body.to_string())
            .send()
            .map_err(|e| format!("conexión: {e}"))?;
        let code = resp.status().as_u16();
        if code == 401 || code == 403 {
            return Err("contraseña incorrecta o sesión no autorizada".into());
        }
        if code == 404 {
            return Err("no se encontró /json en esa URL".into());
        }
        if !(200..300).contains(&code) {
            return Err(format!("HTTP {code} en {url}"));
        }
        let v: Value = resp
            .json()
            .map_err(|e| format!("respuesta no JSON: {e}"))?;
        if let Some(err) = v.get("error").filter(|e| !e.is_null()) {
            let msg = err["message"].as_str().unwrap_or("error RPC");
            return Err(format!("{method}: {msg}"));
        }
        Ok(v["result"].clone())
    }

    /// Si la WebUI está despierta pero el demonio sin conectar, lo conecta.
    fn ensure_connected(&mut self) -> Result<(), String> {
        if self.daemon_connected {
            return Ok(());
        }
        let hosts = self.call("web.get_hosts", json!([])).unwrap_or(Value::Null);
        if let Some(first) = hosts.as_array().and_then(|a| a.first()) {
            if let Some(id) = first[0].as_str() {
                let _ = self.call("web.connect", json!([id]));
            }
        }
        let ok = self.call("web.connected", json!([])).unwrap_or(json!(false));
        self.daemon_connected = ok.as_bool().unwrap_or(false);
        if self.daemon_connected {
            Ok(())
        } else {
            Err("la WebUI de Deluge no está conectada a ningún demonio".into())
        }
    }

    fn state_of(s: &str, progress: f64) -> TState {
        match s {
            "Downloading" => TState::Downloading,
            "Seeding" => TState::Uploading,
            "Paused" => {
                if progress >= 1.0 {
                    TState::PausedUp
                } else {
                    TState::PausedDl
                }
            }
            "Checking" => TState::CheckingDl,
            "Queued" => TState::QueuedDl,
            "Error" => TState::Error,
            "Allocating" => TState::Allocating,
            _ => TState::Unknown,
        }
    }
}

impl Backend for Deluge {
    fn kind(&self) -> ClientKind {
        ClientKind::Deluge
    }

    fn base(&self) -> String {
        self.base.clone()
    }

    fn client_version(&self) -> (String, String) {
        (self.version.clone(), String::new())
    }

    fn login(&mut self) -> Result<(), String> {
        let ok = self
            .call("auth.login", json!([self.password]))
            .map_err(|e| format!("login: {e}"))?;
        if ok.as_bool() != Some(true) {
            return Err("contraseña incorrecta".into());
        }
        self.version = self
            .call("daemon.info", json!([]))
            .ok()
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_else(|| "Deluge".into());
        self.daemon_connected = self
            .call("web.connected", json!([]))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        self.ensure_connected()?;
        Ok(())
    }

    fn poll(&mut self, snap: &mut Snapshot) -> Result<(), String> {
        self.ensure_connected()?;
        let r = self.call("web.update_ui", json!([FIELDS, {}]))?;
        let map = r["torrents"].as_object().cloned().unwrap_or_default();
        let mut torrents = std::collections::BTreeMap::new();
        let mut tags: std::collections::BTreeSet<String> = Default::default();
        let mut total_dl = 0u64;
        let mut total_up = 0u64;
        for (hash, v) in map {
            let progress = v["progress"].as_f64().unwrap_or(0.0) / 100.0;
            let dl = v["download_payload_rate"].as_u64().unwrap_or(0);
            let up = v["upload_payload_rate"].as_u64().unwrap_or(0);
            total_dl += dl;
            total_up += up;
            let label = v["label"].as_str().unwrap_or("").to_string();
            let tags_v: Vec<String> = if label.is_empty() {
                Vec::new()
            } else {
                tags.insert(label.clone());
                vec![label]
            };
            let eta = v["eta"].as_i64().unwrap_or(-1);
            let eta = if eta <= 0 { -1 } else { eta };
            let t = Torrent {
                hash: hash.clone(),
                name: v["name"].as_str().unwrap_or("").to_string(),
                size: v["total_wanted"].as_u64().unwrap_or(0),
                total_size: v["total_wanted"].as_u64().unwrap_or(0),
                progress,
                dlspeed: dl,
                upspeed: up,
                eta,
                ratio: v["ratio"].as_f64().unwrap_or(0.0),
                state: Self::state_of(v["state"].as_str().unwrap_or(""), progress),
                tags: tags_v,
                num_seeds: v["num_seeds"].as_u64().unwrap_or(0) as u32,
                num_leechs: v["num_peers"].as_u64().unwrap_or(0) as u32,
                num_complete: v["total_seeds"].as_u64().unwrap_or(0) as u32,
                num_incomplete: v["total_peers"].as_u64().unwrap_or(0) as u32,
                added_on: v["time_added"].as_i64().unwrap_or(0),
                save_path: v["save_path"].as_str().unwrap_or("").to_string(),
                tracker: v["tracker_host"].as_str().unwrap_or("").to_string(),
                seeding_time: v["seeding_time"].as_i64().unwrap_or(0),
                uploaded: v["total_uploaded"].as_u64().unwrap_or(0),
                downloaded: v["total_done"].as_u64().unwrap_or(0),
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
                self.call("core.pause_torrent", json!([hashes]))?;
                Ok(())
            }
            Cmd::Resume(hashes) => {
                self.call("core.resume_torrent", json!([hashes]))?;
                Ok(())
            }
            Cmd::Delete { hashes, files } => {
                for h in hashes {
                    self.call("core.remove_torrent", json!([h, files]))?;
                }
                Ok(())
            }
            Cmd::AddTorrent {
                urls,
                file,
                save_path,
                paused,
                ..
            } => {
                let mut opts = json!({ "add_paused": paused });
                if !save_path.is_empty() {
                    opts["download_location"] = json!(save_path);
                }
                let mut sent = 0;
                for u in urls {
                    self.call("core.add_torrent_url", json!([u, opts]))?;
                    sent += 1;
                }
                if let Some((name, bytes)) = file {
                    use base64::Engine;
                    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                    self.call("core.add_torrent_file", json!([name, b64, opts]))?;
                    sent += 1;
                }
                if sent == 0 {
                    return Err("nada que añadir".into());
                }
                Ok(())
            }
            Cmd::SetLocation { hashes, location } => {
                for h in hashes {
                    self.call("core.set_torrent_location", json!([h, location]))?;
                }
                Ok(())
            }
            Cmd::AddTags { hashes, tags } if tags.len() == 1 => {
                for h in hashes {
                    self.call("label.set_torrent", json!([h, tags[0]]))?;
                }
                Ok(())
            }
            Cmd::RemoveTags { hashes, .. } => {
                for h in hashes {
                    self.call("label.remove_torrent", json!([h]))?;
                }
                Ok(())
            }
            Cmd::GlobalLimits { dl, up } => {
                let mut cfg = json!({});
                if let Some(d) = dl {
                    cfg["max_download_speed"] = json!((*d as f64) / 1024.0);
                }
                if let Some(u) = up {
                    cfg["max_upload_speed"] = json!((*u as f64) / 1024.0);
                }
                self.call("core.set_config", json!([cfg]))?;
                Ok(())
            }
            other => Err(unsupported(ClientKind::Deluge, other.what())),
        }
    }

    fn details(&mut self, hash: &str) -> Result<Details, String> {
        let keys = json!([
            "name",
            "total_size",
            "total_done",
            "total_uploaded",
            "save_path",
            "comment",
            "tracker_host",
            "num_pieces",
            "piece_length",
            "files",
            "peers",
            "ratio",
            "seeding_time",
            "active_time",
            "is_seed",
        ]);
        let v = self.call("core.get_torrent_status", json!([hash, keys]))?;
        if v.is_null() || v.as_object().map(|o| o.is_empty()).unwrap_or(true) {
            return Err("Deluge no devolvió estado para ese torrent".into());
        }
        let mut d = Details {
            hash: hash.to_string(),
            name: v["name"].as_str().unwrap_or("").to_string(),
            ..Default::default()
        };
        d.properties.push((
            "Tamaño".into(),
            crate::format::bytes(v["total_size"].as_u64().unwrap_or(0)),
        ));
        d.properties.push((
            "Descargado".into(),
            crate::format::bytes(v["total_done"].as_u64().unwrap_or(0)),
        ));
        d.properties.push((
            "Subido".into(),
            crate::format::bytes(v["total_uploaded"].as_u64().unwrap_or(0)),
        ));
        d.properties.push((
            "Ruta".into(),
            v["save_path"].as_str().unwrap_or("").to_string(),
        ));
        d.properties.push((
            "Piezas".into(),
            format!(
                "{} × {}",
                v["num_pieces"].as_u64().unwrap_or(0),
                crate::format::bytes(v["piece_length"].as_u64().unwrap_or(0))
            ),
        ));
        d.properties.push((
            "Ratio".into(),
            crate::format::ratio(v["ratio"].as_f64().unwrap_or(0.0)),
        ));
        if let Some(c) = v["comment"].as_str().filter(|s| !s.is_empty()) {
            d.properties.push(("Comentario".into(), c.to_string()));
        }
        if let Some(files) = v["files"].as_array() {
            for (i, f) in files.iter().enumerate() {
                d.files.push(FileEntry {
                    index: i as u32,
                    name: f["path"].as_str().unwrap_or("").to_string(),
                    size: f["size"].as_u64().unwrap_or(0),
                    progress: f["progress"].as_f64().unwrap_or(0.0) / 100.0,
                    priority: 1,
                });
            }
        }
        if let Some(peers) = v["peers"].as_array() {
            for p in peers {
                d.peers.push(Peer {
                    ip: format!(
                        "{}:{}",
                        p["ip"].as_str().unwrap_or(""),
                        p["port"].as_u64().unwrap_or(0)
                    ),
                    client: p["client"].as_str().unwrap_or("").to_string(),
                    progress: p["progress"].as_f64().unwrap_or(0.0) / 100.0,
                    dl: p["down_speed"].as_u64().unwrap_or(0),
                    up: p["up_speed"].as_u64().unwrap_or(0),
                    ..Default::default()
                });
            }
        }
        if let Some(host) = v["tracker_host"].as_str().filter(|s| !s.is_empty()) {
            d.trackers.push(Tracker {
                url: host.to_string(),
                status: 2,
                ..Default::default()
            });
        }
        Ok(d)
    }
}
