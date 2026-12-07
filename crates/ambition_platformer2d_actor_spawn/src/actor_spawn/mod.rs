//! Actor spawn helpers for ECS feature entities.
//!
//! This module covers bosses, hostile enemies, peaceful NPC actors, dynamic
//! boss minions, and encounter mobs. Static pickups/chests/breakables live in
//! `spawn_static.rs`; composite mount/rider fan-out lives in `spawn_mounts.rs`.

// ⭐⭐ TWO LEAVES CAME DOWN WITH THE PRIMITIVES, and they are the free third of
// F1's residual edge. Measured before moving: `brain_builders.rs` (926 lines) and
// `conversion.rs` (274) make ZERO `crate::` references between them, so neither
// was holding the feature layer up — they were simply filed next to their first
// caller. `conversion` uses `brain_builders`, so they travel as a pair.
//
// ⛔ AND TWO THINGS WENT BACK UP (2026-09-07 review of the carve): the live
// cluster view (`actor_clusters`) and everything that mutates an already-spawned
// body — `provoke_actor_in_place`, the fighter-ladder projection, the
// dismounted-rider rebuild — are the actor KERNEL's. This crate keeps the
// builders those roads call. See the crate root doc.
//
// ⛔ THE TEST OF WHETHER SOMETHING BELONGS HERE IS NOT "the primitives call it".
// It is "does it name anything above this layer": a helper that needs a
// construction plan or a feature system belongs where it is and the primitives
// should stop calling it instead.
pub mod npc_policy;
// ⭐ THE CHARACTER SPAWN PLAN CAME DOWN TOO. Measured before moving: it makes
// no `super::` reference and its only `crate::` dependency is
// `character_runtime`, which this module already needs — so it added no edge
// here and removed three from `actor_spawn -> features`. It is the mechanism a
// primitive uses to place a body, not a feature system: nothing in it reads a
// message, owns a schedule slot or consumes a construction plan.
pub(crate) mod character_spawn_plan;
pub mod brain_builders;
pub mod conversion;

// ⭐⭐ EVERY DEPENDENCY NAMED, BECAUSE `use super::*` IS WHAT HID THE LAYER.
// While this file lived under `features::ecs` it inherited that module's whole
// scope, so nothing in it announced which parts of the feature layer it actually
// needed — and a file whose dependencies are invisible cannot be argued about.
// The list below IS the argument: these are spawn primitives, and what they
// reach for is bundles, brains and component snapshots, never a construction
// plan, a receipt or a request builder.
// ⛔ THE DEFINITION AGAIN. `boss_component_snapshot` is
// `ambition_boss_encounter::ecs::sync`'s — a crate below this one — and
// `features::ecs` re-exports it. Second of the thirteen that turned out to be a
// re-export rather than a dependency.
use ambition_boss_encounter::ecs::boss_component_snapshot;
// ⛔⛔ THE DEFINITION, NOT THE RE-EXPORT. `HeldItem` lives in
// `ambition_combat::held_items` — a crate BELOW this one — and
// `features::ecs` merely re-exports it. Naming the re-export made these
// primitives depend on the feature layer for a type the feature layer does not
// own, which is three of the thirteen references F1 still has to remove and
// costs nothing to fix. ⇒ A re-export hides where a thing lives, and a
// dependency drawn through one is an edge to a module that owns nothing in it.
use ambition_combat::held_items::HeldItem;
// ⛔ THE MODULE, NOT THE RE-EXPORT — third time today. `actor_bundles` is a
// top-level module now; `features` still re-exports it, and importing through
// that re-export would keep an edge to a module that no longer owns the types.
use crate::actor_bundles::{EnemyActorBundle, FeatureRenderedBundle};
use ambition_platformer2d_core as ae;
// The platformer-strict AABB semantics (edge-touching boxes do not overlap).
use ae::AabbExt as _;
use ambition_platformer2d_shared_tangle::construction::{EntityScope, RootScope};
use ambition_platformer2d_shared_tangle::lifecycle::RoomVisual;
use bevy::prelude::{warn, Commands, Entity};
use ambition_boss_encounter::{BossClusterScratch, BossConfig, BossOverrides, ResolvedBoss};
use ambition_characters::actor::character_catalog::CharacterCatalog;
use ambition_characters::actor::limb::LimbSlot;
use ambition_combat::components::{
    ActorAggression, BossPhase, CenteredAabb, DeathBeat,
    DamageableVolumes, EncounterMob, FeatureId, FeatureName, PogoPolicy,
};
use ambition_platformer2d_interaction::switches::SwitchFeature;
use ambition_platformer2d_core::body_clusters::BodyKinematics;
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, SessionSpawnScope,
};
use bevy::prelude::{Message, Name};

/// Programmatic actor-spawn request — the public seam for dropping a specific
/// actor into a live sim at an arbitrary position WITHOUT authoring an LDtk room.
///
/// Room load is the only other way an actor reaches the world, and it needs a
/// fully-built [`ambition_platformer2d_world::rooms::RoomSpec`] — too heavy for scenario tests and
/// RL/agent scene setup, which both want "put this boss here, step, observe".
/// Writers emit this as a Bevy message; [`apply_spawn_actor_requests`] drains it
/// each frame and materializes the entity through the SAME `spawn_boss` /
/// `spawn_enemy` paths room load uses, so a programmatically-spawned actor is
/// indistinguishable from an authored one (it targets, ticks, takes damage, and
/// resets identically).
///
/// Today's variants cover bosses and hostile enemies — the families with a
/// trivial value-only spawn path. Peaceful NPCs need an
/// [`ambition_interaction::Interactable`] payload, so they stay room-authored
/// until a programmatic use case lands (the "add knobs when use cases land"
/// rule).
#[derive(Message, Clone, Debug, serde::Serialize)]
pub struct SpawnActorRequest {
    /// Stable feature id. Must be unique per live spawn so per-entity systems
    /// (targeting, encounter bookkeeping, save sync) don't collide on identity.
    pub id: String,
    /// Display name. For bosses this also seeds the behavior-profile lookup when
    /// the brain doesn't pin a `PhaseScript:` id — e.g. name `"mockingbird"`
    /// resolves the mockingbird profile via `canonical_boss_id_from`.
    pub name: String,
    /// World-space spawn center.
    pub pos: ae::Vec2,
    /// World-space collision HALF-extent at spawn. A boss whose profile defines
    /// `combat_size` (most do) overrides this for its combat/contact box, and an
    /// enemy archetype's `default_size` usually overrides it too — but it always
    /// seeds the kinematic body size.
    pub half_size: ae::Vec2,
    /// Faction the spawned body takes. Applies to the [`SpawnActorKind::Enemy`]
    /// path; the room-authored path uses `Enemy`. Ignored for [`SpawnActorKind::Boss`],
    /// which is always `Boss`. A spectator duel stages both fighters as plain `Npc`
    /// and lets a mutual `grudge_against` (below) — not a hostile faction — drive the
    /// fight.
    pub faction: ambition_characters::actor::ActorFaction,
    /// Feature id of another actor in the SAME spawn batch this body should hold a
    /// personal grudge against. Resolved post-spawn (once both entities exist) into
    /// an [`ActorAggression::grudge`](ambition_combat::components::ActorAggression),
    /// which drives relational targeting AND authorizes same-faction damage
    /// (`damage_lands`) — the mechanism behind two `Npc` duelists feuding without a
    /// hostile faction. `None`  no grudge (fights on faction lines only).
    pub grudge_against: Option<String>,
    /// Which actor family to materialize.
    pub kind: SpawnActorKind,
}

/// The actor family a [`SpawnActorRequest`] materializes.
#[derive(Clone, Debug, serde::Serialize)]
pub enum SpawnActorKind {
    /// A boss, resolved through the same behavior-profile lookup as a room
    /// `BossSpawn`. `brain` pins the encounter (`PhaseScript { script_id }`) or
    /// falls back to the request `name` (`Dormant` / `Custom` both defer to it).
    /// `overrides` applies the spawn "tweaks Z" (hp / size / phase triggers /
    /// encounter opt-out) — see [`BossOverrides`].
    Boss {
        brain: ambition_entity_catalog::placements::BossBrain,
        overrides: BossOverrides,
    },
    /// A hostile enemy — the same path a room `EnemySpawn` takes.
    Enemy {
        brain: ambition_entity_catalog::placements::CharacterBrain,
        /// WHICH CHARACTER this instantiates, when the caller knows.
        ///
        /// a programmatic spawn may name a character now. It could only name a brain key, so
        /// code that wanted a specific creature had to name the ARCHETYPE that happened to describe
        /// it — and when that creature migrated, the request silently resolved the `combatant`
        /// fallback instead.
        character: ambition_entity_catalog::CharacterId,
    },
}

/// What the durable record says about a body at the moment it is built.
///
/// The CALLER resolves it — the actor kernel from the save it captured for the
/// commit, the programmatic road from the boss domain's reader — because this
/// crate never reads the save. The body is BUILT in this state: a placement the
/// save says died, or a boss placement it says was cleared, starts as the corpse
/// it was left as, rather than alive for a tick until something noticed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordedFate {
    /// Nothing recorded says otherwise, so the body starts as authored.
    AsAuthored,
    /// The record says this body died (or its boss encounter was cleared) and
    /// stays that way.
    Dead,
    /// The record says this person was provoked: they are built hostile, as a
    /// live provocation would have left them.
    Provoked,
}

/// Install the programmatic actor-spawn seam: its message, and its drainer in
/// `CombatSet::Materialize`.
///
/// ⭐ THE MESSAGE IS REGISTERED WHERE IT IS DEFINED, which the composition this
/// moved out of already says in prose eight lines above the block it moved from:
/// *"A writer whose message is registered by a different plugin is a composition
/// that works until somebody composes differently."* The rule was written about
/// `BodyKnockedOut` and then not applied to `SpawnActorRequest`, whose type and
/// whose only drainer both live in this file.
///
/// ⭐ AND THE SET IS THIS CRATE'S FACT. `CombatSet` lives in
/// `ambition_platformer2d_shared_tangle`, which this crate already depends on and
/// already names in `character_runtime` — so nothing about "the drainer
/// materializes, therefore it belongs in `Materialize`" needed a host to know it.
///
/// ⚠ The SCHEDULE stays a parameter, because it is genuinely the composition's:
/// `app.sim_schedule()` is `Update` under one host and the fixed-tick schedule
/// under another, and only a composition knows which.
pub fn install_actor_spawn_requests(
    app: &mut bevy::prelude::App,
    schedule: impl bevy::ecs::schedule::ScheduleLabel,
) {
    use bevy::prelude::IntoScheduleConfigs;
    app.add_message::<SpawnActorRequest>();
    app.add_systems(
        schedule,
        apply_spawn_actor_requests
            .run_if(ambition_platformer2d_core::a_message_waits::<SpawnActorRequest>)
            .in_set(ambition_platformer2d_shared_tangle::schedule::CombatSet::Materialize),
    );
}

/// Drain [`SpawnActorRequest`]s and materialize each actor.
///
/// Phase-4 scope ruling: this is the ONE sanctioned out-of-plan spawn path,
/// and it is for PROGRAMMATIC scene setup only — an RL episode reset, a
/// scenario-test fixture, a dev command. Authored room content must never
/// route through it: room occupants are construction plan rows (provider
/// stagers included, via `RoomContentStagingRegistry`), stamped and verified
/// at the room boundary. A body spawned here carries no plan identity and is
/// invisible to boundary verification by design; the moment such a body needs
/// identity, reconstruction, or relations, it has outgrown this path and
/// belongs in the planner.
///
/// Intentionally UNGATED by `gameplay_allowed`: programmatic scene setup must
/// apply regardless of the coarse `GameMode`, unlike the in-gameplay
/// `apply_summon_effects`. The spawned entity's own systems are still
/// gameplay-gated, so an actor placed during a transition just waits inert
/// until play resumes.
pub fn apply_spawn_actor_requests(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    mut commands: bevy::prelude::Commands,
    mut requests: bevy::prelude::MessageReader<SpawnActorRequest>,
    authored_sheets: bevy::prelude::Res<ambition_sprite_sheet::character::sheets::AuthoredSheets>,
    // `Option`, matching its sibling on the authored path, and the absence is MEANINGFUL rather
    // than defensive: a composition that never registered a character has no such resource at
    // all, and that is exactly the state is about.
    // The running session's frozen cast, or the published one with no
    // session (`SessionCast`).
    prepared: ambition_characters::prepared::SessionCast,
    // The running session's boss catalog, or the published one with no
    // session (`SessionBosses`), as the cast above.
    boss_catalog: ambition_boss_encounter::SessionBosses,
    cleared: ambition_persistence::save::ClearedBossPlacements,
    active_session: Option<bevy::prelude::Res<ActiveSessionScope>>,
) {
    // Collect (feature id, entity, grudge-target id) for the Enemy spawns this batch
    // so a mutual grudge (a staged duel pair) can be cross-wired once both entities
    // exist — `grudge_against` names a foe by id, resolvable only after the whole
    // batch has reserved its entities.
    let mut staged: Vec<(String, bevy::prelude::Entity, Option<String>)> = Vec::new();
    // The stand-in for a composition that registered nothing. Named rather than
    // inlined so the two readings — "no cast published" and "this character is
    // not in the cast" — stay distinguishable at the call site.
    let empty_cast = ambition_characters::prepared::PreparedCharacterRegistry::default();
    let Some(session_scope) = SessionSpawnScope::for_optional_active_session(active_session.as_deref()) else {
        requests.clear();
        return;
    };
    for req in requests.read() {
        // A refused request (`None`) produced NO entity and must not join the
        // grudge batch either — otherwise a phantom id resolves and stamps
        // `ActorAggression` onto nothing.
        // A staged ENEMY is built from `EnemySpawnSpec::new`, whose respawn policy
        // is `UNDESCRIBED_BODY_RESPAWN` — a policy that writes no death record —
        // so only a boss placement can have a recorded fate on this road.
        let fate = match req.kind {
            SpawnActorKind::Boss { .. } if cleared.is_cleared(&req.id) => RecordedFate::Dead,
            _ => RecordedFate::AsAuthored,
        };
        // A boss request without a boss catalog (a composition without the
        // boss domain) reaches `spawn_staged_actor` unresolved and is refused.
        let resolved = match &req.kind {
            SpawnActorKind::Boss { brain, .. } => boss_catalog.get().map(|catalog| catalog.resolve(&req.name, brain)),
            SpawnActorKind::Enemy { .. } => None,
        };
        let Some(entity) = spawn_staged_actor(&sprite_content,
            &mut commands,
            &authored_sheets,
            prepared.get().unwrap_or(&empty_cast),
            resolved.as_ref(),
            session_scope,
            req,
            fate,
        ) else {
            continue;
        };
        if matches!(req.kind, SpawnActorKind::Enemy { .. }) {
            staged.push((req.id.clone(), entity, req.grudge_against.clone()));
        }
    }
    wire_staged_grudges(&mut commands, &staged);
}

/// Materialize one staged actor, or refuse WITHOUT allocating anything.
///
/// The one staged-actor constructor for the programmatic path. The
/// message-driven applier above calls it, and so does an experience's session
/// contents (`SessionContents::stage_actor` in `ambition_platformer2d_provider`),
/// which build the session's own cast inside the session's construction. The
/// `ambition.staged-actor` construction recipe calls [`spawn_staged_actor_into`]
/// directly with a root the plan executor owns. `None` means the request was refused — validation
/// runs BEFORE `spawn_empty`, because a refused request must produce no
/// entity at all: an empty leaked root would still be recorded as a spawned
/// enemy by the caller's batch grudge map and could receive `ActorAggression`
/// through `wire_staged_grudges` (: an in-recipe refusal is too
/// late once the allocation belongs to the caller).
pub fn spawn_staged_actor(sprite_content: &ambition_sprite_sheet::SpriteContent,
    commands: &mut Commands,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    // What a boss request is built from, resolved from the boss catalog by
    // the caller (`BossCatalog::resolve`). `None` for an enemy.
    boss: Option<&ResolvedBoss>,
    session_scope: SessionSpawnScope,
    req: &SpawnActorRequest,
    fate: RecordedFate,
) -> Option<bevy::ecs::entity::Entity> {
    // The programmatic path does not lower through the planner, so it cannot
    // mint a giant's host + two hand rows — refuse a limbed host like
    // every other runtime origin, instead of silently producing a handless
    // host.
    if matches!(req.kind, SpawnActorKind::Boss { .. }) && boss.is_none() {
        bevy::log::error!("staged boss `{}` came without its resolution; refused", req.id);
        return None;
    }
    if let SpawnActorKind::Enemy { character, .. } = &req.kind {
        //  ASK THE CHARACTER, because this path HAS one. The doc on
        // `spec_is_limbed_host` says the runtime refusals cannot be
        // character-aware because *"making the refusal character-aware means
        // giving those paths a placement, which they do not have"* — true of
        // summons and encounter waves, and NOT true here: a staged request has
        // carried a `character` since P1.12. A character that authors a
        // non-giant mount was still being refused by whatever archetype its
        // brain key happened to name.
        if reject_runtime_giant(
            //  ONE question, asked of the CHARACTER. This resolved the
            // character AND the placement's brain key against the roster and
            // merged the two answers, so a body whose character said nothing
            // inherited whatever archetype its brain key happened to name — and a
            // misspelled key inherited the reserved `combatant` row's limb answer.
            // A character is the only thing that states limbs now.
            is_limbed_host(prepared.get(character.as_str())),
            "programmatic staged actor",
            &req.id,
        ) {
            return None;
        }
    }
    let root = commands.spawn_empty().id();
    spawn_staged_actor_into(&sprite_content,
        &mut RootScope::new(commands, session_scope, root),
        authored_sheets,
        prepared,
        boss,
        req,
        fate,
    );
    Some(root)
}

/// Populate a staged actor onto a root the construction executor allocated.
#[allow(clippy::too_many_arguments)]
pub fn spawn_staged_actor_into(sprite_content: &ambition_sprite_sheet::SpriteContent,
    scope: &mut RootScope,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    // What a boss request is built from (see `spawn_staged_actor`).
    boss: Option<&ResolvedBoss>,
    req: &SpawnActorRequest,
    // Applies to whichever body the request builds.
    fate: RecordedFate,
) {
    let aabb = ae::Aabb::new(req.pos, req.half_size);
    match &req.kind {
        SpawnActorKind::Boss { brain, overrides } => {
            let Some(resolved) = boss else {
                bevy::log::error!("staged boss `{}` came without its resolution; refused", req.id);
                return;
            };
            let authored = ambition_platformer2d_world::rooms::Authored::new(
                req.id.clone(),
                req.name.clone(),
                aabb,
                brain.clone(),
            );
            // A runtime-staged boss stands in no authored room: never practice.
            spawn_boss_with_overrides_into(&sprite_content,
                &mut scope.reborrow(),
                resolved,
                prepared,
                authored_sheets,
                &authored,
                overrides,
                fate,
                false,
                None,
            );
        }
        SpawnActorKind::Enemy { brain, character } => {
            // The programmatic path already refused BEFORE allocating the root
            // (`spawn_staged_actor`), so leaving the caller-owned root empty here is deliberate — a
            // plan row left unbuilt is exactly what the room transaction's roster verification
            // exists to flag. Same character-first question as `spawn_staged_actor`'s — the two
            // refusals must agree, or the programmatic path would allocate a root the recipe then
            // refuses to fill.
            if reject_runtime_giant(
                // See the twin above: the character is the only authority on
                // limbs, so the two refusals cannot drift apart.
                is_limbed_host(prepared.get(character.as_str())),
                "programmatic staged actor",
                &req.id,
            ) {
                return;
            }
            let payload = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
                brain.clone(),
                character.clone(),
            );
            let authored = ambition_platformer2d_world::rooms::Authored::new(
                req.id.clone(),
                req.name.clone(),
                aabb,
                payload,
            );
            // Staged outside the authored RoomSpec lists: mark it so the
            // renderer's runtime-visual discovery gives it a sprite, the same as
            // any authored enemy.
            spawn_enemy_with_faction_into(&sprite_content,
                &mut scope.reborrow(),
                authored_sheets,
                prepared,
                //  no placement, so no placement-authored policy. A staged
                // actor is built from a REQUEST rather than from a level, and
                // `EnemySpawnSpec::new` leaves `brain_profile` absent — so an
                // empty registry is the honest value here rather than a
                // borrowed one, and nothing can name into it.
                &ambition_characters::actor::character_catalog::BrainProfileRegistry::default(),
                &authored,
                &[],
                req.faction,
                fate,
            );
            scope.insert(ambition_combat::components::RuntimeStagedActor);
        }
    }
}

/// Cross-wire mutual grudges for a freshly-staged feuding set. `staged` pairs each
/// new entity with the feature id of the foe it should grudge (from
/// [`SpawnActorRequest::grudge_against`]). Each id is resolved against the SAME batch
/// and that fighter's [`ActorAggression`](ambition_combat::components::ActorAggression) is stamped with a
/// grudge against its rival — so two same-faction `Npc` duelists hunt AND damage each
/// other (relational targeting + the `damage_lands` override) without either being
/// re-tagged a hostile faction. An unresolved id is skipped (grudge stays `None` → the
/// actor fights on faction lines only). Re-inserting `ActorAggression` is safe: the
/// fighters spawn `hostile()` already, so this only adds the grudge.
pub(super) fn wire_staged_grudges(
    commands: &mut bevy::prelude::Commands,
    staged: &[(String, bevy::prelude::Entity, Option<String>)],
) {
    use std::collections::HashMap;
    let by_id: HashMap<&str, bevy::prelude::Entity> =
        staged.iter().map(|(id, e, _)| (id.as_str(), *e)).collect();
    for (_id, entity, foe_id) in staged {
        let Some(foe_id) = foe_id else { continue };
        let Some(&foe) = by_id.get(foe_id.as_str()) else {
            continue;
        };
        commands
            .entity(*entity)
            .insert(ambition_combat::components::ActorAggression {
                grudge: Some(ambition_combat::components::Grudge::Body(foe)),
                ..ambition_combat::components::ActorAggression::hostile()
            });
    }
}

/// Declarative seed for the common hostile-actor spawn bundle.
///
/// Authored enemies, encounter mobs, runtime minions, mounts, and riders all
/// share the same core entity shape: feature identity + generic actor combat
/// read models + enemy ECS cluster + brain/action/control.  Keeping that shape
/// here prevents each spawn path from rebuilding the same bundle by hand and
/// makes the mount/rider special cases read as small overrides.
pub(super) struct EnemyActorSpawnPlan {
    entity_name: String,
    feature_id: String,
    feature_name: String,
    enemy: ambition_body_seed::ActorClusterSeed,
    faction: ambition_characters::actor::ActorFaction,
    aggression: ambition_combat::components::ActorAggression,
    brain: ambition_characters::brain::Brain,
    action_set: ambition_characters::brain::ActionSet,
    /// The archetype's data-driven signature move repertoire, if any (§A1, Path B).
    moveset: Option<ambition_entity_catalog::MovesetContract>,
}

impl EnemyActorSpawnPlan {
    pub(super) fn hostile(
        entity_name: impl Into<String>,
        feature_id: impl Into<String>,
        feature_name: impl Into<String>,
        enemy: ambition_body_seed::ActorClusterSeed,
    ) -> Self {
        let brain = self::brain_builders::enemy_default_brain(
            &enemy.config,
            &enemy.policy.0,
            &enemy.identity,
            enemy.body.0.abilities.abilities,
        );
        // A CHARACTER-FIRST BODY HAS NO ARCHETYPE TO ASK — and as of AC6 there is no other kind
        // of body. The kit that actually reaches such a body arrives from
        // `grant_prepared_character_body` moments later, so nothing at all is both the honest
        // answer and the only one.
        let action_set = ambition_characters::brain::ActionSet::peaceful();
        // A character's signature moves AND its basic melee/ranged fold into ONE
        // moveset — the melee subsumption (§A1 / §3a): a plain swing is an
        // `"attack"`-verb move run by the SAME moveset runtime as the specials.
        //
        // The melee/ranged SOURCE is the resolved `action_set` (kit + held item),
        // the SAME capability the brain's `emit_brain_action_messages` gate reads.
        // A body that can emit a melee (its `ActionSet.melee` is `Some`, e.g.
        // granted by a held weapon) MUST have a moveset `"attack"` move or it
        // could never swing; building from `action_set` closes that gap
        // definitionally, because capability and moveset share one source.
        let moveset = ambition_combat::moveset::build_actor_moveset(
            None,
            action_set.melee.as_ref(),
            action_set.ranged.as_ref(),
            None,
        );
        Self {
            entity_name: entity_name.into(),
            feature_id: feature_id.into(),
            feature_name: feature_name.into(),
            enemy,
            faction: ambition_characters::actor::ActorFaction::Enemy,
            aggression: ambition_combat::components::ActorAggression::hostile(),
            brain,
            action_set,
            moveset,
        }
    }

    pub(super) fn with_faction(
        mut self,
        faction: ambition_characters::actor::ActorFaction,
    ) -> Self {
        self.faction = faction;
        self
    }

    pub(super) fn with_aggression(
        mut self,
        aggression: ambition_combat::components::ActorAggression,
    ) -> Self {
        self.aggression = aggression;
        self
    }

    /// Spawn onto a freshly allocated entity. Kept for the room loops that have
    /// not moved onto the construction planner yet.
    pub(super) fn spawn(self, commands: &mut Commands, session_scope: SessionSpawnScope) -> Entity {
        let root = commands.spawn_empty().id();
        self.spawn_into(&mut RootScope::new(commands, session_scope, root));
        root
    }

    /// Populate a root someone else allocated — the shape the construction
    /// executor needs, since it owns authoritative-root allocation.
    ///
    /// ⭐ The root arrives inside the scope, so this can no longer be handed a
    /// `Commands` and asked to make its own.
    pub(super) fn spawn_into(self, scope: &mut RootScope) {
        let motion_model = self.enemy.config.tuning.motion_model(&self.enemy.policy.0);
        let footprint = built_footprint(&self.enemy);
        let (disposition, combat) = self::conversion::enemy_component_snapshot(&self.enemy);
        let cluster_bundle = self.enemy.into_components();
        scope.insert_session_scoped((
                    Name::new(self.entity_name),
                    EnemyActorBundle::new(
                        FeatureRenderedBundle::new(
                            &self.feature_id,
                            &self.feature_name,
                            footprint,
                        ),
                        disposition,
                        self.faction,
                        ambition_characters::brain::action_set::IdentityKit::of(
                            self.action_set.clone(),
                            self.moveset.clone().unwrap_or_default(),
                        ),
                        self.aggression,
                        combat,
                    )
                    .with_motion_model(motion_model),
                    cluster_bundle,
                    self.brain,
                    self.action_set,
                    ambition_characters::control::ActorControl::default(),
        ));
        // Data-driven signature moves: the body carries its authored repertoire as
        // an `ActorMoveset`; `trigger_moveset_moves` starts a move on a control verb
        // edge through the shared moveset runtime (§A1, Path B).
        {
            // Every repertoire-bearing body carries its moveset, empty or not.
            let moveset = self.moveset.unwrap_or_default();
            scope.insert(ambition_combat::moveset::ActorMoveset(moveset));
        }
    }
}

/// Declarative seed for the common peaceful-NPC actor spawn bundle.
///
/// Peaceful NPCs share the same actor read-model shape as enemies, but spawn
/// with NPC clusters, peaceful actions, and retaliation-only aggression. Keeping
/// that shape here makes NPC spawning the sibling of [`EnemyActorSpawnPlan`]
/// instead of another hand-built `EnemyActorBundle` tuple.
pub(super) struct NpcActorSpawnPlan {
    entity_name: String,
    feature_id: String,
    feature_name: String,
    /// Peaceful actors are the SAME unified cluster as enemies, built with
    /// peaceful tuning + a `Passive`/`Patrol` AI brain.
    seed: ambition_body_seed::ActorClusterSeed,
    interactable: ambition_interaction::Interactable,
    brain: ambition_characters::brain::Brain,
    /// The explicit brain binding (default preset + current selection) and the
    /// authored build context (patrol home + radius) for a catalog-backed NPC.
    /// `None` for anonymous NPCs (no catalog identity). When present, both are
    /// attached so the actor's brain can be switched at runtime (`BrainCommand`),
    /// rebuilt around its authored home (`RestoreDefault`), and its selection +
    /// context survive snapshot/restore.
    brain_binding: Option<(
        ambition_characters::control::brain_binding::BrainBinding,
        ambition_characters::control::brain_binding::AuthoredBrainContext,
    )>,
    action_set: ambition_characters::brain::ActionSet,
    aggression: ambition_combat::components::ActorAggression,
    disposition: ambition_combat::components::ActorDisposition,
}

impl NpcActorSpawnPlan {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn peaceful(sprite_content: &ambition_sprite_sheet::SpriteContent,
        catalog: &CharacterCatalog,
        authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
        prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
        entity_name: impl Into<String>,
        id: impl Into<String>,
        name: impl Into<String>,
        spawn_aabb: ae::Aabb,
        interactable: ambition_interaction::Interactable,
        paths: &[(String, ambition_platformer2d_core::KinematicPath)],
        // The developer brain knobs, as a VALUE. See `resolve_npc_brain`: the sim
        // reads a session-owned override the dev tool writes, never the dev crate.
        forced_brains: &ambition_characters::brain::AuthoredBrainOverride,
    ) -> Self {
        let id = id.into();
        let name = name.into();
        // The hostile archetype this actor becomes when provoked: feeds its
        // stored CombatKit (so a provoked NPC fights with the right weapon) and
        // the seed's inert reconstruction spec.
        // An NPC is by construction a UNIQUE named placement: its death is
        // permanent (ADR 0022 "Morrowind rules") regardless of the mob-tier
        // respawn policy the borrowed combat archetype authors. The policy is a
        // property of the PLACEMENT, and this placement is a person.
        //
        // That pin lives on the SEED's tuning (`ActorClusterSeed::new_peaceful_npc_in`) and
        // survives provocation because `ActorTuning` carries NO respawn field at all, so an
        // archetype projection has nothing to drag in (the field once named here,
        // `adopting_archetype`, is gone -- respawn moved onto the placement in `8fec52282`).
        // A peaceful NPC carries the
        // kit it will use if provoked, resolved at spawn — and it was resolved by handing an
        // ARCHETYPE the NPC's display name and taking whatever that matched. For a character that
        // authors its own repertoire, that is a borrowed weapon: the cove pirates state a bolt, a
        // swipe and a gun-sword, and were being handed `pirate_raider`'s instead.
        //
        //  the NPC road's fallback is narrower than the enemy road's, and so
        // is its refusal. A character the App's catalog names but the admitted
        // cast does not (a newer generation than the running session's) is
        // built as the peaceful default body with no kit, and reported; the
        // catalog is read only to say so. A character in NEITHER has no
        // fallback at all.
        let authored_kit = match npc_character_id(&interactable) {
            None => None,
            Some(character) => match prepared.get(character) {
                Some(prepared) => prepared.kit.action_set(),
                None => {
                    self::character_spawn_plan::report_unprepared_character(
                        character,
                        &format!("NPC `{}`", id),
                        prepared,
                        catalog
                            .display_name(character)
                            .is_some()
                            .then_some("the peaceful default body with no kit"),
                    );
                    None
                }
            },
        };
        // A PLACEMENT THAT NAMES NO CHARACTER AND AN ID NOBODY WROTE DOWN ARE THE
        // SAME FACT: nothing authored this body's repertoire, so it has none.
        //
        // This used to install an engine swipe here, and its comment claimed a
        // Hall NPC needed it — but a Hall NPC authors `peaceful`, which takes the
        // `Some` arm and yields the empty set, so the default never covered the
        // case it named. Measured 2026-09-22: all 163 `NpcSpawn` placements in
        // the six shipped world files name a character, and every one of those
        // 129 ids authors a `default_action_set`.
        let provoked_baseline = authored_kit
            .cloned()
            .unwrap_or_else(ambition_characters::brain::ActionSet::peaceful);
        let seed = ambition_body_seed::ActorClusterSeed::new_peaceful_npc_in(&sprite_content,
            authored_sheets,
            Some(prepared),
            id.clone(),
            name.clone(),
            spawn_aabb,
            &interactable,
            paths,
        );
        // Explicit brain authority: the placement's `brain_override` (else the
        // character's catalog `default_brain`) selects the brain; `patrol_radius`
        // only PARAMETERIZES a selected patrol preset. No radius/motion/hostility
        // inference. A catalog-backed NPC also gets a `BrainBinding` +
        // `AuthoredBrainContext` so its brain can be switched at runtime, rebuilt
        // around its authored home, and its selection survives snapshot.
        let (brain, brain_binding) = self::npc_policy::resolve_npc_brain(
            catalog,
            prepared,
            &interactable,
            seed.spawn.pos.x,
            // The seed is already built, so the body a `BrainProfile` default
            // would be paced against is right here.
            &seed.config,
            &seed.identity,
            seed.body.0.abilities.abilities,
            forced_brains,
        );
        Self {
            entity_name: entity_name.into(),
            feature_id: id,
            feature_name: name,
            seed,
            interactable,
            brain,
            brain_binding,
            // Body CAPABILITY, not AI POLICY: a peaceful NPC carries its authored combat kit as
            // its `ActionSet` (the same kit it fights with when provoked), so the SAME body can
            // throw its authored punch/swing when a player DRIVES it — while its peaceful
            // autonomous brain simply never presses attack, so it still ambles harmlessly on
            // its own.
            action_set: provoked_baseline,
            aggression: ambition_combat::components::ActorAggression::retaliates_when_hit(
                self::npc_policy::NPC_HOSTILE_STRIKE_THRESHOLD as u8,
            ),
            disposition: ambition_combat::components::ActorDisposition::Peaceful,
        }
    }

    /// Build this person as the save remembers them: provoked.
    ///
    /// The mind a live provocation installs: [`brain_builders::provoked_mind`],
    /// the one answer `provoke_actor_in_place` also applies, recorded in the
    /// brain binding. The body is untouched, as it is live.
    ///
    /// [`brain_builders::provoked_mind`]: self::brain_builders::provoked_mind
    ///
    /// The grudge names a FACTION rather than the body that struck the blow:
    /// that body is gone, and a room can be built before any player body
    /// exists.
    ///
    /// A character with no resolved provoked policy cannot have been provoked
    /// by a live strike either, so it is built as it was authored.
    pub(super) fn provoke(&mut self, prepared: &ambition_characters::prepared::PreparedCharacterRegistry) {
        let Some(policy) = npc_character_id(&self.interactable).and_then(|character| {
            self::brain_builders::authored_provoked_policy(prepared, character)
        }) else {
            return;
        };
        let mind = self::brain_builders::provoked_mind(
            policy,
            &self.seed.config,
            &self.seed.identity,
            Some(&self.action_set),
            self.seed.body.0.abilities.abilities,
        );
        self.seed.policy.0 = mind.projection.brain_profile;
        self.brain = mind.projection.brain;
        if let Some((binding, _)) = self.brain_binding.as_mut() {
            binding.source = mind.source;
        }
        self.disposition = ambition_combat::components::ActorDisposition::Hostile;
        self.aggression.mode = ambition_combat::components::AggressionMode::Hostile;
        self.aggression.grudge = Some(ambition_combat::components::Grudge::Faction(
            ambition_characters::actor::ActorFaction::Player,
        ));
    }

    /// Populate onto a root someone else allocated — the construction
    /// executor's shape, mirroring `EnemyActorSpawnPlan::spawn_into`.
    pub(super) fn spawn_into(
        self, sprite_content: &ambition_sprite_sheet::SpriteContent,
        scope: &mut RootScope,
        prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    ) -> Entity {
        // Sprite-metadata render size lives on the SHARED `ActorRenderSize`
        // component so it survives a hostile flip (otherwise the body-sized
        // collision would get `collision_scale` re-applied, ballooning the sprite).
        let render_size = self.seed.render_size;
        // Dialogue is a SHARED actor capability (`ActorInteraction`).
        let interaction = ambition_combat::components::ActorInteraction {
            interactable: self.interactable,
        };
        let (disposition, combat) =
            self::conversion::actor_component_snapshot(&self.seed, self.disposition);
        // Uniform melee subsumption (§A1/§3a): a peaceful NPC carries its combat
        // kit's melee as body CAPABILITY (for possession / provocation), so fold it
        // into a moveset `"attack"` move like every hostile — a possessed peaceful
        // NPC's swing runs through the SAME moveset runtime, not the flat path.
        let npc_moveset = ambition_combat::moveset::build_actor_moveset(
            None,
            self.action_set.melee.as_ref(),
            self.action_set.ranged.as_ref(),
            // Peaceful NPC specials, like hostiles, are archetype-authored; the
            // marker is not re-folded (see the hostile path).
            None,
        );
        let motion_model = self.seed.config.tuning.motion_model(&self.seed.policy.0);
        let footprint = built_footprint(&self.seed);
        let body_size = self.seed.kin.size();
        let cluster_bundle = self.seed.into_components();
        scope.insert_session_scoped((
                Name::new(self.entity_name),
                EnemyActorBundle::new(
                    FeatureRenderedBundle::new(&self.feature_id, &self.feature_name, footprint),
                    disposition,
                    ambition_characters::actor::ActorFaction::Npc,
                    ambition_characters::brain::action_set::IdentityKit::of(
                        self.action_set.clone(),
                        npc_moveset.clone().unwrap_or_default(),
                    ),
                    self.aggression,
                    combat,
                )
                .with_motion_model(motion_model),
                cluster_bundle,
                self.brain,
                self.action_set,
                ambition_characters::control::ActorControl::default(),
        ));
        let worn = npc_character_id(&interaction.interactable).map(str::to_string);
        scope.insert(interaction);
        // The explicit brain binding + authored context travel with the actor so
        // runtime brain switches (`BrainCommand`), authored-home rebuilds
        // (`RestoreDefault`), and snapshot/restore all read the same authoritative
        // state. Anonymous NPCs (no catalog identity) carry neither.
        if let Some((binding, authored_context)) = self.brain_binding {
            scope.insert((binding, authored_context));
        }
        {
            let moveset = npc_moveset.unwrap_or_default();
            scope.insert(ambition_combat::moveset::ActorMoveset(moveset));
        }
        //  A CATALOG-BACKED NPC WEARS ITS CHARACTER.
        //
        //  it did not, and that is what made provocation read the SPRITE id
        // . `provoke_actor_in_place` has to know which
        // character a body IS in order to ask what it becomes when struck, and
        // the only identity a peaceful NPC carried was the one its ART resolves
        // through. Threading the gameplay identity into that seam is worth
        // nothing if the body does not have one.
        //
        //  the ANONYMOUS case is the reason this is conditional: a
        // synthetic or legacy NPC placement names no character, and giving it a
        // made-up worn id would be inventing an identity to satisfy a lookup.
        // Absence stays the honest answer, and the legacy name-matcher still
        // covers it.
        //
        // EVERY PREPARED CHARACTER IS WORN IN THIS BATCH, so the persona derive
        // finds it current rather than completing it on its first tick. LAST, so
        // its kit replaces the seed's rather than being replaced by it.
        //
        // ⛔ Including a character with no body blueprint (no authored
        // locomotion). It used to be granted with `KitOwnership::PersonaDerive`,
        // leaving its health, weight, mass and kit to the derive, because the
        // peaceful seed read those through the blueprint. The derive runs early
        // in the tick and a room rebuild commits late in it, so on a replay the
        // Hall's `sanic` stood at 4/4 with an empty kit for a whole tick before
        // becoming the 1/1 fighter the room load had built. The seed now reads
        // the character's vitals directly, and nothing is left to derive.
        //
        // An id nobody prepared (reported above) takes the derive's unknown-id
        // answer.
        if let Some(character) = worn {
            match prepared.get(&character) {
                Some(definition) => {
                    initialize_prepared_character(&sprite_content, &mut scope.reborrow(), definition, prepared.generation());
                    attach_character_mount_role(sprite_content, &mut scope.entity_scope(), definition, body_size);
                }
                None => {
                    scope.insert(ambition_characters::actor::CharacterForm::new(character));
                }
            }
        }
        if let Some(size) = render_size {
            scope.insert(ambition_combat::components::ActorRenderSize(size));
        }
        scope.root()
    }
}

/// The flight ceiling a boss body steers under. A boss's `BossPattern` brain
/// commands its full 2D velocity each tick (a free-mover), so the shared flight
/// limb's terminal clamp (`velocity_target / flight_speed`) must sit well above
/// any authored boss pattern speed or a telegraphed lunge would be throttled.
/// Deliberately generous — bosses author velocities in the low hundreds of px/s.
const BOSS_FLIGHT_SPEED: f32 = 1200.0;

/// The boss ROLE over a body its character's seed built: what a boss is that
/// the character is not. Stated before the body is spawned, so no provisional
/// body is built and repaired (the plan's override order).
///
/// The boss floats (`role_blueprint` gave it free flight at
/// [`BOSS_FLIGHT_SPEED`]); its body and health are its encounter's occurrence
/// (`scale`, `max_hp`, a placement's authored size), placed at its box's
/// centre; and its offence is its authored moveset, never the actor contact
/// path, so it is not `is_hostile`.
fn compose_boss_role(
    seed: &mut ambition_body_seed::ActorClusterSeed,
    config: &BossConfig,
    kin: &BodyKinematics,
    health: &ambition_characters::actor::BodyHealth,
) {
    // The occurrence's body: the scratch sized it through the same resolver at
    // the encounter's scale, and a boss stands where its box's centre is.
    seed.kin = kin.clone();
    seed.health = health.clone();
    seed.spawn = ambition_platformer2d_shared_tangle::body::SpawnBaseline {
        pos: kin.pos,
        size: kin.size(),
    };
    // ⛔ PERMANENT FLIGHT, AND `fly_toggle` MUST STAY FALSE. Nothing ever
    // toggles a boss: it spawns flying and must stay flying, because its
    // `BossPattern` brain steers ONLY by commanding an exact velocity and only
    // the flight limb reads that. A toggle here costs the boss its legs.
    let form = ambition_boss_encounter::BOSS_BODY_FORM;
    seed.body = ambition_body_seed::ActorBody::from_abilities(form.abilities, form.free_flight, kin.size());
    let tuning = &mut seed.config.tuning;
    // The BossPattern brain commands an exact per-tick velocity, so the flight
    // limb takes it verbatim (AS4c).
    tuning.flight_direct_velocity = true;
    // STRIKE offence is the boss's authored moveset
    // (`ambition_boss_encounter::attack_moveset::boss_attack_moveset`), so
    // `is_hostile`, which drives contact damage rather than authored strikes,
    // stays off; a profile's `body_damage` is its contact.
    tuning.is_hostile = false;
    let body_damage = config.behavior.body_damage;
    tuning.body_contact_damage = body_damage > 0;
    tuning.damage_amount = body_damage;
    tuning.contact_strength = 2.6;
    tuning.respawn = ambition_combat::actor_tuning::ActorTuning::default().respawn;
    // Its real brain is its `BossPattern` `Brain`; this integrator-facing one
    // only feeds patrol-stall intent, which a free-flying boss never uses.
    seed.config.brain = ambition_entity_catalog::placements::CharacterBrain::Passive;
    // There is only ever one of it, and no fighter brain to give a stream to.
    seed.config.preserves_mirror_symmetry = false;
    seed.motion = ambition_body_seed::ActorMotionPath::default();
    // A boss takes a blow standing: no launch, no freeze, no repeat window.
    seed.blows = ambition_combat::components::BlowResponse::Stands;
}

/// Populate a boss onto a root the construction executor allocated.
pub fn spawn_boss_with_overrides_into(sprite_content: &ambition_sprite_sheet::SpriteContent,
    scope: &mut RootScope,
    // What it is built from, resolved from the boss catalog when its row was
    // planned (`BossCatalog::resolve`): building reads no catalog.
    resolved: &ResolvedBoss,
    // The cast the boss's character is prepared in, and the sheets a
    // consumer authored: a boss is an instance of its character.
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    authored: &ambition_platformer2d_world::rooms::Authored<
        ambition_entity_catalog::placements::BossBrain,
    >,
    overrides: &BossOverrides,
    fate: RecordedFate,
    // It stands in a practice room (`RoomMetadata::practice`).
    practice: bool,
    // The placement it sleeps until is cleared (`RoomSpec::boss_successions`).
    wakes_after: Option<String>,
) {
    // Not yet sized: its character sizes it below, once.
    let mut boss = BossClusterScratch::before_sizing(
        resolved,
        authored.id.clone(),
        authored.name.clone(),
        authored.aabb,
        authored.payload.clone(),
    );
    boss.config.practice = practice;
    boss.config.wakes_after = wakes_after;
    // A boss is an instance of its character: its body is the character's, at
    // its encounter's scale. The pack refused a profile that names no
    // character, so a miss here is a composition that did not prepare it.
    let character = prepared.get(&boss.config.behavior.character).unwrap_or_else(|| {
        panic!(
            "boss `{}` is an instance of `{}`, which this composition has not prepared",
            authored.id, boss.config.behavior.character,
        )
    });
    boss.size_from_character(sprite_content, authored_sheets, character, resolved);
    // A placement's authored size outranks the character's body. `kin.size` is
    // the collision body; the render basis stays in `status.render_size`.
    if let Some(size) = overrides.combat_size {
        boss.kin.canonical_size = size;
    }
    if let Some(max_hp) = overrides.max_hp {
        boss.health = ambition_characters::actor::BodyHealth::new(
            ambition_characters::actor::Health::new(max_hp.max(1)),
        );
    }
    // What its death leaves is its character's.
    let corpse = character.death_traits.as_ref().and_then(|traits| traits.corpse);
    bevy::log::info!(
        target: "ambition_platformer2d::boss_spawn",
        "spawn_boss id={} name={:?} brain={:?} → behavior.id={} combat_size={:?}",
        boss.config.id,
        boss.config.name,
        authored.payload,
        boss.config.behavior.id,
        boss.as_ref().combat_size(),
    );
    // A cleared placement is built as the corpse it was left as. The encounter
    // driver re-seeds HP from the profile on its first tick and zeroes it again
    // for a cleared placement, so what this decides is the presentation start:
    // `BossPhase::Defeated`, which is what stops `update_ecs_bosses` reading
    // "was Active, is now dead" and replaying the death on screen.
    if fate == RecordedFate::Dead {
        boss.health.health.current = 0;
    }
    let initial_phase = BossPhase::from_alive(boss.health.alive());
    let feature_aabb = CenteredAabb::from_center_size(boss.kin.pos, boss.as_ref().render_size());
    // BossPattern brain owns boss intent. The cfg snapshots the
    // authored behavior profile's pattern + movement at spawn
    // time, plus the per-boss spawn anchor and combat collision
    // size the movement / dodge math reads. The brain's
    // `tick_boss_pattern` (ticked by the common brain tick)
    // is the single intent producer; `BossRuntime::integrate_body`
    // only consumes the resulting `desired_vel`.
    // Canonical encounter id from the boss runtime's behavior
    // (which `BossRuntime::new` resolved via the brain's
    // `PhaseScript:` payload). Using the runtime-resolved id
    // instead of `encounter_id_from_name(boss.name)` ensures an
    // LDtk BossSpawn with a flavor display name still wires the
    // apple-rain self-dodge (and any future per-encounter
    // overrides) to the right boss.
    let encounter_id = boss.config.behavior.id.clone();
    // The sheet it wears, by the rule its body was sized from.
    let boss_anim_frame = ambition_sprite_sheet::boss::BossAnimFrame::new(resolved.sheet.clone());
    let boss_death_beat =
        DeathBeat::with_row(boss_anim_frame.spec.row_seconds(ambition_sprite_sheet::boss::BossAnim::Death));
    let combat_tuning =
        ambition_combat::feel::FeelTuning::default().feature_combat_tuning();
    let cycle_attack_active = boss
        .config
        .behavior
        .attack_active
        .max(combat_tuning.boss_attack_active)
        .max(0.01);
    // A self-dodging boss side-steps during its strike window (GNU-ton weaves
    // out of its own apple rain); the amplitude/frequency are authored boss
    // DATA (`self_dodge` in `boss_profiles.ron`), so the engine names no boss.
    let (self_dodge_amp, self_dodge_freq) = boss.config.behavior.self_dodge.unwrap_or((0.0, 0.0));
    let brain_cfg = ambition_characters::brain::BossPatternCfg {
        aggressiveness: 1.0,
        encounter_id: encounter_id.clone(),
        pattern: boss.config.behavior.attack_pattern.clone(),
        movement: boss.config.behavior.movement.clone(),
        movement_phase2: boss.config.behavior.movement_phase2.clone(),
        movement_enrage: boss.config.behavior.movement_enrage.clone(),
        spawn: boss.config.spawn,
        combat_size: boss.as_ref().combat_size(),
        cycle_attack_windup: boss.config.behavior.attack_windup.max(0.01),
        cycle_attack_active,
        cycle_attack_cooldown: boss.config.behavior.attack_cooldown.max(0.05),
        cycle_attacks: boss.config.behavior.attacks.clone(),
        self_dodge_amp,
        self_dodge_freq,
        macro_tuning: boss.config.behavior.macro_tuning,
    };
    let boss_capability = ambition_characters::brain::BossCapability::from_cfg(&brain_cfg);
    // Every authored beat: one move each, so each step plays at its own lengths and
    // each move spans the whole telegraph→strike as one timeline (E53).
    let boss_beats = brain_cfg.beats();
    // Captured before the scratch is consumed (`into_components` below), for the
    // boss attack moveset: each strike profile → a geometry / special move.
    let boss_attack_behavior = boss.config.behavior.clone();
    let boss_attack_combat_size = boss.as_ref().combat_size();
    let brain = ambition_characters::brain::Brain::StateMachine(
        ambition_characters::brain::StateMachineCfg::BossPattern {
            cfg: brain_cfg,
            state: ambition_characters::brain::BossPatternState::default(),
        },
    );
    // Bosses keep the ordinary ranged baseline, but their profile-driven
    // strikes and content techniques live in the per-profile ActorMoveset built
    // below. The boss brain publishes BossAttackIntent directly, so the generic
    // one-slot ActionSet special route stays empty and cannot double-trigger it.
    let boss_action_set = ambition_characters::brain::ActionSet {
        ranged: Some(ambition_characters::brain::RangedActionSpec::bolt(380.0, 1)),
        special: None,
        move_style: ambition_characters::brain::MoveStyleSpec::Walk,
        ..Default::default()
    };
    // §A1: the boss's `BodyHealth` HP authority spawns from the scratch
    // (`into_components` below); the snapshot builds only the read-models.
    let boss_baseline = boss_action_set.clone();
    let boss_combat = ambition_characters::actor::BodyCombat::default();
    let (boss_identity, boss_disposition) = boss_component_snapshot(boss.as_ref());
    // Kin/HP are NOT in this bundle — the boss owns those directly (§A1).  the pool is NOT
    // passed in (AC6.2). It was — as `boss.health.max()`, to fill an
    // `ActorTuning::max_health` that the boss's own `BodyHealth` already held. The boss owns
    // its health directly (§A1); handing it a copy of its own number was the duplicate this
    // slice removes.
    // THE BODY IS ITS CHARACTER'S, BUILT BY THE COMMON SEED, with the boss
    // role stated over it before it is spawned (`role_blueprint`,
    // `compose_boss_role`). It was built by the boss road's own cluster, which
    // never read the character.
    let role_locomotion = ambition_characters::actor::CharacterLocomotion {
        run_speed: BOSS_FLIGHT_SPEED,
        baseline_free_flight: Some(ambition_boss_encounter::BOSS_BODY_FORM.free_flight),
        ..character.locomotion.clone().unwrap_or_default()
    };
    let mut seed = ambition_body_seed::ActorClusterSeed::new_character_in(
        sprite_content,
        authored_sheets,
        authored.id.clone(),
        character.role_blueprint(role_locomotion),
        authored.aabb,
        ambition_entity_catalog::placements::CharacterBrain::Passive,
        &[],
    );
    compose_boss_role(&mut seed, &boss.config, &boss.kin, &boss.health);
    debug_assert_eq!(
        seed.caps.corpse, corpse,
        "the seed reads the corpse from the same death traits"
    );
    let built_body = boss.kin.clone();
    let boss_render_envelope = ambition_combat::BodyEnvelope(boss.as_ref().render_size());
    let (_, boss_config, boss_status, _) = boss.into_components();
    scope.insert_session_scoped((
            Name::new(format!("Feature boss: {}", authored.name)),
            FeatureSimEntity,
            RoomVisual,
            FeatureId::new(authored.id.clone()),
            FeatureName::new(authored.name.clone()),
            feature_aabb,
            boss_anim_frame,
            boss_death_beat,
            initial_phase,
            ambition_characters::actor::ActorFaction::Boss,
            ambition_combat::components::ActorTarget::default(),
            (
                DamageableVolumes::default(),
                PogoPolicy::FromDamageable,
                (boss_config, boss_status),
            ),
    ));
    // The body and its health, from the seed. Inserted before the boss's own
    // read models below, so its identity and death beat are the encounter's.
    scope.insert(seed.into_components());
    // The role's free flight above is the boss's, not its character's: a
    // change of form keeps it (FORM-REBIND).
    scope.insert(ambition_body_seed::FlightStatedByRole);
    scope.insert(ambition_platformer2d_core::movement::MotionModel::default());
    scope.insert((
        // Shared actor combat read models. Boss-specific encounter
        // phase / music / rewards stay on BossFeature + boss
        // encounter systems, but generic combat/targeting code can
        // now reason about bosses through the same pieces as other
        // actors.
        boss_identity,
        boss_disposition,
        boss_combat,
        ActorAggression::hostile(),
    ));
    // Data-driven attack MOVESET: EVERY boss strike — geometry AND content-technique
    // special — runs through the SHARED moveset runtime (one move per authored beat), so the
    // boss's melee/special path is the actor's, retiring both `sync_boss_strike_hitboxes`
    // and `dispatch_boss_special` (§A1). Built from the authored beats.
    let mut boss_attack_moves = ambition_boss_encounter::attack_moveset::boss_attack_moveset(
        &boss_beats,
        &boss_attack_behavior,
        boss_attack_combat_size,
    );
    // The verbs whoever drives the boss presses, so its presses, its scheme and
    // its control gate are anyone's (`bind_possessed_verbs`); a press enters
    // the move at its strike.
    if let Some(moves) = boss_attack_moves.as_mut() {
        ambition_boss_encounter::attack_moveset::bind_possessed_verbs(
            moves,
            &boss_attack_behavior,
            &boss_capability,
        );
    }
    scope.insert(ambition_combat::components::PressesEnterAtStrike);
    scope.insert((
        // The brain bundle stays grouped because each piece is required
        // for the boss tick chain.
        brain,
        boss_action_set,
        ambition_characters::control::ActorControl::default(),
        ambition_characters::brain::BossAttackState::default(),
        // §A1 intent/projection split: the driver-written fire INTENT the moveset
        // trigger reads (BossAttackState is now the projected read-model).
        ambition_characters::brain::BossAttackIntent::default(),
        boss_capability,
    ));
    // A boss's pre-equipment baseline is the pair it resolved: the capability
    // repertoire above and the moveset derived from it. Nothing rewrites it from
    // the live set: a baseline that followed its own overlay could never revoke
    // a granted verb.
    scope.insert(ambition_characters::brain::action_set::IdentityKit::of(
        boss_baseline,
        boss_attack_moves
            .as_ref()
            .map(|moveset| moveset.0.clone())
            .unwrap_or_default(),
    ));
    scope.insert(boss_attack_moves.unwrap_or_default());
    // It wears its character: `CharacterForm`, its pose read model, its
    // silhouette and movement feel, by the grant every character body takes.
    // Its kit is its encounter's (the moveset above), so the grant writes none.
    initialize_prepared_character_with(
        sprite_content,
        &mut scope.reborrow(),
        character,
        prepared.generation(),
        crate::character_body::KitOwnership::CallerResolved,
    );
    attach_character_mount_role(sprite_content, &mut scope.entity_scope(), character, built_body.size());
    // The shared body phase publishes this coarse envelope as `CenteredAabb`.
    // The collision box stays in `BodyKinematics`.
    scope.insert(boss_render_envelope);
    // Per-spawn tweaks Z: read at seed time by `update_boss_encounters`
    // (hp / size / phase triggers) + `sync_boss_encounter_entities`
    // (encounter opt-out). Default for room-authored bosses  no-op.
    scope.insert(overrides.clone());
    // ADR 0020: a boss authored as a would-be RIDER (non-empty
    // `pilotable_mount_classes`) becomes a `CanPilot` — the SAME mount-role tag
    // the enemy path attaches in `attach_mount_role_from`, so `spawn_boss` and
    // `spawn_solo_enemy` stay symmetric (a boss can board a `giant_gnu` mount).
    // `boss_attack_behavior` is a pre-`into_components` clone, still live here.
    // The `RidingOn`/`MountSlot` link is installed later by
    // the planned `ambition.mount` relation from the room's authored `mounted_on` refs.
    if !boss_attack_behavior.pilotable_mount_classes.is_empty() {
        scope.insert(ambition_mount::CanPilot {
            classes: boss_attack_behavior
                .pilotable_mount_classes
                .iter()
                .map(|c| ambition_mount::MountClass(c.clone()))
                .collect(),
        });
    }
    // The fight scripted this brain. A kernel policy that derives a brain
    // from a kit (a dismount) leaves it alone.
    scope.insert((ambition_characters::brain::AssignedBrain, ambition_combat::components::HitsHeavy));
    // Its encounter owns what its death means (the phase, the save, the
    // reward chest), so the world's own death economy and respawn are not
    // its. What falls where it is defeated is its own: its bounty and a heal,
    // and in the story, not in a practice copy, the ability it embodies and
    // its signature weapon.
    let story = !practice;
    scope.insert((
        ambition_combat::components::RulesetOwnsDeath,
        ambition_combat::components::DefeatDrops {
            source: boss_attack_behavior.id.clone(),
            coins: ambition_boss_encounter::BOSS_BOUNTY,
            heal: ambition_boss_encounter::BOSS_DEFEAT_HEAL,
            ability: boss_attack_behavior.reward_ability.clone().filter(|_| story),
            weapon: boss_attack_behavior.signature_gauntlet.clone().filter(|_| story),
        },
    ));
    // The moves that drive the limbs of a host it rides, in limb vocabulary:
    // the limb router reads this from the rider and names no kind of rider.
    if !boss_attack_behavior.limb_routing.is_empty() {
        scope.insert(ambition_characters::actor::limb::LimbRouting(
            boss_attack_behavior.limb_routing.clone(),
        ));
    }
    // The state the boss's provider keeps on it (a content conductor's
    // memory) goes on in this batch too, so no tick sees the boss without it.
    if let Some(kit) = &resolved.birth_kit {
        kit.apply(&mut scope.entity_scope(), &built_body);
    }
    // Per-boss special-technique state (apple-rain accumulator, overfit-volley
    // samples, pit/cross/cascade gates, eye-beam lock) is now content-owned
    // (`ambition_content::bosses::specials`), attached to every boss via
    // `register_required_components::<BossConfig, _>()` in the content plugin —
    // the engine spawn names no boss special.
}
/// The cast a direct summon of `character_id` builds from, or why it cannot be
/// built at all.
///
/// [`spawn_runtime_minion`] bypasses the construction executor, so nothing has
/// preflighted its character; asking here, BEFORE the caller mints an identity
/// or allocates a root, turns an unbuildable summon into a refusal with nothing
/// spent. An absent registry is not an empty one to build from: the two direct
/// callers used to substitute an empty cast, which reached the construction
/// panic below instead of refusing.
pub fn summon_cast<'a>(
    prepared: Option<&'a ambition_characters::prepared::PreparedCharacterRegistry>,
    character_id: &str,
) -> Result<&'a ambition_characters::prepared::PreparedCharacterRegistry, String> {
    let Some(cast) = prepared else {
        return Err(format!(
            "a summon of `{character_id}` was refused: this composition registers no \
             prepared characters"
        ));
    };
    match cast.get(character_id).map(|definition| definition.body_blueprint()) {
        None => Err(format!(
            "a summon of `{character_id}` was refused: it names no prepared character"
        )),
        Some(Err(missing)) => Err(format!("a summon of `{character_id}` was refused: {missing}")),
        Some(Ok(_)) => Ok(cast),
    }
}

/// Runtime minion spawner — used by boss EFFECTS consumers (e.g.
/// PitTrap puppy_slug spawn, MinionCascade slop adds). Mirrors
/// `spawn_encounter_mob` but takes plain values from a Bevy system
/// so callers don't have to wrap them in an `Authored<CharacterBrain>`.
/// The resulting entity carries the same component set as authored
/// encounter mobs — crucially including the `EncounterMob` marker
/// so `spawn_dynamic_feature_visuals` picks it up next frame and
/// attaches the right sprite. Without that marker the minion would
/// spawn invisibly (ECS-only).
///
/// An id that names no prepared character fails construction, and fails it at PREPARATION
/// (`construction::preflight_planned_bodies`), so a refused summon batch has built nothing.
/// `half_size` is the spawn AABB half-extent. `id` should be unique per spawn so per-entity
/// systems don't collide on identity. `encounter_id` scopes the minion to a parent encounter so
/// room reset / boss despawn cleans it up alongside the boss.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
pub fn spawn_runtime_minion(sprite_content: &ambition_sprite_sheet::SpriteContent,
    commands: &mut Commands,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    session_scope: SessionSpawnScope,
    id: impl Into<String>,
    world_pos: ae::Vec2,
    half_size: ae::Vec2,
    character_id: &str,
    encounter_id: impl Into<String>,
    // Allegiance of the spawned minion. Boss adds pass `Enemy` +
    // `hostile_to_player`; the puppy-slug-gun passes `Player` + `passive` so the
    // summon damages the player's enemies (via the `can_damage` matrix) but never
    // the player, and just wanders rather than targeting.
    faction: ambition_characters::actor::ActorFaction,
    aggression: ambition_combat::components::ActorAggression,
) -> bevy::ecs::entity::Entity {
    let root = commands.spawn_empty().id();
    spawn_runtime_minion_into(&sprite_content,
        &mut RootScope::new(commands, session_scope, root),
        authored_sheets,
        prepared,
        id,
        world_pos,
        half_size,
        character_id,
        encounter_id,
        faction,
        aggression,
        // A boss minion keeps the vitals its character authored, hazard and all.
        None,
        true,
    );
    root
}

/// Populate a summoned minion onto a root the construction executor allocated.
#[allow(clippy::too_many_arguments)]
pub fn spawn_runtime_minion_into(sprite_content: &ambition_sprite_sheet::SpriteContent,
    scope: &mut RootScope,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    id: impl Into<String>,
    world_pos: ae::Vec2,
    half_size: ae::Vec2,
    character_id: &str,
    encounter_id: impl Into<String>,
    faction: ambition_characters::actor::ActorFaction,
    aggression: ambition_combat::components::ActorAggression,
    // Health for THIS occurrence, overriding the character's authored vitals.
    // See `ambition_characters::summon::SummonSpec::health`.
    health: Option<u32>,
    // Whether this occurrence keeps the character's authored contact hazard.
    keeps_contact_damage: bool,
) {
    let id = id.into();
    let encounter_id = encounter_id.into();
    let aabb = ae::Aabb::new(world_pos, half_size);
    let brain = ambition_entity_catalog::placements::CharacterBrain::Custom(character_id.into());
    // Summons name prepared characters. Preflight resolves the same registry
    // before reserving or constructing the batch, so reaching this failure means
    // preparation and construction disagreed.
    let Some(body) = prepared
        .get(character_id)
        .and_then(|prepared| prepared.body_blueprint().ok())
    else {
        panic!(
            "boss summon `{id}` names `{character_id}`, which is not a prepared \
             character that can build a body — and it reached construction, so \
             the row was never preflighted. A summon that resolved nothing used \
             to become a generic `combatant` silently; that is what cost the \
             Gradient Sentinel its minions, and the row it borrowed no longer \
             exists. Register the character."
        );
    };
    // ⛔⛔ THE MOUNT ROLE, ON THE THIRD ROAD THAT DROPPED IT.
    // `CharacterBodyBlueprint::mount` is right here and `new_character_in`
    // swallows it in a `..` — so a summoned `npc_burning_flying_shark`, whose
    // row authors `class: "shark"`, arrived with no `Mountable` and nobody could
    // board it. Placement reads the fact off its own definition and seating now
    // reads it off the prepared seat; this is the same fact on the road that
    // makes a body at runtime.
    //
    // ⚠ TAKEN BEFORE `body` IS MOVED into the seed below.
    let mount_role = body.mount.cloned();
    // A summon has no authored occurrence to name it, so its names are its
    // character's. A caller that stated one would keep a copy of a prepared
    // fact, and the copy did not agree ("Slop Lurker" for the character "Ai
    // Slop").
    let name = body.display_name.to_string();
    let mut enemy = ambition_body_seed::ActorClusterSeed::new_character_in(&sprite_content,
        authored_sheets,
        id.clone(),
        body,
        aabb,
        brain,
        &[],
    );
    if reject_runtime_giant(
        is_limbed_host(prepared.get(character_id)),
        "runtime minion",
        &id,
    ) {
        return;
    }
    // `new_character_in` already set HP from the character's own vitals.
    //
    // ⭐ …AND THE SUMMONER MAY OVERRIDE IT, because the same creature is not the
    // same thing in two games. The burning flying shark authors 6 HP, which is
    // fair where it was written and is one connection in a platform fighter
    // whose move table runs 2–17 — and the pirate's up-B drops it exactly where
    // its rider is, which in a fight is exactly where the hits are. `None`
    // leaves the authored vitals alone, which is every summon that predates
    // this. See `ambition_characters::summon::SummonSpec::health`.
    if let Some(health) = health {
        enemy.health = ambition_characters::actor::BodyHealth::new(
            ambition_characters::actor::Health::new(health.max(1) as i32),
        );
    }
    // ⛔ AND THE SUMMONER MAY DECLINE THE CONTACT HAZARD. The shark's own
    // `ContactDamage` is right for the game it hunts in and wrong for a mount a
    // player rides through a fight. It has been inert only because a neutral
    // body acquires no target — a coincidence of the targeting rules, not a
    // statement — so a rule that says "no contact damage" says it here instead.
    if !keeps_contact_damage {
        enemy.config.tuning.body_contact_damage = false;
    }
    // ⛔⛔ AND ITS DEATH IS NOT WRITTEN DOWN. A summoned body inherits its
    // character's `RespawnPolicy`, which DEFAULTS to `DeadStaysDead` — and that
    // policy means "when this body dies, set the save flag `enemy_<id>_dead`
    // FOREVER". That is a statement about a PLACEMENT: one authored actor,
    // standing in one room, which the player killed. A summon is not a placement.
    // It has no room, it is made fresh every time somebody calls for it, and its
    // `config.id` is a FIXED STRING shared by every instance ever summoned.
    //
    // ⭐⭐ SO ONE DEATH POISONED EVERY LATER SUMMON, PERMANENTLY. The pirate's
    // recovery shark spawns as `smash_ride_shark`; the first one that died wrote
    // `enemy_smash_ride_shark_dead`, and the save mirror of the day — which ran
    // EVERY SIM TICK, not on load — then zeroed `health.current` on the first
    // tick of every shark summoned afterwards, in that save, for good. The rider
    // boarded a body that was alive when it was built and dead one tick later,
    // and the log could only say "its health pool reached zero": no hit had
    // landed, so nothing upstream had anything to report. A fresh save rode
    // perfectly, which is why every test stayed green.
    //
    // ⭐ `OnRoomReenter` IS THE POLICY THAT MEANS "NOT PERSISTED": it writes no
    // flag on death and reads none on load, and it never revives in place.
    enemy.config.tuning.respawn = ambition_entity_catalog::placements::RespawnPolicy::OnRoomReenter;
    // The geometry this body was BUILT from, read before the seed moves into
    // the plan: the quad from the same resolution that sized its collider.
    let (render, sprite_offset) = (enemy.render_size, enemy.posed.map(|geometry| geometry.sprite_offset));
    let definition = prepared
        .get(character_id)
        .expect("resolved above: the body blueprint came from this definition");
    EnemyActorSpawnPlan::hostile(
        format!("Runtime minion: {name}"),
        id.clone(),
        name.clone(),
        enemy,
    )
    .with_faction(faction)
    .with_aggression(aggression)
    .spawn_into(&mut scope.reborrow());
    scope.insert(ambition_combat::components::EncounterMob::new(encounter_id));
    // A summon wears its character like a placement does, so its identity is
    // `CharacterForm` rather than only the config's sprite id. The grant writes
    // no health or contact tuning, so the per-summon overrides above stand.
    initialize_prepared_character(&sprite_content, &mut scope.reborrow(), definition, prepared.generation());
    // The authored mount role captured above, on the body that now exists.
    if let Some(mount) = mount_role.as_ref() {
        attach_mount_role_from(
            &mut scope.entity_scope(),
            mount.class.as_deref(),
            Some(aabb.half_size() * 2.0),
            mount.death_splash,
            mount.saddle,
            mount.back,
            &mount.ledges,
            &mount.drawn_ledges,
            mount.saddle_on.as_deref(),
            published_surfaces_of(&sprite_content, definition),
            &mount.slope,
            mount.slope_follows.as_deref(),
            1.0,
            &mount.pilotable_classes,
        );
    }
    if let Some(rs) = render {
        scope.insert(ambition_combat::components::ActorRenderSize(rs));
    }
    if let Some(offset) = sprite_offset {
        scope.insert(ambition_combat::components::ActorSpriteOffset(offset));
    }
}

/// A body built from a prepared character WEARS it, in the construction batch:
/// the identity, the kit (holding the character's weapon, resolved before the
/// kit is granted so the kit is written already holding it) and the memo that
/// tells the re-template pass this body is current.
///
/// Answers to no match: the character's own feel is the whole answer (see
/// `MatchRules::body_over`). An unregistered held item is a WARNING, not a
/// refusal: the body is fine without it.
fn initialize_prepared_character(sprite_content: &ambition_sprite_sheet::SpriteContent,
    scope: &mut RootScope,
    definition: &ambition_characters::prepared::PreparedCharacterDefinition,
    generation: ambition_characters::prepared::CharacterCatalogGeneration,
) {
    initialize_prepared_character_with(sprite_content, scope, definition, generation, crate::character_body::KitOwnership::Grant);
}

/// [`initialize_prepared_character`], for a road that owns the body's kit: a
/// boss, whose repertoire is its encounter's authored moveset
/// (`KitOwnership::CallerResolved`).
fn initialize_prepared_character_with(sprite_content: &ambition_sprite_sheet::SpriteContent,
    scope: &mut RootScope,
    definition: &ambition_characters::prepared::PreparedCharacterDefinition,
    generation: ambition_characters::prepared::CharacterCatalogGeneration,
    kit: crate::character_body::KitOwnership,
) {
    scope.insert(ambition_characters::actor::CharacterForm::new(
        definition.id.as_str(),
    ));
    let held = definition.held_item.as_deref().and_then(|id| {
        let spec = ambition_characters::brain::held_item_by_id(id);
        if spec.is_none() {
            bevy::log::warn!(
                "character `{}` holds `{id}`, which is not a registered held item",
                definition.id.as_str()
            );
        }
        spec.map(HeldItem::new)
    });
    crate::character_body::grant_prepared_character_body(&sprite_content,
                ambition_body_seed::BaselineBoundary::Construction,
        &mut scope.entity_scope(),
        definition,
        generation,
        kit,
        definition.movement_tuning,
        held.as_ref().map_or(ambition_characters::repertoire::Hand::Empty, |held| {
            ambition_characters::repertoire::Hand::Holding(&held.spec)
        }),
    );
    if let Some(held) = held {
        scope.insert(held);
    }
    // The one physical fact no seed carries. Health and weight are built into
    // the seed from the same vitals, and a derive never revisits a body this
    // batch stamps as worn, so an authored mass left out here would be lost.
    if let Some(mass) = definition.vitals.mass {
        scope.insert(ambition_platformer2d_shared_tangle::body::Mass(mass));
    }
}

/// The respawn policy an authored enemy placement is built with: its own, or the
/// engine's answer for a placement that states none. ONE resolution, read by the
/// constructor and by whoever resolves the placement's [`RecordedFate`], so the
/// two cannot disagree about whether this body keeps a death record.
pub fn placement_respawn(
    spec: &ambition_platformer2d_world::rooms::EnemySpawnSpec,
) -> ambition_entity_catalog::placements::RespawnPolicy {
    spec.respawn.unwrap_or(UNDESCRIBED_BODY_RESPAWN)
}

/// Default for placements that do not author a respawn policy. Named actors use
/// their explicit policy; ordinary unspecified room bodies respawn on reentry.
pub const UNDESCRIBED_BODY_RESPAWN: ambition_entity_catalog::placements::RespawnPolicy =
    ambition_entity_catalog::placements::RespawnPolicy::OnRoomReenter;

/// Populate an ordinary enemy onto a preallocated construction root. Giant
/// limbs are explicit construction rows and use the giant host/limb paths.
#[allow(clippy::too_many_arguments)]
pub fn spawn_enemy_with_faction_into(sprite_content: &ambition_sprite_sheet::SpriteContent,
    scope: &mut RootScope,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    // The published controller policies, so this PLACEMENT may name one.
    // See `EnemySpawnSpec::brain_profile`.
    profiles: &ambition_characters::actor::character_catalog::BrainProfileRegistry,
    authored: &ambition_platformer2d_world::rooms::Authored<
        ambition_platformer2d_world::rooms::EnemySpawnSpec,
    >,
    paths: &[(String, ambition_platformer2d_core::KinematicPath)],
    faction: ambition_characters::actor::ActorFaction,
    fate: RecordedFate,
) {
    // The authored placement, lowered to the one plan every surface will
    // lower to (see `spawn::character_spawn_plan`). It owns the two questions
    // that are not the archetype's: WHICH character this instantiates, and who
    // drives it. Everything the seed still reads off `authored` below is what
    // phases 2–4 move onto the character.
    //  THE THREE OUTCOMES ARE TWO (AC6). This read *complete character →
    // built from it · unnamed or incomplete → the archetype builds it and the
    // character patches it · named but unprepared → a fault, and the archetype
    // keeps the body*. Two of those three arms end at an archetype, and there is
    // no archetype. So the question is no longer *which road builds this body*
    // but simply *which character is it*, and the answer is required.
    let character = authored.payload.gameplay_character_id();
    let plan = self::character_spawn_plan::CharacterSpawnPlan::new(
        character,
        self::character_spawn_plan::SpawnContext {
            feature_id: &authored.id,
            aabb: authored.aabb,
        },
    );
    //  the placement NAMED a character and construction cannot find it —
    // the Iron Mary case, and the reason this is a refusal rather than a
    // shrug: a body authored as Iron Mary and quietly built as a shark rider
    // looks exactly like a working spawn.
    let definition = plan.definition(prepared).unwrap_or_else(|missing| {
        panic!(
            "enemy `{}` names character `{missing}`, which this composition has \
             not registered — and it reached construction, so the row was never \
             preflighted (see `ActorConstructionError::BodyCharacterNotRegistered`)",
            authored.id,
        )
    });
    //  CHARACTER-FIRST, and there is no second road. A character's body is
    // built from its own facts and it WEARS itself, so its kit arrives through
    // the one writer every worn body uses.
    let body = definition.body_blueprint().unwrap_or_else(|missing| {
        panic!(
            "enemy `{}`: {missing}. It reached construction, so the row was \
             never preflighted (see \
             `ActorConstructionError::BodyCharacterIsIncomplete`)",
            authored.id,
        )
    });
    {
        let mut body = body;
        //  WHO DRIVES THIS ONE, if the placement said. The last of the
        // three authorities to become authorable at the placement: a character
        // states what a body IS, a `BrainProfile` states how a driver decides,
        // and until now only the character could name a profile — so one
        // creature had exactly one way to be played everywhere it appeared.
        //
        //  a name that resolves to nothing is a REFUSAL, the same contract
        // `CharacterDefinition::autonomous_policy` carries. An explicit
        // reference that misses must never read as silence, or the level says
        // "guard this door" and the body patrols.
        if let Some(reference) = &authored.payload.brain_profile {
            let resolved = reference.resolve_in(definition.provider.as_str());
            match profiles.get(&resolved) {
                Some(profile) => body.autonomous_profile = Some(*profile),
                None => panic!(
                    "EnemySpawn `{}` names the controller profile `{reference}`, \
                     which resolves to `{resolved}` against character `{}`'s \
                     provider and is not published. Published: [{}]",
                    authored.id,
                    definition.id.as_str(),
                    profiles.ids().collect::<Vec<_>>().join(", "),
                ),
            }
        }
        let mut enemy = ambition_body_seed::ActorClusterSeed::new_character_in(&sprite_content,
            authored_sheets,
            plan.context().feature_id.to_string(),
            body,
            plan.context().aabb,
            authored.payload.brain.clone(),
            paths,
        );
        // INITIAL ORIENTATION IS A PLACEMENT FACT. The character constructor
        // intentionally has no stage-direction opinion; seed the body's one
        // authoritative facing here, before the entity is spawned. Wanderer and
        // every other controller then consume ordinary body orientation rather
        // than learning a Mary-O/game-specific default.
        enemy.kin.facing = authored.payload.facing.sign();
        let plane = match authored.payload.plane {
            ambition_platformer2d_world::rooms::SpawnPlane::Playable => None,
            ambition_platformer2d_world::rooms::SpawnPlane::Behind => {
                Some(ambition_platformer2d_core::DepthPlane::BEHIND)
            }
        };
        // The PLACEMENT's respawn policy — the one fact here that is neither
        // the character's nor the controller's (ADR 0022).
        //
        //  TWO authorities now, and the second is STATED rather than
        // borrowed. The PLACEMENT owns respawn policy (ADR 0022); a body whose
        // placement says nothing takes the engine's own answer for an undescribed
        // one. The middle authority — "whatever archetype row this brain key
        // happens to name" — is what AC6 deleted, and it was reached by a lookup
        // that could not fail. It answered `OnRoomReenter` for every body that
        // got this far, which is what `UNDESCRIBED_BODY_RESPAWN` says on purpose.
        enemy.config.tuning.respawn = placement_respawn(&authored.payload);
        // A placement the save says died is built dead: zero HP is the single
        // liveness authority (`alive()` reads it), and a persisting policy never
        // revives on its own.
        if fate == RecordedFate::Dead {
            enemy.health.health.current = 0;
        }
        // So the giant GNU, a mount whose authored profile states it never seeks anybody, was
        // handed its hostility back one line after construction resolved it correctly. A
        // placement may still overrule, which is what a disposition is for.
        enemy.config.tuning.is_hostile = authored
            .payload
            .disposition
            .map_or(enemy.config.tuning.is_hostile, |disposition| {
                disposition.is_hostile()
            });
        let body_size = enemy.kin.size();
        spawn_solo_enemy_into(
            &mut scope.reborrow(),
            enemy,
            authored,
            faction,
        );
        if let Some(plane) = plane {
            scope.insert(plane);
        }
        // IT WEARS ITSELF, so its kit comes from its character rather than from
        // `enemy.spec.melee`.
        initialize_prepared_character(&sprite_content, &mut scope.reborrow(), definition, prepared.generation());
        //  a body that states no mount gets no role, and that is the whole
        // rule now. The other arm read the archetype row this placement's brain
        // key happened to name — which for every migrated character was the
        // reserved `combatant` row, stating no mount class, so it was already
        // answering "nothing" by the longest available route.
        attach_character_mount_role(sprite_content, &mut scope.entity_scope(), definition, body_size);
    }
    //  THE ARCHETYPE ROAD ENDED HERE. What stood below
    // was a SECOND constructor: resolve a row for the placement's brain key —
    // settling for the generic `combatant` when nothing matched — build the body
    // from it, then re-apply the placement's respawn and disposition because the
    // character-first road above had already done both on its own.
    //
    //  a body is built from a character.
}

/// One giant hand's fully-resolved construction facts, computed at PLAN time
/// from the giant's authored box — no `Entity`, no live world.
pub struct GiantHandPlan {
    /// The character the hand is built from (`CharacterHands::character`).
    pub character: String,
    pub slot: LimbSlot,
    /// Stable spawned identity under the giant, deterministic across runs.
    pub ordinal: u64,
    pub feature_id: String,
    /// Where the hand body starts, in world space.
    pub aabb: ae::Aabb,
    /// Host-local idle anchor (the `Limb::home_offset`), stated relative to the
    /// giant's center.
    pub home_offset: ae::Vec2,
}

/// Does this body have hands (`CharacterHands`)? Then it is a limbed host: the
/// planner builds it as one host row and a row for each hand, and a road that
/// cannot plan rows refuses it rather than build a body without its hands.
///
/// The CHARACTER is the only thing that says so. A mount class (`"giant"`) is
/// a piloting fact: it cannot say which character each hand is.
pub fn is_limbed_host(
    character: Option<&ambition_characters::prepared::PreparedCharacterDefinition>,
) -> bool {
    limbs_of(character).is_some()
}

/// The hands a limbed host's character states, if it has any: the one reading
/// of [`is_limbed_host`], for the planner that builds them.
pub fn limbs_of(
    character: Option<&ambition_characters::prepared::PreparedCharacterDefinition>,
) -> Option<&ambition_characters::actor::CharacterHands> {
    character.and_then(|definition| definition.hands.as_ref())
}

/// Refuse a limbed host on a runtime hostile-spawn path.
///
/// Summon effects, encounter waves, and runtime minions do NOT go through the
/// construction planner, so they cannot lower a giant into its host + two hand
/// rows (the only shape that gives a giant its rig — see [`giant_cluster_rows`]).
/// Rather than silently produce a handless giant, these origins refuse a
/// limbed host outright and log why. Authored and provider-staged giants
/// ARE supported; they lower through the planner. Returns `true` (having logged)
/// when the caller should skip the spawn.
pub(crate) fn reject_runtime_giant(
    //  the ANSWER, not the evidence. This took an
    // `Option<&ArchetypeSpec>` and asked the question itself, which forced every
    // caller to answer it the same way — and the two staged callers had a
    // CHARACTER available and no way to spend it. A refusal that only refuses
    // lets each origin ask in the terms it actually has: the staged paths ask
    // `is_limbed_host` with their character, the summon and encounter paths ask
    // `spec_is_limbed_host` because a spec is all they hold.
    //
    //  `false` is still the right answer for a character-first body with no
    // archetype at all: the giant's limbs are planned rows, and such a body
    // reaches the world through the planner, which is the road this protects.
    is_limbed_host: bool,
    origin: &str,
    id: &str,
) -> bool {
    if is_limbed_host {
        bevy::log::error!(
            target: "ambition_platformer2d::construction",
            "{origin} refuses `{id}`: a body with hands carries a limb rig and is only \
             constructible through the planner (authored or provider-staged); refusing rather than \
             spawning it without its hands"
        );
        return true;
    }
    false
}

/// The two hands of a limbed host, built from its [`CharacterHands`]: each is
/// its `character`, and the right one rests at its `rest` (the left at its
/// mirror); without a rest the hands rest beside the body, sized from it.
///
/// [`CharacterHands`]: ambition_characters::actor::CharacterHands
pub fn giant_hand_plans(
    giant_id: &str,
    giant_aabb: ae::Aabb,
    hands: &ambition_characters::actor::CharacterHands,
) -> Vec<GiantHandPlan> {
    //  the giant's own placement decides the hand geometry. This took an
    // `Option<&ArchetypeSpec>` and preferred that row's `default_size`; callers
    // handed it the reserved `combatant` fallback purely to satisfy the
    // signature, so the hands of a body with no archetype were sized by an
    // archetype. No surviving row authored one, so this is the same geometry
    // with the pretence removed.
    let giant_half = giant_aabb.half_size();
    let giant_center = giant_aabb.center();
    let hand_size = ae::Vec2::new(giant_half.x * 0.7, giant_half.y * 0.7);
    let home_r = hands
        .rest
        .map(|(x, y)| ae::Vec2::new(x, y))
        .unwrap_or(ae::Vec2::new(giant_half.x * 0.55, giant_half.y * 0.15));
    let home_l = ae::Vec2::new(-home_r.x, home_r.y);
    // The limbs besides the hands rest where they say. A slot name that is
    // not a limb slot builds no limb: it is a load error of the content.
    let more = hands.more.iter().filter_map(|limb| match LimbSlot::from_str(&limb.slot) {
        Ok(slot) => Some((slot, ae::Vec2::new(limb.rest.0, limb.rest.1), limb.slot.as_str())),
        Err(error) => {
            bevy::log::error!("the limb slot {:?} of a body with hands is refused: {error}", limb.slot);
            None
        }
    });
    [
        (LimbSlot::HAND_LEFT, home_l, "left"),
        (LimbSlot::HAND_RIGHT, home_r, "right"),
    ]
    .into_iter()
    .chain(more)
    .enumerate()
    .map(|(ordinal, (slot, home, tag))| GiantHandPlan {
        character: hands.character.clone(),
        slot,
        ordinal: ordinal as u64,
        feature_id: giant_hand_feature_id(giant_id, tag),
        aabb: ae::Aabb::new(giant_center + home, hand_size * 0.5),
        home_offset: home,
    })
    .collect()
}

/// It deliberately takes `giant_id: &str`, never an `Entity`: the old form used `giant.index()`
/// (an allocator slot), which handed the hands a different `SimId` every run and broke
/// snapshot/replay determinism (netcode.md N3.2 boss-hand residual).
fn giant_hand_feature_id(giant_id: &str, side: &str) -> String {
    format!("giant_gnu_hand_{side}_{giant_id}")
}

/// The standing surfaces `definition`'s sheet publishes, at the scale its
/// body is drawn at (`ambition_sprite_sheet::surfaces`), or `None` for a body
/// that is not drawn from its sheet at an authored scale.
fn published_surfaces_of(sprite_content: &ambition_sprite_sheet::SpriteContent,
    definition: &ambition_characters::prepared::PreparedCharacterDefinition,
) -> Option<std::sync::Arc<ambition_characters::actor::SurfaceTable>> {
    let sheet = definition.sheet.as_deref()?;
    let Some(&ambition_characters::actor::definition::BodySource::SpriteAuthored { world_per_pixel }) = definition.body.as_ref()
    else {
        return None;
    };
    ambition_sprite_sheet::surfaces::published_surfaces(&sprite_content, sheet, world_per_pixel).map(std::sync::Arc::new)
}

/// The mount role and the standing surfaces `definition` authors
/// (`CharacterMount`), on a body of `body_size` built from it: the same for a
/// placed body and a peaceful NPC (the Hall's giant). A body that states no
/// mount gets nothing.
fn attach_character_mount_role(
    sprite_content: &ambition_sprite_sheet::SpriteContent,
    scope: &mut EntityScope,
    definition: &ambition_characters::prepared::PreparedCharacterDefinition,
    body_size: ae::Vec2,
) {
    let Some(mount) = definition.mount.as_ref() else {
        return;
    };
    attach_mount_role_from(
        scope,
        mount.class.as_deref(),
        Some(body_size),
        mount.death_splash,
        mount.saddle,
        mount.back,
        &mount.ledges,
        &mount.drawn_ledges,
        mount.saddle_on.as_deref(),
        published_surfaces_of(sprite_content, definition),
        &mount.slope,
        mount.slope_follows.as_deref(),
        definition.vitals.mass.unwrap_or(1.0),
        &mount.pilotable_classes,
    );
}

/// The mount role, from values: a CHARACTER that states it is rideable is the
/// only thing that produces a `Mountable`. A body that authors a `back` gets
/// its [`ambition_mount::BackLedge`] whether or not it is a mount: where a
/// body can stand on it is a fact of the body.
#[allow(clippy::too_many_arguments)]
fn attach_mount_role_from(
    scope: &mut EntityScope,
    mount_class: Option<&str>,
    default_size: Option<ae::Vec2>,
    death_splash: Option<i32>,
    saddle: Option<(f32, f32)>,
    back: Option<ambition_characters::actor::MountBack>,
    ledges: &[ambition_characters::actor::MountBack],
    drawn_ledges: &[String],
    saddle_on: Option<&str>,
    surfaces: Option<std::sync::Arc<ambition_characters::actor::SurfaceTable>>,
    slope: &[(f32, f32)],
    slope_follows: Option<&str>,
    mass: f32,
    pilotable: &[String],
) {
    if let Some(class) = mount_class {
        // Where the rider's soles rest: the authored saddle, or the mount's
        // top — a creature ridden on its back. The rider's own height is the
        // sync's business, so no rider size is guessed here (it guessed 40).
        let mount_size = default_size.unwrap_or(ae::Vec2::new(64.0, 64.0));
        let seat = saddle.map_or_else(
            || ae::Vec2::new(0.0, -mount_size.y * 0.5),
            |(x, y)| ae::Vec2::new(x, y),
        );
        scope.insert((
            ambition_mount::Mountable {
                seat,
                class: ambition_mount::MountClass(class.to_string()),
                control_grant: ambition_mount::ControlGrant::Total,
                death_impact: match death_splash {
                    Some(amount) => ambition_mount::MountDeathImpact::Splash(amount),
                    None => ambition_mount::MountDeathImpact::Dismount,
                },
            },
            // A heavy mount keeps the pair's center of gravity near itself, so
            // the lighter rider orbits it under a gravity flip (sync reads Mass).
            ambition_platformer2d_shared_tangle::body::Mass(mass),
        ));
    }
    if let Some(back) = back {
        scope.insert(ambition_mount::BackLedge {
            back,
            ledges: ledges.to_vec(),
            drawn: drawn_ledges.iter().map(ambition_mount::DrawnLedge::new).collect(),
            // A drawn ledge with no published surface is not ground.
            surfaces: surfaces.filter(|_| !drawn_ledges.is_empty() || slope_follows.is_some()),
            saddle_on: saddle_on.map(str::to_string),
            slope: slope.iter().map(|&(x, y)| ae::Vec2::new(x, y)).collect(),
            slope_drawn: slope_follows.map(ambition_mount::DrawnLedge::new),
        });
    }
    // The licence itself is the character grant's (`grant_prepared_character_body`),
    // which every caller of this function has already run; the rider's mass
    // goes with it so the pair's center of gravity is weighed.
    if !pilotable.is_empty() {
        scope.insert(ambition_platformer2d_shared_tangle::body::Mass(mass));
    }
}

/// Construct the same physical envelope that body integration publishes.
fn built_footprint(seed: &ambition_body_seed::ActorClusterSeed) -> CenteredAabb {
    let mut footprint = CenteredAabb::from_center_size(seed.kin.pos, seed.kin.size());
    ambition_combat::body_geometry::publish_body_footprint(
        &mut footprint,
        &seed.kin,
        seed.kin.canonical_size,
    );
    footprint
}

/// Single-entity hostile spawn — the common path after composite
/// mount/rider fan-out has been handled. Returns the spawned body entity.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_solo_enemy_into(
    scope: &mut RootScope,
    enemy: ambition_body_seed::ActorClusterSeed,
    authored: &ambition_platformer2d_world::rooms::Authored<
        ambition_platformer2d_world::rooms::EnemySpawnSpec,
    >,
    faction: ambition_characters::actor::ActorFaction,
) {
    // The geometry this body was BUILT from, read before the seed moves into
    // the plan: the quad from the same resolution that sized its collider.
    let (render, sprite_offset) = (enemy.render_size, enemy.posed.map(|geometry| geometry.sprite_offset));
    EnemyActorSpawnPlan::hostile(
        format!("Feature actor enemy: {}", authored.name),
        authored.id.clone(),
        authored.name.clone(),
        enemy,
    )
    .with_faction(faction)
    .spawn_into(&mut scope.reborrow());
    // A named catalog character carries its authored sprite render size on the
    // shared `ActorRenderSize` (the same component the peaceful-NPC path sets), so
    // the sprite draws at the authored scale and matches the body the per-frame
    // `CenteredAabb` sync derives from the sprite-sized collision.
    if let Some(rs) = render {
        scope.insert(ambition_combat::components::ActorRenderSize(rs));
    }
    if let Some(offset) = sprite_offset {
        scope.insert(ambition_combat::components::ActorSpriteOffset(offset));
    }
}
/// Human label for an authored NPC: the catalog `display_name` for the
/// spawn's `character_id`, falling back to the authored world-IR name.
///
/// The character an NPC placement names, if it names one.
pub fn npc_character_id(interactable: &ambition_interaction::Interactable) -> Option<&str> {
    match &interactable.kind {
        ambition_interaction::InteractionKind::Npc { character_id, .. } => character_id.as_deref(),
        _ => None,
    }
}

/// The prepared character's display name: the barrier prepares every catalog
/// row, so the prepared cast answers for every id the catalog knows and this
/// label is the same name `id_for_display_name` resolves back.
fn npc_display_label(
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    interactable: &ambition_interaction::Interactable,
    authored_name: &str,
) -> String {
    let ambition_interaction::InteractionKind::Npc { character_id, .. } = &interactable.kind else {
        return authored_name.to_string();
    };
    let Some(character_id) = character_id.as_deref() else {
        return authored_name.to_string();
    };
    match prepared.get(character_id) {
        Some(prepared) => prepared.display_name.clone(),
        None => {
            warn!(
                character_id,
                authored_name,
                "NPC spawn names a character nobody prepared; \
                 falling back to the authored name for its label"
            );
            authored_name.to_string()
        }
    }
}

pub fn spawn_interactable_into(sprite_content: &ambition_sprite_sheet::SpriteContent,
    scope: &mut RootScope,
    catalog: &CharacterCatalog,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    // ⭐⭐ THE RUNTIME COMPONENT AND ITS AUTHORED NAME, NOT THE AUTHORED SPEC.
    // This took `Authored<InteractableSpec>` and converted it here with
    // `body::spawn_static::interactable_from_authored` — an
    // authored-content conversion reached UPWARD from a spawn primitive, and the
    // last of F1's sixteen references. ⇒ The caller already owns it:
    // `spawn_static.rs` both defines that conversion and calls this function.
    //
    // ⚠ `authored_name` rides beside it because `Interactable` carries none, and
    // inventing a field on the runtime component to save a parameter would move
    // authored vocabulary DOWN to avoid passing it.
    interactable: &ambition_interaction::Interactable,
    authored_name: &str,
    paths: &[(String, ambition_platformer2d_core::KinematicPath)],
    // The developer brain knobs, as a VALUE. See `resolve_npc_brain`: the sim
    // reads a session-owned override the dev tool writes, never the dev crate.
    forced_brains: &ambition_characters::brain::AuthoredBrainOverride,
    // Applies to an NPC body; a switch or a door has no recorded fate.
    fate: RecordedFate,
) {
    // The facing gate is the root's, whichever body the row becomes (Q63).
    if interactable.requires_facing {
        scope.insert(ambition_combat::components::RequiresFacing);
    }
    if matches!(
        interactable.kind,
        ambition_interaction::InteractionKind::Npc { .. }
    ) {
        // Every LDtk `NpcSpawn` shares the identifier "NpcSpawn", so the world
        // IR's `Authored.name` is never the character's label — the human label
        // is the prepared character's, keyed by the spawn's `character_id`. The
        // LDtk crate deliberately has no character dependency, so this is the
        // first seam that can resolve it. Everything reading `ActorIdentity.name`
        // (nameplates, interaction banner, dialogue speaker fallback, speech
        // SFX keying, and the `id_for_display_name` sprite-size lookup) depends
        // on this being the display name.
        let label = npc_display_label(prepared, interactable, authored_name);
        let mut plan = NpcActorSpawnPlan::peaceful(&sprite_content,
            catalog,
            authored_sheets,
            prepared,
            format!("Feature actor npc: {label}"),
            interactable.id.clone(),
            label,
            interactable.aabb,
            interactable.clone(),
            paths,
            forced_brains,
        );
        // A person the save says was killed is built dead (ADR 0022), whether or
        // not they were ever provoked.
        match fate {
            RecordedFate::Dead => plan.seed.health.health.current = 0,
            RecordedFate::Provoked => plan.provoke(prepared),
            RecordedFate::AsAuthored => {}
        }
        plan.spawn_into(&sprite_content, &mut scope.reborrow(), prepared);
    } else if let ambition_interaction::InteractionKind::Custom(payload) = &interactable.kind {
        if let Some(activation) = ambition_platformer2d_interaction::switches::SwitchActivation::parse_custom(payload) {
            scope.insert_session_scoped((
                    Name::new(format!("Feature switch: {authored_name}")),
                    FeatureSimEntity,
                    RoomVisual,
                    FeatureId::new(interactable.id.clone()),
                    FeatureName::new(authored_name.to_string()),
                    CenteredAabb::from_aabb(interactable.aabb),
                    SwitchFeature::new(activation),
            ));
        } else {
            bevy::log::error!(
                target: "ambition_platformer2d::construction",
                "interactable `{}` carries an unparseable Custom payload; the row will fail \
                 boundary verification",
                interactable.id
            );
        }
    }
}

/// Spawn one hostile actor for an encounter wave.
///
/// The encounter system still owns wave timing, but the mob itself is a normal
/// feature entity queried by actor, projectile, rendering, and health systems.
pub fn spawn_encounter_mob(sprite_content: &ambition_sprite_sheet::SpriteContent,
    commands: &mut Commands,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    // The prepared cast — the body authority for every encounter mob that
    // names a character. `kind` is controller policy, not an alternate body key.
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    session_scope: SessionSpawnScope,
    encounter_id: impl Into<String>,
    mob: crate::EncounterMobSeed<'_>,
) {
    let crate::EncounterMobSeed {
        id,
        character,
        brain,
        pos,
        size,
    } = mob;
    let encounter_id = encounter_id.into();
    let aabb = ae::Aabb::new(pos, size * 0.5);
    //  the DISPLAY name is what the renderer binds a sheet from.
    // `rebuild_actor_render_index` publishes `ActorConfig::name`, and `upgrade_actor_sprites`
    // resolves name-first against the character registry.
    let label = character.map_or_else(
        || id.clone(),
        |character_id| match prepared.get(character_id) {
            Some(prepared) => prepared.display_name.clone(),
            None => {
                warn!(
                    character_id,
                    mob_id = id.as_str(),
                    "encounter mob names a character nobody prepared; it will draw the \
                     unclaimed-body placeholder"
                );
                id.clone()
            }
        },
    );
    // The character is the body authority. A wave that names a character
    // must resolve a prepared definition whose body blueprint is complete. A
    // missing/unregistered/incomplete character is a content fault handled by the
    // refusal below; `kind` never substitutes another body.
    let prepared_character = match character {
        None => None,
        Some(character_id) => match prepared.get(character_id) {
            Some(definition) => Some(definition),
            None => {
                //  A `report_unprepared_character(.., Some("its archetype"))` STOOD HERE AND
                // WAS A LIE (AC6). It warned rather than refused, on the reasoning that *"a
                // wave always has an archetype to fall back to — `new_in` resolves one from the
                // roster"*. This road refuses in its own words instead; the shared rule is for
                // the one road that still HAS a fallback to name.
                None
            }
        },
    };
    let definition = prepared_character.filter(|definition| definition.body_blueprint().is_ok());
    // Nothing failed, because a fallback IS a body.
    //
    //  AC6 removed the fallback rather than the silence.
    let mut enemy = match definition {
        Some(definition) => {
            let enemy = ambition_body_seed::ActorClusterSeed::new_character_in(&sprite_content,
                authored_sheets,
                // The instance identity.  NOT the character: two goblins in one
                // wave are two bodies, and every id-keyed index in the actor
                // runtime — the encounter's own `FeatureId` liveness lookup
                // included — would collapse them into one.
                id.clone(),
                definition
                    .body_blueprint()
                    .expect("the filter above kept only character-complete definitions"),
                aabb,
                brain,
                &[],
            );
            enemy
        }
        None => panic!(
            "encounter wave mob `{id}` is of kind `{brain:?}` and names no \
             character that can build a body — either the wave names none, or \
             the one it names is unregistered or cannot state how it moves. The \
             wave used to fill with generic `combatant` bodies and read as a \
             working encounter."
        ),
    };
    if reject_runtime_giant(
        is_limbed_host(character.and_then(|id| prepared.get(id))),
        "encounter wave",
        &id,
    ) {
        return;
    }
    // A wave mob is not a placement: its id is minted per run, so a persisted
    // death would be a save flag nothing reads. As for summons, `OnRoomReenter`
    // is the policy that keeps no record.
    enemy.config.tuning.respawn = ambition_entity_catalog::placements::RespawnPolicy::OnRoomReenter;
    // The geometry this body was BUILT from, read before the seed moves into
    // the plan: the quad from the same resolution that sized its collider.
    let (render, sprite_offset) = (enemy.render_size, enemy.posed.map(|geometry| geometry.sprite_offset));
    let entity = EnemyActorSpawnPlan::hostile(
        format!("Encounter mob: {id}"),
        id.clone(),
        label,
        enemy,
    )
    .spawn(commands, session_scope);
    // The mob wears its authored character, so identity/kit state follows the
    // same character seam used by the other body-construction roads.
    if let Some(definition) = definition {
        initialize_prepared_character(&sprite_content,
            &mut RootScope::new(commands, session_scope, entity), definition, prepared.generation());
        if definition.autonomous_profile.is_some() {
            use ambition_characters::control::brain_binding::{AuthoredBrainContext, BrainBinding};
            commands.entity(entity).insert((
                BrainBinding::from_character_profile(),
                AuthoredBrainContext::from_placement(pos.x, 0.0),
            ));
        }
    }
    commands.entity(entity).insert((
        EncounterMob::new(encounter_id),
        ambition_platformer2d_shared_tangle::gameplay_presentation::ActorEntrance::FadeIn,
    ));
    if let Some(rs) = render {
        commands
            .entity(entity)
            .insert(ambition_combat::components::ActorRenderSize(rs));
    }
    if let Some(offset) = sprite_offset {
        commands
            .entity(entity)
            .insert(ambition_combat::components::ActorSpriteOffset(offset));
    }
}

#[cfg(test)]
mod giant_hand_identity_tests {
    use super::giant_hand_feature_id;
    use ambition_platformer2d_shared_tangle::sim_id::SimId;

    /// The old form derived the `_N` suffix from `giant.index()`, an allocator slot: this pins
    /// that the suffix is now the authored id instead.
    #[test]
    fn a_giant_hands_feature_id_is_deterministic_from_the_authored_id() {
        assert_eq!(
            giant_hand_feature_id("gnu-42", "left"),
            "giant_gnu_hand_left_gnu-42"
        );
        assert_eq!(
            giant_hand_feature_id("gnu-42", "right"),
            "giant_gnu_hand_right_gnu-42"
        );
        // Two different giants → two different hand ids (no live collision);
        // the SAME giant id → the SAME hand id (determinism across sims).
        assert_ne!(
            giant_hand_feature_id("gnu-42", "left"),
            giant_hand_feature_id("gnu-99", "left")
        );
        assert_eq!(
            giant_hand_feature_id("gnu-42", "left"),
            giant_hand_feature_id("gnu-42", "left")
        );
    }

    /// A spawned hand lands in the SPAWNED namespace parented to the giant —
    /// `SimId::spawned(giant_placement, ordinal)` — not the authored `placement:` namespace.
    #[test]
    fn a_giant_hand_sim_id_is_a_spawned_child_of_the_giant() {
        let giant = SimId::placement("gnu-42");
        let left = SimId::spawned(&giant, 0);
        let right = SimId::spawned(&giant, 1);
        assert_eq!(left.as_str(), "placement:gnu-42/0");
        assert_eq!(right.as_str(), "placement:gnu-42/1");
        // It is a child of the giant, not a sibling authored placement.
        assert!(left.as_str().starts_with(giant.as_str()));
        assert_ne!(left, giant);
    }
}

#[cfg(test)]
mod runtime_giant_refusal_tests {
    use super::*;
    use bevy::prelude::{App, Update};

    #[test]
    fn a_refused_programmatic_giant_allocates_no_entity() {
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_message::<SpawnActorRequest>();
        //  the giant is a CHARACTER that states its mount class — the
        // only authority on limbs since AC6, where this used to publish a
        // two-row roster whose `test_giant` declared `mount_class:
        // Some("giant")`.
        app.insert_resource(giant_cast());
        app.insert_resource(
            ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
        );
        app.init_resource::<ambition_sprite_sheet::character::sheets::AuthoredSheets>();
        app.init_resource::<ambition_boss_encounter::BossCatalog>();
        ambition_boss_encounter::test_support::install_empty_save(&mut app);
        app.init_resource::<ActiveSessionScope>();
        app.world_mut().resource_mut::<ActiveSessionScope>().begin();
        app.add_systems(Update, apply_spawn_actor_requests);

        let before = app.world().entities().len();
        app.world_mut().write_message(SpawnActorRequest {
            id: "giant_0".to_string(),
            name: "Runtime Giant".to_string(),
            pos: ae::Vec2::ZERO,
            half_size: ae::Vec2::new(16.0, 16.0),
            faction: ambition_characters::actor::ActorFaction::Enemy,
            grudge_against: None,
            kind: SpawnActorKind::Enemy {
                brain: ambition_entity_catalog::placements::CharacterBrain::Custom(
                    "test_giant".to_string(),
                ),
                character: ambition_entity_catalog::CharacterId::from("test_giant"),
            },
        });
        app.update();
        assert_eq!(
            app.world().entities().len(),
            before,
            "a refused giant request must allocate NOTHING — an empty root \
             would rejoin the grudge map as a phantom spawned enemy"
        );
    }

    /// A cast of one limbed host, which is what the refusal
    /// above reads.
    fn giant_cast() -> ambition_characters::prepared::PreparedCharacterRegistry {
        let mut definition = ambition_characters::actor::definition::CharacterDefinition::new(
            "test_giant",
            "Test Giant",
            "test",
        )
        .with_locomotion(ambition_characters::actor::CharacterLocomotion {
            run_speed: 0.0,
            ..Default::default()
        });
        definition.vitals.max_health = Some(2);
        definition.mount = Some(ambition_characters::actor::CharacterMount {
            class: Some("giant".to_string()),
            ..Default::default()
        });
        definition.hands = Some(ambition_characters::actor::CharacterHands {
            character: "npc_giant_gnu_hands".to_string(),
            rest: None,
            more: Vec::new(),
        });
        let finalized = ambition_characters::prepared::prepare_and_finalize_for_test(
            definition,
            &ambition_characters::prepared::CharacterBindings::default(),
        );
        let mut registry = ambition_characters::prepared::PreparedCharacterRegistry::default();
        registry.insert_prepared(finalized.prepared);
        registry
    }
}
