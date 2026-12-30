//! Combat-phase schedule plugin.
//!
//! EFFECTS-stage brain-action consumers (enemy melee/ranged spawns, boss
//! special-attack spawns), projectile + hitbox + feature-hit resolution,
//! the cut-rope boss-arena tick, and mount/rider link bookkeeping all run
//! here in `Platformer2dSimulationPhase::Combat`.
//!
//! Extracted from `app/plugins.rs` so the top-level
//! simulation orchestration reads as a list of named domain plugins rather
//! than one monolithic scheduler.

use bevy::prelude::*;

use ambition_combat::technique::{
    check_hydrates, InstalledTechniques, NestedReferences, TechniqueDelivery, TechniqueOffer,
    TechniqueParams,
};
use ambition_platformer2d_shared_tangle::schedule::CombatSet;
use ambition_platformer2d_shared_tangle::schedule::GameplayGated;
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;

/// Schedules the `Platformer2dSimulationPhase::Combat` system chain.
pub struct CombatSchedulePlugin;

/// Run condition of a technique handler that answers presses alone: an action
/// message waits. It peeks the channel and takes nothing (see
/// `ambition_platformer2d_core::a_message_waits`).
fn a_technique_is_pressed(
    messages: Option<Res<bevy::ecs::message::Messages<ambition_characters::brain::ActorActionMessage>>>,
) -> bool {
    messages.is_some_and(|messages| !messages.is_empty())
}

/// Install a technique handler AND declare the key it answers, in one statement.
///
/// ⛔⛔ **THE TWO CANNOT BE SEPARATED, AND THAT IS THE WHOLE POINT.** Before
/// this, "which techniques does this build install" existed only as a set of
/// `add_systems` calls in this file and a matching set of `pub const` keys in
/// `ambition_characters`, with nothing joining them. So a misspelled authored
/// key — `smash.teleprot` — matched no handler's `key.as_str() != KEY` arm, fell
/// out of every consumer, and surfaced as a `warn!` in the middle of a fight on
/// a move that plays and does nothing. `ParamSchemaRegistry` was supposed to
/// catch it and had ZERO production callers; `ambition_demo_smash`'s own source
/// says so.
///
/// ⭐ A DECLARATION MADE HERE IS EVIDENCE. It is written by the composition that
/// adds the system, so "declared" means "something installed answers this",
/// which is the property a metadata registry can never have.
///
/// ⚠ IT PANICS ON A CONFLICT, deliberately, and at build time. Two capabilities
/// claiming one key is a composition error an author cannot repair from content,
/// and the alternative — the old registry's silent replacement — makes the FIRST
/// capability's parameter contract quietly stop being checked.
pub fn install_technique<M>(
    app: &mut App,
    key: &str,
    offer: TechniqueOffer,
    systems: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
) {
    install_techniques(app, &[(key, offer)], systems);
}

/// The same statement for a handler that answers SEVERAL keys.
///
/// ⛔⛔ **ONE SYSTEM, FOUR KEYS IS A REAL SHAPE, and the singular form could not
/// express it.** `ambition_demo_smash`'s capture handler matches
/// `CAPTURE_ATTEMPT | CAPTURE_CARRY | CAPTURE_PUMMEL | CAPTURE_THROW` in one
/// `match` — they share a translation, so splitting them into four systems to
/// satisfy the API would be the API deciding the mechanic's shape. Declaring
/// three of them through a separate "declare only" call would break the
/// invariant this whole seam exists for: a declaration is evidence precisely
/// because the statement that writes it is the statement that adds the handler.
///
/// ⇒ So the PLURAL is the primitive and [`install_technique`] delegates to it.
/// Every key here is answered by the systems in the same call, and a conflict on
/// any one of them still panics at build time.
pub fn install_techniques<M>(
    app: &mut App,
    offers: &[(&str, TechniqueOffer)],
    systems: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
) {
    assert!(
        !offers.is_empty(),
        "install_techniques with no keys adds a handler nothing can reach: the \
         declaration IS the evidence that something answers a key, so a handler \
         that declares none is exactly the silent-miss this seam removes"
    );
    let sim = app.sim_schedule();
    app.add_systems(sim, systems);
    let mut support = app
        .world_mut()
        .get_resource_or_insert_with(InstalledTechniques::default);
    for (key, offer) in offers {
        if let Err(conflict) = support.0.declare(*key, offer.clone()) {
            panic!("{conflict}");
        }
    }
}

/// Add a module that answers a fighter's special `key` AND declare the key, in
/// one statement: the statement that adds what answers a key is the one that
/// declares it, as for [`install_techniques`].
///
/// The module must answer `key` on each road the offer's delivery names: an
/// entry on `ambition.combat.move_effect` for a press (`Action`), on
/// `ambition.combat.struck` for an on-hit effect (`OnHit`), both for `Either`.
/// A module that does not answer the key is a composition error and panics at
/// build time. A composition with no extension host admits no
/// module, so it declares nothing and the move's effect is refused at
/// admission, by name, like any key nothing answers.
pub fn install_module_technique(
    app: &mut App,
    key: &str,
    offer: TechniqueOffer,
    module: ambition_extension_sdk::ModuleDescriptor,
) {
    use ambition_extension_host::ExtensionAppExt as _;
    use ambition_extension_sdk::Port as _;
    let press = ambition_combat::extension::special::MoveEffectPort::KEY;
    let strike = ambition_combat::extension::reaction::StruckPort::KEY;
    let roads: &[_] = match offer.delivery {
        TechniqueDelivery::Action => &[press],
        TechniqueDelivery::OnHit => &[strike],
        TechniqueDelivery::Either => &[press, strike],
    };
    for road in roads {
        let answers =
            module.entries.iter().any(|entry| entry.trigger.port == *road && entry.trigger.selector.as_ref() == key);
        assert!(answers, "module {:?} has no entry on `{road}` for `{key}`", module.key);
    }
    if !app.has_extension_host() {
        return;
    }
    app.add_extension_module(module);
    let mut support = app.world_mut().get_resource_or_insert_with(InstalledTechniques::default);
    if let Err(conflict) = support.0.declare(key, offer) {
        panic!("{conflict}");
    }
}

/// Drive the character preparation barrier with THIS composition's support table.
///
/// ⛔⛔ **THE COMPOSITION OWNS THE FACT AND HANDS IT OVER.** `InstalledTechniques`
/// records which native handlers the selected application composition installed
/// — composition state, not a property of a character definition. The admission
/// check runs at the character preparation barrier, which lives in
/// `ambition_characters` and cannot depend on this crate; the answer is NOT to
/// push the resource down the graph (it briefly was, and GPT review #9 correctly
/// called that dependency convenience wearing ownership's clothes) but to pass
/// the plain `TechniqueSupport` value in from here.
///
/// ⚠ THE TABLE IS CLONED, once, at the barrier. `close_preparation_barrier_admitting`
/// needs `&mut World` and the table lives in that world; a startup-time clone of
/// a `BTreeMap` of offers is the cheap way to say "this value, as an argument"
/// rather than threading a borrow through an exclusive-world call.
fn close_preparation_barrier_with_installed_techniques(world: &mut bevy::ecs::world::World) {
    // The modules answer techniques too, so they are admitted first. A runner
    // did it in `finish`; an app that is driven by hand did not.
    if world.contains_resource::<ambition_extension_host::ExtensionOutbox>() {
        ambition_extension_host::admit_world(world);
    }
    let Some(support) = ambition_combat::technique::technique_support(world) else {
        // Nothing installed anything: `ambition_characters`' own backstop folds
        // the cast unchecked, which is the right answer when there is no
        // admission authority to check against.
        return;
    };
    ambition_characters::prepared::close_preparation_barrier_admitting(world, &support);
}

impl Plugin for CombatSchedulePlugin {
    fn build(&self, app: &mut App) {
    app.init_resource::<ambition_sprite_sheet::SpriteContent>();
    let sprite_content = app.world().resource::<ambition_sprite_sheet::SpriteContent>().clone();
        // ⭐ BEFORE the unchecked backstop, explicitly. `CharacterPreparationPlugin`
        // guards its fold with a `finalized` flag so whichever trigger fires
        // first wins and the other is a no-op — which makes the ORDER the whole
        // guarantee. An implicit plugin-registration order deciding whether the
        // admission check runs at all is exactly the kind of silent bypass this
        // packet exists to remove, so the edge is written down.
        // ⛔⛔ AND THE UNCHECKED BACKSTOP STANDS DOWN, declared HERE because
        // this is the composition that owes the closer added two lines below.
        // Without it the backstop wins in every app that reaches `App::run`:
        // Bevy's runner does `finish()` before the first `update()`, and
        // `PreStartup` lives inside that update. The order is not a race — the
        // unchecked road always won it in production, and every guard agreed
        // because they all drive `update()` by hand, which never runs `finish`.
        ambition_characters::prepared::checks_authored_effects_at_the_barrier(app);
        app.add_systems(
            bevy::app::PreStartup,
            // ⭐ AGAINST THE PUBLISHED SET, not the other crate's private
            // function path. The edge is the same guarantee; the spelling was a
            // foreign ordering, which the ratchet counted and was right to.
            close_preparation_barrier_with_installed_techniques
                .before(ambition_characters::prepared::PreparationBarrier),
        );
        let sim = app.sim_schedule();
        // Open, content-owned projectile art registry. Init the empty catalog so
        // the projectile stepper's detonation-FX lookup always has a resource to
        // read; a game's content crate registers each named look into it. The
        // renderer inits it independently for its own art resolution.
        app.init_resource::<ambition_projectiles::ProjectileVisualCatalog>();
        // Open, content-owned motion-technique registry (qcf / hcf / …). Init the
        // empty catalog so the player fire system's gesture lookup always has a
        // resource to read; a game's content crate registers each named gesture.
        app.init_resource::<ambition_projectiles::MotionTechniqueCatalog>();
        app.init_resource::<ambition_platformer2d_core::sim_random::MatchRandomContext>();
        // App-local bridge from combat to sprite metadata. Every strike resolves
        // against the same CharacterCatalog resource as spawning and rendering;
        // separate Apps may compose different provider sets safely.
        //
        // The resolver CARRIES the provider-authored sheets (U1 stage C). Combat
        // may not name that type — its own module doc says the query shape is
        // combat's and the metadata is not — and this crate links both, so this
        // is the seam where the two meet. `refresh_authored_volume_resolver`
        // below keeps the captured copy current.
        app.init_resource::<ambition_sprite_sheet::character::sheets::AuthoredSheets>();
        app.insert_resource(authored_volume_resolver_for(&sprite_content, &Default::default()));
        app.add_systems(
            bevy::app::Update,
            refresh_authored_volume_resolver.run_if(
                bevy::ecs::schedule::common_conditions::resource_changed::<
                    ambition_sprite_sheet::character::sheets::AuthoredSheets,
                >.or_eager(bevy::ecs::schedule::common_conditions::resource_changed::<ambition_sprite_sheet::SpriteContent>),
            ),
        );
        // Simulation construction channels are separate from visual effects.
        app.add_message::<ambition_characters::summon::SummonRequest>();
        app.add_message::<ambition_combat::damage_box::DamageBoxRequest>();
        app.add_message::<ambition_combat::loot::DefeatSpoils>();
        app.add_message::<ambition_combat::moveset::MoveEventMessage>();
        // One authoritative resolved body-contact fact. The shared hitbox resolver
        // writes it; move confirms and authored on-hit techniques both consume it
        // instead of independently deciding whether the strike connected.
        app.add_message::<ambition_combat::hitbox::LandedBodyHit>();
        app.add_message::<ambition_combat::on_hit::OnHitEffectMessage>();
        // A BODY REACHING ZERO SAYS SO, WHETHER OR NOT A RULESET IS LISTENING.
        // `apply_player_hit_events` and `apply_actor_hit` both write `BodyKnockedOut`, so the
        // message has to exist wherever they run — not wherever the STOCKS rules happen to be
        // installed. A writer whose message is registered by a different plugin is a composition
        // that works until somebody composes differently.
        app.add_message::<ambition_combat::stocks::BodyKnockedOut>();
        app.add_message::<ambition_combat::RangedFireRefused>();
        // The programmatic actor-spawn road (scenario tests, RL/agent scene
        // setup), built through construction; this composition supplies only
        // the schedule, beside the in-gameplay spawners.
        crate::staged_actors::install(app, sim);
        // Not gated: a body can restart while gameplay is paused.
        app.add_observer(ambition_combat::attack_support::clear_ranged_refire_on_restart);
        app.add_observer(ambition_combat::moveset::end_moves_on_restart);
        app.add_systems(
            sim,
            (
                // Melee is ONE path: a `"attack"`-verb moveset move (triggered by
                // `trigger_moveset_moves`, advanced by `advance_move_playback`,
                // projected back to `BodyMelee` for the read-model). No flat player
                // or actor melee driver survives. What's left on `BodyMelee` is the
                // legacy melee-recovery floor, decremented here every frame. The
                // ranged refire floor (`RangedRefire`, I3) is its own owner and
                // ticks beside it (a ranged body freezes after one shot without it).
                ambition_combat::attack_support::tick_body_melee_cooldowns.in_set(GameplayGated),
                ambition_combat::attack_support::tick_ranged_refire.in_set(GameplayGated),
                // ── Moveset runtime FIRST: produce this frame's action messages ──
                //
                // The move runtime (trigger → advance → dispatch) runs BEFORE the
                // EFFECTS-stage consumers below so a `MoveEventKind::Ranged` /
                // `Effect{key}` fired by a move this frame is consumed THIS frame.
                // The old order put the consumers first, which made every
                // moveset-fired shot cross a frame boundary as an in-flight
                // message — state GGRS clears on `LoadWorld`, so a rollback
                // window landing on the boundary silently swallowed the shot
                // (Phase-5 exit-oracle finding: the striker's `shoot` move fired
                // in the live pass and not in resimulation). Same-frame
                // consumption is the rollback doctrine (deep review §2.2).
                //
                // Data-driven move TRIGGER: a body carrying an `ActorMoveset` repertoire whose
                // control frame presses a verb edge starts the matching move (inserts
                // `MovePlayback`).
                (
                    // ⛔ FIRST IN THE COMBAT PHASE, so a body that left play on
                    // any road last tick has no move before this tick's trigger
                    // or playback can touch it. See
                    // `end_moves_for_bodies_out_of_play` for why it is an
                    // invariant re-established here rather than a line in each
                    // death road.
                    ambition_combat::moveset::end_moves_for_bodies_out_of_play,
                    // ACT1 step 3: the landing this tick's step observed is
                    // settled BEFORE any start is admitted. An aerial that
                    // touched down owes its lag and is over, so its cancel
                    // window cannot admit a replacement on the landing tick
                    // ahead of the lag; the trigger then reads the lag as a
                    // lock. Also before the advance below, so a landed move
                    // opens no further window.
                    ambition_combat::moveset::resolve_aerial_landings,
                    // AFTER the landing that charges it, so a body that landed
                    // and left the ground in the same frame is charged and then
                    // released rather than released and then charged — which
                    // would leave it paying lag in mid-air, the one state the
                    // rule exists to prevent.
                    ambition_combat::moveset::edge_cancel_landing_recovery,
                    // And a use whose drawn weapon left the hand ends here,
                    // before its shot can be emitted by the advance (ACT1).
                    ambition_combat::held_items::interrupt_shots_whose_brandish_is_gone,
                    ambition_combat::moveset::resolve_attack_gestures,
                    // Input leniency sits BETWEEN interpretation and the action
                    // authority, and only there: it decays the body's combat
                    // verb windows, arms them from this tick's resolved edges,
                    // and re-proposes an unspent press. The trigger below is the
                    // one seam that can accept — and therefore spend — one.
                    ambition_combat::moveset::buffer_combat_action_presses,
                    ambition_combat::moveset::trigger_moveset_moves
                        .in_set(ambition_combat::moveset::MoveStep::Started),
                    ambition_combat::extension::intent::settle_ordered_moves,
                )
                    .chain()
                    .in_set(GameplayGated),
                // A boss's strikes start through its own trigger, after this
                // one (`ambition_boss_encounter::ecs::trigger_boss_attack_moves`,
                // installed by the boss plugin).
            )
                .chain()
                .in_set(CombatSet::Trigger),
        );
        app.add_systems(
            sim,
            (
                // Before apply_hitbox_damage so a window entered this tick resolves its hits
                // this tick. A strike volume's existence is DERIVED from `(owner's move clock,
                // window)`. This enforces that against the world before the clock moves — a
                // no-op every ordinary frame, and the thing that keeps a rollback from
                // stranding the boxes it rewound past.
                (
                    ambition_combat::moveset::retire_orphaned_strike_volumes,
                    // BEFORE the advance: a stow is a decision about the charge
                    // as it stands, and running the clock first would bank a
                    // shot one tick fuller than the one the player put away.
                    ambition_combat::moveset::stow_a_stored_charge_on_guard,
                    ambition_combat::moveset::advance_move_playback,
                    // Right behind the clock that moves them: a move's authored
                    // Invuln / Armor windows are republished onto the two facts
                    // the rest of combat already reads, so eligibility keeps ONE
                    // authority and nothing downstream learns to read timelines.
                    ambition_combat::moveset::project_move_defense_windows,
                )
                    .chain()
                    .in_set(GameplayGated),
                // Data-driven move EFFECT dispatch: resolve `MoveEventMessage`s —
                // `Sfx{cue}` → play at the owner; `Effect{key}` → bridge to the SAME
                // `ActorActionMessage::Special` the brain special path emits, so a
                // move fires a content technique with no new plumbing (the seam the
                // boss `Special(key)` profiles reuse). After `advance` so this
                // frame's events dispatch this frame — and before every consumer
                // below, so what it dispatches is also CONSUMED this frame.
                // ⭐ THE OTHER HALF OF THE SPECIAL TURN, after the trigger that
                // opens its window — a flick on the same tick as the press is
                // the press, not a B-reverse.
                ambition_combat::moveset::apply_special_turn_flicks.in_set(GameplayGated),
                // ⛔ BEFORE `dispatch_move_events`, and that ordering is the
                // whole mechanic: the move's `Ranged` event is dispatched there
                // and `spawn_projectiles_from_brain_actions` routes the shot by
                // WHAT IS IN THE HAND. A brandish that landed after would fire
                // the fighter's bare-handed shot on the frame it drew the gun.
                ambition_combat::held_items::brandish_the_playing_move_s_weapon
                    .in_set(GameplayGated),
                ambition_combat::moveset::dispatch_move_events
                    .in_set(ambition_combat::moveset::MoveStep::EventsSent)
                    .in_set(GameplayGated),
                // A boss's strike read-model is projected from its move after
                // `dispatch_move_events` by the boss plugin
                // (`project_boss_attack_state_from_move`).
            )
                .chain()
                .in_set(CombatSet::Playback),
        );
        // Guest prediction can align the tick before the clock advances it.
        // Record pending work after that cut and before native producers run.
        app.add_systems(
            sim,
            ambition_combat::projectile_spawn::carry_pending_projectile_emissions
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot)
                .after(ambition_platformer2d_shared_tangle::schedule::SimClockHead)
                .before(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::CoreSimulation),
        );
        app.add_systems(
            sim,
            (
                // ── EFFECTS-stage consumers: drain this frame's messages ──
                //
                // EFFECTS-stage consumer: reads ActorActionMessage::Ranged — emitted upstream
                // by `emit_brain_action_messages` (PlayerInput set) for flat-ranged bodies, and
                // by `dispatch_move_events` ABOVE for moveset-ranged bodies — and emits open
                // projectile requests.
                // After the rig poses resolve: a hand muzzle on a rigged body
                // reads this tick's hand.
                ambition_platformer2d_actor::body::spawn_projectiles_from_brain_actions
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_characters::brain::ActorActionMessage>)
                    .after(ambition_combat::body_rig::BodyRigPoseResolved)
                    .in_set(GameplayGated),
                (
                    ambition_combat::damage_box::materialize_damage_boxes
                        .in_set(ambition_combat::strike::EffectExecutionSet)
                        .in_set(GameplayGated),
                    ambition_combat::hazards::strike_with_hazards
                        .run_if(bevy::prelude::any_with_component::<ambition_combat::hazard_runtime::HazardFeature>)
                        .in_set(ambition_combat::strike::EffectExecutionSet)
                        .in_set(GameplayGated),
                    // ⭐⭐ IN `EffectExecutionSet`, NOT MERELY CHAINED AFTER ITS
                    // OTHER MEMBER. It was chained after `materialize_damage_boxes` without
                    // being in the set, so `ContentSpecials.before(EffectExecutionSet)`
                    // implied NOTHING about it — and `ambition_demo_smash` had to
                    // write `.before(...apply_summon_effects)` by hand, a ruleset
                    // naming an engine system because the phase did not cover the
                    // thing it obviously meant. A summon executor IS an effect
                    // executor; saying so is what lets a consumer order against
                    // the phase.
                    ambition_platformer2d_actor::body::apply_summon_effects
                        .run_if(ambition_platformer2d_core::a_message_waits::<ambition_characters::summon::SummonRequest>)
                        .in_set(ambition_combat::strike::EffectExecutionSet)
                        .in_set(GameplayGated),
                )
                    .chain(),
                // Immediate projectile materializer: actor/item/boss fire above
                // writes the projectile domain's own request and explicitly asks
                // to begin on THIS tick. Materialize before the step so the
                // historical first-tick timing remains unchanged without routing
                // authoritative spawning through the VFX effect enum.
                crate::projectile_schedule::materialize_projectiles_for_this_tick
                    .in_set(GameplayGated),
                // Emission supplies identity, credit, and allegiance before construction.
                // ⭐⭐ TWO ATTACKS MEETING IS RESOLVED FIRST, AND "FIRST" MEANS
                // BEFORE BOTH DAMAGE ROADS. This used to sit down in the melee
                // damage chain, which is before `apply_hitbox_damage` and AFTER
                // `step_projectiles` — so a shot had already resolved its own
                // contact by the time any contest existed, and S0.1's
                // "projectiles bypass clank arbitration" was a scheduling fact
                // as much as a missing query.
                //
                // ⛔ AND `step_projectiles` IS THE SYSTEM THE ORDER IS LOAD-
                // BEARING AGAINST: a shot that loses is SPENT rather than
                // despawned, and the stepper's own expiry branch — detonation
                // FX from the visual catalog, the `Expired` trace event, the
                // despawn — runs on the very next line. Put this after the
                // stepper and a beaten bolt flies for one more frame and lands.
                // ⛔ ONE NAME, and that is Prerequisite C rather than tidiness:
                // chaining the arbiter and the rebound HERE would make this
                // composition the authority on the relative order of two other
                // crates' private systems. `clash_arbitration()` states that
                // order in the crate that owns one of the two halves, so what a
                // composition installs is the unit.
                ambition_projectile_combat::clash_arbitration()
                    .in_set(GameplayGated),
                // Unified projectile step (player + enemy, faction-routed).
                crate::projectile_schedule::step_projectiles
                    .in_set(crate::projectile_schedule::ProjectileStepSet)
                    .in_set(GameplayGated),
                // Named body-fire INPUT: charge / Hadouken / fire → ProjectileSpawnRequest.
                crate::projectile_schedule::charge_projectile_input,
                // Delayed projectile materializer: the charged/named body-fire
                // road explicitly asks to begin NEXT tick. It runs after the step,
                // preserving the existing fire latency through the same entity
                // constructor used by immediate actor/item/boss shots.
                crate::projectile_schedule::materialize_projectiles_for_next_tick,
            )
                .chain()
                .in_set(CombatSet::Materialize),
        );
        // ── AUTHORED TECHNIQUES: HANDLER AND DECLARATION IN ONE STATEMENT ──
        //
        // ⛔⛔ THESE FOUR USED TO BE FOUR MORE LINES IN THE TUPLE ABOVE, and
        // that is precisely how "which techniques does this build install"
        // stopped being answerable. The keys live as `pub const`s in
        // `ambition_characters`; the handlers were added here; nothing joined
        // them, so a misspelled authored key matched no handler's guard, fell
        // out of every consumer, and surfaced as a `warn!` mid-fight on a move
        // that plays and does nothing.
        //
        // ⭐ THEIR SCHEDULING IS UNCHANGED. Each keeps `CombatSet::Materialize`
        // and `GameplayGated`, and none of them is ordered against the others —
        // a move authors ONE technique, so a `.chain()` between them would state
        // a relationship that does not exist. What changed is that the statement
        // that installs the handler also says which key it answers.
        install_technique(
            app,
            ambition_entity_catalog::smash_teleport::TELEPORT,
            TechniqueOffer {
                owner: "ambition_platformer2d_actor::abilities::traversal::teleport",
                params: TechniqueParams::Checked(
                    check_hydrates::<ambition_entity_catalog::smash_teleport::TeleportParams>,
                ),
                references: NestedReferences::None,
                delivery: TechniqueDelivery::Action,
            },
            // A teleport that ran a phase later would move the body after the
            // frame it was authored for.
            ambition_platformer2d_actor::abilities::traversal::teleport::apply_authored_teleports
                .run_if(a_technique_is_pressed)
                .in_set(CombatSet::Materialize)
                .in_set(GameplayGated),
        );
        // The mark of a held teleport. It reads the clock that playback has
        // just advanced, on each tick of the hold and not only at a press.
        app.add_systems(
            sim,
            ambition_platformer2d_actor::abilities::traversal::teleport::aim_held_teleports
                .run_if(any_with_component::<ambition_combat::moveset::MovePlayback>)
                .before(ambition_platformer2d_actor::abilities::traversal::teleport::apply_authored_teleports)
                .in_set(CombatSet::Materialize)
                .in_set(GameplayGated),
        );
        install_technique(
            app,
            ambition_entity_catalog::smash_vitality::VITALITY,
            TechniqueOffer {
                owner: "ambition_combat::vitality",
                params: TechniqueParams::Checked(
                    ambition_entity_catalog::smash_vitality::check_vitality_params,
                ),
                references: NestedReferences::None,
                delivery: TechniqueDelivery::Action,
            },
            // AHEAD of `materialize_damage_boxes`, so a fighter who paid for a move is
            // already poorer when this frame's hits resolve — a price that
            // settled afterwards would let her be launched at the percent she
            // had before she bought the tempo.
            ambition_combat::vitality::apply_authored_vitality
                .run_if(a_technique_is_pressed)
                .in_set(CombatSet::Materialize)
                .in_set(GameplayGated),
        );
        install_technique(
            app,
            ambition_entity_catalog::detonate::DETONATE,
            TechniqueOffer {
                owner: "ambition_combat::detonate",
                params: TechniqueParams::None,
                references: NestedReferences::None,
                delivery: TechniqueDelivery::Action,
            },
            ambition_combat::detonate::apply_authored_detonations
                .run_if(a_technique_is_pressed)
                .in_set(CombatSet::Materialize)
                .in_set(GameplayGated),
        );
        install_technique(
            app,
            ambition_entity_catalog::smash_trapdoor::TRAPDOOR,
            TechniqueOffer {
                owner: "ambition_platformer2d_actor::abilities::traversal::trapdoor",
                params: TechniqueParams::Checked(
                    check_hydrates::<ambition_entity_catalog::smash_trapdoor::TrapdoorParams>,
                ),
                references: NestedReferences::None,
                delivery: TechniqueDelivery::Action,
            },
            ambition_platformer2d_actor::abilities::traversal::trapdoor::apply_authored_trapdoors
                .run_if(a_technique_is_pressed)
                .in_set(CombatSet::Materialize)
                .in_set(GameplayGated),
        );
        install_technique(
            app,
            ambition_entity_catalog::smash_flyline::FLYLINE,
            TechniqueOffer {
                owner: "ambition_platformer2d_actor::abilities::traversal::flyline",
                params: TechniqueParams::Checked(
                    check_hydrates::<ambition_entity_catalog::smash_flyline::FlylineParams>,
                ),
                references: NestedReferences::None,
                delivery: TechniqueDelivery::Action,
            },
            // ⭐ It writes no position at all — it hangs the body off a wire and
            // the movement kernel integrates it — so unlike its neighbours it has
            // nothing to race the sweep for.
            ambition_platformer2d_actor::abilities::traversal::flyline::apply_authored_flylines
                .run_if(a_technique_is_pressed)
                .in_set(CombatSet::Materialize)
                .in_set(GameplayGated),
        );
        // ⛔⛔ **THE WHOLE CHAINED TUPLE GOES THROUGH THE INSTALL SEAM, and it has
        // to.** `pogo_bounce` was authored by 36 characters' `attack_air_down`
        // and declared by nothing — measured by walking the prepared corpus, not
        // by grep — so every one of them named a technique the support table
        // called unknown. Its two handlers (`apply_pogo_bounce` for bodies,
        // `pogo_moveset_off_world_orbs` for genuine world surfaces) sit INSIDE
        // this `.chain()`, and lifting them out to wrap them individually would
        // silently reorder the damage road. So the statement that adds the chain
        // is the statement that declares the key — which is the invariant, kept
        // exactly, rather than a `declare_only` escape hatch that reopens the
        // hole this seam closed.
        // ⭐ CAPTURE IS AN ENGINE MECHANIC AND IS INSTALLED WHERE ITS STATE AND
        // BEHAVIOUR LIVE. Its component (`CapturedBy`), its twelve systems and
        // its authored vocabulary are all engine-side; only the authored-key ->
        // typed-request TRANSLATION was in `ambition_demo_smash`, so a
        // composition that did not mount that demo installed no translator and
        // `mary_o`'s grab, pummel and four throws played and did nothing. Moved
        // 2026-09-10 on the evidence, not on where the request types sat.
        // ⛔⛔ AND THE MESSAGES MOVE WITH THE SYSTEMS. The four request channels
        // were registered ONLY by the demo — the ones inside `ambition_combat`
        // are `#[cfg(test)]` fixtures — so installing these systems without them
        // panicked TWELVE application tests with "Message not initialized". The
        // demo's own comment had already written the rule: a system that writes
        // four messages does not run in a world that registers three.
        app.add_message::<ambition_combat::capture::CaptureAttemptRequested>();
        app.add_message::<ambition_combat::capture::GrabsParried>();
        app.add_message::<ambition_combat::capture::CapturePummelRequested>();
        app.add_message::<ambition_combat::capture::CaptureDamaged>();
        app.add_message::<ambition_combat::capture::CaptureThrowRequested>();
        app.add_message::<ambition_combat::capture::CaptureCarryRequested>();
        install_techniques(
            app,
            &[
                (
                    ambition_entity_catalog::smash_capture::CAPTURE_ATTEMPT,
                    TechniqueOffer {
                        owner: "ambition_combat::capture::translate_authored_capture_effects",
                        params: TechniqueParams::Checked(
                            ambition_entity_catalog::smash_capture::check_capture_attempt,
                        ),
                        references: NestedReferences::None,
                        delivery: TechniqueDelivery::Action,
                    },
                ),
                (
                    ambition_entity_catalog::smash_capture::CAPTURE_CARRY,
                    TechniqueOffer {
                        owner: "ambition_combat::capture::translate_authored_capture_effects",
                        params: TechniqueParams::Checked(
                            check_hydrates::<ambition_entity_catalog::smash_capture::CaptureCarryParams>,
                        ),
                        references: NestedReferences::None,
                        delivery: TechniqueDelivery::Action,
                    },
                ),
                (
                    ambition_entity_catalog::smash_capture::CAPTURE_PUMMEL,
                    TechniqueOffer {
                        owner: "ambition_combat::capture::translate_authored_capture_effects",
                        params: TechniqueParams::Checked(
                            check_hydrates::<ambition_entity_catalog::smash_capture::CapturePummelParams>,
                        ),
                        references: NestedReferences::None,
                        delivery: TechniqueDelivery::Action,
                    },
                ),
                (
                    ambition_entity_catalog::smash_capture::CAPTURE_THROW,
                    TechniqueOffer {
                        owner: "ambition_combat::capture::translate_authored_capture_effects",
                        params: TechniqueParams::Checked(
                            ambition_entity_catalog::smash_capture::check_capture_throw,
                        ),
                        references: NestedReferences::None,
                        delivery: TechniqueDelivery::Action,
                    },
                ),
            ],
            (
                // ⛔ THE TRANSLATOR HEADS THIS CHAIN. Each capture request it
                // writes must be read in the same tick: the pummel, the throw
                // and the carry below, and acquisition later, in `Settle`. A
                // reader before the translator reads the request a tick late.
                ambition_combat::capture::systems::translate_authored_capture_effects,
                // The pummel lands BEFORE the pose sync (in `Settle`), so the
                // damage and the frame the captive is drawn in belong to the
                // same tick.
                ambition_combat::capture::systems::apply_capture_pummels
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::capture::CapturePummelRequested>),
                // The throw releases and launches in one step. AFTER the pummel
                // so a tick carrying both resolves in authored order, and BEFORE
                // the pose sync so a thrown body is not snapped back into a hold
                // it has just left.
                ambition_combat::capture::systems::apply_capture_throws
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::capture::CaptureThrowRequested>),
                // THE CARRY, after the throw for the reason the throw sits after
                // the pummel: a tick carrying both resolves in authored order.
                // ⛔ And after rather than before because a release must win — a
                // carry applied to a hold the same tick's throw has just ended
                // would set terms on a relationship that no longer exists.
                ambition_combat::capture::systems::apply_capture_carries
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::capture::CaptureCarryRequested>),
            )
                .chain()
                .in_set(CombatSet::Materialize)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Captures)),
        );

        // ⛔⛤ **A HIT BREAKS A GRAB, AND FOR 17 SHIPPED CHARACTERS IT DID NOT —
        // THIS IS THE ONE CAPTURE SYSTEM THE ENGINE COMPOSITION NEVER INSTALLED.**
        // Measured 2026-09-12: of the capture module's systems, this composition
        // and the monolith/player schedules install every one EXCEPT this — the
        // sole production installer was `ambition_demo_smash`'s own
        // `SmashRulesPlugin`. ⇒ In every other host a hold ended only by escape
        // timer, throw, or the captor being despawned; **no amount of damage to
        // either fighter freed the captive**, while 17 movesets under
        // `game/ambition_content/assets/data/movesets/` author
        // `smash.capture_attempt`.
        //
        // ⚠ NOTHING IN THE TREE CLAIMED THAT WAS DELIBERATE — no doc, no comment,
        // no test. It is a composition that installed a mechanic's acquisition,
        // pummel, throw, carry, pose, tick and escape while leaving out its
        // interruption rule, which is the shape of an omission rather than a
        // policy. The demo's own install carried the correct reasoning in a
        // comment; the rule now lives with the rest of the mechanic and the demo
        // no longer states it.
        //
        // ⭐ `Settle` IS LOAD-BEARING AND IS THE DEMO'S OWN FINDING, KEPT:
        // hitstun and the recoil lock are written by damage resolution in
        // `Resolve`, so a release scheduled any earlier reads LAST tick's answer
        // and lets a grab survive by one frame the hit that should have broken
        // it.
        app.add_systems(
            sim,
            ambition_combat::capture::systems::release_interrupted_captures
                .run_if(ambition_combat::capture::a_capture_stands)
                // ⭐ THE SET IS WHAT MAKES THE INSTALL CHECKABLE — see
                // `GrabInterruptionApplied`. System NAMES are unavailable in this
                // build, so the guard below asks the graph about this node.
                .in_set(ambition_combat::capture::GrabInterruptionApplied)
                .in_set(CombatSet::Settle)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Captures)),
        );

        // ⭐ A HIT BEATS A GRAB ON ONE TICK (S0.2), so acquisition comes after
        // damage resolves. In `Materialize` it ended the captive's move before
        // `Resolve`, and with the move went a hit the captive landed on that
        // same tick. Here the hit has already landed, and acquisition refuses
        // a body it moves (see `CapturesAcquired`). After the release too, so
        // a hold made this tick is not judged by the release until the next.
        app.add_systems(
            sim,
            (
                // The translator (in `Materialize`) wrote the attempt this
                // tick; a message lives until the tick ends. It also runs on
                // every tick a hit resolved, so its hit cursor never carries
                // an earlier tick's hits into a later attempt.
                ambition_combat::capture::systems::acquire_captures
                    .run_if(
                        ambition_platformer2d_core::a_message_waits::<ambition_combat::capture::CaptureAttemptRequested>
                            .or_else(ambition_platformer2d_core::a_message_waits::<ambition_combat::hitbox::ResolvedBodyHit>),
                    )
                    .in_set(ambition_combat::capture::CapturesAcquired),
                // A parried grab rebounds in the tick it was parried.
                ambition_combat::capture::systems::rebound_from_parried_grabs
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::capture::GrabsParried>),
                // and posed the SAME tick it is caught. The pose sync also
                // runs in `WorldPrep`, which is EARLIER in the tick than this —
                // so without this second call a body grabbed now would hang where
                // it stood until the next frame, one visible frame of a captive
                // standing free inside somebody's grab animation.
                // After the rig poses resolve: a hold that rides an attachment
                // of the captor's rig (a jaw) is placed from the pose of THIS
                // tick, the pose the captor is drawn with.
                ambition_combat::capture::systems::finalize_new_capture_pose
                    .run_if(ambition_combat::capture::a_capture_stands)
                    .after(ambition_combat::body_rig::BodyRigPoseResolved),
                // the captive's POSE, published beside the constraint that
                // holds it. `CharacterAnim` has no held row, so this draws the
                // hurt one — a body in somebody's hands reading as idle was the
                // last thing about a grab that did not look like one.
                ambition_combat::capture::systems::mirror_capture_into_anim_facts,
            )
                .chain()
                .after(ambition_combat::capture::GrabInterruptionApplied)
                .in_set(CombatSet::Settle)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Captures)),
        );

        // A footstool is a body fact (`FootstoolTuning`, `OFF` by default), so
        // the engine judges it for every body and a ruleset only states the
        // tuning. It claims the press in `PlayerInput`, before the kernel
        // spends the air jump.
        app.add_systems(
            sim,
            ambition_combat::footstool::claim_footstools
                .in_set(ambition_combat::footstool::FootstoolsClaimed)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PlayerInput),
        );

        // One body holds an edge. It resolves after the kernel, so it sees
        // this tick's grabs: before `PlayerSimulation` it would judge last
        // tick's occupancy and leave both bodies hanging for a frame.
        app.add_systems(
            sim,
            ambition_combat::ledge_trump::resolve_ledge_trumps
                .in_set(ambition_combat::ledge_trump::LedgeTrumpsResolved)
                .in_set(CombatSet::Settle),
        );

        install_technique(
            app,
            ambition_characters::technique::POGO_BOUNCE_KEY,
            TechniqueOffer {
                owner: "ambition_combat::on_hit::apply_pogo_bounce",
                params: TechniqueParams::Checked(
                    ambition_characters::technique::check_pogo_bounce_params,
                ),
                references: NestedReferences::None,
                delivery: TechniqueDelivery::OnHit,
            },
            (
                // Hitbox-entity lifecycle for melee strikes (Task A of the
                // actor/brain follow-up plan). `apply_hitbox_damage`
                // resolves overlap → damage event; `tick_and_despawn_hitboxes`
                // advances lifetimes and cleans expired entities.
                // CM4: the attacker's playing move learns its strike CONNECTED from
                // the same `LandedBodyHit` fact that drives authored on-hit effects.
                // Immediately after `apply_hitbox_damage` so this frame's overlaps
                // mark this frame — an OnHit cancel window opens on the connect
                // frame. (Inner tuple: the outer chain is at Bevy's tuple-size
                // ceiling, and these two are one ordered unit anyway.)
                (
                    // ⛔ THE CLASH ARBITRATION LEFT THIS CHAIN and now runs in
                    // `Materialize`, ahead of `step_projectiles` — see the note
                    // there. It is still before this sweep, which is the
                    // property this position was defending.
                    ambition_combat::hitbox::apply_hitbox_damage
                        .run_if(bevy::prelude::any_with_component::<ambition_combat::hitbox::Hitbox>),
                    ambition_combat::moveset::mark_move_playback_landed_hits
                        .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::hitbox::LandedBodyHit>),
                    // A strike a guard turned aside: the rebound, the lockout,
                    // the guard's run toward breaking.
                    ambition_combat::guard::resolve_deflects,
                )
                    .chain()
                    .in_set(GameplayGated),
                ambition_combat::on_hit::dispatch_landed_hit_effects
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::hitbox::LandedBodyHit>)
                    .in_set(GameplayGated),
                ambition_combat::on_hit::apply_pogo_bounce
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::on_hit::OnHitEffectMessage>)
                    .in_set(GameplayGated),
                // Resolve the rebound in room geometry before applying
                // damage to the feature that supplies the geometry.
                ambition_combat::attack_support::pogo_moveset_off_world_orbs.in_set(GameplayGated),
                ambition_combat::hitbox::tick_and_despawn_hitboxes
                    .run_if(bevy::prelude::any_with_component::<ambition_combat::hitbox::Hitbox>),
                // Suppress combat damage during dialog / cutscene / pause: the
                // victim-side `apply_player_hit_events` is already gated this way, so
                // gate the attacker-side application too. Otherwise a body pinned
                // overlapping an actor while a conversation runs keeps registering
                // hits (strikes, FX) on it — the dialog half of the "continuous hit"
                // report. No combat lands in any non-`Playing` mode now.
                // The match's random context is published first, in the
                // vocabulary the hit's bark draw reads; the world objects take
                // their hits after the bodies (`ObjectHitSlot`); the item domain
                // drops the spoils of each defeat the resolution stated, in its
                // tick.
                // Inner tuple: the outer chain is at Bevy's tuple-size ceiling.
                (
                    ambition_match::publish_match_random_context,
                    ambition_platformer2d_actor::body::apply_feature_hit_events
                        .before(ambition_platformer2d_shared_tangle::schedule::ObjectHitSlot),
                    ambition_platformer2d_items::loot::drop_defeat_spoils
                        .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::loot::DefeatSpoils>)
                        .after(ambition_platformer2d_shared_tangle::schedule::ObjectHitSlot),
                )
                    .chain()
                    .in_set(GameplayGated),
                // …and the attacker's move learns what that resolution DECIDED.
                // ⛔ AFTER the actor road, not beside the overlap marker: a block
                // is decided when the damage road drains the hit events, which is
                // here. The overlap keeps its early slot (and its staling); only
                // the connect/block verdict waits.
                ambition_combat::moveset::mark_move_playback_resolved_hits
                    .run_if(
                        ambition_platformer2d_core::a_message_waits::<ambition_combat::hitbox::ResolvedBodyHit>
                            .or_else(ambition_platformer2d_core::a_message_waits::<ambition_combat::hitbox::BlockedBodyHit>),
                    )
                    .after(ambition_platformer2d_actor::body::apply_feature_hit_events)
                    .in_set(GameplayGated),
                // It is now content-owned and runs in `CombatSet::ContentFlavor`, configured below
                // to slot in at exactly this point — AFTER the feature-hit resolution so it
                // observes this frame's alive-flag transitions, BEFORE the mount/rider bookkeeping.
                // Registration lives in `ambition_content::bosses::AmbitionBossContentPlugin`.
                // Mount/rider link bookkeeping. Runs after damage so it observes the alive flag
                // transition for either side; a dead mount releases its rider (gravity on, solo
                // brain restored) and a dead rider clears the mount's MountSlot back-reference.
            )
                .chain()
                .in_set(CombatSet::Resolve),
        );
        // The world objects' hits, between the bodies' drain and the spoils
        // (ordered there by the chain above).
        app.configure_sets(sim, ambition_platformer2d_shared_tangle::schedule::ObjectHitSlot.in_set(CombatSet::Resolve));
        // The world objects state which of them a shot strikes, before the
        // projectile step reads it.
        app.configure_sets(
            sim,
            ambition_platformer2d_shared_tangle::schedule::ShotTargetSlot
                .in_set(CombatSet::Materialize)
                .before(crate::projectile_schedule::ProjectileStepSet),
        );
        // ⭐ TWO SYSTEMS, CHAINED, AND THE CHAIN IS THE POINT. The link enforcer
        // announces a dissolution with `MountDied`; the rebuild answers it. They
        // are chained rather than merely both in `Settle` because the message is
        // an IN-TICK channel — the reader must run after this frame's write, and
        // the rebuilt brain must be inserted before the dismounted body is next
        // simulated. Chaining puts both facts in one line instead of an ordering
        // that happens to hold.
        // ⭐⭐ THE MOUNT CAPABILITY INSTALLS ITSELF — prerequisite C2 on its
        // smallest complete instance. This block used to add three message
        // channels and four of that crate's systems by name; it now adds the
        // plugin and says WHICH SCHEDULE and WHICH PHASE, which is what a
        // composition is for. `ambition_mount` decides the order among its own
        // stages because that order is its own fact.
        app.add_plugins(ambition_mount::MountPlugin);
        ambition_mount::install_mount_simulation_systems(app, sim);
        app.configure_sets(
            sim,
            (
                ambition_mount::MountRiderLinkEnforced,
                // A body that presses Interact beside a riderless mount.
                ambition_mount::MountsCommandeered,
                ambition_mount::MountsBoarded,
                ambition_mount::RideLeasesTicked,
                ambition_mount::DismountRequestsApplied,
            )
                .in_set(CombatSet::Settle),
        );
        // A ridden mount's back is ground: a collision-overlay contribution,
        // after the overlay rebuild and before every body that collides with
        // it, as the lock walls are.
        app.configure_sets(
            sim,
            ambition_mount::MountBacksContributed
                .in_set(ambition_platformer2d_shared_tangle::schedule::FeatureWorldOverlayContributions)
                .before(ambition_combat::hazards::HazardTickSet)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep),
        );
        // A ledge that follows the mount's art reads the row the mount is drawn
        // in once the tick has chosen it: after the conductors (`WorldPrep`)
        // and the rest and fade rows (`GameplayEffects`). The ground of the
        // next tick is placed from what it read.
        app.add_systems(
            sim,
            (crate::drawn_ledges::follow_drawn_saddles, crate::drawn_ledges::follow_drawn_ledges)
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Progression),
        );
        // The dismounted-rider rebuild installs itself against the mount crate's
        // PUBLISHED set; this composition supplies only the schedule. The
        // reference defect that line used to carry, and why both anchors are the
        // monolith's to name, are in `install_dismounted_rider_rebuild`.
        ambition_platformer2d_actor::body::install_dismounted_rider_rebuild(app, sim);
        // ⛔⛔ AND EVERY BODY THAT BECOMES DAMAGEABLE IS OBSERVED FOR AN
        // IDENTITY. The contact protocol calls a missing target identity a
        // CONSTRUCTION failure rather than a sort fallback, so the invariant
        // belongs where bodies are built — and observing the INSERTION is the
        // only place that is exhaustive by construction rather than by
        // discipline. A test can census only the roads its fixture drives
        // (`every_damageable_body_is_identified` drives three of seven and says
        // so); a road nobody thought to drive still passes through here.
        //
        // ⚠ IT COUNTS AND LOGS, IT DOES NOT PANIC. Measured before it was
        // installed: zero unidentified across 120 frame-samples, so `SimId`
        // arrives WITH the body and this is expected to stay at zero — but a
        // future road that mints late should produce a finding, not a crash.
        crate::sim_identity::install_body_identity_census(app, sim);
        // LEAVING THE SADDLE VOLUNTARILY — the twin of the enforcer above,
        // which owns leaving it because somebody DIED.
        //
        // ⛔ CHAINED, AND AFTER the enforcer. A lease that runs out on the same
        // tick a mount dies must find the death already handled: the enforcer
        // keeps `RidingOn` attached on purpose so a reset can re-mount, and a
        // dismount request landing first would remove the link it is relying on.
        // The other order is silent — the rider ends up correctly off either
        // way, and the mount's slot does not.
        //
        // ⚠ the tick and the apply are chained for the ordinary in-tick-channel
        // reason: the request is written and consumed in one frame, so a reader
        // scheduled merely "in the same set" would read it a frame late and put
        // riders down one tick after their lease expired.
        // ⇒ `tick_ride_leases` and `apply_dismount_requests` are installed by
        // `MountPlugin` now, in that order, by the crate that knows why.
        // GETTING ON — the counterpart to the two systems above, and the half a
        // summon no longer does for itself.
        //
        // ⛔ BEFORE the lease tick, not after. A ride that boards on this tick
        // gets its full lease: the alternative spends a frame of a five-second
        // clock before the rider is even welded, which is invisible and wrong in
        // exactly the way clocks usually are.
        // ⇒ `board_reserved_mounts` likewise. Its "before the lease tick" reason
        // travelled with it: a ride that boards this tick gets its full lease.

        // ⭐ THE CAPABILITY INSTALLS ITS OWN SETTLE PRESENTATION. This named three
        // private `ambition_combat` paths and carried their ordering argument here;
        // both moved into `ambition_combat::install_settle_presentation_systems`, which
        // is where the systems live and where the argument can be checked against them.
        //
        // ⚠ CARVEABLE BECAUSE THEY NAME NOTHING OUTSIDE COMBAT AND SHARED_TANGLE:
        // `CombatSet` / `GameplayGated` are shared_tangle's, and the one non-shared
        // anchor (`stocks::MatchOutcomeDecided`) is combat's own. The neighbouring
        // blocks in this file are NOT carveable for exactly that reason — they chain
        // combat systems with `actor_monolith` ones — so this is the boundary, not a
        // first step down the file.
        ambition_combat::install_settle_presentation_systems(app, sim);

        // Hand the frame's victim-side hits from the message channel to the
        // rollback-registered FIFO the player resolver (which runs in NEXT
        // frame's PlayerSimulation) drains. Ordered after the attacker-side
        // consumer (i.e. after every writer in this chain) and gated like both
        // hit consumers so paused/dialog frames stage nothing. Registered
        // outside the chain tuple above only because that tuple is at Bevy's
        // arity limit.
        app.add_systems(
            sim,
            ambition_damage::stage_player_victim_hit_events
                .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::events::HitEvent>)
                .in_set(GameplayGated)
                .in_set(CombatSet::Settle)
                // Before a catch settles: a hit-grab's hold marks the hit it
                // replaces in the FIFO (`settle_admitted_catch`).
                .before(ambition_combat::capture::CapturesAcquired)
                .before(ambition_mount::MountRiderLinkEnforced),
        );

        // The FIFO's lifecycle guard: a room boundary voids staged hits from
        // the outgoing population (see the system's docs for the exact leak
        // window). Deliberately NOT gated on `gameplay_allowed` — boundaries
        // happen precisely while gameplay is suspended.
        // ⭐ The guard installs itself, with the gating rule that makes it correct:
        // NOT gated on `gameplay_allowed`, because boundaries happen precisely while
        // gameplay is suspended. ⚠ The STAGING system above stays here and must — it
        // orders against `ambition_mount`, which `ambition_damage` does not depend on,
        // so only a composition that depends on both can write that edge.
        ambition_damage::install_staged_hit_lifecycle_guard(app, sim);

        // Map the content combat-extension slots into the chain. The app
        // owns this composition (where a domain-local set sits in the
        // global phase); the content plugins own the systems that hang on
        // each slot. Both slots live in `Platformer2dSimulationPhase::Combat`.
        //
        // What remains here is the one edge the phase order cannot express: a boss special must
        // reach its content technique BEFORE the effect executors that drain its output, and both
        // live in `Materialize`.
        app.configure_sets(
            sim,
            CombatSet::ContentSpecials.before(ambition_combat::strike::EffectExecutionSet),
        );
    }

    /// ⛔⛔ **THE CHECKED CLOSE AT `finish`, WHICH IS WHERE A RUNNER LOOKS — AND
    /// THE `PreStartup` COPY IS THE BACKSTOP FOR APPS THAT NEVER GET ONE.**
    ///
    /// This composition told `ambition_characters` its unchecked backstop must
    /// stand down (`checks_authored_effects_at_the_barrier`, in `build`), so it
    /// owes a closer at every lifecycle point that used to have one.
    ///
    /// ⚠ **AND `finish` IS ONE OF THEM, WHICH THE FIRST VERSION OF THIS CHANGE
    /// MISSED AND FOUR TESTS SAID SO.** `shared_tangle::app_finalization::finalize`
    /// is `app.finish(); app.cleanup();` and **runs no update at all** — its own
    /// doc says it exists "for a caller that wants to inspect the finalized world
    /// before any system has run, which is exactly what a test of a `finish`-time
    /// barrier wants". Moving the close to `PreStartup` alone left every such
    /// caller with a staged cast and no published one:
    /// `every_composed_character_can_say_at_least_one_line`,
    /// `every_registered_character_resolves_the_art_it_declares`,
    /// `..._share_one_provider_namespace` and
    /// `the_migrated_mites_reach_the_prepared_registry_with_their_death_traits`
    /// all read `PreparedCharacterRegistry` immediately after `finalize`.
    ///
    /// ⇒ **ONE AUTHORITY MEANS ONE CHECKED ROAD AT EVERY ENTRY, not one entry.**
    /// The `finalized` flag makes whichever fires first win and the other a
    /// no-op — which was the DEFECT while one road was unchecked, and is exactly
    /// right now that both are the same checked call.
    fn finish(&self, app: &mut App) {
        close_preparation_barrier_with_installed_techniques(app.world_mut());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::schedule::Schedules;

    /// Guards the content combat-extension slots: both must be REGISTERED set
    /// nodes, and both must sit in the combat phase chain.
    ///
    /// If a slot is not a node, the content systems hanging on it still run and
    /// float unordered relative to the projectile/effect executors that drain
    /// their output — a silent spawn-timing regression with no compile error.
    ///
    /// Placement now belongs to `configure_platformer2d_simulation_phases`, which owns the phase
    /// chain — so a test that adds only the combat plugin is asserting about a composition no app
    /// ships. Both authorities participate here for the same reason production has both.
    #[test]
    fn content_combat_slots_are_registered_in_the_combat_chain() {
        let mut app = App::new();
        crate::schedule::configure_platformer2d_simulation_phases(
            &mut app,
        );
        app.add_plugins(CombatSchedulePlugin);

        let schedules = app.world().resource::<Schedules>();
        let graph = schedules
            .get(Update)
            .expect("Update schedule must exist after the combat schedule is configured")
            .graph();
        for slot in [
            CombatSet::ContentSpecials,
            CombatSet::ContentFlavor,
            // The engine phases the slots hang between. A slot registered into a
            // phase that does not exist is the same silent float, one level up.
            CombatSet::Trigger,
            CombatSet::Playback,
            CombatSet::Materialize,
            CombatSet::Resolve,
            CombatSet::Settle,
        ] {
            assert!(
                graph.system_sets.get_key(slot.intern()).is_some(),
                "{slot:?} must be a registered combat set node. Without it the \
                 systems that hang on it float unordered relative to the \
                 executors that consume their output."
            );
        }
    }

    /// The finishing zoom is ORDERED against the match verdict, not merely
    /// observed to run after it.
    ///
    /// `zoom_camera_on_decided_match` reads `StocksMatchDecided`, which
    /// `decide_stocks_match` writes from inside the ruleset's own `.chain()`.
    /// Both sit in `CombatSet::Settle`, so the PHASE orders neither against the
    /// other — this is the one case set membership cannot express: a system that
    /// reads a message written in its OWN set. The `.after` on the registration
    /// is the whole fix, and nothing else in the codebase would notice its
    /// removal.
    ///
    /// ⛔⛔ A BEHAVIOURAL TEST CANNOT REPLACE THIS ONE. The sim schedule runs
    /// under `SingleThreadedExecutor`, so an unordered pair still gets *some*
    /// order, and it is stable — which makes a gameplay assertion pass whether
    /// or not the edge exists. Deterministic, reproducible, and arbitrary. The
    /// invariant is the EDGE, so this checks the edge, exactly as
    /// `occupancy_collection_is_ordered_against_visibility_propagation` does in
    /// the host presentation suite.
    ///
    /// ⭐ IT IS CHECKABLE EVEN THOUGH THE ROLLBACK HOST SILENCES AMBIGUITIES.
    /// `ambiguity_detection: LogLevel::Ignore` (set for `GgrsSchedule`) gates
    /// only the REPORT: `bevy_ecs` assigns `conflicting_systems` unconditionally
    /// and consults the setting afterwards, purely to decide whether to warn or
    /// error. The list is there to read either way.
    ///
    /// Scoped to the MESSAGE rather than to the two system names because names
    /// are compiled out of `DebugName` without Bevy's `debug` feature, and
    /// because the invariant is really about the resource: nothing in the sim
    /// may race the match verdict, whoever the parties turn out to be.
    ///
    /// ⚠ THE COST OF LOSING THE EDGE IS NOT LATENESS, IT IS FRAME
    /// MISATTRIBUTION — a reader that runs first picks the decision up on the
    /// next tick, journalling the intent under a frame that did not produce it,
    /// which is precisely what the confirmed-frame quarantine uses to decide
    /// what an abandoned rollback branch may keep.
    ///
    /// Falsified before it was trusted: with the `.after` commented out this
    /// reports 1 conflict (262 total over 410 systems); with it restored, 0
    /// (261 total). A guard that has only ever been green has not been tested.
    #[test]
    fn the_finishing_zoom_is_ordered_against_the_match_verdict() {
        let mut app = App::new();
        app.add_plugins(bevy::MinimalPlugins);
        // A plugin in the shipped group calls `init_asset`, which reads
        // `Res<AssetServer>` eagerly and panics without this — the failure
        // surfaces from `bevy_asset` with nothing naming a schedule, so it looks
        // unrelated to ordering.
        app.add_plugins(bevy::asset::AssetPlugin::default());
        // The SHIPPED composition, not a hand-picked pair. The defect this
        // guards is invisible to a smaller app: `decide_stocks_match` is
        // registered by `WorldPrepSchedulePlugin`, so an app holding only
        // `CombatSchedulePlugin` reports zero conflicts with the edge REMOVED —
        // a guard that cannot fail.
        app.add_plugins(crate::PlatformerEnginePlugins::fixed_tick());
        let sim = app.sim_schedule();

        let world = app.world_mut();
        world.resource_scope::<Schedules, _>(|world, mut schedules| {
            let verdict = world
                .components()
                .component_id::<bevy::ecs::message::Messages<
                    ambition_combat::stocks::StocksMatchDecided,
                >>()
                .expect("the shipped sim registers the match-verdict message");
            let schedule = schedules.get_mut(sim).expect("the sim schedule exists");
            // The conflict list is only populated once the graph is BUILT, and
            // nothing here runs a frame. `initialize` builds it without running
            // a single system, so no resource needs to exist for this to be
            // answerable.
            schedule.initialize(world).expect("the sim schedule builds");
            let graph = schedule.graph();
            let racing = graph
                .conflicting_systems()
                .iter()
                .filter(|(_, _, ids)| ids.contains(&verdict))
                .count();
            assert_eq!(
                racing, 0,
                "{racing} system pair(s) touch StocksMatchDecided with nothing \
                 ordering them. A reader that loses to the writer journals the \
                 finishing zoom under the wrong frame, which the confirmed-frame \
                 quarantine then judges on that frame's fate. Restore the \
                 `.after(MatchOutcomeDecided)` on the reader rather than relying \
                 on the executor's stable-but-arbitrary order."
            );
        });
    }

    /// **A HIT MUST BE ABLE TO BREAK A GRAB IN THE SHIPPED ENGINE — and for 17
    /// shipped characters it could not.**
    ///
    /// ⛔⛤ THE DEFECT WAS A MISSING REGISTRATION, NOT A WRONG FUNCTION, WHICH IS
    /// WHY THIS ASKS THE SCHEDULE. `release_interrupted_captures` was correct,
    /// unit-tested in `ambition_combat::capture::systems`, and installed by
    /// `ambition_demo_smash` ALONE. Every other host composed the capture
    /// mechanic's acquisition, pummel, throw, carry, pose, tick and escape and
    /// left out its interruption rule, so a hold ended only by escape timer,
    /// throw, or a despawned captor — **no amount of damage to either fighter
    /// freed the captive.** An `impl` is intent; only `add_systems` is evidence.
    ///
    /// ⭐ IT FAILS IN BOTH DIRECTIONS, which is why this counts rather than
    /// asserting presence. **Zero** is the defect this closes. **Two** is the one
    /// it could have introduced: the demo's own install was retired in the same
    /// change, and a well-meant restoration there would run the release twice in
    /// the one schedule both compositions write into.
    ///
    /// ⚠ THE SHIPPED GROUP, NOT `CombatSchedulePlugin` ALONE — a smaller app is
    /// the very composition the defect lived in, so a guard built on one would
    /// assert about an app nobody ships.
    ///
    /// ⇒ Behaviour is NOT re-tested here. `capture::systems`' own tests prove a
    /// captive or captor in hitstun is released; this proves the shipped game
    /// runs that code at all, which is the half that was missing.
    #[test]
    fn the_shipped_engine_installs_the_grab_interruption_exactly_once() {
        let mut app = App::new();
        app.add_plugins(bevy::MinimalPlugins);
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.add_plugins(crate::PlatformerEnginePlugins::fixed_tick());
        let sim = app.sim_schedule();

        let world = app.world_mut();
        world.resource_scope::<Schedules, _>(|world, mut schedules| {
            let schedule = schedules.get_mut(sim).expect("the sim schedule exists");
            schedule.initialize(world).expect("the sim schedule builds");
            let installed = schedule
                .graph()
                .systems_in_set(
                    bevy::ecs::schedule::SystemSet::intern(
                        &ambition_combat::capture::GrabInterruptionApplied,
                    ),
                )
                .map(|systems| systems.len())
                .unwrap_or(0);
            assert_eq!(
                installed, 1,
                "the shipped sim schedule installs `release_interrupted_captures` \
                 {installed} time(s), not once. Zero means a grab cannot be broken \
                 by damage in any host — the hold ends only on the escape timer, a \
                 throw, or a despawned captor, while 17 shipped movesets author \
                 `smash.capture_attempt`. Two means a composition re-added it \
                 alongside `CombatSchedulePlugin`'s install; the engine owns this \
                 rule now, so remove the other one rather than this assertion."
            );
        });
    }

    /// A ruleset turns footstools and respawn protection on in DATA: a
    /// `FootstoolTuning` on its bodies, a `RespawnGrace` on a returning
    /// fighter, a `ledge_occupancy` for a contested edge. The engine must run
    /// the rule that reads each, exactly once,
    /// or the data does nothing (zero) or runs twice (two). Each was installed
    /// by `ambition_demo_smash` alone, so an app without Smash had none of them.
    ///
    /// The grace's retraction is an observer, so it is asked by behaviour: a
    /// grace removed by something other than its clock must clear the reason
    /// bit it published.
    /// **A HIT BEATS A GRAB ON ONE TICK, IN THE SHIPPED ENGINE (S0.2).**
    ///
    /// Acquisition must run after damage resolves and after the release. In
    /// `Materialize` it ended the captive's move before `Resolve`, so a hit
    /// the captive landed on the tick of the grab never landed. The behaviour
    /// is `capture::systems`' test
    /// `a_body_a_hit_is_moving_neither_grabs_nor_is_grabbed`; this asks the
    /// shipped graph where acquisition sits, because the executor's stable
    /// order would hide a missing edge from a behavioural test.
    #[test]
    fn the_shipped_engine_acquires_captures_after_damage_resolves() {
        use bevy::ecs::schedule::{NodeId, SystemSet};
        let mut app = App::new();
        app.add_plugins(bevy::MinimalPlugins);
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.add_plugins(crate::PlatformerEnginePlugins::fixed_tick());
        let sim = app.sim_schedule();

        let world = app.world_mut();
        world.resource_scope::<Schedules, _>(|world, mut schedules| {
            let schedule = schedules.get_mut(sim).expect("the sim schedule exists");
            schedule.initialize(world).expect("the sim schedule builds");
            let graph = schedule.graph();
            let set = |set: bevy::ecs::schedule::InternedSystemSet| {
                NodeId::Set(graph.system_sets.get_key(set).expect("a registered set"))
            };
            let acquirers = graph
                .systems_in_set(SystemSet::intern(&ambition_combat::capture::CapturesAcquired))
                .expect("the shipped sim schedule installs capture acquisition");
            assert_eq!(acquirers.len(), 1, "capture acquisition installs once");
            let acquirer = NodeId::System(acquirers[0]);
            assert!(
                graph.hierarchy().graph().contains_edge(set(CombatSet::Settle.intern()), acquirer),
                "capture acquisition is not in `Settle`: before `Resolve`, a grab \
                 ends the captive's move and takes away its same-tick hit"
            );
            assert!(
                graph
                    .dependency()
                    .graph()
                    .contains_edge(set(ambition_combat::capture::GrabInterruptionApplied.intern()), acquirer),
                "capture acquisition is not ordered after the grab interruption"
            );
        });
    }

    #[test]
    fn the_shipped_engine_runs_the_rules_that_read_versus_data() {
        use ambition_characters::actor::{BodyHealth, Health, Invulnerability};

        let mut app = App::new();
        app.add_plugins(bevy::MinimalPlugins);
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.add_plugins(crate::PlatformerEnginePlugins::fixed_tick());
        let sim = app.sim_schedule();
        let world = app.world_mut();
        world.resource_scope::<Schedules, _>(|world, mut schedules| {
            let schedule = schedules.get_mut(sim).expect("the sim schedule exists");
            schedule.initialize(world).expect("the sim schedule builds");
            for (set, rule) in [
                (
                    bevy::ecs::schedule::SystemSet::intern(
                        &ambition_combat::footstool::FootstoolsClaimed,
                    ),
                    "claim_footstools",
                ),
                (
                    bevy::ecs::schedule::SystemSet::intern(
                        &ambition_combat::stocks::RespawnGraceTicked,
                    ),
                    "tick_respawn_grace",
                ),
                (
                    bevy::ecs::schedule::SystemSet::intern(
                        &ambition_combat::ledge_trump::LedgeTrumpsResolved,
                    ),
                    "resolve_ledge_trumps",
                ),
            ] {
                let installed = schedule
                    .graph()
                    .systems_in_set(set)
                    .map(|systems| systems.len())
                    .unwrap_or(0);
                assert_eq!(
                    installed, 1,
                    "the shipped sim schedule installs `{rule}` {installed} time(s), not once"
                );
            }
        });

        let mut health = BodyHealth::new(Health {
            current: 10,
            max: 10,
            invulnerable: Default::default(),
        });
        health
            .health
            .invulnerable
            .set(Invulnerability::RESPAWN, true);
        let body = app
            .world_mut()
            .spawn((health, ambition_combat::stocks::RespawnGrace { remaining: 2.0 }))
            .id();
        app.world_mut()
            .entity_mut(body)
            .remove::<ambition_combat::stocks::RespawnGrace>();
        assert!(
            !app.world()
                .get::<BodyHealth>(body)
                .expect("still a body")
                .health
                .invulnerable
                .holds(Invulnerability::RESPAWN),
            "a respawn grace spent by a rule kept its reason bit, so the fighter \
             stays untouchable"
        );
    }
}

/// A resolver closure that carries a snapshot of the authored sheets.
///
/// Cloned rather than borrowed because the resolver outlives any system that
/// could lend it a reference — it is a `Resource` combat reads whenever a strike
/// resolves. Registration happens at plugin build, so the clone is paid once per
/// change and never per hit.
fn authored_volume_resolver_for(sprite_content: &ambition_sprite_sheet::SpriteContent,
    sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
) -> ambition_combat::authored_volumes::AuthoredAttackVolumeResolver {
    let sheets = sheets.clone();
    let sprite_content = sprite_content.clone();
    ambition_combat::authored_volumes::AuthoredAttackVolumeResolver::from_closure(
        move |catalog, sprite_character_id, animation, collision, drawn_quad, clip_phase| {
            ambition_character_sprites::authored_attack_volume_resolver(&sprite_content,
                &sheets,
                catalog,
                sprite_character_id,
                animation,
                collision,
                drawn_quad,
                clip_phase.map(ambition_entity_catalog::ClipPhase::get),
            )
        },
    )
}

/// Rebuild the resolver when a provider registers a sheet.
///
/// Without this the captured snapshot would be whatever existed at plugin-build
/// time, which is the ordering trap the whole `AuthoredSheets` design avoids
/// elsewhere: a provider added later would resolve volumes from the engine's
/// baked table while resolving everything else from its own sheet.
fn refresh_authored_volume_resolver(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    sheets: bevy::prelude::Res<ambition_sprite_sheet::character::sheets::AuthoredSheets>,
    mut resolver: bevy::prelude::ResMut<
        ambition_combat::authored_volumes::AuthoredAttackVolumeResolver,
    >,
) {
    *resolver = authored_volume_resolver_for(&sprite_content, &sheets);
}
