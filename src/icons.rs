//! Iconos PNG embebidos y su registro como texturas de egui.

use egui::{ColorImage, Context, TextureHandle, TextureOptions, TextureId};
use std::collections::HashMap;

macro_rules! icon_table {
    ($($name:literal => $file:literal),* $(,)?) => {
        pub const ICON_BYTES: &[(&str, &[u8])] = &[
            $(($name, include_bytes!(concat!("../assets/icons/", $file, ".png")))),*
        ];
    };
}

icon_table! {
    "add" => "add", "magnet" => "magnet", "link" => "link", "play" => "play",
    "pause" => "pause", "stop" => "stop", "trash" => "trash", "columns" => "columns",
    "gear" => "gear", "search" => "search", "sun" => "sun", "moon" => "moon",
    "type" => "type", "refresh" => "refresh", "check" => "check", "recheck" => "recheck",
    "moving" => "moving", "queued" => "queued", "all" => "all", "down" => "down",
    "up" => "up", "active" => "active", "inactive" => "inactive", "stalled" => "stalled",
    "error" => "error", "category" => "category", "tag" => "tag", "tracker" => "tracker",
    "disk" => "disk", "dht" => "dht", "net" => "net", "speed_down" => "speed_down",
    "speed_up" => "speed_up", "folder" => "folder", "copy" => "copy", "force" => "force",
    "seq" => "seq", "limit" => "limit", "alt" => "alt", "server" => "server",
    "key" => "key", "lock" => "lock", "info" => "info", "peers" => "peers",
    "files" => "files", "graph" => "graph", "settings" => "settings", "close" => "close",
    "plus" => "plus", "edit" => "edit",
}

pub struct Icons {
    map: HashMap<&'static str, TextureHandle>,
    /// Logos de tracker, indexados por host normalizado.
    trackers: HashMap<String, TextureHandle>,
}

/// Aplica el estilo elegido a un icono y devuelve el RGBA resultante.
///
/// * `Color` → tal cual.
/// * `Pastel` → se aclara y desatura.
/// * `Mono` → silueta blanca (se tiñe al pintar con el color de acento).
/// * `Neon` → silueta blanca con halo de acento ya horneado en el PNG.
pub fn restyle(rgba: &mut image::RgbaImage, style: crate::config::IconStyle, accent: egui::Color32) {
    use crate::config::IconStyle::*;
    let (w, h) = (rgba.width(), rgba.height());
    if style == Color {
        return;
    }
    if style == Pastel {
        for p in rgba.pixels_mut() {
            let [r, g, b, a] = p.0;
            let lum = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
            let mix = |c: u8| -> u8 {
                let c = c as f32 / 255.0;
                let sat = c + (lum - c) * 0.35;
                let light = sat + (1.0 - sat) * 0.35;
                (light * 255.0).clamp(0.0, 255.0) as u8
            };
            p.0 = [mix(r), mix(g), mix(b), a];
        }
        return;
    }
    // Mono y Neón dibujan la «tinta» del icono: el trazo o el glifo, sin el
    // relleno de color. Se saca de la máscara de opacidad cuando el icono es de
    // trazo y, cuando es un disco con un glifo dentro, de la diferencia con el
    // color dominante (si no, el glifo desaparecería).
    let ink = ink_mask(rgba);
    match style {
        Mono => {
            for (i, p) in rgba.pixels_mut().enumerate() {
                let a = (ink[i].clamp(0.0, 1.0) * 255.0) as u8;
                p.0 = [255, 255, 255, a];
            }
        }
        Neon => {
            // Halo: la tinta dilatada y suavizada.
            let mut blurred = vec![0f32; (w * h) as usize];
            let radius = (w.min(h) / 12).max(1) as i32;
            for y in 0..h {
                for x in 0..w {
                    let mut sum = 0f32;
                    let mut cnt = 0f32;
                    for dy in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let nx = x as i32 + dx * radius;
                            let ny = y as i32 + dy * radius;
                            if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                                sum += ink[(ny as u32 * w + nx as u32) as usize];
                                cnt += 1.0;
                            }
                        }
                    }
                    blurred[(y * w + x) as usize] = (sum / cnt) * 0.9;
                }
            }
            for (i, p) in rgba.pixels_mut().enumerate() {
                let core = ink[i].clamp(0.0, 1.0);
                let glow = blurred[i].clamp(0.0, 1.0);
                let out_a = core + glow * (1.0 - core);
                if out_a <= 0.002 {
                    p.0 = [0, 0, 0, 0];
                    continue;
                }
                // Cuerpo: acento aclarado; halo: acento puro.
                let body = |c: f32| (c + (255.0 - c) * 0.45).min(255.0);
                let ch = |ac: f32, body_c: f32| -> u8 {
                    (((body_c * core + ac * glow * (1.0 - core)) / out_a).clamp(0.0, 255.0)) as u8
                };
                p.0 = [
                    ch(accent.r() as f32, body(accent.r() as f32)),
                    ch(accent.g() as f32, body(accent.g() as f32)),
                    ch(accent.b() as f32, body(accent.b() as f32)),
                    (out_a * 255.0) as u8,
                ];
            }
        }
        _ => {}
    }
}

/// Máscara 0..1 de la «tinta» visible de un icono.
///
/// Es la silueta (opacidad) **recortada** por el glifo interno cuando lo hay: en
/// los iconos de disco con un símbolo dentro (`+`, pausa, play, X…) y en los que
/// llevan trazos de otro color, ese símbolo se abre como hueco. Así la silueta
/// sigue siendo reconocible (una papelera sigue siendo una papelera) y el símbolo
/// también se lee.
fn ink_mask(rgba: &image::RgbaImage) -> Vec<f32> {
    let mut ink: Vec<f32> = rgba.pixels().map(|p| p.0[3] as f32 / 255.0).collect();
    // Color dominante entre los píxeles opacos (cuantizado a 5 bits por canal).
    let mut buckets: std::collections::HashMap<u16, (u32, u32, u32, u32)> = Default::default();
    let mut opaque = 0u32;
    for p in rgba.pixels() {
        let [r, g, b, a] = p.0;
        if a <= 24 {
            continue;
        }
        opaque += 1;
        let key = ((r >> 3) as u16) << 10 | ((g >> 3) as u16) << 5 | (b >> 3) as u16;
        let e = buckets.entry(key).or_insert((0, 0, 0, 0));
        e.0 += r as u32;
        e.1 += g as u32;
        e.2 += b as u32;
        e.3 += 1;
    }
    if opaque == 0 {
        return ink;
    }
    let mode = match buckets.values().max_by_key(|e| e.3) {
        Some(e) => (e.0 / e.3, e.1 / e.3, e.2 / e.3),
        None => return ink,
    };
    // ¿Hay glifo? Fracción de píxeles opacos claramente distintos del dominante.
    let mut glyph_px = 0u32;
    for p in rgba.pixels() {
        let [r, g, b, a] = p.0;
        if a <= 24 {
            continue;
        }
        let d = (r as i32 - mode.0 as i32).abs()
            + (g as i32 - mode.1 as i32).abs()
            + (b as i32 - mode.2 as i32).abs();
        if d > 150 {
            glyph_px += 1;
        }
    }
    let glyph_frac = glyph_px as f32 / opaque as f32;
    if glyph_frac < 0.03 || glyph_frac > 0.6 {
        // Icono de un solo color (trazo): la silueta es la opacidad.
        return ink;
    }
    for (i, p) in rgba.pixels().enumerate() {
        let [r, g, b, a] = p.0;
        if a <= 24 {
            continue;
        }
        let d = (r as i32 - mode.0 as i32).abs()
            + (g as i32 - mode.1 as i32).abs()
            + (b as i32 - mode.2 as i32).abs();
        let carve = ((d as f32 - 60.0) / 90.0).clamp(0.0, 1.0);
        ink[i] = (a as f32 / 255.0) * (1.0 - carve * 0.96);
    }
    ink
}

impl Icons {
    /// Carga los iconos con el estilo indicado (el de siempre: a color).
    pub fn load(ctx: &Context) -> Self {
        Self::load_styled(
            ctx,
            crate::config::IconStyle::Color,
            egui::Color32::WHITE,
            egui::Color32::WHITE,
        )
    }

    /// Carga los iconos aplicando un estilo global. `accent` se usa en `Neon`
    /// (cuerpo y halo) y `tint` en `Mono` (tinte de la silueta: el color del
    /// texto, para que se vea tanto en tema claro como oscuro).
    pub fn load_styled(
        ctx: &Context,
        style: crate::config::IconStyle,
        accent: egui::Color32,
        tint: egui::Color32,
    ) -> Self {
        let mut map = HashMap::new();
        for (name, bytes) in ICON_BYTES {
            if let Ok(img) = image::load_from_memory(bytes) {
                let mut rgba = img.to_rgba8();
                restyle(&mut rgba, style, accent);
                if style == crate::config::IconStyle::Mono {
                    // La silueta blanca se tiñe con el color de texto del tema.
                    for p in rgba.pixels_mut() {
                        let a = p.0[3];
                        p.0 = [tint.r(), tint.g(), tint.b(), a];
                    }
                }
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let handle = ctx.load_texture(
                    format!("icon-{name}"),
                    color,
                    TextureOptions::LINEAR,
                );
                map.insert(*name, handle);
            }
        }
        // Icono de la aplicación (marca).
        if let Ok(img) = image::load_from_memory(include_bytes!("../assets/icon/icon-256.png")) {
            let rgba = img.to_rgba8();
            let color = ColorImage::from_rgba_unmultiplied(
                [rgba.width() as usize, rgba.height() as usize],
                rgba.as_raw(),
            );
            map.insert(
                "app",
                ctx.load_texture("icon-app", color, TextureOptions::LINEAR),
            );
        }
        // Banderas de países para la pestaña de pares.
        for (code, bytes) in crate::flags::FLAGS {
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.to_rgba8();
                let color = ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                );
                let handle =
                    ctx.load_texture(format!("flag-{code}"), color, TextureOptions::LINEAR);
                map.insert(*code, handle);
            }
        }
        // Logos de tracker (32x32). Si un host no tiene logo se pinta una insignia
        // con su inicial, así nunca queda un hueco vacío.
        let mut trackers = HashMap::new();
        for (host, bytes) in crate::tracker_logos::TRACKER_LOGOS {
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.to_rgba8();
                let color = ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                );
                let handle = ctx.load_texture(
                    format!("trk-{host}"),
                    color,
                    TextureOptions::LINEAR,
                );
                trackers.insert((*host).to_string(), handle);
            }
        }
        Self { map, trackers }
    }

    /// Textura del logo de un tracker a partir de su host (admite subdominios).
    pub fn tracker_tex(&self, host: &str) -> Option<TextureId> {
        let h = host
            .trim()
            .trim_start_matches("www.")
            .to_ascii_lowercase();
        if h.is_empty() {
            return None;
        }
        if let Some(t) = self.trackers.get(&h) {
            return Some(t.id());
        }
        for (name, t) in &self.trackers {
            if h.ends_with(&format!(".{name}")) {
                return Some(t.id());
            }
        }
        None
    }

    /// Dibuja el logo del tracker; si no hay, una insignia con su inicial.
    pub fn paint_tracker(&self, painter: &egui::Painter, host: &str, rect: egui::Rect) {
        if let Some(id) = self.tracker_tex(host) {
            painter.image(
                id,
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            return;
        }
        let color = tracker_color(host);
        painter.rect_filled(rect, egui::CornerRadius::same(4), color.gamma_multiply(0.85));
        let letter = host
            .trim_start_matches("www.")
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| "?".into());
        let font = egui::FontId::new(rect.height() * 0.62, egui::FontFamily::Proportional);
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            letter,
            font,
            egui::Color32::WHITE,
        );
    }

    /// Textura de bandera a partir del código ISO de dos letras.
    pub fn flag(&self, code: &str) -> Option<TextureId> {
        let c = crate::flags::normalize(code)?;
        self.map.get(&c).map(|h| h.id())
    }

    pub fn paint_texture(&self, painter: &egui::Painter, id: TextureId, rect: egui::Rect) {
        painter.image(
            id,
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }

    pub fn tex(&self, name: &str) -> Option<TextureId> {
        self.map.get(name).map(|h| h.id())
    }

    /// Dibuja un icono cuadrado de `size` px lógicos.
    pub fn draw(&self, ui: &mut egui::Ui, name: &str, size: f32) -> egui::Response {
        match self.tex(name) {
            Some(id) => {
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
                if ui.is_rect_visible(rect) {
                    ui.painter().image(
                        id,
                        rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
                resp
            }
            None => {
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
                ui.painter().circle_filled(
                    rect.center(),
                    size * 0.3,
                    egui::Color32::from_gray(120),
                );
                resp
            }
        }
    }

    /// Icono dentro de un rectángulo concreto (sin layout).
    pub fn paint_at(&self, painter: &egui::Painter, name: &str, rect: egui::Rect) {
        if let Some(id) = self.tex(name) {
            painter.image(
                id,
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
    }
}

/// Icono de la ventana (256×256 RGBA embebido).
pub fn window_icon() -> Option<egui::IconData> {
    let rgba = include_bytes!("../assets/icon/icon-256.rgba");
    Some(egui::IconData {
        rgba: rgba.to_vec(),
        width: 256,
        height: 256,
    })
}

/// Iconos de estado usados por la tabla y la barra lateral.
pub fn state_icon(name: &str) -> &'static str {
    match name {
        "error" => "error",
        "missingFiles" => "error",
        "uploading" | "forcedUP" => "up",
        "pausedUP" | "pausedDL" => "pause",
        "queuedUP" | "queuedDL" => "queued",
        "stalledUP" | "stalledDL" => "stalled",
        "checkingUP" | "checkingDL" | "checkingResumeData" => "recheck",
        "downloading" | "forcedDL" | "metaDL" => "down",
        "moving" | "allocating" => "moving",
        _ => "inactive",
    }
}

/// Color estable por host para la insignia de los trackers sin logo.
pub fn tracker_color(host: &str) -> egui::Color32 {
    let mut h: u32 = 2166136261;
    for b in host.trim_start_matches("www.").to_ascii_lowercase().bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    let hue = (h % 360) as f64;
    let (r, g, b) = crate::format::hsl_to_rgb(hue / 360.0, 62.0, 46.0);
    egui::Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod style_tests {
    use super::*;
    use crate::config::IconStyle;

    fn load(name: &str) -> image::RgbaImage {
        let (_, bytes) = ICON_BYTES.iter().find(|(n, _)| *n == name).unwrap();
        image::load_from_memory(bytes).unwrap().to_rgba8()
    }

    #[test]
    fn mono_conserva_forma_y_no_deja_iconos_vacios() {
        for name in ["add", "columns", "trash", "gear", "play", "error", "pause"] {
            let orig = load(name);
            let mut img = orig.clone();
            restyle(&mut img, IconStyle::Mono, egui::Color32::WHITE);
            let ink: u32 = img.pixels().filter(|p| p.0[3] > 40).count() as u32;
            let orig_px: u32 = orig.pixels().filter(|p| p.0[3] > 40).count() as u32;
            assert!(
                ink * 10 > orig_px * 2,
                "el icono {name} queda casi vacío en estilo Mono ({ink} de {orig_px} píxeles)"
            );
            assert!(
                ink <= orig_px,
                "en {name} la silueta no puede ganar píxeles ({ink} vs {orig_px})"
            );
            // Todo píxel con tinta es blanco puro (el tinte se aplica al cargar).
            assert!(img
                .pixels()
                .filter(|p| p.0[3] > 0)
                .all(|p| p.0[0] == 255 && p.0[1] == 255 && p.0[2] == 255));
        }
    }

    #[test]
    fn neon_añade_halo_alrededor() {
        let orig = load("play");
        let mut img = orig.clone();
        let accent = egui::Color32::from_rgb(61, 157, 243);
        restyle(&mut img, IconStyle::Neon, accent);
        let halo_px = img
            .pixels()
            .filter(|p| p.0[3] > 10 && p.0[3] < 200 && p.0[2] > 150 && p.0[0] < 200)
            .count();
        assert!(halo_px > 20, "no aparece halo de neón: {halo_px} píxeles");
    }

    #[test]
    fn pastel_suaviza_sin_cambiar_opacidad() {
        let orig = load("gear");
        let mut img = orig.clone();
        restyle(&mut img, IconStyle::Pastel, egui::Color32::WHITE);
        let bright_delta: i32 = orig
            .pixels()
            .zip(img.pixels())
            .map(|(a, b)| (b.0[0] as i32 - a.0[0] as i32).abs())
            .sum();
        assert!(bright_delta > 0, "Pastel no cambió nada");
        assert!(orig
            .pixels()
            .zip(img.pixels())
            .all(|(a, b)| a.0[3] == b.0[3]));
    }
}
