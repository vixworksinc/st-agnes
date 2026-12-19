//! The story's on-screen UI: objective, detection meter, subtitles, the opening bars.

use super::*;

#[derive(Component)]
pub(super) struct ObjectiveText;
#[derive(Component)]
pub(super) struct ObjectiveDetail;
#[derive(Component)]
pub(super) struct ObjectivePanel;
#[derive(Component)]
pub(super) struct DetectBar;
#[derive(Component)]
pub(super) struct DetectFill;
#[derive(Component)]
pub(super) struct FlashOverlay;
#[derive(Component)]
pub struct SubtitleText;
#[derive(Component)]
pub(super) struct Letterbox;
#[derive(Component)]
pub(super) struct Blackout;
#[derive(Component)]
pub(super) struct LocationCard;

const ACCENT: Color = Color::srgba(0.93, 0.78, 0.5, 0.85);

pub(super) fn setup_ui(
	mut commands: Commands,
	map: Res<MapChoice>
) {
	if !map.haunted() {
		return;
	}
	let font = |size: f32| TextFont {
		font_size: FontSize::Px(size),
		..default()
	};

	spawn_objective_panel(&mut commands, &font);
	spawn_detect_meter(&mut commands);
	spawn_letterbox(&mut commands);
	spawn_subtitle_line(&mut commands, &font);
	spawn_location_card(&mut commands, &font);
	spawn_overlays(&mut commands);
}

/// Objective, top left: a thin rule, a small label, the goal, then details.
fn spawn_objective_panel(
	commands: &mut Commands,
	font: &impl Fn(f32) -> TextFont
) {
	commands
		.spawn((
			ObjectivePanel,
			Node {
				position_type: PositionType::Absolute,
				// Inside the camcorder's top-left corner bracket.
				left: Val::Px(62.0),
				top: Val::Px(56.0),
				max_width: Val::Px(380.0),
				flex_direction: FlexDirection::Column,
				row_gap: Val::Px(3.0),
				padding: UiRect::left(Val::Px(12.0)),
				border: UiRect::left(Val::Px(2.0)),
				..default()
			},
			BorderColor::all(ACCENT),
			Visibility::Hidden
		))
		.with_children(|p| {
			p.spawn((Text::new("OBJECTIVE"), font(11.0), Face::Semibold, TextColor(ACCENT)));
			p.spawn((
				ObjectiveText,
				Text::new(""),
				font(16.0),
				TextColor(TEXT),
				TextShadow {
					offset: Vec2::new(0.0, 1.0),
					color:  Color::srgba(0.0, 0.0, 0.0, 0.6)
				}
			));
			p.spawn((
				ObjectiveDetail,
				Text::new(""),
				font(13.0),
				TextColor(DIM),
				TextShadow {
					offset: Vec2::new(0.0, 1.0),
					color:  Color::srgba(0.0, 0.0, 0.0, 0.6)
				}
			));
		});
}

/// Detection meter, top centre: a thin line that fills while the guard can see you.
fn spawn_detect_meter(commands: &mut Commands) {
	commands
		.spawn((
			DetectBar,
			Node {
				border_radius: BorderRadius::MAX,
				position_type: PositionType::Absolute,
				left: Val::Percent(50.0),
				top: Val::Px(26.0),
				width: Val::Px(240.0),
				height: Val::Px(3.0),
				margin: UiRect::left(Val::Px(-120.0)),
				..default()
			},
			BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
			
			Visibility::Hidden
		))
		.with_child((
			DetectFill,
			Node {
				border_radius: BorderRadius::MAX,
				width: Val::Percent(0.0),
				height: Val::Percent(100.0),
				..default()
			},
			BackgroundColor(Color::srgb(1.0, 0.75, 0.2))
		));
}

/// Letterbox bars for the opening.
fn spawn_letterbox(commands: &mut Commands) {
	for top in [true, false] {
		let mut n = Node {
			position_type: PositionType::Absolute,
			width: Val::Percent(100.0),
			height: Val::Percent(11.0),
			..default()
		};
		if top {
			n.top = Val::Px(0.0);
		} else {
			n.bottom = Val::Px(0.0);
		}
		commands.spawn((Letterbox, n, BackgroundColor(Color::BLACK)));
	}
}

/// Subtitles: the explorer's thoughts.
fn spawn_subtitle_line(
	commands: &mut Commands,
	font: &impl Fn(f32) -> TextFont
) {
	commands
		.spawn(Node {
			position_type: PositionType::Absolute,
			// Above the minimap, so long lines never run over it.
			bottom: Val::Percent(25.0),
			width: Val::Percent(100.0),
			justify_content: JustifyContent::Center,
			..default()
		})
		.with_child((
			SubtitleText,
			Text::new(""),
			font(27.0),
			Face::Caption,
			TextColor(TEXT),
			TextShadow {
				offset: Vec2::new(0.0, 1.5),
				color:  Color::srgba(0.0, 0.0, 0.0, 0.8)
			},
			TextLayout::justify(Justify::Center)
		));
}

/// Location card, lower left, during the opening.
fn spawn_location_card(
	commands: &mut Commands,
	font: &impl Fn(f32) -> TextFont
) {
	commands
		.spawn((
			LocationCard,
			Node {
				position_type: PositionType::Absolute,
				left: Val::Percent(3.2),
				top: Val::Percent(17.0),
				flex_direction: FlexDirection::Column,
				row_gap: Val::Px(2.0),
				..default()
			}
		))
		.with_children(|p| {
			p.spawn((
				Text::new(if crate::world::mall() {
					"WINTERGROVE MALL"
				} else if crate::world::school() {
					"HOLLOWAY HIGH SCHOOL"
				} else {
					"ST. AGNES GENERAL HOSPITAL"
				}),
				font(30.0),
				Face::Display,
				TextColor(TEXT.with_alpha(0.0))
			));
			p.spawn((
				Text::new(if crate::world::mall() {
					"Closed 1999.  The lights still come on every night."
				} else if crate::world::school() {
					"Closed 1997.  Nineteen pupils never signed out."
				} else {
					"Closed 1994.  Six miles from the nearest road."
				}),
				font(15.0),
				Face::Italic,
				TextColor(TEXT.with_alpha(0.0))
			));
		});
}

/// Camera flash, and the fade in from black at the start.
fn spawn_overlays(commands: &mut Commands) {
	// Camera flash.
	commands.spawn((
		FlashOverlay,
		Node {
			position_type: PositionType::Absolute,
			width: Val::Percent(100.0),
			height: Val::Percent(100.0),
			..default()
		},
		BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.0)),
		Pickable::IGNORE
	));

	// Fade in from black at the start.
	commands.spawn((
		Blackout,
		Node {
			position_type: PositionType::Absolute,
			width: Val::Percent(100.0),
			height: Val::Percent(100.0),
			..default()
		},
		BackgroundColor(Color::BLACK),
		Pickable::IGNORE
	));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn opening_ui(
	time: Res<Time>,
	mut story: ResMut<Story>,
	mut outro: Local<f32>,
	mut bars: Query<&mut Node, With<Letterbox>>,
	mut black: Query<&mut BackgroundColor, With<Blackout>>,
	card: Query<&Children, With<LocationCard>>,
	mut card_text: Query<&mut TextColor>
) {
	let t = story.intro_t;
	// Letterbox: on during the opening, slides away over a second once it's done.
	if story.intro_done {
		*outro = (*outro + time.delta_secs()).min(1.0);
	}
	let o = *outro * *outro * (3.0 - 2.0 * *outro);
	for mut n in &mut bars {
		n.height = Val::Percent(11.0 * (1.0 - o));
	}
	if let Ok(mut c) = black.single_mut() {
		story.fade = (story.fade - time.delta_secs()).max(0.0);
		let dip = (story.fade / 0.35).min(1.0);
		c.0 = Color::BLACK.with_alpha((1.0 - (t / 2.5).clamp(0.0, 1.0)).max(dip));
	}
	if let Ok(children) = card.single() {
		let a = ((t - 1.5) / 1.2).clamp(0.0, 1.0) * (1.0 - ((t - 7.0) / 1.5).clamp(0.0, 1.0)) * (1.0 - o);
		for (i, c) in children.iter().enumerate() {
			if let Ok(mut tc) = card_text.get_mut(c) {
				tc.0 = TEXT.with_alpha(a * if i == 0 { 1.0 } else { 0.7 });
			}
		}
	}
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn objective_ui(
	story: Res<Story>,
	(archives, slender): (Res<crate::archives::Archives>, Res<crate::slender::Slender>),
	detection: Res<Detection>,
	controls: Res<Controls>,
	power: Res<crate::power::PowerState>,
	eg: Res<crate::endgame::Endgame>,
	mut text: Query<&mut Text, (With<ObjectiveText>, Without<ObjectiveDetail>)>,
	mut detail: Query<&mut Text, (With<ObjectiveDetail>, Without<ObjectiveText>)>,
	mut panel: Query<&mut Visibility, (With<ObjectivePanel>, Without<DetectBar>)>,
	mut bar: Query<&mut Visibility, (With<DetectBar>, Without<ObjectivePanel>)>,
	mut fill: Query<
		(&mut Node, &mut BackgroundColor),
		(
			With<DetectFill>,
			Without<FlashOverlay>,
			Without<Letterbox>,
			Without<Blackout>
		)
	>,
	mut flash: Query<
		&mut BackgroundColor,
		(
			With<FlashOverlay>,
			Without<DetectFill>,
			Without<Letterbox>,
			Without<Blackout>
		)
	>
) {
	if let Ok(mut v) = panel.single_mut() {
		*v = if story.intro_done && story.outcome == Outcome::Playing && controls.locked {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	if let Some((goal, more)) = crate::journey::goal() {
		if let (Ok(mut t), Ok(mut d)) = (text.single_mut(), detail.single_mut()) {
			if t.0 != goal {
				t.0 = goal;
			}
			if d.0 != more {
				d.0 = more;
			}
		}
		if let Ok(mut v) = bar.single_mut() {
			*v = Visibility::Hidden;
		}
		return;
	}
	let (done, total) = (archives.photographed(), archives.total());
	let (goal, mut more) = if archives.all_done() {
		if story.ambush.is_some() {
			(
				"RUN. Get out and into the trees.".to_string(),
				"Don't stop.".to_string()
			)
		} else {
			(
				"Get out the way you came in.".to_string(),
				format!("All {total} files photographed.")
			)
		}
	} else if archives.waiting().is_some() {
		(
			"Photograph the file.".to_string(),
			format!(
				"K for your phone, then click.
{done} / {total} files"
			)
		)
	} else if archives.open_drawer().is_some() {
		("Take out the file.".to_string(), format!("{done} / {total} files"))
	} else if story.been_inside || story.windows_broken > 0 {
		(
			"Find the archive cabinets.".to_string(),
			format!(
				"Not every room has one. Search them.
{done} / {total} files photographed"
			)
		)
	} else if story.has_axe {
		(
			"Break a window and climb in.".to_string(),
			"Not the front door: it's alarmed.".to_string()
		)
	} else {
		(
			"Find another way in.".to_string(),
			"Look around the back of the building.".to_string()
		)
	};
	let (goal, mut more) = if !crate::world::pages() {
		(goal, more)
	} else if slender.count() == crate::slender::PAGES {
		(
			"That's all eight.".to_string(),
			"Something's coming up the road.".to_string()
		)
	} else if !story.been_inside {
		(
			"Find a way in.".to_string(),
			if crate::world::mall() {
				"Try the loading bay, round the back.".to_string()
			} else {
				"The doors are chained. Look round the back.".to_string()
			}
		)
	} else if crate::world::mall() {
		(
			"Find the eight security tapes.".to_string(),
			format!(
				"Somebody left them in the shops that are open.\n{} / {} tapes",
				slender.count(),
				crate::slender::PAGES
			)
		)
	} else {
		(
			"Find the eight pages.".to_string(),
			format!(
				"They're on the walls, in the rooms.\n{} / {} pages",
				slender.count(),
				crate::slender::PAGES
			)
		)
	};
	// The endgame has its own goal.
	let (goal, mut more) = match crate::endgame::logic::objective(eg.phase, crate::world::pages()) {
		_ if eg.held.is_some() => ("Don't move.".to_string(), "There's nowhere to go.".to_string()),
		Some(o) => o,
		None => (goal, more)
	};
	// The building's dead until the generator in the basement runs.
	if eg.phase == crate::endgame::Phase::Free
		&& story.been_inside
		&& !crate::world::pages()
		&& !archives.all_done()
		&& power.total() > 0
		&& power.count() < power.total()
	{
		more = format!("{more}\nPower: off. The generator's in the basement.");
	}
	if let Ok(mut tt) = text.single_mut() {
		if tt.0 != goal {
			tt.0 = goal;
		}
	}
	if let Ok(mut dt) = detail.single_mut() {
		if dt.0 != more {
			dt.0 = more;
		}
	}
	if let Ok(mut v) = bar.single_mut() {
		*v = if detection.seconds > 0.01 {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	if let Ok((mut n, mut c)) = fill.single_mut() {
		let f = (detection.seconds / DETECT_LIMIT).clamp(0.0, 1.0);
		n.width = Val::Percent(f * 100.0);
		c.0 = Color::srgb(1.0, 0.75 * (1.0 - f), 0.2 * (1.0 - f));
	}
	if let Ok(mut c) = flash.single_mut() {
		c.0 = Color::srgba(1.0, 1.0, 1.0, (story.flash / 0.35).powi(2) * 0.85);
	}
}
