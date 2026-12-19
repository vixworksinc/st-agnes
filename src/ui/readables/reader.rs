//! The reading overlay: look at it, press E, and it fills the screen. A, D or the
//! arrow keys turn pages (a book opens as a spread), Esc or E puts it down. Reading
//! is local: your teammates see nothing, and the guard keeps walking.

use bevy::{prelude::*, ui::FocusPolicy, window::PrimaryWindow};

use super::{
	catalogue::{Kind, Layout, Readable},
	image_gen,
	nav::PageNav,
	objects::image_of,
	paper, Journal, Library, ReadFonts
};
use crate::{
	hud::Face,
	story::{Outcome, Story, StoryAction, Subtitles},
	Controls
};

/// What is open.
#[derive(Resource, Default)]
pub struct Reader {
	pub open:    Option<Open>,
	/// Rebuild the pages next frame.
	pub dirty:   bool,
	/// We froze the controls: give them back on close.
	froze:       bool,
	/// Open this one next frame (the journal's request).
	pub pending: Option<usize>,
	/// The player's name for `{name}`.
	pub name:    String,
	/// Opened this frame: the E that opened it must not close it.
	fresh:       bool
}

#[derive(Clone, Copy)]
pub struct Open {
	pub index: usize,
	pub nav:   PageNav
}

#[derive(Component)]
pub struct ReaderRoot;
#[derive(Component)]
pub struct ReaderBody;
#[derive(Component)]
pub struct ReaderHint;
/// Text in the Nosifer face (set after the shared font pass).
#[derive(Component)]
pub struct Nosifer;

impl Reader {
	pub fn mark_dirty(&mut self) {
		self.dirty = true;
	}
}

/// `{name}` becomes the reader's name, or "you".
pub fn fill(
	text: &str,
	name: &str
) -> String {
	let n = name.trim();
	text.replace("{name}", if n.is_empty() { "you" } else { n })
}

pub fn spawn_root(mut commands: Commands) {
	commands
		.spawn((
			ReaderRoot,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				flex_direction: FlexDirection::Column,
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				row_gap: Val::Px(10.0),
				display: Display::None,
				..default()
			},
			BackgroundColor(Color::srgba(0.01, 0.01, 0.012, 0.9)),
			FocusPolicy::Block,
			GlobalZIndex(40)
		))
		.with_children(|p| {
			p.spawn((
				ReaderBody,
				Node {
					column_gap: Val::Px(10.0),
					align_items: AlignItems::Center,
					justify_content: JustifyContent::Center,
					..default()
				}
			));
			p.spawn((
				ReaderHint,
				Text::new(""),
				TextFont {
					font_size: FontSize::Px(15.0),
					..default()
				},
				Face::Regular,
				TextColor(Color::srgba(0.93, 0.92, 0.89, 0.55))
			));
		});
}

/// E on an item (or a journal click) opens it.
#[allow(clippy::too_many_arguments)]
pub fn begin(
	mut events: MessageReader<StoryAction>,
	mut reader: ResMut<Reader>,
	mut journal: ResMut<Journal>,
	lib: Res<Library>,
	mut controls: ResMut<Controls>,
	mut subs: ResMut<Subtitles>,
	look: Option<Res<crate::customize::Look>>
) {
	let mut want = reader.pending.take();
	for ev in events.read() {
		if let StoryAction::Readable(i) = ev {
			want = Some(*i);
		}
	}
	let Some(i) = want else { return };
	let Some(r) = lib.0.items.get(i) else { return };
	if reader.open.is_some() {
		return;
	}
	reader.name = look.map(|l| l.0.name.clone()).unwrap_or_default();
	reader.open = Some(Open {
		index: i,
		nav:   PageNav::new(r.pages.len(), r.kind.spread())
	});
	reader.dirty = true;
	reader.fresh = true;
	if controls.locked && !controls.frozen {
		controls.frozen = true;
		reader.froze = true;
	}
	if !journal.found.contains(&i) {
		journal.found.push(i);
		if let Some(t) = &r.thought {
			subs.say(t, 3.4);
		}
	}
}

/// Page turning, closing, and keeping the reader out of the way of the run ending.
pub fn keys(
	keys: Res<ButtonInput<KeyCode>>,
	mut reader: ResMut<Reader>,
	mut controls: ResMut<Controls>,
	story: Res<Story>
) {
	let Some(mut o) = reader.open else { return };
	let fresh = std::mem::take(&mut reader.fresh);
	let close = keys.just_pressed(KeyCode::Escape)
		|| (keys.just_pressed(KeyCode::KeyE) && !fresh)
		|| keys.just_pressed(KeyCode::Backspace)
		|| story.outcome != Outcome::Playing;
	if close {
		reader.open = None;
		if reader.froze {
			reader.froze = false;
			if story.outcome == Outcome::Playing {
				controls.frozen = false;
			}
		}
		super::set_reading(false);
		return;
	}
	let mut turned = false;
	if keys.just_pressed(KeyCode::KeyD) || keys.just_pressed(KeyCode::ArrowRight) {
		turned = o.nav.next();
	}
	if keys.just_pressed(KeyCode::KeyA) || keys.just_pressed(KeyCode::ArrowLeft) {
		turned |= o.nav.prev();
	}
	if turned {
		reader.open = Some(o);
		reader.dirty = true;
	}
	super::set_reading(true);
}

#[allow(clippy::too_many_arguments)]
pub fn build(
	mut commands: Commands,
	mut reader: ResMut<Reader>,
	lib: Res<Library>,
	mut images: ResMut<Assets<Image>>,
	mut root: Query<&mut Node, (With<ReaderRoot>, Without<ReaderBody>)>,
	body: Query<(Entity, Option<&Children>), With<ReaderBody>>,
	mut hint: Query<&mut Text, With<ReaderHint>>,
	window: Query<&Window, With<PrimaryWindow>>
) {
	let showing = reader.open.is_some();
	if let Ok(mut n) = root.single_mut() {
		let d = if showing { Display::Flex } else { Display::None };
		if n.display != d {
			n.display = d;
		}
	}
	if !reader.dirty {
		return;
	}
	reader.dirty = false;
	let Ok((body, kids)) = body.single() else { return };
	for k in kids.into_iter().flatten() {
		commands.entity(*k).despawn();
	}
	let Some(o) = reader.open else { return };
	let Some(r) = lib.0.items.get(o.index) else { return };
	let (ww, wh) = window
		.single()
		.map(|w| (w.width(), w.height()))
		.unwrap_or((1280.0, 720.0));
	let pages = if r.kind.spread() { 2.0 } else { 1.0 };
	// Page aspect: tall for sheets and books, wide for maps and photographs.
	let aspect: f32 = match r.kind {
		Kind::Map | Kind::Photo | Kind::Evidence => 1.35,
		Kind::Polaroid => 0.85,
		Kind::Note => 0.9,
		_ => 0.72
	};
	let mut ph = (wh * 0.84).min(720.0);
	let mut pw = ph * aspect;
	if pw * pages + 30.0 > ww * 0.96 {
		pw = (ww * 0.96 - 30.0) / pages;
		ph = pw / aspect;
	}
	let (left, right) = o.nav.visible();
	let name = reader.name.clone();
	let seed = image_gen::seed_of(&r.id);
	commands.entity(body).with_children(|b| {
		for (slot, pg) in [Some(left), right].into_iter().flatten().enumerate() {
			page(
				b,
				r,
				pg,
				&name,
				pw,
				ph,
				seed ^ (slot as u64 * 977 + pg as u64),
				&mut images
			);
		}
	});
	let mut hint_text = String::from("Esc  put it down");
	if o.nav.count > 1 {
		hint_text = format!("A / D  turn the page      {}      Esc  put it down", o.nav.label());
	}
	if let Some(c) = r.clue.as_deref().and_then(|c| lib.0.find(c)) {
		if !o.nav.can_next() {
			hint_text = format!("{hint_text}\nSee also: {}", fill(&lib.0.items[c].title, &name));
		}
	}
	if let Ok(mut t) = hint.single_mut() {
		t.0 = hint_text;
	}
}

fn body_size(chars: usize) -> f32 {
	match chars {
		0..=220 => 22.0,
		221..=420 => 19.0,
		421..=650 => 16.5,
		651..=900 => 14.5,
		_ => 13.0
	}
}

#[allow(clippy::too_many_arguments)]
fn page(
	b: &mut ChildSpawnerCommands,
	r: &Readable,
	index: usize,
	name: &str,
	pw: f32,
	ph: f32,
	seed: u64,
	images: &mut Assets<Image>
) {
	let pg = &r.pages[index];
	let scale = ph / 700.0;
	let pad = 30.0 * scale;
	let paper_tex = images.add(image_of(paper::sheet(
		r.kind,
		(pw * 0.55) as usize,
		(ph * 0.55) as usize,
		seed,
		0.5
	)));
	let ink = paper::ink_colour(r.kind);
	let ink = Color::srgb(ink[0], ink[1], ink[2]);
	let backrooms = r.backrooms_level().is_some();
	let text = fill(&pg.text, name);
	let size =
		(body_size(text.chars().count()) * scale.max(0.75)).max(11.0) * if pg.image.is_some() { 0.9 } else { 1.0 };

	let has_image = pg.image.is_some();
	let image_first = match pg.layout {
		Layout::ImageFull => true,
		Layout::ImageBelow => false,
		Layout::Auto => matches!(
			r.kind,
			Kind::Newspaper | Kind::Photo | Kind::Poster | Kind::Evidence | Kind::Polaroid | Kind::Xray | Kind::Map
		)
	};
	let image_share = if text.is_empty() {
		1.0
	} else if pg.layout == Layout::ImageFull {
		0.68
	} else {
		0.42
	};

	b.spawn((
		Node {
			width: Val::Px(pw),
			height: Val::Px(ph),
			flex_direction: FlexDirection::Column,
			padding: UiRect::all(Val::Px(pad)),
			row_gap: Val::Px(10.0 * scale),
			overflow: Overflow::clip(),
			..default()
		},
		ImageNode::new(paper_tex),
		BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.6))
	))
	.with_children(|p| {
		// The title heads the first page.
		if index == 0
			&& !(has_image
				&& matches!(
					r.kind,
					Kind::Photo | Kind::Polaroid | Kind::Xray | Kind::Evidence | Kind::Map
				)
				&& text.is_empty())
		{
			let title = fill(&r.title, name);
			let (face, tsize) = if backrooms {
				(None, 24.0 * scale)
			} else if r.kind.printed() {
				(Some(Face::Display), 42.0 * scale)
			} else if r.glow {
				(Some(Face::Osd), 30.0 * scale)
			} else {
				(Some(Face::Regular), 20.0 * scale)
			};
			let mut e = p.spawn((
				Text::new(title),
				TextFont {
					font_size: FontSize::Px(tsize),
					..default()
				},
				TextColor(ink),
				TextLayout::justify(if r.kind.printed() {
					Justify::Center
				} else {
					Justify::Left
				})
			));
			match face {
				Some(f) => {
					e.insert(f);
				}
				None => {
					e.insert((Face::Regular, Nosifer));
				}
			}
		}
		let picture = |p: &mut ChildSpawnerCommands, images: &mut Assets<Image>| {
			let Some(id) = pg.image.as_deref() else { return };
			let (iw, ih) = image_gen::size_of(id);
			let handle = images.add(image_of(image_gen::render_sized(id, iw * 2, ih * 2)));
			let framed = matches!(r.kind, Kind::Photo | Kind::Polaroid | Kind::Evidence);
			p.spawn((
				Node {
					width: Val::Percent(100.0),
					height: Val::Percent(image_share * 100.0),
					min_height: Val::Px(40.0),
					border: UiRect::all(Val::Px(if framed { 5.0 * scale } else { 2.0 * scale })),
					justify_content: JustifyContent::Center,
					..default()
				},
				BorderColor::all(if framed {
					Color::srgb(0.9, 0.9, 0.86)
				} else {
					Color::srgba(0.0, 0.0, 0.0, 0.7)
				}),
				BackgroundColor(Color::BLACK)
			))
			.with_child((
				Node {
					height: Val::Percent(100.0),
					aspect_ratio: Some(iw as f32 / ih as f32),
					..default()
				},
				ImageNode::new(handle)
			));
		};
		let words = |p: &mut ChildSpawnerCommands| {
			if text.is_empty() {
				return;
			}
			let face = if r.kind.printed() && r.kind != Kind::Poster {
				Face::Regular
			} else if r.glow {
				Face::Osd
			} else {
				Face::Regular
			};
			let poster = r.kind == Kind::Poster;
			p.spawn((
				Text::new(text.clone()),
				TextFont {
					font_size: if poster {
						FontSize::Px(size * 1.15)
					} else if r.glow {
						FontSize::Px(size * 1.25)
					} else {
						FontSize::Px(size)
					},
					..default()
				},
				face,
				TextColor(ink),
				TextLayout::justify(if poster { Justify::Center } else { Justify::Left }),
				Node {
					width: Val::Percent(100.0),
					..default()
				}
			));
		};
		if has_image && image_first {
			picture(p, images);
			words(p);
		} else {
			words(p);
			if has_image {
				picture(p, images);
			}
		}
		// A page number at the foot of a book's page.
		if r.pages.len() > 1 {
			p.spawn((
				Text::new(format!("- {} -", index + 1)),
				TextFont {
					font_size: FontSize::Px(13.0 * scale.max(0.8)),
					..default()
				},
				Face::Regular,
				TextColor(ink.with_alpha(0.55)),
				Node {
					position_type: PositionType::Absolute,
					bottom: Val::Px(8.0 * scale),
					align_self: AlignSelf::Center,
					..default()
				}
			));
		}
	});
}

/// The Nosifer face goes on after the shared font pass.
pub fn nosifer_font(
	fonts: Res<ReadFonts>,
	mut q: Query<&mut TextFont, With<Nosifer>>
) {
	for mut tf in &mut q {
		if tf.font != FontSource::from(fonts.nosifer.clone()) {
			tf.font = FontSource::from(fonts.nosifer.clone());
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn name_slot() {
		assert_eq!(fill("MISSING: {name}", "Dana"), "MISSING: Dana");
		assert_eq!(fill("MISSING: {name}", "  "), "MISSING: you");
		assert_eq!(fill("no slot", "x"), "no slot");
	}

	#[test]
	fn longer_text_is_set_smaller() {
		assert!(body_size(100) > body_size(500));
		assert!(body_size(500) > body_size(1000));
	}
}
