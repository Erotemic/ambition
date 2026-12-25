//! Named Ambition item-roster / default-inventory registration.
//!
//! Owns inserting the starter [`OwnedItems`] roster (the 24-item catalog's
//! default ownership set). The item enum + metadata still live in
//! `ambition_platformer2d_actor::items`; this module only owns the decision to seed the default
//! inventory as a sandbox resource.
//!
//! NOTE: this is installed from the *presentation* assembly
//! (`app::plugins::install_menu_setup_and_hotkeys`), not from
//! `add_simulation_plugins`, to preserve the exact original insertion
//! point. Headless / RL builds that skip presentation therefore do not
//! seed the starter roster — matching pre-Stage-11 behavior. Moving the
//! insert earlier would change which builds carry `OwnedItems`, so it
//! stays presentation-scoped until that is intentionally revisited.

use bevy::prelude::*;

pub(crate) mod held_visuals;
pub mod thrown_impact;
pub(crate) mod wells;
#[cfg(feature = "render")]
pub(crate) mod wielded_visuals;
pub(crate) mod worn_gear;

/// Installs the starter Ambition item-ownership roster.
pub struct AmbitionItemRosterPlugin;

impl Plugin for AmbitionItemRosterPlugin {
    fn build(&self, app: &mut App) {
        // Presentation-only item art is provider-owned and registered through
        // the reusable render catalog before the visual schedule consumes it.
        #[cfg(feature = "render")]
        wielded_visuals::register(app);
        // Ground/held item prop art (axe / javelin / gun-sword / gauntlet icons)
        // is contributed to the render layer's held-item manifest here; the
        // reusable renderer names none of the asset paths.
        held_visuals::register(app);

        // ⚠ THE ROSTER STATE IS NOT HERE ANY MORE, and this plugin's own former
        // comment is why: *"always-on core state (pickups and dialogue
        // read/write it regardless of which menu renders it)"* — while this
        // plugin is installed from `install_menu_setup_and_hotkeys`. It lives in
        // `AmbitionContentPlugin` now, which every composition installs. What
        // stays here is what actually is presentation: the item ART above.
    }
}
