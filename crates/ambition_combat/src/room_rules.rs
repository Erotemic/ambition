//! The `room_rules` authored-content schema: the per-game rules of a game's own
//! rooms, as data in its pack.
//!
//! [`DeathRules`], [`StrikeWeightRules`], [`LandingLagRules`],
//! [`CombatRules`], [`DormancyRule`], [`Corpse`] and [`FireballFlight`] are rules that each game states for its own rooms (ADR
//! 0033). They were Rust
//! constants in each game's plugin, so a change to one number (a feel call
//! such as Ambition's landing-lag share) was a relink of the host and a
//! restart. In a pack source, the edit is a reload.
//!
//! The data says WHAT the rules are. The composition says WHICH rooms they
//! govern: the game that installs the pack passes the [`RulesScope`] to
//! [`declare_room_rules`], because the same pack is a hosted game in one binary
//! and the whole binary in another.
//!
//! A field that is absent declares nothing, and the engine's answer for an
//! undeclared rule applies (no interlude and no level reset; no heavy hits; the
//! move's own landing lag; no brain sleeps; a dead body vanishes after its
//! death row).

use std::sync::Arc;

use ambition_content_pack::{
    CapabilityId, ContentSchemaHandler, DiagnosticCode, FacetOutcome, FacetSource,
    RuntimeDisposition, SchemaId, SchemaRegistration, SchemaVersion,
};
use bevy::prelude::*;
use serde::Deserialize;

use crate::death_rules::{DeathFee, DeathLook, DeathRules, KillBeat};
use ambition_characters::actor::Corpse;
use crate::dormancy_rule::DormancyRule;
use crate::landing_lag::LandingLagRules;
use crate::rules::CombatRules;
use ambition_platformer2d_world::scoped_rules::{DeclaredRules, RulesScope};
use crate::strike_weight::StrikeWeightRules;
use ambition_projectiles::FireballFlight;
use ambition_platformer2d_core::movement::BodyContact;

/// The capability that owns this schema.
pub const ROOM_RULES_CAPABILITY: &str = "combat";

/// The authored FILE kind: one game's rules for its own rooms.
pub const ROOM_RULES_SCHEMA: &str = "room_rules";

/// The schema version this handler reads.
pub const ROOM_RULES_VERSION: SchemaVersion = SchemaVersion(1);

/// The authored document. Each field is one rule, absent when the game states
/// none.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct AuthoredRoomRules {
    /// Seconds a death holds before the level goes back to how it started,
    /// when no participant remains. Absent: a death resets nothing.
    #[serde(default)]
    replay_level_after_death_s: Option<f32>,
    /// Seconds a participant that falls while another plays waits before it
    /// returns, so a partner that falls in that time makes a full-party wipe.
    /// Absent: it returns when its death holds no longer.
    #[serde(default)]
    recovery_wait_s: Option<f32>,
    /// A hit that deals at least this damage lands heavy. Absent: no hit
    /// lands heavy.
    #[serde(default)]
    heavy_hit_damage: Option<i32>,
    /// What each move's authored landing lag is multiplied by. Absent: the
    /// move's own lag.
    #[serde(default)]
    landing_lag_share: Option<f32>,
    /// The combat rules: the launch law, staling, rage, grabs, ledges. Every
    /// field of [`CombatRules`] that is not an `Option` is required. Absent:
    /// the world's baseline.
    #[serde(default)]
    combat: Option<CombatRules>,
    /// A hostile's brain sleeps while every observer is farther than this, in
    /// world units. Absent: no brain sleeps.
    #[serde(default)]
    hostile_wake_radius: Option<f32>,
    /// The same for a peaceful body that only wanders. It needs
    /// `hostile_wake_radius`. Absent: such a body never sleeps.
    #[serde(default)]
    wanderer_wake_radius: Option<f32>,
    /// What a dead body leaves once its death row has played, for a body that
    /// does not state its own. Absent: [`Corpse::default`].
    #[serde(default)]
    corpses: Option<Corpse>,
    /// What a kill does to the world: a short freeze and a shake. Absent: no
    /// kill beat.
    #[serde(default)]
    kill_beat: Option<KillBeat>,
    /// The effects drawn where a participant is taken at its death and where
    /// it comes back. Absent: none.
    #[serde(default)]
    death_look: Option<DeathLook>,
    /// What a participant's death costs. Absent: nothing.
    #[serde(default)]
    death_fee: Option<DeathFee>,
    /// How a landed hit answers: its freeze and the attacker's recoil.
    /// Absent: the ruleset's freeze and no recoil.
    #[serde(default)]
    hit_feel: Option<crate::hit_feel::HitFeelRules>,
    /// Bullet time, the windows of a double tap and of an interact, the flash
    /// and the wait at a door, and the grace after a hit. Each field absent:
    /// the process's.
    #[serde(default)]
    feel: Option<crate::feel::RoomFeel>,
    /// How the game's fireball flies. Absent: the fireball of
    /// `ProjectileKind::spec`.
    #[serde(default)]
    fireball: Option<FireballFlight>,
    /// Grounded bodies resist walking through each other. A body can override this rule.
    #[serde(default)]
    body_contact: Option<BodyContact>,
    /// Bounds for script-authored body queries in this game.
    #[serde(default)]
    body_queries: Option<crate::extension::body_query::BodyQueryLimits>,
    #[serde(default)]
    body_contact_events: Option<crate::extension::contact::ContactFactsLimits>,
    #[serde(default)]
    hit_receptions: Option<crate::rules::HitReceptionRules>,
    #[serde(default)]
    projectile_outcomes: Option<crate::rules::ProjectileOutcomeRules>,
    /// What a defeat in these rooms leaves. Absent: the world's spoils.
    #[serde(default)]
    defeat_spoils: Option<crate::loot::DefeatSpoilsRule>,
}

/// One game's rules for its own rooms, lowered from its pack.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomRules {
    pub death: Option<DeathRules>,
    pub strike_weight: Option<StrikeWeightRules>,
    pub landing_lag: Option<LandingLagRules>,
    pub combat: Option<CombatRules>,
    pub dormancy: Option<DormancyRule>,
    pub corpses: Option<Corpse>,
    pub kill_beat: Option<KillBeat>,
    pub death_look: Option<DeathLook>,
    pub death_fee: Option<DeathFee>,
    pub hit_feel: Option<crate::hit_feel::HitFeelRules>,
    pub feel: Option<crate::feel::RoomFeel>,
    pub fireball: Option<FireballFlight>,
    pub body_contact: Option<BodyContact>,
    pub body_queries: Option<crate::extension::body_query::BodyQueryLimits>,
    pub body_contact_events: Option<crate::extension::contact::ContactFactsLimits>,
    pub hit_receptions: Option<crate::rules::HitReceptionRules>,
    pub projectile_outcomes: Option<crate::rules::ProjectileOutcomeRules>,
    pub defeat_spoils: Option<crate::loot::DefeatSpoilsRule>,
}

impl AuthoredRoomRules {
    /// Each value the runtime cannot use, named by its field.
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if let Some(seconds) = self.replay_level_after_death_s {
            if !(seconds.is_finite() && seconds >= 0.0) {
                problems.push(format!(
                    "`replay_level_after_death_s` is {seconds}; it is seconds, finite and not negative"
                ));
            }
        }
        if let Some(seconds) = self.recovery_wait_s {
            if !(seconds.is_finite() && seconds >= 0.0) {
                problems.push(format!(
                    "`recovery_wait_s` is {seconds}; it is seconds, finite and not negative"
                ));
            }
        }
        if let Some(damage) = self.heavy_hit_damage {
            if damage < 1 {
                problems.push(format!(
                    "`heavy_hit_damage` is {damage}; a hit that deals no damage cannot land heavy, so it is at least 1"
                ));
            }
        }
        if let Some(share) = self.landing_lag_share {
            if !(share.is_finite() && share >= 0.0) {
                problems.push(format!(
                    "`landing_lag_share` is {share}; it multiplies each move's landing lag, so it is finite and not negative"
                ));
            }
        }
        if let Some(combat) = &self.combat {
            problems.extend(combat_problems(combat));
        }
        if let Some(beat) = self.kill_beat {
            if !beat.is_usable() {
                problems.push(format!(
                    "`kill_beat` is {beat:?}; its freeze is seconds and its shake pixels, each finite and not negative, and each number of its pace is more than 0"
                ));
            }
        }
        if let Some(feel) = &self.hit_feel {
            problems.extend(feel.problems());
        }
        if let Some(feel) = &self.feel {
            problems.extend(feel.problems());
        }
        if let Some(fee) = &self.death_fee {
            if fee.coins < 1 {
                problems.push(format!(
                    "`death_fee` is {} coins; a fee takes at least 1 (to charge nothing, leave the field out)",
                    fee.coins
                ));
            }
        }
        if let Some(radius) = self.hostile_wake_radius {
            if !(radius.is_finite() && radius > 0.0) {
                problems.push(format!(
                    "`hostile_wake_radius` is {radius}; it is a distance, finite and more than 0 \
                     (to let no brain sleep, leave the field out)"
                ));
            }
        }
        if let Some(radius) = self.wanderer_wake_radius {
            if !(radius.is_finite() && radius > 0.0) || self.hostile_wake_radius.is_none() {
                problems.push(format!(
                    "`wanderer_wake_radius` is {radius}; it is a distance, finite and more than 0, \
                     in a game that states `hostile_wake_radius`"
                ));
            }
        }
        if let Some(contact) = self.body_contact {
            if !(contact.resistance.is_finite() && (0.0..=1.0).contains(&contact.resistance)) {
                problems.push("`body_contact.resistance` must be finite and in 0..=1".into());
            }
        }
        if let Some(fireball) = &self.fireball {
            problems.extend(fireball.problems());
        }
        if let Some(limits) = self.body_queries { problems.extend(limits.problems()); }
        if let Some(limits) = self.body_contact_events { problems.extend(limits.problems()); }
        if let Some(limits) = &self.hit_receptions { problems.extend(limits.problems()); }
        if let Some(limits) = &self.projectile_outcomes { problems.extend(limits.problems()); }
        problems
    }

    fn lowered(&self) -> RoomRules {
        RoomRules {
            death: match (self.replay_level_after_death_s, self.recovery_wait_s) {
                (None, None) => None,
                (replay, wait) => Some(DeathRules {
                    recovery_wait: wait.unwrap_or(0.0),
                    ..replay.map_or_else(DeathRules::default, DeathRules::replay_level_after)
                }),
            },
            strike_weight: self.heavy_hit_damage.map(StrikeWeightRules::heavy_at),
            landing_lag: self.landing_lag_share.map(LandingLagRules::scaled_by),
            combat: self.combat,
            dormancy: self.hostile_wake_radius.map(|hostile_wake_radius| DormancyRule {
                hostile_wake_radius,
                wanderer_wake_radius: self.wanderer_wake_radius,
            }),
            corpses: self.corpses,
            kill_beat: self.kill_beat,
            death_look: self.death_look,
            death_fee: self.death_fee.clone(),
            hit_feel: self.hit_feel,
            feel: self.feel,
            fireball: self.fireball,
            body_contact: self.body_contact,
            body_queries: self.body_queries,
            body_contact_events: self.body_contact_events,
            hit_receptions: self.hit_receptions.clone(),
            projectile_outcomes: self.projectile_outcomes.clone(),
            defeat_spoils: self.defeat_spoils,
        }
    }
}

/// Each value of a `combat` block that the runtime cannot use, named by its
/// field. Every number in it is a length of time, a speed, an angle, a rate
/// or a multiplier, so each is finite and not negative; a share is also at
/// most 1.
fn combat_problems(combat: &CombatRules) -> Vec<String> {
    let mut problems = Vec::new();
    let mut amount = |field: &str, value: Option<f32>| {
        if let Some(value) = value {
            if !(value.is_finite() && value >= 0.0) {
                problems.push(format!("`combat.{field}` is {value}; it is finite and not negative"));
            }
        }
    };
    amount("di_max_angle", Some(combat.di_max_angle));
    amount("knockback_growth", Some(combat.knockback_growth));
    amount("meteor_lock_time", Some(combat.meteor_lock_time));
    amount("rage_per_damage", Some(combat.rage_per_damage));
    amount("rage_max_scale", Some(combat.rage_max_scale));
    amount("stale_step", Some(combat.stale_step));
    amount("stale_floor", Some(combat.stale_floor));
    amount("stale_knockback_influence", combat.stale_knockback_influence);
    amount("victim_percent_knockback_scale", combat.victim_percent_knockback_scale);
    amount("base_knockback_scale", combat.base_knockback_scale);
    amount("art_hit_area_min", combat.art_hit_area_min);
    amount("crouch_cancel_scale", Some(combat.crouch_cancel_scale));
    amount("hit_repeat_window_scale", Some(combat.hit_repeat_window_scale));
    amount("grab_hold_base_seconds", Some(combat.grab_hold_base_seconds));
    amount("grab_hold_per_damage", Some(combat.grab_hold_per_damage));
    amount("grab_hold_max_seconds", Some(combat.grab_hold_max_seconds));
    amount("grab_mash_seconds", Some(combat.grab_mash_seconds));
    amount("clank_damage_window", Some(combat.clank_damage_window));
    amount("clank_rebound_speed", Some(combat.clank_rebound_speed));
    amount("bark_chance", combat.bark_chance);
    amount("ledge_trump_pop", combat.ledge_trump_pop);
    amount("ledge_trump_lockout", combat.ledge_trump_lockout);
    if let Some(rule) = combat.sakurai_angle {
        amount("sakurai_angle.flat_below", Some(rule.flat_below));
        amount("sakurai_angle.full_at", Some(rule.full_at));
        amount("sakurai_angle.angle_deg", Some(rule.angle_deg));
    }
    if let Some(curve) = combat.growth_base {
        amount("growth_base.pivot", Some(curve.pivot));
        amount("growth_base.exponent", Some(curve.exponent));
        amount("growth_base.ceiling", Some(curve.ceiling));
    }
    for (field, share) in [
        ("stale_floor", Some(combat.stale_floor)),
        ("stale_knockback_influence", combat.stale_knockback_influence),
        ("bark_chance", combat.bark_chance),
    ] {
        if let Some(share) = share.filter(|share| *share > 1.0) {
            problems.push(format!("`combat.{field}` is {share}; it is a share, at most 1"));
        }
    }
    problems
}

struct RoomRulesSchema;

impl ContentSchemaHandler for RoomRulesSchema {
    fn check(&self, facet: &FacetSource<'_>, out: &mut FacetOutcome) {
        let authored = match facet.parse::<AuthoredRoomRules>() {
            Ok(authored) => authored,
            Err(diagnostic) => {
                out.report(diagnostic);
                return;
            }
        };
        let id = facet.content_id_in(ROOM_RULES_SCHEMA, "rules");
        out.define(id.clone(), format!("{authored:?}"));
        for problem in authored.problems() {
            out.report(
                facet
                    .diagnostic(DiagnosticCode::MalformedSource, problem)
                    .about(id.clone()),
            );
        }
        if !out.failed() {
            out.lower(authored.lowered());
        }
    }
}

/// The validated rules, or `None` when the pack has no `room_rules` source.
pub fn lowered_room_rules(pack: &ambition_content_pack::PreparedContentPack) -> Option<&RoomRules> {
    pack.lowered::<RoomRules>(&SchemaId::new(ROOM_RULES_SCHEMA))
}

pub fn room_rules_schema() -> SchemaRegistration {
    SchemaRegistration {
        id: SchemaId::new(ROOM_RULES_SCHEMA),
        version: ROOM_RULES_VERSION,
        capability: CapabilityId::new(ROOM_RULES_CAPABILITY),
        disposition: RuntimeDisposition::Runtime,
        doc: "One game's rules for its own rooms: the death replay, the heavy-hit line, \
              the landing-lag share, the combat rules, the hostile wake radius, how the \
              fireball flies and what a defeat leaves. An absent field declares nothing.",
        handler: Arc::new(RoomRulesSchema),
    }
}

/// Declare each rule that `rules` states, for the rooms of `scope`.
pub fn declare_room_rules(app: &mut App, scope: RulesScope, rules: RoomRules) {
    state_room_rules(app.world_mut(), scope, rules, Statement::Declare);
}

/// Replace this scope's declaration of each rule with what `rules` states. A
/// rule that `rules` does not state is removed from the scope: absent in the
/// candidate means remove, as for every family a reload publishes.
pub fn restate_room_rules(world: &mut World, scope: RulesScope, rules: Option<&RoomRules>) {
    state_room_rules(world, scope, rules.cloned().unwrap_or_default(), Statement::Restate);
}

#[derive(Clone, Copy)]
enum Statement {
    /// A stated rule is declared (a scope another owner declared is refused);
    /// an absent one declares nothing.
    Declare,
    /// Every rule is replaced; an absent one is withdrawn.
    Restate,
}

/// Each rule of the file, stated one way. The destructuring is exhaustive, so
/// a new field of `RoomRules` is stated here, for both roads, or the crate
/// does not build.
fn state_room_rules(world: &mut World, scope: RulesScope, rules: RoomRules, statement: Statement) {
    fn state<T: std::fmt::Debug + Send + Sync + 'static>(
        world: &mut World,
        scope: RulesScope,
        rule: Option<T>,
        statement: Statement,
    ) {
        let declared = &mut *world.get_resource_or_insert_with(DeclaredRules::<T>::default);
        match statement {
            Statement::Declare => {
                if let Some(rule) = rule {
                    declared.declare(scope, rule);
                }
            }
            Statement::Restate => declared.restate(scope, rule),
        }
    }
    let RoomRules {
        death,
        strike_weight,
        landing_lag,
        combat,
        dormancy,
        corpses,
        kill_beat,
        death_look,
        death_fee,
        hit_feel,
        feel,
        body_queries,
        body_contact_events,
        hit_receptions,
        projectile_outcomes,
        body_contact,
        fireball,
        defeat_spoils,
    } = rules;
    state(world, scope, death, statement);
    state(world, scope, strike_weight, statement);
    state(world, scope, landing_lag, statement);
    state(world, scope, combat, statement);
    state(world, scope, dormancy, statement);
    state(world, scope, corpses, statement);
    state(world, scope, kill_beat, statement);
    state(world, scope, death_look, statement);
    state(world, scope, death_fee, statement);
    state(world, scope, hit_feel, statement);
    state(world, scope, feel, statement);
    state(world, scope, body_queries, statement);
    state(world, scope, body_contact_events, statement);
    state(world, scope, hit_receptions, statement);
    state(world, scope, projectile_outcomes, statement);
    state(world, scope, body_contact, statement);
    state(world, scope, fireball, statement);
    state(world, scope, defeat_spoils, statement);
}

#[cfg(test)]
mod tests;
