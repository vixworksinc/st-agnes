//! Bakes a separate alpha map into a leaf texture: bake_alpha <diffuse.png> <alpha.jpg>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let diff = image::open(&a[1]).unwrap().to_rgba8();
    let alpha = image::open(&a[2]).unwrap().to_luma8();
    let alpha = image::imageops::resize(&alpha, diff.width(), diff.height(), image::imageops::FilterType::Triangle);
    let mut out = diff;
    for (x, y, p) in out.enumerate_pixels_mut() {
        p.0[3] = alpha.get_pixel(x, y).0[0];
    }
    out.save(&a[1]).unwrap();
    println!("baked {}", a[1]);
}
