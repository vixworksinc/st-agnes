//! The leak's valves and the steam itself.

use super::*;
use crate::player::WorldCamera;

pub(super) fn valves(
	mut events: MessageReader<StoryAction>,
	mut b: ResMut<Burst>,
	mut q: Query<&mut Transform>,
	mut noise: MessageWriter<Noise>,
	mut subs: ResMut<crate::story::Subtitles>,
	mut commands: Commands
) {
	for ev in events.read() {
		let StoryAction::Valve(i) = *ev else { continue };
		let Some(l) = b.active.as_mut() else { continue };
		let (e, turns) = l.valves[i];
		if turns >= TURNS {
			subs.say("That one's shut. The other one.", 2.0);
			continue;
		}
		l.valves[i].1 += 1;
		let turns = turns + 1;
		if let Ok(mut t) = q.get_mut(e) {
			t.rotate_local_y(1.2);
		}
		// A rusty squeal of metal.
		noise.write(Noise(l.at, 0.32));
		if l.valves.iter().all(|(_, n)| *n >= TURNS) {
			subs.say("There... it's shut. Hope nobody heard that.", 3.0);
			for (e, _) in l.valves {
				commands.entity(e).remove::<Interactable>();
			}
			b.active = None;
			b.cooldown = 75.0;
		} else if turns == 1 && l.valves.iter().filter(|(_, n)| *n > 0).count() == 1 {
			subs.say("Come on, come on...", 1.6);
		}
	}
}

/// The steam itself: puffs blown out of the break, swelling, rising, thinning.
#[allow(clippy::too_many_arguments)]
pub(super) fn steam(
	mut commands: Commands,
	time: Res<Time>,
	mut b: ResMut<Burst>,
	kit: Option<Res<SteamKit>>,
	mut puffs: Query<(Entity, &mut Transform, &mut Puff, &mut MeshMaterial3d<StandardMaterial>)>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	mut noise: MessageWriter<Noise>,
	mut rng: Local<Option<Rng>>
) {
	let dt = time.delta_secs();
	let rng = rng.get_or_insert_with(|| Rng::new(77));
	let Some(kit) = kit else { return };
	let facing = cam.single().map(|c| c.rotation()).unwrap_or(Quat::IDENTITY);
	if let Some(l) = b.active.as_mut() {
		l.t += dt;
		// Less pressure with every turn of the valves.
		let shut = l.valves.iter().map(|(_, n)| *n as f32).sum::<f32>() / (TURNS * 2) as f32;
		let rate = 40.0 * (1.0 - shut * 0.8) * if l.t < 1.5 { 2.0 } else { 1.0 };
		l.puffs += rate * dt;
		if std::env::var("NOPUFF").is_ok() {
			l.puffs = 0.0;
		}
		while l.puffs >= 1.0 {
			l.puffs -= 1.0;
			let spread = Vec3::new(rng.range(-0.6, 0.6), rng.range(-0.25, 0.5), 0.0);
			let speed = rng.range(2.5, 5.0) * (1.0 - shut * 0.6);
			commands.spawn((
				Mesh3d(kit.mesh.clone()),
				MeshMaterial3d(kit.mats[0].clone()),
				Transform::from_translation(l.at).with_scale(Vec3::splat(0.12)),
				Puff {
					vel:  (l.out + spread).normalize() * speed,
					age:  0.0,
					life: rng.range(1.2, 2.4)
				},
				bevy::light::NotShadowCaster
			));
		}
		// The roar carries: every few seconds, it's still drawing him.
		l.hiss -= dt;
		if l.hiss <= 0.0 {
			l.hiss = 5.0;
			if l.t > 1.0 {
				noise.write(Noise(l.at, 27.5));
			}
		}
	}
	for (e, mut t, mut p, mut m) in &mut puffs {
		p.age += dt;
		if p.age >= p.life {
			commands.entity(e).despawn();
			continue;
		}
		let f = p.age / p.life;
		p.vel *= (-dt * 2.2).exp();
		p.vel.y += dt * 0.9;
		t.translation += p.vel * dt;
		t.rotation = facing;
		t.scale = Vec3::splat(0.3 + f * 2.2);
		let stage = ((f * kit.mats.len() as f32) as usize).min(kit.mats.len() - 1);
		if m.0 != kit.mats[stage] {
			m.0 = kit.mats[stage].clone();
		}
	}
}
