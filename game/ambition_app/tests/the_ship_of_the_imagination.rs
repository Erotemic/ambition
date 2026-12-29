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
use bevy::prelude::Entity;

use crate::common::base;

fn use_the_item(sim: &mut Platformer2dSimHarness) {
    let world = sim.world_mut();
    let item = ambition_platformer2d::items::item_catalog(world).item("imaginationship").expect("the ship has an item");
    // As the menu asks: a rewind asks again.
    ambition_platformer2d::platformer::host_intents::write_host_intent(world, ItemUseRequested { participant: PlayerSlot(0), item });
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
        .with_required_start_room("frontier_belt");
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
    let (mut before, mut after) = (0.0, 0.0);
    for _ in 0..900 {
        before = after;
        room = sim.try_step(AgentAction { move_y: -1.0, ..base() }).expect("a tick").active_room;
        after = ship_speed(&mut sim);
        if room == ambition_content::sky::WESTERN {
            break;
        }
    }
    assert_eq!(room, ambition_content::sky::WESTERN, "the ship does not reach the sky; Scout at {:?}", scout(&mut sim).1);
    assert!(before > 100.0 && after >= before * 0.95, "the ship keeps its speed into the sky: {before} to {after}");
    wait(&mut sim, 30);
    assert!(scout(&mut sim).2, "Scout is still aboard in the sky");
    assert_eq!(ships(&mut sim).len(), 1, "the ship came along");
}

#[test]
fn a_second_use_sends_the_ship_away() {
    let options = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room("frontier_belt");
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
        .with_required_start_room("frontier_belt");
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

/// Bring the ship out beside Scout and board it.
pub fn board_the_ship(sim: &mut Platformer2dSimHarness) {
    use_the_item(sim);
    for _ in 0..100 {
        sim.try_step(base()).expect("a tick");
    }
    sim.try_step(AgentAction { interact: true, ..base() }).expect("a tick");
    for _ in 0..5 {
        sim.try_step(base()).expect("a tick");
    }
    assert!(scout(sim).2, "Scout is not in the ship");
}

/// How fast the ship flies (px/s).
pub fn ship_speed(sim: &mut Platformer2dSimHarness) -> f32 {
    let world = sim.world_mut();
    let mut query = world.query::<(&CharacterForm, &ae::BodyKinematics)>();
    query.iter(world).find(|(form, _)| form.id() == SHIP).expect("a ship").1.vel.length()
}

/// How fast the ship goes in the picture of `room`: a way round a planet counts
/// for more, the higher it is flown.
pub fn ship_speed_seen(sim: &mut Platformer2dSimHarness, room: &str) -> f32 {
    use ambition_content::sky::{round_factor, Planet, GROUND_Y};
    let world = sim.world_mut();
    let mut query = world.query::<(&CharacterForm, &ae::BodyKinematics)>();
    let ship = query.iter(world).find(|(form, _)| form.id() == SHIP).expect("a ship").1;
    let round = Planet::with_sky(room).map_or(1.0, |planet| round_factor(planet, GROUND_Y - ship.pos.y));
    ae::Vec2::new(ship.vel.x * round, ship.vel.y).length()
}

/// Whether a ship is in warp.
pub fn warping(sim: &mut Platformer2dSimHarness) -> bool {
    let world = sim.world_mut();
    let mut query = world.query::<(&CharacterForm, &ae::BodyEffects)>();
    query.iter(world).any(|(form, effects)| form.id() == SHIP && effects.holds(ambition_content::sky::warp::WARP))
}

fn sim_in(room: &str) -> Platformer2dSimHarness {
    let options =
        crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()).with_required_start_room(room);
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds");
    for _ in 0..30 {
        sim.try_step(base()).expect("a tick");
    }
    sim
}

/// Scout on the open ground of Sage Basin, a stretch of the Western's belt.
fn in_sage_basin() -> Platformer2dSimHarness {
    let mut sim = sim_in("frontier_belt");
    crate::common::walk::stand_at_the_arrival(sim.world_mut(), "frontier_belt_sage_basin");
    for _ in 0..30 {
        sim.try_step(base()).expect("a tick");
    }
    sim
}

/// Whether a press of Attack starts a move of Scout's.
fn attacks(sim: &mut Platformer2dSimHarness) -> bool {
    let mut seen = false;
    for tick in 0..20 {
        sim.try_step(AgentAction { attack: tick == 2, ..base() }).expect("a tick");
        let body = scout(sim).0;
        seen |= sim.world_mut().get::<ambition_platformer2d::combat::moveset::MovePlayback>(body).is_some();
    }
    seen
}

#[test]
fn scout_does_not_attack_from_inside_the_ship() {
    let mut sim = in_sage_basin();
    assert!(attacks(&mut sim), "on foot, Scout attacks");
    for _ in 0..60 {
        sim.try_step(base()).expect("a tick");
    }
    board_the_ship(&mut sim);
    assert!(!attacks(&mut sim), "Scout attacks through the hull");
    assert!(scout(&mut sim).2, "the press does not throw Scout out");
}

/// Every control that is not the stick, Interact or Warp, one after another.
fn mashed(tick: usize) -> AgentAction {
    let on = |nth: usize| tick / 4 % 12 == nth;
    AgentAction {
        jump: on(0) && tick % 4 == 0,
        jump_held: on(0),
        attack: on(1) && tick % 4 == 0,
        attack_held: on(1),
        special: on(2) && tick % 4 == 0,
        special_held: on(2),
        blink: on(3) && tick % 4 == 0,
        blink_held: on(3),
        blink_released: on(4) && tick % 4 == 0,
        pogo: on(5) && tick % 4 == 0,
        projectile: on(6) && tick % 4 == 0,
        projectile_held: on(6),
        projectile_released: on(7) && tick % 4 == 0,
        fly_toggle: on(8) && tick % 4 == 0,
        modifier: on(9) && tick % 4 == 0,
        modifier_held: on(9),
        ..base()
    }
}

/// No button of Scout's own changes anything while Scout is in the ship: the
/// flight, the bodies in the room and Scout's own resources are the same as
/// with no button pressed.
#[test]
fn scouts_own_buttons_do_nothing_inside_the_ship() {
    let fly = |mash: bool| {
        let mut sim = in_sage_basin();
        board_the_ship(&mut sim);
        let mut path = Vec::new();
        for tick in 0..240 {
            let steer = if tick < 120 { (0.5, -0.4) } else { (-0.5, 0.0) };
            let press = if mash { mashed(tick) } else { base() };
            sim.try_step(AgentAction { move_x: steer.0, move_y: steer.1, ..press }).expect("a tick");
            let (body, at, aboard) = scout(&mut sim);
            assert!(aboard, "tick {tick}: a button threw Scout out");
            let world = sim.world_mut();
            assert!(world.get::<ambition_platformer2d::combat::moveset::MovePlayback>(body).is_none(), "tick {tick}: a move");
            let bodies = world.query::<&ae::BodyKinematics>().iter(world).count();
            path.push((at.x, at.y, bodies));
        }
        path
    };
    let (quiet, mashed) = (fly(false), fly(true));
    if let Some(tick) = (0..quiet.len()).find(|tick| quiet[*tick] != mashed[*tick]) {
        panic!("tick {tick}: {:?} with no button, {:?} with them", quiet[tick], mashed[tick]);
    }
}

/// In the ship nothing in the world reaches Scout, and outside it does again.
#[test]
fn nothing_reaches_scout_inside_the_ship() {
    use ambition_platformer2d::combat::components::DamageableVolumes;
    let mut sim = in_sage_basin();
    let reached = |sim: &mut Platformer2dSimHarness| {
        let body = scout(sim).0;
        !sim.world_mut().get::<DamageableVolumes>(body).expect("Scout has hurt volumes").intangible()
    };
    assert!(reached(&mut sim));
    board_the_ship(&mut sim);
    assert!(!reached(&mut sim), "a hit goes through the hull");
    for _ in 0..40 {
        sim.try_step(base()).expect("a tick");
    }
    sim.try_step(AgentAction { interact: true, ..base() }).expect("a tick");
    for _ in 0..5 {
        sim.try_step(base()).expect("a tick");
    }
    assert!(!scout(&mut sim).2, "Interact gets out");
    assert!(reached(&mut sim), "Scout is out of the ship and still out of reach");
}

/// Whether Attack fires the portal gun that Scout holds.
fn fires_the_portal_gun(sim: &mut Platformer2dSimHarness) -> bool {
    use ambition_platformer2d::portal::FirePortalGenerator;
    (0..20).any(|tick| {
        sim.try_step(AgentAction { attack: tick % 6 == 2, ..base() }).expect("a tick");
        let fired = sim.world_mut().resource::<bevy::prelude::Messages<FirePortalGenerator>>();
        fired.iter_current_update_messages().next().is_some()
    })
}

#[test]
fn the_portal_gun_is_not_fired_from_inside_the_ship() {
    let mut sim = in_sage_basin();
    let world = sim.world_mut();
    let item = ambition_platformer2d::items::item_catalog(world).item("portalgun").expect("the gun is an item");
    world.resource_mut::<ae::DeveloperPowers>().every_item = true;
    ambition_platformer2d::platformer::host_intents::write_host_intent(
        world,
        ambition_platformer2d::items::ItemEquipRequested { participant: PlayerSlot(0), item },
    );
    for _ in 0..10 {
        sim.try_step(base()).expect("a tick");
    }
    assert!(fires_the_portal_gun(&mut sim), "on foot, Scout fires it");
    board_the_ship(&mut sim);
    assert!(!fires_the_portal_gun(&mut sim), "Scout fires it through the hull");
}

/// Whether Down and Interact, held, with the room's people at Scout's place,
/// takes one of them over.
fn takes_somebody_over(sim: &mut Platformer2dSimHarness) -> bool {
    use ambition_platformer2d::characters::control::DrivingParticipant;
    let world = sim.world_mut();
    let people: Vec<Entity> = world
        .query_filtered::<(Entity, &CharacterForm), bevy::prelude::Without<ambition_platformer2d::platformer::markers::PlayerEntity>>()
        .iter(world)
        .filter(|(_, form)| form.id() != SHIP)
        .map(|(body, _)| body)
        .collect();
    assert!(!people.is_empty(), "nobody is in the room");
    for _ in 0..150 {
        let near = scout(sim).1;
        for body in &people {
            sim.world_mut().get_mut::<ae::BodyKinematics>(*body).expect("they live").pos = near;
        }
        sim.try_step(AgentAction { move_y: 1.0, interact_held: true, ..base() }).expect("a tick");
        if people.iter().any(|body| sim.world_mut().get::<DrivingParticipant>(*body).is_some()) {
            return true;
        }
    }
    false
}

/// Down is also how the ship is flown down: held with Interact, it takes
/// nobody over through the hull.
#[test]
fn scout_possesses_nobody_from_inside_the_ship() {
    assert!(takes_somebody_over(&mut sim_in("alien_moon_flats")), "on foot, Scout takes somebody over");
    let mut sim = sim_in("alien_moon_flats");
    board_the_ship(&mut sim);
    assert!(!takes_somebody_over(&mut sim), "Scout possesses somebody through the hull");
}

/// Beside somebody to talk to, Interact in the ship is for getting out.
#[test]
fn scout_does_not_talk_from_inside_the_ship() {
    use ambition_platformer2d::interaction_runtime::{InteractOperation, InteractSelection};
    let mut sim = sim_in("alien_moon_flats");
    let operation = |sim: &mut Platformer2dSimHarness| {
        let body = scout(sim).0;
        sim.world_mut().resource::<InteractSelection>().of(body).map(|selected| selected.operation)
    };
    let put = |sim: &mut Platformer2dSimHarness, body: Entity, at: ae::Vec2| {
        sim.world_mut().get_mut::<ae::BodyKinematics>(body).expect("the body lives").pos = at;
        sim.try_step(base()).expect("a tick");
        sim.try_step(base()).expect("a tick");
    };
    let start = scout(&mut sim).1;
    let world = sim.world_mut();
    let people: Vec<ae::Vec2> = world
        .query_filtered::<&ae::BodyKinematics, (bevy::prelude::With<CharacterForm>, bevy::prelude::Without<ambition_platformer2d::platformer::markers::PlayerEntity>)>()
        .iter(world)
        .map(|body| body.pos)
        .collect();
    let beside = people
        .into_iter()
        .find(|at| {
            let body = scout(&mut sim).0;
            put(&mut sim, body, *at);
            operation(&mut sim) == Some(InteractOperation::Talk)
        })
        .expect("somebody on the moon talks");
    let body = scout(&mut sim).0;
    put(&mut sim, body, start);
    board_the_ship(&mut sim);
    let world = sim.world_mut();
    let mut query = world.query::<(Entity, &CharacterForm)>();
    let ship = query.iter(world).find(|(_, form)| form.id() == SHIP).expect("the ship is out").0;
    put(&mut sim, ship, beside);
    assert_eq!(operation(&mut sim), Some(InteractOperation::Dismount));
}

/// The ship's speed after a second and a half of flight to the right, with
/// one press of its Warp button.
fn speed_after_a_press(sim: &mut Platformer2dSimHarness) -> f32 {
    for tick in 0..90 {
        sim.try_step(AgentAction { move_x: 1.0, dash: tick == 5, ..base() }).expect("a tick");
    }
    ship_speed_seen(sim, ambition_content::sky::WESTERN)
}

#[test]
fn the_ship_warps_only_with_its_drive() {
    let options = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room(ambition_content::sky::WESTERN);
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds in the sky");
    sim.try_step(AgentAction { fly_toggle: true, ..base() }).expect("a tick");
    board_the_ship(&mut sim);
    let world = sim.world_mut();
    let drive = ambition_platformer2d::items::item_catalog(world).item("warpdrive").expect("the drive is an item");
    world.resource_mut::<ambition_platformer2d::items::OwnedItems>().take(drive, 1);
    world.resource_mut::<ae::DeveloperPowers>().every_item = false;
    // Climb above the cloud where the drive can reach full speed.
    for _ in 0..60 {
        sim.try_step(AgentAction { move_y: -1.0, ..base() }).expect("a tick");
    }
    let slow = speed_after_a_press(&mut sim);
    assert!(!warping(&mut sim), "it warps with no drive");
    // Every Item fits the drive.
    sim.world_mut().resource_mut::<ae::DeveloperPowers>().every_item = true;
    let fast = speed_after_a_press(&mut sim);
    assert!(warping(&mut sim));
    assert!(slow > 500.0 && fast > slow * 2.0, "{slow} without the drive, {fast} in warp");
    speed_after_a_press(&mut sim);
    assert!(!warping(&mut sim), "a second press does not end it");
}
