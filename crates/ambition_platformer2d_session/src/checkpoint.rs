//! A session's checkpoint: establishing one, and coming back to it (the
//! startup resume and the death/retry reset).
//!
//! Establishing is [`RestCheckpoints::establish`]'s. Coming back is a question about the
//! session: which room it opens in, which body is its subject, and whether
//! the one lifecycle slot admits the crossing.
//! [`SessionCheckpointHorizonPlugin`] installs both, so neither depends on
//! which item or rest-point capabilities a composition has.

use bevy::prelude::*;

use ambition_platformer2d_core::{self as ae};

mod establish;
pub use establish::{
    PendingAuthoredCheckpoint, RestCheckpoint, RestCheckpoints, commit_authored_checkpoint,
    hold_authored_checkpoint_requests,
};

/// Track one session's checkpoint resume operation.
///
/// The state belongs to the rollback simulation, not a local variable.
/// `Routed` holds the admitted operation key; `Satisfied` follows its
/// terminal outcome. A session-generation change invalidates old state.
#[derive(bevy::prelude::Component, Default, Clone, Debug, PartialEq)]
pub struct SessionStartupResume {
    /// The session generation this state describes, and how far it got.
    state: Option<(Option<u64>, StartupResume)>,
}

/// How far one session's startup resume got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupResume {
    /// A cross-room resume was admitted as this operation and is in flight.
    ///
    /// ⚠ NAMED BY KEY, NOT BY A FLAG. "A crossing was asked for" cannot tell
    /// whether the one that committed was THIS one; two crossings to the
    /// checkpoint's room with the same subject compare equal.
    Routed(CheckpointOperationKey),
    /// Nothing further is owed: the body was placed, the operation committed, or
    /// there was nothing to resume.
    Satisfied,
}

impl SessionStartupResume {
    /// This session's state, if the memory is about this session.
    pub fn state_for(&self, generation: Option<u64>) -> Option<StartupResume> {
        self.state
            .as_ref()
            .filter(|(remembered, _)| *remembered == generation)
            .map(|(_, state)| *state)
    }

    fn set(&mut self, generation: Option<u64>, state: StartupResume) {
        self.state = Some((generation, state));
    }

    /// ⭐ HOW FAR, not merely "a memory exists". A presence probe satisfies the
    /// coverage oracle while seeing nothing of the value, and the value here is a
    /// decision: a restore that brought back the wrong resume state makes one
    /// timeline re-ask for a crossing the other already spent.
    ///
    /// ⛔⛤ **AND IT HASHED THE GENERATION ITSELF UNTIL 2026-09-16, WHICH PUT AN
    /// APP-LOCAL ACTIVATION COUNT INSIDE A PEER CHECKSUM.** The generation is
    /// `SessionScopeId.0` (`restore_checkpoint_on_session_start`: `let generation
    /// = scope_id.map(|id| id.0)`), so two hosts that reached the SAME route by
    /// different shell histories checksummed this resource differently on the
    /// frame they arrived — measured `4354685564936845353` against
    /// `4354685564936845357`, scope `0` against scope `2`. That is the exact rule
    /// ID-PEER exists for: a local activation count may not determine a peer
    /// checksum.
    ///
    /// ⭐ **DROPPING IT IS SAFE ONLY BECAUSE THE ANTECEDENT IS ALREADY SHUT, AND
    /// THAT IS THE WHOLE ARGUMENT.** The `MatchInstance` correction of 2026-09-15
    /// records what happens otherwise: excluding a local stamp with nothing
    /// identifying WHICH session the value describes is FALSE-NEGATIVE, because
    /// two peers can then hold the same state stamped for different sessions and
    /// agree. Here the value lives ON THE SESSION ROOT (C03, 2026-10-07): a new
    /// session's root is born with the default, before its provider builds
    /// anything, so a generation from another session cannot be alive to be
    /// compared. The stored generation is the live one, always. (Until then a
    /// reset at `SessionScopeSet::Activate` defaulted this resource; the
    /// root made that reset redundant, and the generation in the value is the
    /// remainder of the same argument.)
    ///
    /// ⚠ **PRESENCE IS KEPT, VALUE IS DROPPED.** `None` means a composition with
    /// no session lifecycle at all, which is a real distinction from "session
    /// number N" and costs nothing to preserve — the same tagging
    /// `MatchInstance::peer_match_digest` uses so a bare fixture cannot agree with
    /// the first session of a real run.
    ///
    /// ⚠ The generation STAYS IN THE VALUE. `state_for` filters on it and that is
    /// what makes a leftover memory self-disqualify; this is a projection, not a
    /// field removal.
    pub fn checksum(&self) -> u64 {
        let Some((generation, state)) = &self.state else {
            return 0;
        };
        let mut hash: u64 = if generation.is_some() {
            0x9e37_79b9_7f4a_7c15
        } else {
            1
        };
        hash = hash.rotate_left(1)
            ^ match state {
                StartupResume::Satisfied => 2,
                // ⭐ THE KEY'S OWN PROJECTION, not a second spelling of it.
                StartupResume::Routed(key) => {
                    let mut bytes = Vec::new();
                    key.write_peer_stable_into(&mut bytes);
                    ambition_platformer2d_core::snapshot::checksum_bytes(&bytes).rotate_left(5)
                }
            };
        hash | 1
    }
}

/// Movement goes through [`ae::movement::transit_body`] — the ONE transit
/// authority (ADR 0024) — so arrival is at rest with contacts and attachment
/// reconciled, not a raw position write that leaves the body believing it is
/// still standing on the floor it left.
///
/// Runs once per session: [`SessionStartupResume`] remembers which generation it
/// has resolved, so a later room transition does not yank the player back to the
/// shrine they woke up at.
pub fn restore_checkpoint_on_session_start(
    save: Res<ambition_persistence::save::AmbitionGameSave>,
    room_set: Option<ambition_platformer2d_world::rooms::SoleLiveRoomSpec>,
    scope: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>>,
    mut pending: ResMut<crate::lifecycle_commit::PendingLifecycleCommit>,
    boundary: Option<Res<ambition_platformer2d_core::ConfirmedFrameBoundary>>,
    mut bodies: Query<
        (
            ae::BodyClusterQueryData,
            &mut ambition_platformer2d_core::movement::MotionModel,
        ),
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
    // The body being RESUMED, by stable identity. A transition names the body it moves: the
    // resume is the primary avatar by definition — it is the body the save is about — and
    // saying so is what keeps the commit from asking, several frames later, whoever happens to
    // be controlled then. Disjoint from `bodies`, which borrows no `SimId`.
    subjects: Query<
        (
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        ),
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
    // ⛔⛔ NOT `Local`s. See [`SessionStartupResume`].
    mut progress: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<SessionStartupResume,
    >,
    // The SAME operation state the reset road uses. A startup crossing and a
    // death crossing are one operation asked twice, so they are admitted,
    // pinned, applied and answered by one mechanism.
    mut accepted: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<AcceptedCheckpointRestore,
    >,
    mut operations: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<SessionCheckpointOperations,
    >,
    outcomes: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<SessionCheckpointOutcomes,
    >,
    baselines: (
        Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_shared_tangle::lifecycle::OccurrenceBaseline,
            >,
        >,
        Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_shared_tangle::lifecycle::CustodyBaseline,
            >,
        >,
        Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline>>,
    ),
) {
    let Some(room_set) = room_set.as_ref() else {
        return;
    };
    let scope_id = scope.and_then(|scope| scope.current());
    let generation = scope_id.map(|id| id.0);
    match progress.state_for(generation) {
        Some(StartupResume::Satisfied) => return,
        // ⭐ THE ROUTED CROSSING IS FINISHED BY ITS OPERATION'S OUTCOME, not by a
        // flag this system sets when it asks. Waiting on the outcome is what
        // makes the startup road and the reset road one mechanism.
        Some(StartupResume::Routed(key)) => {
            if outcomes.outcome_for(key).is_some() {
                progress.set(generation, StartupResume::Satisfied);
            } else if accepted.inputs_for_key(key).is_none() {
                // ⛔ NEITHER OUTSTANDING NOR ANSWERED: the operation was retired
                // without committing — a cancelled crossing. The resume is owed
                // again rather than lost, which is the F1 rule one level up.
                progress.state = None;
            }
            return;
        }
        None => {}
    }
    let Some(checkpoint) = save.data().checkpoint() else {
        // Nothing to resume. Mark the session handled so this stops looking.
        progress.set(generation, StartupResume::Satisfied);
        return;
    };

    // ROUTE FIRST. The room id was only COMPARED against whatever room the session happened to
    // open, and a mismatch returned: rest in B, quit, start a session that opens in A, and the
    // checkpoint was silently ignored.
    //
    // Requesting an ordinary transition rather than repointing the room set:
    // staging a room is a transaction with content, geometry and authorization
    // in it, and "the one place rooms are staged" is worth more than saving a
    // message.
    if checkpoint.room_id != room_set.spec().id {
        if room_set.rooms().has_explicit_opening() {
            progress.set(generation, StartupResume::Satisfied);
            return;
        }
        if room_set.rooms().resolve(&checkpoint.room_id).is_err() {
            // Not fatal and not silent: the session keeps its own starting room.
            bevy::log::warn!(
                target: "ambition_platformer2d::shrine",
                "checkpoint names room `{}`, which this world does not contain; \
                 starting at the session's own room instead",
                checkpoint.room_id
            );
            progress.set(generation, StartupResume::Satisfied);
            return;
        }
        // resolved BEFORE the latch: a session whose avatar has not been built
        // yet cannot name its subject, and marking the route done would spend the
        // once-per-session request on a crossing nobody could describe. Try again
        // next tick instead.
        let (sim_id, stamp, root) = match subjects.single() {
            Ok(subject) => subject,
            Err(bevy::ecs::query::QuerySingleError::NoEntities(_)) => return,
            Err(bevy::ecs::query::QuerySingleError::MultipleEntities(_)) => {
                end_a_resume_that_names_no_subject(&mut progress, generation, subjects.iter().count(),
                );
                return;
            }
        };
        let subject = ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(sim_id.clone(), ambition_platformer2d_shared_tangle::lifecycle::live_room_of(stamp, root),
        );
        // The intent can: a resume is a body, a destination and an arrival, which is all a
        // crossing ever was. The synthetic zone is deleted with the message, and so is the
        // room-INDEX lookup that only existed to fill it.
        //
        // ⛔⛔ THE LATCH BELONGS TO THE ADMISSION, NOT TO THE ATTEMPT. This wrote
        // `routed_for` BEFORE asking, and discarded the answer: a slot already
        // owned by another lifecycle intent refused the crossing while the
        // session recorded that it had spent its one resume. The player then
        // stayed in the room the session happened to open in, forever, because
        // the only road back is gated on a generation this line already burned.
        //
        // ⚠ A REFUSAL IS ORDINARY HERE and costs nothing: nothing above this
        // line has changed the world, so the resume is simply re-asked on the
        // next tick, and the incumbent operation keeps the slot it won.
        // ⛔ BEFORE THE SLOT IS TAKEN, for the reason the reset road states: a
        // crossing this session cannot name would be admitted as an ordinary
        // transition and the resume spent on it.
        if !operations.can_admit() {
            bevy::log::error!(
                target: "ambition_platformer2d::session",
                "the checkpoint operation sequence is exhausted; this session \
                 cannot resume at its checkpoint",
            );
            return;
        }
        let frame = boundary.map_or(0, |boundary| boundary.current);
        let intent = crate::lifecycle_commit::LifecycleIntent::Transition(
            crate::lifecycle_commit::RoomTransitionIntent {
                disposition: crate::lifecycle_commit::RoomTransitionDisposition::RebuildSource,
                source_zone: None,
                initiator: crate::lifecycle_commit::RoomBodyTransfer {
                    requirement: crate::lifecycle_commit::BodyTransferRequirement::Present,
                    subject: subject,
                    arrival: crate::lifecycle_commit::RoomArrival::Pose {
                        at: ae::Vec2::new(checkpoint.x as f32, checkpoint.y as f32),
                        material: checkpoint.material.material(),
                    },
                    participant: None,
                },
                companions: Vec::new(),
                target_room: checkpoint.room_id.clone(),
                // A resume is not a walk off the side of a room.
                edge_exit: false,
                // silent on purpose: nobody opened a door.
                zone_sfx: None,
            },
        );
        let Some(key) = pending.record_restore(frame, intent.clone(), &mut operations, scope_id) else {
            return;
        };
        // ⭐ A STARTUP CROSSING IS A CHECKPOINT RECONSTRUCTION, so it pins the
        // same inputs the reset road does. Before this it recorded a bare
        // transition and the destination was prepared from whatever the LIVE
        // ledger happened to hold — correct at session start only because the
        // load had just written the file's ledger into it. The domains pin
        // their halves next ([`pin_the_accepted_restore`]); with no replay,
        // each pins its baseline as it stands.
        let (occurrences, custody, minted) = baselines;
        accepted.accept_unpinned(AcceptedRestore {
            key,
            frame,
            intent,
            lifecycle: pin_lifecycle_inputs(occurrences, custody, minted),
            domains: Default::default(),
            // The load has just applied the file's facts.
            facts: None,
            fresh: false,
            replay: None,
        });
        progress.set(generation, StartupResume::Routed(key));
        return;
    }

    let (clusters, mut model) = match bodies.single_mut() {
        Ok(body) => body,
        // No body yet — construction has not finished. Leave the startup state
        // unset so the next tick tries again, rather than marking a session
        // resolved that was never placed.
        Err(bevy::ecs::query::QuerySingleError::NoEntities(_)) => return,
        Err(bevy::ecs::query::QuerySingleError::MultipleEntities(_)) => {
            end_a_resume_that_names_no_subject(&mut progress, generation, subjects.iter().count());
            return;
        }
    };
    // ⭐ A SAME-ROOM STARTUP PLACEMENT IS NOT A RECONSTRUCTION and deliberately
    // does not become one: no room rebuild, no host rebase, no accepted
    // operation. It is a small rollback-registered simulation operation that
    // moves an already-constructed body, and manufacturing a room-reconstruction
    // intent to do it would be the opposite of what the protocol asks.
    let mut item = clusters;
    let mut clusters = item.as_clusters_mut();
    let desired = ae::BodyKinematics {
        pos: ae::Vec2::new(checkpoint.x as f32, checkpoint.y as f32),
        material: checkpoint.material.material(), vel: ae::Vec2::ZERO, ..*clusters.kinematics
    };
    if let Err(refusal) = ae::movement::restore_body_pose(&mut model, &mut clusters, desired, None) {
        bevy::log::warn!(?refusal, "checkpoint pose refused");
        return;
    }
    progress.set(generation, StartupResume::Satisfied);
    bevy::log::info!(
        target: "ambition_platformer2d::shrine",
        "resumed at the checkpoint in `{}` ({}, {})",
        checkpoint.room_id, checkpoint.x, checkpoint.y
    );
}

/// A startup resume with more than one primary body ends here.
///
/// ⛔ TWO PRIMARY BODIES ARE NOT A WAIT. A session with no primary body is
/// waiting for construction, and the resume asks again on the next tick. No
/// tick makes two primary bodies one, so that resume asked on each tick for
/// ever and said nothing. It owes no outcome (no operation was admitted), so
/// its end is the same one a checkpoint in a room this world does not hold
/// gets: an error, and the session keeps the room and the place it opened in.
/// The reset road refuses the same world with `AmbiguousSubject`.
fn end_a_resume_that_names_no_subject(
    progress: &mut SessionStartupResume,
    generation: Option<u64>,
    primaries: usize,
) {
    bevy::log::error!(
        target: "ambition_platformer2d::shrine",
        "the session has {primaries} primary bodies, so its checkpoint resume \
         names no subject; the session starts where it opened",
    );
    progress.set(generation, StartupResume::Satisfied);
}

/// Resume at the checkpoint because the player DIED — the placement domain's
/// leg of the reset horizon.
///
/// `RoomReplayRequested` is NOT that road — its own consumer's doc says so in as many words: it
/// resets feature state in place, never sweeps `RoomScopedEntity`, and never re-runs authored
/// construction. Driving it and asserting "the room came back" is measuring a road you did not
/// take.
///
/// so a death is a checkpoint RESUME, and it records the same description
/// [`restore_checkpoint_on_session_start`] records — a body, a destination, an
/// arrival. That the two triggers reach one operation is the point: a session
/// opening at a checkpoint and a death returning to one are the same question
/// asked twice.
///
/// with no checkpoint recorded, it rebuilds the ACTIVE room at its authored
/// spawn. That is the empty-baseline case rather than a missing one: a game
/// with no checkpoints restores every authored occurrence to where its record
/// puts it.
///
/// ⭐ A NEW GAME IS THE SAME OPERATION WITH A DIFFERENT DESTINATION. It goes to
/// the start room's spawn, pins the fresh baseline (no occurrences, no custody,
/// no mints, the starter bag) instead of the checkpoint's, and is marked
/// `fresh`, so the commit also runs each domain's fresh-run reducer. Because it
/// is this operation, the room is rebuilt on the confirmed-frame commit and not
/// on a speculative frame, which a rewind cannot undo.
pub fn resume_at_checkpoint_on_reset(
    mut resets: ambition_platformer2d_core::replay_messages::ReplayMessageReader<
        ambition_platformer2d_shared_tangle::lifecycle::ResetToCheckpoint,
    >,
    // A New Game, and one participant's recovery.
    // `members`: who is in the session; absent in a narrow fixture.
    (mut new_games, mut recoveries, members): (
        ambition_platformer2d_core::replay_messages::ReplayMessageReader<crate::reset::NewGameRequested>,
        ambition_platformer2d_core::replay_messages::ReplayMessageReader<RecoverAtCheckpoint>,
        Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<crate::participants::SessionParticipants>>,
    ),
    mut outstanding: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<OutstandingCheckpointRequest,
    >,
    save: Res<ambition_persistence::save::AmbitionGameSave>,
    // The subject's own live room (OW1 Cut A). The sole live room was read,
    // so while two rooms were live a death was owed and never served.
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    mut pending: ResMut<crate::lifecycle_commit::PendingLifecycleCommit>,
    boundary: Option<Res<ambition_platformer2d_core::ConfirmedFrameBoundary>>,
    subjects: Query<
        (
            bevy::prelude::Entity,
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
            Option<&ambition_characters::control::DrivingParticipant>,
        ),
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
    // A recovering participant's body: the player body its slot drives.
    seat_subjects: Query<
        (
            bevy::prelude::Entity,
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
            &ambition_characters::control::DrivingParticipant,
        ),
        bevy::prelude::With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
    >,
    // Every driven body, to find the rooms other participants hold (Q151).
    // One out of play is not holding anything: when nobody is in play the
    // death is a full-party wipe and the restore spares nothing.
    participants: Query<(
        bevy::prelude::Entity,
        &ambition_characters::control::DrivingParticipant,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        Has<ambition_combat::death_rules::OutOfPlay>,
    )>,
    mut accepted: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<AcceptedCheckpointRestore,
    >,
    mut operations: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<SessionCheckpointOperations,
    >,
    // The answer of a request that is refused before it is an operation.
    mut outcomes: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<SessionCheckpointOutcomes,
    >,
    // WHOSE operation. Absent only in an explicit standalone profile, which has
    // one declared lifetime and cannot retain operations across destruction.
    scope: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>>,
    // The lifecycle and fact baselines, read ONCE on acceptance. `Option`
    // because a composition can install the session offer without them. Each
    // other domain pins its own inputs in the step that follows
    // ([`pin_the_accepted_restore`]).
    baselines: (
        Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_shared_tangle::lifecycle::OccurrenceBaseline,
            >,
        >,
        Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_shared_tangle::lifecycle::CustodyBaseline,
            >,
        >,
        Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline>>,
        // The flags and quest steps of the checkpoint (Q164).
        Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<crate::fact_horizon::FactsBaseline>>,
    ),
) {
    // ⭐ THE CHANNEL IS DRAINED EVERY FRAME AND THE REQUEST IS REMEMBERED, which
    // are two different things and used to be one. Draining alone meant a reset
    // arriving on a frame that could not describe the operation — no room set,
    // no constructed body, a slot somebody else owned — was simply GONE, and
    // with it every consequence the domains would have applied. Repeated
    // requests coalesce into this one outstanding bit, which is what makes
    // "there is at most one outstanding checkpoint request per session" true
    // rather than aspirational.
    if resets.read().count() > 0 {
        outstanding.ask(RestoreTo::LastCheckpoint);
    }
    if new_games.read().count() > 0 {
        outstanding.ask(RestoreTo::NewGame);
    }
    for recovery in recoveries.read() {
        outstanding.ask(RestoreTo::Recover(recovery.0));
    }
    let Some(restore_to) = outstanding.0 else {
        return;
    };
    let Some(room_set) = rooms.as_ref() else {
        return;
    };
    // the subject is resolved BEFORE anything is recorded: a transition names the body it
    // moves, and a session whose avatar has not been built cannot describe one.
    let seat = match restore_to {
        RestoreTo::Recover(slot) => {
            // Not built yet: owed until the body is there. A participant that
            // left has nothing to recover, and must not hold the others back.
            let Some((body, id, stamp, root, driver)) = seat_subjects.iter().find(|(.., driver)| driver.0 == slot) else {
                if members.is_some_and(|members| !members.contains(slot)) {
                    outstanding.spend();
                }
                return;
            };
            Some((body, id, stamp, root, Some(driver)))
        }
        _ => None,
    };
    let (subject_body, sim_id, stamp, root, driver) = match seat.map_or_else(|| subjects.single(), Ok) {
        Ok(subject) => subject,
        // The avatar is not built: the request stays owed until it is.
        Err(bevy::ecs::query::QuerySingleError::NoEntities(_)) => return,
        // ⛔ TWO PRIMARY BODIES ARE NOT A WAIT. No frame of play makes them
        // one, so a request that stayed owed here was owed for ever, with no
        // operation and no outcome (measured 2026-10-05: 300 frames). The
        // request is refused: it gets a key and its one outcome, and it is
        // spent. No lifecycle slot is taken and nothing is pinned. The cause
        // is simulation state, so each peer refuses on the same frame and the
        // operation counters agree.
        Err(bevy::ecs::query::QuerySingleError::MultipleEntities(_)) => {
            let Some(key) = operations.admit(scope.as_ref().and_then(|scope| scope.current())) else {
                bevy::log::error!(
                    target: "ambition_platformer2d::session",
                    "the checkpoint operation sequence is exhausted; a restore that \
                     names no subject cannot be refused by name and stays owed",
                );
                return;
            };
            outstanding.spend();
            outcomes.publish(CheckpointRestoreOutcome::Cancelled {
                key,
                reason: RestoreCancellation::AmbiguousSubject,
            });
            bevy::log::error!(
                target: "ambition_platformer2d::session",
                "checkpoint restore {key:?} is refused: the session has {} primary \
                 bodies, so the restore names no subject; the live world is unchanged",
                subjects.iter().count(),
            );
            return;
        }
    };
    let subject = ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(sim_id.clone(), ambition_platformer2d_shared_tangle::lifecycle::live_room_of(stamp, root),
    );
    let subject_body = Some(subject_body);
    // The dying participant: the one who drives the primary body, or, while
    // that participant possesses another body, the seat the primary body is
    // the home of.
    let dying = Some(driver.map_or(ambition_characters::control::PlayerSlot::PRIMARY, |driver| driver.0,
    ));
    // The room the subject is in; an unstamped subject is in the sole live room.
    let Some(definition) = room_set.definition_named(subject.room) else {
        return;
    };
    let active = room_set.rooms().spec(definition);
    let (target_room, arrival) = match save.data().checkpoint() {
        _ if restore_to == RestoreTo::NewGame => {
            let start = &room_set.rooms().rooms()[room_set.rooms().start()];
            (start.id.clone(), crate::lifecycle_commit::RoomArrival::Pose {
                at: start.world.spawn, material: ae::frame::BodyMaterial::IDENTITY,
            })
        }
        // Not fatal: fall through to rebuilding where the player actually is.
        Some(checkpoint) if room_set.rooms().resolve(&checkpoint.room_id).is_ok() =>
        {
            (
                checkpoint.room_id.clone(),
                crate::lifecycle_commit::RoomArrival::Pose {
                    at: ae::Vec2::new(checkpoint.x as f32, checkpoint.y as f32),
                    material: checkpoint.material.material(),
                },
            )
        }
        _ => (active.id.clone(), crate::lifecycle_commit::RoomArrival::At(active.world.spawn)),
    };
    // ⚠ Same rule as the session-start resume above: nothing has been mutated,
    // so a refused slot simply means another lifecycle operation is already
    // taking the world somewhere.
    //
    // ⭐ AND THIS IS THE REPLAY'S ADMISSION ON THE DEATH ROAD. `ResetToCheckpoint`
    // is the death/retry horizon; the room rebuild it schedules IS the replay,
    // so announcing it here is what lets the death's consequences run — and
    // stops the death asking for two lifecycle operations that then fight over
    // one slot.
    // ⛔ BEFORE THE SLOT IS TAKEN. An operation this session cannot NAME must not
    // acquire the lifecycle slot: the room would be rebuilt as an ordinary
    // crossing with no pinned continuity and no domain restore, and the request
    // would be spent. Leaving `outstanding` set keeps it owed instead.
    if !operations.can_admit() {
        bevy::log::error!(
            target: "ambition_platformer2d::session",
            "the checkpoint operation sequence is exhausted; this session can \
             admit no further restores and the request stays owed",
        );
        return;
    }
    let frame = boundary.map_or(0, |boundary| boundary.current);
    // Built once and kept: the accepted operation NAMES the intent it owns, so
    // a later preparation can tell this reconstruction from an ordinary door.
    let intent = crate::lifecycle_commit::LifecycleIntent::Transition(
        crate::lifecycle_commit::RoomTransitionIntent {
            disposition: crate::lifecycle_commit::RoomTransitionDisposition::RebuildSource,
            source_zone: None,
                initiator: crate::lifecycle_commit::RoomBodyTransfer {
                    requirement: crate::lifecycle_commit::BodyTransferRequirement::Present,
                    subject: subject.clone(),
                    arrival,
                    // A recovery is that participant's alone: only its view is covered.
                    participant: match restore_to {
                        RestoreTo::Recover(slot) => Some(slot),
                        _ => None,
                    },
                },
                companions: Vec::new(),
            target_room,
            // A death is not a walk off the side of a room.
            edge_exit: false,
            // silent on purpose: nobody opened a door.
            zone_sfx: None,
        },
    );
    let Some(key) = pending.record_restore(
        frame, intent.clone(), &mut operations, scope.and_then(|scope| scope.current()),
    ) else {
        return;
    };
    outstanding.spend();
    let (occurrences, custody, minted, facts_baseline) = baselines;
    let fresh = restore_to == RestoreTo::NewGame;
    // ⭐ A DEATH IS LOCAL TO ITS PARTICIPANT AND ROOM (Q151). The rooms other
    // participants hold keep what was won in them since the checkpoint. A New
    // Game restarts the whole session, so it spares nothing. The subject's own
    // room is never spared, also when another participant shares it: the
    // restore rebuilds it.
    let spared: Vec<_> = if fresh {
        Vec::new()
    } else {
        participants
            .iter()
            .filter(|(.., out_of_play)| !out_of_play)
            .filter_map(|(_, _, stamp, root, _)| {
                ambition_platformer2d_shared_tangle::lifecycle::live_room_of(stamp, root)
            })
            .filter(|room| Some(*room) != subject.room)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    };
    // And what the other participants won, also in a room that is no longer
    // live. The dying participant is the one who drives the subject.
    let spared_participants: Vec<_> = if fresh {
        Vec::new()
    } else {
        participants
            .iter()
            .filter(|(.., out_of_play)| !out_of_play)
            .filter(|(body, ..)| Some(*body) != subject_body)
            .map(|(_, driver, ..)| driver.0)
            .filter(|seat| Some(*seat) != dying)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    };
    let spared_participants_are_none = spared_participants.is_empty();
    // The lifecycle half. A New Game pins the fresh baseline in the same shape
    // as a checkpoint's, and a composition with no lifecycle horizon pins
    // `None`: absent is not empty. The domains pin their halves in the step
    // that follows, where the item domain also corrects these rows for the
    // objects a spared room keeps.
    let lifecycle = pin_lifecycle_inputs(occurrences, custody, minted).map(|mut inputs| {
        if fresh {
            inputs.occurrences = Default::default();
            inputs.custody = Default::default();
            if inputs.minted.is_some() {
                inputs.minted = Some(Default::default());
            }
        } else {
            // The rooms this restore keeps, so the custody restore resolves a
            // custodian that stood in one of them there, and no other there.
            inputs.spared = spared.clone();
        }
        inputs
    });
    let replay = ambition_combat::events::RoomReplayAdmitted::because(if fresh {
            // A new game is a deliberate restart, so the player's placed gun
            // portals go with the run.
            ambition_combat::RoomResetReason::Manual
        } else {
            // A checkpoint resume is the DEATH/RETRY horizon by contract, so
            // its policy is a death's: the player's placed gun portals
            // survive, where a deliberate retry clears them.
            ambition_combat::RoomResetReason::PlayerDeath
        })
        .for_subject(subject.clone())
        .to_the_checkpoint()
        .sparing(spared)
        .sparing_participants(spared_participants);
    // The facts go back with a death that spares nobody: alone, or the last
    // of the party. A co-op death keeps the shared facts (Q151, Q164).
    let facts = (!fresh && spared_participants_are_none)
        .then(|| facts_baseline.as_ref().and_then(|baseline| baseline.remembered().cloned()))
        .flatten()
        .map(crate::fact_horizon::FactCheckpointRestoreInputs);
    accepted.accept_unpinned(AcceptedRestore {
        key,
        frame,
        intent,
        lifecycle,
        domains: Default::default(),
        facts,
        fresh,
        replay: Some(replay),
    });
}

/// Inputs pinned to one admitted checkpoint restore operation.
///
/// Both preparation and commit read these values, not a mutable live
/// ledger. Holding them does not authorize a restore; only the lifecycle
/// commit executor can apply the operation.
#[derive(bevy::prelude::Component, Default, Clone, Debug, PartialEq)]
pub struct AcceptedCheckpointRestore {
    operation: Option<AcceptedRestore>,
    /// The operation was accepted and its domains have not pinned their
    /// halves yet. True only between the acceptance and the pin step that
    /// follows it on the same tick.
    pins_owed: bool,
}

/// Identity of one admitted checkpoint restore within a session.
///
/// A scoped sequence distinguishes identical restore intents. The
/// sequence does not reset on room rebase; stale operations must never
/// become valid by reusing their integer key. The key is host-local.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CheckpointOperationKey {
    /// The session that owns the operation. `None` only in an explicit
    /// standalone profile with no `ActiveSessionScope`, which has one declared
    /// lifetime and cannot retain operations across destruction.
    ///
    /// ⛔ AN ABSENT SCOPE IS NOT A WILDCARD. Two keys with `None` match only each
    /// other, never a scoped one.
    ///
    /// ⛔⛤ LOCAL ONLY. It decides stale-operation rejection and is restored by a
    /// rewind; it is deliberately absent from
    /// [`CheckpointOperationKey::write_peer_stable_into`], which explains why.
    pub scope: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId>,
    /// Advances only when the lifecycle slot ADMITS a restore.
    pub sequence: u64,
}

impl CheckpointOperationKey {
    /// The ONE peer projection of this key, reused by every value that stores it.
    ///
    /// ⛔⛔ IT EXISTS BECAUSE THERE WERE THREE. Two callers folded an optional
    /// scope as `scope.0 | 1 << 63` while a third wrote an explicit presence tag
    /// and the full `u64`, so the same key projected differently depending on
    /// which resource held it — and the bit-or spelling silently collides a
    /// scope whose top bit is set with the absent case. One routine, so a key
    /// cannot hash differently depending on which resource is holding it.
    ///
    /// ⛔⛤ **THE SCOPE'S VALUE IS NOT WRITTEN, AND THAT IS THE POINT.** A
    /// `SessionScopeId` counts THIS App's session activations. Two peers in one
    /// agreed session hold different ones by construction, so writing it put a
    /// guaranteed disagreement into the checksum four resources compare — the
    /// campaign's ID-PEER defect, found by review after the standing guard had
    /// twice reported clean.
    ///
    /// ⭐ THE SEQUENCE IS WHAT A PEER CAN AGREE ABOUT. It advances only when the
    /// lifecycle slot ADMITS a restore, and admission is simulated, so two
    /// timelines that admitted the same operations are on the same number.
    ///
    /// ⚠ THE PRESENCE TAG STAYS. Whether a scope owns the operation is a
    /// composition fact — a standalone profile has no `ActiveSessionScope` and a
    /// session profile always does — not a count, so peers agree on it; and
    /// dropping it would make a scoped key and a standalone one with the same
    /// sequence compare equal.
    ///
    /// ⚠ THE SCOPE ITSELF IS UNAFFECTED. It still decides stale-operation
    /// rejection through `PartialEq`, and the whole value still round-trips: all
    /// four carriers are registered `rollback_resource_clone_checksum`, so the
    /// SNAPSHOT is a `Clone` of the struct and never goes through here.
    pub fn write_peer_stable_into(&self, bytes: &mut Vec<u8>) {
        use ambition_platformer2d_core::snapshot::{put_u8, put_u64};
        put_u8(bytes, u8::from(self.scope.is_some()));
        put_u64(bytes, self.sequence);
    }
}

/// The session's admitted-operation counter.
///
/// ⭐ SEPARATE FROM THE ACCEPTED VALUE because it must survive the accepted
/// value's retirement: the next operation's key has to differ from the last
/// one's, and the last one is gone by then.
#[derive(bevy::prelude::Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionCheckpointOperations {
    next_sequence: u64,
}

impl SessionCheckpointOperations {
    /// Whether this session can still name another operation.
    /// An exhausted counter must leave the restore request owed.
    pub fn can_admit(&self) -> bool {
        self.next_sequence != u64::MAX
    }

    /// A counter with no capacity left, for the test that exercises refusal.
    ///
    /// ⚠ A CONSTRUCTOR RATHER THAN A PUBLIC FIELD: the sequence is minted in one
    /// place and this must not become a second way to choose one.
    #[cfg(test)]
    pub(crate) fn exhausted_for_test() -> Self {
        Self {
            next_sequence: u64::MAX,
        }
    }

    /// Mint a key for an accepted operation. Refused requests must not spend
    /// a sequence. Overflow refuses admission and never reuses an old key.
    pub fn admit(
        &mut self,
        scope: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId>,
    ) -> Option<CheckpointOperationKey> {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.checked_add(1)?;
        Some(CheckpointOperationKey { scope, sequence })
    }

    /// ⭐ THE VALUE, not its presence. A rewind that brought back a different
    /// count would mint a key another timeline had already spent.
    pub fn checksum(&self) -> u64 {
        self.next_sequence ^ 0x51ed_2701_a37f_9b13
    }
}

/// Pin the lifecycle half of a restore from the live baselines.
///
/// ⛔ BOTH OR NEITHER. `LifecycleCheckpointHorizonPlugin` requires the two
/// baselines on the session root together, so one without the other is a
/// composition error. It pins
/// `None` and logs it, and does not fill the missing half with an empty one.
/// The mint recipes are a third baseline, present where an item domain
/// captures them.
fn pin_lifecycle_inputs(
    occurrences: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_shared_tangle::lifecycle::OccurrenceBaseline,
        >,
    >,
    custody: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_shared_tangle::lifecycle::CustodyBaseline,
        >,
    >,
    minted: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline>>,
) -> Option<ambition_platformer2d_shared_tangle::lifecycle::CheckpointRestoreInputs> {
    if occurrences.is_some() != custody.is_some() {
        bevy::log::error!(
            target: "ambition_platformer2d::session",
            "a composition installs one lifecycle baseline without the other; \
             this restore pins no lifecycle inputs",
        );
    }
    occurrences.zip(custody).map(|(occurrences, custody)| {
        ambition_platformer2d_shared_tangle::lifecycle::CheckpointRestoreInputs {
            occurrences: (**occurrences).clone(),
            custody: (**custody).clone(),
            spared: Vec::new(),
            minted: minted.map(|minted| ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline::clone(&minted)),
        }
    })
}

/// One accepted restore and the reconstruction inputs it was accepted with.
#[derive(Clone, Debug, PartialEq)]
pub struct AcceptedRestore {
    /// WHICH operation this is. Every later stage names it: the commit that
    /// applies it, the verification that checks it, and the one terminal outcome
    /// published for it.
    pub key: CheckpointOperationKey,
    /// The sim frame the admission happened on.
    pub frame: i32,
    /// The room intent pinned with this restore admission.
    pub intent: crate::lifecycle_commit::LifecycleIntent,
    /// The lifecycle domain's half: the occurrence population this operation
    /// reconstructs and the custody relation it restores, as they stood when the
    /// slot accepted it. `None` in a composition with no lifecycle horizon.
    ///
    /// ⛔ ABSENT IS NOT EMPTY. An empty baseline says "nothing ever occurred and
    /// nobody holds anything": the custody restore would take every carried
    /// object from its holder, and room preparation would build from that
    /// ledger instead of the live one. A composition that does not take part
    /// pins `None`, as the item half does.
    pub lifecycle: Option<ambition_platformer2d_shared_tangle::lifecycle::CheckpointRestoreInputs>,
    /// Each other domain's half, pinned by the domain in
    /// `lifecycle::CheckpointDomainPin` ([`pin_the_accepted_restore`]): the
    /// item domain's mints and quantities are one. A domain that is not
    /// installed pins nothing, which is "not participating" and not "erase
    /// the bag".
    pub domains: ambition_platformer2d_shared_tangle::lifecycle::PinnedDomainInputs,
    /// The world facts' half (Q164): the flags and quest steps of the
    /// checkpoint. `None` when the restore spares a participant (a shared fact
    /// is not rolled back behind a survivor), for a New Game (its wipe is the
    /// fresh-run reducer's), and where no baseline was taken.
    pub facts: Option<crate::fact_horizon::FactCheckpointRestoreInputs>,
    /// This restore begins a new run: the commit also runs each domain's
    /// fresh-run reducer, and the pinned values become the checkpoint.
    pub fresh: bool,
    /// The replay this restore is, as the admission resolved it: its reason,
    /// its subject, and who it spares. Its consequences run when the room's
    /// publication is accepted (`ambition_combat::events::RestoreConsequences`),
    /// and the room is built from the facts they will leave
    /// ([`prospective_commit_fates`]). `None` for a restore with no replay (the
    /// session-start restore).
    ///
    /// ⛔⛔ PINNED, NOT WRITTEN. The admission wrote it as a message until
    /// 2026-10-05, and a restore that was then cancelled had already returned
    /// the subject to spawn and undefeated the boss in the save.
    pub replay: Option<ambition_combat::events::RoomReplayAdmitted>,
}

impl AcceptedCheckpointRestore {
    /// The accepted operation, if one is outstanding.
    pub fn accepted(&self) -> Option<&AcceptedRestore> {
        self.operation.as_ref()
    }

    /// The pinned inputs for exactly this operation.
    ///
    /// ⭐ WHAT EVERY STAGE AFTER THE TRANSACTION OPENS ASKS. A key names one
    /// admission in one session; nothing can be produced that resembles it.
    pub fn inputs_for_key(&self, key: CheckpointOperationKey) -> Option<&AcceptedRestore> {
        self.operation.as_ref().filter(|accepted| accepted.key == key)
    }

    /// Accept an operation whose pins are complete. Called only by the
    /// session coordinator, with an `Admission` in hand, and by a fixture
    /// that states the pins itself.
    pub fn accept(&mut self, accepted: AcceptedRestore) {
        self.operation = Some(accepted);
        self.pins_owed = false;
    }

    /// Accept an operation whose domains pin their halves next, on this
    /// tick ([`pin_the_accepted_restore`]).
    pub fn accept_unpinned(&mut self, accepted: AcceptedRestore) {
        self.operation = Some(accepted);
        self.pins_owed = true;
    }

    /// Whether the accepted operation still owes its domains' pins.
    pub fn owes_pins(&self) -> bool {
        self.pins_owed && self.operation.is_some()
    }

    /// Store what the pin step pinned for the operation `key`.
    fn pinned(
        &mut self,
        key: CheckpointOperationKey,
        lifecycle: Option<ambition_platformer2d_shared_tangle::lifecycle::CheckpointRestoreInputs>,
        domains: ambition_platformer2d_shared_tangle::lifecycle::PinnedDomainInputs,
    ) {
        if let Some(operation) = self.operation.as_mut().filter(|operation| operation.key == key) {
            operation.lifecycle = lifecycle;
            operation.domains = domains;
            self.pins_owed = false;
        }
    }

    /// Retire the operation once its lifecycle intent has left the slot.
    pub fn retire(&mut self) -> Option<AcceptedRestore> {
        self.pins_owed = false;
        self.operation.take()
    }

    /// This slot's rollback projection: the operation's own checksum, or the
    /// empty slot's zero.
    pub fn checksum(&self) -> u64 {
        // ⛔ ONE PROJECTION, AND THE SLOT DOES NOT OWN IT. The value belongs to
        // the operation, so `AcceptedRestore` computes it and this states only
        // what an EMPTY slot hashes to. A second copy here is how the abandoned
        // note and the rollback snapshot would come to disagree about whether two
        // operations are the same one.
        self.operation
            .as_ref()
            .map_or(0, AcceptedRestore::checksum)
    }
}

impl AcceptedRestore {
    /// Compare all inputs pinned for this restore. Local scope values do not
    /// take part. The abandoned-operation record uses the same projection.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_i32, put_u8, put_u64};
        let AcceptedRestore {
            key,
            frame,
            intent,
            lifecycle,
            domains,
            facts,
            fresh,
            replay,
        } = self;
        let mut bytes = Vec::new();
        // ⚠ THE KEY OWNS WHAT OF ITSELF A PEER COMPARES — the sequence and
        // whether a scope owns it, never the scope's per-App value.
        key.write_peer_stable_into(&mut bytes);
        put_i32(&mut bytes, *frame);
        put_u64(&mut bytes, intent.checksum());
        // ⚠ ABSENT AND EMPTY ARE DIFFERENT ANSWERS, for both halves. "No
        // baseline installed" is a composition without that domain; "installed
        // and empty" is a checkpoint that saw nothing. Folding them together
        // would let a peer with no domain agree with one that has an empty
        // baseline.
        match lifecycle {
            None => put_u8(&mut bytes, 0),
            Some(lifecycle) => {
                put_u8(&mut bytes, 1);
                put_u64(&mut bytes, lifecycle.occurrences.checksum());
                put_u64(&mut bytes, lifecycle.custody.checksum());
                match &lifecycle.minted {
                    None => put_u8(&mut bytes, 0),
                    Some(minted) => {
                        put_u8(&mut bytes, 1);
                        put_u64(&mut bytes, minted.checksum());
                    }
                }
            }
        }
        put_u64(&mut bytes, domains.checksum());
        match facts {
            None => put_u8(&mut bytes, 0),
            Some(facts) => {
                put_u8(&mut bytes, 1);
                put_u64(&mut bytes, facts.0.checksum());
            }
        }
        put_u8(&mut bytes, u8::from(*fresh));
        match replay {
            None => put_u8(&mut bytes, 0),
            Some(replay) => {
                let ambition_combat::events::RoomReplayAdmitted {
                    reason,
                    subject,
                    refight,
                    to_checkpoint,
                    spared,
                    spared_participants,
                } = replay;
                put_u8(&mut bytes, 1);
                put_u8(&mut bytes, match reason {
                    ambition_combat::RoomResetReason::PlayerDeath => 0,
                    ambition_combat::RoomResetReason::Manual => 1,
                },
                );
                match subject {
                    None => put_u8(&mut bytes, 0),
                    Some(subject) => {
                        put_u8(&mut bytes, 1);
                        bytes.extend_from_slice(subject.sim_id.as_str().as_bytes());
                        put_u8(&mut bytes, 0);
                        put_i32(&mut bytes, subject.room.map_or(-1, |room| room.ordinal() as i32),
                        );
                    }
                }
                put_u8(&mut bytes, u8::from(*refight));
                put_u8(&mut bytes, u8::from(*to_checkpoint));
                put_u64(&mut bytes, spared.len() as u64);
                for room in spared {
                    put_i32(&mut bytes, room.ordinal() as i32);
                }
                put_u64(&mut bytes, spared_participants.len() as u64);
                for slot in spared_participants {
                    put_u8(&mut bytes, slot.0);
                }
            }
        }
        checksum_bytes(&bytes)
    }
}

/// The facts the room of checkpoint restore `key` is built from: the facts at
/// the commit, as the restore's consequences will leave them.
///
/// ⛔⛔ THE CONSEQUENCES HAVE NOT RUN WHEN THE ROOM IS BUILT. They run when the
/// publication is accepted, after the room was built and checked
/// (`ambition_combat::events::RestoreConsequences`), so that a restore that
/// ends without a commit changes nothing. Read off the live world, the room
/// would be built with the boss the restore takes back still defeated, and
/// with the timers of the replayed room still running. So each consequence
/// that construction reads is applied to COPIES, by the domain that owns it
/// (`ambition_platformer2d_construction::CommitFactSource`, asked for
/// `CommitMoment::AfterTheRestore`). The session's own part is the flags and
/// quest steps the restore puts back, and it goes first: a restore that pins
/// them spares nobody, so a retraction that follows returns its records to
/// the same checkpoint.
///
/// A restore that begins a new run (`AcceptedRestore::fresh`, a New Game) has
/// a larger consequence that construction reads: the fresh-run reducers wipe
/// the save and each domain forgets its records (`reset::begin_fresh_run`,
/// `CommitMoment::AfterAFreshRun`). They run after the start room is built
/// too. So the room of a fresh run is built from the save a fresh run begins
/// with (`reset::fresh_run_save`). Built from the live save, the first New
/// Game left each recorded death in the start room (a killed person stayed
/// dead) and only the second New Game, on the save the first had wiped,
/// brought them back.
///
/// The live world is not changed. With no replay pinned, these are the facts
/// at the commit.
pub fn prospective_commit_fates(
    world: &bevy::prelude::World,
    key: CheckpointOperationKey,
) -> ambition_platformer2d_construction::PersistedFates {
    use ambition_platformer2d_construction::{CommitMoment, PersistedFates};
    let accepted = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<AcceptedCheckpointRestore,
    >(world)
        .and_then(|accepted| accepted.inputs_for_key(key));
    if accepted.is_some_and(|accepted| accepted.fresh) {
        return PersistedFates::saved_in(world)
            .with_save_edited(|save| *save = crate::reset::fresh_run_save())
            .as_of(world, CommitMoment::AfterAFreshRun);
    }
    let Some(replay) = accepted.and_then(|accepted| accepted.replay.as_ref()) else {
        return PersistedFates::of_world(world);
    };
    let restored_facts = accepted.and_then(|accepted| accepted.facts.as_ref());
    PersistedFates::saved_in(world)
        .with_save_edited(|save| {
            if let Some(restored) = restored_facts {
                restored.0.restore_into(save);
            }
        })
        .as_of(world, CommitMoment::AfterTheRestore(replay))
}

/// Whether an operation accepted on this tick still owes its domains' pins.
pub fn a_restore_awaits_its_pins(
    accepted: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<AcceptedCheckpointRestore>>,
) -> bool {
    accepted.is_some_and(|accepted| accepted.owes_pins())
}

/// The pin step of the restore accepted on this tick: each domain pins its
/// own inputs (`lifecycle::CheckpointDomainPin`), reading live state ONCE,
/// now. The session names none of them.
///
/// It follows the acceptance on the same tick, so no tick ends with an
/// operation that owes its pins. The domains may correct the lifecycle inputs
/// the acceptance pinned (`RestoreUnderPin::lifecycle`); what they leave is
/// what the operation holds.
pub fn pin_the_accepted_restore(world: &mut bevy::prelude::World) {
    use ambition_platformer2d_shared_tangle::lifecycle::{
        CheckpointDomainPin, RestoreUnderPin, session_world_component, session_world_component_mut,
    };
    let Some(operation) = session_world_component::<AcceptedCheckpointRestore>(world)
        .filter(|accepted| accepted.owes_pins())
        .and_then(|accepted| accepted.accepted())
    else {
        return;
    };
    let (key, replay) = (operation.key, operation.replay.clone());
    world.insert_resource(RestoreUnderPin::new(operation.fresh, operation.lifecycle.clone()));
    if let Some(replay) = replay {
        world.insert_resource(ambition_combat::events::ReplayUnderPin(replay));
    }
    // The schedule exists only where a domain pins something.
    let _ = world.try_run_schedule(CheckpointDomainPin);
    // ⛔ REMOVED ON EVERY PATH: a pin context left installed lets anything
    // that later runs that schedule pin against a restore that is over.
    world.remove_resource::<ambition_combat::events::ReplayUnderPin>();
    let Some((lifecycle, domains)) = world.remove_resource::<RestoreUnderPin>().map(RestoreUnderPin::into_pins) else {
        return;
    };
    if let Some(mut accepted) = session_world_component_mut::<AcceptedCheckpointRestore>(world) {
        accepted.pinned(key, lifecycle, domains);
    }
}

/// Run the consequences of checkpoint restore `key`, now that the publication
/// of its room was accepted and before the room it replaces is retired. Called
/// by the publication (`verify_and_publish`), on both hosts.
///
/// The pinned replay is the one replay the consequence systems read
/// ([`ambition_combat::events::AdmittedReplays`]); it is removed again on
/// every path.
pub fn run_restore_consequences(world: &mut bevy::prelude::World, key: CheckpointOperationKey) {
    let Some(replay) = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<AcceptedCheckpointRestore,
    >(world)
        .and_then(|accepted| accepted.inputs_for_key(key))
        .and_then(|accepted| accepted.replay.clone())
    else {
        return;
    };
    world.insert_resource(ambition_combat::events::CommittedRestoreReplay(replay));
    let _ = world.try_run_schedule(ambition_combat::events::RestoreConsequences);
    world.remove_resource::<ambition_combat::events::CommittedRestoreReplay>();
}

/// Retire an accepted restore once its intent has left the lifecycle slot.
///
/// ⛔ THE SLOT IS THE AUTHORITY ON WHETHER THE OPERATION IS STILL LIVE. The
/// commit takes the intent; a retraction removes it. Either way the accepted
/// inputs have no operation left to describe, and holding them would let a
/// later unrelated transition match a stale intent by value.
pub fn retire_accepted_checkpoint_restore(
    mut accepted: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<AcceptedCheckpointRestore,
    >,
    pending: Res<crate::lifecycle_commit::PendingLifecycleCommit>,
    mut outcomes: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<SessionCheckpointOutcomes,
    >,
) {
    let still_pending = accepted.accepted().is_some_and(|accepted| {
        pending
            .peek()
            .is_some_and(|pending| pending.checkpoint_operation == Some(accepted.key)
                && pending.frame == accepted.frame && pending.kind == accepted.intent)
    });
    if accepted.accepted().is_some() && !still_pending {
        // ⛔⛔ ONE OPERATION, ONE TERMINAL OUTCOME, ON EVERY ROAD. The commit
        // and a failed preparation retire the operation with their outcome. Any
        // other road that takes the intent (a refused publication, a subject
        // that is gone or cannot transit, a retraction) arrives here with the
        // operation unanswered, and until 2026-10-05 it was retired with no
        // outcome (review 2026-10-05, P1). Each of those roads ran none of the
        // restore's consequences, so the live world is as it was.
        if let Some(operation) = accepted.retire() {
            if outcomes.outcome_for(operation.key).is_none() {
                outcomes.publish(CheckpointRestoreOutcome::Cancelled {
                    key: operation.key,
                    reason: RestoreCancellation::NotCommitted,
                });
                bevy::log::warn!(
                    target: "ambition_platformer2d::session",
                    "checkpoint restore {:?} ended without a commit; the live world \
                     is unchanged",
                    operation.key,
                );
            }
        }
    }
}

/// Where an owed restore goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreTo {
    /// The last committed checkpoint: a death, a retry, a save load.
    LastCheckpoint,
    /// The fresh baseline at the start room: a New Game.
    NewGame,
    /// The last committed checkpoint for one participant that fell alone in
    /// its room while another plays (COOP-RECOVERY): its room goes back and is
    /// its subject; every other participant's room and wins are spared.
    Recover(ambition_characters::control::PlayerSlot),
}

/// Ask for one participant's local recovery ([`RestoreTo::Recover`]).
#[derive(bevy::prelude::Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoverAtCheckpoint(pub ambition_characters::control::PlayerSlot);

/// A checkpoint restore that has been ASKED FOR and not yet admitted.
///
/// ⭐ ONE VALUE, AND IT IS ENOUGH. It says whether the session is still owed a
/// restore, which destination it is owed, and, for one participant's
/// recovery, whose. Repeated requests coalesce into it: a New Game outranks a
/// checkpoint, and a checkpoint (a wipe) outranks a recovery and answers every
/// one that waits. A second participant's recovery waits for the first's: with
/// three or four participants, two can fall alone while another plays.
///
/// ⛔⛔ IT IS ROLLBACK STATE. It outlives its frame by construction — that is its
/// whole job — so a rewind past the frame the request arrived on must take the
/// request with it, or one timeline restores a checkpoint the other never asked
/// for.
#[derive(bevy::prelude::Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutstandingCheckpointRequest(pub Option<RestoreTo>, WaitingRecoveries);

/// The seats whose recovery waits behind the one that is owed now, a bit for
/// each.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
struct WaitingRecoveries(u32);

impl WaitingRecoveries {
    fn add(&mut self, slot: ambition_characters::control::PlayerSlot) {
        self.0 |= 1u32.checked_shl(u32::from(slot.0)).unwrap_or(0);
    }

    fn take_next(&mut self) -> Option<ambition_characters::control::PlayerSlot> {
        let next = (self.0 != 0).then(|| self.0.trailing_zeros() as u8)?;
        self.0 &= self.0 - 1;
        Some(ambition_characters::control::PlayerSlot(next))
    }
}

impl OutstandingCheckpointRequest {
    /// The owed request was admitted, or cannot be served: the next recovery
    /// that waits is owed.
    pub fn spend(&mut self) {
        self.0 = self.1.take_next().map(RestoreTo::Recover);
    }

    /// Record a request. A New Game outranks a checkpoint.
    pub fn ask(&mut self, to: RestoreTo) {
        if let (Some(RestoreTo::Recover(owed)), RestoreTo::Recover(slot)) = (self.0, to) {
            if owed != slot {
                self.1.add(slot);
            }
            return;
        }
        let rank = |to: Option<RestoreTo>| match to {
            None => 0,
            Some(RestoreTo::Recover(_)) => 1,
            Some(RestoreTo::LastCheckpoint) => 2,
            Some(RestoreTo::NewGame) => 3,
        };
        if rank(Some(to)) > rank(self.0) {
            self.0 = Some(to);
            // A wipe or a New Game brings every participant back.
            if !matches!(to, RestoreTo::Recover(_)) {
                self.1 = WaitingRecoveries::default();
            }
        }
    }

    /// ⭐ THE VALUE, not its presence. This resource always exists, so a
    /// presence probe would report a constant and see nothing of the value
    /// that decides whether a rewound timeline is still owed a restore.
    pub fn checksum(&self) -> u64 {
        let owed = match self.0 {
            None => 0,
            Some(RestoreTo::LastCheckpoint) => 1,
            Some(RestoreTo::NewGame) => 2,
            Some(RestoreTo::Recover(slot)) => 3 | (u64::from(slot.0) << 8),
        };
        owed | (u64::from(self.1.0) << 32)
    }
}

/// Run the committed restore's domain application, if this commit is one.
///
/// ⛔⛔ **THIS IS THE ONE ENTRY POINT, AND BOTH HOSTS CALL IT.** The eager host
/// reaches it from an exclusive runner ordered after its room commit; the
/// confirmed host calls it from `commit_confirmed_lifecycle`'s exclusive tail,
/// before the rebase — otherwise its first restore would undo the checkpoint it
/// just restored. They differ in what authorizes the commit, never in what the
/// commit does.
///
/// ⭐ THE INPUTS ARE INSTALLED AND REMOVED HERE, on every path. A reducer that
/// ran with none does nothing, which is what makes an accidental invocation a
/// no-op instead of a restore to an empty baseline. Returns whether it applied.
pub fn apply_committed_checkpoint_restore(
    world: &mut bevy::prelude::World,
    key: CheckpointOperationKey,
) -> bool {
    use ambition_platformer2d_shared_tangle::lifecycle::{
        CheckpointDomainApply, CheckpointRestoreInputs,
    };

    let Some(accepted) = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<AcceptedCheckpointRestore,
    >(world)
        .and_then(|accepted| accepted.inputs_for_key(key))
        .cloned()
    else {
        // The operation this transaction was opened for is no longer the
        // outstanding one — retired, or replaced by a later admission. Applying
        // the CURRENT accepted operation instead would restore a checkpoint this
        // commit is not about.
        return false;
    };

    if let Some(lifecycle) = accepted.lifecycle.clone() {
        world.insert_resource(lifecycle);
    }
    accepted.domains.install(world);
    if let Some(facts) = accepted.facts.clone() {
        world.insert_resource(facts);
    }
    if accepted.fresh {
        world.insert_resource(ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore);
    }
    // The schedule exists only where a domain contributes a reducer; a
    // composition without one has nothing to apply, which is not an error.
    if world.try_run_schedule(CheckpointDomainApply).is_err() {
        bevy::log::warn!(
            target: "ambition_platformer2d::session",
            "a checkpoint restore committed in a composition with no domain-apply \
             schedule; no domain state was restored",
        );
    }
    // ⛔ REMOVED ON EVERY PATH, including the missing-schedule one above. A
    // context left installed is a reducer that can be invoked as an effective
    // restore by anything that later runs that schedule.
    world.remove_resource::<CheckpointRestoreInputs>();
    accepted.domains.uninstall(world);
    world.remove_resource::<crate::fact_horizon::FactCheckpointRestoreInputs>();
    world.remove_resource::<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>();
    // ⭐ THE STRUCTURAL WORK THE CUSTODY RESTORE QUEUED. It materializes
    // occurrences the checkpoint remembers in a hand; a caller that returned
    // before this flush would leave them as queued commands nobody applied, and
    // a test observing "the object came back" would be observing a command
    // buffer. Verification below therefore reads APPLIED state, not a queue.
    world.flush();

    let outcome = match verify_restored_domains(world, &accepted) {
        Ok(()) => CheckpointRestoreOutcome::Committed { key: accepted.key },
        Err(failure) => {
            // ⛔⛔ FAIL-CLOSED, AND WHAT THAT DOES AND DOES NOT PROMISE. The
            // destructive application has already run, so there is no old world
            // to return to and this contract does not pretend otherwise. What it
            // promises is that a world which did not come back correctly does
            // not become a world the player is allowed to act in: gameplay is
            // blocked and the failure names the operation and the domain.
            bevy::log::error!(
                target: "ambition_platformer2d::session",
                "checkpoint restore {:?} failed verification in {}: {}. Gameplay is \
                     blocked; the world was NOT returned to its previous state, which \
                     this contract does not offer",
                accepted.key,
                failure.failure.domain(),
                failure.detail,
            );
            if let Some(mut mode) = world.get_resource_mut::<bevy::prelude::NextState<
                ambition_platformer2d_shared_tangle::schedule::GameMode,
            >>() {
                mode.set(ambition_platformer2d_shared_tangle::schedule::GameMode::Paused);
            }
            // A pause that nobody asked for says why, and says the way out.
            if let Some(mut banners) = world.get_resource_mut::<
                bevy::prelude::Messages<ambition_combat::events::GameplayBannerRequested>,
            >() {
                banners.write(ambition_combat::events::GameplayBannerRequested::new(
                    "The checkpoint did not load correctly. Open the menu to try again or to quit.",
                    30.0,
                ));
            }
            CheckpointRestoreOutcome::Failed {
                key: accepted.key,
                failure: failure.failure,
            }
        }
    };
    // ⛔ EXACTLY ONE TERMINAL OUTCOME PER OPERATION, and the session is its sole
    // writer. `publish` refuses a second one for a key it has already answered.
    if let Some(mut outcomes) = ambition_platformer2d_shared_tangle::lifecycle::session_world_component_mut::<SessionCheckpointOutcomes,
        >(world) {
        outcomes.publish(outcome);
    }
    // The accepted operation is answered. Retiring it here rather than waiting
    // for the slot means a later transaction cannot be opened against an
    // operation that has already had its terminal outcome.
    if let Some(mut accepted_state) = ambition_platformer2d_shared_tangle::lifecycle::session_world_component_mut::<AcceptedCheckpointRestore,
        >(world) {
        if accepted_state
            .accepted()
            .is_some_and(|outstanding| outstanding.key == accepted.key)
        {
            let _ = accepted_state.retire();
        }
    }
    true
}

/// End an accepted restore that never reached destructive application.
///
/// ⛔⛔ **TERMINAL, AND THAT IS THE WHOLE POINT.** Before this existed, a room
/// transaction whose preparation failed was torn down while its lifecycle intent
/// stayed pending — so readiness opened a NEW transaction for the same intent on
/// the next frame, against the same invalid definition, forever. The accepted
/// operation was never retired and no outcome was ever published, so a session
/// could sit failing one preparation with nothing saying so.
///
/// ⭐ ONE OPERATION, ONE TERMINAL ROAD. Retirement without an outcome was the
/// second completion mechanism this packet exists to remove; a cancelled
/// operation is ANSWERED, and its answer says why.
///
/// Returns whether it cancelled anything: `false` means this transaction was not
/// a checkpoint restore, or the operation had already been answered.
pub fn cancel_accepted_checkpoint_restore(
    accepted: &mut AcceptedCheckpointRestore,
    outcomes: &mut SessionCheckpointOutcomes,
    pending: &mut crate::lifecycle_commit::PendingLifecycleCommit,
    key: CheckpointOperationKey,
    reason: RestoreCancellation,
) -> bool {
    let Some(operation) = accepted.inputs_for_key(key).cloned() else {
        return false;
    };
    // ⛔ THE INTENT GOES WITH IT, or the retry this exists to stop simply opens
    // another transaction. Only THIS operation's intent: a slot holding somebody
    // else's crossing is not this cancellation's to spend.
    if pending
        .peek()
        .is_some_and(|slot| slot.checkpoint_operation == Some(operation.key)
            && slot.frame == operation.frame && slot.kind == operation.intent)
    {
        pending.take();
    }
    let _ = accepted.retire();
    outcomes.publish(CheckpointRestoreOutcome::Cancelled { key, reason });
    bevy::log::warn!(
        target: "ambition_platformer2d::session",
        "checkpoint restore {key:?} cancelled ({}); the live world is unchanged \
         and the operation will not be retried",
        reason.reason(),
    );
    true
}

/// Record a failed host-side checkpoint preparation for safe cancellation.
///
/// This is not rollback state. The readiness phase cannot retract a
/// simulated operation directly. The commit executor verifies the
/// accepted key, frame, and value checksum before cancellation. The
/// extra terms prevent a stale note from cancelling a new operation after
/// rollback reuses a sequence number.
#[derive(bevy::prelude::Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbandonedCheckpointOperation(Option<AbandonedOperation>);

/// The identity of an abandoned operation, complete enough that a rewound
/// timeline's note cannot be mistaken for this one's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AbandonedOperation {
    key: CheckpointOperationKey,
    /// The frame the operation was ADMITTED on. The retraction may not happen
    /// until this frame can never be simulated again.
    admitted_frame: i32,
    /// [`AcceptedRestore::checksum`] as it stood when the note was written.
    operation: u64,
}

impl AbandonedCheckpointOperation {
    /// Record that this accepted operation's preparation failed.
    ///
    /// Takes the whole accepted operation rather than a key so the note is
    /// value-complete by construction; a caller cannot supply half of it.
    pub fn note(&mut self, accepted: &AcceptedRestore) {
        self.0 = Some(AbandonedOperation {
            key: accepted.key,
            admitted_frame: accepted.frame,
            operation: accepted.checksum(),
        });
    }

    /// The operation awaiting its terminal answer, if any.
    pub fn pending(&self) -> Option<CheckpointOperationKey> {
        self.0.map(|note| note.key)
    }

    /// Forget the note once a commit executor has answered or discarded it.
    pub fn clear(&mut self) {
        self.0 = None;
    }
}

/// Why a commit executor did not end an abandoned operation this time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbandonmentVerdict {
    /// Nothing was abandoned.
    Nothing,
    /// Ended: the operation was cancelled and the note spent.
    Ended,
    /// The note names an operation this world does not hold — a rewind discarded
    /// the branch it was written on. The note is dropped, not applied.
    Stale,
    /// The operation's admitted frame is not yet confirmed. The note is KEPT and
    /// asked again at a later boundary.
    NotYetConfirmed,
}

/// End an abandoned checkpoint operation, from a commit executor.
///
/// ⛔⛔ **CALLED ONLY FROM A COMMIT BOUNDARY, AND ONLY WHERE THAT BOUNDARY HAS
/// AUTHORITY.** The eager host calls it from the exclusive system chained after
/// its commit; the rollback host calls it from `commit_confirmed_lifecycle`
/// AFTER that function's session-ownership gate. `PendingLifecycleCommit` is
/// rollback-registered, and a schedule that rewinds — or a host that does not own
/// the lifecycle decision — is not allowed to spend it on a host-side fact.
///
/// `confirmed_through` is the newest frame that can never be simulated again, or
/// `None` on a host with no rollback at all, where every frame is final. A
/// restore admitted after that frame is still speculative: cancelling it would
/// write a retraction into a frame a rewind can revisit, and the local
/// preparation failure that motivates it is precisely the kind of fact two peers
/// need not agree about.
pub fn terminalize_abandoned_checkpoint_restore(
    world: &mut World,
    confirmed_through: Option<i32>,
) -> AbandonmentVerdict {
    let Some(note) = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<AbandonedCheckpointOperation,
    >(world)
        .and_then(|abandoned| abandoned.0)
    else {
        return AbandonmentVerdict::Nothing;
    };
    // ⛔ THE NOTE IS CHECKED AGAINST THE LIVE OPERATION BEFORE ANYTHING IS SPENT.
    // A rewind can leave a note about an operation this timeline never admitted,
    // or admitted differently; the key alone cannot tell those apart because the
    // sequence counter rewinds with everything else.
    let live = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<AcceptedCheckpointRestore,
    >(world)
        .and_then(|accepted| accepted.accepted().cloned());
    let Some(live) = live.filter(|live| {
        live.key == note.key && live.frame == note.admitted_frame && live.checksum() == note.operation
    }) else {
        if let Some(mut abandoned) = ambition_platformer2d_shared_tangle::lifecycle::session_world_component_mut::<AbandonedCheckpointOperation,
            >(world) {
            abandoned.clear();
        }
        return AbandonmentVerdict::Stale;
    };
    if confirmed_through.is_some_and(|confirmed| live.frame > confirmed) {
        // KEPT, not spent. The operation is still speculative; the host's
        // preparation failure is durable (its transaction does not rewind) and
        // this boundary will be asked again.
        return AbandonmentVerdict::NotYetConfirmed;
    }
    if let Some(mut abandoned) = ambition_platformer2d_shared_tangle::lifecycle::session_world_component_mut::<AbandonedCheckpointOperation,
        >(world) {
        abandoned.clear();
    }
    let Some(root) = ambition_platformer2d_shared_tangle::lifecycle::session_world_entity(world) else {
        return AbandonmentVerdict::Stale;
    };
    if !world.contains_resource::<crate::lifecycle_commit::PendingLifecycleCommit>() {
        return AbandonmentVerdict::Stale;
    }
    world.resource_scope(|world, mut pending: Mut<crate::lifecycle_commit::PendingLifecycleCommit>| {
        let Ok(mut root) = world.get_entity_mut(root) else {
            return AbandonmentVerdict::Stale;
        };
        // The accepted operation and its outcome are two components of the
        // one session root, so one borrow holds both.
        let Ok((mut accepted, mut outcomes)) = root
            .get_components_mut::<(&mut AcceptedCheckpointRestore, &mut SessionCheckpointOutcomes,
            )>()
        else {
            return AbandonmentVerdict::Stale;
        };
        let ended = cancel_accepted_checkpoint_restore(
            &mut accepted,
            &mut outcomes,
            &mut pending,
            note.key,
            RestoreCancellation::PreparationFailed,
        );
        if ended {
            AbandonmentVerdict::Ended
        } else {
            AbandonmentVerdict::Stale
        }
    },
    )
}

/// What went wrong, and the sentence that explains it.
///
/// ⚠ THE SENTENCE IS DIAGNOSTIC AND GOES NO FURTHER THAN THE LOG. Which contract
/// broke is [`RestoreFailure`], a closed set two peers can agree about; a
/// free-form string is not authoritative state and must not reach a snapshot.
struct RestoreVerificationFailure {
    failure: RestoreFailure,
    detail: String,
}

/// Check the applied world against the snapshots the operation was accepted with.
///
/// ⛔⛔ IT READS THE PINNED VALUES, NOT THE LIVE BASELINES. Verifying against a
/// live baseline would compare the world with whatever the world last said —
/// `capture_*` writes those from live state — so a restore that applied nothing
/// at all would verify clean. The question is whether the world matches the
/// snapshot THIS OPERATION was accepted with.
///
/// ⚠ WHAT IT DOES NOT CHECK, AND WHY — because "not yet" and "deliberately not"
/// are different answers and a reader deserves to know which this is.
///
/// ⛔ **BODY PLACEMENT: DELIBERATELY NOT.** The only thing the operation could be
/// checked against is the intent's arrival, and `transit_body` legitimately
/// reconciles a body off it — contacts, attachment, the floor it landed on. A
/// tight tolerance would PAUSE A WORKING GAME (this verification is fail-closed);
/// a loose one measures nothing. Checking placement needs a postcondition the
/// transit authority states, not a coordinate comparison invented here.
///
/// ⛔ **CLOCKS AND PORTALS: DELIBERATELY NOT.** Nothing in the accepted snapshot
/// describes them, so a check would have to invent a snapshot to compare
/// against — which is a decision about what a checkpoint MEANS, not a
/// verification detail. It belongs to whoever adds that snapshot.
///
/// ⭐ Everything it does check is compared against a value the operation was
/// ACCEPTED with. That is the line: verification asks whether the world matches
/// what this operation promised, never whether the world looks reasonable.
fn verify_restored_domains(
    world: &mut bevy::prelude::World,
    accepted: &AcceptedRestore,
) -> Result<(), RestoreVerificationFailure> {
    use ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences;

    let lifecycle = accepted.lifecycle.as_ref();
    if let (Some(live), Some(lifecycle)) = (world.get_resource::<AuthoredOccurrences>(), lifecycle) {
        if live != lifecycle.occurrences.remembered() {
            return Err(RestoreVerificationFailure {
                failure: RestoreFailure::OccurrenceLedger,
                detail: "the applied ledger does not match the population this \
                         operation was accepted with"
                    .to_string(),
            });
        }
    }
    if let (Some(facts), Some(save)) =
        (accepted.facts.as_ref(), world.get_resource::<ambition_persistence::save::AmbitionGameSave>())
    {
        if !facts.0.recorded_in(save.data()) {
            return Err(RestoreVerificationFailure {
                failure: RestoreFailure::Entitlements,
                detail: "the applied flags and quest steps do not match the facts this \
                         operation was accepted with"
                    .to_string(),
            });
        }
    }
    // ── THE ROOM THE OPERATION SAID IT WOULD LEAVE STANDING ──────────────────
    //
    // ⭐ CHEAP, AND NOT REDUNDANT WITH THE TRANSACTION'S OWN CHECKS. Those run
    // BEFORE the destructive application and ask whether the commit may proceed;
    // this runs after and asks what it actually did. A restore that rebuilt some
    // other room put every domain value back against the wrong world.
    //
    // Keyed by the target room, not by "the" live room: another participant's
    // live room can stand beside the rebuilt one (Q151), and a room has at most
    // one live room (`DefinitionAlreadyLive`). With no live room at all there
    // is nothing to stand in, and nothing to check.
    let produced = ambition_platformer2d_world::rooms::live_room_standing_in(
        world,
        accepted.intent.target_room(),
    );
    let live = ambition_platformer2d_world::rooms::live_room_ids(world);
    if produced.is_none() && !live.is_empty() {
        return Err(RestoreVerificationFailure {
            failure: RestoreFailure::Room,
            detail: format!(
                "the operation reconstructs '{}' and no live room stands in it \
                 (live: {live:?})",
                accepted.intent.target_room()
            ),
        });
    }

    // ── THE BODY THE OPERATION IS ABOUT ──────────────────────────────────────
    //
    // ⚠ PRESENCE, NOT POSITION. Where the subject ends up is the transition's
    // arrival contract and is checked by the transit authority; what this asks is
    // whether the body the restore was accepted FOR still exists, because every
    // custody row below names a custodian and a restore that lost its subject
    // restored a hand that is not there.
    //
    // ⛔ IN THE ROOM THE OPERATION PRODUCED, NOT THE ROOM IT RECORDED. The
    // subject's recorded live room is the room it left: the commit carried it
    // into the live room it published. So a subject that was in a live room is
    // looked for in the produced one, the room the check above found standing
    // in the target. A subject in no live room stays in none.
    if let Some(subject) = accepted.intent.subject() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            InRoomInstance, LiveBodyId, LiveRoomInstance,
        };
        let mut bodies = world.query::<(
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            Option<&InRoomInstance>,
            Option<&LiveRoomInstance>,
        )>();
        let present = bodies.iter(world).any(|(sim_id, stamp, root)| match produced {
            Some(produced) => {
                LiveBodyId::new(subject.sim_id.clone(), subject.room.map(|_| produced))
                    .is(sim_id, stamp, root)
            }
            None => *sim_id == subject.sim_id,
        });
        if !present {
            return Err(RestoreVerificationFailure {
                failure: RestoreFailure::Subject,
                detail: format!(
                    "the body this operation restores around ({}) is not in the \
                     world it produced",
                    subject
                ),
            });
        }
    }

    // ⭐ CUSTODY IS CHECKED AGAINST THE WORLD, not against a resource, because
    // that is the only domain whose restore SPAWNS: a row the reducer could not
    // materialize leaves no resource disagreeing with anything.
    //
    // ⛔⛔ AND IT CHECKS THE CUSTODIAN, NOT MERELY THAT SOMEBODY HAS IT. The
    // first version asked only whether the occurrence was in SOME custody, which
    // a restore that handed the banked object to the wrong body would satisfy —
    // and "the reward is back in the hand that banked it" is the contract, not
    // "the reward is in a hand".
    //
    // ⛔ AND THAT ONE ENTITY CARRIES THE IDENTITY. The materialization arm
    // rebuilds occurrences no live entity answers for; a duplicate is the other
    // way it can fail, and two live things behind one identity is a world every
    // later lookup answers differently about depending on iteration order.
    let mut unmet: Vec<String> = Vec::new();
    {
        use ambition_platformer2d_shared_tangle::sim_id::SimId;
        // WHO each entity is, by stable identity. The custody marker names a
        // holder by `Entity`, and the baseline names one by `SimId`; comparing
        // them needs this translation and nothing else.
        let named: std::collections::BTreeMap<bevy::prelude::Entity, SimId> = {
            let mut ids = world.query::<(bevy::prelude::Entity, &SimId)>();
            ids.iter(world)
                .map(|(entity, id)| (entity, id.clone()))
                .collect()
        };
        let mut custodians: std::collections::BTreeMap<SimId, Vec<Option<SimId>>> =
            std::collections::BTreeMap::new();
        {
            let mut held = world.query::<(
                &SimId,
                &ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf,
            )>();
            for (occurrence, custody) in held.iter(world) {
                custodians
                    .entry(occurrence.clone())
                    .or_default()
                    .push(named.get(&custody.custodian).cloned());
            }
        }
        for (occurrence, custodian) in lifecycle.iter().flat_map(|lifecycle| lifecycle.custody.rows()) {
            match custodians.get(occurrence) {
                None => unmet.push(format!(
                    "{} is in nobody's custody",
                    occurrence.as_str()
                )),
                Some(live) if live.len() > 1 => unmet.push(format!(
                    "{} is carried by {} entities at once",
                    occurrence.as_str(),
                    live.len()
                )),
                Some(live) if live[0].as_ref() != Some(custodian) => unmet.push(format!(
                    "{} is carried by {:?} and the checkpoint says {}",
                    occurrence.as_str(),
                    live[0].as_ref().map(|id| id.as_str()),
                    custodian.as_str()
                )),
                Some(_) => {}
            }
        }
    }
    // ── EVERY OCCURRENCE THE PINNED LEDGER PUTS IN THIS ROOM IS HERE ─────────
    //
    // ⭐ COMPLETENESS, which the ledger-equality check above cannot see. That one
    // compares two ledgers; this asks whether the WORLD produced what the ledger
    // describes. A room rebuilt from the right plan that failed to spawn half of
    // it leaves both ledgers agreeing and the player standing in an empty room.
    //
    // ⚠ ONLY THE ROWS THAT NAME THIS ROOM. An occurrence the checkpoint places
    // somewhere else is not this reconstruction's to produce, and one in custody
    // is the custody arm's below.
    {
        use ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts;
        use ambition_platformer2d_shared_tangle::sim_id::SimId;

        let live: std::collections::BTreeSet<SimId> = {
            let mut ids = world.query::<&SimId>();
            ids.iter(world).cloned().collect()
        };
        let missing: Vec<&str> = lifecycle
            .iter()
            .flat_map(|lifecycle| lifecycle.occurrences.remembered().rows())
            .filter(|(_, whereabouts)| {
                matches!(
                    whereabouts,
                    OccurrenceWhereabouts::Placed { room, .. }
                        if room == accepted.intent.target_room()
                )
            })
            .filter(|(occurrence, _)| !live.contains(*occurrence))
            .map(|(occurrence, _)| occurrence.as_str())
            .collect();
        if !missing.is_empty() {
            return Err(RestoreVerificationFailure {
                failure: RestoreFailure::Population,
                detail: format!(
                    "the checkpoint places {} occurrence(s) in '{}' that the \
                     rebuilt room does not contain: {missing:?}",
                    missing.len(),
                    accepted.intent.target_room()
                ),
            });
        }
    }

    if !unmet.is_empty() {
        return Err(RestoreVerificationFailure {
            failure: RestoreFailure::Custody,
            detail: format!(
                "{} banked custody row(s) are not what the restore produced: \
                 {unmet:?}",
                unmet.len()
            ),
        });
    }
    Ok(())
}

/// Which contract a restore broke.
///
/// ⭐ A CLOSED SET, NOT A STRING, because this IS rollback state and a free-form
/// diagnostic is not. Two peers must agree on WHAT failed; the sentence
/// explaining it goes to the log, where a human reads it and no snapshot carries
/// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreFailure {
    /// The applied ledger is not the population the operation was accepted with.
    OccurrenceLedger,
    /// The applied flags and quest steps are not the facts it was accepted
    /// with.
    Entitlements,
    /// The session is not standing in the room the operation reconstructs.
    Room,
    /// The body the operation restores around is not in the world it produced.
    Subject,
    /// A banked custody row is missing, duplicated, or in the wrong hands.
    Custody,
    /// The rebuilt room does not contain an occurrence the checkpoint places in
    /// it.
    Population,
}

impl RestoreFailure {
    /// The domain's name, for the log line and for a test's assertion.
    pub fn domain(self) -> &'static str {
        match self {
            Self::OccurrenceLedger => "occurrence ledger",
            Self::Entitlements => "entitlements",
            Self::Room => "room",
            Self::Subject => "subject",
            Self::Custody => "custody",
            Self::Population => "population",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::OccurrenceLedger => 1,
            Self::Entitlements => 2,
            Self::Room => 3,
            Self::Subject => 4,
            Self::Custody => 5,
            Self::Population => 6,
        }
    }
}

/// Why an accepted restore ended without applying.
///
/// ⛔⛔ CANCELLED IS NOT A KIND OF FAILURE, and keeping them apart is the point.
/// A cancellation happens BEFORE destructive application: the world is whole,
/// the candidate is discarded, and nothing needs containing. A `Failed` outcome
/// is the other side of that line — the application ran and the result did not
/// verify, so gameplay is blocked and no claim is made about the old world.
/// Collapsing them would make "the restore did not happen" and "the restore
/// happened and left the world unverified" the same report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreCancellation {
    /// The destination could not be prepared. ⚠ Terminal, not retryable: an
    /// invalid room definition is invalid again next frame, and retrying it is
    /// how a session spends every frame failing the same preparation.
    PreparationFailed,
    /// The operation's lifecycle intent left the slot and nothing committed
    /// it: the publication of its room was refused, its subject was gone or
    /// could not transit, or the intent was taken back. Published by
    /// [`retire_accepted_checkpoint_restore`], the one place each of those
    /// roads reaches.
    NotCommitted,
    /// The session had more than one primary body when the restore was asked
    /// for, so the request names no subject. ⚠ Terminal, not owed: a session
    /// with no primary body is waiting for one to be built, and a session
    /// with two is not waiting for anything. No operation was accepted and no
    /// lifecycle slot was taken. Published by
    /// [`resume_at_checkpoint_on_reset`].
    AmbiguousSubject,
}

impl RestoreCancellation {
    /// The reason's name, for the log line and for a test's assertion.
    pub fn reason(self) -> &'static str {
        match self {
            Self::PreparationFailed => "preparation failed",
            Self::NotCommitted => "not committed",
            Self::AmbiguousSubject => "ambiguous subject",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::PreparationFailed => 1,
            Self::NotCommitted => 2,
            Self::AmbiguousSubject => 3,
        }
    }
}

/// The terminal answer for one restore operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckpointRestoreOutcome {
    /// Applied and verified.
    Committed { key: CheckpointOperationKey },
    /// Ended before destructive application. The live world is unchanged.
    Cancelled {
        key: CheckpointOperationKey,
        reason: RestoreCancellation,
    },
    /// Applied and did not verify. The world was NOT returned to its previous
    /// state; gameplay is blocked instead.
    Failed {
        key: CheckpointOperationKey,
        failure: RestoreFailure,
    },
}

impl CheckpointRestoreOutcome {
    pub fn key(&self) -> CheckpointOperationKey {
        match self {
            Self::Committed { key }
            | Self::Cancelled { key, .. }
            | Self::Failed { key, .. } => {
                *key
            }
        }
    }

    pub fn committed(&self) -> bool {
        matches!(self, Self::Committed { .. })
    }

    /// The failure, if this outcome is one.
    pub fn failure(&self) -> Option<RestoreFailure> {
        match self {
            Self::Committed { .. } | Self::Cancelled { .. } => None,
            Self::Failed { failure, .. } => Some(*failure),
        }
    }

    /// Why it was cancelled, if it was.
    pub fn cancellation(&self) -> Option<RestoreCancellation> {
        match self {
            Self::Cancelled { reason, .. } => Some(*reason),
            Self::Committed { .. } | Self::Failed { .. } => None,
        }
    }

    /// ⛔ EXHAUSTIVE BY DESTRUCTURE. A new field, or a new variant, stops this
    /// compiling rather than falling outside the projection two peers compare.
    fn write_peer_stable_into(&self, bytes: &mut Vec<u8>) {
        use ambition_platformer2d_core::snapshot::put_u8;
        match self {
            Self::Committed { key } => {
                put_u8(bytes, 0);
                key.write_peer_stable_into(bytes);
            }
            Self::Failed { key, failure } => {
                put_u8(bytes, 1);
                key.write_peer_stable_into(bytes);
                put_u8(bytes, failure.code());
            }
            Self::Cancelled { key, reason } => {
                put_u8(bytes, 2);
                key.write_peer_stable_into(bytes);
                put_u8(bytes, reason.code());
            }
        }
    }
}

/// The terminal outcome of the most recent answered operation.
///
/// ⛔ ONE OUTCOME PER OPERATION, AND HERE IS EXACTLY HOW FAR THE STORAGE GOES.
/// This keeps the LATEST outcome, not a history, so `publish` can refuse a
/// second answer for the key it currently holds and nothing more: publishing
/// key 1, then key 2, then key 1 again would be accepted. What actually makes
/// "one outcome per operation" true is that the session is the sole writer and
/// retires the accepted operation as it answers it, so a second answer for one
/// key has no road to travel. The refusal below is a trip-wire on that, not the
/// guarantee itself — and saying so is the difference between a contract and a
/// comment.
///
/// ⚠ A consumer asking "did MY operation finish" names its key and gets `None`
/// once a later one has been answered, which is the honest reply to a consumer
/// that waited too long. There is at most one outstanding operation per session,
/// so that window is a frame or two.
///
/// ⚠ AND PRESENTATION SHOULD NOT POLL THIS. When a terminal notification is
/// wanted, publish a message at completion; a single-latest resource is the
/// session's own bookkeeping, not a feed.
#[derive(bevy::prelude::Component, Default, Clone, Debug, PartialEq)]
pub struct SessionCheckpointOutcomes(Option<CheckpointRestoreOutcome>);

impl SessionCheckpointOutcomes {
    /// The terminal outcome for `key`, if that is the operation last answered.
    pub fn outcome_for(&self, key: CheckpointOperationKey) -> Option<&CheckpointRestoreOutcome> {
        self.0.as_ref().filter(|outcome| outcome.key() == key)
    }

    /// The most recent terminal outcome, whichever operation it belongs to.
    pub fn latest(&self) -> Option<&CheckpointRestoreOutcome> {
        self.0.as_ref()
    }

    /// Whether the last restore did not come back whole, so nobody may play in
    /// this world. Each owner of the game mode asks this before it lets play go
    /// on after a room transition. The way out is the pause menu: another
    /// restore, or the title.
    pub fn blocks_play(&self) -> bool {
        matches!(self.0, Some(CheckpointRestoreOutcome::Failed { .. }))
    }

    /// Record the terminal outcome, refusing a second answer for the operation
    /// it currently holds.
    ///
    /// ⛔ `pub(crate)`: the session coordinator is the sole writer, and the sole
    /// writer being sole is what makes one-outcome-per-operation true. A public
    /// setter would invite a second author for whom this refusal is the only
    /// defence, and it is not a sufficient one.
    pub(crate) fn publish(&mut self, outcome: CheckpointRestoreOutcome) {
        if self
            .0
            .as_ref()
            .is_some_and(|existing| existing.key() == outcome.key())
        {
            bevy::log::error!(
                target: "ambition_platformer2d::session",
                "a second terminal outcome was published for checkpoint operation \
                 {:?}; keeping the first",
                outcome.key(),
            );
            return;
        }
        self.0 = Some(outcome);
    }

    /// ⭐ WHICH OPERATION, AND WHICH CONTRACT IT BROKE. A rewind that brought
    /// back a `Committed` for an operation the other timeline failed is a
    /// divergence in what the session believes about its own world — and so, one
    /// step finer, is a rewind that agreed on "failed" while disagreeing about
    /// WHERE, because the two timelines then blocked gameplay for different
    /// reasons.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_u8};
        let mut bytes = Vec::new();
        match &self.0 {
            None => put_u8(&mut bytes, 0),
            Some(outcome) => {
                put_u8(&mut bytes, 1);
                outcome.write_peer_stable_into(&mut bytes);
            }
        }
        checksum_bytes(&bytes)
    }
}
/// The session's leg of the reset/checkpoint horizon.
///
/// ⭐ COMPOSED BESIDE THE ITEM OFFER, NOT BY IT. A profile that wants
/// checkpoints and no held items installs this and stops; that is what makes
/// "restoration is session lifecycle" a fact about installation rather than a
/// claim about file placement.
pub struct SessionCheckpointHorizonPlugin;

/// Every checkpoint-coordinator value whose lifetime is ONE gameplay session,
/// stored ON THE SESSION ROOT.
///
/// ⭐ **THE SESSION ROOT IS THE OWNER (C03, 2026-10-07).** These six were
/// process-global resources, and a reset at `SessionScopeSet::Activate` made
/// each new session start from the defaults. A value stored on the root needs no
/// reset: a new root carries new components, so a candidate session that is
/// being prepared while another plays holds ITS OWN coordinator, and two
/// sessions can disagree about an accepted restore without either reading the
/// other's. No session reset names this family.
///
/// ⛔⛤ **HOW A ROOT GETS THEM.** [`SessionCheckpointHorizonPlugin`] registers
/// each as a REQUIRED component of `SessionRoot`, so the root carries all six
/// from the moment a candidate is published (the swap inserts `SessionRoot`), and
/// a direct host or a focused test that spawns a root gets them too. A hidden
/// candidate carries `CandidateSessionRoot` and none of them: nothing reads a
/// coordinator before its session is the live one.
///
/// ⚠ **THE ROLLBACK KEYS DID NOT MOVE.** Five are canonical rollback state and
/// register as `resource-clone-custom-checksum` under the monolith's `OWNER`:
/// `resource.session_checkpoint_operations`, `resource.session_checkpoint_outcomes`,
/// `resource.accepted_checkpoint_restore`, `resource.outstanding_checkpoint_request`,
/// `resource.session_startup_resume`. A key is a wire identity, not an address:
/// the names keep their `resource.` prefix on purpose, and what changed is the
/// STORAGE KIND (now `component-clone-custom-checksum`, on the root, beside
/// `root.room_set`).
///
/// ⛔ **THE SIXTH, `AbandonedCheckpointOperation`, IS DELIBERATELY NOT REGISTERED
/// ON EITHER ROAD, AND ITS ABSENCE IS THE DESIGN.** It is written from `Update`,
/// which never rewinds, and it carries a VALUE-COMPLETE note — key, admitted
/// frame and the accepted operation's checksum — precisely so a world that
/// rewound past its branch DISCARDS it (`AbandonmentVerdict::Stale`) instead of
/// cancelling a healthy replacement. Registering it would make a host-side
/// preparation failure, which two peers need not agree about, into shared
/// state. The partition is 5 + 1 and the 1 is reasoned.
///
/// - `SessionCheckpointOperations` is *the session's* admitted-operation
///   counter. The operation KEY carries `SessionScopeId`, so a fresh counter
///   cannot recycle an identity; a room REBASE keeps the counter (a different
///   boundary, which a root does not touch).
/// - `SessionCheckpointOutcomes` is the previous restore's terminal result, and
///   a session starts with none.
/// - `AcceptedCheckpointRestore` and `AbandonedCheckpointOperation` together let
///   `terminalize_abandoned_checkpoint_restore` recognise an abandoned
///   operation of THIS session; a session that replaced it cannot be handed the
///   old one's bookkeeping, because that root is gone.
/// - `SessionStartupResume` keeps its generation in the value. With the root as
///   owner the generation can no longer be another session's; it stays because
///   it is also what a direct host with no scope reports (`None`).
///
/// ⚠ A bundle with no `..` is the DECLARATION: add a coordinator value here and
/// to [`require_checkpoint_state_on_session_root`], and the unit test
/// `a_session_root_carries_the_whole_checkpoint_coordinator` names the gap.
#[derive(bevy::prelude::Bundle, Default, Clone)]
pub struct SessionCheckpointState {
    pub operations: SessionCheckpointOperations,
    pub outcomes: SessionCheckpointOutcomes,
    pub accepted: AcceptedCheckpointRestore,
    pub abandoned: AbandonedCheckpointOperation,
    pub startup_resume: SessionStartupResume,
    pub outstanding: OutstandingCheckpointRequest,
}

/// Make every session root carry a [`SessionCheckpointState`]: the six values
/// are required by `SessionRoot`
/// ([`ambition_platformer2d_shared_tangle::lifecycle::require_on_session_root`]).
pub fn require_checkpoint_state_on_session_root(app: &mut App) {
    use ambition_platformer2d_shared_tangle::lifecycle::require_on_session_root as require;
    require::<SessionCheckpointOperations>(app);
    require::<SessionCheckpointOutcomes>(app);
    require::<AcceptedCheckpointRestore>(app);
    require::<AbandonedCheckpointOperation>(app);
    require::<SessionStartupResume>(app);
    require::<OutstandingCheckpointRequest>(app);
}

impl Plugin for SessionCheckpointHorizonPlugin {
    fn build(&self, app: &mut App) {
        let sim = ambition_platformer2d_shared_tangle::schedule::SimScheduleExt::sim_schedule(app);

        require_checkpoint_state_on_session_root(app);
        establish::install(app);
        // The admission reads the New Game intent; the ledger that releases it
        // is `NewGameResetPlugin`'s.
        app.add_message::<crate::reset::NewGameRequested>();
        app.add_message::<RecoverAtCheckpoint>();
        // ⭐ ADMISSION IS ALL THAT REMAINS IN THE SIMULATION. The restore itself
        // runs from the commit executor, so `CheckpointRestore` now contains the
        // session's admission and the retirement that follows the slot — and
        // nothing that mutates a domain.
        app.add_systems(
            sim,
            (
                resume_at_checkpoint_on_reset,
                pin_the_accepted_restore.run_if(a_restore_awaits_its_pins),
                retire_accepted_checkpoint_restore,
            )
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::lifecycle::CheckpointRestore),
        );
        // Resume the constructed body in the simulation phase.
        // Item capability rules must not suppress this session operation.
        app.add_systems(
            sim,
            (restore_checkpoint_on_session_start, pin_the_accepted_restore.run_if(a_restore_awaits_its_pins))
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PlayerSimulation)
                .after(ambition_platformer2d_shared_tangle::lifecycle::CheckpointEstablish)
                .before(ambition_platformer2d_shared_tangle::schedule::HeldItemStep::Release),
        );
    }
}

#[cfg(test)]
mod tests;
