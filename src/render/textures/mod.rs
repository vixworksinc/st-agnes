//! Procedural textures, generated at startup: tileable noise, PBR texture sets
//! (albedo / normal / roughness / depth) for worn concrete, peeling paint,
//! stained ceiling tiles, rust, wood and dirt, plus alpha decals for graffiti,
//! water stains, mould and flood tide-lines.

use std::f32::consts::TAU;

use bevy::{
	asset::RenderAssetUsages,
	image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
	prelude::*,
	render::render_resource::{Extent3d, TextureDimension, TextureFormat}
};

mod carpark;
mod decals;
mod graffiti;
mod image;
mod noise;
mod pbr;
mod road;

pub use carpark::*;
pub use decals::*;
pub use graffiti::*;
pub use image::*;
pub use noise::*;
pub use pbr::*;
pub use road::*;
