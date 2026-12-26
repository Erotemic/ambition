use super::*;
use ambition_persistence::save::AmbitionGameSave;
use ambition_persistence::save_data::PersistedEncounterState;
use bevy::prelude::App;

fn ask(world: &World, boss: &str) -> ConditionOutcome {
    cleared(world, &[AuthoredArg::Name(boss.to_string())])
}

/// A world with a save and one boss in the given state.
fn world_with(boss: &str, state: PersistedEncounterState) -> App {
    let mut app = App::new();
    app.insert_resource(AmbitionGameSave::default());
    app.world_mut()
        .resource_mut::<AmbitionGameSave>()
        .data_mut()
        .set_boss(boss.to_string(), state);
    app
}

/// The boss answers only when it was beaten. The closed arm is asserted first,
/// from a boss the save knows: "never fought" and "lost" are different answers,
/// and both stay closed.
#[test]
fn only_a_defeated_boss_satisfies_the_condition() {
    let app = world_with("mockingbird", PersistedEncounterState::Failed);
    assert!(
        matches!(ask(app.world(), "mockingbird"), ConditionOutcome::NotSatisfied(_)),
        "a boss whose last attempt ended in a death has not been beaten"
    );

    let app = world_with("mockingbird", PersistedEncounterState::Cleared);
    assert_eq!(ask(app.world(), "mockingbird"), ConditionOutcome::Satisfied);
}

/// An unrecorded boss is `NotSatisfied`, not `Unanswerable`. The save
/// reconstructs a missing row as `Untouched`, so absence is a real state, and
/// the why-not says so in the domain's words.
#[test]
fn a_boss_the_save_has_never_heard_of_is_simply_not_beaten() {
    let app = world_with("mockingbird", PersistedEncounterState::Cleared);
    let outcome = ask(app.world(), "a_boss_nobody_has_met");
    let why = match &outcome {
        ConditionOutcome::NotSatisfied(why) => why,
        other => panic!("an unrecorded boss is not beaten, not {other:?}"),
    };
    assert_eq!(why.term, "boss.cleared");
    assert_eq!(why.subject, "a_boss_nobody_has_met");
    assert!(
        why.observed.contains("never been beaten"),
        "the why-not says which state it is in: {}",
        why.observed
    );
}

/// No save layer is `Unanswerable`, which differs from `false`: a composition
/// with no save recorded nothing, so "not beaten" would be a false claim.
#[test]
fn a_composition_with_no_save_layer_cannot_answer() {
    let app = App::new();
    assert!(
        matches!(ask(app.world(), "mockingbird"), ConditionOutcome::Unanswerable(_)),
        "with no save layer nothing recorded an outcome, so there is nothing to report"
    );
}

/// The fight that starts at a boss is it and every boss that wakes after it
/// (the rooms' authored successions), and it is won when each is beaten. A
/// room reads a defeat it holds of its own before the save has it, and
/// another room does not; the committed answer needs every member saved.
#[test]
fn a_fight_is_won_when_its_boss_and_each_boss_that_wakes_after_it_are_beaten() {
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_shared_tangle::lifecycle::{HeldSaveWrites, LiveRoomInstance, RoomWrite, SaveBit};
    use ambition_platformer2d_world::rooms::{RoomSet, RoomSpec};
    let mut app = App::new();
    app.insert_resource(AmbitionGameSave::default());
    let mut arena = RoomSpec::new("arena", ae::World::new("arena", ae::Vec2::splat(1000.0), ae::Vec2::ZERO, Vec::new()));
    let mut sequel = ambition_platformer2d_world::rooms::BossSpawnSpec::from(ambition_entity_catalog::placements::BossBrain::Dormant);
    sequel.wakes_after = Some("hall.scholar".into());
    arena.boss_spawns.push(ambition_platformer2d_world::rooms::Authored::new(
        "hall.sequel",
        "sequel",
        ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::splat(20.0)),
        sequel,
    ));
    ambition_platformer2d_world::rooms::insert_room_set(app.world_mut(), RoomSet::from_parts_or_panic("arena", vec![arena], Vec::new()));
    let won = |world: &World| encounter_won(world, &[AuthoredArg::Name("hall.scholar".into())]);
    let won_in = |world: &World, room| encounter_won_in(world, room, &[AuthoredArg::Name("hall.scholar".into())]);
    let here = LiveRoomInstance::ACTIVATION;
    let there = here.next();

    let set = |app: &mut App, boss: &str| {
        app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_boss(boss.to_string(), PersistedEncounterState::Cleared);
    };
    set(&mut app, "hall.scholar");
    let ConditionOutcome::NotSatisfied(why) = won(app.world()) else { panic!("the sequel stands") };
    assert!(why.observed.contains("hall.sequel"), "{why:?}");

    // The arena holds the sequel's fall of its own: it reads the fight won,
    // and another room does not.
    let mut held = HeldSaveWrites::default();
    held.hold(RoomWrite { room: here, tick: 7 }, SaveBit::BossCleared { placement: "hall.sequel".into(), defeat_quest: None }, true);
    app.insert_resource(held);
    assert_eq!(won_in(app.world(), here), ConditionOutcome::Satisfied);
    assert!(!won_in(app.world(), there).is_satisfied());
    assert!(!won(app.world()).is_satisfied(), "the committed answer waits for the save");

    set(&mut app, "hall.sequel");
    assert_eq!(won(app.world()), ConditionOutcome::Satisfied);
    assert_eq!(won_in(app.world(), there), ConditionOutcome::Satisfied);
}
