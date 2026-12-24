//! Scout's Ship of the Imagination, used as a player uses it: the item's Use
//! brings it out, Interact boards it, the stick flies it up out of the
//! Western into its sky, and it lands Scout somewhere else.

#![cfg(feature = "rl_sim")]

use ambition_app::rl_sim::{AmbitionSim as _, Platformer2dSimHarness, TimestepMode};
use ambition_content::imagination_ship::SHIP;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::items::ItemUseRequested;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_sim_harness::AgentAction;
use bevy::prelude::{Entity, Messages};

use crate::common::base;

fn use_the_item(sim: &mut Platformer2dSimHarness) {
    let world = sim.world_mut();
    let item = ambition_platformer2d::items::item_catalog(world).item("imaginationship").expect("the ship has an item");
    world.resource_mut::<Messages<ItemUseRequested>>().write(ItemUseRequested { participant: PlayerSlot(0), item });
}

fn ships(sim: &mut Platformer2dSimHarness) -> Vec<ae::Vec2> {
    let world = sim.world_mut();
    let mut query = world.query::<(&CharacterForm, &ae::BodyKinematics)>();
    query.iter(world).filter(|(form, _)| form.id() == SHIP).map(|(_, body)| body.pos).collect()
}

fn scout(sim: &mut Platformer2dSimHarness) -> (Entity, ae::Vec2, bool) {
    let world = sim.world_mut();
    let body = world.query_filtered::<Entity, PrimaryPlayerOnly>().iter(world).next().expect("a primary body");
    let aboard = ambition_platformer2d::mount::active_mount_in(world, body).is_some();
    (body, world.get::<ae::BodyKinematics>(body).expect("the body lives").pos, aboard)
}

#[test]
fn scout_calls_the_ship_boards_it_and_flies_it_into_the_sky() {
    let options = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room("frontier_belt_sage_basin");
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds in the Western");
    let wait = |sim: &mut Platformer2dSimHarness, ticks: usize| {
        for _ in 0..ticks {
            sim.try_step(base()).expect("a tick");
        }
    };
    wait(&mut sim, 60);
    assert!(ships(&mut sim).is_empty());
    use_the_item(&mut sim);
    wait(&mut sim, 100);
    let out = ships(&mut sim);
    assert_eq!(out.len(), 1, "one ship comes out");
    let (_, at, _) = scout(&mut sim);
    assert!(out[0].distance(at) < 260.0, "it is beside Scout: {:?} and {at:?}", out[0]);

    sim.try_step(AgentAction { interact: true, ..base() }).expect("a tick");
    wait(&mut sim, 5);
    assert!(scout(&mut sim).2, "Interact boards it");
    // It stays while somebody is in it.
    use_the_item(&mut sim);
    wait(&mut sim, 100);
    assert_eq!(ships(&mut sim).len(), 1, "it does not leave with its pilot");

    let mut room = String::new();
    for _ in 0..900 {
        room = sim.try_step(AgentAction { move_y: -1.0, ..base() }).expect("a tick").active_room;
        if room == ambition_content::sky::WESTERN {
            break;
        }
    }
    assert_eq!(room, ambition_content::sky::WESTERN, "the ship does not reach the sky; Scout at {:?}", scout(&mut sim).1);
    wait(&mut sim, 30);
    assert!(scout(&mut sim).2, "Scout is still aboard in the sky");
    assert_eq!(ships(&mut sim).len(), 1, "the ship came along");
}

#[test]
fn a_second_use_sends_the_ship_away() {
    let options = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room("frontier_belt_sage_basin");
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds in the Western");
    for (uses, expected) in [(1, 1), (2, 0), (3, 1)] {
        for _ in 0..30 {
            sim.try_step(base()).expect("a tick");
        }
        use_the_item(&mut sim);
        for _ in 0..120 {
            sim.try_step(base()).expect("a tick");
        }
        assert_eq!(ships(&mut sim).len(), expected, "after use {uses}");
    }
}

/// The menu uses the item while play is paused; the ship comes when play goes on.
#[test]
fn a_ship_called_from_the_paused_menu_comes_when_play_goes_on() {
    use ambition_platformer2d::platformer::schedule::GameMode;
    use bevy::prelude::{NextState, State};
    let options = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room("frontier_belt_sage_basin");
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds in the Western");
    let wait = |sim: &mut Platformer2dSimHarness, ticks: usize| {
        for _ in 0..ticks {
            sim.try_step(base()).expect("a tick");
        }
    };
    wait(&mut sim, 30);
    sim.world_mut().resource_mut::<NextState<GameMode>>().set(GameMode::Paused);
    wait(&mut sim, 5);
    assert_eq!(*sim.world_mut().resource::<State<GameMode>>().get(), GameMode::Paused);
    use_the_item(&mut sim);
    wait(&mut sim, 30);
    assert!(ships(&mut sim).is_empty(), "nothing appears behind the menu");
    sim.world_mut().resource_mut::<NextState<GameMode>>().set(GameMode::Playing);
    wait(&mut sim, 60);
    assert_eq!(ships(&mut sim).len(), 1, "the call was kept");
}
