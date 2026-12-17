//! Turns a photo of a surface into a tileable PBR set the game loads:
//! `<name>_diff_2k.jpg`, `_nor_gl_2k.jpg`, `_arm_2k.jpg` (AO, roughness, metal) and
//! `_disp_2k.jpg` (height, for parallax), in `assets/textures/<name>/`.
//!
//! cargo run --release --example make_texture_set -- <photo> <name> [size] [depth]
//!
//! Height comes from the photo's detail: dark pits, cracks and flaking edges sink
//! in, pale crust stands proud. Large-scale light and staining is removed from the
//! height first, so stains don't read as dents.

use image::{imageops, Rgb, RgbImage};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: make_texture_set <photo> <name> [size=2048] [depth=6.0]");
        std::process::exit(1);
    }
    let size: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2048);
    let depth: f32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(6.0);
    let name = &args[2];
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/textures").join(name);
    std::fs::create_dir_all(&out).unwrap();

    let src = image::open(&args[1]).expect("open photo").to_rgb8();
    // Square crop from the middle, scaled to size.
    let s = src.width().min(src.height());
    let crop = imageops::crop_imm(&src, (src.width() - s) / 2, (src.height() - s) / 2, s, s).to_image();
    let img = imageops::resize(&crop, size, size, imageops::FilterType::Lanczos3);
    let img = tileable(&img);
    let n = size as usize;

    // Even out the big lighting gradient across the photo (it would show as a repeat).
    let lum: Vec<f32> = img.pixels().map(|p| luma(p)).collect();
    let broad = blur(&lum, n, n / 6);
    let mean = lum.iter().sum::<f32>() / lum.len() as f32;
    let mut diff = img.clone();
    for (i, p) in diff.pixels_mut().enumerate() {
        let k = (mean / broad[i].max(0.02)).clamp(0.6, 1.6);
        let k = 1.0 + (k - 1.0) * 0.7;
        *p = Rgb(p.0.map(|c| ((c as f32 / 255.0 * k).min(1.0) * 255.0) as u8));
    }

    // Height: detail (fine minus a medium blur) plus a little of the mid-scale form.
    let lum: Vec<f32> = diff.pixels().map(|p| luma(p)).collect();
    let fine = blur(&lum, n, 2);
    let mid = blur(&lum, n, 14);
    let coarse = blur(&lum, n, 60);
    let mut h: Vec<f32> = (0..n * n).map(|i| (fine[i] - mid[i]) * 1.0 + (mid[i] - coarse[i]) * 0.6).collect();
    let (lo, hi) = range(&h);
    for v in &mut h {
        *v = ((*v - lo) / (hi - lo)).clamp(0.0, 1.0);
        // Pits are sharper than bumps.
        *v = v.powf(0.85);
    }

    // Normals (OpenGL: +Y up), from the height's slopes.
    let at = |x: isize, y: isize| h[(y.rem_euclid(n as isize) as usize) * n + x.rem_euclid(n as isize) as usize];
    let mut nor = RgbImage::new(size, size);
    for y in 0..n as isize {
        for x in 0..n as isize {
            let dx = (at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1)) - (at(x - 1, y - 1) + 2.0 * at(x - 1, y) + at(x - 1, y + 1));
            let dy = (at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1)) - (at(x - 1, y - 1) + 2.0 * at(x, y - 1) + at(x + 1, y - 1));
            let v = [-dx * depth, dy * depth, 1.0];
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            nor.put_pixel(x as u32, y as u32, Rgb([enc(v[0] / l), enc(v[1] / l), enc(v[2] / l)]));
        }
    }

    // AO from how far below its surroundings each point sits; roughness from the
    // surface: crust and pits rough, smooth dark damp patches a little less so.
    let around = blur(&h, n, 10);
    let mut arm = RgbImage::new(size, size);
    let mut disp = RgbImage::new(size, size);
    for i in 0..n * n {
        let (x, y) = ((i % n) as u32, (i / n) as u32);
        let ao = (1.0 - (around[i] - h[i]).max(0.0) * 2.6).clamp(0.25, 1.0);
        let damp = (1.0 - lum[i] / mean.max(0.01)).clamp(0.0, 1.0);
        let rough = (0.97 - damp * 0.18 - (1.0 - h[i]) * 0.04).clamp(0.6, 1.0);
        arm.put_pixel(x, y, Rgb([enc01(ao), enc01(rough), 0]));
        // The game's depth map: 1 = deepest.
        let d = enc01(1.0 - h[i]);
        disp.put_pixel(x, y, Rgb([d, d, d]));
    }

    let save = |img: &dyn Fn(&std::path::Path), suffix: &str| img(&out.join(format!("{name}_{suffix}_2k.jpg")));
    save(&|p| diff.save(p).unwrap(), "diff");
    save(&|p| nor.save(p).unwrap(), "nor_gl");
    save(&|p| arm.save(p).unwrap(), "arm");
    save(&|p| disp.save(p).unwrap(), "disp");
    println!("wrote {}", out.display());
}

fn luma(p: &Rgb<u8>) -> f32 {
    (0.2126 * p.0[0] as f32 + 0.7152 * p.0[1] as f32 + 0.0722 * p.0[2] as f32) / 255.0
}

fn enc(v: f32) -> u8 {
    ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8
}

fn enc01(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn range(v: &[f32]) -> (f32, f32) {
    // Robust: ignore the extreme 0.5% each side.
    let mut s: Vec<f32> = v.iter().step_by(7).copied().collect();
    s.sort_by(|a, b| a.total_cmp(b));
    let lo = s[s.len() / 200];
    let hi = s[s.len() - 1 - s.len() / 200];
    (lo, hi.max(lo + 1e-4))
}

/// Box blur (three passes ~ Gaussian), wrapping at the edges.
fn blur(v: &[f32], n: usize, r: usize) -> Vec<f32> {
    let mut a = v.to_vec();
    if r == 0 {
        return a;
    }
    for _ in 0..3 {
        a = pass(&a, n, r, true);
        a = pass(&a, n, r, false);
    }
    a
}

fn pass(v: &[f32], n: usize, r: usize, horizontal: bool) -> Vec<f32> {
    let mut out = vec![0.0; v.len()];
    let w = (2 * r + 1) as f32;
    for line in 0..n {
        let get = |i: isize| {
            let i = i.rem_euclid(n as isize) as usize;
            if horizontal { v[line * n + i] } else { v[i * n + line] }
        };
        let mut sum: f32 = (-(r as isize)..=r as isize).map(get).sum();
        for i in 0..n {
            let idx = if horizontal { line * n + i } else { i * n + line };
            out[idx] = sum / w;
            sum += get(i as isize + r as isize + 1) - get(i as isize - r as isize);
        }
    }
    out
}

/// Make the image wrap: blend it with a half-offset copy of itself across the
/// seams, so the edges match while the middle stays the original photo.
fn tileable(img: &RgbImage) -> RgbImage {
    let n = img.width();
    let half = n / 2;
    let mut out = img.clone();
    let band = n as f32 * 0.22;
    for y in 0..n {
        for x in 0..n {
            let ex = (x.min(n - 1 - x)) as f32;
            let ey = (y.min(n - 1 - y)) as f32;
            let w = 1.0 - (ex.min(ey) / band).clamp(0.0, 1.0);
            let w = w * w * (3.0 - 2.0 * w);
            if w <= 0.0 {
                continue;
            }
            let a = img.get_pixel(x, y).0;
            let b = img.get_pixel((x + half) % n, (y + half) % n).0;
            out.put_pixel(x, y, Rgb([0, 1, 2].map(|c| (a[c] as f32 * (1.0 - w) + b[c] as f32 * w) as u8)));
        }
    }
    out
}
