//! One strike on one body, whoever drives it.
//!
//! The road of the player and the road of the creatures both come here. A road
//! brings the body ([`ReceivingBody`]) and says how its kind of body takes a
//! strike ([`StrikeTerms`]); a rule about what a strike meets is written here.
//!
//! What stays apart, because the bodies differ:
//! - The player's difficulty is a multiplier, and only its god mode protects
//!   its life. A creature's mortality tree and floors answer for its life.
//! - A creature can turn blows (`TurnsBlows`), refuse a fight, and speak.
//! - The defeat of a creature is a fact for its room (`DefeatCommitted`). The
//!   death of a player goes to its session's death rules.

use ambition_characters::actor::{BodyCombat, BodyHealth};
use ambition_characters::equipment::WornEquipment;
use ambition_combat::feel::FeelTuning;
use ambition_platformer2d_core as ae;

use crate::{
    block_hitlag, resolve_body_hit, resolve_capture_damage, BodyHitFeel, BodyHitResolution, GuardUnderFire,
    HitMortality, WalletArmor,
};

/// How long the pause is when worn armor or a wallet absorbs a hit.
const ABSORBED_HITSTOP_S: f32 = 0.070;

/// The body that a strike reached, and its defenses.
pub struct ReceivingBody<'a> {
    pub combat: &'a mut BodyCombat,
    pub health: Option<&'a mut BodyHealth>,
    pub armor: Option<&'a mut WornEquipment>,
    pub wallet_shield: Option<WalletArmor<'a>>,
    pub shield: &'a mut ae::BodyShieldState,
    pub shield_tuning: ae::ShieldTuning,
    pub kinematics: &'a mut ae::BodyKinematics,
    pub gravity_dir: ae::Vec2,
    /// The published maneuver fact (`BodyMotionFacts::evading`).
    pub evading: bool,
}

/// What a landed strike does to the body's window against repeated hits. The
/// seconds are scaled by the match's `hit_repeat_window_scale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RepeatWindow {
    /// Mercy after each attack. The pulses of one use of a move are one attack,
    /// so the window that the first one opens does not hold off the rest.
    Mercy { seconds: f32 },
    /// Only against a hit with no ledger of its own (a body's contact, a
    /// hazard). A move keeps a ledger for each pulse, so its strike opens none.
    Unledgered { seconds: f32 },
    /// The body takes each blow.
    None,
}

/// How this kind of body takes this strike.
#[derive(Clone, Copy, Debug)]
pub struct StrikeTerms {
    /// The damage before `multiplier`, after the factors and floors of the road.
    pub damage: i32,
    pub multiplier: f32,
    pub mortality: HitMortality,
    /// Where the strike touched.
    pub impact: ae::Vec2,
    /// The attacker is a heavy body: a block holds for longer.
    pub heavy_attacker: bool,
    pub window: RepeatWindow,
    /// The damage blink.
    pub hit_flash: f32,
    /// The blink of a blocked hit; zero leaves it as it is.
    pub block_hit_flash: f32,
    /// A block holds off the next hit for at least this.
    pub block_window: f32,
}

/// Resolve `event` on `body`.
pub fn receive_strike(
    event: &ambition_combat::HitEvent,
    body: ReceivingBody<'_>,
    terms: StrikeTerms,
    feel: &FeelTuning,
) -> BodyHitResolution {
    let ReceivingBody {
        combat, health, armor, wallet_shield, shield, shield_tuning, kinematics, gravity_dir, evading,
    } = body;
    let strike_use = event.strike_use();
    let mercy = matches!(terms.window, RepeatWindow::Mercy { .. });
    if mercy && strike_use == Some(combat.damage_invuln_use) {
        combat.damage_invuln_timer = 0.0;
    }
    let resolution = if event.mode == ambition_combat::HitMode::Capture {
        resolve_capture_damage(health, terms.damage, terms.mortality)
    } else {
        let (facing, pos, size) = (kinematics.facing, kinematics.pos, kinematics.size());
        let window = match terms.window {
            RepeatWindow::Mercy { seconds } => seconds,
            RepeatWindow::Unledgered { seconds } if event.attacker_move_instance.is_none() => seconds,
            RepeatWindow::Unledgered { .. } | RepeatWindow::None => 0.0,
        };
        resolve_body_hit(
            event.knockback.as_ref().map_or(Default::default(), |hit| hit.reaction),
            combat,
            health,
            armor,
            wallet_shield,
            GuardUnderFire::offered_to(event.knockback.as_ref(), shield, shield_tuning, &mut kinematics.vel, size),
            facing,
            pos,
            event.guard_position(terms.impact, gravity_dir),
            gravity_dir,
            terms.damage,
            terms.multiplier,
            terms.mortality,
            BodyHitFeel {
                hit_flash: terms.hit_flash,
                damage_invuln_time: window * feel.hit_repeat_window_scale,
                block_hit_flash: terms.block_hit_flash,
                block_invuln_floor: terms.block_window,
                armor_hitstop_time: ABSORBED_HITSTOP_S,
                block_hitlag_s: block_hitlag(feel, event.damage, event.properties.hitlag_scale, terms.heavy_attacker),
            },
            evading,
            event.source.is_the_worlds_kill(),
        )
    };
    if mercy {
        match resolution {
            BodyHitResolution::Damaged { damage, .. } if damage > 0 => {
                combat.damage_invuln_use = strike_use.unwrap_or(0);
            }
            // Armor and the wallet absorb a whole attack, so the window that
            // they open stands against the rest of its pulses too.
            BodyHitResolution::Armored | BodyHitResolution::WalletShielded { .. } => {
                combat.damage_invuln_use = 0;
            }
            _ => {}
        }
    }
    resolution
}
