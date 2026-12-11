//! The stays of the shifting wing: Hylbert's `<<shifting_wing SEED>>` asks
//! for the next stay of a seed, and the save records it when its crossing
//! commits. Kept apart from the wing's generator (`shifting_wing.rs`), whose
//! text is part of its identity.

use bevy::prelude::*;

use super::shifting_wing::authored::EXIT;
use super::shifting_wing::{next_stay, stay_flag, WingAddress};

/// The stays asked for whose begun flag the save does not hold yet, each
/// with its travel ticket. The flag is written only when the crossing
/// commits, so a refused or withdrawn crossing consumes no stay. A stay is
/// reserved from its request until the save holds its flag (not until the
/// write is asked): a second request takes the next stay, so two requests
/// never begin the same stay, also across the commit-to-flag boundary.
///
/// Host state, beside the simulation: a commit is confirmed (it is not
/// rewound), and the flag is a narrative write. A session reset forgets the
/// receipts and may start a save without the flag; each wait is bounded
/// ([`STAY_RECEIPT_FRAMES`]), and a stay dropped at the bound is logged.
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
        self.asked.push(AskedStay { ticket, seed, stay, begun: false, waited: 0 });
        Some((ticket, stay))
    }

    /// One step: settle each stay from its travel outcome (`outcome`,
    /// `turned_away`) and the save (`begun`). Returns the flags to write now:
    /// one for each stay whose crossing committed on this step. A stay is
    /// let go when the save holds its flag, when its crossing did not commit,
    /// or when a wait passes its bound.
    pub fn settle(
        &mut self,
        outcome: impl Fn(ambition_platformer2d::session::rooms::TravelTicket) -> Option<ambition_platformer2d::session::rooms::TravelOutcome>,
        turned_away: impl Fn(ambition_platformer2d::session::rooms::TravelTicket) -> bool,
        begun: impl Fn(&str) -> bool,
    ) -> Vec<String> {
        use ambition_platformer2d::session::rooms::TravelOutcome;
        let mut write = Vec::new();
        self.asked.retain_mut(|asked| {
            let flag = stay_flag(asked.seed, asked.stay);
            if asked.begun {
                // The write is asked; the reservation holds until the save
                // has it.
                if begun(&flag) {
                    return false;
                }
                asked.waited += 1;
                if asked.waited > STAY_RECEIPT_FRAMES {
                    warn!(target: "ambition_content::hotel", "shifting_wing: the save never held `{flag}`; the stay is let go");
                    return false;
                }
                return true;
            }
            match outcome(asked.ticket) {
                None if turned_away(asked.ticket) => {
                    warn!(target: "ambition_content::hotel", "shifting_wing: stay {} of seed {} not begun: the travel book is full", asked.stay, asked.seed);
                    false
                }
                Some(TravelOutcome::Committed { .. }) => {
                    write.push(flag);
                    asked.begun = true;
                    asked.waited = 0;
                    true
                }
                Some(outcome) if outcome.settled() => {
                    info!(target: "ambition_content::hotel", "shifting_wing: stay {} of seed {} not begun: {outcome:?}", asked.stay, asked.seed);
                    false
                }
                Some(_) => {
                    asked.waited = 0;
                    true
                }
                None => {
                    asked.waited += 1;
                    if asked.waited > STAY_RECEIPT_FRAMES {
                        warn!(target: "ambition_content::hotel", "shifting_wing: stay {} of seed {} has no receipt; it is not begun", asked.stay, asked.seed);
                        return false;
                    }
                    true
                }
            }
        });
        write
    }
}

/// One stay asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedStay {
    pub ticket: ambition_platformer2d::session::rooms::TravelTicket,
    pub seed: u64,
    pub stay: u64,
    /// Its crossing committed and its flag's write is asked: it waits for
    /// the save to hold the flag.
    pub begun: bool,
    /// Frames waited in the current state with no progress.
    pub waited: u32,
}

/// Frames a stay waits for its receipt, or for the save to hold its flag,
/// before it is let go (a session reset forgets the receipts, and may start
/// a save without the flag). Longer than a request waits for the lifecycle
/// slot and a receipt is kept.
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

/// Write the begun flag of each stay whose crossing committed, and keep each
/// stay reserved until the save holds its flag ([`PendingWingStays::settle`]).
pub fn record_begun_wing_stays(
    outcomes: Option<Res<ambition_platformer2d::session::rooms::TravelOutcomes>>,
    save: Option<Res<ambition_platformer2d::persistence::save::AmbitionGameSave>>,
    mut pending: ResMut<PendingWingStays>,
    mut flags: ambition_conversation::NarrativeInputWriter<ambition_combat::SetFlagsRequested>,
) {
    let Some(outcomes) = outcomes else { return };
    let begun = |flag: &str| save.as_ref().is_some_and(|save| save.data().flag(flag));
    let write = pending.settle(|ticket| outcomes.of(ticket).cloned(), |ticket| outcomes.turned_away(ticket), begun);
    for flag in write {
        flags.write(ambition_combat::SetFlagsRequested { changes: vec![(flag, true)], reply: None, written: None });
    }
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

    /// A committed stay stays reserved between the commit and the save
    /// holding its flag: a request in that gap takes the next stay.
    #[test]
    fn a_committed_stay_is_reserved_until_the_save_holds_its_flag() {
        use ambition_platformer2d::session::rooms::TravelOutcome;
        let mut pending = PendingWingStays::default();
        let (ticket, stay) = pending.reserve(9, |_| false).unwrap();
        assert_eq!(stay, 0);
        let committed = |asked: ambition_platformer2d::session::rooms::TravelTicket| {
            (asked == ticket).then_some(TravelOutcome::Committed { applied_on: 3 })
        };
        let write = pending.settle(committed, |_| false, |_| false);
        assert_eq!(write, vec![stay_flag(9, 0)], "the commit asks for the flag once");
        assert!(pending.settle(committed, |_| false, |_| false).is_empty(), "and only once");
        // The flag is asked, not held: a request now takes stay 1.
        let (_, next) = pending.reserve(9, |_| false).unwrap();
        assert_eq!(next, 1);
        // The save holds it: the reservation goes, and stay 0 stays begun.
        let held = |flag: &str| flag == stay_flag(9, 0);
        pending.settle(|_| None, |_| false, held);
        assert!(pending.asked.iter().all(|asked| asked.stay != 0));
        assert_eq!(pending.reserve(9, held).unwrap().1, 2, "stay 1 is still asked, stay 0 is begun");
    }
}
