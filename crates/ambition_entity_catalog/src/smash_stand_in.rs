//! Authored payloads for bodies that stand in for a fighter.
//! `ambition_fighter_specials::stand_in` makes them, ends them and lets them act.

use serde::{Deserialize, Serialize};

/// Make a body that stands in for the fighter.
pub const STAND_IN: &str = "smash.stand_in";
/// Change places with the nearest stand-in.
pub const TRADE_PLACES: &str = "smash.trade_places";
/// Every stand-in and the fighter strike each foe beside them, together.
pub const QUORUM: &str = "smash.quorum";

/// Authored parameters of one stand-in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandInParams {
    /// The catalog row of the body.
    pub character: String,
    /// How long it stays, in world seconds.
    pub seconds: f32,
    /// How many may be out for one fighter. A new one past this ends the oldest.
    #[serde(default = "one")]
    pub most: u32,
    /// Forward from the fighter, in pixels.
    #[serde(default)]
    pub forward: f32,
    /// It walks ahead at this speed and strikes the first foe it meets, unless the move was held.
    #[serde(default)]
    pub walk_speed: f32,
    /// The damage of that strike.
    #[serde(default)]
    pub walk_damage: i32,
    /// The part of its damage with which it repeats each ground attack of its fighter. `0.0` repeats nothing.
    #[serde(default)]
    pub echo: f32,
    /// How long it holds a foe who breaks it by hand.
    #[serde(default)]
    pub break_holds_s: f32,
    /// After it ends, its fighter cannot make the next one for this long.
    #[serde(default)]
    pub rest_s: f32,
    /// The effect at its place when it comes and when it goes.
    #[serde(default)]
    pub vfx: String,
    /// The size of `vfx`.
    #[serde(default = "plain_size")]
    pub vfx_scale: f32,
    /// It has the fighter's own name over it, in her colour, so nobody can tell.
    #[serde(default)]
    pub takes_name: bool,
}

fn one() -> u32 {
    1
}

fn plain_size() -> f32 {
    1.0
}

/// Authored parameters of a change of places.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TradePlacesParams {
    /// The stand-in ends with the trade.
    #[serde(default)]
    pub ends_it: bool,
    /// The effect at both places.
    #[serde(default)]
    pub vfx: String,
    /// With no stand-in out, leave this one.
    #[serde(default)]
    pub or_leave: Option<StandInParams>,
}

/// Authored parameters of a count. Each list is by votes: one, two, three.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuorumParams {
    /// A foe this near to a voter gets its vote.
    pub radius: f32,
    /// Empty for the call before the count, which only shows the effect.
    #[serde(default)]
    pub damage: Vec<i32>,
    /// Shares of the victim's own launch.
    #[serde(default)]
    pub knockback: Vec<f32>,
    /// The effect at each voter.
    #[serde(default)]
    pub vfx: String,
}

fn stand_in_problem(typed: &StandInParams) -> Option<String> {
    if typed.character.trim().is_empty() {
        Some("a stand-in needs a character".into())
    } else if !(typed.seconds > 0.0 && typed.seconds <= 12.0) {
        Some(format!("seconds {} is not in 0..=12", typed.seconds))
    } else if !(1..=3).contains(&typed.most) {
        Some(format!("most {} is not in 1..=3", typed.most))
    } else if !(0.0..=1.0).contains(&typed.echo) {
        Some(format!("echo {} is not a part of the damage", typed.echo))
    } else {
        None
    }
}

/// Hydrate and validate a stand-in.
pub fn check_stand_in_params(params: &crate::ParamValue) -> Result<(), String> {
    let typed: StandInParams = params.hydrate().map_err(|error| error.to_string())?;
    stand_in_problem(&typed).map_or(Ok(()), Err)
}

/// Hydrate and validate a change of places.
pub fn check_trade_places_params(params: &crate::ParamValue) -> Result<(), String> {
    let typed: TradePlacesParams = params.hydrate().map_err(|error| error.to_string())?;
    typed.or_leave.as_ref().and_then(stand_in_problem).map_or(Ok(()), Err)
}

/// Hydrate and validate a count.
pub fn check_quorum_params(params: &crate::ParamValue) -> Result<(), String> {
    let typed: QuorumParams = params.hydrate().map_err(|error| error.to_string())?;
    if typed.radius > 0.0 && typed.damage.len() == typed.knockback.len() {
        Ok(())
    } else {
        Err("a count needs a radius, and a damage and a knockback for each number of votes".into())
    }
}

/// The characters that a stand-in effect names.
pub fn stand_in_character_refs(effect: &crate::EffectRef) -> Vec<String> {
    effect.params.hydrate::<StandInParams>().map(|typed| vec![typed.character]).unwrap_or_default()
}

/// The characters that a change of places names.
pub fn trade_places_character_refs(effect: &crate::EffectRef) -> Vec<String> {
    effect.params.hydrate::<TradePlacesParams>().ok().and_then(|typed| typed.or_leave).map(|typed| vec![typed.character]).unwrap_or_default()
}
