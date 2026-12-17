//! Tiles the diffuse maps of the given texture sets into one image, for a look.
//! cargo run --release --example contact_sheet -- out.png set1 set2 ...
use image::{imageops, RgbImage};
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, sets) = args.split_first().expect("out.png set...");
    let cell = 300u32;
    let cols = 6u32;
    let rows = (sets.len() as u32).div_ceil(cols);
    let mut sheet = RgbImage::new(cols * cell, rows * cell);
    for (i, s) in sets.iter().enumerate() {
        let p = format!("assets/textures/{s}/{s}_diff_2k.jpg");
        let img = image::open(&p).expect(&p).to_rgb8();
        let small = imageops::resize(&img, cell - 4, cell - 4, imageops::FilterType::Triangle);
        imageops::overlay(&mut sheet, &small, ((i as u32 % cols) * cell) as i64, ((i as u32 / cols) * cell) as i64);
    }
    sheet.save(out).unwrap();
}
