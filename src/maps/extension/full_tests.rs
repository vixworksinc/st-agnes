//! The whole extension (shell data, Rust rooms and furnishing, services, basement) against
//! `golden/full.txt`, the dump of what it built before its static layout moved to data.
//!
//! The dump is sorted, so how things are grouped and in which order they spawn does not
//! matter; only what exists, where, and what the seeded random numbers chose. Regenerate with
//! `GEN_GOLDEN=1 cargo test --release maps::extension::full_tests` (only when the map should change).

use bevy::{ecs::system::SystemState, prelude::*};

use super::*;
use crate::{maps::data::testutil::*, world::Colliders};

/// The same turn has two quaternions; pick the one whose first non-zero part is positive.
fn canon(q: Quat) -> Quat {
	let first = [q.x, q.y, q.z, q.w].into_iter().find(|v| v.abs() > 1e-4).unwrap_or(1.0);
	if first < 0.0 {
		-q
	} else {
		q
	}
}

/// One line per scene prop (its model file and placement), colliders without their index,
/// and what `Ext` hands the story.
pub(super) fn full_dump(seed: u64) -> String {
	let mut app = test_app();
	let mut kit = app
		.world_mut()
		.resource_scope(|world, mut mats: Mut<Assets<StandardMaterial>>| {
			structure_tests::test_kit(&mut mats, world.resource::<AssetServer>())
		});
	// The lists the random furnishing picks from, each choice told apart by its colour or size.
	app.world_mut()
		.resource_scope(|world, mut mats: Mut<Assets<StandardMaterial>>| {
			let mut meshes = world.resource_mut::<Assets<Mesh>>();
			let mut mat = |i: f32| {
				mats.add(StandardMaterial {
					base_color: Color::srgb(i * 0.1, 0.5, 1.0 - i * 0.1),
					..default()
				})
			};
			kit.paper = (0..3).map(|i| mat(i as f32)).collect();
			kit.stains = (3..6).map(|i| mat(i as f32)).collect();
			kit.moulds = (6..9).map(|i| mat(i as f32)).collect();
			kit.tags = (1..4).map(|i| mat(i as f32 + 0.5)).collect();
			kit.floors = kit.walls[..3].to_vec();
			kit.rocks = (1..4).map(|i| meshes.add(Cuboid::new(i as f32, 1.0, 0.5))).collect();
			kit.paper_mesh = meshes.add(Cuboid::new(0.2, 0.01, 0.3));
		});
	let mut state: SystemState<(Commands, ResMut<Assets<Mesh>>, ResMut<Colliders>)> = SystemState::new(app.world_mut());
	let ext = {
		let (mut commands, mut meshes, mut colliders) = state.get_mut(app.world_mut());
		let mut b = Builder {
			commands:  &mut commands,
			meshes:    &mut meshes,
			colliders: &mut colliders.0
		};
		build(&mut b, &kit, &mut Rng::new(seed))
	};
	state.apply(app.world_mut());
	app.world_mut().flush();
	let mut lines: Vec<String> = Vec::new();
	for l in dump(&mut app).lines() {
		match l.strip_prefix("collider ") {
			Some(r) => lines.push(format!("collider {}", r.split_once(' ').map(|x| x.1).unwrap_or(""))),
			// Entity lines hold ordinals (parent=n) that depend on spawn order: drop them.
			None => lines.push(l.split(" parent=").next().unwrap_or(l).to_string())
		}
	}
	let world = app.world_mut();
	let mut q = world.query::<(&WorldAssetRoot, &Transform)>();
	for (scene, t) in q.iter(world) {
		let path = scene.0.path().map(|p| p.to_string()).unwrap_or_default();
		let r = canon(t.rotation);
		lines.push(format!(
			"scene {path} t=({:.3} {:.3} {:.3}) r=({:.3} {:.3} {:.3} {:.3}) s=({:.3} {:.3} {:.3})",
			t.translation.x, t.translation.y, t.translation.z, r.x, r.y, r.z, r.w, t.scale.x, t.scale.y, t.scale.z
		));
	}
	let mut q = world.query::<(
		&Mesh3d,
		&MeshMaterial3d<StandardMaterial>,
		&Transform,
		Has<bevy::light::NotShadowCaster>
	)>();
	for (mesh, mat, t, no_shadow) in q.iter(world) {
		// Meshes of model files (the modular kits) are known by their asset path.
		let Some(path) = mesh.0.path() else { continue };
		let r = canon(t.rotation);
		lines.push(format!(
			"piece {path} {} t=({:.3} {:.3} {:.3}) r=({:.3} {:.3} {:.3} {:.3}) s=({:.3} {:.3} {:.3}) shadow={}",
			mat.0.path().map(|p| p.to_string()).unwrap_or_default(),
			t.translation.x,
			t.translation.y,
			t.translation.z,
			r.x,
			r.y,
			r.z,
			r.w,
			t.scale.x,
			t.scale.y,
			t.scale.z,
			!no_shadow
		));
	}
	lines.sort();
	let mut out = lines.join("\n") + "\n";
	let fmt = |v: Vec3| format!("({:.3} {:.3} {:.3})", v.x, v.y, v.z);
	for v in &ext.vents {
		out += &format!(
			"vent mouth={} eye={} yaw={:.3} bounds={} {}\n",
			fmt(v.mouth),
			fmt(v.eye),
			v.yaw,
			fmt(v.bounds.min),
			fmt(v.bounds.max)
		);
	}
	out += &format!("panes {}\n", ext.panes.len());
	for p in &ext.panes {
		out += &format!("pane col={} {} {}\n", p.1, fmt(p.2.min), fmt(p.2.max));
	}
	for (n, a) in &ext.rooms {
		out += &format!("room {n} {} {}\n", fmt(a.min), fmt(a.max));
	}
	for (i, n) in ext.nodes.iter().enumerate() {
		out += &format!("node {i} {}\n", fmt(*n));
	}
	for e in &ext.edges {
		out += &format!("edge {} {}\n", e.0, e.1);
	}
	out += &format!("hall_link {}\n", ext.hall_link);
	for a in &ext.dust {
		out += &format!("dust {} {}\n", fmt(a.min), fmt(a.max));
	}
	for s in &ext.signs {
		out += &format!(
			"sign {:?} at={} facing={} cap={:.3} style={:?} center={} cols={} skew={:.3} seed={}\n",
			s.lines,
			fmt(s.at),
			fmt(s.facing),
			s.cap,
			s.style,
			s.center,
			s.cols,
			s.skew,
			s.seed
		);
	}
	out
}

#[test]
fn the_whole_extension_is_what_it_was() {
	let got = full_dump(7);
	let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/maps/extension/golden/full.txt");
	if std::env::var("GEN_GOLDEN").is_ok_and(|v| v == "1") {
		std::fs::write(path, &got).unwrap();
		return;
	}
	let want = std::fs::read_to_string(path).expect("golden/full.txt (GEN_GOLDEN=1 writes it)");
	if let Err(e) = same(&got, &want) {
		std::fs::write("/tmp/claude-1000/s/031939196965/scratchpad/full.actual.txt", &got).ok();
		panic!("the extension differs from the golden: {e}");
	}
}
