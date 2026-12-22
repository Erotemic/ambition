//! Runtime summons use the same construction planner as room residents.
//! Planning reserves dynamic `SimId` values under the summoner and applies
//! them through the canonical spawn primitives. This system consumes
//! construction plans; the spawn primitives do not depend on this system.

use super::*;
use ambition_characters::actor::character_catalog::CharacterCatalog;
use ambition_platformer2d_shared_tangle::lifecycle::{ActiveSessionScope, InRoomInstance, LiveRooms, SessionSpawnScope};

/// Lib-side executor for `SummonRequest`: the runtime-dynamic origin of the
/// three the construction planner covers.
///
/// Lives next to the character spawner so the
/// `ambition_vfx` crate stays free of the enemy-roster substrate.
///
/// ## Why a summon is planned at all
///
/// One minion is a small plan, and running it through the same planner as a room's contents is
/// the point rather than an overhead: it is what gives a summoned body a real dynamic identity
/// (`SimId::spawned` under its summoner, taken from the summoner's own `SimIdCounter`) and an
/// explicit [`SpawnOrigin::Dynamic`] naming its parent.
///
/// A summon without a summoner `SimId` is skipped because dynamic identities
/// require an explicit parent provenance.
/// One summoner's reserved stretch of its own identity sequence.
///
/// Carries the value planning READ as well as the value it wants to write, so
/// applying the reservation can tell "nothing moved" from "someone else spent
/// these ids while this batch was in flight".
struct SummonerSequenceReservation {
    summoner: ambition_platformer2d_shared_tangle::sim_id::SimId,
    /// What the counter held when this batch planned against it.
    expected: u64,
    /// What it must hold afterwards — `expected` plus one per summon reserved.
    next: u64,
}

impl SummonerSequenceReservation {
    /// Whether this summoner's counter still holds what planning assumed.
    fn still_valid(
        &self,
        counter: Option<&ambition_platformer2d_shared_tangle::sim_id::SimIdCounter>,
    ) -> bool {
        counter.is_some_and(|counter| counter.0 == self.expected)
    }
}

pub fn apply_summon_effects(
    mut commands: bevy::prelude::Commands,
    mut requests: bevy::prelude::MessageReader<ambition_characters::summon::SummonRequest>,
    character_catalog: bevy::prelude::Res<CharacterCatalog>,
    // `Option` like every other reader of it: a composition with no registered characters is
    // ordinary, not degraded.
    prepared_characters: ambition_characters::prepared::SessionCast,
    // The sheets and the boss catalog of the running session, and not those of
    // the App: a reload publishes the App's before the session that runs them
    // is activated. `None`: no session runs, see `SessionMechanics`.
    generation: Option<bevy::prelude::Res<ambition_platformer2d_construction::mechanics::SessionMechanics>>,
    recipes: bevy::prelude::Res<ambition_platformer2d_construction::ActorConstructionRegistry>,
    active_session: Option<bevy::prelude::Res<ActiveSessionScope>>,
    identities: bevy::prelude::Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    rooms: LiveRooms,
    // Read-only: the advance is a queued command, not a direct write.
    counters: bevy::prelude::Query<&ambition_platformer2d_shared_tangle::sim_id::SimIdCounter>,
) {
    use ambition_platformer2d_shared_tangle::construction::{ConstructionPlan, ConstructionScope};

    let (Some(session_scope), Some(generation)) = (
        SessionSpawnScope::for_optional_active_session(active_session.as_deref()),
        generation,
    ) else {
        requests.clear();
        return;
    };

    // Sequence numbers are RESERVED here and applied only as part of the commit.
    // `SimIdCounter` is snapshot-registered authoritative state, so advancing it
    // while assembling requests would mean a rejected batch had already consumed
    // dynamic identities that no entity was ever built for — a mutation that
    // survives into the next snapshot.
    //
    // Each reservation records the value it read, so applying it can verify the
    // counter is still what planning assumed rather than blindly overwriting.
    //  This is an ordered command, NOT rollback atomicity: the commands are
    // applied in sequence at the next flush, and nothing un-applies the earlier
    // ones if a later one finds its precondition violated. What it buys is that
    // a REFUSAL costs nothing and a violation is loud instead of silent.
    let mut reservations: std::collections::BTreeMap<
        bevy::prelude::Entity,
        SummonerSequenceReservation,
    > = std::collections::BTreeMap::new();
    let mut planned = Vec::new();
    let mut room_stamps = Vec::new();
    // (rider, the mount's derived identity) for the summons that asked to be
    // ridden. Resolved to entities only after the commit flush.
    // (the body's derived identity, the statuses it holds from birth), for the
    // summons that named any; resolved after the commit flush, as the boards are.
    let mut holds_after_commit: Vec<(ambition_platformer2d_shared_tangle::sim_id::SimId, Vec<String>)> =
        Vec::new();
    let mut board_after_commit: Vec<(
        bevy::prelude::Entity,
        ambition_platformer2d_shared_tangle::sim_id::SimId,
        ambition_characters::summon::SummonedRide,
    )> = Vec::new();
    // (the reply a request carries, the identity its body will have). AC1:
    // the executor is the only place that knows whether the batch committed
    // and which body each request built, so it answers here and the asker
    // keeps no pending-summon state of its own.
    let mut replies: Vec<(
        ambition_characters::summon::SummonReply,
        ambition_platformer2d_shared_tangle::sim_id::SimId,
    )> = Vec::new();
    // Requests refused before planning: their summoner has no identity.
    let mut unidentified: Vec<ambition_characters::summon::SummonReply> = Vec::new();
    for req in requests.read() {
        let s = &req.spec;
        let (Ok(summoner), Ok(counter)) = (identities.get(req.owner), counters.get(req.owner))
        else {
            unidentified.extend(req.reply.clone());
            // Loud, not silent: every body carrying a `FeatureId` is identified
            // at the head of the tick, so reaching this means the emitter is
            // outside the identity migration and its summons would have no
            // reconstructable provenance.
            bevy::log::warn!(
                target: "ambition_platformer2d::construction",
                "summon `{}` skipped: its emitter has no simulation identity to descend from",
                s.id,
            );
            continue;
        };
        // Successive summons from one summoner in a single batch each advance
        // the reserved value, so two adds never claim one identity.
        let reservation =
            reservations
                .entry(req.owner)
                .or_insert_with(|| SummonerSequenceReservation {
                    summoner: summoner.clone(),
                    expected: counter.0,
                    next: counter.0,
                });
        let taken = reservation.next;
        reservation.next += 1;
        if let Some(room) = rooms.of(req.owner) {
            room_stamps.push((ambition_platformer2d_shared_tangle::sim_id::SimId::spawned(summoner, taken), room));
        }
        if let Some(reply) = &req.reply {
            replies.push((
                reply.clone(),
                ambition_platformer2d_shared_tangle::sim_id::SimId::spawned(summoner, taken),
            ));
        }
        // ⭐ THE MOUNT'S IDENTITY IS KNOWN BEFORE IT EXISTS. `SimId::spawned` is
        // what the request below derives, so a summon that asked to be ridden
        // can name its mount now and look it up after the commit — no channel,
        // no follow-up tick, and nothing that could name a DIFFERENT body.
        if !s.holds.is_empty() {
            holds_after_commit.push((
                ambition_platformer2d_shared_tangle::sim_id::SimId::spawned(summoner, taken),
                s.holds.clone(),
            ));
        }
        if let Some(ride) = s.ridden_by_summoner {
            board_after_commit.push((
                req.owner,
                ambition_platformer2d_shared_tangle::sim_id::SimId::spawned(summoner, taken),
                ride,
            ));
        }
        // A fight's summon is named by its emitter, stably across the encounter.
        // A companion has no encounter: `id` names its kind, and the body is
        // named under the identity derived here, so each one is distinct and
        // its name rewinds with its summoner's counter.
        let feature_id = match s.calling {
            ambition_characters::summon::SummonCalling::Fight
            | ambition_characters::summon::SummonCalling::Offspring => s.id.clone(),
            ambition_characters::summon::SummonCalling::Companion => format!(
                "{}:{}",
                s.id,
                ambition_platformer2d_shared_tangle::sim_id::SimId::spawned(summoner, taken).as_str()
            ),
        };
        planned.push(ambition_platformer2d_construction::summoned_minion_request(
            summoner,
            taken,
            ambition_platformer2d_construction::SummonedMinionParams {
                health: s.health,
                keeps_contact_damage: s.keeps_contact_damage,
                feature_id,
                pos: s.pos,
                half_size: s.half_size,
                character_id: s.character_id.clone(),
                encounter_id: s.encounter_id.clone(),
                faction: s.faction,
                calling: s.calling,
            },
        ));
    }
    if !unidentified.is_empty() {
        commands.queue(move |world: &mut bevy::prelude::World| refuse_summons(world, unidentified));
    }
    if planned.is_empty() {
        return;
    }

    // A summon is not a content artifact. It says so explicitly rather than by
    // writing the same zero epoch a reset and a fixture also wrote, which is what
    // made the three indistinguishable to a commit boundary. ⚠ And it is built
    // and committed inside one tick, so it has no replacement shape: both
    // bindings are the same non-generation.
    let scope = ConstructionScope::in_generation(
        ambition_platformer2d_shared_tangle::construction::ContentBinding::RuntimeDynamic,
        None,
    );
    let services = ambition_platformer2d_construction::ActorConstructionServices {
        context: {
            let context = ambition_platformer2d_construction::placements::ActorPlacementContext::new(&generation.sprite_content,
                &character_catalog,
                // The generation's sheets, as every construction road reads
                // them (`GenerationMechanics::sheets`).
                &generation.sheets,
            );
            match prepared_characters.get() {
                Some(prepared) => context.with_prepared(prepared),
                None => context,
            }
        },
    };

    // Every minion's body is proved buildable before the batch is planned.
    // A summon that resolves nothing REFUSES — and after AC6 that refusal is the
    // only outcome, because there is no generic body left to settle for. It
    // belongs here rather than inside the recipe: a rejected batch has spent
    // nothing, where a recipe-time refusal is a panic with rows already built.
    if let Err(error) =
        ambition_platformer2d_construction::preflight_planned_bodies(
            &planned,
            prepared_characters.get(),
            &character_catalog,
        )
    {
        bevy::log::error!(
            target: "ambition_platformer2d::construction",
            "summon batch rejected before mutation: {error}"
        );
        // The whole batch is refused, so every request in it is answered so.
        let refused = replies.into_iter().map(|(reply, _)| reply).collect();
        commands.queue(move |world: &mut bevy::prelude::World| refuse_summons(world, refused));
        return;
    }
    // Planning stays out here, against the App's own registry, and stays pure:
    // a rejected batch has spent nothing and built nothing.
    let live: std::collections::BTreeSet<_> = identities.iter().cloned().collect();
    let plan = match ConstructionPlan::prepare(scope.clone(), planned, &live, &recipes) {
        Ok(plan) => plan,
        Err(error) => {
            bevy::log::error!(
                target: "ambition_platformer2d::construction",
                "summon batch rejected before mutation: {error}"
            );
            let refused = replies.into_iter().map(|(reply, _)| reply).collect();
            commands.queue(move |world: &mut bevy::prelude::World| refuse_summons(world, refused));
            return;
        }
    };

    // The counter check, the construction, and the advance then happen inside
    // ONE exclusive-world command, so nothing can spend this summoner's
    // identities between the check and the spawn.
    //
    //  Atomicity of DECISION, not rollback. Bevy commands do not un-apply. There is
    // consequently no `max()` recovery path: by the time the advance runs, the value it is
    // replacing has just been read under the same lock.
    commands.queue(move |world: &mut bevy::prelude::World| {
        use ambition_platformer2d_shared_tangle::sim_id::SimIdCounter;

        for (owner, reservation) in &reservations {
            let counter = world.get::<SimIdCounter>(*owner);
            if !reservation.still_valid(counter) {
                bevy::log::error!(
                    target: "ambition_platformer2d::construction",
                    "summon batch refused: summoner `{}` no longer holds the counter value {} \
                     this batch reserved against (now {:?}). Nothing was built.",
                    reservation.summoner,
                    reservation.expected,
                    counter.map(|counter| counter.0),
                );
                refuse_summons(world, replies.into_iter().map(|(reply, _)| reply).collect());
                return;
            }
        }

        // ⭐ AC1: THE RECEIPT NAMES EACH BODY THIS COMMIT BUILT. Reservation and
        // birth statuses read it, not a scan of live identities afterwards.
        let receipt = {
            let mut commands = world.commands();
            let mut ctx = ambition_platformer2d_shared_tangle::construction::ConstructionExecCtx {
                commands: &mut commands,
                scope: &scope,
                session: session_scope,
                services: &services,
                // A summoned minion is a runtime occurrence the save never names.
                facts: &ambition_platformer2d_construction::PersistedFates::unrecorded(),
            };
            plan.commit(&mut ctx)
        };
        world.flush();
        // Each summon starts in its owner's room. One batch can include more than one room.
        for (id, room) in room_stamps {
            if let Some(body) = receipt.entity(&id) {
                world.entity_mut(body).insert(InRoomInstance(room));
            }
        }

        // ⭐⭐ CONSTRUCTION RESERVES THE MOUNT; IT DOES NOT BOARD IT. This used
        // to weld the rider here, inside the same exclusive command that built
        // the body — the only moment both were in hand — and install the lease
        // in the same breath. That was right while a summoned mount appeared on
        // top of its summoner and wrong the moment it has to travel to them.
        //
        // ⛔ AND IT WAS NEVER THE ATOMIC TRANSACTION ITS COMMENT CLAIMED. A
        // refused board left the freshly-built mount standing in the world with
        // no `MountSlot`, which every cleanup path filters on, so nothing could
        // see it, and Jon hit it in play. Now the
        // reservation is the whole of what construction owes: it either becomes
        // a ride or becomes a `RideRefused`, and `board_reserved_mounts` owns
        // both endings.
        //
        // ⚠ THE SUMMONER'S IDENTITY IS KNOWN BEFORE THE BODY EXISTS —
        // `SimId::spawned` is what the request below derives — so the
        // reservation can name its rider without a channel or a follow-up tick.
        for (rider, mount_id, ride) in board_after_commit {
            match receipt.entity(&mount_id) {
                Some(mount) => {
                    if ride.entry_speed.is_none() {
                        place_local_ride(world, rider, mount);
                    }
                    bevy::log::info!(
                        target: "ambition::mount",
                        "summon built, reserved for its summoner: mount={mount:?} rider={rider:?}",
                    );
                    world
                        .entity_mut(mount)
                        .insert(ambition_mount::MountReservedFor {
                            rider,
                            lease_seconds: ride.seconds,
                            board_within: ride.board_within,
                            expires_in: ride.board_deadline_s,
                            entry_speed: ride.entry_speed,
                        });
                }
                None => bevy::log::warn!(
                    target: "ambition_platformer2d::construction",
                    "summon `{mount_id:?}` asked to be ridden but the commit built no body \
                     with that identity",
                ),
            }
        }

        for (id, mut kinds) in holds_after_commit {
            match receipt.entity(&id) {
                Some(body) => {
                    // The status store keeps its kinds sorted and unique.
                    kinds.sort();
                    kinds.dedup();
                    world
                        .entity_mut(body)
                        .insert(ambition_combat::extension::status::BodyStatuses(kinds));
                }
                None => bevy::log::warn!(
                    target: "ambition_platformer2d::construction",
                    "summon `{id:?}` asked to hold statuses but the commit built no body \
                     with that identity",
                ),
            }
        }

        for (owner, reservation) in reservations {
            if let Some(mut counter) = world.get_mut::<SimIdCounter>(owner) {
                counter.0 = reservation.next;
            }
        }

        // Terminal results, after initialization and the counter advance. The
        // subject is captured now, while this exact occurrence is known; a
        // later replacement at the same name can never answer for it.
        for (reply, id) in replies {
            match receipt.entity(&id) {
                Some(body) => {
                    let subjects = ambition_platformer2d_shared_tangle::action_results::object_action_subject(world, body)
                        .into_iter()
                        .collect();
                    ambition_platformer2d_shared_tangle::action_results::publish_action_result_to(
                        world,
                        reply.recipient,
                        reply.ticket,
                        ambition_extension_sdk::action::ActionStage::Completed,
                        true,
                        reply.built,
                        "",
                        subjects,
                    );
                }
                None => refuse_summons(world, vec![reply]),
            }
        }
    });
}

/// Answer each request of a refused batch: nothing was built for it.
fn refuse_summons(world: &mut bevy::prelude::World, replies: Vec<ambition_characters::summon::SummonReply>) {
    for reply in replies {
        ambition_platformer2d_shared_tangle::action_results::publish_action_result_to(
            world,
            reply.recipient,
            reply.ticket,
            ambition_extension_sdk::action::ActionStage::Failed,
            true,
            reply.refused,
            "",
            Vec::new(),
        );
    }
}

fn place_local_ride(world: &mut bevy::prelude::World, rider: bevy::prelude::Entity, mount: bevy::prelude::Entity) {
    use ambition_platformer2d_core::BodyKinematics;
    let Some(body) = world.get::<BodyKinematics>(rider).copied() else { return };
    let Some(role) = world.get::<ambition_mount::Mountable>(mount) else { return };
    let seat = role.seat;
    let launch = role.drive.as_ref().map(|drive| drive.launch);
    let Some(mut carrier) = world.get_mut::<BodyKinematics>(mount) else { return };
    carrier.facing = body.facing;
    // Place the seat at the soles so that a hanging rider stays in place.
    if seat.y > 0.0 {
        if let Ok(anchor) = ambition_mount::mount_root_beneath(seat, &carrier, false, &body) {
            carrier.pos = anchor;
        }
    } else {
        let offset = (body.canonical_size.y - carrier.canonical_size.y) * 0.5;
        carrier.pos.y += offset;
    }
    if let Some((speed, lift)) = launch {
        let heading = body.facing;
        carrier.vel = ambition_platformer2d_core::Vec2::new(heading * speed, -lift);
        world.entity_mut(mount).insert(ambition_mount::MotorRun {
            heading, approach: speed, broken: false,
        });
    }
}
