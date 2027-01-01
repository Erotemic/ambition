//! Actor construction planner for authored, provider-staged, and runtime-dynamic origins.
//! Requests are preflighted before entities are spawned; relations and external references are
//! validated against the plan and live world. Optional capabilities may contribute their own
//! closed [`ConstructionDomain`](ambition_platformer2d_shared_tangle::construction::ConstructionDomain)
//! through construction federation.

/// The frozen construction values of one admitted content generation, which
/// every construction road of a session reads.
pub mod commit_facts;
pub use commit_facts::{CommitFactSource, CommitFactSources, CommitMoment, register_commit_fact_source};
pub mod mechanics;
pub mod placements;
pub mod whereabouts;
pub mod runtime;

use ambition_characters::actor::limb::{Limb, LimbRig, LimbSlot};
use ambition_platformer2d_shared_tangle::construction::{
    ConstructionDomain, ConstructionPlan, ConstructionRegistrationError,
    ConstructionRegistry, ConstructionRequest, RecipeDispatch, RecipeId,
    RelationCheck, RelationDispatch, RelationKind, RelationOps, SpawnOrigin,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::{Entity, World};

use ambition_platformer2d_actor_spawn::{SpawnActorKind, SpawnActorRequest};
use crate::placements::ActorPlacementContext;

/// An LDtk-authored ground item (a walk-into pickup).
pub const RECIPE_AUTHORED_GROUND_ITEM: &str = "ambition.authored-ground-item";
/// An actor a provider staged into a room during construction.
pub const RECIPE_STAGED_ACTOR: &str = "ambition.staged-actor";
/// A minion the running simulation summoned.
pub const RECIPE_SUMMONED_MINION: &str = "ambition.summoned-minion";
pub const RECIPE_ENCOUNTER_MOB: &str = "ambition.encounter-mob";
/// A limbed host (a character with hands) — an authored enemy that carries a rig.
pub const RECIPE_GIANT_HOST: &str = "ambition.giant-host";
/// One hand of a giant host.
pub const RECIPE_GIANT_HAND: &str = "ambition.giant-hand";
/// A character body, for authored and runtime origins.
pub const RECIPE_CHARACTER_BODY: &str = "ambition.character-body";
/// One authored placement record, lowered through its frozen interpreter.
pub const RECIPE_AUTHORED_PLACEMENT: &str = "ambition.authored-placement";
/// An authored heal/save shrine.
pub const RECIPE_AUTHORED_SHRINE: &str = "ambition.authored-shrine";
/// The object occurrence of a lift a script made (`create_mechanism`).
pub const RECIPE_MECHANISM_LIFT: &str = "ambition.mechanism-lift";
/// A door a script made (`create_mechanism`).
pub const RECIPE_MECHANISM_DOOR: &str = "ambition.mechanism-door";
/// An authored gravity zone.
/// An authored boss pulled into the planner because a relation names it.
pub const RECIPE_AUTHORED_BOSS: &str = "ambition.authored-boss";
/// A personal grudge from one constructed actor onto another.
pub const RELATION_GRUDGE: &str = "ambition.grudge";
/// A driven limb belonging to a host body's rig. Bidirectional: `Limb` on
/// the limb, an entry in the host's `LimbRig` going back.
pub const RELATION_LIMB: &str = "ambition.limb";
/// A rider seated on a mount. Bidirectional: `RidingOn` on the rider,
/// `MountSlot` on the mount going back.
pub const RELATION_MOUNT: &str = "ambition.mount";

pub const ACTOR_CONSTRUCTION_DOMAIN: &str = "actor";

// Keep the registration owner ID stable: it is part of the prepared-content fingerprint.
const OWNER: &str = "ambition_platformer2d_actor_monolith";
// v3: character bodies carry faction; hosts reserve their limb identity range.
const SCHEMA: &str = "actor-construction-v3";

pub fn recipe_authored_ground_item() -> RecipeId {
    RecipeId::new(RECIPE_AUTHORED_GROUND_ITEM)
}
pub fn recipe_staged_actor() -> RecipeId {
    RecipeId::new(RECIPE_STAGED_ACTOR)
}
pub fn recipe_summoned_minion() -> RecipeId {
    RecipeId::new(RECIPE_SUMMONED_MINION)
}
pub fn recipe_encounter_mob() -> RecipeId {
    RecipeId::new(RECIPE_ENCOUNTER_MOB)
}
pub fn recipe_giant_host() -> RecipeId {
    RecipeId::new(RECIPE_GIANT_HOST)
}
pub fn recipe_giant_hand() -> RecipeId {
    RecipeId::new(RECIPE_GIANT_HAND)
}
pub fn recipe_character_body() -> RecipeId {
    RecipeId::new(RECIPE_CHARACTER_BODY)
}
pub fn recipe_authored_boss() -> RecipeId {
    RecipeId::new(RECIPE_AUTHORED_BOSS)
}
pub fn recipe_authored_placement() -> RecipeId {
    RecipeId::new(RECIPE_AUTHORED_PLACEMENT)
}
pub fn recipe_authored_shrine() -> RecipeId {
    RecipeId::new(RECIPE_AUTHORED_SHRINE)
}
pub fn recipe_mechanism_lift() -> RecipeId {
    RecipeId::new(RECIPE_MECHANISM_LIFT)
}
pub fn recipe_mechanism_door() -> RecipeId {
    RecipeId::new(RECIPE_MECHANISM_DOOR)
}
pub fn relation_grudge() -> RelationKind {
    RelationKind::new(RELATION_GRUDGE)
}
pub fn relation_limb() -> RelationKind {
    RelationKind::new(RELATION_LIMB)
}
pub fn relation_mount() -> RelationKind {
    RelationKind::new(RELATION_MOUNT)
}

/// What one declared actor relation IS — the kind and everything the pairing
/// carries, in one value.
///
/// `Limb` carries the slot and the home offset because both are stated
/// relative to the HOST. `LimbSlot::HAND_LEFT` is meaningless without saying
/// left hand *of what*, and `home_offset` is documented as a "host-local
/// (body-frame) idle anchor" — it is read as `host.pos + gravity_frame(offset)`.
/// Neither is a property the limb owns on its own, so neither belongs in the
/// limb's construction parameters: that would put host-relative data on a body
/// that does not learn its host until the relation is wired.
///
/// This was `ActorRelationPayload`, requested alongside a separately-supplied
/// `RelationKind`. [`ActorConstruction::dispatch_relation`] derives the kind from
/// the variant now, so `kind: ambition.limb` beside `payload: Grudge` — which
/// passed preparation and blew up inside the wiring function mid-commit — is no
/// longer expressible.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum ActorRelation {
    /// A grudge is fully described by who resents whom.
    Grudge,
    /// Which slot of the host's rig this limb fills, and where it rests.
    Limb {
        slot: LimbSlot,
        home_offset: ambition_platformer2d_core::Vec2,
    },
    /// A rider seated on a mount. Fully described by who rides what: the saddle
    /// offset and the control grant are properties of the MOUNT's archetype
    /// (`Mountable`), not of the pairing.
    Mount,
}

/// A facet a domain states over a character row (a boss), resolved when the
/// row was planned (its behaviour, encounter, sheet and kit).
///
/// Construction builds the body from the row's character: it resolves the
/// character and the recorded fate, spawns the character's seed and has the
/// body wear its character (`CharacterBodyBuild`). The facet states what the
/// body is beyond its character around those two steps, and answers the
/// planning questions the row is asked. Construction names no domain.
pub trait CharacterFacet: std::any::Any + Send + Sync + std::fmt::Debug {
    /// The recipe the row is built by.
    fn recipe(&self) -> RecipeId;
    /// The row's construction family, for diagnostics and family rules.
    fn family(&self) -> &'static str;
    /// The canonical summary line of the row.
    fn summary(&self) -> String;
    /// The canonical bytes of everything the facet is built from: the plan's
    /// identity covers them.
    fn payload(&self) -> Result<Vec<u8>, ambition_platformer2d_core::snapshot::canonical::Error>;
    /// What the body can ride and be ridden as once built.
    fn mount_capabilities(&self) -> PlannedMountCapabilities;
    /// Refuse the row in `room` before the commit, while the room is whole.
    fn preflight(
        &self,
        room: &ambition_platformer2d_world::rooms::RoomSpec,
        sim_id: &SimId,
    ) -> Result<(), ActorConstructionError>;
    /// What the save recorded of the body placed as `id`.
    fn fate(&self, facts: &PersistedFates, id: &str) -> ambition_platformer2d_actor_spawn::RecordedFate;
    /// State the facet around the body construction builds from the character.
    fn build<'w, 's, 'a>(
        &self,
        body: ambition_platformer2d_actor_spawn::character_body::CharacterBodyBuild<'w, 's, 'a, '_>,
    ) -> ambition_platformer2d_actor_spawn::character_body::WornCharacterBody<'w, 's, 'a>;
}

/// A planned row's facet: shared, since a plan, its prefetch and its dump
/// clone the rows.
#[derive(Clone, Debug)]
pub struct CharacterFacetRow(pub std::sync::Arc<dyn CharacterFacet>);

impl CharacterFacetRow {
    pub fn new(facet: impl CharacterFacet) -> Self {
        Self(std::sync::Arc::new(facet))
    }

    /// The facet as the domain's own type, or `None` for another domain's.
    pub fn downcast<T: CharacterFacet>(&self) -> Option<&T> {
        (&*self.0 as &dyn std::any::Any).downcast_ref()
    }
}

/// The plan identity reads a facet as its recipe and its payload bytes.
impl serde::Serialize for CharacterFacetRow {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let payload = self.0.payload().map_err(serde::ser::Error::custom)?;
        (self.0.recipe().as_str(), payload).serialize(serializer)
    }
}

/// A domain's planner for the rows it owns, frozen with the generation being
/// planned: the boss domain answers with its catalog's resolutions. A
/// composition without the domain has none, and a room that places one of
/// its rows refuses ([`ActorConstructionError::BossWithoutBossDomain`]).
pub trait RoleRowPlanner: Send + Sync {
    /// The rows of the room's role placements (its bosses), each with the
    /// rows its body brings (a limbed boss's hands).
    fn authored_rows(
        &self,
        room: &ambition_platformer2d_world::rooms::RoomSpec,
        prepared: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    ) -> Vec<ActorConstructionRequest>;
    /// The parameters of a staged request of this domain's kind (a staged
    /// boss), or `None` for a request it does not build.
    fn staged_row(&self, request: &SpawnActorRequest) -> Option<ActorConstructionParams>;
}

/// What one planned actor-domain row carries into its recipe.
///
/// Every variant holds values that are already fully resolved: the ground
/// item's `HeldItemSpec`, not its registry id; the minion's faction, not the
/// `HitSide` it was authored as. Resolution belongs to planning, so execution
/// has no lookup that can fail.
#[derive(Clone, Debug, serde::Serialize)]
pub enum ActorConstructionParams {
    GroundItem {
        spec: ambition_platformer2d_world::rooms::GroundItemSpec,
        held: ambition_characters::brain::HeldItemSpec,
    },
    /// A staged request for an enemy body.
    StagedActor(SpawnActorRequest),
    SummonedMinion(SummonedMinionParams),
    /// A body an encounter wave asked for in its live room.
    EncounterMob(EncounterMobParams),
    /// A limbed host (a character with hands): an ordinary authored enemy body plus the host-side rig state
    /// its hands' limb relations attach to.
    GiantHost {
        authored: ambition_platformer2d_world::rooms::Authored<
            ambition_platformer2d_world::rooms::EnemySpawnSpec,
        >,
        faction: ambition_characters::actor::ActorFaction,
        paths: Vec<(String, ambition_platformer2d_core::KinematicPath)>,
        /// A rider the room seats on it conducts it (`CharacterMount::rider_conducts`).
        conducted: bool,
        reserved_descendants: u64,
    },
    /// One hand of a giant host. The body is built here; its `Limb` component and
    /// the host's rig entry are installed by the `ambition.limb` relation.
    GiantHand {
        faction: ambition_characters::actor::ActorFaction,
        authored: ambition_platformer2d_world::rooms::Authored<
            ambition_platformer2d_world::rooms::EnemySpawnSpec,
        >,
        /// The side of the rider that conducts the host, which makes this hand
        /// the rider's. `None`: the hand is its host's own.
        conductor: Option<ambition_characters::actor::ActorFaction>,
    },
    /// A character body built from its prepared definition and occurrence facts,
    /// with the facet a domain states over it, if any (a boss).
    CharacterBody {
        faction: ambition_characters::actor::ActorFaction,
        authored: ambition_platformer2d_world::rooms::Authored<
            ambition_platformer2d_world::rooms::EnemySpawnSpec,
        >,
        paths: Vec<(String, ambition_platformer2d_core::KinematicPath)>,
        facet: Option<CharacterFacetRow>,
    },
    /// One authored placement record beside its ALREADY-RESOLVED interpreter —
    /// the exact `(record, fn)` pair `PlacementLoweringPlan` froze at
    /// preparation, promoted to a plan row so the executor allocates the root
    /// and stamps identity/provenance/ownership on the same body the
    /// interpreter populates. The fn pointer never reaches the canonical dump
    /// or the plan id ([`ActorConstruction::canonical_summary`] prints the
    /// record identity + kind); it is executable freight, exactly like every
    /// row's frozen `construct`.
    Placement {
        record: ambition_platformer2d_world::placements::PlacementRecord,
        paths: Vec<(String, ambition_platformer2d_core::KinematicPath)>,
        #[serde(skip)]
        lower: crate::placements::LoweringFn,
    },
    /// Now it is a plan row like everything else in the room.
    Shrine {
        spec: ambition_platformer2d_world::rooms::ShrineSpec,
    },
    /// The occurrence of a scripted lift: an object a caller can retire. The
    /// lift is the platform row `platform` names; the platform domain owns
    /// its motion and removes the row when this occurrence goes.
    MechanismLift {
        platform: String,
    },
    /// A scripted door: its own object in the caller's live room, a wall
    /// there while it is shut.
    MechanismDoor {
        id: String,
        min: [f32; 2],
        size: [f32; 2],
        open: bool,
    },
}

impl ActorConstructionParams {
    /// The character this row reads, when it constructs a character body.
    pub fn character_id(&self) -> Option<&str> {
        planned_body_character(self).or_else(|| planned_person_character(self))
    }
}

pub use ambition_characters::summon::SummonCalling;

/// A minion resolved from `SummonRequest`.
#[derive(Clone, Debug, serde::Serialize)]
pub struct SummonedMinionParams {
    /// Stable feature id, which is what per-entity systems (targeting,
    /// encounter bookkeeping) join on. Distinct from the row's `SimId`, which
    /// is the summoner-relative spawned identity.
    pub feature_id: String,
    pub pos: ambition_platformer2d_core::Vec2,
    pub half_size: ambition_platformer2d_core::Vec2,
    pub character_id: String,
    pub encounter_id: String,
    pub faction: ambition_characters::actor::ActorFaction,
    /// What the body is summoned for. See `ambition_characters::summon::SummonCalling`.
    pub calling: ambition_characters::summon::SummonCalling,
    /// Health for this occurrence, overriding the character's authored vitals.
    /// See `ambition_characters::summon::SummonSpec::health`.
    pub health: Option<u32>,
    /// Whether this occurrence keeps the character's authored contact hazard.
    /// See `ambition_characters::summon::SummonSpec::keeps_contact_damage`.
    pub keeps_contact_damage: bool,
}

/// A mob an encounter wave asked for (`EncounterEvent::SpawnCommand`).
#[derive(Clone, Debug, serde::Serialize)]
pub struct EncounterMobParams {
    /// The encounter that asked for it, which owns its life.
    pub encounter: String,
    /// The wave director's id for it (`encounter:<trigger>:w<wave>:<n>`).
    pub id: String,
    pub character: Option<String>,
    pub brain: ambition_entity_catalog::placements::CharacterBrain,
    pub pos: ambition_platformer2d_core::Vec2,
    pub size: ambition_platformer2d_core::Vec2,
}

/// Frozen catalogs the actor recipes read at execution time.
///
/// Built ONCE, when the plan is prepared. Session ownership is deliberately not
/// in here: it varies per commit, and folding it in would mean rebuilding these
/// catalogs once per entity during a reconstruction sweep. A boss row carries
/// its own resolution, so no boss catalog is here. It rides on `ConstructionExecCtx::session` instead.
#[derive(Clone)]
pub struct ActorConstructionServices {
    /// Character catalog + roster, the same pair authored placement lowering
    /// captures.
    pub context: ActorPlacementContext,
}

impl ActorConstructionServices {
    /// Identity of the retained constructor inputs, with no local generation counters.
    pub fn mechanics_digest(&self) -> Result<u64, ambition_platformer2d_core::snapshot::canonical::Error> {
        let Self { context } = self;
        let ActorPlacementContext { sprite_content, characters, sheets, prepared, held_items, brain_profiles, forced_brains } = context;
        let data = ambition_platformer2d_core::snapshot::canonical::encode(&(
            "actor-construction-services-v4",
            ambition_sprite_sheet::baked_sheet_rons::current(sprite_content).mechanics_digest(),
            characters.mechanics_digest()?, sheets.deterministic_dump(), prepared.mechanics_digest()?,
            held_items.deterministic_dump(), brain_profiles, forced_brains,
        ))?;
        Ok(ambition_platformer2d_core::snapshot::PeerDigest::in_domain("actor-construction-services-v4")
            .bytes(&data).finish())
    }
}

/// The save's spelling of a placement's erasure flag, for a plan that reads
/// world flags by name (`ambition_persistence::save_data::erased_flag`).
pub use ambition_persistence::save_data::erased_flag;

/// What the durable save says about the authored bodies a commit builds.
///
/// ⛔ A COMMIT FACT, NOT A PLAN FACT (see `ConstructionDomain::CommitFacts`). A
/// room plan is committed again by a replay or a reconstitution after the save
/// has moved, so the answer is read when THAT commit is requested and the body
/// is built in it — a placement the save says died starts dead, a cleared boss
/// starts defeated. These used to be built alive and corrected by a save mirror
/// running every sim tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PersistedFates {
    save: Option<ambition_persistence::save_data::AmbitionGameSaveData>,
    /// The occurrences still gone when this commit was requested (OW5): the
    /// time each stays gone (a breakable broken, a pickup collected), by
    /// (room definition id, authored id).
    scheduled_returns: std::collections::BTreeMap<(String, String), f32>,
}

impl PersistedFates {
    pub fn from_save(save: &ambition_persistence::save_data::AmbitionGameSaveData) -> Self {
        Self {
            save: Some(save.clone()),
            scheduled_returns: Default::default(),
        }
    }

    /// A commit no durable record reaches: a summon, whose occurrence the save
    /// never names, or a fixture with no save installed.
    pub fn unrecorded() -> Self {
        Self::default()
    }

    /// What the save in `world` says, before any domain's part
    /// ([`Self::as_of`]).
    pub fn saved_in(world: &World) -> Self {
        world
            .get_resource::<ambition_persistence::save::AmbitionGameSave>()
            .map_or_else(Self::unrecorded, |save| Self::from_save(save.data()))
    }

    /// These facts, with the save edited by `edit`: the save a commit will
    /// find after a change that has not happened yet (the prospect of a
    /// checkpoint restore). Facts with no save stay with none.
    pub fn with_save_edited(
        mut self,
        edit: impl FnOnce(&mut ambition_persistence::save_data::AmbitionGameSaveData),
    ) -> Self {
        self.edit_save(edit);
        self
    }

    /// [`Self::with_save_edited`], in place: what a
    /// [`CommitFactSource`](crate::commit_facts::CommitFactSource) whose
    /// restore consequence edits the save does to the copy.
    pub fn edit_save(&mut self, edit: impl FnOnce(&mut ambition_persistence::save_data::AmbitionGameSaveData)) {
        if let Some(save) = self.save.as_mut() {
            edit(save);
        }
    }

    /// State the occurrences still gone as the commit is requested (OW5). The
    /// world-time schedule and its clock are the feature layer's, and
    /// construction does not name that layer: its
    /// [`CommitFactSource`](crate::commit_facts::CommitFactSource) calls this.
    pub fn set_scheduled_returns(&mut self, remaining: std::collections::BTreeMap<(String, String), f32>) {
        self.scheduled_returns = remaining;
    }

    /// How long the occurrence `id` of room `room` stays gone, when its return
    /// was not yet due as this commit was requested (OW5); `None` builds it
    /// whole.
    pub fn scheduled_remaining(&self, room: &str, id: &str) -> Option<f32> {
        self.scheduled_returns
            .get(&(room.to_string(), id.to_string()))
            .copied()
    }

    /// An authored enemy placement: dead iff its policy keeps a death record and
    /// the save holds one.
    ///
    /// ⚠ THE READ IS WIDER THAN THE WRITE, ON PURPOSE. A death writes exactly
    /// one flag (the one its policy's `death_record` names), but a placement
    /// re-authored from `OnRest` to `DeadStaysDead` after the save was written
    /// would be read with the wrong one and come back to life, so both are
    /// consulted — for a policy that keeps a record at all.
    pub fn enemy_fate(
        &self,
        authored: &ambition_platformer2d_world::rooms::Authored<
            ambition_platformer2d_world::rooms::EnemySpawnSpec,
        >,
    ) -> ambition_platformer2d_actor_spawn::RecordedFate {
        self.enemy_fate_under(
            &authored.id,
            ambition_platformer2d_actor_spawn::placement_respawn(&authored.payload),
        )
    }

    fn enemy_fate_under(
        &self,
        id: &str,
        policy: ambition_entity_catalog::placements::RespawnPolicy,
    ) -> ambition_platformer2d_actor_spawn::RecordedFate {
        use ambition_persistence::save_data as flags;
        let keeps_a_record = policy.death_record().is_some();
        let recorded = self.save.as_ref().is_some_and(|save| {
            save.flag(&flags::enemy_dead_flag(id)) || save.flag(&flags::enemy_dead_until_rest_flag(id))
        });
        // An erased placement is not built under any policy until a restore
        // clears its flag: erasure is not a death, and no respawn undoes it.
        let erased = self.save.as_ref().is_some_and(|save| save.flag(&flags::erased_flag(id)));
        if erased || (keeps_a_record && recorded) {
            ambition_platformer2d_actor_spawn::RecordedFate::Dead
        } else {
            ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored
        }
    }

    /// An NPC placement, under the one policy every NPC placement is built with:
    /// dead if the save records a death, else provoked if it records a
    /// provocation (`npc_<id>_hostile`, written when a live provocation lands).
    pub fn npc_fate(&self, id: &str) -> ambition_platformer2d_actor_spawn::RecordedFate {
        use ambition_platformer2d_actor_spawn::RecordedFate;
        match self.enemy_fate_under(id, ambition_platformer2d_actor_spawn::body_seed::NPC_PLACEMENT_RESPAWN) {
            RecordedFate::AsAuthored
                if self
                    .save
                    .as_ref()
                    .is_some_and(|save| save.flag(&ambition_persistence::save_data::npc_hostile_flag(id))) =>
            {
                RecordedFate::Provoked
            }
            fate => fate,
        }
    }

    /// A boss placement: dead iff the save records it Cleared, and not built
    /// while it is erased.
    pub fn boss_fate(&self, placement_id: &str) -> ambition_platformer2d_actor_spawn::RecordedFate {
        if self.save.as_ref().is_some_and(|save| {
            save.boss_is_cleared(placement_id)
                || save.flag(&ambition_persistence::save_data::erased_flag(placement_id))
        })
        {
            ambition_platformer2d_actor_spawn::RecordedFate::Dead
        } else {
            ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored
        }
    }

    /// Whichever body a staged request builds. A staged enemy carries
    /// `EnemySpawnSpec::new`'s undescribed policy, which is asked rather than
    /// assumed to keep no record.
    fn staged_fate(&self, request: &SpawnActorRequest) -> ambition_platformer2d_actor_spawn::RecordedFate {
        match request.kind {
            SpawnActorKind::Boss { .. } => self.boss_fate(&request.id),
            SpawnActorKind::Enemy { .. } => self.enemy_fate_under(
                &request.id,
                ambition_platformer2d_actor_spawn::UNDESCRIBED_BODY_RESPAWN,
            ),
        }
    }
}

#[cfg(test)]
mod persisted_fate_tests;

/// The actor construction domain.
pub struct ActorConstruction;

impl ConstructionDomain for ActorConstruction {
    type Parameters = ActorConstructionParams;
    type Relation = ActorRelation;
    type Services = ActorConstructionServices;
    type CommitFacts = PersistedFates;

    /// ONE match: each arm names both the recipe identity and the function that
    /// builds it, so the label and the behaviour cannot drift apart. Adding a
    /// variant without an arm is a compile error.
    fn dispatch(parameters: &Self::Parameters) -> RecipeDispatch<Self> {
        match parameters {
            ActorConstructionParams::GroundItem { .. } => RecipeDispatch {
                recipe: recipe_authored_ground_item(),
                construct: construct_authored_ground_item,
            },
            ActorConstructionParams::StagedActor(_) => RecipeDispatch {
                recipe: recipe_staged_actor(),
                construct: construct_staged_actor,
            },
            ActorConstructionParams::SummonedMinion(_) => RecipeDispatch {
                recipe: recipe_summoned_minion(),
                construct: construct_summoned_minion,
            },
            ActorConstructionParams::EncounterMob(_) => RecipeDispatch {
                recipe: recipe_encounter_mob(),
                construct: construct_encounter_mob,
            },
            ActorConstructionParams::GiantHost { .. } => RecipeDispatch {
                recipe: recipe_giant_host(),
                construct: construct_giant_host,
            },
            ActorConstructionParams::GiantHand { .. } => RecipeDispatch {
                recipe: recipe_giant_hand(),
                construct: construct_giant_hand,
            },
            ActorConstructionParams::CharacterBody { facet, .. } => RecipeDispatch {
                recipe: facet.as_ref().map_or_else(recipe_character_body, |facet| facet.0.recipe()),
                construct: construct_character_body,
            },
            ActorConstructionParams::Placement { .. } => RecipeDispatch {
                recipe: recipe_authored_placement(),
                construct: construct_placement,
            },
            ActorConstructionParams::Shrine { .. } => RecipeDispatch {
                recipe: recipe_authored_shrine(),
                construct: construct_shrine,
            },
            ActorConstructionParams::MechanismLift { .. } => RecipeDispatch {
                recipe: recipe_mechanism_lift(),
                construct: construct_mechanism_lift,
            },
            ActorConstructionParams::MechanismDoor { .. } => RecipeDispatch {
                recipe: recipe_mechanism_door(),
                construct: construct_mechanism_door,
            },
        }
    }

    /// ONE match: each arm names the relation's stable kind AND the two frozen
    /// halves of its behaviour. The kind is therefore a function of the variant,
    /// which is what makes a kind/payload mismatch unrepresentable — and the ops
    /// come from here rather than from a registry lookup, so nothing outside this
    /// crate can supply, replace, or race to install actor relation wiring.
    fn dispatch_relation(relation: &Self::Relation) -> RelationDispatch<Self> {
        match relation {
            ActorRelation::Grudge => RelationDispatch {
                kind: relation_grudge(),
                ops: RelationOps {
                    wire: wire_grudge,
                    verify: verify_grudge,
                },
            },
            ActorRelation::Limb { .. } => RelationDispatch {
                kind: relation_limb(),
                ops: RelationOps {
                    wire: wire_limb,
                    verify: verify_limb,
                },
            },
            ActorRelation::Mount => RelationDispatch {
                kind: relation_mount(),
                ops: RelationOps {
                    wire: wire_mount,
                    verify: verify_mount,
                },
            },
        }
    }

    fn canonical_summary(parameters: &Self::Parameters) -> String {
        match parameters {
            ActorConstructionParams::GroundItem { spec, held } => {
                format!("ground-item {} {}", spec.id, held.id)
            }
            ActorConstructionParams::StagedActor(request) => format!(
                "staged-actor {} {} {}",
                request.id,
                request.name,
                match request.kind {
                    SpawnActorKind::Boss { .. } => "boss",
                    SpawnActorKind::Enemy { .. } => "enemy",
                }
            ),
            ActorConstructionParams::SummonedMinion(minion) => {
                format!("minion {} {}", minion.feature_id, minion.character_id)
            }
            ActorConstructionParams::EncounterMob(mob) => {
                format!("encounter-mob {} {} {}", mob.encounter, mob.id, mob.character.as_deref().unwrap_or("-"))
            }
            ActorConstructionParams::GiantHost { authored, .. } => {
                format!("giant-host {} {}", authored.id, authored.name)
            }
            ActorConstructionParams::GiantHand { authored, .. } => {
                format!("giant-hand {}", authored.id)
            }
            ActorConstructionParams::CharacterBody { facet: Some(facet), .. } => facet.0.summary(),
            ActorConstructionParams::CharacterBody { authored, facet: None, .. } => {
                format!("character-body {} {}", authored.id, authored.name)
            }
            ActorConstructionParams::Placement { record, .. } => {
                format!(
                    "placement {} {}",
                    record.id.as_str(),
                    record.kind().stable_id()
                )
            }
            ActorConstructionParams::Shrine { spec } => format!("shrine {}", spec.id),
            ActorConstructionParams::MechanismLift { platform } => format!("mechanism-lift {platform}"),
            ActorConstructionParams::MechanismDoor { id, min, size, open } => {
                format!("mechanism-door {id} {min:?} {size:?} open={open}")
            }
        }
    }

    fn canonical_relation_summary(relation: &Self::Relation) -> String {
        match relation {
            ActorRelation::Grudge => "-".to_string(),
            ActorRelation::Limb { slot, home_offset } => format!(
                "{} {} {}",
                limb_slot_key(*slot),
                home_offset.x,
                home_offset.y,
            ),
            ActorRelation::Mount => "-".to_string(),
        }
    }
}

pub type ActorConstructionRegistry = ConstructionRegistry<ActorConstruction>;
pub type ActorConstructionPlan = ConstructionPlan<ActorConstruction>;
pub type ActorConstructionRequest = ConstructionRequest<ActorConstruction>;
// ⛔⛤ **`type Ctx` WAS HERE AND IS DELETED, 2026-09-13.** It aliased
// `ConstructionExecCtx`, which the three `wire_*` functions took — and whose
// `pub commands` was the relation escape Q125 closed. Nothing in this crate
// needs the full execution context any more; recipes take a
// `ConstructionRootCtx` and relations a `RelationWiring`. Left behind, it would
// be a spelling for the capability both of those exist to remove.
/// What a relation wiring function is handed: its two declared endpoints and
/// nothing else. See `RelationScope` for the `&mut World` escape this closes.
type RelationWiring<'w, 's, 'a> =
    ambition_platformer2d_shared_tangle::construction::RelationScope<'w, 's, 'a, ActorConstruction>;
/// The root-bound surface a RECIPE gets. See `ConstructionRootCtx`.
pub type ActorRootCtx<'w, 's, 'a> =
    ambition_platformer2d_shared_tangle::construction::ConstructionRootCtx<'w, 's, 'a, ActorConstruction>;
type RootCtx<'w, 's, 'a> = ActorRootCtx<'w, 's, 'a>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActorConstructionError {
    /// A ground item names a held-item spec no registry provides.
    ///
    /// Carries the binding failure verbatim rather than restating it, so the one authority that
    /// REFUSES the room is also the one with the good diagnostic — who declared it, what was
    /// available, and the likely typo.
    UnknownHeldItem(Box<ambition_platformer2d_shared_tangle::binding::UnresolvedRef>),
    /// One limb declares two hosts. A limb is a part OF a body; two hosts is not
    /// a configuration with a degraded meaning, it is a contradiction.
    LimbHasTwoHosts { limb: SimId, hosts: Vec<SimId> },
    /// Two limbs claim the same slot of the same host. The rig is keyed by slot,
    /// so committing this would silently drop one of them.
    LimbSlotTaken {
        host: SimId,
        slot: String,
        limbs: Vec<SimId>,
    },
    /// One rider declares two mounts.
    RiderOnTwoMounts { rider: SimId, mounts: Vec<SimId> },
    /// Two riders claim the same mount. `MountSlot` holds ONE rider, so
    /// committing this would leave whichever lost pointing at a mount that
    /// points at the other.
    MountHasTwoRiders { mount: SimId, riders: Vec<SimId> },
    /// An entity declares itself its own mount.
    SelfMount { rider: SimId },
    /// A relation endpoint names a row whose construction family cannot hold
    /// that end of the relation — a ground item cannot be a mount.
    WrongFamilyForRelation {
        sim_id: SimId,
        relation: &'static str,
        end: &'static str,
        family: &'static str,
    },
    /// The rider's archetype does not list the mount's class among the classes it
    /// can pilot. Checked while planning, so an illegal pairing never reaches a
    /// world — the live path drops it silently instead.
    IncompatibleMountClass {
        rider: SimId,
        mount: SimId,
        mount_class: String,
        rider_classes: Vec<String>,
    },
    /// An authored mount link names an id no enemy or boss spawn in the room
    /// carries. The live resolver retried such a pair forever, silently; a
    /// typo'd link is a content error and fails the room while it is whole.
    MountLinkNamesNobody {
        room: String,
        end: &'static str,
        id: String,
    },
    /// A row whose body is built FROM a character names no character at all.
    ///
    /// A row names a character this composition has not registered.
    BodyCharacterNotRegistered { sim_id: SimId, character: String },
    /// A row names a REGISTERED character whose definition cannot build a body.
    ///
    /// Distinct from the variant above because the fix is different: the
    /// character exists and is missing facts (see `MissingCharacterFacts`),
    /// rather than being absent from this composition's cast.
    BodyCharacterIsIncomplete {
        sim_id: SimId,
        character: String,
        missing: String,
    },
    /// A runtime summon names a limbed host. A summon is one row, and a giant
    /// is a host plus two hand rows only the planner lowers, so its
    /// constructor refuses it (`reject_runtime_giant`). Refused here, before
    /// the root is allocated and the summoner's counter is spent.
    SummonedLimbedHost {
        sim_id: SimId,
        character: String,
    },
    /// A row's facet cannot stand in this room (a boss whose encounter script
    /// names a prop the room does not author, or a member its encounter does
    /// not have: at run time such an effect would do nothing and still consume
    /// its beat). The facet states why.
    FacetRefused {
        room: String,
        body: SimId,
        reason: String,
    },
    /// A room authors or stages a boss, and the composition has no boss
    /// catalog to resolve it from: the boss domain is not selected.
    BossWithoutBossDomain { sim_id: SimId },
}

impl std::fmt::Display for ActorConstructionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownHeldItem(unresolved) => write!(f, "{unresolved}"),
            Self::LimbHasTwoHosts { limb, hosts } => write!(
                f,
                "limb `{limb}` declares {} hosts ({}); a limb belongs to exactly one body",
                hosts.len(),
                join_ids(hosts),
            ),
            Self::LimbSlotTaken { host, slot, limbs } => write!(
                f,
                "host `{host}` has {} limbs claiming slot `{slot}` ({}); the rig holds one limb \
                 per slot",
                limbs.len(),
                join_ids(limbs),
            ),
            Self::RiderOnTwoMounts { rider, mounts } => write!(
                f,
                "rider `{rider}` declares {} mounts ({}); a rider is seated on one",
                mounts.len(),
                join_ids(mounts),
            ),
            Self::MountHasTwoRiders { mount, riders } => write!(
                f,
                "mount `{mount}` is claimed by {} riders ({}); a mount seats one",
                riders.len(),
                join_ids(riders),
            ),
            Self::SelfMount { rider } => {
                write!(f, "`{rider}` declares itself as its own mount")
            }
            Self::WrongFamilyForRelation {
                sim_id,
                relation,
                end,
                family,
            } => write!(
                f,
                "`{sim_id}` is the {end} of relation `{relation}` but is constructed as a \
                 `{family}`, which cannot hold that end"
            ),
            Self::IncompatibleMountClass {
                rider,
                mount,
                mount_class,
                rider_classes,
            } => write!(
                f,
                "rider `{rider}` cannot pilot mount `{mount}` of class `{mount_class}`: it pilots \
                 [{}]",
                rider_classes.join(", "),
            ),
            Self::MountLinkNamesNobody { room, end, id } => write!(
                f,
                "room `{room}` authors a mount link whose {end} `{id}` matches no enemy or boss \
                 spawn in the room"
            ),
            Self::BodyCharacterNotRegistered { sim_id, character } => write!(
                f,
                "`{sim_id}` names character `{character}`, which this composition has not \
                 registered, and nothing else can build this body — it would spawn as a stranger \
                 wearing that character's name. Register the character, or name one this \
                 composition publishes"
            ),
            Self::SummonedLimbedHost { sim_id, character } => write!(
                f,
                "summon `{sim_id}` names `{character}`, a body with hands: a giant is built only \
                 through the planner (authored or provider-staged), never as a runtime summon"
            ),
            Self::BodyCharacterIsIncomplete {
                sim_id,
                character,
                missing,
            } => write!(
                f,
                "`{sim_id}` names character `{character}`, which is registered but cannot build a \
                 body: {missing}"
            ),
            Self::FacetRefused { room, body, reason } => write!(
                f,
                "`{body}` cannot stand in room `{room}`: {reason}"
            ),
            Self::BossWithoutBossDomain { sim_id } => write!(
                f,
                "boss `{sim_id}` is placed in a composition with no boss domain, so nothing \
                 can resolve what it is built from"
            ),
        }
    }
}

fn join_ids(ids: &[SimId]) -> String {
    ids.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

impl std::error::Error for ActorConstructionError {}

// ── Recipes ──────────────────────────────────────────────────────────────────
//
// Each is paired with its identity in `dispatch` above and reached only through
// it, so the `unreachable!` arms are unreachable by the same decision that
// selected the function. `every_parameter_variant_matches_its_descriptor`
// asserts that pairing per variant behaviourally.

fn construct_authored_ground_item(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let ActorConstructionParams::GroundItem { spec, held } = parameters else {
        unreachable!("dispatch pairs this fn with GroundItem parameters")
    };
    // ⭐ INLINE, and that is the whole point of the move. This was one call into
    // `features/ecs/spawn_static.rs` — a twenty-line component insert that lived
    // under "spawning static things" by TOPIC while naming `items` and `shrine`,
    // never `spawn` — and it was one of only TWO production references
    // `construction` made into `features/ecs` at all. Both had this file as their
    // only caller, so the domain edge existed to serve nobody.
    let placed = (
        bevy::prelude::Name::new(format!("Ground item: {}", spec.name)),
        ambition_held_items::GroundItem::at_rest(held.clone(), spec.pos, spec.half_extent),
        // ⭐⭐ AN AUTHORED PLACEMENT IS ALREADY AT REST, and saying so is what
        // lets everything else fall. An author put this object where it is;
        // it is not necessarily standing on collision geometry the physics
        // predicate can see, and stepping it drops the whole authored
        // population out of the world (measured: a room rebuild came back
        // with zero ground items where it had fifteen).
        ambition_held_items::SettledItem::default(),
    );
    // An apple on its tree hangs there until it ripens.
    match spec.hang_seconds {
        Some(seconds) => ctx.insert_in_session((placed, ambition_held_items::HangingItem::for_seconds(seconds))),
        None => ctx.insert_in_session(placed),
    };
    if spec.errand_only_where_placed {
        ctx.insert(ambition_held_items::ErrandOnlyWherePlaced);
    }
}

fn construct_staged_actor(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let sprite_content = &ctx.services.context.sprite_content;
    let ActorConstructionParams::StagedActor(request) = parameters else {
        unreachable!("dispatch pairs this fn with StagedActor parameters")
    };
    let services = ctx.services;
    let fate = ctx.facts.staged_fate(request);
    ambition_platformer2d_actor_spawn::spawn_staged_actor_into(&sprite_content,
        &mut ctx.root_scope(),
        &services.context.sheets,
        //  the cast this construction context has carried all along — the
        // staged path simply never asked for it.
        &services.context.prepared,
        &services.context.held_items,
        request,
        fate,
    );
}

fn construct_summoned_minion(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let sprite_content = &ctx.services.context.sprite_content;
    let ActorConstructionParams::SummonedMinion(minion) = parameters else {
        unreachable!("dispatch pairs this fn with SummonedMinion parameters")
    };
    let services = ctx.services;
    ambition_platformer2d_actor_spawn::spawn_runtime_minion_into(&sprite_content,
        &mut ctx.root_scope(),
        &services.context.sheets,
        &services.context.prepared,
        &services.context.held_items,
        minion.feature_id.clone(),
        minion.pos,
        minion.half_size,
        &minion.character_id,
        minion.encounter_id.clone(),
        minion.faction,
        match minion.calling {
            ambition_characters::summon::SummonCalling::Fight
            | ambition_characters::summon::SummonCalling::Offspring => ambition_combat::components::ActorAggression::hostile(),
            // On its summoner's side by faction, and it hunts nobody: the
            // `can_damage` matrix still lets it hurt the summoner's foes.
            ambition_characters::summon::SummonCalling::Companion => ambition_combat::components::ActorAggression::passive(),
        },
        minion.health,
        minion.keeps_contact_damage,
    );
    match minion.calling {
        // Called into the fight: it knows where its quarry is.
        ambition_characters::summon::SummonCalling::Fight => {
            ctx.root_scope().insert(ambition_combat::components::KnowsTheFight);
        }
        ambition_characters::summon::SummonCalling::Companion => {
            ctx.root_scope().insert(ambition_combat::components::SummonedCompanion);
        }
        // Born where its parent fell: it perceives the fight as its parent did.
        ambition_characters::summon::SummonCalling::Offspring => {}
    }
}

fn construct_encounter_mob(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let ActorConstructionParams::EncounterMob(mob) = parameters else {
        unreachable!("dispatch pairs this fn with EncounterMob parameters")
    };
    let services = ctx.services;
    ambition_platformer2d_actor_spawn::spawn_encounter_mob_into(
        &services.context.sprite_content,
        &mut ctx.root_scope(),
        &services.context.sheets,
        &services.context.prepared,
        &services.context.held_items,
        mob.encounter.clone(),
        ambition_platformer2d_actor_spawn::EncounterMobSeed {
            id: mob.id.clone(),
            character: mob.character.as_deref(),
            brain: mob.brain.clone(),
            pos: mob.pos,
            size: mob.size,
        },
    );
}

fn construct_giant_host(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let sprite_content = &ctx.services.context.sprite_content;
    let services = ctx.services;
    let ActorConstructionParams::GiantHost {
        authored,
        faction,
        paths,
        conducted,
        reserved_descendants,
    } = parameters
    else {
        unreachable!("dispatch pairs this fn with GiantHost parameters")
    };
    let fate = ctx.facts.enemy_fate(authored);
    // ⭐ THE HOST IS AN ORDINARY ENEMY BODY PLUS THE LIMB ROUTING STATE, and
    // saying so here is the point of the move. This was `populate_giant_host_into`
    // in `features/ecs/spawn_actors.rs` — a five-line wrapper whose only caller in <!-- cite-ok: records a path that is GONE; naming it is the point -->
    // the tree was this function, holding GIANT-CREATURE construction knowledge
    // inside the generic spawn file. The shared call it wraps stays where it is;
    // what is gone is a name crossing the boundary to say something only
    // construction cares about.
    ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
        &mut ctx.root_scope(),
        &services.context.sheets,
        &services.context.prepared,
        &services.context.held_items,
        &services.context.brain_profiles,
        authored,
        paths,
        *faction,
        fate,
    );
    ctx.insert((
        ambition_characters::actor::limb::LimbIntents::default(),
        ambition_characters::actor::limb::LimbRouteState::default(),
        ambition_platformer2d_shared_tangle::sim_id::SimIdCounter(*reserved_descendants),
    ));
    // Its conductor chooses the row it is drawn with.
    if *conducted {
        ctx.insert(ambition_sprite_sheet::character::PinnedRow::default());
    }
}

fn construct_giant_hand(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let sprite_content = &ctx.services.context.sprite_content;
    let services = ctx.services;
    let ActorConstructionParams::GiantHand { authored, conductor, faction } = parameters else {
        unreachable!("dispatch pairs this fn with GiantHand parameters")
    };
    let fate = ctx.facts.enemy_fate(authored);
    //  THE SAME ROAD THE HOST TAKES, and that is load-bearing history: the
    // hand used to be built from an ARCHETYPE row while the giant beside it was
    // built from its character, so two limbs of one creature came down two
    // construction paths. Non-hostile by construction — the limb fan-out is its
    // only driver, and targeting must ignore it. The `Limb` component and the
    // host's rig entry come from the `ambition.limb` relation, not from here.
    ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
        &mut ctx.root_scope(),
        &services.context.sheets,
        &services.context.prepared,
        &services.context.held_items,
        &services.context.brain_profiles,
        authored,
        &[],
        conductor.unwrap_or(*faction),
        fate,
    );
    // A conducted hand is the rider's: its blows are the rider's side's and
    // never land on the rider, the rider poses it and chooses its drawn row,
    // and a struck hand carries the blow to the rider instead of dying on
    // its own.
    if conductor.is_some() {
        ctx.insert((
            ambition_platformer2d_core::PoseOwnedExternally::only(ambition_platformer2d_core::PoseHold::Conductor),
            ambition_combat::components::ActiveCombatant,
            ambition_combat::components::RulesetOwnsDeath,
            ambition_sprite_sheet::character::PinnedRow::default(),
        ));
    }
    // ⛔ A HAND IS NOT IN THE ROOM SPEC: the planner derives it from the host,
    // so the room-load visuals (which walk `spec.enemy_spawns`) never see it,
    // and until this marker nothing drew it — invisible from the start of the
    // history, then a placeholder box once unclaimed views got one. It is
    // staged outside the authored lists exactly as a runtime-staged actor is,
    // and that marker is what the renderer's runtime discovery reads.
    ctx.insert(ambition_combat::components::RuntimeStagedActor);
}

fn construct_character_body(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let sprite_content = &ctx.services.context.sprite_content;
    let services = ctx.services;
    let ActorConstructionParams::CharacterBody { authored, paths, faction, facet } = parameters else {
        unreachable!("dispatch pairs this fn with CharacterBody parameters")
    };
    if let Some(facet) = facet {
        // The body is its character's; the facet states the rest around it.
        let character = authored.payload.character_id.as_str();
        let definition = services.context.prepared.get(character).unwrap_or_else(|| {
            panic!(
                "`{}` names character `{character}`, which this composition has not \
                 prepared — and it reached construction, so the row was never \
                 preflighted (see `ActorConstructionError::BodyCharacterNotRegistered`)",
                authored.id,
            )
        });
        let fate = facet.0.fate(ctx.facts, &authored.id);
        facet.0.build(ambition_platformer2d_actor_spawn::character_body::CharacterBodyBuild::new(
            sprite_content,
            &services.context.sheets,
            &services.context.prepared,
            &services.context.held_items,
            definition,
            fate,
            &authored.id,
            authored.aabb,
            ctx.root_scope(),
        ));
        return;
    }
    let fate = ctx.facts.enemy_fate(authored);
    ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
        &mut ctx.root_scope(),
        &services.context.sheets,
        &services.context.prepared,
        &services.context.held_items,
        &services.context.brain_profiles,
        authored,
        paths,
        *faction,
        fate,
    );
}

fn construct_shrine(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let ActorConstructionParams::Shrine { spec } = parameters else {
        unreachable!("dispatch pairs this fn with Shrine parameters")
    };
    if let Some(node) = &spec.after_rest {
        ctx.insert(ambition_platformer2d_interaction::PropTalk {
            name: spec.name.clone(), node: node.clone(), prompt: spec.prompt.clone(),
        });
        if let Some(alternate) = &spec.alternate {
            ctx.insert(alternate.clone());
        }
    }
    // The other half of the same move — see `construct_authored_ground_item`.
    ctx.insert_in_session(
        (
            bevy::prelude::Name::new(format!("Heal/save shrine: {}", spec.name)),
            ambition_platformer2d_world::rest_points::HealShrine {
                pos: spec.pos,
                half_extent: spec.half_extent,
            },
        ),
    );
}

fn construct_mechanism_lift(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let ActorConstructionParams::MechanismLift { platform } = parameters else {
        unreachable!("dispatch pairs this fn with MechanismLift parameters")
    };
    ctx.insert_in_session((
        bevy::prelude::Name::new(format!("Lift: {platform}")),
        ambition_platformer2d_world::platforms::MechanismLift { platform: platform.clone() },
    ));
}

fn construct_mechanism_door(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let ActorConstructionParams::MechanismDoor { id, min, size, open } = parameters else {
        unreachable!("dispatch pairs this fn with MechanismDoor parameters")
    };
    ctx.insert_in_session((
        bevy::prelude::Name::new(format!("Door: {id}")),
        ambition_platformer2d_world::mechanism_doors::MechanismDoor {
            id: id.clone(),
            min: (*min).into(),
            size: (*size).into(),
            open: *open,
        },
    ));
}

fn construct_placement(
    parameters: &ActorConstructionParams,
    ctx: &mut RootCtx<'_, '_, '_>,
) {
    let services = ctx.services;
    let ActorConstructionParams::Placement {
        record,
        paths,
        lower,
    } = parameters
    else {
        unreachable!("dispatch pairs this fn with Placement parameters")
    };
    // Every read is bound BEFORE `root_scope`, which borrows the whole context.
    let room_id = ctx.scope.room().unwrap_or("").to_string();
    let facts = ctx.facts;
    let mut lowering = crate::placements::LoweringCtx {
        scope: ctx.root_scope(),
        room_id: &room_id,
        paths,
        context: &services.context,
        facts,
    };
    lower(record, &mut lowering);
}

// ── Relations ────────────────────────────────────────────────────────────────

/// Stable dump/diagnostic key for a limb slot — now just the authored name,
/// since `LimbSlot` IS that name. The hand-written match this replaced had to
/// gain an arm per anatomy, which is the cost an open slot id removes.
fn limb_slot_key(slot: LimbSlot) -> String {
    slot.as_str().to_owned()
}

/// Wire a limb to its host: `Limb` on the limb, an entry in the host's
/// `LimbRig` going back. One function writes both ends.
///
/// The rig is keyed by slot, so this INSERTS AT THE SLOT rather than appending —
/// a host with two hands is two relations filling two keys. Iteration order is
/// therefore the slot order, a property of the content, and neither the relation
/// order nor the spawn order can perturb it.
///
/// The insert needs the host's CURRENT rig, which deferred `Commands` cannot
/// read, so it queues an exclusive-world step. That step runs in queue order
/// alongside every other relation's, which is what keeps the composition
/// deterministic.
fn wire_limb(relation: &ActorRelation, ctx: &mut RelationWiring<'_, '_, '_>) {
    let ActorRelation::Limb { slot, home_offset } = relation else {
        unreachable!("dispatch_relation pairs this fn with the Limb variant")
    };
    let (slot, home_offset) = (*slot, *home_offset);
    let (limb, host) = (ctx.from_entity(), ctx.to_entity());
    ctx.from().insert(Limb {
        of: host,
        slot,
        home_offset,
    });
    // ⛔ THE HOST'S RIG IS BUILT BY WHICHEVER LIMB IS WIRED FIRST AND EXTENDED BY
    // THE REST, so this is one upsert rather than a `Commands::queue` closure —
    // which would hand this function `&mut World` and with it everything
    // `RelationScope` exists to take away. See `EntityScope::queue_component_upsert`.
    ctx.to()
        .queue_component_upsert(LimbRig::default, move |rig| {
            rig.limbs.insert(slot, limb);
        });
}

/// Checking only `Limb.of` would accept a limb the host's rig does not drive —
/// the fan-out iterates the RIG, so a limb missing from it is inert while
/// looking perfectly attached from its own side. Checking the slot only on the
/// limb would accept a rig that files it under a different one. And the home
/// offset is checked because it is the limb's entire idle behaviour: a limb
/// wired correctly with a corrupted anchor station-keeps to the wrong place
/// forever, which no structural check would ever notice.
fn verify_limb(
    world: &World,
    limb: Entity,
    host: Entity,
    relation: &ActorRelation,
) -> RelationCheck {
    let ActorRelation::Limb { slot, home_offset } = relation else {
        unreachable!("dispatch_relation pairs this fn with the Limb variant")
    };
    let Some(attached) = world.get::<Limb>(limb) else {
        return RelationCheck::NotInstalled;
    };
    if attached.of != host {
        return RelationCheck::WrongTarget {
            found: Some(attached.of),
        };
    }
    if attached.slot != *slot {
        return RelationCheck::PayloadMismatch { field: "slot" };
    }
    if attached.home_offset != *home_offset {
        return RelationCheck::PayloadMismatch {
            field: "home_offset",
        };
    }
    let Some(rig) = world.get::<LimbRig>(host) else {
        return RelationCheck::ReverseMismatch { found: None };
    };
    // The rig must file this limb under the planned slot, and nowhere else. A
    // slot-keyed map cannot hold the same key twice, but it CAN hold one limb
    // under two different slots — which drives it from two intent streams.
    let occupants: Vec<LimbSlot> = rig
        .limbs
        .iter()
        .filter(|(_, &entity)| entity == limb)
        .map(|(&slot, _)| slot)
        .collect();
    match occupants.as_slice() {
        [] => RelationCheck::ReverseMismatch {
            found: rig.get(*slot),
        },
        [found] if found == slot => RelationCheck::Installed,
        [_] => RelationCheck::PayloadMismatch { field: "rig_slot" },
        many => RelationCheck::DuplicateMembership { count: many.len() },
    }
}

pub fn planned_rig_for_host(
    plan: &ActorConstructionPlan,
    host: &SimId,
) -> std::collections::BTreeMap<LimbSlot, SimId> {
    plan.relations()
        .iter()
        .filter(|relation| relation.to() == host)
        .filter_map(|relation| match relation.relation() {
            ActorRelation::Limb { slot, .. } => Some((*slot, relation.from().clone())),
            ActorRelation::Grudge | ActorRelation::Mount => None,
        })
        .collect()
}

/// Verify that every committed [`LimbRig`] exactly matches the construction plan.
///
/// Per-relation checks cannot detect surplus rig entries, so this pass compares the
/// full slot-to-entity map, rejects duplicate or unplanned membership, and verifies
/// each occupant's forward [`Limb`] agrees on host and slot. Violations are returned
/// as [`RosterViolation::RigComposition`].
pub fn verify_rig_composition(
    plan: &ActorConstructionPlan,
    receipt: &ambition_platformer2d_shared_tangle::construction::ConstructionReceipt,
    world: &World,
) -> Vec<ambition_platformer2d_shared_tangle::construction::RosterViolation> {
    use ambition_platformer2d_shared_tangle::construction::RosterViolation;
    let mut violations = Vec::new();
    for row in plan.entities() {
        let host_sim = row.sim_id();
        let planned = planned_rig_for_host(plan, host_sim);
        let Some(host_entity) = receipt.entity(host_sim) else {
            // Never committed: the generic roster pass already reports it, and
            // there is no world-side rig to compare.
            continue;
        };
        let committed: std::collections::BTreeMap<LimbSlot, Entity> = world
            .get::<LimbRig>(host_entity)
            .map(|rig| rig.limbs.clone())
            .unwrap_or_default();
        if planned.is_empty() && committed.is_empty() {
            continue;
        }
        let mut fault = |detail: String| {
            violations.push(RosterViolation::RigComposition {
                host: host_sim.clone(),
                detail,
            });
        };
        // Slot-keyed comparison over the UNION of both sides, so surplus slots
        // are as visible as missing ones.
        let slots: std::collections::BTreeSet<LimbSlot> =
            planned.keys().chain(committed.keys()).copied().collect();
        for slot in slots {
            match (planned.get(&slot), committed.get(&slot)) {
                (Some(limb_sim), Some(&occupant)) => {
                    match receipt.entity(limb_sim) {
                        Some(expected) if expected == occupant => {
                            // Right occupant; now the forward half must agree.
                            match world.get::<Limb>(occupant) {
                                None => fault(format!(
                                    "slot {slot:?} occupant `{limb_sim}` carries no Limb component"
                                )),
                                Some(limb) if limb.of != host_entity => fault(format!(
                                    "slot {slot:?} occupant `{limb_sim}` answers to \
                                     {:?}, not its host {host_entity:?}",
                                    limb.of
                                )),
                                Some(limb) if limb.slot != slot => fault(format!(
                                    "slot {slot:?} occupant `{limb_sim}` believes it fills \
                                     {:?}",
                                    limb.slot
                                )),
                                Some(_) => {}
                            }
                        }
                        Some(expected) => fault(format!(
                            "slot {slot:?} holds {occupant:?}, but the plan committed \
                             `{limb_sim}` onto {expected:?}"
                        )),
                        None => fault(format!(
                            "slot {slot:?} names planned limb `{limb_sim}` which never committed"
                        )),
                    }
                }
                (Some(limb_sim), None) => {
                    fault(format!(
                        "planned slot {slot:?} (limb `{limb_sim}`) is empty"
                    ));
                }
                (None, Some(&occupant)) => {
                    fault(format!(
                        "slot {slot:?} holds {occupant:?}, which the plan never described"
                    ));
                }
                (None, None) => unreachable!("slot came from the union of both maps"),
            }
        }
        // A limb entity answering to two slots is one body wearing two names —
        // invisible to the per-slot pass when each slot individually "matches".
        let mut seen: std::collections::BTreeMap<Entity, LimbSlot> =
            std::collections::BTreeMap::new();
        for (&slot, &occupant) in &committed {
            if let Some(&first) = seen.get(&occupant) {
                violations.push(RosterViolation::RigComposition {
                    host: host_sim.clone(),
                    detail: format!("{occupant:?} occupies both {first:?} and {slot:?}"),
                });
            } else {
                seen.insert(occupant, slot);
            }
        }
    }
    violations
}

/// Wire a rider onto a mount. One function writes both ends, and it writes them
/// from the SAME recipe the runtime board uses.
///
/// ⛔⛔ DO NOT SPELL THE RECIPE OUT HERE. `PoseOwnedExternally` carries real
/// movement semantics, so a hand-written `RidingOn + Mounted` makes the two roads
/// into one relation mean different things: the runtime-boarded rider has its
/// locomotion suppressed by the kernel while the authored one walks under a
/// saddle that repairs the pose afterwards. See [`ambition_mount::rider_of`].
fn wire_mount(_relation: &ActorRelation, ctx: &mut RelationWiring<'_, '_, '_>) {
    let (rider, mount) = (ctx.from_entity(), ctx.to_entity());
    ctx.from().insert(ambition_mount::rider_of(mount));
    ctx.to().insert(ambition_mount::saddle_holding(rider));
}

/// That leaves a rider pointing at a mount that does not point back, and
/// `steer_mount_from_rider` queries `With<MountSlot>`, so the mount stops obeying while every
/// rider-side assertion still passes.
fn verify_mount(
    world: &World,
    rider: Entity,
    mount: Entity,
    _relation: &ActorRelation,
) -> RelationCheck {
    let Some(riding) = world.get::<ambition_mount::RidingOn>(rider) else {
        return RelationCheck::NotInstalled;
    };
    if riding.mount != mount {
        return RelationCheck::WrongTarget {
            found: Some(riding.mount),
        };
    }
    // `Mounted` is not decoration: `steer_mount_from_rider` queries
    // `With<Mounted>`, so a rider linked without it sits on a mount that never
    // receives its intent — a pair that points at each other and does nothing.
    if world.get::<ambition_mount::Mounted>(rider).is_none() {
        return RelationCheck::MissingCapability {
            component: "Mounted",
        };
    }
    // ⛔⛔ AND THE THIRD COMPONENT, which this check did not know about while the
    // welder was not installing it — so the verification agreed with the bug. A
    // rider without `PoseOwnedExternally` still runs its own locomotion: the
    // kernel integrates it, the saddle overwrites the result, and the pair reads
    // as correct at every seam except the one where a launch is staged. See
    // [`ambition_mount::rider_of`], which is now the only place the recipe lives.
    if world
        .get::<ambition_platformer2d_core::PoseOwnedExternally>(rider)
        .is_none()
    {
        return RelationCheck::MissingCapability {
            component: "PoseOwnedExternally",
        };
    }
    // Both ends must still carry the capabilities the preflight approved them
    // on. A recipe that stripped `Mountable` leaves a link whose class nothing
    // can re-check, and `steer_mount_from_rider` reads `Mountable` to route.
    let Some(mountable) = world.get::<ambition_mount::Mountable>(mount) else {
        return RelationCheck::MissingCapability {
            component: "Mountable",
        };
    };
    match world.get::<ambition_mount::CanPilot>(rider) {
        Some(pilot) if pilot.can_pilot(&mountable.class) => {}
        Some(_) => {
            return RelationCheck::PayloadMismatch {
                field: "mount_class",
            };
        }
        None => {
            return RelationCheck::MissingCapability {
                component: "CanPilot",
            };
        }
    }
    match world
        .get::<ambition_mount::MountSlot>(mount)
        .and_then(|slot| slot.rider)
    {
        Some(back) if back == rider => RelationCheck::Installed,
        found => RelationCheck::ReverseMismatch { found },
    }
}

/// Wire a personal grudge. Re-inserting `ActorAggression` is safe: staged
/// fighters spawn `hostile()` already, so this only adds the grudge.
fn wire_grudge(_relation: &ActorRelation, ctx: &mut RelationWiring<'_, '_, '_>) {
    let to = ctx.to_entity();
    ctx.from()
        .insert(ambition_combat::components::ActorAggression {
            grudge: Some(ambition_combat::components::Grudge::Body(to)),
            ..ambition_combat::components::ActorAggression::hostile()
        });
}

/// The distinction matters because the two are separately fallible: the wiring
/// runs through deferred `Commands`, so a later command in the same flush can
/// overwrite `ActorAggression` wholesale, and the receipt records the call
/// either way. A grudge onto a stale pre-reconstruction entity also reads as
/// `WrongTarget` here — `found` names the corpse, which is what makes that case
/// diagnosable rather than merely wrong.
fn verify_grudge(
    world: &World,
    from: Entity,
    to: Entity,
    _relation: &ActorRelation,
) -> RelationCheck {
    match world.get::<ambition_combat::components::ActorAggression>(from) {
        None => RelationCheck::NotInstalled,
        Some(aggression) => match aggression.grudge.map(|grudge| grudge.body()) {
            None => RelationCheck::NotInstalled,
            Some(Some(found)) if found == to => RelationCheck::Installed,
            // A faction grudge is not the body relation this row wired.
            Some(found) => RelationCheck::WrongTarget { found },
        },
    }
}

/// A standalone registry holding the engine's own recipes.
///
/// This domain is CLOSED. `ActorConstructionParams` is a closed enum and
/// [`ActorConstruction::dispatch`] a closed match, so the actor registry contains
/// metadata only for recipes the actor domain can actually dispatch. An outside
/// capability does not add a metadata-only alias here: unreachable schema entries
/// would be dead declarations with no executable construction behind them.
///
/// A capability that owns authoritative roots owns its own [`ConstructionDomain`],
/// typed registry, and named construction lane, then contributes only its stable
/// registry dump to `ConstructionSchemaCatalog` for prepared-content fingerprinting.
/// The portal-gun lane is the first production example. Callers that need an actor
/// registry of their own (fixtures, tools, or preflight outside a live `App`) build
/// one here rather than re-listing the actor recipes and drifting from the real table.
pub fn engine_construction_registry() -> ActorConstructionRegistry {
    let mut registry = ActorConstructionRegistry::default();
    install_actor_construction_recipes(&mut registry)
        .expect("the engine's own construction recipes cannot conflict with each other");
    registry
}

/// Install the engine's actor recipes. Idempotent, so a host that composes the
/// plugin twice is not an error.
pub fn install_actor_construction_recipes(
    registry: &mut ActorConstructionRegistry,
) -> Result<(), ConstructionRegistrationError> {
    registry.try_register_recipe(
        recipe_authored_ground_item(),
        OWNER,
        "authored-room",
        SCHEMA,
    )?;
    registry.try_register_recipe(recipe_staged_actor(), OWNER, "content-staging", SCHEMA)?;
    registry.try_register_recipe(recipe_summoned_minion(), OWNER, "summon-effect", SCHEMA)?;
    registry.try_register_recipe(recipe_encounter_mob(), OWNER, "encounter-wave", SCHEMA)?;
    registry.try_register_recipe(recipe_giant_host(), OWNER, "authored-room", SCHEMA)?;
    registry.try_register_recipe(recipe_giant_hand(), OWNER, "authored-room", SCHEMA)?;
    registry.try_register_recipe(recipe_character_body(), OWNER, "character-body", SCHEMA)?;
    registry.try_register_recipe(recipe_authored_boss(), OWNER, "authored-room", SCHEMA)?;
    registry.try_register_recipe(recipe_authored_placement(), OWNER, "authored-room", SCHEMA)?;
    registry.try_register_recipe(recipe_authored_shrine(), OWNER, "authored-room", SCHEMA)?;
    registry.try_register_recipe(recipe_mechanism_lift(), OWNER, "scripted-mechanism", SCHEMA)?;
    registry.try_register_recipe(recipe_mechanism_door(), OWNER, "scripted-mechanism", SCHEMA)?;
    // Metadata only — the wiring and the checks come from
    // `ActorConstruction::dispatch_relation`, so there is nothing here for an
    // outside registration to replace or to win an insertion-order race for.
    registry.try_register_relation(relation_grudge(), OWNER, "aggression", SCHEMA)?;
    registry.try_register_relation(relation_limb(), OWNER, "limb-rig", SCHEMA)?;
    registry.try_register_relation(relation_mount(), OWNER, "mount-link", SCHEMA)?;
    Ok(())
}

// ── Relation preflight ───────────────────────────────────────────────────────

/// The mount capabilities a planned row will carry once it is constructed.
///
/// Derived from the same archetype data `attach_mount_role_from` and `spawn_boss`
/// read when they install [`ambition_mount::Mountable`] /
/// [`ambition_mount::CanPilot`], so a preflight decision here predicts the
/// world the commit will produce rather than guessing at it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlannedMountCapabilities {
    /// The class this row is rideable AS, if its archetype makes it a mount.
    pub mount_class: Option<String>,
    /// The classes this row may pilot.
    pub pilots: Vec<String>,
}

/// What a row will be able to do, mount-wise, once built.
pub fn mount_capabilities_of(
    parameters: &ActorConstructionParams,
    // The prepared cast, when the caller has one. A placement that names a
    // character takes its mount facts from the prepared definition. A placement
    // with no prepared character contributes no character-owned mount capability;
    // there is no archetype fallback. This keeps preflight on the same authority
    // the construction commit will use.
    prepared: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
) -> PlannedMountCapabilities {
    match parameters {
        // A pickup is neither rideable nor a pilot.
        ActorConstructionParams::GroundItem { .. } => PlannedMountCapabilities::default(),
        ActorConstructionParams::StagedActor(request) => match &request.kind {
            //  THE CHARACTER FIRST, exactly like the authored arm below.
            //
            //  the same call the authored road makes, so the two roads cannot
            // disagree about whether a body is rideable — which is the whole
            // point of there being one construction path.
            SpawnActorKind::Enemy { character, .. } => {
                authored_mount_capabilities(resolve_planned_character(prepared, character))
            }
            // A staged boss is planned as a character row with its facet.
            SpawnActorKind::Boss { .. } => PlannedMountCapabilities::default(),
        },
        //  a summoned minion names its body by STRING, and a boss casting a
        // spell for something nobody authored is the case
        // `every_summoned_minion_id_resolves_a_body` guards. That string names a
        // CHARACTER now — the summon road refuses anything else — so the plan
        // reads the same authority the commit will.
        ActorConstructionParams::SummonedMinion(minion) => authored_mount_capabilities(
            prepared.and_then(|cast| cast.get(minion.character_id.as_str())),
        ),
        // A wave mob is built with no mount role (`spawn_encounter_mob_into`).
        ActorConstructionParams::EncounterMob(_) => PlannedMountCapabilities::default(),
        // A giant host may be a mount when its prepared character authors that
        // capability; its hands are neither mount nor pilot.
        // A facet answers from what its row resolved (a boss pilots what its
        // behaviour profile names and is never a mount).
        ActorConstructionParams::CharacterBody { facet: Some(facet), .. } => facet.0.mount_capabilities(),
        ActorConstructionParams::GiantHost { authored, .. }
        | ActorConstructionParams::CharacterBody { authored, facet: None, .. } => authored_mount_capabilities(
            resolve_planned_character(prepared, &authored.payload.character_id),
        ),
        ActorConstructionParams::GiantHand { .. } => PlannedMountCapabilities::default(),
        // Same profile resolution as the staged boss arm above — and never a
        // mount: the boss populate function installs no `Mountable`.
        // A placement is never a mount-link end today (links name enemy/boss
        // ids); an NPC that should ride something becomes an enemy/boss row.
        ActorConstructionParams::Placement { .. } => PlannedMountCapabilities::default(),
        ActorConstructionParams::Shrine { .. }
        | ActorConstructionParams::MechanismLift { .. }
        | ActorConstructionParams::MechanismDoor { .. } => PlannedMountCapabilities::default(),
    }
}

/// Refuse a room a row's facet cannot stand in (a boss whose encounter script
/// names a prop the room does not author), while the outgoing room is whole.
pub fn preflight_facets(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    requests: &[ActorConstructionRequest],
) -> Result<(), ActorConstructionError> {
    for request in requests {
        if let ActorConstructionParams::CharacterBody { facet: Some(facet), .. } = &request.parameters {
            facet.0.preflight(room, &request.sim_id)?;
        }
    }
    Ok(())
}

/// What a placement can ride and be ridden as — the CHARACTER's answer, and
/// as of AC6 there is no other one.
///
/// A body that states no mount rides nothing, which is what a body that says nothing has always
/// meant.
fn authored_mount_capabilities(
    character: Option<&ambition_characters::prepared::PreparedCharacterDefinition>,
) -> PlannedMountCapabilities {
    character
        .and_then(|definition| definition.mount.as_ref())
        .map_or_else(PlannedMountCapabilities::default, |mount| {
            PlannedMountCapabilities {
                mount_class: mount.class.clone(),
                pilots: mount.pilotable_classes.clone(),
            }
        })
}

/// Which construction family a row is, for diagnostics and family-legality rules.
fn family_of(parameters: &ActorConstructionParams) -> &'static str {
    match parameters {
        ActorConstructionParams::GroundItem { .. } => "ground-item",
        ActorConstructionParams::StagedActor(_) => "staged-actor",
        ActorConstructionParams::SummonedMinion(_) => "summoned-minion",
        ActorConstructionParams::EncounterMob(_) => "encounter-mob",
        ActorConstructionParams::GiantHost { .. } => "giant-host",
        ActorConstructionParams::GiantHand { .. } => "giant-hand",
        ActorConstructionParams::CharacterBody { facet: Some(facet), .. } => facet.0.family(),
        ActorConstructionParams::CharacterBody { facet: None, .. } => "character-body",
        ActorConstructionParams::Placement { .. } => "placement",
        ActorConstructionParams::Shrine { .. } => "shrine",
        ActorConstructionParams::MechanismLift { .. } => "mechanism-lift",
        ActorConstructionParams::MechanismDoor { .. } => "mechanism-door",
    }
}

/// Which planned rows build their body FROM a character, and what each one
/// names.
///
/// `None` means the family builds no character body — a shrine, a ground item,
/// a gravity zone — or builds it from another authority entirely (a boss from
/// its role row; a placement lowers through the NPC road, which still has
/// a catalog-bodied fallback of its own).
/// The character each planned row builds its body from, when the row builds one.
///
/// The struct's last field is the return value.
fn planned_body_character(parameters: &ActorConstructionParams) -> Option<&str> {
    match parameters {
        ActorConstructionParams::CharacterBody { authored, .. }
        | ActorConstructionParams::GiantHost { authored, .. }
        | ActorConstructionParams::GiantHand { authored, .. } => {
            Some(authored.payload.character_id.as_str())
        }
        ActorConstructionParams::StagedActor(request) => match &request.kind {
            ambition_platformer2d_actor_spawn::SpawnActorKind::Enemy { character, .. } => Some(character.as_str()),
            // A staged boss builds from its resolution, like an authored one.
            ambition_platformer2d_actor_spawn::SpawnActorKind::Boss { .. } => None,
        },
        ActorConstructionParams::SummonedMinion(minion) => Some(minion.character_id.as_str()),
        ActorConstructionParams::EncounterMob(mob) => mob.character.as_deref(),
        ActorConstructionParams::Placement { .. }
        | ActorConstructionParams::GroundItem { .. }
        | ActorConstructionParams::Shrine { .. }
        | ActorConstructionParams::MechanismLift { .. }
        | ActorConstructionParams::MechanismDoor { .. } => None,
    }
}

/// The character a planned PERSON names: a placement that is an NPC with a
/// `character_id`. `None` for every other row, and for an NPC that names
/// nobody (nothing authored its repertoire, so it has none).
///
/// A person is not in [`planned_body_character`] because its road has a
/// fallback that an enemy's does not: its body comes from its catalog row,
/// so a character that the catalog has and the cast does not still builds
/// (with a borrowed kit). See [`preflight_planned_bodies`] for the one case
/// that has no fallback.
fn planned_person_character(parameters: &ActorConstructionParams) -> Option<&str> {
    use ambition_entity_catalog::placements::{InteractionKindSpec, PlacementSchema};
    let ActorConstructionParams::Placement { record, .. } = parameters else {
        return None;
    };
    let PlacementSchema::Interactable(spec) = &record.schema else {
        return None;
    };
    match &spec.kind {
        InteractionKindSpec::Npc { character_id, .. } => character_id.as_deref(),
        _ => None,
    }
}

/// One planned row's claim on a character, as the preflight needs to read it.
/// Prove every planned body can actually be built, before anything is
/// mutated.
///
///  THIS IS THE HALF AC6 LEFT LATE. Deleting the enemy-archetype ontology made an
/// unresolvable character honest — there is no generic `combatant` left to settle for — but the
/// refusal it became lives inside `spawn_enemy_with_faction_into`, which runs as a construction
/// RECIPE.
///
/// The construction contract says the opposite in [`ConstructionDomain::dispatch`]'s
/// own words — *"nothing here can fail: every lookup that could miss resolved in
/// the request builder"*. This is that resolution, performed against the SAME
/// registry the recipes will read (`construction.prepared` is what becomes
/// `ActorConstructionServices::context.prepared`), so passing here means the
/// execution-time lookup cannot miss.
///
///  it does not restore a fallback and must not grow into one. The three
/// refusals below are the three ways a body cannot be built; each names the
/// placement and the character so the diagnostic is actionable, and the world is
/// whole when it is reported.
///
/// an absent registry is an EMPTY cast, not an exemption. `prepared: None` becomes a default
/// (empty) `PreparedCharacterRegistry` in the frozen services, so a composition that publishes no
/// cast cannot build a character body either.
///
/// ⛔ A PERSON IS REFUSED HERE TOO, IN ITS ONE CASE WITH NO FALLBACK. The NPC
/// road builds the body from the catalog row and borrows a kit when the cast
/// does not have the character, and it only warns when the composition
/// published no cast at all. A character in NEITHER the cast nor `catalog`,
/// with a cast published, was a panic in the recipe
/// (`report_unprepared_character`): the plan prepared, and the room stopped
/// the game when it was built. A world reload of an `NpcSpawn` with a wrong
/// `character_id` did that (measured 2026-10-04). It is the same refusal as
/// the enemy's now, made while the world is whole.
pub fn preflight_planned_bodies(
    requests: &[ActorConstructionRequest],
    prepared: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    catalog: &ambition_characters::actor::character_catalog::CharacterCatalog,
) -> Result<(), ActorConstructionError> {
    for request in requests {
        if let Some(character) = planned_person_character(&request.parameters) {
            // The three terms are the recipe's own: the cast does not have the
            // character, a cast is published, and no catalog row can give it
            // a body.
            let in_the_cast = prepared.is_some_and(|cast| cast.get(character).is_some());
            let a_cast_is_published = prepared.is_some_and(|cast| !cast.is_empty());
            if !in_the_cast && a_cast_is_published && catalog.display_name(character).is_none() {
                return Err(ActorConstructionError::BodyCharacterNotRegistered {
                    sim_id: request.sim_id.clone(),
                    character: character.to_string(),
                });
            }
            continue;
        }
        let Some(character) = planned_body_character(&request.parameters) else {
            continue;
        };
        let Some(definition) = prepared.and_then(|cast| cast.get(character)) else {
            return Err(ActorConstructionError::BodyCharacterNotRegistered {
                sim_id: request.sim_id.clone(),
                character: character.to_string(),
            });
        };
        // A facet states the body its role builds (a boss's role blueprint),
        // so only a facet-less row needs the character's own.
        let faceted = matches!(request.parameters, ActorConstructionParams::CharacterBody { facet: Some(_), .. });
        if let (false, Err(missing)) = (faceted, definition.body_blueprint()) {
            return Err(ActorConstructionError::BodyCharacterIsIncomplete {
                sim_id: request.sim_id.clone(),
                character: character.to_string(),
                missing: missing.to_string(),
            });
        }
        // The summon constructor's own refusal, asked of the same character
        // (`spawn_runtime_minion_into`). Asked there it ran after the root had
        // its `SimId` and the counter had advanced, so the batch reported a
        // birth with no body.
        if matches!(
            request.parameters,
            ActorConstructionParams::SummonedMinion(_) | ActorConstructionParams::EncounterMob(_)
        ) && ambition_platformer2d_actor_spawn::is_limbed_host(Some(definition))
        {
            return Err(ActorConstructionError::SummonedLimbedHost {
                sim_id: request.sim_id.clone(),
                character: character.to_string(),
            });
        }
    }
    Ok(())
}

/// Validate actor-domain relation semantics before spawning any entity.
///
/// Reject conflicting limb slots/hosts, conflicting riders/mounts, self-mounts,
/// invalid endpoint families, and incompatible pilot/mount classes.
pub fn preflight_actor_relations(
    requests: &[ActorConstructionRequest],
    // See [`mount_capabilities_of`].
    prepared: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
) -> Result<(), ActorConstructionError> {
    use std::collections::BTreeMap;

    let family: BTreeMap<&SimId, &ActorConstructionParams> = requests
        .iter()
        .map(|request| (&request.sim_id, &request.parameters))
        .collect();

    // Ordered accumulators: a diagnostic that names "the two limbs in this slot"
    // must name them in the same order every run.
    let mut hosts_of_limb: BTreeMap<&SimId, Vec<SimId>> = BTreeMap::new();
    let mut limbs_in_slot: BTreeMap<(&SimId, LimbSlot), Vec<SimId>> = BTreeMap::new();
    let mut mounts_of_rider: BTreeMap<&SimId, Vec<SimId>> = BTreeMap::new();
    let mut riders_of_mount: BTreeMap<&SimId, Vec<SimId>> = BTreeMap::new();

    for request in requests {
        for declared in &request.relations {
            match &declared.relation {
                ActorRelation::Grudge => {}
                ActorRelation::Limb { slot, .. } => {
                    hosts_of_limb
                        .entry(&request.sim_id)
                        .or_default()
                        .push(declared.to.clone());
                    limbs_in_slot
                        .entry((&declared.to, *slot))
                        .or_default()
                        .push(request.sim_id.clone());
                }
                ActorRelation::Mount => {
                    if request.sim_id == declared.to {
                        return Err(ActorConstructionError::SelfMount {
                            rider: request.sim_id.clone(),
                        });
                    }
                    mounts_of_rider
                        .entry(&request.sim_id)
                        .or_default()
                        .push(declared.to.clone());
                    riders_of_mount
                        .entry(&declared.to)
                        .or_default()
                        .push(request.sim_id.clone());
                }
            }
        }
    }

    for (limb, hosts) in &hosts_of_limb {
        if hosts.len() > 1 {
            return Err(ActorConstructionError::LimbHasTwoHosts {
                limb: (*limb).clone(),
                hosts: hosts.clone(),
            });
        }
    }
    for ((host, slot), limbs) in &limbs_in_slot {
        if limbs.len() > 1 {
            return Err(ActorConstructionError::LimbSlotTaken {
                host: (*host).clone(),
                slot: limb_slot_key(*slot),
                limbs: limbs.clone(),
            });
        }
    }
    for (rider, mounts) in &mounts_of_rider {
        if mounts.len() > 1 {
            return Err(ActorConstructionError::RiderOnTwoMounts {
                rider: (*rider).clone(),
                mounts: mounts.clone(),
            });
        }
    }
    for (mount, riders) in &riders_of_mount {
        if riders.len() > 1 {
            return Err(ActorConstructionError::MountHasTwoRiders {
                mount: (*mount).clone(),
                riders: riders.clone(),
            });
        }
    }

    // Family legality and pilot/mount compatibility.
    for (rider, mounts) in &mounts_of_rider {
        let Some(mount) = mounts.first() else {
            continue;
        };
        let rider_params = family.get(*rider).copied();
        let mount_params = family.get(mount).copied();
        let (Some(rider_params), Some(mount_params)) = (rider_params, mount_params) else {
            continue;
        };
        let rider_caps = mount_capabilities_of(rider_params, prepared);
        let mount_caps = mount_capabilities_of(mount_params, prepared);
        let Some(mount_class) = mount_caps.mount_class.clone() else {
            return Err(ActorConstructionError::WrongFamilyForRelation {
                sim_id: mount.clone(),
                relation: RELATION_MOUNT,
                end: "mount",
                family: family_of(mount_params),
            });
        };
        if rider_caps.pilots.is_empty() {
            return Err(ActorConstructionError::WrongFamilyForRelation {
                sim_id: (*rider).clone(),
                relation: RELATION_MOUNT,
                end: "rider",
                family: family_of(rider_params),
            });
        }
        if !rider_caps.pilots.contains(&mount_class) {
            return Err(ActorConstructionError::IncompatibleMountClass {
                rider: (*rider).clone(),
                mount: mount.clone(),
                mount_class,
                rider_classes: rider_caps.pilots.clone(),
            });
        }
    }

    Ok(())
}

// ── Request builders ─────────────────────────────────────────────────────────

/// Build this record somewhere other than where it says.
///
/// The world remembers that the occurrence this record minted was carried
/// across the room and put down; rebuilding the room owes it back at the
/// position it was left, with the record's own identity. Only the position
/// moves: the recipe, the identity and the provenance are the record's, which
/// is what makes the result the SAME occurrence rather than a copy.
///
///  answers FALSE for a family that has no position of its own, rather
/// than guessing one or silently ignoring the request. A `Placed` row can only
/// be written by a producer that read a position off a live occurrence, so a
/// false here means the ledger and the plan disagree about what kind of thing an
/// identity names — worth a caller's warning, never a silent authoring at the
/// wrong coordinates.
///
///  a free function because `ActorConstructionRequest` is an alias for a
/// generic in another crate, so it cannot carry inherent methods here.
pub fn relocate_request(
    request: &mut ActorConstructionRequest,
    at: ambition_platformer2d_core::Vec2,
) -> bool {
    match &mut request.parameters {
        ActorConstructionParams::GroundItem { spec, .. } => {
            spec.pos = at;
            // It was picked and put down, so it grows on no stem now.
            spec.hang_seconds = None;
            true
        }
        // A body's `at` is its FEET (`body_whereabouts`): a placement body
        // stands on the bottom of its footprint, so the footprint moves with
        // its bottom centre on `at`, whatever size the character is built at.
        ActorConstructionParams::Placement { record, .. } => {
            use ambition_platformer2d_core::AabbExt as _;
            let half = record.aabb.half_size();
            record.aabb = ambition_platformer2d_core::Aabb::new(
                ambition_platformer2d_core::Vec2::new(at.x, at.y - half.y),
                half,
            );
            true
        }
        _ => false,
    }
}

/// Make `request` build its occurrence spent (`OccurrenceDisposition::Spent`).
/// Returns whether the family has a spent state.
///
/// ⭐ THE REMEMBERED STATE LOWERS THROUGH THE AUTHORED ONE (Q105). An opened
/// chest is built from a record that says `opened`, exactly as a chest
/// authored open is, so one lowering inserts the `Opened` marker for both.
pub fn spend_request(request: &mut ActorConstructionRequest) -> bool {
    match &mut request.parameters {
        ActorConstructionParams::Placement { record, .. } => match &mut record.schema {
            ambition_entity_catalog::placements::PlacementSchema::Chest(chest) => {
                chest.opened = true;
                true
            }
            // A breakable the save remembers broken (`HazardRespawn::Persistent`)
            // is built broken, as one authored broken is.
            ambition_entity_catalog::placements::PlacementSchema::Breakable(breakable) => {
                breakable.state = ambition_entity_catalog::placements::BreakableStateSpec::Broken;
                breakable.health_current = 0;
                true
            }
            _ => false,
        },
        _ => false,
    }
}

/// Return authored requests that may need reconstruction outside their source room.
///
/// A family belongs here only if occurrence state can record a placed position
/// and [`relocate_request`] can rebuild that request there. The exhaustive
/// `RoomSpec` destructure forces new authored families to be classified.
pub fn reinstatable_authored_requests(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    held_items: &ambition_characters::held_items::HeldItemCatalog,
) -> Result<Vec<ActorConstructionRequest>, ActorConstructionError> {
    // Exhaustive so every new authored family must be classified as
    // reinstatable or fixed to its source room.
    let ambition_platformer2d_world::rooms::RoomSpec {
        // ── the family this function offers ──────────────────────────────
        ground_items: _,

        // Potentially portable families with no `Placed` producer/rebuilder.
        // A placement body (a persistent character, `body_whereabouts`) has
        // both, but its request needs the room's lowering plan, so the room
        // build reinstates it (`RoomFeatureConstructionPlan::prepare`), not
        // this RoomSpec-only list.
        enemy_spawns: _,
        boss_spawns: _,
        placements: _,

        // Fixed room geometry, presentation, graph, and trigger content.
        id: _,
        world: _,
        loading_zones: _,
        metadata: _,
        camera_zones: _,
        look_zones: _,
        paint: _,
        object_scripts: _,
        kinematic_paths: _,
        moving_platforms: _,
        props: _,
        scenery: _,
        structures: _,
        shrines: _,
        gravity_zones: _,
        cabins: _,
        debug_labels: _,
        lights: _,
        sounds: _,
        mount_links: _,
        encounter_triggers: _,
        lock_walls: _,
        switch_commands: _,
        cutscene_triggers: _,
    } = room;

    authored_ground_item_requests(room, held_items)
}

/// Find the authored construction request that minted an occurrence: in the
/// room at `origin`, its noted origin, resolved by address.
///
/// This supports checkpoint reconstruction for occurrences not resident in a
/// room. It shares [`reinstatable_authored_requests`] with room reconstruction,
/// skips rooms whose authored records cannot resolve, and returns `None` when
/// the source record no longer exists.
pub fn authored_occurrence_request(
    world: &ambition_platformer2d_world::rooms::RoomSet,
    origin: Option<&str>,
    occurrence: &SimId,
    held_items: &ambition_characters::held_items::HeldItemCatalog,
) -> Option<ActorConstructionRequest> {
    let home = origin.and_then(|origin| world.resolve(origin).ok());
    // TODO(compat-remove): an occurrence with no noted origin (a current-version
    // save written before origins were noted) is searched for in the authored
    // catalog. Delete with the 2027 saved-content compatibility decision.
    let catalog = world.rooms().iter().filter(|_| origin.is_none());
    for room in home.iter().map(|home| home.spec()).chain(catalog) {
        let candidates = match reinstatable_authored_requests(room, held_items) {
            Ok(candidates) => candidates,
            Err(error) => {
                bevy::log::warn!(
                    target: "ambition_platformer2d::construction",
                    "room `{}` cannot yield its reinstatable records while looking for \
                     `{occurrence:?}`, so it is skipped: {error}",
                    room.id,
                );
                continue;
            }
        };
        if let Some(request) = candidates
            .into_iter()
            .find(|request| &request.sim_id == occurrence)
        {
            return Some(request);
        }
    }
    None
}

/// Turn a room's authored ground items into construction requests, resolving
/// each held item while nothing has been mutated.
pub fn authored_ground_item_requests(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    held_items: &ambition_characters::held_items::HeldItemCatalog,
) -> Result<Vec<ActorConstructionRequest>, ActorConstructionError> {
    // Built once for the room, and only when it has ground items at all: this is
    // the registry the refusal below is measured against, and the list it names
    // when the reference misses.
    let registry = (!room.ground_items.is_empty()).then(|| {
        ambition_platformer2d_shared_tangle::binding::Resolver::<
                ambition_characters::brain::HeldItemId,
            >::new(held_items.ids().map(str::to_owned))
    });
    room.ground_items
        .iter()
        .map(|spec| {
            let held =
                held_items.get(&spec.held_item).cloned().ok_or_else(|| {
                    let unresolved = registry
                        .as_ref()
                        .expect("a room with ground items built the registry")
                        .explain(&spec.held_item, format!("ground item `{}`", spec.id));
                    ActorConstructionError::UnknownHeldItem(Box::new(unresolved))
                })?;
            Ok(ActorConstructionRequest {
                sim_id: SimId::placement(&spec.id),
                origin: SpawnOrigin::Authored {
                    source: room.id.clone(),
                    instance: spec.id.clone(),
                },
                parameters: ActorConstructionParams::GroundItem {
                    spec: spec.clone(),
                    held,
                },
                relations: Vec::new(),
            })
        })
        .collect()
}

/// Turn the room's content-staged actors into construction requests. A
/// `grudge_against` becomes a declared relation, so an id naming nobody fails
/// the plan instead of being dropped.
pub fn staged_actor_requests(
    room_id: &str,
    provider: &str,
    requests: &[SpawnActorRequest],
    // The prepared cast, when the caller has one. Planning asks the
    // CHARACTER whether a placement is a limbed host before it asks the roster
    // — see `ambition_platformer2d_actor_spawn::is_limbed_host`, which the two
    // call sites below already name. `None` is the host that has no cast
    // prepared, and it plans exactly as it did before.
    prepared: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    // The planner of the role rows frozen for the generation being planned
    // (the boss domain's): a staged boss is resolved by it here, and its row
    // carries the result. `None` is a composition without the domain, where
    // a staged boss is refused.
    roles: Option<&dyn RoleRowPlanner>,
) -> Result<Vec<ActorConstructionRequest>, ActorConstructionError> {
    let mut rows = Vec::new();
    for request in requests {
        let host_sim = SimId::placement(&request.id);
        let grudges: Vec<_> = request
            .grudge_against
            .iter()
            .map(
                |foe| ambition_platformer2d_shared_tangle::construction::RelationRequest {
                    to: SimId::placement(foe),
                    relation: ActorRelation::Grudge,
                },
            )
            .collect();
        // A staged limbed enemy lowers to the SAME host + two hand rows
        // an authored giant does, through the one shared cluster helper — so a
        // giant is never a handless host regardless of which origin staged it.
        // (The pre-`e164f22` staged path routed every enemy through
        // `spawn_enemy_with_faction_into`, which no longer spawns hands, so a
        // staged giant lost its rig entirely.)
        if let SpawnActorKind::Enemy { brain, character } = &request.kind {
            //  the CHARACTER decides, and it is the only thing that does.
            // This also asked the roster, whose lookup could not fail — so an
            // unresolvable key answered the `combatant` row, which is not a
            // limbed host, so the two agreed by luck rather than by design.
            if let Some(limbs) = ambition_platformer2d_actor_spawn::limbs_of(resolve_planned_character(prepared, character)) {
                let aabb = ambition_platformer2d_core::Aabb::new(request.pos, request.half_size);
                // Invisible while an archetype row could answer for the brain key; a refusal the
                // moment they went (AC6).
                let host_payload = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
                    brain.clone(),
                    character.clone(),
                );
                let host_authored = ambition_platformer2d_world::rooms::Authored::new(
                    request.id.clone(),
                    request.name.clone(),
                    aabb,
                    host_payload,
                );
                let hands = ambition_platformer2d_actor_spawn::giant_hand_plans(&request.id, aabb, limbs);
                let room = room_id.to_string();
                let provider_owned = provider.to_string();
                let host_origin = SpawnOrigin::ProviderStaged {
                    provider: provider_owned.clone(),
                    room: room.clone(),
                    instance: request.id.clone(),
                };
                let mut cluster = giant_cluster_rows(
                    host_sim,
                    host_authored,
                    request.faction,
                    // Staged enemies carry no room-authored kinematic paths, the
                    // same as the pre-migration staged spawn (it passed `&[]`).
                    Vec::new(),
                    hands,
                    // A staged giant has no seated rider.
                    None,
                    host_origin,
                    move |hand| SpawnOrigin::ProviderStaged {
                        provider: provider_owned.clone(),
                        room: room.clone(),
                        instance: hand.feature_id.clone(),
                    },
                );
                // The host keeps any declared grudge; the hands never carry one.
                if let Some(host) = cluster.first_mut() {
                    host.relations.extend(grudges);
                }
                rows.append(&mut cluster);
                continue;
            }
        }
        rows.push(ActorConstructionRequest {
            sim_id: host_sim,
            origin: SpawnOrigin::ProviderStaged {
                provider: provider.to_string(),
                room: room_id.to_string(),
                instance: request.id.clone(),
            },
            parameters: match &request.kind {
                SpawnActorKind::Boss { .. } => roles
                    .and_then(|roles| roles.staged_row(request))
                    .ok_or_else(|| ActorConstructionError::BossWithoutBossDomain { sim_id: SimId::placement(&request.id) })?,
                SpawnActorKind::Enemy { .. } => ActorConstructionParams::StagedActor(request.clone()),
            },
            relations: grudges,
        });
    }
    Ok(rows)
}

/// Turn EVERY authored enemy and boss into construction rows — the Phase-4
/// family migration for the two actor families.
///
/// An ordinary enemy is one [`ActorConstructionParams::CharacterBody`] row; a limbed host
/// (a character with hands) expands to one host row plus two hand rows joined by `ambition.limb` relations; a
/// boss is one [`ActorConstructionParams::CharacterBody`] row carrying the boss domain's facet, planned by that domain. Each row is built by the SAME
/// populate function the deleted family loop called, so being planned changes who allocates the
/// root, stamps identity/provenance/ownership, and wires/verifies relations — not what the actor
/// is.
pub fn authored_actor_requests(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    paths: &[(String, ambition_platformer2d_core::KinematicPath)],
    // See [`staged_actor_requests`].
    prepared: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    // The role planner (see [`staged_actor_requests`]).
    roles: Option<&dyn RoleRowPlanner>,
) -> Result<Vec<ActorConstructionRequest>, ActorConstructionError> {
    let mut requests = Vec::new();
    for enemy in &room.enemy_spawns {
        let enemy = &placed_as_it_starts(room, enemy, prepared);
        // See the twin in `staged_actor_requests`: a character states its limbs,
        // and nothing else does.
        if let Some(limbs) = ambition_platformer2d_actor_spawn::limbs_of(resolve_planned_character(prepared, &enemy.payload.character_id)) {
            let giant_sim = SimId::placement(&enemy.id);
            let hands = ambition_platformer2d_actor_spawn::giant_hand_plans(&enemy.id, enemy.aabb, limbs);
            let source = room.id.clone();
            let hand_source = source.clone();
            requests.append(&mut giant_cluster_rows(
                giant_sim,
                enemy.clone(),
                ambition_characters::actor::ActorFaction::Enemy,
                // The host receives the SAME frozen room paths an ordinary
                // authored enemy does; the pre-`e164f22` migration dropped
                // them with `paths: Vec::new()`.
                paths.to_vec(),
                hands,
                conducting_rider(
                    room,
                    &enemy.id,
                    resolve_planned_character(prepared, &enemy.payload.character_id),
                ),
                SpawnOrigin::Authored {
                    source: source.clone(),
                    instance: enemy.id.clone(),
                },
                move |hand| SpawnOrigin::Authored {
                    source: hand_source.clone(),
                    instance: hand.feature_id.clone(),
                },
            ));
        } else {
            requests.push(ActorConstructionRequest {
                sim_id: SimId::placement(&enemy.id),
                origin: SpawnOrigin::Authored {
                    source: room.id.clone(),
                    instance: enemy.id.clone(),
                },
                parameters: ActorConstructionParams::CharacterBody {
                    faction: ambition_characters::actor::ActorFaction::Enemy,
                    authored: enemy.clone(),
                    paths: paths.to_vec(),
                    facet: None,
                },
                relations: Vec::new(),
            });
        }
    }
    // The room's bosses are the boss domain's rows: its planner resolves
    // each from the catalog frozen for this generation.
    if let Some(boss) = room.boss_spawns.first() {
        let roles = roles.ok_or_else(|| ActorConstructionError::BossWithoutBossDomain { sim_id: SimId::placement(&boss.id) })?;
        requests.extend(roles.authored_rows(room, prepared));
    }
    Ok(requests)
}

/// `enemy` as it starts in `room`: on the ground under its placement, when its
/// placement and its character say so
/// ([`ambition_platformer2d_world::rooms::SpawnGrounding`]).
///
/// A body is built with its feet on the bottom of its placement box, so the
/// box is moved and the body follows. A body that starts above its floor
/// falls when the room starts, and plays a landing sound (Jon, 2026-10-08:
/// a room started with a burst of them).
///
/// The placement is kept where it is authored when:
///
/// - the room has no answer ([`RoomSpec::settled_on_ground`] is `None`);
/// - the body is a rider (`RoomSpec::mount_links`): it starts on its mount.
///
/// The search uses the placement box. A body that is wider than its box can
/// reach a surface that the box does not.
///
/// [`RoomSpec::settled_on_ground`]: ambition_platformer2d_world::rooms::RoomSpec::settled_on_ground
/// [`RoomSpec`]: ambition_platformer2d_world::rooms::RoomSpec
fn placed_as_it_starts(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    enemy: &ambition_platformer2d_world::rooms::Authored<
        ambition_platformer2d_world::rooms::EnemySpawnSpec,
    >,
    prepared: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
) -> ambition_platformer2d_world::rooms::Authored<ambition_platformer2d_world::rooms::EnemySpawnSpec>
{
    // The same read that gives the body its gravity (`ActorClusterSeed`): a
    // character that does not state that it flies falls.
    let flies = resolve_planned_character(prepared, &enemy.payload.character_id)
        .and_then(|character| character.locomotion)
        .and_then(|locomotion| locomotion.baseline_free_flight)
        .unwrap_or(false);
    let rides = room.mount_links.iter().any(|(rider, _)| *rider == enemy.id);
    let mut placed = enemy.clone();
    if enemy.payload.grounding.puts_on_ground(flies) && !rides {
        if let Some(settled) = room.settled_on_ground(enemy.aabb) {
            placed.aabb = settled;
        }
    }
    placed
}

/// The shared lowering for a limbed host (a character that states
/// `CharacterHands`): one `GiantHost` row plus two `GiantHand` rows, each built
/// from the hands' character and joined to the host by an `ambition.limb`
/// relation. Both the authored-enemy
/// origin ([`authored_giant_requests`]) and the provider-staged origin
/// ([`staged_actor_requests`]) lower through this ONE function, so a giant is the
/// same three-row cluster regardless of where it entered — the property that
/// makes "every plan origin builds a giant the same way" true rather than
/// aspirational. Origins that do not go through the planner at all (summon,
/// encounter, runtime minion, boss) refuse a limbed host during preparation
/// rather than producing a handless one.
#[allow(clippy::too_many_arguments)]
fn giant_cluster_rows(
    host_sim: SimId,
    host_authored: ambition_platformer2d_world::rooms::Authored<
        ambition_platformer2d_world::rooms::EnemySpawnSpec,
    >,
    faction: ambition_characters::actor::ActorFaction,
    paths: Vec<(String, ambition_platformer2d_core::KinematicPath)>,
    hands: Vec<ambition_platformer2d_actor_spawn::GiantHandPlan>,
    conductor: Option<ambition_characters::actor::ActorFaction>,
    host_origin: SpawnOrigin,
    hand_origin: impl FnMut(&ambition_platformer2d_actor_spawn::GiantHandPlan) -> SpawnOrigin,
) -> Vec<ActorConstructionRequest> {
    let name = host_authored.name.clone();
    let mut rows = vec![ActorConstructionRequest {
        sim_id: host_sim.clone(),
        origin: host_origin,
        parameters: ActorConstructionParams::GiantHost {
            authored: host_authored,
            faction,
            paths,
            conducted: conductor.is_some(),
            reserved_descendants: hands.iter().map(|hand| hand.ordinal + 1).max().unwrap_or(0),
        },
        relations: Vec::new(),
    }];
    rows.extend(giant_hand_rows(&host_sim, &name, hands, faction, conductor, hand_origin));
    rows
}

pub fn giant_hand_rows<'a>(
    host: &'a SimId,
    name: &str,
    hands: Vec<ambition_platformer2d_actor_spawn::GiantHandPlan>,
    faction: ambition_characters::actor::ActorFaction,
    conductor: Option<ambition_characters::actor::ActorFaction>,
    mut origin: impl FnMut(&ambition_platformer2d_actor_spawn::GiantHandPlan) -> SpawnOrigin + 'a,
) -> impl Iterator<Item = ActorConstructionRequest> + 'a {
    let hand_label = format!("{name} Hand");
    hands.into_iter().map(move |hand| {
        ActorConstructionRequest {
            sim_id: SimId::spawned(host, hand.ordinal),
            origin: origin(&hand),
            parameters: ActorConstructionParams::GiantHand {
                faction,
                authored: {
                    let mut authored: ambition_platformer2d_world::rooms::Authored<
                        ambition_platformer2d_world::rooms::EnemySpawnSpec,
                    > = ambition_platformer2d_world::rooms::Authored::new(
                        hand.feature_id.clone(),
                        hand_label.clone(),
                        hand.aabb,
                        ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
                            // A limb has no brain of its own: its host routes it.
                            ambition_entity_catalog::placements::CharacterBrain::Passive,
                            // The character the host's `CharacterHands` names.
                            hand.character.as_str(),
                        ),
                    );
                    // A limb is not a combatant: the rider's routed strikes are what hurt, and the
                    // hand itself must never be targeted.
                    authored.payload.disposition =
                        Some(ambition_entity_catalog::placements::SpawnDisposition::Peaceful);
                    authored
                },
                conductor,
            },
            relations: vec![
                ambition_platformer2d_shared_tangle::construction::RelationRequest {
                    to: host.clone(),
                    relation: ActorRelation::Limb {
                        slot: hand.slot,
                        home_offset: hand.home_offset,
                    },
                },
            ],
        }
    })
}

/// The authored ids this room constructs as limbed hosts, so the
/// family loop that still builds ordinary enemies can skip them — a giant is a
/// plan row now, and building it on the loop too would duplicate it.
/// The prepared definition a placement names, if it names one the cast knows.
fn resolve_planned_character<'a>(
    prepared: Option<&'a ambition_characters::prepared::PreparedCharacterRegistry>,
    character: &ambition_entity_catalog::CharacterId,
) -> Option<&'a ambition_characters::prepared::PreparedCharacterDefinition> {
    prepared.and_then(|cast| cast.get(character.as_str()))
}

/// The side of the body that conducts limbed host `host_id`, when the host's
/// character says it is conducted (`CharacterMount::rider_conducts`): the
/// boss that fights beside it (`BossSpawnSpec::fights_beside`), else the rider the
/// room seats on it (its mount links). Both are authored, so this is known
/// before anything is built.
fn conducting_rider(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    host_id: &str,
    host: Option<&ambition_characters::prepared::PreparedCharacterDefinition>,
) -> Option<ambition_characters::actor::ActorFaction> {
    host?.mount.as_ref().filter(|mount| mount.rider_conducts)?;
    if room.partner_boss_of(host_id).is_some() {
        return Some(ambition_characters::actor::ActorFaction::Boss);
    }
    let (rider, _) = room.mount_links.iter().find(|(_, mount)| mount == host_id)?;
    if room.boss_spawns.iter().any(|boss| &boss.id == rider) {
        Some(ambition_characters::actor::ActorFaction::Boss)
    } else {
        room.enemy_spawns
            .iter()
            .any(|enemy| &enemy.id == rider)
            .then_some(ambition_characters::actor::ActorFaction::Enemy)
    }
}

/// A resident can settle before a room opens. A live entrance starts at
/// the authored position so that gravity can act during the scene.
#[derive(Clone, Copy)]
pub enum PlacementStart<'a> {
    Resident(Option<&'a ambition_characters::prepared::PreparedCharacterRegistry>),
    Entrance,
}

/// Build the rows for the placements that the registry selected.
pub fn placement_requests(
    placements: &ambition_platformer2d_world::placements::PlacementLoweringPlan<
        crate::placements::ActorPlacementContext,
    >,
    // The room that the records are placed in.
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    paths: &[(String, ambition_platformer2d_core::KinematicPath)],
    start: PlacementStart<'_>,
) -> Vec<ActorConstructionRequest> {
    use ambition_entity_catalog::placements::{InteractionKindSpec, PlacementSchema};
    let room_id = room.id.as_str();
    let mut requests = Vec::new();
    for (record, lower) in placements.planned() {
        let mut record = record.clone();
        if let PlacementSchema::Interactable(spec) = &record.schema {
            let spawns = match &spec.kind {
                InteractionKindSpec::Npc { character_id, .. } => {
                    if let PlacementStart::Resident(prepared) = start {
                        let flies = character_id
                            .as_deref()
                            .and_then(|id| prepared.and_then(|cast| cast.get(id)))
                            .and_then(|character| character.locomotion)
                            .and_then(|locomotion| locomotion.baseline_free_flight)
                            .unwrap_or(false);
                        // A rider stands on its platform, not on the ground below.
                        let rides = record.starts.rides.is_some();
                        if !rides && ambition_platformer2d_world::rooms::SpawnGrounding::Auto.puts_on_ground(flies) {
                            if let Some(settled) = room.settled_on_ground(record.aabb) {
                                record.aabb = settled;
                            }
                        }
                    }
                    true
                }
                InteractionKindSpec::Talk { .. } => true,
                InteractionKindSpec::Custom(payload) => {
                    ambition_platformer2d_interaction::switches::SwitchActivation::parse_custom(payload).is_some()
                }
                InteractionKindSpec::Door { .. }
                | InteractionKindSpec::Chest
                | InteractionKindSpec::Pickup
                | InteractionKindSpec::Breakable => false,
            };
            if !spawns {
                continue;
            }
        }
        requests.push(ActorConstructionRequest {
            sim_id: SimId::placement(record.id.as_str()),
            origin: SpawnOrigin::Authored {
                source: room_id.to_string(),
                instance: record.id.as_str().to_string(),
            },
            parameters: ActorConstructionParams::Placement {
                record,
                paths: paths.to_vec(),
                lower,
            },
            relations: Vec::new(),
        });
    }
    requests
}

/// Their specs always carried stable authored ids; the entities now wear them. Capability-owned
/// families compose their own typed construction lanes beside this actor lane.
pub fn authored_static_requests(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
) -> Vec<ActorConstructionRequest> {
    let mut requests = Vec::new();
    for shrine in &room.shrines {
        requests.push(ActorConstructionRequest {
            sim_id: SimId::placement(&shrine.id),
            origin: SpawnOrigin::Authored {
                source: room.id.clone(),
                instance: shrine.id.clone(),
            },
            parameters: ActorConstructionParams::Shrine {
                spec: shrine.clone(),
            },
            relations: Vec::new(),
        });
    }
    requests
}

/// Fold the room's authored mount links into the request batch as planned
/// `ambition.mount` relations.
pub fn attach_authored_mount_links(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    requests: &mut Vec<ActorConstructionRequest>,
) -> Result<(), ActorConstructionError> {
    let authored = |id: &str| {
        room.enemy_spawns.iter().any(|spawn| spawn.id == id)
            || room.boss_spawns.iter().any(|spawn| spawn.id == id)
            || room.placements.iter().any(|record| record.id.as_str() == id)
    };
    for (rider_id, mount_id) in &room.mount_links {
        let has_row = |id: &str| requests.iter().any(|request| request.sim_id == SimId::placement(id));
        for (end, id) in [("mount", mount_id), ("rider", rider_id)] {
            if !has_row(id) && !authored(id) {
                return Err(ActorConstructionError::MountLinkNamesNobody {
                    room: room.id.clone(),
                    end,
                    id: id.clone(),
                });
            }
        }
        // An authored end with no row is somewhere else now: a player has it, or
        // it is beaten. The other end is built alone.
        if !has_row(mount_id) {
            continue;
        }
        let rider_sim = SimId::placement(rider_id);
        let Some(rider_row) = requests.iter_mut().find(|request| request.sim_id == rider_sim) else {
            continue;
        };
        rider_row.relations.push(
            ambition_platformer2d_shared_tangle::construction::RelationRequest {
                to: SimId::placement(mount_id),
                relation: ActorRelation::Mount,
            },
        );
    }
    Ok(())
}

// A parameter kept for symmetry makes every caller thread an authority it does not need, which
// is how a roster reaches code that has no question for it.

/// Build the request for one summoned minion.
///
/// `summoner` and `sequence` come from the summoning body's own `SimId` and
/// `SimIdCounter`, which is what makes the resulting identity deterministic and
/// its provenance explicit rather than implied by the id's spelling.
pub fn summoned_minion_request(
    summoner: &SimId,
    sequence: u64,
    params: SummonedMinionParams,
) -> ActorConstructionRequest {
    ActorConstructionRequest {
        sim_id: SimId::spawned(summoner, sequence),
        origin: SpawnOrigin::Dynamic {
            parent: summoner.clone(),
            sequence,
        },
        parameters: ActorConstructionParams::SummonedMinion(params),
        relations: Vec::new(),
    }
}
