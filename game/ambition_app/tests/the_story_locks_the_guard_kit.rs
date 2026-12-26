//! Flight, the shot, the shield, the roll and the grab are locks of the story:
//! Scout has each only while the bag holds an item that opens it, and god mode
//! opens them all (`items.ron`, `ambition_platformer2d::item_runtime::unlocks`).

#![cfg(feature = "rl_sim")]

use crate::common::base;
use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::combat::capture::CapturedBy;
use ambition_platformer2d::combat::moveset::MovePlayback;
use ambition_platformer2d::dev_tools::dev_tools::EditableAbilitySet;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::items::{ItemCatalog, OwnedItems};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::sim::{ControlButton, ControlButtons};

/// Scout in `room` as a story starts: the sword in the bag, god mode off.
fn story_start(room: &str) -> Platformer2dSimHarness {
    with_the_storys_bag(crate::the_gate_network::room(room))
}

fn with_the_storys_bag(mut sim: Platformer2dSimHarness) -> Platformer2dSimHarness {
    sim.world_mut().resource_mut::<EditableAbilitySet>().unlock_all_abilities = false;
    {
        let world = sim.world_mut();
        let catalog = world.resource::<ItemCatalog>().clone();
        let mut bag = world.resource_mut::<OwnedItems>();
        for item in catalog.items() {
            let count = bag.count(item);
            bag.take(item, count);
        }
        bag.grant(&catalog, catalog.item("swordstance").unwrap(), 1);
    }
    sim.step_n(base(), 60);
    sim
}

fn give(sim: &mut Platformer2dSimHarness, id: &str) {
    let world = sim.world_mut();
    let catalog = world.resource::<ItemCatalog>().clone();
    let item = catalog.item(id).unwrap_or_else(|| panic!("no item `{id}`"));
    world.resource_mut::<OwnedItems>().grant(&catalog, item, 1);
    sim.step_n(base(), 3);
}

/// Fly, shot, shield, roll, grab.
fn locks(sim: &mut Platformer2dSimHarness) -> [bool; 5] {
    let world = sim.world_mut();
    let kit = world.query_filtered::<&ae::BodyAbilities, PrimaryPlayerOnly>().single(world).unwrap().abilities;
    [kit.fly && kit.fly_toggle, kit.ranged, kit.shield, kit.dodge, kit.grab]
}

fn held(buttons: ControlButtons, side: f32) -> ae::ControlFrame {
    ae::ControlFrame { buttons, axis_x: side, ..Default::default() }
}

fn player(sim: &mut Platformer2dSimHarness) -> bevy::prelude::Entity {
    let world = sim.world_mut();
    world.query_filtered::<bevy::prelude::Entity, PrimaryPlayerOnly>().single(world).unwrap()
}

#[test]
fn each_lock_opens_with_its_own_item_and_god_mode_opens_them_all() {
    let mut sim = story_start("central_hub_complex");
    assert_eq!(locks(&mut sim), [false; 5], "a story starts with none of them");
    let mut open = [false; 5];
    for (at, id) in [(0, "flight"), (1, "lightning"), (2, "shield"), (3, "roll"), (4, "grab")] {
        give(&mut sim, id);
        open[at] = true;
        assert_eq!(locks(&mut sim), open, "`{id}` opens its own verb and no other");
    }
    let mut sim = story_start("central_hub_complex");
    sim.world_mut().resource_mut::<EditableAbilitySet>().unlock_all_abilities = true;
    sim.step_n(base(), 5);
    assert_eq!(locks(&mut sim), [true; 5], "All Abilities opens them");
    let mut sim = story_start("central_hub_complex");
    sim.world_mut().insert_resource(ae::DeveloperPowers { every_item: true, ..Default::default() });
    sim.step_n(base(), 5);
    assert_eq!(locks(&mut sim), [true; 5], "Every Item opens them");
}

/// Shield and a direction is the roll, and Scout needs no shield for it.
#[test]
fn the_guard_button_rolls_scout_once_the_roll_is_learned() {
    let mut sim = story_start("central_hub_complex");
    let me = player(&mut sim);
    let rolls = |sim: &mut Platformer2dSimHarness| {
        let frame = held(ControlButtons::NONE.hold(ControlButton::SHIELD), 1.0);
        let mut rolled = false;
        for _ in 0..6 {
            sim.step_frame(frame);
            rolled |= sim
                .world()
                .get::<ae::MotionModel>(me)
                .is_some_and(|model| matches!(model, ae::MotionModel::AxisSwept(axis) if axis.state.evade.is_on_the_floor()));
        }
        sim.step_n(base(), 60);
        rolled
    };
    assert!(!rolls(&mut sim), "no roll before it is learned");
    give(&mut sim, "dash");
    assert!(!rolls(&mut sim), "and no dash in its place");
    give(&mut sim, "roll");
    assert!(rolls(&mut sim), "with the roll");
    give(&mut sim, "shield");
    assert!(rolls(&mut sim), "with the shield as well");
}

/// Scout takes hold of a foe of Scout's own size and throws it, once the grab is
/// learned.
#[test]
fn scout_holds_and_throws_a_foe_once_the_grab_is_learned() {
    /// Arm's length: past the foe's touch, which hurts.
    const REACH: f32 = 40.0;
    let grab = held(ControlButtons::NONE.press(ControlButton::GRAB), 0.0);
    let holds = |sim: &mut Platformer2dSimHarness, foe: bevy::prelude::Entity| {
        let me = player(sim);
        let gap = |sim: &Platformer2dSimHarness| {
            let at = |body| sim.world().get::<ae::BodyKinematics>(body).unwrap().pos.x;
            at(foe) - at(me)
        };
        for _ in 0..60 {
            if gap(sim).abs() <= REACH {
                break;
            }
            let side = gap(sim).signum() * 0.6;
            sim.step_frame(held(ControlButtons::NONE, side));
        }
        sim.step_frame(grab);
        let mut caught = false;
        for _ in 0..12 {
            sim.step_n(base(), 1);
            caught |= sim.world().get::<CapturedBy>(foe).is_some();
        }
        caught
    };
    let meet = |sim: &mut Platformer2dSimHarness, name: &str, character: &str, half: (f32, f32)| {
        let me = player(sim);
        let mine = *sim.world().get::<ae::BodyKinematics>(me).unwrap();
        let feet = mine.pos.y + mine.size().y * 0.5;
        sim.spawn_enemy_character_at(
            name,
            name,
            (mine.pos.x + mine.facing * 70.0, feet - half.1),
            half,
            ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive,
            character,
        );
        let world = sim.world_mut();
        // A staged spawn names no live room, so it is given Scout's.
        let room = *world.get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(me).expect("Scout's room");
        let foe = world
            .query::<(bevy::prelude::Entity, &ambition_platformer2d::combat::components::FeatureId)>()
            .iter(world)
            .find(|(_, id)| id.as_str() == name)
            .expect("the foe was built")
            .0;
        world.entity_mut(foe).insert(room);
        sim.step_n(base(), 45);
        let world = sim.world();
        let ground = world.get::<ae::body_clusters::BodyGroundState>(foe).unwrap();
        assert!(ground.on_ground, "premise: {character} stands");
        foe
    };

    let mut sim = story_start("central_hub_complex");
    let goblin = meet(&mut sim, "grab_goblin", "goblin", (12.0, 18.0));
    assert!(!holds(&mut sim, goblin), "no hold before the grab is learned");
    sim.step_n(base(), 30);
    give(&mut sim, "grab");
    assert!(holds(&mut sim, goblin), "Scout holds the goblin");
    let me = player(&mut sim);
    let health = |sim: &Platformer2dSimHarness, body| {
        sim.world().get::<ambition_platformer2d::characters::actor::BodyHealth>(body).map_or(0, |health| health.current())
    };
    let unhurt = health(&sim, me);
    sim.step_n(base(), 20);
    assert!(sim.world().get::<CapturedBy>(goblin).is_some(), "the hold lasts");
    assert_eq!(health(&sim, me), unhurt, "the touch of a held foe does not hurt its captor");
    // Forward is a throw.
    let facing = sim.world().get::<ae::BodyKinematics>(me).unwrap().facing;
    let whole = health(&sim, goblin);
    for _ in 0..40 {
        sim.step_frame(held(ControlButtons::NONE, facing));
    }
    assert!(sim.world().get::<CapturedBy>(goblin).is_none(), "the throw lets go");
    assert!(health(&sim, goblin) < whole, "and it hurts");
    assert_eq!(health(&sim, me), unhurt, "it goes away from Scout");
}
