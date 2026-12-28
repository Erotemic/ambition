//! Boss-encounter Bevy systems: the per-frame driver.
//!
//! `update_boss_encounters` seeds and wakes bosses in
//! every live room, ticks each phase machine, publishes events, mirrors phase
//! HP/phase onto the boss ECS clusters and
//! syncs reward chests. `boss_phase_transition_feedback` consumes the
//! `BossPhaseChanged` edge that driver announces and fires camera shake, a
//! `DamageBox` shockwave and scream VFX on dramatic transitions.

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use bevy::prelude::*;

use ambition_cutscene::CutsceneTriggerQueue;
use ambition_persistence::quest::QuestRegistry;
use ambition_platformer2d_actor_spawn::body_seed::{FlightStatedByRole, FormOwners, FormRebindTargets, IntrinsicForm};

use super::events::publish_events;

/// The encounter steers the body in free flight, and the body strikes: its
/// moveset's bound verbs are what a driver presses (`bind_possessed_verbs`),
/// and the scheme ceilings the melee family by `attack`.
pub const BOSS_BODY_FORM: IntrinsicForm = IntrinsicForm {
    abilities: ae::AbilitySet { fly: true, attack: true, ..ae::AbilitySet::NONE },
    free_flight: true,
};

/// Make the size a boss had in its encounter the size of its body. Its base
/// size and its spawn size become the size it has, so its dismount and its
/// stance keep it. Its drawn quad was built at its character's own size, and
/// the encounter's `scale` is on the boss's sheet alone until now.
fn keep_boss_size(world: &mut World, boss: Entity, scale: f32) {
    let mut sizes = world.query::<(
        &ae::BodyKinematics,
        &mut ae::BodyBaseSize,
        Option<&mut ambition_combat::components::ActorRenderSize>,
        Option<&mut ambition_combat::components::ActorSpriteOffset>,
        Option<&mut ambition_platformer2d_shared_tangle::body::SpawnBaseline>,
    )>();
    let Ok((kin, mut base, render, offset, spawn)) = sizes.get_mut(world, boss) else { return; };
    base.base_size = kin.canonical_size;
    if let Some(mut spawn) = spawn { spawn.size = kin.canonical_size; }
    if let Some(mut render) = render { render.0 *= scale; }
    if let Some(mut offset) = offset { offset.0 *= scale; }
}

fn release_retreating_boss(
    commands: &mut Commands,
    boss: Entity,
    definition: Option<&ambition_characters::prepared::PreparedCharacterDefinition>,
    scale: f32,
    mount_talks: Option<String>,
) {
    use ambition_characters::{
        actor::ActorFaction,
        brain::{BossAttackIntent, BossAttackState, BossCapability},
        control::ActorControl,
    };
    use ambition_combat::{actor_tuning::ActorConfig, components::ActorDisposition, moveset::MovePlayback};
    let form = IntrinsicForm::of(definition);
    let run_speed = definition.and_then(|character| character.locomotion).map(|movement| movement.run_speed);
    commands.entity(boss)
        .remove::<(
            crate::BossConfig, crate::BossEncounter, BossCapability,
            BossAttackIntent, BossAttackState, MovePlayback, ambition_mount::CanPilot,
            FlightStatedByRole,
        )>()
        .insert((ActorFaction::Npc, ActorDisposition::Peaceful, ActorControl::default()))
        // The mark that `let_go_of_released_bosses` finds him by.
        .entry::<crate::conduct::ConductedFacing>()
        .or_insert(crate::conduct::ConductedFacing(1.0));
    commands.queue(move |world: &mut World| {
        if let Some(mut row) = world.get_mut::<ambition_sprite_sheet::character::PinnedRow>(boss) { row.clear(); }
        crate::curtain::end_show(world, boss, mount_talks.as_deref());
        keep_boss_size(world, boss, scale);
        let mut bodies = world.query::<(
            &mut ae::AbilityBase, &ae::AbilityContributions, &mut ae::ActorSurfaceState,
            &mut ActorConfig, &mut ae::BodyFlightState,
        )>();
        if let Ok((mut base, contributions, mut surface, mut config, mut flight)) = bodies.get_mut(world, boss) {
            config.tuning.flight_direct_velocity = false;
            config.tuning.body_contact_damage = false;
            if let Some(run_speed) = run_speed {
                config.tuning.max_run_speed = run_speed;
            }
            BOSS_BODY_FORM.rebind(&form, FormOwners { verbs: true, flight: true }, FormRebindTargets {
                base: Some(&mut base), contributions: Some(contributions), surface: Some(&mut surface),
                tuning: Some(&mut config.tuning), flight: Some(&mut flight),
            });
        }
        if world.contains_resource::<Messages<ambition_mount::DismountRequested>>() {
            world.write_message(ambition_mount::DismountRequested {
                rider: boss,
                reason: ambition_mount::DismountReason::RiderBailed,
                answering: None,
            });
        }
    });
}

/// Let go of the pose of a body that a script conducted and that is no boss
/// now ([`release_retreating_boss`]). The script runs for a boss alone, and the
/// blow that spends his resolve ends that on its tick, so the script cannot do
/// it. A rider is let go once he is off his mount: until then the saddle would
/// put him back on its seat.
pub fn let_go_of_released_bosses(
    released: Query<
        Entity,
        (With<crate::conduct::ConductedFacing>, Without<crate::BossConfig>, Without<ambition_mount::RidingOn>),
    >,
    mut commands: Commands,
) {
    for body in &released {
        ae::release_pose_hold(&mut commands, body, ae::PoseHold::Conductor);
        commands.entity(body).remove::<crate::conduct::ConductedFacing>();
    }
}

/// Drive every boss's entity-local phase mechanism: seed from the encounter
/// the boss was built with (`BossConfig::seed`), wake, tick the `ActorPhaseState`, resolve death (save + quest), keep
/// reward state live, and sync reward chests.
/// The body's `BodyHealth` and `BossEncounter.encounter` are the source of truth.
pub fn update_boss_encounters(
    mut commands: Commands,
    world_time: Res<ambition_time::WorldTime>,
    mut banner: ResMut<ambition_combat::GameplayBanner>,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
    mut quests: ResMut<QuestRegistry>,
    // `Option`: a composition without cutscenes (`Capability::Cutscenes`
    // omitted) has no queue and nothing to play a boss intro.
    mut cutscene_queue: Option<ResMut<CutsceneTriggerQueue>>,
    // The geometry of each boss's own live room, where its reward chest
    // settles. A sole-room read here stopped every boss, in every room, while
    // two rooms were live (OW1 cut 7e).
    geometry: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_core::RoomGeometry,
    >,
    active_session: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>>,
    reward_chests: Query<
        (
            Entity,
            &ambition_combat::BossRewardChest,
            &ambition_combat::FeatureId,
            Option<&ambition_world_items::containers::Opened>,
            Option<&ambition_world_items::containers::FallingChest>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        ),
        With<ambition_world_items::containers::ChestFeature>,
    >,
    // P0.2: the phase machine's own edge, announced where it is committed.
    mut phase_changes: MessageWriter<super::events::BossPhaseChanged>,
    // The defeats since the last checkpoint, which a replay of their room
    // retracts (BOSS-REPLAY-RETRACTION), and the live room each fell in.
    // And the driven bodies, to say who won a defeat.
    // And the tick, which dates a music claim.
    // And the boss catalog, for the reward a room hosts for a boss placed in
    // another room (`RoomMetadata::boss_reward_drop`).
    // And where the players are, for a boss that sleeps until one comes near
    // (`BossEncounterSpec::wake_radius`), and who has a feud with one.
    // And each boss's room pace, which its phase clocks run at.
    // And where a defeat's save row goes: held until its tick is confirmed
    // where rooms rewind alone (CW3), its room reading it meanwhile.
    (mut since_checkpoint, rooms, drivers, sim_tick, catalog, (players, allies), freeze, cast, (mut vfx, mut debris, mut checkpoints), mut hold): (
        ResMut<ambition_combat::defeats_since_checkpoint::BossDefeatsSinceCheckpoint>,
        ambition_platformer2d_world::rooms::LiveRoomSpecs,
        Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
        Option<Res<ambition_time::SimTick>>,
        // The running session's catalog, not the App's (`SessionBosses`).
        crate::SessionBosses,
        (
            Query<
                (Entity, &ae::BodyKinematics),
                // Also a possessed actor: its player is in it.
                // Not a possessed boss: `bosses` writes its body.
                (With<ambition_characters::control::DrivingParticipant>, Without<crate::BossConfig>),
            >,
            // The bodies that can have come to fight it.
            Query<(Entity, &ambition_combat::components::ActorAggression), Without<crate::BossConfig>>,
        ),
        ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
        ambition_characters::prepared::SessionCast,
        // A boss its blows killed falls in a burst of sparks and a ragdoll.
        // And a transition that is a checkpoint asks for it.
        (ambition_vfx::vfx::VfxWriter, MessageWriter<ambition_vfx::vfx::DebrisBurstMessage>,
            MessageWriter<ambition_platformer2d_shared_tangle::lifecycle::CheckpointEstablishRequested>),
        ambition_platformer2d_shared_tangle::lifecycle::SaveWriteHold,
    ),
    mut bosses: Query<
        (
            Entity,
            &ambition_combat::FeatureId,
            crate::BossClusterQueryData,
            // The boss's shared body components: HP authority and the
            // hit-flash/reaction timers.
            &mut ambition_characters::actor::BodyHealth,
            &mut ambition_characters::actor::BodyCombat,
            Option<&crate::BossOverrides>,
            // The parent the boss's mints name.
            Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
            // A passive boss has yielded (`crate::yielding`).
            Option<&ambition_combat::components::ActorAggression>,
        ),
        With<ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity>,
    >,
) {
    let Some(session_scope) =
        ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope::for_optional_active_session(
            active_session.as_deref(),
        )
    else {
        return;
    };

    // Sim clock: phase pacing (intro/phase-change timers, the death edge,
    // reward grace) freezes with the player in bullet-time (ADR 0010), so phase
    // transitions do not fire while the sim is stopped.
    let shared_dt = world_time.sim_dt();

    let mut boss_anchors: std::collections::BTreeMap<
        ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        Vec<crate::BossRewardAnchor>,
    > = std::collections::BTreeMap::new();

    // A placement whose reward another room hosts drops it there, not where
    // the boss fell (the Mockingbird dies over an open sky).
    let dropped_elsewhere: std::collections::BTreeSet<&str> = rooms
        .rooms()
        .rooms()
        .iter()
        .filter_map(|room| room.metadata.boss_reward_drop.as_deref())
        .collect();

    // The placements that call their successors now: an encounter whose
    // successors wake at its enrage (`SuccessorWake::Enraged`) and is in it.
    // Read before the tick below writes this tick's phases, so a successor
    // wakes the tick after its predecessor's enrage begins, whatever the
    // order of the query.
    let calling: std::collections::BTreeSet<String> = bosses
        .iter()
        .filter(|(_, _, feature, ..)| {
            feature.config.seed.encounter.successors_wake == crate::SuccessorWake::Enraged
                && feature
                    .status
                    .encounter
                    .as_ref()
                    .is_some_and(|phase| matches!(phase.phase, crate::BossEncounterPhase::Enrage))
        })
        .map(|(_, _, feature, ..)| feature.config.id.clone())
        .collect();

    for (boss_entity, _feature_id, mut feature, mut health, mut combat, overrides, boss_sim_id, aggression) in &mut bosses {
        let dt = shared_dt * freeze.scale_of(boss_entity);
        let archetype_id = feature.config.behavior.id.clone();
        let runtime_id = feature.config.id.clone();
        // A placement's cleared row as this boss's room reads it: its own
        // held defeat, or the save's.
        let boss_room = rooms.live().of(boss_entity);
        let cleared_here = |placement: &str| {
            hold.read_in(
                boss_room,
                &ambition_platformer2d_shared_tangle::lifecycle::SaveBit::BossCleared {
                    placement: placement.to_owned(),
                    defeat_quest: None,
                },
                crate::placement_is_cleared(save.data(), placement),
            )
        };

        // The encounter this boss was built with (`BossConfig::seed`, from the
        // generation's catalog).
        let (spec, reward) = (
            feature.config.seed.encounter.clone(),
            feature.config.seed.reward.clone(),
        );

        let retreats = !feature.config.practice && feature.config.behavior.retreat_scene.is_some();
        if retreats {
            feature.status.health_floor = 1;
        }

        // Seed entity-local state once from the profile (phase triggers, HP),
        // so two of the same boss have independent state. The per-spawn
        // `BossOverrides` (hp / phase triggers) are applied here, so the
        // profile cannot overwrite them. The body size is not seeded here:
        // construction resolved `kin.size`.
        //
        // ⛔ NOR IS THE BEHAVIOUR (2026-10-01). Construction resolved it from
        // the catalog the session's generation froze, and captured the brain's
        // pattern and movement from that same value. Seeding it again from
        // this system's App-global catalog could only repeat that value, or,
        // when the App holds another generation, give the boss a config its
        // own brain does not run. MEASURED: a reload whose session froze N
        // showed N+1 here on the activation frame.
        if feature.status.encounter.is_none() {
            let max_hp = overrides
                .and_then(|o| o.max_hp)
                .unwrap_or(spec.max_hp)
                .max(1);
            *health = ambition_characters::actor::BodyHealth::new(
                ambition_characters::actor::Health::new(max_hp),
            );
            let triggers = overrides
                .and_then(|o| o.phase_triggers.clone())
                .unwrap_or_else(|| crate::PhaseTrigger::intrinsic_from_spec(&spec));
            let mut state = crate::ActorPhaseState::new(triggers);
            state.escort = spec.escort;
            // A try after a death in or past its transition opens there. Its
            // predecessor is down already when this body is built, which no
            // first try is.
            if spec.retry_from_transition
                && !feature.config.practice
                && save.data().flag(&crate::transition_reached_flag(&runtime_id))
                && feature.config.wakes_after.as_deref().is_none_or(|predecessor| cleared_here(predecessor))
            {
                let mark = (max_hp as f32 * spec.phase1_to_transition_hp).floor() as i32;
                health.health.current = mark.clamp(1, max_hp);
                state.start_phase = crate::BossEncounterPhase::Phase1;
            }
            feature.status.encounter = Some(state);
        }

        let (feature_spawn, practice) = (feature.config.spawn, feature.config.practice);

        // Its chest where it falls. A boss in no live room drops nothing: no
        // room is simulated there.
        let anchor_at = |at: ambition_platformer2d_core::Vec2| {
            let room = geometry
                .room_of(boss_entity)
                .filter(|_| !dropped_elsewhere.contains(runtime_id.as_str()))?;
            let spawn = feature_spawn;
            Some((room, crate::BossRewardAnchor {
                placement_id: runtime_id.clone(),
                spawn: geometry.in_room(room).map_or(spawn, |world| crate::rewards::drop_point(&world.0, at, spawn, &reward)),
                reward: if practice { reward.for_practice() } else { reward.clone() },
            }))
        };

        // Persisted "cleared" is keyed to this placement, not the archetype. A
        // cleared placement renders defeated and is otherwise inert. The
        // predicate (`boss_is_cleared`) is shared with construction, so they
        // agree.
        if cleared_here(&feature.config.id) {
            // A chest left unopened is there when the room is built again; one
            // that stands already is left as it is.
            // One this room saw fall drops it where its body came to rest, once
            // the fall has been watched.
            let fallen_for = feature.status.encounter.as_ref()
                .filter(|phase| matches!(phase.phase, crate::BossEncounterPhase::Death))
                .map_or(0.0, |phase| phase.phase_elapsed);
            let falls = !retreats && fallen_for > 0.0;
            if !falls || fallen_for >= crate::rewards::CHEST_AFTER_THE_FALL_S {
                if let Some((room, anchor)) = anchor_at(if falls { feature.kin.pos } else { feature_spawn }) {
                    boss_anchors.entry(room).or_default().push(anchor);
                }
            }
            if retreats {
                let mount_talks = feature.config.behavior.mount_talks.clone();
                commands.queue(move |world: &mut World| {
                    crate::curtain::end_show(world, boss_entity, mount_talks.as_deref());
                    if let Ok(boss) = world.get_entity_mut(boss_entity) { boss.despawn(); }
                });
                continue;
            }
            // A yielded boss is beaten and lives: its health is its own.
            if !crate::has_yielded(aggression) {
                health.health.current = 0;
            }
            if let Some(phase) = feature.status.encounter.as_mut() {
                // A death this room saw (its first Death tick counted) keeps
                // counting its seconds: the slow-motion finish runs on them
                // (`crate::finish`). A corpse the room was built with stays at
                // zero, so it replays nothing.
                if matches!(phase.phase, crate::BossEncounterPhase::Death) && phase.phase_elapsed > 0.0 {
                    phase.phase_elapsed += dt;
                }
                phase.phase = crate::BossEncounterPhase::Death;
            }
            continue;
        }

        // Was the death already settled before this tick? Read before the
        // tick, because the record below is written on the event's edge.
        //
        // Do not re-derive it from the corpse each frame: a room replay that
        // retracts the record (so the boss can be fought again) would have its
        // retraction overwritten on the next frame.
        let death_was_already_settled = feature
            .status
            .encounter
            .as_ref()
            .is_some_and(|phase| phase.death_settled());

        // Wake (Dormant → start) while alive, then advance the phase
        // mechanism. The phase also ticks when dead, so its timer advances
        // and `death_settled` can become true.
        let alive = health.alive();
        let hp_fraction = health.health.ratio();
        let mut phase_events = Vec::new();
        {
            let phase = feature.status.encounter.as_mut().expect("seeded above");
            // A boss with a wake radius sleeps until a player in its room
            // comes that near; any other wakes with its room.
            let near = |radius: f32| {
                let room = rooms.live().of(boss_entity);
                players.iter().any(|(player, body)| {
                    room.is_some()
                        && rooms.live().of(player) == room
                        && body.pos.distance(feature.kin.pos) <= radius
                })
            };
            // A body that has come to fight it wakes it too: an adventurers'
            // party meets the boss before the player does.
            let challenged = || {
                let room = rooms.live().of(boss_entity);
                room.is_some()
                    && allies.iter().any(|(ally, aggression)| {
                        aggression.grudge.and_then(ambition_combat::components::Grudge::body) == Some(boss_entity)
                            && rooms.live().of(ally) == room
                    })
            };
            // A successor also sleeps until the save records its predecessor
            // cleared: the durable predicate, so a room built again after the
            // predecessor fell wakes it at once. A predecessor whose
            // successors wake at its enrage calls them when it enrages.
            let predecessor_fallen = feature
                .config
                .wakes_after
                .as_deref()
                .is_none_or(|predecessor| {
                    cleared_here(predecessor) || calling.contains(predecessor)
                });
            // A boss with a `wakes_when` sleeps until its flag condition
            // holds, then wakes wherever the player stands: its reveal is
            // the cue, so the spec's wake radius does not apply.
            let woken = match rooms.spec_of(boss_entity).and_then(|room| room.boss_spec(&runtime_id)?.wakes_when.as_ref()) {
                Some(condition) => condition.holds(&|flag| save.data().flag(flag)),
                None => spec.wake_radius.is_none_or(near) || challenged(),
            };
            if alive
                && matches!(phase.phase, crate::BossEncounterPhase::Dormant)
                && predecessor_fallen
                && woken
            {
                phase_events.extend(phase.wake());
            }
            // An escort falls with the boss it escorts: once the save records
            // that one cleared, whatever phase it stands in.
            if alive
                && spec.escort
                && !matches!(phase.phase, crate::BossEncounterPhase::Death)
                && feature.config.wakes_after.as_deref().is_some_and(|predecessor| cleared_here(predecessor))
            {
                phase_events.extend(phase.kill());
            }
            if retreats && health.current() <= 1 && dt > 0.0
                && !matches!(phase.phase, crate::BossEncounterPhase::Death)
            {
                phase_events.extend(phase.kill());
            }
            // Its blows killed it: the body's health is the authority, and
            // the encounter's phase follows it this tick (the damage pass is
            // the common one and names no encounter).
            if !alive && !matches!(phase.phase, crate::BossEncounterPhase::Death) {
                phase_events.extend(phase.kill());
                let room = rooms.live().of(boss_entity);
                vfx.for_room(room).write(ambition_vfx::vfx::VfxMessage::Cue(ambition_vfx::CueAt::new(ambition_vfx::ParticleCue::BossLastBlow, feature.kin.pos)));
                debris.write(ambition_vfx::vfx::DebrisBurstMessage {
                    room,
                    pos: feature.kin.pos,
                    cue: ambition_vfx::vfx::PhysicsDebrisCue::BossRagdoll,
                    tick: vfx.tick(),
                });
            }
            phase_events.extend(phase.tick(dt, hp_fraction));
        }
        for ev in &phase_events {
            let bill = super::events::BossBillName {
                name: &feature.config.name,
                title: feature.config.behavior.title_reveal.as_ref()
                    .map(|reveal| reveal.lead.as_str())
                    .or(feature.config.behavior.title.as_deref()),
            };
            publish_events(feature.config.seed.encounter.intro_scene.as_deref(), &bill, ev, cutscene_queue.as_deref_mut(), &mut banner,
                rooms.live().of(boss_entity),
            );
            // the transition edge, from the authority that commits it. Every
            // consumer of "this boss just changed phase" reads this, not a
            // diff against its own memory (see `BossPhaseChanged`).
            if let crate::BossPhaseEvent::PhaseChanged { from, to } = ev {
                phase_changes.write(super::events::BossPhaseChanged {
                    boss: boss_entity,
                    from: *from,
                    to: *to,
                });
            }
        }

        // Read post-tick state for death resolution + music + invuln.
        let (phase, death_done, invulnerable) = {
            let p = feature.status.encounter.as_ref().expect("seeded");
            (
                p.phase,
                p.death_settled(),
                p.boss_invulnerable())
        };

        // Suppress the death-flash overlay during invulnerable beats.
        if invulnerable && health.alive() {
            combat.hit_flash = 0.0;
        }

        // Death resolution: on the tick the death settles, record this
        // placement as Cleared and fire the quest event (once, when the placement first
        // becomes Cleared). The quest event carries the archetype id (quest
        // objectives are about the boss kind, e.g. "defeat the Gradient
        // Sentinel").
        if matches!(phase, crate::BossEncounterPhase::Death) && death_done {
            // A scripted or environmental kill can reach Death with HP left;
            // zero it so `alive()`, the liveness authority, agrees.
            if !retreats && health.alive() {
                health.health.current = 0;
            }
            // The edge, not the resting state: recorded on the tick the death
            // settles and never again. That is the tick of the killing hit, or
            // the next tick with a running clock, so a checkpoint cannot bank
            // the drops of that hit without the defeat that caused them. Never
            // again, so the record can be retracted while
            // the corpse stands. `boss_is_cleared` still guards the quest
            // event, which fires once per placement.
            if !death_was_already_settled && !cleared_here(&runtime_id) {
                // Where rooms rewind alone the row and its quest advance are
                // held until this tick is confirmed (CW3) and settle together
                // (`SaveBit::BossCleared`); this room reads the row meanwhile.
                let bit = ambition_platformer2d_shared_tangle::lifecycle::SaveBit::BossCleared {
                    placement: runtime_id.clone(),
                    // A practice copy advances no quest: the story's boss is
                    // another placement.
                    defeat_quest: (!feature.config.practice).then(|| archetype_id.clone()),
                };
                let written = boss_room.zip(sim_tick.as_deref()).map(|(room, tick)| {
                    ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 }
                });
                let applied_now = hold.hold_or_apply(bit, true, written).is_some();
                if applied_now {
                    save.data_mut().set_boss(
                        &runtime_id,
                        ambition_persistence::save_data::PersistedEncounterState::Cleared,
                    );
                }
                // A defeat after the last checkpoint: a replay of this room
                // retracts it (Q56).
                if let Some(definition) = rooms.definition_of(boss_entity) {
                    let room = rooms.live().of(boss_entity);
                    let mut present: Vec<_> = drivers
                        .iter()
                        .filter(|(body, _)| room.is_some() && rooms.live().of(*body) == room)
                        .map(|(_, driver)| driver.0)
                        .collect();
                    present.sort_unstable();
                    present.dedup();
                    since_checkpoint.record(
                        runtime_id.clone(),
                        ambition_combat::defeats_since_checkpoint::BossDefeatSinceCheckpoint {
                            room,
                            definition: rooms.rooms().spec(definition).id.clone(),
                            boss: boss_sim_id.cloned(),
                            present,
                            tick: sim_tick.as_deref().map(|tick| tick.0),
                        },
                    );
                }
                // Caused by the placement, so a replay that retracts this
                // defeat retracts the quest step it advanced. A practice copy
                // advances no quest: the story's boss is another placement.
                if applied_now && !feature.config.practice {
                    quests.push_event_caused_by(
                        ambition_persistence::quest::QuestAdvanceEvent::BossDefeated(
                            archetype_id.clone(),
                        ),
                        runtime_id.clone(),
                    );
                }
                if let Some(scene) = feature.config.behavior.retreat_scene.as_deref().filter(|_| retreats) {
                    health.health.current = health.current().max(1);
                    let definition = cast.get().and_then(|cast| cast.get(&feature.config.behavior.character));
                    if let Some((room, anchor)) = anchor_at(feature_spawn) {
                        boss_anchors.entry(room).or_default().push(anchor);
                    }
                    release_retreating_boss(&mut commands, boss_entity, definition, feature.config.seed.encounter.scale,
                        feature.config.behavior.mount_talks.clone());
                    if let (Some(queue), Some(room)) = (cutscene_queue.as_deref_mut(), rooms.live().of(boss_entity)) {
                        queue.request_in(scene, room.ordinal());
                    }
                    continue;
                }
            }
        }

        let transition_began = phase_events.iter().any(|event| {
            matches!(event, crate::BossPhaseEvent::TransitionLockStarted { to: crate::BossEncounterPhase::Phase2 })
        });
        if transition_began && spec.retry_from_transition && !feature.config.practice {
            let reached = crate::transition_reached_flag(&runtime_id);
            if !save.data().flag(&reached) {
                // Its predecessor's defeat goes with it: the commit makes both
                // part of the baseline a death goes back to.
                // Where rooms rewind alone, the flag waits until no rewind can
                // take the transition back, and the checkpoint with it.
                let written = boss_room.zip(sim_tick.as_deref()).map(|(room, tick)| {
                    ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 }
                });
                let bit = ambition_platformer2d_shared_tangle::lifecycle::SaveBit::CheckpointFlag(reached.clone());
                if hold.hold_or_apply(bit, true, written).is_some() {
                    save.data_mut().set_flag(reached, true);
                    checkpoints.write(ambition_platformer2d_shared_tangle::lifecycle::CheckpointEstablishRequested::default());
                }
            }
        }

    }


    // A live room that hosts another room's boss reward: its chest falls in
    // from the top of this room, over its middle.
    for (room, spec) in rooms.live_specs() {
        let Some(placement) = spec.metadata.boss_reward_drop.as_deref() else {
            continue;
        };
        let Some((archetype, practice)) = rooms.rooms().rooms().iter().find_map(|boss_room| {
            boss_room.boss_spawns.iter().find(|boss| boss.id == placement).map(|boss| {
                let archetype = match &boss.payload.brain {
                    ambition_entity_catalog::placements::BossBrain::PhaseScript { script_id,
                        } => script_id.clone(),
                        _ => boss.name.to_lowercase(),
                };
                (archetype, boss_room.metadata.practice || spec.metadata.practice,
                    )
            })
        }) else {
            continue;
        };
        let Some(reward) = catalog
            .get()
            .and_then(|catalog| catalog.behavior(&archetype))
            .map(|behavior| behavior.reward.clone())
        else {
            continue;
        };
        let Some(world) = geometry.in_room(room) else {
            continue;
        };
        let offset = match &reward {
            crate::BossRewardProfile::DropChest { offset, size, .. } => {
                *offset - ae_vec(0.0, size.y)
            }
            _ => continue,
        };
        boss_anchors.entry(room).or_default().push(crate::BossRewardAnchor {
            placement_id: placement.to_string(),
            spawn: ae_vec(world.0.size.x * 0.5, 0.0) - offset,
            reward: if practice { reward.for_practice() } else { reward },
        });
    }

    // Each live room's chests, in that room and on its floor.
    for (room, anchors) in &boss_anchors {
        let Some(world) = geometry.in_room(*room) else {
            continue;
        };
        crate::sync_boss_reward_chests_ecs(
            &mut commands,
            session_scope.in_room(Some(*room)),
            save.data(),
            &world.0,
            anchors,
            &reward_chests,
        );
    }
}

fn ae_vec(x: f32, y: f32) -> ambition_platformer2d_core::Vec2 {
    ambition_platformer2d_core::Vec2::new(x, y)
}

/// Feed [`MountDied`](ambition_platformer2d_shared_tangle::body::MountDied)
/// directly into a boss rider's entity-local `External("mount_died")` phase
/// trigger. This is a body-to-phase fact, not script vocabulary. It runs before
/// [`update_boss_encounters`] so phase-derived music and edge events see the
/// change in the same frame.
pub fn notify_bosses_on_mount_death(
    mut mount_deaths: ReplayMessageReader<ambition_platformer2d_shared_tangle::body::MountDied>,
    mut riders: Query<&mut crate::BossEncounter, With<crate::BossConfig>>,
) {
    for ev in mount_deaths.read() {
        let Ok(mut encounter) = riders.get_mut(ev.rider) else {
            // A non-boss rider (a pirate) has no phase state to notify.
            continue;
        };
        if let Some(phase) = encounter.encounter.as_mut() {
            let _ = phase.notify_external("mount_died");
        }
    }
}

/// The authored track for this phase. Claim publication applies the intro delay.
pub(crate) fn phase_music_track(
    spec: &crate::BossEncounterSpec,
    phase: crate::BossEncounterPhase,
) -> Option<&str> {
    use crate::BossEncounterPhase as P;
    let track = match phase {
        P::Intro => &spec.music_intro,
        P::Phase1 | P::Transition => &spec.music_phase1,
        P::Phase2 | P::Stagger => &spec.music_phase2,
        P::Enrage => &spec.music_enrage,
        P::Dormant | P::Death => return None,
    };
    (!track.is_empty()).then_some(track.as_str())
}

/// Camera-shake amplitude (px) on a dramatic boss phase change. Capped to 14 by
/// [`CameraShakeState::kick`].
const BOSS_PHASE_SHAKE_PX: f32 = 11.0;
/// The shake of a boss's defeat: the cap.
const BOSS_DEFEAT_SHAKE_PX: f32 = 14.0;
/// The world holds still this many sim ticks on the blow that kills a boss
/// (0.4 s at 60 Hz).
const BOSS_DEFEAT_FREEZE_TICKS: u64 = 24;

/// Consume authoritative same-frame [`BossPhaseChanged`](super::events::BossPhaseChanged)
/// edges and materialize their gameplay/presentation feedback. The edge comes
/// from the rollback-owned phase machine rather than being re-derived here.
pub fn boss_phase_transition_feedback(
    mut damage_boxes: ambition_combat::damage_box::DamageBoxSpawner,
    mut phase_changes: ReplayMessageReader<super::events::BossPhaseChanged>,
    mut sfx: ambition_sfx::SfxWriter,
    // An intent, not a write. The kick is applied after the confirmed-frame
    // boundary, so a phase change on a predicted frame that a correction
    // erases leaves no shake.
    mut shake: MessageWriter<ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest>,
    // Boss geometry — the actor that emits the phase-transition shockwave.
    bosses: Query<
        (
            &ambition_platformer2d_core::BodyKinematics,
            &ambition_combat::CenteredAabb,
            &crate::BossConfig,
        ),
    >,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    // The burst is drawn in the boss's own live room.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    // The defeat holds the world still a moment and pulls the camera in.
    defeat: (
        Option<Res<ambition_time::SimTick>>,
        Option<ResMut<ambition_combat::impact_hitstop::ImpactHitstop>>,
        MessageWriter<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomRequest>,
    ),
) {
    use crate::BossEncounterPhase as P;
    let (tick, mut hold, mut zoom) = defeat;
    for change in phase_changes.read() {
        let entity = change.boss;
        let Ok((kin, aabb, config)) = bosses.get(entity) else {
            continue;
        };
        let phase = change.to;
        if phase == P::Death {
            // THE KILL IS A BEAT. Every boss: the world holds still for a
            // moment on the killing blow (the impact freeze, an absolute
            // tick, so a replayed frame holds the same), the camera pulls in,
            // the hardest shake, the defeat cue and its chord, and the body
            // bursts. What the boss does in its death row is its own.
            if let (Some(tick), Some(hold)) = (tick.as_deref(), hold.as_deref_mut()) {
                let until = tick.0 + BOSS_DEFEAT_FREEZE_TICKS;
                hold.until_tick = Some(hold.until_tick.map_or(until, |held| held.max(until)));
            }
            zoom.write(ambition_platformer2d_shared_tangle::camera_ease::FinishZoomRequest { closeness: 1.0,
                    room: rooms.of(entity),
                },
            );
            shake.write(ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest {
                amplitude_px: BOSS_DEFEAT_SHAKE_PX,
                room: rooms.of(entity),
            },
            );
            for cue in ["boss.generic.defeat", "cutscene.dramatic_chord.defeat"] {
                sfx.in_space(ambition_vfx::sfx_space(rooms.of(entity))).write(ambition_sfx::SfxMessage::Play { id: ambition_sfx::SfxId::new(cue), emitter: (kin.pos).into(),
                });
            }
            vfx.for_room(rooms.of(entity)).write(ambition_vfx::vfx::VfxMessage::Cue(ambition_vfx::CueAt::new(ambition_vfx::ParticleCue::BossDefeat, aabb.center)));
            continue;
        }
        if matches!(phase, P::Transition | P::Phase2 | P::Enrage | P::Stagger) {
            shake.write(
                ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest {
                    amplitude_px: BOSS_PHASE_SHAKE_PX,
                    room: rooms.of(entity),
                },
            );
            sfx.in_space(ambition_vfx::sfx_space(rooms.of(entity))).write(ambition_sfx::SfxMessage::Play {
                id: ambition_sfx::ids::WORLD_ROCK_HIT,
                emitter: (kin.pos).into(),
            });
            // The transition is a dodgeable gameplay beat, not only feel: the
            // boss puts a damage box at its centre, on its side
            // (`HitSide::Boss`), so the shared `apply_hitbox_damage` lands it
            // on the player.
            //
            // Progression follows queued materialization. Construct now so the
            // snapshot for this tick includes the transition's damage box.
            if config.seed.encounter.phase_shockwave {
                damage_boxes.spawn(
                    entity,
                    entity,
                    ambition_vfx::HitSide::Boss,
                    aabb.center,
                    ambition_combat::strike::DamageBox {
                        cause: ambition_combat::events::HitSource::Melee,
                        move_instance: None,
                        half_extent: ae::Vec2::new(170.0, 80.0),
                        shape: None,
                        damage: 2,
                        knockback: ambition_combat::strike::HitboxKnockback::FeelScale(1.6),
                        lifetime_s: 0.30,
                        name: Some("Shockwave AOE"),
                    },
                );
            }
            // "Scream lines": a sharp radial spark burst from the boss, so the
            // phase change is noticeable and not a silent state flip.
            vfx.for_room(rooms.of(entity)).write(ambition_vfx::vfx::VfxMessage::Cue(ambition_vfx::CueAt::new(ambition_vfx::ParticleCue::BossPhase, kin.pos)));
        }
    }
}

#[cfg(test)]
mod phase_feedback_tests {
    //! The feedback fires from the announced edge, not from its own memory.
    use super::*;
    use crate::BossEncounterPhase;
    use crate::test_support::{test_boss_config, test_boss_status};
    use ambition_combat::{CenteredAabb, FeatureId};
    use ambition_platformer2d_core::BodyKinematics;
    use ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest;

    fn spawn_boss(app: &mut App, phase: BossEncounterPhase) -> Entity {
        let config = test_boss_config("gradient_sentinel", "Gradient Sentinel", "clockwork_warden");
        let status = test_boss_status(100, phase);
        app.world_mut()
            .spawn((
                FeatureId::new("gradient_sentinel"),
                BodyKinematics { material: Default::default(),
                    pos: ae::Vec2::ZERO,
                    vel: ae::Vec2::ZERO,
                    canonical_size: ae::Vec2::splat(64.0),
                    facing: 1.0,
                },
                CenteredAabb::from_center_size(ae::Vec2::ZERO, ae::Vec2::splat(64.0)),
                config,
                status,
            ))
            .id()
    }

    fn test_app() -> App {
        let mut app = App::new();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.add_message::<CameraShakeRequest>();
        app.add_message::<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomRequest>();
        app.add_message::<super::super::events::BossPhaseChanged>();
        app.add_systems(Update, boss_phase_transition_feedback);
        app
    }

    /// Announce a phase change the way `update_boss_encounters` does when the
    /// phase machine commits one.
    fn announce(app: &mut App, boss: Entity, from: BossEncounterPhase, to: BossEncounterPhase) {
        app.world_mut()
            .resource_mut::<Messages<super::super::events::BossPhaseChanged>>()
            .write(super::super::events::BossPhaseChanged { boss, from, to });
    }

    /// What the transition asked the world for this frame: the shake it
    /// requested and the shockwave boxes standing. The shockwave is the
    /// gameplay half, which makes correctness a rollback question.
    fn requested(app: &mut App) -> (usize, usize) {
        let shakes = app.world().resource::<Messages<CameraShakeRequest>>().len();
        let boxes = app
            .world_mut()
            .query::<&ambition_combat::strike::Hitbox>()
            .iter(app.world())
            .count();
        (shakes, boxes)
    }

    #[test]
    fn a_dramatic_transition_asks_for_a_shake_and_a_shockwave() {
        let mut app = test_app();
        let boss = spawn_boss(&mut app, BossEncounterPhase::Enrage);
        announce(
            &mut app,
            boss,
            BossEncounterPhase::Phase1,
            BossEncounterPhase::Enrage,
        );
        app.update();
        assert_eq!(
            requested(&mut app),
            (1, 1),
            "a dramatic phase change produced no shake and no shockwave"
        );
    }

    #[test]
    fn a_phase_can_start_with_feedback_and_no_damage_pulse() {
        let mut app = test_app();
        let boss = spawn_boss(&mut app, BossEncounterPhase::Enrage);
        app.world_mut().get_mut::<crate::BossConfig>(boss).unwrap().seed.encounter.phase_shockwave = false;
        announce(&mut app, boss, BossEncounterPhase::Phase2, BossEncounterPhase::Enrage);
        app.update();
        assert_eq!(requested(&mut app), (1, 0));
    }

    #[test]
    fn a_non_dramatic_transition_asks_for_nothing() {
        let mut app = test_app();
        let boss = spawn_boss(&mut app, BossEncounterPhase::Phase1);
        announce(
            &mut app,
            boss,
            BossEncounterPhase::Intro,
            BossEncounterPhase::Phase1,
        );
        app.update();
        assert_eq!(
            requested(&mut app),
            (0, 0),
            "Phase1 is not a dramatic transition and must be silent"
        );
    }

    /// A boss standing in a dramatic phase, with nothing announced, does
    /// nothing.
    ///
    /// Level versus edge: the system cannot see `Enrage`, only the
    /// announcement of entering it.
    #[test]
    fn a_boss_already_standing_in_a_dramatic_phase_fires_nothing() {
        let mut app = test_app();
        let _boss = spawn_boss(&mut app, BossEncounterPhase::Enrage);
        app.update();
        app.update();
        assert_eq!(
            requested(&mut app),
            (0, 0),
            "a boss that has been enraged for two frames re-fired its entry"
        );
    }

    /// A re-simulated transition still fires on the corrected timeline.
    ///
    /// Rollback case: a predicted frame enters `Enrage` and the shockwave
    /// spawns. The host rewinds: `BossEncounter` is rollback-registered and
    /// returns to `Phase1`, and the `DamageBox` is removed. A system with
    /// non-rollback memory (such as a `Local` map) would remember `Enrage`,
    /// see no change on the corrected pass, and produce nothing. The shockwave
    /// is a `DamageBox` the player must dodge, so this is a gameplay loss.
    ///
    /// The fixture reproduces the rewind: the same system instance (with any
    /// memory it has) sees the same transition announced twice, as a
    /// re-simulated frame does.
    #[test]
    fn a_resimulated_transition_still_fires_on_the_corrected_timeline() {
        let mut app = test_app();
        let boss = spawn_boss(&mut app, BossEncounterPhase::Enrage);

        // The predicted pass.
        announce(
            &mut app,
            boss,
            BossEncounterPhase::Phase1,
            BossEncounterPhase::Enrage,
        );
        app.update();
        assert_eq!(requested(&mut app), (1, 1), "the predicted pass fired");

        // The rewind: everything the abandoned pass produced is gone. The
        // shake channel is what presentation would have seen, and the
        // shockwave box is a rollback entity the restore removes.
        app.world_mut()
            .resource_mut::<Messages<CameraShakeRequest>>()
            .clear();
        let boxes: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<ambition_combat::strike::Hitbox>>()
            .iter(app.world())
            .collect();
        for entity in boxes {
            app.world_mut().despawn(entity);
        }

        // The corrected pass re-runs the phase machine, which announces the
        // same change again because the corrected timeline crosses it.
        announce(
            &mut app,
            boss,
            BossEncounterPhase::Phase1,
            BossEncounterPhase::Enrage,
        );
        app.update();

        assert_eq!(
            requested(&mut app),
            (1, 1),
            "the re-simulated transition produced nothing. Under the old `Local` \
             diff this is exactly what happened: the map still held `Enrage` from \
             the pass that was thrown away, so the corrected timeline lost its \
             shockwave — a `DamageBox` the player was meant to dodge, deleted by \
             a network hiccup"
        );
    }
}

#[cfg(test)]
mod mount_death_bridge_tests {
    //! `MountDied` → the rider boss's `External("mount_died")` phase trigger.
    //! `notify_bosses_on_mount_death` is the first production caller of
    //! `PhaseTriggerCondition::External`.
    use super::*;
    use crate::BossEncounter;
    use crate::test_support::{test_boss_config, test_boss_status_with};
    use crate::{BossEncounterPhase, PhaseTrigger};
    use ambition_platformer2d_shared_tangle::body::MountDied;

    fn bridge_app() -> App {
        let mut app = App::new();
        app.add_message::<MountDied>();
        app.add_systems(Update, notify_bosses_on_mount_death);
        app
    }

    /// Spawn a boss carrying a `mount_died` external trigger from `Phase1`, at
    /// `Phase1`. Returns its entity.
    fn spawn_mounted_boss(app: &mut App) -> Entity {
        let config = test_boss_config("gnu_ton_rider", "GNU-ton", "gnu_ton_rider");
        let (status, health) = test_boss_status_with(
            100,
            BossEncounterPhase::Phase1,
            vec![PhaseTrigger::external(
                "mount_died",
                BossEncounterPhase::Phase1,
                BossEncounterPhase::Enrage,
                0.0,
            )],
        );
        app.world_mut().spawn((config, status, health)).id()
    }

    fn phase_of(app: &App, e: Entity) -> BossEncounterPhase {
        app.world()
            .entity(e)
            .get::<BossEncounter>()
            .unwrap()
            .encounter
            .as_ref()
            .unwrap()
            .phase
    }

    /// A `MountDied` naming the boss rider fires its `mount_died` trigger,
    /// flipping it into the authored on-foot phase.
    #[test]
    fn mount_death_flips_the_rider_boss_into_its_on_foot_phase() {
        let mut app = bridge_app();
        let boss = spawn_mounted_boss(&mut app);
        assert_eq!(phase_of(&app, boss), BossEncounterPhase::Phase1);

        app.world_mut().write_message(MountDied {
            mount: Entity::PLACEHOLDER,
            rider: boss,
        });
        app.update();

        assert_eq!(
            phase_of(&app, boss),
            BossEncounterPhase::Enrage,
            "the dismounted boss should advance to its authored on-foot phase",
        );
    }

    /// A `MountDied` for an unrelated entity leaves the boss's phase alone (no
    /// spurious external fire).
    #[test]
    fn mount_death_for_another_entity_does_not_move_the_boss() {
        let mut app = bridge_app();
        let boss = spawn_mounted_boss(&mut app);

        // A non-boss rider entity — the bridge's `riders.get_mut` misses it.
        let bystander = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(MountDied {
            mount: Entity::PLACEHOLDER,
            rider: bystander,
        });
        app.update();

        assert_eq!(
            phase_of(&app, boss),
            BossEncounterPhase::Phase1,
            "an unrelated mount death must not phase this boss",
        );
    }
}
