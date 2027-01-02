//! ECS-feature spawn facade.
//!
//! Room-level orchestration and public dynamic-mob entry points stay here, while
//! the concrete family-specific spawn helpers live in smaller sibling modules.
//! This keeps the active ECS path readable without changing the entity shapes
//! or scheduling surfaces that callers use.

use ambition_characters::actor::character_catalog::CharacterCatalog;
use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;
use bevy::prelude::Commands;
use std::collections::{BTreeMap, BTreeSet};

mod continuity;
mod capability_lanes;
mod gravity_construction;
mod content_staging;
pub use content_staging::{
    RoomContentStagingError, RoomContentStagingRegistrationError, RoomContentStagingRegistry,
};

/// A room's authored paths under every spelling they answer to, for the
/// lowering roads that resolve a path reference by string.
///
/// It delegates to `kinematic_path_lookup` now: there is ONE alias set, and a second one cannot
/// drift back in. See that function for the shipped patrol the drift had standing still.
///
/// Lives spawn-side: `RoomSpec` is world-IR vocabulary the combat kit must not
/// name (E2).
pub(crate) fn room_spec_paths(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
) -> Vec<(String, ambition_platformer2d_core::KinematicPath)> {
    ambition_platformer2d_world::rooms::kinematic_path_lookup(&room.kinematic_paths)
}

/// A mutation-free room feature construction failure.
#[derive(Clone, Debug, PartialEq)]
pub enum RoomFeatureConstructionError {
    Placement(ambition_platformer2d_world::placements::PlacementLoweringError),
    ContentStaging(RoomContentStagingError),
    DuplicateAuthoritativeId {
        room: String,
        id: String,
    },
    /// One typed construction lane could not be resolved into a valid plan.
    Construction(ambition_platformer2d_shared_tangle::construction::ConstructionError),
    /// Actor-lane parameters could not be resolved from content — for example
    /// an authored ground item naming a held item no registry provides.
    ActorConstruction(ambition_platformer2d_construction::ActorConstructionError),
}

impl std::fmt::Display for RoomFeatureConstructionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Placement(error) => error.fmt(f),
            Self::ContentStaging(error) => error.fmt(f),
            Self::DuplicateAuthoritativeId { room, id } => write!(
                f,
                "room `{room}` constructs authoritative id `{id}` more than once",
            ),
            Self::Construction(error) => error.fmt(f),
            Self::ActorConstruction(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for RoomFeatureConstructionError {}

/// The complete feature-side artifact prepared before a room mutation begins.
///
/// Interpreter lookup, path flattening, content-stager execution, roster
/// validation, and catalog selection all happen here. Execution only applies
/// these frozen decisions, so startup, reset, transition, hot reload, and
/// restore cannot drift into different room-construction behavior.
#[derive(Clone)]
pub struct RoomFeatureConstructionPlan {
    room: ambition_platformer2d_world::rooms::RoomSpec,
    /// The primary actor-domain construction lane. Every actor-owned
    /// authoritative family is planned here; optional capabilities compose
    /// separate typed lanes beside it instead of entering this domain enum.
    construction: ambition_platformer2d_construction::ActorConstructionPlan,
    /// The capability lanes, as ONE composed value. Each is still
    /// independently typed, planned, committed and verified; what this field
    /// removes is the room plan reimplementing all six of those operations once
    /// per family. See [`capability_lanes::CapabilityLanes`] — every operation
    /// there destructures exhaustively, so a third lane is a compile error at
    /// each step it has to join.
    capability_lanes: capability_lanes::CapabilityLanes,
    /// The frozen catalogs this plan reads — character catalog, hostile roster,
    /// boss profiles. THE copy: actor recipes read it through
    /// `ConstructionExecCtx`, so a cached plan holds one coherent snapshot.
    construction_services: ambition_platformer2d_construction::ActorConstructionServices,
    placement_schemas: String,
    expected_authoritative_ids: BTreeSet<String>,
    /// What this room POINTS AT and did not find. Empty for a clean room.
    ///
    /// Carried on the plan rather than returned as an error: an unresolved reference is a content
    /// defect, not a reason to refuse to build the room — the placeholder art and passive fallbacks
    /// are deliberate, and a blind run must still show something.
    binding_report: ambition_platformer2d_shared_tangle::binding::BindingReport,
    /// The occurrence dispositions this plan was prepared against — the
    /// identities it deliberately did NOT plan, and the ones it planned
    /// somewhere other than where the record puts them. See
    /// [`Self::occurrence_outlook`].
    outlook: ambition_platformer2d_shared_tangle::lifecycle::RoomOccurrenceOutlook,
    continuity_dependencies: continuity::ContinuityDependencies,
    /// The world flags this plan's `present_when` records were answered with,
    /// and each answer: a prefetched plan is reused only while the save still
    /// gives them ([`Self::matches_presence`]).
    presence: BTreeMap<ambition_platformer2d_world::placements::PresenceFact, bool>,
}

/// What the world remembers about its occurrences, and the definitions a room
/// needs in order to act on what it remembers.
///
/// the two travel as ONE value because acting on half the ledger deletes objects. A
/// `Placed` row is a single fact with two consequences: the room whose record minted the
/// occurrence must not mint it again, and the room the occurrence is lying in must rebuild it —
/// even though that room does not own the record. Stating the ledger and the world definitions
/// separately would make that road expressible; this type is what makes it not.
///
/// Nothing is derived from a room the ledger does not name — see
/// [`RoomFeatureConstructionPlan::prepare`](RoomFeatureConstructionPlan::prepare) — so the cost
/// of a large world is a slice, not a scan.
#[derive(Clone, Copy)]
pub struct OccurrenceContinuity<'a> {
    /// Horizon 1: where the occurrences this world has already minted actually
    /// are. THE authority; nothing else may hold a second opinion.
    pub remembered: &'a ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences,
    /// The world the ledger's rows refer to. A room being built resolves from
    /// it only the rooms whose records make the occurrences the ledger says
    /// are lying in it: each row's noted origin
    /// ([`AuthoredOccurrences::origin_of`](ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences::origin_of)).
    pub world: &'a ambition_platformer2d_world::rooms::RoomSet,
    /// THE SECOND DESCRIBER — how to rebuild what no record can.
    ///
    /// a RUNTIME-MINTED occurrence has no authored record in any room, so the reinstatement above
    /// can never settle its debt: the loop searches `world` for a record to relocate and finds
    /// none.
    ///
    /// the two describers are disjoint populations, not a preference order:
    /// the capture takes only `SpawnOrigin::Dynamic` rows and an authored record
    /// can never spell one. `None` is the honest answer for a composition with
    /// no checkpoint behind it.
    pub minted: Option<&'a ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline>,
}

/// What construction planning needs beyond the room's authored content: the
/// recipe table, and the content generation the plan is being prepared against.
#[derive(Clone, Copy)]
pub struct ActorConstructionContext<'a> {
    pub construction_schemas: Option<&'a ambition_platformer2d_shared_tangle::construction::ConstructionSchemaCatalog>,
    pub sprite_content: &'a ambition_sprite_sheet::SpriteContent,
    pub recipes: &'a ambition_platformer2d_construction::ActorConstructionRegistry,
    /// WHO EXISTS — the authored character catalog this construction resolves
    /// names against.
    ///
    /// ⛔⛔ IT TRAVELS HERE BECAUSE THE OTHER FOUR DO. This authority and its
    /// neighbour [`Self::sheets`] used to be BARE POSITIONAL ARGUMENTS, threaded
    /// through `RoomConstructionPlan::prepare_from_parts`,
    /// `RoomConstructionPlan::prepare_spec` and
    /// `RoomFeatureConstructionPlan::prepare` — three signatures, for the single
    /// purpose of being assembled into an `ActorPlacementContext` beside
    /// [`Self::prepared`], [`Self::brain_profiles`] and [`Self::forced_brains`],
    /// which arrived on this type. Five fields of one snapshot, two carriers.
    /// [`Self::for_live_room_construction`]'s own doc states the rule they were
    /// outside of: the authorities are PARAMETERS of one value, so the next one
    /// a room may consult is one signature change that breaks every road at
    /// once.
    ///
    /// ⭐ NOT AN `Option`, unlike its neighbours, and the difference is real:
    /// an absent cast or an absent policy registry is a legal answer meaning
    /// "this composition publishes none". A construction with no catalog cannot
    /// resolve any authored character at all, and every caller already had one
    /// in hand to pass positionally. `CharacterCatalog::empty()` remains the way
    /// to say a composition authors nobody.
    pub characters: &'a CharacterCatalog,
    /// WHAT THEY LOOK LIKE (U1) — the authored sheets, in the same snapshot as
    /// the catalog because what a body looks like decides how big its collision
    /// box is. See [`Self::characters`] for why both travel here.
    pub sheets: &'a ambition_sprite_sheet::character::sheets::AuthoredSheets,
    /// Which generation of prepared content this room plan is bound to. A room
    /// is always content-derived, so this is always
    /// [`ContentBinding::Content`] — the enum exists because the planner also
    /// serves runtime-dynamic construction, which is not.
    pub binding: ambition_platformer2d_shared_tangle::construction::ContentBinding,
    /// ⛔⛤ **THE GENERATION THE CONTENT CAME FROM — the same as [`Self::binding`]
    /// on every road except a content REPLACEMENT.** A door rebuilds a room
    /// inside the generation already running, so the two coincide; a materially
    /// changed hot reload carries N+1 into a world still running N, and its roots
    /// belong to N+1 while its commit boundary must still recognise N as live.
    /// See `ConstructionScope`, which holds the same pair one level down.
    pub incoming: ambition_platformer2d_shared_tangle::construction::ContentBinding,
    /// The prepared cast, when the caller has one — so a lowered NPC can be asked what its
    /// CHARACTER's default autonomous profile is.
    ///
    /// `Option`, and an absent registry is a legal answer rather than a
    /// degraded one: it means no character states a default, which is exactly
    /// what this path assumed before a definition could state one. Every
    /// existing caller keeps its behaviour by saying nothing.
    pub prepared: Option<&'a ambition_characters::prepared::PreparedCharacterRegistry>,
    /// The held items that the room's ground items and characters name.
    pub held_items: &'a ambition_characters::held_items::HeldItemCatalog,
    /// The published controller policies, so a PLACEMENT may name one
    /// (`EnemySpawnSpec::brain_profile`). Same `Option` contract as the cast: an
    /// absent registry means this composition publishes no shared policies,
    /// which is what every level assumed before a placement could name one.
    pub brain_profiles:
        Option<&'a ambition_characters::actor::character_catalog::BrainProfileRegistry>,
    /// What the world remembers about the occurrences it has already minted,
    /// and the definitions needed to act on it — so a rebuild neither mints a
    /// second occurrence for a record whose first one is alive somewhere else,
    /// nor forgets an occurrence that is lying in this room under a record this
    /// room does not own.
    ///
    /// same `Option` contract as the cast and the policies: absent means "this
    /// composition remembers nothing", which is the honest answer for startup,
    /// for provider activation, for a hot reload that replaces the content
    /// wholesale — and for a RESET, which destroys the occurrences a
    /// disposition is about and must therefore rebuild the room from the
    /// authored records alone.
    pub continuity: Option<OccurrenceContinuity<'a>>,
    /// What a DEVELOPER has forced every authored actor's brain to.
    ///
    /// ⭐⭐ AN AUTHORITY THE SIM READS AND THE DEV TOOL WRITES. Lowering used to
    /// call `ambition_dev_tools::brain_override::forced_profile()` from inside
    /// `resolve_npc_brain` — the actor kernel reaching UP into a developer crate,
    /// mid-brain-construction, to decide what the world contains. It arrives as
    /// a value now, on the road every other lowering authority takes.
    ///
    /// `Option` with the same contract as its neighbours: absent means this
    /// composition installs no developer tools, and "the author decides" is what
    /// an unset environment variable has always meant.
    pub forced_brains: Option<&'a ambition_characters::brain::AuthoredBrainOverride>,
    /// The developer population cap, when this composition installs the tools
    /// that say. `None` and `Some(uncapped)` both mean every authored actor is
    /// admitted.
    pub population_cap: Option<&'a ambition_characters::actor::AuthoredPopulationCap>,
    /// Which world flags the durable save has set, for the `present_when` of
    /// the room's placements. `None`: a composition with no save, where no
    /// flag is set (a new game's answer). A road that builds a room the
    /// session lives in states the save's ([`Self::with_world_flags`]).
    pub world_flags: Option<&'a dyn Fn(&str) -> bool>,
    pub party: Option<&'a ambition_characters::control::SessionParticipants>,
}

impl<'a> ActorConstructionContext<'a> {
    pub fn with_construction_schemas(mut self, schemas: &'a ambition_platformer2d_shared_tangle::construction::ConstructionSchemaCatalog) -> Self {
        self.construction_schemas = Some(schemas);
        self
    }

    pub fn new(sprite_content: &'a ambition_sprite_sheet::SpriteContent,
        recipes: &'a ambition_platformer2d_construction::ActorConstructionRegistry,
        characters: &'a CharacterCatalog,
        sheets: &'a ambition_sprite_sheet::character::sheets::AuthoredSheets,
        held_items: &'a ambition_characters::held_items::HeldItemCatalog,
        // ⛔ BOTH HALVES OF THE GENERATION, NOT ONLY THE EPOCH. A caller used to
        // hand over a bare `ContentEpoch` and this constructor filled the peer
        // half with the zero value, which is how activation came to publish a
        // binding no reload could match. See `ContentBinding::content`.
        content: ambition_platformer2d_shared_tangle::construction::ContentBinding,
    ) -> Self {
        Self {
            construction_schemas: None,
            sprite_content,
            recipes,
            characters,
            sheets,
            held_items,
            binding: content,
            // A plan states ONE generation, and this constructor cannot say
            // otherwise: `for_content_replacement` is the only road that can
            // separate them, and it is named after the one shape that needs to.
            incoming: content,
            prepared: None,
            brain_profiles: None,
            continuity: None,
            forced_brains: None,
            population_cap: None,
            world_flags: None,
            party: None,
        }
    }

    /// Answer the room's `present_when` records from these world flags. See
    pub fn with_party(mut self, party: Option<&'a ambition_characters::control::SessionParticipants>) -> Self {
        self.party = party;
        self
    }

    /// [`Self::world_flags`].
    #[must_use]
    pub fn with_world_flags(mut self, flags: Option<&'a dyn Fn(&str) -> bool>) -> Self {
        self.world_flags = flags;
        self
    }

    /// Supply the complete generation context for an ordinary room build.
    ///
    /// Every caller must state its mechanical inputs, including an explicit
    /// absence. The cast and sheets come from one `GenerationMechanics`;
    /// room transitions, resets, and prefetch use the active generation
    /// for both construction provenance and the publication boundary.
    /// A content replacement uses `for_content_replacement` instead.
    pub fn for_live_room_construction(
        recipes: &'a ambition_platformer2d_construction::ActorConstructionRegistry,
        // WHO EXISTS. Stated here rather than beside the room, because it is one
        // more of the authorities this constructor's doc is about — see
        // [`Self::characters`]. ⚠ NOT yet part of the generation: the catalog is
        // not in `PreparedContentIdentity`, so a generation that claimed to own
        // it would claim a freeze the fingerprint cannot corroborate.
        characters: &'a CharacterCatalog,
        // WHAT THEY LOOK LIKE and WHAT THEY ARE — the generation's own sheets and
        // prepared cast, from the one owner that has them.
        mechanics: &ambition_platformer2d_construction::mechanics::GenerationMechanics<'a>,
        // THE ONE GENERATION: both the content these roots are made of and the
        // generation their commit boundary must still find live. A door, a
        // death, a reset and a prefetch all rebuild a room the ACTIVE generation
        // already defines, so for them those are one fact stated once.
        //
        // ⇒ A road that has an `ActiveContentBinding` passes its value —
        // `ActiveContentBinding::live_or` is how it does that while still
        // saying what it means when the session publishes none. A road that is
        // ACTIVATING a generation has no live binding yet and passes its own.
        live: ambition_platformer2d_shared_tangle::construction::ContentBinding,
        brain_profiles: Option<
            &'a ambition_characters::actor::character_catalog::BrainProfileRegistry,
        >,
        // What became of the occurrences this world minted before, and the
        // definitions that let this room act on it. A road that rebuilds a room
        // the session has been LIVING in states it; a road that builds a world
        // from nothing, or destroys one to rebuild it, states `None` and means
        // it. See [`Self::continuity`].
        continuity: Option<OccurrenceContinuity<'a>>,
        // ⛔⛤ **THE DEVELOPER KNOBS USED TO BE TWO MORE PARAMETERS HERE, AND THE
        // 2026-09-13 REVIEW NAMED WHAT THAT COST.** Every caller passed the LIVE
        // `Res<AuthoredBrainOverride>` / `Res<AuthoredPopulationCap>` — at
        // activation, at reset, and through the transition road's
        // `character_authorities`. `Q126` had already put both into
        // `PreparedContentIdentity`, so a value edited between preparation and
        // construction built **B under identity A**: a TOCTOU between a
        // fingerprint and its own subject.
        //
        // ⇒ They come off `mechanics` now, like the cast and the sheets. Being in
        // the hash is not the invariant — execution must consume the same
        // generation-bound input the identity describes — and a parameter a
        // caller supplies is exactly how the two come apart.
    ) -> Self {
        Self::with_room_authorities(
            recipes,
            characters,
            mechanics,
            live,
            live,
            brain_profiles,
            continuity,
        )
    }

    /// The CONTENT-REPLACEMENT shape: `incoming` is carried into a world still
    /// running `expected_live`.
    ///
    /// ⭐ The asymmetry is the point, and it is the same one
    /// [`ambition_platformer2d_shared_tangle::construction::ConstructionScope::replacing`] states one layer down: the commit
    /// boundary must still recognise the world it publishes into as the one the
    /// preflight ran against, while the roots it mints belong to the generation
    /// that replaces it. ⇒ Only a hot reload gets two independent bindings, and
    /// it has to ask for them by this name.
    pub fn for_content_replacement(
        recipes: &'a ambition_platformer2d_construction::ActorConstructionRegistry,
        characters: &'a CharacterCatalog,
        // ⛔⛤ **WHICH MECHANICS A REPLACEMENT SPENDS IS DECIDED BY WHAT ITS
        // CANDIDATE IDENTITY CLAIMS, NOT BY THE WORD "REPLACEMENT".** This
        // used to say *"a replacement's mechanics are the candidate's, not the
        // session's"* flatly, and the one production caller —
        // `reload_ldtk_world_from_disk` — replaces the WORLD while its candidate
        // copies every non-`world.` fingerprint section out of the active
        // content. Under the flat rule it built the room from the App and
        // published *"mechanics unchanged"* over it. Reviewed 2026-09-20.
        //
        // ⇒ A world-only replacement passes the live generation's frozen
        // mechanics; a road that really does replace them assembles the new
        // `SessionMechanics` first, so the values spent and the values
        // fingerprinted are one object. There is no constructor that takes
        // loose registries any more.
        mechanics: &ambition_platformer2d_construction::mechanics::GenerationMechanics<'a>,
        // The generation still live in the world being published INTO. The
        // staleness comparison at the boundary is against this.
        expected_live: ambition_platformer2d_shared_tangle::construction::ContentBinding,
        // The generation this plan's content came FROM, and which every root it
        // mints is stamped with.
        incoming: ambition_platformer2d_shared_tangle::construction::ContentBinding,
        brain_profiles: Option<
            &'a ambition_characters::actor::character_catalog::BrainProfileRegistry,
        >,
        continuity: Option<OccurrenceContinuity<'a>>,
    ) -> Self {
        Self::with_room_authorities(
            recipes,
            characters,
            mechanics,
            expected_live,
            incoming,
            brain_profiles,
            continuity,
        )
    }

    /// The body both room roads share, so the authorities cannot be assembled
    /// two ways. Private: a caller states which SHAPE it is by choosing
    /// [`Self::for_live_room_construction`] or
    /// [`Self::for_content_replacement`], and this is the only place that knows
    /// the two bindings are separate fields at all.
    fn with_room_authorities(
        recipes: &'a ambition_platformer2d_construction::ActorConstructionRegistry,
        characters: &'a CharacterCatalog,
        mechanics: &ambition_platformer2d_construction::mechanics::GenerationMechanics<'a>,
        expected_live: ambition_platformer2d_shared_tangle::construction::ContentBinding,
        incoming: ambition_platformer2d_shared_tangle::construction::ContentBinding,
        brain_profiles: Option<
            &'a ambition_characters::actor::character_catalog::BrainProfileRegistry,
        >,
        continuity: Option<OccurrenceContinuity<'a>>,
    ) -> Self {
        let mut context = Self::new(mechanics.sprite_content(), recipes, characters, mechanics.sheets(), mechanics.held_items(), incoming);
        context.binding = expected_live;
        context.construction_schemas = Some(mechanics.construction_schemas());
        context.prepared = mechanics.characters();
        context.brain_profiles = brain_profiles;
        context.continuity = continuity;
        context.forced_brains = mechanics.forced_brains();
        context.population_cap = mechanics.population_cap();
        context
    }

    /// Supply the prepared cast for this construction. See [`Self::prepared`].
    ///
    /// for construction that is not a ROOM's — a summon, a runtime spawn,
    /// a focused fixture. A room goes through [`Self::for_live_room_construction`],
    /// which is where forgetting an authority stopped being possible.
    #[must_use]
    pub fn with_prepared(
        mut self,
        prepared: &'a ambition_characters::prepared::PreparedCharacterRegistry,
    ) -> Self {
        self.prepared = Some(prepared);
        self
    }

    /// Supply the published controller policies, so a placement may name
    /// one. See [`Self::brain_profiles`].
    #[must_use]
    pub fn with_brain_profiles(
        mut self,
        profiles: &'a ambition_characters::actor::character_catalog::BrainProfileRegistry,
    ) -> Self {
        self.brain_profiles = Some(profiles);
        self
    }
}

/// Inspectable receipt for the authoritative roots scheduled by one feature plan.
///
/// ⛔ Produced only by [`spawn_room_feature_entities_from_plan`] (its fields are
/// private, so no other road can make one) and consumed by the room
/// coordinator's verdict (`ambition_platformer2d_publication`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RoomFeatureConstructionReceipt {
    authoritative_ids: BTreeSet<String>,
    construction: ambition_platformer2d_shared_tangle::construction::ConstructionReceipt,
    capability_lanes: capability_lanes::CapabilityReceipts,
}

impl RoomFeatureConstructionReceipt {
    pub fn authoritative_ids(&self) -> &BTreeSet<String> {
        &self.authoritative_ids
    }

    /// What the primary actor lane committed, keyed by stable identity.
    ///
    /// ⚠ `#[cfg(test)]`: nothing in production reads this today, and leaving it
    /// ungated made it a `never used` warning — which CI turns into an error
    /// through `RUSTFLAGS: -D warnings`. Gating says WHICH build wants it
    /// instead of silencing the question.
    #[cfg(test)]
    pub(crate) fn construction(
        &self,
    ) -> &ambition_platformer2d_shared_tangle::construction::ConstructionReceipt {
        &self.construction
    }

}

/// A room plan's `Debug` leads with the construction plan's canonical dump —
/// the roster it would commit — because that is what is worth reading when a
/// room appears in a failure message.
impl std::fmt::Debug for RoomFeatureConstructionPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RoomFeatureConstructionPlan")
            .field("room", &self.room.id)
            .field(
                "expected_authoritative_ids",
                &self.expected_authoritative_ids,
            )
            .field("construction", &self.construction_deterministic_dump())
            .finish()
    }
}

/// Claim one lane's planned identities into the room's roster, refusing a
/// collision with any lane already claimed.
///
/// cross-lane identity collisions are the one thing independently typed lanes
/// cannot check for themselves: each lane's own preparation refuses duplicates
/// WITHIN it, and nothing inside a lane can see another lane's `SimId`s. This is
/// that check, and it is a fold rather than a pairwise intersection so a third
/// lane does not owe the room a third comparison.
fn claim_lane_ids(
    room: &str,
    ids: &BTreeSet<ambition_platformer2d_shared_tangle::sim_id::SimId>,
    roster: &mut BTreeSet<String>,
) -> Result<(), RoomFeatureConstructionError> {
    for id in ids {
        if !roster.insert(id.to_string()) {
            return Err(RoomFeatureConstructionError::DuplicateAuthoritativeId {
                room: room.to_string(),
                id: id.to_string(),
            });
        }
    }
    Ok(())
}

/// Whether a placement is an authored ACTOR for the population cap's purposes:
/// only NPC interactables. Doors, chests, pickups, hazards and portals are
/// furniture, and a cap that counted them once omitted whichever came after
/// the sixteenth — cast or furniture (see `counts_against_the_actor_cap`).
fn placement_counts_against_the_actor_cap(
    record: &ambition_platformer2d_world::placements::PlacementRecord,
) -> bool {
    match &record.schema {
        ambition_entity_catalog::placements::PlacementSchema::Interactable(spec) => {
            static_features::counts_against_the_actor_cap(&spec.kind)
        }
        _ => false,
    }
}

impl RoomFeatureConstructionPlan {
    pub fn prepare(
        room: &ambition_platformer2d_world::rooms::RoomSpec,
        registry: &ambition_platformer2d_construction::placements::PlacementLoweringRegistry,
        content_staging: &RoomContentStagingRegistry,
        // The boss domain's frozen catalog; `None` in a composition without
        // it, where a boss placement refuses the plan.
        boss_rows: Option<&dyn ambition_platformer2d_construction::RoleRowPlanner>,
        // ⛔ THE CATALOG AND THE SHEETS ARRIVE ON THIS, not beside it — see
        // [`ActorConstructionContext::characters`] for the two-carrier road this
        // replaced.
        construction: ActorConstructionContext<'_>,
    ) -> Result<Self, RoomFeatureConstructionError> {
        let paths = room_spec_paths(room);
        // ⭐ THE MEASUREMENT QUOTA IS SPENT HERE, AT PLAN TIME. A refused NPC
        // used to be refused by its lowering interpreter, after the plan had
        // frozen and canonicalised the row set — so it still got an
        // authoritative root (an empty entity with an identity), the predicted
        // roster named it, and a capped and an uncapped build of the same room
        // shared a plan id. Filtering the records before `plan_room` means a
        // refused NPC has no row, no root and no id anywhere: the capped room
        // IS a smaller room. Authored order, so the same cap admits the same
        // cast every run; inert (every record kept) unless a developer cap is
        // installed.
        let admission = ambition_characters::actor::ActorAdmission::new(
            construction
                .population_cap
                .copied()
                .unwrap_or(ambition_characters::actor::AuthoredPopulationCap::UNCAPPED),
        );
        // `present_when` is answered here for the same reason as the cap: a
        // placement that is not in the room has no row, no root and no id, and
        // it does not spend the cap. The answers are kept on the plan so a
        // prefetched plan is not reused after a flag it read has changed.
        use ambition_platformer2d_world::placements::{PresenceCondition, PresenceFact};
        let flag_set = |flag: &str| construction.world_flags.is_some_and(|flags| flags(flag));
        let mut presence = BTreeMap::new();
        let present = |condition: &PresenceCondition, values: &mut BTreeMap<PresenceFact, bool>| {
            condition.evaluate(|fact| *values.entry(fact.clone()).or_insert_with(||
                read_presence(fact, construction.world_flags, construction.party)))
        };
        let mut erasures = Vec::new();
        let admitted_records: Vec<_> = room
            .placements
            .iter()
            .filter(|record| match &record.present_when {
                None => true,
                Some(condition) => {
                    present(condition, &mut presence)
                }
            })
            // An erased placement is not in the room (story mechanics SM7):
            // the same as a `present_when` that does not hold, read from its
            // own flag, so a restore makes the plan stale and it comes back.
            .filter(|record| {
                let erased = ambition_platformer2d_construction::erased_flag(record.id.as_str());
                let is_erased = flag_set(&erased);
                erasures.push((PresenceFact::Flag(erased), is_erased));
                !is_erased
            })
            .filter(|record| {
                !placement_counts_against_the_actor_cap(record) || admission.admit_actor()
            })
            .cloned()
            .collect();
        presence.extend(erasures);
        let placements = registry
            .plan_room(&room.id, &paths, &admitted_records)
            .map_err(RoomFeatureConstructionError::Placement)?;
        let owned_content_requests = content_staging
            .try_owned_requests_for(room)
            .map_err(RoomFeatureConstructionError::ContentStaging)?;
        // THE CHARACTER NAMESPACE LEFT THIS SWEEP WITH THE ROSTER (AC6). It resolved each
        // placement's BRAIN KEY against `roster.brain_keys()`, because the lookup behind it
        // could not fail and a misspelling became the generic `combatant` body with the right
        // name on it.
        //
        // Held items are deliberately absent for the same reason:
        // `authored_ground_item_requests` REFUSES a room that names an unregistered one.
        let bindings = ambition_platformer2d_world::rooms::RoomBindings::default();
        let binding_report = bindings.sweep(room);
        binding_report.log(&format!("room `{}` construction", room.id));
        // Authored-id uniqueness across actor-owned families, checked in the RAW
        // authored namespace while the outgoing room is still whole. This stays
        // separate from the plan-derived roster below so duplicate diagnostics
        // remain in the author's source vocabulary before records expand into
        // derived rows. Capability lanes perform the same SimId-level check when
        // their own plans prepare, and cross-lane collisions are refused below.
        let authored_ids = room
            .placements
            .iter()
            .map(|placement| placement.id.0.clone())
            .chain(room.enemy_spawns.iter().map(|enemy| enemy.id.clone()))
            .chain(room.boss_spawns.iter().map(|boss| boss.id.clone()))
            .chain(room.ground_items.iter().map(|item| item.id.clone()))
            .chain(owned_content_requests.iter().map(|(_, request)| request.id.clone()));
        let mut seen_authored_ids = BTreeSet::new();
        for id in authored_ids {
            if !seen_authored_ids.insert(id.clone()) {
                return Err(RoomFeatureConstructionError::DuplicateAuthoritativeId {
                    room: room.id.clone(),
                    id,
                });
            }
        }

        // The actor-owned construction lane. Resolution failures (an authored
        // ground item naming a held item nothing provides) and identity/relation
        // failures surface HERE, while the outgoing room is still whole.
        let mut requests = ambition_platformer2d_construction::authored_ground_item_requests(room, construction.held_items)
            .map_err(RoomFeatureConstructionError::ActorConstruction)?;
        for (provider, request) in &owned_content_requests {
            requests.extend(ambition_platformer2d_construction::staged_actor_requests(
                &room.id,
                provider,
                std::slice::from_ref(request),
                construction.prepared,
                boss_rows,
            ).map_err(RoomFeatureConstructionError::ActorConstruction)?);
        }
        // Phase 4c: EVERY authored placement is a plan row carrying its frozen
        // interpreter; the executor allocates each root and the interpreter
        // populates it. Records that spawn nothing (Door interactables, inert
        // Custom payloads) are skipped by the builder, preserving behavior.
        requests.extend(ambition_platformer2d_construction::placement_requests(
            &placements,
            room,
            &paths,
            ambition_platformer2d_construction::PlacementStart::Resident(construction.prepared),
        ));
        requests.extend(ambition_platformer2d_construction::authored_static_requests(room));
        // ⭐ AN AUTHORED ENEMY IS AN AUTHORED ACTOR, so it spends the same
        // measurement quota as an NPC, in authored order after the placements.
        // Before, only `NpcSpawn` counted: the hall is nothing else, and a room
        // of `EnemySpawn`s (the dense-melee pit) ignored the cap entirely. A
        // boss is not part of a crowd and is not capped.
        //
        // A boss with a `present_when` is answered as a placement's is, and an
        // absent boss has no row.
        let capped_room;
        let actor_room = if admission.cap().cap().is_some() || room.boss_spawns.iter().any(|boss| boss.payload.present_when.is_some()) {
            let mut room = room.clone();
            if admission.cap().cap().is_some() {
                room.enemy_spawns.retain(|_| admission.admit_actor());
            }
            room.boss_spawns.retain(|boss| match &boss.payload.present_when {
                None => true,
                Some(condition) => {
                    present(condition, &mut presence)
                }
            });
            capped_room = room;
            &capped_room
        } else {
            room
        };
        requests.extend(ambition_platformer2d_construction::authored_actor_requests(
            actor_room,
            &paths,
            construction.prepared,
            boss_rows,
        ).map_err(RoomFeatureConstructionError::ActorConstruction)?);
        // Continuity decides whether each authored occurrence is rebuilt at its
        // authored position, reinstated where it was left, or suppressed because
        // it lives elsewhere/is gone. The outlook also contributes foreign
        // occurrences that now belong to this room.
        let outlook = construction
            .continuity
            .map(|continuity| continuity.remembered.outlook_for(&room.id))
            .unwrap_or_default();
        let suppressed = outlook.suppressed();
        let mut continuity_dependencies = continuity::ContinuityDependencies::default();
        {
            requests.retain_mut(|request| {
                match continuity_dependencies.disposition(&outlook, &request.sim_id) {
                    ambition_platformer2d_shared_tangle::lifecycle::OccurrenceDisposition::Authored => true,
                    ambition_platformer2d_shared_tangle::lifecycle::OccurrenceDisposition::Reinstated { at } => {
                        // A family with no position to move REFUSES to pretend it
                        // moved: the request stays exactly as authored and says so,
                        // rather than being built at the wrong coordinates or
                        // dropped. Only the families a producer can write a `Placed`
                        // row for can be reinstated, and today that is one.
                        if !ambition_platformer2d_construction::relocate_request(request, at) {
                            bevy::log::warn!(
                                target: "ambition_platformer2d::construction",
                                "room `{}` remembers `{:?}` at a relocated position, but \
                                 its construction request has no position to relocate; \
                                 building it as authored",
                                room.id,
                                request.sim_id,
                            );
                        }
                        true
                    }
                    ambition_platformer2d_shared_tangle::lifecycle::OccurrenceDisposition::Suppressed => false,
                    ambition_platformer2d_shared_tangle::lifecycle::OccurrenceDisposition::Spent => {
                        // The same refusal as a relocation: a family with no
                        // spent state is built as authored and says so.
                        if !ambition_platformer2d_construction::spend_request(request) {
                            bevy::log::warn!(
                                target: "ambition_platformer2d::construction",
                                "room `{}` remembers `{:?}` as spent, but its construction \
                                 request has no spent state; building it as authored",
                                room.id,
                                request.sim_id,
                            );
                        }
                        true
                    }
                }
            });
        }
        // ── THE OCCURRENCES THIS ROOM OWES AND DOES NOT AUTHOR ──────────────
        //
        // Whatever the room's own records did not answer for is an occurrence
        // lying HERE whose record lives somewhere else. The world's definitions
        // are in front of us, so the room stops being a pure function of ONE
        // `RoomSpec` and becomes what it always had to be: current residency,
        // reconstructed from the world's definitions plus the authoritative
        // disposition of every occurrence.
        //
        // only rooms the ledger's obligation actually reaches are touched.
        // The loop stops the moment the debt is settled and never runs at all
        // for the overwhelmingly common empty ledger, so a big world costs a
        // slice bound, not a scan.
        if let Some(continuity) = construction.continuity {
            let mut owed = outlook.reinstatements();
            for request in &requests {
                owed.remove(&request.sim_id);
            }
            // The rooms whose records make what is owed: each owed row's noted
            // origin, resolved by address. No other room is read.
            let mut origins: Vec<&str> = owed.keys().filter_map(|id| continuity.remembered.origin_of(id)).collect();
            origins.sort_unstable();
            origins.dedup();
            let noted: Vec<ambition_platformer2d_world::rooms::LiveRoomDefinition> = origins
                .into_iter()
                .filter_map(|origin| match continuity.world.resolve(origin) {
                    Ok(home) => Some(home),
                    Err(why) => {
                        bevy::log::warn!(
                            target: "ambition_platformer2d::construction",
                            "room `{}` owes occurrences from `{origin}`, which does not resolve: {why}",
                            room.id,
                        );
                        None
                    }
                })
                .collect();
            // TODO(compat-remove): a row a current-version save wrote before
            // origins were noted has none; the authored catalog is searched
            // for its record. Delete when saved-content compatibility is
            // reconsidered (2027) and every such row has an origin.
            let unnoted = owed.keys().any(|id| continuity.remembered.origin_of(id).is_none());
            let catalog = continuity.world.rooms().iter().filter(|_| unnoted);
            for foreign in noted.iter().map(|home| home.spec()).chain(catalog) {
                if owed.is_empty() {
                    break;
                }
                if foreign.id == room.id {
                    continue;
                }
                // a foreign room that cannot yield its records REFUSES this build, rather
                // than quietly dropping the occurrence. The world promised the player an object
                // back and cannot produce it; that is a preflight failure — raised while the
                // outgoing room is still whole, like every other one here — and not a silent
                // deletion.
                let mut candidates = ambition_platformer2d_construction::reinstatable_authored_requests(foreign, construction.held_items)
                    .map_err(RoomFeatureConstructionError::ActorConstruction)?;
                // A persistent character left here (`body_whereabouts`) is a
                // placement of the foreign room. Only the records this room
                // owes are planned, through the foreign room's own lowering.
                let mut owed_placements = Vec::new();
                for record in &foreign.placements {
                    let id = ambition_platformer2d_shared_tangle::sim_id::SimId::placement(record.id.as_str());
                    if !owed.contains_key(&id) {
                        continue;
                    }
                    // An erased resident is in no room, its own or another's.
                    let erased = ambition_platformer2d_construction::erased_flag(record.id.as_str());
                    let is_erased = flag_set(&erased);
                    presence.insert(PresenceFact::Flag(erased), is_erased);
                    if is_erased {
                        owed.remove(&id);
                        continue;
                    }
                    if let Some(condition) = &record.present_when {
                        if !present(condition, &mut presence) {
                            owed.remove(&id);
                            continue;
                        }
                    }
                    owed_placements.push(record.clone());
                }
                if !owed_placements.is_empty() {
                    let foreign_paths = room_spec_paths(foreign);
                    let planned = registry
                        .plan_room(&foreign.id, &foreign_paths, &owed_placements)
                        .map_err(RoomFeatureConstructionError::Placement)?;
                    candidates.extend(ambition_platformer2d_construction::placement_requests(
                        &planned,
                        foreign,
                        &foreign_paths,
                        ambition_platformer2d_construction::PlacementStart::Resident(construction.prepared),
                    ));
                }
                for mut request in candidates {
                    let Some(at) = owed.remove(&request.sim_id) else {
                        continue;
                    };
                    if !ambition_platformer2d_construction::relocate_request(&mut request, at) {
                        bevy::log::warn!(
                            target: "ambition_platformer2d::construction",
                            "room `{}` owes `{:?}`, whose record in room `{}` has no \
                             position to reinstate it at; it cannot come back here",
                            room.id,
                            request.sim_id,
                            foreign.id,
                        );
                        continue;
                    }
                    requests.push(request);
                }
            }
            // ── the SECOND DESCRIBER: a debt no RECORD can settle, that the
            //    minted description can. ────────────────────────────────────
            //
            // a runtime mint has no authored record anywhere, so the search
            // above could never settle its debt; what rebuilds it is its minted
            // description. A door gives the save's record, which keeps a
            // dormant mint's description (OW3); a checkpoint restore gives the
            // checkpoint's. The position is the ledger's `at`, which is the
            // whole point — this is an object lying where somebody dropped it,
            // and nothing else supplies where.
            for (sim_id, at) in owed {
                let described = continuity
                    .minted
                    .and_then(|minted| minted.description_of(&sim_id));
                continuity_dependencies.mint(&sim_id, described);
                if let Some(description) = described {
                    match construction.held_items.get(&description.held_item).cloned() {
                        Some(held) => {
                            requests.push(ambition_platformer2d_construction::ActorConstructionRequest {
                                sim_id: sim_id.clone(),
                                // the occurrence's OWN provenance, carried
                                // verbatim: a rebuilt mint with no
                                // `SpawnOrigin::Dynamic` is invisible to the NEXT
                                // capture, so it would survive exactly one death
                                // and then become unrecoverable.
                                origin: description.origin.clone(),
                                parameters:
                                    ambition_platformer2d_construction::ActorConstructionParams::GroundItem {
                                        spec: ambition_platformer2d_world::rooms::GroundItemSpec {
                                            regrow_seconds: None,
                                            regrow_limit: None,
                                            hang_seconds: None,
                                            errand_only_where_placed: false,
                                            id: sim_id.as_str().to_string(),
                                            name: format!("Ground item: {}", description.held_item),
                                            held_item: description.held_item.clone(),
                                            pos: at,
                                            // The extent its mint chose (IR1).
                                            half_extent: description.half_extent,
                                        },
                                        held,
                                    },
                                relations: Vec::new(),
                            });
                            continue;
                        }
                        None => {
                            // a CONTENT change: the spec has been edited out of
                            // the catalog since the checkpoint was taken.
                            bevy::log::warn!(
                                target: "ambition_platformer2d::construction",
                                "room `{}` remembers minted `{sim_id:?}` lying at {at:?} as a \
                                 `{}`, and no item spec answers to that id any more",
                                room.id,
                                description.held_item,
                            );
                            continue;
                        }
                    }
                }
                // Refusing to build the room would make it permanently unenterable, so this is
                // loud and the room is built without it.
                bevy::log::warn!(
                    target: "ambition_platformer2d::construction",
                    "room `{}` remembers occurrence `{sim_id:?}` lying at {at:?}, no room in \
                     this world authors a record that can rebuild it, and the checkpoint \
                     carries no description of it either",
                    room.id,
                );
            }
        }
        // Authored mount links are planned `ambition.mount` relations between
        // those rows; a link naming nobody fails HERE instead of being retried
        // forever by the deleted frame-later resolver.
        ambition_platformer2d_construction::attach_authored_mount_links(room, &mut requests)
            .map_err(RoomFeatureConstructionError::ActorConstruction)?;
        // Actor-domain relation semantics, checked while the outgoing room is
        // still whole: cardinality (one host per limb, one rider per mount),
        // family legality, and pilot/mount class compatibility. The generic
        // planner below enforces the structural rules; these are the ones only
        // this domain can state.
        ambition_platformer2d_construction::preflight_actor_relations(
            &requests,
            construction.prepared,
        )
        .map_err(RoomFeatureConstructionError::ActorConstruction)?;
        ambition_platformer2d_construction::preflight_planned_bodies(
            &requests,
            construction.prepared,
            construction.characters,
        )
        .map_err(RoomFeatureConstructionError::ActorConstruction)?;
        ambition_platformer2d_construction::preflight_facets(room, &requests)
            .map_err(RoomFeatureConstructionError::ActorConstruction)?;
        let construction_scope =
            ambition_platformer2d_shared_tangle::construction::ConstructionScope::replacing(
                construction.binding,
                construction.incoming,
                Some(room.id.clone()),
            );
        let construction_plan = ambition_platformer2d_construction::ActorConstructionPlan::prepare_reinstating(
            construction_scope.clone(),
            ambition_platformer2d_shared_tangle::construction::ConstructionLane::primary(),
            requests,
            // An occurrence in somebody's custody crosses the boundary alive, so a room CAN be
            // prepared while one of the identities it authors is already out there.
            //
            // the `retain` above is the FIX; passing the same set here is the
            // GUARD. The planner refuses `IdentityAlreadyLive` — so a future
            // road that acquires a request for a suppressed identity by some
            // other route gets a loud refusal during preflight, while the
            // outgoing room is still whole, instead of two live things behind
            // one `SimId`.
            &suppressed,
            // What the ledger places in this room: a runtime mint among them
            // keeps the provenance it was minted with, whose parent can be gone.
            &outlook.reinstatements().into_keys().collect(),
            construction.recipes,
        )
        .map_err(RoomFeatureConstructionError::Construction)?;

        let capability_lanes = capability_lanes::CapabilityLanes::prepare(
            &construction_scope,
            room,
            &outlook,
            &mut continuity_dependencies,
            &suppressed,
            construction.construction_schemas,
        )
        .map_err(RoomFeatureConstructionError::Construction)?;

        let actor_ids = construction_plan.planned_ids();

        // The authoritative roster the room PREDICTS, derived from every typed
        // construction lane. Lanes remain independently typed and verified; the
        // room composes only their stable identities.
        //
        // Claiming into one set answers both questions at once and cannot be half-updated: a lane
        // that is composed is a lane that is checked.
        let mut expected_authoritative_ids: BTreeSet<String> = BTreeSet::new();
        claim_lane_ids(&room.id, &actor_ids, &mut expected_authoritative_ids)?;
        capability_lanes.claim_planned_ids(&room.id, &mut expected_authoritative_ids)?;

        let mut placement_context =
            ambition_platformer2d_construction::placements::ActorPlacementContext::new(
                construction.sprite_content,
                construction.characters,
                construction.sheets,
                construction.held_items,
            );
        if let Some(prepared) = construction.prepared {
            placement_context = placement_context.with_prepared(prepared);
        }
        if let Some(profiles) = construction.brain_profiles {
            placement_context = placement_context.with_brain_profiles(profiles);
        }
        if let Some(forced) = construction.forced_brains {
            placement_context = placement_context.with_forced_brains(forced);
        }
        Ok(Self {
            room: room.clone(),
            construction_services: ambition_platformer2d_construction::ActorConstructionServices {
                context: placement_context,
            },
            placement_schemas: registry.deterministic_dump(),
            construction: construction_plan,
            capability_lanes,
            expected_authoritative_ids,
            binding_report,
            outlook,
            continuity_dependencies,
            presence,
        })
    }

    /// Does the save still answer this plan's `present_when` flags as it did
    /// when the plan was prepared?
    pub fn matches_presence(&self, world_flags: Option<&dyn Fn(&str) -> bool>, party: Option<&ambition_characters::control::SessionParticipants>) -> bool {
        self.presence
            .iter()
            .all(|(fact, set)| read_presence(fact, world_flags, party) == *set)
    }

    pub fn continuity_change(&self,
        outlook: &ambition_platformer2d_shared_tangle::lifecycle::RoomOccurrenceOutlook,
        minted: Option<&ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline>,
    ) -> String {
        self.continuity_dependencies.change(&self.outlook, outlook, minted)
    }

    pub fn matches_continuity(&self,
        outlook: &ambition_platformer2d_shared_tangle::lifecycle::RoomOccurrenceOutlook,
        minted: Option<&ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline>,
    ) -> bool {
        self.continuity_dependencies.matches(&self.outlook, outlook, minted)
    }

    /// The occurrence outlook read during preparation, for inspection.
    /// Reuse checks the consumed dependencies with `matches_continuity`.
    pub fn occurrence_outlook(
        &self,
    ) -> &ambition_platformer2d_shared_tangle::lifecycle::RoomOccurrenceOutlook {
        &self.outlook
    }

    /// Every reference this room makes and does not keep.
    ///
    /// Empty means each id the room points at was found.
    pub fn binding_report(&self) -> &ambition_platformer2d_shared_tangle::binding::BindingReport {
        &self.binding_report
    }

    /// The primary actor-owned construction lane for this room.
    pub fn construction(&self) -> &ambition_platformer2d_construction::ActorConstructionPlan {
        &self.construction
    }

    /// `cfg(test)`, both of these: production never asks a room WHICH LANE
    /// built something. It asks the room for its roster, and each lane verifies
    /// itself against the shared baseline. A lane accessor exists so a test can
    /// prove an identity lives in one lane and not another — which is a claim
    /// only a test makes, and the reason these were dead code in every build.
    #[cfg(test)]
    pub fn gravity_construction(
        &self,
    ) -> &ambition_platformer2d_shared_tangle::gravity::construction::GravityZoneConstructionPlan
    {
        self.capability_lanes.gravity()
    }

    /// Complete resolved data for all construction lanes.
    pub fn construction_payload_bytes(&self) -> Result<Vec<u8>, ambition_platformer2d_core::snapshot::canonical::Error> {
        let mut lanes = vec![self.construction.payload_bytes()?];
        self.capability_lanes.append_payloads(&mut lanes)?;
        let mut out = Vec::new();
        ambition_platformer2d_core::snapshot::put_u64(&mut out, lanes.len() as u64);
        for lane in lanes {
            ambition_platformer2d_core::snapshot::put_u64(&mut out, lane.len() as u64);
            out.extend_from_slice(&lane);
        }
        Ok(out)
    }

    /// Complete immutable constructor inputs, separate from commit-time world facts.
    pub(crate) fn semantics_digest(&self) -> Result<u64, ambition_platformer2d_core::snapshot::canonical::Error> {
        let declarations = ambition_platformer2d_core::snapshot::canonical::encode(&(
            &self.placement_schemas, self.construction_services.mechanics_digest()?, self.continuity_dependencies.digest(&self.outlook)?,
        ))?;
        Ok(ambition_platformer2d_core::snapshot::PeerDigest::in_domain("room-feature-data-v1")
            .bytes(&self.construction_payload_bytes()?).bytes(&declarations).finish())
    }

    /// Diagnostic construction summaries for every lane this room prepared. The actor lane remains primary; optional capabilities append
    /// independently typed named lanes without entering the actor enum.
    pub fn construction_deterministic_dump(&self) -> String {
        use std::fmt::Write as _;

        let mut out = String::from("room-construction-lanes-v1\n");
        let actor = self.construction.deterministic_dump();
        let _ = writeln!(
            out,
            "domain\t{}\t{}",
            ambition_platformer2d_construction::ACTOR_CONSTRUCTION_DOMAIN,
            actor.len()
        );
        out.push_str(&actor);
        self.capability_lanes.write_deterministic_dump(&mut out);
        out
    }

    /// EVERY transaction this room's commit stamps roots with — the actor lane
    /// and each capability lane.
    ///
    /// ⛔⛤ **I FIRST WROTE THIS AS ONE TRANSACTION AND SAID SO IN A COMMENT:
    /// *"ONE TRANSACTION ACROSS EVERY LANE, which is what lets
    /// `publish_candidate` admit the room in a single pass."* IT IS NOT TRUE.**
    /// `ConstructionPlan::prepare_in_lane` appends `\tlane:{name}`, so a
    /// portal-gun row is stamped
    /// `epoch:1\tportal_bridge\tsession:…\tlane:portal-gun` and the actor
    /// lane's is stamped without it.
    ///
    /// ⇒ MEASURED by instrumenting rather than by re-reading: publishing
    /// `portal_bridge` against the actor transaction alone admitted **0 roots**
    /// where the receipt held 1, because that room's only committed row belonged
    /// to a lane. The object stayed invisible forever and three app-level tests
    /// caught it — `carried_item_crosses_rooms`, `boss_lifecycle` and
    /// `death_restores_the_checkpoint`.
    ///
    /// ⚠ `debug_assert_binding` checks the lanes share a content BINDING, which
    /// is a different fact and is why it did not catch this.
    pub(crate) fn construction_transactions(
        &self,
        session: ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope,
    ) -> Vec<ambition_platformer2d_shared_tangle::construction::TransactionId> {
        let mut all = vec![self.construction.transaction(session)];
        all.extend(self.capability_lanes.transactions(session));
        all
    }

    /// Every identity this room plans to build, across EVERY lane.
    ///
    /// ⛔ What `transaction::open` declares it is RECONSTRUCTING. See that
    /// function for the measurement that nothing declared anything at all.
    pub(crate) fn planned_sim_ids(
        &self) -> BTreeSet<ambition_platformer2d_shared_tangle::sim_id::SimId> {
        let mut all: BTreeSet<_> = self.construction.planned_ids().into_iter().collect();
        self.capability_lanes.planned_sim_ids(&mut all);
        all
    }

    pub(crate) fn construction_binding(
        &self,
    ) -> ambition_platformer2d_shared_tangle::construction::ContentBinding {
        // ⛔ THE EXPECTED-LIVE ONE: this feeds `transaction::close`'s staleness
        // comparison against the live `ActiveContentBinding`. The INCOMING
        // generation is what the roots are stamped with and is not what a
        // boundary compares. See `ConstructionScope`.
        let binding = self.construction.scope().expected_live();
        self.capability_lanes.debug_assert_binding(binding);
        binding
    }

    /// Verify every independently typed construction lane against the same
    /// pre-transaction baseline. The room transaction owns publication; each
    /// lane keeps its own parameter, service, and postcondition vocabulary.
    pub(crate) fn verify_committed_construction(
        &self,
        receipt: &RoomFeatureConstructionReceipt,
        baseline: &ambition_platformer2d_shared_tangle::construction::TransactionBaseline,
        world: &mut bevy::prelude::World,
        session: SessionSpawnScope,
    ) -> Vec<ambition_platformer2d_shared_tangle::construction::RosterViolation> {
        use ambition_platformer2d_shared_tangle::construction::{
            AuthoritativeScope, verify_committed_roster,
        };

        let actor_transaction = self.construction.transaction(session);
        // ⛔ THIS SESSION'S WORLD — one of the three gather sites that must agree.
        let actor_scope = AuthoritativeScope::gather_for_session(
            world,
            &actor_transaction,
            session,
            baseline.rooms(),
        );
        let mut violations = verify_committed_roster(
            &self.construction,
            &receipt.construction,
            baseline,
            &actor_scope,
            world,
        )
        .err()
        .unwrap_or_default();
        violations.extend(ambition_platformer2d_construction::verify_rig_composition(
            &self.construction,
            &receipt.construction,
            world,
        ));

        self.capability_lanes.verify(
            &receipt.capability_lanes,
            baseline,
            world,
            session,
            &mut violations,
        );

        violations.sort_by_key(|violation| format!("{violation:?}"));
        violations.dedup();
        violations
    }

    pub fn room(&self) -> &ambition_platformer2d_world::rooms::RoomSpec {
        &self.room
    }

    /// This room's plan with nothing in it, for a crossing that joins a live
    /// room already built (OW1 cut 6e). The transactions are the same, so
    /// the publication verifies an empty roster against them.
    pub(crate) fn emptied(&self) -> Self {
        Self {
            room: self.room.clone(),
            construction: self.construction.emptied(),
            capability_lanes: self.capability_lanes.emptied(),
            construction_services: self.construction_services.clone(),
            placement_schemas: self.placement_schemas.clone(),
            expected_authoritative_ids: BTreeSet::new(),
            binding_report: self.binding_report.clone(),
            outlook: self.outlook.clone(),
            continuity_dependencies: self.continuity_dependencies.clone(),
            presence: self.presence.clone(),
        }
    }

    pub fn expected_authoritative_ids(&self) -> &BTreeSet<String> {
        &self.expected_authoritative_ids
    }

    /// Character art demanded by the resolved body rows, including generated limbs.
    pub fn content_staged_names(&self, near: impl Fn(f32) -> bool) -> Vec<String> {
        use ambition_platformer2d_construction::ActorConstructionParams as Row;
        use ambition_platformer2d_core::AabbExt;
        let mut names: Vec<_> = self.construction.entities().iter()
            .filter(|entity| match entity.parameters() {
                Row::StagedActor(request) => near(request.pos.x),
                Row::Placement { record, .. } => near(record.aabb.center().x),
                Row::CharacterBody { authored, .. }
                | Row::GiantHost { authored, .. }
                | Row::GiantHand { authored, .. } => near(authored.aabb.center().x),
                _ => true,
            })
            .filter_map(|entity| entity.parameters().character_id().map(str::to_owned))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// Rebuild one authored authoritative root through the exact interpreter
    /// and catalogs frozen by this plan.
    ///
    /// This uses the same typed construction plan ordinary room construction
    /// commits. Capability-owned lanes are consulted after the actor lane.
    pub(crate) fn respawn_authoritative_entity(
        &self,
        commands: &mut Commands,
        session_scope: SessionSpawnScope,
        facts: &ambition_platformer2d_construction::PersistedFates,
        authored_id: &str,
    ) -> bool {
        let planned_id = ambition_platformer2d_shared_tangle::sim_id::SimId::placement(authored_id);
        self.respawn_authoritative_sim_id(commands, session_scope, facts, &planned_id)
    }

    /// Rebuild one PLANNED authoritative root by its stable identity — the form
    /// that can name a derived row.
    ///
    /// [`Self::respawn_authoritative_entity`] converts its authored id through
    /// `SimId::placement`, which can never spell a `SimId::spawned` identity —
    /// so a giant's HAND was planned, closable, and yet unreachable through the
    /// production API. Dynamic and derived authoritative roots need
    /// reconstruction exactly as much as authored ones; this is their entry
    /// point, and the authored-id form is now a convenience wrapper over the
    /// same closure commit.
    ///
    /// Rebuilds the RELATION CLOSURE, not the bare row. A row at either end of a
    /// planned relation cannot be rebuilt alone — rebuilding one end strands the
    /// other on a dead `Entity` handle
    /// (`ConstructionError::RelationCutBySubset`). A giant host and its two
    /// hands are exactly such a cluster: asking for ANY one of the three — host,
    /// left hand, right hand — rebuilds all three. For an unrelated row the
    /// closure is just itself, so this is a plain single-row commit.
    pub(crate) fn respawn_authoritative_sim_id(
        &self,
        commands: &mut Commands,
        session_scope: SessionSpawnScope,
        facts: &ambition_platformer2d_construction::PersistedFates,
        sim_id: &ambition_platformer2d_shared_tangle::sim_id::SimId,
    ) -> bool {
        if self.construction.get(sim_id).is_some() {
            let closure = self
                .construction
                .relation_closure(&std::collections::BTreeSet::from([sim_id.clone()]));
            let mut ctx = ambition_platformer2d_shared_tangle::construction::ConstructionExecCtx {
                commands,
                scope: self.construction.scope(),
                session: session_scope,
                services: &self.construction_services,
                facts,
            };
            return match self.construction.commit_subset(&closure, &mut ctx) {
                Ok(_) => true,
                Err(error) => {
                    bevy::log::error!(
                        target: "ambition_platformer2d::construction",
                        "`{sim_id}` is planned in the actor lane but its reconstruction closure \
                         could not be rebuilt: {error}"
                    );
                    false
                }
            };
        }

        if let Some(outcome) = self
            .capability_lanes
            .respawn(sim_id, commands, session_scope)
        {
            return outcome;
        }

        false
    }

    /// Apply the exact feature decisions captured by [`Self::prepare`].
    ///
    /// A feature plan is one participant in a room transaction, not the transaction, so it
    /// cannot know when the room is complete. The bracket lives with the outer artifact that
    /// does — see `ambition_platformer2d_publication::transaction`.
    /// ⛔ EVERY ROOT, IN EVERY LANE, IS AN INACTIVE CANDIDATE. There is no way to
    /// ask for anything else: a room whose construction rows were hidden while
    /// its capability lanes went live is a half-visible scene, which is the state
    /// the candidate mechanism exists to prevent.
    /// ⚠ `pub(crate)`, matching the receipt it returns. The construction
    /// boundary was narrowed to this crate during the post-A10 demolition and
    /// this entry point was left `pub`, which made the method reachable at a
    /// visibility its own return type is not — the exact warning CI turns into
    /// an error.
    pub(crate) fn spawn(
        &self,
        commands: &mut Commands,
        session_scope: SessionSpawnScope,
        facts: &ambition_platformer2d_construction::PersistedFates,
    ) -> RoomFeatureConstructionReceipt {
        // ⛔⛤ **A ROOM NO LONGER RESETS `FactionRelations` — 2026-09-15 AUDIT,
        // FINDING 1's SECOND MANIFESTATION.** This line ran on EVERY room spawn,
        // a hidden candidate's included, so candidate B reset an App-global
        // resource that is rollback-registered and checksummed
        // (`ambition_combat::rollback_registration`) before B's own room verdict
        // and long before its session was admitted. A candidate that then refused
        // left A playable with combat relations it did not have a moment earlier.
        //
        // ⚠ **MEASURED, IT WAS LATENT — AND THAT IS NOT A REASON TO KEEP IT.**
        // Every `set_hostile`/`set_mutual_hostile` call in the workspace outside
        // `Default` is in a TEST: no production road makes the shipped game's
        // faction table non-default, so the reset could not be observed to change
        // anything. It was still unequivocally on the wrong side of the candidate
        // boundary, and the audit's rule is that such an effect must be
        // unexpressible rather than harmless.
        //
        // ⇒ **INITIALIZED ONCE, BY ITS OWNER.**
        // `ambition_combat::targeting::init_targeting_resources` already does
        // exactly that, and this crate's own feature plugin is what calls it — so
        // every composition that can build a room feature plan already has the
        // resource before the first room is planned. Saving and restoring it
        // around candidate construction would have been the wrong repair.

        let construction = {
            let mut ctx = ambition_platformer2d_shared_tangle::construction::ConstructionExecCtx {
                commands,
                scope: self.construction.scope(),
                session: session_scope,
                services: &self.construction_services,
                facts,
            };
            self.construction.commit_hidden(&mut ctx)
        };
        debug_assert_eq!(
            construction.committed_ids(),
            self.construction.planned_ids(),
            "construction execution diverged from its prepared roster",
        );

        let capability_receipts = self.capability_lanes.commit(commands, session_scope);

        // The COMMITTED roster: the union of every independently typed lane.
        // The outer predicted-vs-committed cross-check in `stage::spawn_contents`
        // therefore reduces to one question: did every planned root commit?
        let mut authoritative_ids: BTreeSet<String> = construction
            .committed_ids()
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        capability_receipts.extend_committed_ids(&mut authoritative_ids);

        RoomFeatureConstructionReceipt {
            authoritative_ids,
            construction,
            capability_lanes: capability_receipts,
        }
    }
}



#[cfg(test)]
mod tests;
mod static_features;



// ⭐ THE SPAWN SERVICE PLUGIN AND ITS GUARD MOVED TO THE RUNTIME (2026-09-03).
// The system above is this crate's — body construction is the kernel's job —
// but its REGISTRATION orders against `ambition_encounter_features`'
// `WaveEncounterDriven`, and this crate must not name that crate. The runtime
// composes both, the same way it composes `ambition_world_items`.

/// Install the built-in authored placement interpreters.
pub struct RoomConstructionPlugin;
impl bevy::prelude::Plugin for RoomConstructionPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_platformer2d_world::placements::PlacementLoweringAppExt;
        app.register_placement_interpreter(
            ambition_entity_catalog::placements::PlacementKind::Hazard,
            "ambition_platformer2d_publication",
            "RoomConstructionPlugin",
            "placement.hazard.v1",
            static_features::lower_hazard_placement,
        );
        app.register_placement_interpreter(
            ambition_entity_catalog::placements::PlacementKind::Interactable,
            "ambition_platformer2d_publication",
            "RoomConstructionPlugin",
            "placement.interactable.v1",
            static_features::lower_interactable_placement,
        );
        // Pickups and chests are the item domain's (`ItemPickupSimulationPlugin`)
        // and breakables the breakables domain's (`BreakablesPlugin`): each
        // registers its own interpreter.
        #[cfg(feature = "portal")]
        app.register_placement_interpreter(
            ambition_entity_catalog::placements::PlacementKind::Portal,
            "ambition_platformer2d_publication",
            "RoomConstructionPlugin",
            "placement.portal.v1",
            static_features::lower_portal_placement,
        );

    }
}

#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod plan_tests;

fn read_presence(
    fact: &ambition_platformer2d_world::placements::PresenceFact,
    flags: Option<&dyn Fn(&str) -> bool>,
    party: Option<&ambition_characters::control::SessionParticipants>,
) -> bool {
    use ambition_platformer2d_world::placements::PresenceFact;
    match fact {
        PresenceFact::Flag(name) => flags.is_some_and(|read| read(name)),
        PresenceFact::Home(id) => party.is_some_and(|seats| seats.has_home(id)),
    }
}
