//! The material kit and the modular props the rooms are dressed with.

use super::*;

/// Materials and meshes borrowed from the hall.
pub struct Kit {
	pub walls:      Vec<Mat>,
	pub raw:        Mat,
	pub facade:     Mat,
	pub floor:      Mat,
	pub wood:       Mat,
	pub rust:       Mat,
	pub rebar:      Handle<StandardMaterial>,
	pub rubble:     Handle<StandardMaterial>,
	pub glass:      Handle<StandardMaterial>,
	pub pane:       Handle<StandardMaterial>,
	pub paper:      Vec<Handle<StandardMaterial>>,
	pub stains:     Vec<Handle<StandardMaterial>>,
	pub moulds:     Vec<Handle<StandardMaterial>>,
	pub tags:       Vec<Handle<StandardMaterial>>,
	pub rocks:      Vec<Handle<Mesh>>,
	pub paper_mesh: Handle<Mesh>,
	pub metal:      Handle<StandardMaterial>,
	pub fabric:     Handle<StandardMaterial>,
	/// A damaged concrete floor and a peeling ceiling (scans).
	pub floor2:     Mat,
	pub ceiling:    Mat,
	/// Choices for the upper rooms' floors.
	pub floors:     Vec<Mat>,
	pub duct:       Mat,
	pub grate:      Mat,
	pub lift:       Mat,
	pub props:      Props
}

/// Photo-scanned furniture and clutter (Poly Haven, CC0), real-world size.
pub struct Props {
	pub bed:           Handle<Scene>,
	pub wheelchair:    Handle<Scene>,
	pub desk:          Handle<Scene>,
	pub chair:         Handle<Scene>,
	pub plastic_chair: Handle<Scene>,
	pub rack:          Handle<Scene>,
	pub cart:          Handle<Scene>,
	pub drawer:        Handle<Scene>,
	pub bin:           Handle<Scene>,
	pub cardboard:     Handle<Scene>,
	pub crate_:        Handle<Scene>,
	pub can:           Handle<Scene>,
	pub bleach:        Handle<Scene>,
	pub broom:         Handle<Scene>,
	pub medkit:        Handle<Scene>,
	pub clipboard:     Handle<Scene>,
	pub binder:        Handle<Scene>,
	pub tv:            Handle<Scene>,
	pub lamp:          Handle<Scene>,
	pub fan:           Handle<Scene>,
	pub cement:        Handle<Scene>,
	pub trashbag:      Handle<Scene>,
	pub crutches:      Handle<Scene>,
	pub tape:          Handle<Scene>,
	pub aircon:        Handle<Scene>,
	pub wall_pipes:    Handle<Scene>,
	pub sofa:          Handle<Scene>,
	pub stool:         Handle<Scene>,
	pub extinguisher:  Handle<Scene>,
	pub wcrate:        Handle<Scene>,
	pub locker:        Handle<Scene>,
	pub cupboard:      Handle<Scene>,
	pub jerrycan:      Handle<Scene>,
	pub ladder:        Handle<Scene>,
	pub tube_light:    Handle<Scene>,
	pub picture:       Handle<Scene>,
	pub clock:         Handle<Scene>,
	pub bookshelf:     Handle<Scene>,
	pub steel_shelves: Handle<Scene>,
	pub fuse_box:      Handle<Scene>,
	pub nightstand:    Handle<Scene>,
	pub gallon:        Handle<Scene>,
	pub cleaner:       Handle<Scene>,
	pub boots:         Handle<Scene>,
	pub toolbox:       Handle<Scene>,
	pub plant:         Handle<Scene>,
	pub desk_lamp:     Handle<Scene>,
	pub socket:        Handle<Scene>,
	pub rocker:        Handle<Scene>,
	pub payphone:      Handle<Scene>,
	pub cage_light:    Handle<Scene>,
	pub wall_lamp:     Handle<Scene>,
	pub pcrate:        Handle<Scene>,
	pub crate2:        Handle<Scene>,
	pub wchair:        Handle<Scene>,
	pub oil_can:       Handle<Scene>,
	pub spray:         Handle<Scene>,
	pub books:         Handle<Scene>,
	pub alarm:         Handle<Scene>,
	pub generator:     Handle<Scene>,
	pub bucket:        Handle<Scene>,
	pub pot:           Handle<Scene>,
	pub side_table:    Handle<Scene>,
	pub megaphone:     Handle<Scene>,
	pub radio:         Handle<Scene>,
	// Single pieces out of the modular duct and pipe kits.
	pub duct:          Piece,
	pub duct_wire:     Piece,
	pub duct_vent:     Piece,
	pub round_duct:    Piece,
	pub round_brace:   Piece,
	pub thin_pipe:     Piece,
	pub thin_pvc:      Piece,
	pub thin_support:  Piece,
	pub riser:         Piece,
	pub riser_short:   Piece,
	pub riser_pvc:     Piece,
	pub valve:         Piece
}

/// One mesh of a modular kit: its primitives and their materials.
pub struct Piece(pub Vec<(Handle<Mesh>, Handle<StandardMaterial>)>);

/// Spawn a kit piece; `shadow` off for the thin stuff.
pub(super) fn place(
	b: &mut Builder,
	p: &Piece,
	t: Transform,
	shadow: bool
) {
	for (mesh, mat) in &p.0 {
		let mut e = b.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t));
		if !shadow {
			e.insert(bevy::light::NotShadowCaster);
		}
	}
}

pub(super) fn piece(
	assets: &AssetServer,
	model: &str,
	mesh: usize,
	mats: &[usize]
) -> Piece {
	let path = format!("models/{model}/{model}.gltf");
	Piece(
		mats.iter()
			.enumerate()
			.map(|(primitive, &index)| {
				(
					assets.load(GltfAssetLabel::Primitive { mesh, primitive }.from_asset(path.clone())),
					assets.load(
						GltfAssetLabel::Material {
							index,
							is_scale_inverted: false
						}
						.from_asset(path.clone())
					)
				)
			})
			.collect()
	)
}

/// Place a scanned prop; `half` is its footprint's half size (x, z) and `h` its
/// height, for a collider when `solid`.
pub(super) fn prop(
	b: &mut Builder,
	scene: &Handle<Scene>,
	at: Transform,
	half: Vec2,
	h: f32,
	solid: bool
) {
	let p = at.translation;
	if solid {
		let (s, c) = at.rotation.to_euler(EulerRot::YXZ).0.sin_cos();
		let ex = c.abs() * half.x + s.abs() * half.y;
		let ez = s.abs() * half.x + c.abs() * half.y;
		b.colliders.push(Aabb {
			min: Vec3::new(p.x - ex, p.y, p.z - ez),
			max: Vec3::new(p.x + ex, p.y + h, p.z + ez)
		});
	}
	b.commands.spawn((SceneRoot(scene.clone()), at));
}

impl Props {
	pub fn load(assets: &AssetServer) -> Self {
		let l = |n: &str| assets.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{n}/{n}.gltf")));
		Props {
			bed:           l("old_bed_frame"),
			wheelchair:    l("wheelchair_01"),
			desk:          l("metal_office_desk"),
			chair:         l("SchoolChair_01"),
			plastic_chair: l("plastic_monobloc_chair_01"),
			rack:          l("worn_metal_rack"),
			cart:          l("tool_cart"),
			drawer:        l("vintage_wooden_drawer_01"),
			bin:           l("metal_trash_can"),
			cardboard:     l("cardboard_box_01"),
			crate_:        l("plastic_crate_03"),
			can:           l("can_rusted"),
			bleach:        l("bleach_bottle"),
			broom:         l("wooden_broom"),
			medkit:        l("medical_box"),
			clipboard:     l("clipboard"),
			binder:        l("binder_notebook"),
			tv:            l("Television_01"),
			lamp:          l("hanging_industrial_lamp"),
			fan:           l("ceiling_fan"),
			cement:        l("cement_bag"),
			trashbag:      l("trashbag"),
			crutches:      l("vintage_crutches_01"),
			tape:          l("medical_tape"),
			aircon:        l("exterior_aircon_unit"),
			wall_pipes:    l("modular_industrial_pipes_01"),
			sofa:          l("sofa_02"),
			stool:         l("metal_stool_01"),
			extinguisher:  l("korean_fire_extinguisher_01"),
			wcrate:        l("wooden_crate_02"),
			locker:        l("drawer_cabinet"),
			cupboard:      l("painted_wooden_cabinet"),
			jerrycan:      l("metal_jerrycan"),
			ladder:        l("wooden_ladder"),
			tube_light:    l("mounted_fluorescent_lights"),
			picture:       l("hanging_picture_frame_01"),
			clock:         l("wall_clock"),
			bookshelf:     l("wooden_bookshelf_worn"),
			steel_shelves: l("steel_frame_shelves_02"),
			fuse_box:      l("utility_box_01"),
			nightstand:    l("painted_wooden_nightstand"),
			gallon:        l("plastic_bottle_gallon"),
			cleaner:       l("multi_cleaner_bottle"),
			boots:         l("rubber_boots"),
			toolbox:       l("metal_toolbox"),
			plant:         l("potted_plant_01"),
			desk_lamp:     l("desk_lamp_arm_01"),
			socket:        l("pull_chain_light_socket"),
			rocker:        l("Rockingchair_01"),
			payphone:      l("korean_public_payphone_01"),
			cage_light:    l("caged_hanging_light"),
			wall_lamp:     l("industrial_wall_lamp"),
			pcrate:        l("plastic_crate_01"),
			crate2:        l("wooden_crate_01"),
			wchair:        l("painted_wooden_chair_01"),
			oil_can:       l("small_oil_can_01"),
			spray:         l("spray_paint_bottles"),
			books:         l("book_encyclopedia_set_01"),
			alarm:         l("alarm_clock_01"),
			generator:     l("portable_generator"),
			bucket:        l("wooden_bucket_01"),
			pot:           l("pot_enamel_01"),
			side_table:    l("side_table_01"),
			megaphone:     l("Megaphone_01"),
			radio:         l("vintage_radio_transceiver"),
			duct:          piece(assets, "modular_airduct_rectangular_01", 2, &[0, 1]),
			duct_wire:     piece(assets, "modular_airduct_rectangular_01", 16, &[1]),
			duct_vent:     piece(assets, "modular_airduct_rectangular_01", 12, &[1]),
			round_duct:    piece(assets, "modular_airduct_circular_01", 10, &[0]),
			round_brace:   piece(assets, "modular_airduct_circular_01", 8, &[1]),
			thin_pipe:     piece(assets, "modular_pipes", 32, &[0]),
			thin_pvc:      piece(assets, "modular_pipes", 85, &[1]),
			thin_support:  piece(assets, "modular_pipes", 41, &[0]),
			riser:         piece(assets, "modular_pipes", 7, &[0]),
			riser_short:   piece(assets, "modular_pipes", 4, &[0]),
			riser_pvc:     piece(assets, "modular_pipes", 60, &[1]),
			valve:         piece(assets, "modular_pipes", 50, &[0])
		}
	}
}
