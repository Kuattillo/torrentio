//! Dibujo de barras con varios estilos elegibles: barra de progreso de cada
//! fila, minibarra de velocidad de las columnas Bajada/Subida y el mini gráfico
//! de la barra de estado.

use crate::config::{GraphStyle, ProgressStyle, SpeedBarStyle};
use crate::theme::Palette;
use egui::{Color32, CornerRadius, Painter, Rect, Stroke};

/// Barra de progreso de una fila.
pub fn progress(
    painter: &Painter,
    bar: Rect,
    frac: f32,
    color: Color32,
    p: &Palette,
    style: ProgressStyle,
    checking: bool,
    time: f32,
) {
    let frac = frac.clamp(0.0, 1.0);
    match style {
        ProgressStyle::Relief => {
            painter.rect_filled(bar, CornerRadius::same(5), p.track);
            painter.rect_stroke(
                bar,
                CornerRadius::same(5),
                Stroke::new(1.0, p.border.gamma_multiply(0.7)),
                egui::StrokeKind::Inside,
            );
            if frac > 0.0 {
                let fill = Rect::from_min_size(
                    bar.min,
                    egui::vec2((bar.width() * frac).max(4.0), bar.height()),
                );
                painter.rect_filled(fill, CornerRadius::same(5), color);
                if fill.width() > 6.0 {
                    let gloss = Rect::from_min_max(
                        egui::pos2(fill.left() + 1.5, fill.top() + 1.0),
                        egui::pos2(fill.right() - 1.5, fill.top() + fill.height() * 0.45),
                    );
                    painter.rect_filled(gloss, CornerRadius::same(4), Color32::from_white_alpha(56));
                    let bottom = Rect::from_min_max(
                        egui::pos2(fill.left() + 1.5, fill.bottom() - 3.0),
                        egui::pos2(fill.right() - 1.5, fill.bottom() - 1.0),
                    );
                    painter.rect_filled(bottom, CornerRadius::same(2), Color32::from_black_alpha(46));
                }
            }
        }
        ProgressStyle::Flat => {
            painter.rect_filled(bar, CornerRadius::same(4), p.track);
            if frac > 0.0 {
                let fill = Rect::from_min_size(
                    bar.min,
                    egui::vec2((bar.width() * frac).max(3.0), bar.height()),
                );
                painter.rect_filled(fill, CornerRadius::same(4), color);
            }
        }
        ProgressStyle::Blocks => {
            // Segmentos separados: se lee como un indicador de «cuántos tramos».
            let n = ((bar.width() / 12.0).round() as usize).clamp(4, 40);
            let gap = 3.0;
            let seg_w = (bar.width() - gap * (n as f32 - 1.0)) / n as f32;
            let lit = (frac * n as f32).round() as usize;
            for i in 0..n {
                let x = bar.left() + i as f32 * (seg_w + gap);
                let r = Rect::from_min_size(
                    egui::pos2(x, bar.top() + 1.0),
                    egui::vec2(seg_w, bar.height() - 2.0),
                );
                let c = if i < lit {
                    color
                } else if i == lit && frac > 0.0 && frac < 1.0 {
                    color.gamma_multiply(0.45)
                } else {
                    p.track
                };
                painter.rect_filled(r, CornerRadius::same(2), c);
            }
        }
        ProgressStyle::Striped => {
            painter.rect_filled(bar, CornerRadius::same(5), p.track);
            if frac > 0.0 {
                let w = (bar.width() * frac).max(4.0);
                let fill = Rect::from_min_size(bar.min, egui::vec2(w, bar.height()));
                painter.rect_filled(fill, CornerRadius::same(5), color);
                // Franjas diagonales, desplazándose mientras haya descarga activa.
                let shift = if checking { time * 22.0 % 12.0 } else { 0.0 };
                let pf = painter.with_clip_rect(fill.intersect(bar));
                let mut x = fill.left() - bar.height() + shift;
                while x < fill.right() + bar.height() {
                    let a = egui::pos2(x, fill.bottom());
                    let b = egui::pos2(x + bar.height(), fill.top());
                    pf.line_segment([a, b], Stroke::new(4.0, Color32::from_white_alpha(40)));
                    x += 12.0;
                }
            }
        }
        ProgressStyle::Neon => {
            painter.rect_filled(bar, CornerRadius::same(5), p.panel3);
            if frac > 0.0 {
                let w = (bar.width() * frac).max(4.0);
                let fill = Rect::from_min_size(bar.min, egui::vec2(w, bar.height()));
                // Halo: dos capas ampliadas con alfa bajo.
                painter.rect_filled(fill.expand2(egui::vec2(2.0, 3.0)), CornerRadius::same(7), color.gamma_multiply(0.18));
                painter.rect_filled(fill.expand2(egui::vec2(1.0, 1.5)), CornerRadius::same(6), color.gamma_multiply(0.35));
                painter.rect_filled(fill.shrink2(egui::vec2(0.0, 3.0)), CornerRadius::same(4), color);
                painter.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(fill.left() + 2.0, fill.top() + 4.0),
                        egui::vec2((fill.width() - 4.0).max(1.0), (fill.height() - 8.0).max(1.0)),
                    ),
                    CornerRadius::same(3),
                    Color32::from_white_alpha(150),
                );
            }
        }
        ProgressStyle::Slim => {
            // Línea fina centrada: menos tinta, más aire.
            let thin = Rect::from_center_size(bar.center(), egui::vec2(bar.width(), 6.0));
            painter.rect_filled(thin, CornerRadius::same(3), p.track);
            if frac > 0.0 {
                let fill = Rect::from_min_size(
                    thin.min,
                    egui::vec2((thin.width() * frac).max(3.0), thin.height()),
                );
                painter.rect_filled(fill, CornerRadius::same(3), color);
            }
        }
    }
    if checking && !matches!(style, ProgressStyle::Striped) {
        // Rayado de «comprobando» común a los estilos que no lo traen propio.
        let offset = (time * 18.0) % 14.0;
        let mut sx = bar.left() - 14.0 + offset;
        while sx < bar.right() {
            let x0 = sx.max(bar.left());
            let x1 = (sx + 3.0).min(bar.right());
            if x1 > x0 && sx < bar.left() + bar.width() * frac {
                painter.line_segment(
                    [egui::pos2(x0, bar.bottom()), egui::pos2(x1, bar.top())],
                    Stroke::new(2.0, Color32::from_white_alpha(34)),
                );
            }
            sx += 14.0;
        }
    }
}

/// Minibarra de velocidad dentro de la celda Bajada/Subida.
/// `frac` es 0..1 relativo a la velocidad máxima de la lista visible.
pub fn speed_bar(
    painter: &Painter,
    cell: Rect,
    frac: f32,
    color: Color32,
    p: &Palette,
    style: SpeedBarStyle,
) {
    let frac = frac.clamp(0.0, 1.0);
    let inner = cell.shrink2(egui::vec2(6.0, 4.0));
    match style {
        SpeedBarStyle::Off => {}
        SpeedBarStyle::Fill => {
            if frac > 0.0 {
                let w = (inner.width() * frac).max(2.0);
                let r = Rect::from_min_size(
                    egui::pos2(inner.right() - w, inner.top()),
                    egui::vec2(w, inner.height()),
                );
                painter.rect_filled(r, CornerRadius::same(4), color.gamma_multiply(0.22));
            }
        }
        SpeedBarStyle::Underline => {
            let base = Rect::from_min_max(
                egui::pos2(inner.left(), cell.bottom() - 4.0),
                egui::pos2(inner.right(), cell.bottom() - 2.0),
            );
            painter.rect_filled(base, CornerRadius::same(1), p.track.gamma_multiply(0.6));
            if frac > 0.0 {
                let w = (base.width() * frac).max(2.0);
                let r = Rect::from_min_size(base.min, egui::vec2(w, base.height()));
                painter.rect_filled(r, CornerRadius::same(1), color);
            }
        }
        SpeedBarStyle::Side => {
            // Barra vertical pegada al borde derecho: crece desde abajo.
            let base = Rect::from_min_max(
                egui::pos2(cell.right() - 4.0, inner.top()),
                egui::pos2(cell.right() - 1.0, inner.bottom()),
            );
            painter.rect_filled(base, CornerRadius::same(1), p.track.gamma_multiply(0.6));
            if frac > 0.0 {
                let h = (base.height() * frac).max(2.0);
                let r = Rect::from_min_max(
                    egui::pos2(base.left(), base.bottom() - h),
                    egui::pos2(base.right(), base.bottom()),
                );
                painter.rect_filled(r, CornerRadius::same(1), color);
            }
        }
    }
}

/// Mini gráfico de la barra de estado (velocidad de bajada y subida).
pub fn graph(painter: &Painter, rect: Rect, hist: &[(f32, f32)], p: &Palette, style: GraphStyle) {
    painter.rect_filled(rect, CornerRadius::same(4), p.panel3.gamma_multiply(0.5));
    if hist.len() < 2 {
        return;
    }
    let max = hist.iter().map(|(d, u)| d.max(*u)).fold(1.0_f32, f32::max);
    let n = hist.len();
    let y_of = |v: f32, i: usize| -> f32 {
        let x = rect.left() + rect.width() * (i as f32 / (n - 1) as f32);
        let y = rect.bottom() - 2.0 - (v / max) * (rect.height() - 4.0);
        let _ = x;
        y
    };
    match style {
        GraphStyle::Line => {
            for (ch, color) in [(0usize, p.info), (1usize, p.ok)] {
                let pts: Vec<egui::Pos2> = hist
                    .iter()
                    .enumerate()
                    .map(|(i, (d, u))| {
                        let v = if ch == 0 { *d } else { *u };
                        egui::pos2(
                            rect.left() + rect.width() * (i as f32 / (n - 1) as f32),
                            y_of(v, i),
                        )
                    })
                    .collect();
                painter.add(egui::Shape::line(
                    pts,
                    Stroke::new(if ch == 0 { 1.4 } else { 1.2 }, color),
                ));
            }
        }
        GraphStyle::Area => {
            for (ch, color) in [(0usize, p.info), (1usize, p.ok)] {
                let mut pts: Vec<egui::Pos2> = vec![egui::pos2(rect.left(), rect.bottom())];
                for (i, (d, u)) in hist.iter().enumerate() {
                    let v = if ch == 0 { *d } else { *u };
                    pts.push(egui::pos2(
                        rect.left() + rect.width() * (i as f32 / (n - 1) as f32),
                        y_of(v, i),
                    ));
                }
                pts.push(egui::pos2(rect.right(), rect.bottom()));
                painter.add(egui::Shape::convex_polygon(
                    pts,
                    color.gamma_multiply(if ch == 0 { 0.28 } else { 0.18 }),
                    Stroke::new(1.0, color),
                ));
            }
        }
        GraphStyle::Bars => {
            let slot = rect.width() / n as f32;
            let bw = (slot * 0.42).max(1.0);
            for (i, (d, u)) in hist.iter().enumerate() {
                let x = rect.left() + i as f32 * slot;
                for (ch, v, color) in [(0usize, *d, p.info), (1usize, *u, p.ok)] {
                    let h = (v / max) * (rect.height() - 4.0);
                    if h <= 0.0 {
                        continue;
                    }
                    let bx = x + if ch == 0 { 0.0 } else { slot - bw };
                    let r = Rect::from_min_max(
                        egui::pos2(bx, rect.bottom() - 2.0 - h),
                        egui::pos2(bx + bw, rect.bottom() - 2.0),
                    );
                    painter.rect_filled(r, CornerRadius::same(1), color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todos_los_estilos_se_declaran() {
        assert_eq!(ProgressStyle::ALL.len(), 6);
        assert_eq!(SpeedBarStyle::ALL.len(), 4);
        assert_eq!(GraphStyle::ALL.len(), 3);
        // Las etiquetas no se repiten: si no, el usuario no distingue opciones.
        for w in [
            ProgressStyle::ALL
                .iter()
                .map(|s| s.label())
                .collect::<Vec<_>>(),
            SpeedBarStyle::ALL.iter().map(|s| s.label()).collect(),
            GraphStyle::ALL.iter().map(|s| s.label()).collect(),
        ] {
            let mut v = w.clone();
            v.sort_unstable();
            v.dedup();
            assert_eq!(v.len(), w.len());
        }
    }
}
