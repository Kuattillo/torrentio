//! Temas (claro/oscuro), acentos y carga de fuentes del sistema.

use crate::config::{ThemeMode, UiCfg};
use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub panel2: Color32,
    pub panel3: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_fg: Color32,
    pub hover: Color32,
    pub sel: Color32,
    pub track: Color32,
    pub danger: Color32,
    pub warn: Color32,
    pub ok: Color32,
    pub info: Color32,
}

pub fn accent_color(name: &str) -> Color32 {
    match name {
        "teal" => Color32::from_rgb(34, 197, 94),
        "cyan" => Color32::from_rgb(6, 182, 212),
        "amber" => Color32::from_rgb(245, 158, 11),
        "rose" => Color32::from_rgb(244, 63, 94),
        "violet" => Color32::from_rgb(139, 92, 246),
        "orange" => Color32::from_rgb(251, 146, 60),
        _ => Color32::from_rgb(61, 157, 243),
    }
}

pub const ACCENTS: &[(&str, &str)] = &[
    ("blue", "Azul"),
    ("teal", "Verde"),
    ("cyan", "Cian"),
    ("amber", "Ámbar"),
    ("orange", "Naranja"),
    ("rose", "Rosa"),
    ("violet", "Violeta"),
];

impl Palette {
    pub fn dark(accent: Color32) -> Self {
        Self {
            bg: Color32::from_rgb(15, 17, 21),
            panel: Color32::from_rgb(21, 24, 30),
            panel2: Color32::from_rgb(27, 31, 38),
            panel3: Color32::from_rgb(34, 39, 47),
            border: Color32::from_rgb(39, 45, 55),
            text: Color32::from_rgb(230, 233, 239),
            text_dim: Color32::from_rgb(174, 182, 194),
            muted: Color32::from_rgb(129, 138, 153),
            accent,
            accent_fg: Color32::from_rgb(8, 14, 22),
            hover: Color32::from_rgba_unmultiplied(255, 255, 255, 12),
            sel: accent.gamma_multiply(0.22),
            track: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
            danger: Color32::from_rgb(239, 68, 68),
            warn: Color32::from_rgb(245, 158, 11),
            ok: Color32::from_rgb(34, 197, 94),
            info: Color32::from_rgb(56, 189, 248),
        }
    }

    pub fn light(accent: Color32) -> Self {
        Self {
            bg: Color32::from_rgb(238, 241, 246),
            panel: Color32::from_rgb(255, 255, 255),
            panel2: Color32::from_rgb(246, 248, 251),
            panel3: Color32::from_rgb(236, 239, 244),
            border: Color32::from_rgb(206, 214, 226),
            text: Color32::from_rgb(22, 29, 41),
            text_dim: Color32::from_rgb(52, 63, 79),
            muted: Color32::from_rgb(88, 100, 117),
            accent,
            accent_fg: Color32::WHITE,
            hover: Color32::from_rgba_unmultiplied(10, 30, 60, 12),
            sel: accent.gamma_multiply(0.16),
            track: Color32::from_rgba_unmultiplied(10, 30, 60, 26),
            danger: Color32::from_rgb(220, 38, 38),
            warn: Color32::from_rgb(217, 119, 6),
            ok: Color32::from_rgb(22, 163, 74),
            info: Color32::from_rgb(2, 132, 199),
        }
    }

    pub fn from_cfg(ui: &UiCfg) -> Self {
        let accent = accent_color(&ui.accent);
        let dark = match ui.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => !system_prefers_light(),
        };
        if dark {
            Self::dark(accent)
        } else {
            Self::light(accent)
        }
    }
}

fn system_prefers_light() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
        let path: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
            .encode_utf16()
            .collect();
        let name: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
        let mut data: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let ok = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                &mut data as *mut u32 as *mut core::ffi::c_void,
                &mut size,
            )
        };
        return ok == 0 && data == 1;
    }
    #[allow(unreachable_code)]
    false
}

/// Opciones de fuente ofrecidas en Ajustes.
pub const FONTS: &[(&str, &str, &str, &str)] = &[
    // (nombre visible, fichero regular, fichero negrita, familia)
    ("Segoe UI", "segoeui.ttf", "segoeuib.ttf", "sans"),
    ("Segoe UI Semibold", "seguisb.ttf", "segoeuib.ttf", "sans"),
    ("Calibri", "calibri.ttf", "calibrib.ttf", "sans"),
    ("Arial", "arial.ttf", "arialbd.ttf", "sans"),
    ("Verdana", "verdana.ttf", "verdanab.ttf", "sans"),
    ("Tahoma", "tahoma.ttf", "tahomabd.ttf", "sans"),
    ("Trebuchet MS", "trebuc.ttf", "trebucbd.ttf", "sans"),
    ("Georgia", "georgia.ttf", "georgiab.ttf", "serif"),
    ("Consolas", "consola.ttf", "consolab.ttf", "mono"),
    ("Cascadia Mono", "CascadiaMono.ttf", "CascadiaMono.ttf", "mono"),
    ("Sistema", "", "", "sans"),
];

fn font_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(windows)]
    {
        dirs.push(std::path::PathBuf::from("C:\\Windows\\Fonts"));
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            dirs.push(std::path::PathBuf::from(local).join("Microsoft\\Windows\\Fonts"));
        }
    }
    #[cfg(not(windows))]
    {
        dirs.push("/usr/share/fonts/truetype/dejavu".into());
        dirs.push("/usr/share/fonts/truetype/liberation".into());
        dirs.push("/usr/share/fonts/truetype".into());
        dirs.push("/usr/share/fonts".into());
    }
    dirs
}

fn read_font(file: &str) -> Option<Vec<u8>> {
    if file.is_empty() {
        return None;
    }
    for d in font_dirs() {
        let p = d.join(file);
        if let Ok(b) = std::fs::read(&p) {
            return Some(b);
        }
    }
    None
}

/// Fallback en Linux para que el desarrollo se vea decente.
fn fallback_regular() -> Option<Vec<u8>> {
    read_font("DejaVuSans.ttf").or_else(|| read_font("DejaVuSans.ttf"))
}

fn fallback_bold() -> Option<Vec<u8>> {
    read_font("DejaVuSans-Bold.ttf")
}

pub fn build_fonts(family: &str) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let entry = FONTS.iter().find(|f| f.0 == family).copied().unwrap_or(FONTS[0]);

    let (reg, bold) = match (read_font(entry.1), read_font(entry.2)) {
        (Some(r), Some(b)) => (Some(r), Some(b)),
        (Some(r), None) => (Some(r), None),
        _ => (fallback_regular(), fallback_bold()),
    };

    if let Some(bytes) = reg {
        fonts
            .font_data
            .insert("app-regular".to_owned(), Arc::new(FontData::from_owned(bytes)));
    }
    if let Some(bytes) = bold {
        fonts
            .font_data
            .insert("app-bold".to_owned(), Arc::new(FontData::from_owned(bytes)));
    } else if fonts.font_data.contains_key("app-regular") {
        let data = fonts.font_data.get("app-regular").unwrap().clone();
        fonts.font_data.insert("app-bold".to_owned(), data);
    }

    let mut ui = Vec::new();
    let mut bold_family = Vec::new();
    if fonts.font_data.contains_key("app-regular") {
        ui.push("app-regular".to_owned());
    }
    if fonts.font_data.contains_key("app-bold") {
        bold_family.push("app-bold".to_owned());
    }
    // Respaldo con la tipografía por defecto de egui (cubre glifos que falten).
    ui.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    bold_family.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());

    fonts
        .families
        .insert(FontFamily::Name("ui".into()), ui);
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), bold_family);
    fonts
}

/// Construye el estilo completo (colores, espaciados y tamaños de texto).
pub fn style_for(ui: &UiCfg) -> egui::Style {
    let p = Palette::from_cfg(ui);
    let mut style = ui_ctx_base_style();
    style.visuals = visuals(&p);
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.interact_size.y = if ui.compact { 22.0 } else { 26.0 };
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = false;

    let s = ui.font_size;
    let fam = FontFamily::Name("ui".into());
    let bold = FontFamily::Name("bold".into());
    style.text_styles = [
        (TextStyle::Heading, FontId::new(s * 1.45, bold.clone())),
        (TextStyle::Body, FontId::new(s, fam.clone())),
        (TextStyle::Button, FontId::new(s, fam.clone())),
        (TextStyle::Small, FontId::new(s * 0.85, fam.clone())),
        (TextStyle::Monospace, FontId::new(s * 0.95, FontFamily::Monospace)),
    ]
    .into();
    style
}

fn ui_ctx_base_style() -> egui::Style {
    let mut st = egui::Style::default();
    st.visuals = egui::Visuals::dark();
    st
}

/// Aplica tipografía, paleta y espaciados al contexto de egui.
///
/// Debe llamarse AL FINAL del frame: si se cambia el estilo a mitad, los paneles
/// ya creados revierten los colores al estilo del inicio del pase (texto negro
/// sobre fondo oscuro). El estilo del frame se fija además sobre la `Ui` raíz.
pub fn apply(ctx: &Context, ui: &UiCfg) {
    let style = style_for(ui);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_global_style(style);
    ctx.set_fonts(build_fonts(&ui.font));
}

pub fn visuals(p: &Palette) -> egui::Visuals {
    use egui::style::Widgets;
    let mut v = egui::Visuals::dark();
    v.dark_mode = p.bg.r() < 128;
    v.panel_fill = p.bg;
    v.window_fill = p.panel2;
    v.faint_bg_color = p.panel3;
    v.extreme_bg_color = p.panel;
    v.override_text_color = Some(p.text);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };
    v.popup_shadow = v.window_shadow;
    v.selection.bg_fill = p.sel;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.window_corner_radius = egui::CornerRadius::same(10);

    let mut w = Widgets::default();
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text_dim);
    w.noninteractive.corner_radius = egui::CornerRadius::same(6);

    w.inactive.bg_fill = p.panel3;
    w.inactive.weak_bg_fill = p.panel3;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text_dim);
    w.inactive.corner_radius = egui::CornerRadius::same(6);

    w.hovered.bg_fill = super::format::shade(p.panel3, 1.25);
    w.hovered.weak_bg_fill = p.hover.blend(p.panel3);
    w.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.6));
    w.hovered.fg_stroke = Stroke::new(1.0, p.text);
    w.hovered.corner_radius = egui::CornerRadius::same(6);

    // `active` lo usan también los botones *seleccionados* (pestañas, filtros,
    // instancia activa): con un fondo de acento sólido y texto casi negro el
    // resultado era ilegible en tema oscuro.
    w.active.bg_fill = p.sel;
    w.active.weak_bg_fill = p.sel;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.0, p.text);
    w.active.corner_radius = egui::CornerRadius::same(6);

    w.open.bg_fill = p.panel3;
    w.open.weak_bg_fill = p.panel3;
    w.open.bg_stroke = Stroke::new(1.0, p.border);
    w.open.fg_stroke = Stroke::new(1.0, p.text);
    w.open.corner_radius = egui::CornerRadius::same(6);

    v.widgets = w;
    v
}
