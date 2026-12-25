//! Runtime schedule vocabulary independent of game content.
//!
//! `SimSchedule` names the Bevy schedule that advances the canonical simulation
//! tick. Presentation, device input, audio, and HUD continue to use the frame
//! schedule.

use bevy::app::App;
use bevy::prelude::*;

pub use ambition_sim_schedule::{
    simulation_pass_is_authoritative, GameplaySimulationRoot, Platformer2dSimulationPhase,
    SimSchedule, SimScheduleExt, SimulationReplayState,
};

/// Declare the mechanical-edit chain — `Propose -> Admit -> Publish`, in
/// `PreUpdate` — for whatever composition is being built.
///
/// ⛔⛤ **ONE ORDERING FACT, AND THREE PLUGINS USED TO SPELL IT.** The rollback
/// host, `ambition_portal2d` and `ambition_dev_tools` each carried a byte-identical
/// `configure_sets` block, because any of them can be installed without the
/// others and each needs the chain to exist. That is a real requirement and the
/// duplication was not: `configure_sets` is idempotent, so the fix is one
/// declaration every installer calls rather than three that must be kept equal
/// by hand. `MechanicalEditSet`'s own doc had already drifted — it said the
/// chain was configured by TWO plugins while three were spelling it.
///
/// ⚠ **IT DELIBERATELY DOES NOT NAME THE ADVANCE.** *"This chain must complete
/// before the simulation advances"* is a fact about a host that HAS a timeline;
/// a composition with no rollback host has no `RunGgrsSystems` to be before, and
/// naming it here would make this function unusable by the two plugins that do
/// not depend on the rollback crate. The rollback host adds that one edge beside
/// this call, and
/// `the_mechanical_edit_chain_completes_before_the_timeline_advances`
/// (`ambition_platformer2d_rollback_ggrs::session::tests`) holds the whole
/// four-node order with a reachability control.
///
/// ⛔ It lives here rather than beside the sets in `ambition_platformer2d_core`
/// because that crate takes `bevy_ecs` and not `bevy_app` on purpose — it has no
/// `App` to configure and no `PreUpdate` to name.
pub fn configure_mechanical_edit_sets(app: &mut App) {
    app.configure_sets(
        bevy::app::PreUpdate,
        (
            ambition_platformer2d_core::MechanicalEditSet::Propose,
            ambition_platformer2d_core::MechanicalEditSet::Admit,
            ambition_platformer2d_core::MechanicalEditSet::Publish,
        )
            .chain(),
    );
}

/// Startup-phase slot for the app's presentation setup (camera, root
/// UI scaffolding). Machinery that must initialize after presentation
/// setup (e.g. audio channel/cue loading) orders `.after(this set)`
/// instead of naming the app's setup system.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct PresentationSetupSet;

/// Startup-phase slot for audio initialization (channel registration, cue
/// loading).
///
/// ⭐ It exists so INSTRUMENTATION can be attached from outside. The audio
/// plugin used to bracket its own startup with
/// `ambition_dev_tools::profiling::phase_mark` calls, which made a simulation
/// crate depend on a developer tool to describe itself — the last code residue
/// of the `ambition_dev_tools` carve in `audio/`. A named slot lets the host
/// bracket the same work with the marks that already live beside every other
/// one, and the kernel stops naming a profiler.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct AudioInitSet;

/// Startup-phase slot for the host's SIMULATION setup (room geometry,
/// player spawn, sim registries). The machinery-facing label for "the
/// world exists now": engine/host systems that must initialize after
/// the sim world is set up (e.g. attaching input components to the
/// spawned player) order `.after(this set)` instead of naming the
/// host's setup system — the same inversion as [`PresentationSetupSet`].
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct SimulationSetupSet;

/// Slot inside [`PlayerInputSet::ControlGate`] where the content layer inserts per-boss
/// steering systems (e.g. the cut-rope boss tracking its anvil). It runs after the
/// boss brain and after the blank of held bodies, so a script overrides the brain.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct BossSteerSlot;

/// The point where a brain's own attack request is readable. A domain whose
/// brain asks for an attack through its own intent (a boss pattern asks for a
/// profile) publishes it in this set. The actor kernel places the set after
/// [`ActorDecisionSet::Publish`] and before [`PlayerInputSet::ControlGate`],
/// and the readers inside the gate ([`BossSteerSlot`], the limb router) order
/// after it. The domain names the set and the kernel names no domain.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct AttackIntentsPublished;

/// The phases inside [`Platformer2dSimulationPhase::Combat`], and the content slots between
/// them.
///
/// The engine owns the combat spine — trigger, playback, materialize, resolve,
/// settle — and named content hangs on [`Self::ContentSpecials`] /
/// [`Self::ContentFlavor`] instead of being registered inline by the app.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum CombatSet {
    /// Intent becomes a started move. Cooldowns decay, an attack gesture
    /// resolves to a verb, and a moveset move begins — for a player body and for
    /// a boss alike.
    Trigger,
    /// The move clock advances and its volumes open and close. Strike volumes
    /// are spawned and retired here, timed events fire, and the `BodyMelee`
    /// read-model is projected back for every consumer that still reads it.
    Playback,
    /// Declarations become entities. Effects execute, projectiles spawn and
    /// step, summons and programmatic actor spawns materialize. The phase that
    /// exists because a thing must EXIST before it can hit anything — the reason
    /// projectile presentation is stamped here rather than inherited later.
    Materialize,
    Resolve,
    /// Post-damage bookkeeping. Victim staging and mount/rider link
    /// enforcement — everything that reads this tick's damage outcome rather than
    /// producing it.
    Settle,
    /// Per-boss special-attack Techniques (content-owned). Sits inside
    /// [`Self::Materialize`]: a special dispatched this frame reaches its content
    /// technique THIS frame.
    ContentSpecials,
    /// Post-damage encounter flavor (content-owned). Sits between
    /// [`Self::Resolve`] and [`Self::Settle`], so it observes this frame's
    /// alive-flag transitions before the bookkeeping runs.
    ContentFlavor,
}

/// Systems that may run only while the mode allows gameplay.
///
/// ⭐⭐ ONE CONDITION, NOT EIGHTY-FOUR. Bevy evaluates a system's run condition
/// once PER SYSTEM per schedule run, and a SET's once per run however many
/// systems the set holds. `gameplay_allowed` was attached to 84 systems
/// individually, so a frame that simulated two bodies asked the same question
/// about `GameMode` 84 times and got the same answer every time.
///
/// ⛔ MEMBERSHIP IS THE GATE — do not also write `.run_if(gameplay_allowed)` on
/// a system in this set. The condition would be evaluated twice and mean
/// nothing more the second time.
///
/// ⚠ THIS SET CARRIES ITS CONDITION FROM `configure_platformer2d_simulation_phases`.
/// A composition that registers these systems without calling that function
/// leaves the set unconditioned, which does not fail to compile and does not
/// fail loudly — it silently runs gameplay systems at a menu. That is what
/// `the_gameplay_gate_is_carried_by_the_set` guards.
///
/// It is deliberately NOT nested in [`GameplaySimulationRoot`]: that set answers
/// a different question (which SESSION owns the simulation), the two gates are
/// independent, and a system may need one without the other.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct GameplayGated;

/// The tick's CLOCK: advance the timeline, apply the time scale, publish
/// `WorldTime` and its `SimDt` mirror. Inside [`GameplaySimulationRoot`] and
/// ahead of [`Platformer2dSimulationPhase::CoreSimulation`].
///
/// A system that reads time for THIS tick orders after it — the gravity-zone
/// snapshot oscillates zones by `SimDt` ahead of the core phases, and with the
/// clock inside `PlayerInput` it advanced them by the previous tick's dt. A
/// system ahead of the core phases that reads the clock and does NOT belong to
/// the new tick (narrative input released against the last tick) orders
/// before it, explicitly: left unordered, a reader and the clock's writer would
/// race. A system that touches no clock state needs no edge, and should not get
/// one — each edge also moves a command sync point.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct SimClockHead;

/// Ordered semantic phases inside [`Platformer2dSimulationPhase::PlayerInput`].
/// Cross-crate consumers order against these sets rather than leaf systems.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum PlayerInputSet {
    /// This frame's device input reaches the canonical slot model: timers,
    /// interaction buffer, the controlled subject and `SlotControls`. The
    /// input-stream recorder runs before this set, at the admitted cut. No input
    /// state is copied onto bodies.
    Device,
    /// Content-declared character data lands on the body — a registered
    /// `CharacterDefinition`'s moveset and silhouette — BEFORE the persona is
    /// constructed from it. Its own phase because the dependency is real:
    /// [`Self::Persona`] treats what this projects as its baseline.
    CharacterProjection,
    /// Body geometry follows the character the body now is: the collision box,
    /// quad and offset a sheet-authored body wears are derived from the
    /// `SpritePosedBody` that [`Self::CharacterProjection`] inserts, so on a
    /// recharacterization tick they must be derived AFTER it lands, and before
    /// anything decides crouch or stand against them.
    PosedGeometry,
    /// The canonical persona derive: action set, moveset and identity kit built
    /// together, with equipment grants overlaid. The phase most external code
    /// wants to order against, and the one that was hardest to name before.
    Persona,
    /// The universal-brain seam: this frame's slot input becomes each controlled
    /// body's `ActorControl`.
    Brain,
    /// Everything that may VETO or rewrite a published control frame — worn-kit
    /// gating, a sustained shield.
    ///
    /// ⛔⛔ IT DOES NOT LIVE IN `PlayerInput`, whatever this enum is called.
    /// Control is published TWICE — a possessed body's in [`Self::Brain`], an
    /// autonomous body's in the actor decision chain a phase later — and a
    /// restriction over control has exactly one legal home: after the LATER of
    /// them. This set is placed in `WorldPrep` between publication and
    /// integration; a copy that ran here would run before every AI frame in the
    /// world, which is why every restriction used to be registered twice (D202).
    ControlGate,
    /// Body-mode policy (crouch / morph / climb) and the actor pose sync, both
    /// of which consume the finished control frame. Placed beside
    /// [`Self::ControlGate`] and for the same reason.
    BodyMode,
}

/// Ordered semantic phases inside [`Platformer2dSimulationPhase::Progression`].
/// Boss advance and hazards remain separate because encounter lifecycle slots lie between them.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProgressionSet {
    /// Boss encounters advance: mount-death notification, encounter + entity
    /// sync, and the participant-liveness refresh that ends with
    /// `update_encounter_progress`. Everything that DECIDES what the encounter
    /// is this frame.
    BossAdvance,
    /// Encounters reduce this tick's commands and participant liveness to
    /// their phases, and publish which encounters are cleared. The encounter
    /// domain's reducer runs here; its effect adapters order after its
    /// `EncounterLifecycleSet`.
    Encounters,
    /// What the advanced encounter then DOES: falling hazards, encounter
    /// scripts, death payloads, and the phase-transition feedback that closes
    /// the boss group.
    BossHazards,
    /// A game's slot for what reacts to an encounter's resolution, after the
    /// payloads are released and before the quest pump (the cut-rope victory
    /// NPC). The engine puts nothing here.
    EncounterVictory,
    /// Push and apply quest events.
    Quest,
    /// A game's slot for quest-completion effects, after the quest pump and
    /// before the room's metadata and music sync (authored completion
    /// rewards). The engine puts nothing here.
    QuestReward,
    /// Room metadata, music request and portal phase timers — the world catching
    /// up with the progression that just happened.
    WorldSync,
    /// Map-menu visit tracking and the map's own save mirror. Last, because the
    /// dev inspector mirror anchors after it.
    Map,
}

/// Detect, apply, and reset phases inside
/// [`Platformer2dSimulationPhase::RoomTransition`]. Hosts that replace
/// transition policy join the [`Self::Apply`] slot.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum RoomTransitionSet {
    /// Has a transition been requested? Edge/door/walk detection publishes the
    /// intent; nothing has moved yet.
    Detect,
    Apply,
    /// Per-room feature reset over the unified actor cluster, once the
    /// transition has committed. `ContentRoomResetSet` follows it, and generic
    /// plugins (gravity, portal) order against that SET rather than against any
    /// content system.
    Reset,
}

/// The travelled-path contract, inside
/// [`Platformer2dSimulationPhase::PlayerSimulation`]: when a body's
/// `SweepSample` is the whole of this tick's travel, and who reads it then.
///
/// Integration and the constraints after it ([`WorldPrepSet`]) run a phase
/// earlier. A movement authority in THIS phase that moves a body along a path —
/// a carry or a pull (`carry_body`, `constrain_body_pose`) — joins
/// [`Self::Carry`]. An authority whose effect DEPENDS on the pose the carries
/// left — portal straddle eviction asks whether the body's current box
/// straddles a closing plane — joins [`Self::Constrain`], after every carry:
/// two carries commute, a carry and a pose test do not. Once `Constrain` has
/// run the path is settled:
///
/// - [`Self::Contacts`] reads it as travel that can touch something (hazards);
/// - [`Self::Crossing`] reads it as travel through a boundary (portal CCD), and
///   a crossing may then collapse the sample, which is why it comes last. Room
///   boundaries are read in `RoomTransition`, a phase later.
///
/// A HELD pose written after these readers — a new captive snapped into its
/// captor's hands in `Combat`, a scripted slide in `GameplayEffects` — is not
/// travel this contract observes: the holder owns where that body is, and the
/// next tick's path starts from it.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum BodyPathSet {
    Carry,
    Constrain,
    Contacts,
    Crossing,
}

/// Movement-order anchors inside [`Platformer2dSimulationPhase::WorldPrep`].
/// Consumers can state whether they run before or after body integration.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum WorldPrepSet {
    BeforeIntegrate,
    /// The ONE movement phase for every non-boss sim body: actor bodies and
    /// the home/player body integrate through the same engine entry.
    Integrate,
    AfterIntegrate,
    /// Shared body-contact damage pass. It is deliberately not chained after
    /// [`Self::AfterIntegrate`]; consumers add only the edge they require.
    /// Stomp resolution, for example, must precede this pass so a resolved enemy
    /// does not also damage the stomper.
    ContactDamage,
}

/// The set the moving platforms advance in, inside
/// [`WorldPrepSet::BeforeIntegrate`]: after it, every platform has this
/// tick's pose. A reader of a host's pose for this tick (a portal riding a
/// plank) runs after it. One member, so `.after` waits for nothing else.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct MovingPlatformsAdvanced;

/// Public schedule labels for held-item and ground-item simulation.
/// The set `rebuild_feature_ecs_world_overlay` runs in, so a consumer can order
/// against a NAME instead of against a function in the actor kernel.
///
/// ⭐ IT LIVES HERE, NOT IN THE ACTOR KERNEL, and the evidence is older than the
/// encounter carve that finally moved it. Ordering edges outside the
/// monolith name this set — `ambition_content`'s `bosses`, and one each in the
/// Mary-O and Sanic demos (the falling-sand room's two were deleted with it,
/// 2026-10-11) — and to say WHEN their own systems run they had to name
/// `ambition_platformer2d_actor`, or the facade's `actors` alias for it.
/// ⛔ AND TWO MORE COULD NOT NAME IT AT ALL: `ambition_combat::hazards` and
/// `ambition_damage` each describe this set in PROSE, citing it as the precedent
/// for publishing a one-member set *"a general crate consumed by content owed
/// its consumers a name to order against and did not have one"* — and then each
/// had to invent its own set instead, because the one they were citing was
/// unreachable. The set held up as the example of publishable vocabulary was the
/// one nobody outside could speak.
///
/// ⚠ IT HOLDS THE REBUILD AND [`OverlaySlot`], AND NOTHING ELSE. The slot is
/// the domain geometry the rebuild made itself until the domains took it out
/// (a breakable's block), so `.after(set)` waits for the same work as before.
/// Do not put `advance_hazards`, beside it in the chain, in this set: then
/// `.after(set)` would be STRICTER than the `.after(rebuild_feature_ecs_world_overlay)`
/// it replaced, because consumers would also wait for hazards. That equivalence
/// let the swap go into a rollback-critical chain with no judgement call about
/// its order.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct FeatureWorldOverlaySet;

/// Every system that adds geometry to the collision overlay after
/// [`FeatureWorldOverlaySet`] clears it: lock walls, arena gates, broken
/// bricks and monitors, settled sand.
///
/// The overlay is the collision world's dynamic half, and a body that moves or
/// decides against it must read the overlay of THIS frame. So the rebuild and
/// this set both run before [`ActorDecisionSet::Targeting`], the first
/// `WorldPrep` phase that reads the overlay; brains, body modes and
/// integration all follow it. A contributor joins this set and does not order
/// against the rebuild itself: the set states both edges once.
///
/// Without the edge, the executor chose an order. After a room commit, a body
/// could integrate against the overlay of the room the player had just left,
/// and adding one unrelated system could flip which answer it got.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct FeatureWorldOverlayContributions;

///
/// Consumers order against these sets rather than concrete system functions,
/// which keeps cross-subsystem dependencies stable while item pickup keeps
/// moving out of the actor kernel.
///
/// ⭐ IT LIVES HERE, NOT IN THE ACTOR KERNEL, for the same reason
/// [`ActorDecisionSet`] does: two crates outside the monolith order against it
/// (`ambition_platformer2d_runtime`'s portal schedule and `ambition_content`'s
/// portal plugin), and while it was `items::pickup`'s they had to name the
/// monolith to say WHEN their own systems run. A schedule label that other
/// packages must speak is vocabulary, not implementation.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum ItemPickupSet {
    /// Held-item pickup/use/throw plus ground-item physics.
    CoreHeldItems,
    /// Bombs, gravity grenades, and other effects armed by thrown items.
    ThrownItemEffects,
    /// Wielded movement/combat abilities and ability cooldown maintenance.
    WieldedAbilities,
}

/// Ordered stages for a loose item's physical life in the world, inside
/// [`Platformer2dSimulationPhase::PlayerSimulation`].
///
/// ⛔⛔ THE CARVE THAT CREATED `ambition_world_items` LOST THIS ORDERING, and the
/// loss was invisible. `step_item_motion` / `collect_world_items` used to sit in
/// [`ItemPickupSet::CoreHeldItems`] — nested in `PlayerSimulation`, `.after`
/// [`crate::lifecycle::BodyCustodySettled`] — and came out registered only
/// `.in_set(GameplayGated)`. That set answers a DIFFERENT question, and says so
/// in its own doc comment: gameplay MODE, not which session owns the
/// simulation. So the carved systems ran without session authorization and
/// without a phase edge, and a schedule that never advanced `SimTick` could
/// still move an item.
///
/// ⭐ IT IS VOCABULARY HERE RATHER THAN A DEPENDENCY ON THE KERNEL. Naming
/// `ItemPickupSet` from `ambition_world_items` would put the monolith back in
/// the carved crate's ordering, and relying on the kernel's plugin to configure
/// these sets first would make correctness depend on plugin insertion order.
/// The owning plugin configures these itself, against labels both packages
/// already speak.
///
/// [`PreCollect`](Self::PreCollect) is an extension slot with no systems of its
/// own: a rule that must veto or amend a collection — Mary-O refusing a weaker
/// form, say — belongs between motion and collection, in the SAME schedule, not
/// on a cross-schedule `.before()` edge that orders nothing.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum WorldItemSet {
    /// A loose item advances to where it is this tick.
    Motion,
    /// Extension slot: rules that decide whether a touch may collect.
    PreCollect,
    /// Touch-to-collect resolves against the position motion just produced.
    Collect,
}

/// The ordered steps of one tick of the PRESSED held-item domain — what
/// [`ItemPickupSet::CoreHeldItems`] is made of, so a system that is not the
/// domain's can say WHERE in the chain it runs without naming a leaf function.
///
/// ⭐ WRITTEN DOWN AHEAD OF THE CARVE, not after it. The kernel's
/// `ItemPickupSimulationPlugin` registered thirteen systems as ONE `.chain()`
/// in which the domain's own steps were interleaved with a shrine, a gun and a
/// match spawn from other modules, each in a load-bearing place ("BEFORE the
/// pickup, and that placement is load-bearing"; "before the physics that
/// settles it"). A carve that moved the domain's systems and left the others
/// would have had to choose between dropping those edges and having the carved
/// crate name the kernel — the exact fork `ambition_world_items` lost its phase
/// to (D33 rule, `actor-monolith-decomposition.md`). These steps are the third
/// answer: the domain's plugin chains its steps and owns the set; anything
/// else attaches `.after`/`.before` a STEP. The guard
/// (`held_item_steps_are_a_chain_and_the_attached_systems_sit_where_they_say`)
/// asserts membership and order by shape, never by system name.
///
/// [`Release`](Self::Release) runs first because it reads a hand that has
/// already settled and must never mistake an item the pickup takes THIS tick
/// for one nobody is holding; [`Settle`](Self::Settle) precedes
/// [`Physics`](Self::Physics) so an item whose support moved goes with it this
/// tick; [`Residency`](Self::Residency) is last so it sees the custody the tick
/// actually settled on.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum HeldItemStep {
    /// A released/thrown item nobody holds returns to the world.
    Release,
    /// An empty hand takes an overlapping item.
    Pickup,
    /// The held item is USED (a ranged fire, a swing).
    Use,
    /// The held item leaves the hand.
    Throw,
    /// Loose items re-validate their support before they move.
    Settle,
    /// Loose items move.
    Physics,
    /// Residency and the whereabouts ledger follow the custody just settled.
    Residency,
}

/// The ordered steps inside [`HeldItemStep::Residency`], so a producer of the
/// whereabouts ledger that is not the item domain's (a body's whereabouts,
/// Q38) says where it runs without naming the item domain's systems.
///
/// [`Follow`](Self::Follow) first: residency follows the custody just settled.
/// [`Record`](Self::Record): each producer writes where a carried occurrence
/// came to rest, and what lives away from its authored room. The producers
/// write disjoint ids, and a placement is an upsert per id, so they need no
/// order among themselves. [`Project`](Self::Project) last: the custody leg is
/// republished, which retracts the `InCustody` row that is a producer's
/// evidence that the occurrence was carried.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum ResidencyStep {
    Follow,
    Record,
    Project,
}

/// Ordered authority boundaries for one autonomous actor decision, inside
/// [`Platformer2dSimulationPhase::WorldPrep`].
///
/// These are deliberately coarser than individual systems. The contract is
/// semantic: targeting settles first, eligibility/projections are prepared,
/// observations are frozen, reaction clocks advance, decision produces plain
/// intent values, and only then does publication mutate `ActorControl`.
/// Movement begins after the whole chain, through [`WorldPrepSet`].
///
/// ⭐ IT LIVES HERE, NOT IN THE ACTOR KERNEL, SO AN INSTRUMENT CAN NAME IT.
/// The kernel still CONFIGURES the chain — where these sets sit in the sim
/// schedule is its business and moved nowhere. But a census that bills a tick
/// to `Targeting` versus `Decide` has to order a system between two of them,
/// and `ambition_dev_tools` may not name the monolith
/// (`engine.ambition_dev_tools-source-purity`). While the enum was
/// `pub(crate)` in the kernel, the only crate that could install those marks
/// was the kernel — so the simulation package carried a registration for a
/// developer facility, which is the anti-god rule the dev-tools carve exists
/// to undo. Publishing the VOCABULARY downward is the same inversion
/// [`AudioInitSet`] already made for the startup profiler's brackets.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum ActorDecisionSet {
    Targeting,
    Prepare,
    Observe,
    Decide,
    Publish,
}

/// Ordered possession, host extension, and outcome phases inside
/// [`Platformer2dSimulationPhase::PlayerSimulation`].
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum PlayerSimulationSet {
    /// Who is driving which body. Possession triggers and releases; a target
    /// that stopped existing hands control back.
    Possession,
    /// Host extension slot after possession settles and before damage lands.
    PostPossession,
    /// This frame's damage and death facts applied to the player body.
    /// Includes the kernel's own death path (pit, drown, tile hazard), which
    /// never reaches the hit resolver and publishes here instead.
    Outcome,
}

/// Ordered phases inside [`Platformer2dSimulationPhase::FeatureInteraction`]. The host
/// chains these sets to encode a total cross-domain order and preserve Bevy's deferred-command
/// sync points; [`Self::SwitchIndex`] therefore observes all preceding switch mutations.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum FeatureInteractionSet {
    /// The narrative running out of lines is an INPUT to the simulation, and
    /// it lands before anything judges the conversation for separation —
    /// otherwise a conversation that ended this frame gets barked about on its
    /// way out.
    NarrativeIntake,
    /// Somebody pressed Interact: actors and switches. The phase that OPENS
    /// a conversation, which is why [`Self::Continuity`] may not precede it.
    Actuate,
    /// The break rule. AFTER [`Self::Actuate`]: a dialogue opened this
    /// frame must not be judged for separation before the bodies that opened it
    /// have been read. Both use the same `strict_intersects` reach, so a
    /// conversation cannot begin and immediately break.
    Continuity,
    /// Cast after continuity so a cut-bark is published on the same tick.
    /// Continuity decides when to bark; the cast decides what to say.
    CutBarkCast,
    /// The hold, PROJECTED — whatever [`Self::Continuity`] decided (a break,
    /// a body that stopped existing, or nothing at all), the world is made to
    /// match the authority on the same frame. it is not a "release": it both
    /// takes and releases the hold, because a projection that only let go would
    /// be a second rule about when to hold.
    HoldProjection,
    /// Interactable world objects: chests opening, breakables breaking,
    /// falling chests falling, and the save → switch mirror. Downstream of
    /// [`Self::Actuate`] because that is what opens a chest.
    WorldObjects,
    /// The encounter switch index, rebuilt last. It is a cache of
    /// `SwitchFeature` and the save's switch map, so it must observe every
    /// switch mutation this phase makes — the Interact toggle in
    /// [`Self::Actuate`] — or the encounter arms a frame late off a stale index.
    SwitchIndex,
}

/// The place in [`FeatureInteractionSet::WorldObjects`] where a world object
/// breaks: after this tick's chests open, so a break's reward drops after
/// them, and before a collected pickup regrows, so a respawn is mirrored
/// before the returns read their records. The host orders its chest and
/// regrowth systems around it and the breakables domain joins it, so neither
/// names the other's systems.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct BreakSlot;

/// Where a domain adds its geometry to each live room's collision overlay:
/// in [`FeatureWorldOverlaySet`], after the host has cleared the overlay and
/// added its own rebound surfaces, and before the host's next system reads
/// the world. The host orders it and a domain joins it, so neither names the
/// other's systems.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct OverlaySlot;

/// Where a world object takes this tick's hits, in [`CombatSet::Resolve`]:
/// after the bodies have taken theirs, and before the spoils of a defeat
/// drop and the attacker's move learns what landed. A hit on a body and a
/// hit on an object read different fields of the attacker's move (each its
/// own repeat-hit keys), so the bodies go first for all of the tick's hits.
/// The host orders its hit drain around it and the breakables domain joins
/// it, so neither names the other's systems.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct ObjectHitSlot;

/// Where a world object states whether a shot strikes it this tick
/// (`components::StruckByShots`), in [`CombatSet::Materialize`] before the
/// projectile step reads it. The host orders the step after it and a domain
/// joins it, so neither names the other's systems.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct ShotTargetSlot;

/// Run condition for systems that may advance gameplay only in [`GameMode::Playing`].
pub fn gameplay_allowed(mode: Res<State<GameMode>>) -> bool {
    mode.get().allows_gameplay()
}

/// Run condition for the detection of a room crossing: play, and a talk that
/// does not stop the world, in which a train can carry a talker out of the
/// room.
pub fn crossings_allowed(mode: Res<State<GameMode>>, dialogue_policy: Option<Res<DialogueStopsTheWorld>>) -> bool {
    match mode.get() {
        GameMode::Dialogue => !dialogue_policy.is_some_and(|policy| policy.0),
        mode => mode.allows_gameplay(),
    }
}

/// Run condition for modes that stop simulation time. Dialogue follows
/// [`DialogueStopsTheWorld`].
pub fn gameplay_suspended(
    mode: Res<State<GameMode>>,
    dialogue_policy: Option<Res<DialogueStopsTheWorld>>,
) -> bool {
    mode.get()
        .stops_the_world(dialogue_policy.map(|p| *p).unwrap_or_default())
}

/// Coarse gameplay/session mode used to gate simulation and gameplay input.
#[derive(States, Debug, Clone, Copy, Eq, PartialEq, Hash, Default, Reflect)]
pub enum GameMode {
    /// Normal gameplay: controlled actors, NPCs, enemies, hazards, room
    /// triggers, and pickups may consume gameplay inputs and advance
    /// simulation time.
    #[default]
    Playing,
    /// Simulation is stopped, but pause/menu input and developer tools remain
    /// responsive. Gameplay actions are deliberately not converted into an
    /// engine `InputState` while this mode is active.
    Paused,
    /// Text-driven interaction mode.
    Dialogue,
    /// Scripted room-load or transition-presentation mode.
    RoomTransition,
    /// Scripted cutscene or set-piece mode.
    Cutscene,
}

/// Whether dialogue freezes simulation time.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DialogueStopsTheWorld(pub bool);

impl GameMode {
    /// Whether GAMEPLAY INPUT may route this frame.
    pub fn allows_gameplay(self) -> bool {
        matches!(self, Self::Playing)
    }

    /// Whether the simulation clock freezes in this mode. Pause, room transition,
    /// and cutscene always freeze; dialogue follows [`DialogueStopsTheWorld`].
    pub fn stops_the_world(self, dialogue_policy: DialogueStopsTheWorld) -> bool {
        match self {
            Self::Playing => false,
            Self::Dialogue => dialogue_policy.0,
            Self::Paused | Self::RoomTransition | Self::Cutscene => true,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::Dialogue => "dialogue",
            Self::RoomTransition => "room-transition",
            Self::Cutscene => "cutscene",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_gameplay_only_in_playing() {
        assert!(GameMode::Playing.allows_gameplay());
        assert!(!GameMode::Paused.allows_gameplay());
        assert!(!GameMode::Dialogue.allows_gameplay());
        assert!(!GameMode::RoomTransition.allows_gameplay());
        assert!(!GameMode::Cutscene.allows_gameplay());
    }

    #[test]
    fn default_is_playing() {
        assert_eq!(GameMode::default(), GameMode::Playing);
    }

    #[test]
    fn gameplay_suspended_is_complement_of_allowed() {
        for mode in [
            GameMode::Playing,
            GameMode::Paused,
            GameMode::Dialogue,
            GameMode::RoomTransition,
            GameMode::Cutscene,
        ] {
            assert_eq!(mode.allows_gameplay(), !gameplay_suspended_for_value(mode));
        }
    }

    #[test]
    fn labels_are_unique_and_non_empty() {
        let labels = [
            GameMode::Playing.label(),
            GameMode::Paused.label(),
            GameMode::Dialogue.label(),
            GameMode::RoomTransition.label(),
            GameMode::Cutscene.label(),
        ];
        for label in labels {
            assert!(!label.is_empty());
        }
        let unique: std::collections::HashSet<_> = labels.iter().collect();
        assert_eq!(unique.len(), labels.len(), "labels must be unique");
    }

    fn gameplay_suspended_for_value(mode: GameMode) -> bool {
        !mode.allows_gameplay()
    }
}
