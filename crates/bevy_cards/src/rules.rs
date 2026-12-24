//! The rules of the game, for a player to read at the table.
//!
//! The host gives the pages ([`crate::CardSessionSpec::rules`]) and opens them
//! for a viewer ([`RulesView`], on the viewer's entity). They are drawn over
//! that viewer's part of the window only. While they are open, no key, pad
//! button or click acts at that viewer's seat; the table itself goes on. The
//! panel has buttons for a pointer; a host turns the pages from its own menu
//! input.

use bevy::prelude::*;
use bevy::ui::{FocusPolicy, UiTargetCamera};
use bevy_poker_core::Card;

use crate::layout::{TableLayout, CARD_SIZE};
use crate::session::CardSession;
use crate::skin::{face_rect, CardFaces, TableSkin};
use crate::ui::{Control, ControlText};
use crate::viewer::{InView, TableViewer};
use crate::TableOwned;

/// One page of the rules.
#[derive(Clone, Debug, PartialEq)]
pub struct RulesPage {
    pub title: String,
    pub lines: Vec<RuleLine>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RuleLine {
    Words(String),
    /// Cards with a name: a hand, in a list of what beats what.
    Hand { name: String, cards: Vec<Card>, about: String },
}

/// The rules as one viewer has them (on the viewer's entity).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RulesView {
    #[default]
    Closed,
    Open { page: usize },
}

impl RulesView {
    pub fn is_open(self) -> bool {
        self != Self::Closed
    }

    /// Turn `by` pages of `pages`, and stop at the ends. Whether a page turned.
    pub fn turn(&mut self, by: isize, pages: usize) -> bool {
        let Self::Open { page } = self else { return false };
        let to = page.saturating_add_signed(by).min(pages.saturating_sub(1));
        std::mem::replace(page, to) != to
    }

    /// Do what one of the panel's own controls says. Whether it is one.
    pub fn press(&mut self, control: Control, pages: usize) -> bool {
        match control {
            Control::PageBack => {
                self.turn(-1, pages);
            }
            Control::PageOn => {
                self.turn(1, pages);
            }
            Control::CloseRules => *self = Self::Closed,
            _ => return false,
        }
        true
    }
}

#[derive(Component)]
pub(crate) struct RulesPanel;

/// Over every other control of the table.
const RULES_Z: i32 = 20;

/// Draw each viewer's open page, again when the page or the view's shape
/// changes.
#[allow(clippy::type_complexity)]
pub(crate) fn draw_the_rules(
    mut commands: Commands,
    session: Option<Res<CardSession>>,
    skin: Option<Res<TableSkin>>,
    viewers: Query<(Entity, &TableViewer, &RulesView, &TableLayout), Or<(Changed<RulesView>, Changed<TableLayout>)>>,
    panels: Query<(Entity, &InView), With<RulesPanel>>,
) {
    let (Some(session), Some(skin)) = (session, skin) else { return };
    let pages = &session.spec.rules;
    for (viewer, seen_by, view, layout) in &viewers {
        for (panel, _) in panels.iter().filter(|(_, in_view)| in_view.0 == viewer) {
            commands.entity(panel).despawn();
        }
        let RulesView::Open { page: at } = *view else { continue };
        let Some(page) = pages.get(at) else { continue };
        // A wide view has room for two columns of larger cards.
        let wide = layout.frame.x > layout.frame.y * 1.5;
        draw_page(&mut commands, &skin, viewer, seen_by.camera, page, (at, pages.len()), wide);
    }
}

fn draw_page(commands: &mut Commands, skin: &TableSkin, viewer: Entity, camera: Entity, page: &RulesPage, (at, of): (usize, usize), wide: bool) {
    let p = &skin.palette;
    let mine = InView(viewer);
    let text = |words: &str, font: &bevy::text::FontSource, size: f32, color: Color| {
        (Text::new(words), TextFont { font: font.clone(), font_size: FontSize::VMin(size), ..default() }, TextColor(color))
    };
    let button = |control: Control, label: &str| {
        (
            control,
            mine,
            Button,
            Node {
                padding: UiRect::axes(Val::VMin(3.0), Val::VMin(1.0)),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::VMin(1.3)),
                ..default()
            },
            BackgroundColor(p.button),
            BorderColor::from(p.plate_edge),
            children![(ControlText::Label(control), mine, text(label, &skin.display_font, 3.0, p.button_text))],
        )
    };
    commands
        .spawn((
            TableOwned,
            RulesPanel,
            mine,
            UiTargetCamera(camera),
            GlobalZIndex(RULES_Z),
            // No click goes through to the table.
            FocusPolicy::Block,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::BLACK.with_alpha(0.55)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::VMin(150.0),
                    max_width: Val::Percent(96.0),
                    max_height: Val::Percent(98.0),
                    padding: UiRect::axes(Val::VMin(4.0), Val::VMin(2.5)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::VMin(1.6),
                    border: UiRect::all(Val::VMin(0.5)),
                    border_radius: BorderRadius::all(Val::VMin(2.5)),
                    ..default()
                },
                BackgroundColor(p.plate.with_alpha(0.97)),
                BorderColor::from(p.gold),
            ))
            .with_children(|panel| {
                panel.spawn(text(&page.title, &skin.display_font, 5.0, p.gold));
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::SpaceBetween,
                        row_gap: Val::VMin(if wide { 1.4 } else { 0.9 }),
                        ..default()
                    })
                    .with_children(|body| {
                        for line in &page.lines {
                            match line {
                                RuleLine::Words(words) => {
                                    body.spawn((
                                        Node { width: Val::Percent(100.0), ..default() },
                                        children![(text(words, &skin.font, 3.1, p.plate_text), Node { max_width: Val::Percent(100.0), ..default() })],
                                    ));
                                }
                                RuleLine::Hand { name, cards, about } => {
                                    body.spawn(Node {
                                        width: Val::Percent(if wide { 49.0 } else { 100.0 }),
                                        align_items: AlignItems::Center,
                                        column_gap: Val::VMin(2.0),
                                        ..default()
                                    })
                                    .with_children(|row| {
                                        let height = if wide { 10.0 } else { 6.2 };
                                        row.spawn(Node { column_gap: Val::VMin(0.3), flex_shrink: 0.0, ..default() }).with_children(|hand| {
                                            for card in cards {
                                                draw_card(hand, skin, *card, height);
                                            }
                                        });
                                        row.spawn((
                                            Node { flex_direction: FlexDirection::Column, flex_shrink: 1.0, ..default() },
                                            children![
                                                text(name, &skin.display_font, if wide { 3.0 } else { 2.7 }, p.gold),
                                                text(about, &skin.font, if wide { 2.4 } else { 2.1 }, p.plate_text),
                                            ],
                                        ));
                                    });
                                }
                            }
                        }
                    });
                panel.spawn(Node { align_items: AlignItems::Center, column_gap: Val::VMin(3.0), ..default() }).with_children(|foot| {
                    if of > 1 {
                        foot.spawn(button(Control::PageBack, "<"));
                        foot.spawn(text(&format!("{} / {of}", at + 1), &skin.font, 2.8, p.plate_dim));
                        foot.spawn(button(Control::PageOn, ">"));
                    }
                    foot.spawn(button(Control::CloseRules, "Back to the game"));
                });
            });
        });
}

/// A card's face, `height` hundredths of the view's smaller side high.
fn draw_card(hand: &mut ChildSpawnerCommands, skin: &TableSkin, card: Card, height: f32) {
    let node = Node {
        width: Val::VMin(height * CARD_SIZE.x / CARD_SIZE.y),
        height: Val::VMin(height),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    match &skin.faces {
        CardFaces::Atlas { image, cell, gap } => {
            hand.spawn((node, ImageNode { image: image.clone(), rect: Some(face_rect(card, *cell, *gap)), ..default() }));
        }
        CardFaces::Plain { blank, pips } => {
            let ink = if card.suit.is_red() { Color::srgb(0.7, 0.15, 0.12) } else { Color::srgb(0.11, 0.1, 0.1) };
            let pip = Val::VMin(height * 0.3);
            hand.spawn((
                node,
                ImageNode { image: blank.clone(), ..default() },
                children![
                    (
                        Text::new(card.rank.face()),
                        TextFont { font: skin.display_font.clone(), font_size: FontSize::VMin(height * 0.35), ..default() },
                        TextColor(ink),
                    ),
                    (ImageNode { image: pips[usize::from(card.suit.index())].clone(), ..default() }, Node { width: pip, height: pip, ..default() }),
                ],
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_stop_at_both_ends() {
        let mut view = RulesView::Closed;
        assert!(!view.turn(1, 2), "closed rules have no page to turn");
        view = RulesView::Open { page: 0 };
        assert!(!view.turn(-1, 2));
        assert!(view.turn(1, 2) && view == RulesView::Open { page: 1 });
        assert!(!view.turn(1, 2));
        assert!(view.press(Control::CloseRules, 2) && !view.is_open());
        assert!(!view.press(Control::Fold, 2));
    }
}
