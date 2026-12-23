#![cfg(feature = "rl_sim")]
//! A7 / IR: a creator rebuilt by room construction starts its mint sequence
//! past the children the session retains of it
//! (`docs/planning/engine/item-recipes-and-live-continuity.md`, "Reseed a
//! rebuilt creator from the admitted item horizon").
//!
//! The crossed road: Alice possesses the hub's authored dog, equips a bag
//! item into its hand and throws it, which mints a child of the dog after
//! the last checkpoint. She lets the dog go and leaves; the hub retires, and
//! the dog and its child go with it. She comes back: construction rebuilds
//! the dog (a new entity, the same `SimId`) and the child from its retained
//! recipe. She possesses the dog again and throws a second item of another
//! kind. The two must be two occurrences: two semantic ids, two physical
//! roots, two recipes of their own kinds, there and after another return.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use crate::common::{base, door_to, fixed_60hz_room_sim};
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::engine_core::{BodyKinematics, ControlFrame, Vec2};
use ambition_platformer2d::item::Item;
use ambition_platformer2d::platformer::construction::SpawnOrigin;
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::Entity;

const HOME: &str = "central_hub_complex";
const DOG: &str = "npc_companion_dog";
fn first() -> Item { ambition_platformer2d::items::test_item("gunsword") }
fn second() -> Item { ambition_platformer2d::items::test_item("portalgun") }

fn the_dog(sim: &mut Platformer2dSimHarness) -> Vec<(Entity, SimId)> {
    let world = sim.world_mut();
    world
        .query::<(Entity, &CharacterForm, &SimId)>()
        .iter(world)
        .filter(|(_, worn, _)| worn.id() == DOG)
        .map(|(entity, _, id)| (entity, id.clone()))
        .collect()
}

/// Every live ground item the dog minted: id, entity, spec id, position.
fn dogs_children(sim: &mut Platformer2dSimHarness, dog: &SimId) -> Vec<(SimId, Entity, String, Vec2)> {
    let world = sim.world_mut();
    let mut found: Vec<_> = world
        .query::<(Entity, &SimId, &SpawnOrigin, &ambition_platformer2d::held_items::GroundItem, &BodyKinematics)>()
        .iter(world)
        .filter(|(_, _, origin, ..)| matches!(origin, SpawnOrigin::Dynamic { parent, .. } if parent == dog))
        .map(|(entity, id, _, item, kin)| (id.clone(), entity, item.spec.id.clone(), kin.pos))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// The session's retained recipes of the dog's children: id and spec id.
fn retained(sim: &Platformer2dSimHarness, dog: &SimId) -> Vec<(SimId, String)> {
    use ambition_platformer2d::item_runtime::pickup::minted_horizon::RetainedMintRecipes;
    let recipes = ambition_platformer2d::platformer::lifecycle::session_world_component::<RetainedMintRecipes>(sim.world())
        .expect("the session retains its mint recipes");
    recipes
        .recipes()
        .rows()
        .filter(|(_, description)| matches!(&description.origin, SpawnOrigin::Dynamic { parent, .. } if parent == dog))
        .map(|(id, description)| (id.clone(), description.held_item.clone()))
        .collect()
}

fn possessed(sim: &Platformer2dSimHarness) -> Option<Entity> {
    sim.world()
        .resource::<ambition_platformer2d::actors::control::possession::PossessionState>()
        .get(PlayerSlot::PRIMARY)
        .possessed
}

fn down_interact(press: bool) -> AgentAction {
    AgentAction { move_y: 1.0, interact: press, interact_held: true, ..base() }
}

fn place(sim: &mut Platformer2dSimHarness, body: Entity, at: Vec2) {
    let mut kin = sim.world_mut().get_mut::<BodyKinematics>(body).expect("the body has kinematics");
    kin.pos = at;
    kin.vel = Vec2::ZERO;
}

fn player(sim: &mut Platformer2dSimHarness) -> Entity {
    let world = sim.world_mut();
    world
        .query_filtered::<Entity, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>()
        .single(world)
        .expect("one primary player")
}

/// Alice beside the dog, holding Down+Interact until she drives it.
fn possess_the_dog(sim: &mut Platformer2dSimHarness) -> Entity {
    let [(dog, _)] = the_dog(sim)[..] else { panic!("setup: the hub stages one dog: {:?}", the_dog(sim)) };
    let at = sim.world().get::<BodyKinematics>(dog).expect("the dog's body").pos;
    let alice = player(sim);
    place(sim, alice, Vec2::new(at.x - 40.0, at.y));
    for i in 0..900 {
        sim.step(down_interact(i == 0));
        if possessed(sim) == Some(dog) {
            return dog;
        }
    }
    panic!("setup: Alice never possessed the dog");
}

fn release(sim: &mut Platformer2dSimHarness) {
    sim.step(base());
    sim.step(down_interact(true));
    sim.step_n(base(), 10);
    assert_eq!(possessed(sim), None, "setup: the release did not take");
}

/// Give `item`, equip it into the driven body's hand by the seat's request,
/// and throw it (Shield+Attack): with no object behind the hand, the throw
/// mints one, a child of the hand's body.
fn throw_a_new(sim: &mut Platformer2dSimHarness, body: Entity, item: Item) {
    sim.world_mut().write_message(ambition_platformer2d::item::ItemGrantRequested { participant: None, item, count: 1 });
    sim.step_n(base(), 4);
    sim.world_mut().write_message(ambition_platformer2d::items::ItemEquipRequested { participant: PlayerSlot::PRIMARY, item });
    sim.step_n(base(), 3);
    assert!(
        sim.world().get::<ambition_platformer2d::combat::held_items::HeldItem>(body).is_some(),
        "setup: the dog's hand does not hold the {item:?}"
    );
    sim.step_frame(ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD), ..ControlFrame::default() });
    sim.step_n(base(), 120);
}

/// Alice through the hub's door to its first neighbour and back again: the
/// hub retires and is built again.
fn leave_and_return(sim: &mut Platformer2dSimHarness) {
    let away = {
        let world = sim.world_mut();
        let set = world.query::<&ambition_platformer2d::world::rooms::RoomSet>().iter(world).next().expect("a room set").clone();
        let mut neighbours: Vec<String> = set
            .canonical_links()
            .iter()
            .filter(|link| link.from_room == HOME && link.to_room != HOME)
            .map(|link| link.to_room.clone())
            .collect();
        neighbours.sort();
        neighbours.into_iter().next().expect("the hub has a door to another room")
    };
    for target in [away.as_str(), HOME] {
        use ambition_platformer2d::engine_core::AabbExt as _;
        crate::common::doors_cross_at_once(sim);
        let before = sim.observation().active_room.clone();
        let door = door_to(sim, target).aabb.center();
        let alice = player(sim);
        place(sim, alice, door);
        let mut crossed = false;
        for _ in 0..120 {
            if sim.step(AgentAction { interact: true, interact_held: true, ..base() }).active_room != before {
                crossed = true;
                break;
            }
        }
        assert!(crossed, "setup: Alice did not go through the door of '{before}' to '{target}'");
        sim.step_n(base(), 30);
    }
}

#[test]
fn a_rebuilt_creator_mints_past_the_child_its_room_kept() {
    let mut sim = fixed_60hz_room_sim(HOME);
    sim.step_n(base(), 10);
    let dog = possess_the_dog(&mut sim);
    let dog_id = the_dog(&mut sim)[0].1.clone();
    throw_a_new(&mut sim, dog, first());
    let first = dogs_children(&mut sim, &dog_id);
    let [(ref first_id, first_entity, ref first_kind, _)] = first[..] else {
        panic!("setup: the throw minted one child of the dog: {first:?}");
    };
    let (first_id, first_kind) = (first_id.clone(), first_kind.clone());
    release(&mut sim);

    leave_and_return(&mut sim);
    let rebuilt = the_dog(&mut sim);
    let [(rebuilt_dog, ref rebuilt_id)] = rebuilt[..] else { panic!("the hub did not rebuild one dog: {rebuilt:?}") };
    assert_ne!(rebuilt_dog, dog, "premise: the dog was retired with its room and built again");
    assert_eq!(*rebuilt_id, dog_id, "the rebuilt dog is not the same authored occurrence");
    let kept = dogs_children(&mut sim, &dog_id);
    assert!(
        matches!(kept[..], [(ref id, entity, ref kind, _)] if *id == first_id && *kind == first_kind && entity != first_entity),
        "the first child was not rebuilt as itself (a new entity, its id and kind): {kept:?}"
    );

    // The rebuilt dog throws a second item from a clear place.
    let dog = possess_the_dog(&mut sim);
    let clear = kept[0].3 + Vec2::new(-160.0, -8.0);
    place(&mut sim, dog, clear);
    throw_a_new(&mut sim, dog, second());
    let children = dogs_children(&mut sim, &dog_id);
    let recipes = retained(&sim, &dog_id);
    println!("[A7 crossed road] first {first_id:?} ({first_kind}); children now {children:?}; retained {recipes:?}");
    assert_eq!(children.len(), 2, "the second throw did not make a second occurrence: {children:?}");
    assert_ne!(children[0].0, children[1].0, "two physical roots share one semantic id: {children:?}");
    assert_ne!(children[0].1, children[1].1, "the two children are one entity");
    let mut kinds: Vec<_> = children.iter().map(|(_, _, kind, _)| kind.clone()).collect();
    kinds.sort();
    let mut expected = recipes.iter().map(|(_, kind)| kind.clone()).collect::<Vec<_>>();
    expected.sort();
    assert_eq!(recipes.len(), 2, "the session does not retain a recipe for each child: {recipes:?}");
    assert_eq!(kinds, expected, "a recipe was overwritten: live kinds {kinds:?}, retained {recipes:?}");
    for (id, _, kind, _) in &children {
        assert!(recipes.contains(&(id.clone(), kind.clone())), "{id:?} ({kind}) has no recipe of its own: {recipes:?}");
    }

    // And again: both are rebuilt, as two.
    release(&mut sim);
    leave_and_return(&mut sim);
    let again = dogs_children(&mut sim, &dog_id);
    let ids: Vec<_> = again.iter().map(|(id, _, kind, _)| (id.clone(), kind.clone())).collect();
    let before: Vec<_> = children.iter().map(|(id, _, kind, _)| (id.clone(), kind.clone())).collect();
    assert_eq!(ids, before, "after another return the children are not the same two");
}
