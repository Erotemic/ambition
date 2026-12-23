//! The game of War at a table in the world, as each player of this machine
//! sees it.
//!
//! The simulation plays the game (`ambition_tables::war`). This module draws a
//! table for each local player who sits at one, in that player's part of the
//! screen, turns the cards up one after the other at the simulation's pace,
//! and presses the seat's one press. It shows confirmed ticks only.

use ambition_platformer2d::asset_manager::{platformer_assets::Platformer2dAssetCatalog, AssetKind};
use ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog;
use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot, SeatActivityPresses};
use ambition_platformer2d::engine_core::{ActivityPress, ConfirmedFrameBoundary};
use ambition_platformer2d::input::participant::SeatInputContexts;
use ambition_platformer2d::input::{
    ActiveDevice, ButtonRoute, InputOwner, InputParticipant, ParticipantContexts, SeatActiveDevices, SeatBindings, SeatMenuFrames,
};
use ambition_platformer2d::platformer::lifecycle::{LiveSessionScope, SpawnSessionScopedExt as _};
use ambition_platformer2d::render::ui_fonts::{UiFontWeight, UiFonts};
use ambition_platformer2d::render::ui_surface::ParticipantSurface;
use ambition_platformer2d::time::SimTick;
use ambition_tables::claim::{local_slots, seat_of, AtActivity, ACTIVITY_CONTEXT};
use ambition_tables::war::{event_ticks, Card, WarEvent, WarGame, WarGames, WarTables, TURN_UP};
use bevy::prelude::*;

const FELT: Color = Color::srgb(0.10, 0.24, 0.17);
const WOOD: Color = Color::srgb(0.36, 0.22, 0.12);
const INK: Color = Color::srgb(0.97, 0.93, 0.82);
const DIM: Color = Color::srgb(0.68, 0.72, 0.60);
const GOLD: Color = Color::srgb(1.0, 0.84, 0.40);
const PLATE: Color = Color::srgba(0.05, 0.12, 0.08, 0.75);
const BUTTON: Color = Color::srgb(0.42, 0.25, 0.12);

/// A card's cell in the saloon's atlas, and the gap between cells.
const CELL: Vec2 = Vec2::new(250.0, 350.0);
const GAP: f32 = 4.0;

/// The cards, while a table is open. A game that never sits at one does not
/// decode them.
#[derive(Resource)]
pub(crate) struct WarArt {
    faces: Option<Handle<Image>>,
    back: Option<Handle<Image>>,
}

#[derive(Component)]
pub struct WarTableRoot(pub PlayerSlot);

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WarButton {
    TurnUp,
    Leave,
}

/// One place at the table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub name: String,
    pub cards: usize,
    /// What this battle laid in front of the holder: a face, or a card face
    /// down.
    pub laid: Vec<Option<Card>>,
    pub you: bool,
    pub took: bool,
    pub ready: bool,
}

/// What one player sees.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WarModel {
    pub title: String,
    pub places: Vec<Place>,
    pub says: String,
    pub battle: String,
    /// The table waits for this player's card.
    pub turn_up: bool,
}

impl WarModel {
    /// The table at tick `now`, from the chair `seat`.
    pub fn of(game: &WarGame, title: &str, names: &[String], seat: usize, now: u64) -> Self {
        let mut places: Vec<Place> = game
            .holders
            .iter()
            .enumerate()
            .map(|(index, holder)| Place {
                name: names[index].clone(),
                cards: game.war.count(index),
                laid: Vec::new(),
                you: index == seat,
                took: false,
                ready: holder.player.is_some() && holder.ready,
            })
            .collect();
        // The rules have played the whole battle. Take it back to its start,
        // then show the events whose time has come.
        for shown in &game.shown {
            match shown.event {
                WarEvent::TurnedUp { player, .. } => places[player].cards += 1,
                WarEvent::LaidDown { player, count } => places[player].cards += count,
                WarEvent::Took { player, cards } => places[player].cards = places[player].cards.saturating_sub(cards),
                _ => {}
            }
        }
        let name = |player: usize| if player == seat { "You".to_owned() } else { names[player].clone() };
        let mut says = String::new();
        let mut at = game.shown.first().map_or(0, |shown| shown.tick);
        let mut all = true;
        for shown in &game.shown {
            if at > now {
                all = false;
                break;
            }
            at += u64::from(event_ticks(&shown.event));
            match &shown.event {
                WarEvent::BattleStarted { .. } => {}
                WarEvent::TurnedUp { player, card } => {
                    places[*player].cards = places[*player].cards.saturating_sub(1);
                    places[*player].laid.push(Some(*card));
                }
                WarEvent::War { players } => {
                    says = format!("War! {}", players.iter().map(|player| name(*player)).collect::<Vec<_>>().join(" and "));
                }
                WarEvent::LaidDown { player, count } => {
                    places[*player].cards = places[*player].cards.saturating_sub(*count);
                    places[*player].laid.extend(std::iter::repeat_n(None, *count));
                }
                WarEvent::Took { player, cards } => {
                    places[*player].cards += cards;
                    places[*player].took = true;
                    says = format!("{} {} {cards} cards.", name(*player), if *player == seat { "take" } else { "takes" });
                }
                WarEvent::Out { player } => {
                    says = format!("{} {} out of cards.", name(*player), if *player == seat { "are" } else { "is" });
                }
                WarEvent::Over { winner } => {
                    says = format!("{} {} the war.", name(*winner), if *winner == seat { "win" } else { "wins" });
                }
            }
        }
        let turn_up = all && game.waits_for(seat);
        if turn_up && game.shown.is_empty() {
            says = "The deck is dealt.".into();
        } else if all && says.is_empty() {
            says = "Waiting for the others.".into();
        }
        Self { title: title.to_owned(), places, says, battle: format!("Battle {}", game.war.battles()), turn_up }
    }
}

/// What a player's table was last drawn from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drawn {
    model: WarModel,
    region: Rect,
    device: ActiveDevice,
}

pub(crate) fn someone_plays(games: Option<Res<WarGames>>, roots: Query<(), With<WarTableRoot>>, art: Option<Res<WarArt>>) -> bool {
    games.is_some_and(|games| !games.0.is_empty()) || !roots.is_empty() || art.is_some()
}

/// Draw each local player's table again when it changes.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn draw(
    mut commands: Commands,
    games: Option<Res<WarGames>>,
    tables: Option<Res<WarTables>>,
    (local, seated): (Option<Res<ambition_platformer2d::rollback::LocalPlayers>>, Query<(&AtActivity, &DrivingParticipant)>),
    participants: Query<(&InputParticipant, &ParticipantContexts)>,
    (tick, confirmed): (Option<Res<SimTick>>, Option<Res<ConfirmedFrameBoundary>>),
    catalog: Res<CharacterCatalog>,
    (server, assets, art): (Option<Res<AssetServer>>, Option<Res<Platformer2dAssetCatalog>>, Option<Res<WarArt>>),
    (fonts, bindings, devices): (Option<Res<UiFonts>>, Option<Res<SeatBindings>>, Option<Res<SeatActiveDevices>>),
    surface: ParticipantSurface,
    scope: LiveSessionScope,
    roots: Query<(Entity, &WarTableRoot)>,
    mut drawn: Local<std::collections::BTreeMap<u8, Drawn>>,
) {
    let ahead = confirmed.map_or(0, |boundary| boundary.current.saturating_sub(boundary.confirmed).max(0) as u64);
    let now = tick.map_or(u64::MAX, |tick| tick.0.saturating_sub(ahead));
    let mut wanted = std::collections::BTreeMap::new();
    for (participant, contexts) in &participants {
        let slot = participant.id.slot();
        if !local_slots(local.as_deref()).any(|local| local.0 == slot) {
            continue;
        }
        let Some(claim) = seat_of(PlayerSlot(slot), &seated) else { continue };
        let Some(id) = claim.activity.strip_prefix("war.") else { continue };
        let Some(game) = games.as_ref().and_then(|games| games.0.get(id)) else { continue };
        // A menu or a conversation over the table is drawn alone.
        if contexts.resolved().first().is_some_and(|context| *context != ACTIVITY_CONTEXT) {
            continue;
        }
        let owner = InputOwner::Participant(participant.id);
        let region = surface.rect(Some(owner)).unwrap_or_else(|| surface.display_rect());
        let names: Vec<String> = game
            .holders
            .iter()
            .map(|holder| catalog.display_name(&holder.character).unwrap_or(&holder.character).to_owned())
            .collect();
        let title = tables.as_ref().and_then(|tables| tables.get(id)).map_or(id, |table| &table.name);
        let model = WarModel::of(game, title, &names, usize::from(claim.seat), now);
        let device = devices.as_deref().map_or_else(ActiveDevice::default, |devices| devices.for_seat(slot));
        wanted.insert(slot, (Drawn { model, region, device }, ButtonRoute::from_contexts(Some(contexts)).profile));
    }
    if wanted.is_empty() && art.is_some() {
        commands.remove_resource::<WarArt>();
    }
    if !wanted.is_empty() && art.is_none() {
        let load = |file: &str| {
            let path = assets.as_deref()?.try_library_path_for_load(&format!("sprites/full/poker/{file}.png"), AssetKind::Image)?;
            Some(server.as_deref()?.load(path))
        };
        commands.insert_resource(WarArt { faces: load("cards"), back: load("card_back") });
        return;
    }
    // A session that ended took its tables with it.
    drawn.retain(|slot, _| roots.iter().any(|(_, root)| root.0 .0 == *slot));
    for (entity, root) in &roots {
        let slot = root.0 .0;
        if wanted.get(&slot).map(|(next, _)| next) != drawn.get(&slot) {
            commands.entity(entity).despawn();
            drawn.remove(&slot);
        }
    }
    let (Some(scope), Some(art)) = (scope.get(), art) else { return };
    for (slot, (next, profile)) in wanted {
        if drawn.contains_key(&slot) {
            continue;
        }
        let hint = |back: bool| {
            // On a touch screen the button is its own prompt.
            let seat = bindings.as_deref().filter(|_| next.device != ActiveDevice::Touch)?.for_profile(slot, profile);
            let named = if back { seat.back_named(next.device) } else { seat.confirm_named(next.device) };
            named.map(|named| named.label)
        };
        let prompts = [hint(false), hint(true)];
        let mut node = Node { justify_content: JustifyContent::Center, align_items: AlignItems::End, padding: UiRect::all(Val::Px(12.0)), ..default() };
        surface.place(&mut node, next.region);
        let font = |size: f32, weight: UiFontWeight| {
            fonts.as_deref().map(|fonts| fonts.text_font(size, weight)).unwrap_or(TextFont { font_size: FontSize::Px(size), ..default() })
        };
        commands
            .spawn_in_session(scope, (node, ZIndex(45), WarTableRoot(PlayerSlot(slot)), Name::new("War Table")))
            .with_children(|root| spawn_table(root, &next, &art, prompts, &font));
        drawn.insert(slot, next);
    }
}

fn spawn_table(
    root: &mut ChildSpawnerCommands,
    drawn: &Drawn,
    art: &WarArt,
    [turn_up, leave]: [Option<String>; 2],
    font: &dyn Fn(f32, UiFontWeight) -> TextFont,
) {
    let model = &drawn.model;
    let size = drawn.region.size();
    // The world goes on above the table: it takes the lower part of the view.
    let places = model.places.len().max(1) as f32;
    let place_width = ((size.x - 72.0) / places - 10.0).clamp(70.0, 200.0);
    let card = (size.y * 0.2).min(place_width * 0.52 / CELL.x * CELL.y).clamp(48.0, 150.0);
    let text = (place_width / 9.5).clamp(12.0, 19.0);
    root.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(8.0),
            padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
            border: UiRect::all(Val::Px(8.0)),
            border_radius: BorderRadius::all(Val::Px(22.0)),
            max_width: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(FELT),
        BorderColor::all(WOOD),
        Name::new("War Table Panel"),
    ))
    .with_children(|table| {
        table.spawn((Text::new(format!("{}  ·  {}", model.title, model.battle)), font(text, UiFontWeight::Regular), TextColor(DIM)));
        table.spawn(Node { column_gap: Val::Px(10.0), align_items: AlignItems::Start, ..default() }).with_children(|row| {
            for place in &model.places {
                spawn_place(row, place, art, Vec2::new(place_width, card), text, font);
            }
        });
        table.spawn((
            Text::new(model.says.clone()),
            font(text * 1.15, UiFontWeight::Semibold),
            TextColor(GOLD),
            Node { min_height: Val::Px(text * 1.6), ..default() },
        ));
        table.spawn(Node { column_gap: Val::Px(12.0), ..default() }).with_children(|row| {
            let buttons = [(WarButton::TurnUp, "Turn up a card", turn_up, model.turn_up), (WarButton::Leave, "Leave", leave, true)];
            for (button, label, prompt, enabled) in buttons {
                let label = prompt.map_or_else(|| label.to_owned(), |prompt| format!("{label}  [{prompt}]"));
                row.spawn((
                    Button,
                    button,
                    Node { padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
                    BackgroundColor(if enabled { BUTTON } else { PLATE }),
                ))
                .with_child((Text::new(label), font(text, UiFontWeight::Semibold), TextColor(if enabled { INK } else { DIM })));
            }
        });
    });
}

fn spawn_place(
    row: &mut ChildSpawnerCommands,
    place: &Place,
    art: &WarArt,
    Vec2 { x: width, y: card }: Vec2,
    text: f32,
    font: &dyn Fn(f32, UiFontWeight) -> TextFont,
) {
    let card = Vec2::new(card * CELL.x / CELL.y, card);
    row.spawn(Node { width: Val::Px(width), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(6.0), ..default() })
        .with_children(|column| {
            // The cards of this battle, each over the last, inside the place.
            column.spawn(Node { width: Val::Px(width), height: Val::Px(card.y), ..default() }).with_children(|laid| {
                let count = place.laid.len();
                let step = if count > 1 { ((width - card.x) / (count - 1) as f32).min(card.x * 0.4) } else { 0.0 };
                let start = (width - card.x - step * count.saturating_sub(1) as f32) / 2.0;
                for (index, face) in place.laid.iter().enumerate() {
                    spawn_card(laid, *face, art, card, start + step * index as f32, font);
                }
            });
            column
                .spawn((
                    Node {
                        width: Val::Px(width),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        padding: UiRect::all(Val::Px(5.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(7.0)),
                        ..default()
                    },
                    BackgroundColor(PLATE),
                    BorderColor::all(if place.took { GOLD } else if place.you { INK } else { Color::NONE }),
                ))
                .with_children(|plate| {
                    let name = if place.you { "You".to_owned() } else { place.name.clone() };
                    // A long name is drawn smaller, inside its plate.
                    let size = text.min((width - 14.0) / (name.chars().count() as f32 * 0.52));
                    plate.spawn((Text::new(name), font(size, UiFontWeight::Semibold), TextColor(INK), TextLayout::linebreak(bevy::text::LineBreak::NoWrap)));
                    let ready = if place.ready { "  ready" } else { "" };
                    plate.spawn((Text::new(format!("{} cards{ready}", place.cards)), font(text * 0.85, UiFontWeight::Regular), TextColor(DIM)));
                });
        });
}

fn spawn_card(laid: &mut ChildSpawnerCommands, face: Option<Card>, art: &WarArt, size: Vec2, left: f32, font: &dyn Fn(f32, UiFontWeight) -> TextFont) {
    let node = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        width: Val::Px(size.x),
        height: Val::Px(size.y),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(Val::Px(4.0)),
        ..default()
    };
    match (face, &art.faces, &art.back) {
        (Some(card), Some(faces), _) => {
            let cell = Vec2::new(f32::from(card.rank.value() - 2), card.suit.index() as f32);
            let min = cell * (CELL + GAP);
            laid.spawn((node, ImageNode { rect: Some(Rect::from_corners(min, min + CELL)), ..ImageNode::new(faces.clone()) }));
        }
        (None, _, Some(back)) => {
            laid.spawn((node, ImageNode::new(back.clone())));
        }
        // No art: the card's name on a blank.
        (Some(card), None, _) => {
            laid.spawn((node, BackgroundColor(INK)))
                .with_child((Text::new(card.to_string()), font(size.y * 0.3, UiFontWeight::Semibold), TextColor(Color::BLACK)));
        }
        (None, _, None) => {
            laid.spawn((node, BackgroundColor(WOOD)));
        }
    }
}

/// A player turns a card up, or leaves, with the menu's select and back or
/// with a pointer.
pub(crate) fn press(
    contexts: Option<Res<SeatInputContexts>>,
    frames: Option<Res<SeatMenuFrames>>,
    presses: Option<ResMut<SeatActivityPresses>>,
    roots: Query<&WarTableRoot>,
    buttons: Query<(Entity, &Interaction, &WarButton), Changed<Interaction>>,
    parents: Query<&ChildOf>,
    mut owned_before: Local<std::collections::BTreeSet<u8>>,
) {
    let (Some(contexts), Some(frames), Some(mut presses)) = (contexts, frames, presses) else { return };
    let mut owned = std::collections::BTreeSet::new();
    let owns = |slot: u8| contexts.for_seat(slot).owner() == Some(ACTIVITY_CONTEXT);
    let mut to = |slot: u8, button: WarButton| {
        presses.press(PlayerSlot(slot), match button {
            WarButton::TurnUp => TURN_UP,
            WarButton::Leave => ActivityPress::LEAVE,
        });
    };
    for slot in roots.iter().map(|root| root.0 .0).filter(|slot| owns(*slot)) {
        owned.insert(slot);
        // The press that closed the menu or the line before is not the table's.
        if !owned_before.contains(&slot) {
            continue;
        }
        let menu = frames.for_seat(slot);
        if menu.select {
            to(slot, WarButton::TurnUp);
        } else if menu.back {
            to(slot, WarButton::Leave);
        }
    }
    for (entity, interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let owner = parents.iter_ancestors(entity).find_map(|above| roots.get(above).ok());
        if let Some(slot) = owner.map(|root| root.0 .0).filter(|slot| owns(*slot)) {
            to(slot, *button);
        }
    }
    *owned_before = owned;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table shows a battle as it goes: at its start each holder has the
    /// cards it had before, and at its end those the rules say.
    #[test]
    fn a_battle_is_shown_from_its_start_to_its_end() {
        let game = WarGame::after_one_battle(3, 11, 100);
        let names = ["Scout", "Duckworth", "Cricket"].map(String::from);
        let share = 52 / 3;
        let start = WarModel::of(&game, "The inn", &names, 0, 100);
        assert_eq!(start.places.iter().map(|place| place.cards + place.laid.len()).collect::<Vec<_>>(), [share; 3]);
        assert!(!start.turn_up && start.places.iter().all(|place| !place.took));
        let end = WarModel::of(&game, "The inn", &names, 0, 100_000);
        for (player, place) in end.places.iter().enumerate() {
            assert_eq!(place.cards, game.war.count(player));
            assert!(!place.laid.is_empty());
        }
        assert_eq!(end.places.iter().filter(|place| place.took).count(), 1);
    }
}
