//! The "SECURITY" lettering for the cap and jacket.

use bevy::{
	asset::RenderAssetUsages,
	prelude::*,
	render::render_resource::{Extent3d, TextureDimension, TextureFormat}
};

/// "SECURITY" in a 5 x 7 pixel face, white on clear, for the cap's front panel.
pub fn security_text() -> Image {
	const GLYPHS: [[&str; 7]; 8] = [
		["01111", "10000", "10000", "01110", "00001", "00001", "11110"], // S
		["11111", "10000", "10000", "11110", "10000", "10000", "11111"], // E
		["01111", "10000", "10000", "10000", "10000", "10000", "01111"], // C
		["10001", "10001", "10001", "10001", "10001", "10001", "01110"], // U
		["11110", "10001", "10001", "11110", "10100", "10010", "10001"], // R
		["11111", "00100", "00100", "00100", "00100", "00100", "11111"], // I
		["11111", "00100", "00100", "00100", "00100", "00100", "00100"], // T
		["10001", "10001", "01010", "00100", "00100", "00100", "00100"]  // Y
	];
	let (cols, rows, scale) = (8 * 6 + 1, 9, 4);
	let (w, h) = (cols * scale, rows * scale);
	let mut data = vec![0u8; w * h * 4];
	for (gi, g) in GLYPHS.iter().enumerate() {
		for (ry, row) in g.iter().enumerate() {
			for (rx, c) in row.chars().enumerate() {
				if c != '1' {
					continue;
				}
				let (px, py) = (1 + gi * 6 + rx, 1 + ry);
				for sy in 0..scale {
					for sx in 0..scale {
						let i = ((py * scale + sy) * w + px * scale + sx) * 4;
						data[i..i + 4].copy_from_slice(&[235, 235, 230, 255]);
					}
				}
			}
		}
	}
	Image::new(
		Extent3d {
			width:                 w as u32,
			height:                h as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		data,
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	)
}
