//! Ventanas y diálogos: añadir torrent, ajustes, límites y confirmaciones.

use super::*;
use egui::{Align2, FontFamily, FontId, Rect};
use egui::{Color32, CornerRadius, RichText, Stroke};

pub struct Dialogs {
    pub delete: Option<Vec<String>>,
    pub delete_files: bool,
    pub location: Option<(Vec<String>, String)>,
    pub speed_limit: Option<(Vec<String>, u64, u64)>,
    pub new_category: Option<(Vec<String>, String)>,
    pub add_tag: Option<(Vec<String>, String)>,
    pub limits: Option<(i64, i64)>,
    pub share_limits: Option<(Vec<String>, f64, i64)>,
    pub rename: Option<(String, String)>,
}

impl Default for Dialogs {
    fn default() -> Self {
        Self {
            delete: None,
            // Por defecto se marcan también los archivos: es lo que se espera al
            // borrar un torrent desde un cliente, y evita dejar datos huérfanos.
            delete_files: true,
            location: None,
            speed_limit: None,
            new_category: None,
            add_tag: None,
            limits: None,
            share_limits: None,
            rename: None,
        }
    }
}

impl TorrentioApp {
    pub(crate) fn dialogs_ui(&mut self, ctx: &egui::Context) {
        self.wizard_window(ctx);
        self.add_dialog(ctx);
        self.settings_dialog(ctx);
        self.delete_dialog(ctx);
        self.location_dialog(ctx);
        self.speed_dialog(ctx);
        self.category_dialog(ctx);
        self.tag_dialog(ctx);
        self.limits_dialog(ctx);
        self.share_limits_dialog(ctx);
        self.rename_dialog(ctx);
    }

    pub(crate) fn window_frame(&self) -> egui::Frame {
        let p = self.pal;
        egui::Frame::NONE
            .fill(p.panel2)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(14))
            .shadow(egui::epaint::Shadow {
                offset: [0, 10],
                blur: 30,
                spread: 0,
                color: Color32::from_black_alpha(110),
            })
    }

    // ------------------------------------------------------------ añadir

    /// Pestaña «Sistema»: asociaciones de `.torrent` y `magnet:` con Torrentio.
    fn system_tab(&mut self, ui: &mut Ui) {
        let p = self.pal;
        if self.last_assoc.elapsed() > std::time::Duration::from_secs(2) || self.assoc.is_none() {
            self.last_assoc = std::time::Instant::now();
            self.assoc = Some(crate::assoc::status());
        }
        let st = self.assoc.clone().unwrap_or_default();

        ui.add_space(4.0);
        ui.label(
            RichText::new("Asociaciones de archivos")
                .size(self.cfg.ui.font_size + 1.0)
                .strong(),
        );
        ui.label(
            RichText::new(
                "Hace que al abrir un `.torrent` o un enlace `magnet:` del navegador se \
                 abra Torrentio y aparezca el diálogo de añadir. Se escribe solo para tu \
                 usuario de Windows (no hace falta administrador).",
            )
            .size(self.cfg.ui.font_size - 1.5)
            .color(p.muted),
        );
        ui.add_space(10.0);

        if !st.supported {
            ui.label(
                RichText::new("Esta función solo está disponible en Windows.")
                    .color(p.muted),
            );
            return;
        }

        let mut action: Option<(crate::assoc::Kind, bool)> = None;
        for (kind, titulo, activo, bloqueo) in [
            (
                crate::assoc::Kind::Torrent,
                "Archivos .torrent",
                st.torrent,
                st.torrent_blocked_by().map(|s| s.to_string()),
            ),
            (
                crate::assoc::Kind::Magnet,
                "Enlaces magnet:",
                st.magnet,
                st.magnet_blocked_by().map(|s| s.to_string()),
            ),
        ] {
            Frame::NONE
                .fill(p.panel2)
                .stroke(Stroke::new(1.0, p.border))
                .inner_margin(Margin::symmetric(10, 8))
                .corner_radius(CornerRadius::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                        let icon = if kind == crate::assoc::Kind::Torrent {
                            "files"
                        } else {
                            "magnet"
                        };
                        self.icons.paint_at(ui.painter(), icon, rect);
                        ui.label(
                            RichText::new(titulo)
                                .size(self.cfg.ui.font_size)
                                .strong(),
                        );
                        if activo {
                            ui.label(
                                RichText::new("● asociado a Torrentio")
                                    .size(self.cfg.ui.font_size - 2.0)
                                    .color(p.ok),
                            );
                        } else {
                            ui.label(
                                RichText::new("○ sin asociar")
                                    .size(self.cfg.ui.font_size - 2.0)
                                    .color(p.muted),
                            );
                        }
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if activo {
                                    if ui.button("Quitar").clicked() {
                                        action = Some((kind, false));
                                    }
                                } else if ui
                                    .add(egui::Button::new(
                                        RichText::new("Asociar").strong().color(p.accent),
                                    ))
                                    .clicked()
                                {
                                    action = Some((kind, true));
                                }
                            },
                        );
                    });
                    if let Some(prog) = &bloqueo {
                        ui.label(
                            RichText::new(format!(
                                "Windows tiene fijada otra aplicación para este tipo ({prog}). \
                                 Para que mande Torrentio, elígela en Aplicaciones \
                                 predeterminadas."
                            ))
                            .size(self.cfg.ui.font_size - 2.5)
                            .color(p.warn),
                        );
                    }
                });
            ui.add_space(6.0);
        }

        if let Some((kind, on)) = action {
            let res = if on {
                crate::assoc::associate(kind)
            } else {
                crate::assoc::remove(kind)
            };
            let nombre = if kind == crate::assoc::Kind::Torrent {
                ".torrent"
            } else {
                "magnet:"
            };
            match res {
                Ok(()) => {
                    self.assoc_msg = Some((
                        if on {
                            format!("{nombre} asociado a Torrentio")
                        } else {
                            format!("{nombre} ya no está asociado")
                        },
                        false,
                    ));
                }
                Err(e) => self.assoc_msg = Some((format!("No se pudo cambiar: {e}"), true)),
            }
            self.last_assoc = std::time::Instant::now() - std::time::Duration::from_secs(30);
            self.assoc = Some(crate::assoc::status());
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::image_and_text(
                    egui::Image::new((
                        self.icons.tex("settings").unwrap_or_default(),
                        egui::vec2(15.0, 15.0),
                    )),
                    RichText::new("Abrir Aplicaciones predeterminadas"),
                ))
                .clicked()
            {
                if let Err(e) = crate::assoc::open_default_apps() {
                    self.assoc_msg = Some((e, true));
                }
            }
            if ui
                .add(egui::Button::image_and_text(
                    egui::Image::new((
                        self.icons.tex("refresh").unwrap_or_default(),
                        egui::vec2(15.0, 15.0),
                    )),
                    RichText::new("Comprobar"),
                ))
                .clicked()
            {
                self.assoc = Some(crate::assoc::status());
            }
        });

        if let Some((msg, err)) = self.assoc_msg.clone() {
            ui.add_space(6.0);
            ui.label(
                RichText::new(msg)
                    .size(self.cfg.ui.font_size - 1.5)
                    .color(if err { p.danger } else { p.ok }),
            );
        }

        ui.add_space(12.0);
        ui.separator();
        ui.label(
            RichText::new("Guardado de la configuración")
                .size(self.cfg.ui.font_size + 1.0)
                .strong(),
        );
        let info = crate::config::file_info();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Datos en: {}", crate::config::data_dir().display()))
                    .size(self.cfg.ui.font_size - 2.0)
                    .color(p.muted),
            );
            if ui
                .add(egui::Button::new(RichText::new("Abrir carpeta")).frame(false))
                .clicked()
            {
                self.open_data_dir();
            }
        });
        ui.label(
            RichText::new(if info.exists {
                format!(
                    "config.json · {:.1} KB · modificado {}",
                    info.size as f64 / 1024.0,
                    info.modified.clone().unwrap_or_else(|| "—".into())
                )
            } else {
                "config.json todavía no existe (se creará al guardar)".to_string()
            })
            .size(self.cfg.ui.font_size - 2.0)
            .color(if info.exists { p.ok } else { p.warn }),
        );
        ui.label(
            RichText::new(if crate::config::is_portable() {
                "Modo portable: se guarda junto al ejecutable."
            } else {
                "Modo instalado: se guarda en %APPDATA%\\Torrentio."
            })
            .size(self.cfg.ui.font_size - 2.5)
            .color(p.muted),
        );

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::image_and_text(
                    egui::Image::new((
                        self.icons.tex("check").unwrap_or_default(),
                        egui::vec2(15.0, 15.0),
                    )),
                    RichText::new("Guardar ahora"),
                ))
                .clicked()
            {
                match self.save_cfg() {
                    Ok(()) => {
                        self.assoc_msg = Some((
                            format!(
                                "Configuración guardada en {}",
                                crate::config::config_path().display()
                            ),
                            false,
                        ))
                    }
                    Err(e) => self.assoc_msg = Some((format!("Fallo al guardar: {e}"), true)),
                }
                self.last_assoc =
                    std::time::Instant::now() - std::time::Duration::from_secs(30);
            }
            if let Some((t, res)) = self.last_save.clone() {
                let segs = t.elapsed().as_secs();
                let (txt, ok) = match res {
                    Ok(()) => (
                        format!("Último guardado: hace {segs} s, correcto"),
                        true,
                    ),
                    Err(e) => (format!("Último guardado falló: {e}"), false),
                };
                ui.label(
                    RichText::new(txt)
                        .size(self.cfg.ui.font_size - 2.0)
                        .color(if ok { p.ok } else { p.danger }),
                );
            }
        });

        ui.add_space(12.0);
        ui.separator();
        ui.label(
            RichText::new("Actualizaciones")
                .size(self.cfg.ui.font_size + 1.0)
                .strong(),
        );
        ui.horizontal(|ui| {
            ui.label("Repositorio GitHub");
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.cfg.update_repo)
                    .hint_text("usuario/proyecto")
                    .desired_width(260.0),
            );
            if r.changed() {
                let _ = self.save_cfg();
            }
            if ui.button("Buscar ahora").clicked() {
                self.update_started = false;
                self.update = None;
                self.start_update_check();
            }
        });
        match &self.update {
            Some(rel) => {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Nueva versión disponible: v{}", rel.version))
                            .color(p.accent),
                    );
                    if !rel.url.is_empty() && ui.button("Abrir descarga").clicked() {
                        self.open_url(&rel.url);
                    }
                });
            }
            None => {
                ui.label(
                    RichText::new(format!(
                        "Versión actual v{} · se comprueba al arrancar",
                        env!("CARGO_PKG_VERSION")
                    ))
                    .size(self.cfg.ui.font_size - 2.5)
                    .color(p.muted),
                );
            }
        }

        ui.add_space(10.0);
        ui.separator();
        ui.label(
            RichText::new(format!("Ejecutable: {}", st.exe))
                .size(self.cfg.ui.font_size - 2.5)
                .color(p.muted),
        );
        ui.label(
            RichText::new(
                "Si usas la versión portable, mueve la carpeta antes de asociar: Windows \
                 guarda la ruta completa del ejecutable.",
            )
            .size(self.cfg.ui.font_size - 2.5)
            .color(p.muted),
        );
    }

    fn add_dialog(&mut self, ctx: &egui::Context) {
        if !self.add.open {
            return;
        }
        let p = self.pal;
        let mut open = true;
        let mut submit = false;
        egui::Window::new(RichText::new("Añadir torrent").strong())
            .open(&mut open)
            .resizable(true)
            .default_width(560.0)
            .frame(self.window_frame())
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());
                ui.label(RichText::new("Enlaces magnet o URLs (uno por línea)").size(self.cfg.ui.font_size - 1.0).color(p.muted));
                ui.add(
                    egui::TextEdit::multiline(&mut self.add.urls)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .hint_text("magnet:?xt=urn:btih:…"),
                );
                ui.add_space(6.0);

                // Archivos cargados (arrastrados o elegidos con la ruta de abajo).
                if !self.add.files.is_empty() {
                    let files = self.add.files.clone();
                    let mut remove: Option<usize> = None;
                    for (i, (name, bytes)) in files.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
                            self.icons.paint_at(ui.painter(), "files", rect);
                            ui.label(
                                RichText::new(name)
                                    .size(self.cfg.ui.font_size - 0.5)
                                    .color(p.text),
                            );
                            ui.label(
                                RichText::new(format!("· {}", crate::format::bytes(bytes.len() as u64)))
                                    .size(self.cfg.ui.font_size - 2.0)
                                    .color(p.muted),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Quitar")
                                            .size(self.cfg.ui.font_size - 2.0)
                                            .color(p.danger),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        self.add.files.remove(i);
                    }
                }

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Archivo .torrent:").color(p.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.file_path)
                            .hint_text("ruta\\al\\archivo.torrent")
                            .desired_width(300.0),
                    );
                    if ui.button("Cargar").clicked() {
                        let path = self.add.file_path.trim().to_string();
                        if !path.is_empty() {
                            match std::fs::read(&path) {
                                Ok(bytes) => {
                                    let name = std::path::Path::new(&path)
                                        .file_name()
                                        .map(|f| f.to_string_lossy().to_string())
                                        .unwrap_or_else(|| "torrent".into());
                                    self.add.files.push((name, bytes));
                                    self.add.file_path.clear();
                                }
                                Err(e) => self.toast(format!("No se pudo leer: {e}"), true),
                            }
                        }
                    }
                });
                ui.label(
                    RichText::new(
                        "Puedes arrastrar uno o varios .torrent a la ventana, tanto aquí \
                         como al listado.",
                    )
                    .size(self.cfg.ui.font_size - 2.5)
                    .color(p.muted),
                );

                ui.separator();
                egui::Grid::new("addgrid")
                    .num_columns(2)
                    .spacing(egui::vec2(10.0, 8.0))
                    .show(ui, |ui| {
                        ui.label("Ruta de guardado");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.add.save_path)
                                .hint_text("(la predeterminada)")
                                .desired_width(340.0),
                        );
                        ui.end_row();

                        ui.label("Categoría");
                        ui.horizontal(|ui| {
                            let cats: Vec<String> = self
                                .view
                                .as_ref()
                                .map(|v| v.snap.categories.keys().cloned().collect())
                                .unwrap_or_default();
                            egui::ComboBox::from_id_salt("addcat")
                                .selected_text(if self.add.category.is_empty() {
                                    "—".to_string()
                                } else {
                                    self.add.category.clone()
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.add.category,
                                        String::new(),
                                        "—",
                                    );
                                    for c in cats {
                                        ui.selectable_value(
                                            &mut self.add.category,
                                            c.clone(),
                                            c,
                                        );
                                    }
                                });
                            if ui.small_button("Nueva…").clicked() {
                                self.dialogs.new_category =
                                    Some((Vec::new(), String::new()));
                            }
                        });
                        ui.end_row();

                        ui.label("Etiquetas");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.add.tags)
                                .hint_text("separadas por comas")
                                .desired_width(340.0),
                        );
                        ui.end_row();
                    });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.add.paused, "Empezar pausado");
                    ui.checkbox(&mut self.add.sequential, "Descarga secuencial");
                    ui.checkbox(&mut self.add.skip_checking, "Saltar comprobación");
                });

                ui.add_space(10.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let has_source =
                            !self.add.urls.trim().is_empty() || !self.add.files.is_empty();
                        if ui
                            .add_enabled(
                                has_source,
                                egui::Button::new(RichText::new("Añadir").strong()),
                            )
                            .clicked()
                        {
                            submit = true;
                        }
                        if ui.button("Cancelar").clicked() {
                            self.add.open = false;
                        }
                    });
                });
            });

        if submit {
            let urls: Vec<String> = self
                .add
                .urls
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            let files = self.add.files.clone();
            let mut sent = 0usize;
            if !urls.is_empty() {
                self.send(Cmd::AddTorrent {
                    urls,
                    file: None,
                    save_path: self.add.save_path.trim().to_string(),
                    category: self.add.category.clone(),
                    tags: self.add.tags.clone(),
                    paused: self.add.paused,
                    sequential: self.add.sequential,
                    skip_checking: self.add.skip_checking,
                });
                sent += 1;
            }
            for (name, bytes) in files {
                self.send(Cmd::AddTorrent {
                    urls: Vec::new(),
                    file: Some((name, bytes)),
                    save_path: self.add.save_path.trim().to_string(),
                    category: self.add.category.clone(),
                    tags: self.add.tags.clone(),
                    paused: self.add.paused,
                    sequential: self.add.sequential,
                    skip_checking: self.add.skip_checking,
                });
                sent += 1;
            }
            self.add.open = false;
            self.add.urls.clear();
            self.add.files.clear();
            self.add.file_path.clear();
            self.toast(
                if sent > 1 {
                    format!("{sent} torrents enviados")
                } else {
                    "Torrent enviado".to_string()
                },
                false,
            );
        }
        if !open {
            self.add.open = false;
        }
    }

    // ------------------------------------------------------------ ajustes

    fn settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.settings.open {
            self.settings.was_open = false;
            return;
        }
        // Al abrirse por primera vez se coloca en el centro de la ventana; a
        // partir de ahí el usuario puede arrastrarla a su gusto.
        if !self.settings.was_open {
            self.settings.was_open = true;
            self.settings.center_pending = true;
        }
        let p = self.pal;
        let mut open = true;
        let mut win = egui::Window::new(RichText::new("Ajustes").strong())
            .open(&mut open)
            .resizable(true)
            .default_width(620.0)
            .min_width(520.0)
            .frame(self.window_frame());
        if self.settings.center_pending {
            let screen = ctx.content_rect();
            let est = egui::vec2(640.0_f32.min(screen.width() - 20.0), 560.0_f32.min(screen.height() - 20.0));
            win = win.current_pos(screen.center() - est / 2.0);
            self.settings.center_pending = false;
        }
        win
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());
                ui.horizontal(|ui| {
                    for (i, label) in ["Instancias", "Apariencia", "Sistema"]
                        .iter()
                        .enumerate()
                    {
                        let sel = self.settings.tab == i;
                        let resp = ui.add(
                            egui::Button::new(RichText::new(*label).color(if sel {
                                p.text
                            } else {
                                p.muted
                            }))
                            .frame(false),
                        );
                        if resp.clicked() {
                            self.settings.tab = i;
                        }
                        if sel {
                            let r = resp.rect;
                            ui.painter().rect_filled(
                                egui::Rect::from_min_max(
                                    egui::pos2(r.left(), r.bottom()),
                                    egui::pos2(r.right(), r.bottom() + 2.0),
                                ),
                                CornerRadius::same(1),
                                p.accent,
                            );
                        }
                    }
                });
                ui.separator();
                match self.settings.tab {
                    0 => self.instances_tab(ui),
                    1 => self.appearance_tab(ui),
                    _ => self.system_tab(ui),
                }
            });
        if !open {
            self.settings.open = false;
        }
    }

    fn instances_tab(&mut self, ui: &mut Ui) {
        let p = self.pal;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Instancias de qBittorrent").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button("Asistente")
                    .on_hover_text("Configurar una instancia paso a paso")
                    .clicked()
                {
                    self.wizard = Some(WizardState::new());
                }
                if ui.button("+ Añadir").clicked() {
                    self.settings.editing = Some(EditInstance {
                        kind: crate::config::ClientKind::Qbittorrent,
                        cert_pem: String::new(),
                        id: new_id(),
                        name: format!("Instancia {}", self.cfg.instances.len() + 1),
                        url: "http://127.0.0.1:8080".into(),
                        user: "admin".into(),
                        pass: String::new(),
                        insecure: false,
                        proxy_user: String::new(),
                        proxy_pass: String::new(),
                        poll_ms: 1500,
                    });
                }
            });
        });
        ui.add_space(4.0);

        let ids: Vec<String> = self.cfg.instances.iter().map(|i| i.id.clone()).collect();
        for id in ids {
            let Some(inst) = self.cfg.instance(&id).cloned() else {
                continue;
            };
            let conn = self
                .workers
                .get(&id)
                .map(|w| w.view().conn)
                .unwrap_or(Conn::Disconnected);
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                        let dot = match conn {
                            Conn::Online => p.ok,
                            Conn::Connecting => p.warn,
                            Conn::Error => p.danger,
                            Conn::Disconnected => p.muted,
                        };
                        ui.painter().circle_filled(rect.center(), 4.5, dot);
                        ui.label(RichText::new(&inst.name).strong());
                        ui.label(
                            RichText::new(inst.kind.short())
                                .size(self.cfg.ui.font_size - 2.0)
                                .color(p.accent),
                        );
                        ui.label(RichText::new(&inst.base_url).size(self.cfg.ui.font_size - 1.5).color(p.muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Eliminar").color(p.danger),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                self.cfg.instances.retain(|i| i.id != id);
                                self.workers.remove(&id);
                                if self.cfg.active.as_deref() == Some(id.as_str()) {
                                    self.cfg.active =
                                        self.cfg.instances.first().map(|i| i.id.clone());
                                }
                                let _ = self.save_cfg();
                                self.sync_workers();
                            }
                            if ui
                                .add(egui::Button::new("Editar").frame(false))
                                .clicked()
                            {
                                self.settings.editing = Some(EditInstance::from_cfg(&inst));
                            }
                            if ui
                                .add(egui::Button::new("Activar").frame(false))
                                .clicked()
                            {
                                self.cfg.active = Some(id.clone());
                                let _ = self.save_cfg();
                            }
                        });
                    });
                });
            ui.add_space(4.0);
        }

        if self.cfg.instances.is_empty() {
            ui.label(RichText::new("Todavía no hay instancias.").color(p.muted));
        }

        // formulario de edición
        if self.settings.editing.is_some() {
            let mut ed = self.settings.editing.clone().unwrap();
            ui.add_space(10.0);
            ui.separator();
            ui.label(
                RichText::new(if ed.id.is_empty() || self.cfg.instance(&ed.id).is_none() {
                    "Nueva instancia"
                } else {
                    "Editar instancia"
                })
                .strong(),
            );
            egui::Grid::new("instform")
                .num_columns(2)
                .spacing(egui::vec2(10.0, 6.0))
                .show(ui, |ui| {
                    ui.label("Cliente");
                    egui::ComboBox::from_id_salt("instkind")
                        .selected_text(RichText::new(ed.kind.label()).color(p.text))
                        .width(360.0)
                        .show_ui(ui, |ui| {
                            for k in crate::config::ClientKind::ALL {
                                if ui
                                    .selectable_label(ed.kind == k, k.label())
                                    .clicked()
                                {
                                    if ed.url.trim().is_empty()
                                        || ed.url == ed.kind.default_url()
                                    {
                                        ed.url = k.default_url().to_string();
                                    }
                                    if ed.name.trim().is_empty()
                                        || ed.name == format!("Mi {}", ed.kind.short())
                                    {
                                        ed.name = format!("Mi {}", k.short());
                                    }
                                    ed.kind = k;
                                }
                            }
                        });
                    ui.end_row();

                    ui.label("Nombre");
                    ui.add(egui::TextEdit::singleline(&mut ed.name).desired_width(360.0));
                    ui.end_row();

                    ui.label("URL de la WebUI")
                        .on_hover_text("Acepta subrutas tras un proxy inverso, p. ej. https://nas.local/qbt/");
                    ui.add(
                        egui::TextEdit::singleline(&mut ed.url)
                            .hint_text("http://192.168.1.20:8080")
                            .desired_width(360.0),
                    );
                    ui.end_row();

                    ui.label("Usuario");
                    ui.add(egui::TextEdit::singleline(&mut ed.user).desired_width(360.0));
                    ui.end_row();

                    ui.label("Contraseña");
                    ui.add(
                        egui::TextEdit::singleline(&mut ed.pass)
                            .password(true)
                            .desired_width(360.0),
                    );
                    ui.end_row();

                    ui.label("");
                    ui.label(
                        RichText::new(
                            "Deja usuario y contraseña vacíos si la WebUI permite acceso sin \
                             autenticación desde tu subred.",
                        )
                        .size(self.cfg.ui.font_size - 2.5)
                        .color(p.muted),
                    );
                    ui.end_row();

                    ui.label("Intervalo de sondeo");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut ed.poll_ms)
                                .range(500..=60_000)
                                .suffix(" ms"),
                        );
                        ui.label(
                            RichText::new("(500–60000)")
                                .size(self.cfg.ui.font_size - 2.5)
                                .color(p.muted),
                        );
                    });
                    ui.end_row();

                    ui.label("Opciones");
                    ui.vertical(|ui| {
                        ui.checkbox(&mut ed.insecure, "Aceptar certificado TLS no válido");
                        ui.horizontal(|ui| {
                            ui.label("Certificado TLS (PEM)");
                            ui.add(
                                egui::TextEdit::singleline(&mut ed.cert_pem)
                                    .hint_text("opcional: ruta a ca.pem")
                                    .desired_width(240.0),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("Proxy (usuario)");
                            ui.add(
                                egui::TextEdit::singleline(&mut ed.proxy_user)
                                    .desired_width(130.0)
                                    .hint_text("opcional"),
                            );
                            ui.label("Contraseña");
                            ui.add(
                                egui::TextEdit::singleline(&mut ed.proxy_pass)
                                    .password(true)
                                    .desired_width(130.0),
                            );
                        });
                    });
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !self.settings.diag_running,
                        egui::Button::new(if self.settings.diag_running {
                            "Diagnosticando…"
                        } else {
                            "Diagnosticar conexión"
                        }),
                    )
                    .on_hover_text("Comprueba DNS, puerto TCP, login y versión de la WebUI")
                    .clicked()
                {
                    self.start_diag(&ed);
                }
                if ui.add(egui::Button::new(RichText::new("Guardar").strong())).clicked() {
                    let saved = ed.clone();
                    self.save_instance(&saved);
                }
                if ui.button("Cancelar").clicked() {
                    self.settings.editing = None;
                }
            });

            let diag = self.settings.diag.lock().ok().and_then(|g| g.clone());
            if let Some(steps) = diag {
                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        for st in &steps {
                            ui.horizontal_wrapped(|ui| {
                                self.icons.draw(
                                    ui,
                                    if st.ok { "check" } else { "error" },
                                    14.0,
                                );
                                ui.label(
                                    RichText::new(format!("{}:", st.label))
                                        .size(self.cfg.ui.font_size - 1.0)
                                        .color(if st.ok { p.text_dim } else { p.danger }),
                                );
                                ui.label(
                                    RichText::new(&st.detail)
                                        .size(self.cfg.ui.font_size - 1.0)
                                        .color(if st.ok { p.text } else { p.danger }),
                                );
                            });
                        }
                        ui.add_space(4.0);
                        if ui.button("Copiar diagnóstico").clicked() {
                            let text = steps
                                .iter()
                                .map(|s| format!("[{}] {}: {}", if s.ok { "OK" } else { "FALLA" }, s.label, s.detail))
                                .collect::<Vec<_>>()
                                .join("\n");
                            ui.ctx().copy_text(text);
                        }
                    });
            }
            if self.settings.editing.is_some() {
                self.settings.editing = Some(ed);
            }
        }
    }

    fn start_diag(&mut self, ed: &EditInstance) {
        if let Ok(mut g) = self.settings.diag.lock() {
            *g = None;
        }
        self.settings.diag_running = true;
        let arc = self.settings.diag.clone();
        let url = ed.url.clone();
        let user = ed.user.clone();
        let pass = ed.pass.clone();
        let insecure = ed.insecure;
        let kind = ed.kind;
        std::thread::spawn(move || {
            let steps = if kind == crate::config::ClientKind::Qbittorrent {
                crate::api::diagnose(&url, &user, &pass, insecure)
            } else {
                crate::backends::diagnose_generic(kind, &url, &user, &pass, insecure)
            };
            if let Ok(mut g) = arc.lock() {
                *g = Some(steps);
            }
        });
    }

    pub(crate) fn save_instance(&mut self, ed: &EditInstance) {
        let cfg = InstanceCfg {
            kind: ed.kind,
            id: if ed.id.is_empty() {
                new_id()
            } else {
                ed.id.clone()
            },
            name: if ed.name.trim().is_empty() {
                "qBittorrent".into()
            } else {
                ed.name.trim().to_string()
            },
            base_url: crate::api::normalize_base(&ed.url),
            username: ed.user.trim().to_string(),
            password: crate::secrets::seal(ed.pass.trim_end_matches(['\r', '\n'])),
            insecure_tls: ed.insecure,
            proxy_user: ed.proxy_user.clone(),
            proxy_pass: ed.proxy_pass.clone(),
            poll_ms: ed.poll_ms.clamp(500, 60_000),
            columns: Vec::new(),
            hidden_columns: Vec::new(),
            sort: None,
            widths: Vec::new(),
            cert_pem: ed.cert_pem.clone(),
        };
        if cfg.base_url.is_empty() {
            self.toast("La URL no puede estar vacía", true);
            return;
        }
        match self.cfg.instance_mut(&cfg.id) {
            Some(existing) => {
                existing.kind = cfg.kind;
                existing.name = cfg.name.clone();
                existing.base_url = cfg.base_url.clone();
                existing.username = cfg.username.clone();
                existing.password = cfg.password.clone();
                existing.insecure_tls = cfg.insecure_tls;
                existing.proxy_user = cfg.proxy_user.clone();
                existing.proxy_pass = cfg.proxy_pass.clone();
                existing.poll_ms = cfg.poll_ms;
            }
            None => self.cfg.instances.push(cfg.clone()),
        }
        if self.cfg.active.is_none() {
            self.cfg.active = Some(cfg.id.clone());
        }
        let _ = self.save_cfg();
        self.restart_worker(&cfg.id);
        self.settings.editing = None;
        self.toast("Instancia guardada", false);
    }

    fn appearance_tab(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let mut changed = false;

        ui.label(RichText::new("Tema").strong());
        ui.horizontal(|ui| {
            for (mode, label, icon) in [
                (ThemeMode::Dark, "Oscuro", "moon"),
                (ThemeMode::Light, "Claro", "sun"),
                (ThemeMode::System, "Sistema", "settings"),
            ] {
                let sel = self.cfg.ui.theme == mode;
                let resp = ui.add(
                    egui::Button::image_and_text(
                        egui::Image::new((
                            self.icons.tex(icon).unwrap_or_default(),
                            egui::vec2(15.0, 15.0),
                        )),
                        RichText::new(label).color(if sel { p.text } else { p.text_dim }),
                    )
                    .selected(sel),
                );
                if resp.clicked() && !sel {
                    self.cfg.ui.theme = mode;
                    changed = true;
                }
            }
        });

        ui.add_space(10.0);
        ui.label(RichText::new("Color de acento").strong());
        ui.horizontal(|ui| {
            for (key, label) in crate::theme::ACCENTS {
                let color = crate::theme::accent_color(key);
                let sel = self.cfg.ui.accent == *key;
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(26.0, 26.0), Sense::click());
                ui.painter().circle_filled(rect.center(), 11.0, color);
                if sel {
                    ui.painter()
                        .circle_stroke(rect.center(), 13.0, Stroke::new(2.0, p.text));
                }
                if resp.clicked() {
                    self.cfg.ui.accent = key.to_string();
                    changed = true;
                }
                resp.on_hover_text(*label);
            }
        });

        ui.add_space(10.0);
        ui.label(RichText::new("Tipografía").strong());
        ui.horizontal(|ui| {
            let current = self.cfg.ui.font.clone();
            egui::ComboBox::from_id_salt("fontcombo")
                .width(220.0)
                .selected_text(current.clone())
                .show_ui(ui, |ui| {
                    for (name, _, _, _) in crate::theme::FONTS {
                        if ui
                            .selectable_label(current == *name, *name)
                            .clicked()
                        {
                            self.cfg.ui.font = name.to_string();
                            changed = true;
                        }
                    }
                });
            ui.add(
                egui::Slider::new(&mut self.cfg.ui.font_size, 11.0..=18.0)
                    .text("px")
                    .step_by(1.0),
            );
            if ui.button("Restablecer").clicked() {
                self.cfg.ui.font = "Segoe UI".into();
                self.cfg.ui.font_size = 13.0;
                changed = true;
            }
        });

        ui.add_space(10.0);
        ui.label(RichText::new("Columnas").strong());
        ui.horizontal(|ui| {
            let mut auto = self.cfg.ui.auto_fit_columns;
            if ui
                .checkbox(
                    &mut auto,
                    "Autoajustar las columnas al tamaño de la ventana",
                )
                .on_hover_text(
                    "Reparte el ancho disponible en cada momento: Nombre recibe el mayor \
                     espacio y nunca aparece barra de desplazamiento horizontal. Al arrastrar \
                     un separador se desactiva para no pelearse con tu ancho manual.",
                )
                .changed()
            {
                self.cfg.ui.auto_fit_columns = auto;
                changed = true;
            }
            if ui.button("Restablecer anchos").clicked() {
                self.cols.widths.clear();
                self.cfg.ui.auto_fit_columns = true;
                self.save_columns();
                changed = true;
            }
        });

        ui.add_space(10.0);
        ui.label(RichText::new("Estilos visuales").strong());
        ui.horizontal(|ui| {
            ui.label("Iconos");
            egui::ComboBox::from_id_salt("iconstyle")
                .width(130.0)
                .selected_text(self.cfg.ui.icon_style.label())
                .show_ui(ui, |ui| {
                    for st in crate::config::IconStyle::ALL {
                        if ui
                            .selectable_label(self.cfg.ui.icon_style == st, st.label())
                            .clicked()
                        {
                            self.cfg.ui.icon_style = st;
                            changed = true;
                        }
                    }
                });
            ui.label("Barra de progreso");
            egui::ComboBox::from_id_salt("progstyle")
                .width(130.0)
                .selected_text(self.cfg.ui.progress_style.label())
                .show_ui(ui, |ui| {
                    for st in crate::config::ProgressStyle::ALL {
                        if ui
                            .selectable_label(self.cfg.ui.progress_style == st, st.label())
                            .clicked()
                        {
                            self.cfg.ui.progress_style = st;
                            changed = true;
                        }
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label("Minibarra de velocidad");
            egui::ComboBox::from_id_salt("speedbarstyle")
                .width(130.0)
                .selected_text(self.cfg.ui.speed_bar_style.label())
                .show_ui(ui, |ui| {
                    for st in crate::config::SpeedBarStyle::ALL {
                        if ui
                            .selectable_label(self.cfg.ui.speed_bar_style == st, st.label())
                            .clicked()
                        {
                            self.cfg.ui.speed_bar_style = st;
                            changed = true;
                        }
                    }
                });
            ui.label("Mini gráfico");
            egui::ComboBox::from_id_salt("graphstyle")
                .width(130.0)
                .selected_text(self.cfg.ui.graph_style.label())
                .show_ui(ui, |ui| {
                    for st in crate::config::GraphStyle::ALL {
                        if ui
                            .selectable_label(self.cfg.ui.graph_style == st, st.label())
                            .clicked()
                        {
                            self.cfg.ui.graph_style = st;
                            changed = true;
                        }
                    }
                });
        });

        // Vista previa con los estilos elegidos.
        ui.add_space(6.0);
        self.style_preview(ui);

        ui.add_space(10.0);
        ui.label(RichText::new("Densidad").strong());
        ui.horizontal(|ui| {
            let mut compact = self.cfg.ui.compact;
            if ui.checkbox(&mut compact, "Filas compactas").changed() {
                self.cfg.ui.compact = compact;
                changed = true;
            }
            let mut graph = self.cfg.ui.show_graph;
            if ui.checkbox(&mut graph, "Mini gráfico de velocidad").changed() {
                self.cfg.ui.show_graph = graph;
                changed = true;
            }
            let mut icons = self.cfg.ui.show_state_icons;
            if ui
                .checkbox(&mut icons, "Iconos de estado en la lista")
                .changed()
            {
                self.cfg.ui.show_state_icons = icons;
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            let mut tray = self.cfg.ui.close_to_tray;
            if ui
                .checkbox(&mut tray, "Al cerrar, seguir en la bandeja del sistema")
                .on_hover_text(
                    "La X y Alt+F4 no terminan el programa: se oculta junto al reloj. \
                     Sal del todo desde el menú del icono de la bandeja.",
                )
                .changed()
            {
                self.cfg.ui.close_to_tray = tray;
                changed = true;
            }
            let mut startmin = self.cfg.ui.start_minimized;
            if ui
                .checkbox(&mut startmin, "Arrancar minimizado en la bandeja")
                .changed()
            {
                self.cfg.ui.start_minimized = startmin;
                changed = true;
            }
            let mut notify = self.cfg.ui.notify_on_finish;
            if ui
                .checkbox(&mut notify, "Avisar al terminar una descarga")
                .changed()
            {
                self.cfg.ui.notify_on_finish = notify;
                changed = true;
            }
            if self.tray.is_none() {
                ui.label(
                    RichText::new("(bandeja no disponible: se minimiza a la barra de tareas)")
                        .size(self.cfg.ui.font_size - 2.5)
                        .color(p.muted),
                );
            }
        });

        ui.add_space(14.0);
        ui.separator();
        ui.label(
            RichText::new(format!(
                "Datos en: {}",
                crate::config::data_dir().display()
            ))
            .size(self.cfg.ui.font_size - 2.0)
            .color(p.muted),
        );
        ui.label(
            RichText::new(if crate::config::data_dir().ends_with("config") {
                "Modo portable: la configuración vive junto al ejecutable."
            } else {
                "Modo instalado: la configuración vive en %APPDATA%."
            })
            .size(self.cfg.ui.font_size - 2.0)
            .color(p.muted),
        );

        if changed {
            let _ = self.save_cfg();
            self.apply_ui();
        }
    }

    /// Muestra una fila de ejemplo con la barra de progreso, la minibarra de
    /// velocidad y el mini gráfico en el estilo seleccionado.
    fn style_preview(&self, ui: &mut Ui) {
        let p = self.pal;
        let w = ui.available_width().min(520.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 30.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(5), p.panel2);
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        let pad = 8.0;
        // Barra de progreso de ejemplo (62 %).
        let bar_w = (w * 0.34).clamp(90.0, 190.0);
        let bar = Rect::from_min_size(
            egui::pos2(rect.left() + pad, rect.top() + 7.0),
            egui::vec2(bar_w, 16.0),
        );
        let time = ui.input(|i| i.time) as f32;
        crate::bars::progress(
            &painter,
            bar,
            0.62,
            crate::format::progress_color(0.62),
            &p,
            self.cfg.ui.progress_style,
            false,
            time,
        );
        // Dos celdas de velocidad con la minibarra.
        let cell_w = (w * 0.13).clamp(52.0, 90.0);
        for (i, (v, frac, color)) in [
            (crate::format::speed(4_500_000), 0.7_f32, p.info),
            (crate::format::speed(950_000), 0.25_f32, p.ok),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = Rect::from_min_size(
                egui::pos2(bar.right() + 10.0 + i as f32 * (cell_w + 6.0), rect.top() + 2.0),
                egui::vec2(cell_w, rect.height() - 4.0),
            );
            crate::bars::speed_bar(&painter, cell, frac, color, &p, self.cfg.ui.speed_bar_style);
            painter.text(
                egui::pos2(cell.right() - 6.0, cell.center().y),
                Align2::RIGHT_CENTER,
                v,
                FontId::new(
                    self.cfg.ui.font_size,
                    FontFamily::Name("ui".into()),
                ),
                color,
            );
        }
        // Mini gráfico de ejemplo.
        let g = Rect::from_min_max(
            egui::pos2(rect.right() - 110.0, rect.top() + 5.0),
            egui::pos2(rect.right() - pad, rect.bottom() - 5.0),
        );
        let hist: Vec<(f32, f32)> = (0..24)
            .map(|i| {
                let a = (i as f32 * 0.55).sin().abs() * 0.8 + 0.15;
                let b = (i as f32 * 0.31 + 1.0).sin().abs() * 0.4 + 0.05;
                (a * 1_000_000.0, b * 1_000_000.0)
            })
            .collect();
        crate::bars::graph(&painter, g, &hist, &p, self.cfg.ui.graph_style);
    }

    // ------------------------------------------------------------ eliminar

    fn delete_dialog(&mut self, ctx: &egui::Context) {
        let Some(hashes) = self.dialogs.delete.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new(RichText::new("Eliminar torrent").strong())
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .resizable(false)
            .collapsible(false)
            .frame(self.window_frame())
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());
                ui.label(format!(
                    "Se van a eliminar {} torrent(s).",
                    hashes.len()
                ));
                ui.add_space(6.0);
                ui.checkbox(
                    &mut self.dialogs.delete_files,
                    "Eliminar también los archivos descargados",
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(
                            RichText::new("Eliminar").color(self.pal.danger),
                        ))
                        .clicked()
                    {
                        self.send(Cmd::Delete {
                            hashes: hashes.clone(),
                            files: self.dialogs.delete_files,
                        });
                        self.selected.clear();
                        self.dialogs.delete = None;
                        self.dialogs.delete_files = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        self.dialogs.delete = None;
                    }
                });
            });
        if !open {
            self.dialogs.delete = None;
        }
    }

    // ------------------------------------------------------------ ubicación

    fn location_dialog(&mut self, ctx: &egui::Context) {
        let Some((hashes, mut path)) = self.dialogs.location.clone() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        egui::Window::new(RichText::new("Mover ubicación").strong())
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .frame(self.window_frame())
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());
                ui.label("Nueva ruta de destino");
                ui.add(
                    egui::TextEdit::singleline(&mut path).desired_width(420.0),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Mover").clicked() {
                        apply = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        self.dialogs.location = None;
                    }
                });
            });
        if apply {
            self.send(Cmd::SetLocation {
                hashes,
                location: path,
            });
            self.dialogs.location = None;
        }
        if !open {
            self.dialogs.location = None;
        }
    }

    // ------------------------------------------------------------ límites por torrent

    fn speed_dialog(&mut self, ctx: &egui::Context) {
        let Some((hashes, mut dl, mut up)) = self.dialogs.speed_limit.clone() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        egui::Window::new(RichText::new("Límite de velocidad").strong())
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .frame(self.window_frame())
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());
                ui.label(
                    RichText::new("0 = sin límite").size(self.cfg.ui.font_size - 2.0).color(self.pal.muted),
                );
                egui::Grid::new("speedgrid")
                    .num_columns(2)
                    .spacing(egui::vec2(10.0, 8.0))
                    .show(ui, |ui| {
                        ui.label("Bajada (KB/s)");
                        ui.add(egui::DragValue::new(&mut dl).range(0..=10_000_000));
                        ui.end_row();
                        ui.label("Subida (KB/s)");
                        ui.add(egui::DragValue::new(&mut up).range(0..=10_000_000));
                        ui.end_row();
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Aplicar").clicked() {
                        apply = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        self.dialogs.speed_limit = None;
                    }
                });
            });
        if apply {
            self.send(Cmd::SetLimits {
                hashes,
                dl: Some(dl * 1024),
                up: Some(up * 1024),
            });
            self.dialogs.speed_limit = None;
        }
        if !open {
            self.dialogs.speed_limit = None;
        }
    }

    // ------------------------------------------------------------ categoría

    fn category_dialog(&mut self, ctx: &egui::Context) {
        let Some((hashes, mut name)) = self.dialogs.new_category.clone() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        egui::Window::new(RichText::new("Nueva categoría").strong())
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .frame(self.window_frame())
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());
                ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .hint_text("nombre")
                        .desired_width(260.0),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Crear").clicked() && !name.trim().is_empty() {
                        self.send(Cmd::CreateCategory {
                            name: name.trim().to_string(),
                            save_path: String::new(),
                        });
                        if !hashes.is_empty() {
                            self.send(Cmd::SetCategory {
                                hashes: hashes.clone(),
                                category: name.trim().to_string(),
                            });
                        }
                        apply = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        self.dialogs.new_category = None;
                    }
                });
            });
        if apply || !open {
            self.dialogs.new_category = None;
        }
    }

    fn tag_dialog(&mut self, ctx: &egui::Context) {
        let Some((hashes, mut name)) = self.dialogs.add_tag.clone() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        egui::Window::new(RichText::new("Añadir etiqueta").strong())
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .frame(self.window_frame())
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());
                ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .hint_text("etiqueta")
                        .desired_width(260.0),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Añadir").clicked() && !name.trim().is_empty() {
                        self.send(Cmd::CreateTags(vec![name.trim().to_string()]));
                        self.send(Cmd::AddTags {
                            hashes: hashes.clone(),
                            tags: vec![name.trim().to_string()],
                        });
                        apply = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        self.dialogs.add_tag = None;
                    }
                });
            });
        if apply || !open {
            self.dialogs.add_tag = None;
        }
    }

    // ------------------------------------------------------------ límites globales

    fn limits_dialog(&mut self, ctx: &egui::Context) {
        let Some((mut dl, mut up)) = self.dialogs.limits else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        egui::Window::new(RichText::new("Límites globales").strong())
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .frame(self.window_frame())
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());
                ui.label(
                    RichText::new("0 = sin límite")
                        .size(self.cfg.ui.font_size - 2.0)
                        .color(self.pal.muted),
                );
                egui::Grid::new("glimits")
                    .num_columns(2)
                    .spacing(egui::vec2(10.0, 8.0))
                    .show(ui, |ui| {
                        ui.label("Bajada (KB/s)");
                        ui.add(egui::DragValue::new(&mut dl).range(0..=100_000_000));
                        ui.end_row();
                        ui.label("Subida (KB/s)");
                        ui.add(egui::DragValue::new(&mut up).range(0..=100_000_000));
                        ui.end_row();
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Aplicar").clicked() {
                        apply = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        self.dialogs.limits = None;
                    }
                });
            });
        if apply {
            self.send(Cmd::GlobalLimits {
                dl: Some(dl * 1024),
                up: Some(up * 1024),
            });
            self.dialogs.limits = None;
        }
        if !open {
            self.dialogs.limits = None;
        }
    }
}

fn _unused(_: Color32) {}

impl TorrentioApp {
    fn share_limits_dialog(&mut self, ctx: &egui::Context) {
        let Some((hashes, mut ratio, mut minutes)) = self.dialogs.share_limits.clone() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        egui::Window::new(RichText::new("Límites de compartición").strong())
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .frame(self.window_frame())
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());
                ui.label(
                    RichText::new("-1 = usar el valor global · -2 = sin límite")
                        .size(self.cfg.ui.font_size - 2.0)
                        .color(self.pal.muted),
                );
                egui::Grid::new("sharegrid")
                    .num_columns(2)
                    .spacing(egui::vec2(10.0, 8.0))
                    .show(ui, |ui| {
                        ui.label("Ratio máximo");
                        ui.add(egui::DragValue::new(&mut ratio).speed(0.05).range(-2.0..=100.0));
                        ui.end_row();
                        ui.label("Tiempo de siembra (min)");
                        ui.add(
                            egui::DragValue::new(&mut minutes)
                                .speed(1.0)
                                .range(-2..=100_000_000),
                        );
                        ui.end_row();
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Aplicar").clicked() {
                        apply = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        self.dialogs.share_limits = None;
                    }
                });
            });
        if apply {
            self.send(Cmd::SetShareLimits {
                hashes,
                ratio,
                seeding_time: minutes,
            });
            self.dialogs.share_limits = None;
        }
        if !open {
            self.dialogs.share_limits = None;
        }
    }

    fn rename_dialog(&mut self, ctx: &egui::Context) {
        let Some((hash, mut name)) = self.dialogs.rename.clone() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        egui::Window::new(RichText::new("Renombrar torrent").strong())
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .frame(self.window_frame())
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());
                ui.add(egui::TextEdit::singleline(&mut name).desired_width(420.0));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Renombrar").clicked() && !name.trim().is_empty() {
                        self.send(Cmd::Rename {
                            hash: hash.clone(),
                            name: name.trim().to_string(),
                        });
                        apply = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        self.dialogs.rename = None;
                    }
                });
            });
        if apply || !open {
            self.dialogs.rename = None;
        }
    }
}
