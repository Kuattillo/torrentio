//! Comprobaciones sin ventana: carga de texturas, tema y fuentes.

use torrentio::config::{ThemeMode, UiCfg};

#[test]
fn todos_los_iconos_se_convierten_en_texturas() {
    let ctx = egui::Context::default();
    let icons = torrentio::icons::Icons::load(&ctx);
    for (name, _) in torrentio::icons::ICON_BYTES {
        assert!(icons.tex(name).is_some(), "icono sin textura: {name}");
    }
    assert!(icons.tex("app").is_some(), "falta el icono de la aplicación");
}

#[test]
fn tema_claro_y_oscuro_aplican_sin_panico() {
    let ctx = egui::Context::default();
    for theme in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System] {
        for accent in ["blue", "teal", "amber", "violet"] {
            let ui = UiCfg {
                theme: theme.clone(),
                accent: accent.into(),
                font_size: 14.0,
                ..Default::default()
            };
            torrentio::theme::apply(&ctx, &ui);
            let pal = torrentio::theme::Palette::from_cfg(&ui);
            assert!(pal.text != pal.bg);
        }
    }
}

#[test]
fn icono_de_ventana_valido() {
    let icon = torrentio::icons::window_icon().expect("icono embebido");
    assert_eq!(icon.width, 256);
    assert_eq!(icon.height, 256);
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    // No debe ser todo transparente.
    assert!(icon.rgba.chunks(4).any(|px| px[3] > 200));
}

#[test]
fn logos_de_tracker_disponibles() {
    let ctx = egui::Context::default();
    let icons = torrentio::icons::Icons::load(&ctx);
    assert!(icons.tracker_tex("hdzero.org").is_some(), "falta el logo de hdzero.org");
    assert!(
        icons.tracker_tex("tracker.hdzero.org").is_some(),
        "debe casar por subdominio"
    );
    assert!(icons.tracker_tex("www.hd-olimpo.club").is_some());
    assert!(icons.tracker_tex("no-existe.example").is_none());
}

#[test]
fn banderas_disponibles() {
    let ctx = egui::Context::default();
    let icons = torrentio::icons::Icons::load(&ctx);
    assert!(icons.flag("ES").is_some(), "falta la bandera de España");
    assert!(icons.flag("es").is_some(), "el código debe normalizarse a mayúsculas");
    assert!(icons.flag("US").is_some());
    assert!(torrentio::flags::normalize("de").is_some());
    assert!(torrentio::flags::normalize("zz").is_none());
}

#[test]
fn contraste_de_texto_por_tema() {
    // Regresión: en oscuro el texto debe ser claro y el fondo oscuro (y al revés).
    let dark = UiCfg {
        theme: ThemeMode::Dark,
        ..Default::default()
    };
    let st = torrentio::theme::style_for(&dark);
    let text = st.visuals.text_color();
    assert!(
        text.r() > 180 && text.g() > 180,
        "texto del tema oscuro demasiado apagado: {text:?}"
    );
    assert!(
        st.visuals.panel_fill.r() < 60,
        "fondo oscuro esperado: {:?}",
        st.visuals.panel_fill
    );

    let light = UiCfg {
        theme: ThemeMode::Light,
        ..Default::default()
    };
    let st = torrentio::theme::style_for(&light);
    let text = st.visuals.text_color();
    assert!(
        text.r() < 80 && text.g() < 80,
        "texto del tema claro debe ser oscuro: {text:?}"
    );
    assert!(
        st.visuals.panel_fill.r() > 200,
        "fondo claro esperado: {:?}",
        st.visuals.panel_fill
    );
}

#[test]
fn colores_de_progreso_terminan_en_verde() {
    let c0 = torrentio::format::progress_color(0.0);
    let c1 = torrentio::format::progress_color(1.0);
    assert!(c0.b() > 150 && c0.r() < 120);
    assert!(c1.g() > 150 && c1.r() < 120);
}
