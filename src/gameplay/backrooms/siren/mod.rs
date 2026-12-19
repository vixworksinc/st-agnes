//! Siren Head in the backrooms (levels 0 to 2, by seed) and, very rarely, as a far-off
//! silhouette in the woods at night.
//!
//! * `brain`: the listening monster (pure logic, tested).
//! * `audio`: its wail and broadcast voice (synthesised).
//! * the body: `characters::siren` (pure gait and IK maths, and the rig).
//!
//! Gameplay tells: its wail starts faintly, far off, and comes nearer as it walks; when
//! it stops to listen near you the line "It is listening." appears; a scream calls the
//! wardens (`guards::Scream`). Caught means the normal "caught" ending.
//!
//! Co-op: Siren Head, like the wardens, runs on each machine against its own player and
//! is not sent over the net (every machine builds it at the same seeded spot, but the
//! two are free to wander apart). The net channels carry the main map's guard only.

pub mod audio;
pub mod brain;

use bevy::{audio::Volume, prelude::*};
pub use brain::{Mode, Out, Senses, Siren};

use super::{guards::Scream, levels, Backrooms, Level};
use crate::{
	characters::{frame, siren_head, PartKind, SirenJoint, SirenPart},
	player::Player,
	story::{Noise, Outcome, Story, Subtitles},
	textures::Rng
};

/// A siren standing in the woods: a silhouette that watches for a while and is gone.
#[derive(Component)]
pub struct Woods {
	pub age:  f32,
	pub life: f32
}

/// Put Siren Head in a level (if the seed says it lives there, or `force`).
pub fn spawn(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	lv: &Level,
	force: bool
) {
	if !force && !levels::has_siren(lv.seed, lv.id) {
		return;
	}
	let cell = brain::place_siren(&lv.maze, lv.seed, lv.id);
	let s = Siren::new(lv, cell);
	let at = s.pos;
	let root = commands
		.spawn((s, Transform::from_translation(at), Visibility::Hidden))
		.id();
	siren_head(commands, meshes, mats, root);
	info!("backrooms: Siren Head on level {} at cell {cell:?}", lv.id);
}

/// A distant silhouette in the woods, facing `toward`.
pub fn spawn_woods(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	at: Vec3,
	toward: Vec3
) -> Entity {
	let yaw = (-(toward.x - at.x)).atan2(-(toward.z - at.z));
	let root = commands
		.spawn((
			Woods { age: 0.0, life: 50.0 },
			Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
			Visibility::default()
		))
		.id();
	siren_head(commands, meshes, mats, root);
	root
}

/// Play a spatial one-shot of Siren Head as a child of it (so it moves with it), quieter
/// the further it is from the listener.
fn emit(
	commands: &mut Commands,
	siren: Entity,
	sound: &Handle<AudioSource>,
	distance: f32,
	gain: f32
) {
	commands.entity(siren).with_children(|c| {
		c.spawn((
			AudioPlayer::new(sound.clone()),
			PlaybackSettings::DESPAWN
				.with_spatial(true)
				.with_volume(Volume::Linear(gain * brain::falloff(distance))),
			Transform::from_xyz(0.0, 3.0, 0.0)
		));
	});
}

/// Think for the siren on the player's level; the others stand where they are.
#[allow(clippy::too_many_arguments)]
pub fn run(
	mut commands: Commands,
	time: Res<Time>,
	world: Res<Backrooms>,
	player: Res<Player>,
	mut story: ResMut<Story>,
	mut subs: ResMut<Subtitles>,
	mut noise: MessageReader<Noise>,
	mut screams: MessageWriter<Scream>,
	sounds: Option<Res<super::audio::Sounds>>,
	mut sirens: Query<(Entity, &mut Siren, &mut Transform)>
) {
	let noises: Vec<(Vec3, f32)> = noise.read().map(|n| (n.0, n.1)).collect();
	let Some(lv) = world.at(player.pos) else { return };
	let dt = time.delta_secs().min(0.05);
	let hidden = lv.in_safe(player.pos);
	for (e, mut s, mut tr) in &mut sirens {
		if s.level != lv.id {
			continue;
		}
		let heard = noises
			.iter()
			.filter(|(p, _)| levels::level_at(*p) == Some(lv.id))
			.max_by(|a, b| a.1.total_cmp(&b.1))
			.copied();
		let senses = Senses {
			player: player.pos,
			speed: player.speed,
			sprint: player.sprinting,
			crouch: player.crouching,
			free: story.struggle.is_none() && story.outcome == Outcome::Playing,
			hidden,
			noise: heard
		};
		let d = s.pos.distance(player.pos);
		match s.tick(lv, &senses, dt) {
			Out::None => {}
			Out::Scream(at) => {
				screams.write(Scream(at));
				if let Some(snd) = &sounds {
					emit(&mut commands, e, &snd.siren.scream, d, 1.0);
				}
			}
			Out::Wail => {
				if let Some(snd) = &sounds {
					emit(&mut commands, e, &snd.siren.tell, d, 0.7);
				}
			}
			Out::Tell => subs.say("It is listening.", 3.5),
			Out::Caught => {
				if !crate::mods::god() && story.outcome == Outcome::Playing {
					story.outcome = Outcome::Caught("Siren Head found you.".into());
				}
			}
		}
		tr.translation = s.pos;
		tr.rotation = Quat::from_rotation_y(s.yaw);
	}
}

/// Siren Head is only in view while you are on its level.
pub fn bodies(
	player: Res<Player>,
	mut sirens: Query<(&Siren, &mut Visibility)>
) {
	let here = levels::level_at(player.pos);
	for (s, mut v) in &mut sirens {
		*v = if here == Some(s.level) {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
}

/// Pose every joint of every siren (IK gait, head cocked to listen).
pub fn animate(
	time: Res<Time>,
	sirens: Query<&Siren>,
	woods: Query<&Woods>,
	mut joints: Query<(&SirenPart, &SirenJoint, &mut Transform)>
) {
	let t = time.elapsed_secs();
	for (part, owner, mut tr) in &mut joints {
		let (f, stride, speed, listen) = if let Ok(s) = sirens.get(owner.0) {
			(frame(s.stoop), s.stride, s.speed, s.listen)
		} else if let Ok(w) = woods.get(owner.0) {
			// Standing quite still, the head slowly cocking one way and back.
			(frame(0.0), 0.0, 0.0, 0.5 + 0.5 * (w.age * 0.35).sin())
		} else {
			continue;
		};
		let p = crate::characters::pose(&f, stride, speed, listen, t);
		let i = part.side.min(1);
		match part.kind {
			PartKind::Pelvis => tr.translation.y = p.pelvis_y,
			PartKind::Spine => tr.rotation = Quat::from_rotation_x(p.spine),
			PartKind::Hip => tr.rotation = Quat::from_rotation_x(p.hip[i]),
			PartKind::Knee => tr.rotation = Quat::from_rotation_x(p.knee[i]),
			PartKind::Shoulder => tr.rotation = Quat::from_rotation_x(p.shoulder[i]),
			PartKind::Elbow => tr.rotation = Quat::from_rotation_x(p.elbow[i]),
			PartKind::Neck => tr.rotation = Quat::from_rotation_x(p.neck),
			PartKind::Head => {
				tr.rotation = Quat::from_rotation_y(p.head_yaw)
					* Quat::from_rotation_x(p.head)
					* Quat::from_rotation_z(p.head_roll)
			}
		}
	}
}

// ---- the woods ------------------------------------------------------------------

/// Chance per second of a silhouette appearing while you stand in the outer woods.
pub const WOODS_PER_SEC: f32 = 1.0 / 240.0;
/// Seconds before another may appear.
pub const WOODS_COOLDOWN: f32 = 360.0;
/// The band (m from the building) in which one may appear.
pub const WOODS_BAND: (f32, f32) = (14.0, 46.0);

/// Where a silhouette stands: 55 to 75 m out, somewhere within about 35 degrees of where
/// the player is looking (so it can be seen).
pub fn woods_spot(
	player: Vec3,
	yaw: f32,
	rng: &mut Rng
) -> Vec3 {
	let a = yaw + rng.range(-0.6, 0.6);
	let d = rng.range(55.0, 75.0);
	Vec3::new(player.x - a.sin() * d, 0.0, player.z - a.cos() * d)
}

/// Spawn, age and remove the woods silhouette.
#[allow(clippy::too_many_arguments)]
pub fn woods(
	mut commands: Commands,
	time: Res<Time>,
	player: Res<Player>,
	story: Res<Story>,
	sounds: Option<Res<super::audio::Sounds>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut existing: Query<(Entity, &mut Woods, &Transform)>,
	mut cooldown: Local<f32>
) {
	let dt = time.delta_secs().min(0.1);
	*cooldown = (*cooldown - dt).max(0.0);
	for (e, mut w, tr) in &mut existing {
		w.age += dt;
		let close = Vec2::new(tr.translation.x - player.pos.x, tr.translation.z - player.pos.z).length() < 30.0;
		if w.age > w.life || close || levels::inside(player.pos) {
			commands.entity(e).despawn();
		}
	}
	if !existing.is_empty() || *cooldown > 0.0 || levels::inside(player.pos) || story.outcome != Outcome::Playing {
		return;
	}
	let from = crate::outside::from_building(player.pos.x, player.pos.z);
	if !(WOODS_BAND.0..WOODS_BAND.1).contains(&from) || !story.intro_done {
		return;
	}
	let mut rng = Rng::new((time.elapsed_secs() * 1000.0) as u64 ^ 0x5173);
	if rng.f() < WOODS_PER_SEC * dt {
		*cooldown = WOODS_COOLDOWN;
		let at = woods_spot(player.pos, player.yaw, &mut rng);
		let e = spawn_woods(&mut commands, &mut meshes, &mut mats, at, player.pos);
		if let Some(snd) = sounds {
			emit(&mut commands, e, &snd.siren.tell, at.distance(player.pos), 0.9);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_woods_silhouette_is_far_off_and_in_front() {
		let mut rng = Rng::new(3);
		for i in 0..200 {
			let yaw = i as f32 * 0.37;
			let p = Vec3::new(20.0, 0.0, -5.0);
			let at = woods_spot(p, yaw, &mut rng);
			let to = Vec2::new(at.x - p.x, at.z - p.z);
			assert!((55.0..=75.5).contains(&to.length()), "{}", to.length());
			let fwd = Vec2::new(-yaw.sin(), -yaw.cos());
			assert!(fwd.dot(to.normalize()) > 0.8, "not in front");
		}
	}

	#[test]
	fn the_woods_are_rare() {
		// Even stood in the band all the time, one expected per few minutes, then a long pause.
		assert!(1.0 / WOODS_PER_SEC >= 120.0 && WOODS_COOLDOWN >= 240.0);
		assert!(WOODS_BAND.0 < WOODS_BAND.1 && WOODS_BAND.1 < 50.0);
	}
}
