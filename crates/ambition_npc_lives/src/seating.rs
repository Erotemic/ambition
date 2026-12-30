//! Residents on furniture: the seats that they keep, a sleeper that a press wakes, and
//! the instruments that a player can take. The seats are the engine's
//! ([`ambition_platformer2d_actor::body::furniture`]).

use crate::life::{Doing, Life, LifeBook};
use crate::performance::{PlayingItem, SitInSlots, SittingIn, floor_of};
use ambition_characters::actor::BodyCombat;
use ambition_characters::control::{ActingParticipant, DrivingParticipant};
pub use ambition_platformer2d_actor::body::furniture::FurnitureUse;
pub(crate) use ambition_platformer2d_actor::body::furniture::{
    FurnitureBody, FurniturePlace, Holder, ListedSeats, Posture, bed_place, begin, seat_place,
};
use ambition_platformer2d_actor::body::furniture::{SeatOptions, Woken};
use ambition_platformer2d_actor::body::prop_contacts::{PropContacts, in_reach};
use ambition_platformer2d_interaction::{
    AwaitedTalks, InteractOperation, InteractSelected, InteractSelection, SeatChoice, SeatOffer, SeatOffers,
};
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use bevy::prelude::*;

/// Tell the engine the tables of the book.
pub(crate) fn list_the_tables(book: Res<LifeBook>, mut listed: ResMut<ListedSeats>) {
    if listed.tables != book.seats {
        listed.tables.clone_from(&book.seats);
    }
}

/// Tell the engine the seats that lives claim now.
pub(crate) fn claim_seats(rooms: LiveRooms, lives: Query<(Entity, &Life)>, mut listed: ResMut<ListedSeats>) {
    let claimed = lives.iter().filter_map(|(body, life)| Some((rooms.of(body)?, life.claim.clone()?))).collect();
    if listed.claimed != claimed {
        listed.claimed = claimed;
    }
}

/// A body whose life went on to something else leaves its seat.
pub(crate) fn leave_with_the_plan(mut commands: Commands, seated: Query<(Entity, &FurnitureUse, Option<&Life>)>) {
    for (body, seat, life) in &seated {
        if seat.holder() == Holder::Routine && !life.is_some_and(|life| life.doing == Doing::Sitting) {
            commands.entity(body).remove::<FurnitureUse>();
        }
    }
}

/// A press to talk to a sleeper wakes it: it gets up, and then the talk opens
/// with no second press ([`AwaitedTalks`]). It does not open when the player is
/// hit, goes out of reach or starts another talk first. Awake with no talk to
/// have, the sleeper plans again, and goes back to bed by its own routine.
///
/// A talk that a scene opens with a sleeper is no press, and leaves it asleep.
pub(crate) fn wake_to_talk(
    mut commands: Commands,
    selection: Option<Res<InteractSelection>>,
    mut awaited: ResMut<AwaitedTalks>,
    mut acting: ActingParticipant,
    #[cfg(feature = "dialogue")] conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    driven: Query<(Entity, &DrivingParticipant, Option<&BodyCombat>)>,
    mut sleepers: Query<(Entity, &mut FurnitureUse, Option<&mut Life>)>,
) {
    #[cfg(feature = "dialogue")]
    let talks = |body| conversation.as_ref().is_some_and(|conversation| conversation.of_body(body).is_some());
    #[cfg(not(feature = "dialogue"))]
    let talks = |_: Entity| false;
    if !awaited.0.is_empty() {
        awaited.0.clear();
    }
    for (sleeper, mut bed, life) in &mut sleepers {
        match bed.woken {
            Some(Woken::ToTalk(slot)) => {
                let talker = driven.iter().find(|(body, seat, combat)| {
                    seat.0 == slot && !combat.is_some_and(BodyCombat::is_knocked) && !talks(*body)
                });
                match talker {
                    None => bed.woken = Some(Woken::LeftAlone),
                    Some((body, ..)) if bed.complete() => {
                        awaited.0.insert(body, sleeper);
                        bed.woken = Some(Woken::Answered);
                    }
                    Some(_) => {}
                }
            }
            Some(Woken::Answered | Woken::LeftAlone) if bed.complete() && !talks(sleeper) => {
                if let Some(mut life) = life {
                    life.wake();
                }
                commands.entity(sleeper).remove::<FurnitureUse>();
            }
            _ => {}
        }
    }
    let Some(selection) = selection else { return };
    for (body, seat, _) in &driven {
        if !acting.buffered_interact(body) {
            continue;
        }
        let talk = selection.of(body).filter(|selected| selected.operation == InteractOperation::Talk).and_then(|selected| selected.target);
        let Some((_, mut bed, _)) = talk.and_then(|sleeper| sleepers.get_mut(sleeper).ok()) else { continue };
        if bed.posture != Posture::Bed || bed.holder() != Holder::Routine || bed.woken == Some(Woken::Answered) {
            continue;
        }
        bed.rise();
        if !matches!(bed.woken, Some(Woken::ToTalk(_))) {
            bed.woken = Some(Woken::ToTalk(seat.0));
        }
        acting.consume_interact(body);
    }
}

/// The instruments of the stages, for a player in reach of one.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct StageInstruments<'w, 's> {
    seats: SeatOptions<'w, 's>,
    book: Res<'w, LifeBook>,
    stages: Res<'w, SitInSlots>,
    contacts: PropContacts<'w>,
    chairs: Query<'w, 's, &'static FurnitureUse>,
    playing: Query<'w, 's, &'static PlayingItem>,
    sitters: Query<'w, 's, &'static SittingIn>,
}

impl StageInstruments<'_, '_> {
    /// The instrument in reach on a stage where a band plays. A player can
    /// have one that another body has: a resident gives it up, and two
    /// players double it.
    fn in_reach_of(&self, body: Entity) -> Option<InteractSelected> {
        if self.stages.0.is_empty() || self.seats.seated(body) {
            return None;
        }
        let (room, live, feet, _) = self.seats.on_offer(body)?;
        let a_band_plays = self.chairs.iter().any(|chair| chair.room == live && chair.performance_row.is_some())
            || self.playing.iter().any(|item| item.room == live)
            || self.sitters.iter().any(|sitter| sitter.room == live);
        if !a_band_plays {
            return None;
        }
        let index = self.book.instruments.keys().position(|slot| {
            self.stages.0.contains(slot)
                && floor_of(&self.contacts, &self.book, room, slot, feet).is_some_and(|floor| in_reach(feet, floor))
        })?;
        Some(InteractSelected { operation: InteractOperation::Play(index), target: None })
    }
}

/// An instrument in reach is offered in place of a seat.
pub(crate) fn offer_instruments(
    instruments: StageInstruments, driven: Query<Entity, With<DrivingParticipant>>, mut offers: ResMut<SeatOffers>,
) {
    for body in &driven {
        if let Some(selected) = instruments.in_reach_of(body) {
            offers.0.insert(body, SeatOffer::Sit(SeatChoice { selected, unlisted_at: None }));
        }
    }
}

/// A press on an instrument that is offered.
pub(crate) fn take_instruments(
    mut commands: Commands,
    selection: Option<Res<InteractSelection>>,
    mut acting: ActingParticipant,
    instruments: StageInstruments,
    driven: Query<Entity, With<DrivingParticipant>>,
) {
    let Some(selection) = selection else { return };
    for body in &driven {
        if !acting.buffered_interact(body) {
            continue;
        }
        let Some(operation @ InteractOperation::Play(index)) = selection.of(body).map(|selected| selected.operation) else { continue };
        if instruments.sitters.contains(body) || instruments.in_reach_of(body).map(|now| now.operation) != Some(operation) {
            continue;
        }
        let Some((_, room, ..)) = instruments.seats.on_offer(body) else { continue };
        let Some(slot) = instruments.book.instruments.keys().nth(index).cloned() else { continue };
        commands.entity(body).insert(SittingIn { room, slot, stage: None });
        acting.consume_interact(body);
    }
}
