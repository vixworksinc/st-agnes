//! Co-op death: no respawns. Once you're caught (or dead from a fall), and anyone
//! else is still in the building, you watch them over their shoulder until they're
//! out or caught too; only then does your tape end. Everyone else sees your body
//! where you went down (net.rs draws it lying on the floor).

use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;

use crate::net::Net;
use crate::story::{Outcome, Story};
use crate::player::WorldCamera;
use crate::world::Colliders;

static ON: AtomicBool = AtomicBool::new(false);

/// Watching someone else: the end card and the restart key wait.
pub fn active() -> bool {
    ON.load(Ordering::Relaxed)
}

pub struct SpectatePlugin;

impl Plugin for SpectatePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (pick, label))
            .add_systems(PostUpdate, follow.after(crate::footage::TackleCam).before(TransformSystem::TransformPropagate));
    }
}

/// Who we're watching (their id), and the camera's eased position.
#[derive(Default)]
struct Watch {
    id: Option<u8>,
}

fn alive(net: &Net) -> Vec<u8> {
    net.remotes.iter().filter(|x| !x.st.caught && !x.st.escaped).map(|x| x.id).collect()
}

fn pick(story: Res<Story>, net: Res<Net>, mouse: Res<ButtonInput<MouseButton>>, keys: Res<ButtonInput<KeyCode>>, mut w: Local<Watch>, mut out: ResMut<Watching>) {
    let dead = matches!(story.outcome, Outcome::Caught(_));
    let left = alive(&net);
    // After the tackle (or the fall) has played out.
    let on = dead && net.ready && !left.is_empty() && story.ended > 3.0;
    if ON.swap(on, Ordering::Relaxed) != on {
        info!("spectate: {}", if on { "watching the others" } else { "off" });
    }
    if !on {
        w.id = None;
        out.0 = None;
        return;
    }
    let next = mouse.just_pressed(MouseButton::Left) || keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::ArrowRight);
    match w.id {
        Some(id) if left.contains(&id) && !next => {}
        Some(id) => {
            let i = left.iter().position(|x| *x == id).map(|i| (i + 1) % left.len()).unwrap_or(0);
            w.id = Some(left[i]);
        }
        None => w.id = Some(left[0]),
    }
    out.0 = w.id;
}

/// The id being watched (for the camera and the label).
#[derive(Resource, Default)]
pub struct Watching(pub Option<u8>);

#[allow(clippy::type_complexity)]
fn follow(watching: Res<Watching>, net: Res<Net>, cols: Res<Colliders>, time: Res<Time>, mut cam: Query<&mut Transform, With<WorldCamera>>, mut vm: Query<&mut bevy::render::view::RenderLayers, With<crate::viewmodel::VmCamera>>, mut eased: Local<Option<Transform>>) {
    let Some(id) = watching.0.filter(|_| active()) else {
        if eased.take().is_some() {
            for mut l in &mut vm {
                *l = bevy::render::view::RenderLayers::layer(crate::viewmodel::VM_LAYER);
            }
        }
        return;
    };
    // Your own hands are gone from the picture (that camera keeps drawing the HUD and overlay).
    for mut l in &mut vm {
        *l = bevy::render::view::RenderLayers::layer(7);
    }
    let Some(x) = net.remotes.iter().find(|x| x.id == id) else { return };
    let Ok(mut t) = cam.single_mut() else { return };
    let s = x.st;
    let head = x.shown + Vec3::Y * (s.height - 0.1).max(0.9);
    let look = Quat::from_euler(EulerRot::YXZ, s.yaw, s.pitch.clamp(-0.6, 0.6), 0.0);
    // Over the shoulder, kept out of the walls.
    let off = look * Vec3::new(0.45, 0.35, 2.6);
    let len = off.length();
    let dir = off / len;
    let hit = cols.0.iter().filter_map(|b| b.ray(head, dir)).filter(|d| *d >= 0.0).fold(f32::MAX, f32::min);
    let d = if hit < len + 0.15 { (hit - 0.15).max(0.0) } else { len };
    let want = Transform::from_translation(head + dir * d).with_rotation(look);
    let k = (time.delta_secs() * 10.0).min(1.0);
    let e = eased.get_or_insert(want);
    // Ease the swing, but never let the eased point sit behind a wall.
    e.rotation = e.rotation.slerp(want.rotation, k);
    e.translation = if hit < len + 0.15 { want.translation } else { e.translation.lerp(want.translation, k) };
    *t = *e;
}

#[derive(Component)]
struct Label;

fn label(mut commands: Commands, watching: Res<Watching>, net: Res<Net>, mut q: Query<(&mut Text, &mut Visibility), With<Label>>) {
    let Ok((mut text, mut v)) = q.single_mut() else {
        commands.spawn((
            Label,
            Text::new(""),
            TextFont { font_size: 22.0, ..default() },
            crate::hud::Face::Osd,
            TextColor(Color::srgb(0.95, 0.35, 0.3)),
            Visibility::Hidden,
            Node { position_type: PositionType::Absolute, left: Val::Percent(4.8), bottom: Val::Percent(8.6), ..default() },
        ));
        return;
    };
    let who = watching.0.filter(|_| active()).and_then(|id| net.remotes.iter().find(|x| x.id == id));
    match who {
        Some(x) => {
            let s = format!("YOU DIED  ·  WATCHING {}\n[CLICK] NEXT", x.name.to_uppercase());
            if text.0 != s {
                text.0 = s;
            }
            *v = Visibility::Inherited;
        }
        None => *v = Visibility::Hidden,
    }
}
