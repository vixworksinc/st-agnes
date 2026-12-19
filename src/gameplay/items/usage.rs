//! Switching items and using them: the phone's shutter, firecrackers.

use super::{
	models::{cracker_parts, spawn_thrown},
	*
};

pub(super) fn switch(
	keys: Res<ButtonInput<KeyCode>>,
	mut wheel: MessageReader<MouseWheel>,
	controls: Res<Controls>,
	story: Res<Story>,
	mut inv: ResMut<Inventory>
) {
	let mut step = 0i32;
	for w in wheel.read() {
		step += if w.y > 0.0 {
			-1
		} else if w.y < 0.0 {
			1
		} else {
			0
		};
	}
	if !controls.locked || controls.frozen || !story.intro_done {
		return;
	}
	let mut want = inv.selected;
	if step != 0 {
		want = ITEMS[(slot(want) as i32 + step).rem_euclid(3) as usize];
	}
	for (k, i) in [
		(KeyCode::Digit1, Item::Flashlight),
		(KeyCode::Digit2, Item::Phone),
		(KeyCode::Digit3, Item::Firecrackers)
	] {
		if keys.just_pressed(k) {
			want = i;
		}
	}
	if keys.just_pressed(KeyCode::KeyK) {
		want = if inv.selected == Item::Phone {
			Item::Flashlight
		} else {
			Item::Phone
		};
	}
	inv.selected = want;
}

#[allow(clippy::too_many_arguments)]
pub(super) fn use_item(
	mut commands: Commands,
	mouse: Res<ButtonInput<MouseButton>>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	player: Res<Player>,
	cols: Res<Colliders>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	mut inv: ResMut<Inventory>,
	mut archives: ResMut<Archives>,
	mut story: ResMut<Story>,
	mut subs: ResMut<Subtitles>,
	mut noise: MessageWriter<Noise>,
	mut state: ResMut<crate::interact::InteractState>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	net: Res<crate::net::Net>
) {
	if !controls.locked || controls.frozen || story.outcome != Outcome::Playing {
		return;
	}
	let Ok(cam) = cam.single() else { return };
	let click = mouse.just_pressed(MouseButton::Left);

	// G: set off everything you've placed, one after another.
	if keys.just_pressed(KeyCode::KeyG) && !inv.placed.is_empty() {
		set_off_placed(&mut commands, &mut inv);
	}

	match inv.selected {
		Item::Phone if click && inv.phone_up() => take_photo(
			&mut inv,
			&mut noise,
			&player,
			cam,
			&mut archives,
			&cols,
			&mut state,
			&mut subs,
			&mut story
		),
		Item::Firecrackers if mouse.just_pressed(MouseButton::Right) && inv.raise[2] > 0.9 => throw_cracker(
			&mut commands,
			&mut inv,
			&mut noise,
			&player,
			cam,
			&mut state,
			&mut meshes,
			&mut mats,
			&net
		),
		Item::Firecrackers if click && inv.raise[2] > 0.9 => place_cracker(
			&mut commands,
			&mut inv,
			&player,
			cam,
			&mut state,
			&mut meshes,
			&mut mats
		),
		_ => {}
	}
}

fn set_off_placed(
	commands: &mut Commands,
	inv: &mut Inventory
) {
	let placed: Vec<Entity> = std::mem::take(&mut inv.placed);
	for (k, e) in placed.into_iter().enumerate() {
		commands.entity(e).insert(Lifetime {
			left: 0.25 + k as f32 * 0.5,
			grow: 0.0,
			rise: 0.0
		});
	}
}

/// The phone's shutter: photograph the file you're framing, if one's in range.
#[allow(clippy::too_many_arguments)]
fn take_photo(
	inv: &mut Inventory,
	noise: &mut MessageWriter<Noise>,
	player: &Player,
	cam: &GlobalTransform,
	archives: &mut Archives,
	cols: &Colliders,
	state: &mut crate::interact::InteractState,
	subs: &mut Subtitles,
	story: &mut Story
) {
	inv.shutter = 0.18;
	noise.write(Noise(player.pos, 3.0));
	let eye = cam.translation();
	let fwd = cam.forward().as_vec3();
	let target = archives.cabinets.iter().position(|c| {
		if c.state != FileState::Out {
			return false;
		}
		let to = c.file_pos - eye;
		let d = to.length();
		let blocked = cols.0.iter().filter_map(|b| b.ray(eye, to / d)).any(|t| t < d - 0.3);
		d < 3.2 && fwd.angle_between(to) < 0.3 && !blocked
	});
	match target {
		Some(i) => {
			archives.mark_photographed(i);
			let (n, total) = (archives.photographed(), archives.total());
			state.message = Some((format!("File photographed  ·  {n} / {total}"), 3.0));
			if n == total {
				subs.say("That's all of them. Time to go.", 3.0);
			}
		}
		None => {
			let near = archives
				.cabinets
				.iter()
				.any(|c| c.state == FileState::Out && c.file_pos.distance(eye) < 4.0);
			state.message = Some((
				if near {
					"Blurry. Get closer, and frame the file."
				} else {
					"Nothing worth keeping in that shot."
				}
				.into(),
				2.4
			));
		}
	}
	story.been_inside |= crate::story::inside_building(player.pos);
}

/// Light one and throw it (at him, if he's got your friend on the floor).
#[allow(clippy::too_many_arguments)]
fn throw_cracker(
	commands: &mut Commands,
	inv: &mut Inventory,
	noise: &mut MessageWriter<Noise>,
	player: &Player,
	cam: &GlobalTransform,
	state: &mut crate::interact::InteractState,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	net: &crate::net::Net
) {
	if inv.crackers == 0 {
		state.message = Some(("You're out of firecrackers.".into(), 2.0));
		return;
	}
	inv.crackers -= 1;
	let fwd = cam.forward().as_vec3();
	let from = cam.translation() + fwd * 0.4 + cam.right().as_vec3() * 0.15 - Vec3::Y * 0.1;
	let vel = (fwd + Vec3::Y * 0.18).normalize() * THROW_SPEED + player.vel * 0.5;
	spawn_thrown(commands, meshes, mats, from, vel, false);
	if net.ready {
		crate::net::share_throw(net.my_id, from, vel);
	}
	noise.write(Noise(player.pos, 4.0));
	state.message = Some((format!("Firecracker thrown. {} left.", inv.crackers), 2.0));
}

/// Set one down where you stand.
fn place_cracker(
	commands: &mut Commands,
	inv: &mut Inventory,
	player: &Player,
	cam: &GlobalTransform,
	state: &mut crate::interact::InteractState,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>
) {
	if inv.crackers == 0 {
		state.message = Some(("You're out of firecrackers.".into(), 2.0));
		return;
	}
	inv.crackers -= 1;
	let flat = (cam.forward().as_vec3() * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
	let at = player.pos + flat * 0.55 + Vec3::Y * 0.013;
	let root = commands
		.spawn((
			Placed,
			Transform::from_translation(at).with_rotation(Quat::from_rotation_y(player.yaw + 0.4)),
			Visibility::default()
		))
		.id();
	cracker_parts(commands, meshes, mats, root, None);
	inv.placed.push(root);
	state.message = Some((
		format!(
			"Firecracker set. {} left.  G to set them off, right-click to throw one.",
			inv.crackers
		),
		3.0
	));
}
