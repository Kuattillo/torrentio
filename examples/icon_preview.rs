//! Hoja de contactos de los estilos de icono (para revisión visual).
//! Uso: cargo run --example icon_preview -- salida.png

use image::{Rgba, RgbaImage};
use torrentio::config::IconStyle;
use torrentio::icons::{restyle, ICON_BYTES};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "icons.png".into());
    let picks = [
        "add", "gear", "pause", "play", "trash", "down", "up", "error", "search", "columns",
    ];
    let accent = egui::Color32::from_rgb(61, 157, 243);
    let cell = 32u32 * 3;
    let pad = 10u32;
    let cols = IconStyle::ALL.len() as u32;
    let rows = picks.len() as u32;
    let mut sheet = RgbaImage::from_pixel(
        pad + cols * (cell + pad),
        pad + rows * (cell + pad),
        Rgba([30, 32, 36, 255]),
    );
    for (ci, style) in IconStyle::ALL.iter().enumerate() {
        for (ri, name) in picks.iter().enumerate() {
            let bytes = ICON_BYTES
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, b)| *b)
                .unwrap();
            let mut img = image::load_from_memory(bytes).unwrap().to_rgba8();
            restyle(&mut img, *style, accent);
            if *style == IconStyle::Mono {
                for p in img.pixels_mut() {
                    let a = p.0[3];
                    p.0 = [235, 238, 242, a];
                }
            }
            let big = image::imageops::resize(
                &img,
                cell,
                cell,
                image::imageops::FilterType::Nearest,
            );
            let x = pad + ci as u32 * (cell + pad);
            let y = pad + ri as u32 * (cell + pad);
            image::imageops::overlay(&mut sheet, &big, x as i64, y as i64);
        }
    }
    sheet.save(&out).unwrap();
    println!("escrito {out}");
}
