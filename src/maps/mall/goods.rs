//! What's in the shops. The aisles from the door to the back and across the middle stay clear:
//! that's where the guards walk.

use super::{
	fronts::{brand, Build},
	kit::{rgb, M},
	plan::*,
	*
};

const ONE: [f32; 4] = [1.0; 4];
type C = [f32; 4];

pub(super) fn palette(k: Kind) -> Vec<C> {
	let p: &[[u8; 3]] = match k {
		Kind::Records => &[[34, 34, 38], [186, 62, 40], [220, 190, 130], [40, 84, 120], [120, 40, 70], [230, 226, 214], [60, 100, 70], [214, 130, 40]],
		Kind::Video => &[[20, 22, 30], [150, 24, 30], [30, 50, 120], [236, 232, 222], [214, 170, 30], [60, 24, 80], [24, 90, 96]],
		Kind::Books => &[[112, 36, 32], [34, 56, 84], [44, 76, 56], [196, 170, 120], [226, 218, 200], [70, 50, 40], [150, 110, 50], [90, 100, 110]],
		Kind::Market => &[[196, 40, 34], [236, 196, 60], [60, 130, 60], [240, 236, 226], [40, 90, 160], [226, 120, 40], [150, 90, 50]],
		Kind::Toys => &[[232, 60, 60], [250, 200, 50], [60, 140, 220], [100, 190, 100], [240, 130, 180], [250, 246, 238], [140, 90, 200]],
		Kind::Pharmacy => &[[244, 246, 246], [200, 226, 236], [70, 150, 190], [180, 220, 200], [236, 200, 190], [60, 110, 90]],
		_ => &[[60, 64, 72], [190, 184, 172], [120, 92, 70], [224, 218, 206], [90, 104, 96], [150, 60, 50]]
	};
	p.iter().map(|c| rgb(c[0], c[1], c[2])).collect()
}

/// One shelf's worth of stock, the same thing several times over and then the next thing.
/// `o` is the left end at the front, `along` the way it runs, `back` into the shelf.
#[allow(clippy::too_many_arguments)]
fn stock(
	p: &mut Build,
	kind: Kind,
	colours: &[C],
	o: Vec3,
	along: Vec3,
	back: Vec3,
	len: f32,
	deep: f32,
	tall: f32
) {
	let mut x = 0.02;
	while x < len - 0.06 {
		let c = colours[p.rng.below(colours.len())];
		let (w, h, gap, many, bottle) = match kind {
			Kind::Books => (p.rng.range(0.022, 0.05), p.rng.range(0.19, 0.27), 0.001, 1 + p.rng.below(4), false),
			Kind::Video => (0.028, 0.19, 0.001, 2 + p.rng.below(5), false),
			Kind::Records => (0.31, 0.31, 0.015, 1, false),
			Kind::Pharmacy => (p.rng.range(0.05, 0.08), p.rng.range(0.1, 0.2), 0.008, 3 + p.rng.below(5), p.rng.chance(0.4)),
			Kind::Market => (p.rng.range(0.07, 0.17), p.rng.range(0.14, 0.28), 0.008, 3 + p.rng.below(4), p.rng.chance(0.35)),
			_ => (p.rng.range(0.1, 0.24), p.rng.range(0.14, 0.3), 0.015, 1 + p.rng.below(3), false)
		};
		let h = h.min(tall - 0.03);
		// (Looted: most of it's gone, the rest is on the floor.)
		let sold = p.rng.chance(0.78);
		for _ in 0..many {
			if x + w > len - 0.02 {
				return;
			}
			if !sold {
				let set = if kind == Kind::Books { p.rng.range(0.0, 0.02) } else { p.rng.range(0.0, 0.008) };
				let d = if bottle { w } else { (deep - 0.04).min(if kind == Kind::Books { 0.17 } else { 0.3 }) };
				let a = o + along * x + back * (0.015 + set);
				if bottle {
					let m = a + along * (w * 0.5) + back * (w * 0.5);
					let r = w * 0.46;
					p.lot.m(M::Gloss).skin(
						m,
						Quat::IDENTITY,
						&[(Vec3::ZERO, r, r), (Vec3::Y * h * 0.66, r, r), (Vec3::Y * h * 0.82, r * 0.4, r * 0.4), (Vec3::Y * h, r * 0.4, r * 0.4)],
						8,
						c
					);
				} else {
					let b = a + along * w + back * d + Vec3::Y * h;
					p.lot.tint(M::Gloss, a, b, c);
					if kind != Kind::Records && w > 0.05 {
						// A label, so it isn't just a box.
						let pale = [c[0] * 0.3 + 0.55, c[1] * 0.3 + 0.53, c[2] * 0.3 + 0.48, 1.0];
						let f = a - back * 0.0012;
						let q = |u: f32, v: f32| f + along * w * u + Vec3::Y * h * v;
						let v = 0.3 + c[0].min(0.3);
						p.lot.m(M::Gloss).flat([q(0.12, v), q(0.88, v), q(0.88, v + 0.3), q(0.12, v + 0.3)], -back, pale);
					} else if kind != Kind::Records {
						// Bands on a spine.
						let pale = [c[0] * 0.4 + 0.5, c[1] * 0.4 + 0.42, c[2] * 0.4 + 0.25, 1.0];
						let f = a - back * 0.0012;
						let q = |u: f32, v: f32| f + along * w * u + Vec3::Y * h * v;
						p.lot.m(M::Gloss).flat([q(0.1, 0.62), q(0.9, 0.62), q(0.9, 0.84), q(0.1, 0.84)], -back, pale);
					}
				}
			}
			x += w + gap;
		}
		x += if p.rng.chance(0.15) { 0.06 } else { gap };
	}
}

/// Shelves: `o` the left end on the floor at the front, `n` the way they face.
#[allow(clippy::too_many_arguments)]
fn shelves(
	p: &mut Build,
	kind: Kind,
	o: Vec3,
	along: Vec3,
	n: Vec3,
	len: f32,
	high: f32,
	deep: f32,
	timber: bool
) {
	let colours = palette(kind);
	let back = -n;
	let (body, c) = if timber { (M::Timber, ONE) } else { (M::Paint, rgb(228, 226, 220)) };
	let end = o + along * len + back * deep;
	p.lot.tint(body, o, end + Vec3::Y * 0.1, if timber { ONE } else { rgb(60, 60, 62) });
	p.lot.tint(body, o + back * (deep - 0.02), end + Vec3::Y * high, c);
	let bays = (len / 1.1).round().max(1.0);
	for i in 0..=bays as usize {
		let a = o + along * (len * i as f32 / bays - if i == 0 { 0.0 } else { 0.025 });
		p.lot.tint(body, a, a + along * 0.025 + back * deep + Vec3::Y * high, c);
	}
	let step = match kind {
		Kind::Books => 0.31,
		Kind::Video => 0.25,
		Kind::Records => 0.4,
		Kind::Shoes => 0.36,
		_ => 0.35
	};
	let n_shelves = ((high - 0.1) / step) as usize;
	for s in 0..n_shelves {
		let h = 0.1 + s as f32 * step;
		let a = o + Vec3::Y * h;
		p.lot.tint(body, a, o + along * len + back * deep + Vec3::Y * (h + 0.022), c);
		if !timber {
			// The strip the prices go on.
			p.lot.tint(M::Gloss, a - back * 0.008, a + along * len + Vec3::Y * 0.032, rgb(246, 240, 214));
		}
		let a = a + Vec3::Y * 0.023;
		if kind == Kind::Shoes {
			let mut x = 0.14;
			while x < len - 0.2 {
				let c = colours[p.rng.below(colours.len())];
				for d in [0.0, 0.11] {
					shoe(p, a + along * (x + d) + back * 0.15, n, c);
				}
				x += p.rng.range(0.3, 0.38);
			}
		} else {
			stock(p, kind, &colours, a, along, back, len, deep, step - 0.03);
		}
	}
	p.lot.hard(o, end + Vec3::Y * high);
}

fn shoe(
	p: &mut Build,
	at: Vec3,
	n: Vec3,
	c: C
) {
	let q = Quat::from_rotation_arc(Vec3::Z, n);
	p.lot.m(M::Gloss).turned(at + Vec3::Y * 0.012, Vec3::new(0.042, 0.012, 0.135), q, rgb(236, 234, 228));
	let oval = |y: f32, z: f32, w: f32, d: f32| (Vec3::new(0.0, y, z), w, d);
	p.lot.m(M::Cloth).skin(
		at + Vec3::Y * 0.024,
		q,
		&[oval(0.0, 0.0, 0.042, 0.133), oval(0.035, -0.008, 0.042, 0.12), oval(0.065, -0.045, 0.038, 0.08), oval(0.1, -0.07, 0.035, 0.052)],
		10,
		c
	);
}

/// Stock shelved on both sides, along the way into the shop, waist high and a bit.
fn island(
	p: &mut Build,
	u: &Unit,
	x: f32,
	t: (f32, f32),
	timber: bool
) {
	let (y, high) = (u.y(), 1.36);
	let (z0, z1) = (u.z(t.0).min(u.z(t.1)), u.z(t.0).max(u.z(t.1)));
	for s in [-1.0f32, 1.0] {
		shelves(p, u.kind, Vec3::new(x + s * 0.42, y, z0), Vec3::Z, Vec3::X * s, z1 - z0, high, 0.41, timber);
	}
	let m = if timber { M::Timber } else { M::White };
	p.lot.bx(m, Vec3::new(x - 0.44, y + high, z0 - 0.02), Vec3::new(x + 0.44, y + high + 0.03, z1 + 0.02));
	p.lot.hard(Vec3::new(x - 0.42, y, z0), Vec3::new(x + 0.42, y + high + 0.03, z1));
	let z = if p.rng.chance(0.5) { z0 + 0.3 } else { z1 - 0.3 };
	p.tapes.push((u.name, Vec3::new(x, y + high + 0.03, z)));
}

/// A till on its counter, the customer's side towards the door.
fn till(
	p: &mut Build,
	u: &Unit,
	x0: f32,
	x1: f32,
	t: f32,
	timber: bool
) {
	let y = u.y();
	let at = |x: f32, t: f32, h: f32| Vec3::new(x, y + h, u.z(t));
	let front = if timber { M::Timber } else { M::White };
	p.lot.solid(front, at(x0, t, 0.08), at(x1, t + 0.62, 1.0));
	p.lot.bx(M::Black, at(x0 + 0.05, t + 0.05, 0.0), at(x1 - 0.05, t + 0.57, 0.08));
	p.lot.bx(M::Dark, at(x0 - 0.04, t - 0.04, 1.0), at(x1 + 0.04, t + 0.66, 1.04));
	let m = x0 + (x1 - x0) * 0.3;
	p.lot.bx(M::Black, at(m - 0.2, t + 0.16, 1.04), at(m + 0.2, t + 0.52, 1.14));
	let q = Quat::from_rotation_x(-0.3 * u.side);
	p.lot.m(M::Black).turned(at(m, t + 0.3, 1.32), Vec3::new(0.19, 0.14, 0.015), q, ONE);
	p.lot.m(M::Black).rod(at(m, t + 0.34, 1.12), at(m, t + 0.31, 1.3), 0.02, 8, ONE);
	p.lot.bx(M::Steel, at(m + 0.32, t + 0.12, 1.04), at(m + 0.42, t + 0.26, 1.08));
	p.tapes.push((u.name, at(x1 - 0.32, t + 0.3, 1.04)));
}

/// A dummy, headless or not, in a top and trousers or a long dress.
pub fn dummy(
	p: &mut Build,
	at: Vec3,
	yaw: f32
) {
	let q = Quat::from_rotation_y(yaw);
	let skin = rgb(226, 222, 214);
	let pick = |p: &mut Build| {
		let c = [[24, 26, 34], [176, 44, 40], [214, 196, 164], [58, 82, 112], [236, 232, 222], [70, 84, 62], [128, 70, 82], [196, 140, 60]][p.rng.below(8)];
		rgb(c[0], c[1], c[2])
	};
	let (top, leg) = (pick(p), pick(p));
	let dress = p.rng.chance(0.4);
	let o = |x: f32, y: f32, z: f32, w: f32, d: f32| (Vec3::new(x, y, z), w, d);
	p.lot.m(M::Steel).skin(at, q, &[o(0.0, 0.0, 0.0, 0.17, 0.17), o(0.0, 0.012, 0.0, 0.17, 0.17)], 20, ONE);
	let at = at + Vec3::Y * 0.012;
	let step = p.rng.range(-0.05, 0.05);
	for s in [-1.0f32, 1.0] {
		let z = step * s;
		p.lot.m(M::Gloss).skin(
			at,
			q,
			&[o(s * 0.09, 0.0, z - 0.03, 0.035, 0.1), o(s * 0.09, 0.05, z, 0.034, 0.06), o(s * 0.09, 0.12, z, 0.036, 0.042), o(s * 0.09, 0.34, z - 0.01, 0.052, 0.058), o(s * 0.085, 0.5, z * 0.8, 0.052, 0.055), o(s * 0.08, 0.82, 0.0, 0.08, 0.085)],
			14,
			skin
		);
		if !dress {
			p.lot.m(M::Cloth).skin(
				at,
				q,
				&[o(s * 0.09, 0.08, z, 0.065, 0.075), o(s * 0.088, 0.46, z * 0.8, 0.068, 0.076), o(s * 0.08, 0.8, 0.0, 0.092, 0.1), o(s * 0.06, 0.98, 0.0, 0.1, 0.105)],
				14,
				leg
			);
		}
		// Arms, held a little out.
		let a = p.rng.range(0.02, 0.09);
		p.lot.m(M::Gloss).skin(
			at,
			q,
			&[o(s * (0.27 + a), 0.76, -0.1, 0.018, 0.03), o(s * (0.265 + a), 0.86, -0.07, 0.026, 0.03), o(s * (0.25 + a * 0.5), 1.1, -0.01, 0.034, 0.036), o(s * 0.215, 1.36, 0.0, 0.04, 0.045), o(s * 0.19, 1.41, 0.0, 0.03, 0.035)],
			12,
			skin
		);
		if !dress {
			p.lot.m(M::Cloth).skin(
				at,
				q,
				&[o(s * (0.262 + a), 0.9, -0.06, 0.04, 0.045), o(s * (0.25 + a * 0.5), 1.1, -0.01, 0.05, 0.053), o(s * 0.212, 1.36, 0.0, 0.056, 0.062), o(s * 0.16, 1.43, 0.0, 0.05, 0.05)],
				12,
				top
			);
		}
	}
	p.lot.m(M::Gloss).skin(
		at,
		q,
		&[o(0.0, 1.38, 0.0, 0.09, 0.06), o(0.0, 1.46, -0.005, 0.048, 0.05), o(0.0, 1.53, -0.01, 0.046, 0.05), o(0.0, 1.56, -0.02, 0.058, 0.075), o(0.0, 1.64, -0.018, 0.074, 0.092), o(0.0, 1.71, -0.01, 0.07, 0.088), o(0.0, 1.765, -0.005, 0.045, 0.055), o(0.0, 1.785, 0.0, 0.01, 0.012)],
		18,
		skin
	);
	let hem = if dress { vec![o(0.0, 0.52, 0.0, 0.25, 0.21), o(0.0, 0.8, 0.0, 0.19, 0.155)] } else { vec![o(0.0, 0.88, 0.0, 0.19, 0.135)] };
	let body = [hem, vec![
		o(0.0, 0.98, 0.0, 0.175, 0.128),
		o(0.0, 1.1, -0.005, 0.145, 0.108),
		o(0.0, 1.25, -0.02, 0.17, 0.126),
		o(0.0, 1.36, -0.01, 0.185, 0.11),
		o(0.0, 1.425, 0.0, 0.145, 0.075),
		o(0.0, 1.46, 0.0, 0.068, 0.062)
	]]
	.concat();
	p.lot.m(M::Cloth).skin(at, q, &body, 22, top);
	p.lot.hard(at - Vec3::new(0.2, 0.0, 0.2), at + Vec3::new(0.2, 1.75, 0.2));
}

/// Clothes on a rail, `len` long.
fn rail(
	p: &mut Build,
	at: Vec3,
	along: Vec3,
	len: f32
) {
	let up = |h: f32| Vec3::Y * h;
	let (a, b) = (at - along * len * 0.5, at + along * len * 0.5);
	p.lot.m(M::Steel).tube(&[a, a + up(1.46), b + up(1.46), b], 0.014, 8, ONE);
	let across = along.cross(Vec3::Y);
	for e in [a, b] {
		p.lot.m(M::Steel).rod(e - across * 0.26 + up(0.03), e + across * 0.26 + up(0.03), 0.014, 8, ONE);
	}
	let q = Quat::from_rotation_arc(Vec3::Z, along);
	let mut x = 0.08;
	let mut c = rgb(40, 44, 56);
	let mut left = 0;
	let mut long = 0.75;
	while x < len - 0.08 {
		if left == 0 {
			left = 4 + p.rng.below(7);
			let k = [[34, 38, 52], [196, 188, 172], [150, 48, 44], [92, 110, 96], [206, 160, 90], [112, 84, 104], [230, 226, 216], [70, 96, 130]][p.rng.below(8)];
			c = rgb(k[0], k[1], k[2]);
			long = p.rng.range(0.62, 0.98);
		}
		left -= 1;
		let m = a + along * x;
		let o = |y: f32, w: f32, d: f32| (Vec3::new(0.0, y, 0.0), w, d);
		let s = p.rng.range(0.92, 1.06);
		let k = [c[0] * s, c[1] * s, c[2] * s, 1.0];
		let lean = q * Quat::from_rotation_y(p.rng.range(-0.12, 0.12));
		p.lot.m(M::Cloth).skin(
			m + up(1.4 - long),
			lean,
			&[o(0.0, 0.2, 0.016), o(long * 0.5, 0.205, 0.022), o(long * 0.86, 0.215, 0.024), o(long * 0.95, 0.16, 0.018), o(long, 0.05, 0.012)],
			10,
			k
		);
		p.lot.m(M::Steel).rod(m + up(1.4), m + up(1.47), 0.003, 4, ONE);
		x += p.rng.range(0.045, 0.085);
	}
	let h = across.abs() * 0.24 + along.abs() * len * 0.5;
	p.lot.hard(at - h, at + h + up(1.48));
}

fn pile(
	p: &mut Build,
	at: Vec3,
	yaw: f32
) {
	let c = [[226, 220, 206], [60, 74, 96], [164, 62, 54], [110, 122, 98], [40, 40, 44], [206, 170, 120]][p.rng.below(6)];
	for i in 0..4 + p.rng.below(5) {
		let s = p.rng.range(0.9, 1.05);
		let c = rgb((c[0] as f32 * s) as u8, (c[1] as f32 * s) as u8, (c[2] as f32 * s) as u8);
		let q = Quat::from_rotation_y(yaw + p.rng.range(-0.05, 0.05));
		let o = |y: f32, k: f32| (Vec3::Y * y, 0.16 * k, 0.12 * k);
		let _ = o;
		p.lot.m(M::Cloth).turned(at + Vec3::Y * (0.016 + i as f32 * 0.033), Vec3::new(0.15, 0.0155, 0.115), q, c);
	}
}

/// A glass-topped case, lit inside.
fn case(
	p: &mut Build,
	a: Vec3,
	b: Vec3
) {
	let (a, b) = (a.min(b), a.max(b));
	let up = |h: f32| Vec3::Y * h;
	let lid = Vec3::new(b.x, a.y, b.z);
	p.lot.bx(M::Timber, a, lid + up(0.62));
	p.lot.tint(M::Cloth, a + Vec3::new(0.03, 0.62, 0.03), lid + Vec3::new(-0.03, 0.635, -0.03), rgb(30, 34, 46));
	p.lot.bx(M::Glass, a + up(0.62), lid + up(0.96));
	for (x, z) in [(a.x, a.z), (b.x - 0.02, a.z), (a.x, b.z - 0.02), (b.x - 0.02, b.z - 0.02)] {
		p.lot.bx(M::Steel, Vec3::new(x, a.y + 0.62, z), Vec3::new(x + 0.02, a.y + 0.97, z + 0.02));
	}
	p.lot.bx(M::Warm, a + Vec3::new(0.03, 0.93, 0.03), Vec3::new(b.x - 0.03, a.y + 0.945, a.z + 0.05));
	let n = ((b.x - a.x).max(b.z - a.z) / 0.16) as usize;
	for i in 0..n {
		let k = (i as f32 + 0.5) / n as f32;
		for j in [0.3f32, 0.68] {
			let m = if b.x - a.x > b.z - a.z {
				Vec3::new(a.x + (b.x - a.x) * k, a.y + 0.65, a.z + (b.z - a.z) * j)
			} else {
				Vec3::new(a.x + (b.x - a.x) * j, a.y + 0.65, a.z + (b.z - a.z) * k)
			};
			p.lot.m(M::Cloth).turned(m, Vec3::new(0.035, 0.03, 0.035), Quat::from_rotation_y(k * 3.0), rgb(214, 208, 196));
			p.lot.m(M::Steel).rod(m + up(0.035), m + up(0.045), 0.022, 10, ONE);
		}
	}
	p.lot.hard(a, lid + up(0.97));
}

fn table(
	p: &mut Build,
	at: Vec3,
	r: f32
) {
	p.lot.m(M::Timber).rod(at + Vec3::Y * 0.72, at + Vec3::Y * 0.755, r, 24, ONE);
	p.lot.m(M::Black).rod(at, at + Vec3::Y * 0.72, 0.035, 10, ONE);
	p.lot.m(M::Black).rod(at, at + Vec3::Y * 0.025, 0.24, 20, ONE);
	p.lot.hard(at - Vec3::new(r * 0.75, 0.0, r * 0.75), at + Vec3::new(r * 0.75, 0.755, r * 0.75));
}

/// A screen, on or off.
fn screen(
	p: &mut Build,
	at: Vec3,
	n: Vec3,
	w: f32,
	on: bool
) {
	let h = w * 0.6;
	let side = Vec3::Y.cross(n);
	let half = side.abs() * w * 0.5 + Vec3::Y * h * 0.5;
	p.lot.bx(M::Black, at - half - n * 0.06, at + half);
	let half = side.abs() * (w * 0.5 - 0.02) + Vec3::Y * (h * 0.5 - 0.02);
	if on {
		// No signal: bars, gone dim.
		let k = [[180, 180, 176], [170, 160, 30], [30, 150, 150], [34, 140, 40], [150, 40, 140], [150, 30, 30], [36, 40, 150]];
		for (i, c) in k.iter().enumerate() {
			let m = p.mats.add(StandardMaterial {
				base_color: Color::BLACK,
				emissive: Color::srgb_u8(c[0], c[1], c[2]).to_linear() * 2.2,
				..default()
			});
			let x = ((i as f32 + 0.5) / 7.0 - 0.5) * (w - 0.04);
			p.hang(m, at + side * x + n * 0.002, n, Vec2::new((w - 0.04) / 7.0, h - 0.04));
		}
	} else {
		let a = at - half + n * 0.001;
		p.lot.tint(M::Gloss, a, at + half + n * 0.002, rgb(8, 9, 11));
	}
}

fn arcade(
	p: &mut Build,
	at: Vec3,
	yaw: f32,
	i: usize
) {
	let q = Quat::from_rotation_y(yaw);
	let c = [[196, 40, 60], [40, 70, 190], [230, 170, 30], [40, 150, 110], [130, 50, 170]][i % 5];
	let (c, dark) = (rgb(c[0], c[1], c[2]), rgb(16, 16, 20));
	// Its side, as a line from the foot of the front round to the top of the back (z, y).
	let side = [(0.36f32, 0.0f32), (0.36, 0.86), (0.46, 0.98), (0.42, 1.06), (0.2, 1.14), (0.1, 1.58), (0.34, 1.66), (0.34, 1.86), (-0.4, 1.86), (-0.4, 0.0)];
	for s in [-1.0f32, 1.0] {
		for w in side.windows(2) {
			let m = |z: f32, y: f32, x: f32| at + q * Vec3::new(x, y, z);
			let mid = (-0.1, 0.95);
			p.lot.m(M::Gloss).flat(
				[m(mid.0, mid.1, s * 0.34), m(w[0].0, w[0].1, s * 0.34), m(w[1].0, w[1].1, s * 0.34), m(mid.0, mid.1, s * 0.34)],
				q * Vec3::X * s,
				c
			);
		}
	}
	for w in side.windows(2) {
		let m = |z: f32, y: f32, x: f32| at + q * Vec3::new(x, y, z);
		let n = Vec3::new(0.0, w[0].0 - w[1].0, w[1].1 - w[0].1).normalize();
		p.lot.m(M::Gloss).flat(
			[m(w[0].0, w[0].1, -0.33), m(w[0].0, w[0].1, 0.33), m(w[1].0, w[1].1, 0.33), m(w[1].0, w[1].1, -0.33)],
			q * n,
			dark
		);
	}
	let on = i % 3 != 1;
	let mut glow = |p: &mut Build, lo: (f32, f32), hi: (f32, f32), c: [f32; 3], w: f32| {
		let n = q * Vec3::new(0.0, lo.0 - hi.0, hi.1 - lo.1).normalize();
		let m = p.mats.add(StandardMaterial {
			base_color: Color::srgb(0.03, 0.03, 0.04),
			emissive: if on { LinearRgba::rgb(c[0], c[1], c[2]) } else { LinearRgba::BLACK },
			perceptual_roughness: 0.1,
			..default()
		});
		let mid = at + q * Vec3::new(0.0, (lo.1 + hi.1) * 0.5, (lo.0 + hi.0) * 0.5) + n * 0.004;
		let up = q * Vec3::new(0.0, hi.1 - lo.1, hi.0 - lo.0);
		let mesh = p.meshes.add(Rectangle::new(w, up.length()));
		p.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(mid).looking_to(-n, up)));
	};
	let k = |v: f32| [c[0] * v + 0.1, c[1] * v + 0.1, c[2] * v + 0.1];
	glow(p, (0.185, 1.2), (0.112, 1.53), k(0.9), 0.52);
	glow(p, (0.34, 1.68), (0.34, 1.84), k(3.0), 0.6);
	for x in [-0.14f32, -0.05, 0.04] {
		let a = at + q * Vec3::new(x + 0.12, 1.1, 0.32);
		p.lot.m(M::Gloss).rod(a, a + Vec3::Y * 0.018, 0.016, 8, rgb(240, 60, 50));
	}
	let a = at + q * Vec3::new(-0.16, 1.1, 0.31);
	p.lot.m(M::Black).rod(a, a + Vec3::Y * 0.09, 0.007, 6, ONE);
	p.lot.m(M::Gloss).skin(a + Vec3::Y * 0.085, Quat::IDENTITY, &[(Vec3::ZERO, 0.004, 0.004), (Vec3::Y * 0.018, 0.018, 0.018), (Vec3::Y * 0.036, 0.004, 0.004)], 10, rgb(200, 30, 30));
	p.lot.hard(at - Vec3::new(0.38, 0.0, 0.38), at + Vec3::new(0.38, 1.86, 0.38));
}

/// The walls, the ceiling, what's underfoot and the lights; then whatever it sells.
pub fn furnish(
	p: &mut Build,
	u: &Unit
) {
	let y = u.y();
	let at = |x: f32, t: f32, h: f32| Vec3::new(x, y + h, u.z(t));
	let b = brand(u.name);
	const ROOM: f32 = 3.5;
	let depth = if u.open() { DEEP } else { 1.75 };
	let dark = matches!(u.kind, Kind::Arcade | Kind::Video);
	let tint = {
		let k = |i: usize| (228.0 * 0.82 + b.a[i] as f32 * 0.18) as u8;
		match u.kind {
			Kind::Arcade => rgb(24, 18, 40),
			Kind::Video => rgb(36, 42, 70),
			Kind::Window => rgb(k(0) / 5 * 4, k(1) / 5 * 4, k(2) / 5 * 4),
			_ => rgb(k(0), k(1), k(2))
		}
	};
	// Between it and its neighbours, and at the back.
	for (x0, x1) in [(u.x0, u.x0 + 0.1), (u.x1 - 0.1, u.x1)] {
		p.lot.tint(M::Paint, at(x0, 0.2, 0.0), at(x1, depth, ROOM + 0.1), tint);
		p.lot.hard(at(x0, 0.2, 0.0), at(x1, depth, SOFFIT));
		p.lot.bx(M::Black, at(x0 - 0.008, 0.21, 0.0), at(x1 + 0.008, depth, 0.1));
	}
	let d = u.door();
	let way = u.open() && u.side > 0.0;
	for (x0, x1, h0) in if way {
		vec![(u.x0, d - 0.55, 0.0), (d + 0.55, u.x1, 0.0), (d - 0.55, d + 0.55, 2.15)]
	} else {
		vec![(u.x0, u.x1, 0.0)]
	} {
		p.lot.tint(M::Paint, at(x0, depth - 0.1, h0), at(x1, depth, ROOM + 0.1), tint);
		p.lot.hard(at(x0, depth - 0.1, h0), at(x1, if u.open() { depth } else { DEEP }, SOFFIT));
	}
	let floor = match u.kind {
		Kind::Market | Kind::Pharmacy | Kind::Screens | Kind::Security => M::Cream,
		Kind::Arcade | Kind::Video | Kind::Toys => M::Cloth,
		_ => M::Boards
	};
	let c = if floor == M::Cloth {
		match u.kind {
			Kind::Toys => rgb(96, 130, 150),
			_ => rgb(44, 34, 62)
		}
	} else {
		ONE
	};
	p.lot.m(floor).flat([at(u.x0, 0.2, 0.006), at(u.x1, 0.2, 0.006), at(u.x1, depth, 0.006), at(u.x0, depth, 0.006)], Vec3::Y, c);
	p.lot.bx(M::Dark, at(u.x0 + 0.2, 0.0, 0.0), at(u.x1 - 0.2, 0.24, 0.01));
	let above = if dark { rgb(14, 14, 18) } else { rgb(214, 211, 204) };
	p.lot.m(M::Paint).flat([at(u.x0, 0.2, ROOM), at(u.x1, 0.2, ROOM), at(u.x1, depth, ROOM), at(u.x0, depth, ROOM)], Vec3::NEG_Y, above);

	// Lights: sunk into the ceiling, in rows.
	let on = p.rng.chance(if u.open() { 0.68 } else { 0.8 });
	let bad = if p.rng.chance(0.34) { p.rng.range(0.2, 0.55) } else { 0.0 };
	let warm = !matches!(u.kind, Kind::Market | Kind::Pharmacy | Kind::Screens | Kind::Security);
	let glow = if warm { LinearRgba::rgb(13.0, 9.4, 5.8) } else { LinearRgba::rgb(9.0, 10.0, 10.5) };
	let lens = p.mats.add(StandardMaterial {
		base_color: Color::srgb(0.7, 0.7, 0.68),
		emissive: if on { glow } else { LinearRgba::BLACK },
		..default()
	});
	let cols = ((u.x1 - u.x0) / 2.0) as usize;
	let mut lenses = kit::Geo::default();
	for i in 0..cols {
		let x = u.x0 + (i as f32 + 0.5) * (u.x1 - u.x0) / cols as f32;
		for t in if u.open() { vec![1.2f32, 4.0, 6.6] } else { vec![0.95] } {
			let a = at(x, t, ROOM - 0.004);
			if warm {
				lenses.rod(a, a - Vec3::Y * 0.006, 0.075, 16, ONE);
				p.lot.m(M::Steel).rod(a + Vec3::Y * 0.002, a - Vec3::Y * 0.004, 0.1, 16, ONE);
			} else {
				lenses.bx(a - Vec3::new(0.55, 0.01, 0.14), a + Vec3::new(0.55, 0.0, 0.14), ONE);
				p.lot.bx(M::White, a - Vec3::new(0.6, 0.006, 0.19), a + Vec3::new(0.6, 0.002, 0.19));
			}
		}
	}
	let m = p.meshes.add(lenses.mesh(1.0));
	p.commands.spawn((Mesh3d(m), MeshMaterial3d(lens.clone()), bevy::light::NotShadowCaster, Transform::default()));
	if on {
		let colour = if warm { Color::srgb(1.0, 0.8, 0.56) } else { Color::srgb(0.9, 0.97, 1.0) };
		let n = if u.x1 - u.x0 > 12.0 { 2 } else { 1 };
		for i in 0..n {
			let x = u.x0 + (u.x1 - u.x0) * (i as f32 + 0.5) / n as f32;
			let t = if u.open() { 3.6 } else { 0.5 };
			let power = if u.open() { if dark { 160_000.0 } else { 620_000.0 } } else { 300_000.0 };
			p.lamp(at(x, t, ROOM - 0.1), Vec3::NEG_Y, colour, power, 9.0, (bad > 0.0 || !super::POWER).then(|| (lens.clone(), glow)), bad);
		}
	}
	if u.side > 0.0 && u.open() {
		for x in [d - 0.59, d + 0.55] {
			p.lot.bx(M::Black, at(x, DEEP - 0.14, 0.0), at(x + 0.04, DEEP + 0.14, 2.19));
		}
		p.lot.bx(M::Black, at(d - 0.59, DEEP - 0.14, 2.15), at(d + 0.59, DEEP + 0.14, 2.19));
	}

	let (w, big) = (u.x1 - u.x0, u.x1 - u.x0 > 12.0);
	let facing = if u.side > 0.0 { std::f32::consts::PI } else { 0.0 };
	let _ = w;
	let rows: &[f32] = if big { &[5.95, 7.9, 9.85, 11.8, 13.7] } else { &[5.95] };
	let (near, far) = ((1.15, 3.1), (4.95, 7.0));
	// Shelving round the walls.
	let walls = |p: &mut Build, high: f32, timber: bool| {
		let (z0, z1) = (u.z(1.1).min(u.z(7.8)), u.z(1.1).max(u.z(7.8)));
		for (x, n) in [(u.x0 + 0.1 + 0.42, Vec3::X), (u.x1 - 0.1 - 0.42, Vec3::NEG_X)] {
			shelves(p, u.kind, Vec3::new(x, y, z0), Vec3::Z, n, z1 - z0, high, 0.42, timber);
		}
		for (x0, x1) in [(u.x0 + 0.6, d - 0.75), (d + 0.75, u.x1 - 0.6)] {
			shelves(p, u.kind, at(x0, DEEP - 0.1 - 0.4, 0.0), Vec3::X, Vec3::Z * -u.side, x1 - x0, high, 0.4, timber);
		}
	};
	match u.kind {
		Kind::Window => {
			let n = p.rng.below(3);
			let room = |x: f32| x > u.x0 + 0.5 && x < u.x1 - 0.5;
			let words = ["EVERYTHING MUST GO", "CLOSING DOWN", "LAST DAYS", "THANK YOU FOR 28 YEARS", "NEW SEASON", "FINAL REDUCTIONS"][p.rng.below(6)];
			p.letters(words, kit::Hand { mark: kit::Mark::None, ..b.hand }, at((u.x0 + u.x1) * 0.5, 1.64, 2.35), Vec3::Z * -u.side, 0.34, 4.6, [70, 30, 26], None);
			for i in 0..5 {
				let x = u.x0 + 0.95 + i as f32 * 1.52;
				if !room(x) || p.rng.chance(0.14) {
					continue;
				}
				if n == 0 || (n == 1 && i % 2 == 0) {
					let yaw = facing + std::f32::consts::PI + p.rng.range(-0.4, 0.4);
					let t = p.rng.range(0.8, 1.15);
					dummy(p, at(x, t, 0.006), yaw);
				} else {
					let h = p.rng.range(0.45, 1.05);
					p.lot.bx(M::White, at(x - 0.26, 0.75, 0.0), at(x + 0.26, 1.27, h));
					pile(p, at(x, 1.0, h), 0.1);
				}
			}
		}
		Kind::Market | Kind::Toys | Kind::Pharmacy | Kind::Books | Kind::Video | Kind::Records => {
			let timber = matches!(u.kind, Kind::Books | Kind::Records);
			walls(p, if u.kind == Kind::Books { 2.35 } else { 2.0 }, timber);
			island(p, u, u.x0 + 2.05, near, timber);
			island(p, u, u.x0 + 2.05, far, timber);
			for (i, r) in rows.iter().enumerate() {
				if i == 0 {
					till(p, u, u.x0 + 5.25, u.x0 + 6.65, 1.5, timber);
				} else {
					island(p, u, u.x0 + r, near, timber);
				}
				island(p, u, u.x0 + r, far, timber);
			}
		}
		Kind::Shoes => {
			walls(p, 1.95, true);
			till(p, u, u.x0 + 5.25, u.x0 + 6.65, 5.6, true);
			for (x, t) in [(2.1f32, 2.1f32), (5.95, 2.1), (2.1, 6.0)] {
				p.lot.solid(M::Timber, at(u.x0 + x - 0.75, t - 0.28, 0.06), at(u.x0 + x + 0.75, t + 0.28, 0.4));
				p.lot.tint(M::Cloth, at(u.x0 + x - 0.75, t - 0.28, 0.4), at(u.x0 + x + 0.75, t + 0.28, 0.48), rgb(110, 60, 44));
				p.lot.hard(at(u.x0 + x - 0.75, t - 0.28, 0.0), at(u.x0 + x + 0.75, t + 0.28, 0.48));
				p.tapes.push((u.name, at(u.x0 + x, t, 0.48)));
			}
		}
		Kind::Clothes => {
			till(p, u, u.x1 - 2.6, u.x1 - 0.9, 6.0, true);
			for (x, t) in [(1.9f32, 2.2f32), (1.9, 6.0), (6.1, 2.2), (6.1, 6.0), (8.4, 6.0), (10.7, 2.2), (10.7, 6.0)] {
				if !big && (x > 7.0 || x > 6.0 && t > 5.0) {
					continue;
				}
				for s in [-0.36f32, 0.36] {
					rail(p, at(u.x0 + x + s, t, 0.006), Vec3::Z, 1.7);
				}
			}
			for x in [8.4f32, 13.6].into_iter().filter(|_| big) {
				let a = at(u.x0 + x, 2.2, 0.0);
				p.lot.solid(M::Timber, a + Vec3::new(-0.8, 0.72, -0.5), a + Vec3::new(0.8, 0.78, 0.5));
				for (dx, dz) in [(-0.74, -0.44), (0.74, -0.44), (-0.74, 0.44), (0.74, 0.44)] {
					p.lot.m(M::Black).rod(a + Vec3::new(dx, 0.0, dz), a + Vec3::new(dx, 0.72, dz), 0.022, 8, ONE);
				}
				for i in 0..7 {
					pile(p, a + Vec3::new(-0.56 + (i % 4) as f32 * 0.36, 0.78, if i < 4 { -0.25 } else { 0.22 }), 0.0);
				}
				p.tapes.push((u.name, a + Vec3::new(0.56, 0.78, 0.24)));
			}
			for x in [0.75f32, 2.1, 6.0, 7.2, 8.0, 9.6, 11.4, 13.2, 14.8].into_iter().filter(|x| (*x < 7.5 || big) && (!big || ![2.1, 6.0, 7.2].contains(x))) {
				let t = p.rng.range(0.62, 0.8);
				let turn = p.rng.range(-0.5, 0.5);
				// (In one of them they've all got their backs to you.)
				let (way, turn) = if u.name == "AUTOPHOBIA" { (0.0, 0.0) } else { (std::f32::consts::PI, turn) };
				dummy(p, at(u.x0 + x, t, 0.006), facing + way + turn);
			}
		}
		Kind::Cafe => {
			let (a, e) = (u.x0 + 6.4, u.x1 - 0.8);
			p.lot.solid(M::Timber, at(a, 5.3, 0.0), at(e, 5.95, 1.02));
			p.lot.bx(M::Dark, at(a - 0.05, 5.22, 1.02), at(e + 0.05, 6.0, 1.06));
			p.lot.bx(M::Glass, at(a + 2.2, 5.34, 1.06), at(a + 5.2, 5.9, 1.42));
			p.lot.bx(M::Steel, at(a + 2.2, 5.34, 1.42), at(a + 5.2, 5.9, 1.45));
			p.lot.solid(M::Steel, at(a, 7.2, 0.0), at(e, 7.85, 0.92));
			for i in 0..3 {
				let x = a + 0.6 + i as f32 * 1.0;
				p.lot.bx(M::Steel, at(x, 7.3, 0.92), at(x + 0.62, 7.75, 1.36));
				p.lot.bx(M::Black, at(x + 0.06, 7.28, 1.1), at(x + 0.56, 7.3, 1.3));
			}
			let board = p.mats.add(StandardMaterial {
				base_color: Color::srgb(0.9, 0.86, 0.76),
				emissive: LinearRgba::rgb(1.9, 1.6, 1.1),
				..default()
			});
			for (i, words) in ["COFFEE  1.20", "CINNAMON ROLL  1.80", "SOUP OF THE DAY", "SORRY, CLOSED"].iter().enumerate() {
				let x = a + 1.1 + i as f32 * 2.15;
				p.hang(board.clone(), at(x, 7.86, 2.5), Vec3::Z * -u.side, Vec2::new(2.0, 0.7));
				p.letters(words, kit::Hand { font: "BebasNeue-Regular.ttf", space: 0.04, lean: 0.0, mark: kit::Mark::None }, at(x, 7.855, 2.5), Vec3::Z * -u.side, 0.24, 1.7, [60, 34, 24], None);
			}
			p.tapes.push((u.name, at(a + 0.7, 5.6, 1.06)));
			p.tapes.push((u.name, at(e - 0.8, 5.6, 1.06)));
			for (x, t) in [(1.9f32, 2.1f32), (1.9, 5.9), (6.4, 2.1), (8.9, 2.1), (11.4, 2.1), (13.9, 2.1)] {
				table(p, at(u.x0 + x, t, 0.0), 0.42);
				for s in [-1.0f32, 1.0] {
					let turn = p.rng.range(-0.3, 0.3);
					p.model("painted_wooden_chair_01", at(u.x0 + x + s * 0.68, t, 0.006), -s * 1.5708 + turn, 1.0, Vec2::splat(0.2), 0.85);
				}
				let a = at(u.x0 + x, t, 0.0);
				p.lot.m(M::Black).rod(a + Vec3::Y * 2.2, a + Vec3::Y * ROOM, 0.006, 4, ONE);
				p.lot.m(M::Black).skin(a + Vec3::Y * 1.98, Quat::IDENTITY, &[(Vec3::ZERO, 0.2, 0.2), (Vec3::Y * 0.1, 0.15, 0.15), (Vec3::Y * 0.22, 0.03, 0.03)], 20, ONE);
				if on {
					p.lot.m(M::Warm).skin(a + Vec3::Y * 1.97, Quat::IDENTITY, &[(Vec3::ZERO, 0.02, 0.02), (Vec3::Y * 0.05, 0.05, 0.05), (Vec3::Y * 0.1, 0.02, 0.02)], 10, ONE);
				}
			}
		}
		Kind::Arcade => {
			let mut i = 0;
			for t in [1.5f32, 2.3, 5.2, 6.0, 6.8] {
				for (x, yaw) in [(u.x0 + 0.62, 1.5708f32), (u.x0 + 2.35, -1.5708), (u.x1 - 2.35, 1.5708), (u.x1 - 0.62, -1.5708)] {
					if p.rng.chance(0.9) && !(t < 3.0 && x > u.x1 - 1.0) {
						arcade(p, at(x, t, 0.0), yaw, i);
					}
					i += 1;
				}
			}
			p.lot.solid(M::White, at(u.x1 - 0.9, 1.2, 0.0), at(u.x1 - 0.15, 2.7, 1.05));
			p.tapes.push((u.name, at(u.x1 - 0.5, 1.9, 1.05)));
			for (x, c) in [(u.x0 + 1.6, Color::srgb(0.75, 0.25, 1.0)), (u.x1 - 1.6, Color::srgb(0.2, 0.75, 1.0))].into_iter().filter(|_| super::POWER) {
				p.commands.spawn((
					PointLight {
						color: c,
						intensity: 60_000.0,
						range: 5.0,
						shadow_maps_enabled: false,
						..default()
					},
					Transform::from_translation(at(x, 4.0, 2.7))
				));
			}
		}
		Kind::Screens => {
			for (x, n) in [(u.x0 + 0.17, Vec3::X), (u.x1 - 0.17, Vec3::NEG_X)] {
				for (i, t) in [1.7f32, 2.9, 5.4, 6.6].iter().enumerate() {
					for h in [1.15f32, 1.95] {
						let live = on && p.rng.chance(0.3);
						screen(p, at(x, *t, h), n, 0.98, live && i != 1);
					}
				}
				p.lot.hard(at(x - 0.07, 1.1, 0.8), at(x + 0.07, 7.3, 2.4));
			}
			for (x, t) in [(2.2f32, 2.1f32), (5.9, 2.1), (2.2, 6.0), (5.9, 6.0)] {
				let a = at(u.x0 + x, t, 0.0);
				p.lot.solid(M::White, a + Vec3::new(-0.6, 0.0, -0.8), a + Vec3::new(0.6, 0.86, 0.8));
				p.lot.bx(M::Timber, a + Vec3::new(-0.65, 0.86, -0.85), a + Vec3::new(0.65, 0.91, 0.85));
				for i in 0..6 {
					let m = a + Vec3::new(if i % 2 == 0 { -0.28 } else { 0.28 }, 0.96, -0.55 + (i / 2) as f32 * 0.5);
					if i == 5 {
						p.tapes.push((u.name, m - Vec3::Y * 0.05));
						continue;
					}
					p.lot.m(M::Black).turned(m + Vec3::Y * 0.02, Vec3::new(0.16, 0.06, 0.1), Quat::from_rotation_y(0.2), ONE);
				}
			}
		}
		Kind::Furniture => {
			p.model("sofa_02", at(u.x0 + 1.75, 1.55, 0.006), facing, 1.0, Vec2::new(0.9, 0.4), 0.7);
			p.model("sofa_02", at(u.x0 + 1.75, 6.9, 0.006), facing + std::f32::consts::PI, 1.0, Vec2::new(0.9, 0.4), 0.7);
			p.model("painted_wooden_cabinet", at(u.x1 - 1.0, 7.4, 0.006), facing, 1.0, Vec2::new(0.6, 0.33), 1.18);
			p.tapes.push((u.name, at(u.x1 - 1.0, 7.4, 1.19)));
			let a = at(u.x0 + 1.75, 2.6, 0.0);
			p.lot.solid(M::Timber, a + Vec3::new(-0.6, 0.32, -0.32), a + Vec3::new(0.6, 0.38, 0.32));
			p.tapes.push((u.name, a + Vec3::new(0.3, 0.38, 0.0)));
			for s in [-0.54f32, 0.54] {
				p.lot.bx(M::Timber, a + Vec3::new(s - 0.03, 0.0, -0.28), a + Vec3::new(s + 0.03, 0.32, 0.28));
			}
			p.lot.tint(M::Cloth, at(u.x0 + 0.6, 1.0, 0.004), at(u.x0 + 2.9, 3.1, 0.016), rgb(126, 62, 52));
			// A made-up bed.
			let (x0, x1) = (u.x0 + 5.4, u.x1 - 0.5);
			p.lot.bx(M::Timber, at(x0, 1.1, 0.0), at(x1, 3.15, 0.3));
			p.lot.tint(M::Cloth, at(x0 + 0.03, 1.12, 0.3), at(x1 - 0.12, 3.12, 0.52), rgb(234, 228, 214));
			p.lot.tint(M::Cloth, at(x0 + 0.01, 1.1, 0.34), at(x1 - 0.75, 3.14, 0.55), rgb(92, 112, 124));
			p.lot.bx(M::Timber, at(x1 - 0.1, 1.05, 0.0), at(x1, 3.2, 1.1));
			for t in [1.2f32, 2.2] {
				let m = at(x1 - 0.42, t + 0.42, 0.6);
				p.lot.m(M::Cloth).skin(m, Quat::IDENTITY, &[(Vec3::Y * -0.07, 0.15, 0.3), (Vec3::ZERO, 0.22, 0.38), (Vec3::Y * 0.07, 0.12, 0.26)], 16, rgb(244, 240, 230));
			}
			p.lot.hard(at(x0, 1.1, 0.0), at(x1, 3.15, 0.55));
			table(p, at(u.x0 + 6.0, 5.6, 0.0), 0.5);
			for s in [-1.0f32, 1.0] {
				p.model("painted_wooden_chair_01", at(u.x0 + 6.0 + s * 0.75, 5.6, 0.006), -s * 1.5708, 1.0, Vec2::splat(0.2), 0.85);
			}
		}
		Kind::Jewels => {
			for (x0, x1, t0, t1) in [(1.2f32, 2.6f32, 1.5f32, 2.1f32), (5.4, 6.8, 1.5, 2.1), (1.2, 2.6, 5.4, 6.0), (5.4, 6.8, 5.4, 6.0)] {
				case(p, at(u.x0 + x0, t0, 0.006), at(u.x0 + x1, t1, 0.006));
				p.tapes.push((u.name, at(u.x0 + x0 + 0.3, (t0 + t1) * 0.5, 0.97)));
			}
			case(p, at(u.x0 + 0.14, 1.2, 0.006), at(u.x0 + 0.6, 3.0, 0.006));
			case(p, at(u.x1 - 0.6, 1.2, 0.006), at(u.x1 - 0.14, 3.0, 0.006));
			for i in 0..6 {
				let a = at(u.x0 + 1.1 + i as f32 * 1.15, DEEP - 0.11, 1.9 + (i % 2) as f32 * 0.36);
				let n = Vec3::Z * -u.side;
				p.lot.m(M::Timber).rod(a, a + n * 0.05, 0.22, 28, ONE);
				p.lot.m(M::Gloss).rod(a + n * 0.05, a + n * 0.056, 0.19, 28, rgb(240, 234, 218));
				p.lot.m(M::Black).turned(a + n * 0.06 + Vec3::Y * 0.05, Vec3::new(0.007, 0.06, 0.003), Quat::IDENTITY, ONE);
				p.lot.m(M::Black).turned(a + n * 0.06 + Vec3::X * 0.06, Vec3::new(0.08, 0.005, 0.003), Quat::IDENTITY, ONE);
			}
		}
		Kind::Security => {
			p.lot.solid(M::White, at(u.x0 + 5.3, 5.3, 0.70), at(u.x1 - 0.2, 6.05, 0.76));
			for x in [u.x0 + 5.35, u.x1 - 0.3] {
				p.lot.bx(M::Steel, at(x, 5.35, 0.0), at(x + 0.04, 6.0, 0.7));
			}
			p.lot.hard(at(u.x0 + 5.3, 5.3, 0.0), at(u.x1 - 0.2, 6.05, 0.76));
			for i in 0..3 {
				for j in 0..3 {
					let x = u.x0 + 5.75 + i as f32 * 0.78;
					screen(p, at(x, 7.8, 1.05 + j as f32 * 0.52), Vec3::Z * -u.side, 0.74, (i + j) % 3 == 1);
				}
			}
			p.lot.hard(at(u.x0 + 5.3, 7.75, 0.0), at(u.x1 - 0.2, 7.9, 2.5));
			p.model("plastic_monobloc_chair_01", at(u.x0 + 6.3, 6.7, 0.006), 0.4, 1.0, Vec2::splat(0.28), 0.85);
			p.model("drawer_cabinet", at(u.x0 + 0.9, 7.6, 0.006), facing, 1.0, Vec2::new(0.57, 0.25), 1.88);
			p.model("metal_office_desk", at(u.x0 + 1.6, 2.0, 0.006), 1.5708, 1.0, Vec2::new(1.0, 0.48), 0.79);
			p.tapes.push((u.name, at(u.x0 + 1.6, 1.6, 0.795)));
			p.tapes.push((u.name, at(u.x0 + 7.2, 5.6, 0.765)));
		}
	}
}
