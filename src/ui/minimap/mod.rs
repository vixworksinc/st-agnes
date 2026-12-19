//! The minimap, bottom left: a plan of the floor you're on, drawn from the
//! world's own colliders (so it's always the real layout), with the security
//! cameras' view cones sweeping across it (cut off by walls), the vents, the
//! security office, the guard, and you.

use bevy::{
	asset::RenderAssetUsages,
	prelude::*,
	render::render_resource::{Extent3d, TextureDimension, TextureFormat}
};

/// How big the map is on screen, against its own pixels.
const SHRINK: f32 = 0.47;

use crate::{
	maps::extension::CONTROL_ROOM,
	player::Player,
	security::{Security, Vents},
	story::{Outcome, Story},
	world::{Colliders, MapChoice}
};

pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(Startup, setup)
			.add_systems(Update, draw.run_if(crate::world::haunted));
	}
}

mod raster;
use raster::*;
use raster::px;

#[derive(Component)]
struct MapRoot;
#[derive(Component)]
struct FloorLabel;
#[derive(Component)]
struct CamsLabel;
#[derive(Component)]
struct OfficeLabel;

#[derive(Resource)]
struct MapImage(Handle<Image>);

fn setup(
	mut commands: Commands,
	mut images: ResMut<Assets<Image>>,
	map: Res<MapChoice>
) {
	if !map.haunted() {
		return;
	}
	let img = Image::new_fill(
		Extent3d {
			width:                 W as u32,
			height:                H as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		&[0, 0, 0, 0],
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	);
	let handle = images.add(img);
	commands.insert_resource(MapImage(handle.clone()));
	let font = TextFont {
		font_size: FontSize::Px(14.0),
		..default()
	};
	let ink = TextColor(Color::srgba(0.94, 0.94, 0.9, 0.85));
	commands
		.spawn((
			MapRoot,
			Node {
				position_type: PositionType::Absolute,
				left: Val::Percent(3.2),
				bottom: Val::Percent(4.5),
				// Drawn at about half its pixel size: small, out of the way, still readable.
				width: Val::Px(W as f32 * SHRINK),
				height: Val::Px(shown() as f32 * SHRINK),
				border: UiRect::all(Val::Px(1.0)),
				..default()
			},
			BorderColor::all(Color::srgba(0.94, 0.94, 0.9, 0.35)),
			ImageNode {
				image: handle,
				rect: Some(Rect::new(0.0, 0.0, W as f32, shown() as f32)),
				..default()
			},
			Visibility::Hidden
		))
		.with_children(|p| {
			p.spawn((
				FloorLabel,
				Text::new(""),
				font.clone(),
				crate::hud::Face::Osd,
				ink,
				Node {
					position_type: PositionType::Absolute,
					left: Val::Px(0.0),
					top: Val::Px(-21.0),
					..default()
				}
			));
			p.spawn((
				CamsLabel,
				Text::new(""),
				font.clone(),
				crate::hud::Face::Osd,
				TextColor(Color::srgba(1.0, 0.35, 0.3, 0.9)),
				Node {
					position_type: PositionType::Absolute,
					right: Val::Px(0.0),
					top: Val::Px(-21.0),
					..default()
				}
			));
			// The security office's label, placed over it on its floor.
			let (ox, oz) = px(
				(CONTROL_ROOM.min.x + CONTROL_ROOM.max.x) * 0.5,
				(CONTROL_ROOM.min.z + CONTROL_ROOM.max.z) * 0.5
			);
			p.spawn((
				OfficeLabel,
				Text::new("SECURITY"),
				TextFont {
					font_size: FontSize::Px(13.0),
					..default()
				},
				crate::hud::Face::Osd,
				TextColor(Color::srgba(0.45, 1.0, 0.55, 0.95)),
				Node {
					position_type: PositionType::Absolute,
					left: Val::Px(ox as f32 - 24.0),
					top: Val::Px(oz as f32 - 6.0),
					..default()
				},
				Visibility::Hidden
			));
		});
}

#[allow(clippy::too_many_arguments)]
fn draw(
	time: Res<Time>,
	cols: Res<Colliders>,
	player: Res<Player>,
	story: Res<Story>,
	controls: Res<crate::Controls>,
	sec: Option<Res<Security>>,
	vents: Option<Res<Vents>>,
	image: Option<Res<MapImage>>,
	mut images: ResMut<Assets<Image>>,
	mut root: Query<&mut Visibility, (With<MapRoot>, Without<OfficeLabel>)>,
	mut floor_label: Query<&mut Text, (With<FloorLabel>, Without<CamsLabel>)>,
	mut cams_label: Query<&mut Text, (With<CamsLabel>, Without<FloorLabel>)>,
	mut office: Query<&mut Visibility, (With<OfficeLabel>, Without<MapRoot>)>,
	guards: Query<&crate::guard::Guard>,
	mut plans: Local<Plans>,
	mut frame: Local<u32>
) {
	let Some(image) = image else { return };
	let shots = std::env::args().any(|a| a == "--shots");
	let show = !crate::journey::away() && story.outcome == Outcome::Playing && ((story.intro_done && controls.locked) || shots);
	for mut v in &mut root {
		*v = if show {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	if !show || cols.0.len() < 100 {
		return;
	}
	*frame += 1;
	if *frame % 2 == 1 {
		return;
	}
	if plans.colliders != cols.0.len() {
		plans.colliders = cols.0.len();
		plans.floors = build_plans(&cols);
	}
	let k = floor_of(player.pos.y);
	let Some((base, wall)) = plans.floors.get(k) else {
		return;
	};
	let mut pix = base.clone();
	// The floor that isn't there: nothing but snow.
	let lost = player.pos.y > crate::severed::TOP - 1.2;
	if lost {
		for (i, p) in pix.iter_mut().enumerate() {
			let n = ((i as f32 * 12.9898 + *frame as f32 * 78.233).sin() * 43_758.547).fract().abs();
			let v = (n * n * 110.0) as u8;
			*p = [v, v, v, 190];
		}
	}

	// The security office, outlined on its floor.
	let office_here = k == 2 && !crate::world::pages();
	for mut v in &mut office {
		*v = if office_here {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	if office_here {
		paint_office(&mut pix);
	}

	if let Some(vents) = vents.as_ref().filter(|_| !lost) {
		paint_vents(&mut pix, vents, k);
	}

	// Cameras and what they can see.
	let mut on = false;
	if let Some(sec) = &sec {
		on = sec.powered;
		if !lost {
			paint_cameras(&mut pix, wall, sec, k);
		}
	}

	if !lost {
		paint_guards(&mut pix, wall, &guards, k, &time);
		paint_player(&mut pix, &player);
	}

	if let Some(mut img) = images.get_mut(&image.0) {
		if let Some(data) = img.data.as_mut() {
			for (i, p) in pix.iter().enumerate() {
				data[i * 4..i * 4 + 4].copy_from_slice(p);
			}
		}
	}
	let name = if player.pos.y < -0.6 {
		"BASEMENT"
	} else if lost {
		"NO SUCH FLOOR"
	} else {
		[
			"GROUND FLOOR",
			"FLOOR 1",
			"FLOOR 2",
			"FLOOR 3",
			"FLOOR 4",
			"FLOOR 5",
			"FLOOR 6",
			"FLOOR 7"
		][k]
	};
	for mut t in &mut floor_label {
		if t.0 != name {
			t.0 = name.into();
		}
	}
	let cams = if sec.is_none() {
		""
	} else if on {
		if (time.elapsed_secs() * 2.0).fract() < 0.5 {
			"● CCTV"
		} else {
			"  CCTV"
		}
	} else {
		"CCTV OFF"
	};
	for mut t in &mut cams_label {
		if t.0 != cams {
			t.0 = cams.into();
		}
	}
}
