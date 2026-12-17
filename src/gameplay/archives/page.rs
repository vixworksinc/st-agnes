//! The typed page on the file: pure pixel generation.

use bevy::{
	asset::RenderAssetUsages,
	prelude::*,
	render::render_resource::{Extent3d, TextureDimension, TextureFormat}
};

/// A typed page: header, lines of type, a stamp, a clipped photo.
pub(super) fn file_page() -> Image {
	let (w, h) = (128usize, 176usize);
	let mut d = vec![0u8; w * h * 4];
	for y in 0..h {
		for x in 0..w {
			let i = (y * w + x) * 4;
			let n = crate::textures::hash(x as i32, y as i32, 0, 901);
			let mut c = [232.0 - n * 14.0, 226.0 - n * 14.0, 208.0 - n * 12.0];
			let line = (y >= 34) && ((y - 34) % 7 < 2) && x > 10 && x < 118 - ((y * 37) % 23);
			let header = (8..14).contains(&y) && (10..84).contains(&x);
			let photo =
				(18..30).contains(&y) && (92..118).contains(&x) || (36..70).contains(&y) && (88..118).contains(&x);
			let stamp_edge = ((128..150).contains(&y) && (x == 52 || x == 53 || x == 112 || x == 113))
				|| ((y == 128 || y == 129 || y == 148 || y == 149) && (52..114).contains(&x));
			let stamp_fill = (134..144).contains(&y) && (58..108).contains(&x) && n > 0.45;
			if header || line && !(88..118).contains(&x) || line && y > 72 {
				c = [60.0, 58.0, 60.0];
			}
			if photo && y >= 36 {
				c = [110.0 + n * 40.0, 105.0 + n * 40.0, 100.0 + n * 40.0];
			}
			if stamp_edge || stamp_fill {
				c = [170.0, 40.0, 35.0];
			}
			d[i..i + 4].copy_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
		}
	}
	Image::new(
		Extent3d {
			width:                 w as u32,
			height:                h as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		d,
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	)
}
