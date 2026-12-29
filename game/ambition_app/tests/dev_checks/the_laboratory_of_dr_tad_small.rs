//! Dr. Tad Small's laboratory, past the Bamboo Pass
//! (`game/ambition_map_assets/ambition_content/generators/tad_lab/make_specs.py`),
//! walked by keys with the base kit.

use ambition_platformer2d::engine_core as ae;

use crate::common::walk::{the_base_kit, Keys};
use crate::common::world::{a_session_in, clear_the_foes, go, go_to, talk};

const PASS: &str = "ninja_bamboo_pass";
const CRAG: &str = "tad_crag";
const LAB: &str = "tad_laboratory";
const HANGAR: &str = "tad_hangar";

/// The pass, the crag, the front door, the floor of the laboratory, the hangar,
/// and the scrap chute out to the crag again.
#[test]
#[ignore = "dev check: change the rooms of Dr. Tad Small"]
fn the_three_rooms_are_a_loop() {
    let mut app = a_session_in(PASS);
    the_base_kit(&mut Keys::new(&mut app));
    clear_the_foes(&mut app);
    go(&mut app, CRAG, Some("pass_east"));
    go(&mut app, LAB, Some("crag_front_door"));
    go(&mut app, HANGAR, Some("lab_low"));
    go(&mut app, CRAG, Some("hangar_chute"));
    go(&mut app, PASS, Some("crag_west"));
}

/// Up his face: the rocks, the moustache, the strap of the goggles, the dome.
#[test]
#[ignore = "dev check: change the rooms of Dr. Tad Small"]
fn the_front_of_the_laboratory_is_climbed() {
    let mut app = a_session_in(CRAG);
    the_base_kit(&mut Keys::new(&mut app));
    go_to(&mut app, ae::Vec2::new(1100.0, 588.0), "the moustache");
    go_to(&mut app, ae::Vec2::new(1040.0, 348.0), "the top of the dome");
}

/// The high road goes over the coils to the gantry, and Tad is there with his
/// remote control and his opinions.
#[test]
#[ignore = "dev check: change the rooms of Dr. Tad Small"]
fn the_high_road_goes_to_the_gantry_and_to_tad() {
    let mut app = a_session_in(LAB);
    the_base_kit(&mut Keys::new(&mut app));
    go(&mut app, HANGAR, Some("lab_high"));
    talk(&mut app, "npc_pirate_tad_small", "What is that?");
}
