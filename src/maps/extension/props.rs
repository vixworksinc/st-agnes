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
	pub bed:           Handle<WorldAsset>,
	pub wheelchair:    Handle<WorldAsset>,
	pub desk:          Handle<WorldAsset>,
	pub chair:         Handle<WorldAsset>,
	pub plastic_chair: Handle<WorldAsset>,
	pub rack:          Handle<WorldAsset>,
	pub cart:          Handle<WorldAsset>,
	pub drawer:        Handle<WorldAsset>,
	pub bin:           Handle<WorldAsset>,
	pub cardboard:     Handle<WorldAsset>,
	pub crate_:        Handle<WorldAsset>,
	pub can:           Handle<WorldAsset>,
	pub bleach:        Handle<WorldAsset>,
	pub broom:         Handle<WorldAsset>,
	pub medkit:        Handle<WorldAsset>,
	pub clipboard:     Handle<WorldAsset>,
	pub binder:        Handle<WorldAsset>,
	pub tv:            Handle<WorldAsset>,
	pub lamp:          Handle<WorldAsset>,
	pub fan:           Handle<WorldAsset>,
	pub cement:        Handle<WorldAsset>,
	pub trashbag:      Handle<WorldAsset>,
	pub crutches:      Handle<WorldAsset>,
	pub tape:          Handle<WorldAsset>,
	pub aircon:        Handle<WorldAsset>,
	pub wall_pipes:    Handle<WorldAsset>,
	pub sofa:          Handle<WorldAsset>,
	pub stool:         Handle<WorldAsset>,
	pub extinguisher:  Handle<WorldAsset>,
	pub wcrate:        Handle<WorldAsset>,
	pub locker:        Handle<WorldAsset>,
	pub cupboard:      Handle<WorldAsset>,
	pub jerrycan:      Handle<WorldAsset>,
	pub ladder:        Handle<WorldAsset>,
	pub tube_light:    Handle<WorldAsset>,
	pub picture:       Handle<WorldAsset>,
	pub clock:         Handle<WorldAsset>,
	pub bookshelf:     Handle<WorldAsset>,
	pub steel_shelves: Handle<WorldAsset>,
	pub fuse_box:      Handle<WorldAsset>,
	pub nightstand:    Handle<WorldAsset>,
	pub gallon:        Handle<WorldAsset>,
	pub cleaner:       Handle<WorldAsset>,
	pub boots:         Handle<WorldAsset>,
	pub toolbox:       Handle<WorldAsset>,
	pub plant:         Handle<WorldAsset>,
	pub desk_lamp:     Handle<WorldAsset>,
	pub socket:        Handle<WorldAsset>,
	pub rocker:        Handle<WorldAsset>,
	pub payphone:      Handle<WorldAsset>,
	pub cage_light:    Handle<WorldAsset>,
	pub wall_lamp:     Handle<WorldAsset>,
	pub pcrate:        Handle<WorldAsset>,
	pub crate2:        Handle<WorldAsset>,
	pub wchair:        Handle<WorldAsset>,
	pub oil_can:       Handle<WorldAsset>,
	pub spray:         Handle<WorldAsset>,
	pub books:         Handle<WorldAsset>,
	pub alarm:         Handle<WorldAsset>,
	pub generator:     Handle<WorldAsset>,
	pub bucket:        Handle<WorldAsset>,
	pub pot:           Handle<WorldAsset>,
	pub side_table:    Handle<WorldAsset>,
	pub megaphone:     Handle<WorldAsset>,
	pub radio:         Handle<WorldAsset>,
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
						format!("{}#{}/std", path.clone(), GltfAssetLabel::Material {
							index,
							is_scale_inverted: false
						})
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
	scene: &Handle<WorldAsset>,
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
	b.commands.spawn((WorldAssetRoot(scene.clone()), at));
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
