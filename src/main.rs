#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use torrentio::{app, config, icons, single};

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    torrentio::dbg::enable(&format!("args: {args:?}"));
    torrentio::dbg::mark("main: inicio");
    // Si ya hay una instancia abierta, le pasamos lo que nos han pedido abrir
    // (por ejemplo un .torrent desde el Explorador) y salimos sin ventana.
    torrentio::dbg::mark("main: antes de single::claim");
    if !single::claim() {
        for a in &args {
            single::forward(a);
        }
        return Ok(());
    }
    // Argumentos del primer arranque: se encolan y la app los recoge al dibujar.
    for a in &args {
        single::forward(a);
    }

    torrentio::dbg::mark("main: instancia unica concedida");
    let cfg = config::Config::load();
    torrentio::dbg::mark(&format!(
        "main: config cargada ({} instancias, tema {:?}, iconos {:?})",
        cfg.instances.len(),
        cfg.ui.theme,
        cfg.ui.icon_style
    ));

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Torrentio")
        .with_min_inner_size([900.0, 560.0])
        .with_inner_size([1200.0, 780.0]);
    if let Some(icon) = icons::window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    torrentio::dbg::mark("main: run_native (antes de crear la ventana)");
    let res = eframe::run_native(
        "Torrentio",
        options,
        Box::new(move |cc| {
            torrentio::dbg::mark("main: closure de eframe, creando TorrentioApp");
            let app = app::TorrentioApp::new(cc, cfg);
            torrentio::dbg::mark("main: TorrentioApp creado");
            Ok(Box::new(app))
        }),
    );
    torrentio::dbg::mark("main: run_native terminado");
    res
}
