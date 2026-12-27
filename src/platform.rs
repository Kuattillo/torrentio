//! Accesos nativos: portapapeles y notificaciones del sistema.

/// Texto del portapapeles (solo Windows; en otros sistemas no hay lectura sin
/// dependencias externas).
pub fn clipboard_text() -> Option<String> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::DataExchange::{
            CloseClipboard, GetClipboardData, OpenClipboard,
        };
        use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
        use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};

        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT as u32);
        let mut out = None;
        if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 && len < 1_000_000 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                out = Some(String::from_utf16_lossy(slice));
                GlobalUnlock(handle);
            }
        }
        CloseClipboard();
        out
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Notificación de escritorio. En Windows usa una notificación *toast* a través
/// de PowerShell (sin dependencias nuevas); en el resto, línea de registro.
pub fn notify(title: &str, body: &str) {
    #[cfg(windows)]
    {
        use base64::Engine;
        use std::os::windows::process::CommandExt;

        let b64 = |s: &str| base64::engine::general_purpose::STANDARD.encode(s.as_bytes());
        // Título y cuerpo van en base64 para que ningún carácter especial rompa el script.
        let script = format!(
            "$ErrorActionPreference='Stop'; \
             [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime] | Out-Null; \
             $t=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
             $x=$t.GetElementsByTagName('text'); \
             $x.Item(0).AppendChild($t.CreateTextNode([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{t}')))) | Out-Null; \
             $x.Item(1).AppendChild($t.CreateTextNode([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{b}')))) | Out-Null; \
             $n=[Windows.UI.Notifications.ToastNotification]::new($t); \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Torrentio').Show($n)",
            t = b64(title),
            b = b64(body)
        );
        // EncodedCommand espera el script en UTF-16LE en base64.
        let utf16: Vec<u8> = script
            .encode_utf16()
            .flat_map(|c| c.to_le_bytes())
            .collect();
        let enc = base64::engine::general_purpose::STANDARD.encode(utf16);
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-EncodedCommand", &enc])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .spawn();
    }
    #[cfg(not(windows))]
    {
        eprintln!("[notificación] {title}: {body}");
    }
}

/// Diálogo nativo «Abrir» filtrado por `.torrent` (solo Windows).
#[cfg(windows)]
pub fn pick_torrent_file() -> Option<std::path::PathBuf> {
    use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    unsafe {
        // El diálogo común necesita COM; si ya estaba inicializado, falla sin daño.
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let mut buf = [0u16; 1024];
        let filter: Vec<u16> = "Archivos torrent (*.torrent)\0*.torrent\0Todos los archivos (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
        if GetOpenFileNameW(&mut ofn) == 0 {
            return None;
        }
        let len = buf.iter().position(|c| *c == 0).unwrap_or(0);
        if len == 0 {
            return None;
        }
        Some(std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    }
}

#[cfg(not(windows))]
pub fn pick_torrent_file() -> Option<std::path::PathBuf> {
    None
}
