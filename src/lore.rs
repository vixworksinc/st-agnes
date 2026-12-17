//! What happened here, in pieces: notes left behind in the rooms they belong to,
//! what you mutter reading them, and what you say walking into a room for the
//! first time.
//!
//! The story: St. Agnes General closed in 1994, after a state inquiry into the
//! deaths on Ward C. The inquiry never saw the records: the files were "lost" in
//! the move. The owners still pay a man to walk the building at night. You've come
//! to photograph what's left in the archive cabinets.

use bevy::prelude::*;

use crate::interact::{Action, InteractState, Interactable};
use crate::player::Player;
use crate::story::{RoomList, StoryAction, Subtitles};
use crate::world::Aabb;

pub struct LorePlugin;

impl Plugin for LorePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (read, rooms).run_if(resource_equals(crate::world::MapChoice::Abandoned)));
    }
}

/// (the room it's found in, what it says, what you say reading it).
pub const NOTES: &[(&str, &str, &str)] = &[
    (
        "Reception",
        "STAFF NOTICE - 14 March 1994\nAll patient records are to be boxed and left in the archive cabinets upstairs.\nNothing leaves the building. Removal teams will collect.\n- Administration",
        "\"Removal teams will collect.\" They never did.",
    ),
    (
        "Ward B",
        "Night log, Ward B.\n02:10 - Bed 6 asking for his wife again.\n02:40 - Lights on C went out. Again.\n03:15 - Someone walking on the floor above. Nobody is rostered up there.",
        "Nobody rostered up there... great.",
    ),
    (
        "Nurses' station",
        "Kath -\nDon't put anyone else in C. I mean it. Moved Mr Dale back down to B and he slept the whole night for the first time in weeks.\nDr V says it's the heating. It isn't the heating.\n- Marg",
        "Dr V. The director, has to be.",
    ),
    (
        "Ward C",
        "C-WARD TRANSFERS (handwritten list)\nDale, R. - returned\nOkafor, J.\nPrice, M.\nWhitlow, A.\nHale, S.\n(every name but the first is crossed out)",
        "Every name but one, crossed out.",
    ),
    (
        "Pharmacy",
        "STOCK DISCREPANCY - REF 1193\nSedative issue to Ward C exceeds prescribed quantity by 340%.\nQuery raised with Director's office. No response.",
        "Three hundred and forty percent. That's not a mistake.",
    ),
    (
        "Day room",
        "A child's drawing, crayon on the back of a menu card.\nA tall building with every window coloured black, and a little man with a torch walking round it.\nAcross the top: MY GRANDAD'S HOSPITAL.",
        "...a man with a torch. Don't think about it.",
    ),
    (
        "Operating theatre",
        "THEATRE 2 - LIST CANCELLED\nAll elective procedures suspended pending inquiry.\nDo not use the lift to move patients. The lift is NOT safe.",
        "Not safe. And I came up it.",
    ),
    (
        "X-ray room",
        "Film envelope, unlabelled. Inside: a chest X-ray dated 1993.\nSomeone has written on the sleeve in red pen: SAME AS THE OTHERS. ASK HIM WHY.",
        "Ask who why?",
    ),
    (
        "Recovery ward",
        "Letter, never posted:\nDear Mum, they've moved me to the top. It's quiet up here. The nurse says I'm doing better than the others. I don't know which others she means, there's nobody else on the ward.\nLove, Sam",
        "Sam Hale. One of the crossed-out names.",
    ),
    (
        "Chapel",
        "Prayer card, tucked into a pew:\nFor the patients of C, and for the ones who looked after them, and for Dr V, God forgive him, because the board won't do anything.",
        "Even the chapel knew.",
    ),
    (
        "Director's office",
        "Memo, Director to the Board, 2 Feb 1994:\nThe Ward C figures are within expected variation. I see no reason to involve the state.\nI would ask that the archive be secured and a night guard retained after closure.",
        "He wanted a guard here. For the files. That's why he's still here.",
    ),
    (
        "Staff quarters",
        "Scratched into the locker door:\nJ. ROWE - NIGHT PORTER 1981-1994\nTHEY STILL PAY ME",
        "Rowe. He's the one walking the halls.",
    ),
    (
        "Laundry",
        "Laundry tag, stapled to a bag of sheets:\nWARD C - DO NOT WASH - HOLD FOR INQUIRY",
        "Five years and still waiting for the inquiry.",
    ),
    (
        "Records room",
        "Index card:\nC-WARD FILES - moved to archive cabinets on the upper floors, per Dr V.\nSix cabinets. Keys with the porter.",
        "Six files. That's what I'm here for.",
    ),
];

/// A note in a room, if that room has one.
pub fn note_for(room: &str) -> Option<usize> {
    NOTES.iter().position(|(r, _, _)| *r == room)
}

/// Lines for walking into a room the first time.
const ARRIVE: &[(&str, &str)] = &[
    ("Ward B", "Beds still made up. Like they just... left."),
    ("Ward C", "Ward C. This is where it happened."),
    ("Operating theatre", "The theatre. Smells like rust and something worse."),
    ("Chapel", "A chapel. In a place like this."),
    ("Pharmacy", "Pharmacy. Stripped. Mostly."),
    ("Director's office", "Dr V's office. Let's see what you were hiding."),
    ("Security office", "Monitors. If they're still running, someone's watching."),
    ("Records room", "Records. Shelves and shelves of nothing."),
    ("Day room", "The day room. That telly hasn't been on in years."),
    ("X-ray room", "X-ray. Don't touch anything."),
    ("Staff quarters", "Staff quarters. Somebody's still sleeping here."),
    ("Recovery ward", "Recovery... didn't do much of that up here, did they."),
    ("Laundry", "Laundry. Bags of sheets they never took away."),
];

/// Spawn a note's prompt at `at` (on a desk, a counter or the floor).
pub fn place_note(commands: &mut Commands, at: Vec3, index: usize) {
    commands.spawn((
        Transform::from_translation(at),
        Interactable { prompt: "Read".into(), bounds: Aabb::from_center_size(at + Vec3::Y * 0.05, Vec3::new(0.45, 0.2, 0.45)), action: Action::Story(StoryAction::Note(index)) },
    ));
}

fn read(mut events: EventReader<StoryAction>, mut state: ResMut<InteractState>, mut subs: ResMut<Subtitles>, mut read: Local<Vec<usize>>) {
    for ev in events.read() {
        let StoryAction::Note(i) = *ev else { continue };
        let Some((_, text, thought)) = NOTES.get(i) else { continue };
        let secs = (text.len() as f32 / 16.0).clamp(7.0, 16.0);
        state.message = Some((text.to_string(), secs));
        if !read.contains(&i) {
            read.push(i);
            subs.say(thought, 3.6);
        }
    }
}

fn rooms(player: Res<Player>, list: Option<Res<RoomList>>, mut subs: ResMut<Subtitles>, mut seen: Local<Vec<String>>, mut timer: Local<f32>, time: Res<Time>) {
    let Some(list) = list else { return };
    *timer -= time.delta_secs();
    if *timer > 0.0 {
        return;
    }
    *timer = 0.4;
    let p = player.pos + Vec3::Y * 0.5;
    for (name, area) in &list.0 {
        if !area.contains(p) || seen.contains(name) {
            continue;
        }
        seen.push(name.clone());
        let base = name.split(" (").next().unwrap_or(name);
        if let Some((_, line)) = ARRIVE.iter().find(|(r, _)| *r == base) {
            subs.say(line, 3.4);
        }
    }
}
