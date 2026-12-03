//! Dev checks of `crate::the_history_dimension`: run when you change the rooms, people or levers of the History dimension.

#![allow(unused_imports)]

use std::collections::BTreeSet;
use crate::common::{base, fixed_60hz_room_options};
use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::ldtk_map::LdtkProject;
use crate::common::world::{a_session_in, talk};
use crate::the_history_dimension::*;

/// Drop through the coast passage. Jump back up to the peninsula.
#[test]
#[ignore = "dev check: change the rooms, people or levers of the History dimension"]
fn the_mammoth_steppe_coast_reaches_sahul_and_back() {
    const STEPPE: &str = "history_mammoth_steppe";
    const SAHUL: &str = "history_sahul";
    const HATCH_CENTER_X: f32 = 2148.0;
    let mut sim = room(STEPPE);
    let half_height = sim.observation().player_size.1 * 0.5;
    sim.teleport_player((HATCH_CENTER_X, 1216.0 - half_height));
    settle(&mut sim);

    for (target, move_y) in [(SAHUL, 1.0), (STEPPE, 0.0)] {
        let crossed = (0..300).any(|tick| {
            let jump = sim.observation().on_ground && tick % 12 == 0;
            sim.step(AgentAction { move_y, jump, jump_held: true, ..base() }).active_room == target
        });
        assert!(crossed, "reach {target}: {:?}", sim.observation().player_pos);
        let landed = (0..90).any(|_| sim.step(base()).on_ground);
        assert_eq!(sim.observation().active_room, target);
        assert!(landed, "land in {target}: {:?}", sim.observation().player_pos);
    }

    let climbed = (0..600).any(|tick| {
        let observation = sim.observation();
        if observation.on_ground && observation.player_pos.1 < 1216.0 {
            return true;
        }
        let move_x = ((HATCH_CENTER_X - observation.player_pos.0) / 16.0).clamp(-1.0, 1.0);
        let jump = observation.on_ground && tick % 12 == 0;
        sim.step(AgentAction { move_x, jump, jump_held: true, ..base() });
        false
    });
    assert!(climbed, "reach the peninsula: {:?}", sim.observation().player_pos);
}


#[test]
#[ignore = "dev check: change the rooms, people or levers of the History dimension"]
fn each_room_of_the_history_dimension_places_its_cast() {
    for &(id, cast) in CAST {
        let mut sim = room(id);
        for (kind, count) in cast {
            assert_eq!(wearing(&mut sim, kind), *count, "`{id}` places {count} `{kind}`");
        }
    }
}


/// The crescent's canal has no bridge until the sluice is opened; then the
/// two reed bundles stand over it.
#[test]
#[ignore = "dev check: change the rooms, people or levers of the History dimension"]
fn the_sluice_raises_the_reed_bridge_over_the_canal() {
    const BUNDLES: [&str; 2] = ["history_reed_bridge_0", "history_reed_bridge_1"];
    let mut sim = room("history_fertile_crescent");
    for bundle in BUNDLES {
        assert!(!stands(&mut sim, bundle), "`{bundle}` is not there before the sluice: {:?}", standing(&mut sim));
    }
    press(&mut sim, "history_sluice");
    settle(&mut sim);
    for bundle in BUNDLES {
        assert!(stands(&mut sim, bundle), "with the sluice open, `{bundle}` spans the canal: {:?}", standing(&mut sim));
    }
}


/// The stoa gate stands until the traveller knows that they know nothing
/// (the flag Socratease's answer sets).
#[test]
#[ignore = "dev check: change the rooms, people or levers of the History dimension"]
fn knowing_nothing_opens_the_stoa_gate() {
    let mut sim = room("history_classical_shore");
    assert!(stands(&mut sim, "history_stoa_gate"), "the stoa gate stands at first: {:?}", standing(&mut sim));
    set_flag(&mut sim, "history_knows_nothing");
    settle(&mut sim);
    assert!(!stands(&mut sim, "history_stoa_gate"), "knowing nothing, the stoa gate is open: {:?}", standing(&mut sim));
}


/// Each lever gate stands until its lever is pulled: the thorn boma in the
/// Cradle (the first fire), the trilithon (the solstice), the bronze gate
/// of the Shang court (the oracle bone) and the ballcourt gate of the Maya
/// city (the stone ring).
#[test]
#[ignore = "dev check: change the rooms, people or levers of the History dimension"]
fn each_lever_opens_its_gate() {
    for (id, lever, gate) in [
        ("history_cradle", "history_first_fire", "history_thorn_boma"),
        ("history_megalith_builders", "history_solstice", "history_trilithon_gate"),
        ("history_shang_court", "history_oracle_bone", "history_bronze_gate"),
        ("history_maya_city", "history_ballcourt_ring", "history_ballcourt_gate"),
    ] {
        let mut sim = room(id);
        assert!(stands(&mut sim, gate), "`{gate}` stands at first: {:?}", standing(&mut sim));
        press(&mut sim, lever);
        settle(&mut sim);
        assert!(!stands(&mut sim, gate), "after `{lever}`, `{gate}` is open: {:?}", standing(&mut sim));
    }
}


/// The citadel gate of the Indus cities stands until the traveller has the
/// unicorn seal (the flag of the pickup on the granary roof).
#[test]
#[ignore = "dev check: change the rooms, people or levers of the History dimension"]
fn the_unicorn_seal_opens_the_citadel() {
    let mut sim = room("history_indus_cities");
    assert!(stands(&mut sim, "history_seal_gate"), "the citadel gate stands at first: {:?}", standing(&mut sim));
    set_flag(&mut sim, "history_unicorn_seal");
    settle(&mut sim);
    assert!(!stands(&mut sim, "history_seal_gate"), "with the seal, the citadel gate is open: {:?}", standing(&mut sim));
}


/// The two roads through the Great Wall. At first the gate stands and there
/// is no scaffold. Genghis Can's yes opens the gate and puts up no scaffold;
/// Genghis Can't's maybe puts up the scaffold.
#[test]
#[ignore = "dev check: change the rooms, people or levers of the History dimension"]
fn each_brother_at_the_great_wall_opens_his_own_road() {
    const SCAFFOLD: [&str; 3] = ["history_wall_scaffold_0", "history_wall_scaffold_1", "history_wall_scaffold_2"];
    let gate = "gated_lock:history_wall_gate";
    let scaffold = |standing: &BTreeSet<String>| SCAFFOLD.iter().filter(|plank| standing.contains(&format!("gated_lock:{plank}"))).count();

    let mut app = a_session_in("history_mongol_steppe");
    let first = standing_in(app.world_mut());
    assert!(first.contains(gate), "the Wall's gate stands at first: {first:?}");
    assert_eq!(scaffold(&first), 0, "no scaffold at first: {first:?}");

    assert_eq!(talk(&mut app, "npc_genghis_can", "Open the gate."), "Open the gate.");
    for _ in 0..10 {
        app.update();
    }
    let after_can = standing_in(app.world_mut());
    assert!(!after_can.contains(gate), "after Genghis Can's yes the gate is open: {after_can:?}");
    assert_eq!(scaffold(&after_can), 0, "his yes puts up no scaffold: {after_can:?}");

    assert_eq!(talk(&mut app, "npc_genghis_cant", "Is there another way?"), "Is there another way?");
    for _ in 0..10 {
        app.update();
    }
    let after_cant = standing_in(app.world_mut());
    assert_eq!(scaffold(&after_cant), SCAFFOLD.len(), "after Genghis Can't's maybe the scaffold stands: {after_cant:?}");
}


/// The factory gate stands until the boiler in the cotton mill is stoked.
#[test]
#[ignore = "dev check: change the rooms, people or levers of the History dimension"]
fn the_mills_boiler_opens_the_factory_gate() {
    let mut street = room("history_industrial_age");
    assert!(stands(&mut street, "history_factory_gate"), "the factory gate stands at first: {:?}", standing(&mut street));

    let mut sim = room("history_cotton_mill");
    press(&mut sim, "history_boiler");
    assert_eq!(crate::common::walk_through_the_door_to(&mut sim, "history_industrial_age"), "history_industrial_age");
    settle(&mut sim);
    assert!(!stands(&mut sim, "history_factory_gate"), "with the engine running, the factory gate is open: {:?}", standing(&mut sim));
}


/// The two vigils keep their store rooms shut until they are over.
#[test]
#[ignore = "dev check: change the rooms, people or levers of the History dimension"]
fn the_vigils_keep_their_store_rooms_shut() {
    for (id, grille) in [("history_pyramid_tomb", "history_pyramid_tomb_store_grille"), ("history_colosseum", "history_colosseum_store_grille")] {
        let mut sim = room(id);
        assert!(stands(&mut sim, grille), "`{grille}` stands before the vigil: {:?}", standing(&mut sim));
    }
}
