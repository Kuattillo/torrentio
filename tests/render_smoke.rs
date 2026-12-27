//! Renderiza frames reales de la interfaz sin ventana (egui headless) para
//! detectar pánicos de layout, ids duplicados o pintura vacía.

use egui::{Context, RawInput, Rect};
use torrentio::app::{StatusFilter, TorrentioApp};
use torrentio::config::{Config, InstanceCfg, ThemeMode, UiCfg};
use torrentio::model::{Category, Details, FileEntry, Peer, ServerState, Snapshot, TState, Torrent, Tracker};
use torrentio::worker::Conn;

fn torrent(hash: &str, name: &str, state: TState, progress: f64) -> Torrent {
    Torrent {
        hash: hash.into(),
        name: name.into(),
        size: 1_400_000_000,
        total_size: 1_400_000_000,
        progress,
        state,
        category: "SO".into(),
        tags: vec!["iso".into(), "linux".into()],
        num_seeds: 12,
        num_leechs: 3,
        dlspeed: if progress < 1.0 { 7_400_000 } else { 0 },
        upspeed: 240_000,
        eta: 300,
        ratio: 1.42,
        added_on: 1_700_000_000,
        save_path: "/data".into(),
        tracker: "udp://tracker.opentrackr.org:1337".into(),
        ..Default::default()
    }
}

fn snapshot() -> Snapshot {
    let mut s = Snapshot::default();
    for (h, n, st, p) in [
        ("aaaa", "Debian 13.2 netinst amd64.iso", TState::Uploading, 1.0),
        ("bbbb", "Fedora-Workstation-Live-43.iso", TState::Downloading, 0.64),
        ("cccc", "Sintel 4K [BluRay 2160p]", TState::StalledDl, 0.31),
        ("dddd", "Blender 4.5 demo files", TState::Error, 0.0),
    ] {
        s.torrents.insert(h.into(), torrent(h, n, st, p));
    }
    s.categories.insert(
        "SO".into(),
        Category {
            name: "SO".into(),
            save_path: "/data/so".into(),
        },
    );
    s.tags = vec!["iso".into(), "linux".into()];
    s.server = ServerState {
        dl_info_speed: 18_600_000,
        up_info_speed: 3_200_000,
        free_space_on_disk: 2_400_000_000_000,
        dht_nodes: 412,
        ..Default::default()
    };
    s.version = "v5.1.2".into();
    s.api_version = "2.9.3".into();
    s.rid = 7;
    s
}

fn details() -> Details {
    Details {
        hash: "aaaa".into(),
        name: "Debian 13.2 netinst amd64.iso".into(),
        properties: vec![
            ("Ruta de guardado".into(), "/data/so".into()),
            ("Tamaño total".into(), "1,40 GB".into()),
            ("Ratio".into(), "1,42".into()),
            ("Añadido".into(), "13/12/2026 12:00".into()),
        ],
        trackers: vec![Tracker {
            url: "udp://tracker.opentrackr.org:1337".into(),
            status: 2,
            peers: 12,
            seeds: 5,
            ..Default::default()
        }],
        peers: vec![Peer {
            ip: "1.2.3.4:6881".into(),
            client: "qBittorrent 5.1".into(),
            progress: 0.9,
            dl: 1000,
            up: 500,
            ..Default::default()
        }],
        files: vec![FileEntry {
            index: 0,
            name: "debian.iso".into(),
            size: 1_000_000_000,
            progress: 1.0,
            priority: 1,
        }],
        ..Default::default()
    }
}

fn app(ctx: &Context) -> TorrentioApp {
    let cfg = Config {
        instances: vec![InstanceCfg {
            id: "test".into(),
            name: "Prueba".into(),
            base_url: "http://127.0.0.1:1".into(),
            ..Default::default()
        }],
        active: Some("test".into()),
        ui: UiCfg::default(),
        update_repo: String::new(),
    };
    let mut a = TorrentioApp::with_context(ctx, cfg);
    a.__test_set_snapshot(snapshot(), Conn::Online);
    a
}

fn frame(ctx: &Context, app: &mut TorrentioApp) -> usize {
    let mut raw = RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(
        egui::pos2(0.0, 0.0),
        egui::vec2(1280.0, 820.0),
    ));
    let out = ctx.run_ui(raw, |ui| app.draw(ui));
    let n = out.shapes.len();
    out.drop_without_applying_deltas();
    n
}

#[test]
fn dibuja_la_ventana_completa() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    // Varios frames: el primero mide, el segundo ya pinta con tamaño conocido.
    frame(&ctx, &mut a);
    let shapes = frame(&ctx, &mut a);
    assert!(shapes > 100, "se pintaron muy pocas formas: {shapes}");
}

#[test]
fn filtra_y_cambia_de_tema() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    frame(&ctx, &mut a);
    assert!(ctx.global_style().visuals.dark_mode);

    a.__test_filter(StatusFilter::Stalled, Some("SO"), Some("iso"));
    let n = frame(&ctx, &mut a);
    assert!(n > 50);

    // Regresión del bug de legibilidad: al pasar a claro, el estilo de egui debe
    // cambiar (fondo claro y texto oscuro), no solo la paleta de los paneles.
    a.__test_open("light");
    frame(&ctx, &mut a);
    let style = ctx.global_style();
    assert!(
        !style.visuals.dark_mode,
        "el estilo sigue marcado como oscuro tras cambiar de tema"
    );
    assert!(
        style.visuals.panel_fill.r() > 200,
        "el fondo del tema claro debe ser claro: {:?}",
        style.visuals.panel_fill
    );
    let text = style.visuals.override_text_color.expect("color de texto");
    assert!(
        text.r() < 90 && text.g() < 90,
        "el texto del tema claro debe ser oscuro: {text:?}"
    );

    a.__test_open("compact");
    let n = frame(&ctx, &mut a);
    assert!(n > 50);
}

#[test]
fn panel_de_detalles_con_pestanas() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    a.__test_set_details(details());
    a.__test_open("details");
    for _ in 0..3 {
        let n = frame(&ctx, &mut a);
        assert!(n > 100);
    }
}

#[test]
fn dialogos_se_dibujan() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    frame(&ctx, &mut a);
    a.__test_open("add");
    assert!(frame(&ctx, &mut a) > 100);
    a.__test_open("settings");
    assert!(frame(&ctx, &mut a) > 100);
    a.__test_open("log");
    assert!(frame(&ctx, &mut a) > 50);
}

#[test]
fn menu_contextual_simple_y_multiple() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    frame(&ctx, &mut a);
    let mut raw = RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(egui::pos2(0.0,0.0), egui::vec2(1280.0,2000.0)));

    // Menú de una sola fila
    let out = ctx.run_ui(raw.clone(), |ui| a.__test_row_menu(ui, "aaaa"));
    let n = out.shapes.len();
    out.drop_without_applying_deltas();
    assert!(n > 40, "el menú contextual no pintó nada: {n}");

    // Menú con dos torrents seleccionados
    a.__test_select(&["aaaa", "bbbb"]);
    let out = ctx.run_ui(raw, |ui| a.__test_row_menu(ui, "aaaa"));
    let n = out.shapes.len();
    out.drop_without_applying_deltas();
    assert!(n > 40, "el menú múltiple no pintó nada: {n}");
}

#[derive(Debug)]
struct ArchivoSuelto(std::path::PathBuf);

impl egui::DroppedFile for ArchivoSuelto {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

#[test]
fn soltar_varios_torrents_los_carga_en_el_dialogo() {
    let dir = std::env::temp_dir().join("torrentio-drop-test");
    std::fs::create_dir_all(&dir).unwrap();
    let a1 = dir.join("uno.torrent");
    let a2 = dir.join("dos.TORRENT");
    let no = dir.join("leeme.txt");
    for f in [&a1, &a2, &no] {
        std::fs::write(f, b"d4:infod4:name1:xee").unwrap();
    }

    let ctx = Context::default();
    let mut app = app(&ctx);
    let mut raw = RawInput::default();
    raw.screen_rect =
        Some(Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 820.0)));
    raw.dropped_files = vec![
        std::sync::Arc::new(ArchivoSuelto(a1)),
        std::sync::Arc::new(ArchivoSuelto(a2)),
        std::sync::Arc::new(ArchivoSuelto(no)),
    ];
    let out = ctx.run_ui(raw, |ui| app.draw(ui));
    out.drop_without_applying_deltas();

    let (open, files) = app.__test_add();
    assert!(open, "el diálogo de añadir no se abrió al soltar archivos");
    assert_eq!(files, 2, "deberían cargarse los dos .torrent y descartar el .txt");
}

#[test]
fn anchos_por_defecto_caben_sin_barra_horizontal() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    // Ancho útil típico de una ventana de 1200 px con la barra lateral abierta.
    let (w, total) = a.__test_widths(942.0);
    assert!(total <= 942.5, "el contenido se desborda: {total} > 942");
    assert!(w[0] >= 200.0, "la columna Nombre queda demasiado estrecha: {}", w[0]);

    // La columna Nombre se puede fijar a mano y se respeta.
    a.__test_set_width(torrentio::app::Col::Name, 500.0);
    let (w2, total2) = a.__test_widths(942.0);
    assert_eq!(w2[0], 500.0);
    assert!(total2 > 942.0, "al ensanchar Nombre debe aparecer desplazamiento");

    // Y se puede estrechar por debajo del automático.
    a.__test_set_width(torrentio::app::Col::Name, 150.0);
    let (w3, _) = a.__test_widths(942.0);
    assert_eq!(w3[0], 150.0);
}

#[test]
fn columna_de_logo_de_tracker() {
    let ctx = Context::default();
    let a = app(&ctx);
    assert!(
        a.__test_visible_cols().contains(&torrentio::app::Col::Logos),
        "la columna de logos debe estar visible por defecto"
    );
}

#[test]
fn un_magnet_de_la_cola_abre_el_dialogo() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    a.__test_ingest("magnet:?xt=urn:btih:0123456789abcdef&dn=Debian%20ISO");
    let (open, files) = a.__test_add();
    assert!(open, "el diálogo debería abrirse con un magnet");
    assert_eq!(files, 0);
    assert!(a.__test_add_urls().starts_with("magnet:?xt="));
}

#[test]
fn pestana_sistema_de_ajustes_se_dibuja() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    a.__test_settings_tab(2);
    let mut raw = RawInput::default();
    raw.screen_rect =
        Some(Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 820.0)));
    for _ in 0..2 {
        let out = ctx.run_ui(raw.clone(), |ui| a.draw(ui));
        assert!(out.shapes.len() > 100, "la pestaña Sistema no pintó nada");
        out.drop_without_applying_deltas();
    }
}

#[test]
fn asistente_de_primera_ejecucion_se_dibuja_en_sus_tres_pasos() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    a.__test_wizard();
    let mut raw = RawInput::default();
    raw.screen_rect =
        Some(Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 820.0)));
    for step in 0..3 {
        a.__test_wizard_step(step);
        for _ in 0..2 {
            let out = ctx.run_ui(raw.clone(), |ui| a.draw(ui));
            assert!(out.shapes.len() > 100, "el asistente no se pintó en el paso {step}");
            out.drop_without_applying_deltas();
        }
    }
}

#[test]
fn clic_derecho_abre_el_menu_contextual() {
    use egui::{pos2, Event, Modifiers, PointerButton};

    let ctx = Context::default();
    let mut a = app(&ctx);
    let mut raw = RawInput::default();
    raw.screen_rect =
        Some(Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 820.0)));

    // Un par de frames para que el layout se estabilice.
    for _ in 0..2 {
        let out = ctx.run_ui(raw.clone(), |ui| a.draw(ui));
        out.drop_without_applying_deltas();
    }
    let base = {
        let out = ctx.run_ui(raw.clone(), |ui| a.draw(ui));
        let n = out.shapes.len();
        out.drop_without_applying_deltas();
        n
    };

    let mut opened = false;
    for y in [130.0f32, 150.0, 170.0, 190.0, 210.0, 230.0] {
        let pos = pos2(640.0, y);
        let mut down = raw.clone();
        down.events.push(Event::PointerMoved(pos));
        down.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        let out = ctx.run_ui(down, |ui| a.draw(ui));
        out.drop_without_applying_deltas();

        let mut up = raw.clone();
        up.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed: false,
            modifiers: Modifiers::NONE,
        });
        let out = ctx.run_ui(up, |ui| a.draw(ui));
        out.drop_without_applying_deltas();

        // Frame nuevo: si el menú sigue vivo, se vuelve a pintar y añade formas.
        let out = ctx.run_ui(raw.clone(), |ui| a.draw(ui));
        let n = out.shapes.len();
        out.drop_without_applying_deltas();
        if n > base + 15 {
            opened = true;
            break;
        }
    }
    assert!(
        opened,
        "el menú contextual no se pinta en el frame siguiente al clic derecho"
    );
}

#[test]
fn lista_vacia_no_panico() {
    let ctx = Context::default();
    let cfg = Config {
        instances: vec![],
        active: None,
        ui: UiCfg {
            theme: ThemeMode::Dark,
            ..Default::default()
        },
        update_repo: String::new(),
    };
    let mut a = TorrentioApp::with_context(&ctx, cfg);
    frame(&ctx, &mut a);
    assert!(frame(&ctx, &mut a) > 10);
}

#[test]
fn autoajuste_encaja_en_el_ancho_y_nombre_domina() {
    let ctx = Context::default();
    let a = app(&ctx);
    for avail in [820.0_f32, 942.0, 1200.0, 1700.0] {
        let (w, total) = a.__test_widths(avail);
        assert!(
            (total - avail).abs() < 0.5,
            "en {avail} px el contenido debería ocupar justo el ancho visible, no {total}"
        );
        let name = w[0];
        let other_max = w[1..].iter().cloned().fold(0.0_f32, f32::max);
        assert!(
            name > other_max * 2.0,
            "Nombre ({name}) debe ser al menos el doble que la mayor de las demás ({other_max}) \
             con {avail} px"
        );
    }

    // En una ventana muy estrecha no se desborda: se queda en los mínimos.
    let (w, total) = a.__test_widths(300.0);
    assert!(total > 300.0);
    assert!(w.iter().all(|x| *x >= 26.0), "alguna columna por debajo de su mínimo: {w:?}");

    // Con autoajuste activo, un ancho manual guardado no manda.
    let mut a = app(&ctx);
    a.__test_set_auto_fit(false);
    a.__test_set_width(torrentio::app::Col::Name, 500.0);
    let (w2, total2) = a.__test_widths(942.0);
    assert!(total2 > 942.0, "sin autoajuste el ancho manual debe respetarse");
    a.__test_set_auto_fit(true);
    let (_, total3) = a.__test_widths(942.0);
    assert!((total3 - 942.0).abs() < 0.5, "al reactivarlo debe volver a encajar");
    let _ = w2;
}

#[test]
fn todos_los_estilos_visuales_se_pintan() {
    use torrentio::config::{GraphStyle, IconStyle, ProgressStyle, SpeedBarStyle};
    let ctx = Context::default();
    let mut a = app(&ctx);
    a.__test_open("details");
    frame(&ctx, &mut a);
    for icons in IconStyle::ALL {
        for progress in ProgressStyle::ALL {
            for speed in SpeedBarStyle::ALL {
                for graph in GraphStyle::ALL {
                    a.__test_styles(icons, progress, speed, graph);
                    let n = frame(&ctx, &mut a);
                    assert!(
                        n > 80,
                        "estilo {}/{:?} no pintó la ventana ({n} formas)",
                        icons.label(),
                        progress.label()
                    );
                }
            }
        }
    }
}

#[test]
fn pestana_apariencia_con_estilos_y_vista_previa_se_dibuja() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    a.__test_settings_tab(1);
    let mut raw = RawInput::default();
    raw.screen_rect =
        Some(Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 820.0)));
    for _ in 0..2 {
        let out = ctx.run_ui(raw.clone(), |ui| a.draw(ui));
        assert!(out.shapes.len() > 150, "la pestaña Apariencia no pintó nada");
        out.drop_without_applying_deltas();
    }
    // Con otro juego de estilos la vista previa tampoco debe fallar.
    a.__test_styles(
        torrentio::config::IconStyle::Neon,
        torrentio::config::ProgressStyle::Blocks,
        torrentio::config::SpeedBarStyle::Side,
        torrentio::config::GraphStyle::Bars,
    );
    for _ in 0..2 {
        let out = ctx.run_ui(raw.clone(), |ui| a.draw(ui));
        assert!(out.shapes.len() > 150);
        out.drop_without_applying_deltas();
    }
}
