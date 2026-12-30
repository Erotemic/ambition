//! The sandbox's door-lock lab (`door_lock_lab`, from the hub's ground floor):
//! its chained door takes the key on its floor, and either reset switch, the
//! one in the lab or the one in the room behind the door, locks it again
//! (`docs/planning/engine/door-locks.md`). The key comes back after it is
//! taken, so the door can be opened again.

use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::world::rooms::{ShutterPhase, DoorLockPhases};

use crate::common::{base, door_to, fixed_60hz_room_options, walk_through_the_door_to};

const LAB: &str = "door_lock_lab";
const KEYED: &str = "door_lock_lab_keyed";
const HUB: &str = "central_hub_complex";
const DOOR: &str = "lab_key_door";
const KEY: &str = "barrowwardkey";

fn phase(sim: &Platformer2dSimHarness) -> ShutterPhase {
    sim.world().resource::<DoorLockPhases>().phase(DOOR)
}

fn keys(sim: &mut Platformer2dSimHarness) -> u32 {
    item_count(sim, KEY)
}

fn item_count(sim: &mut Platformer2dSimHarness, id: &str) -> u32 {
    let world = sim.world_mut();
    let mut state = bevy::ecs::system::SystemState::<ambition_platformer2d::items::ItemCatalogRead>::new(world);
    let key = state.get(world).expect("the item catalog").get().item_by_dialog_id(id).expect("the key is a catalog item");
    world.resource::<ambition_platformer2d::items::OwnedItems>().count(key)
}

fn settle(sim: &mut Platformer2dSimHarness, frames: usize) {
    for _ in 0..frames {
        sim.step(base());
    }
}

/// Stand where the key lies (208 px west of the chained door's middle, as the
/// lab's generator places it) and let it be taken.
fn take_the_key(sim: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::engine_core::AabbExt as _;
    let door = door_to(sim, KEYED).aabb.center();
    sim.teleport_player((door.x - 208.0, door.y));
    settle(sim, 30);
}

/// One Interact in the chained door: with a key, it unlocks and opens.
fn press_the_door(sim: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::engine_core::AabbExt as _;
    let door = door_to(sim, KEYED).aabb.center();
    sim.teleport_player((door.x, door.y));
    sim.step(base());
    sim.step(AgentAction {
        interact: true,
        ..base()
    });
    settle(sim, 90);
}

fn press_the_switch(sim: &mut Platformer2dSimHarness, id: &str) {
    let at = {
        let world = sim.world_mut();
        world
            .query::<(
                &ambition_platformer2d::interaction_runtime::switches::SwitchFeature,
                &ambition_platformer2d::engine_core::geometry::CenteredAabb,
            )>()
            .iter(world)
            .find(|(feature, _)| feature.activation.id == id)
            .map(|(_, aabb)| (aabb.center.x, aabb.center.y))
            .unwrap_or_else(|| panic!("the room authors the switch {id}"))
    };
    sim.teleport_player(at);
    sim.step(base());
    sim.step(AgentAction {
        interact: true,
        ..base()
    });
    settle(sim, 60);
}

#[test]
fn a_key_lock_locks_again_at_its_switch() {
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(LAB)).expect("the lab boots");
    settle(&mut sim, 10);
    assert_eq!(phase(&sim), ShutterPhase::Shut, "the chained door starts locked");

    // The lab is the hub's: through its door and back.
    assert_eq!(walk_through_the_door_to(&mut sim, HUB), HUB);
    settle(&mut sim, 10);
    assert_eq!(walk_through_the_door_to(&mut sim, LAB), LAB);
    settle(&mut sim, 10);

    take_the_key(&mut sim);
    assert_eq!(keys(&mut sim), 1, "the key on the lab floor is taken");
    press_the_door(&mut sim);
    assert_eq!(phase(&sim), ShutterPhase::Open, "the key opens the chained door");
    assert_eq!(keys(&mut sim), 0, "and is spent");

    // Locked again from the far side: the way back out is not the lock.
    assert_eq!(walk_through_the_door_to(&mut sim, KEYED), KEYED);
    press_the_switch(&mut sim, "door_lock_lab_keyed_reset");
    assert_eq!(walk_through_the_door_to(&mut sim, LAB), LAB);
    settle(&mut sim, 60);
    assert_eq!(phase(&sim), ShutterPhase::Shut, "the far switch locked the chained door");

    // The key has come back: open it again and lock it at the lab's switch.
    settle(&mut sim, 180);
    take_the_key(&mut sim);
    assert_eq!(keys(&mut sim), 1, "the key comes back after it is taken");
    press_the_door(&mut sim);
    assert_eq!(phase(&sim), ShutterPhase::Open);
    press_the_switch(&mut sim, "door_lock_lab_reset");
    assert_eq!(phase(&sim), ShutterPhase::Shut, "the lab's switch locked the chained door");
}

#[test]
fn the_mine_key_opens_the_chained_door_once() {
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_salt_run")).unwrap();
    settle(&mut sim, 30);
    let press = |sim: &mut Platformer2dSimHarness, x| {
        sim.teleport_player((x, 374.0));
        sim.step(base());
        sim.step(AgentAction { interact: true, ..base() });
        settle(sim, 55);
    };
    let opened = |sim: &Platformer2dSimHarness| sim.world()
        .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data().flag("door_lock_open.salt_run_boss_door");
    press(&mut sim, 4056.0);
    assert!(!opened(&sim));
    assert_eq!(item_count(&mut sim, "saltminekey"), 0);
    press(&mut sim, 3970.0);
    assert_eq!(item_count(&mut sim, "saltminekey"), 1);
    press(&mut sim, 4056.0);
    assert!(opened(&sim));
    assert_eq!(item_count(&mut sim, "saltminekey"), 0);
}
