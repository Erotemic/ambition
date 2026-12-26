//! Bevy systems that drive room state from the data types in sibling modules.
//!
//! Ticks gate-portal phases (`tick_portal_phases_system`) and detects room
//! transitions. The portal sprite/ring PRESENTATION
//! systems live render-side (`ambition_render::rendering::
//! gate_portal_visuals`, E4 slices 10+20) and consume the phase registry;
//! pure-data types/phase logic live in `gate_portal`/`metadata`/`room_graph`.

use bevy::prelude::{Entity, MessageWriter, Query, Res, ResMut, Without};

use ambition_platformer2d_core as ae;
use ambition_platformer2d_world::rooms::{
    GatePortalPhases, GatePortalRegistry, LoadingZoneActivation, RoomSet,
    RoomSfxId,
    tick_gate_portal_phase,
};
use ambition_time::WorldTime;

/// Advance every registered portal's phase based on its controlling
/// switch's state + the per-phase timer. Pure state update — sprite
/// visibility + ring rotation are downstream presentation systems.
///
/// The switch's "true / false" state is what tells the portal what
/// it *should* be doing (boot or shutdown); the portal still runs
/// its own one-shot Opening / Closing animations between Off and
/// On, so the traversal check (only `On` allows it) remains stable
/// even when the switch flickers.
///
/// this runs in the SIM schedule — `GgrsSchedule` under the shipped
/// rollback host — so every line below executes on speculative frames and is
/// re-executed on resimulation. The switch it integrates lives in the
/// rollback-registered `AmbitionGameSave`; the integral it produces lives in the
/// rollback-registered [`GatePortalPhases`]. Both halves must rewind together or
/// the portal opens on a different frame for each peer, and
/// `detect_room_transition_system` below turns that into a room transition one
/// peer takes and the other refuses.
///
/// A portal belongs to the live room whose spec has its zone. During a room
/// replay only that room's portals tick (`RoomReplay::allows`): the other
/// rooms already ran these ticks. Each change is logged in
/// `GatePortalPhasesInRooms`, so a rewind of the room puts its phases back
/// before the replay runs them again.
pub fn tick_portal_phases_system(
    world_time: Res<WorldTime>,
    // A switch as the portal's room reads it: its own held write where
    // rooms rewind alone (CW3), or the save's.
    (save, held_save): (
        Res<ambition_persistence::save::AmbitionGameSave>,
        ambition_platformer2d_shared_tangle::lifecycle::HeldSaveView,
    ),
    portals: Res<GatePortalRegistry>,
    network: Res<ambition_platformer2d_world::rooms::GateNetworkState>,
    mut phases: ResMut<GatePortalPhases>,
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    replay: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
    tick: Option<Res<ambition_time::SimTick>>,
    mut log: Option<ResMut<ambition_platformer2d_world::rooms::GatePortalPhasesInRooms>>,
) {
    // Scaled dt — pause / hitstop / bullet-time naturally freezes
    // or slows the portal boot/shutdown sequence so the ring spin
    // and one-shot anims stay in sync with everything else.
    let dt = world_time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    // iteration order over the authored map is arbitrary and that is FINE:
    // each portal's tick reads only its own switch and writes only its own
    // phase, so no portal can observe another's update. Nothing here folds an
    // order-dependent accumulator.
    let live_specs = rooms.as_ref().map(|rooms| rooms.live_specs()).unwrap_or_default();
    let owner_of = |zone_id: &str| {
        live_specs
            .iter()
            .find(|(_, spec)| spec.loading_zones.iter().any(|zone| zone.id == zone_id))
            .map(|(live, _)| *live)
    };
    for (zone_id, config) in portals.iter() {
        let owner = owner_of(zone_id);
        if replay.as_ref().is_some_and(|replay| !replay.allows(owner)) {
            continue;
        }
        let commanded_on = match &config.command {
            ambition_platformer2d_world::rooms::GatePortalCommand::Switch(switch) => held_save.read_in(
                owner,
                &ambition_platformer2d_shared_tangle::lifecycle::SaveBit::Switch(switch.clone()),
                save.data().switch(switch),
            ),
            ambition_platformer2d_world::rooms::GatePortalCommand::Dialed => {
                network.holds_open(zone_id)
            }
        };
        let before = phases.phases.get(zone_id).copied();
        let phase = phases.phase_mut(zone_id);
        tick_gate_portal_phase(phase, commanded_on, dt);
        if before == Some(*phase) {
            continue;
        }
        if let (Some(log), Some(room), Some(tick)) = (log.as_deref_mut(), owner, tick.as_deref()) {
            log.record(ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 }, zone_id, before);
        }
    }
}

/// Advance every door lock's phase toward what its condition asks this tick
/// (`DoorLockWants`, asked just before by `ask_door_lock_conditions`), the
/// way [`tick_portal_phases_system`] advances portals: in the sim schedule,
/// only the replayed room's locks during a room replay, and each change
/// logged in `DoorLockPhasesInRooms` so a rewind of the room puts it back.
///
/// A lock seen for the first time starts where its condition puts it, open
/// or shut, with no animation: a room entered, or a session loaded, with its
/// bars already up shows them up.
pub fn tick_door_lock_phases_system(
    world_time: Res<WorldTime>,
    locks: Res<ambition_platformer2d_world::rooms::DoorLockRegistry>,
    wants: Option<Res<ambition_platformer2d_world::rooms::DoorLockWants>>,
    mut phases: ResMut<ambition_platformer2d_world::rooms::DoorLockPhases>,
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    replay: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
    tick: Option<Res<ambition_time::SimTick>>,
    mut log: Option<ResMut<ambition_platformer2d_world::rooms::DoorLockPhasesInRooms>>,
) {
    use ambition_platformer2d_world::rooms::DoorLockPhase;
    let dt = world_time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    let live_specs = rooms.as_ref().map(|rooms| rooms.live_specs()).unwrap_or_default();
    let owner_of = |zone_id: &str| {
        live_specs
            .iter()
            .find(|(_, spec)| spec.loading_zones.iter().any(|zone| zone.id == zone_id))
            .map(|(live, _)| *live)
    };
    for (zone_id, lock) in locks.iter() {
        let owner = owner_of(zone_id);
        if replay.as_ref().is_some_and(|replay| !replay.allows(owner)) {
            continue;
        }
        let wants_open = wants.as_ref().and_then(|wants| wants.by_zone.get(zone_id)).copied().unwrap_or(false);
        let before = phases.phases.get(zone_id).copied();
        let phase = phases.phase_mut(zone_id);
        match before {
            None => *phase = if wants_open { DoorLockPhase::Open } else { DoorLockPhase::Locked },
            Some(_) => ambition_platformer2d_world::rooms::tick_door_lock_phase(phase, lock, wants_open, dt),
        }
        if before == Some(*phase) {
            continue;
        }
        if let (Some(log), Some(room), Some(tick)) = (log.as_deref_mut(), owner, tick.as_deref()) {
            log.record(ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 }, zone_id, before);
        }
    }
}

// The cooldown has one countdown for each seat the detector visits.
const _: () = assert!(
    ambition_platformer2d_shared_tangle::safe_position::RoomTransitionCooldown::SEATS
        == ambition_characters::control::SlotControls::MAX_SLOTS
);

/// A crossing through a zone, described without making the room it leads
/// to: the source-side facts, the destination address and its arrival.
struct ZoneCrossing {
    zone: ambition_platformer2d_world::rooms::LoadingZone,
    target_room: String,
    target_zone: String,
    arrival: crate::lifecycle_commit::RoomArrival,
    /// The far zone, when the destination is an authored room of the
    /// catalog (read, not made). A room a source resolves is made once, by
    /// the crossing's preparation, which finds the arrival zone there.
    far: Option<ambition_platformer2d_world::rooms::LoadingZone>,
}

/// The crossing through the zone `zone` of `definition` now: a gate ring's
/// live link, else the zone's live route ([`ZoneRoutes`]), else its authored
/// exit. `None` when it leads nowhere the set knows.
///
/// [`ZoneRoutes`]: ambition_platformer2d_world::rooms::ZoneRoutes
fn crossing_through(
    rooms: &RoomSet,
    definition: &ambition_platformer2d_world::rooms::LiveRoomDefinition,
    zone: &str,
    network: &ambition_platformer2d_world::rooms::GateNetworkState,
    routes: &ambition_platformer2d_world::rooms::ZoneRoutes,
) -> Option<ZoneCrossing> {
    let (target_room, target_zone) = routed_exit(rooms, definition, zone, network, routes)?;
    let zone = definition.spec().loading_zones.iter().find(|candidate| candidate.id == zone)?.clone();
    let catalog = rooms.room_index_by_id(&target_room).and_then(|index| rooms.definition(index));
    let (arrival, far) = match catalog {
        Some(target) => {
            let far = target.spec().loading_zones.iter().find(|far| far.id == target_zone)?.clone();
            (crate::lifecycle_commit::RoomArrival::At(target.arrival_at(&target_zone)?), Some(far))
        }
        None => (crate::lifecycle_commit::RoomArrival::Through(target_zone.clone()), None),
    };
    Some(ZoneCrossing { zone, target_room, target_zone, arrival, far })
}

/// Where the zone `zone` of `definition` leads, `(room address, zone)`, read
/// without resolving the room: what a per-tick reader asks. `None` when the
/// zone leads nowhere the set can resolve.
fn routed_exit(
    rooms: &RoomSet,
    definition: &ambition_platformer2d_world::rooms::LiveRoomDefinition,
    zone: &str,
    network: &ambition_platformer2d_world::rooms::GateNetworkState,
    routes: &ambition_platformer2d_world::rooms::ZoneRoutes,
) -> Option<(String, String)> {
    use ambition_platformer2d_world::rooms::ZoneRoute;
    let (room, to_zone) = match (network.route_from(zone), routes.route(definition.id(), zone)) {
        (Some(link), _) => (link.far_room.to_string(), link.far.to_string()),
        (None, Some(ZoneRoute::To { room, zone })) => (room.clone(), zone.clone()),
        (None, Some(ZoneRoute::Closed | ZoneRoute::Calls)) => return None,
        (None, None) => definition.exit_through(zone).map(|exit| (exit.to_room.clone(), exit.to_zone.clone()))?,
    };
    (rooms.room_index_by_id(&room).is_some() || rooms.sources().owner_of(&room).is_some()).then_some((room, to_zone))
}

/// Detect a loading-zone overlap and RECORD the crossing it describes. The host
/// opens a readiness transaction from that record while the current room remains
/// authoritative; the actual room load (despawn old, spawn new, place the
/// recorded body at its arrival) commits only later, once the transaction
/// authorizes it — and, on a rollback host, once the recording frame is
/// confirmed.
///
/// Attacks may still advance on the detection frame, but replay fixtures confirm
/// player-position determinism because attacks do not push the player.
///
/// Gated by `crossings_allowed` at the registration site: transitions must not
/// fire while paused. In dialogue only a side exit that the scene goes on
/// through does: a train carries the talkers out of the room. The host coordinator is unconditional and
/// is a no-op when no transition transaction is active.
pub fn detect_room_transition_system(
    // The room the crossing body is in: its own live room's definition, so
    // with two live rooms each body crosses its own room's zones (OW1 cut 6a).
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    sim_state: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<
        ambition_platformer2d_shared_tangle::safe_position::RoomTransitionCooldown,
    >,
    // Whether a zone lets a body through now: its gate portal and its lock.
    admission: ambition_platformer2d_world::rooms::CrossingAdmission,
    // Each ring supplies its current route. A crossing resets its idle timer.
    // A mechanism's zone (a lift's doors) supplies its live route.
    // The gates that stand in each live room now.
    (mut network, zone_routes, overlays): (
        ResMut<ambition_platformer2d_world::rooms::GateNetworkState>,
        Option<Res<ambition_platformer2d_world::rooms::ZoneRoutes>>,
        Query<
            (
                &ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
                &ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay,
            ),
            bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
        >,
    ),
    // The transition subjects are the DRIVEN bodies, one per seat: if a driven
    // body (home avatar or possessed actor) enters an exit/door, THAT body
    // transitions. Future door restrictions gate on body properties
    // (size/shape/locomotion), never on "is this the home avatar". Nobody
    // driving means nobody crosses.
    drivers: Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
    mut slot_gestures: ResMut<ambition_characters::control::SlotInteractionState>,
    // Use the movement kernel's `SweepSample` for boundary crossings because collision may zero
    // velocity at time of impact — which is exactly when `vel * dt` lies, so a body without a
    // sample travelled nothing rather than a straight line.
    bodies: Query<
        (
            &ambition_platformer2d_core::BodyKinematics,
            Option<&ae::SweepSample>,
            Option<&ambition_characters::control::DrivingParticipant>,
            // A body in a passage is already going through a door.
            bevy::prelude::Has<super::passage::ZonePassage>,
            Option<&ambition_platformer2d_core::BodyFlightState>,
            // Something carries it: a ship it flies.
            bevy::prelude::Has<ambition_platformer2d_core::PoseOwnedExternally>,
        ),
        Without<ambition_combat::death_rules::OutOfPlay>,
    >,
    // The triggering body's rollback-stable identity, recorded into the deferred transition so
    // the confirmed commit transports the body that CROSSED the exit — not whatever is
    // controlled later, after a possession change.
    // Its live identity: the stable id in the live room it crosses from, so
    // the commit finds this body and not another instance's with the same id.
    sim_ids: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    // Track B: under a rollback host, defer the transition instead of engaging the
    // (not-rollback-registered) multi-tick load machine on a speculative frame.
    // And the step now running: a body's path is read only if it is this
    // step's (M1a); a body whose step was skipped did not travel it now.
    (boundary, tick, mode): (
        Option<Res<ae::ConfirmedFrameBoundary>>,
        Option<Res<ambition_time::SimTick>>,
        Option<Res<bevy::prelude::State<ambition_platformer2d_shared_tangle::schedule::GameMode>>>,
    ),
    mut pending_lifecycle: ResMut<crate::lifecycle_commit::PendingLifecycleCommit>,
    // What each seat's press is selected for, at the input cut.
    selection: Option<Res<ambition_platformer2d_interaction::InteractSelection>>,
    // A room whose game plays passages: a door or a gate starts one, and the
    // passage records the crossing when its going-in ends (`passage`).
    passage_rules: ambition_platformer2d_world::governing_rules::RulesOf<super::passage::ZonePassageRules>,
    mut commands: bevy::prelude::Commands,
    mut sfx: ambition_sfx::SfxWriter,
    mut parties: Query<
        (&mut crate::party_travel::PartyTravel, &crate::participants::SessionParticipants),
        bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::SessionRoot>,
    >,
) {
    use ambition_platformer2d_core::party_controls::PartyTravelMode;
use crate::party_travel::{PartyAdmission, PartyExit, PartyVote};
    let zone_routes = zone_routes.as_deref().unwrap_or(&ambition_platformer2d_world::rooms::NO_ZONE_ROUTES);
    let talking = mode.is_some_and(|mode| *mode.get() == ambition_platformer2d_shared_tangle::schedule::GameMode::Dialogue);
    let mut party = parties.single_mut().ok();
    let members = party.as_ref().filter(|(party, _)| party.rules().mode != PartyTravelMode::Independent)
        .map(|(party, admitted)| party.members(admitted)).unwrap_or_default();
    if let Some((party, _)) = party.as_mut() {
        if party.has_votes() { party.retain_votes(|slot, vote| {
            use ae::AabbExt as _;
            if !members.contains(&slot) { return false; }
            let Some(entity) = ambition_platformer2d_actor::control::body_driving_seat(&drivers, slot)
                else { return false; };
            if sim_ids.id_of(entity).as_ref() != Some(&vote.body)
                || rooms.live().of(entity) != vote.body.room { return false; }
            let Ok((kin, _, _, in_passage, _, _)) = bodies.get(entity) else { return false; };
            if in_passage { return false; }
            let Some(definition) = rooms.definition_of(entity) else { return false; };
            let Some(zone) = rooms.rooms().spec(definition).loading_zones.iter()
                .find(|zone| zone.id == vote.exit.zone) else { return false; };
            if !kin.aabb().strict_intersects(zone.aabb)
                || !admission.lets_through(&zone.id) { return false; }
            routed_exit(rooms.rooms(), definition, &zone.id, &network, zone_routes).is_some_and(|(room, to_zone)|
                to_zone == vote.exit.target_zone && room == vote.exit.target_room)
        }); }
    }
    // Each seat's driven body crosses the doors of its own live room, in slot
    // order (OW1). The intent slot holds one crossing, so the first crossing
    // admitted is this tick's, and another seat asks again on a later tick.
    for index in 0..ambition_characters::control::SlotControls::MAX_SLOTS {
        let seat = ambition_characters::control::PlayerSlot(index as u8);
        // A seat that has just crossed waits out its own cooldown. Another
        // seat's crossing does not hold this one (OW1, customer 2).
        if sim_state.holds(index) {
            continue;
        }
        let Some(subject_entity) = ambition_platformer2d_actor::control::body_driving_seat(&drivers, seat) else {
            continue;
        };
        let Ok((kin, sweep, driver, in_passage, flight, carried)) = bodies.get(subject_entity) else {
            continue;
        };
        if in_passage {
            continue;
        }
        let Some(definition) = rooms.definition_of(subject_entity) else {
            continue;
        };
        // CC2 (§3.3): sweep the body's frame path into the zone so a fast body
        // can't tunnel an overlap-fire (`Walk`) loading zone between frames. The
        // discrete standing-in-it case is `delta == 0`, preserved exactly — a body
        // that did not move produces a zero-length sample and the test degrades to
        // the overlap it always was. The path is read whole — its own end box and
        // segment — and only when it ends where the body is; otherwise the body is
        // tested where it stands.
        let (path_end, delta) = sweep
            .and_then(|sample| sample.ending_at(kin.pos))
            .filter(|sample| tick.as_ref().is_none_or(|now| sample.of_step(now.get()).is_some()))
            .map_or((kin.aabb(), ae::Vec2::ZERO), |path| {
                (path.end_aabb(), path.delta())
            });
        let voted_zone = party.as_ref().and_then(|(party, _)| party.vote(seat)).map(|vote| vote.exit.zone.as_str());
        let wants_interact = slot_gestures.get(seat).buffered() || voted_zone.is_some();
        // A zone's edge is its authored link, or, for a gate ring, its live
        // link: the far ring a terminal dialed. A ring with no link has no
        // edge, and its portal is shut.
        // A body that leaves through the open edge beside an edge exit's
        // doorway crosses through that exit (`edge_seam`), keeping its place.
        let mut via_seam = false;
        let source_zone = match voted_zone {
            Some(id) => rooms.rooms().spec(definition).loading_zones.iter().find(|zone| zone.id == id),
            None => rooms.rooms().zone_for_player(definition, path_end, delta, wants_interact).or_else(|| {
                use ae::AabbExt as _;
                let spec = rooms.rooms().spec(definition);
                // Only a body at an edge of the room can be leaving through one.
                const NEAR_EDGE: f32 = 48.0;
                let size = spec.world.size;
                if path_end.left() > NEAR_EDGE && path_end.right() < size.x - NEAR_EDGE
                    && path_end.top() > NEAR_EDGE && path_end.bottom() < size.y - NEAR_EDGE
                {
                    return None;
                }
                let zone = spec.loading_zones.iter().find(|zone| {
                    ambition_platformer2d_world::rooms::edge_seam(zone, &spec.loading_zones, &spec.world)
                        .is_some_and(|seam| ae::cast::aabb_path_contacts(path_end.center(), path_end.half_size(), delta, seam))
                        && zone.passed_by(size.x, path_end)
                })?;
                via_seam = true;
                Some(zone)
            }),
        };
        // A gate that stands in an opening shuts it. The path test alone
        // does not know this: a body pressed on the gate touches the zone
        // behind it, and a blow that drives the body there would take it out.
        if let Some(zone) = source_zone.filter(|zone| voted_zone.is_none() && zone.activation != LoadingZoneActivation::Door) {
            let live = rooms.live().of(subject_entity);
            let overlay = overlays.iter().find(|(room, _)| Some(**room) == live).map(|(_, overlay)| overlay);
            let gates: Vec<ae::Aabb> = overlay
                .into_iter()
                .flat_map(|overlay| {
                    overlay.gate_solids.iter().filter(|gate| {
                        !overlay.gate_passes.iter().any(|pass| pass.block == gate.name && pass.bodies.contains(&subject_entity))
                    })
                })
                .map(|gate| gate.aabb)
                .collect();
            if !gates.is_empty() {
                use ae::AabbExt as _;
                let spec = rooms.rooms().spec(definition);
                let seam = ambition_platformer2d_world::rooms::edge_seam(zone, &spec.loading_zones, &spec.world);
                let open = [Some(zone.aabb), seam].into_iter().flatten().any(|opening| {
                    ambition_platformer2d_world::rooms::open_beside_gates(opening, &gates)
                        .is_some_and(|open| ae::cast::aabb_path_contacts(path_end.center(), path_end.half_size(), delta, open))
                });
                if !open {
                    continue;
                }
            }
        }
        // A door whose live route is shut (a lift's doors while it moves, or
        // a landing the cabin is not at): the press is its owner's to answer,
        // and is spent on it, so one press has one answer.
        if let Some(zone) = source_zone.filter(|zone| {
            voted_zone.is_none()
                && network.route_from(&zone.id).is_none()
                && zone_routes.is_closed(definition.id(), &zone.id)
        }) {
            let pressed = matches!(zone.activation, LoadingZoneActivation::Door)
                && wants_interact
                && selection.as_deref().and_then(|selection| selection.of(subject_entity)).is_some_and(|selected| {
                    selected.operation.is_for_the_door()
                });
            if pressed {
                commands.write_message(ambition_platformer2d_world::rooms::ZoneRouteRefused {
                    room: definition.id().to_string(),
                    zone: zone.id.clone(),
                    body: subject_entity,
                });
                if let Some(gestures) = slot_gestures.get_mut(seat) { gestures.clear(); }
            }
            continue;
        }
        let routed = source_zone.and_then(|zone| crossing_through(rooms.rooms(), definition, &zone.id, &network, zone_routes));
        let Some(zone) = routed else {
            // `warn_once`: a stuck body re-enters this branch every tick, and the
            // situation is a standing one — the first report is the whole message.
            // and it costs nothing on the normal path: it runs only after the
            // swept test has already declined, and only for a body actually
            // overlapping an authored zone.
            //
            // Suppressing that silences the instrument in its own founding scenario.
            //
            //  WARN when the press HAPPENED and nothing moved (unambiguous), DEBUG
            // when it did not (ordinary, and still one log level away). Every fact
            // stays in the message either way. `EdgeExit`/`Walk` need no press, so
            // they are anomalous whenever they are touched without transitioning.
            use ae::AabbExt as _;
            if let Some(touching) = rooms
                .rooms()
                .spec(definition)
                .loading_zones
                .iter()
                .find(|zone| kin.aabb().strict_intersects(zone.aabb))
            {
                let ordinary_unpressed = !wants_interact
                    && matches!(
                        touching.activation,
                        ambition_platformer2d_world::rooms::LoadingZoneActivation::Door
                    );
                if ordinary_unpressed {
                    bevy::log::debug_once!(
                        target: "crate::rooms",
                        "the controlled body is touching `{}` (Door) and has not \
                         pressed interact — ordinary; raised to WARN once a press \
                         is buffered and the transition still does not fire.",
                        touching.id,
                    );
                    continue;
                }
                bevy::log::warn_once!(
                    target: "crate::rooms",
                    "the controlled body is TOUCHING loading zone `{}` ({:?}) and the \
                     transition did not fire. path delta = {:?} (sweep sample {}), \
                     interact buffered = {wants_interact}. A `Door` needs the press; \
                     an `EdgeExit` does not. A zero delta on a body that moved means \
                     the path is being reconstructed from a velocity collision has \
                     already zeroed.",
                    touching.id,
                    touching.activation,
                    delta,
                    if sweep.is_some() { "present" } else { "ABSENT" },
                );
            }
            continue;
        };
        // A talk goes on where the scene does, and only on a host that does not
        // stop the world for a crossing.
        if talking
            && (boundary.is_none()
                || zone.zone.presentation != ambition_platformer2d_world::rooms::LoadingZonePresentation::Continuous
                || !zone.zone.is_side_exit())
        {
            continue;
        }
        // A jump does not leave the sky: only a body that flies, or that
        // something carries, goes up through a boundary of scale.
        if zone.zone.presentation == ambition_platformer2d_world::rooms::LoadingZonePresentation::Boundary
            && zone.zone.aabb.min.y <= 0.0
            && !carried
            && !flight.is_some_and(|flight| flight.fly_enabled)
        {
            continue;
        }
        // A door takes the press only when the press is selected for it
        // (`select_interactions`, interaction I2): a body to talk to nearer
        // than the door, a switch or a chest in reach, or a mount a body on
        // foot can board takes it instead, and the door is used from its own
        // side. The press stays buffered, so the door is used on a later
        // tick when nothing else is selected.
        if voted_zone.is_none()
            && matches!(zone.zone.activation, LoadingZoneActivation::Door)
            && !selection.as_deref().and_then(|selection| selection.of(subject_entity)).is_some_and(|selected| {
                selected.operation.is_for_the_door()
            })
        {
            continue;
        }
        // A locked door refuses, and the press is spent on it: the game
        // answers the press (`DoorLockPressed`: a held key unlocks, anything
        // else rattles), so one press is one answer (DOOR-LOCKS). A locked
        // edge exit or walk zone needs no press and reports nothing here: it
        // is a wall (`contribute_loading_zone_walls`).
        if admission.is_locked(&zone.zone.id) {
            if voted_zone.is_none() && matches!(zone.zone.activation, LoadingZoneActivation::Door) {
                commands.write_message(ambition_platformer2d_world::rooms::DoorLockPressed {
                    zone: zone.zone.id.clone(),
                    body: subject_entity,
                    at: kin.pos,
                });
                if let Some(gestures) = slot_gestures.get_mut(seat) { gestures.clear(); }
            }
            continue;
        }
        // Portal check: if this zone is registered as a portal, the
        // portal's own phase must be `On` for traversal to be allowed.
        // The switch only commands the boot/shutdown sequence — the
        // portal itself runs the state machine. Non-portal zones pass
        // through unchanged.
        if !admission.lets_through(&zone.zone.id) {
            continue;
        }
        let zone_sfx = match zone.zone.activation {
            // The air has no door.
            _ if zone.zone.presentation == ambition_platformer2d_world::rooms::LoadingZonePresentation::Boundary => None,
            LoadingZoneActivation::Door => Some(RoomSfxId::new("world.door.open")),
            // Walk-through zones (mid-room portals and side-edge exits)
            // both use the portal-enter sfx — the door-open sound only
            // fits the discrete interact door beat.
            LoadingZoneActivation::EdgeExit | LoadingZoneActivation::Walk => {
                Some(RoomSfxId::new("world.portal.enter"))
            }
        };
        // Two descriptions of one crossing that disagreed about the body is exactly the fork exists
        // to close, so the refusal below is now universal: a body we cannot name is a crossing we
        // cannot describe, on any host.
        let Some(subject) = sim_ids.id_of(subject_entity) else {
            bevy::log::error_once!(
                "transition subject {:?} has no SimId; refusing an ambiguous crossing",
                subject_entity
            );
            continue;
        };
        // ONE description, recorded the same way on every host.
        //
        // Two descriptions of one crossing, and only the message opened the readiness transaction — so
        // the SHIPPED game, which composes the rollback host, changed rooms with no cover, no failure
        // reporting and no asset accounting. Now both hosts record the intent and the transaction is
        // its only consumer; they differ only in WHEN it is safe to act on, which is the frame stamped
        // here.
        //
        // the intent names the room by ID, so it needs the target's spec. A
        // failure here leaves the press buffered on purpose (the transition is still
        // wanted; we just cannot describe it yet), so this system re-runs every tick
        // the body stays on the exit — `_once` keeps a stuck exit out of the log.
        let selection = if members.contains(&seat) {
            if subject.room.is_none() { continue; }
            if party.as_ref().unwrap().0.rules().mode == PartyTravelMode::AllMembers {
                use ae::AabbExt as _;
                if !kin.aabb().strict_intersects(zone.zone.aabb) { continue; }
            }
            let vote = PartyVote { body: subject.clone(), exit: PartyExit {
                zone: zone.zone.id.clone(), target_room: zone.target_room.clone(), target_zone: zone.target_zone.clone(),
            }};
            party.as_mut().expect("a group has session rules").0.consider(seat, vote, &members)
        } else { PartyAdmission::Independent };
        let group = match selection {
            PartyAdmission::Denied => continue,
            PartyAdmission::Waiting => {
                if let Some(gesture) = slot_gestures.get_mut(seat) { gesture.clear(); }
                continue;
            }
            PartyAdmission::Together(group) => group,
            PartyAdmission::Independent => Vec::new(),
        };
        let mut companions = Vec::new();
        if !group.is_empty() {
            if pending_lifecycle.peek().is_some() { continue; }
            let mut available = true;
            for slot in &group {
                let Some(entity) = ambition_platformer2d_actor::control::body_driving_seat(&drivers, *slot)
                    else { available = false; break; };
                if bodies.get(entity).map_or(true, |(_, _, _, in_passage, _, _)| in_passage)
                    || sim_state.holds(slot.0 as usize) { available = false; break; }
                let Some(body) = sim_ids.id_of(entity) else { available = false; break; };
                if *slot != seat {
                    companions.push(crate::lifecycle_commit::RoomBodyTransfer {
                        requirement: crate::lifecycle_commit::BodyTransferRequirement::InPlay,
                        subject: body, participant: Some(*slot),
                        arrival: crate::lifecycle_commit::RoomArrival::NearBody(subject.clone()),
                    });
                }
            }
            if !available { continue; }
        }
        // Preserve the height of a jump even when the feet still touch the doorway.
        let mut zone = zone;
        let keep_offset = via_seam || zone.zone.is_side_exit();
        if let (true, Some(far), crate::lifecycle_commit::RoomArrival::At(_)) = (keep_offset, zone.far.as_ref(), &zone.arrival) {
            let target = rooms.rooms().room_index_by_id(&zone.target_room).and_then(|index| rooms.rooms().definition(index));
            if let Some(at) = target.and_then(|target| {
                ambition_platformer2d_world::rooms::edge_crossing_arrival(&target.spec().world, &target.spec().loading_zones, &zone.zone, far, kin.aabb())
            }) {
                zone.arrival = crate::lifecycle_commit::RoomArrival::At(at);
            }
        }
        // Across a boundary of scale the body keeps its share of the opening,
        // in a room of the catalog or of a source.
        if zone.zone.presentation == ambition_platformer2d_world::rooms::LoadingZonePresentation::Boundary {
            let sources = rooms.rooms().sources();
            let carried = [definition.id(), zone.target_room.as_str()]
                .iter()
                .find_map(|end| sources.owner_of(end)?.carried(definition.id(), &zone.target_room, kin.pos));
            let at = carried.or_else(|| {
                let target = rooms.rooms().resolve(&zone.target_room).ok()?;
                let spec = target.spec();
                let far = spec.loading_zones.iter().find(|far| far.id == zone.target_zone)?;
                ambition_platformer2d_world::rooms::edge_crossing_arrival(&spec.world, &spec.loading_zones, &zone.zone, far, kin.aabb())
            });
            if let Some(at) = at {
                zone.arrival = crate::lifecycle_commit::RoomArrival::At(at);
            }
        }
        let mut crossing = crate::lifecycle_commit::RoomTransitionIntent {
            disposition: Default::default(), source_zone: Some(zone.zone.id.clone()),
            initiator: crate::lifecycle_commit::RoomBodyTransfer {
                requirement: crate::lifecycle_commit::BodyTransferRequirement::InPlay,
                subject: subject.clone(), arrival: zone.arrival.clone(),
                participant: driver.map(|driver| driver.0),
            },
            companions, target_room: zone.target_room.clone(),
            edge_exit: matches!(zone.zone.activation, LoadingZoneActivation::EdgeExit),
            zone_sfx: zone_sfx.as_ref().map(|id| id.as_str().to_string()),
        };
        // A door or a gate in a room whose game plays passages: the body goes
        // in by its passage, which records this crossing when it has gone in.
        // Its sound is the passage's, now, not the commit's.
        if matches!(zone.zone.activation, LoadingZoneActivation::Door)
            && passage_rules.of(subject_entity).is_some()
        {
            use ae::AabbExt as _;
            let kind = if admission.is_portal(&zone.zone.id) {
                super::passage::PassageKind::Gate
            } else {
                super::passage::PassageKind::Door
            };
            crossing.zone_sfx = None;
            // The far door of a room a source resolves is read when the
            // crossing commits, from the room its preparation made.
            let arrival = match &zone.far {
                Some(far) => super::passage::PassageArrival::through(far, admission.is_portal(&far.id)),
                None => super::passage::PassageArrival::unresolved(&zone.target_zone),
            };
            network.used(&zone.zone.id);
            commands.entity(subject_entity).try_insert(super::passage::ZonePassage::enter(
                kind,
                &zone.zone.id,
                zone.zone.aabb,
                kin.pos,
                kin.size().y * 0.5,
                kin.facing,
                Some(crossing),
                Some(arrival),
            ));
            sfx.write(kind.opening_sound(kin.pos));
            if group.is_empty() {
                if let Some(gestures) = slot_gestures.get_mut(seat) { gestures.clear(); }
            } else {
                party.as_mut().unwrap().0.clear_votes();
                for slot in &group { if let Some(gesture) = slot_gestures.get_mut(*slot) { gesture.clear(); } }
                return;
            }
            continue;
        }
        // ⛔⛤ **ADMIT FIRST, SPEND SECOND — AND THIS WAS THE OTHER WAY ROUND.**
        // `record` is `#[must_use]` because the slot is earliest-sticky: *"a refused
        // intent must not have its consequences run"*. Clearing the buffer IS a
        // consequence. The comment that used to sit here said a refusal *"mutated
        // nothing"*, which was true of everything except the line above it.
        //
        // ⚠ WHAT IT COST IS SMALL, REACHABLE AND UNRECOVERABLE. A held press is
        // refilled by the producer next tick, so the loss is invisible while the
        // player keeps the button down — which is what every authored door arm
        // does. A TAP is spent: the slot says `AlreadyPending` because a checkpoint
        // resume, a replay admission or a death respawn got there first this tick,
        // the press is gone, and the crossing is never asked again. The other three
        // callers of a buffered interact (`chests.rs`, and the NPC and switch loops
        // in `body/interact.rs`) already consume only after their operation
        // has committed; this was the one outlier.
        let admission = pending_lifecycle.record(
            // an eager host has no frames to be ahead of. `0` is not a
            // placeholder: with no `ConfirmedFrameBoundary` there is no speculation,
            // so the intent is confirmed the instant it is recorded, which is what
            // `ConfirmedRoomTransitionIntent` reads it as.
            boundary.map_or(0, |boundary| boundary.current),
            crate::lifecycle_commit::LifecycleIntent::Transition(crossing),
        );
        if !admission.admitted() {
            // The zone re-emits every tick the body overlaps it, so a HELD press
            // asks again next frame; a tap keeps its buffer for the rest of the
            // window and can ask again then. A group keeps its admitted agreements.
            return;
        }
        network.used(&zone.zone.id);
        // Consume the gesture only once the crossing is ADMITTED — not merely
        // describable. Every invariant needed to describe it was checked above; the
        // slot is the one that decides whether it happens.
        if group.is_empty() {
            if let Some(gestures) = slot_gestures.get_mut(seat) { gestures.clear(); }
        } else {
            party.as_mut().unwrap().0.clear_votes();
            for slot in &group { if let Some(gesture) = slot_gestures.get_mut(*slot) { gesture.clear(); } }
            return;
        }
        return;
    }
}

/// Denied exits contribute walls only for the bodies that cannot use them.
pub fn contribute_party_exit_barriers(
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    parties: Query<
        (&crate::party_travel::PartyTravel, &crate::participants::SessionParticipants),
        bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::SessionRoot>,
    >,
    drivers: Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
    network: Res<ambition_platformer2d_world::rooms::GateNetworkState>,
    zone_routes: Option<Res<ambition_platformer2d_world::rooms::ZoneRoutes>>,
    mut overlays: ambition_platformer2d_shared_tangle::feature_overlay::RoomOverlays,
) {
    let Ok((party, admitted)) = parties.single() else { return; };
    if party.rules().mode != ambition_platformer2d_core::party_controls::PartyTravelMode::Leader { return; }
    for slot in party.members(admitted) {
        if slot == party.rules().leader { continue; }
        let Some(entity) = ambition_platformer2d_actor::control::body_driving_seat(&drivers, slot)
            else { continue; };
        let Some(definition) = rooms.definition_of(entity) else { continue; };
        let stamp = rooms.live().of(entity).map(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance);
        let Some(mut overlay) = overlays.for_room(stamp.as_ref()) else { continue; };
        for block in party_exit_walls(party, admitted, slot, rooms.rooms(), definition, &network,
            zone_routes.as_deref().unwrap_or(&ambition_platformer2d_world::rooms::NO_ZONE_ROUTES)) {
            overlay.body_barriers.push(ambition_platformer2d_shared_tangle::feature_overlay::BodyBarrier {
                block, bodies: vec![entity],
            });
        }
    }
}

/// The same exit walls apply to live movement and destination arrival clearance.
pub fn party_exit_walls(
    party: &crate::party_travel::PartyTravel,
    admitted: &crate::participants::SessionParticipants,
    slot: ambition_characters::control::PlayerSlot,
    rooms: &RoomSet,
    definition: &ambition_platformer2d_world::rooms::LiveRoomDefinition,
    network: &ambition_platformer2d_world::rooms::GateNetworkState,
    routes: &ambition_platformer2d_world::rooms::ZoneRoutes,
) -> Vec<ae::Block> {
    use ae::AabbExt as _;
    if party.rules().mode != ambition_platformer2d_core::party_controls::PartyTravelMode::Leader
        || slot == party.rules().leader || !party.members(admitted).contains(&slot) { return Vec::new(); }
    rooms.spec(definition).loading_zones.iter().filter(|zone|
        zone.activation != LoadingZoneActivation::Door && routed_exit(rooms, definition, &zone.id, network, routes).is_some())
        .map(|zone| zone_wall("party-exit", zone)).collect()
}

/// A loading zone as a barrier block named `prefix:<zone id>`.
fn zone_wall(prefix: &str, zone: &ambition_platformer2d_world::rooms::LoadingZone) -> ae::Block {
    use ae::AabbExt as _;
    let name = format!("{prefix}:{}", zone.id);
    let mut block = ae::Block::solid(&name, zone.aabb.min, zone.aabb.half_size() * 2.0);
    block.kind = ae::BlockKind::Barrier;
    block.id = ae::GeoId::placement(ae::PlacementId::new(name), 0);
    block
}

/// The four sides of a room of `size`, as barrier blocks outside it.
pub(super) fn border_walls(size: ae::Vec2) -> [ae::Block; 4] {
    let t = ZONE_WALL_REACH;
    let across = ae::Vec2::new(size.x + 2.0 * t, t);
    let along = ae::Vec2::new(t, size.y + 2.0 * t);
    [
        ("left", ae::Vec2::splat(-t), along),
        ("right", ae::Vec2::new(size.x, -t), along),
        ("top", ae::Vec2::splat(-t), across),
        ("bottom", ae::Vec2::new(-t, size.y), across),
    ]
    .map(|(side, at, extent)| {
        let name = format!("room-border:{side}");
        let mut block = ae::Block::solid(&name, at, extent);
        block.kind = ae::BlockKind::Barrier;
        block.id = ae::GeoId::placement(ae::PlacementId::new(name), 0);
        block
    })
}

/// How near a zone a body must be for the zone to be a wall for it this tick.
/// Larger than any body moves in one tick; a body farther away does not need
/// the wall, and does not pay for a world of its own.
const ZONE_WALL_REACH: f32 = 96.0;

/// Which bodies near it a wall stops.
#[derive(Clone, Copy)]
enum WallFor {
    Everyone,
    NonTravellers,
    /// A non-traveller that clings to a surface.
    Crawlers,
}

/// A loading zone is a wall for every body that cannot travel through it.
///
/// Only a driven body crosses a zone (`detect_room_transition_system`). For
/// every other body a zone is an opening in the room's boundary, and a body
/// that follows surfaces (a crawler) went out through it and round the
/// outside of the room. The zone is a [`BodyBarrier`] for each body near it
/// that does not travel: not a driven body, and nothing a driven body takes
/// with it. What goes with a body is the rule a crossing itself uses
/// ([`custody_closure`] over [`InCustodyOf`]): the mount it rides (which
/// carries its rider into the zone), what it holds, its limbs. Only an edge
/// exit is an opening in the boundary: a door is pressed, and a walk zone
/// stands in the room.
///
/// [`custody_closure`]: ambition_platformer2d_shared_tangle::lifecycle::custody_closure
/// [`InCustodyOf`]: ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf
///
/// A LOCKED edge exit or walk zone (door locks) is a wall for every body near
/// it, the driven one too: its bars stand across the opening, so the player
/// walks up against them rather than into a crossing that is refused each
/// tick. A locked door that is pressed refuses at the press instead.
///
/// The border of the room is a wall too for a crawler that clings to a surface
/// and does not travel. An opening need not have a zone, and the last tile
/// before one has an outer face that the crawler would turn onto. A crawler
/// that falls is not held: it falls out of a pit as other bodies do.
///
/// [`BodyBarrier`]: ambition_platformer2d_shared_tangle::feature_overlay::BodyBarrier
pub fn contribute_loading_zone_walls(
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    drivers: Query<Entity, bevy::prelude::With<ambition_characters::control::DrivingParticipant>>,
    carried: Query<(Entity, &ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf)>,
    bodies: Query<(Entity, &ae::BodyKinematics, Option<&ae::MotionModel>)>,
    mut overlays: ambition_platformer2d_shared_tangle::feature_overlay::RoomOverlays,
    admission: ambition_platformer2d_world::rooms::CrossingAdmission,
) {
    let edges: Vec<(Entity, Entity)> = carried.iter().map(|(entity, custody)| (entity, custody.custodian)).collect();
    let travellers = ambition_platformer2d_shared_tangle::lifecycle::custody_closure(drivers.iter(), &edges);
    // Each live room's zones, whether each is locked, and the bodies near each.
    let mut walls: Vec<(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, ae::Block, WallFor, Vec<Entity>)> = Vec::new();
    for (room, spec) in rooms.live_specs() {
        for zone in &spec.loading_zones {
            let locked = zone.activation != LoadingZoneActivation::Door && admission.is_locked(&zone.id);
            if zone.activation == LoadingZoneActivation::EdgeExit || locked {
                let stops = if locked { WallFor::Everyone } else { WallFor::NonTravellers };
                walls.push((room, zone_wall("zone-wall", zone), stops, Vec::new()));
            }
        }
        walls.extend(border_walls(spec.world.size).map(|wall| (room, wall, WallFor::Crawlers, Vec::new())));
    }
    for (entity, kin, model) in &bodies {
        let clings = matches!(model, Some(ae::MotionModel::AdhesiveCrawler(crawler)) if crawler.state.is_attached());
        let travels = travellers.contains(&entity);
        let Some(room) = rooms.live().of(entity) else { continue };
        let body = kin.aabb();
        for (wall_room, wall, stops, near) in &mut walls {
            let stopped = match stops {
                WallFor::Everyone => true,
                WallFor::NonTravellers => !travels,
                WallFor::Crawlers => clings && !travels,
            };
            if !stopped {
                continue;
            }
            let reach = wall.aabb;
            let apart = (body.min.x - reach.max.x).max(reach.min.x - body.max.x).max(body.min.y - reach.max.y).max(reach.min.y - body.max.y);
            if *wall_room == room && apart < ZONE_WALL_REACH {
                near.push(entity);
            }
        }
    }
    for (room, block, _, bodies) in walls {
        if bodies.is_empty() {
            continue;
        }
        let stamp = ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(room);
        if let Some(mut overlay) = overlays.for_room(Some(&stamp)) {
            overlay.body_barriers.push(ambition_platformer2d_shared_tangle::feature_overlay::BodyBarrier { block, bodies });
        }
    }
}
