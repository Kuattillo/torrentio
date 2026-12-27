//! Asistente de primera ejecución: elegir cliente, configurar la instancia y
//! comprobar la conexión antes de guardar.

use super::*;
use crate::config::ClientKind;
use crate::model::Snapshot;

impl TorrentioApp {
    /// Ventana del asistente. Se llama desde `dialogs_ui` cuando hay uno abierto.
    pub(crate) fn wizard_window(&mut self, ctx: &egui::Context) {
        let Some(mut wiz) = self.wizard.take() else {
            return;
        };
        let p = self.pal;
        let fs = self.cfg.ui.font_size;
        let mut close = false;
        let mut finish = false;

        egui::Window::new(RichText::new("Configurar Torrentio").strong())
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(self.window_frame())
            .show(ctx, |ui| {
                ui.set_style(self.ui_style());

                // Pasos
                ui.horizontal(|ui| {
                    for (i, label) in ["Cliente", "Conexión", "Listo"].iter().enumerate() {
                        let active = wiz.step == i;
                        let done = wiz.step > i;
                        ui.label(
                            RichText::new(format!(
                                "{}{} {}",
                                if active || done { "●" } else { "○" },
                                i + 1,
                                label
                            ))
                            .size(fs - 1.0)
                            .color(if active {
                                p.accent
                            } else if done {
                                p.ok
                            } else {
                                p.muted
                            }),
                        );
                        if i < 2 {
                            ui.label(RichText::new("—").color(p.border));
                        }
                    }
                });
                ui.separator();
                ui.add_space(6.0);

                match wiz.step {
                    0 => {
                        ui.label(
                            RichText::new("¿A qué cliente te vas a conectar?")
                                .size(fs + 1.0)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(
                                "Podrás añadir más instancias (de cualquier tipo) desde \
                                 Ajustes → Instancias.",
                            )
                            .size(fs - 2.0)
                            .color(p.muted),
                        );
                        ui.add_space(8.0);
                        for kind in ClientKind::ALL {
                            let sel = wiz.kind == kind;
                            let resp = Frame::NONE
                                .fill(if sel { p.sel } else { p.panel })
                                .stroke(Stroke::new(
                                    if sel { 1.5 } else { 1.0 },
                                    if sel { p.accent } else { p.border },
                                ))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::vec2(16.0, 16.0),
                                            Sense::hover(),
                                        );
                                        self.icons.paint_at(ui.painter(), client_icon(kind), rect);
                                        ui.label(
                                            RichText::new(kind.label())
                                                .size(fs)
                                                .color(p.text)
                                                .strong(),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(kind.default_url())
                                                        .size(fs - 2.5)
                                                        .color(p.muted),
                                                );
                                            },
                                        );
                                    });
                                })
                                .response;
                            let resp = ui.interact(
                                resp.rect,
                                egui::Id::unique(("wiz-kind", kind.key())),
                                Sense::click(),
                            );
                            if resp.clicked() {
                                wiz.set_kind(kind);
                            }
                            ui.add_space(4.0);
                        }
                    }
                    1 => {
                        ui.label(
                            RichText::new(format!("Conectar con {}", wiz.kind.label()))
                                .size(fs + 1.0)
                                .strong(),
                        );
                        ui.add_space(6.0);
                        egui::Grid::new("wizgrid")
                            .num_columns(2)
                            .spacing(egui::vec2(10.0, 8.0))
                            .show(ui, |ui| {
                                ui.label("Nombre");
                                ui.add(
                                    egui::TextEdit::singleline(&mut wiz.name)
                                        .desired_width(360.0),
                                );
                                ui.end_row();

                                ui.label("URL");
                                ui.add(
                                    egui::TextEdit::singleline(&mut wiz.url)
                                        .hint_text(wiz.kind.default_url())
                                        .desired_width(360.0),
                                );
                                ui.end_row();

                                if wiz.kind.wants_credentials() {
                                    ui.label("Usuario");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut wiz.user)
                                            .desired_width(360.0),
                                    );
                                    ui.end_row();

                                    ui.label("Contraseña");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut wiz.pass)
                                            .password(true)
                                            .desired_width(360.0),
                                    );
                                    ui.end_row();
                                }
                            });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(wiz.kind.url_hint())
                                .size(fs - 2.5)
                                .color(p.muted),
                        );
                        ui.checkbox(&mut wiz.insecure, "Aceptar certificado TLS no válido");
                        ui.add_space(10.0);

                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    !wiz.testing,
                                    egui::Button::new(if wiz.testing {
                                        "Comprobando…"
                                    } else {
                                        "Probar conexión"
                                    }),
                                )
                                .clicked()
                            {
                                wiz.testing = true;
                                let kind = wiz.kind;
                                let url = wiz.url.clone();
                                let user = wiz.user.clone();
                                let pass = wiz.pass.clone();
                                let insecure = wiz.insecure;
                                let slot = wiz.test.clone();
                                std::thread::spawn(move || {
                                    let r = crate::app::wizard::test_connection(
                                        kind, &url, &user, &pass, insecure,
                                    );
                                    if let Ok(mut g) = slot.lock() {
                                        *g = Some(r);
                                    }
                                });
                            }
                            if let Ok(g) = wiz.test.lock() {
                                if let Some(r) = g.as_ref() {
                                    wiz.testing = false;
                                    match r {
                                        Ok(msg) => ui.label(
                                            RichText::new(format!("✓ {msg}")).color(p.ok),
                                        ),
                                        Err(e) => ui.label(
                                            RichText::new(format!("✗ {e}")).color(p.danger),
                                        ),
                                    };
                                }
                            }
                        });
                    }
                    _ => {
                        ui.label(
                            RichText::new("Todo listo").size(fs + 2.0).strong(),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "Se guardará la instancia «{}» ({}) apuntando a {}.",
                                wiz.name,
                                wiz.kind.short(),
                                crate::api::normalize_base(&wiz.url)
                            ))
                            .size(fs - 1.0)
                            .color(p.text_dim),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Después podrás abrir Ajustes → Instancias para cambiarla o \
                                 añadir otras, y Ajustes → Sistema para asociar los .torrent \
                                 y los enlaces magnet.",
                            )
                            .size(fs - 2.0)
                            .color(p.muted),
                        );
                    }
                }

                ui.add_space(12.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if wiz.step == 0 {
                        if ui.button("Salir").clicked() {
                            close = true;
                        }
                    } else if ui.button("Atrás").clicked() {
                        wiz.step -= 1;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if wiz.step < 2 {
                            let enabled = !wiz.url.trim().is_empty() || wiz.step == 0;
                            if ui
                                .add_enabled(
                                    enabled,
                                    egui::Button::new(
                                        RichText::new("Siguiente").strong(),
                                    ),
                                )
                                .clicked()
                            {
                                wiz.step += 1;
                            }
                        } else if ui
                            .add(egui::Button::new(RichText::new("Finalizar").strong()))
                            .clicked()
                        {
                            finish = true;
                        }
                    });
                });
            });

        if finish {
            let ed = EditInstance {
                kind: wiz.kind,
                cert_pem: String::new(),
                id: String::new(),
                name: if wiz.name.trim().is_empty() {
                    format!("Mi {}", wiz.kind.short())
                } else {
                    wiz.name.trim().to_string()
                },
                url: wiz.url.trim().to_string(),
                user: wiz.user.trim().to_string(),
                pass: wiz.pass.clone(),
                insecure: wiz.insecure,
                proxy_user: String::new(),
                proxy_pass: String::new(),
                poll_ms: 1500,
            };
            self.save_instance(&ed);
            if !self.cfg.instances.is_empty() {
                return; // asistente completado
            }
        }
        if close {
            return;
        }
        self.wizard = Some(wiz);
    }
}

/// Icono asociado a cada cliente.
pub(crate) fn client_icon(kind: ClientKind) -> &'static str {
    match kind {
        ClientKind::Qbittorrent => "net",
        ClientKind::Transmission => "speed_down",
        ClientKind::Deluge => "speed_up",
        ClientKind::Rutorrent => "server",
        ClientKind::Utorrent => "magnet",
        ClientKind::Synology => "disk",
    }
}

/// Comprueba de verdad una instancia: login + primera lectura. Se usa desde el
/// asistente y desde el diagnóstico, en un hilo aparte.
pub fn test_connection(
    kind: ClientKind,
    url: &str,
    user: &str,
    pass: &str,
    insecure: bool,
) -> Result<String, String> {
    let cfg = InstanceCfg {
        kind,
        id: "test".into(),
        name: "test".into(),
        base_url: url.to_string(),
        username: user.to_string(),
        insecure_tls: insecure,
        ..Default::default()
    };
    let mut b = crate::backends::build(&cfg, pass)?;
    b.login()?;
    let (ver, _) = b.client_version();
    let mut snap = Snapshot::default();
    b.poll(&mut snap)?;
    Ok(format!(
        "{} {} · {} torrents",
        kind.short(),
        if ver.is_empty() { "" } else { ver.as_str() },
        snap.torrents.len()
    ))
}
