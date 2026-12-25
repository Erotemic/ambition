//! Authored payload for a special that changes its fighter's form: a fighter
//! with two looks, each with its own kit and body (Oiler and his max-power
//! form), swaps between them with a move, as a platform fighter's
//! transforming character does.

use serde::{Deserialize, Serialize};

/// The authored effect key. Namespaced like every other smash technique.
pub const CHANGE_FORM: &str = "smash.change_form";

/// Authored parameters of one change of form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeFormParams {
    /// The catalog row the fighter wears after the move: a look of its own
    /// character. The engine refuses any other row
    /// (`ambition.body.change_form`).
    pub into: String,
    /// A CPU can use this form when its damage reaches this value.
    /// Omit the value for manual changes, such as the return to a light form.
    #[serde(default)]
    pub cpu_at_damage: u32,
    /// If true, toggle an art-only skin of the current form.
    #[serde(default)]
    pub toggle_skin: bool,
}

/// The domain rule for a change of form's params.
pub fn check_change_form_params(params: &crate::ParamValue) -> Result<(), String> {
    let typed: ChangeFormParams = params.hydrate().map_err(|error| error.to_string())?;
    if typed.into.trim().is_empty() {
        return Err("`into` names no character: the move would change the fighter into nothing".into());
    }
    Ok(())
}

/// The character a change of form names, so admission checks it is a
/// character of the catalog. Malformed params name none: their hydration is
/// checked by [`check_change_form_params`].
pub fn change_form_character_refs(effect: &crate::EffectRef) -> Vec<String> {
    effect.params.hydrate::<ChangeFormParams>().map(|params| vec![params.into]).unwrap_or_default()
}
