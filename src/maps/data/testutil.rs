//! Test helpers: a headless world to build maps into, and a text dump of what was
//! built (colliders, meshes, materials, lights, interactables) to compare builds.

use std::collections::HashMap;

use bevy::{ecs::system::RunSystemOnce, light::DirectionalLight, light::PointLight, light::SpotLight, prelude::*, mesh::VertexAttributeValues};

use crate::{
	interact::{Action, Interactable},
	player::{Player, WorldCamera},
	world::Colliders
};

/// A world with the asset stores and resources the map builders use.
pub fn test_app() -> App {
	let mut app = App::new();
	app.add_plugins((MinimalPlugins, AssetPlugin::default()))
		.init_asset::<Mesh>()
		.init_asset::<StandardMaterial>()
		.init_asset::<Image>()
		.init_asset::<WorldAsset>()
		.init_resource::<Colliders>()
		.init_resource::<Player>();
	// What the game's camera plugin gives every mesh (since Bevy 0.17 it isn't on Mesh3d itself).
	app.register_required_components::<Mesh3d, Visibility>();
	app.world_mut().spawn(WorldCamera);
	app
}

pub fn run<M>(
	app: &mut App,
	system: impl IntoSystem<(), (), M> + 'static
) {
	app.world_mut().run_system_once(system).expect("system ran");
	app.world_mut().flush();
}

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

fn mesh_sig(m: &Mesh) -> String {
	let Some(VertexAttributeValues::Float32x3(pos)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else {
		return "mesh(no positions)".into();
	};
	let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
	for p in pos {
		lo = lo.min(Vec3::from(*p));
		hi = hi.max(Vec3::from(*p));
	}
	let uv = match m.attribute(Mesh::ATTRIBUTE_UV_0) {
		Some(VertexAttributeValues::Float32x2(uv)) => {
			let (mut su, mut sv) = (0.0f32, 0.0f32);
			for [u, v] in uv {
				su += u;
				sv += v;
			}
			format!(
				"uv({} {})",
				f(su / uv.len().max(1) as f32),
				f(sv / uv.len().max(1) as f32)
			)
		}
		_ => "uv(none)".into()
	};
	format!("mesh(n={} min={} max={} {})", pos.len(), v3(lo), v3(hi), uv)
}

fn color(c: Color) -> String {
	let c = c.to_srgba();
	format!("({} {} {} {})", f(c.red), f(c.green), f(c.blue), f(c.alpha))
}

fn mat_sig(m: &StandardMaterial) -> String {
	format!(
		"mat(color={} rough={} metal={} emissive=({} {} {}) tex={} uv=({} {}) alpha={:?})",
		color(m.base_color),
		f(m.perceptual_roughness),
		f(m.metallic),
		f(m.emissive.red),
		f(m.emissive.green),
		f(m.emissive.blue),
		m.base_color_texture.is_some(),
		f(m.uv_transform.matrix2.x_axis.x),
		f(m.uv_transform.matrix2.y_axis.y),
		m.alpha_mode
	)
}

/// One line per collider and per entity, in spawn order.
pub fn dump(app: &mut App) -> String {
	let world = app.world_mut();
	let mut out = String::new();
	for (i, c) in world.resource::<Colliders>().0.iter().enumerate() {
		out += &format!("collider {i} {} {}\n", v3(c.min), v3(c.max));
	}
	let mut ordinal: HashMap<Entity, usize> = HashMap::new();
	let mut q = world.query::<(
		Entity,
		&Transform,
		Option<&Mesh3d>,
		Option<&MeshMaterial3d<StandardMaterial>>,
		Option<&PointLight>,
		Option<&SpotLight>,
		Option<&DirectionalLight>,
		Option<&Interactable>,
		Option<&Visibility>,
		Option<&ChildOf>
	)>();
	let mut rows: Vec<_> = q.iter(world).map(|r| (r.0, r)).collect();
	rows.sort_by_key(|(e, _)| e.index());
	for (i, (e, _)) in rows.iter().enumerate() {
		ordinal.insert(*e, i);
	}
	for (_, (_, t, mesh, mat, point, spot, sun, inter, vis, parent)) in rows {
		let mut r = t.rotation;
		let first = [r.x, r.y, r.z, r.w].into_iter().find(|v| v.abs() > 1e-4).unwrap_or(1.0);
		if first < 0.0 {
			r = -r;
		}
		let mut line = format!(
			"entity t={} r=({} {} {} {}) s={}",
			v3(t.translation),
			f(r.x),
			f(r.y),
			f(r.z),
			f(r.w),
			v3(t.scale)
		);
		if let Some(p) = parent {
			line += &format!(" parent={}", ordinal[&p.parent()]);
		}
		if let Some(m) = mesh {
			let meshes = world.resource::<Assets<Mesh>>();
			line += &format!(" {}", meshes.get(&m.0).map(mesh_sig).unwrap_or_default());
		}
		if let Some(m) = mat {
			let mats = world.resource::<Assets<StandardMaterial>>();
			line += &format!(" {}", mats.get(&m.0).map(mat_sig).unwrap_or_default());
		}
		if let Some(p) = point {
			line += &format!(
				" point(color={} intensity={} range={} shadows={})",
				color(p.color),
				f(p.intensity),
				f(p.range),
				p.shadow_maps_enabled
			);
		}
		if let Some(s) = spot {
			line += &format!(
				" spot(color={} intensity={} range={} inner={} outer={} shadows={})",
				color(s.color),
				f(s.intensity),
				f(s.range),
				f(s.inner_angle),
				f(s.outer_angle),
				s.shadow_maps_enabled
			);
		}
		if let Some(d) = sun {
			line += &format!(
				" sun(color={} illuminance={} shadows={})",
				color(d.color),
				f(d.illuminance),
				d.shadow_maps_enabled
			);
		}
		if let Some(i) = inter {
			let what = match &i.action {
				Action::ToggleLight(e) => format!("toggle({})", ordinal.get(e).copied().unwrap_or(usize::MAX)),
				Action::Message(m) => format!("message({m:?})"),
				Action::Story(s) => format!("story({s:?})")
			};
			line += &format!(
				" interact({:?} {} {} {what})",
				i.prompt,
				v3(i.bounds.min),
				v3(i.bounds.max)
			);
		}
		if let Some(v) = vis {
			line += &format!(" vis={v:?}");
		}
		out += &line;
		out += "\n";
	}
	if let Some(c) = world.get_resource::<ClearColor>() {
		out += &format!("clear {}\n", color(c.0));
	}
	if let Some(a) = world.get_resource::<GlobalAmbientLight>() {
		out += &format!("ambient {} {}\n", color(a.color), f(a.brightness));
	}
	out
}

/// Equal when every token matches, numbers within a small tolerance.
pub fn same(
	a: &str,
	b: &str
) -> Result<(), String> {
	let (la, lb): (Vec<_>, Vec<_>) = (a.lines().collect(), b.lines().collect());
	if la.len() != lb.len() {
		return Err(format!("{} lines vs {} lines", la.len(), lb.len()));
	}
	for (n, (x, y)) in la.iter().zip(&lb).enumerate() {
		let tok = |s: &str| {
			s.split(|c: char| c.is_whitespace() || "()=".contains(c))
				.filter(|t| !t.is_empty())
				.map(String::from)
				.collect::<Vec<_>>()
		};
		let (tx, ty) = (tok(x), tok(y));
		let ok = tx.len() == ty.len()
			&& tx
				.iter()
				.zip(&ty)
				.all(|(p, q)| match (p.parse::<f32>(), q.parse::<f32>()) {
					(Ok(p), Ok(q)) => (p - q).abs() <= 0.0025 + 1e-3 * p.abs().max(q.abs()),
					_ => p == q
				});
		if !ok {
			return Err(format!("line {}:\n  left:  {x}\n  right: {y}", n + 1));
		}
	}
	Ok(())
}
