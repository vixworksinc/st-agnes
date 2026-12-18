//! Bevy's screen-space reflections add what they hit at full strength, whatever it came off:
//! every polished thing is a mirror. Fine for wet floors; painted steel (the school's lockers,
//! marked by a trace of metal in the paint) came out white. Off that, only as much comes back
//! as does off enamel: a little head on, nearly all of it at a glance.

use bevy::{asset::weak_handle, prelude::*};

/// Bevy's own (bevy_pbr/src/ssr/mod.rs).
const SSR: Handle<Shader> = weak_handle!("0b559df2-0d61-4f53-bf62-aea16cf32787");
const WAS: &str = "var indirect_light = ssr_specular.rgb;";
const NOW: &str = "var indirect_light = ssr_specular.rgb;
    let paint_metal = pbr_input.material.metallic;
    if (paint_metal > 0.03 && paint_metal < 0.12) {
        indirect_light *= 0.09 + 0.75 * pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 4.0);
    }";

pub fn plugin(app: &mut App) {
	let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() else { return };
	let text = shaders.get(&SSR).map(|s| (s.source.as_str().replace("\r\n", "\n"), s.path.clone()));
	match text {
		Some((t, path)) if t.contains(WAS) => {
			shaders.insert(&SSR, Shader::from_wgsl(t.replace(WAS, NOW), path));
		}
		_ => warn!("gloss: the reflections shader isn't the one expected; left as it is")
	}
}
