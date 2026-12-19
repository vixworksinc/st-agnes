//!
//! Layout (interior x -12..12, z -8..8, slab at 4.6 m, drop ceiling at 3.6 m):
//! - main hall with five south windows the late sun shines through: one glazed,
//!   one boarded, one bent, one smashed out to the floor, one with shards left
//! - the roof has partly collapsed onto a broken column; a slab hangs off the
//!   hole's edge and another lies on the rubble as a ramp
//! - the drop ceiling is missing tiles, has others hanging and sagging, and the
//!   ducts and pipes above show through
//! - NW office: desk, papers, a note to read
//! - NE back room: sunken floor, flooded, a burst pipe dripping into it
//! - peeling paint, leak stains, mould, tide-lines, graffiti, double doors off their hinges in the west wall
//!
//! The light: a low sun with volumetric scattering through a patchy fog volume
//! (shadow-mapped, so the shafts take the exact shape of every opening), fake
//! bounce lights where the sun lands, and thousands of dust motes that only
//! show where the sun hits them.

mod atmosphere;
mod back_door;
mod ceiling;
mod collapse;
mod data;
mod decals;
mod effects;
#[cfg(test)]
mod equiv;
mod geometry;
mod lighting;
mod logic;
mod materials;
mod props;
mod shell;
mod story;
mod water;
mod windows;
mod wing;

use std::f32::consts::PI;

use bevy::prelude::*;
pub use data::{editor_library, LIBRARY_NAMES};
pub use effects::{plugin, DustBounds};
#[allow(unused_imports)]
pub use logic::{in_water, PUDDLES};

use crate::{
	player::{Player, WorldCamera},
	textures::Rng,
	world::{Builder, Colliders}
};

#[allow(clippy::too_many_arguments)]
pub fn build(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut colliders: ResMut<Colliders>,
	mut player: ResMut<Player>,
	cam: Query<Entity, With<WorldCamera>>,
	assets: Res<AssetServer>
) {
	let started = std::time::Instant::now();
	// The story starts outside, in front of the building.
	player.set_spawn(Vec3::new(1.5, 0.0, -24.0), PI - 0.094);

	atmosphere::setup_sky(&mut commands, &cam);
	let mut scene = materials::load(&mut commands, &mut mats, &mut images, &assets);

	info!("textures generated in {:.2}s", started.elapsed().as_secs_f32());

	let mut rng = Rng::new(12345);
	let mut b = Builder {
		commands:  &mut commands,
		meshes:    &mut meshes,
		colliders: &mut colliders.0
	};
	scene.add_shared_meshes(&mut b);

	// Walls, slab, rooms, props, water and ceiling fixtures: assets/maps/abandoned.ron.
	let built = data::build_building(&mut b, &mut mats, &mut images, &assets, &scene);
	back_door::hook(&mut b, &mut mats, &mut images, &built);
	let (hall_panes, pane_m) = shell::south_wall(&mut b, &mut mats, &mut rng, &scene);
	shell::door_shutter(&mut b, &scene);
	collapse::roof_slab(&mut b, &mut rng, &scene);
	collapse::collapse_debris(&mut b, &mut rng, &scene);
	let fallen_tiles = ceiling::ceiling_tiles(&mut b, &mut rng, &scene);
	ceiling::ceiling_rails(&mut b, &mut rng, &scene);
	ceiling::ceiling_fallen(&mut b, &mut rng, &scene, fallen_tiles);
	ceiling::ceiling_ducts(&mut b, &mut rng, &scene);
	collapse::columns(&mut b, &mut rng, &scene);
	collapse::rubble(&mut b, &mut rng, &scene);
	props::office(&mut b, &mut rng, &scene);
	props::litter(&mut b, &mut rng, &scene);
	props::paint_flakes(&mut b, &mut rng, &scene);
	water::flood(&mut b, &mut rng, &scene);
	water::drips(&mut b, &mut mats, &mut rng, &scene);
	decals::graffiti_text(&mut b, &mut mats, &mut images, &mut rng, &scene);
	decals::graffiti_art(&mut b, &mut mats, &mut images, &mut rng);
	decals::streaks_and_weeds(&mut b, &mut mats, &mut images, &mut rng);
	let ext = wing::build_wing(&mut b, &mut mats, &mut images, &mut rng, &assets, &scene, &pane_m);
	story::window_panes(&mut b, &hall_panes, &ext);
	story::alarm_sign(&mut b, &mut mats, &mut images);
	story::room_list(&mut b, &ext);
	story::guard_graph(&mut b, &ext);
	story::surroundings(&mut b, &mut mats, &mut images, &mut rng, &assets, &scene);
	lighting::light(&mut b);
	lighting::air(&mut b, &mut mats, &mut images, &mut rng, &ext);

	info!("abandoned map built in {:.2}s", started.elapsed().as_secs_f32());
}

/// What another building on the same plot needs of this one.
pub struct Plot {
	pub raw:     crate::world::Mat,
	pub wall:    crate::world::Mat,
	pub lino:    crate::world::Mat,
	pub ceiling: crate::world::Mat,
	pub glass:   Handle<StandardMaterial>
}

/// The night, the clearing, the woods and the road, with nothing standing on them.
pub fn plot(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	rng: &mut Rng,
	assets: &AssetServer,
	cam: &Query<Entity, With<WorldCamera>>
) -> Plot {
	atmosphere::setup_sky(b.commands, cam);
	let mut scene = materials::load(b.commands, mats, images, assets);
	scene.add_shared_meshes(b);
	let s = &scene;
	crate::outside::build(
		b, mats, images, rng, assets, &s.dirt, &s.wood, &s.rust, &s.raw, &s.galv_m, &s.outside
	);
	crate::outside::road(b, mats, images, rng, assets, &s.raw, &s.galv_m);
	if !crate::journey::on() {
		crate::scenery::build(b, mats, rng);
	}
	lighting::moon(b);
	Plot {
		raw:     s.raw.clone(),
		wall:    s.wall_white.clone(),
		lino:    s.lino.clone(),
		ceiling: s.ceiling.clone(),
		glass:   s.glass_m.clone()
	}
}
