//! Animate the instrument from the clock of its seated performer.

use std::collections::BTreeMap;

use ambition_platformer2d::actors::body::{
    life::LifeBook, performance::Instrument, seating::FurnitureUse,
};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRooms};
use ambition_render::rendering::{PropClip, PropVisual};
use ambition_sim_view::{ClipRequest, ClipTime};
use bevy::prelude::*;

#[derive(Component)]
struct PlayedInstrument;

fn animate_instruments(
    mut commands: Commands,
    book: Option<Res<LifeBook>>,
    rooms: LiveRooms,
    seats: Query<(Entity, &FurnitureUse)>,
    props: Query<(Entity, &InRoomInstance, &PropVisual, Has<PlayedInstrument>)>,
    active_props: Query<(), With<PlayedInstrument>>,
) {
    let Some(book) = book else { return };
    let played: BTreeMap<_, _> = seats.iter().filter_map(|(body, seat)| {
        let (slot, elapsed) = seat.performance()?;
        let Instrument::Seated { prop_row: Some(row), .. } = book.instruments.get(slot)? else { return None };
        Some(((rooms.of(body)?, slot), (row, elapsed)))
    }).collect();
    if played.is_empty() && active_props.is_empty() {
        return;
    }
    for (entity, room, prop, ours) in &props {
        let key = |name| (room.0, name);
        if let Some((row, elapsed)) = played.get(&key(prop.name.as_str())).or_else(|| played.get(&key(prop.id.as_str()))) {
            let clip = ClipRequest::named(row.as_str().to_owned())
                .timed(ClipTime::Seconds { elapsed: *elapsed, looping: true });
            commands.entity(entity).insert((PropClip(clip), PlayedInstrument));
        } else if ours {
            commands.entity(entity).remove::<(PropClip, PlayedInstrument)>();
        }
    }
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, animate_instruments
        .after(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot));
}
