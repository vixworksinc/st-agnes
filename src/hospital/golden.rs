//! Test support for the outside and the hospital: a dump of what was built that does not care how the
//! entities are nested or in what order they were spawned (a data map hangs a vehicle's parts off one
//! node, the old Rust code spawned them loose). Every mesh is listed with its world transform.
//! `GEN_GOLDEN=1 cargo test --release golden` rewrites the golden files from the current code.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::{maps::data::testutil::same, world::Colliders};

fn f(v: f32) -> String {
	let s = format!("{v:.3}");
	if s == "-0.000" {
		"0.000".into()
	} else {
		s
	}
}

fn v3(v: Vec3) -> String {
	format!("({} {} {})", f(v.x), f(v.y), f(v.z))
}

fn world_transform(
	e: Entity,
	local: &HashMap<Entity, (Transform, Option<Entity>)>
) -> Transform {
	let (t, parent) = local[&e];
	match parent {
		Some(p) if local.contains_key(&p) => world_transform(p, local).mul_transform(t),
		_ => t
	}
}

/// One sorted line per collider and per mesh, with world transforms.
pub fn flat_dump(app: &mut App) -> String {
	let world = app.world_mut();
	let mut lines: Vec<String> = Vec::new();
	for c in &world.resource::<Colliders>().0 {
		lines.push(format!("collider {} {}", v3(c.min), v3(c.max)));
	}
	let mut local: HashMap<Entity, (Transform, Option<Entity>)> = HashMap::new();
	let mut q = world.query::<(Entity, &Transform, Option<&ChildOf>)>();
	for (e, t, p) in q.iter(world) {
		local.insert(e, (*t, p.map(|p| p.parent())));
	}
	let mut q = world.query::<(
		Entity,
		&Mesh3d,
		Option<&MeshMaterial3d<StandardMaterial>>,
		Option<&bevy::pbr::NotShadowCaster>
	)>();
	let rows: Vec<_> = q
		.iter(world)
		.map(|(e, m, mat, ns)| (e, m.0.clone(), mat.cloned(), ns.is_some()))
		.collect();
	for (e, mesh, mat, no_shadow) in rows {
		let t = world_transform(e, &local);
		let mut r = t.rotation;
		let first = [r.x, r.y, r.z, r.w].into_iter().find(|v| v.abs() > 1e-4).unwrap_or(1.0);
		if first < 0.0 {
			r = -r;
		}
		let mut line = format!(
			"mesh t={} r=({} {} {} {}) s={}",
			v3(t.translation),
			f(r.x),
			f(r.y),
			f(r.z),
			f(r.w),
			v3(t.scale)
		);
		match mesh.path() {
			Some(p) => line += &format!(" asset({p})"),
			None => {
				let meshes = world.resource::<Assets<Mesh>>();
				if let Some(m) = meshes.get(&mesh) {
					line += &format!(" {}", mesh_sig(m));
				}
			}
		}
		if let Some(mat) = mat {
			match mat.0.path() {
				Some(p) => line += &format!(" matasset({p})"),
				None => {
					let mats = world.resource::<Assets<StandardMaterial>>();
					if let Some(m) = mats.get(&mat.0) {
						line += &format!(
							" mat(color={} rough={} metal={} tex={} alpha={:?})",
							color(m.base_color),
							f(m.perceptual_roughness),
							f(m.metallic),
							m.base_color_texture.is_some(),
							m.alpha_mode
						);
					}
				}
			}
		}
		if no_shadow {
			line += " noshadow";
		}
		lines.push(line);
	}
	lines.sort();
	lines.join("\n") + "\n"
}

fn color(c: Color) -> String {
	let c = c.to_srgba();
	format!("({} {} {} {})", f(c.red), f(c.green), f(c.blue), f(c.alpha))
}

fn mesh_sig(m: &Mesh) -> String {
	use bevy::render::mesh::VertexAttributeValues;
	let Some(VertexAttributeValues::Float32x3(pos)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else {
		return "mesh(no positions)".into();
	};
	let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
	for p in pos {
		lo = lo.min(Vec3::from(*p));
		hi = hi.max(Vec3::from(*p));
	}
	format!("mesh(n={} min={} max={})", pos.len(), v3(lo), v3(hi))
}

/// Compare `dump` with `src/maps/data/golden/<name>.txt`, or write it with `GEN_GOLDEN=1`.
pub fn check_golden(
	name: &str,
	dump: &str
) {
	let path = format!("{}/src/maps/data/golden/{name}.txt", env!("CARGO_MANIFEST_DIR"));
	if std::env::var("GEN_GOLDEN").is_ok_and(|v| v == "1") {
		std::fs::write(&path, dump).expect("write golden");
		return;
	}
	let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
	if let Err(e) = same(dump, &want) {
		let out = format!("{}/target/golden-{name}.actual.txt", env!("CARGO_MANIFEST_DIR"));
		let _ = std::fs::write(&out, dump);
		eprintln!("actual dump written to {out}");
		panic!("{name} differs from the original: {e}");
	}
}
