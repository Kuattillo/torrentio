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

impl Icons {
    pub fn load(ctx: &Context) -> Self {
        let mut map = HashMap::new();
        for (name, bytes) in ICON_BYTES {
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.to_rgba8();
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
