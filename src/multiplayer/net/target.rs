//! Who the guard is after.

use super::*;

/// Who the guard is after: on the host, whichever player is nearest him.
#[derive(Default, Clone, Copy)]
pub struct Target {
	pub pos:        Vec3,
	pub vel:        Vec3,
	pub crouching:  bool,
	pub height:     f32,
	pub hide:       Option<Hide>,
	pub speed:      f32,
	pub sprinting:  bool,
	pub eye:        Vec3,
	pub torch:      bool,
	/// Someone on another machine.
	pub remote:     Option<u8>,
	pub struggling: bool,
	/// Mod menu: invisible to him.
	pub ghost:      bool
}

/// One for each guard, by his number.
#[derive(Resource, Default)]
pub struct Targets(pub [Target; crate::guard::COUNT]);

impl Target {
	/// Whether they're free to be tackled.
	pub fn free(
		&self,
		story: &Story
	) -> bool {
		if self.ghost {
			return false;
		}
		if self.remote.is_some() {
			!self.struggling
		} else {
			story.struggle.is_none()
		}
	}
	/// Put them on the floor: here, or by telling their machine.
	pub fn tackle(
		&self,
		story: &mut Story,
		msg: &str
	) {
		match self.remote {
			Some(id) => {
				let mut p = vec![TACKLE, id];
				p.extend_from_slice(msg.as_bytes());
				emit(p);
			}
			None => crate::struggle::tackled(story, msg)
		}
	}
}

pub(super) fn target(
	player: Res<Player>,
	net: Res<Net>,
	flashlight: Option<Res<crate::viewmodel::FlashlightState>>,
	cam: Query<&Transform, With<WorldCamera>>,
	guards: Query<&Guard>,
	story: Res<Story>,
	controls: Res<crate::Controls>,
	mut all: ResMut<Targets>
) {
	let eye = cam
		.single()
		.map(|c| c.translation)
		.unwrap_or(player.pos + Vec3::Y * 1.6);
	let mine = Target {
		pos: player.pos,
		vel: player.vel,
		crouching: player.crouching,
		height: player.height,
		hide: player.hide,
		speed: player.speed,
		sprinting: player.sprinting,
		eye,
		torch: flashlight.as_ref().is_some_and(|f| f.on),
		remote: None,
		struggling: false,
		ghost: crate::mods::invisible() || crate::tv::watching()
	};
	if !is_host() {
		all.0 = [mine; crate::guard::COUNT];
		return;
	}
	for g in &guards {
		let t = &mut all.0[g.id as usize];
		*t = nearest(g, t.remote, &mine, &player, &net, &story, &controls);
	}
}

/// Whoever's nearest this guard.
fn nearest(
	g: &Guard,
	had: Option<u8>,
	mine: &Target,
	player: &Player,
	net: &Net,
	story: &Story,
	controls: &crate::Controls
) -> Target {
	// Nearest player still in the game (staying on the current one unless someone's much closer).
	// With others still playing, the host is left alone once caught or out, and
	// while paused (the guard keeps going for everyone else).
	let sit_out = !net.remotes.is_empty() && (story.outcome != crate::story::Outcome::Playing || !controls.locked);
	let mut best = (
		if mine.ghost || sit_out {
			f32::MAX
		} else {
			g.pos.distance(player.pos) - if had.is_none() { 3.0 } else { 0.0 }
		},
		*mine
	);
	for x in &net.remotes {
		if x.st.caught || x.st.ghost || x.st.escaped {
			continue;
		}
		let d = g.pos.distance(x.st.pos) - if had == Some(x.id) { 3.0 } else { 0.0 };
		if d < best.0 {
			let s = x.st;
			best = (
				d,
				Target {
					pos:        s.pos,
					vel:        s.vel,
					crouching:  s.crouching,
					height:     s.height,
					hide:       if s.hidden {
						Some(Hide {
							vent: 0,
							eye:  s.pos + Vec3::Y * 0.5,
							yaw:  s.yaw,
							seen: false
						})
					} else {
						None
					},
					speed:      s.speed,
					sprinting:  s.sprinting,
					eye:        s.pos + Vec3::Y * (s.height - 0.1),
					torch:      s.torch,
					remote:     Some(x.id),
					struggling: s.struggling,
					ghost:      false
				}
			);
		}
	}
	best.1
}
