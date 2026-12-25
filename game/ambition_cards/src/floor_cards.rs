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
use ambition_platformer2d::sfx::{SfxId, SfxMessage, SfxWriter};
use ambition_platformer2d::sim_view::camera_snapshot::{CameraViewport, ResolvedCameraSnapshot};
use ambition_platformer2d::sim_view::LocalView;
use ambition_platformer2d::vfx::vfx::sfx_space;
use ambition_tables::fifty_two::{Card, ScatteredDeck, Thrown, DECK};
use bevy::prelude::*;
use bevy_cards::skin::face_rect;
use std::collections::BTreeMap;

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
    /// Where it is in the room.
    at: Vec2,
}

/// The line that counts the cards for one view, of the room that it frames.
#[derive(Component)]
pub(crate) struct CardsLeft(Entity);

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
    // From a place in the room of the cards, so that another room does not hear it.
    let mut play = |room, at: Vec2, id, gain| {
        sfx.in_space(sfx_space(Some(room))).write(SfxMessage::PlayWithGain { id: SfxId::from_static(id), emitter: at.into(), gain });
    };
    // For each room, where the last card was that somebody picked up.
    let mut taken = BTreeMap::new();
    for (entity, mut card, mut transform, mut frame, mut sprite) in &mut drawn {
        let found = out.iter().position(|(room, thrown)| *room == card.room && thrown.card == card.card);
        let Some((face_up, to)) = found.and_then(|index| {
            let (room, thrown) = out.swap_remove(index);
            card.at = thrown.at.into();
            place(room, &thrown)
        }) else {
            commands.entity(entity).despawn();
            // The cards of a room that ended went with it, in silence.
            if decks.in_room(card.room).is_some() {
                taken.insert(card.room, card.at);
            }
            continue;
        };
        transform.set_if_neq(to);
        if card.face_up != face_up {
            card.face_up = face_up;
            *frame = PreparedSpriteFrame::centered(picture(art, card.card, face_up));
            *sprite = frame.raster.clone();
        }
    }
    for (room, at) in taken {
        play(room, at, "poker.card.deal", 0.8);
        if decks.in_room(room).is_some_and(|deck| deck.0.is_none()) {
            play(room, at, "poker.win", 0.9);
        }
    }
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else { return };
    // The rest are new: a deck that was just thrown.
    let mut new = BTreeMap::new();
    for (room, thrown) in &out {
        new.entry(*room).or_insert((0, Vec2::from(thrown.at))).0 += 1;
    }
    for (room, (cards, at)) in new {
        if cards == DECK {
            play(room, at, "poker.card.shuffle", 0.9);
        }
    }
    for (room, thrown) in out {
        let Some((face_up, transform)) = place(room, &thrown) else { continue };
        commands.spawn_session_scoped(
            scope.in_room(Some(room)),
            (
                Name::new("card on the floor"),
                FloorCard { room, card: thrown.card, face_up, at: thrown.at.into() },
                WorldSprite,
                PreparedSpriteFrame::centered(picture(art, thrown.card, face_up)).with_plane(),
                transform,
            ),
        );
    }
}

/// Count the cards that are left in the room that each view frames, while there
/// are some.
#[allow(clippy::type_complexity)]
pub(crate) fn count_the_floor_cards(
    mut commands: Commands,
    decks: LiveRoomOf<ScatteredDeck>,
    views: Query<(Entity, &ResolvedCameraSnapshot, Option<&CameraViewport>), With<LocalView>>,
    session: Option<Res<ActiveSessionScope>>,
    fonts: Option<Res<UiFonts>>,
    ui_scale: Option<Res<UiScale>>,
    mut lines: Query<(Entity, &CardsLeft, &Children, &mut Node)>,
    mut texts: Query<&mut Text>,
) {
    let scale = ui_scale.map_or(1.0, |scale| scale.0);
    // At the top of the view, on its middle.
    let mut counts: BTreeMap<Entity, (String, Val, Val)> = views
        .iter()
        .filter_map(|(view, seen, viewport)| {
            let left = decks.in_room(seen.frame()?.room)?.0.as_ref()?.cards.len();
            let (across, top) = viewport.map_or((Val::Percent(50.0), 0.0), |port| {
                (Val::Px((port.origin_px.x + port.px.x * 0.5) / scale), port.origin_px.y / scale)
            });
            Some((view, (format!("52 Pickup: {left} to go"), across, Val::Px(top + 16.0))))
        })
        .collect();
    for (line, of, children, mut node) in &mut lines {
        let Some((words, across, top)) = counts.remove(&of.0) else {
            commands.entity(line).despawn();
            continue;
        };
        if (node.left, node.top) != (across, top) {
            (node.left, node.top) = (across, top);
        }
        for child in children {
            if let Ok(mut text) = texts.get_mut(*child) {
                if text.0 != words {
                    text.0.clone_from(&words);
                }
            }
        }
    }
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else { return };
    let font = fonts.map_or_else(|| TextFont { font_size: FontSize::Px(20.0), ..default() }, |fonts| fonts.text_font(20.0, UiFontWeight::Semibold));
    for (view, (words, across, top)) in counts {
        commands.spawn_session_scoped(
            scope,
            (
                Name::new("cards left on the floor"),
                CardsLeft(view),
                Node {
                    position_type: PositionType::Absolute,
                    top,
                    left: across,
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                // On the middle, whatever its width.
                UiTransform { translation: Val2::percent(-50.0, 0.0), ..default() },
                BackgroundColor(Color::srgba(0.08, 0.05, 0.03, 0.8)),
                children![(Text::new(words), font.clone(), TextColor(Color::srgb(0.98, 0.93, 0.82)))],
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d::engine_core::World as RoomWorld;
    use ambition_platformer2d::platformer::lifecycle::{insert_live_room_component, spawn_live_room};
    use ambition_platformer2d::sfx::OwnedSfxMessage;
    use ambition_platformer2d::sim_view::camera_snapshot::ResolvedCameraFrame;
    use ambition_tables::fifty_two::Scatter;
    use std::sync::Arc;

    /// A deck lies in the second of two live rooms. Only the view of that room
    /// counts it, and its sounds are in that room.
    #[test]
    fn a_deck_is_counted_and_heard_in_its_own_room() {
        let mut app = App::new();
        app.add_message::<OwnedSfxMessage>().add_systems(Update, (draw_the_floor_cards, count_the_floor_cards).chain());
        let geometry = || RoomGeometry(RoomWorld::new("room", Vec2::splat(800.0), Vec2::ZERO, Vec::new()));
        let (first, second) = (LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next());
        insert_live_room_component(app.world_mut(), geometry());
        spawn_live_room(app.world_mut(), second, geometry());
        let root = |app: &mut App, room| {
            app.world_mut().query::<(Entity, &LiveRoomInstance)>().iter(app.world()).find(|(_, live)| **live == room).unwrap().0
        };
        let (here, there) = (root(&mut app, first), root(&mut app, second));
        let scatter = Scatter::new("duckworth", Vec2::splat(100.0), Vec2::splat(100.0), Vec2::NEG_Y, 7, 0);
        let deck = |cards: usize| {
            let mut scatter = scatter.clone();
            scatter.cards.truncate(cards);
            ScatteredDeck((cards > 0).then(|| Arc::new(scatter)))
        };
        let views = [(first, 0.0), (second, 400.0)].map(|(room, left)| {
            let frame = ResolvedCameraFrame { snapshot: Default::default(), follow_world: Vec2::ZERO, room };
            let port = CameraViewport { px: Vec2::splat(400.0), origin_px: Vec2::new(left, 0.0) };
            app.world_mut().spawn((LocalView, ResolvedCameraSnapshot(Some(frame)), port)).id()
        });
        // The lines, and the rooms of the sounds since the last look.
        let look = |app: &mut App| {
            app.update();
            let mut lines: Vec<_> = app.world_mut().query::<(&CardsLeft, &Node, &Children)>().iter(app.world())
                .map(|(of, node, children)| (of.0, node.left, app.world().get::<Text>(children[0]).unwrap().0.clone())).collect();
            lines.sort_by_key(|(view, ..)| views.iter().position(|known| known == view));
            let sounds: Vec<_> = app.world_mut().resource_mut::<Messages<OwnedSfxMessage>>().drain().map(|sound| {
                let SfxMessage::PlayWithGain { id, emitter, .. } = sound.request else { panic!("another sound") };
                let heard = emitter.in_space(sound.space);
                assert!(!heard.reaches(sfx_space(Some(first))) || !heard.reaches(sfx_space(Some(second))), "every room hears it");
                (id, heard.reaches(sfx_space(Some(second))))
            }).collect();
            (lines, sounds)
        };
        let sound = |id| SfxId::from_static(id);
        let line = |view: usize, left: f32, cards: usize| (views[view], Val::Px(left), format!("52 Pickup: {cards} to go"));

        app.world_mut().entity_mut(there).insert(deck(DECK));
        assert_eq!(look(&mut app), (vec![line(1, 600.0, DECK)], vec![(sound("poker.card.shuffle"), true)]));
        // The last card of one room is a win while another room has cards.
        app.world_mut().entity_mut(here).insert(deck(3));
        assert_eq!(look(&mut app), (vec![line(0, 200.0, 3), line(1, 600.0, DECK)], vec![]));
        app.world_mut().entity_mut(here).insert(deck(0));
        assert_eq!(look(&mut app), (vec![line(1, 600.0, DECK)], vec![(sound("poker.card.deal"), false), (sound("poker.win"), false)]));
    }
}
