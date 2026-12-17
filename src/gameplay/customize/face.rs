//! The head: facial features sized by the face sliders, hair and facial hair, marks
//! on the skin, and everything worn on the head. Built in the head's own space, a
//! sphere of radius 0.105 facing -Z, which the head anchor stretches to its shape.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use super::{
	figure::{Ctx, Outfit},
	schema::*
};
use crate::characters::lathe;

const R: f32 = 0.105;

/// A hemispherical shell (open underneath) of radius `r`, `squash` tall.
fn dome(
	c: &mut Ctx,
	r: f32,
	squash: f32
) -> Handle<Mesh> {
	let mut prof = Vec::new();
	for k in 0..=7 {
		let a = k as f32 / 7.0 * FRAC_PI_2;
		prof.push((r * squash * a.sin(), r * a.cos(), r * a.cos(), 0.0));
	}
	c.add_mesh(lathe(&prof, 24))
}

pub fn dress_head(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	features(c, root, look, o);
	marks(c, root, look, o);
	hair(c, root, look, o);
	facial_hair(c, root, look, o);
	headwear(c, root, look, o);
	mask_and_glasses(c, root, look, o);
}

fn features(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	let f = &look.face;
	for sgn in [-1.0f32, 1.0] {
		let x = 0.04 * f.eye_spacing * sgn;
		let e = 0.015 * f.eye_size;
		c.ball(root, &o.white, [x, 0.012, -0.093], [e * 1.2, e, e * 0.8]);
		c.ball(root, &o.iris, [x, 0.012, -0.0995], [e * 0.62, e * 0.62, e * 0.3]);
		c.ball(root, &o.dark, [x, 0.012, -0.102], [e * 0.3, e * 0.3, e * 0.2]);
		// Brows.
		let by = 0.036 * f.brow_height + 0.004 * f.eye_size;
		let bs = [0.034, 0.005 * f.brow_weight, 0.008 * f.brow_weight.sqrt()];
		c.cube_r(root, &o.hair, [x, by, -0.095], bs, Quat::from_rotation_z(-0.12 * sgn));
		// Ears.
		let ear = 0.02 * f.ear_size;
		c.ball(
			root,
			&o.skin,
			[0.1 * sgn, -0.004, 0.006],
			[ear * 0.45, ear * 1.25, ear * 0.9]
		);
	}
	// Nose: grows forward and down, as far as the slider goes.
	let s = f.nose_size;
	let (sx, sy, sz) = (0.014 * f.nose_width * s.sqrt(), 0.019 * s, 0.021 * s);
	c.ball(
		root,
		&o.skin,
		[0.0, -0.014 - 0.2 * sy * 0.3, -0.097 - sz * 0.55],
		[sx, sy, sz]
	);
	// Mouth and lips.
	let w = 0.026 * f.mouth_width;
	c.cube(root, &o.lip, [0.0, -0.047, -0.0955], [w * 2.0, 0.009 * f.lips, 0.012]);
	c.cube(root, &o.dark, [0.0, -0.0485, -0.0975], [w * 1.9, 0.0025, 0.008]);
	// Jaw and chin.
	c.ball(
		root,
		&o.skin,
		[0.0, -0.078 * f.jaw_length, -0.05],
		[0.046 * f.jaw_width, 0.03 * f.chin, 0.044]
	);
}

fn marks(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	let s = &look.skin;
	let n = (s.scars * 4.0).ceil() as usize;
	let spots = [
		([-0.05, 0.01, -0.099], 0.7),
		([0.03, 0.045, -0.098], -0.5),
		([0.06, -0.03, -0.088], 0.2),
		([-0.03, -0.06, -0.09], -0.9)
	];
	for (p, rot) in spots.into_iter().take(n) {
		c.cube_r(root, &o.scar, p, [0.03, 0.0035, 0.004], Quat::from_rotation_z(rot));
	}
	let b = (s.blood * 4.0).ceil() as usize;
	for (p, r) in [
		([0.025, -0.03, -0.1], 0.012),
		([-0.07, 0.03, -0.075], 0.015),
		([0.0, 0.07, -0.08], 0.01),
		([0.06, 0.02, -0.085], 0.011)
	]
	.into_iter()
	.take(b)
	{
		c.ball(root, &o.blood, p, [r * (1.0 + s.blood), r, r * 0.4]);
	}
	if look.has(Accessory::Plaster) {
		c.cube(root, &o.white, [-0.06, -0.02, -0.083], [0.03, 0.02, 0.006]);
	}
	if look.has(Accessory::Earring) {
		c.ball(
			root,
			&o.gold,
			[0.1, -0.03 * look.face.ear_size, 0.006],
			[0.006, 0.006, 0.006]
		);
	}
}

fn cap(
	c: &mut Ctx,
	root: Entity,
	m: &Handle<StandardMaterial>,
	radius: f32,
	squash: f32,
	lift: f32,
	tilt: f32
) -> Entity {
	let mesh = dome(c, radius, squash);
	c.put(
		root,
		mesh,
		m,
		Transform::from_xyz(0.0, lift, 0.004).with_rotation(Quat::from_rotation_x(tilt))
	)
}

fn hair(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	let h = &look.hair;
	let len = h.length;
	let m = &o.hair;
	match h.style {
		1 => {
			cap(c, root, m, R + 0.003, 0.95, 0.034, 0.3);
		}
		2 => {
			cap(c, root, m, R + 0.006 + 0.004 * len, 1.0, 0.03, 0.34);
		}
		3 => {
			cap(c, root, m, R + 0.006, 1.0, 0.03, 0.3);
			c.ball(root, m, [-0.04, 0.085, -0.04], [0.06, 0.03, 0.06 * len]);
		}
		4 => {
			cap(c, root, m, R + 0.006, 1.0, 0.03, 0.34);
			for (i, p) in [
				[0.04, 0.1, -0.03],
				[-0.05, 0.095, 0.0],
				[0.0, 0.11, 0.04],
				[0.06, 0.085, 0.03],
				[-0.03, 0.105, -0.05]
			]
			.into_iter()
			.enumerate()
			{
				c.ball(root, m, p, [0.03 * len, 0.025, 0.03 * len + 0.004 * i as f32]);
			}
		}
		5 => {
			cap(c, root, m, R + 0.008, 1.0, 0.03, 0.4);
			let drop = 0.2 * len;
			c.cube(
				root,
				m,
				[0.0, -0.02 - drop * 0.5 + 0.06, 0.082],
				[0.2, drop + 0.06, 0.04]
			);
			for sgn in [-1.0f32, 1.0] {
				c.cube(
					root,
					m,
					[0.098 * sgn, 0.0 - drop * 0.35 + 0.04, 0.02],
					[0.03, drop * 0.8 + 0.08, 0.12]
				);
			}
		}
		6 => {
			cap(c, root, m, R + 0.006, 1.0, 0.03, 0.4);
			c.ball(root, m, [0.0, 0.03, 0.115], [0.03, 0.03, 0.03]);
			c.cyl(root, m, [0.0, -0.05 * len, 0.13], 0.022, 0.2 * len);
		}
		7 => {
			cap(c, root, m, R + 0.006, 1.0, 0.03, 0.3);
			c.ball(root, m, [0.0, 0.12, 0.02], [0.045 * len, 0.04 * len, 0.045 * len]);
		}
		8 => {
			for i in 0..6 {
				let t = i as f32 / 5.0;
				let a = -0.5 + t * 2.2;
				c.ball(
					root,
					m,
					[0.0, a.sin() * 0.11 + 0.01, -a.cos() * 0.11],
					[0.014, 0.03 * len, 0.03]
				);
			}
		}
		9 => {
			cap(c, root, m, R + 0.004, 0.9, 0.028, 0.34);
			for k in 0..14 {
				let a = k as f32 / 14.0 * PI * 2.0;
				let y = 0.05 + 0.04 * (k % 3) as f32 * 0.5;
				c.ball(
					root,
					m,
					[a.cos() * 0.09, y + 0.02, a.sin() * 0.09 + 0.01],
					[0.032 * len, 0.03 * len, 0.032 * len]
				);
			}
			c.ball(root, m, [0.0, 0.115, 0.0], [0.05 * len, 0.03, 0.05 * len]);
		}
		_ => {}
	}
}

fn facial_hair(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	let m = &o.hair;
	match look.hair.facial {
		1 => {
			c.ball(root, m, [0.0, -0.065, -0.062], [0.05, 0.034, 0.045]);
		}
		2 => {
			c.cube(root, m, [0.0, -0.034, -0.1], [0.06, 0.012, 0.012]);
		}
		3 => {
			c.cube(root, m, [0.0, -0.034, -0.1], [0.05, 0.01, 0.012]);
			c.ball(root, m, [0.0, -0.075, -0.09], [0.018, 0.026, 0.014]);
		}
		4 => {
			c.ball(root, m, [0.0, -0.07, -0.058], [0.062, 0.05, 0.056]);
			c.cube(root, m, [0.0, -0.034, -0.1], [0.06, 0.012, 0.012]);
		}
		5 => {
			c.ball(root, m, [0.0, -0.09, -0.05], [0.07, 0.075, 0.07]);
			c.cube(root, m, [0.0, -0.034, -0.1], [0.07, 0.014, 0.014]);
		}
		6 => {
			for sgn in [-1.0f32, 1.0] {
				c.cube(root, m, [0.085 * sgn, -0.04, -0.045], [0.014, 0.075, 0.05]);
			}
			c.cube(root, m, [0.0, -0.034, -0.1], [0.06, 0.012, 0.012]);
		}
		_ => {}
	}
}

fn headwear(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	let (p, s) = (o.p(Slot::Hat), o.s(Slot::Hat));
	match look.style(Slot::Hat) {
		1 => {
			cap(c, root, &p, R + 0.014, 1.05, 0.02, 0.3);
			c.cyl(root, &s, [0.0, 0.035, 0.0], R + 0.012, 0.025);
			c.ball(root, &s, [0.0, 0.118, 0.0], [0.014, 0.014, 0.014]);
		}
		2 | 6 => {
			let flat = look.style(Slot::Hat) == 6;
			cap(c, root, &p, R + 0.01, if flat { 0.6 } else { 0.95 }, 0.035, 0.3);
			c.cube(root, &s, [0.0, 0.045, -0.115], [0.1, 0.006, 0.07]);
		}
		3 => {
			cap(c, root, &p, R + 0.03, 1.1, 0.0, 0.5);
			c.ball(root, &p, [0.0, -0.01, 0.07], [0.12, 0.1, 0.06]);
			for sgn in [-1.0f32, 1.0] {
				c.cube(root, &p, [0.095 * sgn, -0.02, -0.02], [0.03, 0.12, 0.12]);
			}
		}
		4 => {
			cap(c, root, &p, R + 0.016, 1.1, 0.03, 0.2);
			c.cube(root, &s, [0.0, 0.14, -0.01], [0.02, 0.012, 0.2]);
			c.cube(root, &p, [0.0, 0.045, -0.12], [0.13, 0.008, 0.06]);
		}
		5 => {
			cap(c, root, &p, R + 0.012, 0.8, 0.03, 0.15);
			c.cyl(root, &p, [0.0, 0.05, 0.0], 0.17, 0.008);
		}
		_ => {}
	}
}

fn mask_and_glasses(
	c: &mut Ctx,
	root: Entity,
	look: &Appearance,
	o: &Outfit
) {
	let (p, s) = (o.p(Slot::Mask), o.s(Slot::Mask));
	match look.style(Slot::Mask) {
		1 | 5 => {
			c.ball(root, &p, [0.0, -0.045, -0.078], [0.07, 0.048, 0.04]);
		}
		2 => {
			// Balaclava: wool over the lower face and the back of the head.
			let mesh = dome(c, R + 0.006, 1.0);
			c.put(
				root,
				mesh,
				&p,
				Transform::from_xyz(0.0, -0.01, 0.0).with_rotation(Quat::from_rotation_x(PI - 0.15))
			);
			c.ball(root, &p, [0.0, 0.07, 0.02], [0.11, 0.05, 0.11]);
		}
		3 | 4 => {
			let gas = look.style(Slot::Mask) == 3;
			c.ball(root, &p, [0.0, -0.05, -0.07], [0.075, 0.06, 0.055]);
			for sgn in [-1.0f32, 1.0] {
				c.cyl_r(
					root,
					&s,
					[0.05 * sgn, -0.06, -0.12],
					0.026,
					0.04,
					Quat::from_rotation_x(FRAC_PI_2)
				);
				if gas {
					c.ball(root, &o.dark, [0.04 * sgn, 0.012, -0.1], [0.032, 0.026, 0.012]);
				}
			}
		}
		_ => {}
	}
	let (gp, gs) = (o.p(Slot::Glasses), o.s(Slot::Glasses));
	let style = look.style(Slot::Glasses);
	if style > 0 {
		let lens = if style == 5 { &o.dark } else { &gs };
		for sgn in [-1.0f32, 1.0] {
			let x = 0.04 * look.face.eye_spacing * sgn;
			let r = match style {
				3 => [0.034, 0.03],
				4 => [0.04, 0.034],
				2 => [0.03, 0.024],
				_ => [0.027, 0.027]
			};
			c.ball(root, lens, [x, 0.012, -0.105], [r[0], r[1], 0.004]);
			c.cube(root, &gp, [x, 0.012 + r[1], -0.105], [r[0] * 2.2, 0.004, 0.006]);
			c.cube(root, &gp, [x, 0.012 - r[1], -0.105], [r[0] * 2.2, 0.004, 0.006]);
			c.cube(
				root,
				&gp,
				[x + r[0] * 1.1 * sgn, 0.012, -0.105],
				[0.004, r[1] * 2.0, 0.006]
			);
			c.cube(root, &gp, [x * 2.3, 0.012, -0.05], [0.003, 0.004, 0.1]);
		}
		c.cube(root, &gp, [0.0, 0.016, -0.106], [0.02, 0.004, 0.006]);
		if style == 4 {
			c.cube(root, &gp, [0.0, 0.012, -0.0], [0.22, 0.014, 0.2]);
		}
	}
	// Bandana worn on the head, and the headlamp.
	if look.style(Slot::Bandana) == 2 {
		c.cyl(root, &o.p(Slot::Bandana), [0.0, 0.052, 0.0], R + 0.006, 0.026);
	}
	let lamp = look.style(Slot::Headlamp);
	if lamp > 0 {
		let glow = c.glow([1.0, 0.95, 0.8]);
		let strap = o.p(Slot::Headlamp);
		match lamp {
			1 => {
				c.cyl(root, &strap, [0.0, 0.05, 0.0], R + 0.004, 0.014);
				c.cube(root, &strap, [0.0, 0.055, -0.108], [0.05, 0.034, 0.03]);
				c.ball(root, &glow, [0.0, 0.055, -0.125], [0.016, 0.016, 0.006]);
			}
			2 => {
				c.cube(root, &strap, [0.0, 0.1, -0.1], [0.06, 0.05, 0.05]);
				c.ball(root, &glow, [0.0, 0.1, -0.128], [0.022, 0.022, 0.008]);
			}
			_ => {
				c.cube(root, &strap, [0.1, 0.03, -0.03], [0.02, 0.025, 0.04]);
				c.ball(root, &glow, [0.1, 0.03, -0.055], [0.008, 0.008, 0.006]);
			}
		}
	}
}
