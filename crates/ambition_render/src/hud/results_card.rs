//! The card that a match ends on ([`HudFigure::Results`]).
//!
//! It stands at the left of the gameplay rectangle and not over its middle: the
//! camera ends a match on the winner, and a centred card covered them.
//!
//! [`HudFigure::Results`]: ambition_platformer2d_shared_tangle::gameplay_presentation::HudFigure::Results

use ambition_platformer2d_shared_tangle::{
    gameplay_presentation::{
        HudFace, HudReadouts, HudResults, ResolvedGameplayPresentation, ScreenOccluder, ScreenRect,
    },
    lifecycle::{ActiveSessionScope, SessionSpawnScope, SpawnSessionScopedExt},
};
use ambition_sprite_sheet::{character::CharacterColorShift, SpriteContent};
use bevy::prelude::*;

use super::declared::{DeclaredHudRoot, DeclaredHudSlot, RetainedHudImages};
use crate::ui_fonts::{UiFontWeight, UiFonts};

/// A drawn card, and what it was drawn from.
#[derive(Component)]
pub(super) struct ResultsCard {
    results: HudResults,
    rect: ScreenRect,
}

/// The card's size at a gameplay rectangle 720 px high.
const CARD_W: f32 = 430.0;
const FACE_PX: f32 = 150.0;
const ROW_FACE_PX: f32 = 38.0;
const PLACE_W: f32 = 22.0;
const VALUE_W: f32 = 66.0;


/// Draw the published results, and take the card down when they go.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_results_card(
    mut commands: Commands,
    readouts: Res<HudReadouts>,
    themes: ambition_platformer2d_world::ui_theme::UiThemes,
    slots: Query<&DeclaredHudSlot>,
    presentation: Res<ResolvedGameplayPresentation>,
    session: Option<Res<ActiveSessionScope>>,
    fonts: Option<Res<UiFonts>>,
    sprite_content: Res<SpriteContent>,
    asset_server: Res<AssetServer>,
    mut images: ResMut<RetainedHudImages>,
    drawn: Query<(Entity, &ResultsCard)>,
) {
    let results = slots.iter().find_map(|slot| readouts.of(&slot.0)?.results_of());
    let rect = presentation.gameplay_rect;
    let mut current = false;
    for (entity, card) in &drawn {
        if !current && results == Some(&card.results) && card.rect == rect {
            current = true;
        } else {
            commands.entity(entity).despawn();
        }
    }
    let Some(results) = results.filter(|_| !current) else {
        return;
    };
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else {
        return;
    };

    let colors = themes.here().colors;
    let [panel, quiet, words_ink] = [colors.panel, colors.text_dim, colors.text].map(crate::themed::color);
    // The card keeps to the left of the winner, who stands at the middle.
    let scale = (rect.height() / 720.0).min(rect.width() * 0.38 / CARD_W);
    let px = |size: f32| Val::Px(size * scale);
    let text = |words: &str, size: f32, color: Color| {
        let size = size * scale;
        (
            Text::new(words),
            fonts.as_deref().map_or(TextFont { font_size: FontSize::Px(size), ..default() }, |fonts| {
                fonts.text_font(size, UiFontWeight::Semibold)
            }),
            TextColor(color),
        )
    };
    let srgb = |[r, g, b]: [f32; 3]| Color::srgb(r, g, b);
    let mut face = |parent: &mut ChildSpawnerCommands, face: &HudFace, size: f32| {
        let mut node = parent.spawn((
            ImageNode {
                image: images.handle(&sprite_content, &asset_server, face.image.clone()),
                rect: face.frame,
                ..default()
            },
            Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() },
        ));
        if let Some(colors) = face.colors {
            node.insert(CharacterColorShift { hue_degrees: colors.x, saturation: colors.y, value: colors.z });
        }
    };

    let accent = results.winner.as_ref().map_or(quiet, |winner| srgb(winner.color));
    commands
        .spawn_session_scoped(
            scope,
            (
                DeclaredHudRoot,
                ResultsCard { results: results.clone(), rect },
                Name::new("Results card"),
                ScreenOccluder::hud(),
                BackgroundColor(panel),
                BorderColor::all(accent),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(rect.min.x + rect.width() * 0.03),
                    top: Val::Px(rect.min.y + rect.height() * 0.10),
                    width: px(CARD_W),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10.0),
                    padding: UiRect::all(px(16.0)),
                    border: UiRect::left(px(6.0)),
                    ..default()
                },
            ),
        )
        .with_children(|card| {
            card.spawn(Node { align_items: AlignItems::Center, column_gap: px(16.0), ..default() })
                .with_children(|top| {
                    if let Some(winners) = results.winner.as_ref().and_then(|winner| winner.face.as_ref()) {
                        face(top, winners, FACE_PX);
                    }
                    top.spawn(Node { flex_direction: FlexDirection::Column, flex_shrink: 1.0, ..default() })
                        .with_children(|words| match &results.winner {
                            Some(winner) => {
                                words.spawn(text(&results.headline, 20.0, quiet));
                                words.spawn(text(&winner.name, 38.0, accent));
                            }
                            None => {
                                words.spawn(text(&results.headline, 30.0, words_ink));
                            }
                        });
                });
            if results.rows.is_empty() {
                return;
            }
            let value = |row: &mut ChildSpawnerCommands, words: &str, size: f32, color: Color| {
                row.spawn(Node {
                    width: px(VALUE_W),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::FlexEnd,
                    ..default()
                })
                .with_children(|cell| {
                    cell.spawn(text(words, size, color));
                });
            };
            card.spawn(Node { justify_content: JustifyContent::FlexEnd, ..default() }).with_children(|row| {
                for column in &results.columns {
                    value(row, column, 15.0, quiet);
                }
            });
            for fighter in &results.rows {
                card.spawn(Node { align_items: AlignItems::Center, column_gap: px(10.0), ..default() })
                    .with_children(|row| {
                        if let Some(place) = fighter.place {
                            row.spawn(Node {
                                width: px(PLACE_W),
                                flex_shrink: 0.0,
                                justify_content: JustifyContent::Center,
                                ..default()
                            })
                            .with_children(|cell| {
                                cell.spawn(text(&place.to_string(), 24.0, if place == 1 { words_ink } else { quiet }));
                            });
                        }
                        if let Some(small) = &fighter.face {
                            face(row, small, ROW_FACE_PX);
                        }
                        row.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, flex_basis: Val::Px(0.0), ..default() })
                            .with_children(|name| {
                                name.spawn(text(&fighter.name, 18.0, srgb(fighter.color)));
                            });
                        row.spawn(Node { flex_shrink: 0.0, ..default() }).with_children(|values| {
                            for words in &fighter.values {
                                value(values, words, 20.0, words_ink);
                            }
                        });
                    });
            }
        });
}
