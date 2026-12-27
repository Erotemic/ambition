//! The Bamboo Pass: out of the Ninja Village, east of the cedar forest
//! (`game/ambition_map_assets/ambition_content/generators/ninja_village/make_specs.py`).
//!
//! Jon (2026-10-30): "out of town zones with enemies", joined by side exits.
//! The player starts at the pass's west end, walks by keys west into the
//! forest, and back east out to the pass. In the forest, Moriyama the
//! charcoal burner talks at his kiln.

use ambition_platformer2d::engine_core as ae;

use crate::common::walk::{the_base_kit, Keys};
use crate::common::world::{a_session_in, clear_the_foes, go, go_to, talk};

const PASS: &str = "ninja_bamboo_pass";
const FOREST: &str = "ninja_village_forest";
const GROTTO: &str = "ninja_falls_grotto";

#[test]
#[ignore = "dev check: change the rooms or people of the Bamboo Pass"]
fn the_bamboo_pass_lies_east_of_the_cedar_forest_by_its_side_exit() {
    let mut app = a_session_in(PASS);
    go(&mut app, FOREST, Some("pass_west"));
    go(&mut app, PASS, Some("forest_east"));
}

#[test]
#[ignore = "dev check: change the rooms or people of the Bamboo Pass"]
fn moriyama_burns_charcoal_in_the_cedar_forest() {
    let mut app = a_session_in(FOREST);
    talk(&mut app, "npc_village_moriyama", "What are you burning?");
}

/// Matsuda referees the pass by his tally board, before the first bout.
#[test]
#[ignore = "dev check: change the rooms or people of the Bamboo Pass"]
fn the_pass_referee_keeps_the_count() {
    let mut app = a_session_in(PASS);
    talk(&mut app, "npc_village_matsuda", "What is the board for?");
}

/// The falls are a way. Through them is a grotto, with a chest on the shelf
/// over its pool, and its other end comes out of a hollow stump in the cedar
/// forest: the pass is a loop. Walked with the base kit, both ways round.
#[test]
#[ignore = "dev check: change the falls, the grotto or the hollow stump"]
fn the_falls_lead_through_a_grotto_to_the_cedar_forest() {
    let mut app = a_session_in(PASS);
    the_base_kit(&mut Keys::new(&mut app));
    clear_the_foes(&mut app);
    go(&mut app, GROTTO, Some("secret_pass_falls"));
    go_to(&mut app, ae::Vec2::new(784.0, 264.0), "the shelf over the pool");
    go(&mut app, FOREST, Some("grotto_stump"));
    go(&mut app, GROTTO, Some("secret_forest_stump"));
    go(&mut app, PASS, Some("grotto_falls"));
}
