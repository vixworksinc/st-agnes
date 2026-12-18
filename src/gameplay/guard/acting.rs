//! What the guard acts out instead of walking: dazed, and killing whoever lost the
//! struggle. The host (or you, alone) decides; a guest's guard is told by the host.

use std::collections::HashMap;

use super::*;
use crate::characters::clips::{stun_at, Act};

/// Seconds he goes on for, and until he has backed off and looks for the next one.
const KILL_SECS: f32 = 2.0;
const KILL_OVER: f32 = 4.2;
/// How far from them he stands for it, and how far off he backs.
const REACH: f32 = 0.8;
const BACK: f32 = 1.0;

/// Somebody he's finishing off.
#[derive(Clone, Copy)]
pub struct Killing {
	t:    f32,
	who:  Vec3,
	/// From them to him.
	away: Vec3
}

#[derive(Component)]
pub struct Baton;

/// His baton: hidden until he needs it.
pub(super) fn baton(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>
) -> Entity {
	let steel = mats.add(StandardMaterial {
		base_color: Color::srgb(0.62, 0.63, 0.66),
		perceptual_roughness: 0.42,
		metallic: 0.35,
		..default()
	});
	let grip = mats.add(StandardMaterial {
		base_color: Color::srgb(0.06, 0.055, 0.05),
		perceptual_roughness: 0.9,
		..default()
	});
	commands
		.spawn((
			Baton,
			Mesh3d(meshes.add(Capsule3d::new(0.016, 0.92))),
			MeshMaterial3d(steel),
			Transform::default(),
			Visibility::Hidden
		))
		.with_child((
			Mesh3d(meshes.add(Cylinder::new(0.02, 0.3))),
			MeshMaterial3d(grip),
			Transform::from_xyz(0.0, -0.02, 0.0)
		))
		.id()
}

/// Starts and runs the killing, and works out where he is in either move.
pub(super) fn acting(
	time: Res<Time>,
	story: Res<Story>,
	player: Res<crate::player::Player>,
	net: Res<crate::net::Net>,
	mut guards: Query<(&mut Guard, &mut Transform)>,
	mut was: Local<(bool, HashMap<u8, (bool, bool)>)>
) {
	let dt = time.delta_secs().min(0.05);
	if crate::net::is_client() && !crate::world::school() {
		// Between the host's messages the move runs on.
		for (mut g, _) in &mut guards {
			g.act = match g.act {
				Act::Stun(t) => Act::Stun(t + dt),
				Act::Kill(t) => Act::Kill(t + dt),
				a => a
			};
		}
		return;
	}
	let (me, others) = &mut *was;
	let mut victims = Vec::new();
	if story.tackled && !*me {
		victims.push(player.pos);
	}
	*me = story.tackled;
	for x in &net.remotes {
		let old = others.insert(x.id, (x.st.struggling, x.st.caught)).unwrap_or((false, x.st.caught));
		// (Lost the struggle, not a fall or something else that got them.)
		if x.st.caught && !old.1 && old.0 && guards.iter().any(|(g, _)| g.pos.distance(x.st.pos) < 4.0) {
			victims.push(x.st.pos);
		}
	}
	for who in victims {
		let Some(mut g) = yours(guards.iter_mut().map(|(g, _)| g), who) else { continue };
		let off = Vec3::new(g.pos.x - who.x, 0.0, g.pos.z - who.z);
		g.killing = Some(Killing {
			t: 0.0,
			who,
			away: off.normalize_or(Vec3::X)
		});
		g.pinning = false;
		g.hang = false;
		g.stun = 0.0;
		// (He's eased to your feet from wherever he is.)
		g.sunk = 0.0;
		g.path.clear();
	}
	for (mut g, mut t) in &mut guards {
	if let Some(mut k) = g.killing {
		k.t += dt;
		let back = ((k.t - KILL_SECS) / 1.5).clamp(0.0, 1.0);
		let want = k.who + k.away * (REACH + BACK * back * back * (3.0 - 2.0 * back));
		let ease = 1.0 - (-dt * 14.0).exp();
		g.pos = g.pos + (want - g.pos) * ease;
		g.yaw = k.away.x.atan2(k.away.z);
		g.look_yaw = g.yaw;
		t.translation = g.pos;
		t.rotation = Quat::from_rotation_y(g.yaw);
		g.killing = Some(k);
		if k.t > KILL_OVER {
			g.killing = None;
			g.mode = Mode::Chase;
			g.hunt = 60.0;
			// Gets his breath back before he goes for anyone else.
			g.stun = 2.0;
			g.winded = true;
		}
	}
	g.stunned = if g.stun > 0.0 { g.stunned + dt } else { 0.0 };
	if g.stun <= 0.0 {
		g.winded = false;
	}
	g.act = match g.killing {
		Some(k) if k.t < KILL_SECS => Act::Kill(k.t),
		Some(_) => Act::None,
		None if g.stun > 0.0 && !g.winded && !g.hang && !g.held => Act::Stun(stun_at(g.stunned, g.stun)),
		None => Act::None
	};
	}
}

/// The baton, in both his hands, and his torch out meanwhile.
pub(super) fn hold(
	b: &mut Transform,
	v: &mut Visibility,
	torch: &mut Visibility,
	pose: &gait::Pose,
	act: Act
) {
	let on = matches!(act, Act::Kill(_));
	*v = if on { Visibility::Inherited } else { Visibility::Hidden };
	if on {
		// Both hands are full.
		*torch = Visibility::Hidden;
		let [low, high] = pose.hands();
		b.translation = (low + high) * 0.5;
		b.rotation = Quat::from_rotation_arc(Vec3::Y, (high - low).normalize_or(Vec3::Y));
	}
}
