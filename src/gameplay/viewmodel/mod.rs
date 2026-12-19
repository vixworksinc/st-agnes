//! The first-person flashlight.
//!
//! The torch is drawn by a second camera (render layer 1) that renders after the
//! world camera with its own depth buffer, so it never clips into walls.
//! The actual light is a spotlight in the world, parented to the world camera.

use std::f32::consts::PI;

use bevy::prelude::*;

use crate::{
	player::{spawn_camera, Player},
	Controls
};

pub const VM_LAYER: usize = 1;
/// The flashlight beam, in lumens (lowered while you hold something else).
pub const BEAM_LUMENS: f32 = 160_000.0;
/// Where the hand rests in camera space.
const REST_POS: Vec3 = Vec3::new(0.14, -0.15, -0.34);

mod logic;
mod spawn;

use logic::ease;

pub struct ViewmodelPlugin;

impl Plugin for ViewmodelPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(Startup, spawn::setup.after(spawn_camera))
			.add_systems(Update, (toggle_flashlight, animate));
	}
}

#[derive(Component)]
pub struct ViewmodelRoot;

/// The world-space light. Toggle its Visibility to switch it on and off.
#[derive(Component)]
pub struct Flashlight;

/// The beam's bounce on the hand: only there while the torch is on.
#[derive(Component)]
pub struct HandSpill;

/// The camera the held items are drawn with.
#[derive(Component)]
pub struct VmCamera;

#[derive(Resource)]
pub struct FlashlightState {
	pub on: bool,
	lens:   Handle<StandardMaterial>,
	/// Kick animation when the button is clicked, counts down from 1.
	click:  f32,
	sway:   Vec2,
	sprint: f32,
	land:   f32
}

const LENS_ON: LinearRgba = LinearRgba::rgb(4.0, 3.7, 2.7);

fn toggle_flashlight(
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	mut state: ResMut<FlashlightState>,
	mut beam: Query<&mut Visibility, With<Flashlight>>,
	mut spill: Query<&mut Visibility, (With<HandSpill>, Without<Flashlight>)>,
	mut env: Query<&mut EnvironmentMapLight, With<VmCamera>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut lit: Local<bool>
) {
	// (A new one's lit to begin with.)
	if state.is_added() {
		*lit = true;
	}
	if controls.locked && !controls.frozen && keys.just_pressed(KeyCode::KeyF) {
		state.on = !state.on;
		state.click = 1.0;
	}
	// Whoever switched it, the light goes with it.
	if *lit == state.on {
		return;
	}
	*lit = state.on;
	if let Ok(mut v) = beam.single_mut() {
		*v = if state.on {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	for mut v in &mut spill {
		*v = if state.on {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	for mut e in &mut env {
		e.intensity = if state.on {
			crate::render::darkness::HAND_ENV_ON
		} else {
			crate::render::darkness::HAND_ENV_OFF
		};
	}
	if let Some(mut m) = mats.get_mut(&state.lens) {
		m.emissive = if state.on { LENS_ON } else { LinearRgba::BLACK };
	}
}

/// Bob, sway, sprint pose, landing dip and the button-click kick.
fn animate(
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut state: ResMut<FlashlightState>,
	mut root: Query<&mut Transform, With<ViewmodelRoot>>,
	mut beam: Query<&mut Transform, (With<Flashlight>, Without<ViewmodelRoot>)>,
	inv: Option<Res<crate::items::Inventory>>
) {
	let Ok(mut t) = root.single_mut() else { return };
	// The light comes out of the torch you're holding: from just past its lens, along it,
	// swaying and bobbing with it. (Both hang off the same camera, so this is the same space.)
	if let Ok(mut b) = beam.single_mut() {
		b.translation = t.translation + t.rotation * Vec3::new(0.0, 0.0, -0.13);
		b.rotation = t.rotation;
	}
	let dt = time.delta_secs().min(0.05);
	let now = time.elapsed_secs();

	// Sway: lag behind mouse movement, then settle.
	let target = (-player.look_delta * 0.0005).clamp(Vec2::splat(-0.05), Vec2::splat(0.05));
	state.sway = state.sway.lerp(target, (dt * 10.0).min(1.0));

	// Sprint pose.
	let sprint_target = if player.sprinting && player.on_ground { 1.0 } else { 0.0 };
	state.sprint += (sprint_target - state.sprint) * (dt * 8.0).min(1.0);

	// Landing dip (take the impulse from the player, then decay).
	if player.land_impact > 0.0 {
		state.land = state.land.max(player.land_impact);
		player.land_impact = 0.0;
	}
	state.land = (state.land - dt * 3.0).max(0.0);

	state.click = (state.click - dt * 7.0).max(0.0);

	let amp = if player.on_ground {
		(player.speed / 4.2).min(1.6)
	} else {
		0.0
	};
	let bt = player.bob_time;
	let bob = Vec3::new(bt.sin() * 0.011 * amp, -(bt.cos().abs()) * 0.012 * amp, 0.0);
	let breathe = Vec3::Y * (now * 1.6).sin() * 0.0025;
	let sprint = Vec3::new(-0.03, -0.05, 0.03) * state.sprint;
	let land = Vec3::Y * -0.06 * ease(state.land);
	let click = Vec3::Z * 0.008 * (state.click * PI).sin();
	let sway = Vec3::new(state.sway.x, -state.sway.y, 0.0);

	// Lowered out of view while you hold something else.
	let away = 1.0 - inv.map(|i| i.torch_raise()).unwrap_or(1.0);
	let away = away * away * (3.0 - 2.0 * away);
	t.translation = REST_POS + bob + breathe + sprint + land + click + sway + Vec3::new(0.05, -0.35, 0.08) * away;
	t.rotation = Quat::from_euler(
		EulerRot::YXZ,
		0.2 + state.sway.x * 2.0 - state.sprint * 0.5,
		0.1 + state.sway.y * 2.0 - state.sprint * 0.35 - ease(state.land) * 0.12,
		-state.sway.x * 1.5 + bt.sin() * 0.02 * amp
	);
}
