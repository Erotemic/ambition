//! Leaving a room because the level in it is done: the one road for "go on".
//!
//! A game says WHEN (its goal, its tally, its results card) by calling
//! [`Departure::leave`] on the component its mode owner carries. The engine
//! says HOW, the same way for every game: resolve where to (the active room's
//! authored `next_room`, a named room, or this room again), keep asking the
//! lifecycle commit to move the player there until the room changes, and give
//! up to a replay, with a warning, if it never does.
//!
//! Mary-O and Sanic each wrote this loop by hand (a dwell, a target resolved
//! from `next_room`, a transition intent recorded every tick until arrival, a
//! replay fallback), and each had to learn separately that its memory must be
//! rollback state. This is that loop once, on a registered component.
//!
//! What a game does on ARRIVAL stays the game's: it sees the active room change
//! (its act clock restarts, its level re-arms) exactly as before.

use bevy::prelude::*;

use ambition_platformer2d_session::lifecycle_commit::{
    LifecycleIntent, PendingLifecycleCommit, RoomTransitionIntent,
};
use ambition_platformer2d_session::reset::RoomReplayRequested;
use ambition_platformer2d_shared_tangle::schedule::{Platformer2dSimulationPhase, SimScheduleExt};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

pub use ambition_platformer2d_shared_tangle::lifecycle::{
    Departure, DepartureState, Destination, TripEnd, DEPARTURE_GIVE_UP_S,
};

/// The set [`drive_departures`] runs in. A game that asks to leave orders its
/// request `.before(DepartureSet)`, so the ask and its resolution fall on the
/// same tick on every timeline.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct DepartureSet;

/// The set [`settle_departures`] runs in: right after a replay is admitted and
/// before any game rule, so a game reads how its trip ended
/// ([`Departure::ended`]) on the tick it ended.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct DepartureOutcomeSet;

/// Who a departure moves and the live room it leaves.
#[derive(bevy::ecs::system::SystemParam)]
pub struct TripSubjects<'w, 's> {
    // The live room of the body the trip moves (OW1 Cut A). The sole live
    // room was read, so while two rooms were live no level could end.
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs<'w, 's>>,
    primary: Query<
        'w,
        's,
        (
            &'static SimId,
            Option<&'static ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            Option<&'static ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
            Option<&'static ambition_characters::control::DrivingParticipant>,
        ),
        (
            ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
            // A body in its death window cannot make an `InPlay` crossing, and
            // a crossing recorded for it holds the room still, so its window
            // never closes. The trip waits for the body to come back.
            Without<ambition_combat::death_rules::OutOfPlay>,
        ),
    >,
    // The bodies a departure can name ([`Departure::leave_with`]).
    named: Query<
        'w,
        's,
        (
            &'static SimId,
            Option<&'static ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            Option<&'static ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
            Option<&'static ambition_characters::control::DrivingParticipant>,
            Has<ambition_combat::death_rules::OutOfPlay>,
        ),
    >,
}

/// The body a trip moves this tick (`None` while it is out of play), with its
/// seat, and the room it leaves.
struct Trip<'a> {
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    mover: Option<(ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId, Option<ambition_characters::control::DrivingParticipant>)>,
    spec: &'a ambition_platformer2d_world::rooms::RoomSpec,
}

impl TripSubjects<'_, '_> {
    /// The trip of `departure`: its named body, or the primary player, from
    /// that body's own live room (with no body, the sole live room). `Err`
    /// when the named body is gone; `Ok(None)` when no room answers.
    fn trip(&self, departure: &Departure) -> Result<Option<Trip<'_>>, ()> {
        use ambition_platformer2d_shared_tangle::lifecycle::{live_room_of, LiveBodyId};
        let (room, mover) = match &departure.body {
            None => {
                let primary = self.primary.single().ok().map(|(sim_id, stamp, root, driver)| {
                    (LiveBodyId::new(sim_id.clone(), live_room_of(stamp, root)), driver.copied())
                });
                (primary.as_ref().and_then(|(subject, _)| subject.room), primary)
            }
            Some(body) => {
                let (sim_id, stamp, root, driver, out_of_play) =
                    self.named.iter().find(|(sim_id, ..)| *sim_id == body).ok_or(())?;
                let room = live_room_of(stamp, root);
                (room, (!out_of_play).then(|| (LiveBodyId::new(sim_id.clone(), room), driver.copied())))
            }
        };
        let Some(rooms) = self.rooms.as_ref() else {
            return Ok(None);
        };
        let Some(definition) = rooms.definition_named(room) else {
            return Ok(None);
        };
        Ok(Some(Trip { room, mover, spec: rooms.rooms().spec(definition) }))
    }
}

/// Settle every trip that ended, and say how ([`Departure::ended`]).
///
/// A trip ends when its body is in the room it went to, when a replay of the
/// room it left is admitted (a named departure's own room; the primary's,
/// any replay), or when its named body is gone. A report is read for one tick:
/// the next pass puts the departure back to `Staying`. A game reads the
/// outcome instead of rebuilding it from the replay messages and its own
/// wait.
pub fn settle_departures(
    subjects: TripSubjects,
    mut admitted: ambition_combat::events::AdmittedReplays,
    mut departures: Query<&mut Departure>,
) {
    // The live room of each admitted replay's subject (`None`: nobody's).
    let replayed: Vec<Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>> =
        admitted.read().map(|replay| replay.subject.as_ref().and_then(|subject| subject.room)).collect();
    for mut departure in &mut departures {
        match departure.state {
            DepartureState::Staying => continue,
            // Reported for one tick; the game owes the report nothing.
            DepartureState::Ended(_) => {
                departure.state = DepartureState::Staying;
                continue;
            }
            DepartureState::Requested(_) => continue,
            DepartureState::Replaying { .. } | DepartureState::Leaving { .. } => {}
        }
        let trip = match subjects.trip(&departure) {
            Ok(Some(trip)) => trip,
            Ok(None) => continue,
            Err(()) => {
                // Nobody to move: the trip is over.
                bevy::log::warn!(
                    target: "ambition::room_departure",
                    "the body a level asked to move is gone; its departure ends"
                );
                departure.state = DepartureState::Ended(TripEnd::Stayed);
                continue;
            }
        };
        let end = match &departure.state {
            DepartureState::Replaying { .. } => {
                // A named departure's replay is its own room's; the primary's is any.
                let ours = match &departure.body {
                    None => !replayed.is_empty(),
                    Some(_) => replayed.iter().any(|replayed| replayed.is_none() || *replayed == trip.room),
                };
                ours.then_some(TripEnd::Replayed { room: trip.room })
            }
            DepartureState::Leaving { target, .. } => (trip.spec.id == *target).then_some(TripEnd::Arrived),
            _ => None,
        };
        if let Some(end) = end {
            departure.state = DepartureState::Ended(end);
        }
    }
}

/// Drive every departure one tick.
///
/// Resolves a new request against the room it leaves, records the transition
/// for the body it moves each tick until [`settle_departures`] sees it arrive
/// (the lifecycle slot is earliest-sticky and the room transaction dedupes, so
/// asking again is how a refused or dropped ask is retried). A destination
/// the session does not hold, or a trip that never arrives, is a warning and
/// a replay: the level still ends and the player still goes somewhere.
///
/// ⛔ A REPLAY IS RETRIED TOO. `admit_room_replay` refuses a request while
/// another lifecycle operation holds the slot, and a refused request is gone.
/// The intent waits in [`DepartureState::Replaying`], re-asked every tick,
/// until [`settle_departures`] sees a replay of its room ADMITTED.
pub fn drive_departures(
    time: Res<ambition_time::WorldTime>,
    subjects: TripSubjects,
    // Required (C07): every composition that drives departures has the
    // lifecycle-commit slot (measured 2026-10-03 over app_it, the demo suites
    // and the lib tests), as `admit_room_replay` beside it already requires.
    mut pending: ResMut<PendingLifecycleCommit>,
    boundary: Option<Res<ambition_platformer2d_core::ConfirmedFrameBoundary>>,
    mut replay: MessageWriter<RoomReplayRequested>,
    mut departures: Query<&mut Departure>,
) {
    for mut departure in &mut departures {
        if !departure.is_leaving() {
            continue;
        }
        let trip = match subjects.trip(&departure) {
            Ok(Some(trip)) => trip,
            // No room answers this tick, or the named body is gone (settled
            // on the next pass).
            Ok(None) | Err(()) => continue,
        };
        let spec = trip.spec;
        let active = spec.id.clone();
        let replay_request = match (&departure.body, &trip.mover) {
            (Some(_), Some((subject, _))) => RoomReplayRequested::manual_of(subject.clone()),
            _ => RoomReplayRequested::manual(),
        };
        let target = match std::mem::take(&mut departure.state) {
            DepartureState::Staying | DepartureState::Ended(_) => continue,
            DepartureState::Replaying { asked } => {
                if asked >= DEPARTURE_GIVE_UP_S {
                    bevy::log::warn!(
                        target: "ambition::room_departure",
                        "the level asked to replay `{active}` and no replay was admitted \
                         in {DEPARTURE_GIVE_UP_S}s; staying"
                    );
                    departure.state = DepartureState::Ended(TripEnd::Stayed);
                    continue;
                }
                replay.write(replay_request);
                departure.state = DepartureState::Replaying {
                    asked: asked + time.sim_dt(),
                };
                continue;
            }
            DepartureState::Requested(to) => match to {
                Destination::Replay => None,
                Destination::Room(room) => Some(room),
                Destination::NextRoom => spec.metadata.next_room.clone(),
            },
            DepartureState::Leaving { target, asked } => {
                if active == target {
                    // There: the settle pass reports it next.
                    departure.state = DepartureState::Leaving { target, asked };
                    continue;
                }
                if asked >= DEPARTURE_GIVE_UP_S {
                    bevy::log::warn!(
                        target: "ambition::room_departure",
                        "the level asked to leave for room `{target}` and never arrived \
                         there in {DEPARTURE_GIVE_UP_S}s; replaying `{active}` instead"
                    );
                    replay_this_room(&mut departure, &mut replay, replay_request);
                    continue;
                }
                departure.state = DepartureState::Leaving {
                    target: target.clone(),
                    asked: asked + time.sim_dt(),
                };
                Some(target)
            }
        };
        let Some(target) = target else {
            replay_this_room(&mut departure, &mut replay, replay_request);
            continue;
        };
        let rooms = subjects.rooms.as_ref().expect("a trip was resolved against the live rooms");
        let Ok(destination) = rooms.rooms().resolve(&target) else {
            bevy::log::warn!(
                target: "ambition::room_departure",
                "the level asked to leave for room `{target}`, which this session \
                 does not hold; replaying `{active}` instead"
            );
            replay_this_room(&mut departure, &mut replay, replay_request);
            continue;
        };
        if !matches!(departure.state, DepartureState::Leaving { .. }) {
            bevy::log::info!(
                target: "ambition::room_departure",
                "the level in `{active}` is done; leaving for `{target}`"
            );
            departure.state = DepartureState::Leaving {
                target: target.clone(),
                asked: 0.0,
            };
        }
        // No body this tick: keep the trip and ask next tick, until the
        // give-up replays.
        let Some((subject, driver)) = trip.mover else {
            continue;
        };
        let _ = pending.record(
            boundary.as_deref().map_or(0, |boundary| boundary.current),
            LifecycleIntent::Transition(RoomTransitionIntent::to_room_spawn(
                subject,
                driver.map(|driver| driver.0),
                destination.spec(),
            )),
        );
    }
}

/// Ask for this room again, and keep asking until a replay is admitted.
fn replay_this_room(departure: &mut Departure, replay: &mut MessageWriter<RoomReplayRequested>, request: RoomReplayRequested) {
    replay.write(request);
    departure.state = DepartureState::Replaying { asked: 0.0 };
}

/// Installs [`drive_departures`] in the simulation. Part of
/// [`crate::PlatformerEnginePlugins`].
pub struct RoomDeparturePlugin;

impl Plugin for RoomDeparturePlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        app.configure_sets(
            sim,
            (
                // A replay is admitted in `PlayerInput`; its outcome is
                // settled before any game rule reads it.
                DepartureOutcomeSet
                    .in_set(Platformer2dSimulationPhase::PlayerInput)
                    .after(crate::sandbox_reset::RoomReplayConsequences),
                DepartureSet.in_set(Platformer2dSimulationPhase::GameplayEffects),
            ),
        );
        app.add_systems(sim, settle_departures.in_set(DepartureOutcomeSet));
        app.add_systems(sim, drive_departures.in_set(DepartureSet));
        // A checkpoint restore's replay, at its publication.
        app.configure_sets(
            ambition_combat::events::RestoreConsequences,
            (DepartureOutcomeSet, DepartureSet)
                .chain()
                .in_set(ambition_combat::events::RestoreConsequenceSet::Gameplay),
        );
        app.add_systems(
            ambition_combat::events::RestoreConsequences,
            (settle_departures.in_set(DepartureOutcomeSet), drive_departures.in_set(DepartureSet)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_world::rooms::{RoomSet, RoomSpec};

    fn room(id: &str, next: Option<&str>) -> RoomSpec {
        let world = ae::World::new(id, ae::Vec2::new(640.0, 480.0), ae::Vec2::new(64.0, 400.0), Vec::new());
        let mut spec = RoomSpec::new(id, world);
        spec.metadata.next_room = next.map(str::to_string);
        spec
    }

    /// A session in room `first`, whose `next_room` is `next`, with a player
    /// and a mode owner that has asked to leave for `to`.
    fn app_leaving(next: Option<&str>, to: Destination) -> App {
        let mut app = App::new();
        app.init_resource::<ambition_time::WorldTime>();
        app.init_resource::<PendingLifecycleCommit>();
        app.add_message::<RoomReplayRequested>();
        app.add_message::<ambition_combat::RoomReplayAdmitted>();
        ambition_platformer2d_world::rooms::insert_room_set(
            app.world_mut(),
            RoomSet::from_parts_or_panic("first", vec![room("first", next), room("second", None)], Vec::new()),
        );
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ambition_platformer2d_shared_tangle::markers::PrimaryPlayer,
            SimId::player_slot(0),
        ));
        let mut departure = Departure::default();
        departure.leave(to);
        app.world_mut().spawn(departure);
        // As in the schedule: the outcome is settled before the requests are driven.
        app.add_systems(Update, (settle_departures, drive_departures).chain());
        app
    }

    fn recorded(app: &App) -> Option<String> {
        app.world()
            .resource::<PendingLifecycleCommit>()
            .peek()
            .and_then(|pending| match &pending.kind {
                LifecycleIntent::Transition(transition) => Some(transition.target_room.clone()),
                _ => None,
            })
    }

    fn replays(app: &mut App) -> usize {
        let messages = app.world().resource::<bevy::prelude::Messages<RoomReplayRequested>>();
        messages.get_cursor().read(messages).count()
    }

    #[test]
    fn a_level_leaves_for_the_room_its_next_room_names() {
        let mut app = app_leaving(Some("second"), Destination::NextRoom);
        app.update();
        assert_eq!(recorded(&app).as_deref(), Some("second"));
        assert_eq!(replays(&mut app), 0);
    }

    #[test]
    fn a_level_that_names_no_next_room_replays() {
        let mut app = app_leaving(None, Destination::NextRoom);
        app.update();
        assert_eq!(recorded(&app), None, "nowhere to go is not a transition");
        assert_eq!(replays(&mut app), 1, "it is the same level again");
    }

    fn state(app: &mut App) -> DepartureState {
        let mut q = app.world_mut().query::<&Departure>();
        q.iter(app.world()).next().expect("the departure").state.clone()
    }

    /// A replay the lifecycle slot REFUSES is asked again, through the real
    /// admission, until one is admitted — and only then does the level stop
    /// leaving. The game's own wait (`is_leaving()`) spans the refusal.
    #[test]
    fn a_refused_replay_is_asked_again_until_one_is_admitted() {
        let mut app = app_leaving(None, Destination::Replay);
        // The real admission, ahead of the driver as in the schedule
        // (`PlayerInput` runs before `GameplayEffects`).
        app.add_systems(
            Update,
            crate::sandbox_reset::admit_room_replay.before(settle_departures),
        );
        // Another lifecycle operation owns the earliest-sticky slot.
        let competing = LifecycleIntent::Transition(RoomTransitionIntent {
            disposition: Default::default(),
            source_zone: None,
                initiator: ambition_platformer2d_session::lifecycle_commit::RoomBodyTransfer {
                    requirement: ambition_platformer2d_session::lifecycle_commit::BodyTransferRequirement::InPlay,
                    subject: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(SimId::player_slot(0), None),
                    arrival: ambition_platformer2d_session::lifecycle_commit::RoomArrival::At(ae::Vec2::ZERO),
                    participant: None,
                },
                companions: Vec::new(),
            target_room: "second".into(),
            edge_exit: false,
            zone_sfx: None,
        });
        let _ = app.world_mut().resource_mut::<PendingLifecycleCommit>().record(0, competing);

        app.update(); // the driver asks
        app.update(); // the admission refuses it; the driver asks again
        assert!(
            matches!(state(&mut app), DepartureState::Replaying { .. }),
            "a refused replay is still wanted: {:?}",
            state(&mut app)
        );
        assert_eq!(recorded(&app).as_deref(), Some("second"), "the other operation kept the slot");

        // The other operation completes.
        app.world_mut().resource_mut::<PendingLifecycleCommit>().take();
        app.update(); // admitted this time
        assert!(
            matches!(state(&mut app), DepartureState::Ended(TripEnd::Replayed { .. })),
            "the room is restarting: the trip is over, and says how: {:?}",
            state(&mut app)
        );
        let pending = app.world().resource::<PendingLifecycleCommit>().peek().cloned();
        assert!(
            pending.is_some_and(|pending| pending.kind.target_room() == "first"),
            "and what holds the slot now is this room's replay"
        );
        app.update();
        assert_eq!(state(&mut app), DepartureState::Staying, "the report is read for one pass");
    }

    #[test]
    fn a_room_the_session_does_not_hold_replays_instead_of_stranding_the_level() {
        let mut app = app_leaving(Some("second"), Destination::Room("nowhere".into()));
        app.update();
        assert_eq!(recorded(&app), None);
        assert_eq!(replays(&mut app), 1);
    }
}
