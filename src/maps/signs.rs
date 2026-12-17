//! Hospital signage: room plaques by the doors, hanging direction signs in the
//! corridors, a floor directory by the stairs. The text is drawn into a texture
//! in a small block-letter face, then aged: faded, grimy, paint flaking off.

use bevy::asset::RenderAssetUsages;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Paint schemes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    /// Off-white letters on hospital blue: room plaques and direction signs.
    Blue,
    /// Black on yellowed white: notices.
    White,
    /// White on red: warnings (the morgue).
    Red,
    /// Off-white on dark green: stairs and ways out.
    Green,
}

impl Style {
    fn colors(self) -> ([f32; 3], [f32; 3]) {
        match self {
            Style::Blue => ([0.07, 0.17, 0.36], [0.86, 0.86, 0.8]),
            Style::White => ([0.78, 0.76, 0.68], [0.06, 0.06, 0.06]),
            Style::Red => ([0.5, 0.06, 0.05], [0.88, 0.86, 0.8]),
            Style::Green => ([0.05, 0.26, 0.15], [0.86, 0.88, 0.8]),
        }
    }
}

/// One sign: its lines of text (upper-cased; `^` `<` `>` `_` are arrows ahead,
/// left, right and down), where its face's centre is, which way the face looks,
/// and how tall a letter is in metres.
#[derive(Clone, Debug)]
pub struct Sign {
    pub lines: Vec<String>,
    pub at: Vec3,
    pub facing: Vec3,
    pub cap: f32,
    pub style: Style,
    /// Centre each line (plaques), or start them all at the left (lists).
    pub center: bool,
    /// Pad the text to this many characters wide (so the two faces of a hanging
    /// sign come out the same size).
    pub cols: usize,
    /// Tilt about its own vertical, radians: hanging loose, knocked askew.
    pub skew: f32,
    pub seed: u32,
}

impl Sign {
    pub fn new(lines: &[&str], at: Vec3, facing: Vec3, cap: f32, style: Style) -> Self {
        let lines: Vec<String> = lines.iter().map(|s| s.to_uppercase()).collect();
        let seed = (at.x * 131.0 + at.y * 17.0 + at.z * 53.0).abs() as u32 ^ lines.iter().map(|l| l.len() as u32).sum::<u32>() * 7919;
        Self { lines, at, facing, cap, style, center: true, cols: 0, skew: 0.0, seed }
    }
    pub fn left(mut self) -> Self {
        self.center = false;
        self
    }
    pub fn cols(mut self, n: usize) -> Self {
        self.cols = n;
        self
    }
    /// Its width and height in metres.
    pub fn size(&self) -> Vec2 {
        let (w, h) = self.pixels();
        Vec2::new(w as f32, h as f32) * self.cap / 7.0
    }
    fn width_chars(&self) -> usize {
        self.lines.iter().map(|l| l.chars().count()).max().unwrap_or(1).max(self.cols)
    }
    /// Unscaled size in font pixels.
    fn pixels(&self) -> (usize, usize) {
        let w = self.width_chars() * 6 - 1 + 2 * PAD;
        let h = self.lines.len() * 10 - 3 + 2 * PAD;
        (w, h)
    }
}

const PAD: usize = 6;
const SCALE: usize = 4;

/// The 5 x 7 glyph for a character.
fn glyph(c: char) -> [&'static str; 7] {
    match c {
        'A' => ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
        'B' => ["11110", "10001", "10001", "11110", "10001", "10001", "11110"],
        'C' => ["01111", "10000", "10000", "10000", "10000", "10000", "01111"],
        'D' => ["11110", "10001", "10001", "10001", "10001", "10001", "11110"],
        'E' => ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
        'F' => ["11111", "10000", "10000", "11110", "10000", "10000", "10000"],
        'G' => ["01111", "10000", "10000", "10011", "10001", "10001", "01111"],
        'H' => ["10001", "10001", "10001", "11111", "10001", "10001", "10001"],
        'I' => ["11111", "00100", "00100", "00100", "00100", "00100", "11111"],
        'J' => ["00111", "00010", "00010", "00010", "00010", "10010", "01100"],
        'K' => ["10001", "10010", "10100", "11000", "10100", "10010", "10001"],
        'L' => ["10000", "10000", "10000", "10000", "10000", "10000", "11111"],
        'M' => ["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
        'N' => ["10001", "11001", "10101", "10011", "10001", "10001", "10001"],
        'O' => ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
        'P' => ["11110", "10001", "10001", "11110", "10000", "10000", "10000"],
        'Q' => ["01110", "10001", "10001", "10001", "10101", "10010", "01101"],
        'R' => ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
        'S' => ["01111", "10000", "10000", "01110", "00001", "00001", "11110"],
        'T' => ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
        'U' => ["10001", "10001", "10001", "10001", "10001", "10001", "01110"],
        'V' => ["10001", "10001", "10001", "10001", "10001", "01010", "00100"],
        'W' => ["10001", "10001", "10001", "10101", "10101", "10101", "01010"],
        'X' => ["10001", "10001", "01010", "00100", "01010", "10001", "10001"],
        'Y' => ["10001", "10001", "01010", "00100", "00100", "00100", "00100"],
        'Z' => ["11111", "00001", "00010", "00100", "01000", "10000", "11111"],
        '0' => ["01110", "10001", "10011", "10101", "11001", "10001", "01110"],
        '1' => ["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
        '2' => ["01110", "10001", "00001", "00010", "00100", "01000", "11111"],
        '3' => ["11110", "00001", "00001", "01110", "00001", "00001", "11110"],
        '4' => ["00010", "00110", "01010", "10010", "11111", "00010", "00010"],
        '5' => ["11111", "10000", "11110", "00001", "00001", "10001", "01110"],
        '6' => ["00110", "01000", "10000", "11110", "10001", "10001", "01110"],
        '7' => ["11111", "00001", "00010", "00100", "01000", "01000", "01000"],
        '8' => ["01110", "10001", "10001", "01110", "10001", "10001", "01110"],
        '9' => ["01110", "10001", "10001", "01111", "00001", "00010", "01100"],
        '-' => ["00000", "00000", "00000", "11111", "00000", "00000", "00000"],
        '.' => ["00000", "00000", "00000", "00000", "00000", "01100", "01100"],
        ',' => ["00000", "00000", "00000", "00000", "01100", "00100", "01000"],
        '\'' => ["00100", "00100", "01000", "00000", "00000", "00000", "00000"],
        '&' => ["01100", "10010", "10100", "01000", "10101", "10010", "01101"],
        '/' => ["00001", "00010", "00010", "00100", "01000", "01000", "10000"],
        ':' => ["00000", "01100", "01100", "00000", "01100", "01100", "00000"],
        '!' => ["00100", "00100", "00100", "00100", "00100", "00000", "00100"],
        '^' => ["00100", "01110", "10101", "00100", "00100", "00100", "00100"],
        '_' => ["00100", "00100", "00100", "00100", "10101", "01110", "00100"],
        '<' => ["00000", "00100", "01000", "11111", "01000", "00100", "00000"],
        '>' => ["00000", "00100", "00010", "11111", "00010", "00100", "00000"],
        _ => ["00000", "00000", "00000", "00000", "00000", "00000", "00000"],
    }
}

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ s.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Smooth value noise, `cell` pixels to a cell.
fn noise(x: usize, y: usize, cell: f32, s: u32) -> f32 {
    let (fx, fy) = (x as f32 / cell, y as f32 / cell);
    let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
    let (tx, ty) = (fx - ix as f32, fy - iy as f32);
    let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let a = hash(ix, iy, s) + (hash(ix + 1, iy, s) - hash(ix, iy, s)) * tx;
    let b = hash(ix, iy + 1, s) + (hash(ix + 1, iy + 1, s) - hash(ix, iy + 1, s)) * tx;
    a + (b - a) * ty
}

/// The sign's face as a texture.
fn render(sign: &Sign) -> Image {
    let (pw, ph) = sign.pixels();
    let (w, h) = (pw * SCALE, ph * SCALE);
    let cols = sign.width_chars();
    // Font pixels that are lettering (or the border).
    let mut ink = vec![false; pw * ph];
    for (li, line) in sign.lines.iter().enumerate() {
        let n = line.chars().count();
        let x0 = PAD + if sign.center { (cols - n) * 3 } else { 0 };
        let y0 = PAD + li * 10;
        for (ci, c) in line.chars().enumerate() {
            for (ry, row) in glyph(c).iter().enumerate() {
                for (rx, bit) in row.chars().enumerate() {
                    if bit == '1' {
                        ink[(y0 + ry) * pw + x0 + ci * 6 + rx] = true;
                    }
                }
            }
        }
    }
    // A thin keyline round the edge.
    for x in 1..pw - 1 {
        ink[pw + x] = true;
        ink[(ph - 2) * pw + x] = true;
    }
    for y in 1..ph - 1 {
        ink[y * pw + 1] = true;
        ink[y * pw + pw - 2] = true;
    }
    let (bg, fg) = sign.style.colors();
    let s = sign.seed;
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let on = ink[(y / SCALE) * pw + x / SCALE];
            let mut c = if on { fg } else { bg };
            // Faded unevenly, and dirt collected in blotches and runs down from the top.
            let fade = noise(x, y, 40.0, s) * 0.22;
            let grime = (noise(x, y, 14.0, s + 1) - 0.5).max(0.0) * 1.1 + noise(x, y * 1 / 6, 6.0, s + 2).powi(3) * 0.35 * (1.0 - y as f32 / h as f32);
            // Lettering flaking off in patches.
            let flake = on && noise(x, y, 5.0, s + 3) > 0.8;
            if flake {
                c = [bg[0] * 1.15, bg[1] * 1.15, bg[2] * 1.15];
            }
            let speck = hash(x as i32, y as i32, s + 4) * 0.12;
            for (i, ch) in c.iter().enumerate() {
                let grey = 0.42;
                let v = (ch + (grey - ch) * fade) * (1.0 - grime.min(0.75)) * (1.0 - speck);
                data[(y * w + x) * 4 + i] = (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
            }
            data[(y * w + x) * 4 + 3] = 255;
        }
    }
    Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

/// Puts the signs up: each face is a textured panel on a thin backing board.
pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, signs: &[Sign]) {
    let board = mats.add(StandardMaterial { base_color: Color::srgb(0.1, 0.1, 0.1), perceptual_roughness: 0.7, metallic: 0.3, ..default() });
    for sign in signs {
        let size = sign.size();
        let m = mats.add(StandardMaterial {
            base_color_texture: Some(images.add(render(sign))),
            perceptual_roughness: 0.72,
            reflectance: 0.3,
            ..default()
        });
        let f = sign.facing.normalize();
        let rot = Quat::from_rotation_y(f.x.atan2(f.z) + sign.skew);
        let normal = rot * Vec3::Z;
        commands.spawn((
            Mesh3d(meshes.add(Rectangle::new(size.x, size.y))),
            MeshMaterial3d(m),
            Transform::from_translation(sign.at).with_rotation(rot),
            NotShadowCaster,
        ));
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(size.x + 0.02, size.y + 0.02, 0.018))),
            MeshMaterial3d(board.clone()),
            Transform::from_translation(sign.at - normal * 0.0095).with_rotation(rot),
        ));
    }
}
