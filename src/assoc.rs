//! Asociación de archivos `.torrent` y enlaces `magnet:` con Torrentio.
//!
//! Todo se escribe en `HKEY_CURRENT_USER`: no requiere administrador y solo
//! afecta al usuario actual. En Windows 10/11 el usuario puede haber fijado otra
//! aplicación en «Aplicaciones predeterminadas»; eso manda sobre el registro, por
//! eso `status()` lo detecta y la interfaz avisa.

pub const PROG_TORRENT: &str = "Torrentio.torrent";
pub const PROG_MAGNET: &str = "Torrentio.magnet";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Torrent,
    Magnet,
}

impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Torrent => ".torrent",
            Kind::Magnet => "magnet",
        }
    }

    pub fn prog_id(self) -> &'static str {
        match self {
            Kind::Torrent => PROG_TORRENT,
            Kind::Magnet => PROG_MAGNET,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AssocStatus {
    /// La plataforma soporta asociaciones (solo Windows, de momento).
    pub supported: bool,
    pub torrent: bool,
    pub magnet: bool,
    /// ProgId que Windows tiene fijado para el usuario, si existe (manda sobre el registro).
    pub torrent_user_choice: Option<String>,
    pub magnet_user_choice: Option<String>,
    /// Ruta del ejecutable con la que se ha registrado.
    pub exe: String,
}

impl AssocStatus {
    /// `true` si Windows tiene fijada otra aplicación que anula la asociación.
    pub fn torrent_blocked_by(&self) -> Option<&str> {
        match &self.torrent_user_choice {
            Some(p) if p != PROG_TORRENT && !p.is_empty() => Some(p.as_str()),
            _ => None,
        }
    }

    pub fn magnet_blocked_by(&self) -> Option<&str> {
        match &self.magnet_user_choice {
            Some(p) if p != PROG_MAGNET && !p.is_empty() => Some(p.as_str()),
            _ => None,
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::{AssocStatus, Kind};
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
    };
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn open(path: &str, write: bool) -> Option<HKEY> {
        let w = wide(path);
        let mut h: HKEY = std::ptr::null_mut();
        // SAFETY: punteros válidos durante la llamada; la clave se cierra por el llamante.
        let rc = unsafe {
            RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w.as_ptr(),
            0,
            std::ptr::null(),
            0,
            if write { KEY_WRITE } else { KEY_READ },
            std::ptr::null(),
                &mut h,
                std::ptr::null_mut(),
            )
        };
        if rc == 0 { Some(h) } else { None }
    }

    /// Escribe un valor de cadena. `name` vacío = valor predeterminado.
    pub fn set_str(path: &str, name: &str, data: &str) -> Result<(), String> {
        unsafe {
            let h = open(path, true).ok_or_else(|| format!("no se pudo crear {path}"))?;
            let name_w = wide(name);
            let data_w = wide(data);
            let rc = RegSetValueExW(
                h,
                name_w.as_ptr(),
                0,
                REG_SZ,
                data_w.as_ptr() as *const u8,
                (data_w.len() * 2) as u32,
            );
            RegCloseKey(h);
            if rc == 0 {
                Ok(())
            } else {
                Err(format!("RegSetValueExW({path}\\{name}) = {rc}"))
            }
        }
    }

    pub fn get_str(path: &str, name: &str) -> Option<String> {
        unsafe {
            let w = wide(path);
            let mut h: HKEY = std::ptr::null_mut();
            let rc = RegOpenKeyExW(HKEY_CURRENT_USER, w.as_ptr(), 0, KEY_READ, &mut h);
            if rc != 0 {
                return None;
            }
            let name_w = wide(name);
            let mut buf = [0u16; 1024];
            let mut len = (buf.len() * 2) as u32;
            let mut ty = 0u32;
            let rc = RegQueryValueExW(
                h,
                name_w.as_ptr(),
                std::ptr::null(),
                &mut ty,
                buf.as_mut_ptr() as *mut u8,
                &mut len,
            );
            RegCloseKey(h);
            if rc != 0 || (rc == ERROR_FILE_NOT_FOUND) {
                return None;
            }
            let chars = (len as usize / 2).min(buf.len());
            let end = buf[..chars]
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(chars);
            Some(String::from_utf16_lossy(&buf[..end]))
        }
    }

    fn delete_tree(path: &str) {
        unsafe {
            let w = wide(path);
            RegDeleteTreeW(HKEY_CURRENT_USER, w.as_ptr());
        }
    }

    fn exe_path() -> String {
        std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    }

    fn notify_shell() {
        unsafe {
            SHChangeNotify(
                SHCNE_ASSOCCHANGED as i32,
                SHCNF_IDLIST,
                std::ptr::null::<c_void>(),
                std::ptr::null::<c_void>(),
            );
        }
    }

    /// Registra ProgId, icono, comando de apertura y la entrada en «Abrir con» y en
    /// la lista de aplicaciones predeterminadas.
    pub fn associate(kind: Kind) -> Result<(), String> {
        let exe = exe_path();
        if exe.is_empty() {
            return Err("no se pudo obtener la ruta del ejecutable".into());
        }
        let command = format!("\"{exe}\" \"%1\"");
        let icon = format!("\"{exe}\",0");
        let prog = kind.prog_id();

        // La clase del ProgId.
        match kind {
            Kind::Torrent => {
                set_str(&format!("Software\\Classes\\{prog}"), "", "Archivo torrent")?;
                set_str(
                    &format!("Software\\Classes\\{prog}"),
                    "Content Type",
                    "application/x-bittorrent",
                )?;
                set_str(
                    &format!("Software\\Classes\\{prog}"),
                    "FriendlyTypeName",
                    "Archivo torrent",
                )?;
            }
            Kind::Magnet => {
                set_str(&format!("Software\\Classes\\{prog}"), "", "URL:Enlace magnet")?;
                set_str(&format!("Software\\Classes\\{prog}"), "URL Protocol", "")?;
            }
        }
        set_str(&format!("Software\\Classes\\{prog}\\DefaultIcon"), "", &icon)?;
        set_str(
            &format!("Software\\Classes\\{prog}\\shell\\open\\command"),
            "",
            &command,
        )?;

        // El punto de entrada: extensión o protocolo.
        match kind {
            Kind::Torrent => {
                set_str("Software\\Classes\\.torrent", "", prog)?;
                set_str(
                    "Software\\Classes\\.torrent",
                    "Content Type",
                    "application/x-bittorrent",
                )?;
            }
            Kind::Magnet => {
                set_str("Software\\Classes\\magnet", "", prog)?;
                set_str("Software\\Classes\\magnet", "URL Protocol", "")?;
            }
        }

        // Entrada en «Abrir con…».
        let app = "Software\\Classes\\Applications\\torrentio.exe";
        set_str(app, "FriendlyAppName", "Torrentio")?;
        set_str(&format!("{app}\\DefaultIcon"), "", &icon)?;
        set_str(&format!("{app}\\shell\\open\\command"), "", &command)?;
        match kind {
            Kind::Torrent => set_str(&format!("{app}\\SupportedTypes"), ".torrent", "")?,
            Kind::Magnet => set_str(&format!("{app}\\SupportedTypes"), "magnet", "")?,
        }

        // Capacidades: así aparece en Aplicaciones predeterminadas de Windows.
        let caps = "Software\\Torrentio\\Capabilities";
        set_str(caps, "ApplicationName", "Torrentio")?;
        set_str(
            caps,
            "ApplicationDescription",
            "Cliente de escritorio para qBittorrent",
        )?;
        set_str(
            &format!("{caps}\\FileAssociations"),
            ".torrent",
            super::PROG_TORRENT,
        )?;
        set_str(
            &format!("{caps}\\UrlAssociations"),
            "magnet",
            super::PROG_MAGNET,
        )?;
        set_str(
            "Software\\RegisteredApplications",
            "Torrentio",
            "Software\\Torrentio\\Capabilities",
        )?;

        notify_shell();
        Ok(())
    }

    /// Deshace lo que escribió `associate`, sin tocar nada más del usuario.
    pub fn remove(kind: Kind) -> Result<(), String> {
        match kind {
            Kind::Torrent => {
                if get_str("Software\\Classes\\.torrent", "").as_deref() == Some(super::PROG_TORRENT)
                {
                    delete_tree("Software\\Classes\\.torrent");
                }
            }
            Kind::Magnet => {
                if get_str("Software\\Classes\\magnet", "").as_deref() == Some(super::PROG_MAGNET) {
                    delete_tree("Software\\Classes\\magnet");
                }
            }
        }
        delete_tree(&format!("Software\\Classes\\{}", kind.prog_id()));
        delete_tree("Software\\Classes\\Applications\\torrentio.exe");
        delete_tree("Software\\Torrentio");
        unsafe {
            let h = open("Software\\RegisteredApplications", true);
            if let Some(h) = h {
                let name = wide("Torrentio");
                windows_sys::Win32::System::Registry::RegDeleteValueW(h, name.as_ptr());
                RegCloseKey(h);
            }
        }
        notify_shell();
        Ok(())
    }

    pub fn status() -> AssocStatus {
        AssocStatus {
            supported: true,
            torrent: get_str("Software\\Classes\\.torrent", "").as_deref()
                == Some(super::PROG_TORRENT),
            magnet: get_str("Software\\Classes\\magnet", "").as_deref()
                == Some(super::PROG_MAGNET),
            torrent_user_choice: get_str(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.torrent\\UserChoice",
                "ProgId",
            ),
            magnet_user_choice: get_str(
                "Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\magnet\\UserChoice",
                "ProgId",
            ),
            exe: exe_path(),
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{AssocStatus, Kind};

    pub fn associate(_kind: Kind) -> Result<(), String> {
        Err("las asociaciones de archivos solo están disponibles en Windows".into())
    }

    pub fn remove(_kind: Kind) -> Result<(), String> {
        Err("las asociaciones de archivos solo están disponibles en Windows".into())
    }

    pub fn status() -> AssocStatus {
        AssocStatus::default()
    }
}

pub use imp::{associate, remove, status};

/// Abre la pantalla de aplicaciones predeterminadas de Windows.
pub fn open_default_apps() -> Result<(), String> {
    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", "start", "", "ms-settings:defaultapps"]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("no se pudo abrir Ajustes de Windows: {e}"))
    }
    #[cfg(not(windows))]
    {
        Err("solo Windows".into())
    }
}

/// ¿El argumento de línea de comandos es algo que sabemos abrir?
pub fn classify(arg: &str) -> Option<Kind> {
    let a = arg.trim().trim_matches('"');
    if a.is_empty() {
        return None;
    }
    if a.to_ascii_lowercase().ends_with(".torrent") {
        return Some(Kind::Torrent);
    }
    if a.to_ascii_lowercase().starts_with("magnet:") {
        return Some(Kind::Magnet);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clasifica_argumentos() {
        assert_eq!(
            classify(r#""C:\Users\Carlos\Descargas\Debian.torrent""#),
            Some(Kind::Torrent)
        );
        assert_eq!(classify("/tmp/x.TORRENT"), Some(Kind::Torrent));
        assert_eq!(
            classify("magnet:?xt=urn:btih:abc&dn=Foo"),
            Some(Kind::Magnet)
        );
        assert_eq!(classify("--flag"), None);
        assert_eq!(classify(""), None);
    }

    #[test]
    fn en_linux_no_hay_soporte() {
        let st = status();
        if cfg!(not(windows)) {
            assert!(!st.supported);
            assert!(associate(Kind::Torrent).is_err());
        }
    }
}
