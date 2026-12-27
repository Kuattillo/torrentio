//! Panel inferior de detalles: general, trackers, pares y archivos.

use super::*;
use crate::format as fmt;
use egui::{Color32, CornerRadius, FontFamily, FontId, Rect, RichText, Sense, Stroke};

impl TorrentioApp {
    /// Asa para cambiar el alto del panel. El valor vive en la configuración, así que
    /// ni se recoloca al cambiar de torrent ni se pierde al reiniciar.
    fn details_splitter(&mut self, ui: &mut Ui) {
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 6.0),
            Sense::drag(),
        );
        let hovered = resp.hovered() || resp.dragged();
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            ui.painter().rect_filled(
                Rect::from_min_max(rect.left_center(), rect.right_center())
                    .shrink2(egui::vec2(0.0, 2.0)),
                CornerRadius::same(2),
                self.pal.accent.gamma_multiply(0.8),
            );
        } else {
            ui.painter().rect_filled(
                Rect::from_min_max(rect.left_center(), rect.right_center())
                    .shrink2(egui::vec2(0.0, 2.5)),
                CornerRadius::ZERO,
                self.pal.border,
            );
        }
        if resp.dragged() {
            let dy = resp.drag_delta().y;
            let h = (self.cfg.ui.details_h - dy).clamp(140.0, 600.0);
            if (h - self.cfg.ui.details_h).abs() > 0.01 {
                self.cfg.ui.details_h = h;
                ui.ctx().request_repaint();
            }
        }
    }

    pub(crate) fn details_panel(&mut self, ui: &mut Ui) {
        let p = self.pal;
        self.details_splitter(ui);
        let Some(hash) = self
            .details_for
            .clone()
            .or_else(|| self.selected.iter().next().cloned())
        else {
            return;
        };
        let torrent = self
            .view
            .as_ref()
            .and_then(|v| v.snap.torrents.get(&hash).cloned());
        let details = self
            .view
            .as_ref()
            .and_then(|v| v.details.clone())
            .filter(|d| d.hash == hash);

        ui.horizontal(|ui| {
            if let Some(t) = &torrent {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                self.icons.paint_at(ui.painter(), t.state.icon(), rect);
                ui.label(
                    RichText::new(&t.name)
                        .size(self.cfg.ui.font_size + 0.5)
                        .strong(),
                );
                ui.label(
                    RichText::new(t.state.label())
                        .size(self.cfg.ui.font_size - 1.0)
                        .color(status_color(&p, t.state)),
                );
                ui.separator();
                ui.label(RichText::new(fmt::bytes(t.size)).color(p.text_dim));
                ui.label(RichText::new(fmt::pct(t.progress)).color(p.text_dim));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Button::image(egui::Image::new((
                        self.icons.tex("close").unwrap_or_default(),
                        egui::vec2(15.0, 15.0),
                    ))))
                    .on_hover_text("Cerrar detalles")
                    .clicked()
                {
                    self.details_open = false;
                }
                if ui
                    .add(egui::Button::image(egui::Image::new((
                        self.icons.tex("trash").unwrap_or_default(),
                        egui::vec2(15.0, 15.0),
                    ))))
                    .on_hover_text("Eliminar")
                    .clicked()
                {
                    self.dialogs.delete = Some(vec![hash.clone()]);
                }
                let paused = torrent.as_ref().map(|t| t.state.is_paused()).unwrap_or(false);
                let (icon, tip) = if paused {
                    ("play", "Reanudar")
                } else {
                    ("pause", "Pausar")
                };
                if ui
                    .add(egui::Button::image(egui::Image::new((
                        self.icons.tex(icon).unwrap_or_default(),
                        egui::vec2(15.0, 15.0),
                    ))))
                    .on_hover_text(tip)
                    .clicked()
                {
                    if paused {
                        self.send(Cmd::Resume(vec![hash.clone()]));
                    } else {
                        self.send(Cmd::Pause(vec![hash.clone()]));
                    }
                }
            });
        });
        ui.add_space(4.0);

        // pestañas
        ui.horizontal(|ui| {
            for (tab, label, icon) in [
                (DetailTab::General, "General", "info"),
                (DetailTab::Trackers, "Trackers", "tracker"),
                (DetailTab::Peers, "Pares", "peers"),
                (DetailTab::Files, "Archivos", "files"),
            ] {
                let sel = self.details_tab == tab;
                let resp = ui.add(
                    egui::Button::image_and_text(
                        egui::Image::new((
                            self.icons.tex(icon).unwrap_or_default(),
                            egui::vec2(14.0, 14.0),
                        )),
                        RichText::new(label)
                            .size(self.cfg.ui.font_size - 1.0)
                            .color(if sel { p.text } else { p.muted }),
                    )
                    .frame(false),
                );
                if resp.clicked() {
                    self.details_tab = tab;
                }
                if sel {
                    let r = resp.rect;
                    ui.painter().rect_filled(
                        Rect::from_min_max(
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

        let Some(d) = details else {
            ui.add_space(10.0);
            ui.label(RichText::new("Cargando detalles…").color(p.muted));
            return;
        };

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match self.details_tab {
                DetailTab::General => self.details_general(ui, &d),
                DetailTab::Trackers => self.details_trackers(ui, &d),
                DetailTab::Peers => self.details_peers(ui, &d),
                DetailTab::Files => self.details_files(ui, &d),
            });
    }

    fn details_general(&self, ui: &mut Ui, d: &crate::model::Details) {
        let p = self.pal;
        let font = FontId::new(self.cfg.ui.font_size - 1.0, FontFamily::Name("ui".into()));
        let bold = FontId::new(self.cfg.ui.font_size - 1.0, FontFamily::Name("bold".into()));
        egui::Grid::new("props")
            .num_columns(4)
            .spacing(egui::vec2(18.0, 6.0))
            .striped(false)
            .show(ui, |ui| {
                for (i, (k, v)) in d.properties.iter().enumerate() {
                    if i % 2 == 0 {
                        ui.label(RichText::new(k).color(p.muted).size(self.cfg.ui.font_size - 1.5));
                        ui.label(RichText::new(v).font(font.clone()).color(p.text));
                    } else {
                        ui.label(RichText::new(k).color(p.muted).size(self.cfg.ui.font_size - 1.5));
                        ui.label(RichText::new(v).font(font.clone()).color(p.text));
                        ui.end_row();
                    }
                }
                if d.properties.len() % 2 == 1 {
                    ui.end_row();
                }
                let _ = bold;
            });
        if d.properties.is_empty() {
            ui.label(RichText::new("Sin datos de propiedades.").color(p.muted));
        }
    }

    fn details_trackers(&self, ui: &mut Ui, d: &crate::model::Details) {
        let p = self.pal;
        for t in &d.trackers {
            ui.horizontal(|ui| {
                let (color, label) = match t.status {
                    2 => (p.ok, "funcionando"),
                    3 => (p.warn, "actualizando"),
                    4 => (p.danger, "sin respuesta"),
                    1 => (p.muted, "sin contactar"),
                    _ => (p.muted, "deshabilitado"),
                };
                // Logo del tracker (o insignia con su inicial).
                let host = super::tracker_host(&t.url);
                let (logo, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                if !host.is_empty() {
                    self.icons.paint_tracker(ui.painter(), &host, logo);
                }
                let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 4.0, color);
                ui.label(
                    RichText::new(&t.url)
                        .size(self.cfg.ui.font_size - 1.0)
                        .color(p.text),
                );
                ui.label(RichText::new(label).size(self.cfg.ui.font_size - 2.0).color(color));
                ui.label(
                    RichText::new(format!(
                        "  pares {} · semillas {} · descargas {}",
                        t.peers, t.seeds, t.downloaded
                    ))
                    .size(self.cfg.ui.font_size - 2.0)
                    .color(p.muted),
                );
            });
        }
        if d.trackers.is_empty() {
            ui.label(RichText::new("Sin trackers (solo DHT/PeX).").color(p.muted));
        }
    }

    fn details_peers(&self, ui: &mut Ui, d: &crate::model::Details) {
        let p = self.pal;
        egui::Grid::new("peers")
            .num_columns(6)
            .spacing(egui::vec2(14.0, 4.0))
            .striped(true)
            .show(ui, |ui| {
                for h in ["País", "Dirección", "Cliente", "Progreso", "↓", "↑"] {
                    ui.label(RichText::new(h).color(p.muted).size(self.cfg.ui.font_size - 2.0));
                }
                ui.end_row();
                for peer in d.peers.iter().take(300) {
                    // Banderita del país de origen del par.
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(19.0, 14.0), Sense::hover());
                    match self.icons.flag(&peer.country) {
                        Some(tex) => {
                            self.icons.paint_texture(ui.painter(), tex, rect);
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(2),
                                Stroke::new(1.0, p.border),
                                egui::StrokeKind::Inside,
                            );
                        }
                        None => {
                            let label = if peer.country.is_empty() {
                                "??".to_string()
                            } else {
                                crate::flags::normalize(&peer.country)
                                    .unwrap_or("??")
                                    .to_string()
                            };
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(2), p.panel3);
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                label,
                                egui::FontId::new(8.0, egui::FontFamily::Proportional),
                                p.muted,
                            );
                        }
                    }
                    ui.label(
                        RichText::new(&peer.ip)
                            .size(self.cfg.ui.font_size - 1.0)
                            .monospace(),
                    );
                    ui.label(
                        RichText::new(&peer.client)
                            .size(self.cfg.ui.font_size - 1.0)
                            .color(p.text_dim),
                    );
                    ui.label(
                        RichText::new(fmt::pct(peer.progress))
                            .size(self.cfg.ui.font_size - 1.0),
                    );
                    ui.label(
                        RichText::new(fmt::speed(peer.dl))
                            .size(self.cfg.ui.font_size - 1.0)
                            .color(p.info),
                    );
                    ui.label(
                        RichText::new(fmt::speed(peer.up))
                            .size(self.cfg.ui.font_size - 1.0)
                            .color(p.ok),
                    );
                    ui.end_row();
                }
            });
        if d.peers.is_empty() {
            ui.label(RichText::new("Sin pares conectados.").color(p.muted));
        }
    }

    fn details_files(&self, ui: &mut Ui, d: &crate::model::Details) {
        let p = self.pal;
        for f in &d.files {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
                self.icons.paint_at(ui.painter(), "files", rect);
                let name_w = (ui.available_width() - 260.0).max(80.0);
                ui.add_sized(
                    [name_w, 18.0],
                    egui::Label::new(
                        RichText::new(&f.name)
                            .size(self.cfg.ui.font_size - 1.0)
                            .color(if f.progress >= 1.0 { p.text } else { p.text_dim }),
                    )
                    .truncate(),
                );
                ui.label(
                    RichText::new(fmt::bytes(f.size))
                        .size(self.cfg.ui.font_size - 1.5)
                        .color(p.muted),
                );
                let (bar, _) = ui.allocate_exact_size(egui::vec2(110.0, 10.0), Sense::hover());
                ui.painter().rect_filled(bar, CornerRadius::same(3), p.track);
                if f.progress > 0.0 {
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            bar.min,
                            egui::vec2(bar.width() * f.progress as f32, bar.height()),
                        ),
                        CornerRadius::same(3),
                        fmt::progress_color(f.progress),
                    );
                }
                ui.label(
                    RichText::new(fmt::pct(f.progress))
                        .size(self.cfg.ui.font_size - 2.0)
                        .color(p.muted),
                );
            });
        }
        if d.files.is_empty() {
            ui.label(RichText::new("Sin archivos.").color(p.muted));
        }
    }
}

#[allow(dead_code)]
fn _keep(_: Color32, _: Stroke) {}
