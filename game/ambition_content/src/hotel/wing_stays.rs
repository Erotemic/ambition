//! The stays of the shifting wing: Hylbert's `<<shifting_wing SEED>>` asks
//! for the next stay of a seed, and the save records it when its crossing
//! commits. Kept apart from the wing's generator (`shifting_wing.rs`), whose
//! text is part of its identity.

use bevy::prelude::*;

use super::shifting_wing::authored::EXIT;
use super::shifting_wing::{next_stay, stay_flag, WingAddress};

/// The stays asked for and not yet begun, each with its travel ticket. The
/// stay's flag is written only when the crossing commits, so a refused or
/// withdrawn crossing consumes no stay. A stay asked for is reserved while
/// its request is outstanding: a second request takes the next stay, so two
/// requests never begin the same stay.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct PendingWingStays {
    pub asked: Vec<AskedStay>,
    /// How many tickets the wing has given: each request has a fresh one.
    pub given: u64,
}

impl PendingWingStays {
    /// Reserve the next stay of `seed` that the save has not begun
    /// (`begun`) and no outstanding request holds, with a fresh ticket.
    /// `None` past [`super::shifting_wing::MAX_STAYS`].
    pub fn reserve(
        &mut self,
        seed: u64,
        begun: impl Fn(&str) -> bool,
    ) -> Option<(ambition_platformer2d::session::rooms::TravelTicket, u64)> {
        let asked = |flag: &str| self.asked.iter().any(|asked| asked.seed == seed && stay_flag(seed, asked.stay) == flag);
        let stay = next_stay(seed, |flag| begun(flag) || asked(flag))?;
        self.given += 1;
        let ticket = wing_ticket(self.given);
        self.asked.push(AskedStay { ticket, seed, stay, unanswered: 0 });
        Some((ticket, stay))
    }
}

/// One stay asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedStay {
    pub ticket: ambition_platformer2d::session::rooms::TravelTicket,
    pub seed: u64,
    pub stay: u64,
    /// Frames read with no receipt for the ticket.
    pub unanswered: u32,
}

/// Frames a stay waits for its receipt before it is dropped (a session reset
/// forgets the receipts). Longer than a request waits for the lifecycle slot
/// and a receipt is kept.
pub const STAY_RECEIPT_FRAMES: u32 = 1200;

/// The `n`th ticket of the wing: a namespaced number, so the wing's tickets
/// are its own and no two requests share one.
pub fn wing_ticket(n: u64) -> ambition_platformer2d::session::rooms::TravelTicket {
    const WING: u64 = 0x5357_0000_0000_0000;
    ambition_platformer2d::session::rooms::TravelTicket(WING | (n & 0x0000_FFFF_FFFF_FFFF))
}

/// `<<shifting_wing SEED>>`: Hylbert sends the talking seat's body to the
/// entry of the next stay of that seed. The save records the stay when the
/// crossing commits ([`record_begun_wing_stays`]).
#[allow(clippy::too_many_arguments)]
pub fn cmd_shifting_wing(
    In(seed): In<f32>,
    conversation: ambition_conversation::RunnerConversation,
    save: Option<Res<ambition_platformer2d::persistence::save::AmbitionGameSave>>,
    drivers: Query<(Entity, &ambition_platformer2d::characters::control::DrivingParticipant)>,
    bodies: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    mut pending: ResMut<PendingWingStays>,
    mut requests: ambition_platformer2d_shared_tangle::host_intents::HostIntentWriter<
        ambition_platformer2d::session::rooms::RoomTravelRequested,
    >,
) {
    if !(seed.is_finite() && seed >= 0.0) {
        warn!(target: "ambition_conversation::dialog::yarn", "shifting_wing: ignored seed {seed}");
        return;
    }
    let seed = seed as u64;
    let slot = match conversation.input_owner() {
        Some(ambition_input::InputOwner::Participant(id)) => id.slot(),
        _ => ambition_platformer2d::characters::control::PlayerSlot::PRIMARY.0,
    };
    let mut drivers = drivers.iter().filter(|(_, driver)| driver.0 .0 == slot);
    let Some(body) = drivers.next().and_then(|(entity, _)| bodies.id_of(entity)) else {
        return;
    };
    let begun = |flag: &str| save.as_ref().is_some_and(|save| save.data().flag(flag));
    let Some((ticket, stay)) = pending.reserve(seed, begun) else {
        warn!(target: "ambition_conversation::dialog::yarn", "shifting_wing: every stay of seed {seed} is used");
        return;
    };
    requests.write(ambition_platformer2d::session::rooms::RoomTravelRequested {
        body,
        destination: WingAddress::entry(seed, stay).address(),
        arrive_through: Some(EXIT.to_string()),
        ticket: Some(ticket),
    });
}

/// Record each stay whose crossing committed; forget each one whose
/// crossing was refused or withdrawn (its stay is not used).
pub fn record_begun_wing_stays(
    outcomes: Option<Res<ambition_platformer2d::session::rooms::TravelOutcomes>>,
    mut pending: ResMut<PendingWingStays>,
    mut flags: ambition_conversation::NarrativeInputWriter<ambition_combat::SetFlagsRequested>,
) {
    use ambition_platformer2d::session::rooms::TravelOutcome;
    let Some(outcomes) = outcomes else { return };
    pending.asked.retain_mut(|asked| match outcomes.of(asked.ticket) {
        None if outcomes.turned_away(asked.ticket) => {
            warn!(target: "ambition_content::hotel", "shifting_wing: stay {} of seed {} not begun: the travel book is full", asked.stay, asked.seed);
            false
        }
        Some(TravelOutcome::Committed { .. }) => {
            flags.write(ambition_combat::SetFlagsRequested {
                changes: vec![(stay_flag(asked.seed, asked.stay), true)],
                reply: None,
                written: None,
            });
            false
        }
        Some(outcome) if outcome.settled() => {
            info!(target: "ambition_content::hotel", "shifting_wing: stay {} of seed {} not begun: {outcome:?}", asked.stay, asked.seed);
            false
        }
        Some(_) => {
            asked.unanswered = 0;
            true
        }
        None => {
            asked.unanswered += 1;
            if asked.unanswered > STAY_RECEIPT_FRAMES {
                warn!(target: "ambition_content::hotel", "shifting_wing: stay {} of seed {} has no receipt; it is not begun", asked.stay, asked.seed);
                return false;
            }
            true
        }
    });
}

/// Install `<<shifting_wing SEED>>` on the dialogue runner.
pub fn install_shifting_wing_yarn_binding(
    commands: &mut Commands,
    runner: &mut bevy_yarnspinner::prelude::DialogueRunner,
    _mirror: &ambition_dialog::YarnStateMirror,
) {
    let id = commands.register_system(cmd_shifting_wing);
    runner.commands_mut().add_command("shifting_wing", id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_requests_at_once_reserve_two_stays() {
        let mut pending = PendingWingStays::default();
        let begun = |flag: &str| flag == stay_flag(4, 0);
        let (first_ticket, first) = pending.reserve(4, begun).unwrap();
        let (second_ticket, second) = pending.reserve(4, begun).unwrap();
        assert_eq!((first, second), (1, 2), "an outstanding request holds its stay");
        assert_ne!(first_ticket, second_ticket);
        assert_eq!(pending.reserve(5, begun).unwrap().1, 0, "another seed's stays are its own");
        // A settled request lets its stay go.
        pending.asked.retain(|asked| asked.ticket != first_ticket);
        assert_eq!(pending.reserve(4, begun).unwrap().1, 1);
    }
}
