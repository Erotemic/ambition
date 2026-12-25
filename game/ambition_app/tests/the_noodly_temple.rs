//! The Noodly Temple: a level of keys and doors, with the Flying Spaghetti
//! Monster in its last room.
//!
//! Seven rooms round one hall (`game/ambition_map_assets/ambition_content/generators/noodly_temple/`).
//! `check_temple.py` there walks a model of the level and proves that it can
//! be finished. This asks the game itself what the model takes as given: that
//! a key that is taken opens its doors and no other, that one wheel opens one
//! gate and shuts another, that the end of a fight opens the grille its room
//! names, and that the monster is in the sanctum.

use std::collections::BTreeSet;

use crate::common::{base, fixed_60hz_room_options};
use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::ldtk_map::LdtkProject;

pub(crate) fn room(id: &str) -> Platformer2dSimHarness {
    let mut sim =
        Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(id))
            .unwrap_or_else(|e| panic!("`{id}` builds: {e}"));
    for _ in 0..30 {
        sim.step(base());
    }
    sim
}

/// The gate solids that stand in the live room, by name: a gated wall is
/// `gated_lock:<its id>` and the wall of a fight is `lockwall:<its encounter>`.
pub(crate) fn standing(sim: &mut Platformer2dSimHarness) -> BTreeSet<String> {
    ambition_platformer2d::platformer::lifecycle::sole_live_room_component::<ambition_platformer2d::world::FeatureEcsWorldOverlay,
    >(
        sim.world_mut())
    .expect("the live room has a collision overlay")
    .gate_solids
    .iter()
    .map(|solid| solid.name.clone())
    .collect()
}

pub(crate) fn stands(sim: &mut Platformer2dSimHarness, wall: &str) -> bool {
    standing(sim).contains(&format!("gated_lock:{wall}"))
}

pub(crate) fn flag(sim: &mut Platformer2dSimHarness, id: &str) -> bool {
    sim.world_mut().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().flag(id)
}

/// Stand on the lever `id` and press Interact once.
pub(crate) fn press(sim: &mut Platformer2dSimHarness, id: &str) {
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
            .unwrap_or_else(|| panic!("the room has no lever `{id}`"))
    };
    sim.teleport_player(at);
    sim.step(base());
    sim.step(AgentAction { interact: true, ..base() });
    for _ in 0..5 {
        sim.step(base());
    }
}

/// Each temple wing connects to the nave. The narthex connects the nave to the hub.
#[test]
pub(crate) fn the_temple_connects_each_wing_to_the_nave() {
    let manifest = ambition_content::worlds::world_manifest();
    let project = LdtkProject::load_default_for_dev(&manifest).expect("the world loads");
    let rooms = project.to_room_set(&manifest, &ambition_app::composed_ldtk_vocabulary()).expect("the world composes");
    let index = |id: &str| {
        rooms.room_index_by_id(id).unwrap_or_else(|| panic!("the world has no room `{id}`"))
    };
    let mut pairs = vec![("central_hub_complex", "noodly_narthex"), ("noodly_narthex", "noodly_nave"),
    ];
    for wing in ["noodly_scullery", "noodly_cistern", "noodly_belfry", "noodly_reliquary", "noodly_sanctum",
    ] {
        pairs.push(("noodly_nave", wing));
    }
    for (a, b) in pairs {
        let (from, to) = (index(a), index(b));
        assert!(rooms.neighboring_room_indices_of(from).contains(&to), "`{a}` has no route to `{b}`");
        assert!(rooms.neighboring_room_indices_of(to).contains(&from), "`{b}` has no route back to `{a}`");
    }
}

/// The swing the view shows for the pool noodle in the player's hand.
pub(crate) fn swing_of_the_noodle(sim: &mut Platformer2dSimHarness,
) -> Option<ambition_platformer2d::sim_view::ItemSwingFact> {
    sim.world_mut()
        .resource::<ambition_platformer2d::sim_view::HeldItemView>()
        .0
        .iter()
        .find(|fact| fact.item_id == "pool_noodle")
        .expect("the view has the noodle in a hand")
        .swing
}

/// Whether the belfry's cracked wall is broken.
pub(crate) fn the_cracked_wall_is_broken(world: &mut bevy::prelude::World) -> bool {
    world
        .query::<(&ambition_platformer2d::combat::components::FeatureName, &ambition_platformer2d::breakables::BreakableFeature)>()
        .iter(world)
        .find(|(name, _)| name.0.as_str() == "a cracked wall")
        .map(|(_, wall)| wall.broken())
        .expect("the belfry has its cracked wall")
}

/// Break the belfry's cracked wall with the player's own inputs. Its foot is
/// level with the head of a body on the ledge east of it, so the body stands
/// there, a little back from it, turns to face it, jumps straight up, and
/// swings west at the top of the jump.
/// It turns on the ground, until it faces the wall (a turnaround takes
/// frames): Ambition locks a body's facing in the air, so a body that walked
/// onto the ledge facing east swung east (12 swings, no hit).
/// A flight is landed first: its held jump climbs past the wall.
pub(crate) fn break_the_cracked_wall(pad: &mut crate::common::walk::Pad<'_>) {
    use crate::common::walk::{Press, Walker as _, walk_to};
    use ambition_platformer2d::engine_core as ae;
    fn player(world: &mut bevy::prelude::World) -> bevy::prelude::Entity {
        world
            .query_filtered::<bevy::prelude::Entity, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
            .single(world)
            .expect("one player")
    }
    // On the ledge (y 1264), a little east of the wall's east face (x 432):
    // a body flush with the block under the wall grabs it when it presses
    // toward it in the air, and a wall grab faces away from the wall.
    walk_to(pad, ae::Vec2::new(466.0, 1264.0)).unwrap_or_else(|e| panic!("to the cracked wall: {e}"));
    // Where the body was each time it swung, for a wall that does not break.
    let mut trace = Vec::new();
    while !the_cracked_wall_is_broken(pad.world_mut()) {
        let world = pad.world_mut();
        let body = player(world);
        assert!(
            trace.len() < 12,
            "the cracked wall did not break after {} swings; holding {:?}; each swing (place, facing, on ground): {trace:?}",
            trace.len(),
            world.get::<ambition_platformer2d::combat::held_items::HeldItem>(body).map(|held| held.spec.id.clone()),
        );
        // Land a flight (a held jump would climb, over the wall), and face
        // the wall while standing.
        if world.get::<ae::BodyFlightState>(body).is_some_and(|flight| flight.fly_enabled) {
            pad.step(Press { fly_toggle: true, ..Press::default() });
            for _ in 0..30 {
                pad.step(Press::default());
            }
        }
        // A turn takes frames (a turnaround): tap toward the wall until the
        // body faces it, then jump straight up and swing (the stick at rest:
        // a forward air toward the wall it faces).
        for _ in 0..30 {
            let world = pad.world_mut();
            let body = player(world);
            if world.get::<ae::BodyKinematics>(body).is_some_and(|kin| kin.facing < 0.0) {
                break;
            }
            pad.step(Press { axis: -1.0, ..Press::default() });
            pad.step(Press::default());
        }
        pad.step(Press { jump_pressed: true, jump_held: true, ..Press::default() });
        for _ in 0..10 {
            pad.step(Press { jump_held: true, ..Press::default() });
        }
        pad.step(Press { jump_held: true, attack: true, ..Press::default() });
        let world = pad.world_mut();
        let body = player(world);
        let kin = *world.get::<ae::BodyKinematics>(body).expect("the player has a body");
        let grounded = world.get::<ae::BodyGroundState>(body).is_some_and(|ground| ground.on_ground);
        trace.push((kin.pos, kin.facing, grounded));
        for _ in 0..40 {
            pad.step(Press::default());
        }
    }
}

/// Rest at the live room's shrine with the player's own inputs: walk to it
/// and press Interact, which heals the body and makes the shrine its
/// checkpoint. A player rests at the nave's before the monster ("The shrine
/// keeps your place"); without it a death in the sanctum wakes in the hub.
pub(crate) fn rest_at_the_shrine(pad: &mut crate::common::walk::Pad<'_>) {
    use crate::common::walk::{Press, Walker as _, walk_to};
    let at = {
        let world = pad.world_mut();
        world
            .query::<&ambition_platformer2d::world::rest_points::HealShrine>()
            .iter(world)
            .next()
            .map(|shrine| shrine.pos)
            .expect("the room has a shrine")
    };
    walk_to(pad, at).unwrap_or_else(|e| panic!("to the shrine: {e}"));
    pad.step(Press::default());
    pad.step(Press { interact: true, ..Press::default() });
    for _ in 0..30 {
        pad.step(Press::default());
    }
}

/// Where the key that sets `flag` lies in the live room.
pub(crate) fn key_at(world: &mut bevy::prelude::World, flag: &str,
) -> ambition_platformer2d::engine_core::Vec2 {
    world
        .query::<(&ambition_platformer2d::item_runtime::pickups::PickupFeature, &ambition_platformer2d::engine_core::geometry::CenteredAabb)>()
        .iter(world)
        .find(|(feature, _)| {
            matches!(&feature.pickup.kind, ambition_platformer2d::interaction::PickupKind::StoryFlag { flag: f } if f == flag)
        })
        .map(|(_, aabb)| aabb.center)
        .unwrap_or_else(|| panic!("the room has the key `{flag}`"))
}

/// Walk to the lever `id` with the player's own inputs and turn it with one
/// press of Interact.
pub(crate) fn turn(pad: &mut crate::common::walk::Pad<'_>, id: &str) {
    use crate::common::walk::{Press, Walker as _, walk_to};
    let at = {
        let world = pad.world_mut();
        world
            .query::<(
                &ambition_platformer2d::interaction_runtime::switches::SwitchFeature,
                &ambition_platformer2d::engine_core::geometry::CenteredAabb,
            )>()
            .iter(world)
            .find(|(feature, _)| feature.activation.id == id)
            .map(|(_, aabb)| aabb.center)
            .unwrap_or_else(|| panic!("the room has no lever `{id}`"))
    };
    walk_to(pad, at).unwrap_or_else(|e| panic!("to the lever `{id}`: {e}"));
    pad.step(Press::default());
    pad.step(Press { interact: true, ..Press::default() });
    for _ in 0..20 {
        pad.step(Press::default());
    }
}
