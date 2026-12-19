//! Bevy's screen-space reflections add what they hit at full strength, whatever it came off:
//! every polished thing is a mirror. Fine for wet floors; painted steel (the school's lockers,
//! marked by a trace of metal in the paint) came out white. Off that, only as much comes back
//! as does off enamel: a little head on, nearly all of it at a glance.

use bevy::prelude::*;

/// Bevy's own (bevy_pbr/src/ssr.wesl), loaded as an embedded asset.
const SSR: &str = "embedded://bevy_pbr/ssr.wesl";
/// (0.20 scatters each ray at random and keeps only the few percent a real floor gives back
/// head on, and marches the rough things too, for nothing. This is 0.17's: one clean mirror
/// ray at full strength, and none off anything too rough for it.)
const WAS: &str = "let ssr_specular = evaluate_ssr(R_stochastic, world_position, raymarch_jitter);
    var indirect_light = (ssr_specular.rgb * brdf_sample_value_over_pdf) * fade;";
const NOW: &str = "if (fade <= 0.0) {
        return fragment;
    }
    let ssr_specular = evaluate_ssr(reflect(-V, N), world_position, 1.0);
    var indirect_light = ssr_specular.rgb * fade;
    let paint_metal = pbr_input.material.metallic;
    if (paint_metal > 0.03 && paint_metal < 0.12) {
        indirect_light *= 0.09 + 0.75 * pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 4.0);
    }";

/// What marks the shader as already changed: NOW begins with WAS, so WAS alone can't tell.
const DONE: &str = "paint_metal";

/// Bevy 0.17 scales what a lamp or the torch lights up in the fog by the camera's exposure,
/// where 0.16 used a fixed tenth. At night that's a hundredth of what it was: the torch's cone
/// through the dust was gone. This puts 0.16's back (only for lamps: the moon's was never fixed).
const FOG: &str = "embedded://bevy_pbr/volumetric_fog/volumetric_fog.wesl";
const FOG_WAS: &str = "
            let light_factors_per_step = fog_color * light_tint * light_attenuation *
                scattering * density * step_size_world * light_intensity * exposure;";
const FOG_NOW: &str = "
            let light_factors_per_step = fog_color * light_tint * light_attenuation *
                scattering * density * step_size_world * light_intensity * 0.1 /* st_agnes */;";

/// Each of Bevy's shaders changed: where it is, what's swapped for what, and what shows it's done.
const PATCHES: [(&str, &str, &str, &str); 2] = [(SSR, WAS, NOW, DONE), (FOG, FOG_WAS, FOG_NOW, "/* st_agnes */")];

#[derive(Resource)]
struct Ssr(Vec<Handle<Shader>>);

pub fn plugin(app: &mut App) {
	app.add_systems(Startup, find).add_systems(Update, patch);
}

fn find(mut commands: Commands, server: Res<AssetServer>) {
	commands.insert_resource(Ssr(PATCHES.iter().map(|p| server.load(p.0)).collect()));
}

/// Once Bevy's shader is in, change it (and again if it's ever reloaded).
fn patch(ssr: Option<Res<Ssr>>, mut events: MessageReader<AssetEvent<Shader>>, mut shaders: ResMut<Assets<Shader>>, mut warned: Local<bool>) {
	let Some(ssr) = ssr else { return };
	for e in events.read() {
		let (AssetEvent::Added { id } | AssetEvent::Modified { id } | AssetEvent::LoadedWithDependencies { id }) = e else { continue };
		let Some(k) = ssr.0.iter().position(|h| h.id() == *id) else { continue };
		let (name, was, now, done) = PATCHES[k];
		let Some(s) = shaders.get(*id) else { continue };
		let t = s.source.as_str().replace("\r\n", "\n");
		if t.contains(done) {
			continue;
		}
		if !t.contains(was) {
			if !*warned {
				warn!("gloss: {name} isn't the one expected; left as it is");
				*warned = true;
			}
			continue;
		}
		let path = s.path.clone();
		let wesl = matches!(s.source, bevy::shader::Source::Wesl(_));
		let text = t.replace(was, now);
		let _ = shaders.insert(*id, if wesl { Shader::from_wesl(text, path) } else { Shader::from_wgsl(text, path) });
	}
}
