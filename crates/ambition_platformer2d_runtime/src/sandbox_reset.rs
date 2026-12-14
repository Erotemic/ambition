//! The sandbox reset authority and its room-replay consumer.
//!
//! It lived there because `reset_sandbox` sat in `app::world_flow::room_flow` (cite-ok:
//! that is where it USED to sit -- the sentence explains why this crate exists), a module that also
//! composes `load_room` and therefore imports `ambition_render` — a dependency this crate must
//! never take. Nothing about the RESET half needed render: it names only
//! `ambition_platformer2d_core`, `ambition_platformer2d_actor`, `ambition_characters`,
//! `ambition_sfx`, and `ambition_vfx`, all of which `ambition_platformer2d_runtime` already depends
//! on. Splitting the reset out of that module is the whole reason it could not move earlier.
//!
//! Why it had to move.
//! [`ambition_platformer2d_session::reset::RoomReplayRequested`] is the engine's
//! generic "replay the active room" request, and content emits it from three places today (Mary-O's
//! flag completion and timeout, Sanic's act clear, Ambition's cut-rope "try again"). So in the
//! shipped standalone Mary-O and Sanic binaries the message was written into a registered channel
//! that nothing drained: the player was not returned to spawn, the room was not rebuilt, and
//! pickups and enemies did not come back. Carrying the consumer in
//! [`crate::PlatformerEnginePlugins`] gives all three hosts one consumer.

use bevy::prelude::*;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;

use ambition_combat::feel::FeelTuning;
use ambition_combat::RoomReplayAdmitted;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::RoomGeometry;
use ambition_platformer2d_shared_tangle::safe_position::RoomTransitionCooldown;
use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
use ambition_sfx::{SfxMessage, SfxWriter};
use ambition_time::time_control::{ClockRequester, ClockResetRequest};
use ambition_vfx::{VfxForRoom, VfxMessage, VfxWriter};

/// Return a body to the room's spawn and clear its per-attempt state.
///
/// The one reset authority every host shares: the input-driven reset (a player
/// pressing Reset), the home reset policy (drown / hazard / out-of-bounds), and
/// the content-driven room replay all land here, so all three agree on what
/// "back to spawn" means. Callers own the POLICY of when to reset; this owns
/// what a reset IS.
///
/// Moves the body, refills movement resources, mana and health, re-anchors
/// the respawn safety point, snaps the sim clock back to 1.0, and clears the
/// melee swing, anim, combat, gesture, and blink-camera state. Emits the reset
/// SFX/VFX pair from the before/after positions.
///
/// ⭐ THE HOME-AVATAR HALVES ARE `Option`, for the same reason `health` is: a
/// reset is for whatever body is PLAYING the room, and a possessed enemy carries
/// no `PlayerSafetyState` and no `PlayerBlinkCameraState`. Requiring them made
/// the whole reset a no-op for a driven non-player body — measured: the replay
/// silently left a possessed actor at the last attempt's health, because the
/// query it was fetched through simply did not match.
#[allow(clippy::too_many_arguments)]
pub fn reset_sandbox(
    world: &ae::World,
    sfx: &mut SfxWriter,
    // Bound to the live room of the body that is reset.
    vfx: &mut VfxForRoom<'_, '_>,
    motion_model: &mut ae::MotionModel,
    clusters: &mut ae::BodyClustersMut<'_>,
    // `None` while another live room stays: the sim clock is one clock for
    // the whole world, and one room's reset does not snap another's bullet
    // time (OW1; the decision is in the open-world plan).
    clock_resets: Option<&mut MessageWriter<ClockResetRequest>>,
    safety: Option<&mut ambition_platformer2d_shared_tangle::safe_position::PlayerSafetyState>,
    anim: &mut ambition_characters::actor::BodyAnimFacts,
    combat: &mut ambition_characters::actor::BodyCombat,
    health: Option<&mut ambition_characters::actor::BodyHealth>,
    interaction: &mut ambition_characters::control::SlotGestures,
    blink_cam: Option<
        &mut ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState,
    >,
    tuning: ae::MovementTuning,
    feel: FeelTuning,
) {
    let reset_from = clusters.kinematics.pos;
    ambition_characters::actor::restart_body(
        motion_model,
        clusters,
        combat,
        world.spawn,
        ae::ResetFacing::Toward(1.0),
        tuning.air_jumps,
    );
    if let Some(safety) = safety {
        safety.last_safe_pos = world.spawn;
    }
    if let Some(clock_resets) = clock_resets {
        clock_resets.write(ClockResetRequest::sim_clock(
            ClockRequester::Engine,
            "sandbox_reset",
        ));
    }
    anim.reset();
    if let Some(health) = health {
        health.reset();
    }
    // The grace a body is owed for coming back somewhere it did not choose to
    // be — inherited from the deleted `death_respawn_player`, which is the only
    // thing that used to grant it.
    combat.damage_invuln_timer = feel.hazard_respawn_invulnerability_time;
    combat.hit_flash = feel.reset_flash_time;
    interaction.reset();
    // ONE CALL: clears the blink AND keeps the snap. Writing the two separately
    // is what produced the defect — `reset()` clears the snap, so a placer that
    // forgot the second line eased the camera across the whole room.
    if let Some(blink_cam) = blink_cam {
        blink_cam.reset_to_spawn(crate::ROOM_DOOR_CAMERA_SNAP_TIME);
    }
    let reset_to = clusters.kinematics.pos;
    sfx.write(SfxMessage::Reset { pos: reset_to });
    vfx.write(VfxMessage::ResetEffects {
        from: reset_from,
        to: reset_to,
    });
}

/// ⭐ WHERE A REPLAY IS ADMITTED. One member: deciding whether the replay
/// happens IS the step, and everything that reacts to a replay is ordered
/// AFTER it.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RoomReplayAdmission;

/// Where the admitted replay's consequences run: the body back at spawn, the
/// attempt's residue retired, content's per-attempt state cleared.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RoomReplayConsequences;

/// Decide whether a requested replay HAPPENS, and say so once.
///
/// ```text
/// RoomReplayRequested          the ask — anybody may write it, it may be refused
///        |
///        v   resolve the controlled body, name the active room,
///            take the one pending-lifecycle slot
///        |
/// RoomReplayAdmitted           the fact — one writer, and only on acceptance
/// ```
///
/// ⛔⛔ NOTHING AUTHORITATIVE MAY CHANGE BEFORE THE SLOT IS TAKEN.
/// [`PendingLifecycleCommit::record`](ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit::record) is earliest-sticky: another lifecycle
/// operation can already own it, and then this replay does not happen at all.
/// The previous shape reset the avatar, wrote the reset message (which reset
/// gravity, cleared pending hits, advanced a boss arena's heavy-object cycle and
/// despawned the attempt's dropped loot), and only afterwards tried to record
/// the intent — so a refused replay left a half-reset room standing.
///
/// ⛔ AND IT NAMES THE CONTROLLED BODY, NOT THE HOME AVATAR.
/// `RoomReplayRequested`'s own contract says "the controlled player", and the
/// implementation queried `PrimaryPlayerOnly` — so while possessing an actor,
/// the replay reset the body the player was NOT driving and named it as the
/// subject of the rebuild, while the possessed body carried the previous
/// attempt's state through custody.
///
/// A composition with no controlled body still replays: the room is rebuilt with
/// nobody in it, `subject` is `None`, and the transition road is not asked for a
/// crossing it cannot describe.
///
/// ⭐ THE ROOM REPLAYED IS THE SUBJECT'S OWN LIVE ROOM (OW1 Cut A). This read
/// the sole live room, so while two rooms were live the request was drained
/// and lost: a death in one player's room never replayed it. With no subject,
/// the room is the sole live room's, and there is none while two are live.
/// A request that names its subject (`RoomReplayRequested::manual_of`)
/// replays that body's own room, whoever is controlled.
pub fn admit_room_replay(
    mut requests: ReplayMessageReader<
        ambition_platformer2d_session::reset::RoomReplayRequested,
    >,
    controlled: Option<Res<ambition_platformer2d_shared_tangle::markers::ControlledSubject>>,
    identities: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    active_match: Option<Res<ambition_match::ActiveMatch>>,
    mut pending: ResMut<
        ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit,
    >,
    boundary: Option<Res<ae::ConfirmedFrameBoundary>>,
    mut admitted: MessageWriter<RoomReplayAdmitted>,
) {
    use ambition_platformer2d_session::lifecycle_commit::{
        LifecycleIntent, RoomReconstitutionIntent, RoomTransitionIntent,
    };

    // Drained unconditionally: a request seen while no world exists must not be
    // re-read several frames later against a different one.
    // The first request's reason; a re-fight if any request asked for one.
    let mut asked = requests.read();
    let Some(first) = asked.next() else {
        return;
    };
    if active_match.is_some() {
        asked.count();
        return;
    }
    let reason = first.reason;
    let named = first.subject.clone();
    let refight = first.refight || asked.any(|request| request.refight);
    let Some(rooms) = rooms.as_ref() else {
        return;
    };
    // The body the request names, at where it is now; otherwise the body the
    // player is actually playing the room with.
    let subject = match named {
        Some(named) => identities.entity_of(&named).and_then(|entity| identities.id_of(entity)),
        None => controlled
            .as_deref()
            .and_then(|controlled| controlled.0)
            .and_then(|entity| identities.id_of(entity)),
    };
    // Its own live room; with no subject, the sole live room.
    let Some(definition) = rooms.definition_named(subject.as_ref().and_then(|subject| subject.room)) else {
        return;
    };
    let active = rooms.rooms().spec(definition);

    let admission = match subject.clone() {
        Some(subject) => pending.record(
            boundary.map_or(0, |boundary| boundary.current),
            LifecycleIntent::Transition(RoomTransitionIntent {
                disposition: ambition_platformer2d_session::lifecycle_commit::RoomTransitionDisposition::RebuildSource,
                source_zone: None,
                initiator: ambition_platformer2d_session::lifecycle_commit::RoomBodyTransfer {
                    requirement: ambition_platformer2d_session::lifecycle_commit::BodyTransferRequirement::Present,
                    subject: subject,
                    arrival: ambition_platformer2d_session::lifecycle_commit::RoomArrival::At(active.world.spawn),
                    participant: None,
                },
                companions: Vec::new(),
                target_room: active.id.clone(),
                // A replay is not a walk off the side of a room.
                edge_exit: false,
                // Silent on purpose: nobody opened a door.
                zone_sfx: None,
            }),
        ),
        // ✔ NO BODY, NO CROSSING — SO IT RECORDS THE OTHER SHAPE (v146,
        // D-REPLAY-NOSUBJECT). This arm used to construct `Admission::Admitted`
        // locally, record NOTHING, and write the message anyway: the room was
        // never rebuilt, while every consequence hanging off the message —
        // attempt-residue retirement, gravity reset, portal policy — ran for an
        // operation that had never taken the pending slot.
        //
        // `ReconstituteRoom` is that operation, and it goes through
        // `pending.record` like any other, so a replay that loses the race to
        // another lifecycle op is now REFUSED here instead of half-running.
        None => pending.record(
            boundary.map_or(0, |boundary| boundary.current),
            LifecycleIntent::ReconstituteRoom(RoomReconstitutionIntent {
                target_room: active.id.clone(),
            }),
        ),
    };

    if !admission.admitted() {
        bevy::log::info!(
            target: "ambition_platformer2d::room_reset",
            "room replay ({reason:?}) REFUSED: another lifecycle operation \
             already owns the pending slot. Nothing was reset."
        );
        return;
    }
    ambition_platformer2d_shared_tangle::world_log::world_event(format_args!(
        "room-replay admitted reason={reason:?} room={}",
        active.id
    ));
    // An asked replay is of one room; only the checkpoint road restores the
    // session to its baseline.
    admitted.write(RoomReplayAdmitted {
        reason,
        subject,
        refight,
        to_checkpoint: false,
        spared: Vec::new(),
        spared_participants: Vec::new(),
    });
}

/// Put the admitted replay's subject back at the room spawn.
///
/// Reads the SUBJECT the admission resolved rather than re-deriving it: control
/// can move, end, or the body can die between the two, and a reset aimed at a
/// different body than the rebuild carries is the fork this seam exists to
/// remove.
#[allow(clippy::too_many_arguments)]
pub fn return_the_replay_subject_to_spawn(
    mut admitted: ambition_combat::events::AdmittedReplays,
    // The subject's own live room (OW1 Cut A): the sole live room's was read,
    // so while two rooms were live nobody went back to spawn.
    world: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<RoomGeometry>,
    active_tuning: Res<ae::ActiveMovementTuning>,
    feel_tuning: Res<FeelTuning>,
    mut sim_state: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<RoomTransitionCooldown>,
    mut clock_resets: MessageWriter<ClockResetRequest>,
    mut sfx_writer: SfxWriter,
    mut vfx_writer: VfxWriter,
    mut bodies: Query<(
        bevy::prelude::Entity,
        &ambition_platformer2d_shared_tangle::sim_id::SimId,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        ae::BodyClusterQueryData,
        &mut ambition_platformer2d_core::movement::MotionModel,
        &mut ambition_characters::actor::BodyAnimFacts,
        &mut ambition_characters::actor::BodyCombat,
        // ⛔ `Option`: THE SUBJECT MAY NOT BE A PLAYER BODY. A possessed enemy is
        // the body playing the room and carries neither of these; requiring them
        // made the reset silently skip it entirely.
        Option<&mut ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState>,
        Option<&mut ambition_platformer2d_shared_tangle::safe_position::PlayerSafetyState>,
        // A body put back at spawn comes back ALIVE (ADR 0033). `Option`
        // because a scratch body without a meter is a valid thing to reset.
        Option<&mut ambition_characters::actor::BodyHealth>,
        // The seat driving the subject: its crossing cooldown ends here.
        Option<&ambition_characters::control::DrivingParticipant>,
    )>,
    mut slot_gestures: ResMut<ambition_characters::control::SlotInteractionState>,
    // The live room roots: with more than one, another live room stays
    // through this replay.
    live_rooms: Query<(), bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>>,
) {
    let Some(subject) = admitted
        .read()
        .filter_map(|admitted| admitted.subject.clone())
        .next()
    else {
        return;
    };
    let Some((
        entity,
        _,
        _,
        _,
        mut cluster_item,
        mut motion_model,
        mut anim,
        mut combat,
        blink_cam,
        safety,
        health,
        driver,
    )) = bodies
        .iter_mut()
        .find(|(_, id, stamp, root, ..)| subject.is(id, *stamp, *root))
    else {
        return;
    };
    // The subject's live room; an unstamped subject (the player, which is
    // session-level) is in the sole live room.
    let geometry = match subject.room {
        Some(room) => world.in_room(room),
        None => world.of(entity),
    };
    let Some(geometry) = geometry else {
        return;
    };

    // The subject's seat may cross again at once; another seat's cooldown
    // is not this replay's (OW1, customer 2).
    let seat = driver.map_or(ambition_characters::control::PlayerSlot::PRIMARY, |driver| driver.0);
    sim_state.release(usize::from(seat.0));
    let mut clusters = cluster_item.as_clusters_mut();
    reset_sandbox(
        &geometry.0,
        &mut sfx_writer,
        &mut vfx_writer.for_room(subject.room),
        &mut motion_model,
        &mut clusters,
        (live_rooms.iter().count() <= 1).then_some(&mut clock_resets),
        safety.map(|s| s.into_inner()),
        &mut anim,
        &mut combat,
        health.map(|h| h.into_inner()),
        slot_gestures.primary_mut(),
        blink_cam.map(|c| c.into_inner()),
        active_tuning.0,
        *feel_tuning,
    );
}

/// A fallen participant comes back for itself (COOP-RECOVERY, Q153's later
/// row: independent multiplayer), on the first tick its death beat has closed
/// and its consequence has run:
///
/// - **A living participant holds its room:** it comes back alone at that
///   room's respawn point (the checkpoint when the checkpoint is in that room,
///   else the room's spawn), with its health full. The room does not go back,
///   and the participant who plays on is not touched.
/// - **Alone in its room:** its room goes back to the checkpoint with it as
///   the restore's subject (`close_death_interlude`: `ResetToCheckpoint` for
///   the primary, `RecoverAtCheckpoint` for a second seat), which restarts it;
///   the other participants' rooms and wins are spared.
/// - **Nobody in play:** the wipe's restore brings everyone back.
///
/// A second seat whose room stamp names no live room (a New Game retires
/// every live room but the primary's, and a seat body is the session's) moves
/// into the primary's room at once, with what it holds, rides or wears
/// (`custody_closure`, the rule a crossing uses).
///
/// A session that chose [`ParticipantRecovery::BesidePartner`]
/// (PARTNER-RECOVERY) brings a fallen participant back beside a partner in
/// play: at the partner's place when they share a room, else by a crossing
/// into the partner's room (a crossing, so the room it leaves retires when
/// nobody else holds it), after which it comes back there on a later tick.
///
/// [`ParticipantRecovery::BesidePartner`]: ambition_combat::death_rules::ParticipantRecovery::BesidePartner
#[allow(clippy::too_many_arguments)]
pub fn return_a_fallen_participant(
    mut commands: Commands,
    recovery: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<
        ambition_combat::death_rules::ParticipantRecovery,
    >>,
    mut pending: ResMut<ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit>,
    boundary: Option<Res<ambition_platformer2d_core::ConfirmedFrameBoundary>>,
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    save: Option<Res<ambition_persistence::save::AmbitionGameSave>>,
    active_tuning: Res<ae::ActiveMovementTuning>,
    feel_tuning: Res<FeelTuning>,
    live_roots: Query<
        &ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
    custody: Query<(Entity, &ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf)>,
    mut players: Query<
        (
            Entity,
            Option<&ambition_combat::death_rules::DeathInterlude>,
            Has<ambition_combat::death_rules::OutOfPlay>,
            Has<ambition_platformer2d_shared_tangle::markers::PrimaryPlayer>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            ae::BodyClusterQueryData,
            &mut ambition_platformer2d_core::movement::MotionModel,
            &mut ambition_characters::actor::BodyAnimFacts,
            &mut ambition_characters::actor::BodyCombat,
            Option<&mut ambition_platformer2d_shared_tangle::safe_position::PlayerSafetyState>,
            Option<&mut ambition_characters::actor::BodyHealth>,
            Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
            Option<&ambition_characters::control::DrivingParticipant>,
        ),
        With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
    >,
) {
    // Who plays on, and where; and the primary, if it is in play.
    let mut held_rooms = Vec::new();
    let mut primary_in_play = None;
    let mut partners = Vec::new();
    for (body, _, out_of_play, is_primary, room, cluster, _, _, _, _, _, sim_id, _) in &players {
        if out_of_play {
            continue;
        }
        held_rooms.push(room.copied());
        partners.push((body, cluster.kinematics.pos, room.copied(), sim_id.cloned()));
        if is_primary {
            primary_in_play = Some((cluster.kinematics.pos, room.copied()));
        }
    }
    let beside_partner = recovery
        .as_deref()
        .is_some_and(|rule| **rule == ambition_combat::death_rules::ParticipantRecovery::BesidePartner);
    let live: Vec<_> = live_roots.iter().copied().collect();
    let edges: Vec<(Entity, Entity)> = custody.iter().map(|(entity, held)| (entity, held.custodian)).collect();
    // Where a body that comes back in `room` stands.
    let respawn_in = |room: ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance| -> Option<ae::Vec2> {
        let rooms = rooms.as_ref()?;
        let spec = rooms.rooms().spec(rooms.definition_in(room.0)?);
        Some(match save.as_ref().and_then(|save| save.data().checkpoint().filter(|checkpoint| checkpoint.room_id == spec.id)) {
            Some(checkpoint) => ae::Vec2::new(checkpoint.x as f32, checkpoint.y as f32),
            None => spec.world.spawn,
        })
    };
    for (
        body,
        window,
        out_of_play,
        is_primary,
        room,
        mut cluster_item,
        mut motion_model,
        mut anim,
        mut combat,
        safety,
        health,
        sim_id,
        driver,
    ) in &mut players
    {
        let fallen = out_of_play && window.is_some_and(|window| !window.open() && !window.consequence_pending);
        let stranded = !is_primary && !out_of_play && room.is_some_and(|room| !live.contains(&room.0));
        if !fallen && !stranded {
            continue;
        }
        let shared = fallen && room.is_some_and(|room| held_rooms.contains(&Some(*room)));
        // Beside a partner: the first in play in its own room, else the first
        // in play anywhere (the order is the query's, the same on every peer).
        let partner = (fallen && beside_partner)
            .then(|| {
                partners.iter().find(|(other, _, other_room, _)| *other != body && *other_room == room.copied())
                    .or_else(|| partners.iter().find(|(other, ..)| *other != body))
            })
            .flatten();
        if let (Some((_, _, Some(partner_room), Some(partner_id))), false) = (partner, shared) {
            // Into the partner's room first. Refused while another operation
            // holds the slot: asked again on a later tick, out of play.
            let target = rooms.as_ref().and_then(|rooms| {
                rooms.definition_in(partner_room.0).map(|definition| rooms.rooms().spec(definition).id.clone())
            });
            if let (Some(target_room), Some(sim_id), Some(room), true) = (target, sim_id, room, pending.peek().is_none()) {
                use ambition_platformer2d_session::lifecycle_commit as commit;
                let _ = pending.record(
                    boundary.as_deref().map_or(0, |boundary| boundary.current),
                    commit::LifecycleIntent::Transition(commit::RoomTransitionIntent {
                        disposition: Default::default(),
                        source_zone: None,
                        initiator: commit::RoomBodyTransfer {
                            requirement: commit::BodyTransferRequirement::Present,
                            subject: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(sim_id.clone(), Some(room.0)),
                            arrival: commit::RoomArrival::NearBody(
                                ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(partner_id.clone(), Some(partner_room.0)),
                            ),
                            participant: driver.map(|driver| driver.0),
                        },
                        companions: Vec::new(),
                        target_room,
                        edge_exit: false,
                        zone_sfx: None,
                    }),
                );
            }
            continue;
        }
        let at = if let (true, Some((_, partner_at, ..))) = (shared, partner) {
            // Beside the partner it shares the room with.
            *partner_at
        } else if shared {
            // Alone, in its own room, which goes on as it is.
            let Some(at) = room.copied().and_then(respawn_in) else { continue };
            at
        } else if stranded {
            let Some((at, Some(primary_room))) = primary_in_play else { continue };
            for moving in ambition_platformer2d_shared_tangle::lifecycle::custody_closure([body], &edges) {
                commands.entity(moving).insert(primary_room);
            }
            at
        } else {
            // Alone in its room, or in a wipe: its restore brings it back.
            continue;
        };
        let mut clusters = cluster_item.as_clusters_mut();
        if stranded {
            ae::movement::transit_body(
                &mut motion_model,
                &mut clusters,
                at,
                ae::movement::TransitVelocity::Zero,
            );
            if let Some(mut safety) = safety {
                safety.last_safe_pos = at;
            }
            continue;
        }
        // Raises the restart latch, and the restart clears `OutOfPlay`.
        ambition_characters::actor::restart_body(
            &mut motion_model,
            &mut clusters,
            &mut combat,
            at,
            ae::ResetFacing::Keep,
            active_tuning.0.air_jumps,
        );
        if let Some(mut safety) = safety {
            safety.last_safe_pos = at;
        }
        anim.reset();
        combat.damage_invuln_timer = feel_tuning.hazard_respawn_invulnerability_time;
        combat.hit_flash = feel_tuning.reset_flash_time;
        if let Some(mut health) = health {
            health.reset();
        }
    }
}

/// Registers the replay TRANSACTION — admission, then consequences — and
/// anchors the two content slots around it. Part of
/// [`crate::PlatformerEnginePlugins`], so every host (the Ambition app, the
/// standalone demo binaries, the shell-hosted demos) admits a replay through
/// the same system.
pub struct RoomReplaySchedulePlugin;

impl Plugin for RoomReplaySchedulePlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            (
                admit_room_replay.in_set(RoomReplayAdmission),
                return_the_replay_subject_to_spawn.in_set(RoomReplayConsequences),
            )
                .chain()
                .in_set(Platformer2dSimulationPhase::PlayerInput)
                // EXACTLY equivalent to the `.before(InputTimersAdvanced)` this
                // replaces, not merely stricter: that system is the FIRST element
                // of the tuple that gets `.chain().in_set(PlayerInputSet::Device)`,
                // so being before it is being before all of Device.
                .before(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::Device),
        );
        // The seat return reads `InCustodyOf` (what the seat holds moves with
        // it), which is derived and not rolled back, so it runs after both of
        // its derivers: on a resimulated frame, before them, it reads the
        // latest forward frame's custody.
        app.add_systems(
            sim,
            return_a_fallen_participant
                .after(ambition_platformer2d_shared_tangle::schedule::ItemPickupSet::CoreHeldItems)
                .after(ambition_platformer2d_shared_tangle::lifecycle::BodyCustodySettled),
        );
        // ⭐ THE ORDER THE TRANSACTION'S MEANING REQUIRES, AND IT INVERTED.
        //
        //   emit the request  →  ADMIT it  →  clear what the admitted replay
        //                                     invalidates  →  rebuild the room
        //
        // Content's per-attempt reset used to run BEFORE the consumer, on the
        // REQUEST — which is how a boss arena advanced its heavy-object cycle
        // and a persisted "cleared" record got retracted for a replay that had
        // not been admitted and might never happen. It now runs after admission
        // and reads `RoomReplayAdmitted`.
        //
        // `ContentDialogueFollowupSet` gets its PHASE home from
        // `PlayerSchedulePlugin`; this owns the semantic order between the four.
        app.configure_sets(
            sim,
            (
                ambition_platformer2d_shared_tangle::lifecycle::ContentDialogueFollowupSet,
                RoomReplayAdmission,
                ambition_platformer2d_shared_tangle::lifecycle::ContentRoomReplayResetSet,
                RoomReplayConsequences,
            )
                .chain(),
        );
        // The generic boss road's half of an admitted replay: every boss
        // family's defeat since the last checkpoint, in the replay's live room,
        // is retracted (BOSS-REPLAY-RETRACTION, Q56). A host can omit the
        // boss plugin, so the state and the message this system uses are also
        // registered here (registration is idempotent).
        app.init_resource::<ambition_combat::defeats_since_checkpoint::BossDefeatsSinceCheckpoint>()
            .add_message::<ambition_combat::defeats_since_checkpoint::BossDefeatRetracted>()
            .add_systems(
            sim,
            ambition_boss_encounter::retract_boss_defeats_on_replay
                .run_if(ambition_combat::events::a_replay_is_admitted)
                .in_set(ambition_combat::defeats_since_checkpoint::BossDefeatRetraction)
                .in_set(ambition_platformer2d_shared_tangle::lifecycle::ContentRoomReplayResetSet),
        );
        // The room of a checkpoint restore is built before that retraction
        // runs, from the save it will leave: a boss it takes back is built
        // alive. A New Game's save is wiped by the session.
        ambition_platformer2d_construction::register_commit_fact_source(
            app,
            "resource.boss_defeats_since_checkpoint",
            |world, moment, facts| {
                if let ambition_platformer2d_construction::CommitMoment::AfterTheRestore(replay) = moment {
                    facts.edit_save(|save| {
                        ambition_boss_encounter::retract_in_a_copy_what_a_restore_retracts(world, replay, save);
                    });
                }
            },
        );
        // THE SAME TWO, FOR A CHECKPOINT RESTORE, run by its publication
        // (`ambition_combat::events::RestoreConsequences`). The schedule and its
        // order are declared here, beside the replay transaction they mirror.
        use ambition_combat::events::{RestoreConsequenceSet, RestoreConsequences};
        app.init_schedule(RestoreConsequences);
        app.configure_sets(
            RestoreConsequences,
            (
                RestoreConsequenceSet::ReplayContent,
                RestoreConsequenceSet::Subject,
                RestoreConsequenceSet::RoomReset,
                RestoreConsequenceSet::Gameplay,
            )
                .chain(),
        );
        app.add_systems(
            RestoreConsequences,
            (
                return_the_replay_subject_to_spawn.in_set(RestoreConsequenceSet::Subject),
                ambition_boss_encounter::retract_boss_defeats_on_replay
                    .in_set(ambition_combat::defeats_since_checkpoint::BossDefeatRetraction)
                    .in_set(RestoreConsequenceSet::ReplayContent),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⭐⭐ THE WIRING, not the primitive.
    ///
    /// `camera_ease`'s own test proves `snap_after_placement` sets the timer;
    /// it stays GREEN with this call site deleted, which is a test that pins the
    /// FUNCTION and not the WIRING. This one drives the real `reset_sandbox`
    /// and asks what the CAMERA was left holding.
    ///
    /// ⛔ AND THE ASSERTION IS ORDERED AGAINST `blink_cam.reset()`. The defect
    /// was never a missing feature — the snap mechanism has existed since door
    /// transitions — it was that the reset cleared it on the one teleport that
    /// most needed it. A test that only checked "the timer is positive" without
    /// the reset in the path would pass against the bug.
    #[test]
    fn a_sandbox_reset_leaves_the_camera_asking_to_snap() {
        let mut app = App::new();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.add_message::<ambition_time::time_control::ClockResetRequest>();
        app.init_resource::<ambition_sfx::SfxEmissionContext>();

        // The camera state a body carries, with a blink running so the reset has
        // something real to clear.
        let mut blink_cam =
            ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState::default();
        blink_cam.blink_in_timer = 0.4;
        app.insert_resource(Probe {
            blink_cam,
            snapped: 0.0,
        });

        app.add_systems(Update, drive_one_reset);
        app.update();

        let probe = app.world().resource::<Probe>();
        assert_eq!(
            probe.blink_cam.blink_in_timer, 0.0,
            "the reset did not clear the blink, so it is not the reset this test \
             thinks it is driving"
        );
        assert!(
            probe.snapped > 0.0,
            "a body put back at spawn left the camera with no snap request, so it \
             EASES to a position that teleported — Jon measured 440px over about \
             forty ticks"
        );
    }

    #[derive(Resource)]
    struct Probe {
        blink_cam: ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState,
        snapped: f32,
    }

    /// One real `reset_sandbox` call, with the writers a world supplies.
    fn drive_one_reset(
        mut probe: ResMut<Probe>,
        mut sfx: ambition_sfx::SfxWriter,
        mut vfx: ambition_vfx::vfx::VfxWriter,
        mut clock_resets: MessageWriter<ambition_time::time_control::ClockResetRequest>,
    ) {
        // A room with one floor and a spawn away from where the body starts, so
        // the reset is a real teleport rather than a no-op.
        let world = ae::World {
            name: "reset wiring".to_string(),
            size: ae::Vec2::new(1600.0, 900.0),
            spawn: ae::Vec2::new(120.0, 800.0),
            blocks: (vec![ae::world::Block::solid(
                "floor",
                ae::Vec2::new(0.0, 848.0),
                ae::Vec2::new(1600.0, 48.0),
            )]).into(),
            water_regions: Vec::new(),
            climbable_regions: Vec::new(),
            chains: (Vec::new()).into(),
            edges: Default::default(),
            one_way_yields: true,
        };
        let mut scratch = ae::BodyClusterScratch::new_with_abilities(
            ae::Vec2::new(400.0, 400.0),
            ae::AbilitySet::sandbox_all(),
        );
        let mut model = ae::MotionModel::default();
        let mut safety =
            ambition_platformer2d_shared_tangle::safe_position::PlayerSafetyState::default();
        let mut anim = ambition_characters::actor::BodyAnimFacts::default();
        let mut combat = ambition_characters::actor::BodyCombat::default();
        let mut gestures = ambition_characters::control::SlotGestures::default();
        let mut blink_cam = probe.blink_cam;
        {
            let mut clusters = scratch.as_mut();
            super::reset_sandbox(
                &world,
                &mut sfx,
                &mut vfx.for_room(None),
                &mut model,
                &mut clusters,
                Some(&mut clock_resets),
                Some(&mut safety),
                &mut anim,
                &mut combat,
                None,
                &mut gestures,
                Some(&mut blink_cam),
                ae::DEFAULT_TUNING,
                ambition_combat::feel::FeelTuning::default(),
            );
        }
        probe.snapped = blink_cam.camera_snap_timer;
        probe.blink_cam = blink_cam;
    }
}

#[cfg(test)]
mod subjectless_replay_tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{
        ActiveSessionScope,
    };

    fn room_set(room_id: &str) -> ambition_platformer2d_world::rooms::RoomSet {
        let world = ae::World {
            name: room_id.to_string(),
            size: ae::Vec2::new(640.0, 480.0),
            spawn: ae::Vec2::new(64.0, 400.0),
            blocks: (vec![ae::world::Block::solid(
                "floor",
                ae::Vec2::new(0.0, 440.0),
                ae::Vec2::new(640.0, 40.0),
            )]).into(),
            water_regions: Vec::new(),
            climbable_regions: Vec::new(),
            chains: (Vec::new()).into(),
            edges: Default::default(),
            one_way_yields: true,
        };
        ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
            room_id,
            vec![ambition_platformer2d_world::rooms::RoomSpec::new(
                room_id, world,
            )],
            Vec::new(),
        )
    }

    /// ✔ A REPLAY WITH NO CONTROLLED BODY OWNS THE SLOT IT ADMITS ON.
    ///
    /// `RoomReplayAdmitted`'s doc promised for a long time that an admitted
    /// replay *"owns the one pending-commit slot, and the room WILL be
    /// rebuilt"*, and on the `None` arm that was false: `admit_room_replay`
    /// constructed its own `Admission::Admitted`, recorded NOTHING, logged
    /// *"clearing the attempt, not rebuilding"*, and wrote the message anyway —
    /// so every consequence hanging off it (attempt-residue retirement, gravity
    /// reset, portal policy) ran for an operation that never acquired lifecycle
    /// ownership.
    ///
    /// ⭐ REACHABLE, not theoretical: `ControlledSubject` is `None` for one frame
    /// after `settle_until_session_world` returns, so a headless or tooling
    /// composition pressing reset in that window takes exactly this arm. That
    /// window is what made D-SFX-RESET-RED take five wrong hypotheses to find.
    ///
    /// ⭐ THIS TEST DOCUMENTED THE DEFECT BEFORE IT FORBADE IT, in the same shape
    /// as `a_blocked_strike_is_still_recorded_as_a_connection` did for
    /// D-CANCEL-ONBLOCK. The second assertion below is the one that inverted
    /// when v146 landed `LifecycleIntent::ReconstituteRoom`: the slot is now
    /// taken, so a bodyless replay that LOSES the race to another lifecycle
    /// operation is refused outright instead of half-running.
    #[test]
    fn a_subjectless_replay_records_a_reconstitution_and_owns_the_slot() {
        let mut app = App::new();
        app.add_message::<ambition_platformer2d_session::reset::RoomReplayRequested>();
        app.add_message::<RoomReplayAdmitted>();
        app.init_resource::<ActiveSessionScope>();
        app.world_mut().resource_mut::<ActiveSessionScope>().begin();
        app.init_resource::<
            ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit,
        >();
        ambition_platformer2d_world::rooms::insert_room_set(app.world_mut(), room_set("central"));
        // ⛔ NO `ControlledSubject` RESOURCE AT ALL — the composition this arm is
        // about. Inserting `ControlledSubject(None)` would test the same branch;
        // omitting it also proves the `Option<Res<..>>` reaches it.
        app.add_systems(Update, admit_room_replay);
        app.world_mut().write_message(
            ambition_platformer2d_session::reset::RoomReplayRequested::manual(),
        );
        app.update();

        let world = app.world_mut();
        let messages = world.resource::<bevy::prelude::Messages<RoomReplayAdmitted>>();
        let mut cursor = messages.get_cursor();
        let admitted: Vec<_> = cursor.read(messages).cloned().collect();
        assert_eq!(
            admitted.len(),
            1,
            "the premise changed: a bodyless replay no longer admits at all, so \
             this arm measures nothing"
        );
        assert!(
            admitted[0].subject.is_none(),
            "the fixture accidentally supplied a subject"
        );

        let pending = app.world().resource::<
            ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit,
        >();
        let recorded = pending.peek().map(|pending| pending.kind.clone());
        assert_eq!(
            recorded,
            Some(
                ambition_platformer2d_session::lifecycle_commit::LifecycleIntent::ReconstituteRoom(
                    ambition_platformer2d_session::lifecycle_commit::RoomReconstitutionIntent {
                        target_room: "central".to_string(),
                    },
                )
            ),
            "a bodyless replay must OWN the pending slot, naming the room it \
             will rebuild — admitting without recording is D-REPLAY-NOSUBJECT"
        );
    }

    /// A replay asked for while another lifecycle operation owns the pending
    /// slot is refused: no `RoomReplayAdmitted` is written, so no consequence
    /// that hangs off it (the subject's return to spawn, the attempt-residue
    /// sweep, content's per-attempt resets) runs, and the incumbent keeps the
    /// slot.
    #[test]
    fn a_replay_refused_by_the_lifecycle_slot_admits_nothing() {
        use ambition_platformer2d_session::lifecycle_commit::{
            LifecycleIntent, PendingLifecycleCommit, RoomReconstitutionIntent,
        };
        let mut app = App::new();
        app.add_message::<ambition_platformer2d_session::reset::RoomReplayRequested>();
        app.add_message::<RoomReplayAdmitted>();
        app.init_resource::<ActiveSessionScope>();
        app.world_mut().resource_mut::<ActiveSessionScope>().begin();
        app.init_resource::<PendingLifecycleCommit>();
        ambition_platformer2d_world::rooms::insert_room_set(app.world_mut(), room_set("central"));
        let incumbent = LifecycleIntent::ReconstituteRoom(RoomReconstitutionIntent {
            target_room: "somebody_elses_room".to_string(),
        });
        assert!(
            app.world_mut()
                .resource_mut::<PendingLifecycleCommit>()
                .record(0, incumbent.clone())
                .admitted(),
            "the incumbent takes the empty slot"
        );
        app.add_systems(Update, admit_room_replay);
        app.world_mut().write_message(
            ambition_platformer2d_session::reset::RoomReplayRequested::manual(),
        );
        app.update();

        let messages = app.world().resource::<bevy::prelude::Messages<RoomReplayAdmitted>>();
        let mut cursor = messages.get_cursor();
        assert_eq!(
            cursor.read(messages).count(),
            0,
            "a replay refused by the slot announced itself, so its consequences run \
             for an operation that never happens"
        );
        assert_eq!(
            app.world().resource::<PendingLifecycleCommit>().peek().map(|pending| pending.kind.clone()),
            Some(incumbent),
            "the refused replay displaced the operation that owned the slot"
        );
    }
}
