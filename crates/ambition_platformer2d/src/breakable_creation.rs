//! Correlated native breakable creation in every body request phase.

use ambition_breakables::creation::{BreakableCreationLimits, RuntimeBreakable};
use ambition_extension_host::{ExtensionOutbox, LowersIn};
use ambition_extension_sdk::action::ActionStage;
use ambition_platformer2d_shared_tangle::action_results::publish_action_result;
use ambition_platformer2d_world::governing_rules::RulesOf;
use ambition_world_port::breakables::*;
use bevy::{ecs::system::SystemState, prelude::*};

/// What `world.create_breakables` answers: every breakable created (one
/// subject each), or the batch refused with its reason in the message.
const OUTCOMES: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] = &[
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("breakables_created", ActionStage::Applied, "every requested breakable was created"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("breakable_creation_refused", "the batch was refused whole; the message says why"),
];

pub(crate) fn install(app: &mut App) {
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, "world.create_breakables",
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, OUTCOMES);
    ambition_extension_host::install_submitted_request_in_body_phases!(app, CreateBreakablesPort,
        "ambition_breakables", lower);
}
type CreationRules = SystemState<RulesOf<'static, 'static, BreakableCreationLimits>>;
fn lower<L: LowersIn>(world: &mut World, mut rules: Local<Option<CreationRules>>) {
    let submitted = world
        .resource_mut::<ExtensionOutbox>()
        .drain::<CreateBreakablesPort>(&L::PHASE);
    if submitted.is_empty() {
        return;
    }
    let rules = rules.get_or_insert_with(|| SystemState::new(world));
    for submitted in submitted {
        let request = submitted.value;
        let dispatch = ambition_platformer2d_shared_tangle::action_results::begin_action_request::<CreateBreakablesPort>(
            world, submitted.state_scope, &submitted.entry, &request);
        if !dispatch.execute {
            continue;
        }
        let limits = rules
            .get(world)
            .ok()
            .and_then(|rules| rules.of(submitted.scope).copied())
            .unwrap_or_default();
        let result = ambition_platformer2d_runtime::object_behaviors::prepare_creation(world, submitted.scope,
            &request.objects.iter().map(|object| object.bindings.as_slice()).collect::<Vec<_>>()).and_then(|bindings| {
            let objects = request.objects.iter().zip(bindings)
                .map(|(object, bindings)| runtime_breakable(object, bindings)).collect::<Vec<_>>();
            ambition_breakables::creation::create_breakables(
                world,
                submitted.scope,
                &objects,
                limits,
            )
        });
        match result {
            Ok(created) => {
                let subjects = created.into_iter().map(|object|
                    ambition_platformer2d_shared_tangle::action_results::object_action_subject(world, object.entity)
                        .expect("a published breakable has a live occurrence")).collect();
                publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Applied, true,
                    "breakables_created", "", subjects);
            }
            Err(message) => {
                publish_action_result(
                    world,
                    dispatch.reply.as_ref(),
                    ActionStage::Rejected,
                    true,
                    "breakable_creation_refused",
                    message,
                    Vec::new(),
                );
            }
        }
    }
}

/// A requested prop's root state (none) and private behavior instances.
pub(crate) type PropInitialization = ambition_platformer2d_construction::runtime::ComposedInitialization<
    (), ambition_platformer2d_runtime::object_behaviors::BehaviorInitialization>;

/// The native breakable `object` asks for, with its prepared bindings.
pub(crate) fn runtime_breakable(object: &BreakableNode,
    bindings: Vec<ambition_platformer2d_runtime::object_behaviors::PreparedBehaviorState>) -> RuntimeBreakable<PropInitialization> {
    use ambition_entity_catalog::placements as native;
    let mut spec = native::BreakableSpec::new(object.health);
    // Keep the requested health for native validation; the authored constructor clamps.
    spec.health_current = object.health;
    spec.health_max = object.health;
    spec.unbreakable = object.unbreakable;
    spec.loose = object.loose.map(|loose| native::LooseSpec {
        mass: loose.mass, bounce: loose.bounce, gravity: loose.gravity, hung: loose.hung, manual_release: loose.manual_release,
    });
    spec.collision = match object.collision {
        BreakableCollision::None => native::BreakableCollisionSpec::None,
        BreakableCollision::Solid => native::BreakableCollisionSpec::Solid,
        BreakableCollision::OneWay => native::BreakableCollisionSpec::OneWayUp,
    };
    spec.trigger = match object.trigger {
        BreakableTrigger::Hit => native::BreakableTriggerSpec::OnHit,
        BreakableTrigger::Stand => native::BreakableTriggerSpec::OnStand,
        BreakableTrigger::Either => native::BreakableTriggerSpec::Either,
    };
    spec.respawn = object.respawn_after.map_or(
        native::HazardRespawn::Never,
        native::HazardRespawn::AfterSeconds,
    );
    spec.look = object.look.clone();
    spec.pogo_refresh = object.pogo_refresh;
    spec.material = object.material.clone().map(native::FractureProfileId);
    spec.fracture_style = object.fracture.map(|style| match style {
        BreakableFracture::Automatic => native::FractureStyle::Automatic,
        BreakableFracture::AuthoredCuts => native::FractureStyle::AuthoredCuts,
        BreakableFracture::AuthoredPresentation => native::FractureStyle::AuthoredPresentation,
        BreakableFracture::ParticlesOnly => native::FractureStyle::ParticlesOnly,
        BreakableFracture::Sever => native::FractureStyle::Sever,
        BreakableFracture::SeverParts => native::FractureStyle::SeverParts,
    });
    spec.fracture_progress = match object.progress {
        BreakableProgress::None => native::FractureProgress::None,
        BreakableProgress::Cracks => native::FractureProgress::Cracks,
        BreakableProgress::Depletion => native::FractureProgress::Depletion,
    };
    spec.reward = reward(object);
    spec.break_banner = object.break_banner;
    RuntimeBreakable {
        key: object.key.clone(),
        label: object.label.clone().unwrap_or_else(|| object.key.clone()),
        aabb: ambition_platformer2d_core::Aabb::new(
            object.at.into(),
            (Vec2::from(object.size) * 0.5).into(),
        ),
        spec,
        initialization: ambition_platformer2d_construction::runtime::ComposedInitialization {
            root: (), owned: bindings,
        },
    }
}

fn reward(object: &BreakableNode) -> ambition_entity_catalog::placements::BreakableReward {
    use ambition_entity_catalog::{PickupKind, placements::{BreakableReward, BreakRewardTrigger}};
    let pickup = match object.reward {
        RewardKind::None => return BreakableReward::None,
        RewardKind::Currency => PickupKind::Currency { amount: object.reward_amount },
        RewardKind::Health => PickupKind::Health { amount: object.reward_amount },
        RewardKind::Item => PickupKind::Item { item_id: object.reward_item.clone().unwrap_or_default() },
    };
    let trigger = match object.reward_trigger {
        BreakableTrigger::Hit => BreakRewardTrigger::Hit,
        BreakableTrigger::Stand => BreakRewardTrigger::Stand,
        BreakableTrigger::Either => BreakRewardTrigger::Either,
    };
    BreakableReward::OnBreak { pickup, trigger }
}
