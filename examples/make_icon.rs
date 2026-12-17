//! Turns assets/icon_source.jpg into the game's icon: rounded corners made
//! transparent, then assets/icon.ico (16-256 px, for the exe) and
//! assets/icon.png (256 px, for the window and taskbar while playing).
//!
//!     cargo run --release --example make_icon

use image::{imageops, ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;

fn main() {
    let src = image::open("assets/icon_source.jpg").expect("assets/icon_source.jpg").to_rgba8();
    let size = src.width().min(src.height());
    let mut img: RgbaImage = imageops::crop_imm(&src, 0, 0, size, size).to_image();
    // The picture is a rounded tile on white: cut the white corners away.
    let r = size as f32 * 0.135;
    let s = size as f32;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let cx = fx.clamp(r, s - r);
        let cy = fy.clamp(r, s - r);
        let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
        let a = (r - d + 0.5).clamp(0.0, 1.0);
        *p = Rgba([p[0], p[1], p[2], (a * 255.0) as u8]);
    }
    let mut entries = Vec::new();
    for px in [256u32, 128, 64, 48, 32, 24, 16] {
        let small = imageops::resize(&img, px, px, imageops::FilterType::Lanczos3);
        let mut png = Vec::new();
        small.write_to(&mut Cursor::new(&mut png), ImageFormat::Png).unwrap();
        if px == 256 {
            std::fs::write("assets/icon.png", &png).unwrap();
        }
        entries.push((px, png));
    }
    // ICO: header, directory, then PNG payloads.
    let mut ico = vec![0u8, 0, 1, 0];
    ico.extend((entries.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * entries.len() as u32;
    for (px, png) in &entries {
        let b = if *px >= 256 { 0 } else { *px as u8 };
        ico.extend([b, b, 0, 0]);
        ico.extend(1u16.to_le_bytes());
        ico.extend(32u16.to_le_bytes());
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in &entries {
        ico.extend(png);
    }
    std::fs::write("assets/icon.ico", ico).unwrap();
    println!("wrote assets/icon.ico and assets/icon.png");
}
