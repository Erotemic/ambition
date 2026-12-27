//! The held-item domain's extension adapters (fast-iteration I7: a wielded
//! ability as a procedural module).
//!
//! The trigger: for each item id an admitted entry is bound to, one
//! [`WieldedUsePort`] invocation for each body that holds that item, each tick,
//! with the body's resolved control (press, aim), kinematics, gravity frame
//! and mana. The observations: the body's mark, and the first wall along its
//! aim. The costs: arm the shared movement cooldown, pay mana from the body's
//! bank. The requests: move the body (a transit) or set its velocity, play a
//! sound as the body, and show an effect, a burst or a hit mark.
//!
//! ⛔ AN ACTION AND ITS COST ARE ONE ADMISSION. The costs of each invocation
//! are settled before any request of the phase is lowered
//! ([`settle_costs`]); an invocation the body cannot pay for is
//! refused whole, so its lunge, strike and cues do not happen. See the port cards in
//! `ambition_combat_port::wielded` and `ambition_combat_port::motion`.

use ambition_characters::control::ActorControl;
use ambition_combat::held_items::HeldItem;
use ambition_combat_port::{
    AimCast, AimCastPort, AimHit, BodySoundPort, BurstPort, CuePort, EffectPort, EndModuleEntityPort, HitMarkPort,
    LaunchToucherPort, MarkPort, MarkView, ModuleEntityTickPort, MovementCooldownPort, PullBodiesPort, SetMarkPort,
    SetVelocityPort, HangOnRopePort, LetGoOfRopePort,
    SpawnModuleEntityPort, SpendManaPort, TechniqueUse, TechniqueUsePort, WieldedAlternatePort, WieldedUsePort,
    Wielder, AIM_CAST_REACH,
};
/// The composition orders this port's lowering as a carry of the travelled
/// path.
pub use ambition_combat_port::TransitPort;
use ambition_extension_host::{
    AdmittedExtensions, ExtensionAppExt, ExtensionInvocations, ExtensionOutbox, InActorThink, InBodyContact, InBossConduct,
    InModuleEntityTick, InTechniqueExecution, InWieldedUse, LowersIn,
};
use ambition_extension_sdk::phases::{
    ACTOR_THINK, BODY_CONTACT, BOSS_CONDUCT, MODULE_ENTITY_TICK, TECHNIQUE_EXECUTION, WIELDED_USE,
};
use ambition_extension_sdk::Port;
use ambition_platformer2d_core::resources::ActorResources;
use ambition_platformer2d_core::BodyKinematics;
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;

/// Install the trigger port and the request ports in `wielded_use`.
pub fn install(app: &mut App) {
    app.install_extension_trigger::<WieldedUsePort, _>(WIELDED_USE, "ambition_abilities", queue_wielded_uses);
    app.install_extension_trigger::<WieldedAlternatePort, _>(
        WIELDED_USE,
        "ambition_abilities",
        queue_wielded_alternates,
    );
    app.install_extension_observation::<MarkPort>(WIELDED_USE, "ambition_abilities", mark_of);
    app.install_extension_observation::<AimCastPort>(WIELDED_USE, "ambition_abilities", aim_cast_of);
    // The costs, settled before any request is lowered.
    app.install_extension_cost::<MovementCooldownPort>(WIELDED_USE, "ambition_abilities");
    app.install_extension_cost::<SpendManaPort>(WIELDED_USE, "ambition_abilities");
    app.settle_extension_costs(WIELDED_USE, settle_costs::<InWieldedUse>);
    // First of the phase's request ports: the host lowers them in install
    // order, so a `Place::Body` of a later port is the arrival.
    app.install_extension_submitted_request::<TransitPort, _>(WIELDED_USE, "ambition_abilities", lower_transits);
    // The effect adapter writes the room-bound effect message: a composition
    // with the port has it, whether or not a module shows an effect.
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.install_extension_submitted_request::<EffectPort, _>(WIELDED_USE, "ambition_abilities", lower_effects::<InWieldedUse>);
    app.install_extension_submitted_request::<BurstPort, _>(WIELDED_USE, "ambition_abilities", lower_bursts::<InWieldedUse>);
    app.install_extension_submitted_request::<HitMarkPort, _>(WIELDED_USE, "ambition_abilities", lower_hit_marks);
    app.install_extension_submitted_request::<SetVelocityPort, _>(WIELDED_USE, "ambition_abilities", lower_velocities::<InWieldedUse>);
    app.install_extension_submitted_request::<HangOnRopePort, _>(WIELDED_USE, "ambition_abilities", lower_rope_hangs::<InWieldedUse>);
    app.install_extension_submitted_request::<LetGoOfRopePort, _>(WIELDED_USE, "ambition_abilities", lower_rope_releases::<InWieldedUse>);
    app.install_extension_submitted_request::<ambition_combat_port::ReelInItemPort, _>(
        WIELDED_USE,
        "ambition_abilities",
        lower_reel_ins,
    );
    app.install_extension_submitted_request::<SetMarkPort, _>(WIELDED_USE, "ambition_abilities", lower_set_marks);
    app.install_extension_submitted_request::<BodySoundPort, _>(
        WIELDED_USE,
        "ambition_abilities",
        lower_body_sounds::<InWieldedUse>,
    );
    app.install_extension_submitted_request::<SpawnModuleEntityPort, _>(
        WIELDED_USE,
        "ambition_abilities",
        crate::module_entity::lower_module_entity_spawns::<InWieldedUse>,
    );
}

/// Install the module-entity spawn, the effect and the velocity in
/// `technique_execution`: a move's special can put an entity on the stage (a
/// plate), announce it, and set its fighter's motion (a dash); it can place
/// an item and reach what it placed (a mine), see a ledge ahead and whether
/// it stands, show a line (a tether), draw a burst and play a sound, and
/// summon a ride and end it ([`crate::ride`]).
pub fn install_for_technique_execution(app: &mut App) {
    // A technique on a body's control slot, and the mana it costs.
    app.install_extension_trigger::<TechniqueUsePort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        queue_technique_uses.run_if(ambition_extension_host::trigger_is_bound::<TechniqueUsePort>),
    );
    app.install_extension_cost::<SpendManaPort>(TECHNIQUE_EXECUTION, "ambition_abilities");
    app.settle_extension_costs(TECHNIQUE_EXECUTION, settle_costs::<InTechniqueExecution>);
    // A special's line (a Smash tether that swings): the same held rope a
    // wielded grapple hangs on. Registered BEFORE the velocity, because the
    // host lowers a phase's requests in registration order: a line that
    // brought the body to its ledge lets go AND stops it dead, and a let-go
    // after the stop would hand it the swing's speed again.
    app.install_extension_submitted_request::<HangOnRopePort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        lower_rope_hangs::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<LetGoOfRopePort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        lower_rope_releases::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<SetVelocityPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        lower_velocities::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<SpawnModuleEntityPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        crate::module_entity::lower_module_entity_spawns::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<EffectPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        lower_effects::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<ambition_combat_port::SpawnModuleItemPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        crate::module_entity::lower_module_item_spawns,
    );
    app.install_extension_observation::<ambition_combat_port::OwnedEntitiesPort>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        crate::module_entity::owned_entities_of,
    );
    app.install_extension_retirement_request::<ambition_combat_port::EndOwnedEntityPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        crate::module_entity::lower_owned_entity_ends,
    );
    app.install_extension_observation::<ambition_combat_port::LedgeAheadPort>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        ledge_ahead_of,
    );
    app.install_extension_observation::<ambition_combat_port::OnGroundPort>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        on_ground_of,
    );
    app.install_extension_submitted_request::<ambition_combat_port::BodyLinePort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        lower_body_lines,
    );
    app.install_extension_submitted_request::<BurstPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        lower_bursts::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<CuePort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        lower_cues::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<BodySoundPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        lower_body_sounds::<InTechniqueExecution>,
    );
    crate::ride::install_for_technique_execution(app);
    crate::pending_transit::install_for_technique_execution(app);
    crate::observer_slow::install_for_technique_execution(app);
}

/// Install the module-entity trigger port and its ports in
/// `module_entity_tick`: what the entity is (an item's state, its spawner,
/// who touches it), and a sound (a module entity is heard as itself), an
/// effect, a move, a pull, a throw of a toucher, and the end of the entity.
pub fn install_module_entities(app: &mut App) {
    app.init_resource::<crate::module_entity::ModuleEntityTouchers>();
    // An item entity is where its item is before it is ticked.
    app.install_extension_trigger::<ModuleEntityTickPort, _>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        (crate::module_entity::follow_module_items, crate::module_entity::queue_module_entity_ticks).chain(),
    );
    app.install_extension_observation::<ambition_combat_port::ItemStatePort>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        crate::module_entity::item_state_of,
    );
    app.install_extension_observation::<ambition_combat_port::SpawnerBodyPort>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        crate::module_entity::spawner_body_of,
    );
    app.install_extension_observation::<ambition_combat_port::SpawnerFoesPort>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        crate::module_entity::spawner_foes_of,
    );
    app.install_extension_observation::<ambition_combat_port::ToucherCreditsPort>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        crate::module_entity::toucher_credits_of,
    );
    app.install_extension_submitted_request::<ambition_combat_port::MoveModuleEntityPort, _>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        crate::module_entity::lower_module_entity_moves,
    );
    app.install_extension_submitted_request::<EffectPort, _>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        lower_effects::<InModuleEntityTick>,
    );
    app.install_extension_submitted_request::<LaunchToucherPort, _>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        lower_toucher_launches,
    );
    app.install_extension_submitted_request::<BodySoundPort, _>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        lower_body_sounds::<InModuleEntityTick>,
    );
    app.install_extension_submitted_request::<PullBodiesPort, _>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        crate::module_entity::lower_body_pulls,
    );
    app.install_extension_retirement_request::<EndModuleEntityPort, _>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        crate::module_entity::lower_module_entity_ends,
    );
}

/// Install the sound and the effect request ports in `boss_conduct` (a
/// conducted boss is heard as itself, and shows its authored effects).
pub fn install_for_boss_conduct(app: &mut App) {
    app.install_extension_submitted_request::<BodySoundPort, _>(
        BOSS_CONDUCT,
        "ambition_abilities",
        lower_body_sounds::<InBossConduct>,
    );
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.install_extension_submitted_request::<EffectPort, _>(BOSS_CONDUCT, "ambition_abilities", lower_effects::<InBossConduct>);
    app.install_extension_submitted_request::<CuePort, _>(BOSS_CONDUCT, "ambition_abilities", lower_cues::<InBossConduct>);
    app.install_extension_submitted_request::<ambition_combat_port::HeldForcePort, _>(
        BOSS_CONDUCT,
        "ambition_abilities",
        lower_held_forces::<InBossConduct>,
    );
}

/// Lower `ambition.world.held_force`: each body of the requester's live room
/// whose box overlaps the field's box loses the field's `lift` of its own
/// gravity, takes its `force` over its mass, and falls toward its `well`, for
/// this tick, as a change of its velocity.
///
/// The field has no entity or stored lifetime. The request changes
/// `BodyKinematics::vel`, which is rollback state, in this tick.
/// A body whose pose another authority owns is not moved.
pub fn lower_held_forces<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    time: Res<ambition_time::WorldTime>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut bodies: Query<
        (
            Entity,
            &mut BodyKinematics,
            Option<&ResolvedMotionFrame>,
            Option<&ambition_platformer2d_shared_tangle::body::Mass>,
        ),
        Without<ambition_platformer2d_core::PoseOwnedExternally>,
    >,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    use ambition_platformer2d_core::Vec2;
    let shared_dt = time.sim_dt();
    for submitted in outbox.drain::<ambition_combat_port::HeldForcePort>(&L::PHASE) {
        let field = submitted.value;
        let room = live.of(submitted.scope);
        let dt = shared_dt * freeze.scale_in(room);
        let (min, max) = (Vec2::from(field.min), Vec2::from(field.max));
        let area = ambition_platformer2d_core::Aabb::new((min + max) * 0.5, ((max - min) * 0.5).abs());
        let lift = field.lift.clamp(0.0, 1.0);
        let force = Vec2::from(field.force);
        for (body, mut kin, frame, mass) in &mut bodies {
            if live.of(body) != room || !ambition_platformer2d_core::AabbExt::strict_intersects(kin.aabb(), area) {
                continue;
            }
            let gravity = frame.map_or(Vec2::ZERO, |f| f.get().gravity_acceleration());
            let mass = mass.map_or(1.0, |m| m.0).max(0.05);
            // A well is gravity: the same acceleration on any mass.
            let well = field.well.map_or(Vec2::ZERO, |well| Vec2::from(well.acceleration(kin.pos.into())));
            kin.vel += (force / mass + well - gravity * lift) * dt;
        }
    }
}

/// Install the burst and the sound requests in `body_contact`: a contact
/// rule's pop is drawn and heard in the touched body's room.
pub fn install_for_body_contact(app: &mut App) {
    app.install_extension_submitted_request::<BurstPort, _>(BODY_CONTACT, "ambition_abilities", lower_bursts::<InBodyContact>);
    app.install_extension_submitted_request::<CuePort, _>(BODY_CONTACT, "ambition_abilities", lower_cues::<InBodyContact>);
    // A contact rule that drives its body (a kicked shell's slide): the body
    // moves by it on the next tick, as a native writer after integration.
    app.install_extension_submitted_request::<SetVelocityPort, _>(
        BODY_CONTACT,
        "ambition_abilities",
        lower_velocities::<InBodyContact>,
    );
    app.install_extension_submitted_request::<BodySoundPort, _>(
        BODY_CONTACT,
        "ambition_abilities",
        lower_body_sounds::<InBodyContact>,
    );
}

/// Install the velocity request in `actor_think`: a custom brain's hop. The
/// body integrates it this tick. Install the burst there too: a room script's
/// sparks.
pub fn install_for_actor_think(app: &mut App) {
    app.install_extension_submitted_request::<SetVelocityPort, _>(
        ACTOR_THINK,
        "ambition_abilities",
        lower_velocities::<InActorThink>,
    );
    app.install_extension_submitted_request::<BurstPort, _>(ACTOR_THINK, "ambition_abilities", lower_bursts::<InActorThink>);
}

/// The bodies that hold an item an entry of `port` is bound to, in an order
/// a rewind reproduces (the body's simulation identity, then its entity),
/// each with its trigger value and whether it presses Blink.
///
/// A body that cannot act ([`ActionLocks`](ambition_combat::attack_support::ActionLocks))
/// presses nothing. It stays in the list, so its item gets the IDLE calls that
/// end what it holds.
#[allow(clippy::type_complexity)]
fn wielders_bound_to(
    port: &ambition_extension_sdk::PortKey,
    admitted: &AdmittedExtensions,
    driven: &ambition_platformer2d_interaction::DrivenBodies,
    locks: &ambition_combat::attack_support::ActionLocks,
    wielders: &Query<(
        Entity,
        &ActorControl,
        &HeldItem,
        &BodyKinematics,
        &ResolvedMotionFrame,
        Option<&ActorResources>,
        Option<&SimId>,
        Has<ambition_platformer2d_shared_tangle::sim_id::SimIdCounter>,
        Option<&crate::ability_cooldown::AbilityCooldown>,
        Option<&ambition_platformer2d_core::movement::MotionModel>,
    )>,
) -> Vec<(Entity, String, bool, Wielder)> {
    let bound = admitted.0.bound_on(port);
    if bound.is_empty() {
        return Vec::new();
    }
    let driven = driven.entities();
    let mut using: Vec<_> = wielders
        .iter()
        .filter(|(_, _, held, ..)| bound.contains(held.id()))
        .collect();
    using.sort_by(|a, b| {
        (a.6.map(SimId::as_str), a.0.to_bits()).cmp(&(b.6.map(SimId::as_str), b.0.to_bits()))
    });
    using
        .into_iter()
        .map(|(entity, control, held, kin, frame, bank, id, counts, cooldown, model)| {
            let c = control.0;
            let locked = locks.locked(entity);
            let wielder = wielder_of(
                c.melee_pressed() && !c.shield_held() && !locked,
                driven.contains(&entity),
                &c,
                kin,
                frame,
                bank,
                id.is_some() && counts,
                cooldown,
                model,
            );
            (entity, held.id().to_owned(), c.blink_pressed() && !locked, wielder)
        })
        .collect()
}

/// A body's facts as a module reads them, with `pressed` the press the
/// trigger is about.
#[allow(clippy::too_many_arguments)]
fn wielder_of(
    pressed: bool,
    driven: bool,
    control: &ambition_characters::actor::control::ActorControlFrame,
    kin: &BodyKinematics,
    frame: &ResolvedMotionFrame,
    bank: Option<&ActorResources>,
    names_spawns: bool,
    cooldown: Option<&crate::ability_cooldown::AbilityCooldown>,
    model: Option<&ambition_platformer2d_core::movement::MotionModel>,
) -> Wielder {
    let basis = frame.basis();
    let aim = ambition_held_items::ability_aim_local(control, kin.facing);
    Wielder {
        pressed,
        driven,
        position: [kin.pos.x, kin.pos.y],
        size: [kin.size().x, kin.size().y],
        facing: kin.facing,
        frame_side: [basis.side.x, basis.side.y],
        frame_down: [basis.down.x, basis.down.y],
        aim_local: [aim.x, aim.y],
        mana: crate::mana::level(bank).map(|level| level.current),
        names_spawns,
        cooldown_ready: cooldown.is_none_or(|cooldown| cooldown.ready()),
        swept: matches!(model, Some(ambition_platformer2d_core::movement::MotionModel::AxisSwept(_))),
        on_rope: matches!(
            model,
            Some(ambition_platformer2d_core::movement::MotionModel::AxisSwept(axis))
                if axis.state.wire.is_some_and(|wire| wire.held)
        ),
    }
}

/// The technique ids a module entry of `admitted` executes: the selectors of
/// its `technique_use` triggers in the technique execution phase, read from
/// the admission's prepared dispatch. The technique link and
/// [`queue_technique_uses`] read this one relation.
pub fn technique_module_routes(admitted: &ambition_extension_host::Admitted) -> std::collections::BTreeSet<&str> {
    admitted.dispatch().selectors_of(&TECHNIQUE_EXECUTION, &TechniqueUsePort::KEY).collect()
}

/// One invocation for each body whose action scheme carries a technique a
/// module entry executes, for each such technique: IDLE when its slot is not
/// pressed, held or released. Bodies in the order of their `SimId`, as for
/// wielded uses, so two bodies' costs settle in one order on every peer.
///
/// A technique that left the scheme while it was active gets IDLE
/// invocations until its records are initial again. Without them its entry
/// is not called, and what it holds (a pinned row, a held ray) never ends.
///
/// A body that cannot act does not press, hold or let go of a slot. Its entries
/// get the IDLE call, so what one holds (a ray, a choice) ends.
///
/// Whether a technique has a module route is the admission's prepared
/// dispatch, the relation the technique link checked every binding against.
#[allow(clippy::type_complexity)]
pub fn queue_technique_uses(
    admitted: Res<AdmittedExtensions>,
    mut invocations: ResMut<ExtensionInvocations>,
    driven: ambition_platformer2d_interaction::DrivenBodies,
    locks: ambition_combat::attack_support::ActionLocks,
    users: Query<(
        Entity,
        &ActorControl,
        &ambition_characters::action_scheme::ResolvedTechniqueEdges,
        &BodyKinematics,
        &ResolvedMotionFrame,
        Option<&ActorResources>,
        Option<&SimId>,
        Has<ambition_platformer2d_shared_tangle::sim_id::SimIdCounter>,
        Option<&crate::ability_cooldown::AbilityCooldown>,
        Option<&ambition_platformer2d_core::movement::MotionModel>,
        Option<&ambition_extension_host::BodyRecords>,
    )>,
) {
    let dispatch = admitted.0.dispatch();
    if dispatch.selectors_of(&TECHNIQUE_EXECUTION, &TechniqueUsePort::KEY).next().is_none() {
        return;
    }
    let routed = |id: &str| !dispatch.bound_to(&TECHNIQUE_EXECUTION, &TechniqueUsePort::KEY, id).is_empty();
    // Whether an entry `id` starts still holds a record that is not initial.
    let unfinished = |id: &str, records: &ambition_extension_host::BodyRecords| {
        dispatch
            .bound_to(&TECHNIQUE_EXECUTION, &TechniqueUsePort::KEY, id)
            .iter()
            .flat_map(|index| &admitted.0.entries[*index].descriptor.writes)
            .any(|key| records.get(key).is_some_and(|record| *record != admitted.0.schemas[key].schema.initial_record()))
    };
    let driven = driven.entities();
    let mut using: Vec<_> = users
        .iter()
        .filter_map(|user| {
            let (edges, records) = (user.2, user.10);
            let mut uses: Vec<(String, ambition_platformer2d_core::Edge)> =
                edges.0.iter().filter(|(id, _)| routed(id)).cloned().collect();
            if let Some(records) = records {
                uses.extend(
                    dispatch
                        .selectors_of(&TECHNIQUE_EXECUTION, &TechniqueUsePort::KEY)
                        .filter(|id| edges.0.iter().all(|(own, _)| own != id) && unfinished(id, records))
                        .map(|id| (id.to_owned(), ambition_platformer2d_core::Edge::NONE)),
                );
            }
            (!uses.is_empty()).then_some((user, uses))
        })
        .collect();
    using.sort_by(|(a, _), (b, _)| {
        (a.6.map(SimId::as_str), a.0.to_bits()).cmp(&(b.6.map(SimId::as_str), b.0.to_bits()))
    });
    for ((entity, control, _, kin, frame, bank, id, counts, cooldown, model, _), uses) in using {
        let locked = locks.locked(entity);
        for (technique, edge) in uses {
            let edge = if locked { ambition_platformer2d_core::Edge::NONE } else { edge };
            let used = TechniqueUse {
                held: edge.held,
                released: edge.released,
                user: wielder_of(
                    edge.pressed,
                    driven.contains(&entity),
                    &control.0,
                    kin,
                    frame,
                    bank,
                    id.is_some() && counts,
                    cooldown,
                    model,
                ),
            };
            let idle = !used.is_active();
            invocations.trigger::<TechniqueUsePort>(&TECHNIQUE_EXECUTION, technique, entity, None, idle, used);
        }
    }
}

/// One invocation for each body holding a bound item: IDLE when Attack is
/// not pressed.
#[allow(clippy::type_complexity)]
pub fn queue_wielded_uses(
    admitted: Res<AdmittedExtensions>,
    mut invocations: ResMut<ExtensionInvocations>,
    driven: ambition_platformer2d_interaction::DrivenBodies,
    locks: ambition_combat::attack_support::ActionLocks,
    wielders: Query<(
        Entity,
        &ActorControl,
        &HeldItem,
        &BodyKinematics,
        &ResolvedMotionFrame,
        Option<&ActorResources>,
        Option<&SimId>,
        Has<ambition_platformer2d_shared_tangle::sim_id::SimIdCounter>,
        Option<&crate::ability_cooldown::AbilityCooldown>,
        Option<&ambition_platformer2d_core::movement::MotionModel>,
    )>,
) {
    for (entity, item, _, wielder) in wielders_bound_to(&WieldedUsePort::KEY, &admitted, &driven, &locks, &wielders) {
        let idle = !wielder.pressed;
        invocations.trigger::<WieldedUsePort>(&WIELDED_USE, item, entity, None, idle, wielder);
    }
}

/// One invocation for each body holding a bound item: IDLE when Blink is not
/// pressed.
#[allow(clippy::type_complexity)]
pub fn queue_wielded_alternates(
    admitted: Res<AdmittedExtensions>,
    mut invocations: ResMut<ExtensionInvocations>,
    driven: ambition_platformer2d_interaction::DrivenBodies,
    locks: ambition_combat::attack_support::ActionLocks,
    wielders: Query<(
        Entity,
        &ActorControl,
        &HeldItem,
        &BodyKinematics,
        &ResolvedMotionFrame,
        Option<&ActorResources>,
        Option<&SimId>,
        Has<ambition_platformer2d_shared_tangle::sim_id::SimIdCounter>,
        Option<&crate::ability_cooldown::AbilityCooldown>,
        Option<&ambition_platformer2d_core::movement::MotionModel>,
    )>,
) {
    for (entity, item, blinks, wielder) in wielders_bound_to(&WieldedAlternatePort::KEY, &admitted, &driven, &locks, &wielders) {
        let idle = !blinks;
        invocations.trigger::<WieldedAlternatePort>(&WIELDED_USE, item, entity, None, idle, wielder);
    }
}

/// The body's mark, if it is in the live room the body is in now: a mark is
/// a place in one live room.
fn mark_of(world: &World, scope: Entity) -> Option<MarkView> {
    let room = world
        .get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(scope)
        .map(|stamp| stamp.0);
    let mark = world.get::<crate::traversal::mark_recall::PlayerMark>(scope);
    Some(MarkView {
        at: mark.filter(|m| m.room == room).and_then(|m| m.pos).map(|at| [at.x, at.y]),
    })
}

/// The first solid of the body's live room along its aim, within
/// [`AIM_CAST_REACH`], and the first body and loose item the line crosses
/// before it. The aim is the one a native held item reads
/// (`ability_aim_world`), and the walls are the composed walls of the room.
fn aim_cast_of(world: &World, scope: Entity) -> Option<AimCast> {
    let (Some(control), Some(kin), Some(frame)) = (
        world.get::<ActorControl>(scope),
        world.get::<BodyKinematics>(scope),
        world.get::<ResolvedMotionFrame>(scope),
    ) else {
        return Some(AimCast { hit: None, body: None, item: None });
    };
    let dir = ambition_held_items::ability_aim_world(&control.0, kin.facing, frame.down()).normalize_or_zero();
    let room = world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(scope);
    let hit = ambition_platformer2d_world::collision::with_room_in_world(world, room, |room| {
        room.solids().and_then(|walls| {
            ambition_platformer2d_core::cast::raycast_solids_far(&*walls, kin.pos, dir, AIM_CAST_REACH, false)
        })
    })
    .flatten()
    .map(|(distance, at, _normal)| AimHit { at: [at.x, at.y], distance });
    if dir == Vec2::ZERO {
        return Some(AimCast { hit, body: None, item: None });
    }
    let before = hit.map_or(AIM_CAST_REACH, |hit| hit.distance);
    // Which live room an entity is in, by the rule every pairing reads
    // (`LiveRooms::of`): its stamp, its root identity, or the sole live room.
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    let sole = world
        .try_query_filtered::<&LiveRoomInstance, With<RoomInstanceRoot>>()
        .and_then(|mut roots| roots.single(world).ok().copied());
    let room_of = |entity: Entity| {
        world
            .get::<InRoomInstance>(entity)
            .map(|stamp| stamp.0)
            .or_else(|| world.get::<RoomInstanceRoot>(entity).and(world.get::<LiveRoomInstance>(entity).copied()))
            .or(sole)
    };
    let here = room_of(scope);
    let in_room = |entity: Entity| room_of(entity) == here;
    // The nearest crossing; two at one distance are told apart by identity,
    // so every peer names the same one.
    let first = |crossings: &mut dyn Iterator<Item = (Entity, ambition_platformer2d_core::Aabb)>| -> Option<AimHit> {
        crossings
            .filter(|(entity, _)| *entity != scope && in_room(*entity))
            .filter_map(|(entity, aabb)| {
                let (distance, _) = ambition_platformer2d_core::cast::ray_aabb(kin.pos, dir, aabb)?;
                (distance < before).then(|| (distance, world.get::<SimId>(entity).map(|id| id.as_str().to_owned()), entity.to_bits()))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| (&a.1, a.2).cmp(&(&b.1, b.2))))
            .map(|(distance, ..)| {
                let at = kin.pos + dir * distance;
                AimHit { at: [at.x, at.y], distance }
            })
    };
    let body = world
        .try_query_filtered::<(Entity, &BodyKinematics), (
            With<ambition_characters::actor::BodyHealth>,
            Without<ambition_combat::death_rules::OutOfPlay>,
        )>()
        .and_then(|mut bodies| first(&mut bodies.iter(world).map(|(entity, body)| (entity, body.aabb()))));
    let item = world
        .try_query_filtered::<(Entity, &BodyKinematics, &ambition_held_items::ItemCustody), With<ambition_held_items::GroundItem>>()
        .and_then(|mut items| {
            first(&mut items.iter(world).filter(|(_, _, custody)| custody.in_world()).map(|(entity, body, _)| (entity, body.aabb())))
        });
    Some(AimCast { hit, body, item })
}

/// Lower `ambition.items.reel_in`: the loose item whose box holds the point
/// flies back to the body on an arc under its own gravity, arriving in the
/// asked time.
fn lower_reel_ins(
    mut outbox: ResMut<ExtensionOutbox>,
    mut commands: Commands,
    bodies: Query<(&BodyKinematics, &ResolvedMotionFrame), Without<ambition_held_items::GroundItem>>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut items: Query<
        (Entity, &mut BodyKinematics, &ambition_held_items::ItemCustody, Option<&ambition_held_items::ItemBody>, Option<&SimId>),
        With<ambition_held_items::GroundItem>,
    >,
) {
    for submitted in outbox.drain::<ambition_combat_port::ReelInItemPort>(&WIELDED_USE) {
        let reel = submitted.value;
        let Ok((body, frame)) = bodies.get(submitted.scope) else {
            continue;
        };
        let here = rooms.of(submitted.scope);
        let at = Vec2::from(reel.at);
        let caught = items
            .iter()
            .filter(|(entity, item, custody, ..)| {
                custody.in_world()
                    && rooms.of(*entity) == here
                    && { let aabb = item.aabb(); at.cmpge(aabb.min - 1.0).all() && at.cmple(aabb.max + 1.0).all() }
            })
            .min_by(|a, b| {
                a.1.pos.distance(at).total_cmp(&b.1.pos.distance(at))
                    .then_with(|| (a.4.map(SimId::as_str), a.0.to_bits()).cmp(&(b.4.map(SimId::as_str), b.0.to_bits())))
            })
            .map(|(entity, ..)| entity);
        let Some(caught) = caught else {
            continue;
        };
        let Ok((_, mut item, _, response, _)) = items.get_mut(caught) else {
            continue;
        };
        let t = reel.flight_s.max(1.0 / 60.0);
        let gravity = frame.down() * ambition_held_items::GROUND_ITEM_GRAVITY * response.map_or(1.0, |r| r.gravity_scale);
        // `d = v t + g t² / 2`, solved for `v`.
        item.vel = (body.pos - item.pos) / t - gravity * (0.5 * t);
        // A settled item steps from its contact, not its velocity: it flies again.
        commands.entity(caught).remove::<ambition_held_items::SettledItem>();
    }
}

/// The first ledge along `scope`'s facing, or else above it, by the ledge authority's own
/// probe, within the host's reach (`ambition.body.ledge_ahead`).
fn ledge_ahead_of(world: &World, scope: Entity) -> Option<ambition_combat_port::LedgeAhead> {
    use ambition_combat_port::ledge::{LedgeAhead, LedgeSight, LEDGE_LIFT_PX, LEDGE_SAMPLE_PX, LEDGE_SEARCH_REACH};
    let (Some(kin), Some(frame)) = (world.get::<BodyKinematics>(scope), world.get::<ResolvedMotionFrame>(scope)) else {
        return Some(LedgeAhead { ledge: None });
    };
    // Along her facing in her own frame's side axis; the wall she wants faces
    // back at her, a sign in that same axis.
    let reach_dir = frame.basis().to_world(Vec2::new(kin.facing.signum(), 0.0));
    let wall_normal_x = -kin.facing.signum();
    let room = world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(scope);
    // The reach of the body's own ledge rules.
    let reach = match world.get::<ambition_platformer2d_core::movement::MotionModel>(scope) {
        Some(ambition_platformer2d_core::movement::MotionModel::AxisSwept(axis)) => {
            ambition_platformer2d_core::ledge_grab::LedgeReach::of_rules(axis.params.abilities.ledge, kin.material)
        }
        _ => ambition_platformer2d_core::ledge_grab::LedgeReach::of(kin.material),
    };
    let samples = (LEDGE_SEARCH_REACH / LEDGE_SAMPLE_PX) as u32;
    let lifts = (LEDGE_SEARCH_REACH / LEDGE_LIFT_PX) as u32;
    let up = -frame.down();
    let ledge = ambition_platformer2d_world::collision::with_room_in_world(world, room, |room| {
        let solids = room.solids()?;
        let probe = |at: Vec2| {
            ambition_platformer2d_core::ledge_grab::probe_ledge_grab_in_frame(
                at,
                kin.size(),
                wall_normal_x,
                &solids,
                frame.down(),
                reach,
            )
        };
        let sight = |contact: ambition_platformer2d_core::ledge_grab::LedgeContact, distance: f32| LedgeSight {
            anchor: [contact.anchor.x, contact.anchor.y],
            distance,
        };
        // Level with her first, the nearest first; only then above her, the
        // nearest probe point within the reach.
        let level = (0..=samples).find_map(|sample| {
            let distance = sample as f32 * LEDGE_SAMPLE_PX;
            probe(kin.pos + reach_dir * distance).map(|contact| sight(contact, distance))
        });
        level.or_else(|| {
            (0..=samples)
                .flat_map(|sample| (1..=lifts).map(move |lift| (sample as f32 * LEDGE_SAMPLE_PX, lift as f32 * LEDGE_LIFT_PX)))
                .map(|(ahead, lift)| (ahead.hypot(lift), reach_dir * ahead + up * lift))
                .filter(|(distance, _)| *distance <= LEDGE_SEARCH_REACH)
                .filter_map(|(distance, offset)| probe(kin.pos + offset).map(|contact| sight(contact, distance)))
                .min_by(|a, b| a.distance.total_cmp(&b.distance))
        })
    })
    .flatten();
    Some(LedgeAhead { ledge })
}

/// Whether `scope` stands on the ground (`ambition.body.on_ground`).
fn on_ground_of(world: &World, scope: Entity) -> Option<bool> {
    world.get::<ambition_platformer2d_core::BodyGroundState>(scope).map(|ground| ground.on_ground)
}

/// Show or clear each body's line (`ambition.feedback.body_line`).
fn lower_body_lines(mut outbox: ResMut<ExtensionOutbox>, mut commands: Commands) {
    for submitted in outbox.drain::<ambition_combat_port::BodyLinePort>(&TECHNIQUE_EXECUTION) {
        let Ok(mut body) = commands.get_entity(submitted.scope) else {
            continue;
        };
        match submitted.value.anchor {
            Some(anchor) => body.try_insert(ambition_platformer2d_core::BodyLineAnchor(Vec2::from(anchor))),
            None => body.try_remove::<ambition_platformer2d_core::BodyLineAnchor>(),
        };
    }
}

/// Put each body's mark where the module asked, in the live room the body is
/// in, in place of any mark it had.
fn lower_set_marks(
    mut outbox: ResMut<ExtensionOutbox>,
    mut commands: Commands,
    mut bodies: Query<(
        &BodyKinematics,
        Option<&mut crate::traversal::mark_recall::PlayerMark>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>,
) {
    for submitted in outbox.drain::<SetMarkPort>(&WIELDED_USE) {
        let Ok((kin, mark, room)) = bodies.get_mut(submitted.scope) else {
            continue;
        };
        let at = submitted.value.at.resolve([kin.pos.x, kin.pos.y]);
        let dropped = crate::traversal::mark_recall::PlayerMark {
            pos: Some(at.into()),
            room: room.map(|stamp| stamp.0),
        };
        match mark {
            Some(mut existing) => *existing = dropped,
            None => {
                commands.entity(submitted.scope).insert(dropped);
            }
        }
    }
}

/// The bodies a transit moves, and what it needs to move them.
pub type TransitBodies<'w, 's> = Query<
    'w,
    's,
    (
        ambition_platformer2d_core::BodyClusterQueryData,
        &'static mut ambition_platformer2d_core::movement::MotionModel,
        Option<&'static ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    ),
>;

/// Move each body along its line, walls of its own live room permitting, by
/// the discrete-transit authority (ADR 0024): its velocity is kept, and its
/// departure contacts and attachment are reconciled.
pub fn lower_transits(
    mut outbox: ResMut<ExtensionOutbox>,
    world: ambition_platformer2d_world::collision::CollisionWorld,
    mut bodies: TransitBodies,
    // Optional diagnostic Class-B ledger, so a minimal test app still moves.
    mut class_b: Option<ResMut<ambition_platformer2d_shared_tangle::class_b::ClassBRemapLog>>,
) {
    for submitted in outbox.drain::<TransitPort>(&WIELDED_USE) {
        transit(&world, &mut bodies, class_b.as_deref_mut(), submitted.scope, &submitted.value);
    }
}

/// Move `scope` as `transit` asks: the one movement of a transit, now
/// (`wielded_use`) or a tick later (a technique's, [`crate::pending_transit`]).
pub(crate) fn transit(
    world: &ambition_platformer2d_world::collision::CollisionWorld,
    bodies: &mut TransitBodies,
    class_b: Option<&mut ambition_platformer2d_shared_tangle::class_b::ClassBRemapLog>,
    scope: Entity,
    transit: &ambition_combat_port::Transit,
) {
    use ambition_platformer2d_core as ae;
    let Ok((mut cluster_item, mut model, room)) = bodies.get_mut(scope) else {
        return;
    };
    let mut clusters = cluster_item.as_clusters_mut();
    let from = clusters.kinematics.pos;
    let target = match transit.to {
        ambition_combat_port::Destination::To(at) => ae::Vec2::from(at),
        ambition_combat_port::Destination::Along { direction, distance } => {
            let dir = ae::Vec2::from(direction);
            let half = clusters.kinematics.half_extent();
            match world.room(room).and_then(|room| room.solids()).as_ref() {
                Some(w) => ae::movement::blink_target(&**w, from, dir, distance, half),
                // No collision world (a minimal test app): the full distance.
                None => from + dir * distance,
            }
        }
    };
    ae::movement::transit_body(&mut model, &mut clusters, target, ae::movement::TransitVelocity::Keep);
    if let Some(facing) = transit.facing {
        clusters.kinematics.facing = facing;
    }
    // A transit is a scripted teleport, ranked weakest
    // (`docs/concepts/movement-collision.md`): dying in one is a death.
    if let Some(log) = class_b {
        log.record(scope, ambition_platformer2d_shared_tangle::class_b::ClassBRemap::ScriptedTeleport);
    }
}

/// What one invocation asks to pay.
struct Costs {
    scope: Entity,
    entry: std::sync::Arc<str>,
    mana: f32,
    cooldown: Option<f32>,
    /// A term no price may hold: a negative or NaN mana amount (the bank's
    /// own rule, `ActorResources::can_pay`) or a negative or non-finite
    /// cooldown. Checked on each term before the sum, so a bad term cannot
    /// cancel a valid price or reach the stored cooldown.
    invalid: Option<&'static str>,
}

/// Pay each invocation's costs, in the order the host ran the invocations,
/// all of them or none: an invocation with an invalid term, whose cooldown
/// runs, or whose body cannot pay its mana, is refused whole
/// ([`ExtensionOutbox::refuse_invocation`]) before anything is paid or armed.
/// A zero price spends nothing; a zero cooldown arms nothing (the action still
/// waits for a cooldown already running). A negative spend is not a refund.
///
/// ⛔ THE SNAPSHOT IS NOT THE BANK. Two entries bound to one item see one
/// trigger value: the same mana and the same ready cooldown. Each can ask; the
/// bank pays the first, and the second is refused here, before its lunge is
/// lowered. A cooldown armed by an earlier invocation this tick runs for a
/// later one, also when the body had no cooldown component yet.
pub fn settle_costs<P: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut commands: Commands,
    mut bodies: Query<(Option<&mut crate::ability_cooldown::AbilityCooldown>, Option<&mut ActorResources>)>,
) {
    let mut costs: std::collections::BTreeMap<ambition_extension_host::InvocationId, Costs> = Default::default();
    fn of<'a>(
        costs: &'a mut std::collections::BTreeMap<ambition_extension_host::InvocationId, Costs>,
        invocation: ambition_extension_host::InvocationId,
        scope: Entity,
        entry: &std::sync::Arc<str>,
    ) -> &'a mut Costs {
        costs.entry(invocation).or_insert_with(|| Costs { scope, entry: entry.clone(), mana: 0.0, cooldown: None, invalid: None })
    }
    for submitted in outbox.drain::<SpendManaPort>(&P::PHASE) {
        let cost = of(&mut costs, submitted.invocation, submitted.scope, &submitted.entry);
        let amount = submitted.value.amount;
        // Also refuses NaN, which no comparison would.
        if !(amount >= 0.0) {
            cost.invalid.get_or_insert("a mana term is negative or not a number");
        }
        cost.mana += amount;
    }
    for submitted in outbox.drain::<MovementCooldownPort>(&P::PHASE) {
        let cost = of(&mut costs, submitted.invocation, submitted.scope, &submitted.entry);
        let seconds = submitted.value.seconds;
        if !(seconds >= 0.0 && seconds.is_finite()) {
            cost.invalid.get_or_insert("a cooldown is negative or not finite");
            continue;
        }
        cost.cooldown = Some(cost.cooldown.map_or(seconds, |s| s.max(seconds)));
    }
    // The bodies whose cooldown an earlier invocation armed this tick, by
    // inserting the component (a command, not visible to the query yet).
    let mut armed: Vec<Entity> = Vec::new();
    for (invocation, cost) in costs {
        let refuse = |outbox: &mut ExtensionOutbox, why: &str| {
            warn!(
                "extension entry {} asked {:?} to pay for an action: {why}; the action is refused",
                cost.entry, cost.scope
            );
            outbox.refuse_invocation(invocation);
        };
        if let Some(why) = cost.invalid.or((!cost.mana.is_finite()).then_some("its mana price is not finite")) {
            refuse(&mut outbox, why);
            continue;
        }
        let Ok((mut cooldown, bank)) = bodies.get_mut(cost.scope) else {
            refuse(&mut outbox, "the body is gone");
            continue;
        };
        if cost.cooldown.is_some()
            && (armed.contains(&cost.scope) || cooldown.as_ref().is_some_and(|cd| !cd.ready()))
        {
            refuse(&mut outbox, "its movement cooldown runs");
            continue;
        }
        if cost.mana > 0.0 && !crate::mana::spend(bank.map(|b| b.into_inner()), cost.mana) {
            refuse(&mut outbox, "it has not the mana");
            continue;
        }
        if let Some(seconds) = cost.cooldown.filter(|seconds| *seconds > 0.0) {
            crate::ability_cooldown::try_use_ability(&mut cooldown, &mut commands, cost.scope, seconds);
            armed.push(cost.scope);
        }
    }
}

/// Where the body is now: a `Place::Body` request lowered after a transit is
/// at the arrival.
fn resolve_place(
    place: ambition_combat_port::Place,
    body: Option<&BodyKinematics>,
) -> Option<ambition_platformer2d_core::Vec2> {
    match (place, body) {
        (ambition_combat_port::Place::Body, None) => None,
        (place, body) => Some(place.resolve(body.map_or([0.0; 2], |kin| [kin.pos.x, kin.pos.y])).into()),
    }
}

fn lower_effects<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    bodies: Query<(Option<&BodyKinematics>, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
) {
    for submitted in outbox.drain::<EffectPort>(&L::PHASE) {
        let effect = submitted.value;
        let (kin, room) = bodies.get(submitted.scope).unwrap_or((None, None));
        let Some(pos) = resolve_place(effect.at, kin) else {
            warn!("extension entry {} asked for an effect at a body with no position; refused", submitted.entry);
            continue;
        };
        // Drawn in the live room of the body.
        vfx.for_room(room.map(|stamp| stamp.0)).write(ambition_vfx::vfx::VfxMessage::Effect {
            pos,
            fx: ambition_vfx::fx::FxId::new(&effect.fx),
            scale: effect.scale,
            // The port turns clockwise in the world (+Y down); a pose turns
            // counter-clockwise on screen (+Y up).
            pose: ambition_vfx::FxPose { mirror: false, angle: -effect.angle },
        });
    }
}

fn lower_bursts<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    for submitted in outbox.drain::<BurstPort>(&L::PHASE) {
        let burst = submitted.value;
        let Some(kind) = ambition_vfx::vfx::ParticleKind::named(&burst.kind) else {
            warn!("extension entry {} asked for a burst of {:?}; refused", submitted.entry, burst.kind);
            continue;
        };
        // Drawn in the live room of the body, or in the room of a room script.
        vfx.for_room(rooms.of(submitted.scope)).write(
            ambition_vfx::vfx::VfxMessage::Burst {
                pos: Vec2::from(burst.at),
                count: burst.count,
                speed: burst.speed,
                color: burst.color,
                kind,
            },
        );
    }
}

fn lower_cues<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    use ambition_vfx::cue::{CueAt, ParticleCue};
    for submitted in outbox.drain::<CuePort>(&L::PHASE) {
        let asked = submitted.value;
        let Some(cue) = ParticleCue::named(&asked.cue) else {
            warn!("extension entry {} asked for the particle cue {:?}; refused", submitted.entry, asked.cue);
            continue;
        };
        let at = CueAt { size: asked.size, ..CueAt::new(cue, Vec2::from(asked.at)) }
            .toward(Vec2::from(asked.toward))
            .strength(asked.strength);
        vfx.for_room(rooms.of(submitted.scope)).write(ambition_vfx::vfx::VfxMessage::Cue(at));
    }
}

fn lower_hit_marks(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    bodies: Query<(Option<&BodyKinematics>, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
) {
    for submitted in outbox.drain::<HitMarkPort>(&WIELDED_USE) {
        let (kin, room) = bodies.get(submitted.scope).unwrap_or((None, None));
        let Some(pos) = resolve_place(submitted.value.at, kin) else {
            warn!("extension entry {} asked for a hit mark at a body with no position; refused", submitted.entry);
            continue;
        };
        // Drawn in the live room of the body.
        vfx.for_room(room.map(|stamp| stamp.0)).write(ambition_vfx::vfx::VfxMessage::Impact { pos, blow: ambition_vfx::ImpactBlow::PLAIN });
    }
}

/// Lower `ambition.world.launch_toucher`: the named toucher of the entity's
/// tick leaves at the asked velocity, set and not added. A body in the air over
/// a train keeps the train's motion, as in each launch.
fn lower_toucher_launches(
    mut outbox: ResMut<ExtensionOutbox>,
    table: Res<crate::module_entity::ModuleEntityTouchers>,
    mut bodies: Query<&mut BodyKinematics>,
    support: ambition_platformer2d_shared_tangle::frame_env::SupportMotion,
) {
    for submitted in outbox.drain::<LaunchToucherPort>(&MODULE_ENTITY_TICK) {
        let launch = submitted.value;
        let toucher = table
            .0
            .iter()
            .find(|(entity, _)| *entity == submitted.scope)
            .and_then(|(_, touchers)| touchers.get(launch.toucher as usize).copied());
        let Some(toucher) = toucher else {
            warn!(
                "extension entry {} asked toucher {} of {:?} to leave, which is not a toucher of its tick; refused",
                submitted.entry, launch.toucher, submitted.scope
            );
            continue;
        };
        match bodies.get_mut(toucher) {
            Ok(mut kin) => kin.vel = Vec2::from(launch.velocity) + support.in_velocity(toucher),
            Err(_) => warn!("extension entry {} asked {:?} to leave, which has no kinematics; refused", submitted.entry, toucher),
        }
    }
}

fn lower_velocities<L: LowersIn>(mut outbox: ResMut<ExtensionOutbox>, mut bodies: Query<&mut BodyKinematics>) {
    for submitted in outbox.drain::<SetVelocityPort>(&L::PHASE) {
        let Ok(mut kin) = bodies.get_mut(submitted.scope) else {
            warn!("extension entry {} asked to set the velocity of a body with none; refused", submitted.entry);
            continue;
        };
        kin.vel = Vec2::from(submitted.value.velocity);
    }
}

/// Lower `ambition.motion.hang_on_rope`: the body hangs from the anchor on a
/// held rope, from where and how fast it is now. The kernel refuses a body
/// that is not swept and a bite out of the rope's reach.
fn lower_rope_hangs<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut bodies: Query<(&BodyKinematics, &ResolvedMotionFrame, &mut ambition_platformer2d_core::movement::MotionModel)>,
) {
    for submitted in outbox.drain::<HangOnRopePort>(&L::PHASE) {
        let hang = submitted.value;
        let Ok((kin, frame, mut model)) = bodies.get_mut(submitted.scope) else {
            warn!("extension entry {} asked a body with no motion to hang on a rope; refused", submitted.entry);
            continue;
        };
        let rope = ambition_platformer2d_core::GrappleRope {
            max_angle: hang.max_angle,
            swing_accel: hang.swing_accel,
            reel_speed: hang.reel_speed,
            min_length: hang.min_length,
            max_length: hang.max_length,
            release_hop: hang.release_hop,
            winch_speed: hang.winch_speed,
        };
        let anchor = Vec2::from(hang.anchor);
        if !ambition_platformer2d_core::catch_the_grapple(&mut model, kin.pos, kin.vel, frame.get(), anchor, rope) {
            debug!("extension entry {}: the rope from {anchor:?} did not take {:?}", submitted.entry, submitted.scope);
        }
    }
}

/// Lower `ambition.motion.let_go_of_rope`: a body on a held rope leaves with
/// the swing's speed, carried as the world's momentum.
fn lower_rope_releases<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut bodies: Query<(
        &mut BodyKinematics,
        &ResolvedMotionFrame,
        &mut ambition_platformer2d_core::movement::MotionModel,
        Option<&mut ambition_platformer2d_core::BodyFlightState>,
    )>,
) {
    for submitted in outbox.drain::<LetGoOfRopePort>(&L::PHASE) {
        let Ok((mut kin, frame, mut model, flight)) = bodies.get_mut(submitted.scope) else {
            continue;
        };
        let frame = frame.get();
        if let Some(velocity) = ambition_platformer2d_core::let_go_of_the_wire(&mut model, frame) {
            kin.vel = velocity;
            if let Some(mut flight) = flight {
                flight.carried_run = velocity.dot(frame.side());
            }
        }
    }
}

fn lower_body_sounds<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut sfx: ambition_sfx::BodySfxWriter,
    bodies: Query<&BodyKinematics>,
    // A body's sound is heard in its own live room.
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    for submitted in outbox.drain::<BodySoundPort>(&L::PHASE) {
        let sound = submitted.value;
        let Some(pos) = resolve_place(sound.at, bodies.get(submitted.scope).ok()) else {
            warn!("extension entry {} asked for a sound at a body with no position; refused", submitted.entry);
            continue;
        };
        sfx.in_space(ambition_vfx::sfx_space(live.of(submitted.scope))).write_for(
            submitted.scope,
            ambition_sfx::SfxMessage::Play {
                id: ambition_sfx::SfxId::new(&sound.cue),
                emitter: (pos).into(),
            },
        );
    }
}

#[cfg(test)]
mod force_tests;

#[cfg(test)]
mod tests {
    use ambition_combat_port::wielded::PAY_EPSILON;

    /// The port's `can_pay_mana` and the bank's `pay` are one rule: a module
    /// that asked the port is never refused by the bank.
    #[test]
    fn the_ports_mana_rule_is_the_banks() {
        for (level, cost) in [(30.0, 30.0), (29.9999995, 30.0), (29.99, 30.0), (0.0, 0.0), (100.0, 25.0)] {
            let mut bank = crate::mana::bank();
            let spent = 100.0 - level;
            assert!(crate::mana::spend(Some(&mut bank), spent), "set up {level}");
            let port = level + PAY_EPSILON >= cost;
            assert_eq!(crate::mana::spend(Some(&mut bank), cost), port, "level {level}, cost {cost}");
        }
    }

    /// The ledge probe's reference geometry: a block spanning x 100..300,
    /// y 100..300, whose left lip a body centred near x = 86 catches.
    fn ledge_world() -> bevy::prelude::World {
        use ambition_platformer2d_core as ae;
        let mut world = bevy::prelude::World::new();
        let stage = vec![ae::world::Block::solid("ledge", ae::Vec2::new(100.0, 100.0), ae::Vec2::new(200.0, 200.0))];
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            &mut world,
            ae::RoomGeometry(ae::World::new("ledge", ae::Vec2::new(800.0, 600.0), ae::Vec2::ZERO, stage)),
        );
        world
    }

    fn reacher(world: &mut bevy::prelude::World, at: bevy::prelude::Vec2, facing: f32) -> bevy::prelude::Entity {
        world
            .spawn((
                super::BodyKinematics { pos: at, canonical_size: bevy::prelude::Vec2::new(28.0, 46.0), facing, ..Default::default() },
                super::ResolvedMotionFrame::default(),
            ))
            .id()
    }

    /// The first ledge ahead is the authority's anchor at the distance of the
    /// probe that found it; at the anchor it is distance zero; facing away,
    /// or with no frame, there is none.
    #[test]
    fn a_body_sees_the_first_ledge_ahead_and_whether_it_hangs_there() {
        use bevy::prelude::Vec2;
        let mut world = ledge_world();
        let toward = reacher(&mut world, Vec2::new(26.0, 110.0), 1.0);
        let ledge = super::ledge_ahead_of(&world, toward).unwrap().ledge.expect("a lip 60 px ahead was not seen");
        assert!((ledge.anchor[0] - 87.0).abs() < 6.0, "the anchor is not the lip: {ledge:?}");
        assert!(ledge.distance > 0.0 && ledge.distance <= 64.0 && ledge.distance % 16.0 == 0.0, "{ledge:?}");
        let hanging = reacher(&mut world, Vec2::from(ledge.anchor), 1.0);
        let here = super::ledge_ahead_of(&world, hanging).unwrap().ledge.expect("the anchor sees no ledge");
        assert_eq!(here.distance, 0.0, "a body at the anchor is not caught where it is");
        let away = reacher(&mut world, Vec2::new(26.0, 110.0), -1.0);
        assert_eq!(super::ledge_ahead_of(&world, away).unwrap().ledge, None, "a ledge behind it was seen");
        world.entity_mut(toward).remove::<super::ResolvedMotionFrame>();
        assert_eq!(super::ledge_ahead_of(&world, toward).unwrap().ledge, None, "a body with no frame saw a ledge");
    }

    /// Whether a body stands is its ground state; a body with none has no
    /// answer.
    #[test]
    fn a_body_reads_whether_it_stands() {
        let mut world = bevy::prelude::World::new();
        let standing = world.spawn(ambition_platformer2d_core::BodyGroundState { on_ground: true, ..Default::default() }).id();
        let falling = world.spawn(ambition_platformer2d_core::BodyGroundState::default()).id();
        let nothing = world.spawn_empty().id();
        assert_eq!(
            [standing, falling, nothing].map(|body| super::on_ground_of(&world, body)),
            [Some(true), Some(false), None]
        );
    }
}
