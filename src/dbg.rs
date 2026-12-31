//! Traza de arranque: unas pocas líneas a un archivo para poder diagnosticar
//! bloqueos antes del primer frame (el ejecutable no tiene consola en Windows).
//!
//! Escribe en `%APPDATA%\Torrentio\arranque.log` (o el directorio de datos en
//! uso). Es barato y solo se escribe en hitos, no en cada frame.

use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);
static PATH: OnceLock<std::path::PathBuf> = OnceLock::new();
static START: OnceLock<std::time::Instant> = OnceLock::new();

/// Activa la traza; el archivo anterior se conserva como `.old`.
pub fn enable(extra: &str) {
    let dir = crate::config::data_dir();
    let path = dir.join("arranque.log");
    if let Ok(prev) = std::fs::read(&path) {
        let _ = std::fs::write(dir.join("arranque.log.old"), prev);
    }
    let _ = PATH.set(path.clone());
    let _ = START.set(std::time::Instant::now());
    ENABLED.store(true, Ordering::Relaxed);
    let head = format!(
        "=== Torrentio v{} · {} · {}\n{extra}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = std::fs::write(&path, head);
}

/// Anota un hito. Nunca falla ni entra en pánico.
pub fn mark(msg: &str) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let Some(path) = PATH.get() else { return };
    let ms = START.get().map(|s| s.elapsed().as_millis()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(path) {
        let _ = writeln!(f, "[{ms:>6} ms] {msg}");
        let _ = f.flush();
    }
}

/// Anota un hito solo la primera vez que se llama con esa etiqueta.
pub fn mark_once(tag: &'static str, msg: &str) {
    static SEEN: OnceLock<std::sync::Mutex<std::collections::HashSet<&'static str>>> = OnceLock::new();
    let set = SEEN.get_or_init(|| std::sync::Mutex::new(Default::default()));
    let first = set.lock().map(|mut s| s.insert(tag)).unwrap_or(false);
    if first {
        mark(msg);
    }
}
