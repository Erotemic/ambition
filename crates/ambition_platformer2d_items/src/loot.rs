//! Loot / drop spawners for the damage path.
//!
//! The pure helper `apply_actor_hit` (in `damage/`) calls
//! these when something dies — currency coins, health hearts, ability pickups,
//! the exploding-mite death blast, and the dividing-mite split. Sibling of
//! `damage/`, which owns hit application.

use crate::pickups::PickupFeature;
use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
use ambition_platformer2d_shared_tangle::lifecycle::{
    RoomScopedEntity, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::Commands;

use ambition_combat::components::{CenteredAabb, FeatureId, FeatureName};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;

/// Which of a body's death drops this is — the `sequence` half of the drop's
/// [`SpawnOrigin::Dynamic`].
///
/// DERIVED, not counted, and for the same reason `SimId::strike_volume` is
/// derived rather than sequenced: `(parent, kind)` determines a death drop
/// completely. A body dies once and drops at most one coin, one heart and one
/// ability pickup, so a counter would number a thing that cannot repeat.
///
/// and now that a counter EXISTS, the choice is worth stating rather than
/// inherited: a counter is rollback state and a derivation is not, so deriving
/// keeps these ordinals stable across a rewind for free.
///
/// these ordinals reach snapshots inside `SpawnOrigin`. Append, never
/// renumber.
const DROP_SEQUENCE_COIN: u64 = 0;
const DROP_SEQUENCE_HEALTH: u64 = 1;
const DROP_SEQUENCE_ABILITY: u64 = 2;
/// The weapon a defeated body was holding. a body drops at most one, so this
/// stays a derivation like its siblings above.
const DROP_SEQUENCE_WEAPON: u64 = 3;

/// The weapon drop's identity segment — see [`SimId::death_drop`]. Derived from
/// the same `(parent, kind)` its provenance is, so the two can never disagree
/// about which drop this is.
const DROP_KIND_WEAPON: &str = "weapon";

/// A drop states the body it fell out of.
///
/// without this a drop is never DRAWN. `rebuild_dynamic_feature_views` discovers loot the
/// running simulation minted by construction PROVENANCE — "this pickup was not in the room spec" is
/// exactly the condition under which the room-load visual pass could not have seen it. An authored
/// pickup carries [`SpawnOrigin::Authored`] and is filtered out there; these carried NO provenance
/// at all, so the query skipped them, no render family ever claimed them, and
/// `draw_unclaimed_feature_views` gave each one a magenta diagnostic stand-in.
///
/// this is provenance, NOT identity, for the three drops that grant a
/// QUANTITY. A `SimId` would enrol the coin in `TransactionBaseline::capture`,
/// whose roster a room-scoped entity leaves mid-transition — and it would be a
/// second authority over a fact `OwnedItems` already settles, since a checkpoint
/// restores the bag wholesale (`OwnedItemsBaseline`).
///
/// ⭐ [`drop_held_weapon`] IS THE EXCEPTION, and the line is what a drop
/// BECOMES rather than which function spawned it: a weapon becomes an object the
/// player CARRIES, and every durable road that could give it back is keyed by
/// `SimId`. It mints [`SimId::death_drop`]; the other three still mint nothing.
fn dynamic_drop_origin(parent: &SimId, sequence: u64) -> SpawnOrigin {
    SpawnOrigin::Dynamic {
        parent: parent.clone(),
        sequence,
    }
}

/// What EVERY runtime death drop is, regardless of what it drops.
///
/// ⛔⛤ **WHY THERE IS ONE DROP ROAD.** `A7`'s clause is that reward policy does
/// not become an alternative item minting path. `GroundItem::at_rest` sealed the
/// COMPONENT (`#[non_exhaustive]`, poison-verified at `8ce24653d`); nothing
/// sealed the OCCURRENCE, and each of the four drop sites assembled the same
/// four facts by hand:
///
/// ```text
/// session scope        who retires it when the session ends
/// RoomScopedEntity     which sweep takes it back
/// SpawnOrigin          how a provenance-keyed rebuild discovers it
/// SpawnedThisAttempt   whether an attempt reset un-drops it
/// ```
///
/// ⇒ **AND THE COST OF FORGETTING ONE IS RECORDED RIGHT HERE RATHER THAN
/// HYPOTHETICAL** — [`drop_held_weapon`]'s own doc enumerates what two missing
/// halves cost, because they WERE missing: a session-scoped weapon follows you
/// into the next room at its old coordinates, and a drop stating no parent is a
/// drop nothing can say where it came from. A fifth drop site was one omission
/// away from either.
///
/// ⭐⭐ **THE IDENTITY IS A PARAMETER WITH NO DEFAULT, AND THAT IS DELIBERATE.**
/// Only the weapon mints one today — a weapon becomes an object the player
/// CARRIES, and every durable road that could give it back is keyed by `SimId` —
/// and whether the other three should is a design question this does not answer.
/// What it removes is the ability to answer it by ACCIDENT: a caller states
/// `DropIdentity::Anonymous` or names an id, exactly as a producer of
/// `InCustodyOf` must state its `CustodyDurability` rather than inherit one.
/// Same packet family, same fix, and A4 recorded the reasoning first.
enum DropIdentity {
    /// This drop is not an occurrence: no checkpoint describes it, and an
    /// attempt reset destroys it with nothing able to rebuild it. True of the
    /// coin, the heart and the ability pickup today.
    Anonymous,
    /// This drop IS an occurrence, under an id DERIVED from its parent — see
    /// [`SimId::death_drop`] for why a counter would be wrong.
    Occurrence(SimId),
}

/// Spawn one runtime death drop, carrying everything a drop IS.
///
/// ⛔⛤ **ONE SPAWN ROAD, SO A DROP SITE CANNOT BUILD A PARTIAL ONE.** A bundle
/// helper would still have let a fifth site call `spawn_session_scoped` directly
/// and assemble three of the four facts; this owns the spawn, so the facts are
/// not something a caller supplies at all.
///
/// ⚠ IT TAKES THE SEQUENCE RATHER THAN DERIVING IT: the `DROP_SEQUENCE_*`
/// constants distinguish two drops from ONE parent in the same frame, so they
/// belong to the caller that knows which drop it is making.
fn spawn_death_drop(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    parent: &SimId,
    sequence: u64,
    identity: DropIdentity,
    payload: impl bevy::prelude::Bundle,
) -> bevy::prelude::Entity {
    let mut entity = commands.spawn_session_scoped(
        session_scope,
        (
            payload,
            // ⛔ THE THREE FACTS EVERY DROP CARRIES, and the cost of each
            // omission is recorded on `DropIdentity`: which sweep takes it back,
            // how a provenance-keyed rebuild discovers it, and whether an
            // attempt reset un-drops it.
            dynamic_drop_origin(parent, sequence),
            RoomScopedEntity,
            ambition_platformer2d_shared_tangle::lifecycle::SpawnedThisAttempt,
        ),
    );
    // ⛔ `Option<SimId>` IS NOT A `Bundle` IN THIS BEVY, so the identity is a
    // second insert rather than a fourth field — which is why this owns the
    // SPAWN and not merely the bundle: a caller that assembled the bundle
    // itself would have to remember this line, and remembering is the failure
    // this removes.
    if let DropIdentity::Occurrence(id) = identity {
        entity.insert(id);
    }
    entity.id()
}

/// Coins a defeated standard enemy drops. A flat amount: a working earn side
/// (kill, coin, wallet, merchant), not a balanced economy.
pub const ENEMY_BOUNTY: i32 = 5;

/// Health a heart dropped by a defeated enemy restores.
pub const ENEMY_HEALTH_DROP: i32 = 1;

/// Deterministic (FNV-1a over the id) gate so ~1 in 4 enemy *kinds* drops a heart.
/// Deterministic, not random, so the headless sim stays reproducible — the same
/// enemy always drops or always doesn't.
pub fn id_drops_health(id: &str) -> bool {
    let h = id
        .bytes()
        .fold(2166136261u32, |a, b| (a ^ b as u32).wrapping_mul(16777619));
    h % 4 == 0
}

/// Drop what each defeat this tick leaves, as the death path stated it
/// ([`DefeatSpoils`](ambition_combat::loot::DefeatSpoils)), unless the game of
/// its room states that a defeat leaves nothing
/// ([`DefeatSpoilsRule`](ambition_combat::loot::DefeatSpoilsRule)).
///
/// The world economy's share comes first: a bounty coin, a heart from about
/// one enemy kind in four, and the body's own weapon. Then the drops its role
/// states: coins, a heal, an ability pickup and a weapon, each beside the
/// last so they do not stack. The runtime runs this just after the hit
/// resolution that wrote the facts, so the drops are made in the tick of the
/// defeat, in the order of the defeats.
pub fn drop_defeat_spoils(
    mut spoils: ambition_platformer2d_core::replay_messages::ReplayMessageReader<ambition_combat::loot::DefeatSpoils>,
    items: ambition_items::ItemCatalogRead,
    held_items: ambition_characters::held_items::HeldItems,
    // Custody of every world object. A body's custody changes only at the
    // next tick's release (`return_released_items`), so this reads it as the
    // hit that killed the body left it.
    carried: bevy::prelude::Query<&ambition_held_items::ItemCustody, bevy::prelude::With<ambition_held_items::GroundItem>>,
    rules: ambition_platformer2d_world::governing_rules::GoverningRules<ambition_combat::loot::DefeatSpoilsRule>,
    rooms: ambition_platformer2d_world::governing_rules::LiveRuleRooms,
    mut commands: Commands,
) {
    let items = items.get();
    for defeat in spoils.read() {
        // The game of the room the body fell in says whether anything falls.
        let room = defeat
            .scope
            .room()
            .map_or(ambition_platformer2d_world::scoped_rules::ActiveRoom::NoRoom, |room| rooms.of(room));
        if rules.in_room(room) == Some(&ambition_combat::loot::DefeatSpoilsRule::Nothing) {
            continue;
        }
        let (scope, parent, pos) = (defeat.scope, &defeat.parent, defeat.pos);
        if let Some(economy) = &defeat.economy {
            drop_currency_coin(&mut commands, scope, parent, &economy.id, pos, ENEMY_BOUNTY);
            if id_drops_health(&economy.id) {
                drop_health_pickup(
                    &mut commands,
                    scope,
                    parent,
                    &economy.id,
                    pos + ae::Vec2::new(18.0, 0.0),
                    ENEMY_HEALTH_DROP,
                );
            }
            // A defeated body that drops what it wields leaves it as a
            // `GroundItem` the player can grab and use (a pirate's gun-sword).
            // A body that carries a world object mints nothing: the object
            // itself comes down, so it is not doubled.
            let carries_an_object = carried.iter().any(|custody| custody.held_by(defeat.body));
            if let Some(spec) = economy.weapon.clone().filter(|_| !carries_an_object) {
                drop_held_weapon(
                    &mut commands,
                    scope,
                    parent,
                    pos + ae::Vec2::new(-14.0, 0.0),
                    spec,
                    ae::Vec2::splat(16.0),
                    "Dropped weapon",
                );
            }
        }
        if let Some(drops) = &defeat.role {
            if drops.coins > 0 {
                drop_currency_coin(&mut commands, scope, parent, &drops.source, pos, drops.coins);
            }
            if drops.heal > 0 {
                drop_health_pickup(
                    &mut commands,
                    scope,
                    parent,
                    &drops.source,
                    pos + ae::Vec2::new(24.0, 0.0),
                    drops.heal,
                );
            }
            if let Some(ability_id) = drops.ability.as_deref() {
                if let Some(name) = items.item_by_dialog_id(ability_id).and_then(|item| items.display_name(item)) {
                    drop_ability_pickup(&mut commands, scope, parent, &drops.source, pos, ability_id, name);
                } else {
                    bevy::log::error!("`{}` awards the item `{ability_id}`, which the catalog does not have", drops.source);
                }
            }
            if let Some(spec) = drops.weapon.as_deref().and_then(|weapon| held_items.get(weapon)).cloned() {
                drop_held_weapon(
                    &mut commands,
                    scope,
                    parent,
                    pos + ae::Vec2::new(36.0, 0.0),
                    spec,
                    ae::Vec2::splat(18.0),
                    "Defeat drop",
                );
            }
        }
    }
}

/// Spawn a collectible currency coin at `pos` — an enemy's death drop. Reuses the
/// exact pickup entity shape that LDtk-placed coins use, so the already-registered
/// [`super::collect_ecs_pickups`] grants it (and plays `WORLD_COIN_PICKUP`) when a
/// player overlaps it. The coin sits where the enemy fell and never respawns
/// (`Pickup::new` defaults to [`ambition_interaction::RespawnPolicy::Never`]).
///
/// `parent` is the identity of the body or prop it fell out of — see
/// [`dynamic_drop_origin`].
pub fn drop_currency_coin(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    parent: &SimId,
    id: &str,
    pos: ae::Vec2,
    amount: i32,
) {
    spawn_death_drop(
        commands,
        session_scope,
        parent,
        DROP_SEQUENCE_COIN,
        DropIdentity::Anonymous,
        (
            FeatureSimEntity,
            FeatureId::new(format!("coin:{id}")),
            FeatureName::new("Coin"),
            CenteredAabb::from_center_size(pos, ae::Vec2::new(12.0, 12.0)),
            PickupFeature::new(ambition_interaction::Pickup::new(
                format!("coin:{id}"),
                ambition_interaction::PickupKind::Currency { amount },
            )),
            // Ambition's OWN combat drops keep the loot magnet, and now say so.
            crate::pickups::PickupMagnet::classic(),
        ),
    );
}

/// Spawn one pickup released by a room feature.
pub fn drop_room_pickup(
    commands: &mut Commands,
    scope: SessionSpawnScope,
    parent: &SimId,
    sequence: u64,
    pos: ae::Vec2,
    name: String,
    kind: ambition_interaction::PickupKind,
) -> bevy::prelude::Entity {
    let id = format!("reward:{}:{sequence}", parent.as_str());
    spawn_death_drop(
        commands, scope, parent, sequence, DropIdentity::Anonymous,
        (
            FeatureSimEntity,
            FeatureId::new(id.clone()),
            FeatureName::new(name),
            CenteredAabb::from_center_size(pos, ae::Vec2::splat(12.0)),
            PickupFeature::new(ambition_interaction::Pickup::new(id, kind)).with_room_owned_reward(),
            crate::pickup_toss::PickupToss::new(sequence),
            crate::pickups::PickupMagnet::classic(),
        ),
    )
}

/// Spawn the coins a death's fee took (PLAYER-DEATH), where the body was
/// taken: an ordinary currency pickup, named `feature_id` so the fee's owner
/// can find it again, drawn with `art` (a renderer target) or as a coin. Like
/// the coin it never respawns; the fee's owner places it again while it is
/// owed.
pub fn drop_death_parcel(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    parent: &SimId,
    feature_id: &str,
    pos: ae::Vec2,
    amount: i32,
    art: Option<&str>,
) -> bevy::prelude::Entity {
    let parcel = spawn_death_drop(
        commands,
        session_scope,
        parent,
        DROP_SEQUENCE_COIN,
        DropIdentity::Anonymous,
        (
            FeatureSimEntity,
            FeatureId::new(feature_id.to_string()),
            FeatureName::new(format!("{amount} lost coins")),
            CenteredAabb::from_center_size(pos, ae::Vec2::new(28.0, 28.0)),
            PickupFeature::new(ambition_interaction::Pickup::new(
                feature_id.to_string(),
                ambition_interaction::PickupKind::Currency { amount },
            )),
            crate::pickups::ReturnedCoins,
        ),
    );
    if let Some(art) = art {
        commands.entity(parcel).insert(crate::pickups::PickupArt(art.to_string()));
    }
    parcel
}

/// Spawn a collectible health heart at `pos` (a sometimes-drop on enemy defeat),
/// same pickup path as the coin so `collect_ecs_pickups` heals the player on
/// overlap via `BodyHealRequested`.
pub fn drop_health_pickup(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    parent: &SimId,
    id: &str,
    pos: ae::Vec2,
    amount: i32,
) {
    spawn_death_drop(
        commands,
        session_scope,
        parent,
        DROP_SEQUENCE_HEALTH,
        DropIdentity::Anonymous,
        (
            FeatureSimEntity,
            FeatureId::new(format!("heart:{id}")),
            FeatureName::new("Health"),
            CenteredAabb::from_center_size(pos, ae::Vec2::new(12.0, 12.0)),
            PickupFeature::new(ambition_interaction::Pickup::new(
                format!("heart:{id}"),
                ambition_interaction::PickupKind::Health { amount },
            )),
            // Ambition's OWN combat drops keep the loot magnet, and now say so.
            crate::pickups::PickupMagnet::classic(),
        ),
    );
}

/// Spawn a collectible ability pickup at `pos` — a defeated boss's reward. Reuses
/// the standard pickup entity shape so [`super::collect_ecs_pickups`] grants the
/// ability to the player's catalog ([`ambition_items::OwnedItems`]) on overlap.
pub fn drop_ability_pickup(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    parent: &SimId,
    boss_id: &str,
    pos: ae::Vec2,
    ability_id: &str,
    ability_name: &str,
) {
    spawn_death_drop(
        commands,
        session_scope,
        parent,
        DROP_SEQUENCE_ABILITY,
        DropIdentity::Anonymous,
        (
            FeatureSimEntity,
            FeatureId::new(format!("ability_drop:{boss_id}")),
            FeatureName::new(ability_name.to_string()),
            CenteredAabb::from_center_size(pos, ae::Vec2::new(16.0, 16.0)),
            PickupFeature::new(ambition_interaction::Pickup::new(
                format!("ability_drop:{boss_id}"),
                ambition_interaction::PickupKind::Item {
                    item_id: ability_id.to_string(),
                },
            )),
        ),
    );
}

/// Spawn the weapon a defeated body was holding as a `GroundItem` at `pos` — a
/// pirate's gun-sword, a boss's signature gauntlet — so the player can pick it
/// up and wield it through the ordinary item road.
///
/// What the two missing halves cost, stated separately because they fail
/// differently:
///
/// ```text
/// RoomScopedEntity   the roster a room CHANGE retires is
///                    `(With<RoomScopedEntity>, Without<InCustodyOf>)`, so a
///                    session-scoped weapon on the floor is not in it — it
///                    FOLLOWS YOU into the next room, at its old coordinates,
///                    pickup-able there, while everything else that fell in
///                    that fight stays behind
/// SpawnOrigin        `rebuild_dynamic_feature_views` discovers runtime-minted
///                    loot by construction PROVENANCE; a drop that states no
///                    parent is a drop nothing can say where it came from
/// ```
///
/// ⭐ AND IT MINTS AN IDENTITY, alone among the four drops. Measured
/// 2026-09-04: without one this object is invisible to
/// `capture_minted_item_baseline` (`(&SimId, &SpawnOrigin, &GroundItem,
/// &ItemCustody)`), to `capture_custody_baseline` (`(&SimId, &InCustodyOf)`)
/// and to `TransactionBaseline::capture` — so a checkpoint taken while the
/// player holds it has no description of it, and the `SpawnedThisAttempt`
/// sweep a death runs destroys it with nothing able to rebuild it. Every
/// boss's signature gauntlet arrives this way, and the IDENTICAL gauntlet
/// authored as a room placement does carry an identity: the same object was an
/// occurrence or not depending on how it was acquired.
///
/// The id is DERIVED from `(parent, kind)`, exactly as the provenance beside it
/// is — [`SimId::death_drop`] holds why a counter would be wrong here and why
/// the `drop` segment is not decoration.
pub fn drop_held_weapon(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    parent: &SimId,
    pos: ae::Vec2,
    spec: ambition_characters::brain::HeldItemSpec,
    half_extent: ae::Vec2,
    name: &str,
) {
    // ⭐ THE ONLY DROP THAT IS AN OCCURRENCE, and it SAYS SO rather than being
    // the one that happens to carry a `SimId`. Room scope, provenance and
    // attempt state come with it — a weapon that carried an identity and not
    // room scope would FOLLOW YOU into the next room, and one with no
    // provenance is a drop nothing can rebuild. Those two were missing once;
    // now they cannot be.
    spawn_death_drop(
        commands,
        session_scope,
        parent,
        DROP_SEQUENCE_WEAPON,
        DropIdentity::Occurrence(SimId::death_drop(parent, DROP_KIND_WEAPON)),
        (
            ambition_held_items::GroundItem::at_rest(spec, pos, half_extent),
            bevy::prelude::Name::new(name.to_string()),
        ),
    );
}

/// Spawn the item a body throws when no world object stands behind its hand
/// (a scene put the item there, `actor.throw`): a `GroundItem` leaving `pos` at
/// `vel`, released as a throw, so what arms on a throw arms (a bomb's fuse).
///
/// An occurrence named under the thrower (`SimId::spawned(thrower, sequence)`,
/// `sequence` from the thrower's own counter), as an inventory throw's mint
/// is: it rewinds, and it is swept with the room.
#[allow(clippy::too_many_arguments)]
pub fn throw_minted_item(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    thrower: &SimId,
    sequence: u64,
    spec: ambition_characters::brain::HeldItemSpec,
    pos: ae::Vec2,
    vel: ae::Vec2,
    half_extent: ae::Vec2,
) -> bevy::prelude::Entity {
    spawn_death_drop(
        commands,
        session_scope,
        thrower,
        sequence,
        DropIdentity::Occurrence(SimId::spawned(thrower, sequence)),
        (
            ambition_held_items::GroundItem::released(spec, pos, vel, half_extent),
            ambition_held_items::ReleasedAs(ambition_held_items::Release::Throw),
            bevy::prelude::Name::new("Ground item: thrown in a scene"),
        ),
    )
}

/// Spawn what a well left of `parent` ([`crate::wells`]): a `GroundItem` that
/// comes out of `pos` at `vel`. No hand released it.
#[allow(clippy::too_many_arguments)]
pub fn leave_item(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    parent: &SimId,
    number: u64,
    spec: ambition_characters::brain::HeldItemSpec,
    pos: ae::Vec2,
    vel: ae::Vec2,
    half_extent: ae::Vec2,
) -> bevy::prelude::Entity {
    spawn_death_drop(
        commands,
        session_scope,
        parent,
        number,
        DropIdentity::Occurrence(SimId::death_drop(parent, &format!("left_{number}"))),
        (
            ambition_held_items::GroundItem::released(spec, pos, vel, half_extent),
            bevy::prelude::Name::new("Ground item: what a well left"),
        ),
    )
}

/// Spawn the item an authored placement grew again (a palm's coconut) as a
/// `GroundItem` at rest at `pos`.
///
/// It is a runtime mint for the same reason a dropped weapon is: no record
/// authors it, so the occurrence ledger admits it where it lies, and its
/// identity (`SimId::regrown`) is what every durable road keys on. It is at
/// rest where it grew, as the authored item it replaces was, and hangs there
/// `hang_seconds` first when its placement says so (an apple on its tree).
#[allow(clippy::too_many_arguments)]
pub fn grow_ground_item(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    placement: &SimId,
    generation: u64,
    spec: ambition_characters::brain::HeldItemSpec,
    pos: ae::Vec2,
    half_extent: ae::Vec2,
    hang_seconds: Option<f32>,
    name: &str,
) -> bevy::prelude::Entity {
    let grown = spawn_death_drop(
        commands,
        session_scope,
        placement,
        generation,
        DropIdentity::Occurrence(SimId::regrown(placement, generation)),
        (
            ambition_held_items::GroundItem::at_rest(spec, pos, half_extent),
            ambition_held_items::SettledItem::default(),
            bevy::prelude::Name::new(name.to_string()),
        ),
    );
    if let Some(seconds) = hang_seconds {
        commands.entity(grown).insert(ambition_held_items::HangingItem::for_seconds(seconds));
    }
    grown
}

#[cfg(test)]
mod tests;
