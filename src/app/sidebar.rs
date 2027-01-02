//! Barra lateral de filtros: estado, categorías, etiquetas y trackers.

use super::*;
use crate::model::Torrent;
use egui::{Color32, CornerRadius, FontFamily, FontId, Rect, RichText, Sense, Stroke};

impl TorrentioApp {
    pub(crate) fn sidebar(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let Some(view) = &self.view else {
            ui.label(RichText::new("Sin conexión").color(p.muted));
            return;
        };
        let torrents: Vec<Torrent> = view.snap.torrents.values().cloned().collect();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("FILTROS")
                    .size(self.cfg.ui.font_size - 2.0)
                    .color(p.muted)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{}", torrents.len()))
                        .size(self.cfg.ui.font_size - 2.0)
                        .color(p.muted),
                );
            });
        });
        ui.add_space(4.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // ---------- estado
                let mut open0 = self.sidebar_open[0];
                section_header(ui, &p, "Estado", self.cfg.ui.font_size - 2.0, &mut open0);
                self.sidebar_open[0] = open0;
                if open0 {
                for f in StatusFilter::ALL {
                    let count = torrents.iter().filter(|t| f.matches(t)).count();
                    let sel = self.filters.status == f;
                    let indent = if f.sub() { 18.0 } else { 0.0 };
                    let resp = self.filter_row(
                        ui,
                        f.icon(),
                        f.label(),
                        Some(count),
                        sel,
                        indent,
                        255.0,
                    );
                    if resp.clicked() {
                        self.filters.status = if sel { StatusFilter::All } else { f };
                    }
                }
                }

                ui.add_space(8.0);
                // ---------- categorías
                let mut cats: Vec<(String, usize)> = Vec::new();
                for t in &torrents {
                    let key = if t.category.is_empty() {
                        "Sin categoría".to_string()
                    } else {
                        t.category.clone()
                    };
                    match cats.iter_mut().find(|(k, _)| k == &key) {
                        Some((_, n)) => *n += 1,
                        None => cats.push((key, 1)),
                    }
                }
                cats.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

                let mut open1 = self.sidebar_open[1];
                section_header(ui, &p, "Categorías", self.cfg.ui.font_size - 2.0, &mut open1);
                self.sidebar_open[1] = open1;
                if open1 {
                for (name, n) in &cats {
                    let sel = self.filters.cat.as_deref() == Some(name.as_str());
                    let resp = self.filter_row(ui, "category", name, Some(*n), sel, 0.0, 255.0);
                    if resp.clicked() {
                        self.filters.cat = if sel { None } else { Some(name.clone()) };
                    }
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("+ Nueva categoría…")
                                .size(self.cfg.ui.font_size - 2.0)
                                .color(p.muted),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    let hashes: Vec<String> = self.selected.iter().cloned().collect();
                    self.dialogs.new_category = Some((hashes, String::new()));
                }
                }

                ui.add_space(8.0);
                // ---------- etiquetas
                let mut tags: Vec<(String, usize)> = Vec::new();
                for t in &torrents {
                    for g in &t.tags {
                        match tags.iter_mut().find(|(k, _)| k == g) {
                            Some((_, n)) => *n += 1,
                            None => tags.push((g.clone(), 1)),
                        }
                    }
                }
                tags.sort_by(|a, b| a.0.cmp(&b.0));
                let mut open2 = self.sidebar_open[2];
                section_header(ui, &p, "Etiquetas", self.cfg.ui.font_size - 2.0, &mut open2);
                self.sidebar_open[2] = open2;
                if open2 {
                if tags.is_empty() {
                    ui.label(
                        RichText::new("Sin etiquetas")
                            .size(self.cfg.ui.font_size - 2.0)
                            .color(p.muted),
                    );
                }
                for (name, n) in &tags {
                    let sel = self.filters.tag.as_deref() == Some(name.as_str());
                    let resp = self.filter_row(ui, "tag", name, Some(*n), sel, 0.0, 255.0);
                    if resp.clicked() {
                        self.filters.tag = if sel { None } else { Some(name.clone()) };
                    }
                }
                }

                ui.add_space(8.0);
                // ---------- trackers
                let mut trks: Vec<(String, usize)> = Vec::new();
                for t in &torrents {
                    if t.tracker.is_empty() {
                        continue;
                    }
                    let key = super::tracker_host(&t.tracker);
                    match trks.iter_mut().find(|(k, _)| k == &key) {
                        Some((_, n)) => *n += 1,
                        None => trks.push((key, 1)),
                    }
                }
                trks.sort_by(|a, b| b.1.cmp(&a.1));
                let mut open3 = self.sidebar_open[3];
                section_header(ui, &p, "Trackers", self.cfg.ui.font_size - 2.0, &mut open3);
                self.sidebar_open[3] = open3;
                if open3 {
                let dht_sel = self.filters.trk.as_deref() == Some("** [DHT] **");
                if self
                    .filter_row(ui, "dht", "DHT / PeX", Some(torrents.len()), dht_sel, 0.0, 255.0)
                    .clicked()
                {
                    self.filters.trk = if dht_sel {
                        None
                    } else {
                        Some("** [DHT] **".into())
                    };
                }
                for (host, n) in &trks {
                    let sel = self.filters.trk.as_deref() == Some(host.as_str());
                    let resp = self.filter_row(
                        ui,
                        &format!("trk:{host}"),
                        host,
                        Some(*n),
                        sel,
                        0.0,
                        255.0,
                    );
                    if resp.clicked() {
                        self.filters.trk = if sel { None } else { Some(host.clone()) };
                    }
                }
                }

                ui.add_space(12.0);
                if self.filters.status != StatusFilter::All
                    || self.filters.cat.is_some()
                    || self.filters.tag.is_some()
                    || self.filters.trk.is_some()
                    || !self.filters.query.is_empty()
                {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Limpiar filtros")
                                    .size(self.cfg.ui.font_size - 1.0)
                                    .color(p.accent),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        self.filters = Filters::default();
                    }
                }
            });
    }

    /// Fila de filtro con icono coloreado, etiqueta y contador.
    fn filter_row(
        &self,
        ui: &mut Ui,
        icon: &str,
        label: &str,
        count: Option<usize>,
        selected: bool,
        indent: f32,
        max_w: f32,
    ) -> egui::Response {
        let p = self.pal;
        let h = if self.cfg.ui.compact { 22.0 } else { 26.0 };
        let w = ui.available_width().min(max_w);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let painter = ui.painter_at(rect);
        if selected {
            painter.rect_filled(rect, CornerRadius::same(6), p.sel);
            painter.rect_filled(
                Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
                CornerRadius::same(1),
                p.accent,
            );
        } else if resp.hovered() {
            painter.rect_filled(rect, CornerRadius::same(6), p.hover);
        }

        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.left() + 15.0 + indent, rect.center().y),
            egui::vec2(15.0, 15.0),
        );
        if let Some(host) = icon.strip_prefix("trk:") {
            self.icons.paint_tracker(&painter, host, icon_rect);
        } else {
            self.icons.paint_at(&painter, icon, icon_rect);
        }

        let font = FontId::new(self.cfg.ui.font_size - 0.5, FontFamily::Name("ui".into()));
        let count_w = if count.is_some() { 34.0 } else { 0.0 };
        painter
            .with_clip_rect(Rect::from_min_max(
                egui::pos2(icon_rect.right() + 6.0, rect.top()),
                egui::pos2(rect.right() - count_w - 4.0, rect.bottom()),
            ))
            .text(
                egui::pos2(icon_rect.right() + 6.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                font,
                if selected { p.text } else { p.text_dim },
            );

        if let Some(n) = count {
            painter.text(
                egui::pos2(rect.right() - 8.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                if n > 0 { n.to_string() } else { String::new() },
                FontId::new(self.cfg.ui.font_size - 2.0, FontFamily::Name("ui".into())),
                if selected { p.accent } else { p.muted },
            );
        }

        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp
    }
}

/// Cabecera de sección plegable: se pulsa para desplegar o contraer.
fn section_header(ui: &mut Ui, p: &Palette, text: &str, size: f32, open: &mut bool) {
    ui.add_space(4.0);
    let w = ui.available_width();
    let h = 20.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(4), p.hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let f_chev = FontId::new((size - 1.0).max(9.0), FontFamily::Proportional);
    let f_text = FontId::new((size - 1.0).max(9.0), FontFamily::Name("bold".into()));
    painter.text(
        egui::pos2(rect.left() + 4.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        if *open { "▾" } else { "▸" },
        f_chev,
        if resp.hovered() { p.text } else { p.muted },
    );
    painter.text(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text.to_uppercase(),
        f_text,
        if resp.hovered() { p.text } else { p.muted },
    );
    if resp.clicked() {
        *open = !*open;
    }
    ui.add_space(2.0);
}



#[allow(dead_code)]
fn _unused(_: Color32, _: Stroke) {}
