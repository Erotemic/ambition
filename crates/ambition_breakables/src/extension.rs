//! The breakables' extension ports: correlated results for native
//! world-contact consumption (`world.consume_contact`, `world.consume_self`)
//! and the destructible state a script observes. The runtime installs them in
//! its ordered port list, because the host lowers request ports in install
//! order (`install`).

use ambition_extension_host::{ExtensionAppExt, ExtensionOutbox};
use ambition_extension_sdk::{action::ActionStage, phases::BODY_CONTACT};
use ambition_platformer2d_shared_tangle::action_results::publish_action_result;
use ambition_world_port::consumption::{ConsumeContactPort, ConsumeSelfPort, DestructibleStatePort, DestructibleState};
use ambition_world_port::breakables::PogoImpactPort;
use ambition_extension_sdk::phases::BOSS_CONDUCT;
use bevy::prelude::*;

const DOMAIN: &str = "world.consume_contact";

use ambition_platformer2d_shared_tangle::action_results::ActionOutcome as O;

/// `&[..]` of the given outcomes and the refusals both consumptions share: the caller, the object, the
/// exchange and the bag (`crate::consumption`,
/// `inventory::apply`, `ExchangeRefusal`).
macro_rules! with_consumption_refusals { ($($head:expr),* $(,)?) => { &[$($head,)*
    O::refusal("inventory_unavailable", "no item catalog or bag is installed"),
    O::refusal("inventory_history_unavailable", "no bag history is installed"),
    O::refusal("unknown_item", "the exchange names an item the catalog does not hold"),
    O::refusal("invalid_quantity", "a quantity in the exchange is not positive"),
    O::refusal("insufficient_items", "the bag does not hold what the exchange takes"),
    O::refusal("stack_full", "the bag cannot hold what the exchange gives"),
    O::refusal("missing_wallet", "the payer has no wallet"),
    O::refusal("insufficient_funds", "the wallet cannot pay the price"),
    O::refusal("wallet_overflow", "the payout would overflow the wallet"),
    O::refusal("clock_unavailable", "no simulation clock"),
    O::refusal("simulation_held", "the simulation is held"),
    O::refusal("invalid_scope", "the caller is not in a live session"),
    O::refusal("inactive_scope", "the caller's session is not the active one"),
    O::refusal("unscoped_caller", "the caller is in no live room"),
    O::refusal("unidentified_caller", "the caller has no identity"),
    O::refusal("inactive_room", "the caller's room is not live"),
    O::refusal("inactive_body", "the caller's body is not active"),
    O::refusal("room_held", "the caller's room is held"),
    O::refusal("room_pace_unavailable", "the room's pace cannot be read"),
    O::refusal("object_not_destructible", "the object cannot be consumed"),
    O::refusal("object_without_geometry", "the object has no geometry"),
    O::refusal("object_without_identity", "the object has no identity"),
    O::refusal("unscoped_object", "the object is in no live room"),
    O::refusal("object_already_consumed", "the object is already broken"),
    O::refusal("object_impact_limit", "the object accepts no more impacts"),
    O::refusal("object_resource_deposit", "a deposit breaks by damage, not by consumption"),
    O::refusal("object_protected", "the object takes no damage"),
    O::refusal("object_already_recorded", "the ledger already records the object"),
    O::refusal("persistent_dynamic_object_unavailable", "a persistent dynamic object cannot be consumed"),
    O::refusal("occurrence_history_unavailable", "no occurrence ledger is installed"),
    O::refusal("breakable_effects_unavailable", "the breakable effects cannot be written"),
] } }

/// What `world.consume_contact` answers.
const CONTACT_OUTCOMES: &[O] = with_consumption_refusals![
    O::ends("contact_consumed", ActionStage::Applied, "the touched object was consumed; the subject names it"),
    O::refusal("contact_rules_unavailable", "the contact rules cannot be read"),
    O::refusal("contact_unavailable", "the caller has no contacts this tick"),
    O::refusal("contact_outside_budget", "the contact index is past this tick's contacts"),
    O::refusal("stale_contact", "the contact is from another step"),
    O::refusal("motion_refused", "the caller's motion was refused this tick"),
    O::refusal("unsupported_contact_object", "the contact is not with an object block"),
    O::refusal("unowned_contact_geometry", "the contact geometry belongs to no breakable"),
];

/// What `world.consume_self` answers.
const SELF_OUTCOMES: &[O] = with_consumption_refusals![
    O::ends("object_consumed", ActionStage::Applied, "the object consumed itself for the recipient"),
    O::refusal("recipient_not_local", "the recipient is not a live object of the caller's session"),
    O::refusal("invalid_recipient", "the recipient is in another session"),
    O::refusal("recipient_not_a_body", "the recipient has no body"),
];

/// Install contact, consumption and impact requests for destructible objects.
pub fn install(app: &mut App) {
    app.install_extension_request::<PogoImpactPort, _>(BOSS_CONDUCT, "ambition_breakables", lower_impacts);
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, DOMAIN,
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, CONTACT_OUTCOMES);
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, "world.consume_self",
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, SELF_OUTCOMES);
    app.install_extension_submitted_request::<ConsumeSelfPort, _>(ambition_extension_sdk::phases::ACTOR_THINK,
        "ambition_breakables", lower_self);
    app.install_extension_context_observation::<DestructibleStatePort>(ambition_extension_sdk::phases::ACTOR_THINK,
        "ambition_breakables", |world, context| Some(world.get::<crate::BreakableFeature>(context.scope).map(|feature|
            DestructibleState {health: feature.state().health.current, maximum: feature.state().health.max, consumed: feature.broken()})));
    app.install_extension_submitted_request::<ConsumeContactPort, _>(
        BODY_CONTACT, "ambition_breakables", lower);
}

fn lower(world: &mut World) {
    let requests = world.resource_mut::<ExtensionOutbox>().drain::<ConsumeContactPort>(&BODY_CONTACT);
    for submitted in requests {
        let request = submitted.value;
        let dispatch = ambition_platformer2d_shared_tangle::action_results::begin_action_request::<ConsumeContactPort>(
            world, submitted.state_scope, &submitted.entry, &request);
        if !dispatch.execute { continue; }
        let outcome = (|| {
            let catalog = world.get_resource::<ambition_items::ItemCatalog>().ok_or("inventory_unavailable")?;
            let exchange = ambition_platformer2d_items::inventory::resolve(catalog, &request.exchange)?;
            crate::consumption::consume_contact(world, submitted.scope, request.contact, &exchange)
        })();
        let (stage, code, subjects) = match outcome {
            Ok(receipt) => (ActionStage::Applied, "contact_consumed", vec![receipt.object.as_str().to_owned()]),
            Err(code) => (ActionStage::Rejected, code, Vec::new()),
        };
        publish_action_result(world, dispatch.reply.as_ref(), stage, true, code, "", subjects.into_iter().map(ambition_extension_sdk::action::ActionSubject::named).collect());
    }
}


fn lower_self(world: &mut World) {
    let requests = world.resource_mut::<ExtensionOutbox>().drain::<ConsumeSelfPort>(&ambition_extension_sdk::phases::ACTOR_THINK);
    for submitted in requests {
        let dispatch = ambition_platformer2d_shared_tangle::action_results::begin_action_request::<ConsumeSelfPort>(
            world, submitted.state_scope, &submitted.entry, &submitted.value);
        if !dispatch.execute { continue; }
        let outcome = (|| {
            let catalog = world.get_resource::<ambition_items::ItemCatalog>().ok_or("inventory_unavailable")?;
            let exchange = ambition_platformer2d_items::inventory::resolve(catalog, &submitted.value.exchange)?;
            use ambition_platformer2d_shared_tangle::lifecycle::{SessionScopedEntity, resolve_object};
            let session = world.get::<SessionScopedEntity>(submitted.scope).ok_or("invalid_scope")?.0;
            let recipient = resolve_object(world, session, submitted.value.recipient).map_err(|_| "recipient_not_local")?;
            crate::consumption::consume_self(world, submitted.scope, recipient, &exchange)
        })();
        let (stage, code) = match outcome {
            Ok(_) => (ActionStage::Applied, "object_consumed"),
            Err(code) => (ActionStage::Rejected, code),
        };
        publish_action_result(world, dispatch.reply.as_ref(), stage, true, code, "", Vec::new());
    }
}

fn lower_impacts(
    mut outbox: ResMut<ExtensionOutbox>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    surfaces: Query<(Entity, &ambition_combat::components::CenteredAabb, &crate::BreakableFeature)>,
    mut hits: MessageWriter<ambition_combat::events::HitEvent>,
) {
    for submitted in outbox.drain::<PogoImpactPort>(&BOSS_CONDUCT) {
        let Some(room) = rooms.of(submitted.scope) else { continue };
        let impact = submitted.value;
        let center = Vec2::from(impact.at);
        if !center.is_finite() || !impact.radius.is_finite() || impact.radius < 0.0 || impact.damage <= 0 {
            continue;
        }
        for (entity, bounds, feature) in &surfaces {
            if rooms.of(entity) == Some(room) && !feature.broken()
                && crate::StrikeCause::Pogo.applies_to(feature)
                && center.distance_squared(bounds.center) <= impact.radius * impact.radius
            {
                hits.write(ambition_combat::events::HitEvent::pogo_contact(
                    submitted.scope, Some(room), entity, bounds.aabb(), impact.damage,
                ));
            }
        }
    }
}
