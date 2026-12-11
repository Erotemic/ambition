//! Rollback declarations for health effects.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;

pub fn register_rollback_state<R: RollbackRegistrar>(registrar: &mut R) {
    registrar.clear_message_on_rollback::<crate::BodyHitResolved>(
        OWNER,
        "message.body_hit_resolved",
    );

    #[cfg(feature = "causal")]
        registrar.clear_instrument_message_on_rollback::<crate::BodyReactionApplied>(
            OWNER,
            "message.causal_body_reaction_applied",
        );

    const OWNER: &str = env!("CARGO_PKG_NAME");
    // Who wounded a body answers a story's question, so the localizer reads
    // its value: every identity, in order.
    registrar.rollback_component_clone_probed::<crate::wounds::WoundedBy>(
        OWNER,
        "body.wounded_by",
        crate::wounds::wounded_by_probe,
    );
    registrar.clear_message_on_rollback::<crate::WalletShieldSpent>(
        OWNER,
        "message.wallet_shield_spent",
    );
    registrar.clear_message_on_rollback::<crate::healing::BodyHealRequested>(
        OWNER,
        "message.body_heal_requested",
    );
}
