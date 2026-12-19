//! The end credits, after the lift-shaft ending. "Interlude" starts as you come
//! round on the floor of the shaft with the sirens going, carries on through the
//! fade to black, and the credits roll over it. Every single credit goes to the
//! same two people.
//!
//! Hold Space to fast-forward. When the roll is done it fades off to the end
//! card underneath (files, time, press R).

use crate::ui::button::Button;
use std::sync::Arc;

use bevy::{
	audio::{AudioSinkPlayback, Volume},
	prelude::*
};

use crate::{
	hud::Face,
	story::{Outcome, Story}
};

pub struct CreditsPlugin;

impl Plugin for CreditsPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(Startup, load).add_systems(Update, (music, roll));
	}
}

/// The two names on everything.
const US: &str = "507KAZ and Claude";

/// (role, the small print under the names). Every one of them: 507KAZ and Claude.
const ROLES: &[(&str, &str)] = &[
	("Directed by", ""),
	("Written by", ""),
	("Produced by", ""),
	("Executive Producer", "executively"),
	("Starring", ""),
	("The Night Guard", ""),
	("The Night Guard's Teeth (all nine)", ""),
	("The Night Guard's Torch", ""),
	("The Night Guard's Walkie-Talkie", "both of the voices on the other end"),
	("Static", ""),
	("Lead Flickering Light", ""),
	(
		"Guitar Hero (not that one)",
		"Rock Out: five stars, one guard, no encore"
	),
	("Flickering Light (understudy)", "flickered in for one night only"),
	("Puddle #3", ""),
	("The Window You Smashed", "a career-defining role"),
	("Glass Shards (forty)", ""),
	("The Axe", ""),
	("The Alarmed Front Door", "you did read the sign, right?"),
	("Filing Cabinet, Rusted Shut", ""),
	("File Number Six (the annoying one)", ""),
	("The Ground-Floor Stairs", "in loving memory"),
	("The Lift", ""),
	("The Lift Hatch", ""),
	("The Bottom of the Lift Shaft", "broke your fall, mostly"),
	("Security Cameras", ""),
	("Person Who Turned Off The Security Cameras", ""),
	("Body Under the Sheet", "we took turns"),
	("Morgue Drawer, Second Row", ""),
	("Pilot Light That Somehow Still Works", ""),
	("Sign Painter", ""),
	("Person Who Made \"OPERATING THEATRE\" Too Long For The Sign", ""),
	("Room Numbering Consultant", "G01 was a bold choice"),
	("Police Officer #1", ""),
	("Police Officer #2", ""),
	("Police Siren", "doing the voice"),
	("The Trees", "for standing there"),
	(
		"The Tall Gentleman Between The Trees",
		"if you took all eight, he thanks you"
	),
	("Stunt Double for the Player", ""),
	("Stunt Double for the Stunt Double", ""),
	("Gaffer", ""),
	("Best Boy", ""),
	("Key Grip", ""),
	("Grip Who Lost the Key", ""),
	("Catering", "cold"),
	("Craft Services", "the vending machine on floor 2. it does not work"),
	("Multiplayer Netcode", ""),
	("Netcode Apology Department", ""),
	("Bugs", ""),
	("Bug Fixes", ""),
	("New Bugs Introduced While Fixing Bugs", ""),
	("Rubber Duck", "for debugging. it did nothing"),
	("Quality Assurance", "it compiles"),
	("Legal Department", "no lawyers were consulted"),
	("Accounting", "$0.00"),
	("Human Resources", "please stop calling"),
	("Moral Support", ""),
	("Emotional Damage", ""),
	("The Third Floor", "we also forgot about it"),
	("Floor 2.5", "does not exist, was still crowded"),
	("Dust (a lot)", "union rates"),
	("Cobweb Wrangler", ""),
	("Spider Who Got Top Billing", "the other spiders are not talking to us"),
	("The One Light That Never Flickers", "overlooked for an award"),
	("Dripping Tap", "drip, drip, drip, on cue every time"),
	("Echo", "echo"),
	("Footsteps (not yours)", ""),
	("Footsteps (yours, but late)", ""),
	("The Creaky Floorboard", "perfect timing, every time"),
	("Door That Swung Open By Itself", "it said it was the draft"),
	("The Draft", "uncredited, as usual"),
	("Chair, Facing The Wall", "nobody asked why"),
	("Wheelchair, Unattended", ""),
	("Clipboard", "contained one (1) pen"),
	("Pen That Was Missing", "found in the lift shaft, still wet"),
	("Coffee Mug, Cold", "stayed in character"),
	("Mop Bucket", "method actor"),
	("Wet Floor Sign", "there was no wet floor"),
	("Dry Floor Sign", "it was wet"),
	("Fire Extinguisher", "never on fire, the real hero"),
	("Exit Sign", "pointed the wrong way, on purpose"),
	("Emergency Lighting", "emergency"),
	("Motivational Poster, Torn", "HANG IN THERE"),
	("Calendar Stuck On A Date", "we will not say which"),
	("Clock That Is Always Wrong", "twice a day it is right, by accident"),
	("Tiles (green)", "all of them, individually"),
	("Tiles (the cracked ones)", ""),
	("Mysterious Stain", "the lead was thought lost, then found"),
	("Mysterious Stain (the second one)", "sequel"),
	("Vending Machine, Floor 2", "returned, still broken"),
	("The Hum", "you stopped noticing at minute three"),
	("Shadows", "worked nights"),
	("Shadows (in the corner, moving)", "union issue, pending"),
	("The Thing Behind The Door", "was not available for comment"),
	("The Other Thing Behind The Other Door", ""),
	("Door Handle Polisher", "the handle fell off"),
	("Keys (several, none fit)", ""),
	("Lock Picker", "we did not ask"),
	("Cable Management", "none was done"),
	("A Single Sock", "mystery"),
	("Spare Batteries", "never found, in all fairness"),
	("The Flashlight", "gave 110%, dropped to 40% by act two"),
	("Flashlight, Understudy", "dim"),
	("Darkness", "the true star"),
	("The Dark (outdoors)", "a different kind"),
	("Moon", "35 lux, a tough negotiator"),
	("Fog", "rolled in on time"),
	("Fog Machine Operator", "there was no fog machine"),
	("Gravel", "crunch, crunch"),
	("Pothole, Road Outside", "the car park will remember"),
	("Parked Car, Nobody Inside", ""),
	("Parked Car, Somebody Inside", "we do not talk about this"),
	("Moth", "gave a flawless performance around the lamp"),
	("Bat (unconfirmed)", ""),
	("The Rat", "the other rat"),
	("Pigeon, Locked In", "emotional support"),
	("Wi-Fi", "none"),
	("Wi-Fi Password", "also none"),
	("Cloud Storage", "just clouds"),
	("Loading Screen", "waiting is a performance"),
	("Pause Button", "caught the guard on break"),
	("Alt+F4", "did not make the final cut"),
	("Fine Print", "none, it is all fine print"),
	("Terms and Conditions", "nobody read these, either"),
	("The Intern", "went home at 5"),
	("The Other Intern", "did not"),
	("Lunch Break", "30 minutes"),
	("Second Lunch Break", "just for the extras"),
	("Parking Spot, Reserved", "for the guard, who never came"),
	("The Band", "just a drummer, in the next room"),
	("Applause (not recorded)", ""),
	("Seat Warmer", ""),
	("Reflection In The Mirror", "slightly late"),
	("Mirror", "cracked by a total accident"),
	("Wall, Load-Bearing", "bore the whole production"),
	("Wall, Not Load-Bearing", "bored"),
	("The Ceiling", "above it all"),
	("The Floor", "grounded"),
	("The Basement", "went deep"),
	("The Roof", "was not read"),
	("Elevator Music", "the lift never had any, we apologise"),
	("Silence", "gave a stunning performance"),
	("Pause", "(for effect)"),
	("The Letter E", "was on strike for scene 12"),
	("Typo In The Credits", "intentional, probably"),
	("Special Thanks", ""),
	("Very Special Thanks", ""),
	("Extremely Special Thanks", "this one's a little much"),
	("Thanks, But Also Sorry", ""),
	("Thanks In Advance", "for sitting through all of this"),
	("This Credit", "was added late, apologies to the other credits"),
	("No Thanks To", "you know what you did"),
	("The Player", "wait, that's you")
];

/// Seconds of the lift-fall ending at which "Interlude" comes in: as you come round.
const MUSIC_AT: f32 = 9.5;
const MUSIC_VOLUME: f32 = 0.85;
/// How long the roll takes at normal speed (the track has about this much left by then).
const ROLL_SECS: f32 = 150.0;

#[derive(Resource)]
struct Track(Handle<AudioSource>);

#[derive(Component)]
struct CreditsMusic;
#[derive(Component)]
struct CreditsRoot;
#[derive(Component)]
struct CreditsColumn;

fn load(
	mut commands: Commands,
	mut sources: ResMut<Assets<AudioSource>>
) {
	let h = sources.add(AudioSource {
		bytes: Arc::from(&include_bytes!("../../assets/audio/music/interlude.ogg")[..])
	});
	commands.insert_resource(Track(h));
}

/// Interlude in as you come round, the game's own music out; both back to normal
/// on a new run.
#[allow(clippy::too_many_arguments)]
fn music(
	mut commands: Commands,
	time: Res<Time>,
	story: Res<Story>,
	track: Res<Track>,
	settings: Res<crate::settings::Settings>,
	mut ours: Query<(Entity, &mut AudioSink), With<CreditsMusic>>,
	mut duck: ResMut<crate::audio::MusicDuck>,
	mut playing: Local<Option<f32>>
) {
	if !(story.fell || story.fall.is_some_and(|t| t >= MUSIC_AT)) {
		// A new run (or never got there): stop it, and give the game its music back.
		if playing.take().is_some() {
			for (e, _) in &ours {
				commands.entity(e).despawn();
			}
			duck.0 = 1.0;
		}
		return;
	}
	let started = *playing.get_or_insert_with(|| {
		commands.spawn((
			AudioPlayer::new(track.0.clone()),
			PlaybackSettings::ONCE.with_volume(Volume::Linear(0.0)),
			CreditsMusic
		));
		time.elapsed_secs()
	});
	let k = ((time.elapsed_secs() - started) / 4.0).clamp(0.0, 1.0);
	for (_, mut s) in &mut ours {
		s.set_volume(Volume::Linear(MUSIC_VOLUME * settings.effects.max(0.3) * k));
	}
	// The game's music (and any chase) fades out as Interlude fades in.
	duck.0 = 1.0 - k;
}

/// The roll itself: over black once the ending fades out, then off to the end card.
#[allow(clippy::too_many_arguments)]
fn roll(
	mut commands: Commands,
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	story: Res<Story>,
	windows: Query<&Window>,
	mut root: Query<(Entity, &mut BackgroundColor), With<CreditsRoot>>,
	mut column: Query<(&mut Node, &ComputedNode), With<CreditsColumn>>,
	mut texts: Query<(&mut TextColor, &BaseAlpha)>,
	mut state: Local<(f32, f32)>
) {
	let (ref mut scroll, ref mut gone) = *state;
	let on = story.fell && story.outcome == Outcome::Escaped;
	if !on {
		for (e, _) in &root {
			commands.entity(e).despawn();
		}
		(*scroll, *gone) = (0.0, 0.0);
		return;
	}
	let Ok((e, mut bg)) = root.single_mut() else {
		spawn(&mut commands);
		return;
	};
	let view_h = windows.single().map(|w| w.height()).unwrap_or(720.0);
	let Ok((mut node, computed)) = column.single_mut() else {
		return;
	};
	let height = computed.size().y * computed.inverse_scale_factor();
	if height < 1.0 {
		return;
	}
	// From just below the screen until the last line sits in the middle of it.
	let travel = height + view_h * 0.5;
	let speed = travel / ROLL_SECS * if keys.pressed(KeyCode::Space) { 8.0 } else { 1.0 };
	let dt = time.delta_secs();
	if *scroll < travel {
		*scroll = (*scroll + speed * dt).min(travel);
	} else {
		// Hold on THE END, then fade off to the end card.
		*gone += dt;
	}
	node.top = Val::Px(view_h - *scroll);
	let a = (1.0 - (*gone - 4.0) / 2.0).clamp(0.0, 1.0);
	bg.0 = Color::srgba(0.0, 0.0, 0.0, a);
	for (mut c, base) in &mut texts {
		c.0 = c.0.with_alpha(base.0 * a);
	}
	if a <= 0.0 {
		commands.entity(e).insert(Visibility::Hidden);
	}
}

/// A line's own opacity, before the fade-out.
#[derive(Component)]
struct BaseAlpha(f32);

fn spawn(commands: &mut Commands) {
	let gold = Color::srgb(0.98, 0.84, 0.45);
	let dim = Color::srgba(0.94, 0.94, 0.9, 0.55);
	let white = Color::srgb(0.95, 0.95, 0.92);
	let text = |s: &str, size: f32, c: Color, face: Face| {
		(
			Text::new(s),
			TextFont {
				font_size: FontSize::Px(size),
				..default()
			},
			TextColor(c),
			BaseAlpha(c.alpha()),
			face,
			TextLayout::justify(Justify::Center)
		)
	};
	commands
		.spawn((
			CreditsRoot,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				overflow: Overflow::clip(),
				..default()
			},
			BackgroundColor(Color::BLACK),
			GlobalZIndex(30)
		))
		.with_children(|p| {
			p.spawn((
				CreditsColumn,
				Node {
					position_type: PositionType::Absolute,
					top: Val::Px(10_000.0),
					width: Val::Percent(100.0),
					flex_direction: FlexDirection::Column,
					align_items: AlignItems::Center,
					row_gap: Val::Px(4.0),
					..default()
				}
			))
			.with_children(|c| {
				c.spawn(text("ST. AGNES", 120.0, gold, Face::Display));
				c.spawn(text("a game by", 16.0, dim, Face::Italic));
				c.spawn(text(US, 30.0, white, Face::Semibold));
				c.spawn(Node {
					height: Val::Px(120.0),
					..default()
				});
				for (role, note) in ROLES {
					c.spawn(text(&role.to_uppercase(), 14.0, dim, Face::Osd));
					c.spawn(text(US, 26.0, white, Face::Semibold));
					if !note.is_empty() {
						c.spawn(text(&format!("({note})"), 14.0, dim, Face::Italic));
					}
					c.spawn(Node {
						height: Val::Px(46.0),
						..default()
					});
				}
				c.spawn(Node {
					height: Val::Px(80.0),
					..default()
				});
				c.spawn(text(
					"No ghosts were harmed in the making of this game.",
					16.0,
					dim,
					Face::Italic
				));
				c.spawn(text("Several were mildly inconvenienced.", 16.0, dim, Face::Italic));
				c.spawn(text("(by 507KAZ and Claude)", 14.0, dim, Face::Italic));
				c.spawn(Node {
					height: Val::Px(140.0),
					..default()
				});
				c.spawn(text("Thank you for playing", 18.0, dim, Face::Italic));
				c.spawn(text("THE END", 110.0, gold, Face::Display));
				c.spawn(text("of a game by 507KAZ and Claude", 16.0, dim, Face::Italic));
			});
		});
}
