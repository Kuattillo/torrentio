//! Modelos de datos que reflejan la API WebUI v2 de qBittorrent.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TState {
    Error,
    MissingFiles,
    Uploading,
    PausedUp,
    QueuedUp,
    StalledUp,
    CheckingUp,
    ForcedUp,
    Allocating,
    Downloading,
    MetaDl,
    PausedDl,
    QueuedDl,
    StalledDl,
    CheckingDl,
    ForcedDl,
    CheckingResume,
    Moving,
    #[default]
    Unknown,
}

impl TState {
    pub fn parse(s: &str) -> Self {
        match s {
            "error" => TState::Error,
            "missingFiles" => TState::MissingFiles,
            "uploading" => TState::Uploading,
            "pausedUP" => TState::PausedUp,
            "queuedUP" => TState::QueuedUp,
            "stalledUP" => TState::StalledUp,
            "checkingUP" => TState::CheckingUp,
            "forcedUP" => TState::ForcedUp,
            "allocating" => TState::Allocating,
            "downloading" => TState::Downloading,
            "metaDL" => TState::MetaDl,
            "pausedDL" => TState::PausedDl,
            "queuedDL" => TState::QueuedDl,
            "stalledDL" => TState::StalledDl,
            "checkingDL" => TState::CheckingDl,
            "forcedDL" => TState::ForcedDl,
            "checkingResumeData" => TState::CheckingResume,
            "moving" => TState::Moving,
            _ => TState::Unknown,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            TState::Error => "Error",
            TState::MissingFiles => "Faltan archivos",
            TState::Uploading => "Sembrando",
            TState::PausedUp => "Pausado (siembra)",
            TState::QueuedUp => "En cola (siembra)",
            TState::StalledUp => "Estancado (siembra)",
            TState::CheckingUp => "Comprobando (siembra)",
            TState::ForcedUp => "Sembrando (forzado)",
            TState::Allocating => "Asignando espacio",
            TState::Downloading => "Descargando",
            TState::MetaDl => "Descargando metadatos",
            TState::PausedDl => "Pausado",
            TState::QueuedDl => "En cola",
            TState::StalledDl => "Estancado",
            TState::CheckingDl => "Comprobando",
            TState::ForcedDl => "Descargando (forzado)",
            TState::CheckingResume => "Comprobando datos",
            TState::Moving => "Moviendo",
            TState::Unknown => "Desconocido",
        }
    }

    pub fn is_seeding(&self) -> bool {
        matches!(
            self,
            TState::Uploading
                | TState::ForcedUp
                | TState::StalledUp
                | TState::QueuedUp
                | TState::PausedUp
                | TState::CheckingUp
        )
    }

    pub fn is_downloading(&self) -> bool {
        matches!(
            self,
            TState::Downloading
                | TState::ForcedDl
                | TState::MetaDl
                | TState::StalledDl
                | TState::QueuedDl
                | TState::PausedDl
                | TState::CheckingDl
        )
    }

    pub fn is_stalled(&self) -> bool {
        matches!(
            self,
            TState::StalledDl | TState::StalledUp
        )
    }

    pub fn is_checking(&self) -> bool {
        matches!(
            self,
            TState::CheckingDl | TState::CheckingUp | TState::CheckingResume
        )
    }

    pub fn is_paused(&self) -> bool {
        matches!(self, TState::PausedDl | TState::PausedUp)
    }

    pub fn is_error(&self) -> bool {
        matches!(self, TState::Error | TState::MissingFiles)
    }

    pub fn is_queued(&self) -> bool {
        matches!(self, TState::QueuedDl | TState::QueuedUp)
    }

    /// Icono asociado del set de la UI.
    pub fn icon(&self) -> &'static str {
        match self {
            TState::Error | TState::MissingFiles => "error",
            TState::Uploading | TState::ForcedUp => "up",
            TState::PausedUp | TState::PausedDl => "pause",
            TState::QueuedUp | TState::QueuedDl => "queued",
            TState::StalledUp | TState::StalledDl => "stalled",
            TState::CheckingUp | TState::CheckingDl | TState::CheckingResume => "recheck",
            TState::Allocating => "moving",
            TState::Downloading | TState::ForcedDl | TState::MetaDl => "down",
            TState::Moving => "moving",
            TState::Unknown => "inactive",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Torrent {
    pub hash: String,
    pub name: String,
    pub size: u64,
    pub total_size: u64,
    pub progress: f64,
    pub dlspeed: u64,
    pub upspeed: u64,
    pub eta: i64,
    pub ratio: f64,
    pub state: TState,
    pub category: String,
    pub tags: Vec<String>,
    pub num_seeds: u32,
    pub num_leechs: u32,
    pub num_complete: u32,
    pub num_incomplete: u32,
    pub completed: u64,
    pub downloaded: u64,
    pub uploaded: u64,
    pub added_on: i64,
    pub save_path: String,
    pub content_path: String,
    pub tracker: String,
    pub dl_limit: u64,
    pub up_limit: u64,
    pub force_start: bool,
    pub seq_dl: bool,
    pub amount_left: u64,
    pub availability: f64,
    pub seeding_time: i64,
    pub time_active: i64,
    pub magnet: String,
    pub comment: String,
    pub pieces_have: u32,
    pub pieces_num: u32,
    pub max_ratio: f64,
    pub max_seeding_time: i64,
    pub auto_tmm: bool,
    pub super_seeding: bool,
}

impl Torrent {
    pub fn from_json(hash: &str, v: &serde_json::Value) -> Self {
        let mut t = Torrent {
            hash: hash.to_string(),
            ..Default::default()
        };
        t.apply(v);
        t
    }

    /// Aplica un objeto parcial (sync incremental) sobre el estado actual.
    pub fn apply(&mut self, v: &serde_json::Value) {
        macro_rules! s {
            ($k:literal, $f:ident) => {
                if let Some(x) = v[$k].as_str() {
                    self.$f = x.to_string();
                }
            };
        }
        macro_rules! n {
            ($k:literal, $f:ident) => {
                if let Some(x) = v[$k].as_u64() {
                    self.$f = x;
                }
            };
        }
        macro_rules! i {
            ($k:literal, $f:ident) => {
                if let Some(x) = v[$k].as_i64() {
                    self.$f = x;
                }
            };
        }
        macro_rules! f {
            ($k:literal, $f:ident) => {
                if let Some(x) = v[$k].as_f64() {
                    self.$f = x;
                }
            };
        }
        macro_rules! b {
            ($k:literal, $f:ident) => {
                if let Some(x) = v[$k].as_bool() {
                    self.$f = x;
                }
            };
        }

        s!("name", name);
        n!("size", size);
        n!("total_size", total_size);
        f!("progress", progress);
        n!("dlspeed", dlspeed);
        n!("upspeed", upspeed);
        i!("eta", eta);
        f!("ratio", ratio);
        if let Some(x) = v["state"].as_str() {
            self.state = TState::parse(x);
        }
        s!("category", category);
        if let Some(x) = v["tags"].as_str() {
            self.tags = x
                .split(',')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
        }
        if let Some(x) = v["num_seeds"].as_u64().or_else(|| v["num_seeds"].as_i64().map(|v| v.max(0) as u64)) {
            self.num_seeds = x as u32;
        }
        if let Some(x) = v["num_leechs"].as_u64() {
            self.num_leechs = x as u32;
        }
        if let Some(x) = v["num_complete"].as_u64() {
            self.num_complete = x as u32;
        }
        if let Some(x) = v["num_incomplete"].as_u64() {
            self.num_incomplete = x as u32;
        }
        n!("completed", completed);
        n!("downloaded", downloaded);
        n!("uploaded", uploaded);
        i!("added_on", added_on);
        s!("save_path", save_path);
        s!("content_path", content_path);
        s!("tracker", tracker);
        n!("dl_limit", dl_limit);
        n!("up_limit", up_limit);
        b!("force_start", force_start);
        b!("seq_dl", seq_dl);
        n!("amount_left", amount_left);
        f!("availability", availability);
        i!("seeding_time", seeding_time);
        i!("time_active", time_active);
        s!("magnet_uri", magnet);
        s!("comment", comment);
        if let Some(x) = v["pieces_have"].as_u64() {
            self.pieces_have = x as u32;
        }
        if let Some(x) = v["pieces_num"].as_u64() {
            self.pieces_num = x as u32;
        }
        f!("max_ratio", max_ratio);
        i!("max_seeding_time", max_seeding_time);
        b!("auto_tmm", auto_tmm);
        b!("super_seeding", super_seeding);
    }
}

#[derive(Clone, Debug, Default)]
pub struct ServerState {
    pub dl_info_speed: u64,
    pub up_info_speed: u64,
    pub dl_info_data: u64,
    pub up_info_data: u64,
    pub free_space_on_disk: i64,
    pub dht_nodes: u32,
    pub connection_status: String,
    pub global_ratio: String,
    pub use_alt_speed_limits: bool,
    pub dl_rate_limit: u64,
    pub up_rate_limit: u64,
    pub total_peer_connections: u32,
    pub alltime_dl: u64,
    pub alltime_ul: u64,
    pub queued_io_jobs: u32,
    pub read_cache_overload: String,
    pub total_wasted_session: u64,
}

impl ServerState {
    pub fn apply(&mut self, v: &serde_json::Value) {
        macro_rules! n {
            ($k:literal, $f:ident) => {
                if let Some(x) = v[$k].as_u64() {
                    self.$f = x;
                }
            };
        }
        n!("dl_info_speed", dl_info_speed);
        n!("up_info_speed", up_info_speed);
        n!("dl_info_data", dl_info_data);
        n!("up_info_data", up_info_data);
        if let Some(x) = v["free_space_on_disk"].as_i64() {
            self.free_space_on_disk = x;
        }
        if let Some(x) = v["dht_nodes"].as_u64() {
            self.dht_nodes = x as u32;
        }
        if let Some(x) = v["connection_status"].as_str() {
            self.connection_status = x.to_string();
        }
        if let Some(x) = v["global_ratio"].as_str() {
            self.global_ratio = x.to_string();
        }
        if let Some(x) = v["use_alt_speed_limits"].as_bool() {
            self.use_alt_speed_limits = x;
        }
        n!("dl_rate_limit", dl_rate_limit);
        n!("up_rate_limit", up_rate_limit);
        if let Some(x) = v["total_peer_connections"].as_u64() {
            self.total_peer_connections = x as u32;
        }
        n!("alltime_dl", alltime_dl);
        n!("alltime_ul", alltime_ul);
        if let Some(x) = v["queued_io_jobs"].as_u64() {
            self.queued_io_jobs = x as u32;
        }
        if let Some(x) = v["read_cache_overload"].as_str() {
            self.read_cache_overload = x.to_string();
        }
        n!("total_wasted_session", total_wasted_session);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Category {
    pub name: String,
    pub save_path: String,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub torrents: BTreeMap<String, Torrent>,
    pub categories: BTreeMap<String, Category>,
    pub tags: Vec<String>,
    pub server: ServerState,
    pub rid: i64,
    pub version: String,
    pub api_version: String,
    pub updated: Option<std::time::Instant>,
}

impl Snapshot {
    /// Aplica un `sync/maindata` completo o incremental.
    pub fn apply_sync(&mut self, v: &serde_json::Value) {
        if v["full_update"].as_bool().unwrap_or(false) {
            self.torrents.clear();
        }
        if let Some(obj) = v["torrents"].as_object() {
            for (hash, tj) in obj {
                // Un torrent parcial puede llegar sin 'name' la primera vez.
                if let Some(t) = self.torrents.get_mut(hash) {
                    t.apply(tj);
                } else {
                    self.torrents
                        .insert(hash.clone(), Torrent::from_json(hash, tj));
                }
            }
            // Limpieza de torrents sin nombre (nunca deberían llegar).
            self.torrents.retain(|_, t| !t.hash.is_empty());
        }
        if let Some(arr) = v["torrents_removed"].as_array() {
            for h in arr {
                if let Some(h) = h.as_str() {
                    self.torrents.remove(h);
                }
            }
        }
        if let Some(obj) = v["categories"].as_object() {
            for (name, c) in obj {
                let cat = Category {
                    name: name.clone(),
                    save_path: c["savePath"].as_str().unwrap_or("").to_string(),
                };
                self.categories.insert(name.clone(), cat);
            }
        }
        if let Some(arr) = v["categories_removed"].as_array() {
            for c in arr {
                if let Some(c) = c.as_str() {
                    self.categories.remove(c);
                }
            }
        }
        if let Some(arr) = v["tags"].as_array() {
            self.tags = arr
                .iter()
                .filter_map(|t| t.as_str().map(|s| s.to_string()))
                .collect();
        }
        if let Some(arr) = v["tags_removed"].as_array() {
            let removed: Vec<String> = arr
                .iter()
                .filter_map(|t| t.as_str().map(|s| s.to_string()))
                .collect();
            self.tags.retain(|t| !removed.contains(t));
        }
        if let Some(obj) = v["server_state"].as_object() {
            self.server.apply(&serde_json::Value::Object(obj.clone()));
        }
        if let Some(rid) = v["rid"].as_i64() {
            self.rid = rid;
        }
        self.updated = Some(std::time::Instant::now());
    }

    pub fn total_size(&self) -> u64 {
        self.torrents.values().map(|t| t.size).sum()
    }
}

// ---------- detalles de un torrent ----------

#[derive(Clone, Debug, Default)]
pub struct Details {
    pub hash: String,
    pub name: String,
    pub properties: Vec<(String, String)>,
    pub trackers: Vec<Tracker>,
    pub peers: Vec<Peer>,
    pub files: Vec<FileEntry>,
    pub fetched: Option<std::time::Instant>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Tracker {
    pub url: String,
    pub status: u32,
    pub message: String,
    pub peers: u32,
    pub seeds: u32,
    pub leechs: u32,
    pub downloaded: u64,
    pub tier: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Peer {
    pub ip: String,
    pub client: String,
    pub progress: f64,
    pub dl: u64,
    pub up: u64,
    pub flags: String,
    pub country: String,
    pub connection: String,
}

#[derive(Clone, Debug, Default)]
pub struct FileEntry {
    pub index: u32,
    pub name: String,
    pub size: u64,
    pub progress: f64,
    pub priority: u32,
}

#[derive(Clone, Debug, Default)]
pub struct LogEntry {
    pub time: String,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LogLevel {
    #[default]
    Info,
    Warn,
    Error,
    Action,
}
