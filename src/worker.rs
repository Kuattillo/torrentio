//! Hilo de trabajo por instancia: sondeo incremental, comandos y detalles.

use crate::api::QbtClient;
use crate::config::InstanceCfg;
use crate::model::{Details, FileEntry, LogEntry, LogLevel, Peer, Snapshot, Tracker};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conn {
    Disconnected,
    Connecting,
    Online,
    Error,
}

#[derive(Default)]
pub struct Shared {
    pub conn: Conn,
    pub error: Option<String>,
    pub snap: Arc<Snapshot>,
    pub details: Option<Arc<Details>>,
    pub details_hash: Option<String>,
    pub log: VecDeque<LogEntry>,
    pub rev: u64,
}

impl Default for Conn {
    fn default() -> Self {
        Conn::Disconnected
    }
}

#[derive(Clone)]
pub struct SnapshotView {
    pub conn: Conn,
    pub error: Option<String>,
    pub snap: Arc<Snapshot>,
    pub details: Option<Arc<Details>>,
    pub details_hash: Option<String>,
    pub log: Vec<LogEntry>,
}

impl Shared {
    pub fn view(&self) -> SnapshotView {
        SnapshotView {
            conn: self.conn,
            error: self.error.clone(),
            snap: self.snap.clone(),
            details: self.details.clone(),
            details_hash: self.details_hash.clone(),
            log: self.log.iter().cloned().collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prio {
    Top,
    Up,
    Down,
    Bottom,
}

pub enum Cmd {
    Pause(Vec<String>),
    Resume(Vec<String>),
    Delete { hashes: Vec<String>, files: bool },
    Recheck(Vec<String>),
    Reannounce(Vec<String>),
    ForceStart { hashes: Vec<String>, on: bool },
    SeqDownload(Vec<String>),
    SetCategory { hashes: Vec<String>, category: String },
    AddTags { hashes: Vec<String>, tags: Vec<String> },
    RemoveTags { hashes: Vec<String>, tags: Vec<String> },
    SetLocation { hashes: Vec<String>, location: String },
    SetLimits { hashes: Vec<String>, dl: Option<u64>, up: Option<u64> },
    SetShareLimits { hashes: Vec<String>, ratio: f64, seeding_time: i64 },
    Rename { hash: String, name: String },
    Priority { hashes: Vec<String>, kind: Prio },
    AutoManagement { hashes: Vec<String>, on: bool },
    SuperSeeding { hashes: Vec<String>, on: bool },
    AddTorrent {
        urls: Vec<String>,
        file: Option<(String, Vec<u8>)>,
        save_path: String,
        category: String,
        tags: String,
        paused: bool,
        sequential: bool,
        skip_checking: bool,
    },
    CreateCategory { name: String, save_path: String },
    CreateTags(Vec<String>),
    GlobalLimits { dl: Option<i64>, up: Option<i64> },
    AltMode { toggle: bool, enable: Option<bool> },
    LoadDetails(String),
    ClearDetails,
    RefreshNow,
    /// Intento manual de conexión (el worker nunca reintenta por su cuenta).
    Reconnect,
    Stop,
}

pub struct Worker {
    pub id: String,
    tx: Sender<Cmd>,
    shared: Arc<Mutex<Shared>>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Worker {
    pub fn spawn(cfg: InstanceCfg, password: String) -> Worker {
        let (tx, rx) = channel::<Cmd>();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let s2 = shared.clone();
        let id = cfg.id.clone();
        let join = std::thread::Builder::new()
            .name(format!("qbt-{}", cfg.name))
            .spawn(move || run(cfg, password, rx, s2))
            .ok();
        Worker {
            id,
            tx,
            shared,
            join,
        }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }

    pub fn view(&self) -> SnapshotView {
        self.shared
            .lock()
            .map(|s| s.view())
            .unwrap_or_else(|_| SnapshotView {
                conn: Conn::Error,
                error: Some("estado bloqueado".into()),
                snap: Arc::new(Snapshot::default()),
                details: None,
                details_hash: None,
                log: Vec::new(),
            })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Stop);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

fn now_str() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    crate::format::clock(now)
}

fn log(shared: &Arc<Mutex<Shared>>, level: LogLevel, msg: impl Into<String>) {
    if let Ok(mut s) = shared.lock() {
        s.log.push_back(LogEntry {
            time: now_str(),
            level,
            message: msg.into(),
        });
        while s.log.len() > 400 {
            s.log.pop_front();
        }
    }
}

fn set_err(shared: &Arc<Mutex<Shared>>, msg: impl Into<String>) {
    let msg = msg.into();
    if let Ok(mut s) = shared.lock() {
        s.conn = Conn::Error;
        s.error = Some(msg.clone());
        s.rev += 1;
    }
    log(shared, LogLevel::Error, msg);
}

fn run(cfg: InstanceCfg, password: String, rx: Receiver<Cmd>, shared: Arc<Mutex<Shared>>) {
    let mut client: Option<Box<dyn crate::backends::Backend>> = None;
    let mut next_poll = Instant::now();
    let poll_ms = cfg.poll_ms.clamp(500, 60_000);

    // Un solo intento al arrancar: qBittorrent banea la IP tras varios logins
    // fallidos, así que nunca se reintenta automáticamente.
    let attempt = |shared: &Arc<Mutex<Shared>>, cfg: &InstanceCfg, password: &str| {
        if let Ok(mut s) = shared.lock() {
            s.conn = Conn::Connecting;
            s.rev += 1;
        }
        let built = crate::backends::build(cfg, password).and_then(|mut c| {
            c.login()?;
            let (ver, api) = c.client_version();
            Ok((c, ver, api))
        });
        match built {
            Ok((mut c, ver, api)) => {
                log(
                    shared,
                    LogLevel::Info,
                    format!("Conectado a {} — {} {}", c.base(), cfg.kind.short(), ver),
                );
                // Primera foto completa antes de dar la conexión por buena.
                let mut snap = Snapshot::default();
                snap.version = ver;
                snap.api_version = api;
                let first = c.poll(&mut snap);
                if let Err(e) = first {
                    set_err(shared, format!("{} — {e}", cfg.base_url));
                    return None;
                }
                if let Ok(mut s) = shared.lock() {
                    s.conn = Conn::Online;
                    s.error = None;
                    s.rev += 1;
                    s.snap = Arc::new(snap);
                }
                Some(c)
            }
            Err(e) => {
                let msg = if e.contains("incorrectos") {
                    format!(
                        "{} — usuario o contraseña incorrectos. No se reintenta para no \
                         bloquear la IP.",
                        cfg.base_url
                    )
                } else {
                    format!("{} — {e}", cfg.base_url)
                };
                set_err(shared, msg);
                None
            }
        }
    };

    // Primer intento (solo si hay credenciales que se hayan podido descifrar).
    if crate::secrets::is_empty(&cfg.password) && !cfg.username.is_empty() && password.is_empty() {
        set_err(
            &shared,
            format!(
                "{} — no se pudo descifrar la contraseña guardada; vuelve a escribirla en Ajustes",
                cfg.base_url
            ),
        );
    } else {
        client = attempt(&shared, &cfg, &password);
    }

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Cmd::Stop => return,
                Cmd::RefreshNow => next_poll = Instant::now(),
                Cmd::Reconnect => {
                    client = attempt(&shared, &cfg, &password);
                    next_poll = Instant::now();
                }
                Cmd::ClearDetails => {
                    if let Ok(mut s) = shared.lock() {
                        s.details = None;
                        s.details_hash = None;
                    }
                }
                Cmd::LoadDetails(hash) => {
                    if let Some(c) = client.as_mut() {
                        match c.details(&hash) {
                            Ok(d) => {
                                if let Ok(mut s) = shared.lock() {
                                    s.details = Some(Arc::new(d));
                                    s.details_hash = Some(hash);
                                    s.rev += 1;
                                }
                            }
                            Err(e) => log(&shared, LogLevel::Warn, format!("detalles: {e}")),
                        }
                    }
                }
                other => {
                    let Some(c) = client.as_mut() else {
                        log(
                            &shared,
                            LogLevel::Warn,
                            "Sin conexión: pulsa «Reconectar» antes de enviar acciones",
                        );
                        continue;
                    };
                    match c.act(&other) {
                        Ok(()) => {
                            log(&shared, LogLevel::Action, describe(&other));
                            next_poll = Instant::now();
                        }
                        Err(e) => {
                            log(&shared, LogLevel::Error, format!("{} → {}", describe(&other), e));
                            if e.contains("No se puede conectar") || e.contains("Tiempo de espera") {
                                client = None;
                                set_err(&shared, format!("{} — {e}", cfg.base_url));
                            }
                        }
                    }
                }
            }
        }

        // Sondeo. Si falla, se detiene hasta una reconexión manual.
        if let Some(c) = client.as_mut() {
            if Instant::now() >= next_poll {
                let mut snap = shared
                    .lock()
                    .map(|s| (*s.snap).clone())
                    .unwrap_or_default();
                match c.poll(&mut snap) {
                    Ok(()) => {
                        if let Ok(mut s) = shared.lock() {
                            s.snap = Arc::new(snap);
                            s.conn = Conn::Online;
                            s.error = None;
                            s.rev += 1;
                        }
                        next_poll = Instant::now() + Duration::from_millis(poll_ms);
                    }
                    Err(e) => {
                        log(&shared, LogLevel::Error, format!("sync: {e}"));
                        client = None;
                        set_err(
                            &shared,
                            format!("{} — conexión perdida: {e}. Pulsa «Reconectar».", cfg.base_url),
                        );
                    }
                }
            }
        }

        std::thread::sleep(Duration::from_millis(60));
    }
}

fn hashes(v: &[String]) -> String {
    if v.is_empty() {
        "all".to_string()
    } else {
        v.join("|")
    }
}

impl Cmd {
    /// Nombre corto de la acción, para mensajes de «no soportado».
    pub fn what(&self) -> &'static str {
        match self {
            Cmd::Pause(_) => "pausar",
            Cmd::Resume(_) => "reanudar",
            Cmd::Delete { files: true, .. } => "eliminar con archivos",
            Cmd::Delete { .. } => "eliminar",
            Cmd::Recheck(_) => "comprobar",
            Cmd::Reannounce(_) => "reanunciar",
            Cmd::ForceStart { .. } => "forzar inicio",
            Cmd::SeqDownload(_) => "descarga secuencial",
            Cmd::SetCategory { .. } => "categoría",
            Cmd::AddTags { .. } | Cmd::RemoveTags { .. } => "etiquetas",
            Cmd::SetLocation { .. } => "mover de ubicación",
            Cmd::SetLimits { .. } => "límite de velocidad",
            Cmd::SetShareLimits { .. } => "límites de compartición",
            Cmd::Rename { .. } => "renombrar",
            Cmd::Priority { .. } => "prioridad",
            Cmd::AutoManagement { .. } => "gestión automática",
            Cmd::SuperSeeding { .. } => "super seeding",
            Cmd::AddTorrent { .. } => "añadir torrent",
            Cmd::CreateCategory { .. } => "crear categoría",
            Cmd::CreateTags(_) => "crear etiquetas",
            Cmd::GlobalLimits { .. } => "límites globales",
            Cmd::AltMode { .. } => "velocidad alternativa",
            Cmd::LoadDetails(_) | Cmd::ClearDetails => "detalles",
            Cmd::RefreshNow => "refrescar",
            Cmd::Reconnect => "reconectar",
            Cmd::Stop => "parar",
        }
    }
}

fn describe(cmd: &Cmd) -> String {
    match cmd {
        Cmd::Pause(_) => "Pausar".into(),
        Cmd::Resume(_) => "Reanudar".into(),
        Cmd::Delete { files: true, .. } => "Eliminar torrent y archivos".into(),
        Cmd::Delete { .. } => "Eliminar torrent".into(),
        Cmd::Recheck(_) => "Comprobar de nuevo".into(),
        Cmd::Reannounce(_) => "Reanunciar a trackers".into(),
        Cmd::ForceStart { on: true, .. } => "Forzar inicio".into(),
        Cmd::ForceStart { .. } => "Quitar forzado".into(),
        Cmd::SeqDownload(_) => "Descarga secuencial".into(),
        Cmd::SetCategory { category, .. } => format!("Categoría → {category}"),
        Cmd::AddTags { tags, .. } => format!("Etiquetar: {}", tags.join(", ")),
        Cmd::RemoveTags { tags, .. } => format!("Quitar etiquetas: {}", tags.join(", ")),
        Cmd::SetLocation { location, .. } => format!("Mover a {location}"),
        Cmd::SetLimits { .. } => "Cambiar límite de velocidad".into(),
        Cmd::SetShareLimits { .. } => "Límites de compartición".into(),
        Cmd::Rename { .. } => "Renombrar torrent".into(),
        Cmd::Priority { kind, .. } => format!("Prioridad: {kind:?}"),
        Cmd::AutoManagement { on, .. } => {
            if *on { "Activar gestión automática" } else { "Desactivar gestión automática" }.into()
        }
        Cmd::SuperSeeding { on, .. } => {
            if *on { "Activar super seeding" } else { "Desactivar super seeding" }.into()
        }
        Cmd::AddTorrent { .. } => "Añadir torrent".into(),
        Cmd::CreateCategory { name, .. } => format!("Crear categoría {name}"),
        Cmd::CreateTags(_) => "Crear etiquetas".into(),
        Cmd::GlobalLimits { .. } => "Límites globales".into(),
        Cmd::AltMode { .. } => "Velocidad alternativa".into(),
        Cmd::LoadDetails(h) => format!("Detalles {h}"),
        Cmd::RefreshNow => "Refrescar".into(),
        Cmd::Reconnect => "Reconectar".into(),
        Cmd::Stop => "Parar".into(),
        Cmd::ClearDetails => "Cerrar detalles".into(),
    }
}

pub(crate) fn exec_qbt(c: &mut QbtClient, cmd: &Cmd) -> Result<(), String> {
    match cmd {
        Cmd::Pause(h) => c.post_form("torrents/pause", &[("hashes", hashes(h))]),
        Cmd::Resume(h) => c.post_form("torrents/resume", &[("hashes", hashes(h))]),
        Cmd::Delete { hashes: h, files } => c.post_form(
            "torrents/delete",
            &[
                ("hashes", hashes(h)),
                ("deleteFiles", files.to_string()),
            ],
        ),
        Cmd::Recheck(h) => c.post_form("torrents/recheck", &[("hashes", hashes(h))]),
        Cmd::Reannounce(h) => c.post_form("torrents/reannounce", &[("hashes", hashes(h))]),
        Cmd::ForceStart { hashes: h, on } => c.post_form(
            "torrents/setForceStart",
            &[("hashes", hashes(h)), ("value", on.to_string())],
        ),
        Cmd::SeqDownload(h) => {
            c.post_form("torrents/toggleSequentialDownload", &[("hashes", hashes(h))])
        }
        Cmd::SetCategory { hashes: h, category } => c.post_form(
            "torrents/setCategory",
            &[("hashes", hashes(h)), ("category", category.clone())],
        ),
        Cmd::AddTags { hashes: h, tags } => c.post_form(
            "torrents/addTags",
            &[("hashes", hashes(h)), ("tags", tags.join(","))],
        ),
        Cmd::RemoveTags { hashes: h, tags } => c.post_form(
            "torrents/removeTags",
            &[("hashes", hashes(h)), ("tags", tags.join(","))],
        ),
        Cmd::SetLocation { hashes: h, location } => c.post_form(
            "torrents/setLocation",
            &[("hashes", hashes(h)), ("location", location.clone())],
        ),
        Cmd::SetLimits { hashes: h, dl, up } => {
            if let Some(v) = dl {
                c.post_form(
                    "torrents/setDownloadLimit",
                    &[("hashes", hashes(h)), ("limit", v.to_string())],
                )?;
            }
            if let Some(v) = up {
                c.post_form(
                    "torrents/setUploadLimit",
                    &[("hashes", hashes(h)), ("limit", v.to_string())],
                )?;
            }
            Ok(())
        }
        Cmd::SetShareLimits { hashes: h, ratio, seeding_time } => c.post_form(
            "torrents/setShareLimits",
            &[
                ("hashes", hashes(h)),
                ("ratioLimit", format!("{ratio}")),
                ("seedingTimeLimit", seeding_time.to_string()),
            ],
        ),
        Cmd::Rename { hash, name } => c.post_form(
            "torrents/rename",
            &[("hash", hash.clone()), ("name", name.clone())],
        ),
        Cmd::Priority { hashes: h, kind } => {
            let path = match kind {
                Prio::Top => "torrents/topPrio",
                Prio::Up => "torrents/increasePrio",
                Prio::Down => "torrents/decreasePrio",
                Prio::Bottom => "torrents/bottomPrio",
            };
            c.post_form(path, &[("hashes", hashes(h))])
        }
        Cmd::AutoManagement { hashes: h, on } => c.post_form(
            "torrents/setAutoManagement",
            &[("hashes", hashes(h)), ("enable", on.to_string())],
        ),
        Cmd::SuperSeeding { hashes: h, on } => c.post_form(
            "torrents/setSuperSeeding",
            &[("hashes", hashes(h)), ("value", on.to_string())],
        ),
        Cmd::AddTorrent {
            urls,
            file,
            save_path,
            category,
            tags,
            paused,
            sequential,
            skip_checking,
        } => {
            if let Some((name, bytes)) = file {
                c.add_torrent_file(
                    bytes.clone(),
                    name,
                    save_path,
                    category,
                    tags,
                    *paused,
                    *sequential,
                    *skip_checking,
                )
            } else {
                let mut form = vec![
                    ("urls", urls.join("\n")),
                    ("savepath", save_path.clone()),
                    ("category", category.clone()),
                    ("tags", tags.clone()),
                    ("paused", paused.to_string()),
                    ("sequentialDownload", sequential.to_string()),
                    ("firstLastPiecePrio", sequential.to_string()),
                    ("skip_checking", skip_checking.to_string()),
                ];
                if save_path.trim().is_empty() {
                    form.retain(|(k, _)| *k != "savepath");
                }
                c.post_form("torrents/add", &form)
            }
        }
        Cmd::CreateCategory { name, save_path } => c.post_form(
            "torrents/createCategory",
            &[("category", name.clone()), ("savePath", save_path.clone())],
        ),
        Cmd::CreateTags(tags) => c.post_form("torrents/createTags", &[("tags", tags.join(","))]),
        Cmd::GlobalLimits { dl, up } => {
            if let Some(v) = dl {
                c.post_form("transfer/setDownloadLimit", &[("limit", v.to_string())])?;
            }
            if let Some(v) = up {
                c.post_form("transfer/setUploadLimit", &[("limit", v.to_string())])?;
            }
            Ok(())
        }
        Cmd::AltMode { toggle, enable } => {
            if *toggle {
                c.post_form("transfer/toggleSpeedLimitsMode", &[])
            } else {
                let prefs = serde_json::json!({ "use_alt_speed_limits": enable.unwrap_or(false) });
                c.post_json("app/setPreferences", &prefs)
            }
        }
        Cmd::RefreshNow | Cmd::Stop | Cmd::ClearDetails | Cmd::LoadDetails(_) | Cmd::Reconnect => {
            Ok(())
        }
    }
}

/// Rellena los detalles de un torrent (propiedades, trackers, pares y archivos).
pub(crate) fn fetch_details_qbt(c: &mut QbtClient, hash: &str) -> Result<Details, String> {
    let mut d = Details {
        hash: hash.to_string(),
        ..Default::default()
    };
    let h = urlencoding::encode(hash).to_string();

    if let Ok(p) = c.get_json(&format!("torrents/properties?hash={h}")) {
        d.name = p["name"].as_str().unwrap_or("").to_string();
        push_prop(&mut d, "Ruta de guardado", p["save_path"].as_str());
        push_prop(&mut d, "Ruta de contenido", p["content_path"].as_str());
        push_prop(&mut d, "Creado por", p["created_by"].as_str());
        push_prop(&mut d, "Comentario", p["comment"].as_str());
        push_prop_bytes(&mut d, "Tamaño total", p["total_size"].as_u64());
        push_prop_bytes(&mut d, "Descargado", p["total_downloaded"].as_u64());
        push_prop_bytes(&mut d, "Subido", p["total_uploaded"].as_u64());
        push_prop_bytes(&mut d, "Desperdiciado", p["total_wasted"].as_u64());
        push_prop(&mut d, "Ratio", p["share_ratio"].as_str());
        push_prop_bytes(&mut d, "Tamaño de pieza", p["piece_size"].as_u64());
        push_prop_str(
            &mut d,
            "Piezas",
            p["pieces_num"].as_u64().map(|n| {
                format!(
                    "{} de {}",
                    p["pieces_have"].as_u64().unwrap_or(0),
                    n
                )
            }),
        );
        push_prop_num(&mut d, "Conexiones", p["nb_connections"].as_u64());
        push_prop_num(&mut d, "Pares totales", p["peers_total"].as_u64());
        push_prop_num(&mut d, "Semillas", p["seeds_total"].as_u64());
        push_prop_dur(&mut d, "Tiempo activo", p["time_elapsed"].as_i64());
        push_prop_dur(&mut d, "Tiempo sembrando", p["seeding_time"].as_i64());
        push_prop_date(&mut d, "Añadido", p["addition_date"].as_i64());
        push_prop_date(&mut d, "Completado", p["completion_date"].as_i64());
        push_prop_date(&mut d, "Última vez visto", p["last_seen"].as_i64());
        push_prop(&mut d, "Infohash v1", p["infohash_v1"].as_str());
        push_prop(&mut d, "Infohash v2", p["infohash_v2"].as_str());
        push_prop_speed(&mut d, "Límite de bajada", p["dl_limit"].as_u64());
        push_prop_speed(&mut d, "Límite de subida", p["up_limit"].as_u64());
    }

    if let Ok(t) = c.get_json(&format!("torrents/trackers?hash={h}")) {
        if let Some(arr) = t.as_array() {
            for tr in arr {
                if tr["tier"].as_u64() == Some(0) {
                    continue; // entradas *** [DHT], [PeX], [LSD]
                }
                d.trackers.push(Tracker {
                    url: tr["url"].as_str().unwrap_or("").to_string(),
                    status: tr["status"].as_u64().unwrap_or(0) as u32,
                    message: tr["msg"].as_str().unwrap_or("").to_string(),
                    peers: tr["num_peers"].as_u64().unwrap_or(0) as u32,
                    seeds: tr["num_seeds"].as_u64().unwrap_or(0) as u32,
                    leechs: tr["num_leeches"].as_u64().unwrap_or(0) as u32,
                    downloaded: tr["num_downloaded"].as_u64().unwrap_or(0),
                    tier: tr["tier"].as_u64().unwrap_or(0) as u32,
                });
            }
        }
    }

    if let Ok(f) = c.get_json(&format!("torrents/files?hash={h}")) {
        if let Some(arr) = f.as_array() {
            for (i, fe) in arr.iter().enumerate() {
                d.files.push(FileEntry {
                    index: fe["index"].as_u64().unwrap_or(i as u64) as u32,
                    name: fe["name"].as_str().unwrap_or("").to_string(),
                    size: fe["size"].as_u64().unwrap_or(0),
                    progress: fe["progress"].as_f64().unwrap_or(0.0),
                    priority: fe["priority"].as_u64().unwrap_or(1) as u32,
                });
            }
        }
    }

    if let Ok(p) = c.get_json(&format!("sync/torrentPeers?hash={h}")) {
        if let Some(obj) = p["peers"].as_object() {
            for (addr, pv) in obj {
                d.peers.push(Peer {
                    ip: addr.clone(),
                    client: pv["client"].as_str().unwrap_or("").to_string(),
                    progress: pv["progress"].as_f64().unwrap_or(0.0),
                    dl: pv["dl_speed"].as_u64().unwrap_or(0),
                    up: pv["up_speed"].as_u64().unwrap_or(0),
                    flags: pv["flags"].as_str().unwrap_or("").to_string(),
                    country: pv["country"].as_str().unwrap_or("").to_string(),
                    connection: pv["connection"].as_str().unwrap_or("").to_string(),
                });
            }
            d.peers.sort_by(|a, b| b.up.cmp(&a.up));
        }
    }

    d.fetched = Some(Instant::now());
    Ok(d)
}

fn push_prop(d: &mut Details, key: &str, v: Option<&str>) {
    if let Some(v) = v {
        if !v.is_empty() {
            d.properties.push((key.to_string(), v.to_string()));
        }
    }
}

fn push_prop_bytes(d: &mut Details, key: &str, v: Option<u64>) {
    if let Some(v) = v {
        if v > 0 {
            d.properties
                .push((key.to_string(), crate::format::bytes(v)));
        }
    }
}

fn push_prop_str(d: &mut Details, key: &str, v: Option<String>) {
    if let Some(v) = v {
        if !v.is_empty() {
            d.properties.push((key.to_string(), v));
        }
    }
}

fn push_prop_num(d: &mut Details, key: &str, v: Option<u64>) {
    if let Some(v) = v {
        if v > 0 {
            d.properties.push((key.to_string(), v.to_string()));
        }
    }
}

fn push_prop_speed(d: &mut Details, key: &str, v: Option<u64>) {
    if let Some(v) = v {
        d.properties.push((
            key.to_string(),
            if v == 0 {
                "∞ (sin límite)".to_string()
            } else {
                crate::format::bytes(v)
            },
        ));
    }
}

fn push_prop_date(d: &mut Details, key: &str, v: Option<i64>) {
    if let Some(v) = v {
        if v > 0 {
            d.properties
                .push((key.to_string(), crate::format::date(v)));
        }
    }
}

fn push_prop_dur(d: &mut Details, key: &str, v: Option<i64>) {
    if let Some(v) = v {
        if v > 0 {
            d.properties
                .push((key.to_string(), crate::format::duration(v)));
        }
    }
}
