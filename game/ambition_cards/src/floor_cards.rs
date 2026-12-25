//! A deck thrown about a room (52 Pickup), as it is drawn in the world.
//!
//! The simulation has the cards ([`ambition_tables::fifty_two`]). Each is a
//! small sprite at its place, tumbling until it lies, and a line at the top of
//! the screen counts what is left. The art is loaded while a deck is out.

use ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog;
use ambition_platformer2d::engine_core::config::world_to_bevy;
use ambition_platformer2d::engine_core::RoomGeometry;
use ambition_platformer2d::platformer::lifecycle::{
    ActiveSessionScope, LiveRoomInstance, LiveRoomOf, SessionSpawnScope, SpawnSessionScopedExt as _, WorldSprite,
};
use ambition_platformer2d::render::rendering::PreparedSpriteFrame;
use ambition_platformer2d::render::ui_fonts::{UiFontWeight, UiFonts};
use ambition_platformer2d::sfx::{SfxEmitter, SfxId, SfxMessage, SfxWriter};
use ambition_tables::fifty_two::{Card, ScatteredDeck, Thrown, DECK};
use bevy::prelude::*;
use bevy_cards::skin::face_rect;

use crate::skin::{load_image, FACE_CELL, FACE_GAP};

/// A card in the world, in world units: large enough to see from across a
/// room.
const SIZE: Vec2 = Vec2::new(12.0, 16.8);
/// In front of the room's pickups.
const DEPTH: f32 = 8.0;

/// A drawn card.
#[derive(Component)]
pub(crate) struct FloorCard {
    room: LiveRoomInstance,
    card: Card,
    face_up: bool,
}

/// The line that counts the cards.
#[derive(Component)]
pub(crate) struct CardsLeft;

/// The faces and the back.
pub(crate) type FloorArt = Option<[Option<Handle<Image>>; 2]>;

/// Whether a card shows its face, and how it is turned. One in the air turns
/// over and over; one that lies has come to rest some way or other.
fn pose(thrown: &Thrown) -> (bool, Quat, f32) {
    let own = f32::from(thrown.card.index());
    let tilt = (own * 0.61).sin();
    if thrown.lies {
        return (thrown.card.index() % 3 != 0, Quat::from_rotation_z(tilt * 1.2), 1.0);
    }
    let over = (thrown.age * (5.0 + own * 0.07) + own).cos();
    (over > 0.0, Quat::from_rotation_z(tilt * 1.2 + thrown.age * tilt * 2.0), over.abs().max(0.08))
}

fn picture([faces, back]: &[Option<Handle<Image>>; 2], card: Card, face_up: bool) -> Sprite {
    let image = if face_up { faces } else { back };
    match image {
        Some(image) => Sprite {
            image: image.clone(),
            rect: face_up.then(|| face_rect(card, FACE_CELL, FACE_GAP)),
            custom_size: Some(SIZE),
            ..default()
        },
        None => Sprite::from_color(if face_up { Color::srgb(0.96, 0.93, 0.85) } else { Color::srgb(0.5, 0.12, 0.12) }, SIZE),
    }
}

/// Draw each card where it is, and drop those that were picked up.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn draw_the_floor_cards(
    mut commands: Commands,
    decks: LiveRoomOf<ScatteredDeck>,
    rooms: LiveRoomOf<RoomGeometry>,
    session: Option<Res<ActiveSessionScope>>,
    (server, catalog): (Option<Res<AssetServer>>, Option<Res<Platformer2dAssetCatalog>>),
    mut drawn: Query<(Entity, &mut FloorCard, &mut Transform, &mut PreparedSpriteFrame, &mut Sprite)>,
    mut art: Local<FloorArt>,
    mut sfx: SfxWriter,
) {
    let mut out: Vec<(LiveRoomInstance, Thrown)> = decks
        .instances()
        .filter_map(|room| Some((room, decks.in_room(room)?.0.clone()?)))
        .flat_map(|(room, scatter)| scatter.cards.iter().map(|thrown| (room, *thrown)).collect::<Vec<_>>())
        .collect();
    if out.is_empty() && drawn.is_empty() {
        *art = None;
        return;
    }
    let art = art.get_or_insert_with(|| ["cards", "card_back"].map(|name| load_image(server.as_deref()?, catalog.as_deref(), name)));
    let place = |room, thrown: &Thrown| {
        let (face_up, rotation, width) = pose(thrown);
        let world = &rooms.in_room(room)?.0;
        // Each at a depth of its own: two that overlap do not flicker.
        let at = world_to_bevy(world, thrown.at.into(), DEPTH + f32::from(thrown.card.index()) * 0.001);
        Some((face_up, Transform::from_translation(at).with_rotation(rotation).with_scale(Vec3::new(width, 1.0, 1.0))))
    };
    let mut play = |id, gain| {
        sfx.write(SfxMessage::PlayWithGain { id: SfxId::from_static(id), emitter: SfxEmitter::Global, gain });
    };
    let (mut taken, mut before) = (0, 0);
    for (entity, mut card, mut transform, mut frame, mut sprite) in &mut drawn {
        before += 1;
        let found = out.iter().position(|(room, thrown)| *room == card.room && thrown.card == card.card);
        let Some((face_up, to)) = found.and_then(|index| {
            let (room, thrown) = out.swap_remove(index);
            place(room, &thrown)
        }) else {
            commands.entity(entity).despawn();
            // The cards of a room that ended went with it, in silence.
            taken += usize::from(decks.in_room(card.room).is_some());
            continue;
        };
        transform.set_if_neq(to);
        if card.face_up != face_up {
            card.face_up = face_up;
            *frame = PreparedSpriteFrame::centered(picture(art, card.card, face_up));
            *sprite = frame.raster.clone();
        }
    }
    if taken > 0 {
        play("poker.card.deal", 0.8);
        if taken == before && out.is_empty() {
            play("poker.win", 0.9);
        }
    }
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else { return };
    // The rest are new: a deck that was just thrown.
    if out.len() == DECK {
        play("poker.card.shuffle", 0.9);
    }
    for (room, thrown) in out {
        let Some((face_up, transform)) = place(room, &thrown) else { continue };
        commands.spawn_session_scoped(
            scope.in_room(Some(room)),
            (
                Name::new("card on the floor"),
                FloorCard { room, card: thrown.card, face_up },
                WorldSprite,
                PreparedSpriteFrame::centered(picture(art, thrown.card, face_up)).with_plane(),
                transform,
            ),
        );
    }
}

/// Count the cards that are left, while there are some.
pub(crate) fn count_the_floor_cards(
    mut commands: Commands,
    decks: LiveRoomOf<ScatteredDeck>,
    session: Option<Res<ActiveSessionScope>>,
    fonts: Option<Res<UiFonts>>,
    lines: Query<(Entity, &Children), With<CardsLeft>>,
    mut texts: Query<&mut Text>,
) {
    let left = decks.instances().find_map(|room| Some(decks.in_room(room)?.0.as_ref()?.cards.len()));
    let Some(left) = left else {
        for (line, _) in &lines {
            commands.entity(line).despawn();
        }
        return;
    };
    let words = format!("52 Pickup: {left} to go");
    if let Some((_, children)) = lines.iter().next() {
        for child in children {
            if let Ok(mut text) = texts.get_mut(*child) {
                if text.0 != words {
                    text.0.clone_from(&words);
                }
            }
        }
        return;
    }
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else { return };
    let font = fonts.map_or_else(|| TextFont { font_size: FontSize::Px(20.0), ..default() }, |fonts| fonts.text_font(20.0, UiFontWeight::Semibold));
    commands.spawn_session_scoped(
        scope,
        (
            Name::new("cards left on the floor"),
            CardsLeft,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(16.0),
                left: Val::Percent(50.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            // On the middle, whatever its width.
            UiTransform { translation: Val2::percent(-50.0, 0.0), ..default() },
            BackgroundColor(Color::srgba(0.08, 0.05, 0.03, 0.8)),
            children![(Text::new(words), font, TextColor(Color::srgb(0.98, 0.93, 0.82)))],
        ),
    );
}
