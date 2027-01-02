//! Pure authored placement schema lowered into runtime behavior by higher layers.

use crate::PickupKind;
use serde::{Deserialize, Serialize};

/// Damage/team relationship used by hitboxes and hurtboxes — the `can_damage`
/// matrix that decides whether one side's hit may affect another.
///
/// Deliberately distinct from `ActorFaction` (`ambition_characters`), which
/// is a `#[derive(Component)]` actor-side tag (`is_player_side`/`is_hostile_side`,
/// with `Npc`/`Boss` variants). This one is the *damage* relationship; that one
/// is the *ECS actor* tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageTeam {
    Player,
    Enemy,
    Neutral,
    Environment,
}

impl DamageTeam {
    /// True when damage from `self` is allowed to affect `target` by default.
    pub fn can_damage(self, target: Self) -> bool {
        match (self, target) {
            (Self::Player, Self::Enemy) => true,
            (Self::Enemy, Self::Player) => true,
            (Self::Environment, Self::Player | Self::Enemy | Self::Neutral) => true,
            (Self::Neutral, _) => false,
            _ => false,
        }
    }
}

/// The broad gameplay category of damage. This is intentionally separate from
/// presentation so hazards, attacks, and projectiles can share damage handling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageKind {
    Slash,
    Pogo,
    Contact,
    Hazard,
    Projectile,
    Environmental,
    Custom,
}

/// How temporary/destructible hazards/props return after being consumed or
/// killed. (The ADR-0022 *actor* `RespawnPolicy` is a distinct enum — this one
/// covers the authored hazard/prop lifecycle.)
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum HazardRespawn {
    /// Never respawn inside the current run/session.
    #[default]
    Never,
    /// Respawn after a timer in simulation seconds.
    AfterSeconds(f32),
    /// Respawn when the room is re-entered.
    OnRoomReload,
    /// Gone for good once consumed, and remembered in the save: a broken
    /// wall stays broken when its room is built again and after a load. The
    /// occurrence ledger keeps the fact (a `Spent` row).
    Persistent,
}

/// Authored enemy behavior tag. The sandbox maps `Custom(name)` to its
/// own `ArchetypeSpec` via `spec_for_brain`; the engine
/// only carries this enum as a typed payload between LDtk authoring
/// and sandbox dispatch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CharacterBrain {
    Passive,
    Patrol { path_id: Option<String> },
    Guard { leash_radius: f32 },
    Custom(String),
}

/// Authored boss behavior tag. Same shape and contract as
/// `CharacterBrain`: the engine doesn't simulate against the variants;
/// the sandbox decides per-boss behavior from the payload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BossBrain {
    Dormant,
    PhaseScript { script_id: String },
    Custom(String),
}

/// The [`HazardSpec::look`] of a hazard that the room's own props show.
pub const HAZARD_LOOK_NONE: &str = "none";

/// Authored hazard data, kept independent of runtime component types.
///
/// Moving hazards reference room-level `KinematicPath` entries by `path_id`;
/// inline runtime motion paths are not part of the authored schema.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HazardSpec {
    pub damage: i32,
    pub knockback: [f32; 2],
    pub kind: DamageKind,
    pub team: DamageTeam,
    pub hitstop_seconds: f32,
    pub respawn: HazardRespawn,
    /// Reference to a room-level `KinematicPath` (moving hazards).
    pub path_id: Option<String>,
    /// Optional prop sheet that fills this hazard's authored box. Purely
    /// presentation: the damage rule and motion path do not read it.
    /// [`HAZARD_LOOK_NONE`] draws nothing: the room's own props show the hazard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    /// How it launches what it touches. `None`: the standard hazard reaction,
    /// with the victim's own mercy window between two hits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strike: Option<HazardStrike>,
}

/// A hazard that hits as an attack does: it launches harder the more the
/// victim is hurt, a shield meets it, and it keeps its own count of whom it
/// hit. A game with no mercy window (a platform fighter) needs this, or a
/// hazard hits on each tick.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HazardStrike {
    /// The launch speed on an unhurt body, as a move's `knockback`.
    pub knockback: f32,
    /// As a move's `knockback_growth`. `None`: the room rules' own.
    #[serde(default)]
    pub knockback_growth: Option<f32>,
    /// Which way it launches: x is away from the hazard, y is down.
    pub launch_dir: (f32, f32),
    /// It can hit a body again after this long.
    pub rehit_seconds: f32,
    /// It hits as a disc across its box, not as the box: a saw.
    #[serde(default)]
    pub round: bool,
}

impl HazardStrike {
    /// Each value it cannot be built from.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if !(self.knockback.is_finite() && self.knockback >= 0.0) {
            problems.push(format!("has a `strike.knockback` that must be finite and not negative, not {}", self.knockback));
        }
        if self.knockback_growth.is_some_and(|growth| !(growth.is_finite() && growth >= 0.0)) {
            problems.push(format!("has a `strike.knockback_growth` that must be finite and not negative, not {:?}", self.knockback_growth));
        }
        let (x, y) = self.launch_dir;
        if !(x.is_finite() && y.is_finite()) || (x == 0.0 && y == 0.0) {
            problems.push(format!("has a `strike.launch_dir` that is no direction: {:?}", self.launch_dir));
        }
        if !(self.rehit_seconds.is_finite() && self.rehit_seconds > 0.0) {
            problems.push(format!("has a `strike.rehit_seconds` that must be finite and positive, not {}", self.rehit_seconds));
        }
        problems
    }
}

/// Authored interaction data lowered to runtime components when the room loads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InteractableSpec {
    pub prompt: String,
    pub kind: InteractionKindSpec,
    /// A body must face it to use it (Q63): the body's facing, along the run
    /// axis of its own frame, points toward the interactable's centre. An
    /// authored rule, not sprite geometry. Lowered into the
    /// `ambition_combat::components::RequiresFacing` marker, which the
    /// interact road reads.
    #[serde(default)]
    pub requires_facing: bool,
    /// The name of the prop in the same area that this works. The prop is its
    /// art, so the interactable draws nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prop: Option<String>,
}

impl InteractableSpec {
    pub fn new(prompt: impl Into<String>, kind: InteractionKindSpec) -> Self {
        Self {
            prompt: prompt.into(),
            kind,
            requires_facing: false,
            prop: None,
        }
    }

    /// The same spec, worked through the prop of this name.
    pub fn on_prop(self, prop: Option<String>) -> Self {
        Self { prop, ..self }
    }

    /// The same spec, with the facing gate set to `requires_facing`.
    pub fn requiring_facing(self, requires_facing: bool) -> Self {
        Self {
            requires_facing,
            ..self
        }
    }
}

/// The authored interaction category carried by [`InteractableSpec`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum InteractionKindSpec {
    Door {
        target: Option<String>,
    },
    Npc {
        character_id: Option<String>,
        dialogue_id: Option<String>,
        patrol_radius: f32,
        patrol_path_id: Option<String>,
        /// Explicit initial brain preset override (a `brain_presets` key). `None`
        /// / empty means use the character's catalog `default_brain`. A non-empty
        /// value names the preset this placement's brain is instantiated from,
        /// regardless of the character's default. The brain is never selected by
        /// inspecting radius/path/hostility; this string is the authored choice,
        /// resolved by `ambition_characters`'s `resolve_initial_brain`.
        #[serde(default)]
        brain_override: Option<String>,
    },
    Chest,
    Pickup,
    Breakable,
    Talk { dialogue_id: String },
    Custom(String),
}

/// Authored pickup reward, respawn policy, and optional presentation.
///
/// There is no authored "collected" flag. The live authority is the
/// `ambition_platformer2d_items::pickups::Collected` marker, which `pickups.rs` inserts
/// and queries (`Without<Collected>`). A second, authored representation that
/// the runtime ignored would let an author state a fact the runtime
/// contradicts. If "starts already taken" is ever needed, add it as an insert
/// of the live marker.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PickupSpec {
    pub kind: PickupKind,
    pub respawn: HazardRespawn,
    /// Optional animated sprite sheet (a prop-kind key registered in
    /// `GameAssets.characters.props`). When set and resolvable, the render binds
    /// the pickup's visual as an idle-looping character sheet (a spinning ring, a
    /// pulsing gem) instead of the static per-kind entity sprite; unresolved or
    /// `None` falls back to the static coin/heart/ability art. Reward semantics
    /// stay on `kind` — this is presentation only.
    #[serde(default)]
    pub sprite: Option<String>,
}

impl PickupSpec {
    /// A pickup that is back when its room is built again: the policy of a
    /// pickup that authors none (Q154). `Never` is an authored choice.
    pub fn new(kind: PickupKind) -> Self {
        Self {
            kind,
            respawn: HazardRespawn::OnRoomReload,
            sprite: None,
        }
    }

    /// Author an animated sprite sheet (a `GameAssets` prop kind) for this pickup.
    pub fn with_sprite(mut self, sprite: impl Into<String>) -> Self {
        self.sprite = Some(sprite.into());
        self
    }
}


/// An authored chest: its optional reward, and whether it starts opened.
///
/// The live authority for "is this chest opened" is the
/// `ambition_world_items::containers::Opened` marker (`feature.opened`). `opened` LOWERS INTO
/// THAT MARKER (`spawn_chest_into`), and so does a chest the world remembers
/// opened: construction sets `opened` on its record
/// (`construction::spend_request`, Q105). An authored state that did not lower
/// into the marker would let an opened chest grant its reward again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChestSpec {
    pub reward: Option<PickupKind>,
    /// The chest starts opened: its reward is already taken (Q105).
    #[serde(default)]
    pub opened: bool,
    /// The prop sheet fills the box. Its optional `opening` row goes from
    /// closed to open. Without a look, the chest uses the generic sprites.
    #[serde(default)]
    pub look: Option<String>,
    /// The chest renews when Scout rests (a game's shrine): opened, it is
    /// remembered opened until the next rest, then built closed and full
    /// again. `false`: opened for good.
    #[serde(default)]
    pub renews: bool,
}

impl ChestSpec {
    pub fn new(reward: Option<PickupKind>) -> Self {
        Self {
            reward,
            opened: false,
            look: None,
            renews: false,
        }
    }
}

/// When a breakable's break is triggered (on hit, on being stood on, or either).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BreakableTriggerSpec {
    #[default]
    OnHit,
    OnStand,
    Either,
}

impl BreakableTriggerSpec {
    pub fn allows_hit(self) -> bool {
        matches!(
            self,
            BreakableTriggerSpec::OnHit | BreakableTriggerSpec::Either
        )
    }

    pub fn allows_stand(self) -> bool {
        matches!(
            self,
            BreakableTriggerSpec::OnStand | BreakableTriggerSpec::Either
        )
    }
}

/// How a breakable collides while intact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BreakableCollisionSpec {
    #[default]
    None,
    Solid,
    OneWayUp,
}

impl BreakableCollisionSpec {
    pub fn blocks_movement(self) -> bool {
        !matches!(self, BreakableCollisionSpec::None)
    }

    pub fn is_solid(self) -> bool {
        matches!(self, BreakableCollisionSpec::Solid)
    }
}

/// A fracture profile in the room provider's catalog.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FractureProfileId(pub String);

impl FractureProfileId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
            && self.0.len() <= 128
            && self.0.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }
}

/// The visible pieces a break produces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FractureStyle {
    #[default]
    Automatic,
    AuthoredCuts,
    AuthoredPresentation,
    ParticlesOnly,
    Sever,
    SeverParts,
}

/// The change to the visible source as health decreases.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FractureProgress {
    #[default]
    None,
    Cracks,
    Depletion,
}

impl FractureProgress {
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }
}

/// The causes that release a pickup on destruction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BreakRewardTrigger {
    #[default]
    Hit,
    Stand,
    Either,
}

/// Pickups released by one incarnation of a breakable.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum BreakableReward {
    #[default]
    None,
    OnBreak {
        pickup: crate::PickupKind,
        #[serde(default)]
        trigger: BreakRewardTrigger,
    },
    ByDamage { currency: u16 },
}

impl BreakableReward {
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }
}

/// A loose object falls and bounces without adding a wall to the room.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LooseSpec {
    pub mass: f32,
    pub bounce: f32,
    pub gravity: f32,
    #[serde(default)]
    pub hung: bool,
    /// Only a blow from a directly controlled body can release this object.
    #[serde(default)]
    pub manual_release: bool,
}

/// Authored breakable health, collision, trigger, and respawn behavior.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BreakableSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loose: Option<LooseSpec>,
    #[serde(default)]
    pub unbreakable: bool,
    /// Damage from a delayed counterattack when a hit leaves this object intact.
    #[serde(default)]
    pub counter_damage: i32,
    pub state: BreakableStateSpec,
    pub health_current: i32,
    pub health_max: i32,
    pub respawn: HazardRespawn,
    pub collision: BreakableCollisionSpec,
    pub trigger: BreakableTriggerSpec,
    pub pogo_refresh: bool,
    /// The prop sheet that draws this breakable while it stands (a cracked
    /// stone, a false wall), as a `LockWall` names its look. `None` draws the
    /// generic breakable sprites.
    #[serde(default)]
    pub look: Option<String>,
    /// The material override. Omit to use the default for the look.
    #[serde(default)]
    pub material: Option<FractureProfileId>,
    #[serde(default)]
    pub fracture_style: Option<FractureStyle>,
    /// The draw policy for a prop with an enabled breakable capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<crate::prop_appearance::PropAppearance>,
    #[serde(default, skip_serializing_if = "FractureProgress::is_none")]
    pub fracture_progress: FractureProgress,
    #[serde(default, skip_serializing_if = "BreakableReward::is_none")]
    pub reward: BreakableReward,
    #[serde(default)]
    pub break_banner: bool,
    /// Only a blast (a bomb) breaks it: a blade's blow does nothing (story:
    /// bombs open cracked walls that swords cannot break).
    #[serde(default)]
    pub blast_only: bool,
    /// What it does when it returns and its place is occupied. `None`: the
    /// game's rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solid_return: Option<SolidReturnSpec>,
}

impl BreakableSpec {
    pub fn new(max_hp: i32) -> Self {
        let max_hp = max_hp.max(1);
        Self {
            loose: None,
            unbreakable: false,
            counter_damage: 0,
            state: BreakableStateSpec::Intact,
            health_current: max_hp,
            health_max: max_hp,
            respawn: HazardRespawn::Never,
            collision: BreakableCollisionSpec::None,
            trigger: BreakableTriggerSpec::OnHit,
            pogo_refresh: false,
            look: None,
            material: None,
            fracture_style: None,
            appearance: None,
            fracture_progress: FractureProgress::None,
            reward: BreakableReward::None,
            break_banner: false,
            blast_only: false,
            solid_return: None,
        }
    }

    pub fn look(&self) -> Option<&str> {
        self.appearance.as_ref().map(|appearance| appearance.look.as_str()).or(self.look.as_deref())
    }
}

/// What a returning solid does with an item or a living body in its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolidReturnSpec {
    /// Stay away until the place is clear.
    Wait,
    /// Move it to the nearest free place, and wait when there is none.
    Push,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BreakableStateSpec {
    Intact,
    Cracking,
    Broken,
    Respawning,
}

/// Pure authored portal-channel color lowered to runtime portal vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortalChannelColorSpec {
    Purple,
    Yellow,
    Teal,
    Red,
    Green,
    Magenta,
    Cyan,
    Rose,
    Indexed(u8),
}

impl PortalChannelColorSpec {
    /// The first channel that authoring can not name: `ambition_portal2d`
    /// gives `c128` and up to the pairs of `link` ids, so an authored `c130`
    /// would be one pair with a link pair.
    pub const FIRST_LINK_CHANNEL: u8 = 128;

    pub fn partner(self) -> Self {
        use PortalChannelColorSpec::*;
        match self {
            Purple => Yellow,
            Yellow => Purple,
            Teal => Red,
            Red => Teal,
            Green => Magenta,
            Magenta => Green,
            Cyan => Rose,
            Rose => Cyan,
            Indexed(n) => Indexed(n ^ 1),
        }
    }

    pub fn name(self) -> String {
        use PortalChannelColorSpec::*;
        match self {
            Purple => "purple".into(),
            Yellow => "yellow".into(),
            Teal => "teal".into(),
            Red => "red".into(),
            Green => "green".into(),
            Magenta => "magenta".into(),
            Cyan => "cyan".into(),
            Rose => "rose".into(),
            Indexed(n) => format!("c{n}"),
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        use PortalChannelColorSpec::*;
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "purple" => Purple,
            "yellow" => Yellow,
            "teal" => Teal,
            "red" => Red,
            "green" => Green,
            "magenta" => Magenta,
            "cyan" => Cyan,
            "rose" => Rose,
            other => Indexed(
                other
                    .strip_prefix('c')?
                    .parse::<u8>()
                    .ok()
                    .filter(|index| *index < Self::FIRST_LINK_CHANNEL)?,
            ),
        })
    }
}

/// Authored static portal data without runtime vector types.
/// Position is derived from the placement AABB center during lowering.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortalSchema {
    pub color: PortalChannelColorSpec,
    /// Outward axis-aligned surface normal, pointing into the room.
    pub normal: [f32; 2],
    /// Explicit link id (`None`  legacy color pairing).
    pub link: Option<String>,
    /// Authored along-surface half-length (opening size); `None`  default.
    pub half_length: Option<f32>,
    /// How this end's connection chooses its map convention.
    #[serde(default)]
    pub convention: PortalConventionSpec,
}

/// How an authored portal's connection chooses its map convention
/// (`docs/systems/portals.md`, "Connections, channels
/// and held pairs"). Rotation unless the author says
/// otherwise (maintainer decision 2026-08-08).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortalConventionSpec {
    #[default]
    Rotation,
    Reflection,
    /// The map that keeps up most nearly up, by the gravity at each end when
    /// the connection is established.
    Automatic,
}

impl PortalConventionSpec {
    /// The policy an authored `convention` field names (`rotation`,
    /// `reflection`, `automatic`/`auto`), case and spaces ignored.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "rotation" => Some(Self::Rotation),
            "reflection" => Some(Self::Reflection),
            "automatic" | "auto" => Some(Self::Automatic),
            _ => None,
        }
    }
}

/// Closed authored placement payload keyed by [`PlacementKind`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlacementSchema {
    Hazard(HazardSpec),
    Interactable(InteractableSpec),
    Pickup(PickupSpec),
    Chest(ChestSpec),
    Breakable(BreakableSpec),
    Portal(PortalSchema),
}

/// Fieldless key for [`PlacementSchema`], used by the room-load lowering
/// registry. This stays beside the schema so a new authored placement variant
/// cannot forget to expose its registry key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlacementKind {
    Hazard,
    Interactable,
    Pickup,
    Chest,
    Breakable,
    Portal,
}

impl PlacementKind {
    /// Stable construction-schema identity; unlike `Debug`, this is an explicit
    /// compatibility contract and may only change with a fingerprint-schema bump.
    pub const fn stable_id(self) -> &'static str {
        match self {
            Self::Hazard => "hazard",
            Self::Interactable => "interactable",
            Self::Pickup => "pickup",
            Self::Chest => "chest",
            Self::Breakable => "breakable",
            Self::Portal => "portal",
        }
    }
}

impl PlacementSchema {
    pub const fn kind(&self) -> PlacementKind {
        match self {
            Self::Hazard(_) => PlacementKind::Hazard,
            Self::Interactable(_) => PlacementKind::Interactable,
            Self::Pickup(_) => PlacementKind::Pickup,
            Self::Chest(_) => PlacementKind::Chest,
            Self::Breakable(_) => PlacementKind::Breakable,
            Self::Portal(_) => PlacementKind::Portal,
        }
    }
}

/// Spawn-context disposition for this placement.
///
/// Disposition belongs to the placement rather than the character template: the
/// same character may be hostile in one context and peaceful in another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpawnDisposition {
    /// Seeks a target and publishes contact damage. The ordinary enemy.
    #[default]
    Hostile,
    /// Dormant until something provokes it: ambient wildlife, a peaceful crew.
    Peaceful,
}

impl SpawnDisposition {
    /// Whether a body with this disposition attacks on sight.
    ///
    /// Target selection remains the responsibility of faction/team targeting rules.
    pub fn is_hostile(self) -> bool {
        matches!(self, Self::Hostile)
    }
}

/// Authored rule for when a defeated actor reappears.
///
/// `DeadStaysDead` is the default of this enum. An enemy placement that states no
/// policy does not use it: it respawns on room re-entry
/// (`ambition_platformer2d_actor_spawn`'s `UNDESCRIBED_BODY_RESPAWN`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum RespawnPolicy {
    /// Dead stays dead, forever (only an explicit save reset brings it back).
    /// The enum default. NPC placements always get it; state it explicitly on a
    /// unique enemy.
    #[default]
    DeadStaysDead,
    /// Stays dead until the player rests at a save point
    /// (mini-boss-tier presences: brutes, colossi, pirate heavies).
    OnRest,
    /// Fresh every time the player enters the room: the "Mob" choice (trash
    /// grunts: skitters, lurkers, raiders, goblins).
    OnRoomReenter,
    /// Revives in place this many seconds after death, where it stood
    /// (training sandbags). No death drops, no flag.
    InPlace(f32),
}

/// How long the save remembers a death under a [`RespawnPolicy`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathRecord {
    /// Until an explicit save reset.
    Forever,
    /// Until the player rests at a save point.
    UntilRest,
}

impl RespawnPolicy {
    /// The death record that a death under this policy keeps, or `None` for a
    /// policy that keeps no record.
    ///
    /// The match is exhaustive, so a new policy does not compile until its
    /// author says if a death under it is remembered. Only a policy that keeps
    /// a record may read one: a summon under `OnRoomReenter` that read the
    /// record of an earlier summon with the same id would spawn dead.
    pub fn death_record(self) -> Option<DeathRecord> {
        match self {
            Self::DeadStaysDead => Some(DeathRecord::Forever),
            Self::OnRest => Some(DeathRecord::UntilRest),
            Self::OnRoomReenter | Self::InPlace(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_damage_affects_player_and_enemy() {
        assert!(DamageTeam::Environment.can_damage(DamageTeam::Player));
        assert!(DamageTeam::Environment.can_damage(DamageTeam::Enemy));
        assert!(!DamageTeam::Player.can_damage(DamageTeam::Player));
    }

    #[test]
    fn can_damage_matrix_encodes_the_friendly_fire_rules() {
        use DamageTeam::{Enemy, Environment, Neutral, Player};
        // The two combat loops cross faction lines.
        assert!(Player.can_damage(Enemy), "player hits enemies");
        assert!(Enemy.can_damage(Player), "enemies hit the player");
        // No same-faction friendly fire.
        assert!(!Player.can_damage(Player));
        assert!(!Enemy.can_damage(Enemy));
        // Environment (hazards) hits everything except itself.
        assert!(Environment.can_damage(Neutral));
        // Neutral never deals damage; nothing targets it offensively except
        // the environment.
        assert!(!Neutral.can_damage(Player));
        assert!(!Neutral.can_damage(Enemy));
        assert!(!Player.can_damage(Neutral));
        assert!(!Enemy.can_damage(Neutral));
        assert!(!Player.can_damage(Environment));
    }
}
