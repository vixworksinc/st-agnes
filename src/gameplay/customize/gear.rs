//! What is worn on the torso, hands and feet, and the sticker and badges: built in
//! each anchor's own space (the torso as a capsule of radius 0.19 facing -Z, the
//! hand a small box, the foot centred under the ankle with its toes toward -Z).

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use super::{
	figure::{Ctx, Outfit},
	schema::*
};
use crate::characters::lathe;

pub fn dress_chest(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	jacket(c, root, look, o);
	shirt_and_trousers(c, root, look, o);
	backpack(c, root, look, o);
	neckwear(c, root, look, o);
	badges(c, root, look, o);
	tears(c, root, look, o);
}

fn jacket(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	let (p, s) = (o.p(Slot::Jacket), o.s(Slot::Jacket));
	match look.style(Slot::Jacket) {
		1 => {
			c.cube(root, &s, [0.0, 0.0, -0.192], [0.012, 0.62, 0.01]);
			c.cyl(root, &p, [0.0, 0.33, 0.0], 0.085, 0.05);
		}
		2 => {
			c.cube(root, &s, [0.0, -0.1, -0.188], [0.26, 0.12, 0.02]);
			for x in [-0.03, 0.03] {
				c.cube(root, &s, [x, 0.17, -0.19], [0.006, 0.12, 0.006]);
			}
		}
		3 => {
			c.cyl(root, &s, [0.0, 0.32, 0.0], 0.1, 0.06);
			for x in [-0.11, 0.11] {
				c.cube(root, &s, [x, -0.1, -0.188], [0.1, 0.12, 0.02]);
			}
			c.cyl(root, &p, [0.0, -0.3, 0.0], 0.2, 0.06);
		}
		4 => {
			for x in [-0.11, 0.11] {
				c.cube(root, &s, [x, -0.1, -0.188], [0.1, 0.1, 0.02]);
			}
			c.cyl(root, &s, [0.0, -0.18, 0.0], 0.195, 0.035);
			c.cyl(root, &p, [0.0, 0.33, 0.0], 0.09, 0.05);
		}
		5 => {
			for y in [0.1, -0.12] {
				c.cyl(root, &s, [0.0, y, 0.0], 0.195, 0.03);
			}
			c.cube(root, &s, [0.0, 0.0, -0.19], [0.2, 0.16, 0.012]);
			c.cyl(root, &p, [0.0, 0.33, 0.0], 0.09, 0.06);
		}
		6 => {
			c.cyl(root, &s, [0.0, -0.3, 0.0], 0.19, 0.06);
			c.cyl(root, &s, [0.0, 0.33, 0.0], 0.09, 0.05);
			c.cube(root, &s, [0.0, 0.0, -0.192], [0.012, 0.6, 0.01]);
		}
		7 => {
			let mesh = c.add_mesh(lathe(
				&[
					(-0.38, 0.33, 0.3, 0.0),
					(-0.12, 0.3, 0.27, 0.0),
					(0.14, 0.25, 0.22, 0.0),
					(0.3, 0.13, 0.11, 0.0)
				],
				24
			));
			c.put(root, mesh, &p, Transform::default());
			c.cyl(root, &s, [0.0, 0.33, 0.0], 0.1, 0.05);
		}
		_ => {}
	}
}

fn shirt_and_trousers(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	if look.style(Slot::Jacket) == 0 {
		let s = o.s(Slot::Shirt);
		match look.style(Slot::Shirt) {
			3 => {
				for x in [-0.12, -0.04, 0.04, 0.12] {
					c.cube(root, &s, [x, 0.0, -0.188], [0.014, 0.62, 0.01]);
				}
			}
			6 => {
				c.cube(root, &s, [0.08, 0.05, -0.19], [0.07, 0.07, 0.01]);
			}
			_ => {}
		}
	}
	if look.style(Slot::Trousers) == 4 {
		let p = o.p(Slot::Trousers);
		c.cube(root, &p, [0.0, -0.02, -0.19], [0.26, 0.3, 0.02]);
		for x in [-0.1, 0.1] {
			c.cube(root, &p, [x, 0.18, -0.05], [0.04, 0.02, 0.28]);
		}
	}
	if look.style(Slot::Trousers) == 2 {
		for x in [-0.2, 0.2] {
			c.cube(root, &o.s(Slot::Trousers), [x, -0.36, -0.02], [0.03, 0.12, 0.1]);
		}
	}
}

fn backpack(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	let (p, s) = (o.p(Slot::Backpack), o.s(Slot::Backpack));
	let straps = |c: &mut Ctx| {
		for x in [-0.11, 0.11] {
			c.cube(root, &s, [x, 0.2, -0.19], [0.035, 0.32, 0.012]);
		}
	};
	match look.style(Slot::Backpack) {
		1 => {
			c.cube(root, &p, [0.0, 0.05, 0.3], [0.3, 0.42, 0.18]);
			c.cube(root, &s, [0.0, -0.06, 0.4], [0.22, 0.18, 0.05]);
			straps(c);
		}
		2 => {
			c.cube(root, &p, [0.0, 0.08, 0.34], [0.34, 0.52, 0.26]);
			c.cyl_r(
				root,
				&s,
				[0.0, 0.38, 0.36],
				0.08,
				0.36,
				Quat::from_rotation_z(FRAC_PI_2)
			);
			c.cube(root, &s, [0.0, -0.1, 0.48], [0.24, 0.2, 0.06]);
			straps(c);
		}
		3 => {
			c.cube(root, &p, [-0.27, -0.3, 0.05], [0.3, 0.22, 0.16]);
			c.cube_r(
				root,
				&s,
				[0.0, 0.0, -0.195],
				[0.035, 0.85, 0.012],
				Quat::from_rotation_z(0.55)
			);
		}
		4 => {
			c.cube(root, &p, [0.0, -0.1, 0.32], [0.3, 0.24, 0.2]);
			c.cyl_r(
				root,
				&s,
				[0.0, -0.1, 0.43],
				0.06,
				0.02,
				Quat::from_rotation_x(FRAC_PI_2)
			);
			straps(c);
		}
		5 => {
			c.cube_r(
				root,
				&s,
				[0.0, 0.0, -0.195],
				[0.04, 0.85, 0.012],
				Quat::from_rotation_z(-0.55)
			);
			c.cube(root, &p, [0.1, -0.12, 0.3], [0.24, 0.26, 0.1]);
		}
		_ => {}
	}
}

fn neckwear(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	let b = o.p(Slot::Bandana);
	match look.style(Slot::Bandana) {
		1 => {
			c.cyl(root, &b, [0.0, 0.36, 0.0], 0.085, 0.07);
		}
		3 => {
			c.cyl(root, &b, [0.0, 0.35, 0.0], 0.11, 0.09);
			c.cube(root, &b, [0.06, 0.2, -0.195], [0.07, 0.3, 0.02]);
		}
		_ => {}
	}
	if look.has(Accessory::Necklace) {
		let ring = c.add_mesh(Torus::new(0.082, 0.09).into());
		c.put(root, ring, &o.gold, Transform::from_xyz(0.0, 0.31, -0.03));
	}
	if look.has(Accessory::DogTags) {
		let ring = c.add_mesh(Torus::new(0.088, 0.096).into());
		c.put(root, ring, &o.metal, Transform::from_xyz(0.0, 0.31, -0.02));
		c.cube(root, &o.metal, [0.0, 0.17, -0.19], [0.04, 0.06, 0.006]);
		c.cube(root, &o.metal, [0.01, 0.12, -0.192], [0.04, 0.06, 0.006]);
	}
}

fn badges(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	if look.has(Accessory::Lanyard) {
		let blue = c.solid([0.1, 0.25, 0.55], 0.7, 0.0);
		for sgn in [-1.0f32, 1.0] {
			c.cube_r(
				root,
				&blue,
				[0.06 * sgn, 0.2, -0.19],
				[0.014, 0.3, 0.008],
				Quat::from_rotation_z(-0.3 * sgn)
			);
		}
		c.cube(root, &o.white, [0.0, 0.0, -0.195], [0.09, 0.12, 0.008]);
	}
	let g = &look.gear;
	if g.patch == 0 {
		return;
	}
	let col = c.solid(g.patch_color, 0.8, 0.0);
	let at = [0.1, 0.17, -0.194];
	let flat = Quat::from_rotation_x(FRAC_PI_2);
	c.cyl_r(root, &col, at, 0.05, 0.008, flat);
	let z = at[2] - 0.006;
	match g.patch {
		1 => {
			c.ball(root, &o.white, [at[0], at[1] + 0.006, z], [0.028, 0.026, 0.004]);
			for dx in [-0.011, 0.011] {
				c.ball(
					root,
					&o.dark,
					[at[0] + dx, at[1] + 0.008, z - 0.003],
					[0.008, 0.009, 0.003]
				);
			}
		}
		2 => {
			c.cube_r(
				root,
				&o.white,
				[at[0], at[1], z],
				[0.012, 0.07, 0.004],
				Quat::from_rotation_z(0.5)
			);
		}
		3 => {
			c.ball(root, &o.white, [at[0], at[1], z], [0.03, 0.02, 0.004]);
			c.ball(root, &o.dark, [at[0], at[1], z - 0.003], [0.012, 0.012, 0.003]);
		}
		4 => {
			c.ball(root, &o.white, [at[0], at[1], z], [0.03, 0.03, 0.004]);
			c.ball(
				root,
				&col,
				[at[0] + 0.014, at[1] + 0.004, z - 0.003],
				[0.026, 0.026, 0.004]
			);
		}
		5 => {
			c.cube(root, &o.white, [at[0], at[1], z], [0.016, 0.07, 0.004]);
			c.cube(root, &o.white, [at[0], at[1] + 0.008, z], [0.07, 0.016, 0.004]);
		}
		6 => {
			c.ball(root, &o.gold, [at[0], at[1], z], [0.034, 0.034, 0.004]);
			for dx in [-0.011, 0.011] {
				c.ball(
					root,
					&o.dark,
					[at[0] + dx, at[1] + 0.008, z - 0.003],
					[0.005, 0.006, 0.003]
				);
			}
			c.cube(root, &o.dark, [at[0], at[1] - 0.012, z - 0.003], [0.02, 0.004, 0.003]);
		}
		_ => {
			c.cube_r(
				root,
				&o.white,
				[at[0], at[1], z],
				[0.012, 0.09, 0.004],
				Quat::from_rotation_z(PI / 4.0)
			);
			c.cube_r(
				root,
				&o.white,
				[at[0], at[1], z],
				[0.012, 0.09, 0.004],
				Quat::from_rotation_z(-PI / 4.0)
			);
		}
	}
}

/// Tears and stains on the main garment, more the more worn it is.
fn tears(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	let slot = if look.style(Slot::Jacket) != 0 {
		Slot::Jacket
	} else {
		Slot::Shirt
	};
	let wear = look.piece(slot).wear;
	let n = ((wear - 0.3).max(0.0) * 8.0) as usize;
	let spots = [
		[-0.1, -0.1],
		[0.12, 0.05],
		[-0.05, 0.12],
		[0.08, -0.2],
		[-0.13, 0.0],
		[0.0, -0.05]
	];
	for p in spots.into_iter().take(n) {
		c.ball(root, &o.dark, [p[0], p[1], -0.187], [0.025, 0.012, 0.004]);
	}
	if look.skin.blood > 0.3 {
		c.ball(
			root,
			&o.blood,
			[0.05, 0.02, -0.19],
			[0.05 * look.skin.blood, 0.04 * look.skin.blood, 0.004]
		);
	}
}

pub fn dress_hand(
	c: &mut Ctx,
	root: Entity,
	right: bool,
	look: &Appearance,
	o: &Outfit
) {
	let (p, s) = (o.p(Slot::Gloves), o.s(Slot::Gloves));
	let ring_rot = Quat::from_rotation_x(FRAC_PI_2);
	match look.style(Slot::Gloves) {
		1 | 2 => {
			c.cyl_r(root, &p, [0.0, 0.0, 0.05], 0.036, 0.06, ring_rot);
		}
		4 => {
			c.cyl_r(root, &p, [0.0, 0.0, 0.07], 0.04, 0.12, ring_rot);
		}
		3 => {
			c.cyl_r(root, &s, [0.0, 0.0, 0.05], 0.034, 0.04, ring_rot);
			c.cube(root, &p, [0.0, 0.0, -0.01], [0.054, 0.06, 0.09]);
		}
		5 => {
			c.ball(root, &p, [0.0, 0.0, -0.01], [0.04, 0.06, 0.06]);
			c.cyl_r(root, &p, [0.0, 0.0, 0.05], 0.04, 0.06, ring_rot);
		}
		_ => {}
	}
	if !right && look.has(Accessory::Watch) {
		c.cyl_r(root, &o.metal, [0.0, 0.0, 0.056], 0.035, 0.02, ring_rot);
		c.cube(root, &o.dark, [0.0, 0.034, 0.056], [0.022, 0.008, 0.022]);
	}
	if right && look.has(Accessory::Wristband) {
		let band = c.solid([0.7, 0.1, 0.1], 0.8, 0.0);
		c.cyl_r(root, &band, [0.0, 0.0, 0.058], 0.036, 0.025, ring_rot);
	}
	if right && look.has(Accessory::Ring) {
		c.cyl_r(
			root,
			&o.gold,
			[0.0, 0.0, -0.04],
			0.027,
			0.006,
			Quat::from_rotation_x(0.0)
		);
	}
}

pub fn dress_foot(
	c: &mut Ctx,
	root: Entity,
	_right: bool,
	look: &Appearance,
	o: &Outfit
) {
	let (p, s) = (o.p(Slot::Shoes), o.s(Slot::Shoes));
	let style = look.style(Slot::Shoes);
	if style == 0 {
		return;
	}
	let sole_h = if style == 3 { 0.034 } else { 0.022 };
	c.cube(root, &s, [0.0, -0.05, -0.01], [0.11, sole_h, 0.32]);
	let shaft = match style {
		2 => 0.15,
		3 => 0.17,
		4 => 0.32,
		6 => 0.1,
		_ => 0.0
	};
	if shaft > 0.0 {
		c.cyl(root, &p, [0.0, -0.01 + shaft * 0.5, 0.075], 0.062, shaft);
	}
	if style == 1 || style == 6 {
		c.ball(root, &o.white, [0.0, -0.01, -0.12], [0.05, 0.035, 0.06]);
	}
	if style == 5 {
		c.cube(root, &s, [0.0, 0.0, 0.0], [0.09, 0.012, 0.06]);
	}
	if style == 3 || style == 6 {
		for z in [-0.07, -0.03, 0.01] {
			c.cube(root, &o.white, [0.0, 0.035, z], [0.06, 0.004, 0.006]);
		}
	}
}
