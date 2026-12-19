//! `--zfight-scan`: find coplanar, overlapping, same-facing faces (what flickers as z-fighting).
//!
//! Once the world has settled, every box (24-vertex) and quad (4-vertex) mesh whose rotation is a
//! multiple of 90 degrees becomes a set of axis-aligned faces; two faces on the same plane
//! (within `EPS`), facing the same way, with overlapping area, are reported. Prints to stdout
//! and writes `docs/zfight-scan.txt`, then quits.

use std::fmt::Write as _;

use bevy::{app::AppExit, prelude::*, camera::primitives::Aabb as MeshAabb};

/// Faces closer than this along their normal count as the same plane (meters).
const EPS: f32 = 0.012;
/// Overlap smaller than this (square meters) is ignored.
const MIN_AREA: f32 = 0.002;
const SETTLE: u32 = 120;
const MAX_LINES: usize = 20000;

pub struct ZFightPlugin;

impl Plugin for ZFightPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(Update, order_decals);
		if std::env::args().any(|a| a == "--zfight-scan") {
			app.add_systems(Update, scan);
		}
	}
}

#[derive(Clone)]
struct Item {
	min:  Vec3,
	max:  Vec3,
	quad: bool,
	mat:  Option<AssetId<StandardMaterial>>
}

/// A face: its plane axis, coordinate, facing sign (0 = both sides, a quad) and extents on the other two axes.
struct Face {
	axis: usize,
	at:   f32,
	sign: i8,
	lo:   [f32; 2],
	hi:   [f32; 2],
	item: usize
}

fn others(axis: usize) -> [usize; 2] {
	[(axis + 1) % 3, (axis + 2) % 3]
}

fn faces(
	it: &Item,
	i: usize,
	out: &mut Vec<Face>
) {
	for axis in 0..3 {
		let [a, b] = others(axis);
		let lo = [it.min[a], it.min[b]];
		let hi = [it.max[a], it.max[b]];
		if it.quad {
			if it.max[axis] - it.min[axis] < 0.001 {
				out.push(Face {
					axis,
					at: it.min[axis],
					sign: 0,
					lo,
					hi,
					item: i
				});
			}
		} else {
			out.push(Face {
				axis,
				at: it.min[axis],
				sign: -1,
				lo,
				hi,
				item: i
			});
			out.push(Face {
				axis,
				at: it.max[axis],
				sign: 1,
				lo,
				hi,
				item: i
			});
		}
	}
}

fn scan(
	mut frames: Local<u32>,
	meshes: Res<Assets<Mesh>>,
	q: Query<(
		&Mesh3d,
		&GlobalTransform,
		Option<&MeshAabb>,
		Option<&MeshMaterial3d<StandardMaterial>>
	)>,
	mut exit: MessageWriter<AppExit>
) {
	*frames += 1;
	if *frames < SETTLE {
		return;
	}
	let mut items: Vec<Item> = Vec::new();
	for (m, gt, aabb, mat) in &q {
		let (Some(mesh), Some(aabb)) = (meshes.get(&m.0), aabb) else {
			continue;
		};
		let n = mesh.count_vertices();
		if n != 24 && n != 4 {
			continue;
		}
		let (s, r, t) = gt.to_scale_rotation_translation();
		let rm = Mat3::from_quat(r);
		let axis_aligned = rm
			.to_cols_array()
			.iter()
			.all(|v| v.abs() < 1e-3 || (v.abs() - 1.0).abs() < 1e-3);
		if !axis_aligned {
			continue;
		}
		let c: Vec3 = aabb.center.into();
		let h: Vec3 = aabb.half_extents.into();
		let wc = t + rm * (c * s);
		let wh = (rm * (h * s)).abs();
		let quad = n == 4;
		items.push(Item {
			min: wc - wh,
			max: wc + wh,
			quad,
			mat: mat.map(|m| m.0.id())
		});
	}
	let mut fs: Vec<Face> = Vec::new();
	for (i, it) in items.iter().enumerate() {
		faces(it, i, &mut fs);
	}
	// Bucket by axis, sorted by plane coordinate, then compare within EPS.
	let mut hits: Vec<(f32, String)> = Vec::new();
	for axis in 0..3 {
		let mut v: Vec<&Face> = fs.iter().filter(|f| f.axis == axis).collect();
		v.sort_by(|a, b| a.at.total_cmp(&b.at));
		for i in 0..v.len() {
			for j in i + 1..v.len() {
				let (a, b) = (v[i], v[j]);
				if b.at - a.at > EPS {
					break;
				}
				if a.item == b.item || (a.sign != 0 && b.sign != 0 && a.sign != b.sign) {
					continue;
				}
				let w = (a.hi[0].min(b.hi[0]) - a.lo[0].max(b.lo[0])).max(0.0);
				let d = (a.hi[1].min(b.hi[1]) - a.lo[1].max(b.lo[1])).max(0.0);
				// Two quads (or a quad on a face with the box behind it) are normal decal stacks only when apart;
				// report everything within EPS.
				if w * d < MIN_AREA {
					continue;
				}
				let (ia, ib) = (&items[a.item], &items[b.item]);
				let at = |f: &Face, lo: f32, hi: f32| {
					let [p, q] = others(f.axis);
					let mut x = [0.0f32; 3];
					x[f.axis] = f.at;
					x[p] = lo;
					x[q] = hi;
					Vec3::from(x)
				};
				let ctr = at(
					a,
					(a.lo[0].max(b.lo[0]) + a.hi[0].min(b.hi[0])) * 0.5,
					(a.lo[1].max(b.lo[1]) + a.hi[1].min(b.hi[1])) * 0.5
				);
				// Buried: the spot just outside the face is inside some other solid box, so nobody sees it.
				let out_sign = if a.sign != 0 { a.sign } else { b.sign };
				if out_sign != 0 {
					let mut p = ctr;
					p[axis] += out_sign as f32 * 0.03;
					let buried = items.iter().enumerate().any(|(k, o)| {
						!o.quad && k != a.item && k != b.item && p.cmpgt(o.min).all() && p.cmplt(o.max).all()
					});
					if buried {
						continue;
					}
				}
				let ax = ["x", "y", "z"][axis];
				let same = ia.mat.is_some() && ia.mat == ib.mat;
				let kind = |it: &Item| if it.quad { "quad" } else { "box" };
				hits.push((
					if same { w * d * 1e-3 } else { w * d },
					format!(
						"{ax}={:.3} gap {:.1}mm area {:.2}m2 at ({:.2}, {:.2}, {:.2}){}: {} [{:.2},{:.2},{:.2}..{:.2},{:.2},{:.2}] vs {} [{:.2},{:.2},{:.2}..{:.2},{:.2},{:.2}]",
						a.at,
						(b.at - a.at) * 1000.0,
						w * d,
						ctr.x,
						ctr.y,
						ctr.z,
						if same { " SAME-MATERIAL" } else { "" },
						kind(ia),
						ia.min.x,
						ia.min.y,
						ia.min.z,
						ia.max.x,
						ia.max.y,
						ia.max.z,
						kind(ib),
						ib.min.x,
						ib.min.y,
						ib.min.z,
						ib.max.x,
						ib.max.y,
						ib.max.z
					)
				));
			}
		}
	}
	hits.sort_by(|a, b| b.0.total_cmp(&a.0));
	let mut s = format!(
		"zfight-scan: {} meshes, {} faces, {} coplanar overlaps (eps {}mm, min {}m2); worst first\n",
		items.len(),
		fs.len(),
		hits.len(),
		EPS * 1000.0,
		MIN_AREA
	);
	for (_, l) in hits.iter().take(MAX_LINES) {
		let _ = writeln!(s, "{l}");
	}
	print!("{s}");
	let _ = std::fs::write("docs/zfight-scan.txt", &s);
	exit.write(AppExit::Success);
}

/// Blended quads (decals: stains, graffiti, mould) stacked on the same wall have no depth to sort by,
/// so the order they draw in flips with the camera. Give each decal material its own sort bias so the
/// order is fixed (the sort bias never touches the depth test; the 4-6 mm lift in the maps does that).
fn order_decals(
	q: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>), (Added<MeshMaterial3d<StandardMaterial>>, Without<crate::journey::land::Country>, Without<crate::journey::Laid>)>,
	meshes: Res<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut done: Local<std::collections::HashSet<AssetId<StandardMaterial>>>
) {
	for (m, mat) in &q {
		let id = mat.0.id();
		if done.contains(&id) || meshes.get(&m.0).is_none_or(|m| m.count_vertices() != 4) {
			continue;
		}
		let Some(sm) = mats.get(id) else { continue };
		if sm.alpha_mode != AlphaMode::Blend || sm.depth_bias != 0.0 || sm.unlit {
			continue;
		}
		done.insert(id);
		let n = done.len();
		if let Some(mut sm) = mats.get_mut(id) {
			// Distinct per material kind, small enough not to reorder against other geometry.
			sm.depth_bias = 0.002 * ((n % 13) as f32 + 1.0);
		}
	}
}
