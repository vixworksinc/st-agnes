//! Putting the working lift into the building once the power is on: brushed-steel
//! doors and frames on every floor with a call button and a lit floor indicator, and
//! inside the car a lining, a ceiling lamp, a panel of floor buttons and an indicator.
//! The derelict doors, the jammed car doors and the service ladder are cleared away.

use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, prelude::*, render::render_resource::Extent3d, render::render_resource::TextureDimension, render::render_resource::TextureFormat};

use super::{geom::*, Landing, Mats, Shaft};
use crate::{
	interact::{Action, Interactable},
	maps::extension::{FLOORS, SH_DOOR, X0},
	story::StoryAction,
	textures::Rng,
	world::{Aabb, Colliders}
};

/// A box in car-local space the crosshair has to hit; follows the car.
#[derive(Component)]
pub struct CarBound(pub Aabb);

/// Which segments of a seven-segment digit light for a floor (a to g). The ground floor is a G.
pub fn glyph(floor: usize) -> [bool; 7] {
	let s = match floor {
		0 => "acdef",
		1 => "bc",
		2 => "abdeg",
		3 => "abcdg",
		4 => "bcfg",
		5 => "acdfg",
		6 => "acdefg",
		7 => "abc",
		8 => "abcdefg",
		_ => "g"
	};
	let mut out = [false; 7];
	for c in s.chars() {
		out[(c as u8 - b'a') as usize] = true;
	}
	out
}

/// A seven-segment digit.
pub struct Display {
	pub segs: [Entity; 7]
}

/// The segments' centres and sizes in digit space (u right, v up), digit 0.075 wide, 0.14 tall.
fn seg_layout() -> [(Vec2, Vec2); 7] {
	let (w, h, th) = (0.075, 0.14, 0.016);
	[
		(Vec2::new(0.0, h / 2.0), Vec2::new(w, th)),
		(Vec2::new(w / 2.0, h / 4.0), Vec2::new(th, h / 2.0)),
		(Vec2::new(w / 2.0, -h / 4.0), Vec2::new(th, h / 2.0)),
		(Vec2::new(0.0, -h / 2.0), Vec2::new(w, th)),
		(Vec2::new(-w / 2.0, -h / 4.0), Vec2::new(th, h / 2.0)),
		(Vec2::new(-w / 2.0, h / 4.0), Vec2::new(th, h / 2.0)),
		(Vec2::ZERO, Vec2::new(w, th))
	]
}

/// A seven-segment digit at `center` on a wall that faces along x; `right` is the direction
/// (+z or -z) the viewer sees as right; `parent` is the car root for the one inside.
#[allow(clippy::too_many_arguments)]
pub fn spawn_display(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &Mats,
	center: Vec3,
	right: Vec3,
	scale: f32,
	parent: Option<Entity>,
	shown: usize
) -> Display {
	let lit = glyph(shown);
	let mut segs = [Entity::PLACEHOLDER; 7];
	for (i, (c, size)) in seg_layout().into_iter().enumerate() {
		let pos = center + right * c.x * scale + Vec3::Y * c.y * scale;
		let e = commands
			.spawn((
				Mesh3d(meshes.add(Cuboid::new(0.006, size.y * scale, size.x * scale))),
				MeshMaterial3d(if lit[i] { mats.lit.clone() } else { mats.off.clone() }),
				Transform::from_translation(pos),
				NotShadowCaster
			))
			.id();
		if let Some(p) = parent {
			commands.entity(p).add_child(e);
		}
		segs[i] = e;
	}
	Display { segs }
}

/// A brushed-steel look: fine horizontal streaks, painted into a small texture.
fn brushed_image() -> Image {
	let (w, h) = (128usize, 256usize);
	let mut rng = Rng::new(0xB2_05_ED);
	let mut data = Vec::with_capacity(w * h * 4);
	let rows: Vec<f32> = (0..h).map(|_| rng.f()).collect();
	for y in 0..h {
		let mut run = rows[y];
		for _ in 0..w {
			run += (rng.f() - 0.5) * 0.06;
			let v = (0.56 + (rows[y] - 0.5) * 0.16 + (run - 0.5) * 0.12).clamp(0.0, 1.0);
			let b = (v * 255.0) as u8;
			data.extend_from_slice(&[b, b.saturating_add(2), b.saturating_add(5), 255]);
		}
	}
	Image::new(
		Extent3d {
			width:                 w as u32,
			height:                h as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		data,
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	)
}

pub fn make_mats(
	materials: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> Mats {
	let tex = images.add(brushed_image());
	Mats {
		steel: materials.add(StandardMaterial {
			base_color: Color::srgb(0.82, 0.83, 0.85),
			base_color_texture: Some(tex),
			metallic: 0.88,
			perceptual_roughness: 0.38,
			..default()
		}),
		plate: materials.add(StandardMaterial {
			base_color: Color::srgb(0.03, 0.03, 0.035),
			perceptual_roughness: 0.6,
			..default()
		}),
		lit:   materials.add(StandardMaterial {
			base_color: Color::srgb(1.0, 0.45, 0.08),
			emissive: LinearRgba::rgb(14.0, 4.5, 0.4),
			unlit: false,
			..default()
		}),
		off:   materials.add(StandardMaterial {
			base_color: Color::srgb(0.12, 0.05, 0.03),
			perceptual_roughness: 0.7,
			..default()
		}),
		lamp:  materials.add(StandardMaterial {
			base_color: Color::srgb(1.0, 0.93, 0.8),
			emissive: LinearRgba::rgb(7.0, 6.2, 4.6),
			..default()
		}),
		label: materials.add(StandardMaterial {
			base_color: Color::srgb(0.85, 0.85, 0.8),
			emissive: LinearRgba::rgb(0.5, 0.5, 0.45),
			..default()
		})
	}
}

/// Everything the working lift adds. Returns the pieces `drive` needs.
#[allow(clippy::too_many_arguments)]
pub fn go_live(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	cols: &mut Colliders,
	upper_junk: &[Entity],
	shaft: &Shaft
) -> super::Built {
	let mats = make_mats(materials, images);
	// The dead doors of the floors above go; the wreck at the ground floor stays as it is.
	for e in upper_junk {
		commands.entity(*e).despawn();
	}
	for i in &shaft.junk_cols {
		if cols.0[*i].min.y > crate::maps::extension::LEVEL - 0.5 {
			cols.0[*i] = gone();
		}
	}
	// The working car: a steel box of its own, from floor 1 up, above the wreck.
	let (car, car_cols, cables, hatch) = car_shell(commands, meshes, cols, &mats);
	// The hatch from inside (and from the roof): open it, climb out, drop back in.
	let hc = hatch_centre();
	let hatch_bounds = Aabb::new(
		Vec3::new(hc.x - HATCH, CAB_TOP - 0.4, hc.y - HATCH),
		Vec3::new(hc.x + HATCH, CAB_TOP + 0.5, hc.y + HATCH)
	);
	commands.spawn((
		Transform::default(),
		Interactable {
			prompt: "Push the hatch open".into(),
			bounds: hatch_bounds,
			action: Action::Story(StoryAction::Lift(super::HATCH_CODE))
		},
		CarBound(hatch_bounds),
		HatchPrompt
	));
	let steel = &mats.steel;
	let mut displays = Vec::new();
	let mut landings = Vec::new();
	let mid = DOOR_MID;
	let bx = |commands: &mut Commands, meshes: &mut Assets<Mesh>, m: &Handle<StandardMaterial>, c: Vec3, size: Vec3| {
		commands
			.spawn((
				Mesh3d(meshes.add(Cuboid::from_size(size))),
				MeshMaterial3d(m.clone()),
				Transform::from_translation(c),
				NotShadowCaster
			))
			.id()
	};
	let width = SH_DOOR.1 - SH_DOOR.0;
	for f in super::LOWEST..FLOORS {
		let y0 = floor_y(f);
		// Doors: two leaves in the wall's opening.
		let mut leaves = [Entity::PLACEHOLDER; 2];
		for (i, z) in leaf_centres().into_iter().enumerate() {
			leaves[i] = bx(
				commands,
				meshes,
				steel,
				Vec3::new(LANDING_X, y0 + 1.1, z),
				Vec3::new(0.04, 2.18, width * 0.5 - 0.006)
			);
		}
		// Frame in the hall: jambs, header, sill.
		for z in [SH_DOOR.0 - 0.07, SH_DOOR.1 + 0.07] {
			bx(
				commands,
				meshes,
				steel,
				Vec3::new(X0 + 0.015, y0 + 1.15, z),
				Vec3::new(0.04, 2.3, 0.14)
			);
		}
		bx(
			commands,
			meshes,
			steel,
			Vec3::new(X0 + 0.015, y0 + 2.25, mid),
			Vec3::new(0.04, 0.12, width + 0.28)
		);
		bx(
			commands,
			meshes,
			&mats.plate,
			Vec3::new(X0 - 0.15, y0 + 0.012, mid),
			Vec3::new(0.3, 0.024, width)
		);
		// The indicator over the door and the call button beside it.
		bx(
			commands,
			meshes,
			&mats.plate,
			Vec3::new(X0 + 0.025, y0 + 2.5, mid),
			Vec3::new(0.02, 0.24, 0.2)
		);
		displays.push(spawn_display(
			commands,
			meshes,
			&mats,
			Vec3::new(X0 + 0.04, y0 + 2.5, mid),
			Vec3::NEG_Z,
			1.0,
			None,
			0
		));
		let bz = SH_DOOR.1 + 0.4;
		bx(
			commands,
			meshes,
			steel,
			Vec3::new(X0 + 0.02, y0 + 1.15, bz),
			Vec3::new(0.03, 0.26, 0.12)
		);
		bx(
			commands,
			meshes,
			&mats.lit,
			Vec3::new(X0 + 0.04, y0 + 1.2, bz),
			Vec3::new(0.015, 0.06, 0.06)
		);
		bx(
			commands,
			meshes,
			&mats.off,
			Vec3::new(X0 + 0.04, y0 + 1.1, bz),
			Vec3::new(0.015, 0.06, 0.06)
		);
		commands.spawn((
			Transform::default(),
			Interactable {
				prompt: if f == 0 {
					"Call the lift (ground floor)".into()
				} else {
					format!("Call the lift (floor {f})")
				},
				bounds: Aabb::new(
					Vec3::new(X0, y0 + 0.95, bz - 0.14),
					Vec3::new(X0 + 0.2, y0 + 1.4, bz + 0.14)
				),
				action: Action::Story(StoryAction::Lift(f as u8))
			}
		));
		// The gate: a collider across the doorway while the doors are not wide open.
		let col = cols.0.len();
		cols.0.push(Aabb::new(
			Vec3::new(X0 - 0.3, y0, SH_DOOR.0),
			Vec3::new(X0 - 0.02, y0 + 2.2, SH_DOOR.1)
		));
		landings.push((f, Landing { leaves, col }));
	}

	// ---- the car
	let (x0, x1, z0, z1) = (CAB_X0, CAB_X1, CAB_Z0, CAB_Z1);
	let kid = |commands: &mut Commands, e: Entity| {
		commands.entity(car).add_child(e);
		e
	};
	// Lining on the three walls, a floor plate, ceiling lamps.
	let lining = [
		(
			Vec3::new(x0 + 0.046, 1.14, (z0 + z1) * 0.5),
			Vec3::new(0.012, 2.12, z1 - z0 - 0.1)
		),
		(
			Vec3::new((x0 + x1) * 0.5, 1.14, z0 + 0.046),
			Vec3::new(x1 - x0 - 0.1, 2.12, 0.012)
		),
		(
			Vec3::new((x0 + x1) * 0.5, 1.14, z1 - 0.046),
			Vec3::new(x1 - x0 - 0.1, 2.12, 0.012)
		)
	];
	for (c, s) in lining {
		let e = bx(commands, meshes, steel, c, s);
		kid(commands, e);
	}
	let e = bx(
		commands,
		meshes,
		&mats.plate,
		Vec3::new((x0 + x1) * 0.5, 0.083, (z0 + z1) * 0.5),
		Vec3::new(x1 - x0 - 0.12, 0.006, z1 - z0 - 0.12)
	);
	kid(commands, e);
	for lx in [x0 + 0.45, x1 - 0.5] {
		let e = bx(
			commands,
			meshes,
			&mats.lamp,
			Vec3::new(lx, CAB_TOP - 0.03, (z0 + z1) * 0.5),
			Vec3::new(0.4, 0.02, 1.1)
		);
		kid(commands, e);
	}
	let light = commands
		.spawn((
			PointLight {
				color: Color::srgb(1.0, 0.9, 0.72),
				intensity: 70_000.0,
				range: 7.0,
				..default()
			},
			Transform::from_xyz((x0 + x1) * 0.5, CAB_TOP - 0.3, (z0 + z1) * 0.5)
		))
		.id();
	kid(commands, light);
	// Car doors: two leaves in the car front.
	let mut car_leaves = [Entity::PLACEHOLDER; 2];
	for (i, z) in leaf_centres().into_iter().enumerate() {
		let e = bx(
			commands,
			meshes,
			steel,
			Vec3::new(CAR_LEAF_X, 1.1, z),
			Vec3::new(0.03, 2.14, width * 0.5 - 0.006)
		);
		car_leaves[i] = kid(commands, e);
	}
	// The indicator over the doors, inside.
	let e = bx(
		commands,
		meshes,
		&mats.plate,
		Vec3::new(x1 - 0.06, 2.34, mid),
		Vec3::new(0.012, 0.2, 0.18)
	);
	kid(commands, e);
	displays.push(spawn_display(
		commands,
		meshes,
		&mats,
		Vec3::new(x1 - 0.07, 2.34, mid),
		Vec3::Z,
		0.9,
		Some(car),
		0
	));
	// The panel: floor buttons in two columns (top floor at the top), open and close below.
	let px = x1 - 0.62;
	let pz = z1 - 0.046;
	let e = bx(
		commands,
		meshes,
		steel,
		Vec3::new(px, 1.36, pz - 0.006),
		Vec3::new(0.34, 0.74, 0.012)
	);
	kid(commands, e);
	let mut buttons = Vec::new();
	for f in super::LOWEST..FLOORS {
		let (row, col) = ((FLOORS - 1 - f) / 2, if f % 2 == 1 { 0 } else { 1 });
		let (bx_, by) = (px + 0.075 - col as f32 * 0.15, 1.6 - row as f32 * 0.12);
		let pos = Vec3::new(bx_, by, pz - 0.018);
		let e = commands
			.spawn((
				Mesh3d(meshes.add(Cuboid::new(0.075, 0.075, 0.016))),
				MeshMaterial3d(mats.off.clone()),
				Transform::from_translation(pos),
				NotShadowCaster
			))
			.id();
		kid(commands, e);
		// The floor's number on a light plate beside it (tiny digit).
		display_label(commands, meshes, &mats, Vec3::new(bx_, by - 0.052, pz - 0.019), f, car);
		buttons.push((e, f as u8));
		let bounds = Aabb::new(pos - Vec3::new(0.07, 0.07, 0.06), pos + Vec3::new(0.07, 0.07, 0.03));
		let i = commands
			.spawn((
				Transform::default(),
				Interactable {
					prompt: if f == 0 {
						"Ground floor".into()
					} else {
						format!("Floor {f}")
					},
					bounds,
					action: Action::Story(StoryAction::Lift(f as u8))
				},
				CarBound(bounds)
			))
			.id();
		let _ = i;
	}
	for (code, name, bxx) in [(8u8, "Open the doors", px + 0.075), (9, "Close the doors", px - 0.075)] {
		let pos = Vec3::new(bxx, 1.6 - 4.0 * 0.12 - 0.02, pz - 0.018);
		let e = commands
			.spawn((
				Mesh3d(meshes.add(Cuboid::new(0.075, 0.05, 0.016))),
				MeshMaterial3d(mats.label.clone()),
				Transform::from_translation(pos),
				NotShadowCaster
			))
			.id();
		kid(commands, e);
		let bounds = Aabb::new(pos - Vec3::new(0.07, 0.06, 0.06), pos + Vec3::new(0.07, 0.06, 0.03));
		commands.spawn((
			Transform::default(),
			Interactable {
				prompt: name.into(),
				bounds,
				action: Action::Story(StoryAction::Lift(code))
			},
			CarBound(bounds)
		));
	}
	// The gate across the car doorway.
	let gate_local = Aabb::new(
		Vec3::new(x1 - 0.12, 0.0, SH_DOOR.0),
		Vec3::new(x1 - 0.01, 2.2, SH_DOOR.1)
	);
	let gate_col = cols.0.len();
	cols.0.push(gate_local);

	super::Built {
		mats,
		car,
		car_cols,
		cables,
		hatch,
		landings,
		car_leaves,
		car_gate: (gate_col, gate_local),
		displays,
		buttons
	}
}

/// A small floor number by a button (a plain digit; the ground floor a G).
fn display_label(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &Mats,
	pos: Vec3,
	floor: usize,
	car: Entity
) {
	// Lit as a printed numeral: segments of the label material, the others left out.
	let lit = glyph(floor);
	for (i, (c, size)) in seg_layout().into_iter().enumerate() {
		if !lit[i] {
			continue;
		}
		let s = 0.3;
		// The panel faces -z (viewer's right is -x).
		let p = pos + Vec3::NEG_X * c.x * s + Vec3::Y * c.y * s;
		let e = commands
			.spawn((
				Mesh3d(meshes.add(Cuboid::new(size.x * s, size.y * s, 0.004))),
				MeshMaterial3d(mats.label.clone()),
				Transform::from_translation(p),
				NotShadowCaster
			))
			.id();
		commands.entity(car).add_child(e);
	}
}

/// The working car's shell: floor, walls either side of the doorway, header and roof, each
/// with its collider (car-local, as at the ground floor; `carry` lifts them), and two hoist
/// cables. A service hatch in the roof, shut. It starts at floor 2.
fn car_shell(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	cols: &mut Colliders,
	mats: &Mats
) -> (Entity, Vec<(usize, Aabb)>, Vec<(Entity, f32)>, (Entity, usize)) {
	let (x0, x1, z0, z1, top) = (CAB_X0 - 0.04, CAB_X1, CAB_Z0 - 0.04, CAB_Z1 + 0.04, CAB_TOP);
	let start = floor_y(super::LOWEST + 1);
	let car = commands
		.spawn((Transform::from_xyz(0.0, start, 0.0), Visibility::default()))
		.id();
	let (mx, mz, h) = ((x0 + x1) * 0.5, (z0 + z1) * 0.5, HATCH);
	let boxes = [
		// floor (thick, so a push out of it is always upward)
		(Vec3::new(x0, -0.22, z0), Vec3::new(x1, 0.08, z1)),
		// the roof, round the hatch
		(Vec3::new(x0, top, z0), Vec3::new(x1, top + 0.06, mz - h)),
		(Vec3::new(x0, top, mz + h), Vec3::new(x1, top + 0.06, z1)),
		(Vec3::new(x0, top, mz - h), Vec3::new(mx - h, top + 0.06, mz + h)),
		(Vec3::new(mx + h, top, mz - h), Vec3::new(x1, top + 0.06, mz + h)),
		// back and the two sides
		(Vec3::new(x0, 0.0, z0), Vec3::new(x0 + 0.04, top, z1)),
		(Vec3::new(x0, 0.0, z0), Vec3::new(x1, top, z0 + 0.04)),
		(Vec3::new(x0, 0.0, z1 - 0.04), Vec3::new(x1, top, z1)),
		// the front either side of the doorway, and the header
		(Vec3::new(x1 - 0.04, 0.0, z0), Vec3::new(x1, top, SH_DOOR.0)),
		(Vec3::new(x1 - 0.04, 0.0, SH_DOOR.1), Vec3::new(x1, top, z1)),
		(Vec3::new(x1 - 0.04, 2.2, SH_DOOR.0), Vec3::new(x1, top, SH_DOOR.1))
	];
	let mut car_cols = Vec::new();
	for (lo, hi) in boxes {
		let e = commands
			.spawn((
				Mesh3d(meshes.add(Cuboid::from_size(hi - lo))),
				MeshMaterial3d(mats.plate.clone()),
				Transform::from_translation((lo + hi) * 0.5)
			))
			.id();
		commands.entity(car).add_child(e);
		let local = Aabb::new(lo, hi);
		car_cols.push((cols.0.len(), local));
		cols.0.push(Aabb::new(lo + Vec3::Y * start, hi + Vec3::Y * start));
	}
	// The hatch: a lid on a hinge along its -x edge.
	let hinge = commands
		.spawn((Transform::from_xyz(mx - h, top + 0.03, mz), Visibility::default()))
		.id();
	let lid = commands
		.spawn((
			Mesh3d(meshes.add(Cuboid::new(2.0 * h, 0.04, 2.0 * h))),
			MeshMaterial3d(mats.steel.clone()),
			Transform::from_xyz(h, 0.0, 0.0)
		))
		.id();
	commands.entity(hinge).add_child(lid);
	commands.entity(car).add_child(hinge);
	let lid_local = Aabb::new(Vec3::new(mx - h, top, mz - h), Vec3::new(mx + h, top + 0.06, mz + h));
	let lid_col = cols.0.len();
	car_cols.push((lid_col, lid_local));
	cols.0.push(Aabb::new(lid_local.min + Vec3::Y * start, lid_local.max + Vec3::Y * start));
	let mut cables = Vec::new();
	let mid = Vec2::new((x0 + x1) * 0.5, (z0 + z1) * 0.5);
	for dz in [-0.45, 0.45] {
		let e = commands
			.spawn((
				Mesh3d(meshes.add(Cylinder::new(0.012, 1.0))),
				MeshMaterial3d(mats.steel.clone()),
				Transform::from_xyz(mid.x, start + top, mid.y + dz),
				NotShadowCaster
			))
			.id();
		cables.push((e, 1.0));
	}
	(car, car_cols, cables, (hinge, lid_col))
}

/// The prompt at the working car's roof hatch.
#[derive(Component)]
pub struct HatchPrompt;

/// The middle of the working car's roof hatch (x, z).
pub fn hatch_centre() -> Vec2 {
	Vec2::new((CAB_X0 - 0.04 + CAB_X1) * 0.5, (CAB_Z0 + CAB_Z1) * 0.5)
}

/// Half the width of the working car's roof hatch.
pub const HATCH: f32 = 0.34;

pub fn gone() -> Aabb {
	Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_floor_has_a_distinct_glyph() {
		let g: Vec<[bool; 7]> = (0..FLOORS).map(glyph).collect();
		for i in 0..g.len() {
			assert!(g[i].iter().any(|s| *s));
			for j in i + 1..g.len() {
				assert_ne!(g[i], g[j], "{i} and {j} look alike");
			}
		}
		assert_eq!(glyph(1), [false, true, true, false, false, false, false]);
	}
}
