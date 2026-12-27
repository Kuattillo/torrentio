//! Cifrado de credenciales en reposo.
//!
//! Windows: DPAPI (`CryptProtectData`), ligado al usuario y la máquina.
//! Otros sistemas: XOR con clave derivada del equipo + base64 (ofuscación, no
//! seguridad real; el objetivo es no guardar texto plano en el JSON).

use base64::Engine;

const DPAPI: &str = "dpapi:";
const OBFS: &str = "obfs:";

pub fn seal(plain: &str) -> String {
    if plain.is_empty() {
        return String::new();
    }
    #[cfg(windows)]
    {
        if let Some(enc) = windows::protect(plain) {
            return format!("{}{}", DPAPI, b64e(&enc));
        }
    }
    format!("{}{}", OBFS, b64e(&obfuscate(plain.as_bytes())))
}

pub fn open(stored: &str) -> String {
    if stored.is_empty() {
        return String::new();
    }
    if let Some(rest) = stored.strip_prefix(DPAPI) {
        if let Some(raw) = b64d(rest) {
            #[cfg(windows)]
            {
                if let Some(plain) = windows::unprotect(&raw) {
                    return plain;
                }
            }
            #[cfg(not(windows))]
            let _ = raw;
            return String::new();
        }
        return String::new();
    }
    if let Some(rest) = stored.strip_prefix(OBFS) {
        if let Some(raw) = b64d(rest) {
            return String::from_utf8_lossy(&obfuscate(&raw)).to_string();
        }
    }
    // Compatibilidad: valores antiguos en claro.
    stored.to_string()
}

pub fn is_empty(stored: &str) -> bool {
    stored.is_empty()
}

fn key() -> Vec<u8> {
    let mut k = Vec::new();
    k.extend_from_slice(b"torrentio-v1");
    if let Ok(n) = std::env::var("COMPUTERNAME") {
        k.extend_from_slice(n.as_bytes());
    }
    if let Ok(n) = std::env::var("USERNAME").or_else(|_| std::env::var("USER")) {
        k.extend_from_slice(n.as_bytes());
    }
    k
}

fn obfuscate(data: &[u8]) -> Vec<u8> {
    let k = key();
    data.iter()
        .enumerate()
        .map(|(i, b)| b ^ k[i % k.len()])
        .collect()
}

fn b64e(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

fn b64d(s: &str) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD.decode(s).ok()
}

#[cfg(windows)]
mod windows {
    use std::ptr;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CryptProtectData, CryptUnprotectData,
    };

    pub fn protect(plain: &str) -> Option<Vec<u8>> {
        let mut input = CRYPT_INTEGER_BLOB {
            cbData: plain.len() as u32,
            pbData: plain.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &mut input,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                0,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return None;
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
        };
        unsafe {
            LocalFree(output.pbData as *mut core::ffi::c_void);
        }
        Some(bytes)
    }

    pub fn unprotect(data: &[u8]) -> Option<String> {
        let mut input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &mut input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                0,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return None;
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
        };
        unsafe {
            LocalFree(output.pbData as *mut core::ffi::c_void);
        }
        String::from_utf8(bytes).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obfuscation_roundtrip() {
        let stored = seal("contraseña con ñ y espacios");
        assert!(stored.starts_with(OBFS) || stored.starts_with(DPAPI));
        assert_ne!(stored, "contraseña con ñ y espacios");
        assert_eq!(open(&stored), "contraseña con ñ y espacios");
    }

    #[test]
    fn empty_is_empty() {
        assert_eq!(seal(""), "");
        assert_eq!(open(""), "");
    }
}
