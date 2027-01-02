//! Tabla de torrents: cabecera redimensionable y reordenable, filas
//! virtualizadas y menú contextual.

use super::*;
use crate::format as fmt;
use crate::model::Torrent;
use egui::text::LayoutJob;
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Rect, Sense, Stroke};

impl TorrentioApp {
    pub(crate) fn table(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let Some(view) = &self.view else {
            self.empty_state(ui);
            return;
        };
        let snap = view.snap.clone();
        if view.conn == Conn::Error && snap.torrents.is_empty() {
            self.empty_state(ui);
            return;
        }
        if snap.torrents.is_empty() {
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(20, 40))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Esta instancia no tiene torrents")
                                .size(self.cfg.ui.font_size + 1.0)
                                .color(p.text_dim),
                        );
                        ui.add_space(6.0);
                        if ui
                            .add(egui::Button::new(RichText::new("Añadir torrent")))
                            .clicked()
                        {
                            self.add.open = true;
                        }
                    });
                });
            return;
        }

        // Lista filtrada + ordenada
        let mut list: Vec<&Torrent> = snap
            .torrents
            .values()
            .filter(|t| self.filters.matches(t))
            .collect();
        self.sort_list(&mut list);

        let cols = self.cols.visible();
        let row_h = self.row_height();
        let auto = self.cfg.ui.auto_fit_columns;
        // Con autoajuste el contenido cabe siempre: sobra con restar el ancho de la
        // barra vertical cuando va a aparecer, para que nunca salga la horizontal.
        let need_vbar = list.len() as f32 * row_h > (ui.available_height() - 40.0).max(0.0);
        let reserve = if auto && need_vbar { 16.0 } else { 0.0 };
        let avail = (ui.available_width() - 2.0 - reserve).max(160.0);
        let (widths, content_w) = self.resolve_widths(&cols, avail);
        let vmax_dl = list.iter().map(|t| t.dlspeed).max().unwrap_or(0) as f32;
        let vmax_up = list.iter().map(|t| t.upspeed).max().unwrap_or(0) as f32;

        // Cabecera
        self.draw_header(ui, &cols, &widths, content_w);
        ui.add_space(1.0);

        if list.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Ningún torrent coincide con el filtro").color(p.muted));
            });
            return;
        }

        // ---- caja de selección (rubber band) ----
        // Se inicia al pulsar el botón izquierdo dentro del listado y se arrastra;
        // si el puntero suelta sin moverse, es un clic normal de fila.
        let (pressed, pointer_pos) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.interact_pos()));
        if self.band.is_none() && pressed {
            if let Some(p) = pointer_pos {
                if self.list_rect.contains(p) {
                    self.band = Some((p, p));
                }
            }
        }
        let mut band_rect: Option<Rect> = None;
        if let Some((start, _)) = self.band {
            let cur = ui.input(|i| i.pointer.latest_pos()).unwrap_or(start);
            self.band = Some((start, cur));
            let r = Rect::from_two_pos(start, cur);
            if r.width() > 4.0 || r.height() > 4.0 {
                band_rect = Some(r);
            }
        }
        let mut band_hits: Vec<String> = Vec::new();

        let mut clicked: Option<(String, bool, bool)> = None;
        let mut dbl: Option<String> = None;
        // El menú contextual de egui debe recibir la respuesta CADA frame mientras
        // está abierto: si solo se llama en el frame del clic derecho, se cierra
        // al instante y no se ve nada.
        let mut row_resps: Vec<(String, egui::Response)> = Vec::new();

        ui.spacing_mut().item_spacing.y = 0.0;
        // En modo automático las columnas encajan en el ancho: no hay barra
        // horizontal que mostrar, así que el área es solo vertical.
        let scroll = if auto {
            egui::ScrollArea::vertical()
        } else {
            egui::ScrollArea::both()
        };
        let scroll_out = scroll
            .auto_shrink([false, false])
            .show_rows(ui, row_h, list.len(), |ui, range| {
                for idx in range {
                    let t = list[idx];
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(content_w, row_h),
                        Sense::click(),
                    );
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let in_band = matches!(band_rect, Some(b) if b.intersects(rect));
                    if in_band {
                        band_hits.push(t.hash.clone());
                    }
                    let selected = self.selected.contains(&t.hash) || in_band;
                    self.paint_row(ui, t, rect, selected, &cols, &widths, idx, (vmax_dl, vmax_up));

                    if resp.clicked() {
                        let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
                        clicked = Some((t.hash.clone(), ctrl, shift));
                    }
                    if resp.double_clicked() {
                        dbl = Some(t.hash.clone());
                    }
                    if resp.secondary_clicked() {
                        // Conserva la multiselección si la fila ya formaba parte de ella.
                        if !self.selected.contains(&t.hash) {
                            self.selected.clear();
                            self.selected.insert(t.hash.clone());
                            self.last_clicked = Some(t.hash.clone());
                        }
                        if self.details_open {
                            self.details_for = Some(t.hash.clone());
                        }
                    }
                    row_resps.push((t.hash.clone(), resp.clone()));
                }
            });
        // La cabecera se dibuja antes que el área de scroll, así que se desplaza con
        // el offset del frame anterior: al mover la barra horizontal, las columnas y
        // los títulos siguen alineados.
        self.table_scroll_x = if auto {
            0.0
        } else {
            scroll_out.state.clamped_offset().x
        };

        self.list_rect = scroll_out.inner_rect;

        // Fin de la caja: si se ha arrastrado de verdad, esos torrents quedan
        // seleccionados; si solo fue un clic, se descarta (manda la fila).
        let primary_down = ui.input(|i| i.pointer.primary_down());
        if let Some((start, cur)) = self.band {
            if !primary_down {
                let dragged = (cur - start).length() > 4.0;
                if dragged {
                    self.selected.clear();
                    for h in &band_hits {
                        self.selected.insert(h.clone());
                    }
                    if self.details_open {
                        self.details_for = self.selected.iter().next().cloned();
                    }
                    self.last_clicked = self.selected.iter().next().cloned();
                } else if clicked.is_none() && !self.selected.is_empty() {
                    // Clic suelto en zona vacía del listado: anula la selección.
                    self.selected.clear();
                }
                self.band = None;
            }
        }

        // Se dibuja fuera del bucle para no tocar `self` mientras se pinta la tabla.
        for (hash, resp) in row_resps {
            resp.context_menu(|ui| self.row_menu_items(ui, &hash));
        }

        if let Some(b) = band_rect {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("banda-seleccion"),
            ));
            painter.rect_filled(b, CornerRadius::same(2), p.accent.gamma_multiply(0.18));
            painter.rect_stroke(
                b,
                CornerRadius::same(2),
                Stroke::new(1.0, p.accent),
                egui::StrokeKind::Inside,
            );
        }

        if let Some((hash, ctrl, shift)) = clicked {
            self.select_row(&list, &hash, ctrl, shift);
        }
        if let Some(hash) = dbl {
            self.selected.clear();
            self.selected.insert(hash.clone());
            self.details_open = true;
            self.details_for = Some(hash);
            self.details_tab = DetailTab::General;
        }
    }

    fn empty_state(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let conn = self.view.as_ref().map(|v| v.conn).unwrap_or(Conn::Disconnected);
        let err = self.view.as_ref().and_then(|v| v.error.clone());
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(64.0, 64.0), Sense::hover());
            self.icons.paint_at(ui.painter(), "app", rect);
            ui.add_space(12.0);
            let title = match conn {
                Conn::Online => "Todo listo",
                Conn::Connecting => "Conectando con qBittorrent…",
                Conn::Error => "No se pudo conectar",
                Conn::Disconnected => "Sin instancias configuradas",
            };
            ui.label(RichText::new(title).size(self.cfg.ui.font_size + 3.0));
            if let Some(e) = err {
                ui.add_space(4.0);
                ui.label(RichText::new(e).color(p.danger));
            }
            ui.add_space(10.0);
            if self.cfg.instances.is_empty() {
                if ui.button("Configurar instancia").clicked() {
                    self.settings.open = true;
                }
            } else {
                if ui.button("Reconectar").clicked() {
                    self.send(Cmd::Reconnect);
                }
                if self.view.as_ref().map(|v| v.conn == Conn::Error).unwrap_or(false) {
                    if ui.button("Editar conexión").clicked() {
                        self.settings.open = true;
                        self.settings.tab = 0;
                    }
                }
            }
        });
    }

    // ------------------------------------------------------------ anchuras

    /// Devuelve (ancho de cada columna, ancho total del contenido).
    ///
    /// * `Nombre` es automático (rellena lo que sobra) **solo hasta que el usuario
    ///   lo redimensiona**: al arrastrar su asa queda un ancho fijo guardado.
    /// * El contenido nunca se fuerza a ocupar el ancho visible: si las columnas
    ///   suman menos, no hay barra horizontal; si suman más, aparece (y es correcto).
    pub(crate) fn resolve_widths(&self, cols: &[Col], avail: f32) -> (Vec<f32>, f32) {
        if self.cfg.ui.auto_fit_columns {
            return self.auto_widths(cols, avail);
        }
        let name_auto = !self.cols.widths.contains_key(&Col::Name);
        let mut fixed = 0.0;
        for c in cols {
            if !(*c == Col::Name && name_auto) {
                fixed += self.cols.width(*c);
            }
        }
        let name_w = (avail - fixed).max(Col::Name.min_width());
        let mut widths = Vec::with_capacity(cols.len());
        let mut total = 0.0;
        for c in cols {
            let w = if *c == Col::Name && name_auto {
                name_w
            } else {
                self.cols.width(*c)
            };
            widths.push(w);
            total += w;
        }
        (widths, total.max(avail))
    }

    /// Reparto proporcional al ancho de la ventana: cada columna recibe su mínimo
    /// y el espacio sobrante se reparte por pesos, con **Nombre** pesando mucho
    /// más (4×) que el resto para que siempre sea la columna dominante y quepa el
    /// nombre completo del torrent. La suma es exactamente `avail`, de modo que
    /// no aparece barra horizontal.
    pub(crate) fn auto_widths(&self, cols: &[Col], avail: f32) -> (Vec<f32>, f32) {
        let flex = |c: Col| -> f32 {
            match c {
                Col::Name => 9.0,
                Col::Progress => 1.5,
                Col::Status => 0.8,
                _ => 0.7,
            }
        };
        let mins: f32 = cols.iter().map(|c| c.min_width()).sum();
        let widths: Vec<f32> = if avail <= mins {
            cols.iter().map(|c| c.min_width()).collect()
        } else {
            let extra = avail - mins;
            let flex_sum: f32 = cols.iter().map(|c| flex(*c)).sum::<f32>().max(1.0);
            cols.iter()
                .map(|c| c.min_width() + extra * flex(*c) / flex_sum)
                .collect()
        };
        let total: f32 = widths.iter().sum();
        (widths, total)
    }

    fn draw_header(&mut self, ui: &mut Ui, cols: &[Col], widths: &[f32], avail: f32) {
        let p = self.pal;
        let h = 28.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(avail, h), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::ZERO, p.panel2);
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, p.border),
        );

        let font = FontId::new(self.cfg.ui.font_size - 1.5, FontFamily::Name("ui".into()));
        let sort = self.cfg.active_instance().and_then(|i| i.sort.clone());
        let mut x = rect.left() - self.table_scroll_x;
        let mut placed: Vec<(Col, Rect)> = Vec::with_capacity(cols.len());

        for (i, col) in cols.iter().enumerate() {
            let w = widths[i];
            let cell = Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, h));
            placed.push((*col, cell));

            let mut label = col.label().to_string();
            if let Some((k, asc)) = &sort {
                if k == col.key() {
                    label.push_str(if *asc { "  ▲" } else { "  ▼" });
                }
            }
            let (pos, anchor) = if col.numeric() {
                (egui::pos2(cell.right() - 8.0, cell.center().y), Align2::RIGHT_CENTER)
            } else {
                (egui::pos2(cell.left() + 8.0, cell.center().y), Align2::LEFT_CENTER)
            };

            let resp = ui.interact(
                cell,
                egui::Id::unique(("hdr", col.key())),
                Sense::click_and_drag(),
            );
            if resp.hovered() {
                painter.rect_filled(cell, CornerRadius::ZERO, p.hover);
            }
            if self.dragging_col == Some(*col) {
                painter.rect_filled(cell, CornerRadius::ZERO, p.sel);
            }
            painter.with_clip_rect(cell).text(
                pos,
                anchor,
                &label,
                font.clone(),
                if self.dragging_col == Some(*col) {
                    p.accent
                } else if resp.hovered() {
                    p.text
                } else {
                    p.muted
                },
            );

            if resp.clicked() {
                self.toggle_sort(*col);
            }
            if resp.drag_started() {
                self.dragging_col = Some(*col);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }

            x += w;
        }

        // Asas de redimensión: se registran DESPUÉS de todas las celdas para que
        // ninguna cabecera vecina les robe el arrastre (antes solo respondía la
        // mitad izquierda del asa y la columna Nombre parecía no poder cambiarse).
        for (col, cell) in &placed {
            let sep_rect = Rect::from_min_size(
                egui::pos2(cell.right() - 5.0, cell.top()),
                egui::vec2(10.0, h),
            );
            let sep = ui.interact(
                sep_rect,
                egui::Id::unique(("hdrsep", col.key())),
                Sense::drag(),
            );
            if sep.hovered() || sep.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if sep.dragged() {
                let dx = ui.input(|i| i.pointer.delta().x);
                // Base = ancho que se está viendo (si Nombre era automático, arrastrar
                // parte de su ancho actual, no de cero).
                let base = cell.width();
                let entry = self.cols.widths.entry(*col).or_insert(base);
                *entry = (*entry + dx).clamp(col.min_width(), 900.0);
                if self.cfg.ui.auto_fit_columns && dx != 0.0 {
                    // El ancho manual y el automático se excluyen: avisamos para
                    // que no parezca que el arrastre «no se guarda».
                    self.cfg.ui.auto_fit_columns = false;
                    let _ = self.save_cfg();
                    self.toast(
                        "Ancho manual activado: el autoajuste queda desactivado \
                         (Ajustes → Apariencia para volver a activarlo)"
                            .to_string(),
                        false,
                    );
                }
                self.save_columns();
            }
            if sep.dragged() || sep.hovered() {
                painter.line_segment(
                    [
                        egui::pos2(cell.right(), rect.top() + 3.0),
                        egui::pos2(cell.right(), rect.bottom() - 3.0),
                    ],
                    Stroke::new(2.0, p.accent),
                );
            } else {
                painter.line_segment(
                    [
                        egui::pos2(cell.right(), rect.top() + 5.0),
                        egui::pos2(cell.right(), rect.bottom() - 5.0),
                    ],
                    Stroke::new(1.0, p.border),
                );
            }
        }

        // ---------- arrastre de columnas: inserción por posición del puntero ----------
        if let Some(drag) = self.dragging_col {
            let pointer = ui.input(|i| i.pointer.interact_pos());
            if let Some(pos) = pointer {
                // índice de inserción = columna visible más cercana
                let mut idx = placed.len();
                let mut best = f32::MAX;
                for (i, (_, r)) in placed.iter().enumerate() {
                    let d = (pos.x - r.center().x).abs();
                    if d < best {
                        best = d;
                        idx = i;
                    }
                }
                if pos.x > placed.last().map(|(_, r)| r.right()).unwrap_or(rect.right()) {
                    idx = placed.len();
                }
                let line_x = if idx < placed.len() {
                    placed[idx].1.left()
                } else {
                    placed.last().map(|(_, r)| r.right()).unwrap_or(rect.right())
                };
                painter.line_segment(
                    [
                        egui::pos2(line_x, rect.top() + 2.0),
                        egui::pos2(line_x, rect.bottom() + 2.0),
                    ],
                    Stroke::new(2.0, p.accent),
                );
                painter.text(
                    egui::pos2(pos.x + 10.0, rect.top() - 2.0),
                    Align2::LEFT_TOP,
                    drag.label(),
                    FontId::new(self.cfg.ui.font_size - 2.0, FontFamily::Name("bold".into())),
                    p.accent,
                );

                if ui.input(|i| i.pointer.any_released()) {
                    let target = placed.get(idx).map(|(c, _)| *c);
                    self.move_column(drag, target);
                    self.dragging_col = None;
                }
            }
            if !ui.input(|i| i.pointer.any_down()) {
                self.dragging_col = None;
            }
        }
    }

    /// Mueve una columna delante de `before` (o al final si es None).
    fn move_column(&mut self, from: Col, before: Option<Col>) {
        if let Some(fi) = self.cols.order.iter().position(|c| *c == from) {
            self.cols.order.remove(fi);
            let to = match before.and_then(|b| self.cols.order.iter().position(|c| *c == b)) {
                Some(t) => t,
                None => self.cols.order.len(),
            };
            self.cols.order.insert(to, from);
            self.save_columns();
        }
    }

    fn toggle_sort(&mut self, col: Col) {
        let cur = self.cfg.active_instance().and_then(|i| i.sort.clone());
        let asc = match cur {
            Some((k, asc)) if k == col.key() => !asc,
            _ => true,
        };
        if let Some(id) = self.cfg.active.clone() {
            if let Some(inst) = self.cfg.instance_mut(&id) {
                inst.sort = Some((col.key().to_string(), asc));
            }
        }
        let _ = self.save_cfg();
    }

    pub(crate) fn save_columns(&mut self) {
        let order: Vec<String> = self.cols.order.iter().map(|c| c.key().to_string()).collect();
        let hidden: Vec<String> = self.cols.hidden.iter().map(|c| c.key().to_string()).collect();
        if let Some(id) = self.cfg.active.clone() {
            if let Some(inst) = self.cfg.instance_mut(&id) {
                inst.columns = order;
                inst.hidden_columns = hidden;
                inst.widths = self
                    .cols
                    .widths
                    .iter()
                    .map(|(c, w)| (c.key().to_string(), *w))
                    .collect();
            }
        }
        let _ = self.save_cfg();
    }

    fn sort_list(&self, list: &mut Vec<&Torrent>) {
        let Some(inst) = self.cfg.active_instance() else {
            return;
        };
        let Some((key, asc)) = inst.sort.clone() else {
            list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            return;
        };
        let col = Col::from_key(&key).unwrap_or(Col::Name);
        list.sort_by(|a, b| {
            let ord = match col {
                Col::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                Col::Size => a.size.cmp(&b.size),
                Col::Progress => a
                    .progress
                    .partial_cmp(&b.progress)
                    .unwrap_or(std::cmp::Ordering::Equal),
                Col::Status => a.state.label().cmp(b.state.label()),
                Col::Seeds => (a.num_seeds).cmp(&b.num_seeds),
                Col::Down => a.dlspeed.cmp(&b.dlspeed),
                Col::Up => a.upspeed.cmp(&b.upspeed),
                Col::Eta => a.eta.cmp(&b.eta),
                Col::Ratio => a.ratio.partial_cmp(&b.ratio).unwrap_or(std::cmp::Ordering::Equal),
                Col::Category => a.category.cmp(&b.category),
                Col::Tags => a.tags.join(",").cmp(&b.tags.join(",")),
                Col::Added => a.added_on.cmp(&b.added_on),
                Col::Logos => super::tracker_host(&a.tracker).cmp(&super::tracker_host(&b.tracker)),
            };
            if asc {
                ord
            } else {
                ord.reverse()
            }
        });
    }

    fn select_row(&mut self, list: &[&Torrent], hash: &str, ctrl: bool, shift: bool) {
        // El panel de detalles sigue al torrent pulsado, sin cerrarse ni recolocarse.
        if self.details_open {
            self.details_for = Some(hash.to_string());
        }
        if shift {
            if let Some(anchor) = &self.last_clicked {
                let ai = list.iter().position(|t| &t.hash == anchor);
                let ci = list.iter().position(|t| t.hash == hash);
                if let (Some(a), Some(c)) = (ai, ci) {
                    let (lo, hi) = if a <= c { (a, c) } else { (c, a) };
                    self.selected.clear();
                    for t in &list[lo..=hi] {
                        self.selected.insert(t.hash.clone());
                    }
                    return;
                }
            }
        }
        if ctrl {
            if !self.selected.insert(hash.to_string()) {
                self.selected.remove(hash);
            }
        } else {
            self.selected.clear();
            self.selected.insert(hash.to_string());
        }
        self.last_clicked = Some(hash.to_string());
    }

    // ------------------------------------------------------------ filas

    fn paint_row(
        &self,
        ui: &Ui,
        t: &Torrent,
        rect: Rect,
        selected: bool,
        cols: &[Col],
        widths: &[f32],
        idx: usize,
        vmax: (f32, f32),
    ) {
        let p = self.pal;
        let painter = ui.painter_at(rect);

        if selected {
            painter.rect_filled(rect, CornerRadius::ZERO, p.sel);
        } else if idx % 2 == 1 {
            painter.rect_filled(rect, CornerRadius::ZERO, p.hover.gamma_multiply(0.5));
        }
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, p.border.gamma_multiply(0.55)),
        );
        if selected {
            painter.rect_filled(
                Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
                CornerRadius::ZERO,
                p.accent,
            );
        }

        let font = FontId::new(
            self.cfg.ui.font_size,
            FontFamily::Name("ui".into()),
        );
        let small = FontId::new(
            self.cfg.ui.font_size - 2.0,
            FontFamily::Name("ui".into()),
        );
        let mut x = rect.left();

        for (i, col) in cols.iter().enumerate() {
            let w = widths[i];
            let cell = Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, rect.height()));
            let inner = cell.shrink2(egui::vec2(8.0, 0.0));
            match col {
                Col::Logos => {
                    let host = super::tracker_host(&t.tracker);
                    if !host.is_empty() {
                        let r = Rect::from_center_size(
                            cell.center(),
                            egui::vec2(18.0, 18.0),
                        );
                        self.icons.paint_tracker(&painter, &host, r);
                    }
                }
                Col::Name => {
                    let ir = inner.shrink2(egui::vec2(0.0, 2.0));
                    let text_x = if self.cfg.ui.show_state_icons {
                        let icon_rect = Rect::from_center_size(
                            egui::pos2(ir.left() + 8.0, ir.center().y),
                            egui::vec2(15.0, 15.0),
                        );
                        self.icons.paint_at(&painter, t.state.icon(), icon_rect);
                        icon_rect.right() + 7.0
                    } else {
                        ir.left() + 2.0
                    };
                    // Recorte estricto: el nombre nunca invade la columna siguiente.
                    painter
                        .with_clip_rect(Rect::from_min_max(
                            egui::pos2(text_x, ir.top()),
                            egui::pos2(ir.right(), ir.bottom()),
                        ))
                        .text(
                            egui::pos2(text_x, ir.center().y),
                            Align2::LEFT_CENTER,
                            &t.name,
                            font.clone(),
                            p.text,
                        );
                }
                Col::Status => {
                    let color = super::status_color(&p, t.state);
                    let galley = painter.layout_no_wrap(
                        t.state.label().to_string(),
                        small.clone(),
                        color,
                    );
                    let w = (galley.size().x + 14.0).min(cell.width() - 10.0);
                    if w > 20.0 {
                        let chip = Rect::from_min_size(
                            egui::pos2(cell.left() + 8.0, cell.center().y - galley.size().y / 2.0 - 3.0),
                            egui::vec2(w, galley.size().y + 6.0),
                        );
                        painter.rect_filled(chip, CornerRadius::same(9), color.gamma_multiply(0.16));
                        painter.galley(
                            egui::pos2(chip.left() + 7.0, chip.center().y - galley.size().y / 2.0),
                            galley,
                            color,
                        );
                    }
                }
                Col::Progress => {
                    let bar = Rect::from_center_size(inner.center(), egui::vec2(inner.width(), 16.0));
                    let frac = t.progress.clamp(0.0, 1.0) as f32;
                    let base = if t.state.is_error() {
                        p.danger
                    } else {
                        fmt::progress_color(t.progress)
                    };
                    let time = ui.input(|i| i.time) as f32;
                    crate::bars::progress(
                        &painter,
                        bar,
                        frac,
                        base,
                        &p,
                        self.cfg.ui.progress_style,
                        t.state.is_checking(),
                        time,
                    );
                    // Porcentaje legible sobre cualquier fondo.
                    let label = fmt::pct(t.progress);
                    let tfont = FontId::new(
                        self.cfg.ui.font_size - 2.5,
                        FontFamily::Name("bold".into()),
                    );
                    let galley = painter.layout_no_wrap(label, tfont, Color32::WHITE);
                    let covered = bar.width() * frac > galley.size().x + 18.0
                        && !matches!(self.cfg.ui.progress_style, crate::config::ProgressStyle::Slim);
                    if covered {
                        painter.with_clip_rect(bar).galley(
                            egui::pos2(
                                bar.center().x - galley.size().x / 2.0,
                                bar.center().y - galley.size().y / 2.0,
                            ),
                            galley,
                            Color32::WHITE,
                        );
                    } else {
                        let pill = Rect::from_center_size(
                            bar.center(),
                            galley.size() + egui::vec2(12.0, 3.0),
                        );
                        painter.rect_filled(
                            pill,
                            CornerRadius::same(4),
                            p.panel2.gamma_multiply(0.92),
                        );
                        painter.galley(
                            egui::pos2(
                                bar.center().x - galley.size().x / 2.0,
                                bar.center().y - galley.size().y / 2.0,
                            ),
                            galley,
                            p.text,
                        );
                    }
                }
                Col::Seeds => {
                    let mut job = LayoutJob::default();
                    job.append(
                        &format!("▲{}", t.num_seeds),
                        0.0,
                        egui::TextFormat {
                            font_id: font.clone(),
                            color: p.ok,
                            ..Default::default()
                        },
                    );
                    job.append(
                        &format!("  ▼{}", t.num_leechs),
                        0.0,
                        egui::TextFormat {
                            font_id: font.clone(),
                            color: p.danger,
                            ..Default::default()
                        },
                    );
                    let galley = painter.layout_job(job);
                    let pos = egui::pos2(
                        cell.right() - 8.0 - galley.size().x,
                        cell.center().y - galley.size().y / 2.0,
                    );
                    painter.galley(pos, galley, p.text);
                }
                Col::Down | Col::Up => {
                    let (v, col, vmax) = if *col == Col::Down {
                        (t.dlspeed, p.info, vmax.0)
                    } else {
                        (t.upspeed, p.ok, vmax.1)
                    };
                    let color = if v > 0 { col } else { p.muted };
                    if v > 0 && vmax > 0.0 {
                        let frac = v as f32 / vmax;
                        crate::bars::speed_bar(
                            &painter,
                            cell,
                            frac,
                            color,
                            &p,
                            self.cfg.ui.speed_bar_style,
                        );
                    }
                    painter.text(
                        egui::pos2(cell.right() - 8.0, cell.center().y),
                        Align2::RIGHT_CENTER,
                        fmt::speed(v),
                        font.clone(),
                        color,
                    );
                }
                Col::Size => {
                    painter.text(
                        egui::pos2(cell.right() - 8.0, cell.center().y),
                        Align2::RIGHT_CENTER,
                        fmt::bytes(t.size),
                        font.clone(),
                        p.text_dim,
                    );
                }
                Col::Eta => {
                    painter.text(
                        egui::pos2(cell.right() - 8.0, cell.center().y),
                        Align2::RIGHT_CENTER,
                        if t.progress >= 1.0 {
                            "—".to_string()
                        } else {
                            fmt::eta(t.eta)
                        },
                        font.clone(),
                        p.muted,
                    );
                }
                Col::Ratio => {
                    painter.text(
                        egui::pos2(cell.right() - 8.0, cell.center().y),
                        Align2::RIGHT_CENTER,
                        fmt::ratio(t.ratio),
                        font.clone(),
                        p.text_dim,
                    );
                }
                Col::Category => {
                    if !t.category.is_empty() {
                        self.chip(
                            ui,
                            &painter,
                            cell,
                            &t.category,
                            Color32::from_rgb(251, 146, 60),
                            font.clone(),
                        );
                    } else {
                        painter.text(
                            egui::pos2(cell.left() + 8.0, cell.center().y),
                            Align2::LEFT_CENTER,
                            "—",
                            font.clone(),
                            p.muted,
                        );
                    }
                }
                Col::Tags => {
                    if let Some(tag) = t.tags.first() {
                        let mut label = tag.clone();
                        if t.tags.len() > 1 {
                            label.push_str(&format!(" +{}", t.tags.len() - 1));
                        }
                        self.chip(
                            ui,
                            &painter,
                            cell,
                            &label,
                            Color32::from_rgb(45, 212, 191),
                            font.clone(),
                        );
                    } else {
                        painter.text(
                            egui::pos2(cell.left() + 8.0, cell.center().y),
                            Align2::LEFT_CENTER,
                            "—",
                            font.clone(),
                            p.muted,
                        );
                    }
                }
                Col::Added => {
                    painter.text(
                        egui::pos2(cell.left() + 8.0, cell.center().y),
                        Align2::LEFT_CENTER,
                        fmt::date(t.added_on),
                        small.clone(),
                        p.muted,
                    );
                }
            }
            x += w;
        }
    }

    fn chip(
        &self,
        _ui: &Ui,
        painter: &egui::Painter,
        cell: Rect,
        text: &str,
        color: Color32,
        font: FontId,
    ) {
        let galley = painter.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
        let w = (galley.size().x + 16.0).min(cell.width() - 12.0);
        let rect = Rect::from_min_size(
            egui::pos2(
                cell.left() + 8.0,
                cell.center().y - galley.size().y / 2.0 - 3.0,
            ),
            egui::vec2(w, galley.size().y + 6.0),
        );
        painter.rect_filled(rect, CornerRadius::same(9), color.gamma_multiply(0.18));
        painter.with_clip_rect(rect.shrink2(egui::vec2(8.0, 0.0))).galley(
            egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
    }

    // ------------------------------------------------------------ menú

    /// Hashes a los que aplicar una acción del menú contextual.
    fn action_hashes(&self, hash: &str) -> Vec<String> {
        if self.selected.contains(hash) && self.selected.len() > 1 {
            self.selected.iter().cloned().collect()
        } else {
            vec![hash.to_string()]
        }
    }

    fn menu_item(&self, ui: &mut Ui, icon: &str, text: &str, color: Option<Color32>) -> bool {
        let img = egui::Image::new((
            self.icons.tex(icon).unwrap_or_default(),
            egui::vec2(15.0, 15.0),
        ));
        let mut rt = RichText::new(text).size(self.cfg.ui.font_size);
        if let Some(c) = color {
            rt = rt.color(c);
        }
        ui.add(egui::Button::image_and_text(img, rt)).clicked()
    }

    /// Submenú con icono en la cabecera.
    fn submenu(
        &mut self,
        ui: &mut Ui,
        icon: &str,
        label: &str,
        content: impl FnOnce(&mut Self, &mut Ui),
    ) {
        let img = egui::Image::new((
            self.icons.tex(icon).unwrap_or_default(),
            egui::vec2(15.0, 15.0),
        ));
        let btn = egui::Button::image_and_text(
            img,
            RichText::new(label).size(self.cfg.ui.font_size),
        );
        egui::containers::menu::MenuButton::from_button(btn).ui(ui, |ui| {
            ui.set_style(self.ui_style());
            content(self, ui);
        });
    }

    fn menu_check(&self, ui: &mut Ui, icon: &str, text: &str, checked: bool) -> bool {
        let img = egui::Image::new((
            self.icons.tex(icon).unwrap_or_default(),
            egui::vec2(15.0, 15.0),
        ));
        ui.add(
            egui::Button::image_and_text(
                img,
                RichText::new(format!("{} {}", if checked { "✓" } else { " " }, text))
                    .size(self.cfg.ui.font_size),
            ),
        )
        .clicked()
    }

    pub(crate) fn row_menu_items(&mut self, ui: &mut Ui, hash: &str) {
        let Some(t) = self
            .view
            .as_ref()
            .and_then(|v| v.snap.torrents.get(hash).cloned())
        else {
            return;
        };
        let hashes = self.action_hashes(hash);
        let multi = hashes.len() > 1;
        let p = self.pal;

        if multi {
            ui.label(
                RichText::new(format!("{} torrents seleccionados", hashes.len()))
                    .size(self.cfg.ui.font_size - 1.5)
                    .color(p.muted),
            );
            ui.separator();
        }

        let paused = t.state.is_paused();
        if paused {
            if self.menu_item(ui, "play", "Reanudar", None) {
                self.send(Cmd::Resume(hashes.clone()));
                ui.close();
            }
        } else if self.menu_item(ui, "pause", "Pausar", None) {
            self.send(Cmd::Pause(hashes.clone()));
            ui.close();
        }
        if self.menu_check(ui, "force", "Forzar inicio", t.force_start) {
            self.send(Cmd::ForceStart {
                hashes: hashes.clone(),
                on: !t.force_start,
            });
            ui.close();
        }
        if self.menu_item(ui, "recheck", "Comprobar de nuevo", None) {
            self.send(Cmd::Recheck(hashes.clone()));
            ui.close();
        }
        if self.menu_item(ui, "refresh", "Reanunciar a trackers", None) {
            self.send(Cmd::Reannounce(hashes.clone()));
            ui.close();
        }

        let all_tags: Vec<String> = self
            .view
            .as_ref()
            .map(|v| v.snap.tags.clone())
            .unwrap_or_default();
        let mut tags_of: Vec<String> = t.tags.iter().filter(|g| !g.is_empty()).cloned().collect();
        tags_of.sort();
        let cats: Vec<String> = self
            .view
            .as_ref()
            .map(|v| v.snap.categories.keys().cloned().collect())
            .unwrap_or_default();

        ui.separator();
        self.submenu(ui, "queued", "Prioridad de cola", |app, ui| {
            let hashes = hashes.clone();
            for (kind, label, icon) in [
                (crate::worker::Prio::Top, "Mover arriba del todo", "force"),
                (crate::worker::Prio::Up, "Subir", "up"),
                (crate::worker::Prio::Down, "Bajar", "down"),
                (crate::worker::Prio::Bottom, "Mover abajo del todo", "stop"),
            ] {
                if app.menu_item(ui, icon, label, None) {
                    app.send(Cmd::Priority {
                        hashes: hashes.clone(),
                        kind,
                    });
                    ui.close();
                }
            }
        });

        self.submenu(ui, "category", "Categoría", |app, ui| {
            let hashes = hashes.clone();
            if app.menu_item(ui, "category", "Sin categoría", Some(app.pal.text_dim)) {
                app.send(Cmd::SetCategory {
                    hashes: hashes.clone(),
                    category: String::new(),
                });
                ui.close();
            }
            for c in &cats {
                if app.menu_item(ui, "category", c, None) {
                    app.send(Cmd::SetCategory {
                        hashes: hashes.clone(),
                        category: c.clone(),
                    });
                    ui.close();
                }
            }
            ui.separator();
            if app.menu_item(ui, "plus", "Nueva categoría…", None) {
                app.dialogs.new_category = Some((hashes.clone(), String::new()));
                ui.close();
            }
        });

        self.submenu(ui, "tag", "Etiquetas", |app, ui| {
            let hashes = hashes.clone();
            let present: Vec<String> = tags_of.clone();
            if app.menu_item(ui, "plus", "Añadir etiqueta…", None) {
                app.dialogs.add_tag = Some((hashes.clone(), String::new()));
                ui.close();
            }
            for g in &all_tags {
                if !present.contains(g) {
                    if app.menu_item(ui, "tag", &format!("Añadir «{g}»"), None) {
                        app.send(Cmd::AddTags {
                            hashes: hashes.clone(),
                            tags: vec![g.clone()],
                        });
                        ui.close();
                    }
                }
            }
            if present.is_empty() {
                ui.label(
                    RichText::new("sin etiquetas")
                        .size(app.cfg.ui.font_size - 2.0)
                        .color(app.pal.muted),
                );
            } else {
                ui.separator();
                for g in &present {
                    if app.menu_item(ui, "tag", &format!("Quitar «{g}»"), Some(app.pal.danger)) {
                        app.send(Cmd::RemoveTags {
                            hashes: hashes.clone(),
                            tags: vec![g.clone()],
                        });
                        ui.close();
                    }
                }
            }
        });

        if self.menu_item(ui, "moving", "Mover ubicación…", None) {
            self.dialogs.location = Some((hashes.clone(), t.save_path.clone()));
            ui.close();
        }
        if self.menu_item(ui, "limit", "Límite de velocidad…", None) {
            self.dialogs.speed_limit =
                Some((hashes.clone(), t.dl_limit / 1024, t.up_limit / 1024));
            ui.close();
        }
        if self.menu_item(ui, "alt", "Límites de compartición…", None) {
            self.dialogs.share_limits =
                Some((hashes.clone(), t.max_ratio, t.max_seeding_time / 60));
            ui.close();
        }
        if !multi && self.menu_item(ui, "edit", "Renombrar…", None) {
            self.dialogs.rename = Some((hash.to_string(), t.name.clone()));
            ui.close();
        }

        ui.separator();
        if !multi {
            if self.menu_check(ui, "seq", "Descarga secuencial", t.seq_dl) {
                self.send(Cmd::SeqDownload(hashes.clone()));
                ui.close();
            }
            if self.menu_check(ui, "settings", "Gestión automática", t.auto_tmm) {
                self.send(Cmd::AutoManagement {
                    hashes: hashes.clone(),
                    on: !t.auto_tmm,
                });
                ui.close();
            }
            if self.menu_check(ui, "up", "Super seeding", t.super_seeding) {
                self.send(Cmd::SuperSeeding {
                    hashes: hashes.clone(),
                    on: !t.super_seeding,
                });
                ui.close();
            }
        } else if self.menu_item(ui, "seq", "Descarga secuencial", None) {
            self.send(Cmd::SeqDownload(hashes.clone()));
            ui.close();
        }

        ui.separator();
        if self.menu_item(ui, "copy", "Copiar enlace magnet", None) {
            let text = if multi {
                let mut v: Vec<String> = self
                    .view
                    .as_ref()
                    .map(|view| {
                        hashes
                            .iter()
                            .filter_map(|h| view.snap.torrents.get(h))
                            .map(|x| {
                                if x.magnet.is_empty() {
                                    format!("magnet:?xt=urn:btih:{}", x.hash)
                                } else {
                                    x.magnet.clone()
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                v.sort();
                v.join("\n")
            } else if t.magnet.is_empty() {
                format!("magnet:?xt=urn:btih:{}", t.hash)
            } else {
                t.magnet.clone()
            };
            copy_text(ui.ctx(), text);
            self.toast("Copiado al portapapeles", false);
            ui.close();
        }
        if !multi {
            if self.menu_item(ui, "copy", "Copiar infohash", None) {
                copy_text(ui.ctx(), t.hash.clone());
                ui.close();
            }
            if self.menu_item(ui, "copy", "Copiar nombre", None) {
                copy_text(ui.ctx(), t.name.clone());
                ui.close();
            }
            if self.menu_item(ui, "copy", "Copiar ruta", None) {
                copy_text(ui.ctx(), t.save_path.clone());
                ui.close();
            }
            if self.menu_item(ui, "folder", "Abrir carpeta", None) {
                open_in_explorer(&t.save_path);
                ui.close();
            }
        }

        ui.separator();
        if self.menu_item(ui, "trash", "Eliminar…", Some(p.danger)) {
            self.dialogs.delete = Some(hashes);
            ui.close();
        }
    }

    // ------------------------------------------------------------ columnas (menú)

    pub(crate) fn columns_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(220.0);
        ui.label(RichText::new("Mostrar columnas").size(self.cfg.ui.font_size - 1.0).color(self.pal.muted));
        let mut changed = false;
        for col in Col::ALL {
            let mut on = !self.cols.hidden.contains(&col);
            if col == Col::Name {
                ui.add_enabled(false, egui::Checkbox::new(&mut on, col.label()));
                continue;
            }
            if ui.checkbox(&mut on, col.label()).changed() {
                if on {
                    self.cols.hidden.remove(&col);
                } else {
                    self.cols.hidden.insert(col);
                }
                changed = true;
            }
        }
        ui.separator();
        ui.label(
            RichText::new("Arrastra las cabeceras para reordenar")
                .size(self.cfg.ui.font_size - 2.0)
                .color(self.pal.muted),
        );
        if ui.button("Restablecer columnas").clicked() {
            self.cols = Columns::default();
            changed = true;
        }
        if changed {
            self.save_columns();
        }
    }

}
