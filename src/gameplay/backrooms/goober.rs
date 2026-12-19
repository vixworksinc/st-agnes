//! The goober: a nextbot. A flat photo that hunts you through the backrooms, always square
//! on to you, faster than you walk (sprint to get away), blaring its music louder the
//! closer it gets. One on every level, placed far from the ways in and out. It notices you
//! within 30 m and gives up once you've been more than 40 m off for 5 seconds (then leaves
//! you alone for 15), so a sprint and a few corners get you away. It only moves while you
//! are on its level, and can't come into the safe room. Caught means the normal "caught"
//! ending.
//!
//! The photo is read from assets/textures/backrooms/goober.jpg when a level is built;
//! without it there is no goober.

use std::collections::VecDeque;

use bevy::{
	asset::RenderAssetUsages,
	image::{CompressedImageFormats, ImageSampler, ImageType},
	prelude::*
};

use super::{levels, Backrooms, Level};
use crate::{
	player::Player,
	story::{Outcome, Story}
};

/// Metres per second: faster than you walk (5.4), slower than you sprint (7.8).
const SPEED: f32 = 6.6;
/// How close it has to get.
const REACH: f32 = 0.9;
/// It notices you this close (metres)...
const NOTICE: f32 = 30.0;
/// ...and loses you once you've been this far off for `GIVE_UP` seconds,
const LOSE: f32 = 40.0;
const GIVE_UP: f32 = 5.0;
/// after which it rests this long before it can notice you again.
const REST: f32 = 15.0;
/// The cut-out's height (metres).
const TALL: f32 = 2.4;
/// Its music right beside you, and how far it carries (metres).
const LOUD: f32 = 1.1;
const CARRY: f32 = 9.0;

#[derive(Component)]
pub struct Goober {
	pub level: usize,
	pos:       Vec3,
	path:      VecDeque<usize>,
	replan:    f32,
	chasing:   bool,
	/// Seconds you've been out of its range while it chased.
	lost:      f32,
	rest:      f32
}

/// The whole photo, square, as the sprite.
fn cutout(images: &mut Assets<Image>) -> Option<(Handle<Image>, f32)> {
	let bytes = std::fs::read(crate::photo::assets_dir().join("textures/backrooms/goober.jpg")).ok()?;
	let img = Image::from_buffer(
		&bytes,
		ImageType::Extension("jpg"),
		CompressedImageFormats::NONE,
		true,
		ImageSampler::Default,
		RenderAssetUsages::default()
	)
	.ok()?;
	let (w, h) = (img.width() as usize, img.height() as usize);
	let src = img.data.as_ref()?;
	let (x0, x1) = (0, w);
	let cw = x1 - x0;
	let mut px = vec![0u8; cw * h * 4];
	for y in 0..h {
		for x in 0..cw {
			let s = (y * w + x0 + x) * 4;
			let d = (y * cw + x) * 4;
			px[d..d + 3].copy_from_slice(&src[s..s + 3]);
			px[d + 3] = 255;
		}
	}
	let out = Image::new(
		bevy::render::render_resource::Extent3d {
			width:                 cw as u32,
			height:                h as u32,
			depth_or_array_layers: 1
		},
		bevy::render::render_resource::TextureDimension::D2,
		px,
		bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	);
	Some((images.add(out), cw as f32 / h as f32))
}

/// Put the level's goober in, hidden until you're on its level.
pub fn spawn(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	lv: &Level
) {
	let Some((tex, aspect)) = cutout(images) else { return };
	let cell = super::siren::brain::place_siren(&lv.maze, lv.seed ^ 0x600B_E7, lv.id + 17);
	let pos = lv.cell_pos(cell.0, cell.1);
	let root = commands
		.spawn((
			Goober {
				level: lv.id,
				pos,
				path: VecDeque::new(),
				replan: 0.0,
				chasing: false,
				lost: 0.0,
				rest: 0.0
			},
			Transform::from_translation(pos),
			Visibility::Hidden
		))
		.id();
	let card = commands
		.spawn((
			Mesh3d(meshes.add(Rectangle::new(TALL * aspect, TALL))),
			MeshMaterial3d(mats.add(StandardMaterial {
				base_color_texture: Some(tex),
				unlit: true,
				cull_mode: None,
				double_sided: true,
				..default()
			})),
			Transform::from_xyz(0.0, TALL * 0.5, 0.0),
			bevy::light::NotShadowCaster
		))
		.id();
	commands.entity(root).add_child(card);
	info!("backrooms: the goober is on level {} at cell {cell:?}", lv.id);
}

/// Its music: one looping sink, panned toward the goober on your level and loud as it nears.
#[derive(Component)]
pub struct GooberMusic;

/// Hunt: re-plan toward you twice a second, walk the path, face you, catch you.
#[allow(clippy::too_many_arguments)]
pub fn run(
	mut commands: Commands,
	time: Res<Time>,
	settings: Res<crate::settings::Settings>,
	mut sources: ResMut<Assets<AudioSource>>,
	mut music: Query<(&mut SpatialAudioSink, &mut Transform), (With<GooberMusic>, Without<Goober>)>,
	mut song: Local<Option<Vec<Handle<AudioSource>>>>,
	world: Res<Backrooms>,
	player: Res<Player>,
	mut story: ResMut<Story>,
	mut goobers: Query<(&mut Goober, &mut Transform, &mut Visibility)>
) {
	let here = levels::level_at(player.pos);
	let dt = time.delta_secs().min(0.05);
	let ear = player.pos + Vec3::Y * 1.6;
	// (volume, where to pan) of the goober on your level, if any.
	let mut heard: Option<(f32, Vec3)> = None;
	for (mut g, mut tr, mut vis) in &mut goobers {
		*vis = if here == Some(g.level) {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
		if here != Some(g.level) {
			continue;
		}
		let Some(lv) = world.at(player.pos) else { continue };
		let dist = Vec2::new(player.pos.x - g.pos.x, player.pos.z - g.pos.z).length();
		g.rest = (g.rest - dt).max(0.0);
		if !g.chasing && g.rest <= 0.0 && dist < NOTICE {
			g.chasing = true;
			g.lost = 0.0;
		}
		if g.chasing {
			g.lost = if dist > LOSE { g.lost + dt } else { 0.0 };
			if g.lost > GIVE_UP {
				g.chasing = false;
				g.rest = REST;
				g.path.clear();
			}
		}
		let hunting = g.chasing
			&& story.outcome == Outcome::Playing
			&& story.struggle.is_none()
			&& !lv.in_safe(player.pos);
		if hunting {
			g.replan -= dt;
			if g.replan <= 0.0 {
				g.replan = 0.5;
				let from = lv.nav.node_at(g.pos);
				g.path = lv.nav.graph.path(from, lv.nav.node_at(player.pos));
			}
			let to_player = Vec2::new(player.pos.x - g.pos.x, player.pos.z - g.pos.z);
			// Close and in the open: straight at you; else along the path.
			let aim = if to_player.length() < 3.0 || g.path.is_empty() {
				Some(to_player)
			} else {
				let next = lv.nav.graph.nodes[g.path[0]];
				let d = Vec2::new(next.x - g.pos.x, next.z - g.pos.z);
				if d.length() < 0.3 {
					g.path.pop_front();
				}
				Some(d)
			};
			if let Some(d) = aim.filter(|d| d.length() > 1e-3) {
				let step = (SPEED * dt).min(d.length());
				let m = d.normalize() * step;
				g.pos += Vec3::new(m.x, 0.0, m.y);
			}
			if to_player.length() < REACH && !crate::mods::god() {
				story.outcome = Outcome::Caught("The goober got you.".into());
			}
		}
		let d = g.pos + Vec3::Y * 1.2 - ear;
		if story.outcome == Outcome::Playing {
			let v = LOUD * settings.effects / (1.0 + (d.length() / CARRY).powi(2));
			heard = Some((v, ear + d.normalize_or_zero()));
		}
		tr.translation = g.pos;
		// Always square on to you.
		let look = Vec2::new(player.pos.x - g.pos.x, player.pos.z - g.pos.z);
		tr.rotation = Quat::from_rotation_y(look.x.atan2(look.y));
	}
	let (v, pos) = heard.unwrap_or((0.0, ear));
	if music.is_empty() {
		if v > 0.0 {
			// Bottleneck's band stems (not the melody), all started together so they stay in time.
			let hs = song.get_or_insert_with(|| {
				crate::gameplay::guitar::stems(&mut sources, "audio/music/guitar/bottleneck")
					.into_iter()
					.filter(|(_, lead)| !lead)
					.map(|(h, _)| h)
					.collect()
			});
			for h in hs.clone() {
				commands.spawn((
					AudioPlayer::new(h),
					PlaybackSettings::LOOP
						.with_volume(bevy::audio::Volume::Linear(0.0))
						.with_spatial(true),
					Transform::from_translation(pos),
					GooberMusic
				));
			}
		}
		return;
	}
	for (mut sink, mut t) in &mut music {
		t.translation = pos;
		sink.set_volume(bevy::audio::Volume::Linear(v));
		if v > 0.001 && sink.is_paused() {
			sink.play();
		} else if v <= 0.001 && !sink.is_paused() {
			sink.pause();
		}
	}
}
