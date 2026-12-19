//! Photo-scanned texture sets (Poly Haven, CC0) from `assets/textures/<name>/`,
//! and the player's own graffiti images from `assets/graffiti/`.
//!
//! Images are decoded at startup and given a full mip chain (Bevy doesn't
//! build mips for JPEG/PNG), so tiled surfaces stay sharp without shimmering.

use std::path::{Path, PathBuf};

use bevy::{
	asset::RenderAssetUsages,
	image::{CompressedImageFormats, ImageSampler, ImageType},
	prelude::*,
	render::render_resource::TextureFormat
};

use crate::textures::with_mips;

/// The game's `assets` folder: next to where it's run from, next to the exe, or in the source tree.
pub fn assets_dir() -> PathBuf {
	let mut candidates = vec![PathBuf::from("assets")];
	if let Ok(exe) = std::env::current_exe() {
		for dir in exe.ancestors().skip(1).take(4) {
			candidates.push(dir.join("assets"));
		}
	}
	candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"));
	candidates
		.into_iter()
		.find(|p| p.is_dir())
		.unwrap_or_else(|| PathBuf::from("assets"))
}

/// Decode an image file into RGBA8 with mips. `srgb` for colour maps, not for normal/ARM maps.
pub fn load_image(
	path: &Path,
	srgb: bool
) -> Option<Image> {
	let bytes = std::fs::read(path).ok()?;
	let ext = path.extension()?.to_str()?.to_ascii_lowercase();
	let img = Image::from_buffer(
		&bytes,
		ImageType::Extension(&ext),
		CompressedImageFormats::NONE,
		srgb,
		ImageSampler::Default,
		RenderAssetUsages::default()
	)
	.map_err(|e| warn!("could not load {}: {e}", path.display()))
	.ok()?;
	// Bevy decodes JPEG/PNG to 8-bit RGBA already (sRGB or linear as asked).
	let format = img.texture_descriptor.format;
	if !matches!(format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm) {
		warn!("{}: unexpected pixel format {format:?}", path.display());
		return None;
	}
	let (w, h) = (img.width() as usize, img.height() as usize);
	let mut out = with_mips(w, h, 4, img.data?, format);
	// (Nothing looks at it again once it's on the card: don't keep a second copy, they're gigabytes.)
	out.asset_usage = RenderAssetUsages::RENDER_WORLD;
	Some(out)
}

/// A set with only a roughness picture (the mall's marble, granite and boards): pack it as
/// AO/roughness/metal, with no AO and no metal.
fn rough_only(mut i: Image) -> Image {
	if let Some(d) = i.data.as_mut() {
		for p in d.chunks_exact_mut(4) {
			(p[0], p[1], p[2]) = (255, p[0], 0);
		}
	}
	i
}

/// One Poly Haven set: colour, OpenGL normal map, and AO/roughness/metal packed as R/G/B.
pub struct PhotoSet {
	pub albedo: Image,
	pub normal: Image,
	pub arm:    Image,
	/// Height for parallax: the set's `_disp`, else derived from albedo and AO (1 = deepest).
	pub depth:  Option<Image>
}

pub fn load_set(name: &str) -> Option<PhotoSet> {
	let dir = assets_dir().join("textures").join(name);
	let file = |suffix: &str| dir.join(format!("{name}_{suffix}_2k.jpg"));
	let (a, n, m, depth) = std::thread::scope(|s| {
		let a = s.spawn(|| load_image(&file("diff"), true));
		let n = s.spawn(|| load_image(&file("nor_gl"), false));
		let m = s.spawn(|| load_image(&file("arm"), false).or_else(|| load_image(&file("rough"), false).map(rough_only)));
		let d = s.spawn(|| {
			let f = file("disp");
			if f.exists() {
				load_image(&f, false)
			} else {
				None
			}
		});
		(
			a.join().ok().flatten().map(shrink),
			n.join().ok().flatten().map(shrink),
			m.join().ok().flatten().map(shrink),
			d.join().ok().flatten().map(shrink)
		)
	});
	match (a, n, m) {
		(Some(albedo), Some(normal), Some(arm)) => {
			// No `_disp` in the set: derive a height map from its colour and AO, once
			// here, so every repaint and clone of the set shares it.
			let depth = depth.or_else(|| crate::parallax::derive_depth(&albedo, Some(&arm)));
			Some(PhotoSet {
				albedo,
				normal,
				arm,
				depth
			})
		}
		_ => {
			warn!(
				"texture set '{name}' missing from {}, using a generated one",
				dir.display()
			);
			None
		}
	}
}

/// Halve an RGBA8 image down to at most 1024 px (2x2 box filter): there are
/// dozens of scans, and at 2K they don't fit on a mid-range card.
fn shrink(img: Image) -> Image {
	let (w, h) = (img.width() as usize, img.height() as usize);
	if w <= 1024 || h < 2 {
		return img;
	}
	let Some(src) = img.data.as_ref() else { return img };
	let (nw, nh) = (w / 2, h / 2);
	let mut out = vec![0u8; nw * nh * 4];
	for y in 0..nh {
		for x in 0..nw {
			for c in 0..4 {
				let p = |xx: usize, yy: usize| src[(yy * w + xx) * 4 + c] as u32;
				let v = p(2 * x, 2 * y) + p(2 * x + 1, 2 * y) + p(2 * x, 2 * y + 1) + p(2 * x + 1, 2 * y + 1);
				out[(y * nw + x) * 4 + c] = ((v + 2) / 4) as u8;
			}
		}
	}
	let mut small = Image::new(
		bevy::render::render_resource::Extent3d {
			width:                 nw as u32,
			height:                nh as u32,
			depth_or_array_layers: 1
		},
		bevy::render::render_resource::TextureDimension::D2,
		out,
		img.texture_descriptor.format,
		RenderAssetUsages::default()
	);
	small.sampler = img.sampler.clone();
	small
}

/// Load several sets at once, in parallel.
pub fn load_sets(names: &[&str]) -> Vec<Option<PhotoSet>> {
	std::thread::scope(|s| {
		let jobs: Vec<_> = names.iter().map(|n| s.spawn(move || load_set(n))).collect();
		jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
	})
}

/// Every PNG/JPG in `assets/graffiti/`, sorted by file name.
pub fn user_graffiti() -> Vec<(String, Image)> {
	let dir = assets_dir().join("graffiti");
	let Ok(read) = std::fs::read_dir(&dir) else {
		return Vec::new();
	};
	let mut paths: Vec<PathBuf> = read
		.filter_map(|e| e.ok().map(|e| e.path()))
		.filter(|p| {
			matches!(
				p.extension()
					.and_then(|e| e.to_str())
					.map(|e| e.to_ascii_lowercase())
					.as_deref(),
				Some("png" | "jpg" | "jpeg")
			)
		})
		.collect();
	paths.sort();
	paths
		.into_iter()
		.filter_map(|p| {
			let mut img = load_image(&p, true)?;
			if let ImageSampler::Descriptor(d) = &mut img.sampler {
				d.address_mode_u = bevy::image::ImageAddressMode::ClampToEdge;
				d.address_mode_v = bevy::image::ImageAddressMode::ClampToEdge;
			}
			Some((p.file_name()?.to_string_lossy().into_owned(), img))
		})
		.collect()
}

impl Clone for PhotoSet {
	fn clone(&self) -> Self {
		Self {
			albedo: self.albedo.clone(),
			normal: self.normal.clone(),
			arm:    self.arm.clone(),
			depth:  self.depth.clone()
		}
	}
}

/// Repaint the red paint of the `peeling_painted_wall` scan in `paint` (sRGB), keeping
/// the paint's own shading, the bare plaster under the flakes, and the cracks.
pub fn repaint(
	set: &PhotoSet,
	paint: Vec3
) -> PhotoSet {
	let mut out = set.clone();
	// Mean luminance of the scan's paint, so the new colour keeps its brightness range.
	const PAINT_LUMA: f32 = 0.467;
	if let Some(data) = out.albedo.data.as_mut() {
		for px in data.chunks_exact_mut(4) {
			let [r, g, b] = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0];
			let redness = r - g.max(b);
			let t = ((redness - 0.025) / 0.06).clamp(0.0, 1.0);
			let w = t * t * (3.0 - 2.0 * t);
			if w <= 0.0 {
				continue;
			}
			let luma = 0.3 * r + 0.59 * g + 0.11 * b;
			let k = luma / PAINT_LUMA;
			let target = [paint.x * k, paint.y * k, paint.z * k];
			for (c, (orig, new)) in [r, g, b].into_iter().zip(target).enumerate() {
				px[c] = ((orig + (new - orig) * w).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
			}
		}
	}
	out
}

/// Scanned surfaces for things built outside the map builder (filing cabinets,
/// the security office): colour and roughness only, for meshes without tangents.
#[derive(bevy::prelude::Resource, Clone)]
pub struct Surfaces {
	pub green_metal: bevy::prelude::Handle<bevy::prelude::StandardMaterial>,
	pub desk_wood:   bevy::prelude::Handle<bevy::prelude::StandardMaterial>
}
