//! The lockers: get in one and nothing can find you. He loses you the moment you're inside
//! (even if he watched you do it), walks on by, and after a while he's gone. You see out
//! through the slats. Your own lockers: each player hides for themselves.

use std::f32::consts::PI;

use super::*;
use crate::{
	interact::{Action, InteractState, Interactable},
	player::Hide,
	story::StoryAction
};

#[derive(Clone, Copy)]
pub struct Spot {
	/// Standing in it (feet), and where you see out from.
	pub inside: Vec3,
	pub eye:    Vec3,
	/// On the corridor floor in front of it.
	pub out:    Vec3,
	pub yaw:    f32
}

#[derive(Resource, Default)]
pub struct Spots(pub Vec<Spot>);

/// The dark round the slats while you're in.
#[derive(Component)]
pub struct Slats;

impl Spot {
	/// The three lockers whose middle is at `at` on the floor, on the corridor's `side`.
	pub fn new(
		at: Vec3,
		side: f32
	) -> Self {
		Spot {
			inside: at,
			eye:    at + Vec3::new(0.0, 1.55, -side * 0.25),
			out:    at + Vec3::new(0.0, 0.0, -side * 0.62),
			yaw:    if side > 0.0 { 0.0 } else { PI }
		}
	}

	pub fn prompt(
		&self,
		i: usize
	) -> Interactable {
		// (A hair proud of what you bump into, or that would be in the way of it.)
		let half = Vec3::new(0.45, 0.0, 0.23);
		Interactable {
			prompt: "Hide in the locker".into(),
			bounds: Aabb::new(self.inside - half, self.inside + half + Vec3::Y * 1.87),
			action: Action::Story(StoryAction::Vent(i))
		}
	}
}

/// In and out of them.
#[allow(clippy::too_many_arguments)]
pub fn hide(
	mut commands: Commands,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<crate::Controls>,
	story: Res<Story>,
	spots: Option<Res<Spots>>,
	mut events: MessageReader<StoryAction>,
	mut player: ResMut<Player>,
	mut state: ResMut<InteractState>,
	slats: Query<Entity, With<Slats>>
) {
	let asked = events.read().filter_map(|e| if let StoryAction::Vent(i) = e { Some(*i) } else { None }).last();
	let Some(spots) = spots else { return };
	let playing = story.outcome == Outcome::Playing && story.struggle.is_none();
	if let Some(h) = player.hide {
		let leave = controls.locked && !controls.frozen && keys.just_pressed(KeyCode::KeyE);
		if leave || !playing {
			player.hide = None;
			if let (Some(s), true) = (spots.0.get(h.vent), playing) {
				player.pos = s.out;
				player.yaw = s.yaw;
				player.vel = Vec3::ZERO;
			}
		} else {
			state.prompt = Some("Get out".into());
		}
	} else if let (Some((i, s)), true) = (asked.and_then(|i| Some((i, *spots.0.get(i)?))), playing) {
		player.hide = Some(Hide {
			vent: i,
			eye:  s.eye,
			yaw:  s.yaw,
			seen: false
		});
		player.pos = s.inside;
		player.vel = Vec3::ZERO;
		player.yaw = s.yaw;
		player.pitch = 0.0;
	}
	match (player.hide.is_some(), slats.is_empty()) {
		(true, true) => draw(&mut commands),
		(false, false) => {
			for e in &slats {
				commands.entity(e).despawn();
			}
		}
		_ => {}
	}
}

/// Four slits to see through, black everywhere else.
fn draw(commands: &mut Commands) {
	commands
		.spawn((
			Slats,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				..default()
			},
			GlobalZIndex(-5),
			Pickable::IGNORE
		))
		.with_children(|p| {
			for (top, h) in [(0.0, 24.0), (35.0, 4.0), (50.0, 4.0), (65.0, 4.0), (80.0, 20.0)] {
				p.spawn((
					Node {
						position_type: PositionType::Absolute,
						top: Val::Percent(top),
						width: Val::Percent(100.0),
						height: Val::Percent(h),
						..default()
					},
					BackgroundColor(Color::srgb(0.004, 0.004, 0.005))
				));
			}
			for left in [true, false] {
				p.spawn((
					Node {
						position_type: PositionType::Absolute,
						left: if left { Val::Percent(0.0) } else { Val::Auto },
						right: if left { Val::Auto } else { Val::Percent(0.0) },
						width: Val::Percent(14.0),
						height: Val::Percent(100.0),
						..default()
					},
					BackgroundColor(Color::srgb(0.004, 0.004, 0.005))
				));
			}
		});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn you_look_out_into_the_corridor_and_step_out_clear_of_the_lockers() {
		for side in [-1.0f32, 1.0] {
			let s = Spot::new(Vec3::new(3.0, 0.0, side * (plan::CORR - 0.2)), side);
			let ahead = Vec3::new(-s.yaw.sin(), 0.0, -s.yaw.cos());
			assert!(ahead.z * side < -0.99, "faces the corridor");
			assert!((s.out - s.inside).dot(ahead) > 0.5);
			assert!(s.out.z.abs() < plan::CORR - 0.7, "room to stand");
			// Out past the door, so it doesn't fill the view.
			assert!((s.eye - s.inside).dot(ahead) > 0.223);
		}
	}
}
