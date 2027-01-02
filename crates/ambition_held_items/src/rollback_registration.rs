//! Rollback declarations for state owned by this crate.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;
const OWNER: &str = env!("CARGO_PKG_NAME");

/// Register this domain's rollback state.
pub fn register_rollback_state<R: RollbackRegistrar>(registrar: &mut R) {
    registrar.declare_rollback_derived_component::<ambition_platformer2d_core::BodyInStorage>(
        OWNER, "derived.item_body_presence", "world presence derived from item custody before spatial queries",
    );
    registrar.declare_rollback_derived_component::<crate::ItemBody>(
        OWNER,
        "derived.item_body",
        "item capability properties installed before the item's physics step",
    );
    registrar.rollback_component_clone_probed::<crate::LooseProp>(OWNER, "item.loose_prop", |prop| {
        let crate::LooseProp { hung, manual_release, launch, mass, response } = prop;
        let crate::ItemBody { gravity_scale, bounce, slide, rest_speed } = response;
        ambition_platformer2d_core::snapshot::PortableHasher::of(&(
            hung, manual_release, launch.map(|v| v.to_array().map(f32::to_bits)),
            mass.to_bits(), gravity_scale.to_bits(), bounce.to_bits(), slide.to_bits(), rest_speed.to_bits(),
        ))
    });
    registrar.require_rollback::<crate::SupportedCarry>(OWNER, "entity:supported_carry");
    registrar.rollback_component_clone_entity_ref::<crate::SupportedCarry>(
        OWNER, "item.supported_carry", |carry| carry.supporter,
    );
    registrar.rollback_map_entities::<crate::SupportedCarry>(OWNER, "map.supported_carry");
    registrar.require_rollback::<crate::HeldMaterialBasis>(OWNER, "entity:held_material_basis");
    registrar.rollback_component_canonical::<crate::HeldMaterialBasis>(OWNER, "item.held_material_basis");
    registrar.require_rollback::<crate::GroundItem>(OWNER, "entity:ground_item");
    registrar.require_rollback::<crate::SettledItem>(OWNER, "entity:settled_item");
    registrar.require_rollback::<crate::HangingItem>(OWNER, "entity:hanging_item");
    registrar
        .rollback_component_clone::<crate::GroundItem>(OWNER, "item.ground_item");
    registrar.declare_rollback_derived_component::<ambition_platformer2d_shared_tangle::lifecycle::CustodyProjectedByOwner>(
        OWNER,
        "derived.custody_projected_by_owner",
        "required by the ground item, so it is present exactly when that row is",
    );
    registrar.rollback_component_clone::<crate::ErrandPickupOnly>(OWNER, "item.errand_pickup_only");
    registrar.rollback_component_clone::<crate::ErrandOnlyWherePlaced>(OWNER, "item.errand_only_where_placed");
    // ⭐ SLEEP IS SIMULATION STATE, and this one is presence/absence rather than
    // a value. `ground_item_physics` skips a settled object entirely, so a
    // rewind past the frame an object landed must also un-settle it — otherwise
    // the replay steps a resting item on one peer and not the other, and the
    // divergence is silent until the positions have drifted apart.
    //
    // ⭐⭐ PROBED, NOT PRESENCE-ONLY, since it stopped being a marker. It carries
    // `impact_speed` now — the speed the step that settled it was travelling —
    // and the Smash bomb detonates on that value. A presence probe satisfies the
    // coverage test while seeing NOTHING of it, so a rewind that restored the
    // component with a stale speed would be invisible: the item is settled on
    // both peers and the bomb goes off on one. `rollback_exit_oracle` is what
    // said so, on the run after the field was added.
    // ⛔⛔ IT DECIDES WHETHER AN OBJECT IN THE WORLD IS GOING TO EXPLODE, and it
    // lives on a `GroundItem`, which is already an anchor. A rewind that lost it
    // disarms a live bomb; a rewind that restored it onto a caught bomb re-arms
    // one in a hand. It replaced a velocity heuristic that WAS rollback state by
    // accident (`GroundItem` carries `vel`), so this is the same coverage moved
    // to the fact that actually decides.
    registrar.rollback_component_clone_probed::<crate::ReleasedAs>(
        OWNER,
        "item.released_as",
        |released| match released.0 {
            crate::Release::Throw => 1,
            crate::Release::Drop => 2,
        },
    );
    registrar.rollback_component_clone_probed::<crate::SettledItem>(
        OWNER,
        "item.settled_item",
        |settled| settled.impact_speed.to_bits() as u64,
    );
    // When a hanging apple drops is simulation state: a rewind that lost the
    // countdown drops it on one peer and keeps it on the tree on the other.
    registrar.rollback_component_clone_probed::<crate::HangingItem>(
        OWNER,
        "item.hanging_item",
        |hanging| (u64::from(hanging.seconds_left.to_bits()) << 32) | u64::from(hanging.seconds.to_bits()),
    );
    // CUSTODY IS SIMULATION STATE, not a cache. It decides on every later
    // frame whether the item is drawn, stepped by `ground_item_physics`, and
    // grabbable — so a rewind that restored the wrong value leaves the same axe
    // both in a hand and on the floor, or makes a carried axe fall out of it.
    // It replaced a despawn/spawn pair, which GGRS reproduced through the
    // entity anchor; the state that took over the same job owes the same
    // coverage.
    //
    // `_entity_set` rather than `_entity_ref`: `InWorld` names no body at all,
    // so the handle is a zero-or-one set. The probe therefore measures WHICH
    // body is holding it through that body's stable identity — a restore that
    // hands the item to the wrong holder changes this census and would not
    // change a presence count.
    registrar.rollback_component_clone_entity_set::<crate::ItemCustody>(
        OWNER,
        "item.item_custody",
        |custody| match custody {
            crate::ItemCustody::InWorld => Vec::new(),
            crate::ItemCustody::Held { holder } => {
                vec![*holder]
            }
        },
    );
    registrar.rollback_map_entities::<crate::ItemCustody>(OWNER, "map.item_custody");
    registrar.declare_rollback_derived_component::<ambition_platformer2d_shared_tangle::lifecycle::CustodyRestoredOnLoad>(
        OWNER,
        "derived.custody_restored_on_load",
        "required by `ItemCustody`: present exactly where it is, and inserted again with it",
    );

}
