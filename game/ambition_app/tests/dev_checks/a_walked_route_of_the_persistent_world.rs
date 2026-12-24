#![cfg(feature = "rl_sim")]
//! WORLD-ACCEPTANCE, the walked route: the player goes from the hub to Alice
//! and on to Bob with its own inputs, room by room, and is never put anywhere.
//!
//! Each room is walked by `common::walk::walk_through` (the surface graph
//! for the player's own body, the input `follow_leg` gives, Interact at a
//! door, the shipped room transition), here through the sim harness with an
//! analog stick, the agent's input. The playthrough walks the same road by
//! keys in the shipped App and asserts its facts
//! (`a_playthrough_of_the_persistent_world`).

use ambition_app::rl_sim::AmbitionSim as _;

use crate::common::walk::{walk_through, walk_through_zone, Pad};
use crate::common::{base, fixed_60hz_room_options};

const HUB: &str = "central_hub_complex";

#[test]
#[ignore = "dev check: change the agent's walk from the hub to Alice and Bob"]
fn scroll_lab_shares_a_walkable_edge_with_the_developer_wing() {
    const LAB: &str = "scroll_lab";
    let mut sim = crate::common::fixed_60hz_room_sim(LAB);
    sim.step_n(base(), 30);

    walk_through_zone(&mut Pad::new(&mut sim), HUB, "west_exit")
        .expect("walk west into the developer wing");
    assert_eq!(sim.observation().active_room, HUB);
    walk_through_zone(&mut Pad::new(&mut sim), LAB, "east_exit")
        .expect("walk east back into Scroll Lab");
    assert_eq!(sim.observation().active_room, LAB);
}

#[test]
#[ignore = "dev check: change the agent's walk from the hub to Alice and Bob"]
fn scroll_lab_has_a_return_door_on_the_ledge() {
    let mut sim = crate::common::fixed_60hz_room_sim("scroll_lab");
    sim.step_n(base(), 30);

    walk_through_zone(&mut Pad::new(&mut sim), HUB, "scroll_lab_door")
        .expect("reach the ledge and take the return door");
    assert_eq!(sim.observation().active_room, HUB);
}

/// The rooms from the hub through Garrett's workshop, down the lane past Bob's
/// survey, and on through Hobford to the woods, each through an exit of the
/// room before. The workshop's yard is open before the raid.
const ROUTE_TO_BOB: &[&str] = &["intro_wake_room", "intro_woods"];

/// ⭐ THE PLAYER WALKS FROM THE HUB TO ALICE AND BOB. Each crossing is the shipped
/// room transition, and the body got to each exit by its own movement: the
/// live room changes to each room of the route in turn. No step puts the body
/// anywhere.
#[test]
#[ignore = "dev check: change the agent's walk from the hub to Alice and Bob"]
fn the_player_walks_from_the_hub_to_alice_and_bob() {
    // The workshop's first scene ends in a conversation, which this harness has
    // no input to answer.
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("intro_wake_seen", true);
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(
        fixed_60hz_room_options(HUB).with_save(save),
    )
    .expect("the hub boots");
    sim.step_n(base(), 30);
    for target in ROUTE_TO_BOB {
        let from = sim.observation().active_room.clone();
        let steps = walk_through(&mut Pad::new(&mut sim), target).unwrap_or_else(|why| panic!("`{from}` to `{target}`: {why}"));
        eprintln!("WALKED `{from}` to `{target}` in {steps} steps");
        sim.step_n(base(), 30);
    }
    assert_eq!(sim.observation().active_room, "intro_woods");
}

/// Has the save recorded `encounter` as won?
fn won(world: &bevy::prelude::World, encounter: &str) -> bool {
    world.get_resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().is_some_and(|save| {
        save.data().encounter(encounter) == ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared
    })
}

/// Is `flag` set in the save?
fn flagged(world: &bevy::prelude::World, flag: &str) -> bool {
    world
        .get_resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .is_some_and(|save| save.data().flag(flag))
}

/// Press Interact where the player stands until `flag` is set.
/// The barrier lever in the live clearing: found by its id, not written
/// here, as the gate's precinct moved it once already.
fn barrier_lever(world: &mut bevy::prelude::World) -> ambition_platformer2d::engine_core::Vec2 {
    world
        .query::<(&ambition_platformer2d::combat::components::FeatureId, &ambition_platformer2d::engine_core::geometry::CenteredAabb)>()
        .iter(world)
        .find(|(id, _)| id.as_str() == "hobford_barrier_lever")
        .map(|(_, aabb)| aabb.center)
        .expect("the clearing has the barrier lever")
}

fn interact_until(pad: &mut Pad, flag: &str) -> Result<(), String> {
    use crate::common::walk::{Press, Walker as _};
    for step in 0..240 {
        if flagged(pad.world(), flag) {
            return Ok(());
        }
        pad.step(Press { interact: step % 20 < 2, confirm: step % 10 == 5, ..Press::default() });
    }
    Err(format!("Interact for 240 frames did not set `{flag}`"))
}

/// Check the public road from the woodland to the burial hills. Walk
/// downtown and back at Hobford, then return to the woodland by the road.
#[test]
#[ignore = "dev check: change a public route in Hobford Valley"]
fn the_hobford_public_road_and_mill_are_walkable_both_ways() {
    let mut sim = crate::common::fixed_60hz_room_sim("intro_woods");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    for target in [
        "intro_high_meadow", "hobford_lower_meadow", "intro_hobford", "hobford_downtown",
        "intro_millstream", "hobford_downtown", "intro_hobford", "hobford_east_farm",
        "intro_fell", "intro_moor", "intro_fell", "hobford_east_farm", "intro_hobford",
        "hobford_lower_meadow", "intro_high_meadow", "intro_woods",
    ] {
        let from = sim.observation().active_room.clone();
        let steps = walk_through(&mut Pad::new(&mut sim), target)
            .unwrap_or_else(|why| panic!("`{from}` to `{target}`: {why}"));
        eprintln!("WALKED `{from}` to `{target}` in {steps} steps");
    }
}

/// Scout can cross above the camp and return without starting the fight.
#[test]
#[ignore = "dev check: change the freight siding, its gantry or its fight"]
fn the_gantry_passes_over_the_goblin_camp() {
    use crate::common::walk::walk_to;
    use ambition_platformer2d::engine_core as ae;
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_freight_yard"))
        .expect("the siding boots");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    let goblins = |sim: &mut ambition_app::Platformer2dSimHarness| {
        let world = sim.world_mut();
        world
            .query::<&ambition_platformer2d::characters::actor::CharacterForm>()
            .iter(world)
            .filter(|form| matches!(form.id(), "npc_lab_raider" | "npc_goblin_bruiser"))
            .count()
    };
    assert_eq!(goblins(&mut sim), 0, "control: no goblin before the fight starts");
    // Climb the steps before the foreman can see Scout.
    walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(240.0, 336.0 - 24.0)).unwrap_or_else(|why| panic!("up the gantry steps: {why}"));
    assert_eq!(goblins(&mut sim), 0, "no goblin comes for a body on the gantry steps");
    // A walk the route graph plans takes the floor; a player keeps to the
    // deck: a hop up onto it, then the stick held east along it.
    let mut lowest = f32::MIN;
    for frame in 0..900 {
        let at = sim.observation().player_pos;
        if at.0 >= 1600.0 {
            break;
        }
        if frame > 30 {
            lowest = lowest.max(at.1);
        }
        let hop = frame < 20;
        sim.step(ambition_app::AgentAction { move_x: 1.0, jump: hop && frame % 10 == 0, jump_held: hop, ..base() });
        assert_eq!(goblins(&mut sim), 0, "no goblin comes for a body on the gantry (at {at:?})");
    }
    assert!(sim.observation().player_pos.0 >= 1600.0, "Scout reached the gantry's east end: {:?}", sim.observation().player_pos);
    assert!(lowest < 296.0, "Scout kept to the deck (lowest centre y {lowest})");
    assert!(!flagged(sim.world(), "foreman_siding_seen"), "the foreman saw Scout above the camp");
    // The shortest route can drop into the yard. Stay on the deck until
    // Scout is west of the foreman on the return trip too.
    for _ in 0..900 {
        if sim.observation().player_pos.0 < 260.0 { break; }
        sim.step(ambition_app::AgentAction { move_x: -1.0, ..base() });
        assert_eq!(goblins(&mut sim), 0, "the return trip started a fight");
    }
    assert!(sim.observation().player_pos.0 < 260.0, "Scout returned to the west steps");
    let steps = walk_through(&mut Pad::new(&mut sim), "intro_barrow_cairnfield").unwrap_or_else(|why| panic!("back to the burial hills: {why}"));
    eprintln!("WALKED over the camp and back to the burial hills in {steps} steps");
    assert!(!flagged(sim.world(), "foreman_siding_seen"), "the foreman did not see Scout");
    assert!(!won(sim.world(), "intro_freight_yard_fight"), "the fight was not fought");
}

/// Enter the yard at ground level and play both waves before leaving.
#[test]
#[ignore = "dev check: the optional camp fight"]
fn scout_can_clear_the_freight_yard_and_leave() {
    use ambition_platformer2d::{characters::actor::CharacterForm, engine_core::Vec2};
    use crate::common::walk::{fight, FRAMES_FOR_A_ROOM};
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_freight_yard")).unwrap();
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    for frame in 0..900 {
        if sim.observation().player_pos.0 >= 470.0 { break; }
        sim.step(ambition_app::AgentAction { move_x: 1.0, confirm: frame % 12 == 0, ..base() });
    }
    assert!(flagged(sim.world(), "foreman_siding_seen"), "the foreman sees Scout in the yard");
    fight(
        &mut Pad::new(&mut sim),
        |world, body| world.get::<CharacterForm>(body).is_some_and(|form|
            matches!(form.id(), "npc_lab_raider" | "npc_goblin_bruiser" | "npc_goblin_scavenger")),
        |world| won(world, "intro_freight_yard_fight"),
        Vec2::new(800.0, 480.0),
        FRAMES_FOR_A_ROOM * 2,
    ).unwrap();
    walk_through(&mut Pad::new(&mut sim), "intro_barrow_cairnfield").unwrap();
    assert!(won(sim.world(), "intro_freight_yard_fight"));
}

/// ⭐ THE WOODS' CANOPY IS WALKED WITH THE LEVEL'S KIT. From the west edge,
/// Scout gets to each canopy ledge in turn (`CANOPY` in the intro
/// generator: the fallen trunk, the branches, the crown walk with its
/// chest, the oak's crown, the crowns east of the oak) and the goblins'
/// lookout, each by the real movement.
#[test]
#[ignore = "dev check: change the woods' canopy or its lookout"]
fn the_woods_canopy_is_walked_from_the_trunk_to_the_lookout() {
    use crate::common::walk::walk_to;
    use ambition_platformer2d::engine_core as ae;
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_woods"))
        .expect("the woods boot");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    // (name, middle x, top y), west to east.
    for (name, x, top) in [
        ("the fallen trunk", 536.0, 408.0),
        ("the low branch", 672.0, 352.0),
        ("the high branch", 912.0, 304.0),
        ("the crown walk", 1200.0, 272.0),
        ("the oak's crown", 1504.0, 256.0),
        ("the crowns east of the oak", 1936.0, 272.0),
        ("the goblins' lookout", 2176.0, 336.0),
    ] {
        walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(x, top - 24.0)).unwrap_or_else(|why| panic!("to {name}: {why}"));
        let at = sim.observation().player_pos;
        assert!((at.1 - (top - 24.0)).abs() < 40.0, "Scout stands on {name} (at {at:?})");
    }
}

/// ⭐ THE MEADOW'S OAK AND TERRACES ARE WALKED. From the woods' path, Scout
/// climbs from the hut roof to the oak's high bough (the crow's nest), then
/// goes up the field terraces to the hilltop and on to the gate clearing.
#[test]
#[ignore = "dev check: change the high meadow's oak or terraces"]
fn the_meadow_oak_and_terraces_are_walked_to_the_clearing() {
    use crate::common::walk::walk_to;
    use ambition_platformer2d::engine_core as ae;
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_high_meadow"))
        .expect("the meadow boots");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    // The oak's high bough stands over the public road.
    walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(760.0, 1104.0 - 24.0)).unwrap_or_else(|why| panic!("to the crow's nest: {why}"));
    let at = sim.observation().player_pos;
    assert!((at.1 - 1080.0).abs() < 40.0, "Scout stands on the oak's high bough (at {at:?})");
    let steps = walk_through(&mut Pad::new(&mut sim), "intro_gate_clearing").unwrap_or_else(|why| panic!("up the terraces: {why}"));
    eprintln!("WALKED the meadow's terraces to `intro_gate_clearing` in {steps} steps");
}

/// ⭐ THE MOOR AND THE CAIRNFIELD ARE WALKED. On the moor Scout gets to the
/// tor's top shelf, the top of the stone row and the scavengers' crate
/// stack (`TOR`, `STONE_ROW`, `CACHE` in the intro generator), goes on along
/// the burial road, and gets to the cairn on each of the cairnfield's
/// mounds (`FIELD_CAIRNS`), each by the real movement, and walks back west
/// the whole way to the fell.
#[test]
#[ignore = "dev check: change the moor's tor, stone row or cache, or the cairnfield's cairns"]
fn the_moor_and_the_cairnfield_are_walked_to_their_tops() {
    use crate::common::walk::walk_to;
    use ambition_platformer2d::engine_core as ae;
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_moor"))
        .expect("the moor boots");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    let stand_on = |sim: &mut ambition_app::Platformer2dSimHarness, name: &str, x: f32, top: f32| {
        walk_to(&mut Pad::new(sim), ae::Vec2::new(x, top - 24.0)).unwrap_or_else(|why| panic!("to {name}: {why}"));
        let at = sim.observation().player_pos;
        assert!((at.1 - (top - 24.0)).abs() < 40.0, "Scout stands on {name} (at {at:?})");
    };
    // (name, middle x, top y), west to east.
    for (name, x, top) in [("the tor's top", 632.0, 528.0), ("the top row stone", 1352.0, 544.0), ("the crate stack", 2496.0, 544.0)] {
        stand_on(&mut sim, name, x, top);
    }
    let steps = walk_through(&mut Pad::new(&mut sim), "intro_barrow_cairnfield").unwrap_or_else(|why| panic!("along the burial road: {why}"));
    eprintln!("WALKED the moor to `intro_barrow_cairnfield` in {steps} steps");
    for (name, x, top) in [("the votive cairn", 1142.0, 528.0), ("the watch cairn", 2232.0, 512.0)] {
        stand_on(&mut sim, name, x, top);
    }
    // And back west the whole way: over the crate stack and the stone row,
    // which a body going east only drops off.
    for target in ["intro_moor", "intro_fell"] {
        let steps = walk_through(&mut Pad::new(&mut sim), target).unwrap_or_else(|why| panic!("back west to `{target}`: {why}"));
        eprintln!("WALKED back west to `{target}` in {steps} steps");
    }
}

/// ⭐ THE OUTPOST AND THE LOWER MEADOW ARE ONE LOOP. With the opening's kit,
/// Scout stands on the trilithon's beam (`TRILITHON` in the intro generator),
/// lifts the barrier, stands in both watchtowers (`TOWERS`), and goes on
/// through the freight yard into Hobford and back. Scout goes down the
/// freight hoist, stands on the riggers' walk under the precinct
/// (`CATWALKS`), climbs the hoist again, goes down once more, and climbs to
/// the gate's meadow at the west end (`WEST_HATCH`).
#[test]
#[ignore = "dev check: change the outpost, its yard, the lower meadow's climbs or the road into Hobford"]
fn the_gate_clearing_is_walked_both_ways() {
    use crate::common::walk::walk_to;
    use ambition_platformer2d::engine_core as ae;
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_gate_clearing"))
        .expect("the clearing boots");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    let stand_on = |sim: &mut ambition_app::Platformer2dSimHarness, name: &str, x: f32, top: f32| {
        walk_to(&mut Pad::new(sim), ae::Vec2::new(x, top - 24.0)).unwrap_or_else(|why| panic!("to {name}: {why}"));
        let at = sim.observation().player_pos;
        assert!((at.1 - (top - 24.0)).abs() < 40.0, "Scout stands on {name} (at {at:?})");
    };
    stand_on(&mut sim, "the trilithon's beam", 632.0, 576.0);
    let lever = barrier_lever(sim.world_mut());
    walk_to(&mut Pad::new(&mut sim), lever).unwrap_or_else(|why| panic!("to the barrier lever: {why}"));
    interact_until(&mut Pad::new(&mut sim), "hobford_barrier_lifted").unwrap_or_else(|why| panic!("the barrier lever: {why}"));
    sim.step_n(base(), 30);
    for (name, x) in [("the west tower", 1440.0), ("the east tower", 2080.0)] {
        stand_on(&mut sim, name, x, 416.0);
    }
    let go = |sim: &mut ambition_app::Platformer2dSimHarness, targets: &[&str]| {
        for target in targets {
            let from = sim.observation().active_room.clone();
            let steps = walk_through(&mut Pad::new(sim), target).unwrap_or_else(|why| panic!("`{from}` to `{target}`: {why}"));
            eprintln!("WALKED `{from}` to `{target}` in {steps} steps");
        }
    };
    const STORE: &str = "hobford_gate_freight_store";
    const MEADOW: &str = "hobford_lower_meadow";
    go(&mut sim, &[STORE, "intro_hobford", STORE, MEADOW]);
    stand_on(&mut sim, "the riggers' walk", 2480.0, 160.0);
    go(&mut sim, &[STORE, MEADOW, "intro_gate_clearing", "intro_high_meadow"]);
}

/// ⭐ THE LANE'S OAK IS CLIMBED, AND THE LANE IS WALKED BOTH WAYS. With the
/// opening's kit, Scout climbs from Bob's survey crates to the oak's high
/// bough (`LANE_OAK_BOUGHS` in the intro generator), goes down the bank
/// path to the millstream, and comes back up to the workshop.
#[test]
#[ignore = "dev check: change Hobford lane, its oak or its bank path"]
fn the_lane_oak_is_climbed_and_the_lane_walked_both_ways() {
    use crate::common::walk::walk_to;
    use ambition_platformer2d::engine_core as ae;
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_wake_room"))
        .expect("the lane boots");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    // The high bough: x 4056-4228, top y 1536 (192 over the landing).
    walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(4120.0, 1536.0 - 24.0)).unwrap_or_else(|why| panic!("up the oak: {why}"));
    let at = sim.observation().player_pos;
    assert!((at.1 - 1512.0).abs() < 40.0, "Scout sits on the oak's high bough (at {at:?})");
    for target in ["intro_woods", "intro_wake_room"] {
        let steps = walk_through(&mut Pad::new(&mut sim), target).unwrap_or_else(|why| panic!("to `{target}`: {why}"));
        eprintln!("WALKED to `{target}` in {steps} steps");
    }
}

/// ⭐ THE MINE'S FAR END IS ONLY A WAY OUT WITH ONE JUMP. The salt mine comes
/// out on the raised forest's crag (`RIDGE_CLIFF`, `CLIFF_DROP` in the intro
/// generator). With the opening's kit Scout climbs to the forest's lookout
/// but not to the mine's door, and put at the door, drops to the road.
#[test]
#[ignore = "dev check: change the raised forest or the mine's way out"]
fn the_mines_forest_door_is_only_a_way_out_with_one_jump() {
    use crate::common::walk::walk_to;
    use ambition_platformer2d::engine_core as ae;
    let (lookout, door, road) =
        (ae::Vec2::new(488.0, 496.0 - 24.0), ae::Vec2::new(1832.0, 576.0 - 24.0), ae::Vec2::new(1500.0, 1184.0 - 24.0));
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("hobford_ga_viaduct"))
        .expect("the raised forest boots");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    walk_to(&mut Pad::new(&mut sim), lookout).unwrap_or_else(|why| panic!("to the lookout: {why}"));
    walk_to(&mut Pad::new(&mut sim), road).unwrap_or_else(|why| panic!("down to the road: {why}"));
    assert!(walk_to(&mut Pad::new(&mut sim), door).is_err(), "one jump climbs to the mine's door");
    sim.teleport_player((door.x + 120.0, door.y));
    sim.step_n(base(), 30);
    walk_to(&mut Pad::new(&mut sim), road).unwrap_or_else(|why| panic!("from the door down to the road: {why}"));
    walk_through(&mut Pad::new(&mut sim), "intro_high_meadow").unwrap_or_else(|why| panic!("to the meadow: {why}"));
    // The forest's road is open both ways without the survey pass.
    for room in ["hobford_ga_viaduct", "intro_wake_room", "hobford_ga_viaduct"] {
        walk_through(&mut Pad::new(&mut sim), room).unwrap_or_else(|why| panic!("the forest road to {room}: {why}"));
    }
}

/// The burial hills' road goes on past the king's barrow to the raiders' camp
/// and, past its rockfall, the eastern pass, and comes back, with the opening's kit.
#[test]
#[ignore = "dev check: change the burial hills, the raiders' camp or the eastern pass"]
fn the_road_goes_east_to_the_pass_and_back() {
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("intro_barrow_king_fell", true);
    // Act Zero keeps the rockfall across the pass; the walk is of the ground.
    save.set_flag("hobford_eastern_pass_open", true);
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_fell").with_save(save))
        .expect("the gorge boots");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    for room in ["intro_moor", "intro_barrow_cairnfield", "intro_freight_yard", "hobford_eastern_pass",
        "intro_freight_yard", "intro_barrow_cairnfield", "intro_moor", "intro_fell"]
    {
        let steps = walk_through(&mut Pad::new(&mut sim), room).unwrap_or_else(|why| panic!("the road to {room}: {why}"));
        eprintln!("WALKED to `{room}` in {steps} steps");
    }
}

/// The old iron mine is reached from the meadow's low road, its flooded stope
/// is crossed to the pay box with one jump at a time, and the way back up is
/// climbed, with the opening's kit.
#[test]
#[ignore = "dev check: change the iron mine or the meadow's low road"]
fn the_iron_mine_is_crossed_and_left_with_one_jump() {
    use crate::common::walk::walk_to;
    use ambition_platformer2d::engine_core as ae;
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_high_meadow"))
        .expect("the meadow boots");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    walk_through(&mut Pad::new(&mut sim), "hobford_iron_mine").unwrap_or_else(|why| panic!("down the shaft: {why}"));
    for (place, at) in [("the pay box", ae::Vec2::new(1840.0, 424.0)), ("the stope's bed", ae::Vec2::new(1640.0, 536.0)),
        ("the walk", ae::Vec2::new(1120.0, 424.0)), ("the landing", ae::Vec2::new(900.0, 360.0)),
        ("the spur", ae::Vec2::new(120.0, 424.0))] {
        walk_to(&mut Pad::new(&mut sim), at).unwrap_or_else(|why| panic!("to {place}: {why}"));
    }
    walk_through(&mut Pad::new(&mut sim), "intro_high_meadow").unwrap_or_else(|why| panic!("back up: {why}"));
    walk_through(&mut Pad::new(&mut sim), "hobford_lower_meadow").unwrap_or_else(|why| panic!("on over the grate: {why}"));
}
