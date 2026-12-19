//! The Hollow Gentleman: the rare one. Most trips through the backrooms you never meet
//! him. When he does turn up he is somewhere behind you, a tall man in a black suit.
//! While you watch him he walks at you slowly, arms hanging; look away (or let a wall get
//! between you) and he comes much faster, though still slower than you walk. Get far
//! enough off, or reach the safe room, and he is gone.
//!
//! The model (assets/models/hollow_gentleman) is slimmed down to 45k triangles and
//! skinned to nine joints (`rig.bin`) swung by `animate`. It is decoded on a thread the
//! first time you come down here. Without the files there is no gentleman. Like everything else down here he runs on each machine against
//! its own player.

use std::{
	collections::VecDeque,
	sync::{mpsc::Receiver, Mutex}
};

use bevy::{asset::RenderAssetUsages, prelude::*, mesh::skinning::SkinnedMesh, mesh::skinning::SkinnedMeshInverseBindposes, mesh::Indices, mesh::VertexAttributeValues, camera::primitives::Aabb, render::render_resource::Face, render::render_resource::PrimitiveTopology};

use super::{levels, Backrooms, Level};
use crate::{
	characters::{
		clips::Act,
		gait::{Gait, Mood}
	},
	guard::Guard,
	player::{Player, WorldCamera},
	story::{Outcome, Story, Subtitles},
	textures::Rng
};

/// Seconds down here between rolls, and the chance each one brings him: about one
/// meeting in eight minutes of wandering.
const ROLL_EVERY: f32 = 60.0;
const CHANCE: f32 = 0.12;
/// He turns up this far off (metres).
const NEAR: f32 = 13.0;
const FAR: f32 = 27.0;
/// Metres per second while you watch him, and while you don't (you walk at 5.4).
pub const STALK: f32 = 1.3;
pub const SPEED: f32 = 4.8;
const REACH: f32 = 0.95;
/// He gives up this far off, or after this long; only ever leaves unseen.
const LOSE: f32 = 42.0;
const STAY: f32 = 90.0;
/// Standing still before he first moves.
const FIRST_WAIT: f32 = 2.5;
/// Radians of walk cycle per metre.
pub const STRIDE: f32 = 3.45;
/// Cosine of how far off the middle of the view still counts as seen (about 57 degrees).
const SEEN_COS: f32 = 0.55;

#[derive(Component)]
pub struct Gentleman {
	pub level:  usize,
	pub pos:    Vec3,
	pub path:   VecDeque<usize>,
	pub replan: f32,
	/// Seconds until he may move.
	pub wait:   f32,
	pub age:    f32,
	/// Metres per second now (eased), and where he is in his walk.
	pub pace:   f32,
	pub phase:  f32,
	/// How much wider than his usual his steps are.
	pub wide:   f32
}

impl Gentleman {
	/// Standing at `pos`, about to come.
	pub fn at(pos: Vec3) -> Self {
		Gentleman {
			level: usize::MAX,
			pos,
			path: VecDeque::new(),
			replan: 0.0,
			wait: FIRST_WAIT,
			age: 0.0,
			pace: 0.0,
			phase: 0.0,
			wide: 1.0
		}
	}

	/// How far his legs swing now (radians from straight down).
	pub fn swing(&self) -> f32 {
		0.4 * (self.pace / STALK).clamp(0.0, 1.25) * self.wide
	}
}

/// He's up in the school (maps/school/tallman.rs walks him), not down here.
#[derive(Component)]
pub struct Above;

/// One of his joints: whose, which (see `rig.bin`: 0 the body, then hip, knee, shoulder
/// and elbow for each side).
#[derive(Component)]
pub struct Bone(Entity, usize);

type Parts = (Mesh, Vec<Vec3>, Image, Image, Image);

#[derive(Clone)]
pub struct Built {
	mesh:   Handle<Mesh>,
	mat:    Handle<StandardMaterial>,
	joints: Vec<Vec3>,
	binds:  Handle<SkinnedMeshInverseBindposes>
}

#[derive(Default)]
pub enum Model {
	#[default]
	None,
	Loading(Mutex<Receiver<Option<Parts>>>),
	Ready(Built),
	Missing
}

/// Read `body.bin`: "HGM1", vertex and index counts, then position/normal/uv floats and
/// u32 indices. Feet at the origin.
pub fn body(b: &[u8]) -> Option<Mesh> {
	let u = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?));
	if b.get(..4)? != b"HGM1" {
		return None;
	}
	let (nv, ni) = (u(4)? as usize, u(8)? as usize);
	if b.len() != 12 + nv * 32 + ni * 4 {
		return None;
	}
	let f = |v: usize, k: usize| f32::from_bits(u(12 + v * 32 + k * 4).unwrap_or(0));
	let pos: Vec<[f32; 3]> = (0..nv).map(|v| [f(v, 0), f(v, 1), f(v, 2)]).collect();
	let nrm: Vec<[f32; 3]> = (0..nv).map(|v| [f(v, 3), f(v, 4), f(v, 5)]).collect();
	let uv: Vec<[f32; 2]> = (0..nv).map(|v| [f(v, 6), f(v, 7)]).collect();
	let idx: Vec<u32> = (0..ni).filter_map(|i| u(12 + nv * 32 + i * 4)).collect();
	let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
		.with_inserted_indices(Indices::U32(idx));
	m.generate_tangents().ok()?;
	Some(m)
}

/// Read `rig.bin`: the joints' places, then four joint numbers and weights a vertex.
fn rig(
	b: &[u8],
	mesh: &mut Mesh
) -> Option<Vec<Vec3>> {
	let f = |o: usize| Some(f32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?));
	let nj = u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize;
	let base = 4 + nj * 12;
	let nv = mesh.count_vertices();
	if b.len() != base + nv * 20 {
		return None;
	}
	let joints = (0..nj)
		.map(|j| Some(Vec3::new(f(4 + j * 12)?, f(8 + j * 12)?, f(12 + j * 12)?)))
		.collect::<Option<Vec<_>>>()?;
	let at = |v: usize| base + v * 20;
	let which: Vec<[u16; 4]> = (0..nv)
		.map(|v| std::array::from_fn(|k| u16::from(b[at(v) + k]).min(nj as u16 - 1)))
		.collect();
	let weight: Vec<[f32; 4]> = (0..nv)
		.map(|v| std::array::from_fn(|k| f(at(v) + 4 + k * 4).unwrap_or(0.0)))
		.collect();
	mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(which));
	mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weight);
	Some(joints)
}

fn load() -> Option<Parts> {
	let dir = crate::photo::assets_dir().join("models/hollow_gentleman");
	let mut mesh = body(&std::fs::read(dir.join("body.bin")).ok()?)?;
	let joints = rig(&std::fs::read(dir.join("rig.bin")).ok()?, &mut mesh)?;
	Some((
		mesh,
		joints,
		crate::photo::load_image(&dir.join("color.jpg"), true)?,
		crate::photo::load_image(&dir.join("normal.jpg"), false)?,
		crate::photo::load_image(&dir.join("rough.jpg"), false)?
	))
}

impl Model {
	/// Start loading, or collect what the thread has finished.
	pub fn poll(
		&mut self,
		meshes: &mut Assets<Mesh>,
		mats: &mut Assets<StandardMaterial>,
		images: &mut Assets<Image>,
		binds: &mut Assets<SkinnedMeshInverseBindposes>
	) -> Option<Built> {
		let next = match self {
			Model::None => {
				let (tx, rx) = std::sync::mpsc::channel();
				std::thread::spawn(move || tx.send(load()));
				Model::Loading(Mutex::new(rx))
			}
			Model::Loading(rx) => match rx.lock().unwrap().try_recv() {
				Ok(Some((mesh, joints, color, normal, rough))) => Model::Ready(Built {
					mesh: meshes.add(mesh),
					binds: binds.add(SkinnedMeshInverseBindposes::from(
						joints.iter().map(|j| Mat4::from_translation(-*j)).collect::<Vec<_>>()
					)),
					joints,
					mat: mats.add(StandardMaterial {
						base_color_texture: Some(images.add(color)),
						normal_map_texture: Some(images.add(normal)),
						metallic_roughness_texture: Some(images.add(rough)),
						perceptual_roughness: 1.0,
						metallic: 0.0,
						cull_mode: Some(Face::Back),
						..default()
					})
				}),
				Err(std::sync::mpsc::TryRecvError::Empty) => return None,
				_ => {
					warn!("backrooms: no gentleman (assets/models/hollow_gentleman)");
					Model::Missing
				}
			},
			Model::Ready(b) => return Some(b.clone()),
			Model::Missing => return None
		};
		*self = next;
		None
	}
}

/// Whether someone at `eye` looking along `look` sees a man standing at `at`.
fn seen(
	lv: &Level,
	eye: Vec3,
	look: Vec3,
	at: Vec3
) -> bool {
	let flat = Vec3::new(at.x - eye.x, 0.0, at.z - eye.z);
	if flat.length() < 0.5 {
		return true;
	}
	// His head, chest or feet inside the view...
	if ![0.2, 1.1, 1.9]
		.iter()
		.any(|h| (at + Vec3::Y * *h - eye).normalize_or_zero().dot(look) > SEEN_COS)
	{
		return false;
	}
	// ...and either side of him in the open.
	let side = flat.normalize().cross(Vec3::Y) * 0.3;
	[Vec3::ZERO, side, -side]
		.iter()
		.any(|s| lv.maze.line_clear(lv.to_cell(eye), lv.to_cell(at + *s)))
}

/// A floor cell the right distance off, out of sight.
fn place(
	lv: &Level,
	eye: Vec3,
	look: Vec3,
	rng: &mut Rng
) -> Option<Vec3> {
	let (cx, cy) = lv.to_cell(eye);
	let r = (FAR / lv.cell).ceil();
	(0..60).find_map(|_| {
		let (x, y) = (cx + rng.range(-r, r), cy + rng.range(-r, r));
		if !lv.maze.is_floor(x.floor() as i32, y.floor() as i32) {
			return None;
		}
		let p = lv.cell_pos(x as usize, y as usize);
		let d = Vec2::new(p.x - eye.x, p.z - eye.z).length();
		((NEAR..FAR).contains(&d) && !lv.in_safe(p) && !seen(lv, eye, look, p)).then_some(p)
	})
}

/// Him, with his joints under him: each hip and shoulder hangs from the body, each knee
/// and elbow from those.
pub fn build(
	commands: &mut Commands,
	b: &Built,
	him: Gentleman,
	with: impl Bundle
) {
	let at = him.pos;
	let root = commands
		.spawn((him, with, Gait::default(), Transform::from_translation(at), Visibility::default()))
		.id();
	let mut bones: Vec<Entity> = Vec::new();
	for (i, j) in b.joints.iter().enumerate() {
		let up = match i {
			0 => None,
			_ if i % 2 == 0 => Some(i - 1),
			_ => Some(0)
		};
		let e = commands
			.spawn((
				Bone(root, i),
				Transform::from_translation(*j - up.map_or(Vec3::ZERO, |u| b.joints[u])),
				Visibility::default()
			))
			.id();
		commands.entity(up.map_or(root, |u| bones[u])).add_child(e);
		bones.push(e);
	}
	let skin = commands
		.spawn((
			Mesh3d(b.mesh.clone()),
			MeshMaterial3d(b.mat.clone()),
			SkinnedMesh {
				inverse_bindposes: b.binds.clone(),
				joints:            bones
			},
			// Room for a full stride.
			Aabb::from_min_max(Vec3::new(-0.6, -0.1, -0.9), Vec3::new(0.6, 2.2, 0.9)),
			Transform::default()
		))
		.id();
	commands.entity(root).add_child(skin);
}

/// The guard's turns, for somebody who faces +Z rather than -Z.
fn about(q: Quat) -> Quat {
	Quat::from_xyzw(-q.x, q.y, -q.z, q.w)
}

/// His walk: long slow strides, the whole of him swaying. His arms are the guard's own
/// captured ones (`characters::gait`): loose as he comes, one up for you when he runs,
/// and his daze and his killing blow too.
pub fn animate(
	time: Res<Time>,
	story: Res<Story>,
	mut him: Query<(&Gentleman, &mut Gait, Option<&Guard>)>,
	mut bones: Query<(&Bone, &mut Transform)>
) {
	let (t, dt) = (time.elapsed_secs(), time.delta_secs());
	let holding = story.struggle.is_some();
	for (g, mut gait, _) in &mut him {
		gait.step(g.pos, dt, Mood::Normal);
		// (His left leg is furthest forward at three quarters of his walk.)
		gait.in_step(g.phase / std::f32::consts::TAU + 0.25);
	}
	for (_, mut gait, guard) in &mut him {
		gait.act(guard.map_or(Act::None, |g| g.act), dt);
	}
	for (b, mut tr) in &mut bones {
		let Ok((g, gait, guard)) = him.get(b.0) else { continue };
		let m = (g.pace / STALK).clamp(0.0, 1.25);
		let left = b.1 > 4;
		let p = g.phase + if left { std::f32::consts::PI } else { 0.0 };
		// He faces +Z: a negative turn about X swings a limb forward.
		tr.rotation = match (b.1, b.1.wrapping_sub(1) % 4) {
			(0, _) => Quat::from_rotation_z(g.phase.sin() * 0.035 * m + (t * 0.7).sin() * 0.008),
			(_, 0) => Quat::from_rotation_x(-p.sin() * g.swing()),
			(_, 1) => Quat::from_rotation_x((p + 1.3).sin().max(0.0) * 0.75 * m * g.wide),
			// Both hands on you.
			(_, 2) if holding && guard.is_some() => {
				let side = if left { -1.0 } else { 1.0 };
				let want = Quat::from_rotation_z(side * 0.12) * Quat::from_rotation_x(-1.15 + (t * 23.0 + p).sin() * 0.03);
				tr.rotation.slerp(want, 1.0 - (-dt * 14.0).exp())
			}
			(_, 3) if holding && guard.is_some() => tr.rotation.slerp(Quat::from_rotation_x(-0.5), 1.0 - (-dt * 14.0).exp()),
			(_, k) => {
				let pose = gait.pose(0.0);
				let i = usize::from(!left);
				let want = if k == 2 {
					(pose.spine * pose.shoulder[i]).slerp(pose.arm[0][i], pose.act)
				} else {
					pose.elbow[i].slerp(pose.arm[1][i], pose.act)
				};
				tr.rotation.slerp(about(want), 1.0 - (-dt * 18.0).exp())
			}
		};
	}
}

#[derive(Default)]
pub struct Rolls {
	t:      f32,
	rng:    Option<Rng>,
	warned: bool
}

#[allow(clippy::too_many_arguments)]
pub fn run(
	mut commands: Commands,
	time: Res<Time>,
	world: Res<Backrooms>,
	player: Res<Player>,
	pres: Res<super::spawn::Presence>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	mut story: ResMut<Story>,
	mut subs: ResMut<Subtitles>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>,
	mut model: Local<Model>,
	mut rolls: Local<Rolls>,
	mut him: Query<(Entity, &mut Gentleman, &mut Transform), Without<Above>>
) {
	let here = levels::level_at(player.pos);
	let lv = world.at(player.pos);
	let (Some(lv), Some(here), Ok(cam)) = (lv, here, cam.single()) else {
		for (e, ..) in &him {
			commands.entity(e).despawn();
		}
		return;
	};
	let Some(built) = model.poll(&mut meshes, &mut mats, &mut images, &mut binds) else {
		return;
	};
	let dt = time.delta_secs().min(0.05);
	let (eye, look) = (cam.translation(), cam.forward().as_vec3());
	let playing = story.outcome == Outcome::Playing && pres.fall.is_none();
	if him.is_empty() {
		if !playing || lv.in_safe(player.pos) {
			return;
		}
		let r = &mut *rolls;
		let rng = r.rng.get_or_insert_with(|| {
			let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
			Rng::new(now.map(|d| d.as_nanos() as u64).unwrap_or(7))
		});
		r.t += dt;
		let test = testing();
		if r.t < ROLL_EVERY && !test {
			return;
		}
		r.t = 0.0;
		if !test && !rng.chance(CHANCE) {
			return;
		}
		let Some(pos) = place(lv, eye, look, rng) else { return };
		info!("backrooms: the gentleman is here, level {here}, {:.0} m off", pos.distance(player.pos));
		build(
			&mut commands,
			&built,
			Gentleman {
				level: here,
				pos,
				path: VecDeque::new(),
				replan: 0.0,
				wait: FIRST_WAIT,
				age: 0.0,
				pace: 0.0,
				phase: 0.0,
				wide: 1.0
			},
			()
		);
		return;
	}
	for (e, mut g, mut tr) in &mut him {
		g.age += dt;
		let to = Vec2::new(player.pos.x - g.pos.x, player.pos.z - g.pos.z);
		let watched = seen(lv, eye, look, g.pos);
		if g.level != here || !watched && (to.length() > LOSE || g.age > STAY || lv.in_safe(player.pos)) {
			commands.entity(e).despawn();
			continue;
		}
		if watched && !rolls.warned && to.length() < 18.0 {
			rolls.warned = true;
			subs.say("...Don't look away from him.", 3.0);
		}
		g.wait -= dt;
		let going = playing && story.struggle.is_none() && !lv.in_safe(player.pos) && g.wait <= 0.0;
		let want = match (going, watched) {
			(false, _) => 0.0,
			(true, true) => STALK,
			(true, false) => SPEED
		};
		g.pace += (want - g.pace) * (1.0 - (-dt * 8.0).exp());
		if !going {
			continue;
		}
		g.replan -= dt;
		if g.replan <= 0.0 {
			g.replan = 0.5;
			g.path = lv.nav.graph.path(lv.nav.node_at(g.pos), lv.nav.node_at(player.pos));
		}
		// In the open, straight at you; else along the path.
		let aim = if g.path.is_empty() || lv.maze.line_clear(lv.to_cell(g.pos), lv.to_cell(player.pos)) {
			to
		} else {
			let next = lv.nav.graph.nodes[g.path[0]];
			let d = Vec2::new(next.x - g.pos.x, next.z - g.pos.z);
			if d.length() < 0.3 {
				g.path.pop_front();
			}
			d
		};
		let step = aim.normalize_or_zero() * (g.pace * dt).min(aim.length());
		g.pos += Vec3::new(step.x, 0.0, step.y);
		g.phase += step.length() * STRIDE;
		tr.translation = g.pos;
		tr.rotation = Quat::from_rotation_y(to.x.atan2(to.y));
		if to.length() < REACH && !crate::mods::god() {
			story.outcome = Outcome::Caught("The tall man reached you.".into());
		}
	}
}

pub fn testing() -> bool {
	std::env::args().any(|a| a == "--gentleman-test")
}

/// `--gentleman-test`: down to the yellow rooms, meet him face on and close up, check he
/// walks while watched, comes faster when he isn't, and that he catches you. Then quit.
#[allow(clippy::too_many_arguments)]
pub fn test(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut story: ResMut<Story>,
	mut pres: ResMut<super::spawn::Presence>,
	world: Res<Backrooms>,
	mut others: Query<&mut super::guards::Stalker>,
	mut goobers: Query<Entity, With<super::goober::Goober>>,
	mut him: Query<(&mut Gentleman, &mut Transform)>,
	mut st: Local<(f32, usize, Vec3)>,
	mut exit: MessageWriter<AppExit>
) {
	use bevy::render::view::screenshot::{save_to_disk, Screenshot};
	controls.locked = true;
	story.intro_done = true;
	story.intro_t = 10.0;
	if time.elapsed_secs() < 1.0 {
		return;
	}
	if levels::level_at(player.pos) != Some(0) || pres.fall.is_some() {
		if pres.fall.is_none() {
			pres.goto = Some(levels::Dest::Level(0, 0));
			pres.fall = Some(super::spawn::Fall::Warp(0.0));
		}
		return;
	}
	pres.cool = pres.cool.max(5.0);
	for mut o in &mut others {
		o.stun = 1000.0;
	}
	for e in &mut goobers {
		commands.entity(e).despawn();
	}
	let Some(lv) = world.level(0) else { return };
	let Ok((mut g, mut tr)) = him.single_mut() else {
		return;
	};
	let (c, d, _) = lv.maze.longest_corridor();
	let dir = Vec3::new(d.0 as f32, 0.0, d.1 as f32);
	let (t, step, mark) = &mut *st;
	*t += time.delta_secs();
	player.pos = lv.cell_pos(c.0, c.1);
	player.vel = Vec3::ZERO;
	let ahead = (-dir.x).atan2(-dir.z);
	let mut shot = |n: usize| {
		let _ = std::fs::create_dir_all("shots/backrooms");
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(format!("shots/backrooms/gentleman_{n}.png")));
	};
	let stand = player.pos;
	let mut put = |g: &mut Gentleman, off: f32| {
		g.pos = stand + dir * off;
		g.age = 0.0;
		tr.translation = g.pos;
		tr.rotation = Quat::from_rotation_y((-dir.x).atan2(-dir.z));
	};
	match *step {
		// Eight metres off, then close, both watched.
		0 => {
			player.yaw = ahead;
			player.pitch = 0.0;
			put(&mut g, 8.0);
			if *t > 4.0 {
				shot(0);
				(*t, *step) = (0.0, 1);
			}
		}
		1 => {
			put(&mut g, 1.7);
			player.pitch = 0.1;
			if *t > 1.5 {
				shot(1);
				(*t, *step) = (0.0, 7);
			}
		}
		// Walking at you, close enough to see his legs go: three frames of one stride.
		7 => {
			player.pitch = 0.0;
			put(&mut g, 6.0);
			if *t > 0.3 {
				(*t, *step) = (0.0, 8);
			}
		}
		8..=10 if *t > if *step == 8 { 1.2 } else { 0.35 } => {
			shot(*step - 5);
			(*t, *step) = (0.0, if *step == 10 { 2 } else { *step + 1 });
		}
		2 => {
			put(&mut g, 14.0);
			player.pitch = 0.0;
			*mark = g.pos;
			if *t > 0.5 {
				(*t, *step) = (0.0, 3);
			}
		}
		3 if *t > 3.0 => {
			shot(2);
			info!("gentleman-test: watched for 3 s, moved {:.2} m (want about 4)", g.pos.distance(*mark));
			(*t, *step) = (0.0, 4);
		}
		4 => {
			player.yaw = ahead + std::f32::consts::PI;
			if *t > 2.0 {
				info!("gentleman-test: unseen for 2 s more, moved {:.2} m in all (want about 13)", g.pos.distance(*mark));
				(*t, *step) = (0.0, 5);
			}
		}
		5 => {
			if story.outcome != Outcome::Playing || *t > 10.0 {
				info!("gentleman-test: after {:.1} s more: {}", *t, if story.outcome == Outcome::Playing { "NOT caught" } else { "caught" });
				(*t, *step) = (0.0, 6);
			}
		}
		6 if *t > 1.0 => {
			exit.write(AppExit::Success);
		}
		_ => {}
	}
}
