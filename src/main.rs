#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use torrentio::{app, config, icons, single};

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Si ya hay una instancia abierta, le pasamos lo que nos han pedido abrir
    // (por ejemplo un .torrent desde el Explorador) y salimos sin ventana.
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

    let cfg = config::Config::load();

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

    eframe::run_native(
        "Torrentio",
        options,
        Box::new(move |cc| Ok(Box::new(app::TorrentioApp::new(cc, cfg)))),
    )
}
