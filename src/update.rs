//! Comprobación de actualizaciones contra las «releases» de GitHub.
//!
//! No descarga ni sustituye el ejecutable por su cuenta: avisa de que hay una
//! versión nueva y ofrece el enlace. Auto-reemplazarse exige permisos y puede
//! dejar el programa a medias si el antivirus bloquea el archivo en uso.

use serde_json::Value;

/// Compara versiones `x.y.z` (ignora el prefijo `v` y sufijos como `-beta`).
/// Devuelve `true` si `remote` es más nueva que `local`.
pub fn is_newer(remote: &str, local: &str) -> bool {
    let parse = |s: &str| -> Vec<u32> {
        s.trim()
            .trim_start_matches(['v', 'V'])
            .split(['-', '+'])
            .next()
            .unwrap_or("")
            .split('.')
            .map(|p| p.parse::<u32>().unwrap_or(0))
            .collect()
    };
    let r = parse(remote);
    let l = parse(local);
    for i in 0..r.len().max(l.len()) {
        let a = r.get(i).copied().unwrap_or(0);
        let b = l.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

pub struct Release {
    pub version: String,
    pub url: String,
    pub notes: String,
}

/// Consulta `https://api.github.com/repos/<repo>/releases/latest`.
pub fn check(repo: &str) -> Result<Option<Release>, String> {
    let repo = repo.trim().trim_matches('/');
    if repo.is_empty() || !repo.contains('/') {
        return Err("el repositorio debe tener la forma usuario/proyecto".into());
    }
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let http = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent("Torrentio")
        .build()
        .map_err(|e| format!("cliente HTTP: {e}"))?;
    let resp = http
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("consulta: {e}"))?;
    if resp.status().as_u16() == 404 {
        return Ok(None); // sin releases todavía
    }
    if !resp.status().is_success() {
        return Err(format!("GitHub respondió HTTP {}", resp.status().as_u16()));
    }
    let v: Value = resp.json().map_err(|e| format!("respuesta: {e}"))?;
    let tag = v["tag_name"].as_str().unwrap_or("").to_string();
    if tag.is_empty() {
        return Ok(None);
    }
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if !is_newer(&version, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    Ok(Some(Release {
        version,
        url: v["html_url"].as_str().unwrap_or("").to_string(),
        notes: v["body"].as_str().unwrap_or("").to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versiones() {
        assert!(is_newer("0.5.1", "0.5.0"));
        assert!(is_newer("v0.6.0", "0.5.9"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("0.5.0", "0.5.0"));
        assert!(!is_newer("0.4.9", "0.5.0"));
        assert!(!is_newer("0.5.0-beta", "0.5.0"));
        assert!(is_newer("0.5.0", "0.4"));
        assert!(!is_newer("basura", "0.5.0"));
    }

    #[test]
    fn repositorio_invalido() {
        assert!(check("sin-barra").is_err());
        assert!(check("").is_err());
    }
}
