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
    Departure, DepartureState, Destination, DEPARTURE_GIVE_UP_S,
};

/// The set [`drive_departures`] runs in. A game that asks to leave orders its
/// request `.before(DepartureSet)`, so the ask and its resolution fall on the
/// same tick on every timeline.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct DepartureSet;

/// Drive every departure one tick.
///
/// Resolves a new request against the room it leaves, records the transition
/// for the body it moves each tick until that body's room is the target (the
/// lifecycle slot is earliest-sticky and the room transaction dedupes, so
/// asking again is how a refused or dropped ask is retried), and ends the trip
/// on arrival. A destination the session does not hold, or a trip that never
/// arrives, is a warning and a replay: the level still ends and the player
/// still goes somewhere.
///
/// ⛔ A REPLAY IS RETRIED TOO. `admit_room_replay` refuses a request while
/// another lifecycle operation holds the slot, and a refused request is gone.
/// This used to write the request once and drop back to `Staying`, so a refused
/// replay was lost and a game that waits on `is_leaving()` re-armed its level
/// although nothing had been replayed. The intent now waits in
/// [`DepartureState::Replaying`], re-asked every tick, until a replay is
/// ADMITTED (`RoomReplayAdmitted`) — any replay: the room restarting is the
/// fact the level asked for, whoever asked first.
#[allow(clippy::too_many_arguments)]
pub fn drive_departures(
    time: Res<ambition_time::WorldTime>,
    // The live room of the body the trip moves (OW1 Cut A). The sole live
    // room was read, so while two rooms were live no level could end.
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    subjects: Query<
        (
            &SimId,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
            Option<&ambition_characters::control::DrivingParticipant>,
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
    named: Query<(
        &SimId,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        Option<&ambition_characters::control::DrivingParticipant>,
        Has<ambition_combat::death_rules::OutOfPlay>,
    )>,
    // Required (C07): every composition that drives departures has the
    // lifecycle-commit slot (measured 2026-10-03 over app_it, the demo suites
    // and the lib tests), as `admit_room_replay` beside it already requires.
    mut pending: ResMut<PendingLifecycleCommit>,
    boundary: Option<Res<ambition_platformer2d_core::ConfirmedFrameBoundary>>,
    mut replay: MessageWriter<RoomReplayRequested>,
    mut admitted: ambition_combat::events::AdmittedReplays,
    mut departures: Query<&mut Departure>,
) {
    use ambition_platformer2d_shared_tangle::lifecycle::{live_room_of, LiveBodyId};
    // The live room of each admitted replay's subject (`None`: nobody's).
    let replayed: Vec<Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>> =
        admitted.read().map(|replay| replay.subject.as_ref().and_then(|subject| subject.room)).collect();
    let Some(rooms) = rooms else {
        return;
    };
    // The primary player, for a departure that names no body.
    let primary = subjects.single().ok().map(|(sim_id, stamp, root, driver)| {
        (LiveBodyId::new(sim_id.clone(), live_room_of(stamp, root)), driver.copied())
    });
    for mut departure in &mut departures {
        if matches!(departure.state, DepartureState::Staying) {
            continue;
        }
        // The body the trip moves, the room it leaves (that body's own live
        // room; with no body, the sole live room), and whether it can be
        // moved this tick.
        let (room, mover) = match departure.body.clone() {
            None => (primary.as_ref().and_then(|(subject, _)| subject.room), primary.clone()),
            Some(body) => match named.iter().find(|(sim_id, ..)| **sim_id == body) {
                Some((sim_id, stamp, root, driver, out_of_play)) => {
                    let room = live_room_of(stamp, root);
                    (room, (!out_of_play).then(|| (LiveBodyId::new(sim_id.clone(), room), driver.copied())))
                }
                None => {
                    // Nobody to move: the trip is over, and the level that
                    // asked sees it end.
                    bevy::log::warn!(
                        target: "ambition::room_departure",
                        "the body `{body}` a level asked to move is gone; its departure ends"
                    );
                    departure.state = DepartureState::Staying;
                    continue;
                }
            },
        };
        let Some(definition) = rooms.definition_named(room) else {
            continue;
        };
        let spec = rooms.rooms().spec(definition);
        let active = spec.id.clone();
        // A named departure's replay is its own room's; the primary's is any.
        let replay_of_this_room = match &departure.body {
            None => !replayed.is_empty(),
            Some(_) => replayed.iter().any(|replayed| replayed.is_none() || *replayed == room),
        };
        let replay_request = match (&departure.body, &mover) {
            (Some(_), Some((subject, _))) => RoomReplayRequested::manual_of(subject.clone()),
            _ => RoomReplayRequested::manual(),
        };
        let target = match std::mem::take(&mut departure.state) {
            DepartureState::Staying => continue,
            DepartureState::Replaying { asked } => {
                if replay_of_this_room {
                    // The room is restarting: the trip is over.
                    continue;
                }
                if asked >= DEPARTURE_GIVE_UP_S {
                    bevy::log::warn!(
                        target: "ambition::room_departure",
                        "the level asked to replay `{active}` and no replay was admitted \
                         in {DEPARTURE_GIVE_UP_S}s; staying"
                    );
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
                    // Arrived. The game sees the room change and starts over.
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
        let Some((subject, driver)) = mover else {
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
            DepartureSet.in_set(Platformer2dSimulationPhase::GameplayEffects),
        );
        app.add_systems(sim, drive_departures.in_set(DepartureSet));
        // A checkpoint restore's replay, at its publication.
        app.add_systems(
            ambition_combat::events::RestoreConsequences,
            drive_departures
                .in_set(DepartureSet)
                .in_set(ambition_combat::events::RestoreConsequenceSet::Gameplay),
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
        app.add_systems(Update, drive_departures);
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
            crate::sandbox_reset::admit_room_replay.before(drive_departures),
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
        assert_eq!(state(&mut app), DepartureState::Staying, "the room is restarting: the trip is over");
        let pending = app.world().resource::<PendingLifecycleCommit>().peek().cloned();
        assert!(
            pending.is_some_and(|pending| pending.kind.target_room() == "first"),
            "and what holds the slot now is this room's replay"
        );
    }

    #[test]
    fn a_room_the_session_does_not_hold_replays_instead_of_stranding_the_level() {
        let mut app = app_leaving(Some("second"), Destination::Room("nowhere".into()));
        app.update();
        assert_eq!(recorded(&app), None);
        assert_eq!(replays(&mut app), 1);
    }
}
