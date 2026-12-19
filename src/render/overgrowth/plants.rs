//! Scanned plants scattered on the ground round the building.

use super::*;

/// One mesh of a scanned plant set: (mesh, material).
pub(super) type Plant = (Handle<Mesh>, Handle<StandardMaterial>);

pub(super) fn plants(
	assets: &AssetServer,
	model: &str,
	n: usize
) -> Vec<Plant> {
	let path = format!("models/{model}/{model}.gltf");
	let mat: Handle<StandardMaterial> = assets.load(
		format!("{}#{}/std", path.clone(), GltfAssetLabel::Material {
			index:             0,
			is_scale_inverted: false
		})
	);
	(0..n)
		.map(|mesh| {
			(
				assets.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(path.clone())),
				mat.clone()
			)
		})
		.collect()
}

pub(super) fn spawn(
	b: &mut Builder,
	p: &Plant,
	at: Vec3,
	yaw: f32,
	scale: f32,
	shadow: bool
) {
	let mut e = b.commands.spawn((
		Mesh3d(p.0.clone()),
		MeshMaterial3d(p.1.clone()),
		Transform::from_translation(at)
			.with_rotation(Quat::from_rotation_y(yaw))
			.with_scale(Vec3::splat(scale))
	));
	if !shadow {
		e.insert(NotShadowCaster);
	}
}

/// The scanned plant sets scattered on the ground.
pub(super) struct Plants {
	pub(super) bushes:   Vec<Plant>,
	pub(super) small:    Vec<Plant>,
	pub(super) cover:    Vec<Plant>,
	pub(super) ferns:    Vec<Plant>,
	pub(super) nettles:  Vec<Plant>,
	pub(super) weeds:    Vec<Plant>,
	pub(super) grass:    Vec<Plant>,
	pub(super) stumps:   Vec<Plant>,
	pub(super) trunks:   Vec<Plant>,
	pub(super) roots:    Vec<Plant>,
	pub(super) branches: Vec<Plant>
}

/// The ground round the building: where plants may go and where they may not.
pub(super) struct Clearing {
	pub(super) ba:   Vec2,
	pub(super) bb:   Vec2,
	pub(super) lot:  (f32, f32, f32, f32),
	pub(super) shed: Vec2
}

impl Clearing {
	pub(super) fn new() -> Self {
		let (ba, bb) = crate::story::building();
		let lot = crate::hospital::LOT;
		let shed = Vec2::new(crate::outside::SHED.x, crate::outside::SHED.z);
		Clearing { ba, bb, lot, shed }
	}
	pub(super) fn near_wall(
		&self,
		p: Vec2
	) -> f32 {
		crate::outside::from_building(p.x, p.y)
	}
	pub(super) fn in_lot(
		&self,
		p: Vec2
	) -> bool {
		let (lx0, lz0, lx1, lz1) = self.lot;
		p.x > lx0 && p.x < lx1 && p.y > lz0 && p.y < lz1
	}
	pub(super) fn keep_out(
		&self,
		p: Vec2
	) -> bool {
		self.near_wall(p) < 0.4
			|| p.distance(self.shed) < 5.0
			|| p.distance(Vec2::new(1.5, -24.0)) < 2.5
			|| crate::outside::near_road(p, 1.5)
	}
	/// A random point between `lo` and `hi` metres from the walls, clear of the keep-out spots.
	pub(super) fn pick(
		&self,
		rng: &mut Rng,
		lo: f32,
		hi: f32
	) -> Option<Vec2> {
		let (ba, bb) = (self.ba, self.bb);
		for _ in 0..30 {
			let p = Vec2::new(rng.range(ba.x - hi, bb.x + hi), rng.range(ba.y - hi, bb.y + hi));
			let d = self.near_wall(p);
			if d >= lo && d <= hi && !self.keep_out(p) {
				return Some(p);
			}
		}
		None
	}
	pub(super) fn at(
		&self,
		p: Vec2
	) -> Vec3 {
		Vec3::new(p.x, -0.02, p.y)
	}
}

/// Scanned plants for the ground, loaded.
/// The shrubs' own glTF materials draw nothing here: give them a plain leaf material.
pub(super) fn load_plants(
	assets: &AssetServer,
	mats: &mut Assets<StandardMaterial>
) -> Plants {
	let leafy = |mats: &mut Assets<StandardMaterial>, model: &str, n: usize| -> Vec<Plant> {
		let m = mats.add(StandardMaterial {
			base_color_texture: Some(assets.load(format!("models/{model}/textures/{model}_diff_1k.png"))),
			alpha_mode: AlphaMode::Mask(0.5),
			perceptual_roughness: 0.75,
			reflectance: 0.3,
			double_sided: true,
			cull_mode: None,
			diffuse_transmission: 0.25,
			..default()
		});
		plants(assets, model, n)
			.into_iter()
			.map(|(mesh, _)| (mesh, m.clone()))
			.collect()
	};
	let bushes = leafy(mats, "shrub_02", 4);
	let small = leafy(mats, "shrub_03", 4);
	let cover = leafy(mats, "shrub_04", 1);
	let ferns = plants(assets, "fern_02", 4);
	let nettles = plants(assets, "nettle_plant", 6);
	let weeds = plants(assets, "weed_plant_02", 5);
	let grass = plants(assets, "grass_medium_01", 11);
	MASKED.lock().unwrap().push(grass[0].1.clone());
	let stumps = [plants(assets, "tree_stump_01", 1), plants(assets, "tree_stump_02", 1)].concat();
	let trunks = [
		plants(assets, "dead_tree_trunk", 1),
		plants(assets, "dead_tree_trunk_02", 1)
	]
	.concat();
	let roots = plants(assets, "root_cluster_01", 1);
	let branches = plants(assets, "dry_branches_medium_01", 3);
	Plants {
		bushes,
		small,
		cover,
		ferns,
		nettles,
		weeds,
		grass,
		stumps,
		trunks,
		roots,
		branches
	}
}

/// Bushes hugging the walls, and scattered out into the clearing.
pub(super) fn bushes(
	b: &mut Builder,
	rng: &mut Rng,
	c: &Clearing,
	pl: &Plants
) {
	let Plants {
		bushes, small, cover, ..
	} = pl;
	// Bushes hugging the walls, and scattered out into the clearing.
	for i in 0..150 {
		let Some(p) = (if i < 70 {
			c.pick(rng, 0.5, 2.5)
		} else {
			c.pick(rng, 3.0, 34.0)
		}) else {
			continue;
		};
		if c.in_lot(p) && !rng.chance(0.15) {
			continue;
		}
		let v = &bushes[(rng.f() * 4.0) as usize % 4];
		spawn(b, v, c.at(p), rng.range(0.0, 6.28), rng.range(0.75, 1.35), true);
	}
	for _ in 0..90 {
		let Some(p) = c.pick(rng, 0.4, 30.0) else { continue };
		if c.in_lot(p) {
			continue;
		}
		spawn(
			b,
			&small[(rng.f() * 4.0) as usize % 4],
			c.at(p),
			rng.range(0.0, 6.28),
			rng.range(1.6, 2.6),
			false
		);
	}
	for _ in 0..24 {
		let Some(p) = c.pick(rng, 0.4, 20.0) else { continue };
		if c.in_lot(p) {
			continue;
		}
		spawn(b, &cover[0], c.at(p), rng.range(0.0, 6.28), rng.range(1.6, 2.4), false);
	}
}

/// Ferns at the tree line, nettles in the corners and along the walls.
pub(super) fn ferns_and_nettles(
	b: &mut Builder,
	rng: &mut Rng,
	c: &Clearing,
	pl: &Plants
) {
	let Plants { ferns, nettles, .. } = pl;
	// Ferns at the tree line, nettles in the corners and along the walls.
	for _ in 0..140 {
		let Some(p) = c.pick(rng, 12.0, 38.0) else { continue };
		if c.in_lot(p) {
			continue;
		}
		spawn(
			b,
			&ferns[(rng.f() * 4.0) as usize % 4],
			c.at(p),
			rng.range(0.0, 6.28),
			rng.range(1.8, 3.0),
			false
		);
	}
	for _ in 0..110 {
		let Some(p) = c.pick(rng, 0.3, 8.0) else { continue };
		spawn(
			b,
			&nettles[(rng.f() * 6.0) as usize % 6],
			c.at(p),
			rng.range(0.0, 6.28),
			rng.range(3.0, 4.8),
			false
		);
	}
}

/// Grass tufts everywhere, and weeds up through the cracks in the car park.
pub(super) fn grass_and_weeds(
	b: &mut Builder,
	rng: &mut Rng,
	c: &Clearing,
	pl: &Plants
) {
	let Plants { weeds, grass, .. } = pl;
	let (lx0, lz0, lx1, lz1) = c.lot;
	for _ in 0..520 {
		let Some(p) = c.pick(rng, 0.2, 36.0) else { continue };
		if c.in_lot(p) && !rng.chance(0.3) {
			continue;
		}
		spawn(
			b,
			&grass[(rng.f() * 11.0) as usize % 11],
			c.at(p),
			rng.range(0.0, 6.28),
			rng.range(2.2, 3.6),
			false
		);
	}
	for _ in 0..90 {
		let p = Vec2::new(rng.range(lx0, lx1), rng.range(lz0, lz1));
		if c.keep_out(p) {
			continue;
		}
		spawn(
			b,
			&weeds[(rng.f() * 5.0) as usize % 5],
			Vec3::new(p.x, 0.0, p.y),
			rng.range(0.0, 6.28),
			rng.range(3.5, 5.5),
			false
		);
	}
}

/// Weeds, nettles and bushes crowding round every wreck, and sprouting from the bonnets.
pub(super) fn wreck_vegetation(
	b: &mut Builder,
	rng: &mut Rng,
	pl: &Plants,
	vehicles: &[(Vec3, f32, Vec3)]
) {
	let Plants {
		ferns,
		nettles,
		weeds,
		grass,
		small,
		..
	} = pl;
	for &(pos, yaw, size) in vehicles {
		let rot = Quat::from_rotation_y(yaw);
		let ring = |rng: &mut Rng, pad: f32| -> Vec3 {
			let (hw, hl) = (size.x * 0.5 + pad, size.z * 0.5 + pad);
			let t = rng.f() * 2.0 * (hw + hl);
			let l = if t < hw * 2.0 {
				Vec3::new(t - hw, 0.0, if rng.chance(0.5) { -hl } else { hl })
			} else {
				Vec3::new(if rng.chance(0.5) { -hw } else { hw }, 0.0, t - hw * 2.0 - hl)
			};
			pos + rot * l
		};
		for _ in 0..26 {
			let pad = rng.range(-0.1, 0.5);
			let p = ring(rng, pad);
			spawn(
				b,
				&grass[(rng.f() * 11.0) as usize % 11],
				Vec3::new(p.x, 0.0, p.z),
				rng.range(0.0, 6.28),
				rng.range(2.5, 4.0),
				false
			);
		}
		for _ in 0..9 {
			let pad = rng.range(0.0, 0.6);
			let p = ring(rng, pad);
			spawn(
				b,
				&nettles[(rng.f() * 6.0) as usize % 6],
				Vec3::new(p.x, 0.0, p.z),
				rng.range(0.0, 6.28),
				rng.range(3.5, 5.2),
				false
			);
		}
		for _ in 0..5 {
			let pad = rng.range(0.1, 0.5);
			let p = ring(rng, pad);
			spawn(
				b,
				&weeds[(rng.f() * 5.0) as usize % 5],
				Vec3::new(p.x, 0.0, p.z),
				rng.range(0.0, 6.28),
				rng.range(4.0, 6.0),
				false
			);
		}
		for _ in 0..3 {
			let pad = rng.range(0.2, 0.7);
			let p = ring(rng, pad);
			spawn(
				b,
				&ferns[(rng.f() * 4.0) as usize % 4],
				Vec3::new(p.x, 0.0, p.z),
				rng.range(0.0, 6.28),
				rng.range(2.0, 3.0),
				false
			);
		}
		// A shrub or two pressed against it.
		for _ in 0..2 {
			let p = ring(rng, 0.4);
			spawn(
				b,
				&small[(rng.f() * 4.0) as usize % 4],
				Vec3::new(p.x, 0.0, p.z),
				rng.range(0.0, 6.28),
				rng.range(1.4, 2.2),
				true
			);
		}
		// Grass and weeds rooted in the muck on the roof and bonnet.
		for _ in 0..4 {
			let l = Vec3::new(
				rng.range(-size.x * 0.35, size.x * 0.35),
				size.y,
				rng.range(-size.z * 0.4, size.z * 0.4)
			);
			spawn(
				b,
				&grass[(rng.f() * 11.0) as usize % 11],
				pos + rot * l,
				rng.range(0.0, 6.28),
				rng.range(1.5, 2.5),
				false
			);
		}
	}
}

/// Dead wood at the edge of the trees.
pub(super) fn dead_wood(
	b: &mut Builder,
	rng: &mut Rng,
	c: &Clearing,
	pl: &Plants
) {
	let Plants {
		stumps,
		trunks,
		roots,
		branches,
		..
	} = pl;
	for i in 0..44 {
		let Some(p) = c.pick(rng, 16.0, 38.0) else { continue };
		if c.in_lot(p) {
			continue;
		}
		let yaw = rng.range(0.0, 6.28);
		match i % 4 {
			0 => {
				spawn(b, &stumps[i / 4 % 2], c.at(p), yaw, rng.range(0.9, 1.4), true);
				b.invisible(
					Vec3::new(p.x - 0.6, 0.0, p.y - 0.6),
					Vec3::new(p.x + 0.6, 0.5, p.y + 0.6)
				);
			}
			1 if i < 30 => {
				let t = &trunks[i / 4 % 2];
				spawn(b, t, c.at(p), yaw, 1.0, true);
				b.invisible(
					Vec3::new(p.x - 1.0, 0.0, p.y - 1.0),
					Vec3::new(p.x + 1.0, 0.5, p.y + 1.0)
				);
			}
			2 if i < 20 => spawn(b, &roots[0], c.at(p), yaw, rng.range(0.8, 1.2), true),
			_ => spawn(b, &branches[i % 3], c.at(p), yaw, rng.range(1.0, 2.0), false)
		}
	}
}
