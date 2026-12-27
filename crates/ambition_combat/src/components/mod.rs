//! ECS-native feature components.
//!
//! Gameplay feature families are represented as normal Bevy entities/components,
//! paired with typed messages for cross-system effects.

use super::*;

mod actors;
mod features;

pub use actors::*;
pub use features::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_aabb_round_trips_center_and_size() {
        let feature =
            CenteredAabb::from_center_size(ae::Vec2::new(10.0, 20.0), ae::Vec2::new(8.0, 6.0));

        assert_eq!(feature.center, ae::Vec2::new(10.0, 20.0));
        assert_eq!(feature.half_size, ae::Vec2::new(4.0, 3.0));
        assert_eq!(feature.size(), ae::Vec2::new(8.0, 6.0));
        assert_eq!(
            feature.aabb(),
            ae::Aabb::new(ae::Vec2::new(10.0, 20.0), ae::Vec2::new(4.0, 3.0))
        );
    }

    #[test]
    fn actor_faction_player_is_player_side_others_are_not() {
        assert!(ActorFaction::Player.is_player_side());
        assert!(!ActorFaction::Enemy.is_player_side());
        assert!(!ActorFaction::Npc.is_player_side());
        assert!(!ActorFaction::Boss.is_player_side());
        assert!(!ActorFaction::Neutral.is_player_side());
    }

    #[test]
    fn actor_faction_enemy_and_boss_are_hostile_side() {
        assert!(ActorFaction::Enemy.is_hostile_side());
        assert!(ActorFaction::Boss.is_hostile_side());
        assert!(!ActorFaction::Player.is_hostile_side());
        assert!(!ActorFaction::Npc.is_hostile_side());
        assert!(!ActorFaction::Neutral.is_hostile_side());
    }

    #[test]
    fn actor_faction_default_is_player() {
        assert_eq!(ActorFaction::default(), ActorFaction::Player);
    }

    #[test]
    fn pogo_policy_defaults_to_damageable() {
        assert_eq!(PogoPolicy::default(), PogoPolicy::FromDamageable);
    }
}

/// Runtime combat consequences derived from authored character death traits.
///
/// Movement verbs are not mirrored here; body movement capability remains authoritative in
/// [`ae::AbilitySet`].
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct CombatCapabilities {
    /// Detonates at the corpse when its death row ends (Enemy-faction
    /// blast), so a point-blank kill is punished.
    pub explodes_on_death: bool,
    /// Splits into two of this character when its death row ends.
    pub divides_into: Option<String>,
    /// A fast charge stopped dead by a wall destroys this actor.
    pub charge_crash_explodes: bool,
    /// Whether a hit kills this body: the character's `mortality` tree
    /// ([`ambition_characters::actor::mortality`]). `None`: any lethal hit
    /// kills. Fragments are in place.
    pub mortality: Option<std::sync::Arc<ambition_characters::actor::mortality::MortalityNode>>,
    /// Which death this body plays: the character's `death` tree over
    /// [`Self::death_styles`]. `None`: the plain `death` row.
    pub death: Option<std::sync::Arc<ambition_characters::actor::mortality::DeathNode>>,
    /// The character's death styles, sorted by name.
    /// [`DeathBeat::style`](crate::components::DeathBeat::style) indexes this
    /// list. The body's construction resolves each style's row against the
    /// body's own sheet.
    pub death_styles: std::sync::Arc<[BodyDeathStyle]>,
    /// Whether the corpse leaves what the body was HOLDING as a wieldable
    /// `GroundItem` — the "steal the enemy's weapon" rule.
    ///
    /// a policy, not an item. The item comes from the body's live
    /// [`crate::held_items::HeldItem`] at death, so a body that changed weapons
    /// drops the one it actually has.
    pub drops_held_item: bool,
    /// The SFX bank id this body plays when it dies. `None` plays the death
    /// cue of the game that owns the body.
    pub death_sound: Option<String>,
    /// What this body leaves after its death row; `None` leaves what its
    /// room's game states. See [`ambition_characters::actor::Corpse`].
    pub corpse: Option<ambition_characters::actor::Corpse>,
    /// The shots it bursts into when it dies. See
    /// [`ambition_characters::actor::DeathBurst`].
    pub bursts_into: Option<ambition_characters::actor::DeathBurst>,
    /// How it digs itself out of the ground after a death. `None`: it stays
    /// down.
    pub digs_out: Option<BodyDigsOut>,
}

/// [`ambition_characters::actor::DigsOut`] with the rows of the body's own
/// sheet, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyDigsOut {
    pub lies_s: f32,
    pub bury_s: f32,
    pub under_s: f32,
    pub climb_s: f32,
}

/// The current scene's minimum health for a body allowed to take damage.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneDamageFloor(pub i32);

/// The least health a hit can leave this body, held by the body's owner (a
/// boss's conductor staging its finish holds it at `1`). `0`: no floor. A hit
/// meets the higher of this and the scene's floor.
///
/// Re-derived every tick by its owner before any hit reads it.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HealthFloor(pub i32);

/// How this body takes a melee or projectile blow that reaches it.
///
/// A body that turns blows gives an honest strike (its clang, its spark) and
/// takes no harm: a puzzle boss whose only kill is its trap, a guarded hull.
/// Re-derived every tick by its owner before any hit reads it.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TurnsBlows {
    /// Blows land.
    #[default]
    Never,
    /// Blows clang off, and the body flashes as struck.
    Visibly,
    /// Blows clang off, and the body does not flash: a flash reads as a blow
    /// that landed (Jon, 2026-10-21, of Wolfenstein's serum: "He should also
    /// be invulnerable").
    Unmarked,
}

impl TurnsBlows {
    /// Whether a blow of this cause is turned.
    pub fn turns(self, source: &crate::events::HitSource) -> bool {
        self != Self::Never && matches!(source, crate::events::HitSource::Melee | crate::events::HitSource::Projectile)
    }
}

/// One death style of a body: the authored style, and the row of the body's
/// sheet it plays.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyDeathStyle {
    pub name: String,
    pub style: ambition_characters::actor::mortality::DeathStyle,
    /// The first row of the style's `clip` that the body's sheet draws, and
    /// how long it plays. `None`: the sheet draws none of them, and the style
    /// is not eligible.
    pub row: Option<(String, f32)>,
}

impl CombatCapabilities {
    /// Whether this body's death row leads into what it becomes (its blast,
    /// its two halves), which comes at the row's end and not at the kill.
    pub fn has_death_row_finale(&self) -> bool {
        self.explodes_on_death || self.divides_into.is_some()
    }

    /// How this body stands when nothing about a hit matters (see
    /// [`ambition_characters::actor::mortality::standing`]).
    pub fn standing(&self) -> ambition_characters::actor::mortality::MortalityOutcome {
        ambition_characters::actor::mortality::standing(self.mortality.as_deref())
    }

    /// The health at which this body is beaten, not killed. Validation keeps
    /// `Beaten` free of the hit, so the standing answer is the answer.
    pub fn beaten_at(&self) -> Option<i32> {
        match self.standing() {
            ambition_characters::actor::mortality::MortalityOutcome::Beaten { at } => Some(at),
            _ => None,
        }
    }

    /// Whether this body's mortality asks about its place in its encounter.
    pub fn reads_last_survivor(&self) -> bool {
        self.mortality
            .as_deref()
            .is_some_and(ambition_characters::actor::mortality::reads_last_survivor)
    }

    /// The style at `index` of [`Self::death_styles`].
    pub fn death_style(&self, index: Option<u8>) -> Option<&BodyDeathStyle> {
        self.death_styles.get(usize::from(index?))
    }

    /// Choose this body's death for `facts`: an index into
    /// [`Self::death_styles`], or `None` for the plain death. A style the
    /// body's sheet does not draw is not eligible.
    pub fn choose_death(
        &self,
        facts: &dyn ambition_characters::actor::mortality::HitFacts,
        draw: &mut ambition_characters::actor::mortality::Draw<'_>,
    ) -> Option<u8> {
        let tree = self.death.as_deref()?;
        let playable = |name: &&str| self.death_styles.iter().any(|s| s.name == *name && s.row.is_some());
        let chosen = ambition_characters::actor::mortality::evaluate(tree, facts, &playable, draw, 0)?;
        self.death_styles
            .iter()
            .position(|s| s.name == chosen)
            .and_then(|index| u8::try_from(index).ok())
    }

    /// Resolve each death style's row against the body's sheet: `row_seconds`
    /// answers how long a named row plays, `None` when the sheet lacks it.
    pub fn with_death_rows(mut self, row_seconds: impl Fn(&str) -> Option<f32>) -> Self {
        self.death_styles = self
            .death_styles
            .iter()
            .map(|style| BodyDeathStyle {
                row: style
                    .style
                    .clip
                    .iter()
                    .find_map(|row| row_seconds(row).map(|seconds| (row.clone(), seconds))),
                ..style.clone()
            })
            .collect();
        self.digs_out = self.digs_out.and_then(|digs| {
            row_seconds("buried")?;
            Some(BodyDigsOut { bury_s: row_seconds("bury")?, climb_s: row_seconds("dig_out")?, ..digs })
        });
        self
    }
}

impl From<&ambition_characters::actor::CharacterDeathTraits> for CombatCapabilities {
    /// Lower authored death traits into the combat-owned runtime component.
    /// Explicit field mapping keeps ownership changes compile-visible.
    fn from(traits: &ambition_characters::actor::CharacterDeathTraits) -> Self {
        let ambition_characters::actor::CharacterDeathTraits {
            explodes_on_death,
            divides_into,
            charge_crash_explodes,
            mortality,
            death,
            deaths,
            drops_held_item,
            death_sound,
            corpse,
            bursts_into,
            digs_out,
        } = traits;
        Self {
            explodes_on_death: *explodes_on_death,
            divides_into: divides_into.clone(),
            charge_crash_explodes: *charge_crash_explodes,
            mortality: mortality.clone().map(std::sync::Arc::new),
            death: death.clone().map(std::sync::Arc::new),
            death_styles: deaths
                .iter()
                .map(|(name, style)| BodyDeathStyle { name: name.clone(), style: style.clone(), row: None })
                .collect(),
            drops_held_item: *drops_held_item,
            death_sound: death_sound.clone(),
            corpse: *corpse,
            bursts_into: bursts_into.clone(),
            digs_out: digs_out.map(|digs| BodyDigsOut { lies_s: digs.lies_s, bury_s: 0.0, under_s: digs.under_s, climb_s: 0.0 }),
        }
    }
}

/// Composable per-body movement tuning resolved from baseline, inheritance, and
/// [`BodyMovementPatch`] overrides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyMovementTuning {
    /// Downward acceleration along the local gravity axis (px/s²).
    pub gravity: f32,
    /// Terminal fall speed cap (px/s).
    pub max_fall_speed: f32,
    /// Ground/air run acceleration toward the locomotion target (px/s²).
    pub run_accel: f32,
    /// Launch speed of a grounded jump, opposite gravity (px/s).
    pub jump_speed: f32,
    /// Launch speed of a mid-air (double) jump (px/s).
    pub double_jump_speed: f32,
    /// Whether the body stands by its centre of gravity
    /// ([`ae::MovementTuning::balance`]): its character's answer
    /// (`CharacterLocomotion::balance`).
    pub balance: Option<ae::Balance>,
    /// Its game's footwork for actors.
    pub footwork: ae::ActorFootwork,
}

impl BodyMovementTuning {
    pub const BASELINE: Self = Self {
        gravity: 1450.0,
        max_fall_speed: 760.0,
        run_accel: 650.0,
        jump_speed: 520.0,
        double_jump_speed: 430.0,
        balance: None,
        footwork: ae::ActorFootwork { holds_facing_in_air: false, dodge_roll_endlag: 0.0, evade_cancel_tail: 0.0, tumble_speed: 0.0 },
    };

    /// Apply the body's movement settings to the common defaults.
    pub fn body_tuning(&self, max_run_speed: f32) -> ae::MovementTuning {
        ae::MovementTuning {
            gravity: self.gravity,
            run_accel: self.run_accel,
            air_accel: self.run_accel,
            ground_friction: 0.0,
            air_friction: 0.0,
            max_run_speed,
            max_fall_speed: self.max_fall_speed,
            balance: self.balance,
            holds_facing_in_air: self.footwork.holds_facing_in_air,
            dodge_roll_endlag: self.footwork.dodge_roll_endlag,
            evade_cancel_tail: self.footwork.evade_cancel_tail,
            tumble_speed: self.footwork.tumble_speed,
            jump_speed: self.jump_speed,
            double_jump_speed: self.double_jump_speed,
            ..ae::DEFAULT_TUNING
        }
    }
}

impl Default for BodyMovementTuning {
    fn default() -> Self {
        Self::BASELINE
    }
}

/// Partial authored movement override; `None` inherits and `Some` replaces the base value.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct BodyMovementPatch {
    pub gravity: Option<f32>,
    pub max_fall_speed: Option<f32>,
    pub run_accel: Option<f32>,
    pub jump_speed: Option<f32>,
    pub double_jump_speed: Option<f32>,
}

impl BodyMovementPatch {
    /// Layer this patch onto an already resolved base tuning.
    pub fn apply_onto(&self, base: BodyMovementTuning) -> BodyMovementTuning {
        BodyMovementTuning {
            gravity: self.gravity.unwrap_or(base.gravity),
            max_fall_speed: self.max_fall_speed.unwrap_or(base.max_fall_speed),
            run_accel: self.run_accel.unwrap_or(base.run_accel),
            jump_speed: self.jump_speed.unwrap_or(base.jump_speed),
            double_jump_speed: self.double_jump_speed.unwrap_or(base.double_jump_speed),
            balance: base.balance,
            footwork: base.footwork,
        }
    }
}


/// Combat-owned projection of authored per-body tuning used by damage/hit resolution.
/// Bodies without it use the reference defaults.
#[derive(Component, Clone, Debug)]
pub struct CombatTuning {
    /// Knockback weight (CM1): heavier bodies launch less under the same growth
    /// term. `1.0` is the reference body.
    pub weight: f32,
    /// Victim-owned hurt sound and spray/debris response.
    pub hurt_feedback: ambition_vfx::HurtFeedback,
    /// What a blow that lands does to this body's motion.
    pub blows: BlowResponse,
}

impl Default for CombatTuning {
    fn default() -> Self {
        Self {
            weight: 1.0,
            hurt_feedback: ambition_vfx::HurtFeedback::ENEMY,
            blows: BlowResponse::Staggers,
        }
    }
}

/// What a blow that lands does to a body's motion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlowResponse {
    /// The shared hit reaction: a launch, hitstun and hitlag, and a repeat
    /// window (post-hit invulnerability) after a blow that no move landed.
    #[default]
    Staggers,
    /// It takes the blow standing: no launch, no freeze, no hitstun, and no
    /// repeat window, so two blows in one window both land. A boss.
    Stands,
}

/// What falls where this body is defeated, whoever owns what its death means.
///
/// A body without it drops what its room's game drops for a defeated enemy;
/// a body whose death a ruleset owns drops only this. The boss assembly
/// grants a boss's: its bounty, a heal, and in the story (not a practice
/// copy) the ability it embodies and its signature weapon. An enemy whose
/// placement authors a `reward` has that.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct DefeatDrops {
    /// The id its drops are named by.
    pub source: String,
    /// Coins.
    pub coins: i32,
    /// The health a dropped heal restores; `0` drops none.
    pub heal: i32,
    /// The catalog item it drops (an ability or any other), by dialog id.
    pub ability: Option<String>,
    /// The held weapon it drops, by held-item id.
    pub weapon: Option<String>,
}

impl DefeatDrops {
    /// The value probe of its rollback row.
    pub fn probe_key(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut fold = |bytes: &[u8]| {
            for byte in bytes {
                hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
            }
            hash = (hash ^ 0xff).wrapping_mul(0x0100_0000_01b3);
        };
        fold(self.source.as_bytes());
        fold(&self.coins.to_le_bytes());
        fold(&self.heal.to_le_bytes());
        fold(self.ability.as_deref().unwrap_or("").as_bytes());
        fold(self.weapon.as_deref().unwrap_or("").as_bytes());
        hash
    }
}

/// A playtest aid: a projectile from a seat-driven body deals at least this
/// much to this body. `0`: no aid. A boss's encounter states it, while the
/// aid is on, as what takes the boss to its next phase boundary.
///
/// Re-derived every tick by its owner before any hit reads it.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaytestShotFloor(pub i32);
