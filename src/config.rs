//! Configuración persistente: instancias, preferencias de interfaz y rutas.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Cliente de BitTorrent al que se conecta la instancia.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ClientKind {
    #[default]
    Qbittorrent,
    Transmission,
    Deluge,
    Rutorrent,
    Utorrent,
    Synology,
}

impl ClientKind {
    pub const ALL: [ClientKind; 6] = [
        ClientKind::Qbittorrent,
        ClientKind::Transmission,
        ClientKind::Deluge,
        ClientKind::Rutorrent,
        ClientKind::Utorrent,
        ClientKind::Synology,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ClientKind::Qbittorrent => "qBittorrent (WebUI)",
            ClientKind::Transmission => "Transmission (RPC)",
            ClientKind::Deluge => "Deluge (WebUI)",
            ClientKind::Rutorrent => "rTorrent / ruTorrent (XML-RPC)",
            ClientKind::Utorrent => "µTorrent (WebUI)",
            ClientKind::Synology => "Synology Download Station",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            ClientKind::Qbittorrent => "qBittorrent",
            ClientKind::Transmission => "Transmission",
            ClientKind::Deluge => "Deluge",
            ClientKind::Rutorrent => "rTorrent",
            ClientKind::Utorrent => "µTorrent",
            ClientKind::Synology => "Synology DS",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ClientKind::Qbittorrent => "qbittorrent",
            ClientKind::Transmission => "transmission",
            ClientKind::Deluge => "deluge",
            ClientKind::Rutorrent => "rutorrent",
            ClientKind::Utorrent => "utorrent",
            ClientKind::Synology => "synology",
        }
    }

    /// URL típica con el puerto por defecto de cada WebUI/RPC.
    pub fn default_url(self) -> &'static str {
        match self {
            ClientKind::Qbittorrent => "http://127.0.0.1:8080",
            ClientKind::Transmission => "http://127.0.0.1:9091",
            ClientKind::Deluge => "http://127.0.0.1:8112",
            ClientKind::Rutorrent => "http://127.0.0.1:80/rutorrent",
            ClientKind::Utorrent => "http://127.0.0.1:8080/gui",
            ClientKind::Synology => "http://127.0.0.1:5000",
        }
    }

    /// Pista que se muestra bajo el campo URL.
    pub fn url_hint(self) -> &'static str {
        match self {
            ClientKind::Qbittorrent => "Acepta subrutas tras un proxy inverso, p. ej. https://nas.local/qbt/",
            ClientKind::Transmission => "Base de la Web/RPC de Transmission; se usa <url>/transmission/rpc",
            ClientKind::Deluge => "URL de la WebUI de Deluge; el RPC es <url>/json",
            ClientKind::Rutorrent => "URL de ruTorrent o de rTorrent; el XML-RPC es <url>/RPC2",
            ClientKind::Utorrent => "URL de la WebUI de µTorrent, p. ej. http://host:8080/gui",
            ClientKind::Synology => "URL del DSM; se usa <url>/webapi (Download Station)",
        }
    }

    /// ¿Usa usuario y contraseña?
    pub fn wants_credentials(self) -> bool {
        !matches!(self, ClientKind::Rutorrent)
    }

    /// Etiqueta del campo «usuario» según el cliente (Synology usa «cuenta»).
    pub fn user_label(self) -> &'static str {
        match self {
            ClientKind::Synology => "Cuenta DSM",
            _ => "Usuario",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InstanceCfg {
    #[serde(default)]
    pub kind: ClientKind,
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub username: String,
    #[serde(default)]
    pub password: String, // cifrada (dpapi:... / obfs:...)
    #[serde(default)]
    pub insecure_tls: bool,
    #[serde(default)]
    pub proxy_user: String,
    #[serde(default)]
    pub proxy_pass: String,
    #[serde(default = "default_poll")]
    pub poll_ms: u64,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub hidden_columns: Vec<String>,
    #[serde(default)]
    pub sort: Option<(String, bool)>,
    /// Anchos de columna fijados por el usuario: (clave, píxeles).
    #[serde(default)]
    pub widths: Vec<(String, f32)>,
    /// Ruta a un certificado PEM propio (raíz de confianza adicional) para TLS.
    #[serde(default)]
    pub cert_pem: String,
}

fn default_true() -> bool {
    true
}

fn default_poll() -> u64 {
    1500
}

impl Default for InstanceCfg {
    fn default() -> Self {
        Self {
            kind: ClientKind::Qbittorrent,
            id: String::new(),
            name: String::new(),
            base_url: "http://127.0.0.1:8080".into(),
            username: "admin".into(),
            password: String::new(),
            insecure_tls: false,
            proxy_user: String::new(),
            proxy_pass: String::new(),
            poll_ms: 1500,
            columns: Vec::new(),
            hidden_columns: Vec::new(),
            sort: None,
            widths: Vec::new(),
            cert_pem: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

/// Estilo de los iconos de la interfaz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IconStyle {
    /// PNG originales, a todo color.
    #[default]
    Color,
    /// Silueta monocroma teñida con el color de acento.
    Mono,
    /// Silueta con halo de neón.
    Neon,
    /// Colores suavizados (pastel).
    Pastel,
}

impl IconStyle {
    pub const ALL: [IconStyle; 4] = [
        IconStyle::Color,
        IconStyle::Mono,
        IconStyle::Neon,
        IconStyle::Pastel,
    ];
    pub fn label(self) -> &'static str {
        match self {
            IconStyle::Color => "Colorido",
            IconStyle::Mono => "Monocromo",
            IconStyle::Neon => "Neón",
            IconStyle::Pastel => "Pastel",
        }
    }
}

/// Estilo de la barra de progreso de cada fila.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProgressStyle {
    /// Con relieve (brillo arriba, sombra abajo).
    #[default]
    Relief,
    /// Plano, sin bordes.
    Flat,
    /// Segmentos separados.
    Blocks,
    /// Franjas diagonales.
    Striped,
    /// Halo luminoso.
    Neon,
    /// Línea fina.
    Slim,
}

impl ProgressStyle {
    pub const ALL: [ProgressStyle; 6] = [
        ProgressStyle::Relief,
        ProgressStyle::Flat,
        ProgressStyle::Blocks,
        ProgressStyle::Striped,
        ProgressStyle::Neon,
        ProgressStyle::Slim,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ProgressStyle::Relief => "Relieve",
            ProgressStyle::Flat => "Plano",
            ProgressStyle::Blocks => "Bloques",
            ProgressStyle::Striped => "Rayado",
            ProgressStyle::Neon => "Neón",
            ProgressStyle::Slim => "Fina",
        }
    }
}

/// Estilo de la minibarra de velocidad en las columnas Bajada/Subida.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpeedBarStyle {
    /// Sin barra, solo la cifra.
    #[default]
    Off,
    /// Relleno de fondo detrás de la cifra.
    Fill,
    /// Subrayado fino al pie de la celda.
    Underline,
    /// Barra vertical pegada al borde derecho.
    Side,
}

impl SpeedBarStyle {
    pub const ALL: [SpeedBarStyle; 4] = [
        SpeedBarStyle::Off,
        SpeedBarStyle::Fill,
        SpeedBarStyle::Underline,
        SpeedBarStyle::Side,
    ];
    pub fn label(self) -> &'static str {
        match self {
            SpeedBarStyle::Off => "Desactivada",
            SpeedBarStyle::Fill => "Fondo",
            SpeedBarStyle::Underline => "Subrayado",
            SpeedBarStyle::Side => "Lateral",
        }
    }
}

/// Estilo del mini gráfico de velocidad de la barra de estado.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GraphStyle {
    #[default]
    Line,
    Area,
    Bars,
}

impl GraphStyle {
    pub const ALL: [GraphStyle; 3] = [GraphStyle::Line, GraphStyle::Area, GraphStyle::Bars];
    pub fn label(self) -> &'static str {
        match self {
            GraphStyle::Line => "Líneas",
            GraphStyle::Area => "Área",
            GraphStyle::Bars => "Barras",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiCfg {
    pub theme: ThemeMode,
    pub accent: String,
    pub font: String,
    pub font_size: f32,
    pub compact: bool,
    #[serde(default)]
    pub show_graph: bool,
    #[serde(default = "default_true")]
    pub show_state_icons: bool,
    #[serde(default)]
    pub details_open: bool,
    #[serde(default)]
    pub window: Option<(f32, f32)>,
    /// Alto del panel de detalles que ha fijado el usuario.
    #[serde(default = "default_details_h")]
    pub details_h: f32,
    /// Al cerrar la ventana, seguir en la bandeja del sistema.
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    /// Arrancar oculto en la bandeja.
    #[serde(default)]
    pub start_minimized: bool,
    /// Aviso del sistema al terminar una descarga.
    #[serde(default = "default_true")]
    pub notify_on_finish: bool,
    /// Ajustar el ancho de las columnas al tamaño de la ventana.
    #[serde(default = "default_true")]
    pub auto_fit_columns: bool,
    #[serde(default)]
    pub icon_style: IconStyle,
    #[serde(default)]
    pub progress_style: ProgressStyle,
    #[serde(default)]
    pub speed_bar_style: SpeedBarStyle,
    #[serde(default)]
    pub graph_style: GraphStyle,
}

fn default_details_h() -> f32 {
    250.0
}

impl Default for UiCfg {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            accent: "blue".into(),
            font: "Segoe UI".into(),
            font_size: 13.0,
            compact: false,
            show_graph: true,
            show_state_icons: true,
            details_open: false,
            window: None,
            details_h: 250.0,
            close_to_tray: true,
            start_minimized: false,
            notify_on_finish: true,
            auto_fit_columns: true,
            icon_style: IconStyle::Color,
            progress_style: ProgressStyle::Relief,
            speed_bar_style: SpeedBarStyle::Off,
            graph_style: GraphStyle::Line,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub instances: Vec<InstanceCfg>,
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub ui: UiCfg,
    /// Repositorio de GitHub (usuario/proyecto) para buscar actualizaciones.
    #[serde(default)]
    pub update_repo: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            instances: Vec::new(),
            active: None,
            ui: UiCfg::default(),
            update_repo: String::new(),
        }
    }
}

/// ¿Se puede escribir en `dir`? Se comprueba creándolo y escribiendo un archivo de
/// prueba: es la única forma fiable de detectar carpetas de solo lectura.
fn writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".escritura-test");
    match std::fs::write(&probe, b"1") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Directorio de datos.
///
/// Prioridad: `TORRENTIO_DATA_DIR` → junto al ejecutable si es portable **y se
/// puede escribir** → `%APPDATA%\Torrentio`.
///
/// Antes se asumía que la carpeta del ejecutable era escribible. Si no lo era
/// (ZIP abierto sin extraer, carpeta protegida) o si el exe se ejecutaba desde
/// una extracción temporal del ZIP, los ajustes se perdían en silencio.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = env_override() {
        return dir;
    }
    let mut cache = RESOLVED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = cache.clone() {
        return p;
    }
    let resolved = resolve_data_dir();
    *cache = Some(resolved.clone());
    resolved
}

fn env_override() -> Option<PathBuf> {
    let v = std::env::var_os("TORRENTIO_DATA_DIR")?;
    let p = PathBuf::from(v);
    (!p.as_os_str().is_empty()).then_some(p)
}

fn under_temp(dir: &Path) -> bool {
    let t = std::env::temp_dir();
    // Comparación sin distinguir mayúsculas (Windows) y normalizando separadores.
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .to_ascii_lowercase()
    };
    norm(dir).starts_with(&norm(&t))
}

fn resolve_data_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()));

    let portable_flag = std::env::args().any(|a| a == "--portable");
    let portable_marker = exe_dir
        .as_ref()
        .map(|d| d.join("portable.txt").exists())
        .unwrap_or(false);

    if (portable_flag || portable_marker) && exe_dir.is_some() {
        let dir = exe_dir.unwrap();
        // Ejecutado desde una carpeta temporal (ZIP sin extraer): ahí no se
        // guarda nada, cada arranque tendría una carpeta distinta.
        let temp = under_temp(&dir);
        if !temp {
            let candidate = dir.join("config");
            if writable(&candidate) {
                return candidate;
            }
        }
    }

    if let Some(cd) = dirs::config_dir() {
        let p = cd.join("Torrentio");
        if !writable(&p) {
            // Último recurso: carpeta del usuario, siempre escribible.
            if let Some(home) = dirs::home_dir() {
                return home.join(".torrentio");
            }
        }
        return p;
    }
    PathBuf::from(".")
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn log_path() -> PathBuf {
    data_dir().join("torrentio.log")
}

/// ¿Es el directorio de datos el del ejecutable (modo portable)?
pub fn is_portable() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .map(|d| data_dir() == d.join("config"))
        .unwrap_or(false)
}

use std::sync::Mutex;

/// Carpeta resuelta una sola vez por ejecución.
static RESOLVED: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Avisos del arranque (archivo corrupto, carpeta no escribible…) que la interfaz
/// enseña una sola vez.
static STARTUP_WARNINGS: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn take_warnings() -> Vec<String> {
    let mut g = STARTUP_WARNINGS.lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *g)
}

impl Config {
    pub fn load() -> Self {
        Self::load_with_warnings().0
    }

    /// Carga la configuración y devuelve los problemas encontrados (archivo
    /// ilegible, versión corrupta…) para poder enseñarlos en la interfaz en vez de
    /// arrancar en silencio con valores por defecto.
    pub fn load_with_warnings() -> (Self, Vec<String>) {
        let mut warnings = Vec::new();
        let path = config_path();
        match std::fs::read_to_string(&path) {
            // Un BOM al principio (lo mete PowerShell y algunos editores) rompe
            // serde_json y parecía «configuración corrupta»: se descarta.
            Ok(text) => match serde_json::from_str::<Config>(text.trim_start_matches('\u{feff}')) {
                Ok(c) => (c, warnings),
                Err(e) => {
                    let bad = path.with_file_name("config.json.roto");
                    let moved = std::fs::rename(&path, &bad).is_ok();
                    warnings.push(format!(
                        "El archivo de ajustes no se pudo leer ({e}). {}",
                        if moved {
                            format!("Se ha guardado como {} y se empieza de cero.", bad.display())
                        } else {
                            "Se empieza de cero.".to_string()
                        }
                    ));
                    if let Ok(mut g) = STARTUP_WARNINGS.lock() {
                        g.push(warnings[0].clone());
                    }
                    (Config::default(), warnings)
                }
            },
            Err(_) => (Config::default(), warnings),
        }
    }

    /// Guarda y **verifica** releyendo el archivo. Devuelve el error en lugar de
    /// tragárselo: sin esto, un fallo de permisos parece «no guarda».
    pub fn save(&self) -> Result<(), String> {
        let dir = data_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
        let path = dir.join("config.json");
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| format!("no se pudo serializar la configuración: {e}"))?;

        // Copia de seguridad del anterior antes de sustituirlo: si algo sale mal,
        // el usuario no pierde sus instancias.
        if path.exists() {
            let _ = std::fs::copy(&path, dir.join("config.json.bak"));
        }
        let tmp = dir.join("config.json.tmp");
        std::fs::write(&tmp, &text)
            .map_err(|e| format!("no se pudo escribir {}: {e}", tmp.display()))?;

        if std::fs::rename(&tmp, &path).is_err() {
            // El rename puede fallar si algo tiene el archivo abierto (antivirus,
            // indexador). Copiar el contenido sí suele funcionar.
            std::fs::copy(&tmp, &path)
                .map_err(|e| format!("no se pudo guardar {}: {e}", path.display()))?;
            let _ = std::fs::remove_file(&tmp);
        }

        // Verificación real: que lo que hay en disco se pueda leer y conserve las
        // instancias que acabamos de guardar.
        let back = std::fs::read_to_string(&path)
            .map_err(|e| format!("no se pudo releer {}: {e}", path.display()))?;
        match serde_json::from_str::<Config>(&back) {
            Ok(c) if c.instances.len() == self.instances.len() => Ok(()),
            Ok(c) => Err(format!(
                "se guardaron {} instancias pero el archivo tiene {}",
                self.instances.len(),
                c.instances.len()
            )),
            Err(e) => Err(format!(
                "el archivo guardado no se puede releer: {e}"
            )),
        }
    }

    pub fn active_instance(&self) -> Option<&InstanceCfg> {
        let id = self.active.as_ref()?;
        self.instances.iter().find(|i| &i.id == id)
    }

    pub fn instance(&self, id: &str) -> Option<&InstanceCfg> {
        self.instances.iter().find(|i| i.id == id)
    }

    pub fn instance_mut(&mut self, id: &str) -> Option<&mut InstanceCfg> {
        self.instances.iter_mut().find(|i| i.id == id)
    }
}

/// Genera un id corto y estable para una instancia nueva.
pub fn new_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}", n & 0xffff_ffff)
}

/// Información del archivo de configuración para mostrarla en Ajustes.
pub struct FileInfo {
    pub path: PathBuf,
    pub exists: bool,
    pub size: u64,
    pub modified: Option<String>,
}

pub fn file_info() -> FileInfo {
    let path = config_path();
    let md = std::fs::metadata(&path).ok();
    FileInfo {
        path: path.clone(),
        exists: md.is_some(),
        size: md.as_ref().map(|m| m.len()).unwrap_or(0),
        modified: md
            .and_then(|m| m.modified().ok())
            .map(|t| {
                let secs = t
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                format!("{} {}", crate::format::date(secs as i64), crate::format::clock(secs as i64))
            }),
    }
}

#[cfg(test)]
mod borde_tests {
    use super::*;

    #[test]
    fn tolera_bom_y_espacios_al_principio() {
        let json = serde_json::to_string(&Config::default()).unwrap();
        let con_bom = format!("\u{feff}{json}");
        let parsed: Config =
            serde_json::from_str(con_bom.trim_start_matches('\u{feff}')).expect("con BOM");
        assert!(parsed.instances.is_empty());
        // Sin quitar el BOM, serde falla: por eso el archivado como .roto.
        assert!(serde_json::from_str::<Config>(&con_bom).is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut c = Config::default();
        c.instances.push(InstanceCfg {
            id: "a".into(),
            name: "Casa".into(),
            ..Default::default()
        });
        let s = serde_json::to_string(&c).unwrap();
        let back: Config = serde_json::from_str(&s).unwrap();
        assert_eq!(back.instances.len(), 1);
        assert_eq!(back.instances[0].base_url, "http://127.0.0.1:8080");
    }

    #[test]
    fn guarda_y_relee_en_disco() {
        let dir = std::env::temp_dir().join("torrentio-cfg-test");
        let _ = std::fs::remove_dir_all(&dir);
        unsafe { std::env::set_var("TORRENTIO_DATA_DIR", &dir) };

        let mut c = Config::default();
        c.instances.push(InstanceCfg {
            id: "x".into(),
            name: "Casa".into(),
            base_url: "http://192.168.1.50:8080".into(),
            username: "admin".into(),
            ..Default::default()
        });
        c.ui.font_size = 15.0;
        c.save().expect("guardar");
        assert!(dir.join("config.json").exists());

        let (back, warns) = Config::load_with_warnings();
        assert!(warns.is_empty());
        assert_eq!(back.instances.len(), 1);
        assert_eq!(back.instances[0].base_url, "http://192.168.1.50:8080");
        assert_eq!(back.ui.font_size, 15.0);

        // Un archivo corrupto no debe borrar la configuración buena sin avisar.
        std::fs::write(dir.join("config.json"), "{ esto no es json").unwrap();
        let (def, warns) = Config::load_with_warnings();
        assert!(def.instances.is_empty());
        assert_eq!(warns.len(), 1);
        assert!(dir.join("config.json.roto").exists());

        unsafe { std::env::remove_var("TORRENTIO_DATA_DIR") };
        let _ = std::fs::remove_dir_all(&dir);
    }
}
