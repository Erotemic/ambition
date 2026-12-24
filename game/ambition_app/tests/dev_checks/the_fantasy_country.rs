//! Travel through the Fantasy Dimension with player inputs.

use ambition_app::AgentAction;
use ambition_platformer2d::boss_encounter::BossConfig;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
use ambition_platformer2d::items::{ItemCatalog, OwnedItems};
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::persistence::save_data::PersistedEncounterState;
use ambition_platformer2d::platformer::lifecycle::sole_live_room_component;
use ambition_platformer2d::world::rooms::RoomSetPieces;
use ambition_platformer2d::world::FeatureEcsWorldOverlay;
use ambition_app::rl_sim::AmbitionSim as _;
use bevy::prelude::World;

use crate::common::walk::{Pad, Press, Walker as _, fight, the_player, walk_through, walk_to};
use crate::common::{base, fixed_60hz_room_sim};

#[test]
#[ignore = "dev check: change the rooms, people or fights of the Fantasy country"]
fn the_gate_stack_service_ladder_reaches_pirate_sky_and_back() {
    const STACK: &str = "gate_stack_lower";
    const ARENA: &str = "pirate_sky_arena";
    const SHAFT_CENTER: f32 = 208.0;
    let mut sim = fixed_60hz_room_sim(STACK);
    sim.step_n(base(), 30);
    let climbed = (0..420).any(|_| {
        let move_x = ((SHAFT_CENTER - sim.observation().player_pos.0) / 24.0).clamp(-1.0, 1.0);
        sim.step(AgentAction { move_x, move_y: -1.0, ..base() }).active_room == ARENA
    });
    assert!(climbed, "climb from the stack floor to the arena: {:?}", sim.observation().player_pos);
    let landed = (0..90).any(|_| sim.step(base()).on_ground);
    assert!(landed, "land on the arena pad: {:?}", sim.observation().player_pos);
    assert_eq!(sim.observation().active_room, ARENA);

    let returned = (0..180).any(|tick| {
        let jump = sim.observation().on_ground && tick % 12 == 0;
        sim.step(AgentAction { move_y: 1.0, jump, ..base() }).active_room == STACK
    });
    assert!(returned, "drop through the arena pad: {:?}", sim.observation().player_pos);

    let reached_floor = (0..420).any(|tick| {
        let observation = sim.observation();
        if observation.on_ground && observation.player_pos.1 > 660.0 {
            return true;
        }
        let jump = observation.on_ground && tick % 12 == 0;
        sim.step(AgentAction { move_y: 1.0, jump, ..base() });
        false
    });
    assert!(reached_floor, "return to the stack floor: {:?}", sim.observation().player_pos);
    assert_eq!(sim.observation().active_room, STACK);
}

#[test]
#[ignore = "dev check: change the rooms, people or fights of the Fantasy country"]
fn both_pirate_sky_lookout_platforms_can_be_reached_from_the_floor() {
    let mut sim = fixed_60hz_room_sim("pirate_sky_arena");
    sim.step_n(base(), 30);
    let half_height = sim.observation().player_size.1 * 0.5;
    for x in [576.0, 1824.0] {
        sim.teleport_player((x, 992.0 - half_height));
        sim.step_n(base(), 10);
        let mut highest = sim.observation().player_pos.1;
        let reached = (0..420).any(|tick| {
            let observation = sim.observation();
            highest = highest.min(observation.player_pos.1);
            if observation.on_ground && observation.player_pos.1 + half_height <= 641.0 {
                return true;
            }
            let jump = observation.on_ground && tick % 12 == 0;
            sim.step(AgentAction { jump, jump_held: true, ..base() });
            false
        });
        assert!(reached, "reach the lookout above x={x}: highest y={highest}, last position {:?}", sim.observation().player_pos);
    }
}

pub(crate) fn gate_stands(world: &mut World, gate: &str) -> bool {
    sole_live_room_component::<FeatureEcsWorldOverlay>(world)
        .expect("the live room has a collision overlay")
        .gate_solids
        .iter()
        .any(|solid| solid.name == format!("gated_lock:{gate}"))
}

#[test]
#[ignore = "dev check: walk the road above the workshop"]
fn only_an_air_jump_reaches_the_road_above_the_workshop() {
    const LANE: &str = "intro_wake_room";
    let mut sim = fixed_60hz_room_sim(LANE);
    sim.step_n(base(), 30);
    // The lane at the foot of the steps: its own origin is at (1920, 448).
    sim.teleport_player((2040.0, 1096.0));
    sim.step_n(base(), 10);

    {
        let mut pad = Pad::new(&mut sim);
        walk_to(&mut pad, Vec2::new(2145.0, 800.0)).expect("climb to the last stone step from the lane");
    }
    let standing_height = sim.observation().player_size.1 * 0.5;
    let after_climb = sim.observation().player_pos;
    assert!((after_climb.1 + standing_height - 800.0).abs() < 4.0,
        "the climb ends on the takeoff step at {after_climb:?}");
    let takeoff = (2134.0, 800.0 - standing_height);
    // One jump, with the opening's own kit: the harness's full kit would
    // catch the road's edge and climb it.
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    sim.teleport_player(takeoff);
    sim.step_n(base(), 10);
    assert!(sim.observation().on_ground);
    let mut highest_feet = sim.observation().player_pos.1 + standing_height;
    for n in 0..46 {
        let obs = sim.step(AgentAction { jump: n == 0, jump_held: true, ..base() });
        assert_eq!(obs.active_room, LANE);
        highest_feet = highest_feet.min(obs.player_pos.1 + standing_height);
    }
    assert!(highest_feet > 656.0, "a jump in place reaches y={highest_feet}");

    sim.teleport_player(takeoff);
    sim.step_n(base(), 10);
    for n in 0..55 {
        let obs = sim.step(AgentAction { move_x: -1.0, jump: n == 0, jump_held: true, ..base() });
        assert!(!(obs.on_ground && obs.player_pos.1 + standing_height < 700.0), "one running jump must stay below the ridge: frame {n}, {:?}", obs.player_pos);
    }

    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("intro_wake_seen", true);
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options(LANE).with_save(save)).expect("the workshop boots");
    sim.step_n(base(), 30);
    sim.teleport_player(takeoff);
    sim.step_n(base(), 10);
    let mut reached = false;
    for n in 0..72 {
        let obs = sim.step(AgentAction { move_x: -1.0, jump: n == 0 || n == 15, jump_held: n != 14, ..base() });
        if obs.on_ground && (obs.player_pos.1 + standing_height - 656.0).abs() < 4.0 {
            reached = true;
            break;
        }
    }
    assert!(reached, "two jumps reach the continuous road: {:?}", sim.observation().player_pos);
    let mut pad = Pad::new(&mut sim);
    walk_to(&mut pad, Vec2::new(1240.0, 600.0)).expect("over the stones to the workshop's roof");
    walk_to(&mut pad, Vec2::new(2145.0, 800.0)).expect("walk back off the ridge onto the steps");
}

/// Scout with the opening's kit on the workshop's roof.
fn on_the_workshop_roof() -> ambition_app::Platformer2dSimHarness {
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("intro_wake_seen", true);
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options("intro_wake_room").with_save(save)).expect("the workshop boots");
    sim.step_n(base(), 30);
    crate::common::walk::the_designed_kit(&mut Pad::new(&mut sim));
    sim.teleport_player((1240.0, 596.0));
    sim.step_n(base(), 30);
    assert!(sim.observation().on_ground, "on the roof: {:?}", sim.observation().player_pos);
    sim
}

/// The stones over the yard are crossed with one jump each, both ways.
#[test]
#[ignore = "dev check: change the ridge over the workshop or the yard"]
fn one_jump_crosses_the_stones_over_the_yard() {
    let mut sim = on_the_workshop_roof();
    walk_to(&mut Pad::new(&mut sim), Vec2::new(1840.0, 632.0)).expect("cross the stones to the lane's side");
    walk_to(&mut Pad::new(&mut sim), Vec2::new(1240.0, 600.0)).expect("cross the stones back to the roof");
    walk_through(&mut Pad::new(&mut sim), "fantasy_mountain_ascent").expect("up the mountain path");
}

/// The yard is open to the ridge over it, in one room: a walk off the eave
/// lands in the yard, and out of it the lane is one walk away.
#[test]
#[ignore = "dev check: change the ridge over the workshop or the yard"]
fn a_walk_off_the_workshop_eave_falls_into_the_yard() {
    let mut sim = on_the_workshop_roof();
    let landed = (0..600).any(|_| {
        let obs = sim.step(AgentAction { move_x: 1.0, ..base() });
        assert_eq!(obs.active_room, "intro_wake_room", "the fall crosses no room edge");
        obs.on_ground && (obs.player_pos.1 + obs.player_size.1 * 0.5 - 1120.0).abs() < 4.0
    });
    assert!(landed && sim.observation().player_pos.0 > 1344.0, "landed in the yard: {:?}", sim.observation().player_pos);
    walk_through(&mut Pad::new(&mut sim), "intro_woods").expect("down the lane to the woods");
}

#[test]
#[ignore = "dev check: traverse both directions of the high road"]
fn the_high_road_goes_to_brackenford_and_back() {
    let mut sim = fixed_60hz_room_sim("fantasy_mountain_ascent");
    sim.step_n(base(), 30);
    let mut pad = Pad::new(&mut sim);
    for room in [
        "fantasy_mountain_pass",
        "fantasy_mountain_shelter",
        "fantasy_mountain_pass",
        "fantasy_mountain_descent",
        "fantasy_brackenford",
        "fantasy_old_watch",
        "fantasy_brackenford",
        "fantasy_mountain_descent",
        "fantasy_mountain_pass",
        "fantasy_mountain_ascent",
        "intro_wake_room",
        "intro_woods",
    ] {
        walk_through(&mut pad, room).unwrap_or_else(|why| panic!("walk to {room}: {why}"));
    }
}

#[test]
#[ignore = "dev check: traverse and open the High Pass service gallery"]
fn the_high_pass_winch_opens_the_lower_route_on_return_visits() {
    const PASS: &str = "fantasy_mountain_pass";
    const RIDGE: &str = "fantasy_mountain_ascent";
    const GATES: [&str; 2] = ["high_pass_gallery_west", "high_pass_gallery_east"];
    let mut sim = fixed_60hz_room_sim(PASS);
    sim.step_n(base(), 30);
    let mut pad = Pad::new(&mut sim);
    for gate in GATES {
        assert!(gate_stands(pad.world_mut(), gate));
    }

    walk_to(&mut pad, Vec2::new(1640.0, 560.0)).expect("drop from the shelves into the closed gallery");
    walk_to(&mut pad, Vec2::new(668.0, 224.0)).expect("use the recovery ledge to reach the summit winch");
    pad.step(Press { interact: true, ..Press::default() });
    for _ in 0..40 {
        pad.step(Press::default());
    }
    for gate in GATES {
        assert!(!gate_stands(pad.world_mut(), gate), "{gate} opens at the winch");
    }

    walk_to(&mut pad, Vec2::new(412.0, 384.0)).expect("enter the west end of the gallery");
    walk_to(&mut pad, Vec2::new(1110.0, 560.0)).expect("take the gallery steps to its long floor");
    let crossed = (0..240).any(|_| {
        pad.step(Press { axis: 1.0, ..Press::default() });
        pad.sim.observation().player_pos.0 >= 1756.0
    });
    assert!(crossed, "run under the east shelves and through the open shutter");
    walk_through(&mut pad, RIDGE).expect("leave the pass");
    walk_through(&mut pad, PASS).expect("return to the pass");
    for gate in GATES {
        assert!(!gate_stands(pad.world_mut(), gate), "{gate} stays open");
    }
    walk_to(&mut pad, Vec2::new(412.0, 384.0)).expect("return through the lower route");
}

#[test]
#[ignore = "dev check: walk Hobford's street doors"]
fn each_hobford_street_door_can_be_entered_and_left() {
    let mut sim = fixed_60hz_room_sim("intro_hobford");
    sim.step_n(base(), 30);
    let mut pad = Pad::new(&mut sim);
    crate::common::walk::the_designed_kit(&mut pad);
    for interior in ["hobford_rented_home", "hobford_cottage", "hobford_mayor_home",
                     "hobford_gate_goods", "hobford_plough", "hobford_town_office",
                     "hobford_weather_house", "hobford_guild_reception", "hobford_watch_house",
                     "intro_guild_trophy_room"] {
        walk_through(&mut pad, interior).unwrap_or_else(|why| panic!("enter {interior}: {why}"));
        walk_through(&mut pad, "intro_hobford").unwrap_or_else(|why| panic!("leave {interior}: {why}"));
    }
}

#[test]
#[ignore = "dev check: walk the doors under Hobford and along the millstream"]
fn the_lower_street_and_millstream_doors_lead_both_ways() {
    for (street, interiors) in [
        ("hobford_downtown", &["hobford_schoolhouse", "hobford_tailor_home", "hobford_practice_yard"][..]),
        ("intro_millstream", &["millstream_goose_cottage", "millstream_mill"][..]),
    ] {
        let mut sim = fixed_60hz_room_sim(street);
        sim.step_n(base(), 30);
        let mut pad = Pad::new(&mut sim);
        for interior in interiors {
            walk_through(&mut pad, interior).unwrap_or_else(|why| panic!("enter {interior}: {why}"));
            walk_through(&mut pad, street).unwrap_or_else(|why| panic!("leave {interior}: {why}"));
        }
    }
}

#[test]
#[ignore = "dev check: walk the Western Falls down to the river and back up"]
fn the_western_falls_can_be_walked_both_ways() {
    let mut sim = fixed_60hz_room_sim("hobford_western_falls");
    sim.step_n(base(), 30);
    let mut pad = Pad::new(&mut sim);
    walk_through(&mut pad, "hobford_narrows").unwrap_or_else(|why| panic!("down to the river: {why}"));
    walk_through(&mut pad, "hobford_western_falls").unwrap_or_else(|why| panic!("back to the falls: {why}"));
    walk_through(&mut pad, "intro_salt_adit").unwrap_or_else(|why| panic!("up through the cliff: {why}"));
}

#[test]
#[ignore = "dev check: walk Hobford's town doors and roofwalk"]
fn the_town_doors_join_the_street_and_the_inn_roofwalk() {
    use crate::common::walk::walk_through_zone;

    let mut sim = fixed_60hz_room_sim("fantasy_brackenford");
    sim.step_n(base(), 30);
    let mut pad = Pad::new(&mut sim);
    for interior in ["brackenford_cooperage", "brackenford_cottage"] {
        walk_through(&mut pad, interior).unwrap_or_else(|why| panic!("enter {interior}: {why}"));
        walk_through(&mut pad, "fantasy_brackenford").expect("return to the same street");
    }
    walk_through_zone(&mut pad, "brackenford_inn", "brackenford_inn_entry").expect("enter from the street");
    walk_through_zone(&mut pad, "fantasy_brackenford", "brackenford_inn_balcony_out")
        .expect("climb through the inn and come out on the roofwalk");
    walk_through_zone(&mut pad, "brackenford_inn", "brackenford_inn_balcony").expect("return from the roofwalk");
    walk_through_zone(&mut pad, "fantasy_brackenford", "brackenford_inn_return")
        .expect("come back out on the street");
}

#[test]
#[ignore = "dev check: change the rooms, people or fights of the Fantasy country"]
fn the_old_watch_gives_scout_room_to_see_the_treant_before_it_attacks() {
    use ambition_platformer2d::characters::{actor::BodyHealth, brain::Brain};
    use ambition_platformer2d::combat::{hitbox::ResolvedBodyHit, moveset::MovePlayback};
    use bevy::ecs::message::Messages;

    let mut sim = fixed_60hz_room_sim("fantasy_old_watch");
    sim.step_n(base(), 30);
    let (treant, goat) = {
        let world = sim.world_mut();
        let mut bodies = world.query::<(bevy::prelude::Entity, &CharacterForm)>();
        let mut treant = None;
        let mut goat = None;
        for (entity, form) in bodies.iter(world) {
            match form.id() {
                "treant" => treant = Some(entity),
                "fantasy_bellback" => goat = Some(entity),
                _ => {}
            }
        }
        (treant.expect("the road has a Treant"), goat.expect("the pen has Bellback"))
    };
    let scout = the_player(sim.world_mut());
    let health = sim.world().get::<BodyHealth>(scout).unwrap().health.current;
    for _ in 0..90 {
        sim.step(base());
        assert_eq!(sim.world().get::<BodyHealth>(scout).unwrap().health.current, health,
            "Scout can stop safely at the entrance");
        assert!(sim.world().get::<MovePlayback>(treant).is_none(), "the Treant has not attacked");
    }

    let mut hits = sim.world().resource::<Messages<ResolvedBodyHit>>().get_cursor();
    let mut saw_tell = false;
    let uproot_hit = (0..360).any(|_| {
        let move_x = if sim.observation().player_pos.0 > 1250.0 { -1.0 } else { 0.0 };
        sim.step(AgentAction { move_x, ..base() });
        let world = sim.world();
        assert!(!world.get::<Brain>(goat).unwrap().is_noticing() && world.get::<MovePlayback>(goat).is_none(),
            "Bellback stays in the pen during the first fight");
        let uproot = world.get::<MovePlayback>(treant).filter(|attack| attack.spec.id == "treant_uproot");
        let hit = hits.read(world.resource::<Messages<ResolvedBodyHit>>()).any(|hit| {
            hit.attacker == Some(treant) && hit.victim == scout && hit.damage > 0
        });
        if uproot.is_some_and(|attack| attack.t < attack.spec.startup_s()) {
            saw_tell = true;
            assert!(!hit, "the ground tell is harmless");
        }
        uproot.is_some() && hit
    });
    assert!(saw_tell, "the Treant selects its authored Uproot attack on approach");
    assert!(uproot_hit, "the roots can hit Scout if they stand still");
}

#[test]
#[ignore = "dev check: change the rooms, people or fights of the Fantasy country"]
fn the_small_mounds_link_the_moor_and_the_burial_vaults() {
    let mut sim = fixed_60hz_room_sim("intro_moor");
    sim.step_n(base(), 30);
    // The King's Barrow is the one way in: the mounds' doors are barred
    // (`door_locks.ron`) until the king falls, then they are shortcuts.
    {
        let mut pad = Pad::new(&mut sim);
        walk_through(&mut pad, "intro_barrow_cairnfield").expect("along the burial road");
        assert!(walk_through(&mut pad, "intro_barrow_votive").is_err(), "the votive mound is barred before the king falls");
    }
    sim.world_mut().resource_mut::<AmbitionGameSave>()
        .data_mut().set_boss("intro_barrow_king_vigil", PersistedEncounterState::Cleared);
    sim.step_n(base(), 60);
    let mut pad = Pad::new(&mut sim);
    for room in [
        "intro_barrow_votive",
        "intro_barrow_cairnfield",
        "intro_barrow_watch_crypt",
        "intro_barrow_tally_vault",
        "intro_barrow",
        "intro_moor",
    ] {
        walk_through(&mut pad, room).unwrap_or_else(|why| panic!("walk to {room}: {why}"));
    }
}

pub(crate) fn has_key(world: &World, id: &str) -> bool {
    let key = world.resource::<ItemCatalog>().item_by_dialog_id(id).expect("authored key");
    world.resource::<OwnedItems>().count(key) > 0
}

pub(crate) fn use_at(pad: &mut impl crate::common::walk::Walker, x: f32, floor: f32) {
    walk_to(pad, Vec2::new(x, floor)).unwrap_or_else(|why| panic!("reach ({x}, {floor}): {why}"));
    pad.step(Press::default());
    pad.step(Press { interact: true, ..Press::default() });
    for _ in 0..20 {
        pad.step(Press::default());
    }
}

#[test]
#[ignore = "dev check: walk the barrow's votive rubble"]
fn the_votive_rubble_opens_the_bone_choir() {
    use ambition_platformer2d::breakables::BreakableFeature;
    use ambition_platformer2d::combat::components::FeatureId;

    let mut sim = fixed_60hz_room_sim("intro_barrow_votive");
    sim.step_n(base(), 30);
    let rubble_is_broken = |sim: &mut ambition_app::Platformer2dSimHarness| {
        let world = sim.world_mut();
        world.query::<(&FeatureId, &BreakableFeature)>().iter(world)
            .find(|(id, _)| id.as_str() == "barrow_votive_rubble").unwrap().1.broken()
    };
    assert!(!rubble_is_broken(&mut sim));
    sim.teleport_player((965.0, 391.0));
    sim.step(AgentAction { move_x: 1.0, ..base() });
    for _ in 0..4 {
        sim.step(AgentAction { attack: true, ..base() });
        sim.step_n(base(), 32);
        if rubble_is_broken(&mut sim) {
            break;
        }
    }
    assert!(rubble_is_broken(&mut sim), "Scout can clear the rubble with ordinary strikes");
    let mut pad = Pad::new(&mut sim);
    walk_through(&mut pad, "intro_barrow_bone_choir").expect("walk under the broken wall into the choir");
    walk_through(&mut pad, "intro_barrow_votive").expect("return to the mound");
}

#[test]
#[ignore = "dev check: walk the barrow's cistern and treasury"]
fn the_bell_cistern_stays_separate_from_the_royal_treasury_until_the_king_falls() {
    let mut sim = fixed_60hz_room_sim("intro_barrow_cistern");
    sim.step_n(base(), 30);
    assert!(gate_stands(sim.world_mut(), "cistern_royal_grille"));
    {
        let mut pad = Pad::new(&mut sim);
        walk_through(&mut pad, "intro_barrow_reliquary").expect("descend from the pool to the reliquary");
        walk_through(&mut pad, "intro_barrow_cistern").expect("climb the corbels back to the pool");
    }
    assert!(gate_stands(sim.world_mut(), "cistern_royal_grille"));
    sim.world_mut().resource_mut::<AmbitionGameSave>()
        .data_mut().set_boss("intro_barrow_king_vigil", PersistedEncounterState::Cleared);
    sim.step_n(base(), 4);
    assert!(!gate_stands(sim.world_mut(), "cistern_royal_grille"));
    let mut pad = Pad::new(&mut sim);
    walk_through(&mut pad, "intro_barrow_royal_tomb").expect("take the dry return into the treasury");
    walk_through(&mut pad, "intro_barrow_cistern").expect("leave the treasury by the same passage");
}

#[test]
#[ignore = "dev check: walk the Wheelworks mechanism"]
fn wheelworks_mechanism_follows_the_player_switches() {
    let mut sim = fixed_60hz_room_sim("intro_barrow_wheelworks");
    sim.step_n(base(), 30);
    let mut pad = Pad::new(&mut sim);
    let pieces = |world: &mut World| {
        let faults = world.resource::<ambition_platformer2d::extension::ExtensionFaults>();
        assert_eq!(faults.total, 0, "{:?}", faults.recent.first());
        sole_live_room_component::<RoomSetPieces>(world).expect("the script posed the mechanism").clone()
    };
    let west_weight = |poses: &RoomSetPieces| poses.get("wheel_weight_west").unwrap().offset()[1];
    assert_eq!(west_weight(&pieces(pad.world_mut())), 0.0);

    use_at(&mut pad, 276.0, 512.0);
    let moving = pieces(pad.world_mut());
    let west = west_weight(&moving);
    assert!((0.0..48.0).contains(&west) && west != 0.0);
    assert_eq!(moving.get("wheel_weight_east").unwrap().offset()[1], -west);
    assert!(moving.get("wheel_crank").unwrap().angle() < 0.0);
    assert!(moving.get("wheel_sheave_west").unwrap().angle() < 0.0);
    assert_ne!(moving.get("wheel_belt_west").unwrap().offset()[1], 0.0);
    assert!(gate_stands(pad.world_mut(), "wheel_upper_gate"));
    assert!(!gate_stands(pad.world_mut(), "wheel_lower_gate"));

    use_at(&mut pad, 922.0, 512.0);
    assert!(!gate_stands(pad.world_mut(), "wheel_sluice_bolt"));
    assert_ne!(pieces(pad.world_mut()).get("wheel_sluice").unwrap().angle(), 0.0);
    use_at(&mut pad, 276.0, 512.0);
    for _ in 0..60 {
        pad.step(Press::default());
    }
    let resting = pieces(pad.world_mut());
    assert_eq!(west_weight(&resting), 0.0);
    assert_eq!(resting.get("wheel_crank").unwrap().angle(), 0.0);
    assert_eq!(resting.get("wheel_belt_west").unwrap().offset()[1], 0.0);
    assert!(gate_stands(pad.world_mut(), "wheel_lower_gate"));
}

#[test]
#[ignore = "dev check: change the rooms, people or fights of the Fantasy country"]
fn an_early_visit_reaches_the_family_graves() {
    use ambition_platformer2d::world::rooms::CrossingAdmission;

    let mut sim = fixed_60hz_room_sim("intro_moor");
    walk_through(&mut Pad::new(&mut sim), "intro_barrow").expect("the public entrance is open before the raid");
    let mut state = bevy::ecs::system::SystemState::<CrossingAdmission>::new(sim.world_mut());
    let locks = ["barrow_to_votive", "barrow_to_tally"];
    let admission = state.get(sim.world()).expect("crossing admission is available");
    assert!(locks.iter().all(|zone| admission.lets_through(zone)), "the lower passages are open by day");
}

#[test]
#[ignore = "dev check: change the rooms, people or fights of the Fantasy country"]
fn the_barrow_keys_and_wheels_lead_to_the_king_and_back() {
    const VAULT: &str = "intro_barrow_tally_vault";
    const WORKS: &str = "intro_barrow_wheelworks";
    const RELIQUARY: &str = "intro_barrow_reliquary";
    const WATCH: &str = "intro_barrow_reliquary_watch";
    const TOMB: &str = "intro_barrow_royal_tomb";

    let mut sim = fixed_60hz_room_sim("intro_barrow");
    sim.step_n(base(), 30);
    let mut pad = Pad::new(&mut sim);
    crate::common::walk::the_designed_kit(&mut pad);

    walk_through(&mut pad, VAULT).expect("descend to the tally vault");
    assert!(gate_stands(pad.world_mut(), "barrow_bronze_seal"));
    assert!(gate_stands(pad.world_mut(), "barrow_crown_seal"));
    walk_through(&mut pad, "intro_barrow").expect("return to the family graves");
    walk_through(&mut pad, "intro_barrow_votive").expect("take the votive passage");
    walk_to(&mut pad, Vec2::new(840.0, 352.0)).expect("reach the warden's shelf");
    assert!(has_key(pad.world(), "barrowwardkey"));
    walk_through(&mut pad, "intro_barrow").expect("return by the votive passage");
    walk_through(&mut pad, VAULT).expect("return to the seals");
    assert!(!gate_stands(pad.world_mut(), "barrow_bronze_seal"));
    assert!(gate_stands(pad.world_mut(), "barrow_crown_seal"));

    walk_through(&mut pad, WORKS).expect("enter the wheelworks");
    assert!(gate_stands(pad.world_mut(), "wheel_sluice_recess"));
    assert!(gate_stands(pad.world_mut(), "wheel_sluice_bolt"));
    use_at(&mut pad, 276.0, 512.0);
    assert!(gate_stands(pad.world_mut(), "wheel_upper_gate"));
    assert!(!gate_stands(pad.world_mut(), "wheel_lower_gate"));
    use_at(&mut pad, 922.0, 512.0);
    assert!(!gate_stands(pad.world_mut(), "wheel_sluice_bolt"));
    assert!(gate_stands(pad.world_mut(), "wheel_weight_bolt"));
    use_at(&mut pad, 276.0, 512.0);
    assert!(!gate_stands(pad.world_mut(), "wheel_weight_bolt"));
    assert!(gate_stands(pad.world_mut(), "wheel_lower_gate"));
    walk_through(&mut pad, RELIQUARY).expect("cross the high passage to the reliquary");

    let guard_approach = Vec2::new(302.0, 464.0);
    assert!(gate_stands(pad.world_mut(), "reliquary_screen"));
    walk_to(&mut pad, guard_approach).expect("approach the wardens");
    fight(
        &mut pad,
        |world, body| world.get::<CharacterForm>(body).is_some_and(|form| {
            matches!(form.id(), "barrow_wight" | "barrow_shambler" | "barrow_crawler")
        }),
        |world| world.resource::<AmbitionGameSave>().data().encounter(WATCH) == PersistedEncounterState::Cleared,
        guard_approach,
        3600,
    ).expect("clear the reliquary with the opening kit");
    for _ in 0..20 {
        pad.step(Press::default());
    }
    assert!(!gate_stands(pad.world_mut(), "reliquary_screen"));
    use_at(&mut pad, 1488.0, 464.0);
    assert!(has_key(pad.world(), "barrowcrownkey"));
    walk_through(&mut pad, WORKS).expect("leave the reliquary");
    walk_through(&mut pad, VAULT).expect("carry both keys back to the seals");
    assert!(!gate_stands(pad.world_mut(), "barrow_crown_seal"));
    walk_through(&mut pad, TOMB).expect("enter the royal tomb");
    defeat_barrow_king(&mut pad);
    walk_through(&mut pad, VAULT).expect("leave the royal tomb");
    walk_through(&mut pad, "intro_barrow_watch_crypt").expect("take the watch mound loop");
    walk_through(&mut pad, "intro_barrow_cairnfield").expect("leave the Barrows");
}

#[test]
#[ignore = "dev check: change the rooms, people or fights of the Fantasy country"]
fn the_barrow_king_approaches_and_opens_the_treasury_when_defeated() {
    let mut sim = fixed_60hz_room_sim("intro_barrow_royal_tomb");
    sim.step_n(base(), 30);
    let mut pad = Pad::new(&mut sim);
    crate::common::walk::the_designed_kit(&mut pad);
    defeat_barrow_king(&mut pad);
    walk_through(&mut pad, "intro_barrow_tally_vault").expect("leave the royal tomb");
}

pub(crate) fn defeat_barrow_king(pad: &mut impl crate::common::walk::Walker) {
    const GRILLE: &str = "royal_treasury_grille";
    const VIGIL: &str = "intro_barrow_king_vigil";

    assert!(gate_stands(pad.world_mut(), GRILLE));
    let player = the_player(pad.world_mut());
    let world = pad.world_mut();
    let player_height = world.get::<BodyKinematics>(player).unwrap().size().y;
    let (_, king) = world
        .query::<(&BossConfig, &BodyKinematics)>()
        .iter(world)
        .find(|(boss, _)| boss.id == VIGIL)
        .expect("the royal tomb has a boss placement");
    assert!(
        king.size().y >= 170.0 && king.size().y > player_height * 1.7,
        "the king stands at boss size (king {}, player {player_height})",
        king.size().y,
    );
    let spawn_x = king.pos.x;

    let approach = Vec2::new(404.0, 432.0);
    walk_to(pad, approach).expect("wake the king");
    let approached = (0..210).any(|_| {
        pad.step(Press::default());
        let world = pad.world_mut();
        world
            .query::<(&BossConfig, &BodyKinematics)>()
            .iter(world)
            .any(|(boss, king)| boss.id == VIGIL && king.pos.x < spawn_x - 32.0)
    });
    assert!(approached, "the awakened king closes the distance");
    let cleared = (0..1600).any(|frame| {
        if pad.world().resource::<AmbitionGameSave>().data().boss(VIGIL) == PersistedEncounterState::Cleared {
            return true;
        }
        let player = the_player(pad.world_mut());
        let world = pad.world_mut();
        let scout = *world.get::<BodyKinematics>(player).expect("Scout has a body");
        let mut bosses = world.query::<(&BossConfig, &BodyKinematics)>();
        let axis = bosses
            .iter(world)
            .find(|(boss, _)| boss.id == VIGIL)
            .map_or(0.0, |(_, king)| {
                let dx = king.pos.x - scout.pos.x;
                let reach = (king.size().x + scout.size().x) * 0.5 + 3.0;
                if dx.abs() > reach || scout.facing * dx < 0.0 { dx.signum() } else { 0.0 }
            });
        pad.step(Press { axis, attack: frame % 18 == 0, ..Press::default() });
        false
    });
    assert!(cleared, "defeat the king with the opening kit");
    for _ in 0..60 {
        pad.step(Default::default());
    }
    assert!(!gate_stands(pad.world_mut(), GRILLE));
    let said = |flag: &str| pad.world().resource::<AmbitionGameSave>().data().flag(flag);
    assert_eq!(
        [said("intro_barrow_king_woke"), said("intro_barrow_king_fell")],
        [true, true],
        "(the king's waking bark, his parting bark) played"
    );
    let player = the_player(pad.world_mut());
    let balance = |world: &World| world.get::<ambition_platformer2d::characters::actor::BodyWallet>(player).unwrap().balance;
    let before = balance(pad.world());
    use_at(pad, 1388.0, 432.0);
    assert_eq!(balance(pad.world()) - before, 30);
}

/// ⭐ HOBFORD'S PEOPLE DEFEND THEMSELVES (the opening handoff: each resident
/// can defend themselves if attacked, civilians too). Scout strikes each
/// resident on the street until they turn on it; then Scout stands still,
/// and the resident's own swing must land. A resident who only says "Ow!"
/// fails, and the message names them.
#[test]
#[ignore = "dev check: change the rooms, people or fights of the Fantasy country"]
fn hobfords_residents_defend_themselves_when_struck() {
    use ambition_platformer2d::combat::components::{ActorAggression, AggressionMode};
    use ambition_platformer2d::combat::hitbox::ResolvedBodyHit;
    use bevy::ecs::message::Messages;
    use bevy::prelude::Entity;

    let residents: Vec<String> = {
        let mut sim = fixed_60hz_room_sim("intro_hobford");
        sim.step_n(base(), 30);
        let world = sim.world_mut();
        let mut found: Vec<String> = world
            .query::<&CharacterForm>()
            .iter(world)
            .map(|form| form.id().to_string())
            .filter(|id| id.starts_with("npc_hobford_") || id.starts_with("npc_valley_"))
            .collect();
        found.sort();
        found.dedup();
        found
    };
    assert!(!residents.is_empty(), "control: Hobford's street has residents");
    let mut failed = Vec::new();
    for id in &residents {
        let mut sim = fixed_60hz_room_sim("intro_hobford");
        sim.step_n(base(), 30);
        let find = |sim: &mut ambition_app::Platformer2dSimHarness| {
            let world = sim.world_mut();
            world
                .query::<(Entity, &CharacterForm, &BodyKinematics)>()
                .iter(world)
                .find(|(_, form, _)| form.id() == id)
                .map(|(body, _, kin)| (body, kin.pos))
        };
        let Some((body, pos)) = find(&mut sim) else { continue };
        // Beside them on their west side, facing them.
        sim.teleport_player((pos.x - 30.0, pos.y));
        let scout = the_player(sim.world_mut());
        let mut hits = sim.world().resource::<Messages<ResolvedBodyHit>>().get_cursor();
        let mut hostile = false;
        for frame in 0..600 {
            hostile = sim.world().get::<ActorAggression>(body).is_some_and(|a| a.mode == AggressionMode::Hostile);
            if hostile {
                break;
            }
            let attack = frame % 24 == 0;
            // Someone on a round (Anvil, off to the pond) is kept up with.
            let at = sim.world().get::<BodyKinematics>(body).map(|kin| kin.pos);
            if let (true, Some(at)) = (attack, at) {
                sim.teleport_player((at.x - 30.0, at.y));
            }
            sim.step(AgentAction { move_x: if frame % 24 == 1 { 0.2 } else { 0.0 }, attack, ..base() });
        }
        let mut struck_back = false;
        for _ in 0..600 {
            sim.step(base());
            if hits.read(sim.world().resource::<Messages<ResolvedBodyHit>>())
                .any(|hit| hit.attacker == Some(body) && hit.victim == scout && hit.damage > 0)
            {
                struck_back = true;
                break;
            }
        }
        eprintln!("[residents] {id}: hostile {hostile}, struck back {struck_back}");
        if !(hostile && struck_back) {
            failed.push(format!("{id} (hostile {hostile}, struck back {struck_back})"));
        }
    }
    assert!(failed.is_empty(), "residents who do not defend themselves: {failed:?} of {residents:?}");
}

/// The coins in Act Zero's chests buy something: Tuppence, Hobford's trader,
/// sells health cells and bombs. Scout walks to her, asks to buy, and buys a
/// cell with 16 coins; the purse pays 10 and the bag holds one more.
#[test]
#[ignore = "dev check: change the rooms, people or fights of the Fantasy country"]
fn tuppence_sells_a_health_cell_for_coins() {
    use crate::alices_reading_reaches_bob::{dialog_active, npc, tap};
    use crate::common::world::{a_session_in, choose, go_to, settle};
    use ambition_platformer2d::characters::actor::BodyWallet;
    use ambition_platformer2d::platformer::markers::PrimaryPlayer;
    use bevy::prelude::{KeyCode, With};

    let mut app = a_session_in("intro_hobford");
    let purse = |app: &mut bevy::prelude::App| {
        let world = app.world_mut();
        let mut q = world.query_filtered::<&mut BodyWallet, With<PrimaryPlayer>>();
        q.single_mut(world).expect("the player has a purse").balance
    };
    {
        let world = app.world_mut();
        let mut q = world.query_filtered::<&mut BodyWallet, With<PrimaryPlayer>>();
        q.single_mut(world).expect("the player has a purse").balance = 16;
    }
    let cells = |app: &bevy::prelude::App| {
        let world = app.world();
        let cell = world.resource::<ItemCatalog>().item_by_dialog_id("healthcell").expect("the health cell");
        world.resource::<OwnedItems>().count(cell)
    };
    let cells_before = cells(&app);
    let at = {
        let body = npc(&mut app, "npc_valley_trader");
        app.world().get::<BodyKinematics>(body).expect("Tuppence stands on the street").pos
    };
    go_to(&mut app, at, "npc_valley_trader");
    tap(&mut app, KeyCode::KeyF);
    for _ in 0..30 {
        if dialog_active(&app) {
            break;
        }
        app.update();
    }
    assert!(dialog_active(&app), "Interact beside Tuppence did not open her talk");
    choose(&mut app, "Can I buy something?");
    choose(&mut app, "A health cell, 10 coins.");
    choose(&mut app, "‹go›");
    for _ in 0..20 {
        if !dialog_active(&app) {
            break;
        }
        tap(&mut app, KeyCode::Space);
    }
    settle(&mut app);
    assert_eq!(purse(&mut app), 6, "the purse pays 10 of its 16 coins");
    assert_eq!(cells(&app), cells_before + 1, "the bag holds one more health cell");
}

/// The wild frogs in the woods' brook (ACT0-FROG-INTERACT, ACT0-FROG-HIT).
/// Scout walks down into the brook beside one and presses Interact twice:
/// each press answers with one short `Ribbit` bubble, opens no talk and
/// does not hold Scout, who walks on after it. Then Scout strikes the frog:
/// the hit lands on it and it says `Ribbit!`.
#[test]
#[ignore = "dev check: change the rooms, people or fights of the Fantasy country"]
fn the_brook_frogs_ribbit_when_spoken_to_and_when_struck() {
    use crate::alices_reading_reaches_bob::dialog_active;
    use crate::common::world::{a_session_in, go_to};
    use ambition_platformer2d::characters::control::ControlHolds;
    use leafwing_input_manager::prelude::Buttonlike;
    use ambition_platformer2d::combat::hitbox::ResolvedBodyHit;
    use ambition_platformer2d::platformer::markers::PrimaryPlayer;
    use ambition_platformer2d::vfx::vfx::{VfxInRoom, VfxMessage};
    use bevy::ecs::message::Messages;
    use bevy::prelude::{Entity, KeyCode, With};

    let mut app = a_session_in("intro_woods");
    let frog = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &CharacterForm, &BodyKinematics)>();
        let mut frogs: Vec<(Entity, f32)> =
            q.iter(world).filter(|(_, form, _)| form.id() == "wild_frog").map(|(e, _, k)| (e, k.pos.x)).collect();
        frogs.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert!(!frogs.is_empty(), "control: the brook has its frogs");
        frogs[0].0
    };
    let frog_at = |app: &bevy::prelude::App| app.world().get::<BodyKinematics>(frog).expect("the frog").pos;
    let scout = {
        let world = app.world_mut();
        let mut q = world.query_filtered::<Entity, With<PrimaryPlayer>>();
        q.single(world).expect("one player")
    };
    let scout_at = |app: &bevy::prelude::App| app.world().get::<BodyKinematics>(scout).expect("Scout").pos;
    assert_eq!(
        app.world().get::<ambition_platformer2d::combat::components::ActorDisposition>(frog),
        Some(&ambition_platformer2d::combat::components::ActorDisposition::Peaceful),
        "the brook frog is placed Peaceful and must start so"
    );
    // Beside the frog, on its west, so Scout faces it.
    let at = frog_at(&app);
    go_to(&mut app, Vec2::new(at.x - 28.0, at.y), "beside the first brook frog");

    let mut bubbles = app.world().resource::<Messages<VfxInRoom>>().get_cursor();
    let mut said = |app: &bevy::prelude::App, frames: &mut Vec<String>| {
        for message in bubbles.read(app.world().resource::<Messages<VfxInRoom>>()) {
            if let VfxMessage::SpeechBubble { text, .. } = &message.vfx {
                frames.push(text.clone());
            }
        }
    };
    for press in 1..=2 {
        let mut lines = Vec::new();
        let offered = format!(
            "{:?}",
            app.world().resource::<ambition_platformer2d::interaction_runtime::InteractSelection>().of(scout).map(|c| (c.operation, c.target))
        );
        let frog_mind = format!(
            "{:?} {:?}",
            app.world().get::<ambition_platformer2d::combat::components::ActorDisposition>(frog),
            app.world().get::<ambition_platformer2d::combat::components::ActorAggression>(frog).map(|a| a.mode)
        );
        Buttonlike::press(&KeyCode::KeyF, app.world_mut());
        app.update();
        said(&app, &mut lines);
        Buttonlike::release(&KeyCode::KeyF, app.world_mut());
        for _ in 0..30 {
            app.update();
            said(&app, &mut lines);
            assert!(!dialog_active(&app), "press {press}: Interact opened a talk with the frog");
        }
        assert!(
            lines.iter().any(|line| line == "Ribbit"),
            "press {press}: the frog did not ribbit: {lines:?} (Scout at {:?}, the frog {frog:?} at {:?}; offered {offered}; frog {frog_mind})",
            scout_at(&app),
            frog_at(&app)
        );
        assert!(app.world().get::<ControlHolds>(scout).is_none(), "press {press}: the ribbit held Scout");
        for _ in 0..40 {
            app.update();
        }
    }
    // Scout walks on: the bubble locked nothing.
    let before = scout_at(&app).x;
    {
        let mut keys = crate::common::walk::Keys::new(&mut app);
        use crate::common::walk::Walker as _;
        for _ in 0..30 {
            keys.step(Press { axis: -1.0, ..Press::default() });
        }
    }
    assert!(scout_at(&app).x < before - 10.0, "Scout could not walk after the ribbits");
    let at = frog_at(&app);
    go_to(&mut app, Vec2::new(at.x - 28.0, at.y), "back beside the frog");

    let mut hits = app.world().resource::<Messages<ResolvedBodyHit>>().get_cursor();
    let mut landed = false;
    let mut lines = Vec::new();
    for _ in 0..6 {
        Buttonlike::press(&KeyCode::KeyX, app.world_mut());
        app.update();
        said(&app, &mut lines);
        Buttonlike::release(&KeyCode::KeyX, app.world_mut());
        for _ in 0..20 {
            app.update();
            said(&app, &mut lines);
            landed |= hits
                .read(app.world().resource::<Messages<ResolvedBodyHit>>())
                .any(|hit| hit.attacker == Some(scout) && hit.victim == frog);
        }
        if landed && lines.iter().any(|line| line == "Ribbit!") {
            break;
        }
    }
    assert!(landed, "Scout's strike did not land on the frog");
    assert!(lines.iter().any(|line| line == "Ribbit!"), "the struck frog did not say Ribbit!: {lines:?}");
}
