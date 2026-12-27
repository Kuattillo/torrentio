//! Transmission: RPC JSON sobre HTTP (`POST <base>/transmission/rpc`).
//!
//! Autenticación HTTP Basic y *handshake* de sesión: la primera petición recibe
//! un 409 con la cabecera `X-Transmission-Session-Id`, que hay que reenviar.

use super::{Backend, base_of, http_client_with_cert, unsupported};
use crate::config::{ClientKind, InstanceCfg};
use crate::model::{Details, FileEntry, Peer, Snapshot, TState, Torrent, Tracker};
use crate::worker::Cmd;
use serde_json::{Value, json};
use std::collections::HashMap;

pub struct Transmission {
    http: reqwest::blocking::Client,
    base: String,
    user: String,
    pass: String,
    sid: Option<String>,
    version: String,
    ids: HashMap<String, i64>,
    labels: HashMap<String, Vec<String>>,
}

const FIELDS: &[&str] = &[
    "id",
    "hashString",
    "name",
    "totalSize",
    "percentDone",
    "rateDownload",
    "rateUpload",
    "eta",
    "uploadRatio",
    "status",
    "error",
    "peersSendingToUs",
    "peersGettingFromUs",
    "peersConnected",
    "addedDate",
    "downloadDir",
    "leftUntilDone",
    "uploadedEver",
    "downloadedEver",
    "labels",
    "trackers",
    "seedRatioLimit",
    "seedRatioMode",
];

impl Transmission {
    pub fn new(cfg: &InstanceCfg, password: &str) -> Result<Self, String> {
        Ok(Self {
            http: http_client_with_cert(cfg.insecure_tls, &cfg.cert_pem)?,
            base: base_of(&cfg.base_url),
            user: cfg.username.trim().to_string(),
            pass: password.trim_end_matches(['\r', '\n']).to_string(),
            sid: None,
            version: String::new(),
            ids: HashMap::new(),
            labels: HashMap::new(),
        })
    }

    fn endpoint(&self) -> String {
        // Si el usuario ya puso la ruta completa, se respeta.
        if self.base.ends_with("/transmission/rpc") {
            self.base.clone()
        } else {
            format!("{}/transmission/rpc", self.base)
        }
    }

    fn call(&mut self, method: &str, args: Value) -> Result<Value, String> {
        let url = self.endpoint();
        let body = json!({ "method": method, "arguments": args });
        for _ in 0..2 {
            let mut rb = self.http.post(&url).json(&body);
            if !self.user.is_empty() || !self.pass.is_empty() {
                rb = rb.basic_auth(&self.user, Some(&self.pass));
            }
            if let Some(sid) = &self.sid {
                rb = rb.header("X-Transmission-Session-Id", sid);
            }
            let resp = rb.send().map_err(|e| format!("conexión: {e}"))?;
            let status = resp.status().as_u16();
            if status == 409 {
                let sid = resp
                    .headers()
                    .get("X-Transmission-Session-Id")
                    .and_then(|v| v.to_str().ok())
                    .map(|s| s.to_string());
                match sid {
                    Some(s) => {
                        self.sid = Some(s);
                        continue;
                    }
                    None => return Err("respuesta 409 sin identificador de sesión".into()),
                }
            }
            if status == 401 || status == 403 {
                return Err("usuario o contraseña incorrectos (HTTP 401)".into());
            }
            if status == 404 {
                return Err("no se encontró /transmission/rpc en esa URL".into());
            }
            if !(200..300).contains(&status) {
                return Err(format!("HTTP {status} en {url}"));
            }
            let v: Value = resp.json().map_err(|e| format!("respuesta no JSON: {e}"))?;
            let result = v["result"].as_str().unwrap_or("");
            if result != "success" {
                return Err(format!("{method}: {result}"));
            }
            return Ok(v["arguments"].clone());
        }
        Err("Transmission no entregó el identificador de sesión".into())
    }

    fn ids_of(&self, hashes: &[String]) -> Vec<i64> {
        hashes
            .iter()
            .filter_map(|h| self.ids.get(&h.to_lowercase()).copied())
            .collect()
    }

    fn status_to_state(status: u64, percent: f64, error: u64) -> TState {
        if error != 0 {
            return TState::Error;
        }
        match status {
            0 => {
                if percent >= 1.0 {
                    TState::PausedUp
                } else {
                    TState::PausedDl
                }
            }
            1 => TState::CheckingResume,
            2 => TState::CheckingDl,
            3 => TState::QueuedDl,
            4 => TState::Downloading,
            5 => TState::QueuedUp,
            6 => TState::Uploading,
            _ => TState::Unknown,
        }
    }
}

impl Backend for Transmission {
    fn kind(&self) -> ClientKind {
        ClientKind::Transmission
    }

    fn base(&self) -> String {
        self.base.clone()
    }

    fn client_version(&self) -> (String, String) {
        (self.version.clone(), String::new())
    }

    fn login(&mut self) -> Result<(), String> {
        let s = self.call("session-get", json!({}))?;
        self.version = s["version"].as_str().unwrap_or("").to_string();
        Ok(())
    }

    fn poll(&mut self, snap: &mut Snapshot) -> Result<(), String> {
        let args = json!({ "fields": FIELDS });
        let r = self.call("torrent-get", args)?;
        let list = r["torrents"].as_array().cloned().unwrap_or_default();
        let mut torrents: std::collections::BTreeMap<String, Torrent> = Default::default();
        let mut total_dl = 0u64;
        let mut total_up = 0u64;
        for v in list {
            let hash = v["hashString"].as_str().unwrap_or_default().to_lowercase();
            if hash.is_empty() {
                continue;
            }
            if let Some(id) = v["id"].as_i64() {
                self.ids.insert(hash.clone(), id);
            }
            let percent = v["percentDone"].as_f64().unwrap_or(0.0);
            let status = v["status"].as_u64().unwrap_or(0);
            let error = v["error"].as_u64().unwrap_or(0);
            let size = v["totalSize"].as_u64().unwrap_or(0);
            let dl = v["rateDownload"].as_u64().unwrap_or(0);
            let up = v["rateUpload"].as_u64().unwrap_or(0);
            total_dl += dl;
            total_up += up;
            let labels: Vec<String> = v["labels"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            self.labels.insert(hash.clone(), labels.clone());
            let tracker = v["trackers"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|t| t["announce"].as_str())
                .unwrap_or("")
                .to_string();
            let t = Torrent {
                hash: hash.clone(),
                name: v["name"].as_str().unwrap_or("").to_string(),
                size,
                total_size: size,
                progress: percent,
                dlspeed: dl,
                upspeed: up,
                eta: v["eta"].as_i64().unwrap_or(-1),
                ratio: v["uploadRatio"].as_f64().unwrap_or(0.0),
                state: Self::status_to_state(status, percent, error),
                tags: labels,
                num_seeds: v["peersSendingToUs"].as_u64().unwrap_or(0) as u32,
                num_leechs: v["peersGettingFromUs"].as_u64().unwrap_or(0) as u32,
                num_complete: v["peersConnected"].as_u64().unwrap_or(0) as u32,
                added_on: v["addedDate"].as_i64().unwrap_or(0),
                save_path: v["downloadDir"].as_str().unwrap_or("").to_string(),
                tracker,
                amount_left: v["leftUntilDone"].as_u64().unwrap_or(0),
                uploaded: v["uploadedEver"].as_u64().unwrap_or(0),
                downloaded: v["downloadedEver"].as_u64().unwrap_or(0),
                ..Default::default()
            };
            torrents.insert(hash, t);
        }
        snap.torrents = torrents;
        snap.server.dl_info_speed = total_dl;
        snap.server.up_info_speed = total_up;
        snap.categories = Default::default();
        snap.tags = {
            let mut t: Vec<String> = self
                .labels
                .values()
                .flatten()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            t.sort();
            t
        };
        Ok(())
    }

    fn act(&mut self, cmd: &Cmd) -> Result<(), String> {
        match cmd {
            Cmd::Pause(hashes) => {
                let ids = self.ids_of(hashes);
                self.call("torrent-stop", json!({ "ids": ids }))?;
                Ok(())
            }
            Cmd::Resume(hashes) => {
                let ids = self.ids_of(hashes);
                self.call("torrent-start", json!({ "ids": ids }))?;
                Ok(())
            }
            Cmd::Delete { hashes, files } => {
                let ids = self.ids_of(hashes);
                self.call(
                    "torrent-remove",
                    json!({ "ids": ids, "delete-local-data": *files }),
                )?;
                Ok(())
            }
            Cmd::SetLocation { hashes, location } => {
                let ids = self.ids_of(hashes);
                self.call(
                    "torrent-set-location",
                    json!({ "ids": ids, "location": location, "move": true }),
                )?;
                Ok(())
            }
            Cmd::AddTorrent {
                urls,
                file,
                save_path,
                paused,
                ..
            } => {
                let mut sent = 0usize;
                for u in urls {
                    let mut a = json!({ "filename": u, "paused": *paused });
                    if !save_path.is_empty() {
                        a["download-dir"] = json!(save_path);
                    }
                    self.call("torrent-add", a)?;
                    sent += 1;
                }
                if let Some((name, bytes)) = file {
                    use base64::Engine;
                    let mut a = json!({
                        "metainfo": base64::engine::general_purpose::STANDARD.encode(bytes),
                        "paused": *paused,
                    });
                    if !save_path.is_empty() {
                        a["download-dir"] = json!(save_path);
                    }
                    let _ = name;
                    self.call("torrent-add", a)?;
                    sent += 1;
                }
                if sent == 0 {
                    return Err("nada que añadir".into());
                }
                Ok(())
            }
            Cmd::AddTags { hashes, tags } => {
                for h in hashes {
                    let ids = self.ids_of(&[h.clone()]);
                    let mut cur = self.labels.get(&h.to_lowercase()).cloned().unwrap_or_default();
                    for t in tags {
                        if !cur.contains(t) {
                            cur.push(t.clone());
                        }
                    }
                    self.call("torrent-set", json!({ "ids": ids, "labels": cur }))?;
                }
                Ok(())
            }
            Cmd::RemoveTags { hashes, tags } => {
                for h in hashes {
                    let ids = self.ids_of(&[h.clone()]);
                    let mut cur = self.labels.get(&h.to_lowercase()).cloned().unwrap_or_default();
                    cur.retain(|t| !tags.contains(t));
                    self.call("torrent-set", json!({ "ids": ids, "labels": cur }))?;
                }
                Ok(())
            }
            Cmd::GlobalLimits { dl, up } => {
                let mut a = json!({});
                if let Some(d) = dl {
                    a["speed-limit-down"] = json!(d / 1024);
                    a["speed-limit-down-enabled"] = json!(*d > 0);
                }
                if let Some(u) = up {
                    a["speed-limit-up"] = json!(u / 1024);
                    a["speed-limit-up-enabled"] = json!(*u > 0);
                }
                self.call("session-set", a)?;
                Ok(())
            }
            Cmd::AltMode { toggle, enable } => {
                let on = if *toggle {
                    let s = self.call("session-get", json!({}))?;
                    !s["alt-speed-enabled"].as_bool().unwrap_or(false)
                } else {
                    enable.unwrap_or(false)
                };
                self.call("session-set", json!({ "alt-speed-enabled": on }))?;
                Ok(())
            }
            other => Err(unsupported(ClientKind::Transmission, other.what())),
        }
    }

    fn details(&mut self, hash: &str) -> Result<Details, String> {
        let ids = self.ids_of(&[hash.to_string()]);
        if ids.is_empty() {
            return Err("torrent desconocido para Transmission".into());
        }
        let args = json!({
            "ids": ids,
            "fields": ["hashString","name","files","peers","trackers","trackerStats",
                       "totalSize","pieceCount","pieceSize","comment","creator","dateCreated",
                       "isPrivate","uploadedEver","downloadedEver","downloadDir","doneDate",
                       "activityDate","corruptEver","leftUntilDone","desiredAvailable"],
        });
        let r = self.call("torrent-get", args)?;
        let v = r["torrents"]
            .as_array()
            .and_then(|a| a.first())
            .cloned()
            .ok_or_else(|| "sin datos del torrent".to_string())?;

        let mut d = Details {
            hash: hash.to_string(),
            name: v["name"].as_str().unwrap_or("").to_string(),
            ..Default::default()
        };
        let mut push = |k: &str, val: String| d.properties.push((k.to_string(), val));
        push("Tamaño", crate::format::bytes(v["totalSize"].as_u64().unwrap_or(0)));
        push("Piezas", format!("{} × {}", v["pieceCount"].as_u64().unwrap_or(0), crate::format::bytes(v["pieceSize"].as_u64().unwrap_or(0))));
        push("Subido", crate::format::bytes(v["uploadedEver"].as_u64().unwrap_or(0)));
        push("Descargado", crate::format::bytes(v["downloadedEver"].as_u64().unwrap_or(0)));
        push("Ruta", v["downloadDir"].as_str().unwrap_or("").to_string());
        if let Some(c) = v["comment"].as_str().filter(|s| !s.is_empty()) {
            push("Comentario", c.to_string());
        }
        if let Some(c) = v["creator"].as_str().filter(|s| !s.is_empty()) {
            push("Creador", c.to_string());
        }
        push(
            "Privado",
            if v["isPrivate"].as_bool().unwrap_or(false) { "sí" } else { "no" }.to_string(),
        );

        if let Some(files) = v["files"].as_array() {
            for (i, f) in files.iter().enumerate() {
                let len = f["length"].as_u64().unwrap_or(0);
                let done = f["bytesCompleted"].as_u64().unwrap_or(0);
                d.files.push(FileEntry {
                    index: i as u32,
                    name: f["name"].as_str().unwrap_or("").to_string(),
                    size: len,
                    progress: if len > 0 { done as f64 / len as f64 } else { 0.0 },
                    priority: 1,
                });
            }
        }
        if let Some(peers) = v["peers"].as_array() {
            for p in peers {
                d.peers.push(Peer {
                    ip: format!(
                        "{}:{}",
                        p["address"].as_str().unwrap_or(""),
                        p["port"].as_u64().unwrap_or(0)
                    ),
                    client: p["clientName"].as_str().unwrap_or("").to_string(),
                    progress: p["progress"].as_f64().unwrap_or(0.0),
                    dl: p["rateToClient"].as_u64().unwrap_or(0),
                    up: p["rateToPeer"].as_u64().unwrap_or(0),
                    flags: if p["isEncrypted"].as_bool().unwrap_or(false) {
                        "E".into()
                    } else {
                        String::new()
                    },
                    country: String::new(),
                    connection: if p["isUTP"].as_bool().unwrap_or(false) {
                        "µTP".into()
                    } else {
                        "TCP".into()
                    },
                });
            }
        }
        if let Some(trs) = v["trackerStats"].as_array() {
            for t in trs {
                let uri = t["announce"].as_str().unwrap_or("").to_string();
                let ok = t["lastAnnounceSucceeded"].as_bool().unwrap_or(false);
                d.trackers.push(Tracker {
                    url: uri,
                    status: if t["lastAnnounceTime"].as_i64().unwrap_or(0) == 0 {
                        1
                    } else if ok {
                        2
                    } else {
                        4
                    },
                    message: t["lastAnnounceResult"].as_str().unwrap_or("").to_string(),
                    peers: t["lastAnnouncePeerCount"].as_u64().unwrap_or(0) as u32,
                    seeds: t["seederCount"].as_i64().unwrap_or(-1).max(0) as u32,
                    leechs: t["leecherCount"].as_i64().unwrap_or(-1).max(0) as u32,
                    downloaded: 0,
                    tier: t["tier"].as_u64().unwrap_or(0) as u32,
                });
            }
        }
        Ok(d)
    }
}
