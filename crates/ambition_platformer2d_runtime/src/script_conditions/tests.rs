//! The engine's condition catalog, as a script entry asks it.

use super::*;
use ambition_authored_logic::{ConditionDescriptor, ConditionId, ParamKind, ParamSpec, PublishCondition, WhyNot};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};

/// `test.is_here(who)`: yes for a body with that identity in the asked room.
fn is_here(_: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    match args[0].occupant_room() {
        Some(room) => ConditionOutcome::from_bool(room == LiveRoomInstance::ACTIVATION, || {
            WhyNot::new("test.is_here", "the body", "in another room")
        }),
        None => ConditionOutcome::unanswerable("it names nobody"),
    }
}

fn world() -> App {
    let mut app = App::new();
    install(&mut app);
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("test", "is_here"),
            summary: "the body is in the first room",
            params: &[ParamSpec { name: "who", kind: ParamKind::Individual, summary: "the body" }],
        },
        is_here,
    );
    app
}

#[test]
fn a_wrong_word_is_named_and_only_self_is_bound() {
    let app = world();
    let refused = |line: &str| prepare(app.world(), line).err().expect("the line is refused");
    assert!(refused("test.is_heer @self").contains("test.is_heer"));
    assert!(refused("test.is_here").contains("takes 1 argument"));
    assert!(refused("test.is_here @brute").contains("@brute"));
    assert!(prepare(app.world(), "not test.is_here @self").unwrap().of_subject);
    assert!(!prepare(app.world(), "test.is_here someone").unwrap().of_subject);
}

/// `@self` is the subject in its own live room, and a question that nobody
/// can answer is neither yes nor no, also when it is denied.
#[test]
fn an_answer_is_yes_no_or_nothing_for_the_subject() {
    let mut app = world();
    let first = LiveRoomInstance::ACTIVATION;
    let here = app.world_mut().spawn((SimId::placement("a"), InRoomInstance(first))).id();
    let away = app.world_mut().spawn((SimId::placement("a"), InRoomInstance(first.next()))).id();
    let unnamed = app.world_mut().spawn(InRoomInstance(first)).id();
    let world = app.world();
    let ask = |line: &str, subject| answer(world, &prepare(world, line).unwrap(), subject, "test::module/entry");
    assert_eq!(ask("test.is_here @self", here), Some(true));
    assert_eq!(ask("test.is_here @self", away), Some(false));
    assert_eq!(ask("not test.is_here @self", away), Some(true));
    assert_eq!(ask("test.is_here @self", unnamed), None);
    assert_eq!(ask("not test.is_here someone", here), None);
    assert_ne!(room_of(world, here), room_of(world, away));
}
