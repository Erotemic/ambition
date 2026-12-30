//! Authored payload for hiding a body for a moment.
//! The module holds the engine's status `ambition.concealed` on the body and lets go of it.

use serde::{Deserialize, Serialize};

/// The authored effect key.
pub const CONCEAL: &str = "smash.conceal";

/// Authored parameters of one concealment.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConcealParams {
    /// The longest time that the body stays hidden. `0.0` shows it now.
    pub seconds: f32,
    /// Stay hidden after this move ends, until the body starts another move. If false, the end of the move shows the body.
    #[serde(default)]
    pub outlasts_move: bool,
}

/// No body stays hidden for longer: on one shared screen that is only annoying.
pub const LONGEST_S: f32 = 1.5;

/// Hydrate and validate a concealment.
pub fn check_conceal_params(params: &crate::ParamValue) -> Result<(), String> {
    let typed: ConcealParams = params.hydrate().map_err(|error| error.to_string())?;
    if (0.0..=LONGEST_S).contains(&typed.seconds) {
        Ok(())
    } else {
        Err(format!("seconds {} is not in 0.0..={LONGEST_S}", typed.seconds))
    }
}
