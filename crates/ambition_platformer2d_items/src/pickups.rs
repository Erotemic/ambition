//! Player → pickup collection on the ECS feature path.

#[cfg(test)]
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_platformer2d_core::AabbExt;
use bevy::prelude::*;

use ambition_combat::components::{CenteredAabb, FeatureName};
use ambition_combat::events::GameplayBanner;
use ambition_combat::events::SetFlagsRequested;
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
use ambition_platformer2d_shared_tangle::sim_selection::winner_by;
use ambition_sfx::{SfxMessage, SfxWriter};
#[cfg(test)]
use ambition_vfx::vfx::VfxInRoom;
use ambition_vfx::vfx::{ParticleKind, VfxMessage, VfxWriter};

/// Bodies eligible for passive touch collection, and the value check that goes
/// with it.
///
/// ⭐ BOTH MOVED TO [`ambition_platformer2d_shared_tangle::markers`] and are
/// re-exported here under the short names the three passes below read. They are
/// composed of nothing but `PlayerEntity` and `ControlClaims`, both of which
/// already live down there, and while they sat in this file they were the only
/// reason a world-item collect pass could not leave this crate.
/// ⛔ ONE DEFINITION, not a copy: the filter decides who a query RETURNS and
/// `body_collects_on_touch` decides whether a returned body actually collects,
/// so a second copy of either is a way for the two halves to disagree.
/// `PlayerEntity` remains sufficient — a player body whose brain is temporarily
/// absent still collects — and action-driven held-item pickup uses a separate
/// control path.
pub use ambition_platformer2d_shared_tangle::markers::{
    TouchCollectorFilter, body_collects_on_touch,
};

/// Attraction targets the nearest eligible touch collector.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq)]
pub struct PickupMagnet {
    /// Distance within which this pickup starts drifting toward a collector.
    pub range: f32,
    /// How fast it closes (px/s).
    pub speed: f32,
}

impl PickupMagnet {
    /// Named rather than `Default` on purpose: a game asking for the classic
    /// loot magnet should have to say so, and "default" reads like "what a
    /// pickup is", which is exactly the assumption this component removes.
    pub fn classic() -> Self {
        Self {
            range: 130.0,
            speed: 340.0,
        }
    }
}

/// A pickup that is temporarily NEITHER magnetizable NOR collectible — a piece
/// of loot mid-toss that has not settled yet (Sanic's scattered rings burst from
/// the body and must not be reeled straight back or credited the instant they
/// spawn on top of the player). Both [`magnetize_pickups`] and
/// [`collect_ecs_pickups`] skip a pickup carrying this. A lock made with
/// [`PickupCollectLock::for_seconds`] is lifted by [`release_timed_pickup_locks`]
/// once that much of the pickup's sim time has passed; the default lock is held
/// until whoever placed it removes it (a [`crate::pickup_toss::PickupToss`] in
/// flight). It is authoritative sim state (it changes whether a pickup is
/// collected this frame), so it is rollback-registered beside the other pickup
/// components.
#[derive(bevy::prelude::Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct PickupCollectLock {
    release_in: Option<f32>,
}

impl PickupCollectLock {
    /// Locked for `seconds` of the pickup's sim time, then collectible.
    pub fn for_seconds(seconds: f32) -> Self {
        Self { release_in: Some(seconds) }
    }

    pub(crate) fn probe(&self) -> u64 {
        self.release_in.map_or(u64::MAX, |left| u64::from(left.to_bits()))
    }
}

/// Lift each timed [`PickupCollectLock`] whose time has run out, counting the
/// pickup's own room freeze. Runs before [`PickupMagnetize`], so a pickup is
/// pulled and collected on the tick it unlocks.
pub fn release_timed_pickup_locks(
    mut commands: Commands,
    clock: Res<ambition_time::WorldTime>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    mut locks: Query<(Entity, &mut PickupCollectLock)>,
) {
    for (entity, mut lock) in &mut locks {
        let Some(left) = lock.release_in else {
            continue;
        };
        let left = left - clock.sim_dt() * freeze.scale_of(entity);
        if left <= 0.0 {
            commands.entity(entity).remove::<PickupCollectLock>();
        } else {
            lock.release_in = Some(left);
        }
    }
}

/// The animated sheet a pickup is DRAWN with, carried on the sim entity.
///
/// That works right up until something spawns a pickup at RUNTIME — Sanic's scattered rings — at
/// which point the spec is long gone and the pickup's art is unrecoverable: it simulates,
/// magnetizes and credits perfectly while drawing nothing at all.
///
/// Putting the id on the ENTITY makes a pickup self-describing, so the
/// dynamic-visual pass can bind the same spinning sheet the authored pass binds
/// without needing the room spec that no longer applies.
#[derive(bevy::prelude::Component, Debug, Clone)]
pub struct PickupArt(pub String);

/// The set [`magnetize_pickups`] runs in — loot is pulled here.
///
/// The opening half of the pickup window; see [`PickupCollect`] for what the
/// pair is for. ONE member: this is the whole of the attract step.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PickupMagnetize;

/// Pull nearby uncollected pickups toward the player. Runs before
/// [`collect_ecs_pickups`], which still does the actual overlap grant — a pickup
/// pulled into overlap is collected the same frame.
pub fn magnetize_pickups(
    time: Res<ambition_time::WorldTime>,
    // The SAME population `collect_ecs_pickups` claims with, so a pickup cannot
    // be pulled toward a body that is not allowed to pick it up. Now spelled
    // ONCE, in `TouchCollectorFilter`, instead of restated per system.
    collectors: Query<
        (
            Entity,
            &ambition_platformer2d_core::BodyKinematics,
            bevy::prelude::Has<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
            Option<&ambition_platformer2d_shared_tangle::temporary_control::ControlClaims>,
            // ⭐ THE TIE-BREAK. Two collectors equidistant from a pickup is the
            // ordinary couch arrangement, and `min_by` on distance alone answered
            // it with whichever body the query happened to yield first — which is
            // archetype order, not a gameplay rule.
            Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
        ),
        TouchCollectorFilter,
    >,
    // A pickup is drawn only toward a body in its own live room (OW1 cut 4),
    // at that room's pace (ISL-1b).
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    mut pickups: Query<
        (Entity, &mut CenteredAabb, &PickupMagnet),
        (
            With<PickupFeature>,
            Without<Collected>,
            // A tossed pickup mid-flight owns its own motion (its game's toss
            // system) and must not be reeled in until it settles.
            Without<PickupCollectLock>,
        ),
    >,
) {
    let rooms = freeze.live();
    let shared_dt = time.sim_dt();
    for (pickup, mut aabb, magnet) in &mut pickups {
        let dt = shared_dt * freeze.scale_of(pickup);
        let room = rooms.of(pickup);
        // NEAREST collector, not the first one the query yields: iteration order
        // is not a gameplay fact, and on a couch "whoever the query happened to
        // return" would be a coin flip between two players.
        let Some((to_collector, dist, _)) =
            ambition_platformer2d_shared_tangle::sim_selection::winner_by(
                collectors
                    .iter()
                    .filter(|(collector, _, is_player, control, _)| {
                        body_collects_on_touch(*is_player, *control) && rooms.of(*collector) == room
                    })
                    .map(|(_, body, _, _, id)| {
                        let delta = body.pos - aabb.center;
                        (delta, delta.length(), id)
                    }),
                |(_, dist, _)| *dist,
                |(_, _, id)| *id,
            )
        else {
            return;
        };
        if dist > 1.0 && dist < magnet.range {
            aabb.center += to_collector.normalize() * (magnet.speed * dt).min(dist);
        }
    }
}

/// The set [`collect_ecs_pickups`] runs in — loot is claimed here.
///
/// The closing half of the pickup window. Together with [`PickupMagnetize`] it
/// names the gap a game inserts custom loot motion into: after the magnet has
/// pulled, before collection claims. Sanic's scattered-ring burst owns each
/// ring's position during exactly that gap, so the magnet cannot reclaim it and
/// collect sees it out at its arc rather than on top of the knocked-back body.
///
/// ONE member. `apply_body_heal_requests` is chained after and is a
/// CONSUMER of what collection produced, not part of claiming it.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PickupCollect;

/// Collect ECS-owned pickups after the player simulation has advanced.
pub fn collect_ecs_pickups(
    mut commands: Commands,
    mut banner: ResMut<GameplayBanner>,
    collectors: Query<
        (
            Entity,
            &ambition_platformer2d_core::BodyKinematics,
            bevy::prelude::Has<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
            Option<&ambition_platformer2d_shared_tangle::temporary_control::ControlClaims>,
        ),
        TouchCollectorFilter,
    >,
    pickups: Query<
        (
            Entity,
            &FeatureName,
            &CenteredAabb,
            &PickupFeature,
            Option<&Collected>,
            Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
            Has<ReturnedCoins>,
        ),
        // A locked (mid-toss) pickup is not collectible yet, exactly as it is not
        // magnetizable — the two guards MUST agree or a ring the magnet ignores
        // could still be collected on overlap.
        (With<FeatureSimEntity>, Without<PickupCollectLock>),
    >,
    mut heals: MessageWriter<ambition_damage::healing::BodyHealRequested>,
    mut wallets: Query<&mut ambition_characters::actor::BodyWallet>,
    mut sfx: SfxWriter,
    mut vfx: VfxWriter,
    mut set_flag: MessageWriter<SetFlagsRequested>,
    // A quest step `ItemCollected(id)` names a pickup by its placement id, and
    // this is the one place a pickup is collected.
    mut quest_advance: MessageWriter<ambition_persistence::quest::QuestAdvanceRequested>,
    (mut owned, items): (
        Option<ResMut<ambition_items::OwnedItems>>,
        ambition_items::ItemCatalogRead,
    ),
    // The tie-break's authority. Read through a lookup rather than joined onto
    // the collector query so a body without one still competes on distance —
    // it just cannot win a tie, which is what `winner_by` documents.
    sim_ids: Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    // A body collects only a pickup in its own live room (OW1 cut 4).
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    // What a collected pickup gave: a retracted boss defeat takes back a
    // mint's, and a restore keeps a placed pickup's while one of the
    // participants in its room is spared (Q151).
    // And the tick it is taken on, with its room: a rewind of the room takes
    // the grant back (ISL-2d).
    (mut reward_grants, tick): (
        Option<ResMut<crate::pickup::RewardGrantsSinceCheckpoint>>,
        Option<Res<ambition_time::SimTick>>,
    ),
    participants: Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
) {
    // With a population expressed as a filter plus a value test it would no longer mean "nobody can
    // collect" — `TouchCollectorFilter` matches every autonomous actor — and a system-wide return
    // on a population guess is exactly the shape that has switched whole subsystems off in this
    // repo. The per-pickup `find` below already yields nothing when nobody qualifies.
    for (entity, name, aabb, pickup, collected, origin, returned) in &pickups {
        if collected.is_some() {
            continue;
        }
        // ⛔⛔ THE NEAREST OVERLAPPING COLLECTOR, NOT THE FIRST. This was
        // `collectors.iter().find(..)`, and its own comment said so — "find the
        // first overlapping collector" — which reads like a rule and is not one:
        // "first" is Bevy query order, i.e. archetype order, which a resimulated
        // tick can present differently. With two players standing on one ring
        // that decided who healed, who banked the currency, and who took the
        // flag, and it decided it unrepeatably.
        //
        // ⭐ NEAREST-CENTRE IS A RULE A PLAYER CAN SEE, and `SimId` is what makes
        // the answer the same on both peers when two bodies are equidistant. The
        // heal is still routed to that specific body via
        // `BodyHealRequested::target`, so single-player behaviour is unchanged:
        // one candidate wins by being the only one.
        let Some((collector_entity, ..)) = winner_by(
            collectors
                .iter()
                .filter(|(collector, kin, is_player, control)| {
                    body_collects_on_touch(*is_player, *control)
                        && rooms.of(*collector) == rooms.of(entity)
                        && aabb.aabb().strict_intersects(kin.aabb())
                }),
            |(_, kin, _, _)| kin.pos.distance_squared(aabb.center),
            |(entity, _, _, _)| sim_ids.get(*entity).ok(),
        ) else {
            continue;
        };
        commands.entity(entity).insert(Collected);
        // The take is a fact a script can subscribe to (`object_collected`),
        // named while the pickup and its collector are still there.
        commands.queue(move |world: &mut World| {
            use ambition_platformer2d_shared_tangle::lifecycle::{CollectedCommitted, InRoomInstance, object_reference};
            let (Some(object), Some(room)) = (object_reference(world, entity), world.get::<InRoomInstance>(entity).map(|room| room.0)) else {
                return;
            };
            let by = object_reference(world, collector_entity);
            if world.contains_resource::<bevy::ecs::message::Messages<CollectedCommitted>>() {
                world.write_message(CollectedCommitted { object, by, room });
            }
        });
        // The room and tick of the take: what it writes to a world store
        // goes back when the room rewinds before it (ISL-2d).
        let written = rooms
            .of(entity)
            .zip(tick.as_deref())
            .map(|(room, tick)| ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 });
        let event = ambition_persistence::quest::QuestAdvanceEvent::ItemCollected(pickup.pickup.id.clone());
        quest_advance.write(ambition_persistence::quest::QuestAdvanceRequested(
            event,
            written.map(|written| (written.room.ordinal(), written.tick)),
        ));
        // Q152: a pickup authored to regrow counts its regrowth down, as a
        // broken breakable counts its respawn (`world_time_schedule`).
        if let ambition_entity_catalog::placements::HazardRespawn::AfterSeconds(seconds) =
            pickup.pickup.respawn
        {
            commands
                .entity(entity)
                .insert(ambition_world_returns::RespawnTimer(seconds));
        }
        banner.show_in(rooms.of(entity), format!("picked up {}", name.0.as_str()), 2.6);
        let granted = grant_pickup(
            &pickup.pickup.kind,
            collector_entity,
            &mut heals,
            &mut wallets,
            &mut set_flag,
            owned.as_deref_mut(),
            items.get(),
            written,
        );
        if let (Ok(collector), Some(reward_grants), false) =
            (sim_ids.get(collector_entity), reward_grants.as_deref_mut(), returned)
        {
            let source = match origin {
                Some(ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Dynamic { parent, .. })
                    if !pickup.room_owned_reward => crate::pickup::GrantSource::Mint {
                    parent: parent.clone(),
                },
                _ => crate::pickup::GrantSource::Authored {
                    owners: ambition_world_returns::owners_beside(entity, &rooms, &participants),
                },
            };
            reward_grants.record(crate::pickup::RewardGrant {
                source,
                collector: collector.clone(),
                granted,
                written,
            });
        }
        let pos = aabb.center;
        vfx.for_room(rooms.of(entity)).write(VfxMessage::Burst {
            pos,
            count: 16,
            speed: 230.0,
            color: [0.84, 0.95, 1.0, 0.82],
            kind: ParticleKind::Spark,
        });
        let id = match &pickup.pickup.kind {
            ambition_interaction::PickupKind::Health { .. } => {
                ambition_sfx::ids::WORLD_HEALTH_COLLECT
            }
            ambition_interaction::PickupKind::Currency { .. } => {
                ambition_sfx::ids::WORLD_COIN_PICKUP
            }
            _ => ambition_sfx::ids::WORLD_PICKUP_GENERIC,
        };
        sfx.in_space(ambition_vfx::sfx_space(rooms.of(entity))).write(SfxMessage::Play { id, emitter: (pos).into() });
    }
}

/// Give `collector` what this pickup is worth. THE grant authority for a
/// [`PickupKind`](ambition_interaction::PickupKind), for every road that hands
/// one to somebody.
///
/// it exists because a SECOND road had the payload and no way to spend
/// it. `ChestFeature::reward()` — an `Option<PickupKind>` filled by all three
/// chest authors (LDtk's `spawn_static`, the mob encounter's reward chest, and
/// the boss's `DropChest` profile) — had zero callers. Every chest in the
/// game opened, sparked, played its sound and announced *"opened X"*, and the
/// authored reward was parsed, lowered onto the live component, and never
/// granted to anybody.
///
/// Lifting the arm out is what makes "a chest's reward is a pickup" true in the code rather
/// than only in the data.
///
/// grant only — no banner, no spark, no sound. Those belong to the road
/// the reward arrived by, and a chest already has its own.
///
/// Returns what the grant added to the collector's wallet and to the bag,
/// which a retraction takes back (BOSS-REPLAY-RETRACTION). A unique item the
/// bag already holds adds nothing.
pub fn grant_pickup(
    kind: &ambition_interaction::PickupKind,
    collector: bevy::prelude::Entity,
    heals: &mut MessageWriter<ambition_damage::healing::BodyHealRequested>,
    wallets: &mut Query<&mut ambition_characters::actor::BodyWallet>,
    set_flag: &mut MessageWriter<SetFlagsRequested>,
    mut owned: Option<&mut ambition_items::OwnedItems>,
    items: &ambition_items::ItemCatalog,
    // The room and tick of the grant, which a flag it sets carries.
    written: Option<ambition_platformer2d_shared_tangle::lifecycle::RoomWrite>,
) -> crate::pickup::PickupGranted {
    let mut granted = crate::pickup::PickupGranted::default();
    match kind {
        ambition_interaction::PickupKind::Health { amount } => {
            heals.write(ambition_damage::healing::BodyHealRequested::new(
                *amount, collector,
            ));
        }
        ambition_interaction::PickupKind::Currency { amount } => {
            // Credit the collecting player's wallet (HUD money meter).
            if let Ok(mut wallet) = wallets.get_mut(collector) {
                let before = wallet.balance;
                wallet.add(*amount);
                granted.coins = wallet.balance - before;
            }
        }
        ambition_interaction::PickupKind::Item { item_id } => {
            if let (Some(owned), Some(item)) = (owned.as_deref_mut(), items.item_by_dialog_id(item_id)) {
                let before = owned.count(item);
                owned.grant(items, item, 1);
                granted.item = Some((item, owned.count(item) - before)).filter(|(_, n)| *n > 0);
            }
        }
        ambition_interaction::PickupKind::StoryFlag { flag } => {
            // PickupSpawn entities with `kind: "flag:<id>"` set
            // the named flag in the save layer and emit a
            // QuestAdvanceEvent::FlagSet via apply_flag_effects.
            // Mirrors the LockWall/Switch flag-setting pattern so
            // intro-v1 cartography pickups and similar narrative
            // story-flag drops just work without per-pickup wiring.
            set_flag.write(SetFlagsRequested {
                changes: vec![(flag.clone(), true)],
                reply: None,
                written,
            });
        }
        // A PAYLOAD THIS CANNOT SPEND IS A LOUD FAILURE, NOT A NO-OP. `PickupKind::Custom` is
        // an opaque authored string with no reader anywhere in the engine, so reaching here means
        // somebody authored a reward that is granted to nobody — and a silent `_ => {}` is how the
        // eight shipped boss chests came to be authored `Custom("pirate_hoard")`,
        // `Custom("gnu_scroll")` and six more relics whose ids appear in `boss_profiles.ron` and in
        // NO catalog, item table or flag.
        ambition_interaction::PickupKind::Custom(id) => {
            bevy::log::warn!(
                target: "ambition_platformer2d::pickups",
                "pickup payload `Custom({id})` reached the grant and the engine has no \
                 vocabulary for it, so {id} was awarded to nobody: author it as a \
                 health/currency/item/flag reward, or teach the catalog what it is",
            );
        }
    }
    granted
}

#[cfg(test)]
mod tests;

/// Remember the collected pickups authored `Never` as gone for good (Q154):
/// a `Consumed` row in the occurrence ledger, so a room built again does not
/// build them, and the save keeps them gone.
///
/// Republished from live state every tick, as the ledger's other rows are.
/// A checkpoint restore replaces the ledger with the pinned one, and the
/// pickups still collected in a live room another participant holds are
/// written again on the next tick (Q151). The room the restore rebuilds
/// builds them uncollected, so nothing writes them again. A row of a room
/// that is not live has no pickup to write it again, so each new row is also
/// kept in [`ConsumedSinceCheckpoint`] with its owners.
///
/// Only an authored occurrence has a row: a dropped pickup has no record a
/// room could build again.
#[allow(clippy::type_complexity)]
pub fn record_consumed_pickups(
    pickups: Query<
        (
            Entity,
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            &PickupFeature,
            &ambition_platformer2d_shared_tangle::construction::SpawnOrigin,
        ),
        With<Collected>,
    >,
    // `Option`: a composition with no rooms still writes the ledger; it only
    // cannot name whose horizons own a row.
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    participants: Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
    occurrences: Option<
        ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
    >,
    mut since: ResMut<ConsumedSinceCheckpoint>,
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let Some(mut occurrences) = occurrences else {
        return;
    };
    let consumed: Vec<_> = pickups
        .iter()
        .filter(|(_, sim_id, pickup, origin)| {
            pickup.pickup.respawn == ambition_entity_catalog::placements::HazardRespawn::Never
                && matches!(
                    origin,
                    ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Authored { .. }
                )
                && occurrences.whereabouts(sim_id).is_none()
        })
        .map(|(entity, sim_id, ..)| (entity, sim_id.clone()))
        .collect();
    // Written only on a new row, so an unchanged ledger is not marked changed.
    if consumed.is_empty() {
        return;
    }
    if let Some(rooms) = rooms {
        for (entity, sim_id) in &consumed {
            let Some(definition) = rooms.definition_of(*entity) else {
                continue;
            };
            since.record(
                sim_id.clone(),
                rooms.rooms().spec(definition).id.clone(),
                ambition_world_returns::owners_beside(*entity, rooms.live(), &participants),
                // The filter above took only ids with no row.
                ConsumedWrite::from_room(rooms.live().of(*entity), tick.as_deref(), None),
            );
        }
    }
    occurrences.consume(consumed.into_iter().map(|(_, sim_id)| sim_id));
}

/// An occurrence that a row places in a live room, and that no entity is any
/// longer, ended there: a thrown bomb exploded, a grenade opened its well. Its
/// row becomes `Consumed`, so the room does not build it again where it
/// ended, and the participants in the room own the ending
/// ([`ConsumedSinceCheckpoint`]), as they own a consumed pickup.
///
/// ⭐ THE ENDING IS READ FROM THE LEDGER AND THE WORLD, NOT FROM THE THING
/// THAT ENDED IT. A row of a live room is republished from its occurrence
/// every tick, so a row whose occurrence no entity is any longer is the end
/// of that occurrence, whichever system despawned it. A new kind of ending
/// needs nothing here.
///
/// ⚠ ONLY A LIVE ROOM. A row of a room that is not live places an
/// occurrence that has no entity because its room is not built (a dormant
/// occurrence), and that is not an end. Gated with gameplay, so a room
/// transition that builds or retires a room is not read half done.
#[allow(clippy::type_complexity)]
pub fn record_ended_occurrences(
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    // Every occurrence that is an entity, of any kind: a body a row places
    // is not ended while it lives.
    live: Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    participants: Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
    occurrences: Option<
        ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
    >,
    mut since: ResMut<ConsumedSinceCheckpoint>,
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let (Some(rooms), Some(mut occurrences)) = (rooms, occurrences) else {
        return;
    };
    let mut ended = Vec::new();
    // Collected only when a live room has a placed row, which is not every tick.
    let mut alive: Option<
        std::collections::BTreeSet<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    > = None;
    for (room, definition) in rooms.live_rooms() {
        let id = &rooms.rooms().spec(definition).id;
        for sim_id in occurrences.placed_in(id) {
            let alive = alive.get_or_insert_with(|| live.iter().collect());
            if !alive.contains(sim_id) {
                ended.push((sim_id.clone(), id.clone(), room));
            }
        }
    }
    if ended.is_empty() {
        return;
    }
    for (sim_id, id, room) in &ended {
        let mut owners: Vec<_> = participants
            .iter()
            .filter(|(body, _)| rooms.live().of(*body) == Some(*room))
            .map(|(_, driver)| driver.0)
            .collect();
        owners.sort();
        owners.dedup();
        let replaced = occurrences.whereabouts(sim_id).cloned();
        since.record(
            sim_id.clone(),
            id.clone(),
            owners,
            ConsumedWrite::from_room(Some(*room), tick.as_deref(), replaced),
        );
    }
    occurrences.end(ended.into_iter().map(|(sim_id, ..)| sim_id));
}

/// POCKET A STOCK (A7): each object a stow marked [`ambition_held_items::Pocketed`]
/// ends. The bag already gained one of its item.
///
/// It is the reverse of a throw's mint, and it is recorded the same way: a
/// [`ambition_held_items::BagSpend`] of exchange `Pocketed`, keyed on the
/// object. A checkpoint restore keeps the pocket while it keeps the object's
/// end, which is the test it applies to a throw's spend. A rewind of the
/// room takes the quantity back out. The object's custody row ends as
/// `Consumed` ([`ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences::end_carried`]),
/// so an authored floor bomb is not built again in its room. The participants
/// in the room own that end ([`ConsumedSinceCheckpoint`]), as they own a
/// consumed pickup.
///
/// The object is despawned through commands and released to the world at
/// once, so the custody producer, wherever it runs this tick, does not
/// republish the row this ends.
///
/// The bag received each quantity in the stow that marked it
/// (`ambition_held_items::change_hand`), so two stows into the last free
/// place cannot both be granted: the second finds the bag full and puts its
/// object down.
#[allow(clippy::type_complexity)]
pub fn pocket_objects(
    mut commands: Commands,
    mut pocketed: Query<(
        Entity,
        &ambition_held_items::GroundItem,
        &mut ambition_held_items::ItemCustody,
        &ambition_held_items::Pocketed,
        Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    )>,
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    participants: Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
    items: ambition_items::ItemCatalogRead,
    mut spends: Option<ResMut<ambition_held_items::BagSpendsSinceCheckpoint>>,
    mut occurrences: Option<ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
    mut since: Option<ResMut<ConsumedSinceCheckpoint>>,
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let catalog = items.get();
    for (object, ground, mut custody, pocket, sim_id) in &mut pocketed {
        *custody = ambition_held_items::ItemCustody::InWorld;
        commands.entity(object).despawn();
        let Some(item) = catalog.item_by_held_item_id(ground.spec.id.as_str()) else {
            continue;
        };
        let room = rooms.as_ref().and_then(|rooms| rooms.live().of(pocket.by));
        let Some(sim_id) = sim_id else {
            continue;
        };
        if let Some(spends) = spends.as_deref_mut() {
            spends.record(ambition_held_items::BagSpend {
                item,
                exchange: ambition_held_items::BagExchange::Pocketed,
                object: sim_id.clone(),
                written: room.zip(tick.as_deref()).map(|(room, tick)| {
                    ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 }
                }),
            });
        }
        let Some(replaced) = occurrences.as_deref_mut().and_then(|ledger| ledger.end_carried(sim_id)) else {
            continue;
        };
        let (Some(rooms), Some(since)) = (rooms.as_ref(), since.as_deref_mut()) else {
            continue;
        };
        let Some(definition) = rooms.definition_of(pocket.by) else {
            continue;
        };
        since.record(
            sim_id.clone(),
            rooms.rooms().spec(definition).id.clone(),
            ambition_world_returns::owners_beside(pocket.by, rooms.live(), &participants),
            ConsumedWrite::from_room(room, tick.as_deref(), Some(replaced)),
        );
    }
}

/// The occurrences that ended since the last committed checkpoint (a one-time
/// pickup consumed, a thrown bomb exploded) or were spent there (a chest
/// opened): the room each was in, and the participants whose bodies were
/// there (Q151).
///
/// The ledger's `Consumed` or `Spent` row is the fact; this says whose
/// horizons own it.
/// A checkpoint restore puts the pinned ledger back, which has no row for a
/// pickup consumed after the checkpoint, and a room that is not live has no
/// pickup to write the row again. So the restore's acceptance pins the rows
/// that a spared participant owns into the ledger it restores
/// (`pickup::restore_pin::pin_item_restore_inputs`), and its admission takes the dying
/// participant out of each record's owners
/// ([`disown_consumed_pickups_on_restore`]). A record with no owner left goes
/// back, so its room builds the pickup again.
///
/// Rollback state with a real value: a collection writes it on a tick.
///
/// ⭐ IT IS ALSO THE UNDO LOG OF THE OCCURRENCE LEDGER'S TERMINAL ROWS
/// (ISL-2d). Each record written from a live room keeps the room, the tick,
/// and what the record and the ledger row held before, and a rewind of that
/// room ([`Self::retract_room`]) puts both back, newest first. A dropped row
/// is not enough: a room rewinds because its input was late, so its replay
/// usually differs, and a pickup taken only in the mispredicted future must
/// be untaken in the corrected one; an ended occurrence goes back to the
/// `Placed` row it replaced.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct ConsumedSinceCheckpoint {
    records: std::collections::BTreeMap<
        ambition_platformer2d_shared_tangle::sim_id::SimId,
        ConsumedRecord,
    >,
    undo: Vec<ConsumedUndo>,
}

/// A terminal write from a live room: where and when, and the ledger row it
/// replaced (`None` for a consumed pickup or a spent chest, which had no
/// row; the `Placed` row of an ended occurrence).
#[derive(Clone, Debug, PartialEq)]
pub struct ConsumedWrite {
    pub at: ambition_platformer2d_shared_tangle::lifecycle::RoomWrite,
    pub replaced: Option<ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts>,
}

impl ConsumedWrite {
    /// A write at `at`, from `room` on `tick` when both are known.
    pub fn from_room(
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        tick: Option<&ambition_time::SimTick>,
        replaced: Option<ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts>,
    ) -> Option<Self> {
        room.zip(tick).map(|(room, tick)| Self {
            at: ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 },
            replaced,
        })
    }
}

/// What one record's write replaced.
#[derive(Clone, Debug, PartialEq)]
struct ConsumedUndo {
    occurrence: ambition_platformer2d_shared_tangle::sim_id::SimId,
    write: ConsumedWrite,
    record: Option<ConsumedRecord>,
}

// The ledger rows hold `Vec2`s, so no derived `Eq`; the rows the undo log
// keeps are compared exactly, as the ledger compares them.
impl Eq for ConsumedUndo {}

/// One occurrence that ended since the checkpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ConsumedRecord {
    /// The id of the room definition it was in.
    room: String,
    /// The participants whose bodies were in its live room, in seat order.
    owners: Vec<ambition_characters::control::PlayerSlot>,
    /// Spent where it lies (a `Spent` row), not ended (a `Consumed` row).
    spent: bool,
}

impl ConsumedSinceCheckpoint {
    /// Remember that `occurrence` was consumed in room `room`, owned by
    /// `owners`. `write` (from a live room) makes it retractable.
    pub fn record(
        &mut self,
        occurrence: ambition_platformer2d_shared_tangle::sim_id::SimId,
        room: String,
        owners: Vec<ambition_characters::control::PlayerSlot>,
        write: Option<ConsumedWrite>,
    ) {
        self.insert(occurrence, ConsumedRecord { room, owners, spent: false }, write);
    }

    /// Remember that `occurrence` was spent in room `room` (a chest opened),
    /// owned by `owners`. `write` (from a live room) makes it retractable.
    pub fn record_spent(
        &mut self,
        occurrence: ambition_platformer2d_shared_tangle::sim_id::SimId,
        room: String,
        owners: Vec<ambition_characters::control::PlayerSlot>,
        write: Option<ConsumedWrite>,
    ) {
        self.insert(occurrence, ConsumedRecord { room, owners, spent: true }, write);
    }

    fn insert(
        &mut self,
        occurrence: ambition_platformer2d_shared_tangle::sim_id::SimId,
        record: ConsumedRecord,
        write: Option<ConsumedWrite>,
    ) {
        let replaced = self.records.insert(occurrence.clone(), record);
        if let Some(write) = write {
            self.undo.push(ConsumedUndo { occurrence, write, record: replaced });
        }
    }

    /// `room` rewinds to `saved_at`: put back the records it wrote after that
    /// tick, and the ledger rows they replaced, newest first. Its replay
    /// writes again what it does again.
    pub fn retract_room(
        &mut self,
        mut occurrences: Option<&mut ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
        room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        saved_at: u64,
    ) {
        let taken = ambition_platformer2d_shared_tangle::lifecycle::take_rewound(
            &mut self.undo, room, saved_at, |undo| undo.write.at);
        for undo in taken {
            match undo.record {
                Some(record) => self.records.insert(undo.occurrence.clone(), record),
                None => self.records.remove(&undo.occurrence),
            };
            if let Some(occurrences) = occurrences.as_deref_mut() {
                occurrences.restore_row(&undo.occurrence, undo.write.replaced);
            }
        }
    }

    /// Whose horizons own the consumption of `occurrence`, if it is recorded.
    pub fn owners(
        &self,
        occurrence: &ambition_platformer2d_shared_tangle::sim_id::SimId,
    ) -> Option<&[ambition_characters::control::PlayerSlot]> {
        self.records
            .get(occurrence)
            .map(|record| record.owners.as_slice())
    }

    /// The occurrences consumed since the checkpoint that one of
    /// `participants` owns, in id order.
    pub fn owned_by<'a>(
        &'a self,
        participants: &'a [ambition_characters::control::PlayerSlot],
    ) -> impl Iterator<Item = ambition_platformer2d_shared_tangle::sim_id::SimId> + 'a {
        self.owned_where(participants, false)
    }

    /// The occurrences spent since the checkpoint that one of `participants`
    /// owns, in id order.
    pub fn spent_owned_by<'a>(
        &'a self,
        participants: &'a [ambition_characters::control::PlayerSlot],
    ) -> impl Iterator<Item = ambition_platformer2d_shared_tangle::sim_id::SimId> + 'a {
        self.owned_where(participants, true)
    }

    fn owned_where<'a>(
        &'a self,
        participants: &'a [ambition_characters::control::PlayerSlot],
        spent: bool,
    ) -> impl Iterator<Item = ambition_platformer2d_shared_tangle::sim_id::SimId> + 'a {
        self.records
            .iter()
            .filter(move |(_, record)| {
                record.spent == spent
                    && record
                        .owners
                        .iter()
                        .any(|owner| participants.contains(owner))
            })
            .map(|(occurrence, _)| occurrence.clone())
    }

    /// Keep only the `kept` participants' horizons; forget a record with no
    /// owner left.
    pub fn keep_only_owners(&mut self, kept: &[ambition_characters::control::PlayerSlot]) {
        for record in self.records.values_mut() {
            record.owners.retain(|owner| kept.contains(owner));
        }
        self.records.retain(|_, record| !record.owners.is_empty());
        // A forgotten record's row is the restored ledger's now.
        let records = &self.records;
        self.undo.retain(|undo| records.contains_key(&undo.occurrence));
    }

    /// Forget every record, and the undo log with them: the checkpoint
    /// commits what they wrote.
    pub fn forget_all(&mut self) {
        if !self.records.is_empty() {
            self.records.clear();
        }
        if !self.undo.is_empty() {
            self.undo.clear();
        }
    }

    /// Entity-free value projection.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.records.len() as u64);
        for (occurrence, record) in &self.records {
            put_str(&mut bytes, occurrence.as_str());
            put_str(&mut bytes, &record.room);
            put_u64(&mut bytes, u64::from(record.spent));
            put_u64(&mut bytes, record.owners.len() as u64);
            for owner in &record.owners {
                put_u64(&mut bytes, u64::from(owner.0));
            }
        }
        checksum_bytes(&bytes)
    }
}

/// A committed checkpoint makes every consumption since the last one part of
/// the baseline.
pub fn forget_consumed_pickups_at_checkpoint(
    mut commits: ReplayMessageReader<ambition_platformer2d_shared_tangle::lifecycle::CheckpointCommitted>,
    mut since: ResMut<ConsumedSinceCheckpoint>,
) {
    // Drained unconditionally, like every other reader of this channel.
    if commits.read().count() > 0 {
        since.forget_all();
    }
}

/// An admitted checkpoint restore keeps only the horizons of the participants
/// it spares (Q151). At the admission, because it names who is spared.
pub fn disown_consumed_pickups_on_restore(
    mut replays: ambition_combat::events::AdmittedReplays,
    mut since: ResMut<ConsumedSinceCheckpoint>,
) {
    for replay in replays.read() {
        if replay.to_checkpoint {
            since.keep_only_owners(&replay.spared_participants);
        }
    }
}

/// ECS-native pickup payload.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct PickupFeature {
    pub pickup: ambition_interaction::Pickup,
    room_owned_reward: bool,
}

impl PickupFeature {
    pub fn new(pickup: ambition_interaction::Pickup) -> Self {
        Self { pickup, room_owned_reward: false }
    }

    pub(crate) fn with_room_owned_reward(mut self) -> Self {
        self.room_owned_reward = true;
        self
    }

    pub fn kind(&self) -> &ambition_interaction::PickupKind {
        &self.pickup.kind
    }
}

/// A pickup that gives back coins its collector's purse already counted (a
/// death's fee, lying where the body was taken). Its grant is not a reward a
/// checkpoint restore keeps: the restore puts the purse back as it was before
/// the fee, so keeping the grant too would pay the coins twice.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReturnedCoins;

/// Marker inserted when a pickup has been collected in the current room/world.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Collected;
