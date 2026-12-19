//! Parallax mapping, in one place.
//!
//! Every textured surface with tangents can carry a height ("depth") map:
//!  - photo-scanned sets use their `_disp` map, or one derived from the albedo
//!    and ambient occlusion when the set has none (`derive_depth`);
//!  - generated fallback textures bake theirs with the colour (`textures::bake`).
//!
//! How it is drawn depends on the material:
//!  - plain `StandardMaterial`s use Bevy's own relief mapping, tuned here;
//!  - the wall/floor (`antitile.wesl`) and facade (`facade.wesl`) materials take
//!    the depth map out of the base material and run `parallax.wesl` instead,
//!    which adds a distance fade and grazing-angle control, and offsets the UVs
//!    before each of the anti-tiling reads (so the height field is read where
//!    the colour is).
//!
//! `ParallaxQuality` is the single knob (Off/Low/Medium/High): layer count,
//! relief steps, depth scale multiplier and fade distance. `--parallax=<name|0..3>`
//! overrides it on the command line (used by `--shots`).

use bevy::{
	asset::{uuid_handle, AssetEvent},
	pbr::ParallaxMappingMethod,
	prelude::*,
	render::render_resource::TextureFormat
};

use super::{antitile::WallMaterial, facade::FacadeMaterial};

const SHADER: Handle<Shader> = uuid_handle!("a4d29f1e-5b36-4c80-91d7-3e8f6c2b7a05");

/// How much parallax to draw.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ParallaxQuality {
	Off,
	Low,
	Medium,
	#[default]
	High
}

impl ParallaxQuality {
	pub const NAMES: [&'static str; 4] = ["Off", "Low", "Medium", "High"];

	pub fn from_level(l: u8) -> Self {
		match l {
			0 => Self::Off,
			1 => Self::Low,
			2 => Self::Medium,
			_ => Self::High
		}
	}

	#[cfg(test)]
	fn level(self) -> u8 {
		self as u8
	}

	/// Most layers the ray march may use (fewer when looking straight on).
	pub fn layers(self) -> f32 {
		match self {
			Self::Off => 0.0,
			Self::Low => 8.0,
			Self::Medium => 16.0,
			Self::High => 24.0
		}
	}

	/// Binary-search refinements after the layer march.
	pub fn relief_steps(self) -> u32 {
		match self {
			Self::Off => 0,
			Self::Low => 2,
			Self::Medium => 3,
			Self::High => 4
		}
	}

	/// Multiplier on each material's depth scale.
	pub fn scale_mul(self) -> f32 {
		match self {
			Self::Off => 0.0,
			Self::Low => 0.6,
			Self::Medium => 0.85,
			Self::High => 1.0
		}
	}

	/// Metres at which the effect has faded out completely (0 = never).
	pub fn fade_distance(self) -> f32 {
		match self {
			Self::Off => 0.0,
			Self::Low => 6.0,
			Self::Medium => 9.0,
			Self::High => 12.0
		}
	}

	/// Uniform for `parallax.wesl`: (depth scale, layers, relief steps, fade distance).
	pub fn uniform(
		self,
		base_scale: f32
	) -> Vec4 {
		if self == Self::Off || base_scale <= 0.0 {
			return Vec4::ZERO;
		}
		Vec4::new(
			base_scale * self.scale_mul(),
			self.layers(),
			self.relief_steps() as f32,
			self.fade_distance()
		)
	}
}

/// Smallest depth scale for a generated surface (the metal and wood ones used to have none).
const MIN_FALLBACK_SCALE: f32 = 0.003;
/// Photo scans: how deep the pits of the scan go, per kind of surface. The
/// per-material number passed to `pick_surface` is the generated texture's scale
/// (0.002 floors .. 0.01 dirt); scans are shot with real relief so they get 3x,
/// kept inside this range.
const SCAN_SCALE: (f32, f32) = (0.008, 0.018);

/// Depth scale for a generated fallback texture whose table entry is `table`.
pub fn fallback_depth_scale(table: f32) -> f32 {
	table.max(MIN_FALLBACK_SCALE)
}

/// Depth scale for a photo scan whose table entry is `table`.
pub fn scan_depth_scale(table: f32) -> f32 {
	(table * 3.0).clamp(SCAN_SCALE.0, SCAN_SCALE.1)
}

/// Tuning of a plain `StandardMaterial` for this quality, from its base scale.
fn tune_standard(
	m: &mut StandardMaterial,
	q: ParallaxQuality,
	base: f32
) {
	let scale = base * q.scale_mul();
	let layers = q.layers();
	let method = ParallaxMappingMethod::Relief {
		max_steps: q.relief_steps().max(1)
	};
	if m.parallax_depth_scale != scale || m.max_parallax_layer_count != layers || m.parallax_mapping_method != method {
		m.parallax_depth_scale = scale;
		m.max_parallax_layer_count = layers;
		m.parallax_mapping_method = method;
	}
}

/// Moves a base material's depth map into the extension's own binding (the
/// shader does the parallax), returning (depth map, base scale).
pub fn take_depth(base: &mut StandardMaterial) -> (Option<Handle<Image>>, f32) {
	let scale = base.parallax_depth_scale;
	let depth = base.depth_map.take();
	base.parallax_depth_scale = 0.0;
	base.max_parallax_layer_count = 0.0;
	(depth, scale)
}

// ---- height maps derived from colour -------------------------------------------------

/// A `1 - height` map (1 = deepest, `R8Unorm`, with mips) for a scan that has no
/// `_disp`: dark, occluded texels are pits. Built from the sRGB luminance blended
/// with the AO channel, softened, with the slow brightness trend removed (it would
/// tilt the whole surface), then stretched to the full range between its 2nd and
/// 98th percentile so every set has the same contrast. Blurs wrap, the textures tile.
pub fn derive_depth(
	albedo: &Image,
	ao: Option<&Image>
) -> Option<Image> {
	let (w, h) = (albedo.width() as usize, albedo.height() as usize);
	let rgba = albedo.data.as_ref()?;
	if w < 4 || h < 4 || rgba.len() < w * h * 4 {
		return None;
	}
	let ao = ao.and_then(|a| {
		(a.width() as usize == w && a.height() as usize == h)
			.then_some(a.data.as_ref())
			.flatten()
	});
	let mut height = Vec::with_capacity(w * h);
	for i in 0..w * h {
		let px = &rgba[i * 4..i * 4 + 3];
		let lum = (0.3 * px[0] as f32 + 0.59 * px[1] as f32 + 0.11 * px[2] as f32) / 255.0;
		let occ = ao.map(|d| d[i * 4] as f32 / 255.0).unwrap_or(lum);
		height.push(0.55 * lum + 0.45 * occ);
	}
	let small = box_blur_wrap(&height, w, h, 1);
	let broad = box_blur_wrap(&height, w, h, (w.min(h) / 16).max(2));
	let mut hp: Vec<f32> = small.iter().zip(&broad).map(|(s, b)| s - 0.7 * b).collect();
	let mut sorted = hp.clone();
	sorted.sort_by(|a, b| a.total_cmp(b));
	let lo = sorted[sorted.len() * 2 / 100];
	let hi = sorted[sorted.len() * 98 / 100];
	let range = (hi - lo).max(1.0e-4);
	for v in hp.iter_mut() {
		*v = ((*v - lo) / range).clamp(0.0, 1.0);
	}
	let depth: Vec<u8> = hp.iter().map(|v| ((1.0 - v) * 255.0 + 0.5) as u8).collect();
	Some(crate::textures::with_mips(w, h, 1, depth, TextureFormat::R8Unorm))
}

/// Separable box blur of radius `r`, wrapping at the edges.
fn box_blur_wrap(
	src: &[f32],
	w: usize,
	h: usize,
	r: usize
) -> Vec<f32> {
	let norm = 1.0 / (2 * r + 1) as f32;
	let mut tmp = vec![0.0f32; w * h];
	for y in 0..h {
		let row = &src[y * w..(y + 1) * w];
		let mut acc: f32 = (0..=2 * r).map(|k| row[(k + w * 4 - r) % w]).sum();
		for x in 0..w {
			tmp[y * w + x] = acc * norm;
			acc += row[(x + r + 1) % w] - row[(x + w * 4 - r) % w];
		}
	}
	let mut out = vec![0.0f32; w * h];
	for x in 0..w {
		let mut acc: f32 = (0..=2 * r).map(|k| tmp[((k + h * 4 - r) % h) * w + x]).sum();
		for y in 0..h {
			out[y * w + x] = acc * norm;
			acc += tmp[((y + r + 1) % h) * w + x] - tmp[((y + h * 4 - r) % h) * w + x];
		}
	}
	out
}

// ---- plugin -----------------------------------------------------------------------------

pub struct ParallaxPlugin;

impl Plugin for ParallaxPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
		let _ = shaders.insert(
			&SHADER,
			Shader::from_wesl(include_str!("parallax.wesl"), "embedded://st_agnes/parallax.wesl")
		);
		app.insert_resource(from_args().unwrap_or_default())
			.init_resource::<StandardBases>()
			.add_systems(Update, (sync_setting, apply).chain());
	}
}

/// `--parallax=off|low|medium|high` (or 0..3).
fn from_args() -> Option<ParallaxQuality> {
	let v = std::env::args().find_map(|a| a.strip_prefix("--parallax=").map(str::to_owned))?;
	let v = v.to_ascii_lowercase();
	ParallaxQuality::NAMES
		.iter()
		.position(|n| n.eq_ignore_ascii_case(&v))
		.map(|i| i as u8)
		.or_else(|| v.parse().ok())
		.map(ParallaxQuality::from_level)
}

fn sync_setting(
	settings: Option<Res<crate::settings::Settings>>,
	mut q: ResMut<ParallaxQuality>,
	mut last: Local<Option<u8>>
) {
	let Some(s) = settings else { return };
	if *last == Some(s.parallax) {
		return;
	}
	*last = Some(s.parallax);
	// The command line wins, so a --shots run is reproducible.
	let want = from_args().unwrap_or(ParallaxQuality::from_level(s.parallax));
	if *q != want {
		*q = want;
	}
}

/// The depth scale each plain material was built with.
#[derive(Resource, Default)]
struct StandardBases(std::collections::HashMap<AssetId<StandardMaterial>, f32>);

#[allow(clippy::type_complexity)]
fn apply(
	q: Res<ParallaxQuality>,
	mut std_events: MessageReader<AssetEvent<StandardMaterial>>,
	mut std_mats: ResMut<Assets<StandardMaterial>>,
	mut bases: ResMut<StandardBases>,
	mut walls: ResMut<Assets<WallMaterial>>,
	mut facades: ResMut<Assets<FacadeMaterial>>
) {
	let added: Vec<_> = std_events
		.read()
		.filter_map(|e| match e {
			AssetEvent::Added { id } => Some(*id),
			_ => None
		})
		.collect();
	let changed = q.is_changed();
	if changed {
		let ids: Vec<_> = walls.iter().map(|(id, _)| id).collect();
		for id in ids {
			if let Some(m) = walls.get(id) {
				let u = q.uniform(m.extension.base_scale);
				if m.extension.par != u {
					if let Some(mut m) = walls.get_mut(id) {
						m.extension.par = u;
					}
				}
			}
		}
		let ids: Vec<_> = facades.iter().map(|(id, _)| id).collect();
		for id in ids {
			if let Some(m) = facades.get(id) {
				let u = q.uniform(m.extension.base_scale);
				if m.extension.par != u {
					if let Some(mut m) = facades.get_mut(id) {
						m.extension.par = u;
					}
				}
			}
		}
	}
	if !changed && added.is_empty() {
		return;
	}
	let ids: Vec<AssetId<StandardMaterial>> = if changed {
		std_mats.iter().map(|(id, _)| id).collect()
	} else {
		added
	};
	for id in ids {
		let Some(m) = std_mats.get(id) else { continue };
		if m.depth_map.is_none() {
			continue;
		}
		// The first look at a material fixes its base scale; later ones only re-tune.
		let base = *bases.0.entry(id).or_insert(m.parallax_depth_scale);
		let mut t = m.clone();
		tune_standard(&mut t, *q, base);
		if t.parallax_depth_scale != m.parallax_depth_scale
			|| t.max_parallax_layer_count != m.max_parallax_layer_count
			|| t.parallax_mapping_method != m.parallax_mapping_method
		{
			if let Some(mut m) = std_mats.get_mut(id) {
				m.parallax_depth_scale = t.parallax_depth_scale;
				m.max_parallax_layer_count = t.max_parallax_layer_count;
				m.parallax_mapping_method = t.parallax_mapping_method;
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn rgba(
		w: usize,
		h: usize,
		f: impl Fn(usize, usize) -> u8
	) -> Image {
		let mut d = Vec::new();
		for y in 0..h {
			for x in 0..w {
				let v = f(x, y);
				d.extend_from_slice(&[v, v, v, 255]);
			}
		}
		crate::textures::with_mips(w, h, 4, d, TextureFormat::Rgba8UnormSrgb)
	}

	fn base(img: &Image) -> &[u8] {
		&img.data.as_ref().unwrap()[..(img.width() * img.height()) as usize]
	}

	#[test]
	fn dark_pit_is_deeper_than_its_surroundings() {
		// Mid-grey with a dark pit in the middle.
		let img = rgba(64, 64, |x, y| {
			if (28..36).contains(&x) && (28..36).contains(&y) {
				20
			} else {
				140
			}
		});
		let d = derive_depth(&img, None).unwrap();
		let d = base(&d);
		assert!(
			d[32 * 64 + 32] > d[5 * 64 + 5] + 100,
			"pit {} flat {}",
			d[32 * 64 + 32],
			d[5 * 64 + 5]
		);
	}

	#[test]
	fn ao_channel_darkens_too() {
		let a = rgba(32, 32, |_, _| 128);
		let ao = rgba(32, 32, |x, _| if x == 16 { 0 } else { 255 });
		let d = derive_depth(&a, Some(&ao)).unwrap();
		let d = base(&d);
		assert!(d[16 * 32 + 16] > d[16 * 32 + 4]);
	}

	#[test]
	fn output_is_full_range_single_channel_with_mips() {
		let img = rgba(64, 64, |x, y| ((x * 7 + y * 13) % 200) as u8 + 20);
		let d = derive_depth(&img, None).unwrap();
		assert_eq!(d.texture_descriptor.format, TextureFormat::R8Unorm);
		assert_eq!(d.texture_descriptor.mip_level_count, 7);
		let b = base(&d);
		assert!(*b.iter().min().unwrap() < 30 && *b.iter().max().unwrap() > 225);
	}

	#[test]
	fn flat_texture_does_not_blow_up() {
		let d = derive_depth(&rgba(16, 16, |_, _| 90), None).unwrap();
		assert_eq!(base(&d).len(), 256);
	}

	#[test]
	fn blur_wraps_and_preserves_mean() {
		let mut v = vec![0.0f32; 16 * 16];
		v[0] = 256.0;
		let b = box_blur_wrap(&v, 16, 16, 2);
		assert!((b.iter().sum::<f32>() - 256.0).abs() < 1.0e-2);
		// The corner's neighbours across the edge got some of it.
		assert!(b[15] > 0.0 && b[15 * 16] > 0.0);
	}

	#[test]
	fn quality_tables_are_monotonic() {
		use ParallaxQuality::*;
		let all = [Off, Low, Medium, High];
		for w in all.windows(2) {
			assert!(w[0].layers() < w[1].layers());
			assert!(w[0].relief_steps() < w[1].relief_steps());
			assert!(w[0].scale_mul() < w[1].scale_mul());
			assert!(w[0].fade_distance() < w[1].fade_distance());
		}
		assert_eq!(High.scale_mul(), 1.0);
		assert!((8.0..=12.0).contains(&High.fade_distance()) && Low.fade_distance() >= 6.0);
	}

	#[test]
	fn off_and_zero_scale_disable_the_shader() {
		assert_eq!(ParallaxQuality::Off.uniform(0.01), Vec4::ZERO);
		assert_eq!(ParallaxQuality::High.uniform(0.0), Vec4::ZERO);
		let u = ParallaxQuality::Medium.uniform(0.01);
		assert!((u.x - 0.0085).abs() < 1.0e-6 && u.y == 16.0 && u.z == 3.0 && u.w == 9.0);
	}

	#[test]
	fn levels_round_trip_and_scales_are_bounded() {
		for l in 0..4 {
			assert_eq!(ParallaxQuality::from_level(l).level(), l);
		}
		assert_eq!(ParallaxQuality::from_level(200), ParallaxQuality::High);
		assert_eq!(scan_depth_scale(0.0), 0.008);
		assert_eq!(scan_depth_scale(0.01), 0.018);
		assert_eq!(fallback_depth_scale(0.0), 0.003);
		assert_eq!(fallback_depth_scale(0.006), 0.006);
	}

	#[test]
	fn take_depth_leaves_nothing_for_bevy_to_apply() {
		let mut m = StandardMaterial {
			depth_map: Some(Handle::default()),
			parallax_depth_scale: 0.012,
			max_parallax_layer_count: 24.0,
			..default()
		};
		let (d, s) = take_depth(&mut m);
		assert!(d.is_some() && s == 0.012 && m.depth_map.is_none() && m.parallax_depth_scale == 0.0);
	}
}
