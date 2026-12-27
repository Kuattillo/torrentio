// Generado por tools/fetch_tracker_logos.py — no editar a mano.

/// Logos de tracker embebidos (PNG 32x32).
pub const TRACKER_LOGOS: &[(&str, &[u8])] = &[
    ("bittorrent.com", include_bytes!("../assets/trackers/bittorrent.com.png")),
    ("emu-warez.com", include_bytes!("../assets/trackers/emu-warez.com.png")),
    ("hd-olimpo.club", include_bytes!("../assets/trackers/hd-olimpo.club.png")),
    ("hdzero.org", include_bytes!("../assets/trackers/hdzero.org.png")),
    ("opentracker.net", include_bytes!("../assets/trackers/opentracker.net.png")),
    ("opentrackr.org", include_bytes!("../assets/trackers/opentrackr.org.png")),
    ("puntotorrent.com", include_bytes!("../assets/trackers/puntotorrent.com.png")),
    ("teamos.xyz", include_bytes!("../assets/trackers/teamos.xyz.png")),
    ("torrentland.li", include_bytes!("../assets/trackers/torrentland.li.png")),
    ("xbytesv2.li", include_bytes!("../assets/trackers/xbytesv2.li.png")),
];

/// Busca el logo de un host de tracker. Acepta subdominios:
/// `tracker.hdzero.org` casa con `hdzero.org`.
pub fn bytes(host: &str) -> Option<&'static [u8]> {
    let h = host.trim().trim_start_matches("www.").to_ascii_lowercase();
    if h.is_empty() {
        return None;
    }
    for (name, data) in TRACKER_LOGOS {
        if *name == h {
            return Some(data);
        }
    }
    for (name, data) in TRACKER_LOGOS {
        if h.ends_with(&format!(".{name}")) {
            return Some(data);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encuentra_por_host_y_subdominio() {
        assert!(TRACKER_LOGOS.iter().all(|(_, b)| !b.is_empty()));
        for (name, _) in TRACKER_LOGOS {
            assert!(bytes(name).is_some());
            assert!(bytes(&format!("tracker.{name}")).is_some());
        }
        assert!(bytes("no-existe.example").is_none());
    }
}
