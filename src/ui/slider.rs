//! A small reusable slider: a draggable track with a filled portion, a handle and
//! optional labelled ticks. The value <-> position maths is pure (and tested); the
//! ECS side reads the mouse through `Interaction` plus the node's rect, so it works
//! while the cursor is free (the pause menu).

use crate::ui::button::Button;
use bevy::{prelude::*, window::PrimaryWindow};

use crate::hud::{Face, DIM, TEXT};

const ACCENT: Color = Color::srgba(0.93, 0.78, 0.5, 0.9);
const HANDLE: f32 = 12.0;
const HIT_HEIGHT: f32 = 22.0;
const TRACK_HEIGHT: f32 = 4.0;
const TICK_LABEL_WIDTH: f32 = 54.0;

// ---- pure logic -------------------------------------------------------------

/// Where a value sits on the track, 0..=1 (`log`: logarithmic, needs min > 0).
pub fn value_to_t(
	v: f32,
	min: f32,
	max: f32,
	log: bool
) -> f32 {
	if max <= min {
		return 0.0;
	}
	let t = if log {
		(v.max(min) / min).ln() / (max / min).ln()
	} else {
		(v - min) / (max - min)
	};
	t.clamp(0.0, 1.0)
}

/// The value at track position `t`, snapped to `step` (0 = continuous) and clamped.
pub fn t_to_value(
	t: f32,
	min: f32,
	max: f32,
	step: f32,
	log: bool
) -> f32 {
	let t = t.clamp(0.0, 1.0);
	let v = if log {
		min * (max / min).powf(t)
	} else {
		min + (max - min) * t
	};
	snap(v, min, max, step)
}

/// Rounds to the nearest multiple of `step` above `min` and clamps into range.
pub fn snap(
	v: f32,
	min: f32,
	max: f32,
	step: f32
) -> f32 {
	let v = if step > 0.0 {
		let s = min + ((v - min) / step).round() * step;
		(s * 10000.0).round() / 10000.0
	} else {
		v
	};
	v.clamp(min, max)
}

/// Cursor x within a track of `width` starting at `left`, as 0..=1.
pub fn pos_to_t(
	x: f32,
	left: f32,
	width: f32
) -> f32 {
	if width <= 0.0 {
		return 0.0;
	}
	((x - left) / width).clamp(0.0, 1.0)
}

// ---- ECS --------------------------------------------------------------------

/// On the track's hit area. `moved` is set when the user changed `value`; whoever
/// owns the real setting reads it and clears it.
#[derive(Component, Clone, Debug)]
pub struct Slider {
	pub min:      f32,
	pub max:      f32,
	/// 0 = continuous.
	pub step:     f32,
	pub log:      bool,
	pub value:    f32,
	pub dragging: bool,
	pub moved:    bool
}

impl Slider {
	pub fn new(
		min: f32,
		max: f32,
		step: f32,
		log: bool
	) -> Self {
		Slider {
			min,
			max,
			step,
			log,
			value: min,
			dragging: false,
			moved: false
		}
	}

	pub fn t(&self) -> f32 {
		value_to_t(self.value, self.min, self.max, self.log)
	}
}

#[derive(Component)]
pub struct SliderFill(Entity);

#[derive(Component)]
pub struct SliderHandle(Entity);

/// Spawns a slider of `width` px: track, fill, handle and (if given) one label per
/// step under the ticks. Returns the track entity so the caller can tag it.
pub fn spawn_slider<'a>(
	p: &'a mut ChildSpawnerCommands,
	slider: Slider,
	width: f32,
	ticks: &[&str]
) -> EntityCommands<'a> {
	let (min, max, step, log) = (slider.min, slider.max, slider.step, slider.log);
	let mut track = p.spawn((
		Button::default(),
		slider,
		Node {
			width: Val::Px(width),
			height: Val::Px(HIT_HEIGHT),
			justify_content: JustifyContent::Center,
			flex_direction: FlexDirection::Column,
			..default()
		},
		BackgroundColor(Color::NONE)
	));
	let id = track.id();
	track.with_children(|c| {
		// The rail.
		c.spawn((
			Node {
				border_radius: BorderRadius::all(Val::Px(2.0)),
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Px(TRACK_HEIGHT),
				..default()
			},
			BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.14))
		));
		c.spawn((
			SliderFill(id),
			Node {
				border_radius: BorderRadius::all(Val::Px(2.0)),
				position_type: PositionType::Absolute,
				width: Val::Percent(0.0),
				height: Val::Px(TRACK_HEIGHT),
				..default()
			},
			BackgroundColor(ACCENT)
		));
		// Tick marks and labels, one per step.
		if !ticks.is_empty() && step > 0.0 {
			for (i, label) in ticks.iter().enumerate() {
				let t = value_to_t(min + step * i as f32, min, max, log);
				c.spawn((
					Node {
						position_type: PositionType::Absolute,
						left: Val::Percent(t * 100.0),
						top: Val::Px(HIT_HEIGHT / 2.0 + 9.0),
						width: Val::Px(TICK_LABEL_WIDTH),
						margin: UiRect::left(Val::Px(-TICK_LABEL_WIDTH / 2.0)),
						justify_content: JustifyContent::Center,
						..default()
					},
					Text::new(*label),
					TextFont {
						font_size: FontSize::Px(11.0),
						..default()
					},
					TextLayout::justify(Justify::Center),
					Face::Semibold,
					TextColor(DIM)
				));
				c.spawn((
					Node {
						position_type: PositionType::Absolute,
						left: Val::Percent(t * 100.0),
						width: Val::Px(2.0),
						height: Val::Px(TRACK_HEIGHT + 4.0),
						margin: UiRect::left(Val::Px(-1.0)),
						..default()
					},
					BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.3))
				));
			}
		}
		c.spawn((
			SliderHandle(id),
			Node {
				border_radius: BorderRadius::all(Val::Px(3.0)),
				position_type: PositionType::Absolute,
				left: Val::Percent(0.0),
				width: Val::Px(HANDLE),
				height: Val::Px(HANDLE + 4.0),
				margin: UiRect::left(Val::Px(-HANDLE / 2.0)),
				..default()
			},
			BackgroundColor(TEXT)
		));
	});
	track
}

/// Press on the track jumps the value there; holding and moving scrubs it, even
/// past the ends of the track, until the button is released.
pub fn drag(
	mouse: Res<ButtonInput<MouseButton>>,
	windows: Query<&Window, With<PrimaryWindow>>,
	mut q: Query<(&Interaction, &ComputedNode, &GlobalTransform, &mut Slider)>
) {
	let cursor = windows.single().ok().and_then(|w| w.physical_cursor_position());
	for (i, node, gt, mut s) in &mut q {
		if *i == Interaction::Pressed && !s.dragging {
			s.dragging = true;
		}
		if s.dragging && !mouse.pressed(MouseButton::Left) {
			s.dragging = false;
		}
		let (true, Some(c)) = (s.dragging, cursor) else {
			continue;
		};
		let w = node.size().x;
		let t = pos_to_t(c.x, gt.translation().x - w / 2.0, w);
		let v = t_to_value(t, s.min, s.max, s.step, s.log);
		if (v - s.value).abs() > f32::EPSILON {
			s.value = v;
			s.moved = true;
		}
	}
}

/// Keeps the fill and the handle at the slider's value.
pub fn visuals(
	sliders: Query<&Slider>,
	mut fills: Query<(&SliderFill, &mut Node), Without<SliderHandle>>,
	mut handles: Query<(&SliderHandle, &mut Node), Without<SliderFill>>
) {
	let pct = |track: Entity| sliders.get(track).map(|s| Val::Percent(s.t() * 100.0));
	for (f, mut n) in &mut fills {
		if let Ok(v) = pct(f.0) {
			if n.width != v {
				n.width = v;
			}
		}
	}
	for (h, mut n) in &mut handles {
		if let Ok(v) = pct(h.0) {
			if n.left != v {
				n.left = v;
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn linear_min_mid_max() {
		assert_eq!(value_to_t(60.0, 60.0, 100.0, false), 0.0);
		assert_eq!(value_to_t(80.0, 60.0, 100.0, false), 0.5);
		assert_eq!(value_to_t(100.0, 60.0, 100.0, false), 1.0);
		assert_eq!(t_to_value(0.0, 60.0, 100.0, 1.0, false), 60.0);
		assert_eq!(t_to_value(0.5, 60.0, 100.0, 1.0, false), 80.0);
		assert_eq!(t_to_value(1.0, 60.0, 100.0, 1.0, false), 100.0);
	}

	#[test]
	fn log_min_mid_max() {
		let (min, max) = (0.0003, 0.01);
		assert!((value_to_t(min, min, max, true)).abs() < 1e-6);
		assert!((value_to_t(max, min, max, true) - 1.0).abs() < 1e-6);
		let mid = t_to_value(0.5, min, max, 0.0, true);
		assert!((mid - (min * max).sqrt()).abs() < 1e-6);
		assert!((value_to_t(mid, min, max, true) - 0.5).abs() < 1e-5);
	}

	#[test]
	fn clamps_and_steps() {
		assert_eq!(t_to_value(-3.0, 0.0, 1.0, 0.01, false), 0.0);
		assert_eq!(t_to_value(9.0, 0.0, 1.0, 0.01, false), 1.0);
		assert_eq!(value_to_t(5.0, 0.0, 1.0, false), 1.0);
		assert_eq!(value_to_t(-5.0, 0.0, 1.0, false), 0.0);
		assert_eq!(snap(0.347, 0.0, 1.0, 0.01), 0.35);
		assert_eq!(snap(2.4, 0.0, 3.0, 1.0), 2.0);
		assert_eq!(snap(2.6, 0.0, 3.0, 1.0), 3.0);
		assert_eq!(snap(61.4, 60.0, 100.0, 5.0), 60.0);
		assert_eq!(snap(63.0, 60.0, 100.0, 5.0), 65.0);
		assert_eq!(snap(0.7, 0.0, 1.0, 0.0), 0.7);
		assert_eq!(value_to_t(1.0, 1.0, 1.0, false), 0.0);
	}

	#[test]
	fn pointer_position() {
		assert_eq!(pos_to_t(100.0, 100.0, 200.0), 0.0);
		assert_eq!(pos_to_t(200.0, 100.0, 200.0), 0.5);
		assert_eq!(pos_to_t(300.0, 100.0, 200.0), 1.0);
		assert_eq!(pos_to_t(50.0, 100.0, 200.0), 0.0);
		assert_eq!(pos_to_t(900.0, 100.0, 200.0), 1.0);
		assert_eq!(pos_to_t(5.0, 0.0, 0.0), 0.0);
	}

	#[test]
	fn stepped_ticks_round_trip() {
		for n in 0..4 {
			let t = value_to_t(n as f32, 0.0, 3.0, false);
			assert_eq!(t_to_value(t, 0.0, 3.0, 1.0, false), n as f32);
		}
	}
}
