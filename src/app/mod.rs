//! Interfaz principal: estado de la aplicación y paneles base.

mod dialogs;
mod details;
mod sidebar;
mod table;
mod wizard;

use crate::config::{new_id, Config, InstanceCfg, ThemeMode};
use crate::icons::Icons;
use crate::model::Torrent;
use crate::theme::Palette;
use crate::worker::{Cmd, Conn, SnapshotView, Worker};
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Ui};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- filtros

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusFilter {
    All,
    Downloading,
    Seeding,
    Completed,
    Stopped,
    Active,
    Inactive,
    Stalled,
    StalledDl,
    StalledUp,
    Checking,
    Moving,
    Queued,
    Errored,
}

impl StatusFilter {
    pub const ALL: [StatusFilter; 14] = [
        StatusFilter::All,
        StatusFilter::Downloading,
        StatusFilter::Seeding,
        StatusFilter::Completed,
        StatusFilter::Stopped,
        StatusFilter::Active,
        StatusFilter::Inactive,
        StatusFilter::Stalled,
        StatusFilter::StalledDl,
        StatusFilter::StalledUp,
        StatusFilter::Checking,
        StatusFilter::Moving,
        StatusFilter::Queued,
        StatusFilter::Errored,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            StatusFilter::All => "Todos",
            StatusFilter::Downloading => "Descargando",
            StatusFilter::Seeding => "Sembrando",
            StatusFilter::Completed => "Completados",
            StatusFilter::Stopped => "Detenidos",
            StatusFilter::Active => "Activos",
            StatusFilter::Inactive => "Inactivos",
            StatusFilter::Stalled => "Estancados",
            StatusFilter::StalledDl => "Estancados (bajada)",
            StatusFilter::StalledUp => "Estancados (subida)",
            StatusFilter::Checking => "Comprobando",
            StatusFilter::Moving => "Moviendo",
            StatusFilter::Queued => "En cola",
            StatusFilter::Errored => "Con errores",
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            StatusFilter::All => "all",
            StatusFilter::Downloading => "down",
            StatusFilter::Seeding => "up",
            StatusFilter::Completed => "check",
            StatusFilter::Stopped => "stop",
            StatusFilter::Active => "active",
            StatusFilter::Inactive => "inactive",
            StatusFilter::Stalled => "stalled",
            StatusFilter::StalledDl => "stalled",
            StatusFilter::StalledUp => "stalled",
            StatusFilter::Checking => "recheck",
            StatusFilter::Moving => "moving",
            StatusFilter::Queued => "queued",
            StatusFilter::Errored => "error",
        }
    }

    pub fn sub(&self) -> bool {
        matches!(
            self,
            StatusFilter::StalledDl | StatusFilter::StalledUp | StatusFilter::Queued
        )
    }

    pub fn matches(&self, t: &Torrent) -> bool {
        match self {
            StatusFilter::All => true,
            StatusFilter::Downloading => t.state.is_downloading() && !t.state.is_paused(),
            StatusFilter::Seeding => t.state.is_seeding(),
            StatusFilter::Completed => t.progress >= 1.0,
            StatusFilter::Stopped => t.state.is_paused(),
            StatusFilter::Active => {
                (t.dlspeed > 0 || t.upspeed > 0)
                    && !t.state.is_paused()
                    && !t.state.is_error()
            }
            StatusFilter::Inactive => {
                t.dlspeed == 0 && t.upspeed == 0 && !t.state.is_paused() && !t.state.is_error()
            }
            StatusFilter::Stalled => t.state.is_stalled(),
            StatusFilter::StalledDl => t.state == crate::model::TState::StalledDl,
            StatusFilter::StalledUp => t.state == crate::model::TState::StalledUp,
            StatusFilter::Checking => t.state.is_checking(),
            StatusFilter::Moving => t.state == crate::model::TState::Moving,
            StatusFilter::Queued => t.state.is_queued(),
            StatusFilter::Errored => t.state.is_error(),
        }
    }
}

pub struct Filters {
    pub status: StatusFilter,
    pub cat: Option<String>,
    pub tag: Option<String>,
    pub trk: Option<String>,
    pub query: String,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            status: StatusFilter::All,
            cat: None,
            tag: None,
            trk: None,
            query: String::new(),
        }
    }
}

impl Filters {
    pub fn matches(&self, t: &Torrent) -> bool {
        if !self.status.matches(t) {
            return false;
        }
        if let Some(c) = &self.cat {
            let tc = if t.category.is_empty() {
                "Sin categoría"
            } else {
                t.category.as_str()
            };
            if tc != c {
                return false;
            }
        }
        if let Some(g) = &self.tag {
            if !t.tags.iter().any(|x| x == g) {
                return false;
            }
        }
        if let Some(tr) = &self.trk {
            if tr != "** [DHT] **" && tracker_host(&t.tracker) != *tr {
                return false;
            }
        }
        if !self.query.trim().is_empty() {
            let q = self.query.trim();
            if !crate::format::fuzzy_match(q, &t.name)
                && !crate::format::fuzzy_match(q, &t.category)
                && !t.tags.iter().any(|x| crate::format::fuzzy_match(q, x))
            {
                return false;
            }
        }
        true
    }
}

// ---------------------------------------------------------------- columnas

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Col {
    Name,
    /// Logo del tracker activo (con insignia de letra si no hay logo).
    Logos,
    Size,
    Progress,
    Status,
    Seeds,
    Down,
    Up,
    Eta,
    Ratio,
    Category,
    Tags,
    Added,
}

impl Col {
    pub const ALL: [Col; 13] = [
        Col::Name,
        Col::Logos,
        Col::Size,
        Col::Progress,
        Col::Status,
        Col::Seeds,
        Col::Down,
        Col::Up,
        Col::Eta,
        Col::Ratio,
        Col::Category,
        Col::Tags,
        Col::Added,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Col::Name => "Nombre",
            Col::Logos => "Tracker",
            Col::Size => "Tamaño",
            Col::Progress => "Progreso",
            Col::Status => "Estado",
            Col::Seeds => "Semillas",
            Col::Down => "Bajada",
            Col::Up => "Subida",
            Col::Eta => "ETA",
            Col::Ratio => "Ratio",
            Col::Category => "Categoría",
            Col::Tags => "Etiquetas",
            Col::Added => "Añadido",
        }
    }

    /// Anchos por defecto pensados para que **todas** las columnas visibles quepan
    /// en una ventana de 1200 px (antes sumaban más que el ancho útil y la barra
    /// horizontal salía siempre).
    pub fn default_width(&self) -> f32 {
        match self {
            Col::Name => 0.0, // automático: ocupa lo que sobre (hasta que el usuario lo fije)
            Col::Logos => 32.0,
            Col::Size => 70.0,
            Col::Progress => 150.0,
            Col::Status => 108.0,
            Col::Seeds => 62.0,
            Col::Down => 62.0,
            Col::Up => 62.0,
            Col::Eta => 50.0,
            Col::Ratio => 44.0,
            Col::Category => 78.0,
            Col::Tags => 72.0,
            Col::Added => 100.0,
        }
    }

    pub fn numeric(&self) -> bool {
        matches!(
            self,
            Col::Size | Col::Seeds | Col::Down | Col::Up | Col::Eta | Col::Ratio
        )
    }

    /// Ancho demasiado pequeño para el contenido más largo.
    pub fn min_width(&self) -> f32 {
        match self {
            Col::Name => 120.0,
            Col::Progress => 72.0,
            Col::Status => 70.0,
            Col::Logos => 26.0,
            _ => 44.0,
        }
    }

    pub fn key(&self) -> &'static str {
        match self {
            Col::Name => "name",
            Col::Logos => "logo",
            Col::Size => "size",
            Col::Progress => "progress",
            Col::Status => "status",
            Col::Seeds => "seeds",
            Col::Down => "down",
            Col::Up => "up",
            Col::Eta => "eta",
            Col::Ratio => "ratio",
            Col::Category => "category",
            Col::Tags => "tags",
            Col::Added => "added",
        }
    }

    pub fn from_key(k: &str) -> Option<Col> {
        Col::ALL.iter().copied().find(|c| c.key() == k)
    }
}

pub struct Columns {
    pub order: Vec<Col>,
    pub hidden: HashSet<Col>,
    pub widths: HashMap<Col, f32>,
}

impl Default for Columns {
    fn default() -> Self {
        let mut widths = HashMap::new();
        for c in Col::ALL {
            // Name queda sin entrada: se calcula solo hasta que el usuario lo arrastre.
            if c != Col::Name {
                widths.insert(c, c.default_width());
            }
        }
        // Etiquetas y Añadido arrancan ocultas: así el juego por defecto cabe sin
        // barra horizontal. Se activan en el menú de columnas.
        let mut hidden = HashSet::new();
        hidden.insert(Col::Tags);
        hidden.insert(Col::Added);
        Self {
            order: Col::ALL.to_vec(),
            hidden,
            widths,
        }
    }
}

impl Columns {
    pub fn from_cfg(order: &[String], hidden: &[String], widths: &[(String, f32)]) -> Self {
        let mut s = Self::default();
        for (k, w) in widths {
            if let Some(c) = Col::from_key(k) {
                s.widths.insert(c, w.clamp(c.min_width(), 900.0));
            }
        }
        if !order.is_empty() {
            let mut o: Vec<Col> = order.iter().filter_map(|k| Col::from_key(k)).collect();
            for c in Col::ALL {
                if !o.contains(&c) {
                    o.push(c);
                }
            }
            s.order = o;
        }
        for h in hidden {
            if let Some(c) = Col::from_key(h) {
                s.hidden.insert(c);
            }
        }
        s
    }

    pub fn visible(&self) -> Vec<Col> {
        self.order
            .iter()
            .copied()
            .filter(|c| !self.hidden.contains(c))
            .collect()
    }

    pub fn width(&self, c: Col) -> f32 {
        *self.widths.get(&c).unwrap_or(&c.default_width())
    }
}

// ---------------------------------------------------------------- formularios

#[derive(Default)]
pub struct AddForm {
    pub open: bool,
    pub urls: String,
    /// Archivos .torrent cargados (arrastrados o elegidos a mano): nombre y bytes.
    pub files: Vec<(String, Vec<u8>)>,
    pub file_path: String,
    pub save_path: String,
    pub category: String,
    pub tags: String,
    pub paused: bool,
    pub sequential: bool,
    pub skip_checking: bool,
}

/// Estado del asistente de primera ejecución.
pub struct WizardState {
    pub step: usize,
    pub kind: crate::config::ClientKind,
    pub name: String,
    pub url: String,
    pub user: String,
    pub pass: String,
    pub insecure: bool,
    pub testing: bool,
    pub test: Arc<Mutex<Option<Result<String, String>>>>,
}

impl WizardState {
    pub fn new() -> Self {
        let kind = crate::config::ClientKind::Qbittorrent;
        Self {
            step: 0,
            kind,
            name: "Mi qBittorrent".into(),
            url: kind.default_url().into(),
            user: "admin".into(),
            pass: String::new(),
            insecure: false,
            testing: false,
            test: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_kind(&mut self, kind: crate::config::ClientKind) {
        // Si la URL seguía siendo la predeterminada del cliente anterior, se cambia
        // por la del nuevo; si el usuario escribió la suya, se respeta.
        if self.url.trim().is_empty() || self.url == self.kind.default_url() {
            self.url = kind.default_url().into();
        }
        if self.name == format!("Mi {}", self.kind.short()) || self.name.trim().is_empty() {
            self.name = format!("Mi {}", kind.short());
        }
        self.kind = kind;
        self.user = if kind.wants_credentials() { "admin".into() } else { String::new() };
        *self.test.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

impl Default for WizardState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone)]
pub struct EditInstance {
    pub kind: crate::config::ClientKind,
    pub cert_pem: String,
    pub id: String,
    pub name: String,
    pub url: String,
    pub user: String,
    pub pass: String,
    pub insecure: bool,
    pub proxy_user: String,
    pub proxy_pass: String,
    pub poll_ms: u64,
}

impl EditInstance {
    pub fn from_cfg(c: &InstanceCfg) -> Self {
        Self {
            kind: c.kind,
            cert_pem: c.cert_pem.clone(),
            id: c.id.clone(),
            name: c.name.clone(),
            url: c.base_url.clone(),
            user: c.username.clone(),
            pass: crate::secrets::open(&c.password),
            insecure: c.insecure_tls,
            proxy_user: c.proxy_user.clone(),
            proxy_pass: c.proxy_pass.clone(),
            poll_ms: c.poll_ms,
        }
    }
}

pub struct SettingsState {
    pub open: bool,
    /// La ventana ya estaba abierta en el frame anterior (para centrarla al abrir).
    pub was_open: bool,
    /// Hay que centrarla en este frame.
    pub center_pending: bool,
    pub tab: usize,
    pub editing: Option<EditInstance>,
    pub diag: Arc<Mutex<Option<Vec<crate::api::DiagStep>>>>,
    pub diag_running: bool,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            open: false,
            was_open: false,
            center_pending: false,
            tab: 0,
            editing: None,
            diag: Arc::new(Mutex::new(None)),
            diag_running: false,
        }
    }
}

// ---------------------------------------------------------------- app

pub struct TorrentioApp {
    pub(crate) cfg: Config,
    pub(crate) icons: Icons,
    pub(crate) pal: Palette,
    pub(crate) workers: BTreeMap<String, Worker>,
    pub(crate) view: Option<SnapshotView>,
    pub(crate) filters: Filters,
    pub(crate) cols: Columns,
    pub(crate) selected: BTreeSet<String>,
    pub(crate) last_clicked: Option<String>,
    pub(crate) details_open: bool,
    /// Torrent mostrado en el panel de detalles (independiente de la selección).
    pub(crate) details_for: Option<String>,
    pub(crate) details_tab: DetailTab,
    pub(crate) dialogs: dialogs::Dialogs,
    pub(crate) settings: SettingsState,
    pub(crate) add: AddForm,
    pub(crate) toast: Option<(String, Instant, bool)>,
    pub(crate) hist: Vec<(f32, f32)>,
    pub(crate) last_hist: Instant,
    pub(crate) last_details_req: Instant,
    pub(crate) ui_dirty: bool,
    /// Estilo de iconos y acento con los que se cargaron las texturas.
    icon_style_loaded: crate::config::IconStyle,
    accent_loaded: String,
    /// Icono de bandeja (None si la plataforma no lo soporta).
    tray: Option<crate::tray::Tray>,
    /// La ventana está oculta en la bandeja.
    hidden: bool,
    /// El usuario ha pedido salir de verdad (no ocultar).
    quitting: bool,
    /// Asistente de primera ejecución.
    pub(crate) wizard: Option<WizardState>,
    /// Primer frame ya procesado (para el arranque minimizado).
    started: bool,
    /// Torrents ya vistos al 100 % (para avisar solo del cambio).
    completed: std::collections::HashSet<String>,
    completion_seen: bool,
    /// Comprobación de actualizaciones en segundo plano.
    update_slot: Arc<Mutex<Option<Option<crate::update::Release>>>>,
    update_started: bool,
    /// Actualización disponible, si la hay.
    pub(crate) update: Option<crate::update::Release>,
    /// Estado de las asociaciones de archivos (solo Windows).
    assoc: Option<crate::assoc::AssocStatus>,
    /// Mensaje del último intento de asociar/quitar.
    assoc_msg: Option<(String, bool)>,
    /// Resultado del último guardado de configuración.
    last_save: Option<(Instant, Result<(), String>)>,
    last_incoming: Instant,
    last_assoc: Instant,
    /// Vista inyectada por las pruebas: no se sobrescribe con el worker real.
    pub(crate) view_locked: bool,
    /// Desplazamiento horizontal de la tabla en el frame anterior (para que la
    /// cabecera acompañe a las columnas al desplazarse).
    pub(crate) table_scroll_x: f32,
    pub(crate) dragging_col: Option<Col>,
    /// Caja de selección en curso: (inicio, posición actual) en coordenadas de pantalla.
    pub(crate) band: Option<(egui::Pos2, egui::Pos2)>,
    /// Rectángulo visible del listado en el frame anterior (para saber dónde empieza la caja).
    pub(crate) list_rect: egui::Rect,
    /// Secciones de la barra lateral desplegadas: estados, categorías, etiquetas, trackers.
    pub(crate) sidebar_open: [bool; 4],
    pub(crate) tab: TopTab,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DetailTab {
    General,
    Trackers,
    Peers,
    Files,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TopTab {
    Transfers,
    Log,
}

impl TorrentioApp {
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Config) -> Self {
        Self::with_context(&cc.egui_ctx, cfg)
    }

    /// Construye la aplicación sobre un contexto de egui (útil también sin ventana).
    pub fn with_context(ctx: &egui::Context, cfg: Config) -> Self {
        let startup_warnings = crate::config::take_warnings();
        crate::dbg::mark("app: aplicando tema");
        crate::theme::apply(ctx, &cfg.ui);
        crate::dbg::mark("app: cargando iconos");
        let icon_style_loaded_init = cfg.ui.icon_style;
        let accent_loaded_init = cfg.ui.accent.clone();
        let icons = Icons::load_styled(
            ctx,
            cfg.ui.icon_style,
            crate::theme::accent_color(&cfg.ui.accent),
            Palette::from_cfg(&cfg.ui).text,
        );
        crate::dbg::mark("app: iconos cargados");
        let pal = Palette::from_cfg(&cfg.ui);

        let active = cfg.active.clone().or_else(|| cfg.instances.first().map(|i| i.id.clone()));
        let cols = active
            .as_ref()
            .and_then(|id| cfg.instance(id))
            .map(|i| Columns::from_cfg(&i.columns, &i.hidden_columns, &i.widths))
            .unwrap_or_default();

        crate::dbg::mark("app: creando bandeja");
        // TORRENTIO_NO_TRAY=1 prescinde de la bandeja (apoyo para diagnosticar
        // problemas de pintado en equipos concretos).
        let tray = if std::env::var_os("TORRENTIO_NO_TRAY").is_some() {
            None
        } else {
            crate::tray::Tray::new()
        };
        crate::dbg::mark(if tray.is_some() {
            "app: bandeja lista"
        } else {
            "app: bandeja NO disponible"
        });

        let mut app = Self {
            cfg,
            icons,
            pal,
            workers: BTreeMap::new(),
            view: None,
            filters: Filters::default(),
            cols,
            selected: BTreeSet::new(),
            last_clicked: None,
            details_open: false,
            details_for: None,
            details_tab: DetailTab::General,
            dialogs: Default::default(),
            settings: SettingsState::default(),
            add: Default::default(),
            toast: None,
            hist: Vec::new(),
            last_hist: Instant::now(),
            last_details_req: Instant::now(),
            ui_dirty: false,
            icon_style_loaded: icon_style_loaded_init,
            accent_loaded: accent_loaded_init,
            tray,
            hidden: false,
            quitting: false,
            wizard: None,
            started: false,
            completed: Default::default(),
            completion_seen: false,
            update_slot: Arc::new(Mutex::new(None)),
            update_started: false,
            update: None,
            assoc: None,
            assoc_msg: None,
            last_save: None,
            last_incoming: Instant::now() - Duration::from_secs(5),
            last_assoc: Instant::now() - Duration::from_secs(30),
            view_locked: false,
            table_scroll_x: 0.0,
            dragging_col: None,
            band: None,
            list_rect: egui::Rect::NOTHING,
            sidebar_open: [true; 4],
            tab: TopTab::Transfers,
        };

        // Instancia activa
        if app.cfg.active.is_none() {
            app.cfg.active = active;
        }

        // Primera ejecución sin instancias: asistente de configuración.
        if app.cfg.instances.is_empty() {
            app.wizard = Some(WizardState::new());
        }

        for w in startup_warnings {
            app.toast(w, true);
        }
        crate::dbg::mark("app: arrancando workers");
        app.sync_workers();
        crate::dbg::mark(&format!(
            "app: listo ({} worker(s)) — fin de with_context",
            app.workers.len()
        ));
        app
    }

    // ------------------------------------------------------------ estado

    pub(crate) fn active_id(&self) -> Option<String> {
        self.cfg.active.clone()
    }

    pub(crate) fn sync_workers(&mut self) {
        // Arranca los que falten y retira los que ya no existen.
        let ids: Vec<String> = self.cfg.instances.iter().map(|i| i.id.clone()).collect();
        self.workers.retain(|id, _| ids.contains(id));
        for inst in &self.cfg.instances {
            if !self.workers.contains_key(&inst.id) {
                let pass = crate::secrets::open(&inst.password);
                self.workers
                    .insert(inst.id.clone(), Worker::spawn(inst.clone(), pass));
            }
        }
        if let Some(id) = &self.cfg.active {
            if !ids.contains(id) {
                self.cfg.active = ids.first().cloned();
            }
        }
    }

    pub(crate) fn restart_worker(&mut self, id: &str) {
        self.workers.remove(id);
        if let Some(inst) = self.cfg.instance(id).cloned() {
            let pass = crate::secrets::open(&inst.password);
            self.workers.insert(id.to_string(), Worker::spawn(inst, pass));
        }
    }

    pub(crate) fn send(&self, cmd: Cmd) {
        if let Some(id) = &self.cfg.active {
            if let Some(w) = self.workers.get(id) {
                w.send(cmd);
            }
        }
    }

    pub(crate) fn toast(&mut self, msg: impl Into<String>, err: bool) {
        self.toast = Some((msg.into(), Instant::now(), err));
    }

    pub(crate) fn row_height(&self) -> f32 {
        if self.cfg.ui.compact {
            self.cfg.ui.font_size + 14.0
        } else {
            self.cfg.ui.font_size + 21.0
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        self.consume_incoming();
        self.detect_completions();
        self.sync_workers();
        if !self.view_locked {
            self.view = self
                .cfg
                .active
                .as_ref()
                .and_then(|id| self.workers.get(id))
                .map(|w| w.view());
        }

        // Histórico de velocidad global (1 muestra/s, 120 s).
        if self.last_hist.elapsed() >= Duration::from_secs(1) {
            self.last_hist = Instant::now();
            if let Some(v) = &self.view {
                self.hist.push((
                    v.snap.server.dl_info_speed as f32,
                    v.snap.server.up_info_speed as f32,
                ));
                if self.hist.len() > 120 {
                    self.hist.remove(0);
                }
            }
        }

        // Detalles abiertos: refresco cada ~3 s, nunca más de una petición cada 1,5 s.
        if self.details_open {
            if let Some(hash) = self.details_for.clone() {
            let stale = self
                .view
                .as_ref()
                .and_then(|v| v.details.as_ref())
                .map(|d| {
                    d.hash != hash
                        || d.fetched
                            .map(|f| f.elapsed().as_secs() > 3)
                            .unwrap_or(false)
                })
                .unwrap_or(true);
            if stale && self.last_details_req.elapsed().as_millis() > 1500 {
                self.last_details_req = Instant::now();
                self.send(Cmd::LoadDetails(hash));
            }
            }
        }

        // Repintado periódico para que el sondeo se refleje sin interacción.
        ctx.request_repaint_after(Duration::from_millis(400));
    }

    fn poll_test_connection(&mut self, ctx: &egui::Context) {
        if !self.settings.diag_running {
            return;
        }
        let done = self
            .settings
            .diag
            .lock()
            .ok()
            .map(|g| g.is_some())
            .unwrap_or(false);
        if !done {
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        self.settings.diag_running = false;
        let ok = self
            .settings
            .diag
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.iter().all(|x| x.ok)))
            .unwrap_or(false);
        self.toast(
            if ok {
                "Diagnóstico correcto: la WebUI responde".to_string()
            } else {
                "Diagnóstico con fallos: revisa el detalle en Ajustes".to_string()
            },
            !ok,
        );
        ctx.request_repaint();
    }

    // ------------------------------------------------------------ paneles

    fn titlebar(&mut self, ui: &mut Ui) {
        let p = self.pal;
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::hover());
            self.icons.paint_at(ui.painter(), "app", rect);
            ui.add_space(2.0);
            ui.label(
                RichText::new("Torrentio")
                    .size(self.cfg.ui.font_size + 2.0)
                    .strong(),
            );
            ui.label(
                RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .size(self.cfg.ui.font_size - 2.0)
                    .color(p.muted),
            );
            ui.add_space(10.0);

            let instances: Vec<(String, String, Conn)> = self
                .cfg
                .instances
                .iter()
                .map(|i| {
                    let conn = self
                        .workers
                        .get(&i.id)
                        .map(|w| w.view().conn)
                        .unwrap_or(Conn::Disconnected);
                    (i.id.clone(), i.name.clone(), conn)
                })
                .collect();

            for (id, name, conn) in instances {
                let selected = self.cfg.active.as_deref() == Some(id.as_str());
                let dot = match conn {
                    Conn::Online => p.ok,
                    Conn::Connecting => p.warn,
                    Conn::Error => p.danger,
                    Conn::Disconnected => p.muted,
                };
                let btn = egui::Button::new(
                    RichText::new(format!("  {}", name)).color(if selected { p.text } else { p.text_dim }),
                )
                .selected(selected)
                .frame(true);
                let resp = ui.add(btn);
                // Punto de estado
                let cr = resp.rect;
                ui.painter().circle_filled(
                    egui::pos2(cr.left() + 9.0, cr.center().y),
                    3.5,
                    dot,
                );
                if resp.clicked() && !selected {
                    self.cfg.active = Some(id.clone());
                    self.selected.clear();
                    self.filters = Filters::default();
                    self.cols = self
                        .cfg
                        .active_instance()
                        .map(|i| Columns::from_cfg(&i.columns, &i.hidden_columns, &i.widths))
                        .unwrap_or_default();
                    let _ = self.save_cfg();
                }
            }

            if self.cfg.instances.is_empty() {
                ui.label(RichText::new("sin instancias").color(p.muted));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.icon_button(ui, "gear", Some("Ajustes"), false).clicked() {
                    self.settings.open = true;
                    self.settings.tab = 0;
                }
                if self.icon_button(ui, "plus", Some("Añadir instancia"), false).clicked() {
                    self.settings.open = true;
                    self.settings.tab = 0;
                    self.settings.editing = Some(EditInstance {
                        kind: crate::config::ClientKind::Qbittorrent,
                        cert_pem: String::new(),
                        id: new_id(),
                        name: format!("Instancia {}", self.cfg.instances.len() + 1),
                        url: "http://127.0.0.1:8080".into(),
                        user: "admin".into(),
                        pass: String::new(),
                        insecure: false,
                        proxy_user: String::new(),
                        proxy_pass: String::new(),
                        poll_ms: 1500,
                    });
                }
            });
        });
    }

    /// Botón con icono coloreado y texto opcional.
    pub(crate) fn icon_button(
        &self,
        ui: &mut Ui,
        icon: &str,
        text: Option<&str>,
        accent: bool,
    ) -> egui::Response {
        let p = self.pal;
        let img = egui::Image::new((self.icons.tex(icon).unwrap_or_default(), egui::vec2(17.0, 17.0)));
        let mut btn = match text {
            Some(t) => egui::Button::image_and_text(img, RichText::new(t).size(self.cfg.ui.font_size)),
            None => egui::Button::image(img).frame(false),
        };
        btn = btn.min_size(if text.is_some() {
            egui::vec2(0.0, 26.0)
        } else {
            egui::vec2(24.0, 24.0)
        });
        if accent {
            let id = egui::Id::unique(("accentbtn", icon));
            ui.scope(|ui| {
                let mut v = ui.visuals().clone();
                v.widgets.inactive.weak_bg_fill = p.accent.gamma_multiply(0.22);
                v.widgets.inactive.bg_fill = p.accent.gamma_multiply(0.22);
                v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.accent);
                v.widgets.hovered.weak_bg_fill = p.accent.gamma_multiply(0.34);
                v.widgets.hovered.bg_fill = p.accent.gamma_multiply(0.34);
                ui.set_visuals(v);
                ui.push_id(id, |ui| ui.add(btn))
            })
            .inner
            .inner
        } else {
            ui.add(btn)
        }
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let n_sel = self.selected.len();
        let all: Vec<String> = self.selected.iter().cloned().collect();
        let has_inst = self.active_id().is_some();

        ui.horizontal(|ui| {
            if self
                .icon_button(ui, "add", Some("Añadir torrent"), true)
                .on_hover_text("Añadir torrent (magnet, URL o archivo .torrent)")
                .clicked()
            {
                self.add.open = true;
            }
            if self
                .icon_button(ui, "magnet", Some("Enlace"), false)
                .on_hover_text("Añadir desde un enlace magnet")
                .clicked()
            {
                self.add.open = true;
            }

            ui.add_space(4.0);
            ui.separator();

            let enabled = has_inst && n_sel > 0;
            ui.add_enabled_ui(enabled, |ui| {
                if self.icon_button(ui, "play", Some("Reanudar"), false).clicked() {
                    self.send(Cmd::Resume(all.clone()));
                }
                if self.icon_button(ui, "pause", Some("Pausar"), false).clicked() {
                    self.send(Cmd::Pause(all.clone()));
                }
                if self.icon_button(ui, "trash", Some("Eliminar"), false).clicked() {
                    self.dialogs.delete = Some(all.clone());
                }
            });

            ui.separator();
            let cols_btn = self.icon_button(ui, "columns", Some("Columnas"), false);
            egui::Popup::menu(&cols_btn).show(|ui| self.columns_menu(ui));
            if self.icon_button(ui, "refresh", None, false).on_hover_text("Refrescar").clicked() {
                self.send(Cmd::RefreshNow);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let is_dark = self.pal.bg.r() < 128;
                if self
                    .icon_button(ui, if is_dark { "sun" } else { "moon" }, None, false)
                    .on_hover_text("Cambiar tema claro/oscuro")
                    .clicked()
                {
                    self.cfg.ui.theme = if is_dark { ThemeMode::Light } else { ThemeMode::Dark };
                    self.apply_ui();
                }
                if self
                    .icon_button(ui, "type", None, false)
                    .on_hover_text("Fuente y tamaño")
                    .clicked()
                {
                    self.settings.open = true;
                    self.settings.tab = 1;
                }

                let search_w = (ui.available_width() - 120.0).clamp(120.0, 280.0);
                let resp = ui.add_sized(
                    [search_w, 24.0],
                    egui::TextEdit::singleline(&mut self.filters.query)
                        .hint_text("Filtrar torrents…")
                        .margin(Margin::symmetric(8, 4)),
                );
                if resp.changed() {
                    // el filtro se aplica al dibujar
                }
                ui.add_space(2.0);
                self.icons.draw(ui, "search", 15.0);
                let _ = p;
            });
        });
    }

    fn statusbar(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let (dl, up, free, dht, ver, alt, conn, err) = match &self.view {
            Some(v) => (
                v.snap.server.dl_info_speed,
                v.snap.server.up_info_speed,
                v.snap.server.free_space_on_disk,
                v.snap.server.dht_nodes,
                if v.snap.version.is_empty() {
                    "—".to_string()
                } else {
                    v.snap.version.clone()
                },
                v.snap.server.use_alt_speed_limits,
                v.conn,
                v.error.clone(),
            ),
            None => (0, 0, -1, 0, "—".into(), false, Conn::Disconnected, None),
        };

        let total = self.view.as_ref().map(|v| v.snap.torrents.len()).unwrap_or(0);
        let shown = self.visible_count();
        let size: u64 = self
            .view
            .as_ref()
            .map(|v| v.snap.torrents.values().map(|t| t.size).sum())
            .unwrap_or(0);

        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{shown} / {total}")).strong());
            ui.label(RichText::new("torrents").color(p.muted));
            ui.label(RichText::new(crate::format::bytes(size)).color(p.text_dim));
            ui.separator();
            self.icons.draw(ui, "speed_down", 14.0);
            ui.label(RichText::new(crate::format::speed(dl)).color(p.info).strong());
            self.icons.draw(ui, "speed_up", 14.0);
            ui.label(RichText::new(crate::format::speed(up)).color(p.ok).strong());

            // mini gráfico
            if self.cfg.ui.show_graph {
                let w = 130.0_f32.min(ui.available_width() * 0.25);
                if w > 40.0 {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 18.0), Sense::hover());
                    self.sparkline(ui, rect);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match conn {
                    Conn::Online => {
                        ui.label(RichText::new("conectado").color(p.ok));
                    }
                    Conn::Connecting => {
                        ui.label(RichText::new("conectando…").color(p.warn));
                    }
                    Conn::Error => {
                        let msg = err.unwrap_or_else(|| "error".into());
                        let short = if msg.chars().count() > 70 {
                            format!("{}…", msg.chars().take(69).collect::<String>())
                        } else {
                            msg.clone()
                        };
                        ui.label(RichText::new(short).color(p.danger))
                            .on_hover_text(format!(
                                "{msg}\n\nEl cliente no reintenta por su cuenta para no \
                                 bloquear la IP en qBittorrent. Corrige la URL o las \
                                 credenciales y pulsa «Reconectar»."
                            ));
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Reconectar")
                                        .size(self.cfg.ui.font_size - 1.0)
                                        .color(p.accent),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.send(Cmd::Reconnect);
                        }
                    }
                    Conn::Disconnected => {
                        ui.label(RichText::new("desconectado").color(p.muted));
                    }
                }
                ui.label(RichText::new(ver).color(p.muted));
                ui.separator();
                if free >= 0 {
                    self.icons.draw(ui, "disk", 14.0);
                    ui.label(crate::format::bytes(free.max(0) as u64));
                }
                self.icons.draw(ui, "dht", 14.0);
                ui.label(format!("{dht}"));
                ui.separator();
                // velocidad alternativa
                let alt_btn = ui.add(
                    egui::Button::image_and_text(
                        egui::Image::new((
                            self.icons.tex("alt").unwrap_or_default(),
                            egui::vec2(15.0, 15.0),
                        )),
                        RichText::new("Alt").size(self.cfg.ui.font_size - 1.0),
                    )
                    .selected(alt)
                    .frame(false),
                );
                if alt_btn.clicked() {
                    self.send(Cmd::AltMode {
                        toggle: true,
                        enable: None,
                    });
                }
                if ui
                    .add(
                        egui::Button::image_and_text(
                            egui::Image::new((
                                self.icons.tex("limit").unwrap_or_default(),
                                egui::vec2(15.0, 15.0),
                            )),
                            RichText::new("Límites").size(self.cfg.ui.font_size - 1.0),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.dialogs.limits = Some((
                        (self.view.as_ref().map(|v| v.snap.server.dl_rate_limit).unwrap_or(0)
                            / 1024) as i64,
                        (self.view.as_ref().map(|v| v.snap.server.up_rate_limit).unwrap_or(0)
                            / 1024) as i64,
                    ));
                }
            });
        });
    }

    fn sparkline(&self, ui: &Ui, rect: egui::Rect) {
        let p = self.pal;
        let painter = ui.painter_at(rect);
        crate::bars::graph(&painter, rect, &self.hist, &p, self.cfg.ui.graph_style);
    }

    pub(crate) fn ui_style(&self) -> egui::Style {
        crate::theme::style_for(&self.cfg.ui)
    }

    pub(crate) fn apply_ui(&mut self) {
        self.pal = Palette::from_cfg(&self.cfg.ui);
        self.ui_dirty = true;
        let _ = self.save_cfg();
    }

    fn visible_count(&self) -> usize {
        match &self.view {
            Some(v) => v
                .snap
                .torrents
                .values()
                .filter(|t| self.filters.matches(t))
                .count(),
            None => 0,
        }
    }

    /// Aplica el tema en el próximo frame (tras cambiar preferencias).
    /// Reaplica el estilo de egui cuando cambian tema, acento, fuente o densidad.
    /// Comparar paletas no bastaba: al cambiar de tema se repintaban los paneles
    /// con la paleta nueva pero los widgets seguían con los colores anteriores.
    fn theme_dirty(&mut self, ctx: &egui::Context) {
        if self.ui_dirty {
            crate::theme::apply(ctx, &self.cfg.ui);
            self.pal = Palette::from_cfg(&self.cfg.ui);
            // El estilo de iconos se hornea en las texturas: hay que recargarlas.
            if self.icon_style_loaded != self.cfg.ui.icon_style
                || self.accent_loaded != self.cfg.ui.accent
            {
                self.icons = Icons::load_styled(
                    ctx,
                    self.cfg.ui.icon_style,
                    crate::theme::accent_color(&self.cfg.ui.accent),
                    self.pal.text,
                );
                self.icon_style_loaded = self.cfg.ui.icon_style;
                self.accent_loaded = self.cfg.ui.accent.clone();
            }
            self.ui_dirty = false;
        }
    }
}

impl eframe::App for TorrentioApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        crate::dbg::mark_once("ui", "frame: primer ui()");
        let ctx = ui.ctx().clone();
        self.pump_tray(&ctx);
        self.handle_close(&ctx);
        if !self.started {
            self.started = true;
            self.log_graphics(_frame);
            if self.cfg.ui.start_minimized && self.tray.is_some() {
                self.hidden = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            self.start_update_check();
        }
        self.poll_update(&ctx);
        if self.hidden {
            // Sin repintados, los eventos de la bandeja no llegarían a la app.
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
        self.draw(ui);
        crate::dbg::mark_once("ui-end", "frame: primer ui() completado");
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.save_cfg();
    }
}

impl TorrentioApp {
    /// Anota en la traza qué tarjeta y qué versión de OpenGL/DirectX usa la app.
    fn log_graphics(&self, frame: &eframe::Frame) {
        if let Some(gl) = frame.gl() {
            use eframe::glow::HasContext;
            unsafe {
                let get = |name: u32| -> String {
                    gl.get_parameter_string(name).replace(['\n', '\r'], " ")
                };
                let info = format!(
                    "gl: vendor='{}' renderer='{}' version='{}'",
                    get(eframe::glow::VENDOR),
                    get(eframe::glow::RENDERER),
                    get(eframe::glow::VERSION)
                );
                crate::dbg::mark(&info);
            }
        }
        if let Some(rs) = frame.wgpu_render_state() {
            let i = rs.adapter.get_info();
            crate::dbg::mark(&format!(
                "wgpu: {:?} '{}' backend {:?} tipo {:?}",
                i.vendor, i.name, i.backend, i.device_type
            ));
        }
    }


    /// Avisa cuando una descarga llega al 100 %. La primera foto solo rellena el
    /// conjunto de «ya completados» para no disparar avisos de lo que ya estaba.
    fn detect_completions(&mut self) {
        let Some(v) = &self.view else { return };
        let list: Vec<(String, String, f64)> = v
            .snap
            .torrents
            .values()
            .map(|t| (t.hash.clone(), t.name.clone(), t.progress))
            .collect();
        if !self.completion_seen && !list.is_empty() {
            self.completion_seen = true;
            for (h, _, p) in &list {
                if *p >= 1.0 {
                    self.completed.insert(h.clone());
                }
            }
            return;
        }
        for (h, name, p) in list {
            if p >= 1.0 {
                if self.completed.insert(h.clone()) && self.completion_seen && self.cfg.ui.notify_on_finish {
                    let short: String = name.chars().take(90).collect();
                    crate::platform::notify("Descarga completada", &short);
                }
            } else {
                self.completed.remove(&h);
            }
        }
    }

    /// Atajos globales: Ctrl+I añade el magnet del portapapeles; Ctrl+O abre un
    /// `.torrent` con el diálogo nativo.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::I)) {
            match crate::platform::clipboard_text() {
                Some(t) => {
                    let t = t.trim().to_string();
                    if t.starts_with("magnet:") || t.ends_with(".torrent") {
                        self.ingest_arg(&t);
                    } else {
                        self.toast("El portapapeles no contiene un enlace magnet".to_string(), true);
                    }
                }
                None => self.toast("No se pudo leer el portapapeles".to_string(), true),
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
            if let Some(path) = crate::platform::pick_torrent_file() {
                self.ingest_arg(&path.to_string_lossy());
            }
        }
    }

    fn start_update_check(&mut self) {
        if self.update_started || self.cfg.update_repo.trim().is_empty() {
            return;
        }
        self.update_started = true;
        let repo = self.cfg.update_repo.clone();
        let slot = self.update_slot.clone();
        std::thread::spawn(move || {
            let r = crate::update::check(&repo);
            if let Ok(mut g) = slot.lock() {
                *g = Some(match r {
                    Ok(rel) => rel,
                    Err(_) => None,
                });
            }
        });
    }

    fn poll_update(&mut self, ctx: &egui::Context) {
        if self.update.is_some() {
            return;
        }
        let got = self
            .update_slot
            .lock()
            .ok()
            .and_then(|mut g| g.take());
        if let Some(Some(rel)) = got {
            self.toast(
                format!("Hay una versión nueva: v{}", rel.version),
                false,
            );
            self.update = Some(rel);
            ctx.request_repaint();
        }
    }

    /// Recoge `.torrent` y enlaces magnet que llegan por la cola de instancia
    /// única (clic en un archivo, enlace del navegador o segundo lanzamiento).
    fn consume_incoming(&mut self) {
        if self.last_incoming.elapsed() < Duration::from_millis(600) {
            return;
        }
        self.last_incoming = Instant::now();
        for arg in crate::single::poll_incoming() {
            self.ingest_arg(&arg);
        }
    }

    /// Guarda la configuración y, si falla, lo dice en lugar de callarse: un error
    /// de permisos era indistinguible de «no guarda».
    pub(crate) fn save_cfg(&mut self) -> Result<(), String> {
        let r = self.cfg.save();
        self.last_save = Some((Instant::now(), r.clone()));
        if let Err(e) = &r {
            self.toast(format!("No se pudo guardar la configuración: {e}"), true);
        }
        r
    }

    /// Abre una URL en el navegador del sistema.
    pub(crate) fn open_url(&self, url: &str) {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", url])
                .creation_flags(0x0800_0000)
                .spawn();
        }
        #[cfg(not(windows))]
        {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        }
    }

    /// Abre el Explorador en la carpeta de datos.
    pub(crate) fn open_data_dir(&mut self) {
        let dir = crate::config::data_dir();
        let _ = std::fs::create_dir_all(&dir);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("explorer")
                .arg(dir.to_string_lossy().to_string())
                .creation_flags(0x0800_0000)
                .spawn();
        }
        #[cfg(not(windows))]
        {
            let _ = std::process::Command::new("xdg-open")
                .arg(dir)
                .spawn();
        }
    }

    fn ingest_arg(&mut self, arg: &str) {
        use crate::assoc::Kind;
        match crate::assoc::classify(arg) {
            Some(Kind::Torrent) => {
                let path = std::path::PathBuf::from(arg.trim().trim_matches('"'));
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "torrent".into());
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        if !self.add.files.iter().any(|(n, _)| *n == name) {
                            self.add.files.push((name, bytes));
                        }
                        self.add.open = true;
                        self.toast("Torrent recibido — pulsa Añadir".to_string(), false);
                    }
                    Err(e) => self.toast(format!("No se pudo leer {name}: {e}"), true),
                }
            }
            Some(Kind::Magnet) => {
                let magnet = arg.trim().trim_matches('"').to_string();
                if !self.add.urls.contains(&magnet) {
                    if !self.add.urls.is_empty() && !self.add.urls.ends_with('\n') {
                        self.add.urls.push('\n');
                    }
                    self.add.urls.push_str(&magnet);
                }
                self.add.open = true;
                self.toast("Enlace magnet recibido — pulsa Añadir".to_string(), false);
            }
            None => {}
        }
    }

    /// Atiende el icono de la bandeja: clic para mostrar, menú para salir.
    fn pump_tray(&mut self, ctx: &egui::Context) {
        use crate::tray::TrayAction;
        let Some(tray) = self.tray.as_ref() else {
            return;
        };
        match tray.poll() {
            Some(TrayAction::Show) => {
                self.hidden = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            Some(TrayAction::Quit) => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
        }
    }

    /// Cerrar la ventana no cierra la app: se esconde en la bandeja (o se minimiza
    /// en la barra de tareas si no hay bandeja disponible).
    fn handle_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.quitting {
            return;
        }
        if !self.cfg.ui.close_to_tray {
            return; // cierre normal: on_exit guarda la configuración
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        let _ = self.save_cfg();
        if self.tray.is_some() {
            self.hidden = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        } else {
            self.hidden = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
    }

    /// Dibuja un frame completo sobre la `Ui` raíz.
    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // Estilo del frame en la Ui raíz: garantiza que todos los paneles, tablas
        // y etiquetas usen los colores de la paleta activa.
        ui.set_style(self.ui_style());
        self.handle_shortcuts(&ctx);
        self.poll(&ctx);
        self.poll_test_connection(&ctx);

        // Archivos arrastrados a la ventana → se añaden al diálogo (varios a la vez).
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            let mut ok = 0usize;
            let mut bad = 0usize;
            for f in &dropped {
                let path = f.path();
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "torrent".into());
                let is_torrent = name.to_ascii_lowercase().ends_with(".torrent");
                if !is_torrent {
                    bad += 1;
                    continue;
                }
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        self.add.files.push((name, bytes));
                        ok += 1;
                    }
                    Err(e) => {
                        bad += 1;
                        self.toast(format!("No se pudo leer {name}: {e}"), true);
                    }
                }
            }
            if ok > 0 {
                self.add.open = true;
                self.toast(
                    if ok == 1 {
                        "Torrent añadido — revisa las opciones y pulsa Añadir".to_string()
                    } else {
                        format!("{ok} torrents añadidos — pulsa Añadir")
                    },
                    false,
                );
            } else if bad > 0 {
                self.toast("Solo se aceptan archivos .torrent".to_string(), true);
            }
        }

        let p = self.pal;

        egui::Panel::top("titlebar")
            .exact_size(40.0)
            .frame(
                Frame::NONE
                    .fill(p.panel2)
                    .inner_margin(Margin::symmetric(10, 8))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| self.titlebar(ui));

        egui::Panel::top("toolbar")
            .frame(
                Frame::NONE
                    .fill(p.panel)
                    .inner_margin(Margin::symmetric(8, 6))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| self.toolbar(ui));

        egui::Panel::bottom("statusbar")
            .frame(
                Frame::NONE
                    .fill(p.panel2)
                    .inner_margin(Margin::symmetric(10, 5))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| self.statusbar(ui));

        if self.details_open && self.details_for.is_some() {
            // Alto fijo decidido por el usuario: nunca se recalcula al cambiar de
            // torrent (con `resizable` egui ajustaba el panel al contenido nuevo).
            egui::Panel::bottom("details")
                .exact_size(self.cfg.ui.details_h)
                .frame(
                    Frame::NONE
                        .fill(p.panel)
                        .inner_margin(Margin::symmetric(10, 8))
                        .stroke(Stroke::new(1.0, p.border)),
                )
                .show(ui, |ui| self.details_panel(ui));
        }

        egui::Panel::left("filters")
            .resizable(true)
            .default_size(248.0)
            .size_range(190.0..=380.0)
            .frame(
                Frame::NONE
                    .fill(p.panel)
                    .inner_margin(Margin::symmetric(6, 6))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| self.sidebar(ui));

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(p.panel))
            .show(ui, |ui| {
                // pestañas superiores
                ui.horizontal(|ui| {
                    for (tab, label) in [
                        (TopTab::Transfers, "Transferencias"),
                        (TopTab::Log, "Registro"),
                    ] {
                        let sel = self.tab == tab;
                        let resp = ui.add(
                            egui::Button::new(RichText::new(label).color(if sel {
                                p.text
                            } else {
                                p.muted
                            }))
                            .frame(false),
                        );
                        if resp.clicked() {
                            self.tab = tab;
                        }
                        if sel {
                            let r = resp.rect;
                            ui.painter().rect_filled(
                                egui::Rect::from_min_max(
                                    egui::pos2(r.left(), r.bottom() + 1.0),
                                    egui::pos2(r.right(), r.bottom() + 3.0),
                                ),
                                CornerRadius::same(2),
                                p.accent,
                            );
                        }
                    }
                });
                ui.separator();

                match self.tab {
                    TopTab::Transfers => self.table(ui),
                    TopTab::Log => self.log_view(ui),
                }
            });

        // Zona de soltar: aviso mientras se arrastra un archivo sobre la ventana.
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            let full = ui.max_rect();
            let painter = ui.painter();
            painter.rect_filled(full, CornerRadius::ZERO, p.accent.gamma_multiply(0.12));
            painter.rect_stroke(
                full.shrink(4.0),
                CornerRadius::same(10),
                Stroke::new(2.0, p.accent),
                egui::StrokeKind::Inside,
            );
            let text = egui::pos2(full.center().x, full.center().y);
            let galley = painter.layout_no_wrap(
                "Suelta el .torrent para añadirlo".to_string(),
                egui::FontId::new(self.cfg.ui.font_size + 6.0, egui::FontFamily::Proportional),
                p.text,
            );
            let r = egui::Rect::from_center_size(text, galley.size() + egui::vec2(28.0, 18.0));
            painter.rect_filled(r, CornerRadius::same(10), p.panel2);
            painter.rect_stroke(
                r,
                CornerRadius::same(10),
                Stroke::new(1.5, p.accent),
                egui::StrokeKind::Inside,
            );
            painter.galley(
                r.center() - galley.size() / 2.0,
                galley,
                p.text,
            );
        }

        // Diálogos
        self.dialogs_ui(&ctx);

        // Aviso flotante
        if let Some((msg, t, err)) = self.toast.clone() {
            if t.elapsed() < Duration::from_secs(4) {
                let color = if err { p.danger } else { p.ok };
                egui::Area::new(egui::Id::unique("toast"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -46.0))
                    .show(&ctx, |ui| {
                        Frame::NONE
                            .fill(p.panel2)
                            .stroke(Stroke::new(1.0, color))
                            .inner_margin(Margin::symmetric(12, 8))
                            .corner_radius(CornerRadius::same(8))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).color(color));
                            });
                    });
                ctx.request_repaint_after(Duration::from_millis(300));
            } else {
                self.toast = None;
            }
        }
        // El estilo se aplica al final del pase: crearlo a mitad hace que los
        // paneles lo reviertan al estilo que había al empezar el frame.
        self.theme_dirty(&ctx);
    }

    /// Sustituye el estado por uno sintético (solo para pruebas y demos).
    #[doc(hidden)]
    pub fn __test_set_snapshot(&mut self, snap: crate::model::Snapshot, conn: Conn) {
        self.view_locked = true;
        self.view = Some(SnapshotView {
            conn,
            error: None,
            snap: std::sync::Arc::new(snap),
            details: None,
            details_hash: None,
            log: Vec::new(),
        });
    }

    /// Aplica filtros (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_filter(&mut self, status: StatusFilter, cat: Option<&str>, tag: Option<&str>) {
        self.filters.status = status;
        self.filters.cat = cat.map(|s| s.to_string());
        self.filters.tag = tag.map(|s| s.to_string());
    }

    /// Inyecta detalles de un torrent (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_set_details(&mut self, d: crate::model::Details) {
        if let Some(v) = &mut self.view {
            v.details_hash = Some(d.hash.clone());
            v.details = Some(std::sync::Arc::new(d));
        }
    }

    /// Dibuja el menú contextual de una fila (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_row_menu(&mut self, ui: &mut Ui, hash: &str) {
        self.row_menu_items(ui, hash);
    }

    /// Estado del diálogo de añadir (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_add(&self) -> (bool, usize) {
        (self.add.open, self.add.files.len())
    }

    /// Texto de magnet acumulado en el diálogo (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_add_urls(&self) -> String {
        self.add.urls.clone()
    }

    /// (anchos por columna, ancho total) para un ancho disponible dado.
    #[doc(hidden)]
    pub fn __test_widths(&self, avail: f32) -> (Vec<f32>, f32) {
        let cols = self.cols.visible();
        self.resolve_widths(&cols, avail)
    }

    /// Fija el ancho de una columna (solo para pruebas). Arrastrar un separador
    /// desactiva el autoajuste, así que aqui se imita ese efecto.
    #[doc(hidden)]
    pub fn __test_set_width(&mut self, col: Col, w: f32) {
        self.cfg.ui.auto_fit_columns = false;
        self.cols.widths.insert(col, w);
    }

    /// Activa/desactiva el autoajuste de columnas (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_set_auto_fit(&mut self, on: bool) {
        self.cfg.ui.auto_fit_columns = on;
    }

    /// Cambia los estilos visuales (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_styles(
        &mut self,
        icons: crate::config::IconStyle,
        progress: crate::config::ProgressStyle,
        speed: crate::config::SpeedBarStyle,
        graph: crate::config::GraphStyle,
    ) {
        self.cfg.ui.icon_style = icons;
        self.cfg.ui.progress_style = progress;
        self.cfg.ui.speed_bar_style = speed;
        self.cfg.ui.graph_style = graph;
        self.apply_ui();
    }

    /// Rectángulo visible del listado (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_list_rect(&self) -> egui::Rect {
        self.list_rect
    }

    /// Caja de selección en curso (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_band(&self) -> Option<(egui::Pos2, egui::Pos2)> {
        self.band
    }

    /// Hashes seleccionados (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_selected(&self) -> Vec<String> {
        self.selected.iter().cloned().collect()
    }

    /// ¿Está marcado «eliminar también los archivos» al abrir el borrado?
    #[doc(hidden)]
    pub fn __test_delete_files(&self) -> bool {
        self.dialogs.delete_files
    }

    /// Abre el diálogo de borrado como si se pulsara «Eliminar» (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_open_delete(&mut self, hashes: &[&str]) {
        self.dialogs.delete = Some(hashes.iter().map(|h| h.to_string()).collect());
    }

    /// Estado de las secciones de la barra lateral (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_sidebar_open(&self) -> [bool; 4] {
        self.sidebar_open
    }

    /// Nombres de las columnas visibles (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_visible_cols(&self) -> Vec<Col> {
        self.cols.visible()
    }

    /// Ingiere un argumento como si llegara de la cola (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_ingest(&mut self, arg: &str) {
        self.ingest_arg(arg);
    }

    /// Abre el asistente de configuración (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_wizard(&mut self) {
        self.wizard = Some(WizardState::new());
    }

    /// Avanza el asistente a un paso concreto (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_wizard_step(&mut self, step: usize) {
        if let Some(w) = self.wizard.as_mut() {
            w.step = step;
        }
    }

    /// Abre los ajustes en una pestaña concreta (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_settings_tab(&mut self, tab: usize) {
        self.settings.open = true;
        self.settings.tab = tab;
        self.assoc = None;
    }

    /// Fija la selección (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_select(&mut self, hashes: &[&str]) {
        self.selected.clear();
        for h in hashes {
            self.selected.insert((*h).to_string());
        }
    }

    /// Abre un diálogo concreto (solo para pruebas).
    #[doc(hidden)]
    pub fn __test_open(&mut self, what: &str) {
        match what {
            "add" => self.add.open = true,
            "settings" => self.settings.open = true,
            "details" => self.details_open = true,
            "log" => self.tab = TopTab::Log,
            "light" => {
                self.cfg.ui.theme = ThemeMode::Light;
                self.apply_ui();
            }
            "compact" => {
                self.cfg.ui.compact = true;
                self.cfg.ui.font_size = 16.0;
                self.apply_ui();
            }
            _ => {}
        }
    }
}

impl TorrentioApp {
    fn log_view(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let log = self
            .view
            .as_ref()
            .map(|v| v.log.clone())
            .unwrap_or_default();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if log.is_empty() {
                    ui.label(RichText::new("Sin actividad todavía.").color(p.muted));
                }
                for e in &log {
                    let color = match e.level {
                        crate::model::LogLevel::Error => p.danger,
                        crate::model::LogLevel::Warn => p.warn,
                        crate::model::LogLevel::Action => p.accent,
                        crate::model::LogLevel::Info => p.text_dim,
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(&e.time)
                                .monospace()
                                .size(self.cfg.ui.font_size - 2.0)
                                .color(p.muted),
                        );
                        ui.label(
                            RichText::new(&e.message)
                                .size(self.cfg.ui.font_size)
                                .color(color),
                        );
                    });
                }
            });
    }
}

/// Extrae el host de una URL de tracker ("udp://host:1337/announce" → "host").
pub fn tracker_host(url: &str) -> String {
    let s = url.split("://").nth(1).unwrap_or(url);
    s.split('/')
        .next()
        .unwrap_or(s)
        .split(':')
        .next()
        .unwrap_or(s)
        .to_string()
}

/// Abre una carpeta en el explorador del sistema.
pub fn open_in_explorer(path: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer")
            .arg(path.replace('/', "\\"))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

pub fn copy_text(ctx: &egui::Context, text: String) {
    ctx.copy_text(text);
}

pub fn status_color(p: &Palette, state: crate::model::TState) -> Color32 {
    use crate::model::TState::*;
    match state {
        Error | MissingFiles => p.danger,
        Uploading | ForcedUp => p.ok,
        StalledDl | StalledUp => p.warn,
        CheckingDl | CheckingUp | CheckingResume => Color32::from_rgb(192, 132, 252),
        PausedDl | PausedUp => p.muted,
        _ => p.info,
    }
}
