//! The per-frame actor tick: syncing poses from feature AABBs, driving the
//! enemy + NPC updates, neighbor/crowding queries, and brain snapshots.

use super::*;
use crate::body::update_actor;
use ambition_characters::actor::BodyCondition;
use ambition_platformer2d_actor_spawn::body_seed::clusters::ActorMut;
use ambition_combat::components::{
    ActorDisposition, ActorIdentity, ActorInteraction, CenteredAabb,
};
use ambition_combat::events::{HitEvent, HitMode, HitSource, HitTarget};
use ambition_combat::brain::fighter::controlled_recovery::{ControlledFlight, RecoveryControl};
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;

/// Keep actor-like gameplay poses in sync with the authoritative [`CenteredAabb`].
///
/// Per-frame steering context handed from observation to the movement phase:
/// each actor's nearest same-kind neighbor in its own live room, keyed by the
/// body (two instances of one room share actor ids). Computed
/// once by `observe_actor_decision_inputs` and read by `integrate_sim_bodies`
/// for surface-walker anti-clump
/// steering, so the movement phase doesn't recompute it. Rebuilt every frame.
#[derive(bevy::ecs::resource::Resource, Default)]
pub struct ActorSteering {
    pub neighbor_by_entity: std::collections::BTreeMap<Entity, ae::Vec2>,
}

/// Immutable, frame-local world facts consumed by autonomous actor decisions.
///
/// This is a derived projection, rebuilt from authoritative body state before
/// every decision phase. It deliberately contains values rather than ECS
/// borrows: observation owns the cross-body scan; decision owns the stateful
/// brain call. Neither phase gets to perform the other's job by reaching back
/// into its queries.
// `pub`, because `tick_actor_brains` is publicly re-exported and takes it: a
// signature may not be more public than its own arguments. Narrowing the system
// instead would mean splitting it out of two `pub use` lists for a name nothing
// outside this crate consumes today.
#[derive(bevy::ecs::resource::Resource, Default)]
pub struct ActorDecisionFacts {
    crowd: super::crowd_observation::CrowdFacts,
    side_contacts: std::collections::HashMap<Entity, f32>,
}

/// Frame-local output of the autonomous DECIDE phase.
///
/// Decision owns brain state and produces plain intent values. Publication owns
/// the authoritative [`ambition_characters::control::ActorControl`] mutation.
/// Keeping the hand-off as data prevents a decision system from acquiring body
/// control authority just because movement consumes the result later in the tick.
#[derive(bevy::ecs::resource::Resource, Default)]
pub struct ActorDecisionFrames {
    frames: Vec<(
        Entity,
        ambition_characters::actor::control::ActorControlFrame,
    )>,
    /// The beats a brain began this tick ([`ambition_characters::brain::Brain::beat`]),
    /// which its creature voices (`body::play_beat_cues`).
    beats: Vec<(Entity, ambition_characters::brain::BrainBeat)>,
}

impl ActorDecisionFrames {
    /// The beats brains began this tick.
    pub fn beats(&self) -> &[(Entity, ambition_characters::brain::BrainBeat)] {
        &self.beats
    }
}

/// OBSERVE — build the cross-body facts this tick's autonomous decisions read.
///
/// Observation owns the population scan; decision consumes this derived
/// resource. The schedule edge between them is the same-tick contract.
pub(crate) fn observe_actor_decision_inputs(
    contact: Res<ambition_platformer2d_shared_tangle::body::BodyContactSnapshot>,
    frames: Query<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    mut facts: ResMut<ActorDecisionFacts>,
    mut steering: ResMut<ActorSteering>,
    controlled: Query<
        (
            bevy::prelude::Entity,
            &ambition_characters::actor::BodyHealth,
        ),
        bevy::prelude::With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
    >,
    actors: Query<
        (
            Entity,
            &ActorDisposition,
            &ambition_combat::components::ActorTarget,
            &ambition_characters::actor::BodyHealth,
            Option<&ambition_characters::actor::ActorFaction>,
            bevy::prelude::Has<ambition_combat::components::ActiveCombatant>,
            // A ridden mount contests no space of its own. See below.
            Option<&ambition_mount::MountSlot>,
            // A crowd is one live room's bodies (OW1 cut 5d).
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        ),
        (
            With<FeatureSimEntity>,
            // Preserve the pre-split actor population without granting this
            // observation phase mutable authority over these components.
            With<CenteredAabb>,
            With<ActorIdentity>,
            With<BodyCombat>,
            With<ambition_platformer2d_core::movement::MotionModel>,
            Without<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
            Without<crate::body::dormancy::Dormant>,
        ),
    >,
    clusters: Query<ambition_platformer2d_actor_spawn::body_seed::clusters::ActorClusterQueryDataReadOnly>,
) {
    facts.side_contacts.clear();
    let mut observation = super::crowd_observation::CrowdObservation::default();
    for (entity, health) in &controlled {
        if !health.alive() {
            observation.note_dead(entity);
        }
    }
    // ⭐ A RIDER AND ITS MOUNT ARE ONE BODY IN A CROWD. The rider's brain
    // steers the pair and the mount's is idle, so the pair contests space at
    // the rider and a ridden mount is no one's neighbour. Counted as two, the
    // saddle puts the mount one seat-height under its rider — inside a ground
    // body's crowding radius — and every rider was pushed straight up by its
    // own shark, into the ceiling (MEASURED by `room_census` in
    // `pirate_sky_lookout`: Iron Mary buried 97% of a fight).
    //
    // ⚠ The rider keeps its OWN crowd kind. Giving the pair its mount's
    // (aerial, 220 px) was measured too: four riders orbiting one player then
    // pushed each other about, and their sharks reversed vertically 1.5-2.5
    // times a second against ~1.0 with the rider's own.
    let alive = |body: Entity| {
        actors
            .get(body)
            .is_ok_and(|(.., health, _, _, _, _)| health.alive() && clusters.contains(body))
    };
    // Only a body with a contact box can report a side contact.
    for entity in contact.subjects().filter(|&entity| actors.contains(entity)) {
        let Ok(body) = clusters.get(entity) else {
            continue;
        };
        let down = frames.get(entity).map_or(ae::DEFAULT_GRAVITY_DIR, |frame| frame.down());
        let facing = body.kin.facing.signum();
        let right = ae::Vec2::new(down.y, -down.x);
        if contact.blocks_side(entity, right * facing) {
            facts.side_contacts.insert(entity, -facing);
        }
    }
    for (entity, disposition, target, health, faction, in_a_fight, carrying, room) in &actors {
        if !health.alive() {
            if clusters.contains(entity) {
                observation.note_dead(entity);
            }
            continue;
        }
        let fighting = ambition_combat::components::CombatStanding::of(*disposition, in_a_fight, None).fights();
        if !fighting || carrying.and_then(|slot| slot.rider).is_some_and(alive) {
            continue;
        }
        let Ok(body) = clusters.get(entity) else {
            continue;
        };
        observation.note_fighter(
            entity,
            super::crowd_observation::ObservedBody {
                id: body.identity.id.as_str(),
                pos: body.kin.pos,
                kind: body.config.tuning.crowd_kind(),
                faction: faction.copied(),
                foe: target.entity,
                room: room.map(|room| room.0),
            },
        );
    }
    let crowd = observation.finish();
    steering.neighbor_by_entity = crowd.neighbor_index().clone();
    facts.crowd = crowd;
}

#[cfg(test)]
#[test]
fn decision_observation_selects_fighters_contacts_and_deaths() {
    use ambition_characters::actor::{ActorFaction, BodyHealth, Health};
    use ambition_combat::components::ActorTarget;
    use ambition_platformer2d_shared_tangle::{body::BodyContactSnapshot, markers::PlayerEntity};

    let mut app = App::new();
    app.init_resource::<ActorDecisionFacts>()
        .init_resource::<ActorSteering>()
        .init_resource::<BodyContactSnapshot>()
        .add_systems(Update, observe_actor_decision_inputs);
    let sprites = ambition_sprite_sheet::SpriteContent::default();
    let mut spawn = |id: &str, x: f32, disposition: ActorDisposition| {
        let position = ae::Vec2::new(x, 0.0);
        let half = ae::Vec2::splat(4.0);
        let bounds = ae::Aabb::new(position, half);
        let seed = ambition_platformer2d_actor_spawn::body_seed::ActorClusterSeed::new(
            &sprites,
            id.to_owned(),
            id.to_owned(),
            bounds,
            ambition_entity_catalog::placements::CharacterBrain::Custom("stand_still".into()),
            &[],
        );
        let mut body = app.world_mut().spawn((
            seed.into_components(),
            FeatureSimEntity,
            ActorTarget::default(),
            BodyCombat::default(),
            ae::CenteredAabb::new(position, half),
            ae::MotionModel::default(),
            disposition,
            ActorFaction::Enemy,
        ));
        body.get_mut::<ae::BodyKinematics>().unwrap().facing = 1.0;
        (body.id(), bounds)
    };
    let (first, first_box) = spawn("first", 0.0, ActorDisposition::Hostile);
    let (second, second_box) = spawn("second", 8.0, ActorDisposition::Hostile);
    let (bystander, _) = spawn("bystander", 2.0, ActorDisposition::Peaceful);
    let home = app.world_mut().spawn((PlayerEntity, BodyHealth::new(Health::new(5)))).id();
    let mut contacts = app.world_mut().resource_mut::<BodyContactSnapshot>();
    contacts.push(first, None, first_box, ae::Vec2::ZERO, 1.0);
    contacts.push(second, None, second_box, ae::Vec2::ZERO, 1.0);

    app.update();
    let facts = app.world().resource::<ActorDecisionFacts>();
    assert_eq!(facts.crowd.crowding(first).unwrap().same_faction_count, 1);
    assert!(facts.crowd.crowding(bystander).is_none());
    assert!(facts.crowd.is_alive(bystander));
    assert_eq!(facts.side_contacts.get(&first), Some(&-1.0));

    for entity in [second, home] {
        app.world_mut().get_mut::<BodyHealth>(entity).unwrap().health.current = 0;
    }
    app.world_mut().resource_mut::<BodyContactSnapshot>().clear();
    app.update();
    let facts = app.world().resource::<ActorDecisionFacts>();
    assert!(!facts.crowd.is_alive(second));
    assert!(!facts.crowd.is_alive(home));
    assert!(facts.crowd.is_alive(first));
    assert!(facts.crowd.crowding(first).is_none());
    assert!(facts.side_contacts.is_empty());
}

/// The causal log's slot in the brain-tick system's parameter bundle.
///
/// `ambition_causal` is an optional, default-off dependency (§2e), so the slot
/// has to exist in both builds — a `#[cfg]` cannot be written on a tuple
/// element. `PhantomData` is the shipped build's answer: a zero-sized
/// `SystemParam` that costs the scheduler nothing.
#[cfg(feature = "causal")]
pub type CausalLend<'w> = Option<ResMut<'w, ambition_causal::CausalRecording>>;
#[cfg(not(feature = "causal"))]
pub type CausalLend<'w> = std::marker::PhantomData<&'w ()>;

/// Run the brain tick with the log lent to this thread, when there is one.
///
/// A brain publishes through `ambition_causal::record`, which writes to a
/// THREAD-LOCAL sink, and Bevy runs systems across worker threads — so those
/// facts were landing in nothing and being counted by `facts_lost_offthread()`.
///
/// the alternative was threading a recorder into `tick_with_actions`, and
/// it is worse: it puts the log on the simulation's own signatures. This crate
/// already refused that once — `record_player_movement_intent` runs AFTER the
/// brain tick precisely so "a system that only reads cannot be the thing that
/// broke the tick". The host opening the sink around the call keeps that
/// property and fixes the loss.
#[cfg(feature = "causal")]
fn with_causal_sink<T>(causal: &mut CausalLend<'_>, body: impl FnOnce() -> T) -> T {
    match causal.as_deref_mut() {
        // Lent only when something is actually listening: with instrumentation
        // off — the shipped default — this is one branch and the brain call is
        // byte-for-byte the old one.
        Some(log) if log.is_recording() => log.lend_to_thread(body),
        _ => body(),
    }
}

#[cfg(not(feature = "causal"))]
fn with_causal_sink<T>(_causal: &mut CausalLend<'_>, body: impl FnOnce() -> T) -> T {
    body()
}

/// DECIDE — tick autonomous actor brains from the already-observed world facts.
///
/// This phase mutates only decision-owned state (`Brain`, `PerceptionMemory`) and
/// produces frame-local `ActorDecisionFrames`. It does not write
/// [`ambition_characters::control::ActorControl`]; the following PUBLISH phase
/// owns that mutation. Body reaction clocks, disposition maintenance, cross-body
/// observation, movement, and read-model projection are separate scheduled phases.
///
/// Peaceful and hostile actors share the same entity identity; target and
/// disposition transitions have already settled before this phase. Dynamic
/// encounter-spawned mobs use the same path.
pub fn tick_actor_brains(
    // Inputs stay named by authority. Parameter count is not a reason to hide
    // independent contracts in a tuple or context bag.
    world_time: Res<WorldTime>,
    // Accumulating sim-time, for the brain's reaction-latency lookback.
    sim_clock: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<
        ambition_time::GameplayElapsed,
    >,
    // Peers, projectiles and hostility: what a body can perceive this tick.
    perceived: crate::body::perception::PerceivedWorld,
    // How far a sighted body sees: one value for the session, read here.
    senses: crate::body::perception::SenseExtent,
    // Capture, as a fact this phase reads and hands on. The brain never
    // touches `CapturedBy` — a pure decision reaching into the ECS is what the
    // perception layer exists to prevent — so the relationship is resolved HERE,
    // where the queries live, and travels as three plain values.
    captives: Query<(
        bevy::prelude::Entity,
        &ambition_combat::capture::CapturedBy,
        // the RELATION says who holds whom; the RULESET's state says how long
        // and how many. `Option` because a hold this ruleset has no opinion
        // about is a real thing.
        Option<&ambition_characters::smash_hold_state::SmashHoldState>,
    )>,
    // The log, lent to whichever worker thread this tick lands on.
    //
    // A brain publishes through `ambition_causal::record`, which writes to a
    // THREAD-LOCAL sink — and Bevy runs systems across worker threads, so
    // those facts were being counted by `facts_lost_offthread()` and dropped.
    // Threading a recorder down into `tick_with_actions` was the alternative
    // and is worse: it would put the log on the simulation's own signatures,
    // and this crate has already refused that once (the movement observer
    // runs AFTER the brain tick so "a system that only reads cannot be the
    // thing that broke the tick").
    //
    // So the HOST opens the sink around the brain call instead.
    mut causal: CausalLend,
    // `CollisionWorld` is the seam that already owned that composition; the brain tick simply had
    // never adopted it.
    (collision, kernels): (ambition_platformer2d_world::collision::CollisionWorld, Option<Res<ae::movement::MotionKernels>>),
    // The live room each actor is in: it perceives that room's walls, bodies
    // and shots and no other live room's (OW1 cuts 3d and 4). And its pace: a
    // connect's room holds its brains too (ISL-1b).
    rooms: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    // Cross-body liveness/crowding was observed in the preceding phase. The
    // decision loop reads the resulting values and does not rescan the actor
    // population itself.
    (decision_facts, attacks): (
        Res<ActorDecisionFacts>,
        Query<&ambition_characters::brain::BossAttackState>,
    ),
    // The routes each navigating body can know this tick, observed in the
    // preceding phase (`navigation::advise_navigation`).
    navigation: Res<crate::body::navigation::NavigationAdvice>,
    // ⭐ THE STAGE'S DECLARED COMBAT LAW, so a fighter ranking its finishers
    // spends the same percent curve the hit resolver does. `None` is the
    // undeclared world — every Ambition room — and resolves to the identity
    // law, which is exactly what `LaunchLaw::default()` means. The law of each
    // actor's own live room.
    room_rules: ambition_combat::rules::CombatTuningOf,
    // ONE AUTHORITY FOR WHERE A MOVE HITS: the kit's regions are derived from
    // the same resolver the strike spawn places its volumes by. See
    // `ambition_combat::authored_coverage`.
    coverage_source: AuthoredCoverageSource,
    mut decisions: ResMut<ActorDecisionFrames>,
    // Body state for a decision that reads the world or shares a sighting.
    (bodies, clusters, decision_inputs, crew_policies, mounts, reservations, withheld, pattern_situations): (
        Query<(
            &ae::BodyKinematics,
            bevy::prelude::Has<ae::Unmirrored>,
            Option<&ae::AuthoredMovementTuning>,
            Option<&ambition_combat::guard::GuardState>,
            Option<(&ae::ActorSurfaceState, &ae::BodyFlightState)>,
            Option<&BodyCombat>,
        )>,
        Query<ambition_platformer2d_actor_spawn::body_seed::clusters::ActorClusterQueryDataReadOnly>,
        // Only a brain that evaluates a decision reads the action kit.
        Query<(
            &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
            Option<&ambition_characters::brain::ActionSet>,
            Option<&ambition_mount::RidingOn>,
            Option<&ambition_combat::components::ActorAggression>,
            Option<&ambition_combat::moveset::ActorMoveset>,
            Option<&ambition_combat::moveset::MovePlayback>,
            Option<&ambition_combat::stale::BodyStaleMoves>,
            Option<&ae::BodyMotionFacts>,
            Option<&ambition_characters::actor::CharacterForm>,
            Option<&ambition_combat::components::ActorRenderSize>,
            Has<ambition_mount::RideLease>,
        )>,
        Query<(Entity, &ambition_combat::actor_tuning::ActorPolicy), With<ambition_characters::perception::PerceptionMemory>>,
        Query<(
            Option<&ambition_mount::MountSlot>,
            &ambition_mount::Mountable,
            &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
            Has<ambition_characters::control::CommandedMove>,
        ), With<ambition_characters::control::ActorControl>>,
        Query<&ambition_mount::MountReservedFor>,
        // Bodies whose control another controller holds or replaces this
        // tick: the gate blanks a held body's frame and a commanded walk
        // overwrites it, so what the brain writes is not executed.
        Query<
            (),
            bevy::prelude::Or<(
                With<ambition_characters::control::ControlHolds>,
                With<ambition_characters::control::CommandedMove>,
            )>,
        >,
        // What a pattern brain reads beyond the snapshot, as the body's
        // encounter stated it before this phase.
        Query<&ambition_characters::brain::boss_pattern::PatternSituation>,
    ),
    // ACT1: what the move admission reads that the actor cluster does not
    // carry, so the kit is offered by the trigger's own rule.
    admission_reads: ambition_combat::moveset::MoveAdmissionReads,
    mut actors: Query<
        (
            Entity,
            &ambition_combat::components::ActorTarget,
            &ae::MotionModel,
            Option<&mut ambition_characters::brain::Brain>,
            Option<&ambition_characters::control::DrivingParticipant>,
            Has<ambition_characters::control::ActorControl>,
            Has<ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
            Option<&ambition_combat::actor_tuning::ActorPolicy>,
            Option<&ambition_characters::actor::ActorFaction>,
            Option<&mut ambition_characters::perception::PerceptionMemory>,
            Option<&mut ambition_characters::perception::ModuleObservation>,
            Has<ambition_combat::components::KnowsTheFight>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        ),
        (
            With<FeatureSimEntity>,
            // Removing mutable access must not broaden the phase population.
            // These were mandatory members of the old fused actor query; keep
            // them as eligibility only, not as decision authority.
            With<CenteredAabb>,
            With<ActorIdentity>,
            With<ActorDisposition>,
            With<BodyCombat>,
            Without<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
            // A DORMANT ACTOR DOES NOT DECIDE. Only the brain sleeps: the
            // body still integrates, so a dormant actor mid-fall keeps falling
            // and simply stops choosing. Absent in a room whose game states no
            // `DormancyRule`, so this filter changes nothing for content that
            // has not asked. See `body::dormancy`.
            Without<crate::body::dormancy::Dormant>,
        ),
    >,
) {
    // Sim clock: enemies, NPCs, encounter mobs all advance on the
    // gameplay clock so bullet-time / pause / hitstop freeze them
    // alongside the player. ADR 0010 + reference_lessons_learned.
    // A derived decision buffer is rebuilt from scratch every tick, including
    // ticks with no collision world. Publication may therefore never replay a
    // stale autonomous frame after a schedule gate or world transition.
    decisions.frames.clear();
    decisions.beats.clear();

    let dt = world_time.sim_dt();
    // Accumulating sim-time for brain perception (reaction-latency lookback).
    let sim_now = sim_clock.0;
    // Each live room is composed once per tick.
    let mut composed = ambition_platformer2d_world::collision::ComposedRooms::default();
    // The live hostility table for every brain's world-out view this frame (§A7),
    // all-peaceful when a fixture registers none.
    let relations = perceived.relations();
    let extent = senses.resolve();
    // a world with no controlled body is ordinary, and the shape that proves it is the
    // absence of an early return here. When the anchor was live this read `let Some(player_pos)
    // = ... else { return; }`, so a session that declared no home avatar ticked NO actor brains
    // at all — every actor everywhere, not merely the ones near a player. Nothing in this
    // system may become conditional on a player existing again.

    // A CREW SHARES WHAT IT SEES — see `perception::CrewCall`. The calls are
    // the preceding step's direct sightings, gathered before any body decides
    // this tick. A body that did not decide on that step (a participant
    // drives it) has no sighting from it to call.
    let observation_cut = perceived.cut();
    let preceding_cut = observation_cut.checked_sub(1);
    let mut crew_calls = Vec::new();
    for (entity, policy) in &crew_policies {
        if !policy.0.shares_sightings {
            continue;
        }
        let Ok((_, _, _, _, _, _, _, _, faction, Some(memory), _, knows_the_fight, stamp)) =
            actors.get(entity)
        else {
            continue;
        };
        let Ok(body) = clusters.get(entity) else {
            continue;
        };
        let Some(perception) = crate::body::perception::perception_of(knows_the_fight, extent)
        else {
            continue;
        };
        // A body that changed live room since it last decided still holds the
        // old room's sightings. Its own tick forgets them below; until then
        // it must not call them out in the new room.
        let memory_room = stamp.map(|stamp| stamp.0.ordinal());
        if body.health.alive() && memory.0.room() == memory_room {
            crate::body::perception::crew_calls(
                entity,
                rooms.of(entity),
                body.kin.pos,
                faction.copied(),
                perception,
                &memory.0,
                preceding_cut,
                &mut crew_calls,
            );
        }
    }
    ambition_characters::perception::census::note_reports(crew_calls.len());

    // Fixed decisions need eligibility and belief state. Other decisions also
    // read the action kit and the motion frame.
    for (
        this_actor_entity,
        target,
        motion_model,
        mut brain,
        driver,
        has_control,
        has_frame,
        policy,
        faction,
        mut perception_memory,
        mut module_observation,
        knows_the_fight,
        stamp,
    ) in &mut actors
    {
        // A body whose senses this session cannot decide does not decide. It
        // still integrates and still takes hits; see `perception::perception_of`.
        let Some(perception_policy) =
            crate::body::perception::perception_of(knows_the_fight, extent)
        else {
            continue;
        };
        // An actor with no live room (no room loaded) has no world to decide
        // in.
        let Some(feature_world) = composed.solids(&collision, stamp) else {
            continue;
        };
        // Tactical memory is room-local (`WorldMemory::enter_room`). The key is
        // the body's own stamp, not `room`: an unstamped body is put in the
        // sole live room, and that answer changes when a second room goes
        // live, which would forget for no crossing. Read before written, so a
        // body that stays does not mark its memory changed every tick.
        let memory_room = stamp.map(|stamp| stamp.0.ordinal());
        if let Some(memory) = perception_memory.as_mut() {
            if memory.0.room() != memory_room {
                memory.0.enter_room(memory_room);
            }
        }
        {
            if !crew_calls.is_empty() && policy.is_some_and(|policy| policy.0.shares_sightings) {
                if let (Ok(body), Some(memory)) =
                    (clusters.get(this_actor_entity), perception_memory.as_mut())
                {
                    if body.health.alive() {
                        crate::body::perception::hear_crew(
                            &crew_calls,
                            this_actor_entity,
                            perceived.peer(this_actor_entity).map(|peer| peer.seen.id.as_str()),
                            rooms.of(this_actor_entity),
                            body.kin.pos,
                            faction.copied(),
                            &mut memory.0,
                        );
                    }
                }
            }
            {
                // Both control paths require the resolved motion frame.
                if !has_frame || driver.is_some() {
                    continue;
                }
                let approach = (|| {
                    let reservation = reservations.get(this_actor_entity).ok()?;
                    let speed = reservation.entry_speed?;
                    let carrier = clusters.get(this_actor_entity).ok()?;
                    let (rider, ..) = bodies.get(reservation.rider).ok()?;
                    let (motion, ..) = decision_inputs.get(this_actor_entity).ok()?;
                    if !carrier.health.alive() || !carrier.flight.fly_enabled || !has_control
                        || rooms.of(this_actor_entity) != rooms.of(reservation.rider)
                    {
                        return None;
                    }
                    let (_, mountable, _, _) = mounts.get(this_actor_entity).ok()?;
                    let (_, unmirrored, ..) = bodies.get(this_actor_entity).ok()?;
                    let saddle = ambition_mount::rider_position_in_saddle(
                        mountable, carrier.kin, unmirrored, rider,
                    ).ok()?;
                    let displacement = rider.pos - saddle;
                    let lead = (displacement.length() / speed).min(0.1);
                    let basis = motion.basis();
                    let catch = carrier.kin.pos + displacement + rider.vel * lead;
                    let hull = carrier.kin.aabb();
                    let depth = (carrier.kin.pos - saddle).dot(basis.down).max(0.0)
                        + hull.gravity_half(basis.down);
                    let above = catch - basis.down * depth;
                    // A rider on a floor can be in reach while the ideal
                    // saddle position puts the mount through the floor.
                    let target = feature_world.first_body_sweep(
                        hull.translated(above - carrier.kin.pos),
                        basis.down * depth,
                        |block| matches!(block.kind, ae::BlockKind::Solid | ae::BlockKind::BlinkWall { .. } | ae::BlockKind::OneWay),
                    ).map_or(catch, |hit| {
                        above + basis.down * (hit.time_of_impact * depth - 2.0).max(0.0)
                    });
                    let toward = (target - carrier.kin.pos).normalize_or_zero();
                    let command_speed = carrier.config.tuning.flight_speed(&carrier.policy.0);
                    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
                    frame.velocity_target = ae::WorldVec2(toward * command_speed);
                    frame.facing = (rider.pos - carrier.kin.pos).dot(basis.side).signum();
                    Some(frame)
                })();
                if let Some(frame) = approach {
                    decisions.frames.push((this_actor_entity, frame));
                    continue;
                }
                if let (None, Some(frame)) = (
                    module_observation.as_deref(),
                    brain.as_deref().and_then(|brain| brain.fixed_control()),
                ) {
                    if !clusters.contains(this_actor_entity) {
                        continue;
                    }
                    super::super::perception::enforce_empty_belief_for_none(
                        ambition_characters::perception::PerceptionRequirement::None,
                        perception_memory
                            .as_mut()
                            .filter(|memory| !memory.0.is_empty())
                            .map(|memory| &mut **memory),
                    );
                    if has_control {
                        decisions.frames.push((this_actor_entity, frame));
                    }
                    continue;
                }
                let brain_frame = if let Some(brain) = brain.as_mut() {
                    let Ok(body) = clusters.get(this_actor_entity) else {
                        continue;
                    };
                    let Ok((
                        resolved_frame, action_set, riding, aggression,
                        moveset, playback, stale_moves, motion_facts, worn_character, drawn_quad, leased,
                    )) = decision_inputs.get(this_actor_entity) else {
                        continue;
                    };
                    let brain_ref = &mut **brain;
                    let enemy_gravity_dir = resolved_frame.down();
                    let room = rooms.of(this_actor_entity);
                    let target_alive = target.entity.is_some_and(|entity| {
                        decision_facts.crowd.is_alive(entity)
                    });
                    let target_pos = target.pos;
                    let combat_rules = room_rules.of(this_actor_entity);
                    let dt = dt * rooms.scale_in(room);
                    // Movement queries use the gates open for this body.
                    let open_gates = collision
                        .room(stamp)
                        .map(|room| room.gates_open_for(this_actor_entity))
                        .unwrap_or_default();
                    let crowding = decision_facts.crowd.crowding(this_actor_entity);
                    let capture = ambition_combat::capture::systems::CaptureFacts::resolve(
                        this_actor_entity,
                        &captives,
                    );
                    // A rider steers its mount, so the pair steers in flight
                    // when the MOUNT does. The rider's own locomotion does not
                    // move the pair: the saddle holds it.
                    let aerial = match riding
                        .and_then(|riding| bodies.get(riding.mount).ok())
                        .and_then(|(_, _, _, _, carrier, _)| carrier)
                    {
                        Some((surface, flight)) => steers_in_flight(surface, flight),
                        None => steers_in_flight(body.surface, body.flight),
                    };
                    let ride_control = (|| {
                        let riding = riding.filter(|_| leased)?;
                        let (slot, mountable, motion, commanded) = mounts.get(riding.mount).ok()?;
                        ambition_mount::active_mount(this_actor_entity, Some(riding), |_| slot.copied())?;
                        let carrier = clusters.get(riding.mount).ok()?;
                        if !carrier.health.alive() {
                            return None;
                        }
                        if mountable.drive.is_some() && mountable.rider_controls_travel(commanded) {
                            return Some(RecoveryControl::Drive {
                                heading: carrier.kin.facing,
                                half_width: carrier.kin.half_extent().dot(motion.basis().side.abs()),
                                jump_off: mountable.jump_off_speed.is_some(),
                            });
                        }
                        if !carrier.flight.fly_enabled {
                            return None;
                        }
                        let tuning = &carrier.config.tuning;
                        let command_speed = tuning.flight_speed(&carrier.policy.0);
                        let authored = bodies.get(riding.mount).ok()?.2;
                        let fallback;
                        let resolved = if let Some(authored) = authored {
                            &authored.0
                        } else {
                            fallback = crate::body::movement::fallback_movement_tuning(tuning, command_speed);
                            &fallback
                        };
                        let basis = motion.basis();
                        Some(RecoveryControl::Flight(ControlledFlight {
                            flight: ae::navigation::FlightFacts {
                                center: carrier.kin.pos,
                                vel: carrier.kin.vel,
                                side: basis.side,
                                down: basis.down,
                                law: ae::navigation::FlightLaw {
                                    top_speed: resolved.flight_terminal_speed,
                                    braking: resolved.flight_accel.min(resolved.flight_drag),
                                },
                                arrival_region: None,
                                in_one_way: false,
                            },
                            bounds: carrier.kin.aabb(),
                            rider_bounds: body.kin.aabb(),
                            command_speed,
                            steering_enabled: mountable.rider_controls_travel(commanded),
                            forced_rise: mountable.cruise.is_some_and(|velocity| velocity.y < 0.0),
                        }))
                    })();
                    let recovery_control = if let Some(control) = ride_control {
                        control
                    } else if matches!(brain_ref, ambition_characters::brain::Brain::StateMachine(
                        ambition_characters::brain::StateMachineCfg::Fighter { state, .. }
                    ) if state.sustained_recovery.is_some()) && reservations.iter().any(|reservation| reservation.rider == this_actor_entity) {
                        RecoveryControl::Reserved
                    } else if let Some(params) = playback
                        .filter(|p| matches!(p.spec.transit(), Some(ambition_entity_catalog::Transit::Teleport { .. })))
                        .and_then(crate::abilities::traversal::teleport::pending_directional_teleport)
                    {
                        RecoveryControl::AimTeleport { distance: params.distance }
                    } else {
                        RecoveryControl::Absent
                    };
                    let mut snapshot = build_enemy_brain_snapshot(
                        &body,
                        motion_model,
                        target_pos,
                        target_alive,
                        crowding,
                        dt,
                        sim_now,
                        enemy_gravity_dir,
                        moveset,
                        Some(brain_ref),
                        // THE BODY'S RUNNING MOVE, so the kit can say which
                        // of its candidates the body could actually BEGIN this
                        // tick. Threaded rather than re-queried because the
                        // brain layer reads no ECS, exactly like the moveset
                        // above.
                        playback,
                        // A body with no movement clusters publishes no
                        // locomotion facts, and "none of them true" is the
                        // honest reading of that.
                        &motion_facts.copied().unwrap_or_default(),
                        capture,
                        &perceived,
                        action_set.and_then(|actions| actions.ranged.as_ref()),
                        // ⭐ HOW WORN THIS BODY'S MOVES ARE, resolved with the
                        // stage's own rules — the same pair the hit resolver
                        // spends. Both halves must be present: a ring with no
                        // declared rules stales nothing, and declared rules
                        // with no ring have nothing to stale.
                        stale_moves
                            .zip(combat_rules.as_ref())
                            .map(|(recent, rules)| WornMoves {
                                recent: *recent,
                                rules: *rules,
                            }),
                        aerial,
                        bodies.get(this_actor_entity).ok().and_then(|(_, _, authored, ..)| authored),
                        // ⭐ THE TRIGGER'S OWN ADMISSION, from the same facts
                        // it reads at acceptance (ACT1).
                        admission_reads.admission(
                            this_actor_entity,
                            Some(&*body.shield),
                            Some(body.jump.recovery_charges),
                            body.resources.as_deref(),
                            action_set,
                            motion_model.shield_tuning().out_of_shield,
                            motion_model.grips_ceiling(body.kin.material, enemy_gravity_dir),
                            if motion_model.axis().is_some() && body.ground.on_ground {
                                moveset.and_then(|moveset| moveset.overhead_anchor_distance(
                                    collision.room(stamp), this_actor_entity, body.kin.pos, enemy_gravity_dir,
                                ))
                            } else {
                                None
                            },
                        ),
                        admission_reads.held_melee(this_actor_entity),
                    );
                    if matches!(snapshot.motion_model, Some(ae::MotionModelSpec::Custom { .. })) {
                        snapshot.custom_motion = kernels.as_deref().map(|table| {
                            std::sync::Arc::new(((*motion_model).clone(), table.clone()))
                        });
                    }
                    snapshot.side_contact_normal = snapshot.side_contact_normal
                        .or_else(|| decision_facts.side_contacts.get(&this_actor_entity).copied());
                    if let (true, Some(normal), Some(water)) =
                        (snapshot.swimming, snapshot.side_contact_normal, body.env_contact.water)
                    {
                        snapshot.bank_ahead =
                            bank_ahead(feature_world, &open_gates, body.kin, enemy_gravity_dir, normal, water.region_aabb);
                    }
                    snapshot.navigation = navigation.of(this_actor_entity);
                    snapshot.execution_withheld = withheld.contains(this_actor_entity);
                    snapshot.pattern = pattern_situations.get(this_actor_entity).ok().cloned();
                    if let Some(moveset) = moveset {
                        let art_floor = room_rules
                            .of(this_actor_entity)
                            .map_or(0.0, |rules| rules.art_hit_area_min);
                        let geometry = ambition_combat::authored_coverage::BodyStrikeGeometry::new(
                            &coverage_source.catalog,
                            &coverage_source.resolver,
                            worn_character.map(ambition_characters::actor::CharacterForm::id),
                            body.kin.canonical_size,
                            drawn_quad.map(|quad| quad.0),
                            art_floor,
                        );
                        for candidate in &mut snapshot.attack_kit {
                            if let Some(spec) =
                                moveset.0.moves.iter().find(|m| m.id == candidate.move_id)
                            {
                                geometry.apply_coverage(&mut candidate.frames, spec);
                                resolve_ride_motion(&mut candidate.frames, spec, &coverage_source.catalog);
                            }
                        }
                    }
                    if let Some(combat) = bodies.get(this_actor_entity).ok().and_then(|(.., combat)| combat) {
                        snapshot.stun_remaining =
                            combat.hitstun_timer.max(combat.hit_lock_timer()).max(combat.hitstop_timer);
                    }
                    if let Some(guard) = bodies.get(this_actor_entity).ok().and_then(|(_, _, _, guard, ..)| guard) {
                        snapshot.guard = ambition_characters::brain::GuardFact {
                            deflects: guard.deflects,
                            broken: guard.broken(),
                        };
                    }
                    // An `Unmirrored` mount shows no turn, so its rider turns
                    // by its own box.
                    if let Some((mount, false, ..)) = riding.and_then(|riding| bodies.get(riding.mount).ok()) {
                        snapshot.actor_half_width = snapshot.actor_half_width.max(mount.size().x * 0.5);
                    }
                    // WHERE THIS WALKER'S GROUND RUNS OUT, asked only for a body
                    // whose profile turns there. The rider knows its surface, so
                    // the question is asked along it: a stride ahead, which is
                    // half the body plus a margin.
                    if body.policy.0.turns_at_ledges {
                        if let Some(momentum) = motion_model.momentum() {
                            snapshot.ground_ends_ahead = ae::movement::ground_ends_ahead(
                                &ambition_platformer2d_world::collision::without_gates(
                                    feature_world,
                                    &open_gates,
                                ),
                                &momentum.state,
                                resolved_frame.get(),
                                body.kin.facing,
                                body.kin.size().x * 0.5 + 8.0,
                            );
                        }
                    }
                    // Tactical queries use the same collision world as movement.
                    // OBS3: the native brain's need and its module consumers'
                    // demand, resolved once, so the module's demand owns
                    // maintenance even over a native brain that perceives nothing.
                    let perception_need = super::super::perception::read_requirement(
                        brain_ref,
                        module_observation.as_deref(),
                    );
                    super::super::perception::enforce_empty_belief_for_none(
                        perception_need,
                        perception_memory.as_deref_mut(),
                    );
                    let fresh_need = super::super::perception::fresh_requirement(
                        brain_ref,
                        module_observation.as_deref(),
                    );
                    let (world_view, believed) = if fresh_need.needs_target_belief() {
                        let self_faction = ambition_combat::targeting::effective_faction(
                            faction
                                .copied()
                                .unwrap_or(ambition_characters::actor::ActorFaction::Enemy),
                            // always `None` on this branch — the loop `continue`s
                            // above for any body a participant drives — and stated
                            // rather than folded away, because the SELF-view is
                            // documented as "real (possession-aware) faction" and a
                            // future reader must see which term carries that.
                            driver,
                        );
                        // The other bodies this actor perceives (§A7): the shared
                        // pre-collected snapshot, BORROWED. Self is excluded by one
                        // comparison inside `build_world_view` against
                        // `PerceptionBody::viewer`; this used to be a per-actor
                        // `Vec` clone of every other row and was measured at half
                        // the hall's cognition cost.
                        let view_peers = perceived.candidates_in(room, body.kin.pos, perception_policy);
                        // Self's own move phase / i-frames come from the SAME per-tick
                        // snapshot every peer's do — one derivation (`body_phase`), so a
                        // body cannot read itself more precisely than its opponent reads it.
                        let self_peer = perceived.peer(this_actor_entity);
                        let mut perception_body = super::super::perception::perception_body_for(
                            &body,
                            self_faction,
                            enemy_gravity_dir,
                            action_set,
                            self_peer,
                            aggression,
                            motion_model,
                            snapshot.running,
                            // ⚠ RAGE IS THIS BODY'S OWN, so it is resolved per
                            // body rather than once for the stage: the same
                            // derivation the hit resolver uses
                            // (`rules.rage_scale(attacker damage)`), read off the
                            // meter this fighter is carrying now.
                            combat_rules.as_ref().map_or_else(
                                ambition_characters::perception::LaunchLaw::default,
                                |rules| ambition_characters::perception::LaunchLaw {
                                    growth_scale: rules.victim_percent_knockback_scale,
                                    growth_base: rules.growth_base,
                                    // ⛔ AND THE FALLBACK GROWTH, WITHOUT WHICH A
                                    // VOLUME THAT AUTHORS `None` READS AS A SET
                                    // LAUNCH. The hit resolver spends this on the
                                    // same volumes; the brain reading `0.0` for
                                    // them put `cellular_pulse` at 140px/s where
                                    // the stage throws it 490.
                                    ruleset_growth: rules.knockback_growth,
                                    rage: rules.rage_scale(body.health.damage_taken()),
                                    base_scale: rules.base_knockback_scale,
                                },
                            ),
                        );
                        if policy.is_some_and(|policy| policy.0.watches) {
                            perception_body.unseen = super::super::perception::unseen_foes(
                                &perception_body,
                                &view_peers,
                                relations,
                                feature_world,
                                perception_memory.as_deref(),
                            );
                        }
                        // ⭐ ONE ADMISSION BOUNDARY. `TacticalWorld` folds the
                        // actors its bounded view attends to; `TargetBelief`
                        // keeps the cheap road and builds no view. See
                        // `perception::perceive_for_decision`.
                        super::super::perception::perceive_for_decision(
                            fresh_need,
                            &perception_body,
                            &view_peers,
                            perceived.projectiles_in(room),
                            feature_world,
                            &open_gates,
                            relations,
                            perception_policy,
                            sim_now,
                            observation_cut,
                            dt,
                            perception_memory.as_deref_mut(),
                        )
                    } else {
                        let believed = if perception_need.needs_target_belief() {
                            super::super::perception::belief_from_nearest(
                                perception_policy, None, perception_memory.as_deref(),
                            )
                        } else {
                            None
                        };
                        (ambition_characters::perception::WorldView::default(), believed)
                    };
                    match believed {
                        Some(Some(pos)) => {
                            snapshot.target_pos = pos;
                            snapshot.target_alive = true;
                        }
                        Some(None) => {
                            snapshot.target_pos = body.kin.pos;
                            snapshot.target_alive = false;
                        }
                        None => {}
                    }
                    let reads_drop_clearance = body.policy.0.tactics.ceiling_drop_px > 0.0
                        && snapshot.target_alive
                        && motion_model.grips_ceiling(body.kin.material, enemy_gravity_dir);
                    if let Some(grip) = snapshot.crawler_grip.as_mut().filter(|_| reads_drop_clearance) {
                        grip.drop_clearance = ceiling_drop_clearance(
                            feature_world, &open_gates, body.kin,
                            enemy_gravity_dir, snapshot.control_down,
                        );
                    }
                    // OBS3: this decision ran for this body, so its module
                    // consumers get its product: the target it admitted (an
                    // `Omniscient` body's knowledge is its global target,
                    // which the snapshot already holds).
                    if let Some(observation) = module_observation.as_deref_mut() {
                        observation.decision = Some(ambition_characters::perception::ModuleDecision {
                            believed: snapshot.target_alive.then_some(snapshot.target_pos),
                        });
                    }
                    let mut bf = ambition_characters::actor::control::ActorControlFrame::neutral();
                    let peaceful = ambition_characters::brain::ActionSet::peaceful();
                    let actions = action_set.unwrap_or(&peaceful);
                    let beat_before = brain_ref.beat();
                    with_causal_sink(&mut causal, || {
                        crate::brain_tick::tick_brain_with_actions_owned(
                            brain_ref,
                            actions,
                            &snapshot,
                            Some(world_view),
                            recovery_control,
                            &mut bf,
                        )
                    });
                    if let Some(attack) = target.entity.and_then(|id| attacks.get(id).ok()) {
                        if snapshot.actor_on_ground && snapshot.target_alive {
                            let side = ae::AccelerationFrame::new(snapshot.control_down).side;
                            if let Some(axis) = leave_warning(&attack.warnings, body.kin.pos, body.kin.size() * 0.5, side, target_pos) {
                                bf = ambition_characters::actor::control::ActorControlFrame::neutral();
                                bf.locomotion = ae::LocalAxes::new(axis, 0.0);
                                bf.facing = if axis == 0.0 { snapshot.actor_facing } else { -axis };
                            }
                        }
                    }
                    if let Some(beat) = brain_ref.beat().filter(|beat| Some(*beat) != beat_before) {
                        decisions.beats.push((this_actor_entity, beat));
                    }
                    bf
                } else {
                    if !clusters.contains(this_actor_entity) {
                        continue;
                    }
                    ambition_characters::actor::control::ActorControlFrame::neutral()
                };
                // Decision ends in a plain value. The next phase is the only
                // autonomous writer of `ActorControl`; movement cannot begin until
                // that publish has completed. A body with no control component still
                // advances its brain state, matching the old fused path.
                if has_control {
                    decisions.frames.push((this_actor_entity, brain_frame));
                }
            }
        }
    }
}

/// Leave the nearest edge of the whole marked area. Allow for the body
/// width and one more step so it does not walk back into the warning.
fn leave_warning(
    warnings: &[(ae::Vec2, ae::Vec2)], pos: ae::Vec2, half: ae::Vec2, side: ae::Vec2, foe: ae::Vec2,
) -> Option<f32> {
    let down = ae::Vec2::new(-side.y, side.x);
    let intervals = warnings.iter().filter_map(|&(center, extent)| {
        let delta = center - pos;
        let span = extent + half;
        if delta.dot(down).abs() > span.dot(down.abs()) { return None; }
        let x = delta.dot(side);
        let radius = span.dot(side.abs()) + 4.0;
        Some((x - radius, x + radius))
    });
    let mut left = 0.0_f32;
    let mut right = 0.0_f32;
    // Adjacent marks can overlap. Do not escape one into the next.
    loop {
        let previous = (left, right);
        for (a, b) in intervals.clone() {
            if b >= left && a <= right {
                left = left.min(a);
                right = right.max(b);
            }
        }
        if previous == (left, right) { break; }
    }
    if left == right {
        return intervals.clone().any(|(a, b)| b >= -8.0 && a <= 8.0).then_some(0.0);
    }
    let go_right = right < -left || (right == -left && (foe - pos).dot(side) < 0.0);
    Some(if go_right { 1.0 } else { -1.0 })
}

#[test]
fn a_defender_leaves_overlapping_warnings_by_the_open_side() {
    let mark = |x| (ae::Vec2::new(x, 0.0), ae::Vec2::splat(24.0));
    let dodge = |marks: &[(ae::Vec2, ae::Vec2)]| {
        leave_warning(marks, ae::Vec2::ZERO, ae::Vec2::splat(8.0), ae::Vec2::X, ae::Vec2::X)
    };
    assert_eq!(dodge(&[mark(-6.0)]), Some(1.0));
    assert_eq!(dodge(&[mark(50.0), mark(-6.0)]), Some(-1.0));
    assert_eq!(dodge(&[mark(-6.0), mark(50.0)]), Some(-1.0));
    assert_eq!(dodge(&[mark(40.0)]), Some(0.0));
    assert_eq!(dodge(&[mark(60.0)]), None);
}

/// PUBLISH — commit this tick's autonomous decisions to body control.
///
/// This is intentionally the only autonomous `ActorControl` mutation after brain
/// evaluation. The system is narrow enough that Bevy's access graph expresses
/// the authority edge directly: DECIDE writes a derived buffer, PUBLISH writes
/// control, and integration only follows after PUBLISH.
pub(crate) fn publish_actor_decision_frames(
    decisions: Res<ActorDecisionFrames>,
    mut controls: Query<
        &mut ambition_characters::control::ActorControl,
        Without<ambition_characters::control::DrivingParticipant>,
    >,
) {
    for (entity, frame) in &decisions.frames {
        if let Ok(mut control) = controls.get_mut(*entity) {
            control.0 = *frame;
        }
    }
}

/// Anti-clump route steering for the adhesive crawler: does a same-kind
/// neighbor sit directly ahead along the crawl tangent (derived from the
/// published support normal and route direction)? Pure, so the reversal rule is
/// unit-testable without the phase context.
pub(crate) fn crawler_neighbor_blocks(
    pos: ae::Vec2,
    size: ae::Vec2,
    route_direction: f32,
    surface_normal: ae::Vec2,
    neighbor: ae::Vec2,
) -> bool {
    let n = surface_normal;
    let tangent = ae::Vec2::new(-n.y * route_direction, n.x * route_direction);
    let delta = neighbor - pos;
    let along = delta.dot(tangent);
    let perp = delta.dot(n);
    let body_long = size.x * 0.5;
    let body_thick = size.y * 0.5;
    along > 0.0 && along < body_long + 6.0 && perp.abs() < body_thick + 4.0
}

pub(super) fn ceiling_drop_clearance(
    world: &ae::World,
    open_gates: &[&str],
    body: &ae::BodyKinematics,
    gravity: ae::Vec2,
    control_down: ae::Vec2,
) -> ambition_characters::brain::snapshot::CeilingDropClearance {
    use ambition_characters::brain::snapshot::CeilingDropClearance;

    // The corners need this much space at the start of the fall.
    let radius = (body.canonical_size.length() * 0.5 + 2.0) * body.material.scale();
    let fall = gravity * radius;
    let side = ae::AccelerationFrame::new(control_down).side;
    let obstructed = |direction: f32| {
        let across = side * (radius * direction);
        let origin = body.pos;
        let bounds = ae::Aabb::new(origin + (fall + across) * 0.5, (fall.abs() + across.abs()) * 0.5);
        let corners = [origin, origin + across, origin + across + fall, origin + fall];
        world.blocks.near(bounds).into_iter().any(|block| {
            ae::collision_semantics::is_full_collision_surface(block.kind)
                && !open_gates.contains(&block.name.as_str())
                && ae::world::convex_strictly_overlaps(&corners, block.aabb)
        }) || world.chains.near(bounds).into_iter().any(|chain| {
            chain.kind == ae::world::SurfaceKind::Solid && (0..chain.segment_count()).any(|index| {
                let (from, to) = chain.segment(index);
                let local = |point: ae::Vec2| {
                    let delta = point - origin;
                    ae::Vec2::new(delta.dot(side) * direction, delta.dot(gravity))
                };
                let from = local(from);
                let area = ae::Aabb { min: ae::Vec2::ZERO, max: ae::Vec2::splat(radius) };
                ae::geometry::aabb_line_interval(from, local(to) - from, area)
                    .is_some_and(|hit| hit.enter < 1.0 && hit.exit > 0.0)
            })
        })
    };
    match (obstructed(-1.0), obstructed(1.0)) {
        (false, false) => CeilingDropClearance::Clear,
        (true, false) => CeilingDropClearance::StepAway(1.0),
        (false, true) => CeilingDropClearance::StepAway(-1.0),
        (true, true) => CeilingDropClearance::Blocked,
    }
}

/// The highest a bank is over the water for a body to get out on it (px): what
/// a jump with the head out of the water clears.
const BANK_RISE: f32 = 64.0;

/// Is there room for the body past the contact with `normal`, over the water
/// and in reach of a jump out of it? A bank has it. A wall that goes on up,
/// or the ceiling of a tank, does not.
fn bank_ahead(
    world: &ae::World,
    open_gates: &[&str],
    body: &ae::BodyKinematics,
    gravity: ae::Vec2,
    normal: f32,
    water: ae::Aabb,
) -> bool {
    let frame = ae::AccelerationFrame::new(gravity);
    let half = body.size() * 0.5;
    let half_down = (half * frame.down).length();
    let half_side = (half * frame.side).length();
    let surface = water.min.dot(frame.down).min(water.max.dot(frame.down));
    let past = body.pos - frame.side * (normal.signum() * half_side * 2.0);
    // A little less than the body, so what it only touches does not stop it.
    let room = half - ae::Vec2::splat(1.0);
    [0.0, 0.25, 0.5, 0.75, 1.0].into_iter().any(|share| {
        let center = surface - share * BANK_RISE - half_down;
        let at = ae::Aabb::new(past + frame.down * (center - past.dot(frame.down)), room);
        !world.blocks.near(at).into_iter().any(|block| {
            ae::collision_semantics::is_full_collision_surface(block.kind)
                && !open_gates.contains(&block.name.as_str())
                && ae::AabbExt::strict_intersects(at, block.aabb)
        })
    })
}

/// The per-body ACTOR movement integrator — the actor-species sibling of
/// [`crate::body::integration::integrate_home_body`]. Both bottom out in the SAME engine seam
/// (`ae::step_motion`, reached here via `update_actor` →
/// `integrate_body`); this wrapper adds the actor-species orchestration the home
/// body doesn't need (dead/revive, AI evaluation, surface-walker step, flight
/// tuning) and reacts to the integration: the revive flash on the dead→alive edge,
/// the shark-charge crash `HitEvent`, the blink SFX/VFX for a teleport, and the
/// frame-oriented `CenteredAabb` publish. It writes the post-integration frame back
/// onto `ActorControl` so `emit_brain_action_messages` sees the same frame the old
/// fused loop did.
#[allow(clippy::too_many_arguments)]
fn integrate_actor_body(
    kernels: Option<&ambition_platformer2d_core::movement::MotionKernels>,
    actor_entity: Entity,
    em: &mut ActorMut<'_>,
    aabb: &mut CenteredAabb,
    combat: &mut BodyCombat,
    mut control: Option<&mut ambition_characters::control::ActorControl>,
    anim: Option<Mut<'_, ambition_characters::actor::BodyAnimFacts>>,
    // The body's coarse footprint size: `Some` (a boss's composite render
    // envelope, from `BodyEnvelope`) publishes the `CenteredAabb` at that size;
    // `None` (every ordinary actor) publishes it at `em.kin.size` — the
    // collision box IS the footprint. This is the envelope split (AJ5.1) that
    // lets a boss share this ONE integrator instead of a bespoke arm.
    envelope: Option<ae::Vec2>,
    // The body's motion IDENTITY (AJ11 / R9.1): `None` / `AxisSwept` = the
    // axis-role swept path below; `SurfaceMomentum` dispatches to the
    // surface-follower solver — a policy field on the ONE integrator, the
    // `Perception` pattern, never a parallel system.
    motion_model: &mut MotionModel,
    // Somebody is riding THIS body. Guards the charge-crash suicide.
    is_being_ridden: bool,
    condition: BodyCondition,
    feature_world: &ae::World,
    steering: &ActorSteering,
    motion_frame: ae::MotionFrame,
    // The live move's authored motion lock (`MoveSpec::motion_scale_at` of the
    // body's current `MovePlayback`; `1.0` with no move playing). Applied to the
    // controller's steering intent HERE — controller attempts, body enforces —
    // so a committed heavy strike damps its owner for every controller alike
    // (autonomous brain, possession, replay).
    move_motion_scale: f32,
    // The move PLAYING on this body — the last term of the helpless derivation,
    // and the VALUE rather than a bool because only a RECOVERY postpones it.
    playing_a_move: Option<&ambition_combat::moveset::MovePlayback>,
    dt: f32,
    hitstun_control_scale: f32,
    // This body's own movement feel, when its character authored one.
    //
    // The actor twin of the player loop's `authored_tuning`. Threaded rather
    // than resolved here because the component lives on the entity and this
    // function takes clusters, not a `World`.
    authored_tuning: Option<&ae::MovementTuning>,
    frame_out: &mut crate::body::BodyFrameOutput,
    #[cfg(feature = "causal")] record_operations: bool,
    // The other solid bodies this one may not walk through, resolved from
    // the pre-integration snapshot by the caller. Inert for a body whose
    // composition never granted the capability, which is every body outside a
    // ruleset that opted its cast in.
    contact_field: ae::BodyContactField<'_>,
    portal: Option<ae::frame::thread::MotionAdmission<'_>>,
) -> BodyIntegrationEffects {
    let mut effects = BodyIntegrationEffects::default();
    // The brain's intent for this body, produced upstream in `tick_actor_brains`.
    let brain_frame = control
        .as_deref()
        .map(|c| c.0)
        .unwrap_or_else(ambition_characters::actor::control::ActorControlFrame::neutral);
    // The move motion lock scales steering INTENT magnitude only — and it is
    // `ActorControlFrame`'s own rule now, because the HOME road applies the
    // identical one and two copies would drift.
    let mut brain_frame = brain_frame.damped_by_move_motion(move_motion_scale);
    // The same animation fact that a charging player publishes: the body
    // displays a held aim pose before the first shot, not a false muzzle flash.
    if let Some(mut anim) = anim {
        if anim.aim_anim_active != brain_frame.ranged_aim_held {
            anim.aim_anim_active = brain_frame.ranged_aim_held;
        }
    }
    let previous_pos = em.kin.pos;
    let shark_charge_vec = brain_frame.velocity_target.vec();
    // Respawn blink: `em.update` revives a dead body in place; apply the revive
    // flash here on the dead→alive transition (the damage-blink lives on
    // `BodyCombat`).
    let was_dead = !em.health.alive();
    // `motion_frame` is the body's per-tick resolved frame, published ONCE by
    // the frame resolution phase and read from the body's
    // `ResolvedMotionFrame` by this driver — the same value the brain
    // interpreted controller input in earlier this tick.
    // Crawler route steering is CONTROLLER-side: reverse the crawl when a
    // same-kind neighbor blocks the path ahead (anti-clump). The kernel only
    // moves; the ECS resolves steering intent.
    if motion_model.is_crawler() {
        let route_intent = brain_frame.locomotion.x;
        let route_direction = if route_intent.abs() > 0.001 { route_intent.signum() } else { 0.0 };
        if let Some(neighbor) = steering.neighbor_by_entity.get(&actor_entity).copied() {
            if crawler_neighbor_blocks(
                em.kin.pos,
                em.kin.size(),
                route_direction,
                em.surface.surface_normal,
                neighbor,
            ) {
                // Submit the route turn to the same admitted movement step.
                brain_frame.facing = -route_direction;
                brain_frame.locomotion.x = -route_intent;
            }
        }
    }
    // One named predicate, asked on both roads.
    //
    // so if hitlag ever feels too sticky, tune its DURATION or SHAPE.
    // Restoring a controlled-body/actor asymmetry here is forbidden, and a
    // comment recommending it is how the last one nearly got restored.
    let (frame, move_events) = update_actor(
        kernels,
        em,
        feature_world,
        dt,
        condition,
        brain_frame,
        motion_model,
        motion_frame,
        playing_a_move,
        hitstun_control_scale,
        authored_tuning,
        combat,
        contact_field,
        portal,
    );
    if was_dead && em.health.alive() {
        combat.hit_flash = 0.24;
    }
    // "Stopped dead by a wall" reads a body that wanted to charge and did not
    // move. On a tick with no time in it (an impact hitstop, a frozen clock)
    // nothing moves, and a riderless shark mid-charge blew itself up whenever
    // anyone else landed a heavy blow.
    let shark_crashed = dt > 0.0 && shark_charge_crashed(em, is_being_ridden, shark_charge_vec, previous_pos);
    let mut frame = frame;
    if shark_crashed {
        // ⛔⛔ THIS KILLS OUTRIGHT, WHATEVER THE POOL IS. The damage below is the
        // body's ENTIRE remaining health, so a charge crash is a detonation and
        // not a hit — which is why raising a summoned shark's HP does nothing
        // about it. Named in the log because "its health pool reached zero" and
        // "it blew itself up" are the same reading downstream and want different
        // fixes.
        bevy::log::info!(
            target: "ambition::mount",
            "charge crash DETONATES: entity={actor_entity:?} being_ridden={is_being_ridden}              health_spent={}",
            em.health.current().max(1),
        );
        effects.hits.push(HitEvent { status: None,
            origin: None,
            properties: Default::default(),
            contact: None,
            pieces: Vec::new(),
            strike_sfx: None,
            volume: em.kin.aabb().into(),
            damage: em.health.current().max(1),
            source: HitSource::Contact,
            attacker: Some(actor_entity),
            room: None,
            target: HitTarget::Body(actor_entity),
            mode: HitMode::Knockback,
            knockback: None,
            ignored_targets: Vec::new(),
            attacker_move_instance: None,
        });
        frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    }
    // THE BLAST ZONE. The kernel's gate flags a body that left the world, and
    // for an actor that flag was read for presentation and then dropped on the
    // floor — so an enemy that walked into a pit, or a fighter knocked off a
    // stage, fell FOREVER: still alive, still ticked, still accelerating, still
    // in every broadcast loop, with nothing anywhere to end it. Actors are never
    // teleported to the player spawn, and the comment promising that "the
    // actor's damage / OOB systems own that" named systems that do not exist.
    //
    // The fix rides the channel the shark-crash above already uses: a
    // world-caused death is a lethal hit whose attacker is nobody. That buys
    // the whole existing death pipeline unchanged — `RulesetOwnsDeath`, the
    // authored respawn policy, the banner, the death cue, and an
    // `ActorDiedMessage` carrying `HitSource::LeftTheWorld`.
    //
    // Gated on ALIVE, because the gate is a position test and re-fires every tick the body is
    // past the margin.
    // Water ends a body that cannot swim by the same road. The kernel stops
    // such a body on the spot, so without this it stands in the water for good.
    let the_world_kills = match move_events.reset {
        Some(ae::ResetCause::LeftTheWorld) => Some(HitSource::LeftTheWorld),
        Some(ae::ResetCause::Drowned) => Some(HitSource::Drowned),
        _ => None,
    };
    if let Some(source) = the_world_kills.filter(|_| em.health.alive()) {
        effects.hits.push(HitEvent { status: None,
            origin: None,
            properties: Default::default(),
            contact: None,
            pieces: Vec::new(),
            strike_sfx: None,
            volume: em.kin.aabb().into(),
            damage: em.health.current().max(1),
            source,
            // Nobody. Crediting the last attacker for a knock-off is a RULES
            // question a platform fighter answers with its own hitlag memory,
            // and this seam must not pre-empt it by guessing.
            attacker: None,
            room: None,
            // This body, resolved: the blast zone caught exactly one body, and
            // a broadcast over its AABB would also catch whoever chased it out.
            target: HitTarget::Body(actor_entity),
            mode: HitMode::Knockback,
            knockback: None,
            ignored_targets: Vec::new(),
            attacker_move_instance: None,
        });
    }
    // Fly-toggle + shield are resolved INSIDE `em.update`'s shared pipeline. The kernel NAMED
    // what it did; hand that to the instrument beside the FX that already read it. One publish
    // covers every kernel velocity writer, which is why this is not sixty-eight
    // instrumentations.
    #[cfg(feature = "causal")]
    if record_operations && !move_events.operations.is_empty() {
        effects.movements = Some(crate::causal::BodyMovementOps {
            body: actor_entity,
            ops: move_events.operations.clone(),
        });
    }
    // Canonical composite envelopes and collision bodies use the same material map.
    let footprint = envelope.unwrap_or(em.kin.canonical_size);
    ambition_combat::body_geometry::publish_body_footprint(aabb, em.kin, footprint);
    // Publish the post-integration frame (identical to the brain frame except a
    // shark-crash zeroes it) so `emit_brain_action_messages` — which runs after
    // WorldPrep — sees the same frame the old fused loop did.
    if let Some(control) = control.as_deref_mut() {
        control.0 = frame;
    }
    *frame_out = crate::body::BodyFrameOutput { events: move_events, reset: None, stamp: None };
    effects
}

/// Snapshot grounded solid-body contact boxes before any body integrates.
///
/// All bodies resolve against the same entry poses, avoiding query-order
/// dependence. Airborne bodies are excluded; standing on another body is handled
/// by footstool semantics. The snapshot is cleared every tick before republishing.
///
/// A body in a portal pair is in two places
/// (`docs/systems/portals.md`): it blocks with
/// each of its pieces, the part through the pair where it is, at the far
/// end, moving as the pair carries it. Its own entry is its whole box, first.
pub fn snapshot_body_contact(
    marked: Query<(), With<ambition_platformer2d_core::movement::BodyContact>>,
    rules: ambition_platformer2d_world::governing_rules::RulesOf<ambition_platformer2d_core::movement::BodyContact>,
    mut snapshot: ResMut<ambition_platformer2d_shared_tangle::body::BodyContactSnapshot>,
    bodies: Query<(
        bevy::prelude::Entity,
        &ambition_platformer2d_core::BodyKinematics,
        &ae::BodyGroundState,
        Option<&ambition_platformer2d_core::movement::BodyContact>,
        Option<&ambition_characters::actor::BodyHealth>,
    )>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    // Last tick's pairs and straddlers: where each body is as this tick begins.
    passages: Option<Res<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
) {
    snapshot.clear();
    if marked.is_empty() && !rules.any_live_declaration() { return; }
    let passages = passages.as_deref().filter(|passages| passages.has_straddlers());
    // Keep the other boxes only when a body can meet them through a pair.
    let mut boxes: Vec<(bevy::prelude::Entity, Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, ae::Aabb, ae::Vec2,
    )> =
        Vec::new();
    for (entity, kinematics, ground, contact, health) in &bodies {
        if !ground.on_ground || health.is_some_and(|health| !health.alive()) {
            continue;
        }
        let Some(contact) = contact.or_else(|| rules.of(entity)) else { continue; };
        let room = rooms.of(entity);
        let contact_box = kinematics.aabb();
        // its ENTRY velocity — this pass runs before any body resolves its
        // controller, which is the whole point of a common snapshot.
        snapshot.push(entity, room, contact_box, kinematics.vel, contact.resistance,
        );
        let Some(passages) = passages else {
            continue;
        };
        boxes.push((entity, room, contact_box, kinematics.vel));
        if passages.straddled_by(entity).is_none() {
            continue;
        }
        let Ok(material) = kinematics.material_map() else { continue; };
        let Ok(pieces) = passages.body_world_pieces(&ae::CombatVolume::aabb(contact_box), entity, material, kinematics.pos, room) else { continue; };
        for piece in pieces.iter()
            .filter(|piece| piece.is_carried())
        {
            // The part of the box the pair carries, as a box (exact for a
            // floor, wall or ceiling pair, which keeps boxes boxes).
            let Some(part) = piece.region().and_then(|region| bounding_box(&region)) else {
                continue;
            };
            let Ok(velocity) = piece.carry_dir(kinematics.vel) else { continue; };
            snapshot.push_part(entity, room, part, velocity);
            boxes.push((entity, room, part, velocity));
        }
    }
    // A body in a pair meets what is at its far end: each other box in front
    // of the exit and inside its opening, mapped back through the pair.
    let Some(passages) = passages else {
        return;
    };
    for (entity, _, ground, ..) in &bodies {
        let Some(link) = passages.straddled_by(entity).filter(|_| ground.on_ground) else {
            continue;
        };
        let back = ae::frame::Iso2::through(&link.exit.frame, &link.enter.frame, link.convention);
        let [behind, lo, hi] = ae::frame::thread::opening(&link.exit);
        let slab = [behind.flipped(), lo, hi];
        let room = rooms.of(entity);
        for (other, other_room, other_box, velocity) in &boxes {
            if *other == entity || *other_room != room {
                continue;
            }
            let outline = vec![
                other_box.min,
                ae::Vec2::new(other_box.max.x, other_box.min.y),
                other_box.max,
                ae::Vec2::new(other_box.min.x, other_box.max.y),
            ];
            let Some(there) = ae::frame::thread::clip_convex(outline, &slab) else {
                continue;
            };
            let mapped: Vec<ae::Vec2> = there.iter().map(|p| back.point(*p)).collect();
            if let Some(part) = bounding_box(&mapped) {
                snapshot.push_seen_by(entity, part, back.vec(*velocity));
            }
        }
    }
}

/// The box around `points`.
fn bounding_box(points: &[ae::Vec2]) -> Option<ae::Aabb> {
    let (lo, hi) = points
        .iter()
        .fold((ae::Vec2::splat(f32::MAX), ae::Vec2::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    ae::geometry::aabb_from_min_max(lo.x, lo.y, hi.x, hi.y)
}

/// What the attack kit's regions are resolved from: the authored-volume
/// resolver the strike spawn uses and the catalog it is asked with. One
/// parameter, because `tick_actor_brains` is at Bevy's parameter limit.
#[derive(bevy::ecs::system::SystemParam)]
pub struct AuthoredCoverageSource<'w> {
    pub resolver: Res<'w, ambition_combat::authored_volumes::AuthoredAttackVolumeResolver>,
    pub catalog: Res<'w, ambition_characters::actor::character_catalog::CharacterCatalog>,
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct BodyIntegrationMessages<'w, 's> {
    pub hit_events: ambition_combat::HitWriter<'w, 's>,
    /// The kernel's operation list, for the causal instrument. `Option` so a
    /// composition with no inspector registers nothing and publishes nothing —
    /// the rule the damage path already documents.
    #[cfg(feature = "causal")]
    pub movement_ops: Option<MessageWriter<'w, crate::causal::BodyMovementOps>>,
}

#[derive(Default)]
struct BodyIntegrationEffects {
    hits: Vec<HitEvent>,
    #[cfg(feature = "causal")]
    movements: Option<crate::causal::BodyMovementOps>,
}

impl BodyIntegrationEffects {
    fn is_empty(&self) -> bool {
        let empty = self.hits.is_empty();
        #[cfg(feature = "causal")]
        let empty = empty && self.movements.is_none();
        empty
    }
}

#[derive(Default)]
struct BodyIntegrationWorker {
    contacts: Vec<ae::BodyContactBlocker>,
    effects: Vec<(Entity, BodyIntegrationEffects)>,
}

/// Scratch storage for independent body steps and their ordered effects.
#[derive(Default)]
pub struct BodyIntegrationBuffers {
    workers: bevy::utils::Parallel<BodyIntegrationWorker>,
    completed: Vec<(Entity, BodyIntegrationEffects)>,
}

/// Fewer bodies than this go on one thread: to wake the workers costs more than
/// to move them.
const MIN_PARALLEL_BODIES: usize = 32;

/// Run `step` on each body with the buffers of its worker.
fn for_each_body<D, F>(
    bodies: &mut Query<D, F>,
    workers: &bevy::utils::Parallel<BodyIntegrationWorker>,
    step: impl Fn(&mut BodyIntegrationWorker, bevy::ecs::query::QueryItem<'_, '_, D>) + Send + Sync + Clone,
) where
    D: bevy::ecs::query::IterQueryData,
    F: bevy::ecs::query::QueryFilter,
{
    if bodies.iter().size_hint().1.is_some_and(|most| most < MIN_PARALLEL_BODIES) {
        let mut worker = workers.borrow_local_mut();
        for body in &mut *bodies {
            step(&mut worker, body);
        }
    } else {
        bodies.par_iter_mut().for_each_init(|| workers.borrow_local_mut(), |worker, body| step(worker, body));
    }
}

/// Advance all live bodies in the shared integration phase.
/// Brains publish accepted control before this phase. Each body reads the
/// collision world for its room and its own contact, tuning, and envelope data.
#[allow(clippy::too_many_arguments)]
pub fn integrate_sim_bodies(
    passages: Option<Res<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
    // Empty in every composition that has not granted the capability, and an empty snapshot
    // answers `BodyContactField::NONE` for every body.
    contact: Res<ambition_platformer2d_shared_tangle::body::BodyContactSnapshot>,
    mut buffers: Local<BodyIntegrationBuffers>,
    // The sim clock, and the pace of each body's room: a connect holds its
    // own room's bodies while another room plays on (ISL-1b).
    (world_time, freeze, tick, sessions, sim_ids, kernels): (
        Res<WorldTime>, ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
        Option<Res<ambition_time::SimTick>>,
        Query<&ambition_platformer2d_shared_tangle::lifecycle::SessionScopedEntity>,
        Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
        Option<Res<ambition_platformer2d_core::movement::MotionKernels>>,
    ),
    // The one composer of the collision world: the room, its moving platforms
    // and the feature overlay, as every other simulated collider reads it.
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    // Each body collides with the walls of its own live room.
    body_rooms: Query<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    feels: ambition_combat::feel::Feels,
    steering: Res<ActorSteering>,
    active_tuning: Res<ambition_platformer2d_core::ActiveMovementTuning>,
    mut cues: BodyIntegrationMessages,
    mut actors: Query<
        (
            Entity,
            &mut CenteredAabb,
            &mut BodyCombat,
            Option<&mut ambition_characters::control::ActorControl>,
            (Option<&mut ambition_characters::actor::BodyAnimFacts>, &mut crate::body::BodyFrameOutput),
            // ⛔⛔ THE SADDLE, NOT THE RIDER'S MARKER. This row used to read
            // `Option<&Mounted>`, and `Mounted` is stamped on the RIDER — see
            // `mount::board`, which puts `RidingOn`/`Mounted` on the rider and
            // `MountSlot` on the mount. So a shark CARRYING a rider never had
            // `Mounted`, this always resolved false, and the `!is_mounted` guard
            // on the charge-crash suicide never fired. The pirate boarded and the
            // shark detonated itself against the stage about twenty milliseconds
            // later, every single time, taking the recovery with it.
            //
            // ⭐ THE QUESTION IS "AM I BEING RIDDEN", and only the saddle answers
            // it. Asking the rider's marker of a mount is a category error that
            // reads as a plain `false`, which is why it survived: the guard was
            // there, it was spelled right, and it was wired to a component this
            // entity can never have.
            Option<&ambition_mount::MountSlot>,
            // ⛔⛔ THE OTHER END OF THE SAME RELATIONSHIP, and it is a different
            // question. `MountSlot` above says "somebody is riding ME"; this
            // says "somebody is carrying me". A body can be either, neither, or
            // — a rider on a mount that is itself ridden — both.
            bevy::prelude::Has<ambition_platformer2d_core::PoseOwnedExternally>,
            &mut MotionModel,
            &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
            &mut ambition_platformer2d_core::BodyMotionFacts,
            Option<ambition_platformer2d_actor_spawn::body_seed::clusters::ActorClusterQueryData>,
            // The body's live move, if any — its authored per-window motion
            // lock scales the steering intent inside `integrate_actor_body`.
            Option<&ambition_combat::moveset::MovePlayback>,
            // The body's own FEEL, if its character authored one.
            //
            // this component was GRANTED to every seated fighter and read by nobody on this path:
            // `presentation.rs` inserts it precisely so a seated fighter and a worn player move
            // alike, and the only consumer in the repository was the PLAYER loop below.
            Option<&ambition_platformer2d_core::AuthoredMovementTuning>,
            Option<&ambition_combat::BodyEnvelope>,
            // Has this body's death window been opened (ADR 0033)? ⛔⛔ THIS WAS
            // HARD-CODED `false` at the `step_body` call, under a comment
            // stating as a FACT that `OutOfPlay` is only ever granted to a
            // participant's body — true only while `open_death_interlude` was
            // the sole opener. A Smash fighter is NOT a `PlayerEntity`, so when
            // the stocks respawn beat began opening a window (D201) the body it
            // was meant to hold still went on integrating: it kept the velocity
            // that launched it and coasted through the wait, and a held jump
            // still reached it.
            //
            // The player query below has always read this. Two roads, one
            // question — see the `playing_a_move` note on `update_actor`,
            // which is the same defect on the same function.
            //
            // ACT2: and the share of this step its action may spend, and the
            // gameplay dilation of its whole clock, which travel spends too.
            (
                bevy::prelude::Has<ambition_combat::death_rules::OutOfPlay>,
                Option<&ambition_characters::actor::BodyActionStep>,
                Option<&ambition_time::ClockDilation>,
                Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
                Option<&ambition_platformer2d_shared_tangle::lifecycle::SessionScopedEntity>,
                Option<&ambition_mount::MountReservedFor>,
                Option<&crate::body::lead::Leading>,
            ),
        ),
        (
            With<FeatureSimEntity>,
            With<ambition_combat::components::ActorTarget>,
            Without<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
        ),
    >,
    // The controller adapters borrow disjoint body sets. Both publish the same
    // movement output for feedback and downstream policy.
    mut players: Query<
        (
            // Whose body this is, so the contact snapshot can hand it every
            // OTHER solid body's box without including its own.
            Entity,
            ae::BodyClusterQueryData,
            // MUTABLE so the body step can bank and spend the automatic
            // displacement it owes after a hitlag — see `BodyCombat::asdi_owed`.
            &mut BodyCombat,
            // the body's own reason set, because a hazard TILE is damage.
            // A player who cannot be hurt — a super form, a transformation beat,
            // a scripted grant — must not be reset to spawn by walking over
            // spikes. `Option` because a home body without health is a valid
            // scratch/test body and there is nothing to ask.
            Option<&ambition_characters::actor::BodyHealth>,
            &ambition_characters::control::ActorControl,
            &mut CenteredAabb,
            &mut crate::body::BodyFrameOutput,
            &mut MotionModel,
            &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
            &mut ambition_platformer2d_core::BodyMotionFacts,
            // The body's live move, exactly as the actor query above carries it:
            // its authored per-window motion lock scales this body's steering
            // intent too. ⛔⛔ IT WAS ABSENT HERE, so every rule expressed as a
            // motion lock — a committed swing, and the charge root Jon asked for
            // by name — was live for brain-driven bodies and silently off for the
            // one a human drives.
            Option<&ambition_combat::moveset::MovePlayback>,
            // A body that authors its own axis feel (a demo protagonist) carries
            // this; the shared sandbox protagonist does not and tracks the F3
            // dev tuning live (see the per-body resolve below).
            Option<&ambition_platformer2d_core::AuthoredMovementTuning>,
            // Has this participant's attempt already ended (ADR 0033)? The
            // world's reset gate must not act on a body that has already lost —
            // see the guard inside `integrate_home_body`.
            //
            // And: does something else have this body's pose? The same fact
            // the actor query above reads. A home body in a scripted transit
            // has it.
            (
                bevy::prelude::Has<ambition_combat::death_rules::OutOfPlay>,
                bevy::prelude::Has<ambition_platformer2d_core::PoseOwnedExternally>,
                // ACT2: the share of this step its action may spend, and its
                // gameplay clock dilation.
                Option<&ambition_characters::actor::BodyActionStep>,
                Option<&ambition_time::ClockDilation>,
                Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
                Option<&ambition_platformer2d_shared_tangle::lifecycle::SessionScopedEntity>,
            ),
        ),
        With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
    >,
) {
    let dt = world_time.sim_dt();
    // Compose before the parallel reads. Every body reads the same entry
    // geometry and contact snapshot; only its own components can change.
    let composed = collision.prepare_physical();
    let room_scale = freeze.for_bodies();
    let BodyIntegrationBuffers { workers, completed } = &mut *buffers;
    #[cfg(feature = "causal")]
    let record_operations = cues.movement_ops.is_some();
    // ── ACTOR bodies (the per-body integrator, symmetric with the home body's) ──
    for_each_body(&mut actors, workers, |scratch, (
        actor_entity,
        mut aabb,
        mut combat,
        mut control,
        (anim, mut frame_out),
        mounted,
        pose_owned_externally,
        mut motion_model,
        resolved_frame,
        mut motion_facts,
        clusters,
        playback,
        authored_tuning,
        envelope,
        (out_of_play, action_step, dilation, room, session, reservation, leading),
    )| {
        let Some(mut cq) = clusters else {
            return;
        };
        // The walls as they stand for this body: a gate open for it (Q54) is
        // not among them.
        let Some(feature_world) = composed.physical_for(&collision, room, actor_entity)
        else {
            return;
        };
        let feature_world: &ambition_platformer2d_core::World = &feature_world;
        let mut em = cq.as_actor_mut();
        let approach = reservation.and_then(|reservation| reservation.entry_speed).map(|speed| {
            let mut law = authored_tuning.map(|tuning| tuning.0).unwrap_or_else(|| {
                let tuning = &em.config.tuning;
                crate::body::movement::fallback_movement_tuning(tuning, tuning.flight_speed(&em.policy.0))
            });
            law.flight_terminal_speed = speed;
            law.flight_accel = 12.0 * speed;
            law.flight_drag = law.flight_accel;
            law
        });
        // A body with short legs keeps ahead of the player it leads.
        let own_law = || authored_tuning.map(|tuning| tuning.0).unwrap_or_else(|| {
            let tuning = &em.config.tuning;
            crate::body::movement::fallback_movement_tuning(tuning, tuning.flight_speed(&em.policy.0))
        });
        let short_legs = leading.map(|leading| leading.stride).filter(|stride| *stride > 1.0 && approach.is_none())
            .map(|stride| (own_law(), stride));
        let approach = approach.or_else(|| short_legs.map(|(mut law, stride)| {
            law.max_run_speed *= stride;
            law
        }));
        // Travel spends the gameplay dilation of the body's clock, never its
        // proper-time rate: a relativistic body's coordinate motion is on
        // world time (ADR 0011).
        let action_share = ambition_characters::actor::BodyActionStep::share(action_step, &combat)
            * ambition_time::ClockDilation::or_default(dilation).0;
        let effects = integrate_actor_body(
            kernels.as_deref(),
            actor_entity,
            &mut em,
            &mut aabb,
            &mut combat,
            control.as_deref_mut(),
            anim,
            envelope.map(|envelope| envelope.0),
            &mut motion_model,
            // Ridden means somebody is IN the saddle, not merely that a saddle
            // exists: an empty `MountSlot` outlives its rider's dismount.
            mounted.is_some_and(|slot| slot.rider.is_some()),
            BodyCondition { tumbling: motion_facts.tumbling, out_of_play, pose_owned_externally },
            feature_world,
            &steering,
            resolved_frame.get(),
            playback.map_or(1.0, |pb| pb.motion_scale_now()),
            playback,
            dt * room_scale(actor_entity) * action_share,
            feels.in_room(room.map(|room| room.0)).hitstun_control_scale,
            approach.as_ref().or(authored_tuning.map(|t| &t.0)),
            &mut frame_out,
            #[cfg(feature = "causal")]
            record_operations,
            contact.field_for(actor_entity, &mut scratch.contacts),
            // Portal rates are published per shared second; this body spends
            // its room's pace and its action share of each one (portal R2).
            passages.as_deref().and_then(|p| p.motion_for(actor_entity, room.map(|room| room.0)))
                .map(|admission| match ae::frame::thread::ClockRate::new(room_scale(actor_entity) * action_share) {
                    Ok(clock) => admission.on_clock(clock),
                    Err(_) => admission,
                }),
        );
        // The stride is this step's. The body's routes are planned with its own law.
        if let (Some((law, _)), Some(axis)) = (short_legs, motion_model.axis_mut()) {
            axis.params = law.axis_swept_params();
        }
        frame_out.stamp = tick.as_ref().map(|tick| ae::BodyStepStamp {
            tick: tick.0,
            room: room.map(|room| room.0.ordinal()),
            session: session.map(|session| session.0.0),
        });
        // The travel record names the step that made it (M1a), as the frame
        // output does: a body this system skips keeps an older step's record.
        if let (Some(sweep), Some(tick)) = (em.sweep.as_deref_mut(), tick.as_ref()) {
            sweep.tick = tick.0;
        }
        // Publish the semantic movement facts this step produced (ADR 0024):
        // presentation/combat consumers read THESE, never policy internals.
        *motion_facts = ambition_platformer2d_core::BodyMotionFacts::from_model_with(&motion_model, em.effects, kernels.as_deref());
        motion_facts.swimming = em.env_contact.is_swimming(&em.abilities.abilities);
        if !effects.is_empty() {
            scratch.effects.push((actor_entity, effects));
        }
    });

    // ── HOME/PLAYER bodies, integrated in this SAME phase ──────────────────────
    // The home body is not a separate gameplay species: it runs the LITERAL same
    // engine entry through `integrate_home_body`, right here beside the actor
    // bodies. The tuning is built once (gravity direction + control-frame mode) and
    // shared by every player body (primary + clone); the two-clock precision-blink
    // affordance rides on `control_dt` inside the helper. No sandbox/room reset and
    // no presentation happen here — those are the home reset-POLICY and
    // PRESENTATION phases, which read the `BodyFrameOutput` this writes.
    // The shared F3 dev tuning is the fallback; a body that authors its own feel
    // (below) overrides it per-body.
    let editable_player_tuning = &active_tuning.0;
    let frame_dt = world_time.wall_dt();
    let scaled_dt = world_time.sim_dt();
    for_each_body(&mut players, workers, |scratch, (
        player_entity,
        mut cluster_item,
        mut combat,
        health,
        control,
        mut hurtbox,
        mut frame_out,
        mut motion_model,
        resolved_frame,
        mut motion_facts,
        playback,
        authored_tuning,
        (out_of_play, pose_owned_externally, action_step, dilation, room, session),
    )| {
        // Per-body feel: an authored protagonist keeps its own tuning; the
        // sandbox protagonist tracks the live inspector sliders. This is the
        // axis-path twin of a SurfaceMomentum body's params escaping the refresh.
        let player_tuning = authored_tuning
            .map(|t| &t.0)
            .unwrap_or(editable_player_tuning);
        let Some(feature_world) = composed.physical_for(&collision, room, player_entity,
        )
        else {
            return;
        };
        let feature_world: &ambition_platformer2d_core::World = &feature_world;
        let mut clusters = cluster_item.as_clusters_mut();
        let player_motion_frame = resolved_frame.get();
        // Travel spends the gameplay dilation of the body's clock, never its
        // proper-time rate: a relativistic body's coordinate motion is on
        // world time (ADR 0011).
        let action_share = ambition_characters::actor::BodyActionStep::share(action_step, &combat)
            * ambition_time::ClockDilation::or_default(dilation).0;
        crate::body::integration::integrate_home_body(
            kernels.as_deref(),
            control.0,
            feature_world,
            &mut clusters,
            &mut combat,
            health.map_or_else(ambition_characters::actor::Invulnerability::none, |h| {
                h.health.invulnerable
            }),
            motion_facts.evading(),
            BodyCondition { tumbling: motion_facts.tumbling, out_of_play, pose_owned_externally },
            &mut hurtbox,
            &mut frame_out,
            &mut motion_model,
            player_motion_frame,
            player_tuning,
            feels.in_the_room_of(Some(player_entity)),
            playback.map_or(1.0, |pb| pb.motion_scale_now()),
            frame_dt,
            scaled_dt * room_scale(player_entity) * action_share,
            // The move itself, not merely whether one is playing: only a
            // RECOVERY postpones helplessness, which is why the derivation reads
            // the spec's gate rather than the component's presence.
            playback.map(|pb| &*pb),
            contact.field_for(player_entity, &mut scratch.contacts),
            // Portal rates are published per shared second; this body spends
            // its room's pace and its action share of each one (portal R2).
            passages.as_deref().and_then(|p| p.motion_for(player_entity, room.map(|room| room.0)))
                .map(|admission| match ae::frame::thread::ClockRate::new(room_scale(player_entity) * action_share) {
                    Ok(clock) => admission.on_clock(clock),
                    Err(_) => admission,
                }),
        );
        frame_out.stamp = tick.as_ref().map(|tick| ae::BodyStepStamp {
            tick: tick.0,
            room: room.map(|room| room.0.ordinal()),
            session: session.map(|session| session.0.0),
        });
        if let (Some(sweep), Some(tick)) = (clusters.sweep.as_deref_mut(), tick.as_ref()) {
            sweep.tick = tick.0;
        }
        *motion_facts = ambition_platformer2d_core::BodyMotionFacts::from_model_with(&motion_model, clusters.effects, kernels.as_deref());
        motion_facts.swimming = clusters.env_contact.is_swimming(&clusters.abilities.abilities);
        // Input-relative facts the model projection can't know: republished
        // here, beside the ridden-surface fact (all are per-tick projections of
        // this integration; the roll reflex and the anim picker consume them).
        motion_facts.skidding =
            crate::body::integration::surface_skidding(&motion_model, control.0.locomotion.x);
    });

    for worker in workers.iter_mut() {
        completed.append(&mut worker.effects);
    }
    if !completed.is_empty() {
        // Stable identities order effects across workers and rollback spawns.
        // Anonymous fixture bodies retain their serial query order. Each
        // body's own effects keep their local order.
        let order: std::collections::HashMap<_, _> = actors.iter().enumerate()
            .map(|(index, body)| (body.0, index)).collect();
        completed.sort_by_cached_key(|(entity, _)| {
            let id = sim_ids.get(*entity).ok().cloned();
            (id.is_none(), sessions.get(*entity).ok().map(|scope| scope.0.0),
                body_rooms.get(*entity).ok().map(|room| room.0.ordinal()), id, order[entity])
        });
        for (_, effects) in completed.drain(..) {
            for hit in effects.hits {
                cues.hit_events.write(hit);
            }
            #[cfg(feature = "causal")]
            if let (Some(writer), Some(movements)) = (cues.movement_ops.as_mut(), effects.movements) {
                writer.write(movements);
            }
        }
    }
}

/// Read the contact attack that can act on each body's selected target.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ActorContactAttacks<'w, 's> {
    attackers: Query<
        'w,
        's,
        (
            Entity,
            &'static ambition_combat::components::ActorTarget,
            Option<&'static ambition_characters::control::DrivingParticipant>,
            &'static ae::BodyKinematics,
            &'static ambition_characters::actor::BodyHealth,
            &'static ae::body_clusters::ActorSurfaceState,
            &'static ambition_combat::actor_tuning::ActorConfig,
            Option<&'static ambition_combat::actor_tuning::ContactThreatWithdrawn>,
            Option<&'static ambition_mount::MountSlot>,
            Option<&'static ambition_mount::RidingOn>,
        ),
        (With<FeatureSimEntity>, Without<ambition_platformer2d_shared_tangle::markers::PlayerEntity>),
    >,
    victims: Query<'w, 's, (
        &'static CenteredAabb,
        &'static ambition_characters::actor::BodyHealth,
        &'static ambition_platformer2d_core::BodyMotionFacts,
        &'static ambition_platformer2d_core::BodyShieldState,
        &'static ambition_characters::actor::BodyCombat,
        Has<ambition_characters::control::DrivingParticipant>,
    )>,
}

impl ActorContactAttacks<'_, '_> {
    fn read(&self) -> impl Iterator<Item = (Entity, Entity, ae::Aabb, crate::body::movement::ContactAttack)> + '_ {
        self.attackers.iter().filter_map(|(attacker, target, driver, kin, health, surface, config, withdrawn, saddle, riding)| {
            // A driven body has no automatic contact attack. A body whose
            // owner withdrew its touch this tick (a fading body between
            // swings, a sleeping boss) is no hazard. A body whose owner says
            // it attacks through moves alone (a match seat) carries no contact
            // attack in its tuning, and `ContactAttack::from_body` refuses it.
            if driver.is_some() || !health.alive() || withdrawn.is_some_and(|withdrawn| withdrawn.0) {
                return None;
            }
            let target = target.entity?;
            // A rider and its mount overlap by construction.
            if saddle.and_then(|slot| slot.rider) == Some(target) || riding.map(|on| on.mount) == Some(target) {
                return None;
            }
            let attack = crate::body::movement::ContactAttack::from_body(kin, surface, &config.tuning)?;
            let (hurtbox, health, facts, shield, combat, driven) = self.victims.get(target).ok()?;
            // A touch hurts a body a player drives unless its character says it
            // hurts anyone (Q192): NPCs fight NPCs through their moves.
            if !driven && config.tuning.contact_victims == ambition_characters::actor::ContactVictims::Players {
                return None;
            }
            ambition_combat::util::body_vulnerable(health.health.invulnerable, facts.evading(), shield, combat)
                .then(|| (attacker, target, hurtbox.aabb(), attack))
        })
    }
}

pub(crate) fn install_contact_observer(app: &mut bevy::prelude::App) {
    use ambition_geometry_observation::{GeometryObserverAppExt, ObserverInfo};
    app.add_geometry_observer(
        ObserverInfo {
            name: "combat.contact",
            description: "contact attack volumes for bodies with an eligible target",
            needs_subject: false,
        },
        observe_contact_attacks,
    );
}

fn observe_contact_attacks(
    query: bevy::prelude::In<ambition_geometry_observation::ObservationQuery>,
    attacks: ActorContactAttacks,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    roots: Query<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ids: Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
) -> Vec<ambition_geometry_observation::GeometryObservation> {
    use ambition_geometry_observation::{GeometryObservation, ObservedShape, ObservedState};
    let room = query.room.and_then(|root| roots.get(root).ok()).copied()
        .or_else(|| query.subject.and_then(|subject| live.of(subject)));
    attacks.read().filter(|(owner, ..)| room.is_none() || live.of(*owner) == room)
        .map(|(owner, _, _, attack)| GeometryObservation {
            key: ids.get(owner).map_or_else(|_| format!("{owner}"), |id| id.as_str().to_owned()),
            roles: vec!["contact_attack".into()],
            shape: ObservedShape::aabb(attack.volume.min.to_array(), attack.volume.max.to_array()),
            state: ObservedState::Active,
        }).collect()
}

/// Emit one contact hit from post-movement overlap or entry-state contact.
/// A body that turns away still touched its target during this tick.
/// A pure observer of integrated body state: it ticks no brain, moves no body,
/// and mirrors no read-model — it only watches the world and emits damage facts.
/// Runs after `update_ecs_actors` (movement) so the overlap it checks is this
/// frame's resolved position. Body-contact is OFF for a participant-driven
/// (possessed) body — it holds a `DrivingParticipant`, it fights for you, and its
/// body must not harm you on contact (the same effective-allegiance rule the melee
/// strike + boss damage use).
/// The touch of a held body harms nobody, and a captor's touch does not harm its
/// captive: a hit on either ends the hold
/// (`ambition_combat::capture::systems::release_interrupted_captures`).
pub fn apply_actor_contact_damage(
    contact: Res<ambition_platformer2d_shared_tangle::body::BodyContactSnapshot>,
    mut hit_events: ambition_combat::HitWriter<'_, '_>,
    attackers: ActorContactAttacks,
    holds: Query<&ambition_combat::capture::CapturedBy>,
) {
    for (attacker, target, target_bounds, attack) in attackers.read() {
        if holds.contains(attacker) || holds.get(target).is_ok_and(|held| held.captor == attacker) {
            continue;
        }
        if let Some(damage) = attack.hit_event(attacker, target, target_bounds, contact.touching_pair(attacker, target)) {
            hit_events.write(damage);
        }
    }
}

/// Build a `BrainSnapshot` for a Smash-brain enemy. Threads the
/// crowding signal computed once per tick by the actor driver.
/// `dt` is the gameplay clock so the Smash brain's mode dwell
/// accumulator runs on the same time domain as the rest of the
/// simulation.
/// **THE STALING THIS BODY IS CARRYING, AND THE RULES THAT SPEND IT.**
///
/// ⛔⛤ **THE HIT RESOLVER HAS ALWAYS SPENT THIS AND THE SCORER COULD NOT SEE
/// IT.** `apply_hitbox_damage` resolves a landing as `damage × stale_scale(n)`
/// and its launch's percent term as
/// `victim_percent_knockback_scale × knockback_stale_scale(..)`; the brain's
/// `LaunchLaw` carried only the first factor of that product, although
/// `LaunchConditions::growth_scale`'s own doc names both. On the smash stage's
/// declared `0.05 / 0.55 / 0.30` a fully worn move deals **55%** of what the
/// brain priced it at.
///
/// ⭐ RESOLVED HERE, and the arithmetic stays in `ambition_combat::rules` —
/// the brain crate cannot see that crate, and a second copy of the curve is
/// the defect the launch law was collapsed to remove. This is the same shape
/// as `LaunchLaw::rage`, which also travels as a number the caller resolved.
#[derive(Clone, Copy)]
pub(super) struct WornMoves {
    /// The body's own ring of recent LANDINGS. A move that whiffed is not in
    /// it: staling exists to stop one good answer being the only answer.
    pub recent: ambition_combat::stale::BodyStaleMoves,
    pub rules: ambition_combat::rules::ResolvedCombatTuning,
}

impl WornMoves {
    fn of(self, move_id: &str) -> ambition_characters::brain::attack_kit::MoveWear {
        let occurrences = self
            .recent
            .occurrences(ambition_combat::stale::stale_move_hash(move_id));
        let damage = self.rules.stale_scale(occurrences);
        ambition_characters::brain::attack_kit::MoveWear {
            damage,
            launch_growth: self.rules.knockback_stale_scale(damage),
        }
    }
}

/// The attacks this body can actually throw, as the fighter brain reads them.
///
/// One row per move in the contract, with the frame data a player who read the
/// tables would know. Declaration order, which `MovesetContract.moves` is a
/// `Vec` — so the kit is stable across ticks and across a replay, and no sort is
/// needed to make it deterministic.
///
/// The requests it covers are the basic, smash and special presses in five
/// directions (and the grab, through [`capture_candidate`]), each resolved by
/// the trigger's own `MoveRequest` and `resolve_press`. It offers no taunt
/// (no brain presses one, and the trigger takes it unbuffered, last), no
/// ranged `fire` press (the ranged action is not a moveset press), and no
/// held-string continuation (a brain never holds a string button).
pub(super) fn attack_kit_of(
    abilities: &ae::AbilitySet,
    moveset: Option<&ambition_combat::moveset::ActorMoveset>,
    // The body's REAL posture this tick. The kit is what it can press NOW.
    grounded: bool,
    // ⛔⛔ AND ITS REAL STANCE, which is the other half of the same fact and was
    // MISSING. Like `grounded`, never a choice: a brain that could claim it was
    // running would be picking a move its body cannot perform.
    running: bool,
    swimming: bool,
    // The body lies in a knockdown or hangs from a ledge: its attack press
    // takes it out into its getup or ledge attack (ACT3), so the kit offers
    // the move that press starts.
    getup: Option<ambition_combat::moveset::GetupFrom>,
    // A fighter reads the kit on decision ticks AND while reconsidering when
    // to release a currently charging attack. `tick_fighter` decrements both
    // countdowns before checking: 0/1 for decisions, >1 for a charge that
    // remains live after the decrement (and has an own attack to inspect).
    // A grab due between decisions needs only its own binding.
    //
    // Deriving the kit clones owned move ids and frame data; the caller also
    // resolves authored sprite hit geometry for every candidate. Skipping
    // that work on idle ticks follows the brain's own rollback-snapshotted
    // counters, without a separate timer or gameplay policy.
    brain: Option<&ambition_characters::brain::Brain>,
    // The move that currently owns the body, if any. Each candidate carries
    // whether it could be STARTED this tick, answered by the same
    // `cancel_permits` call `trigger_moveset_moves` makes — see
    // `ActionLegality`. `None` means nothing owns the body and everything is
    // startable.
    playback: Option<&ambition_combat::moveset::MovePlayback>,
    // ⭐⭐ **THE BODY'S OWN RANGED ACTION, WHICH IS THE HALF OF A RANGED MOVE
    // THE CATALOG CANNOT SEE.** A move that pulls `MoveEventKind::Ranged`
    // fires whatever `RangedActionSpec` the body carries — its speed, its
    // flight, its lifetime — so `MoveSpec::frame_data()` answers
    // `MoveHazard::OwnersRangedAction`, a REQUEST, and this is the layer that
    // answers it. Exactly the join this function already performs between a
    // grab and its capture params.
    ranged: Option<&ambition_characters::brain::RangedActionSpec>,
    // ⭐ AND HOW WORN EACH MOVE IS ON THIS BODY, for the same reason `ranged`
    // and `capture` are threaded: the caller holds the authority and the brain
    // layer reads no ECS. `None` is a composition with no staling state or no
    // declared rules, which is every move fresh. See `WornMoves`.
    worn: Option<WornMoves>,
    // ⭐ WHAT THE BODY CAN PAY NOW, for the move a press would actually start
    // (ACT1): the same `MoveAdmission` the trigger accepts with, so a refused
    // press is not offered and an authored `when_refused` variant is offered
    // as itself. `None` asks nothing, which every bare fixture does.
    admission: Option<ambition_combat::moveset::MoveAdmission<'_>>,
    held: ambition_combat::moveset::HeldMelee,
) -> Vec<ambition_characters::brain::attack_kit::AttackCandidate> {
    use ambition_characters::brain::{Brain, StateMachineCfg};
    let (Some(Brain::StateMachine(StateMachineCfg::Fighter { state, .. })), Some(moveset)) = (brain, moveset) else {
        return Vec::new();
    };
    let only = if state.ticks_until_decision <= 1
        || (state.charge_hold_ticks > 1 && state.own_attack.is_some())
    {
        None
    } else {
        let Some(press) = state.pending_press.as_ref().filter(|press| press.ticks == 0) else {
            return Vec::new();
        };
        if !moveset.0.move_by_id(&press.move_id).is_some_and(|spec| spec.attempts_capture()) {
            return Vec::new();
        }
        Some(press.binding)
    };
    use ambition_characters::actor::attack_gesture::AttackDir;
    use ambition_characters::brain::attack_kit::{AttackBinding, AttackCandidate, AttackVerb};

    // Offer only attacks reachable by the same press resolver used at
    // execution. Include the body's actual running and grounded state;
    // otherwise the AI can score a move different from the one it plays.
    // Carry the resolved press with each candidate.
    // The 3 verbs x 5 directions + grab offer at most 16 distinct moves.
    // Reserve from the authored contract so each due-decision kit normally
    // grows once rather than repeatedly reallocating while resolving presses.
    let mut kit: Vec<AttackCandidate> = Vec::with_capacity(only.map_or(moveset.0.moves.len().min(16), |_| 1));
    for verb in [AttackVerb::Basic, AttackVerb::Smash, AttackVerb::Special] {
        for direction in [
            AttackDir::Neutral,
            AttackDir::Forward,
            AttackDir::Back,
            AttackDir::Up,
            AttackDir::Down,
        ] {
            if only.is_some_and(|press| press.verb != verb || press.direction != direction) {
                continue;
            }
            // The kit resolves a press with `move_for_attack(.., running)`,
            // as the press road does, so a running body is offered the dash
            // attack that its press starts. This was behind the measurement
            // feature `truthful_attack_kit` until 2026-09-12 (Q117): a
            // planner that scores one move while the executor does a
            // different move is incorrect, whatever it does to the matchups.
            //
            // ⚠ NOT A GAMEPLAY KNOB. See `SPECIAL` below: the press road resolves
            // a special in an EARLIER branch that never reaches `move_for_attack`,
            // so redirecting it here took a running fighter's specials away and
            // reddened two acceptance tests. Copying a production rule means
            // copying WHERE THE ROAD APPLIES IT.
            // The trigger's own selection and string continuation
            // (`MoveRequest`), so the kit offers the move the press starts,
            // a held weapon's swing included.
            let request = ambition_combat::moveset::MoveRequest {
                verb: match verb {
                    AttackVerb::Smash => ambition_combat::moveset::RequestedVerb::Attack(ambition_characters::actor::attack_gesture::AttackStrength::Smash),
                    AttackVerb::Special => ambition_combat::moveset::RequestedVerb::Special,
                    _ => ambition_combat::moveset::RequestedVerb::Attack(ambition_characters::actor::attack_gesture::AttackStrength::Normal),
                },
                direction,
                grounded,
                running,
                swimming,
                getup,
                held,
            };
            let selected = request.select(&moveset.0);
            // ⛔ IN PRODUCTION ORDER (ACT1), by the trigger's own resolver:
            // the playing string's successor replaces the selected move, the
            // current action's cancel window is asked about that REQUESTED
            // move with its verb names, and only then are the affordances and
            // the one-hop fallback applied. A brain never holds a string
            // button, so its press is never a held-string continuation.
            let Some(resolved) = ambition_combat::moveset::resolve_press(
                &moveset.0,
                Some(&request),
                selected.spec,
                selected.cancel_names,
                playback,
                None,
                admission.as_ref(),
            ) else {
                continue;
            };
            use ambition_characters::brain::attack_kit::ActionLegality;
            // A press a raised guard holds back is not started, then or after
            // the drop lag (`out_of_shield_admits`), so it is refused here.
            let guarded = admission
                .and_then(|admission| admission.out_of_shield)
                .is_some_and(|guard| !guard.admits(request.verb, direction, &moveset.0, grounded));
            let (spec, legality) = match (resolved.playback_admits, resolved.offered) {
                (false, offered) => (offered.unwrap_or(resolved.pressed), ActionLegality::BlockedByPlayback),
                (true, Some(offered)) if !guarded => (offered, ActionLegality::Now),
                (true, offered) => (offered.unwrap_or(resolved.pressed), ActionLegality::Refused),
            };
            // One entry per (move, press). A base-only moveset answers all five
            // directions with the same move, and the NEUTRAL press is the
            // honest binding for it — the others would claim a direction the
            // resolution ignores, and a scored duplicate is a thumb on the
            // scale for whichever move happens to answer more presses.
            // ⛔ Legality is per press, decided above, BEFORE presses that
            // start the same move are merged: a press the playing move blocks
            // must not hide a later one it permits (ACT1). The first press
            // that may start the move now is its binding.
            if let Some(seen) = kit.iter_mut().find(|c| c.move_id == spec.id) {
                use ambition_characters::brain::attack_kit::ActionLegality;
                if seen.legality != ActionLegality::Now && legality == ActionLegality::Now {
                    seen.binding = AttackBinding { verb, direction };
                    seen.legality = legality;
                    seen.run_stance = selected.running_attack;
                }
                continue;
            }
            let mut frames = spec.frame_data();
            let items = admission.map_or(ambition_characters::held_items::HeldItemCatalog::empty(), |admission| admission.items);
            resolve_owners_ranged_action(spec, &mut frames, ranged, items);
            let wear = worn.map_or(
                ambition_characters::brain::attack_kit::MoveWear::FRESH,
                |worn| worn.of(&spec.id),
            );
            kit.push(AttackCandidate {
                move_id: spec.id.clone(),
                frames,
                binding: AttackBinding { verb, direction },
                legality,
                wear,
                // The press reached it through the run, so it is this move
                // only while the brain keeps steering along the run.
                run_stance: selected.running_attack,
            });
        }
    }
    if only.is_some_and(|press| press.verb != AttackVerb::Grab) {
        return kit;
    }
    // AND THE GRAB, which the three loops above cannot reach: it answers its
    // own button, not a direction on one of theirs.
    // An item can use the grab button without a grab slot.
    if held == ambition_combat::moveset::HeldMelee::Unarmed
        && !ambition_characters::action_scheme::has_grab_slot(abilities, &moveset.0)
    {
        return kit;
    }
    if let Some(mut grab) = capture_candidate(moveset, grounded, running, playback, admission) {
        // ⚠ A GRAB STALES LIKE EVERYTHING ELSE. It deals no damage, so the
        // `damage` half moves nothing in `power`; the `launch_growth` half is
        // what its THROW is priced on, and a thrown opponent is the reason a
        // repeated grab is supposed to stop working.
        grab.wear = worn.map_or(
            ambition_characters::brain::attack_kit::MoveWear::FRESH,
            |worn| worn.of(&grab.move_id),
        );
        kit.push(grab);
    }
    kit
}

/// **ANSWER THE CATALOG'S REQUEST FOR THE BODY'S OWN RANGED ACTION.**
///
/// ⛔⛤ **THE REVIEW OF 2026-09-20 NAMED THE PLACEHOLDER THIS REPLACES.**
/// `RANGED_ACTION_REACH = 1_000.0` is wider than any stage this game ships, so
/// a ranged move was admitted wherever the opponent stood and its own doc said
/// the honest cost was *"a CPU that fires from further away than its shot can
/// carry"*. The numbers exist — they are on the body — and this is the only
/// layer that holds both halves.
///
/// ⭐ **REACH IS THE FLIGHT, NOT A CONSTANT.** A shot crosses `speed ×
/// lifetime` and then expires; a BOOMERANG turns around at
/// `boomerang_return_s`, so its reach is how far it gets before it turns and
/// not how far it travels in total. The splash it bursts with is added,
/// because a shot that stops short of somebody can still catch them.
///
/// ⚠ **NO RESOLVABLE SHOT LEAVES THE REQUEST STANDING.** A move authored to
/// fire a weapon its body does not carry cannot produce a shot at all, and
/// *"should this be pressed"* is a question for the layer that decides
/// pressing — not a reach of zero invented at the join. The request keeps
/// answering with the standing fallback, which is what every reader saw
/// before this function existed.
fn resolve_owners_ranged_action(
    move_spec: &ambition_entity_catalog::MoveSpec,
    frames: &mut ambition_entity_catalog::MoveFrameData,
    body_ranged: Option<&ambition_characters::brain::RangedActionSpec>,
    items: &ambition_characters::held_items::HeldItemCatalog,
) {
    use ambition_entity_catalog::MoveHazard;
    if !matches!(frames.hazard, Some(MoveHazard::OwnersRangedAction)) {
        return;
    }
    // ⛔ **THE RUNTIME'S OWN PRECEDENCE: WHAT THE MOVE EQUIPS, THEN THE BODY'S
    // STANDING KIT.** The admiral's side-B draws `admiral_gun_sword` and fires
    // THAT, not whatever he was carrying; reading the body alone would describe
    // a different shot for the one move in the game that brandishes. The same
    // order `moveset_export`'s derived view resolves in, and for the same
    // reason — it is the order `brain_effects` fires in.
    let source = ambition_combat::moveset::emission_source(move_spec, body_ranged, items);
    // ⛔⛤ **A BODY WITH NO RANGED ACTION MAKES NO OFFER, AND THIS USED TO
    // LEAVE THE REQUEST STANDING — REVIEWED 2026-09-20.** Returning early left
    // `OwnersRangedAction` in the frame data, and its unjoined `reach()` is
    // `RANGED_ACTION_REACH` — 1000px, wider than any stage. So the one layer
    // that had just PROVEN the press fires nothing handed the brain an
    // instantaneous stage-crossing threat. The request is answered here or it
    // is answered nowhere; an unanswerable one is NO hazard.
    let Some(spec) = source.as_ref() else {
        frames.hazard = None;
        return;
    };
    let flight = spec
        .flight
        .clone()
        .unwrap_or(ambition_characters::brain::action_set::ProjectileFlight::STRAIGHT);
    // ⛔⛤ **A BOOMERANG IS DECELERATING THE WHOLE WAY OUT, SO `speed ×
    // boomerang_return_s` IS TWICE HOW FAR IT GETS.** `ProjectileFlight`'s own
    // doc states the displacement — *"the return is a constant acceleration
    // `-v0 / out_s` … so the shot's displacement is `v0·t − v0·t²/2·out_s`"* —
    // which at the turnaround is `v0 · out_s / 2`. The ponytail's `430px/s`
    // over `0.34s` reaches **73px**, not 146; reading the straight-line
    // product would have offered her side-B at twice the range it covers.
    // Read the flight's arithmetic, not its two numbers.
    //
    // ⚠ THE UNCHARGED SHOT, DELIBERATELY. A `RangedCharge` multiplies speed as
    // well as damage, so a full hold flies further — but admission asks *"can
    // this press reach them"* and the press the brain is weighing is the one
    // it is about to make, not the one it might hold for. Under-claiming a
    // chargeable weapon refuses a shot; over-claiming throws one that lands
    // behind them.
    //
    // ⛔⛤ **AND THE OUT-LEG IS PUBLISHED AS ITS LAW, NOT AS AN AVERAGE SPEED
    // — REVIEWED 2026-09-20, the second finding on this join.** The first
    // version published `reach` beside `travelled / travel_s`, so that
    // `reach / speed` came out right; it is right at the TURNAROUND and
    // nowhere else, because the shot is decelerating the whole way. The
    // ponytail actually covers 40px of centre travel in 0.111s and the average
    // said 0.186s — 15px of excess lead at a 200px/s closing speed, which is
    // the size of `ADMISSION_SLACK_PX`. `ThreatTravel::Boomerang` carries `v0`
    // and the turnaround and solves for the time itself.
    let v0 = spec.speed.max(0.0);
    let free = flight.half_extent.x.abs() + flight.splash_half_extent;
    let travel = match flight.boomerang_return_s {
        Some(out_s) => ambition_entity_catalog::ThreatTravel::Boomerang {
            v0,
            out_s: out_s.max(0.0),
            free,
        },
        None => ambition_entity_catalog::ThreatTravel::Straight {
            speed: v0,
            span: v0 * flight.max_lifetime.max(0.0),
            free,
        },
    };
    // A shot that cannot leave the body is not an offer. `free` alone is the
    // hazard's own half-extent, which is a description of the object rather
    // than of anything it can do to somebody standing away from it.
    // ⭐ **AND WHAT IT TAKES OFF THEM, WHICH IS THE OTHER HALF OF THE SAME
    // JOIN.** `MoveFrameData::max_damage` folds Active volumes and a shot is
    // not one, so every ranged move reached the option scorer priced at zero
    // power. The number is on the same `RangedActionSpec` the reach came from.
    //
    // ⚠ THE UNCHARGED SHOT, for the reason stated above the flight: a
    // `RangedCharge` multiplies damage as well as speed, and the press being
    // weighed is the one about to be made.
    // And how hard it throws them, on the same spec: a fighter's shot that
    // kills at percent states its growing launch there.
    frames.hazard = (travel.reach() > free).then_some(MoveHazard::Spawned {
        travel,
        damage: spec.damage,
        launch: spec.launch.as_ref().map(|launch| ambition_entity_catalog::ShotLaunch {
            base: launch.base,
            growth: launch.growth,
        }),
    });
}

/// The authored GRAB, priced as an option like any other technique.
///
/// A CPU that knew "George grabs at 44px" would be a CPU that stops working the day George is
/// retuned, and a second fighter would need a second constant.
///
/// Two things the ordinary derivation cannot supply, because a grab lands no hit
/// volume and `frame_data` reads volumes:
///
/// ```text
/// coverage / reach   the capture ATTEMPT's rect — where this grab can catch
/// ignores_guard      true; the shield is not the answer to a grab
/// ```
///
/// A grab deals NO DAMAGE, and `max_damage` is what this move does on contact.
/// What a capture is really worth is that the opponent is HELD — a fact the
/// generic option scorer has no term for and should not grow one for: "how
/// valuable is a hold" is platform-fighter policy (the throw it sets up, the
/// escape risk, the percent, the stage position), and this is a scorer shared by
/// every actor in every game the engine runs.  the honest number here is
/// zero, and the missing one is the fighter capability's.
fn capture_candidate(
    moveset: &ambition_combat::moveset::ActorMoveset,
    grounded: bool,
    // The body's real gait: a running body's grab press starts its running
    // grab (`grab_dash`), as the trigger resolves it.
    running: bool,
    playback: Option<&ambition_combat::moveset::MovePlayback>,
    // The trigger's admission: a grab the body could not start is offered
    // as refused, through the same owner every other candidate asks.
    admission: Option<ambition_combat::moveset::MoveAdmission<'_>>,
) -> Option<ambition_characters::brain::attack_kit::AttackCandidate> {
    use ambition_characters::actor::attack_gesture::AttackDir;
    use ambition_characters::brain::attack_kit::{AttackBinding, AttackCandidate, AttackVerb};
    use ambition_entity_catalog::smash_capture::{CAPTURE_ATTEMPT, CaptureAttemptParams};

    // The press resolves as `trigger_moveset_moves` resolves it.
    let press = ambition_combat::moveset::MoveRequest {
        verb: ambition_combat::moveset::RequestedVerb::Grab,
        direction: AttackDir::Neutral,
        grounded,
        running,
        swimming: false,
        getup: None,
        held: ambition_combat::moveset::HeldMelee::Unarmed,
    };
    let request = press.select(&moveset.0);
    let spec = request.spec?;
    // The running grab is the run's only while the brain keeps steering
    // along it: the trigger reads the run after this tick's step.
    let run_stance = running
        && ambition_combat::moveset::MoveRequest { running: false, ..press }
            .select(&moveset.0)
            .spec
            .is_none_or(|standing| standing.id != spec.id);
    // ⭐ THE GRAB IS STILL THE GATE — a body with no `GRAB_VERB` move offers no
    // capture candidate — but the REACH, the COVERAGE and the unblockability
    // are `MoveSpec::frame_data`'s now. They were derived here, which meant
    // only the move reached through this one verb ever got them: a command grab
    // bound to `attack_side` carries the same `CAPTURE_ATTEMPT` params and read
    // as a move with no region at all.
    spec.windows
        .iter()
        .filter_map(|window| window.sustain_effect.as_ref())
        .find(|effect| effect.key == CAPTURE_ATTEMPT)
        .and_then(|effect| effect.params.hydrate::<CaptureAttemptParams>().ok())?;
    // The move the press would START, which is what is scored: the grab, or
    // the authored variant its admission falls back to (ACT1). Its id,
    // timing and capture region are that move's.
    // A grab press has no `MoveRequest` continuation on the trigger's cancel
    // road, so none is asked here; the window is asked about the REQUESTED
    // grab before the fallback, by the trigger's own resolver.
    // ⚠ A GRAB IS NOT A RUNNING ATTACK HERE: `cancel_names_for` reduces
    // `grab_dash` to `grab` on its own.
    let resolved = ambition_combat::moveset::resolve_press(
        &moveset.0,
        None,
        Some(spec),
        request.cancel_names,
        playback,
        None,
        admission.as_ref(),
    )?;
    let selected = resolved.offered.unwrap_or(resolved.pressed);
    let frames = selected.frame_data();
    Some(AttackCandidate {
        move_id: selected.id.clone(),
        frames,
        binding: AttackBinding {
            verb: AttackVerb::Grab,
            direction: AttackDir::Neutral,
        },
        legality: match (resolved.playback_admits, resolved.offered) {
            (false, _) => ambition_characters::brain::attack_kit::ActionLegality::BlockedByPlayback,
            (true, Some(_))
                if !admission.and_then(|admission| admission.out_of_shield).is_some_and(|guard| {
                    !guard.admits(ambition_combat::moveset::RequestedVerb::Grab, AttackDir::Neutral, &moveset.0, grounded)
                }) =>
            {
                ambition_characters::brain::attack_kit::ActionLegality::Now
            }
            (true, _) => ambition_characters::brain::attack_kit::ActionLegality::Refused,
        },
        // Filled by the caller, which is the layer holding the stale ring.
        wear: ambition_characters::brain::attack_kit::MoveWear::FRESH,
        run_stance,
    })
}

/// Whether a body steers a 2D `velocity_target` instead of walking and jumping.
///
/// That is a body in FLIGHT: a pure free-mover (authored `gravity_scale` 0) OR a
/// grounded-base hybrid that has toggled flight on (`flight.fly_enabled`).
/// Without the `fly_enabled` half a hybrid that takes off keeps perceiving
/// itself grounded and re-toggles the fly intent every tick (flip-flop) instead
/// of sustaining flight. Matches the integrator's flight-limb predicate
/// (`fly_enabled && abilities.fly`).
///
/// ⛔ A RIDER IS ASKED ABOUT ITS MOUNT, not about itself (see the caller). A
/// hold does not write the held body's `gravity_scale`, so a rider's own scale
/// says how it moves on foot, not how the pair moves.
pub(crate) fn steers_in_flight(
    surface: &ae::ActorSurfaceState,
    flight: &ae::BodyFlightState,
) -> bool {
    surface.gravity_scale <= 0.001 || flight.fly_enabled
}

/// Build a `BrainSnapshot` for an enemy actor's per-tick brain call.
/// Carries the per-frame body / target / cooldown view every brain
/// backend reads from; `crowding` is only consulted by the Smash
/// brain, but always populating it keeps the snapshot uniform across
/// state-machine variants.
/// The movement law a body on the ground moves by: its character's authored
/// feel when it has one, else its config's own. The integrator resolves it
/// this way (`resolved_tuning` in `enemies/integration.rs`), and what a brain
/// is told must be what its body does.
pub(crate) fn movement_law_of(
    config: &ambition_combat::actor_tuning::ActorConfig,
    authored: Option<&ae::AuthoredMovementTuning>,
) -> ae::MovementTuning {
    authored
        .map(|authored| authored.0)
        .unwrap_or_else(|| {
        config.tuning.movement.body_tuning(config.tuning.max_run_speed)
    })
}

#[allow(clippy::too_many_arguments)]
fn build_enemy_brain_snapshot(
    body: &ambition_platformer2d_actor_spawn::body_seed::clusters::ActorClusterQueryDataReadOnlyItem<'_, '_>,
    model: &ae::MotionModel,
    target_pos: ae::Vec2,
    target_alive: bool,
    crowding: Option<ambition_characters::brain::smash::CrowdingSignal>,
    dt: f32,
    sim_time: f32,
    gravity_dir: ae::Vec2,
    // FB4b §13.2: the body's own moveset, or `None` for a body that has none.
    moveset: Option<&ambition_combat::moveset::ActorMoveset>,
    // Which brain this body carries, so the kit is built only for one that reads
    // it. See `attack_kit_of`.
    brain: Option<&ambition_characters::brain::Brain>,
    // The move that currently owns this body, so the attack kit can say
    // which candidates could be STARTED this tick. See `attack_kit_of`.
    playback: Option<&ambition_combat::moveset::MovePlayback>,
    // What is TRUE of this body's locomotion, published by the movement
    // kernel — see `turns_at_walls` below for why this replaced a tuning read.
    motion_facts: &ambition_platformer2d_core::BodyMotionFacts,
    // The capture relationship, resolved by the caller — which holds the capture
    // query. Threaded rather than looked up so the brain layer keeps its
    // property of reading no ECS. A STRUCT rather than loose terms because
    // inserting one mid-list silently shifted two positional arguments into
    // the wrong slots and the compiler reported it as a type error three
    // parameters away — which is why anything added after it goes AFTER it.
    capture: ambition_combat::capture::systems::CaptureFacts,
    perceived: &crate::body::perception::PerceivedWorld,
    // The body's own ranged action, for the same reason `capture` is threaded:
    // it is an authority the caller already holds, and a ranged MOVE's numbers
    // live on it. See `attack_kit_of`.
    ranged: Option<&ambition_characters::brain::RangedActionSpec>,
    // How worn this body's moves are, for the same reason `ranged` is here.
    // See `WornMoves`.
    worn: Option<WornMoves>,
    // Whether the brain steers a 2D `velocity_target`, resolved by the caller,
    // which knows whether this body rides a mount. See `steers_in_flight`.
    aerial: bool,
    // The body's authored movement feel, when it has one. See `movement_law`.
    authored_tuning: Option<&ae::AuthoredMovementTuning>,
    // What the body can pay for a move start now. See `attack_kit_of`.
    admission: Option<ambition_combat::moveset::MoveAdmission<'_>>,
    // What its held item does to an attack press. See `attack_kit_of`.
    held: ambition_combat::moveset::HeldMelee,
) -> ambition_characters::brain::BrainSnapshot {
    let swing = ambition_combat::moveset::melee_swing_of(playback, moveset);
    // THE MOVEMENT LAW THIS BODY MOVES BY, resolved as the integrator
    // resolves it (`integrate_sim_bodies`: the character's authored feel,
    // else its config's). The snapshot took the config's alone, and its
    // comment said it was the same projection. It was not for a body that
    // authors its feel. Measured in the hall, 2026-10-09: Mary-O's brain was
    // told run 270, jump 520 and one air jump, and her body moves at run 300,
    // jump 450 and has no air jump.
    let movement_law = movement_law_of(body.config, authored_tuning);
    // An attached crawler steers along its surface tangent.
    let crawler_attached = model.crawler_attached();
    let control_down = if crawler_attached { -body.surface.surface_normal } else { gravity_dir };
    let side = ae::AccelerationFrame::new(control_down).side;
    // A forward press during a reversal uses standing reach until the body runs toward the foe.
    let runs_toward_foe = motion_facts.running
        && (target_pos - body.kin.pos).dot(side) * body.kin.vel.dot(side) > 0.0;
    let melee = moveset.and_then(|moveset| {
        moveset.forward_strike_reach(body.ground.on_ground, runs_toward_foe, motion_facts.swimming, held)
    });
    let dive_strike = moveset.filter(|_| aerial && !body.ground.on_ground).and_then(|moveset| {
        use ambition_characters::actor::attack_gesture::{AttackDir, AttackStrength};
        use ambition_combat::moveset::{MoveRequest, RequestedVerb};
        let press = MoveRequest {
            verb: RequestedVerb::Attack(AttackStrength::Normal),
            direction: AttackDir::Down,
            grounded: false,
            running: false,
            swimming: motion_facts.swimming,
            getup: None,
            held,
        };
        let spec = press.select(&moveset.0).spec?;
        if admission.is_some_and(|a| a.locked || !a.affords(spec)) { return None; }
        // A forward strike can answer the down press. Only a contact
        // below the center that spans both sides can hit on a vertical dive.
        spec.active_volumes_at(spec.startup_s()).map(|v| v.shape.coverage_box())
            .find(|b| b.min.1 > 0.0 && b.min.0 < 0.0 && b.max.0 > 0.0)
    });
    let overhead_attack = moveset
        .zip(admission)
        .and_then(|(moveset, admission)| {
            let spec = moveset.0.move_for_verb_in_stance(ambition_entity_catalog::SPECIAL_VERB, body.ground.on_ground)?;
            (spec.gates.overhead_anchor.is_some() && !admission.locked && admission.affords(spec))
                .then(|| spec.strike_bounds())
        });
    ambition_characters::brain::BrainSnapshot {
        // The authored route's next ordered target, advanced from the body's
        // accepted arrival at the end of its last movement step.
        route: body.motion.0.as_ref().map(ambition_platformer2d_actor_spawn::body_seed::PatrolRoute::step),
        actor_pos: body.kin.pos,
        actor_vel: body.kin.vel,
        actor_facing: model.project_facing(body.kin.material, body.kin.facing, side),
        // Its own box; `tick_actor_brains` widens it to a mount's.
        actor_half_width: body.kin.size().x * 0.5,
        control_down,
        crawler_grip: crawler_attached.then_some(ambition_characters::brain::snapshot::CrawlerGrip {
            gravity_down: gravity_dir,
            drop_clearance: ambition_characters::brain::snapshot::CeilingDropClearance::Clear,
        }),
        overhead_attack,
        dive_strike,
        movement_frame_mode: ae::InputFrameMode::DEFAULT_MOVEMENT,
        aim_frame_mode: ae::InputFrameMode::DEFAULT_AIM,
        actor_on_ground: body.ground.on_ground,
        // Semantic side-contact FACT from the shared movement kernel. The brain
        // decides whether it means "turn around"; integration never mutates
        // facing merely because a wall exists.
        side_contact_normal: body
            .wall
            .on_wall
            .then_some(body.wall.wall_normal_x.signum()),
        // the LOGIC is unchanged and is not a detail: a wall means "turn
        // around" to a walker and means "keep going" to a body whose entire
        // locomotion is walls.
        turns_at_walls: body.policy.0.turns_at_walls && !motion_facts.adhesive_crawling,
        swimming: motion_facts.swimming,
        // Needs the collision world too: see `ground_ends_ahead`.
        bank_ahead: false,
        // Needs the collision world, which this builder does not take; the
        // caller asks it for the bodies that turn at ledges.
        ground_ends_ahead: false,
        // FB4b §13.2: THE ATTACK KIT, from the body's real moveset. The fighter
        // brain scores real moves with real frame data and cannot reach a
        // moveset itself, so this is body-derived truth arriving through the
        // world-in port — exactly like `actor_aerial`.
        //
        // Constructed only when the fighter decision or active-charge path
        // can consume it; idle ticks retain the same snapshot interface.
        attack_kit: attack_kit_of(
            &body.abilities.abilities,
            moveset,
            body.ground.on_ground,
            motion_facts.running,
            motion_facts.swimming,
            ambition_combat::moveset::GetupFrom::of_lie(&motion_facts),
            brain,
            playback,
            ranged,
            worn,
            admission,
            held,
        ),
        // The reach of a press toward the current foe.
        melee_reach: melee.map(|reach| reach.far_side).filter(|reach| *reach > 0.0),
        melee_rise_reach_px: melee.map(|reach| reach.up),
        melee_drop_reach_px: melee.map_or(0.0, |reach| reach.down),
        melee_gap_px: melee.map_or(0.0, |reach| reach.near_side),
        running: motion_facts.running,
        // WHICH BODY THIS IS, so a published decision fact can name its
        // subject. The brain cannot know — a snapshot is body state and identity
        // is the host's to assign — so it arrives through the world-in port like
        // the kit above. `ActorIdentity::id` is the id the rest of the actor
        // system already names this body by (targets, crowding, slot requests),
        // so an explanation joins against the same identity everything else uses.
        subject: Some(body.identity.id.clone()),
        actor_aerial: aerial,
        alive: body.health.alive(),
        captured: capture.captured,
        captured_for: capture.captured_for,
        captive: capture.captive.map(|entity| ambition_characters::brain::snapshot::Captive {
            id: perceived.peer(entity).map(|peer| peer.seen.id.clone()),
            pummels_landed: capture.pummels_landed,
        }),
        target_pos,
        // Resolved from the target entity's body-alive state by the caller.
        target_alive,
        // Own health fraction — the Smash brain watches it drop to trigger a regroup
        // (back off + reset after taking a beating).
        health_fraction: {
            let max = body.health.max().max(1) as f32;
            (body.health.current() as f32 / max).clamp(0.0, 1.0)
        },
        // Filled by the caller, which holds the guard query.
        guard: ambition_characters::brain::GuardFact::default(),
        // Real, accumulating sim-time (scaled by bullet-time / pause) — NOT a
        // hardcoded 0.0. The Smash brain's reaction latency (`obs_history`
        // lookback by `reaction_delay_s`) only functions when this advances, so
        // threading it is what makes the difficulty knob live in-engine.
        sim_time,
        dt,
        // `tick_actor_brains` resolves it from the body's control holds.
        execution_withheld: false,
        // ⛔⛔ THE THROTTLE SCALE, WHICH FOR A FLYING BODY IS ITS FLIGHT SPEED —
        // this field's own doc says so (*"a boss's flight speed for a body that
        // flies"*) and this site handed it the RUN speed regardless. The flight
        // limb normalises a commanded velocity by `flight_terminal_speed`, so a
        // human possessing a body whose policy chases faster than it runs got
        // `max_run_speed / flight_speed` of the stick and could not reach the
        // body's own top speed (D117). ⚠ latent on the shipped cast — no profile
        // authors `chase_effort > 1` — which is why it survived: a defect the
        // content cannot currently express.
        max_run_speed: if body.flight.fly_enabled {
            body.config.tuning.flight_speed(&body.policy.0)
        } else {
            movement_law.max_run_speed
        },
        // THE MOVEMENT LAW THIS BODY PLAYS UNDER, for the brains that
        // predict rather than steer. The line above takes one number out of the
        // same tuning as a throttle scale; a rollout has to step the body
        // forward, so it needs the law and not one field of it.
        //
        // `movement_law` is resolved as the integration path resolves it, so the
        // predictor and the integrator read one source — which is the whole point.
        movement_tuning: Some(movement_law),
        // The model that law is applied by, so a predictor steps this body as
        // the integrator does.
        motion_model: Some(model.spec()),
        custom_motion: None,
        // THE VERBS THAT LAW APPLIES TO, from the body's own ability
        // cluster — the same component the movement kernel reads. A rollout that
        // asks whether a fall is recoverable has to drive the kernel, and the
        // kernel gates every air jump, wall grab and glide on this.
        abilities: Some(body.abilities.abilities),
        attack_cooldown_remaining: body.attack.cooldown,
        // The swing phase, from the live move and not from a mirror of it.
        attack_windup_remaining: swing.as_ref().map_or(0.0, |swing| swing.windup_remaining()),
        attack_active_remaining: swing.as_ref().map_or(0.0, |swing| swing.active_remaining()),
        attack_recover_remaining: swing.as_ref().map_or(0.0, |swing| swing.recovery_remaining()),
        stun_remaining: 0.0,
        // Stated by the body's encounter, read by the tick below.
        pattern: None,
        player_input: None,
        // The body's own move and what it touched, from the one record of
        // it: a brain learns from this whether its own attack hit.
        own_move: playback.map(|pb| ambition_characters::brain::OwnMoveFact {
            instance: pb.instance,
            guided_shot: pb.guided_shot(),
            spec: pb.spec.clone(),
            contact: pb.contact(),
            next_note: pb.next_note(),
        }),
        crowding,
        terrain: None,
        // `tick_actor_brains` fills it from this tick's advice.
        navigation: Default::default(),
        air_jumps_remaining: body.jump.air_jumps_available,
    }
}

/// Per-NPC ambient-bark timing (decremented by sim dt; deterministic jitter).
#[derive(Default)]
pub struct NpcIdleBarkState {
    rooms: bevy::platform::collections::HashMap<
        Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        bevy::platform::collections::HashMap<String, BarkClock>,
    >,
}

struct BarkClock {
    remaining_s: f32,
    rotation: u32,
}

/// Deterministic ambient-bark interval keyed by NPC id + counter — a tiny FNV
/// hash so we don't pull `rand` in for one cadence offset (mirrors the boss
/// idle-bark jitter). `base_s` is the floor and `span_ms` the jitter window:
/// the result is `base_s..base_s + span_ms/1000` seconds.
///
/// Cadence is set by the caller per occasion: a lone ambient NPC mutters fairly
/// often, but the Hall of Characters has ~100 pedestals barking at once, so it
/// uses a much longer interval — otherwise the gallery is a wall of noise.
fn npc_idle_bark_jitter(id: &str, counter: u32, base_s: f32, span_ms: u32) -> f32 {
    let mut h: u32 = 2166136261;
    for b in id.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    h ^= counter.wrapping_mul(2654435761);
    base_s + (h % span_ms.max(1)) as f32 / 1000.0
}

/// The last tick on which a scene holds this body's voice, or `None`. The
/// ambient bark is quiet through that tick.
///
/// The owner of the scene derives it each tick before the bark reads it (the
/// residents' gatherings: `gathering::hold_voices`), so the bark names no part
/// of the residents' lives.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoiceHeld(pub Option<u64>);

/// Ambient speech from each NPC's own live room and authored pool.
/// A control hold, hostility, a recent strike, death, or a scene that holds
/// the voice ([`VoiceHeld`]) suppresses idle speech.
pub fn tick_npc_idle_barks(
    world_time: Res<WorldTime>,
    npcs: Query<
        (
            Entity,
            &ActorIdentity,
            &ambition_characters::actor::BodyCombat,
            &ActorDisposition,
            &ambition_characters::actor::BodyHealth,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        ),
        (
            With<FeatureSimEntity>,
            With<ambition_platformer2d_core::BodyKinematics>,
            With<ActorInteraction>,
            With<ambition_combat::components::FeatureId>,
            Without<ambition_characters::control::ControlHolds>,
        ),
    >,
    details: Query<(
        &ambition_platformer2d_core::BodyKinematics,
        &ActorInteraction,
        &ambition_combat::components::FeatureId,
        Option<&VoiceHeld>,
    )>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    // Optional so narrow fixtures without a room set still bark.
    room_set: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    // The authored voices, from the session's prepared cast: a reload's
    // catalog speaks from the activation that brings it, with the rest of
    // the character.
    cast: ambition_characters::session_cast::SessionCast,
    mut state: Local<NpcIdleBarkState>,
    // Characters already reported mute on a Hall pedestal, so each is said once.
    mut reported_mute: Local<std::collections::BTreeSet<String>>,
) {
    let dt = world_time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    let cast = cast.get();
    use ambition_characters::actor::character_catalog::BarkSituation;
    let mut cached_room = None;
    let mut cached_clocks = None;
    for (entity, identity, combat, disposition, health, stamp) in &npcs {
        // Structural tangibility gate: a dead body does not
        // present — an intangible corpse says nothing, ambient or otherwise.
        if disposition.is_hostile() || combat.recently_struck() || !health.alive() {
            continue;
        }
        let room = room_set.as_ref().and_then(|rooms| {
            stamp.map(|room| room.0).or_else(|| rooms.live().of(entity))
        });
        // Two instances of a room can have the same authored NPC IDs.
        if cached_room != Some(room) {
            cached_room = Some(room);
            cached_clocks = Some(state.rooms.entry(room).or_default());
        }
        let clocks = cached_clocks.as_deref_mut().expect("the current room has clocks");
        let mut clock = clocks.get_mut(&identity.id);
        if let Some(clock) = clock.as_deref_mut() {
            clock.remaining_s -= dt;
            if clock.remaining_s > 0.0 {
                continue;
            }
        }
        let is_gallery = room.zip(room_set.as_ref()).is_some_and(|(room, rooms)| {
            rooms.definition_in(room).is_some_and(|definition| rooms.rooms().spec(definition).metadata.gallery)
        });
        let (situation, base_s, span_ms) = if is_gallery {
            (BarkSituation::Hall, 28.0, 24_000)
        } else {
            (BarkSituation::Idle, 12.0, 8_000)
        };
        let Ok((kin, interaction, feature_id, held)) = details.get(entity) else {
            continue;
        };
        if held.and_then(|held| held.0).is_some_and(|through| through >= vfx.tick()) {
            continue;
        }
        let rotation = clock.as_ref().map_or(0, |clock| clock.rotation);
        let Some(line) = crate::body::npcs::npc_ambient_bark_line(
            cast,
            &interaction.interactable,
            situation,
            rotation,
        ) else {
            // A pedestal is where a character introduces itself, so silence
            // there reads as unfinished. Advisory: the character still stands.
            if situation == BarkSituation::Hall {
                if let Some(cid) = crate::body::npcs::npc_character_id(&interaction.interactable) {
                    if reported_mute.insert(cid.to_owned()) {
                        bevy::log::warn!(
                            "character '{cid}' stands on a Hall pedestal with no `barks.hall` line and no \
                             `fallback_dialogue`, so the ambient bark ticker skips it and it stays mute; \
                             give its catalog row a line"
                        );
                    }
                }
            }
            continue;
        };
        let Some(clock) = clock else {
            clocks.insert(identity.id.clone(), BarkClock {
                remaining_s: npc_idle_bark_jitter(&identity.id, 0, base_s, span_ms) - dt,
                rotation: 0,
            });
            continue;
        };
        let anchor = kin.pos + ae::Vec2::new(0.0, -kin.size().y * 0.72 - 16.0);
        vfx.write_in(room, ambition_vfx::vfx::VfxMessage::SpeechBubble {
            mood: None,
            speaker: Some(entity),
            pos: anchor,
            text: line.to_string(),
        },
        );
        vfx.write_in(room, ambition_vfx::vfx::VfxMessage::BarkGesture {
            feature_id: feature_id.as_str().to_string(),
            seconds: 0.48,
        },
        );
        clock.rotation = rotation.wrapping_add(1);
        clock.remaining_s = npc_idle_bark_jitter(&identity.id, clock.rotation, base_s, span_ms);
    }
}

#[cfg(test)]
mod body_combat_rebuild_contract {
    /// NOTHING IN `BodyCombat` IS WRITTEN BY THE PER-FRAME ACTOR SYNC.
    ///
    /// `landing_lag_timer` joined `BodyCombat` later, never joined the list, and was erased one
    /// frame after the moveset runtime set it.
    ///
    /// Keeping the destructure keeps the claim honest: if a future field is added to this
    /// component AND written from the cluster, this stops compiling and somebody has to say why
    /// the read-model is growing a second authority again.
    #[allow(dead_code)]
    fn the_per_frame_sync_writes_none_of_these(combat: &ambition_characters::actor::BodyCombat) {
        let ambition_characters::actor::BodyCombat {
            // ── Reaction history the body owns. Never disturbed by the sync.
            damage_invuln_timer: _,
            damage_invuln_use: _,
            hit_flash: _,
            struck_recently: _,
            hitstun_timer: _,
            recoil_lock_timer: _,
            // A lock a ledge trump owes; the trump writes it, nothing here does.
            ledge_trump_lock_timer: _,
            hitstop_timer: _,
            asdi_owed: _,
            hitlag_sdi_scale: _,
            landing_lag_timer: _,
            // A sleep a move applied — reaction history like the locks above it,
            // owned by the body and never rewritten from the cluster.
            sleep_timer: _,
            // A paralysis a hit applied: the same.
            paralysis_timer: _,
            bury_timer: _,
            freeze_timer: _,
            crumple_timer: _,
            crumple_collapse_owed: _,
            // A slow a puddle applied: owned by the body, never rewritten
            // from the cluster.
            slow_timer: _,
            slow_scale: _,
            // Where the last hit landed: the hit resolver writes it.
            struck_height: _,
            // How many strikes landed: the hit resolver counts them.
            struck_occurrence: _,
            // ── Republished every tick from the live move by
            // `project_move_defense_windows`, which is the ONE writer. This
            // sync must never touch it: a second writer would fight the
            // projection for the same field on alternating frames.
            armor: _,
            // ── Authored at construction (AC3.1.D), not re-derived per frame.
            training_dummy: _,
        } = combat;
    }
}

#[cfg(test)]
#[path = "beat_cues_tests.rs"]
mod beat_cues_tests;

/// Use the same mount settings before and after boarding. A ground drive
/// covers horizontal distance after landing. Its launch height is transient.
fn resolve_ride_motion(
    frames: &mut ambition_entity_catalog::MoveFrameData,
    spec: &ambition_entity_catalog::MoveSpec,
    catalog: &ambition_characters::actor::character_catalog::CharacterCatalog,
) {
    use ambition_entity_catalog::{MoveEventKind, RecoveryRoute, smash_ride};
    let RecoveryRoute::SustainedAuthority { seconds, reach } = frames.recovery_route else {
        return;
    };
    let mount = spec.events.iter().find_map(|event| {
        let MoveEventKind::Effect(effect) = &event.kind else { return None };
        if effect.key != smash_ride::SUMMON_RIDE {
            return None;
        }
        let ride = effect.params.hydrate::<smash_ride::SummonRideParams>().ok()?;
        catalog.get(&ride.character_id)?.mount.as_ref()
    });
    let Some(mount) = mount else { return };
    let travel = if let Some(drive) = &mount.drive {
        ((drive.launch.0 * seconds).min(reach), 0.0)
    } else if let Some((forward, down)) = mount.cruise {
        (forward * seconds, down * seconds)
    } else {
        return;
    };
    frames.recovery_route = RecoveryRoute::DirectedRide { reach, travel };
}
