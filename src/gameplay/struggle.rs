//! When the guard tackles you: a struggle. Mash X to fill the bar and throw him
//! off; he's dazed for a moment and you run. You can do that twice. The third
//! time he's on you, he's had enough: you fight, but he doesn't let go.

use bevy::prelude::*;

use crate::{
	guard::{yours, Guard},
	hud::Face,
	player::Player,
	story::{Noise, Outcome, Story, Subtitles},
	Controls
};

pub struct StrugglePlugin;

impl Plugin for StrugglePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(Startup, spawn_ui).add_systems(
			Update,
			(
				test.run_if(|| std::env::args().any(|a| a == "--struggle-test")),
				freed,
				struggle,
				show,
				face_light
			)
				.chain()
		);
	}
}

/// How many times you can throw him off before the one you can't.
const ESCAPES: u32 = 2;

#[derive(Clone)]
pub struct Struggle {
	pub t:        f32,
	pub progress: f32,
	pub msg:      String,
	/// The third time: unwinnable.
	pub last:     bool,
	/// Grabbed from above, through the lift's hatch: winning it doesn't free you yet
	/// (the firecracker does, lift/stuck.rs), and it's never counted against you.
	pub hatch:    bool,
	presses:      u32
}

/// Someone's firecracker made him let go (set on the host, or by its RESCUE packet).
pub static FREED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Freed by a friend: up and running, no escape counted against you.
fn freed(
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut subs: ResMut<crate::story::Subtitles>
) {
	if !FREED.swap(false, std::sync::atomic::Ordering::Relaxed) || story.struggle.is_none() {
		return;
	}
	story.struggle = None;
	controls.frozen = false;
	subs.say("He let go - RUN!", 2.0);
}

/// Is he the host's to move? (Never at the school: there he's each player's own.)
fn told() -> bool {
	crate::net::is_client() && !crate::world::school()
}

/// He's got you. Starts the struggle (or, in the automated tests, it's over).
pub fn tackled(
	story: &mut Story,
	msg: &str
) {
	if story.struggle.is_some() || story.outcome != Outcome::Playing || story.fall.is_some() || crate::mods::god() {
		return;
	}
	if story.all_files {
		story.fall = Some(0.0);
		return;
	}
	if std::env::args().any(|a| a == "--tackle-test" || a == "--ambush-test") {
		story.outcome = Outcome::Caught(msg.into());
		story.tackled = true;
		return;
	}
	let last = story.escapes >= ESCAPES;
	let msg = if last {
		"Third time, he didn't let go. He'd had enough of you."
	} else {
		msg
	};
	story.struggle = Some(Struggle {
		t: 0.0,
		progress: 0.4,
		msg: msg.into(),
		last,
		hatch: false,
		presses: 0
	});
}

/// Grabbed through the stuck lift's roof hatch: a struggle you can always win.
pub fn grabbed_from_above(
	story: &mut Story,
	msg: &str
) {
	if story.struggle.is_some() || story.outcome != Outcome::Playing || story.fall.is_some() {
		return;
	}
	story.struggle = Some(Struggle {
		t: 0.0,
		progress: 0.45,
		msg: msg.into(),
		last: false,
		hatch: true,
		presses: 0
	});
}

/// Where his face is (hanging upside down, it's below him).
pub fn face_of(g: &Guard) -> Vec3 {
	if g.hang {
		g.pos - Vec3::Y * 1.78
	} else {
		g.pos + Vec3::Y * 1.93
	}
}

#[allow(clippy::too_many_arguments)]
fn struggle(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut player: ResMut<Player>,
	mut guards: Query<&mut Guard>,
	mut subs: ResMut<Subtitles>,
	mut noise: MessageWriter<Noise>
) {
	let Some(mut s) = story.struggle.clone() else { return };
	// Paused: the struggle waits.
	if !controls.locked {
		return;
	}
	let dt = time.delta_secs().min(0.05);
	controls.frozen = true;
	player.vel = Vec3::ZERO;
	if s.t == 0.0 {
		// The hit.
		noise.write(Noise(player.pos, 31.0));
	}
	s.t += dt;
	let kick = mash(&mut s, &keys, story.escapes, &player, &mut noise, dt);
	face_him(&mut guards, &mut player, dt);
	thrash_view(&mut player, s.t, kick);

	if s.progress >= 1.0 || s.progress <= 0.0 || s.t > 8.0 {
		for mut g in &mut guards {
			g.pinning = false;
		}
	}
	if s.progress >= 1.0 && s.hatch {
		// His grip's broken, but he's still up there: the lift decides what happens next.
		story.struggle = None;
	} else if s.progress >= 1.0 {
		throw_off(
			&mut story,
			&mut controls,
			&mut player,
			&mut guards,
			&mut subs,
			&mut noise
		);
	} else if s.progress <= 0.0 || s.t > 8.0 {
		story.struggle = None;
		story.outcome = Outcome::Caught(s.msg);
		story.tackled = true;
	} else {
		story.struggle = Some(s);
	}
}

/// Mashing X: the bar drains, each press fills it. Returns the kick of the press, if any.
fn mash(
	s: &mut Struggle,
	keys: &ButtonInput<KeyCode>,
	escapes: u32,
	player: &Player,
	noise: &mut MessageWriter<Noise>,
	dt: f32
) -> f32 {
	let mut kick = 0.0;
	if s.t > 0.45 {
		let drain = if s.last { 0.25 } else { 0.28 + 0.08 * escapes as f32 };
		s.progress -= drain * dt;
		if keys.just_pressed(KeyCode::KeyX) {
			s.progress += 0.075;
			s.presses += 1;
			kick = 1.0;
			if s.presses % 3 == 0 {
				noise.write(Noise(player.pos, 31.5));
			}
		}
		if s.last {
			// However hard you fight, after a couple of seconds he overpowers you.
			s.progress = s.progress.min(0.85 - (s.t - 2.2).max(0.0) * 0.5);
		}
	}
	kick
}

/// Face to face with him: he's right on top of you, bent over you, and the view
/// is dragged up to his face and thrashes about.
fn face_him(
	guards: &mut Query<&mut Guard>,
	player: &mut Player,
	dt: f32
) {
	// (On a co-op client his position is the host's, so only the view follows.)
	if let Some(mut g) = yours(guards.iter_mut(), player.pos) {
		let away = Vec2::new(g.pos.x - player.pos.x, g.pos.z - player.pos.z).normalize_or(Vec2::new(0.0, -1.0));
		if !told() && g.hang {
			g.pinning = true;
		} else if !told() {
			g.pinning = true;
			// Bent down over you: his face level with yours, close enough to fill the view.
			let eye = player.pos.y + player.height - 0.12;
			let want = Vec3::new(player.pos.x + away.x * 0.6, eye - 1.93, player.pos.z + away.y * 0.6);
			let k = 1.0 - (-dt * 12.0).exp();
			let cur = g.pos;
			g.pos = cur + (want - cur) * k;
			// Facing you.
			g.yaw = away.x.atan2(away.y);
			g.look_yaw = g.yaw;
			g.sunk = player.pos.y - g.pos.y;
		}
		let to = g.pos - player.pos;
		let want_yaw = (-to.x).atan2(-to.z);
		let flat = Vec2::new(to.x, to.z).length().max(0.3);
		let up = if g.hang { 1.4 } else { 0.85 };
		let want_pitch = (face_of(&g).y - (player.pos.y + player.height - 0.12))
			.atan2(flat)
			.clamp(-0.6, up);
		let mut dy = want_yaw - player.yaw;
		dy = (dy + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
		let k = 1.0 - (-dt * 10.0).exp();
		player.yaw += dy * k;
		player.pitch += (want_pitch - player.pitch) * k;
	}
}

fn thrash_view(
	player: &mut Player,
	t: f32,
	kick: f32
) {
	player.yaw += ((t * 31.0).sin() * 0.012 + (t * 17.0).sin() * 0.01) * (1.0 + kick * 2.5);
	player.pitch += ((t * 27.0).cos() * 0.01 + (t * 13.0).sin() * 0.008) * (1.0 + kick * 2.5);
}

/// Thrown off: he staggers back, dazed, and you're up and running.
fn throw_off(
	story: &mut Story,
	controls: &mut Controls,
	player: &mut Player,
	guards: &mut Query<&mut Guard>,
	subs: &mut Subtitles,
	noise: &mut MessageWriter<Noise>
) {
	story.struggle = None;
	story.escapes += 1;
	controls.frozen = false;
	noise.write(Noise(player.pos, 31.0));
	if told() {
		crate::net::emit(vec![
			crate::net::ESCAPE,
			crate::net::MY_ID.load(std::sync::atomic::Ordering::Relaxed),
		]);
	}
	if let Some(mut g) = yours(guards.iter_mut(), player.pos) {
		let away = Vec3::new(g.pos.x - player.pos.x, 0.0, g.pos.z - player.pos.z).normalize_or_zero();
		g.pos += away * 0.8;
		// Dazed for 4 s: he can't attack, you get a head start.
		g.stun = 4.0;
		let fwd = -away * 6.0;
		player.vel.x = fwd.x;
		player.vel.z = fwd.z;
	}
	subs.say(
		if story.escapes == 1 {
			"GET OFF ME!"
		} else {
			"Not again - MOVE!"
		},
		1.8
	);
}

#[derive(Component)]
struct StruggleUi;
#[derive(Component)]
struct StruggleFill;
#[derive(Component)]
struct StruggleHint;

fn spawn_ui(mut commands: Commands) {
	commands.spawn((
		FaceLight,
		PointLight {
			color: Color::srgb(0.85, 0.9, 1.0),
			intensity: 0.0,
			range: 2.5,
			radius: 0.05,
			shadow_maps_enabled: false,
			..default()
		},
		Transform::default()
	));
	commands
		.spawn((
			StruggleUi,
			Node {
				position_type: PositionType::Absolute,
				top: Val::Percent(58.0),
				width: Val::Percent(100.0),
				flex_direction: FlexDirection::Column,
				align_items: AlignItems::Center,
				row_gap: Val::Px(10.0),
				..default()
			},
			Visibility::Hidden
		))
		.with_children(|p| {
			p.spawn((
				Text::new("BREAK FREE"),
				TextFont {
					font_size: FontSize::Px(34.0),
					..default()
				},
				Face::Display,
				TextColor(Color::srgb(0.85, 0.12, 0.1))
			));
			p.spawn((
				Node {
					width: Val::Px(360.0),
					height: Val::Px(16.0),
					border: UiRect::all(Val::Px(2.0)),
					padding: UiRect::all(Val::Px(2.0)),
					..default()
				},
				BorderColor::all(Color::srgba(0.95, 0.92, 0.85, 0.9)),
				BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55))
			))
			.with_child((
				StruggleFill,
				Node {
					width: Val::Percent(40.0),
					height: Val::Percent(100.0),
					..default()
				},
				BackgroundColor(Color::srgb(0.9, 0.85, 0.75))
			));
			p.spawn((
				StruggleHint,
				Text::new("MASH  [X]"),
				TextFont {
					font_size: FontSize::Px(30.0),
					..default()
				},
				Face::Osd,
				TextColor(Color::srgb(0.95, 0.92, 0.85))
			));
		});
}

fn show(
	time: Res<Time>,
	story: Res<Story>,
	mut ui: Query<&mut Visibility, With<StruggleUi>>,
	mut fill: Query<(&mut Node, &mut BackgroundColor), With<StruggleFill>>,
	mut hint: Query<&mut TextColor, With<StruggleHint>>
) {
	let Ok(mut vis) = ui.single_mut() else { return };
	let Some(s) = &story.struggle else {
		*vis = Visibility::Hidden;
		return;
	};
	*vis = if s.t > 0.3 {
		Visibility::Visible
	} else {
		Visibility::Hidden
	};
	if let Ok((mut n, mut bg)) = fill.single_mut() {
		let v = s.progress.clamp(0.0, 1.0);
		n.width = Val::Percent(v * 100.0);
		// Red when you're losing it.
		bg.0 = Color::srgb(0.9, 0.85 * v + 0.15, 0.75 * v + 0.1);
	}
	if let Ok(mut c) = hint.single_mut() {
		let blink = ((time.elapsed_secs() * 9.0).sin() * 0.5 + 0.5) * 0.6 + 0.4;
		c.0 = Color::srgba(0.95, 0.92, 0.85, blink);
	}
}

/// `--struggle-test`: three tackles in a row, mashing X about 8 times a second.
/// The first two should be thrown off, the third should catch you. Logs and exits.
fn test(
	time: Res<Time>,
	mut keys: ResMut<ButtonInput<KeyCode>>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut st: Local<(f32, f32, bool, bool)>,
	mut shot: Commands,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	if t < 6.0 {
		return;
	}
	keys.release(KeyCode::KeyX);
	if let Some(s) = &story.struggle {
		let even = (t * 8.0).floor() as i64 % 2 == 0;
		if even != st.2 {
			keys.press(KeyCode::KeyX);
		}
		st.2 = even;
		if s.t > 1.5 && !st.3 {
			st.3 = true;
			shot.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk("shots/struggle.png"));
		}
		st.1 = t;
		return;
	}
	if let Outcome::Caught(m) = &story.outcome {
		info!("struggle-test: caught after {} escapes ({m})", story.escapes);
		exit.write(AppExit::Success);
		return;
	}
	if t - st.1 > 3.5 {
		info!(
			"struggle-test: tackle {} (escapes so far {})",
			story.escapes + 1,
			story.escapes
		);
		tackled(&mut story, "test");
		st.1 = t;
	}
	if t > 60.0 {
		exit.write(AppExit::Success);
	}
}

/// A cold glow on his face while he has you (your torch, bouncing back off him),
/// so you see exactly what's on top of you.
#[derive(Component)]
struct FaceLight;

fn face_light(
	story: Res<Story>,
	player: Res<Player>,
	guards: Query<&Guard>,
	mut light: Query<(&mut PointLight, &mut Transform), With<FaceLight>>
) {
	let Ok((mut l, mut t)) = light.single_mut() else { return };
	let on = story.struggle.is_some();
	l.intensity = if on { 2500.0 } else { 0.0 };
	if let (true, Some(g)) = (on, yours(guards.iter(), player.pos)) {
		let eye = player.pos + Vec3::Y * (player.height - 0.12);
		let face = face_of(g);
		// Low, between you, a little to the side: under-lit, the way a torch held low lights a face.
		t.translation = eye + (face - eye) * 0.4 - Vec3::Y * 0.08;
	}
}
