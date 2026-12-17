//! The security office panel and the vents.

use super::*;

/// The security office: the panel kills the cameras; the screens flicker.
#[allow(clippy::too_many_arguments)]
pub(super) fn control(
	mut commands: Commands,
	time: Res<Time>,
	player: Res<Player>,
	mut events: EventReader<StoryAction>,
	sec: Option<ResMut<Security>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut subs: ResMut<Subtitles>,
	mut lights: Query<&mut PointLight>
) {
	// Gone for a frame while the map is rebuilt (restart).
	let Some(mut sec) = sec else { return };
	for ev in events.read() {
		let (ev, mate) = ev.split();
		if !matches!(ev, StoryAction::CamerasOff) || !sec.powered {
			continue;
		}
		sec.powered = false;
		for c in &mut sec.cams {
			c.meter = 0.0;
			c.tripped = 0.0;
		}
		let dead = sec.dead.clone();
		for e in sec.screens.clone() {
			commands.entity(e).insert(MeshMaterial3d(dead.clone()));
		}
		if let Some(p) = sec.panel.take() {
			commands.entity(p).remove::<Interactable>();
		}
		if let Some(m) = mats.get_mut(&sec.buttons) {
			m.emissive = LinearRgba::rgb(20.0, 0.5, 0.2);
		}
		if let Some(Ok(mut l)) = sec.glow.map(|g| lights.get_mut(g)) {
			l.color = Color::srgb(0.3, 0.45, 1.0);
			l.intensity = 3_000.0;
		}
		subs.say(
			if mate {
				"Someone got to the panel. The cameras are down."
			} else {
				"Every feed's dead. Cameras are down."
			},
			2.8
		);
	}
	if !sec.told_office && CONTROL_ROOM.contains(player.pos + Vec3::Y * 0.5) {
		sec.told_office = true;
		subs.say("The security office. That's every camera in the building.", 3.0);
		if sec.powered {
			subs.say("If I kill the feeds from that panel, they're blind.", 3.0);
		}
	}
	// A live picture flickers.
	if sec.powered {
		if let Some(m) = mats.get_mut(&sec.feed) {
			let k = 0.9 + ((time.elapsed_secs() * 37.0).sin() * 0.5 + 0.5) * 0.15;
			m.emissive = LinearRgba::rgb(9.0, 11.0, 9.0) * k;
		}
	}
}

/// In and out of the vents.
#[allow(clippy::too_many_arguments)]
pub(super) fn vents(
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<crate::Controls>,
	story: Res<Story>,
	vents: Option<Res<Vents>>,
	mut events: EventReader<StoryAction>,
	mut player: ResMut<Player>,
	guards: Query<&Guard>,
	mut state: ResMut<InteractState>,
	mut entered: Local<bool>
) {
	let Some(vents) = vents else { return };
	let mut just_in = false;
	for ev in events.read() {
		let StoryAction::Vent(i) = ev else { continue };
		if player.hide.is_some() || story.outcome != Outcome::Playing {
			continue;
		}
		let Some(v) = vents.0.get(*i) else { continue };
		// He saw you go in if he's got eyes on you right now and isn't far off.
		let seen = guards
			.single()
			.is_ok_and(|g| g.sees && g.pos.distance(player.pos) < 16.0);
		player.hide = Some(Hide {
			vent: *i,
			eye: v.eye,
			yaw: v.yaw,
			seen
		});
		player.pos = v.mouth;
		player.yaw = v.yaw;
		player.pitch = -0.08;
		player.crouching = true;
		just_in = true;
	}
	let Some(h) = player.hide else {
		*entered = false;
		return;
	};
	if just_in {
		*entered = true;
		return;
	}
	state.prompt = Some("Climb out".into());
	if controls.locked && !controls.frozen && keys.just_pressed(KeyCode::KeyE) && *entered {
		let v = vents.0[h.vent];
		player.hide = None;
		player.pos = v.mouth;
		player.yaw = v.yaw;
		player.vel = Vec3::ZERO;
		*entered = false;
	}
	let _ = PI;
}
