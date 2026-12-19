//! What you see from the van: the van itself, the light of the hour, the lamps.

use bevy::{
	camera::visibility::RenderLayers,
	light::{NotShadowCaster, VolumetricLight},
	pbr::{DistanceFog, FogFalloff},
	prelude::*
};

use super::{
	autos::{self, Garage},
	land::{self, Country, Lamps},
	Journey
};
use crate::{
	player::{Player, WorldCamera},
	render::sky::SkyMaterial
};

/// The van as a whole.
#[derive(Component)]
pub struct VanBody;

#[derive(Component)]
pub struct VanWheel {
	front: bool
}

#[derive(Component)]
pub struct SteeringWheel;

/// A needle: which dial.
#[derive(Component)]
pub struct Needle(usize);

#[derive(Component)]
pub struct Brakes;

#[derive(Component)]
pub struct Beam;

/// The screen in the dash: the phone's map is put on it.
#[derive(Component)]
pub struct DashScreen;

/// A lamp that goes to whichever of the road's lamps are nearest.
#[derive(Component)]
pub struct RoadLamp(usize);

#[allow(clippy::too_many_arguments)]
pub fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	garage: Option<Res<Garage>>,
	cabin: Option<Res<Fitted>>,
	j: Res<Journey>
) {
	let t = std::time::Instant::now();
	land::lay(&mut commands, &mut meshes, &mut mats, &mut images, j.here);
	let garage = match garage {
		Some(g) => g.clone(),
		None => {
			let g = autos::garage(&mut meshes, &mut mats, &mut images);
			commands.insert_resource(g.clone());
			g
		}
	};
	let fitted = match cabin {
		Some(c) => c.clone(),
		None => {
			let c = autos::cabin(&mut meshes, &mut mats, &mut images);
			let needle = mats.add(StandardMaterial { base_color: Color::srgb(0.9, 0.12, 0.05), emissive: LinearRgba::rgb(2.4, 0.22, 0.06), ..default() });
			let quad = |meshes: &mut Assets<Mesh>, s: Vec2| meshes.add(Rectangle::new(s.x, s.y));
			let f = Fitted {
				parts: c.parts,
				wheel: c.wheel,
				panel: (quad(&mut meshes, autos::PANEL.2), c.panel),
				needle: (meshes.add(Cuboid::new(0.0017, 0.050, 0.0010).mesh().build().translated_by(Vec3::Y * 0.020)), needle),
				screen: quad(&mut meshes, autos::SCREEN.2)
			};
			commands.insert_resource(f.clone());
			f
		}
	};
	let k = &garage.van;
	let part = |m: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| (super::Laid, Mesh3d(m.clone()), MeshMaterial3d(mat.clone()), t);
	commands.spawn((VanBody, Country, Transform::default(), Visibility::Inherited)).with_children(|p| {
		p.spawn(part(&k.body, &k.paints[0], default()));
		p.spawn(part(&k.under, &garage.plain, default()));
		p.spawn((part(&garage.inner.0, &garage.inner.1, default()), NotShadowCaster));
		p.spawn((part(&garage.glass.0, &garage.glass.1, default()), NotShadowCaster, OutsideOnly));
		for (i, z) in k.axles.iter().enumerate() {
			for side in 0..2 {
				let x = (k.half - 0.1125) * (side as f32 * 2.0 - 1.0);
				p.spawn((VanWheel { front: i == 0 }, part(&k.one[side], &garage.plain, Transform::from_xyz(x, k.r, *z))));
			}
		}
		p.spawn((Brakes, part(&k.brakes, &garage.stop, default()), Visibility::Hidden, NotShadowCaster));
		for (m, mat) in &fitted.parts {
			p.spawn((part(m, mat, default()), NotShadowCaster));
		}
		for (m, mat) in &fitted.wheel {
			p.spawn((SteeringWheel, NotShadowCaster, part(m, mat, Transform::from_translation(autos::HUB).with_rotation(autos::facing(autos::RAKE)))));
		}
		let (at, lean, _) = autos::PANEL;
		p.spawn((NotShadowCaster, part(&fitted.panel.0, &fitted.panel.1, Transform::from_translation(at).with_rotation(autos::facing(lean)))));
		for d in 0..2 {
			p.spawn((Needle(d), NotShadowCaster, part(&fitted.needle.0, &fitted.needle.1, default())));
		}
		let (at, lean, _) = autos::SCREEN;
		p.spawn((
			DashScreen,
			NotShadowCaster,
			Mesh3d(fitted.screen.clone()),
			MeshMaterial3d(mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(0.02, 0.03, 0.05), perceptual_roughness: 0.3, ..default() })),
			Transform::from_translation(at).with_rotation(autos::facing(lean))
		));
		for s in [-1.0f32, 1.0] {
			p.spawn((
				Beam,
				SpotLight {
					color: Color::srgb(1.0, 0.86, 0.66),
					intensity: 0.0,
					range: 120.0,
					inner_angle: 0.12,
					outer_angle: 0.52,
					shadow_maps_enabled: false,
					..default()
				},
				Transform::from_xyz(s * 0.62, 0.72, -2.45).looking_to(Vec3::new(s * 0.05, -0.055, -1.0), Vec3::Y)
			));
		}
		// The glow of the dash on the two in front.
		p.spawn((
			PointLight { color: Color::srgb(0.62, 0.8, 1.0), intensity: 700.0, range: 2.2, shadow_maps_enabled: false, ..default() },
			Transform::from_xyz(-0.2, 1.12, -0.72)
		));
	});
	for i in 0..14 {
		commands.spawn((
			RoadLamp(i),
			Country,
			PointLight { color: Color::srgb(1.0, 0.72, 0.40), intensity: 0.0, range: 42.0, shadow_maps_enabled: false, ..default() },
			Transform::from_xyz(0.0, -500.0, 0.0)
		));
	}
	info!("van on the road in {:.1}s", t.elapsed().as_secs_f32());
}

/// Glass that's only there from outside.
#[derive(Component)]
pub struct OutsideOnly;

#[derive(Resource, Clone)]
pub struct Fitted {
	parts:  Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
	wheel:  Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
	panel:  (Handle<Mesh>, Handle<StandardMaterial>),
	needle: (Handle<Mesh>, Handle<StandardMaterial>),
	screen: Handle<Mesh>
}

type Moving<'a> = (Option<&'a VanBody>, Option<&'a VanWheel>, Option<&'a SteeringWheel>, Option<&'a Needle>);

pub fn show(
	j: Res<Journey>,
	mut parts: Query<(&mut Transform, Moving), Or<(With<VanBody>, With<VanWheel>, With<SteeringWheel>, With<Needle>)>>,
	mut lit: Query<(&mut Visibility, Has<Brakes>), Or<(With<Brakes>, With<OutsideOnly>)>>
) {
	let v = &j.van;
	for (mut t, (body, wheel, rim, needle)) in &mut parts {
		if body.is_some() {
			t.translation = j.local(v.at, v.y + v.heave.x);
			t.rotation = v.turn();
		} else if let Some(w) = wheel {
			let steer = if w.front { Quat::from_rotation_y(-v.steer) } else { Quat::IDENTITY };
			t.rotation = steer * Quat::from_rotation_x(-v.rolled);
		} else if rim.is_some() {
			t.rotation = autos::facing(autos::RAKE) * Quat::from_rotation_z(-v.steer * super::cabin::LOCK);
		} else if let Some(Needle(d)) = needle {
			let (at, lean, _) = autos::PANEL;
			let share = if *d == 0 { v.speed() * 2.237 / 120.0 } else { v.rpm / 8_000.0 };
			let q = autos::facing(lean);
			let (x, _) = autos::DIALS[*d];
			t.translation = at + q * Vec3::new(x, 0.0, 0.003);
			t.rotation = q * Quat::from_rotation_z(-autos::dial_angle(share));
		}
	}
	for (mut vis, brakes) in &mut lit {
		let on = if brakes { v.stop > 0.05 } else { !j.aboard };
		vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
	}
}

/// The hour's light. (The storm's own is put by while you're on the road.)
#[allow(clippy::too_many_arguments)]
pub fn light(
	j: Res<Journey>,
	storm: Res<crate::render::storm::Storm>,
	title: Res<crate::title::Title>,
	mut suns: Query<(&mut DirectionalLight, &mut Transform), With<VolumetricLight>>,
	mut cam: Query<(&mut DistanceFog, Option<&mut bevy::post_process::dof::DepthOfField>), With<WorldCamera>>,
	mut ambient: ResMut<GlobalAmbientLight>,
	mut skies: ResMut<Assets<SkyMaterial>>,
	mut beams: Query<&mut SpotLight, With<Beam>>,
	mut moon: Local<Option<(Quat, Color)>>,
	mut air: Local<(Option<DistanceFog>, bool)>
) {
	// The level's own air, to give back when you get there.
	for (f, _) in &mut cam {
		if f.is_added() {
			air.0 = Some(f.clone());
		}
	}
	let away = super::away() && !title.on;
	let d = if away { j.day() } else { 0.0 };
	let low = Vec3::new(0.50, 0.17 + 0.13 * d, 0.84).normalize();
	for (_, m) in skies.iter_mut() {
		m.params.dusk = Vec4::new(d, low.x, low.y, low.z);
	}
	for mut b in &mut beams {
		// (They'd shine straight through a building's walls: off, once you're out.)
		b.intensity = if title.on || !j.aboard { 0.0 } else { 3.0e7 };
	}
	for (mut s, mut t) in &mut suns {
		let (turn, color) = *moon.get_or_insert((t.rotation, s.color));
		if away && d > 0.01 {
			t.rotation = Transform::IDENTITY.looking_to(-low, Vec3::Y).rotation;
			s.color = Color::srgb(1.0, 0.60 + 0.12 * d, 0.34 + 0.12 * d);
			s.illuminance = 15_500.0 * d.powf(1.6) + 20.0;
		} else if t.rotation != turn {
			t.rotation = turn;
			s.color = color;
		}
	}
	let was = std::mem::replace(&mut air.1, away);
	if !away {
		for (mut f, dof) in &mut cam {
			if let (true, false, Some(a)) = (was, title.on, &air.0) {
				*f = a.clone();
			}
			if let Some(mut o) = dof {
				if o.max_circle_of_confusion_diameter < 48.0 {
					o.max_circle_of_confusion_diameter = 48.0;
				}
			}
		}
		return;
	}
	// At night there's a little more to see by than in the woods: the cloud holds the town's glow.
	ambient.brightness = 1.4 + 1_500.0 * d.powf(1.6) + 40.0 * d;
	ambient.color = Color::srgb(0.62, 0.70, 0.95);
	let l = storm.flash * (1.0 - d);
	let k = d * d;
	for (mut f, dof) in &mut cam {
		if let Some(mut o) = dof {
			o.max_circle_of_confusion_diameter = if j.aboard { 2.5 } else { 48.0 };
		}
		f.color = Color::linear_rgb(0.0022 + 0.21 * k + 0.02 * l, 0.0027 + 0.165 * k + 0.024 * l, 0.0038 + 0.175 * k + 0.035 * l);
		f.falloff = FogFalloff::Exponential { density: 0.0030 - 0.0023 * d };
	}
}

/// While the building's miles off there's no need to draw it.
pub fn hush(
	mut commands: Commands,
	j: Res<Journey>,
	title: Res<crate::title::Title>,
	mut level: Query<(Entity, &mut Visibility), (Or<(With<Mesh3d>, With<PointLight>, With<SpotLight>, With<WorldAssetRoot>, With<Children>)>, Without<ChildOf>, Without<Country>, Without<WorldCamera>, Without<Camera>, Without<Node>, Without<crate::render::sky::SkyDome>)>,
	hidden: Query<Entity, With<Hushed>>,
	mut was: Local<bool>
) {
	let far = super::away() && !title.on && j.van.at.distance(j.here.at()) > 420.0;
	if far {
		// (Things the level puts up meanwhile go too.)
		for (e, mut v) in &mut level {
			if *v != Visibility::Hidden {
				commands.entity(e).insert(Hushed(*v));
				*v = Visibility::Hidden;
			}
		}
		*was = true;
	} else if *was {
		*was = false;
		for e in &hidden {
			commands.entity(e).queue(|mut e: EntityWorldMut| {
				if let Some(Hushed(v)) = e.take::<Hushed>() {
					e.insert(v);
				}
			});
		}
	}
}

/// Hidden for the drive; how it was before.
#[derive(Component)]
pub struct Hushed(Visibility);

pub fn lamps(
	player: Res<Player>,
	lamps: Option<Res<Lamps>>,
	mut pool: Query<(&RoadLamp, &mut PointLight, &mut Transform)>
) {
	let Some(lamps) = lamps else { return };
	let mut near: Vec<(f32, Vec3)> = lamps.0.iter().map(|l| (l.distance(player.pos), *l)).filter(|l| l.0 < 260.0 && (super::away() || !crate::story::inside_building(player.pos))).collect();
	near.sort_by(|a, b| a.0.total_cmp(&b.0));
	for (RoadLamp(i), mut l, mut t) in &mut pool {
		match near.get(*i) {
			Some((d, at)) => {
				t.translation = *at - Vec3::Y * 0.3;
				// (The furthest one comes up from nothing, so none of them pops.)
				let last = near.get(14).map_or(260.0, |n| n.0);
				l.intensity = 2.6e6 * ((last - d) / 25.0).clamp(0.0, 1.0);
			}
			None => l.intensity = 0.0
		}
	}
}
