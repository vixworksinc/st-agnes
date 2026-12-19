//! The scripted fall down the lift shaft, one phase at a time.

use super::*;

/// Eye position, yaw, pitch, roll.
type View = (Vec3, f32, f32, f32);

fn shake(
	t: f32,
	s: f32
) -> Vec3 {
	Vec3::new((t * 37.0).sin(), (t * 29.0).cos(), (t * 41.0).sin()) * s
}

#[allow(clippy::too_many_arguments)]
pub(super) fn fall(
	mut commands: Commands,
	time: Res<Time>,
	mut story: ResMut<Story>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut cam: Query<&mut Transform, (With<WorldCamera>, Without<Guard>)>,
	mut vm: Query<&mut RenderLayers, With<VmCamera>>,
	mut guards: Query<&mut Guard>,
	mut subs: ResMut<Subtitles>,
	mut noise: MessageWriter<Noise>,
	(mut meshes, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
	mut lift: Option<ResMut<crate::story::Elevator>>,
	mut cols: ResMut<Colliders>,
	mut roof: Query<&mut Visibility, With<CarRoof>>,
	mut moved: Query<&mut Transform, (Without<WorldCamera>, Without<CarRoof>, Without<Guard>)>,
	mut sc: Local<Script>
) {
	let Some(t0) = story.fall else {
		*sc = Script::default();
		return;
	};
	if story.outcome != Outcome::Playing {
		return;
	}
	let dt = time.delta_secs();
	let t = t0 + dt;
	story.fall = Some(t);
	controls.frozen = true;
	story.struggle = None;
	// The torch in your hand goes out of shot for all of this.
	for mut l in &mut vm {
		*l = RenderLayers::layer(7);
	}
	if beat(&mut sc, t, 0, 0.0) {
		sc.floor_y = ((player.pos.y + 0.5) / LEVEL).floor().clamp(1.0, (FLOORS - 1) as f32) * LEVEL;
		noise.write(Noise(player.pos, 31.0));
	}
	let y0 = sc.floor_y;

	let (eye, yaw, pitch, roll) = if t < 0.6 {
		hit(&mut story, &player, t, dt)
	} else if t < 1.9 {
		driven_back(&mut story, &mut guards, &mut subs, &mut sc, y0, t, dt)
	} else if t < 4.4 {
		down_the_shaft(&mut story, &mut guards, &mut noise, &mut sc, y0, t, dt)
	} else if t < 9.0 {
		in_the_dark(
			&mut commands,
			&mut story,
			&mut noise,
			&mut sc,
			&mut meshes,
			&mut mats,
			&mut roof,
			&mut lift,
			&mut moved,
			&mut cols,
			t,
			dt
		)
	} else if t < 15.0 {
		coming_round(&mut story, &mut subs, &mut sc, t, dt)
	} else if t < 22.0 {
		crawling_out(&mut commands, &mut meshes, &mut mats, &mut noise, &mut sc, t)
	} else {
		on_your_knees(&mut story, &mut subs, &mut sc, t, dt)
	};

	player.pos = eye - Vec3::Y * 0.5;
	player.vel = Vec3::ZERO;
	player.yaw = yaw;
	player.pitch = pitch;
	if let Ok(mut c) = cam.single_mut() {
		c.translation = eye;
		c.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
	}
}

/// The hit: everything lurches, and goes black.
fn hit(
	story: &mut Story,
	player: &Player,
	t: f32,
	dt: f32
) -> View {
	black(story, dt, t / 0.6);
	let eye = player.pos + Vec3::Y * (player.height - 0.1) + shake(t, 0.05);
	(eye, player.yaw, player.pitch, 0.0)
}

/// He's driving you backwards into the lift doors.
fn driven_back(
	story: &mut Story,
	guards: &mut Query<&mut Guard>,
	subs: &mut Subtitles,
	sc: &mut Script,
	y0: f32,
	t: f32,
	dt: f32
) -> View {
	black(story, dt, 1.0 - (t - 0.6) / 0.35);
	let k = smooth((t - 0.6) / 1.3);
	let x = -10.6 + (DOOR_X + 0.1 - -10.6) * k;
	let eye = Vec3::new(x, y0 + 1.55 - k * 0.15, DOOR_Z) + shake(t, 0.03);
	let (yaw, pitch, roll) = (-FRAC_PI_2, 0.05 + k * 0.15, k * 0.12);
	if let Some(mut g) = crate::guard::yours(guards.iter_mut(), eye) {
		g.pos = Vec3::new(x + 1.0, y0, DOOR_Z);
		g.yaw = FRAC_PI_2;
		g.light_on = true;
		g.mode = Mode::Chase;
	}
	if beat(sc, t, 1, 0.9) {
		subs.say("No- NO-", 1.2);
	}
	(eye, yaw, pitch, roll)
}

/// Through the doors and down. You can see him in the doorway, getting smaller.
fn down_the_shaft(
	story: &mut Story,
	guards: &mut Query<&mut Guard>,
	noise: &mut MessageWriter<Noise>,
	sc: &mut Script,
	y0: f32,
	t: f32,
	dt: f32
) -> View {
	if beat(sc, t, 2, 1.9) {
		noise.write(Noise(Vec3::new(DOOR_X, y0 + 1.2, DOOR_Z), 48.0));
	}
	let ft = t - 1.9;
	let x = DOOR_X - (ft * 3.0).min(1.5);
	let y = (y0 + 1.4 - 0.5 * 9.8 * ft * ft).max(2.7);
	let eye = Vec3::new(x, y, DOOR_Z) + shake(t, 0.02);
	let (yw, p) = look_from(eye, Vec3::new(DOOR_X + 1.0, y0 + 1.6, DOOR_Z));
	let (yaw, pitch, roll) = (yw, p.max(0.2 + ft * 0.4).min(1.35), 0.3 + ft * 0.2);
	black(story, dt, ((t - 2.9) / 1.2).max(0.0));
	// He's gone back to the dark. (Not when hosting with others still inside:
	// he's their guard too.)
	if ft > 1.4 && !(crate::net::is_host() && crate::net::others()) {
		for mut g in &mut *guards {
			g.pos = Vec3::new(5.0, (FLOORS - 1) as f32 * LEVEL, -4.0);
			g.mode = Mode::Patrol;
			g.stun = 999.0;
			g.light_on = false;
		}
	}
	(eye, yaw, pitch, roll)
}

/// Nothing. Then the ground.
#[allow(clippy::too_many_arguments)]
fn in_the_dark(
	commands: &mut Commands,
	story: &mut Story,
	noise: &mut MessageWriter<Noise>,
	sc: &mut Script,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	roof: &mut Query<&mut Visibility, With<CarRoof>>,
	lift: &mut Option<ResMut<crate::story::Elevator>>,
	moved: &mut Query<&mut Transform, (Without<WorldCamera>, Without<CarRoof>, Without<Guard>)>,
	cols: &mut Colliders,
	t: f32,
	dt: f32
) -> View {
	black(story, dt, 1.0);
	if beat(sc, t, 3, 4.4) {
		noise.write(Noise(HOLE, THUD));
		// While it's black: the hole through the car roof, the wreckage under it.
		broken_roof(commands, meshes, mats);
		for mut v in &mut *roof {
			*v = Visibility::Hidden;
		}
		// The ground floor doors stand open, the way you left them.
		if let Some(l) = lift.as_mut() {
			if !l.doors_open {
				l.doors_open = true;
				for (i, e) in l.doors.iter().enumerate() {
					if let Ok(mut t) = moved.get_mut(*e) {
						t.translation.z += if i == 0 { -0.45 } else { 0.45 };
					}
				}
				cols.0[l.door_col] = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
			}
		}
	}
	(Vec3::new(CAR_X, 0.35, DOOR_Z), -FRAC_PI_2, 1.3, 0.4)
}

/// Coming round on your back, staring up through the hole.
fn coming_round(
	story: &mut Story,
	subs: &mut Subtitles,
	sc: &mut Script,
	t: f32,
	dt: f32
) -> View {
	black(story, dt, 1.0 - (t - 9.0) / 3.5);
	let k = smooth((t - 12.5) / 2.5);
	let eye = Vec3::new(CAR_X, 0.3 + k * 0.25, DOOR_Z) + shake(t, 0.004);
	let (yw, _) = look_from(eye, HOLE);
	let (yaw, pitch, roll) = (yw + (-FRAC_PI_2 - yw) * k, 1.3 * (1.0 - k) + 0.05 * k, 0.4 * (1.0 - k));
	if beat(sc, t, 4, 10.5) {
		subs.say("...I fell... through the lift...", 3.0);
	}
	if beat(sc, t, 5, 13.2) {
		subs.say("Get up. Get out.", 2.0);
	}
	(eye, yaw, pitch, roll)
}

/// On hands and knees, out through the doors you prised open at the start.
fn crawling_out(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	noise: &mut MessageWriter<Noise>,
	sc: &mut Script,
	t: f32
) -> View {
	if beat(sc, t, 6, 15.0) {
		police(commands, meshes, mats);
	}
	if beat(sc, t, 7, 17.0) {
		noise.write(Noise(Vec3::new(0.0, 1.0, 20.0), SIREN));
	}
	let k = smooth((t - 15.0) / 6.5);
	let x = CAR_X + (-9.8 - CAR_X) * k;
	let bob = ((t - 15.0) * 4.2).sin();
	let eye = Vec3::new(x, 0.55 + bob.abs() * 0.05, DOOR_Z);
	(eye, -FRAC_PI_2, -0.1 + bob * 0.03, bob * 0.04)
}

/// Up on your knees. Red and blue, through every window.
fn on_your_knees(
	story: &mut Story,
	subs: &mut Subtitles,
	sc: &mut Script,
	t: f32,
	dt: f32
) -> View {
	let k = smooth((t - 22.0) / 2.5);
	let eye = Vec3::new(-9.8, 0.55 + k * 0.45, DOOR_Z);
	let (yw, p) = look_from(eye, Vec3::new(1.0, 1.6, 8.0));
	let mut dy = yw - -FRAC_PI_2;
	if dy > PI {
		dy -= 2.0 * PI;
	} else if dy < -PI {
		dy += 2.0 * PI;
	}
	let (yaw, pitch, roll) = (-FRAC_PI_2 + dy * k, p * k, 0.0);
	if beat(sc, t, 8, 23.5) {
		subs.say("Police. Someone called it in.", 3.0);
	}
	if beat(sc, t, 9, 27.5) {
		subs.say("...It's over.", 2.5);
	}
	black(story, dt, ((t - 30.0) / 2.0).max(0.0));
	if t > 32.5 {
		story.fell = true;
		story.outcome = Outcome::Escaped;
	}
	(eye, yaw, pitch, roll)
}
