//! The items HUD: the phone viewfinder, the item slots and the noise marker.

use super::*;

#[derive(Component)]
pub(super) struct SlotText(usize);
#[derive(Component)]
pub(super) struct SlotBar(usize);
#[derive(Component)]
pub(super) struct DetonateRow;
#[derive(Component)]
pub(super) struct DetonateText;
#[derive(Component)]
pub(super) struct NoiseMark;
#[derive(Component)]
pub(super) struct Viewfinder;
#[derive(Component)]
pub(super) struct ViewfinderText;
#[derive(Component)]
pub(super) struct Shutter;
#[derive(Component)]
pub(super) struct ItemsPanel;

const ACCENT: Color = Color::srgba(0.93, 0.78, 0.5, 0.9);

pub(super) fn setup_hud(
	mut commands: Commands,
	map: Res<MapChoice>
) {
	if !map.haunted() {
		return;
	}
	let font = |s: f32| TextFont {
		font_size: FontSize::Px(s),
		..default()
	};
	let shadow = TextShadow {
		offset: Vec2::new(0.0, 1.0),
		color:  Color::srgba(0.0, 0.0, 0.0, 0.7)
	};

	spawn_viewfinder(&mut commands, &font, shadow);
	spawn_items_panel(&mut commands, &font, shadow);
	spawn_noise_mark(&mut commands, &font, shadow);
}

/// Phone viewfinder: the screen fills your view.
fn spawn_viewfinder(
	commands: &mut Commands,
	font: &impl Fn(f32) -> TextFont,
	shadow: TextShadow
) {
	commands
		.spawn((
			Viewfinder,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				..default()
			},
			Visibility::Hidden
		))
		.with_children(|p| {
			// Corner brackets.
			for (l, t) in [(true, true), (false, true), (true, false), (false, false)] {
				for horiz in [true, false] {
					let mut n = Node {
						position_type: PositionType::Absolute,
						width: Val::Px(if horiz { 46.0 } else { 2.0 }),
						height: Val::Px(if horiz { 2.0 } else { 46.0 }),
						..default()
					};
					if l {
						n.left = Val::Percent(8.0);
					} else {
						n.right = Val::Percent(8.0);
					}
					if t {
						n.top = Val::Percent(10.0);
					} else {
						n.bottom = Val::Percent(10.0);
					}
					p.spawn((n, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.75))));
				}
			}
			// Focus square.
			p.spawn((
				Node {
					position_type: PositionType::Absolute,
					left: Val::Percent(50.0),
					top: Val::Percent(50.0),
					width: Val::Px(84.0),
					height: Val::Px(84.0),
					margin: UiRect {
						left: Val::Px(-42.0),
						top: Val::Px(-42.0),
						..default()
					},
					border: UiRect::all(Val::Px(1.5)),
					..default()
				},
				BorderColor::all(Color::srgba(1.0, 0.86, 0.35, 0.9))
			));
			p.spawn((
				ViewfinderText,
				Text::new("PHOTO"),
				font(14.0),
				Face::Semibold,
				TextColor(Color::srgba(1.0, 0.86, 0.35, 0.95)),
				shadow,
				Node {
					position_type: PositionType::Absolute,
					left: Val::Percent(50.0),
					bottom: Val::Percent(11.5),
					margin: UiRect::left(Val::Px(-60.0)),
					width: Val::Px(120.0),
					..default()
				},
				TextLayout::justify(Justify::Center)
			));
			// Shutter button.
			p.spawn((
				Node {
					border_radius: BorderRadius::MAX,
					position_type: PositionType::Absolute,
					right: Val::Percent(4.0),
					top: Val::Percent(50.0),
					width: Val::Px(46.0),
					height: Val::Px(46.0),
					margin: UiRect::top(Val::Px(-23.0)),
					border: UiRect::all(Val::Px(3.0)),
					..default()
				},
				BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.85))
			));
		});
	commands.spawn((
		Shutter,
		Node {
			position_type: PositionType::Absolute,
			width: Val::Percent(100.0),
			height: Val::Percent(100.0),
			..default()
		},
		BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.0))
	));
}

/// Items, bottom right.
fn spawn_items_panel(
	commands: &mut Commands,
	font: &impl Fn(f32) -> TextFont,
	shadow: TextShadow
) {
	commands
		.spawn((
			ItemsPanel,
			Node {
				position_type: PositionType::Absolute,
				// Inside the camcorder's corner bracket.
				right: Val::Percent(4.8),
				bottom: Val::Percent(4.2),
				flex_direction: FlexDirection::Column,
				align_items: AlignItems::FlexEnd,
				row_gap: Val::Px(10.0),
				..default()
			},
			Visibility::Hidden
		))
		.with_children(|p| {
			p.spawn((
				DetonateRow,
				Node {
					column_gap: Val::Px(8.0),
					align_items: AlignItems::Center,
					display: Display::None,
					..default()
				}
			))
			.with_children(|row| {
				row.spawn((
					Node {
						border_radius: BorderRadius::all(Val::Px(4.0)),
						width: Val::Px(22.0),
						height: Val::Px(22.0),
						border: UiRect::all(Val::Px(1.0)),
						justify_content: JustifyContent::Center,
						align_items: AlignItems::Center,
						..default()
					},
					BorderColor::all(Color::srgba(1.0, 0.55, 0.3, 0.9)),
					
					BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.3))
				))
				.with_child((Text::new("G"), font(13.0), Face::Semibold, TextColor(TEXT)));
				row.spawn((
					DetonateText,
					Text::new(""),
					font(15.0),
					TextColor(Color::srgb(1.0, 0.7, 0.45)),
					shadow
				));
			});
			p.spawn(Node {
				column_gap: Val::Px(18.0),
				..default()
			})
			.with_children(|row| {
				for (i, _) in ITEMS.iter().enumerate() {
					row.spawn(Node {
						flex_direction: FlexDirection::Column,
						align_items: AlignItems::Center,
						row_gap: Val::Px(4.0),
						..default()
					})
					.with_children(|c| {
						c.spawn((SlotText(i), Text::new(""), font(14.0), TextColor(DIM), shadow));
						c.spawn((
							SlotBar(i),
							Node {
								width: Val::Percent(100.0),
								height: Val::Px(2.0),
								..default()
							},
							BackgroundColor(ACCENT)
						));
					});
				}
			});
		});
}

/// "You made noise": a small mark under the crosshair.
fn spawn_noise_mark(
	commands: &mut Commands,
	font: &impl Fn(f32) -> TextFont,
	shadow: TextShadow
) {
	commands
		.spawn(Node {
			position_type: PositionType::Absolute,
			top: Val::Percent(50.0),
			width: Val::Percent(100.0),
			margin: UiRect::top(Val::Px(52.0)),
			justify_content: JustifyContent::Center,
			..default()
		})
		.with_child((
			NoiseMark,
			Text::new("((  noise  ))"),
			font(13.0),
			Face::Semibold,
			TextColor(Color::srgba(1.0, 0.6, 0.35, 0.0)),
			shadow,
			Visibility::Hidden
		));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn hud(
	inv: Res<Inventory>,
	story: Res<Story>,
	controls: Res<Controls>,
	archives: Res<Archives>,
	mut panel: Query<&mut Visibility, (With<ItemsPanel>, Without<Viewfinder>)>,
	mut finder: Query<&mut Visibility, (With<Viewfinder>, Without<ItemsPanel>)>,
	mut finder_text: Query<&mut Text, (With<ViewfinderText>, Without<SlotText>, Without<DetonateText>)>,
	mut slots: Query<
		(&SlotText, &mut Text, &mut TextColor),
		(Without<ViewfinderText>, Without<DetonateText>, Without<NoiseMark>)
	>,
	mut bars: Query<(&SlotBar, &mut BackgroundColor), Without<Shutter>>,
	mut det_row: Query<&mut Node, With<DetonateRow>>,
	mut det_text: Query<&mut Text, (With<DetonateText>, Without<SlotText>, Without<ViewfinderText>)>,
	mut mark: Query<
		(&mut TextColor, &mut Visibility),
		(
			With<NoiseMark>,
			Without<SlotText>,
			Without<ItemsPanel>,
			Without<Viewfinder>
		)
	>,
	mut shutter: Query<&mut BackgroundColor, (With<Shutter>, Without<SlotBar>)>
) {
	let playing = !crate::journey::away() && !crate::endgame::held() && story.intro_done && story.outcome == Outcome::Playing && controls.locked;
	if let Ok(mut v) = panel.single_mut() {
		*v = if playing {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	if let Ok(mut v) = finder.single_mut() {
		*v = if playing && inv.phone_up() {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	if let Ok(mut t) = finder_text.single_mut() {
		let s = if archives.waiting().is_some() {
			"PHOTO  ·  FILE IN RANGE?"
		} else {
			"PHOTO"
		};
		if t.0 != s {
			t.0 = s.into();
		}
	}
	for (s, mut t, mut c) in &mut slots {
		let name = match ITEMS[s.0] {
			Item::Flashlight => "Flashlight".to_string(),
			Item::Phone => "Phone".to_string(),
			Item::Firecrackers => format!("Homemade firecrackers  ×{}", inv.crackers)
		};
		if t.0 != name {
			t.0 = name;
		}
		c.0 = if s.0 == slot(inv.selected) {
			TEXT
		} else {
			DIM.with_alpha(0.45)
		};
	}
	for (b, mut c) in &mut bars {
		c.0 = if b.0 == slot(inv.selected) { ACCENT } else { Color::NONE };
	}
	if let Ok(mut n) = det_row.single_mut() {
		n.display = if inv.placed.is_empty() {
			Display::None
		} else {
			Display::Flex
		};
	}
	if let Ok(mut t) = det_text.single_mut() {
		let s = format!("Detonate  ({} set)", inv.placed.len());
		if t.0 != s {
			t.0 = s;
		}
	}
	if let Ok((mut c, mut v)) = mark.single_mut() {
		let a = (inv.noise_mark / 0.6).min(1.0) * 0.9;
		c.0 = Color::srgba(1.0, 0.6, 0.35, a);
		*v = if a > 0.02 && playing {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	if let Ok(mut c) = shutter.single_mut() {
		c.0 = Color::srgba(1.0, 1.0, 1.0, (inv.shutter / 0.18).powi(2) * 0.7);
	}
}
