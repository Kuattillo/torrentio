//! Instancia única: si Torrentio ya está abierto, un segundo lanzamiento (al
//! abrir un `.torrent` o un enlace magnet) no abre otra ventana; deja el
//! argumento en una cola que la instancia viva recoge.

use std::path::PathBuf;

fn queue_path() -> PathBuf {
    crate::config::data_dir().join("incoming.txt")
}

/// `true` si esta es la primera instancia (y por tanto la que debe seguir viva).
pub fn claim() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let name: Vec<u16> = "Local\\Torrentio-instancia"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if h.is_null() {
            return true; // si no se puede crear, no bloqueamos el arranque
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return false;
        }
        // No se cierra el handle a propósito: el mutex debe existir mientras el
        // proceso esté vivo (HANDLE es un entero, soltarlo no cierra nada).
        true
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Deja un argumento para la instancia que ya está corriendo.
pub fn forward(arg: &str) -> bool {
    forward_to(&queue_path(), arg)
}

fn forward_to(path: &std::path::Path, arg: &str) -> bool {
    use std::io::Write;
    let arg = arg.trim().trim_matches('"');
    if arg.is_empty() {
        return false;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        return writeln!(f, "{arg}").is_ok();
    }
    false
}

/// Recoge y vacía la cola de argumentos pendientes.
pub fn poll_incoming() -> Vec<String> {
    poll_at(&queue_path())
}

fn poll_at(path: &std::path::Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    // Puede fallar si el otro proceso está escribiendo justo ahora: se reintenta
    // en la siguiente vuelta sin perder la línea.
    if std::fs::remove_file(path).is_err() {
        return Vec::new();
    }
    text.lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_cola_va_y_vuelve() {
        let dir = std::env::temp_dir().join("torrentio-cola-test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("incoming.txt");

        assert!(forward_to(&path, "/tmp/uno.torrent"));
        assert!(forward_to(&path, " \"magnet:?xt=urn:btih:ff\" "));
        let got = poll_at(&path);
        assert_eq!(got, vec!["/tmp/uno.torrent", "magnet:?xt=urn:btih:ff"]);
        assert!(poll_at(&path).is_empty(), "la cola debe vaciarse");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
