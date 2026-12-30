//! Interaction, pickup, chest, and breakable building blocks.
//!
//! These are reusable mechanics/data components. The Bevy sandbox can render
//! prompts and play animations, but the identity and gameplay semantics belong
//! in the engine so later story crates can share them.

use ambition_characters::actor::Health;
// `Aabb` was reached through `ambition_platformer2d_core`, where it is
// `pub type Aabb = Aabb2d` — a `bevy_math` type. Depending on a crate named
// for one genre to borrow a maths type made this crate's unqualified name a
// lie; it is the only thing it took from there.
use ambition_entity_catalog::placements::HazardRespawn;
use bevy_math::bounding::Aabb2d as Aabb;

/// A player-facing interaction trigger.
///
/// ⛔ EVERY FIELD HAS A READER. `requires_facing` came back (Q63) with its
/// check: construction puts `RequiresFacing` on the root, and the interact
/// road refuses a body that does not [`faces`] the interactable. An authored
/// field that advertises a rule the engine does not implement lets content be
/// used in a way its author forbade, so a field and its check land together.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Interactable {
    pub id: String,
    pub prompt: String,
    pub aabb: Aabb,
    pub kind: InteractionKind,
    /// A body must face it to use it (Q63). See [`faces`].
    pub requires_facing: bool,
    /// The prop that is its art, by name. `None`: it draws its own.
    pub prop: Option<String>,
}

impl Interactable {
    /// The catalog character this interactable IS, if it is a character at all.
    ///
    /// A Hall pedestal, a hub NPC, a possessed body: each authors a
    /// `character_id`. A switch, a chest, a nameless prop does not. Petting and
    /// talking both ask it, so it is the interactable's own fact, not
    /// dialogue's.
    pub fn character_id(&self) -> Option<&str> {
        match &self.kind {
            InteractionKind::Npc { character_id, .. } => character_id.as_deref(),
            _ => None,
        }
    }

    pub fn new(
        id: impl Into<String>,
        prompt: impl Into<String>,
        aabb: Aabb,
        kind: InteractionKind,
    ) -> Self {
        Self {
            id: id.into(),
            prompt: prompt.into(),
            aabb,
            kind,
            requires_facing: false,
            prop: None,
        }
    }
}

/// What an interactable does when activated.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum InteractionKind {
    Door {
        target: Option<String>,
    },
    Npc {
        /// Catalog `character_id` this NPC was authored from (LDtk `NpcSpawn`
        /// field). Carries the catalog join through to spawn so the runtime can
        /// resolve the character's `default_brain` + `body_kind` from data.
        /// `None` for NPCs built without a catalog row (legacy / synthetic
        /// spawns) — those get a plain stand-still brain and no brain binding.
        character_id: Option<String>,
        dialogue_id: Option<String>,
        /// Half-range of a *selected* patrol preset's pace, in world pixels. This
        /// is a PARAMETER a chosen patrol brain preset consumes for its lane
        /// radius — it does NOT select whether the NPC receives a patrol brain
        /// (the explicit `brain_override` / catalog `default_brain` does). `0.0`
        /// (the default) leaves the selected patrol preset's authored radius.
        /// Ignored by every non-patrol preset. Dialog reach does not depend on
        /// it: an interact reaches the NPC within [`TALK_REACH`] of it.
        patrol_radius: f32,
        /// Optional authored `KinematicPathSpec` lookup id, threaded to a
        /// selected patrol preset that supports one. Like `patrol_radius`, a
        /// parameter for a chosen patrol brain — never a brain selector.
        patrol_path_id: Option<String>,
        /// Explicit initial brain preset override (a `brain_presets` key). `None`
        /// / empty means use the character's catalog `default_brain`. This is the
        /// authored brain SELECTION; the runtime resolves it via
        /// `ambition_characters`'s `resolve_initial_brain` without ever
        /// inspecting the resulting brain.
        #[serde(default)]
        brain_override: Option<String>,
    },
    Chest,
    Pickup,
    Breakable,
    Talk { dialogue_id: String },
    Custom(String),
}

/// Collectible object semantics.
///
/// ⛔⛤ **`collected: bool` IS GONE, 2026-09-12.** This comment used to say it was
/// *"not the authority and nothing reads it"*, note that it was the same shape as
/// `Chest::persistent`, and leave wiring-or-deleting as a design call. Leaving it <!-- cite-ok: records a field deleted 2026-09-12; naming it is the point -->
/// there was the wrong half of that choice: `Pickup::collected` was a SECOND <!-- cite-ok: records a field deleted 2026-09-12; naming it is the point -->
/// REPRESENTATION of a fact whose only live authority is the
/// `ambition_platformer2d_items::pickups::Collected` marker — the one `pickups.rs` inserts
/// and queries as `Without<Collected>` — and a spec that said `collected: true`
/// produced a pickup that was still there to be taken.
///
/// ⇒ **One fact, one recorder.** The marker. Deleting the field is what makes a
/// reader unable to trust it, which is stronger than a comment asking them not
/// to. See `PickupSpec` for what was measured before the deletion.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Pickup {
    pub id: String,
    pub kind: PickupKind,
    pub respawn: HazardRespawn,
}

impl Pickup {
    /// A pickup with no authored policy: back when its room is built again,
    /// as [`ambition_entity_catalog::placements::PickupSpec::new`] (Q154).
    pub fn new(id: impl Into<String>, kind: PickupKind) -> Self {
        Self {
            id: id.into(),
            kind,
            respawn: HazardRespawn::OnRoomReload,
        }
    }
}

/// The reward/effect represented by a pickup or chest.
///
/// Defined in `ambition_entity_catalog` and re-exported here for callers that
/// name rewards through the interaction API. Keeping the type below both
/// interaction and character domains avoids a dependency cycle.
pub use ambition_entity_catalog::PickupKind;

/// Treasure chest reward and persistence policy. Chests are interactables plus
/// persistence.
///
/// ⛔⛤ **IT NO LONGER CARRIES A `state`, AND THAT FIELD WAS A SECOND RECORDER
/// NOTHING READ.** `Chest::state: ChestState` was authored (`ChestStateSpec`),
/// lowered at spawn (`chest_state_from_spec`), stored here — and read by NOTHING
/// in production. MEASURED 2026-09-12 tree-wide: its only two reads were
/// assertions in this crate's own tests.
///
/// ⇒ The live authority for *"is this chest opened"* is the
/// `ambition_world_items::containers::Opened` MARKER COMPONENT — inserted and removed by
/// `ambition_boss_encounter::rewards`, rollback-registered as `feature.opened`,
/// and read by `ambition_sim_view`'s proximity affordance. One fact, and now one
/// recorder.
///
/// ⚠ THE LATENT DEFECT THIS REMOVES, from packet A5's census: an authored
/// `ChestStateSpec::Opened` produced a `Chest` whose `state` said `Opened` while
/// the runtime, which gates on the marker, treated it as closed — **so its reward
/// was grantable again.** It was unreachable only because LDtk's `ChestSpawn`
/// declares just `name` and `reward`; nothing about the code prevented it. See
/// the trip-wire in `chest_from_authored`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Chest {
    pub id: String,
    pub reward: Option<PickupKind>,
}

impl Chest {
    pub fn new(id: impl Into<String>, reward: Option<PickupKind>) -> Self {
        Self {
            id: id.into(),
            reward,
        }
    }
}


/// What causes a breakable to break.
///
/// Replaces an earlier magic-string check that decided "stand-to-crumble" by
/// substring-matching on the entity name/id. Authors now pick the trigger
/// explicitly per LDtk entity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum BreakableTrigger {
    /// Only player attacks deal damage (default; original behavior).
    #[default]
    OnHit,
    /// Crumbles after the player stands on it for a short window.
    /// Stand-to-crumble requires the breakable to contribute non-`None`
    /// collision while intact (see [`BreakableCollision`]).
    OnStand,
    /// Either trigger applies.
    Either,
}

impl BreakableTrigger {
    pub fn allows_hit(self) -> bool {
        matches!(self, BreakableTrigger::OnHit | BreakableTrigger::Either)
    }

    pub fn allows_stand(self) -> bool {
        matches!(self, BreakableTrigger::OnStand | BreakableTrigger::Either)
    }
}

/// What kind of collision a breakable contributes while it is still intact.
///
/// Replaces the older `solid: bool` knob with a typed shape so authoring
/// tooling (LDtk Surface) can compile down a single rectangular volume into
/// either a hard wall, a one-way landing, or a pure trigger volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum BreakableCollision {
    /// Pure trigger volume: damage/contact events apply, but the player passes
    /// through it. Useful for breakable scenery that does not block movement.
    #[default]
    None,
    /// Hard collision on both axes while intact (legacy `solid: true`).
    Solid,
    /// One-way landing platform while intact: solid only when crossed from above.
    OneWayUp,
}

impl BreakableCollision {
    /// True if the breakable currently blocks movement on any axis.
    pub fn blocks_movement(self) -> bool {
        !matches!(self, BreakableCollision::None)
    }

    /// True if the breakable presents a hard wall while intact.
    pub fn is_solid(self) -> bool {
        matches!(self, BreakableCollision::Solid)
    }
}

/// Breakable wall/platform/object semantics.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Breakable {
    pub id: String,
    pub state: BreakableState,
    pub health: Health,
    pub respawn: HazardRespawn,
    /// Collision shape contributed while the breakable is intact.
    pub collision: BreakableCollision,
    pub trigger: BreakableTrigger,
    /// True for breakable pogo orbs: while intact the breakable contributes
    /// a `BlockKind::PogoOrb` to the collision world, and each successful
    /// pogo bounce damages it. Doesn't change collision/trigger semantics.
    pub pogo_refresh: bool,
}

/// Health before and after a change that the breakable accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcceptedBreakableDamage {
    pub old_hp: i32,
    pub new_hp: i32,
    pub max_hp: i32,
}

impl AcceptedBreakableDamage {
    pub fn amount(self) -> i32 {
        self.old_hp - self.new_hp
    }

    pub fn broke(self) -> bool {
        self.new_hp == 0
    }
}

impl Breakable {
    pub fn new(id: impl Into<String>, max_hp: i32) -> Self {
        Self {
            id: id.into(),
            state: BreakableState::Intact,
            health: Health::new(max_hp),
            respawn: HazardRespawn::Never,
            collision: BreakableCollision::None,
            trigger: BreakableTrigger::OnHit,
            pogo_refresh: false,
        }
    }

    /// Apply damage to a live breakable. A refusal leaves all fields unchanged.
    #[must_use = "the caller must commit the effects of accepted damage"]
    pub fn apply_damage(&mut self, amount: i32) -> Option<AcceptedBreakableDamage> {
        self.apply_damage_with(amount, |_, _| Some(())).map(|(damage, ())| damage)
    }

    /// Prepare the consequence before changing the health and state.
    pub fn apply_damage_with<T>(
        &mut self,
        amount: i32,
        prepare: impl FnOnce(&Self, AcceptedBreakableDamage) -> Option<T>,
    ) -> Option<(AcceptedBreakableDamage, T)> {
        if matches!(self.state, BreakableState::Broken | BreakableState::Respawning) {
            return None;
        }
        let mut health = self.health;
        let broke = health.damage(amount);
        if self.health.current == health.current {
            return None;
        }
        let damage = AcceptedBreakableDamage {
            old_hp: self.health.current,
            new_hp: health.current,
            max_hp: health.max,
        };
        let prepared = prepare(self, damage)?;
        self.health = health;
        self.state = if broke { BreakableState::Broken } else { BreakableState::Cracking };
        Some((damage, prepared))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BreakableState {
    Intact,
    Cracking,
    Broken,
    Respawning,
}

/// How far apart two bodies can stand and still talk, in world units: the gap
/// between their boxes on the side axis of the body that talks.
///
/// The one range of a conversation. Interact opens one inside it, the
/// prompt offers one inside it, and a conversation breaks outside it. The gap
/// a conversation puts between its two bodies is inside it.
pub const TALK_REACH: f32 = 32.0;

/// Does a body at `pos`, facing `facing` (its sign) along `side` (the run
/// axis of its own frame), face `target`? A target straight above or below
/// it is faced, so a gate never refuses a body for being level with it.
pub fn faces(pos: bevy_math::Vec2, facing: f32, side: bevy_math::Vec2, target: bevy_math::Vec2,
) -> bool {
    (target - pos).dot(side) * facing >= 0.0
}

/// How far under its feet a body talks: to one it stands on (a giant's
/// shoulders), which its collision box touches and does not overlap. It is
/// less than the thickness of a floor.
pub const TALK_UNDERFOOT: f32 = 12.0;

/// The box a body talks from: its collision box, grown by [`TALK_REACH`] on
/// each end of its side axis and by [`TALK_UNDERFOOT`] at its feet.
///
/// `down` is the body's DOWN. Gravity is cardinal, so the side axis is world
/// x unless `down` is on world x; a zero `down` (a body with no turn) is world
/// x, with no feet. Nothing grows at its head, so a body does not talk through
/// a floor to a body on the floor above.
pub fn talk_reach(collision_box: Aabb, down: bevy_math::Vec2) -> Aabb {
    let sideways = down.x.abs() > down.y.abs();
    let grow = if sideways {
        bevy_math::Vec2::new(0.0, TALK_REACH)
    } else {
        bevy_math::Vec2::new(TALK_REACH, 0.0)
    };
    let feet = if down == bevy_math::Vec2::ZERO {
        down
    } else if sideways {
        bevy_math::Vec2::new(TALK_UNDERFOOT.copysign(down.x), 0.0)
    } else {
        bevy_math::Vec2::new(0.0, TALK_UNDERFOOT.copysign(down.y))
    };
    Aabb {
        min: collision_box.min - grow + feet.min(bevy_math::Vec2::ZERO),
        max: collision_box.max + grow + feet.max(bevy_math::Vec2::ZERO),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reach grows on the side axis of the body's frame and at its feet,
    /// and not at its head: level, flipped, sideways, and with no turn.
    #[test]
    fn talk_reach_grows_at_the_sides_and_the_feet() {
        use bevy_math::Vec2;
        let body = Aabb {
            min: Vec2::new(0.0, 0.0),
            max: Vec2::new(24.0, 48.0),
        };
        let level = Aabb {
            min: Vec2::new(-TALK_REACH, 0.0),
            max: Vec2::new(24.0 + TALK_REACH, 48.0),
        };
        let feet = Vec2::new(0.0, TALK_UNDERFOOT);
        assert_eq!(talk_reach(body, Vec2::new(0.0, 1.0)), Aabb { max: level.max + feet, ..level });
        assert_eq!(talk_reach(body, Vec2::new(0.0, -1.0)), Aabb { min: level.min - feet, ..level });
        assert_eq!(talk_reach(body, Vec2::ZERO), level);
        assert_eq!(
            talk_reach(body, Vec2::new(1.0, 0.0)),
            Aabb {
                min: Vec2::new(0.0, -TALK_REACH),
                max: Vec2::new(24.0 + TALK_UNDERFOOT, 48.0 + TALK_REACH),
            }
        );
    }

    #[test]
    fn breakable_moves_through_cracking_to_broken() {
        let mut block = Breakable::new("test", 4);
        assert_eq!(block.apply_damage(1), Some(AcceptedBreakableDamage {
            old_hp: 4, new_hp: 3, max_hp: 4,
        }));
        assert_eq!(block.state, BreakableState::Cracking);
        let impact = block.apply_damage(10).unwrap();
        assert!(impact.broke());
        assert_eq!(impact.amount(), 3);
        assert_eq!(block.state, BreakableState::Broken);
    }

    #[test]
    fn rejected_breakable_damage_leaves_the_complete_state_unchanged() {
        let mut cracked = Breakable::new("test", 4);
        assert!(cracked.apply_damage(1).is_some());
        let mut protected = cracked.clone();
        protected.health.invulnerable.set(
            ambition_characters::actor::Invulnerability::SCRIPTED, true,
        );
        let mut broken = cracked.clone();
        assert!(broken.apply_damage(3).unwrap().broke());
        let mut respawning = broken.clone();
        respawning.state = BreakableState::Respawning;
        let mut depleted = cracked.clone();
        depleted.health.current = 0;
        for (mut block, amount) in [
            (cracked, 0), (protected, 2), (broken, 2), (respawning, 2), (depleted, 2),
        ] {
            let before = block.clone();
            assert_eq!(block.apply_damage(amount), None);
            assert_eq!(block, before);
        }
    }
    #[test]
    fn breakable_trigger_predicates() {
        assert!(BreakableTrigger::OnHit.allows_hit());
        assert!(!BreakableTrigger::OnHit.allows_stand());
        assert!(!BreakableTrigger::OnStand.allows_hit());
        assert!(BreakableTrigger::OnStand.allows_stand());
        assert!(BreakableTrigger::Either.allows_hit());
        assert!(BreakableTrigger::Either.allows_stand());
    }

    #[test]
    fn breakable_collision_predicates() {
        assert!(!BreakableCollision::None.blocks_movement());
        assert!(BreakableCollision::Solid.blocks_movement());
        assert!(BreakableCollision::OneWayUp.blocks_movement());
        assert!(!BreakableCollision::None.is_solid());
        assert!(BreakableCollision::Solid.is_solid());
        // OneWayUp is "blocks movement" but not strictly Solid in the
        // hard-wall sense — it only stops the falling player from above.
        assert!(!BreakableCollision::OneWayUp.is_solid());
    }

    #[test]
    fn breakable_default_state_is_intact() {
        let block = Breakable::new("test", 1);
        assert_eq!(block.state, BreakableState::Intact);
        assert_eq!(block.collision, BreakableCollision::None);
        assert_eq!(block.trigger, BreakableTrigger::OnHit);
        assert!(!block.pogo_refresh);
    }

    #[test]
    fn a_chest_carries_its_reward() {
        // `reward` is propagated as given (None for empty chests / triggers).
        //
        // ⛔⛤ **`persistent` WAS THE SECOND WRITE-ONLY FIELD IN THIS STRUCT AND
        // IS NOW GONE TOO, 2026-09-12.** The note that stood here said `state`
        // was deleted because it had a LATENT DEFECT attached while `persistent`
        // was *"merely dead"*, so removing it would be "a product-surface change
        // with no correctness argument behind it" — recorded rather than done.
        //
        // ⇒ **THAT DISTINCTION WAS THE WRONG ONE.** A serializable, documented
        // authoring field that decides nothing is a FALSE CAPABILITY in the
        // engine's API whether or not a second live authority contradicts it:
        // `persistent: false` on an authored chest changed nothing, and the
        // comment above it used to claim *"so the save system records them
        // automatically"*. What actually remembers an opened chest is
        // `encounter_reward_looted_flag`, which never consulted this field.
        //
        // ⚠ And deciding what per-chest persistence SHOULD do is a different
        // question from making the field impossible to misuse; only the second
        // was ever blocked on anything.
        let chest = Chest::new("hub_chest", Some(PickupKind::Health { amount: 2 }));
        // ⛔ THE REWARD IS THE FACT THIS TYPE CARRIES, AND IT IS ASSERTED ONCE.
        // "Is it open" lives on the `Opened` marker; the `state` assertions that
        // used to stand here were this struct's only readers of a field nothing
        // in production read, so they went with it rather than being repointed —
        // a repointed assertion would have restated `reward`, which the next
        // line already pins.
        assert_eq!(chest.reward, Some(PickupKind::Health { amount: 2 }));

        let empty = Chest::new("decoration", None);
        assert!(empty.reward.is_none());
    }
}
