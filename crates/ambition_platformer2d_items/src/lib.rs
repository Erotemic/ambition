//! Item adapters that compose actor simulation with item capabilities.
//! Item catalog and inventory definitions belong to `ambition_items`;
//! physical collectible state belongs to `ambition_world_items`, and
//! pressed pickup belongs to `ambition_held_items`.

pub mod conditions;
mod item_commands;
pub mod costumes;
pub mod goods;
pub mod match_spawn;
pub mod committed_bag;
pub mod narrative;
pub mod persist;
pub mod pickup;
pub mod starting_bag;
pub mod unlocks;
pub mod wells;
/// `wallet.can_afford` — the purse's own published question.
pub mod wallet_conditions;

/// Register the item horizon state for rollback.
pub fn register_rollback_state<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R,
) {
    pickup::minted_horizon::register_checkpoint_rollback_state(registrar);
    rollback_registration::register_rollback_state(registrar);
}

pub mod bundles;
pub mod chests;
pub mod encounter_rewards;
pub mod loot;
pub mod pickups;
mod taken;
pub mod pickup_toss;
pub mod view_rows;
pub mod regrowth;

pub mod construction;

mod rollback_registration;

pub mod inventory;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct PickupsDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for PickupsDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// The next session's file is its baseline, so a retraction there must
    /// take back none of this session's pickups, grants or bag moves. What a
    /// restore will put back is pinned when it is accepted.
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session
            .reset_with_each_session::<costumes::ParticipantCostumes>()
            .reset_with_each_session::<pickups::ConsumedSinceCheckpoint>()
            .reset_with_each_session::<pickup::minted_horizon::RewardGrantsSinceCheckpoint>()
            .reset_with_each_session::<pickup::minted_horizon::BagChangesSinceCheckpoint>()
            .pin_on_restore(pickup::restore_pin::pin_item_restore_inputs);
    }
}
