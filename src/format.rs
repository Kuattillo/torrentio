//! Formateo de magnitudes, fechas y colores derivados.

use egui::Color32;

pub fn bytes(n: u64) -> String {
    if n == 0 {
        return "0 B".into();
    }
    let units = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1000.0 && i < units.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    let s = if i == 0 {
        format!("{v:.0}")
    } else if v >= 100.0 {
        format!("{v:.0}")
    } else if v >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    };
    format!("{} {}", s.replace('.', ","), units[i])
}

pub fn speed(n: u64) -> String {
    if n == 0 {
        "—".to_string()
    } else {
        format!("{}/s", bytes(n))
    }
}

pub fn limit(n: u64) -> String {
    if n == 0 {
        "∞".to_string()
    } else {
        bytes(n)
    }
}

pub fn eta(secs: i64) -> String {
    if secs < 0 {
        return "—".into();
    }
    if secs >= 86_400 * 100 {
        return "∞".into();
    }
    let s = secs;
    let d = s / 86_400;
    let h = (s % 86_400) / 3600;
    let m = (s % 3600) / 60;
    let sec = s % 60;
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {sec:02}s")
    } else {
        format!("{sec}s")
    }
}

pub fn duration(secs: i64) -> String {
    if secs <= 0 {
        return "—".into();
    }
    eta(secs)
}

pub fn ratio(r: f64) -> String {
    if !r.is_finite() {
        return "∞".into();
    }
    format!("{:.2}", r).replace('.', ",")
}

pub fn pct(p: f64) -> String {
    format!("{:.1}", p * 100.0).replace('.', ",") + " %"
}

/// Fecha local aproximada a partir de epoch (usa la hora del sistema).
pub fn date(ts: i64) -> String {
    if ts <= 0 {
        return "—".into();
    }
    let (y, m, d, hh, mm) = civil_local(ts);
    format!("{d:02}/{m:02}/{y} {hh:02}:{mm:02}")
}

pub fn clock(ts: i64) -> String {
    let (_, _, _, hh, mm, ss) = civil_local_full(ts);
    format!("{hh:02}:{mm:02}:{ss:02}")
}

fn civil_local(ts: i64) -> (i32, u32, u32, u32, u32) {
    let (y, m, d, hh, mm, _) = civil_local_full(ts);
    (y, m, d, hh, mm)
}

/// Convierte epoch → fecha civil con el desfase local del proceso.
fn civil_local_full(ts: i64) -> (i32, u32, u32, u32, u32, u32) {
    // Desfase local en segundos (sin dependencias de TZ).
    let offset = local_offset_secs();
    let t = ts + offset;
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    (
        y,
        m,
        d,
        (secs / 3600) as u32,
        ((secs % 3600) / 60) as u32,
        (secs % 60) as u32,
    )
}

#[cfg(windows)]
fn local_offset_secs() -> i64 {
    // GetTimeZoneInformation: sesgo en minutos, incluida la hora de verano vigente.
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut tz: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    let ret = unsafe { GetTimeZoneInformation(&mut tz) };
    let bias = match ret {
        2 => tz.DaylightBias + tz.StandardBias,
        1 => tz.StandardBias,
        _ => tz.Bias,
    };
    -(bias as i64) * 60
}

#[cfg(not(windows))]
fn local_offset_secs() -> i64 {
    // En Linux/macOS se deduce del entorno; si no hay datos, UTC.
    if let Ok(tz) = std::env::var("TZ_OFFSET") {
        if let Ok(v) = tz.parse::<i64>() {
            return v * 3600;
        }
    }
    0
}

/// Howard Hinnant: days since 1970-01-01 → (year, month, day).
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m, d)
}

/// Color de la barra de progreso: azul (0 %) → cian → verde (100 %).
pub fn progress_color(p: f64) -> Color32 {
    let p = p.clamp(0.0, 1.0);
    let hue = 212.0 - 67.0 * p;
    let (r, g, b) = hsl_to_rgb(hue, 0.74, 0.54);
    Color32::from_rgb(r, g, b)
}

pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Aclara u oscurece un color (factor > 1 aclara).
pub fn shade(c: Color32, factor: f32) -> Color32 {
    let f = |v: u8| -> u8 {
        if factor >= 1.0 {
            let t = (factor - 1.0).min(1.0);
            (v as f32 + (255.0 - v as f32) * t).round() as u8
        } else {
            (v as f32 * factor).round() as u8
        }
    };
    Color32::from_rgba_unmultiplied(f(c.r()), f(c.g()), f(c.b()), c.a())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_bytes() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(1_500_000), "1,50 MB");
        assert_eq!(bytes(12_800_000_000), "12,8 GB");
    }

    #[test]
    fn eta_formats() {
        assert_eq!(eta(-1), "—");
        assert_eq!(eta(8_640_000), "∞");
        assert_eq!(eta(45), "45s");
        assert_eq!(eta(125), "2m 05s");
        assert_eq!(eta(7300), "2h 01m");
    }

    #[test]
    fn progress_ends_green() {
        let c = progress_color(1.0);
        assert!(c.g() > 180 && c.r() < 90, "100% debe ser verde: {c:?}");
        let c0 = progress_color(0.0);
        assert!(c0.b() > 180, "0% debe ser azul: {c0:?}");
    }

    #[test]
    fn dates() {
        assert_eq!(date(0), "—");
        let (y, m, d) = civil_from_days(0);
        assert_eq!((y, m, d), (1970, 1, 1));
    }
}

/// Búsqueda difusa: todas las letras de `needle` aparecen en `hay`, en orden
/// (no necesariamente seguidas). «dv13» casa con «Debian 13.2 netinst».
pub fn fuzzy_match(needle: &str, hay: &str) -> bool {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    let hay = hay.to_lowercase();
    if hay.contains(&needle) {
        return true;
    }
    let mut chars = hay.chars();
    for want in needle.chars() {
        if want == ' ' {
            continue;
        }
        loop {
            match chars.next() {
                Some(c) if c == want => break,
                Some(_) => continue,
                None => return false,
            }
        }
    }
    true
}

#[cfg(test)]
mod fuzzy_tests {
    use super::*;

    #[test]
    fn difusa() {
        assert!(fuzzy_match("deb13", "Debian 13.2 netinst"));
        assert!(!fuzzy_match("dv13", "Debian 13.2 netinst"));
        assert!(fuzzy_match("Debian", "debian 13"));
        assert!(fuzzy_match("", "cualquiera"));
        assert!(!fuzzy_match("xyz", "Debian 13"));
        assert!(fuzzy_match("b 13", "Debian 13.2"));
    }
}
