//! The item domain's fresh-run residue (`clear_item_residue_on_fresh_run`).

use bevy::prelude::*;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{FreshRunRestore, RoomScopedEntity};

use super::clear_item_residue_on_fresh_run;

fn fresh_run_app() -> App {
    let mut app = App::new();
    app.add_systems(
        Update,
        clear_item_residue_on_fresh_run.run_if(resource_exists::<FreshRunRestore>),
    );
    app
}

fn axe_at(x: f32) -> impl Bundle {
    ambition_held_items::GroundItem::at_rest(
        ambition_characters::held_items::test_held_item("axe"),
        ae::Vec2::new(x, 0.0),
        ae::Vec2::splat(18.0),
    )
}

#[test]
fn a_fresh_run_begins_empty_handed_with_nothing_lying_loose() {
    let mut app = fresh_run_app();
    let ground = app.world_mut().spawn(axe_at(0.0)).id();
    let player = app
        .world_mut()
        .spawn((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ambition_characters::brain::ActionSet::default(),
            ambition_characters::brain::action_set::IdentityKit::default(),
            ambition_combat::moveset::ActorMoveset::default(),
            ambition_combat::held_items::HeldItem::occurrence(ambition_characters::held_items::test_held_item("axe")),
        ))
        .id();

    // A death's restore is the control: nothing is swept.
    app.update();
    assert!(app.world().get::<ambition_held_items::GroundItem>(ground).is_some());
    assert!(app.world().get::<ambition_combat::held_items::HeldItem>(player).is_some());

    app.insert_resource(FreshRunRestore);
    app.update();
    assert!(app.world().get_entity(ground).is_err(), "the loose ground item is gone");
    assert!(
        app.world().get::<ambition_combat::held_items::HeldItem>(player).is_none(),
        "the hand is empty"
    );
}

/// THE ROOM IS ALREADY REBUILT WHEN THIS SYSTEM RUNS, SO IT MAY NOT SWEEP THE
/// ROOM.
///
/// The commit runs `CheckpointDomainApply` after it publishes the start room,
/// so every room-scoped ground item this system can see is one the rebuild
/// AUTHORED from the room's own records. ROOM scope is the line because the
/// room rebuild owns that side.
#[test]
fn the_fresh_run_sweep_spares_the_rebuilt_rooms_own_items() {
    let mut app = fresh_run_app();
    // What the reset's room plan just authored: room-scoped, exactly as
    // `spawn_ground_item_resolved_into` builds it (`insert_room_in_session`).
    let authored = app.world_mut().spawn((RoomScopedEntity, axe_at(64.0))).id();
    // Residue of the session that is being thrown away: a weapon dropped by
    // a defeated body is session-scoped, so no room sweep takes it back.
    let dropped = app.world_mut().spawn(axe_at(-64.0)).id();

    app.insert_resource(FreshRunRestore);
    app.update();

    assert!(
        app.world().get::<ambition_held_items::GroundItem>(authored).is_some(),
        "the reset despawned the pickup it had just authored from the room's \
         own records, so the rebuilt room came back short of itself"
    );
    assert!(
        app.world().get_entity(dropped).is_err(),
        "a session-scoped dropped weapon survived the New Game: nothing else \
         retires one, so sparing it leaks the old attempt into the new run"
    );
}
