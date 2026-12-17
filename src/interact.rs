//! "Look at it and press E" interaction. Give any entity an `Interactable`
//! and it shows a prompt when the crosshair is on it. This is the hook for
//! story beats: notes, doors, switches, triggers.

use bevy::prelude::*;

use crate::player::WorldCamera;
use crate::world::{Aabb, Colliders};
use crate::Controls;

const REACH: f32 = 3.0;

pub struct InteractPlugin;

impl Plugin for InteractPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InteractState>().add_systems(Update, interact);
    }
}

#[derive(Clone)]
pub enum Action {
    /// Show or hide a light entity.
    ToggleLight(Entity),
    /// Show text on screen for a few seconds.
    Message(String),
    /// A story beat: handled by the story module.
    Story(crate::story::StoryAction),
}

#[derive(Component)]
pub struct Interactable {
    pub prompt: String,
    /// World-space box the crosshair has to hit.
    pub bounds: Aabb,
    pub action: Action,
}

#[derive(Resource, Default)]
pub struct InteractState {
    /// What the crosshair is on right now, if anything.
    pub prompt: Option<String>,
    /// On-screen message and seconds left to show it.
    pub message: Option<(String, f32)>,
}

pub fn interact(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    controls: Res<Controls>,
    cols: Res<Colliders>,
    cam: Query<&GlobalTransform, With<WorldCamera>>,
    items: Query<&Interactable>,
    mut lights: Query<&mut Visibility>,
    mut state: ResMut<InteractState>,
    mut story: EventWriter<crate::story::StoryAction>,
) {
    if let Some((_, left)) = &mut state.message {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            state.message = None;
        }
    }

    state.prompt = None;
    let Ok(cam) = cam.single() else { return };
    let origin = cam.translation();
    let dir = cam.forward().as_vec3();

    // Nearest interactable within reach...
    let Some((item, dist)) = items
        .iter()
        .filter_map(|i| i.bounds.ray(origin, dir).map(|d| (i, d)))
        .filter(|(_, d)| *d <= REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return;
    };
    // ...that isn't behind a wall.
    let blocked = cols.0.iter().filter_map(|c| c.ray(origin, dir)).any(|d| d + 0.05 < dist);
    if blocked {
        return;
    }

    state.prompt = Some(item.prompt.clone());
    if controls.locked && !controls.frozen && keys.just_pressed(KeyCode::KeyE) {
        match &item.action {
            Action::ToggleLight(e) => {
                if let Ok(mut v) = lights.get_mut(*e) {
                    *v = if *v == Visibility::Hidden { Visibility::Inherited } else { Visibility::Hidden };
                }
            }
            Action::Message(text) => state.message = Some((text.clone(), 6.0)),
            Action::Story(a) => {
                story.write(a.clone());
            }
        }
    }
}
