//! Image helpers: mip chains, samplers and the parallel pixel grid.

use super::*;

/// Build an image with a full box-filtered mip chain. `channels` is 4 or 1.
pub fn with_mips(
	w: usize,
	h: usize,
	channels: usize,
	data: Vec<u8>,
	format: TextureFormat
) -> Image {
	let mut img = Image::new(
		Extent3d {
			width:                 w as u32,
			height:                h as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		data.clone(),
		format,
		RenderAssetUsages::default()
	);
	let srgb = format.is_srgb();
	let lin: Vec<f32> = (0..256)
		.map(|b| {
			let v = b as f32 / 255.0;
			if srgb { v.powf(2.2) } else { v }
		})
		.collect();
	let to_lin = |b: u8| lin[b as usize];
	let to_byte = |f: f32| {
		if srgb {
			(f.powf(1.0 / 2.2) * 255.0 + 0.5) as u8
		} else {
			(f * 255.0 + 0.5) as u8
		}
	};

	let mut all = data;
	let mut level: Vec<u8> = all.clone();
	let (mut lw, mut lh) = (w, h);
	let mut count = 1;
	while lw > 1 || lh > 1 {
		let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1));
		let mut next = vec![0u8; nw * nh * channels];
		for y in 0..nh {
			for x in 0..nw {
				for c in 0..channels {
					let at = |xx: usize, yy: usize| {
						let v = level[((yy.min(lh - 1)) * lw + xx.min(lw - 1)) * channels + c];
						// Alpha is always linear.
						if c == 3 {
							v as f32 / 255.0
						} else {
							to_lin(v)
						}
					};
					let s = (at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1))
						* 0.25;
					next[(y * nw + x) * channels + c] = if c == 3 { (s * 255.0 + 0.5) as u8 } else { to_byte(s) };
				}
			}
		}
		all.extend_from_slice(&next);
		level = next;
		lw = nw;
		lh = nh;
		count += 1;
	}
	img.data = Some(all);
	img.texture_descriptor.mip_level_count = count;
	img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
		address_mode_u: ImageAddressMode::Repeat,
		address_mode_v: ImageAddressMode::Repeat,
		anisotropy_clamp: 16,
		..ImageSamplerDescriptor::linear()
	});
	img
}

/// Same, but clamped at the edges (decals).
pub fn with_mips_clamped(
	w: usize,
	h: usize,
	data: Vec<u8>
) -> Image {
	let mut img = with_mips(w, h, 4, data, TextureFormat::Rgba8UnormSrgb);
	img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
		address_mode_u: ImageAddressMode::ClampToEdge,
		address_mode_v: ImageAddressMode::ClampToEdge,
		anisotropy_clamp: 16,
		..ImageSamplerDescriptor::linear()
	});
	img
}

/// Evaluate `f(x, y)` for every pixel of a w*h grid on all cores.
pub(super) fn par_grid<T: Send + Default + Clone>(
	w: usize,
	h: usize,
	f: impl Fn(usize, usize) -> T + Sync
) -> Vec<T> {
	let mut out = vec![T::default(); w * h];
	let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
	let rows_per = h.div_ceil(threads);
	std::thread::scope(|s| {
		for (i, chunk) in out.chunks_mut(rows_per * w).enumerate() {
			let f = &f;
			s.spawn(move || {
				for (j, px) in chunk.iter_mut().enumerate() {
					let idx = i * rows_per * w + j;
					*px = f(idx % w, idx / w);
				}
			});
		}
	});
	out
}
