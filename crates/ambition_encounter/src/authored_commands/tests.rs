//! these build a bare `App` with this domain's plugin and nothing else, which
//! is the point: the verb has to be reachable from a composition that knows
//! about encounters and nothing about switches, dialogue or LDtk.

use super::*;
use bevy::prelude::App;

use ambition_authored_logic::{
    CommandCatalog, PreparedCommand, RunAuthoredCommand,
};

use crate::lifecycle::EncounterCommandKind;

const ATTUNEMENT: &str = "symmetry_attunement";

fn app_with_one_encounter() -> App {
    let mut app = App::new();
    app.add_message::<EncounterCommand>();
    publish_authored_commands(&mut app);
    app.world_mut()
        .spawn((Encounter::new(ATTUNEMENT), SimId::encounter(ATTUNEMENT)));
    app
}

fn prepare(app: &App, line: &str) -> Result<PreparedCommand, String> {
    app.world()
        .resource::<CommandCatalog>()
        .prepare_line(line)
        .map_err(|error| error.to_string())
}

/// through `RunAuthoredCommand::prepared`, so the arguments these tests
/// perform are the ones a real request would carry rather than a hand-built
/// vector that could disagree with preparation.
fn perform(app: &mut App, call: &PreparedCommand) -> CommandOutcome {
    let request = RunAuthoredCommand::prepared(
        call,
        ambition_authored_logic::AuthoredAsk::new("probe", "a test"),
    );
    signal(app.world_mut(), &request.args, &ambition_authored_logic::CommandContext { room: request.room, ..Default::default() })
}

/// AN AUTHORED LINE SIGNALS A LIVE ENCOUNTER, AND THE REDUCER RECEIVES THE
/// OCCURRENCE'S OWN ID.
///
/// both terms are observed: the command bus is empty before the verb runs and
/// carries exactly one signal after, so this cannot pass with `signal` gutted.
#[test]
fn an_authored_line_signals_the_encounter_it_references() {
    let mut app = app_with_one_encounter();
    let call = prepare(
        &app,
        "encounter.signal encounter:symmetry_attunement gravity_down",
    )
    .expect("the line names the published verb");

    assert!(
        drain(&mut app).is_empty(),
        "something wrote an encounter command before the verb ran"
    );

    assert_eq!(perform(&mut app, &call), CommandOutcome::Queued);

    let commands = drain(&mut app);
    assert_eq!(
        commands.len(),
        1,
        "one authored call, one lifecycle command"
    );
    assert_eq!(commands[0].encounter, ATTUNEMENT);
    assert_eq!(
        commands[0].kind,
        EncounterCommandKind::Signal("gravity_down".to_string()),
    );
}

/// A REFERENCE THAT NAMES NO LIVE OCCURRENCE IS REFUSED WITH A SENTENCE.
///
/// this is the whole reason the parameter is a reference rather than a name.
/// A name would have produced a perfectly well-formed `EncounterCommand`
/// addressed to nothing, and the reducer would have dropped it in silence.
#[test]
fn a_reference_to_no_live_occurrence_is_refused_rather_than_addressed_to_nothing() {
    let mut app = app_with_one_encounter();
    let call = prepare(
        &app,
        "encounter.signal encounter:no_such_puzzle gravity_down",
    )
    .expect("preparation cannot know which occurrences are live; that is runtime");

    let CommandOutcome::Refused(reason) = perform(&mut app, &call) else {
        panic!("an unresolvable reference must be refused");
    };
    assert!(reason.contains("encounter:no_such_puzzle"), "{reason}");
    assert!(
        drain(&mut app).is_empty(),
        "a refused signal still reached the lifecycle bus"
    );
}

/// THE PLACEMENT NAMESPACE IS NOT THE ENCOUNTER NAMESPACE.
///
/// a boss WRAP's encounter id is also its body's placement id, so these two
/// spellings of the same word name two different rows — which is exactly why the
/// authored surface makes the author say which.
#[test]
fn a_placement_reference_does_not_resolve_to_the_encounter_of_the_same_name() {
    let mut app = app_with_one_encounter();
    let call = prepare(
        &app,
        "encounter.signal placement:symmetry_attunement gravity_down",
    )
    .expect("`placement:` is an authorable namespace");

    assert!(matches!(
        perform(&mut app, &call),
        CommandOutcome::Refused(_)
    ));
}

fn drain(app: &mut App) -> Vec<EncounterCommand> {
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<EncounterCommand>>()
        .drain()
        .collect()
}

/// `encounter.start` reaches the reducer's bus as one `Start` for the
/// occurrence's own id. It goes through the shared runner, so the catalog
/// must dispatch the line to this verb and not to `signal`. The control is
/// the bus before the runner: empty.
#[test]
fn an_authored_start_line_asks_the_reducer_to_start_the_encounter() {
    let mut app = app_with_one_encounter();
    app.add_message::<RunAuthoredCommand>();
    let call = prepare(&app, "encounter.start encounter:symmetry_attunement")
        .expect("the line names the published verb");
    assert!(drain(&mut app).is_empty(), "a command was on the bus before the runner");
    app.world_mut().write_message(RunAuthoredCommand::prepared(
        &call,
        ambition_authored_logic::AuthoredAsk::new("room", "symmetry_room"),
    ));
    ambition_authored_logic::commands::run_requested_authored_commands(app.world_mut());
    let kinds: Vec<(String, EncounterCommandKind)> = drain(&mut app)
        .into_iter()
        .map(|command| (command.encounter, command.kind))
        .collect();
    assert_eq!(kinds, vec![(ATTUNEMENT.to_string(), EncounterCommandKind::Start)]);
}

/// A scene can end a fight without a blow, and set it up for one more time.
#[test]
fn an_authored_line_wins_or_resets_the_encounter() {
    for (verb, kind) in [("complete", EncounterCommandKind::Complete), ("reset", EncounterCommandKind::Reset)] {
        let mut app = app_with_one_encounter();
        app.add_message::<RunAuthoredCommand>();
        let call = prepare(&app, &format!("encounter.{verb} encounter:symmetry_attunement")).expect("the verb is published");
        app.world_mut().write_message(RunAuthoredCommand::prepared(&call, ambition_authored_logic::AuthoredAsk::new("scene", "a farewell")));
        ambition_authored_logic::commands::run_requested_authored_commands(app.world_mut());
        let sent: Vec<_> = drain(&mut app).into_iter().map(|command| (command.encounter, command.kind)).collect();
        assert_eq!(sent, vec![(ATTUNEMENT.to_string(), kind)]);
    }
}

/// Two live rooms that each hold the encounter are told apart by the room the
/// request was asked in (a switch's, a room's line). Asked in no room, the
/// signal still refuses, because which of the two was meant is written nowhere.
#[test]
fn a_signal_asked_in_a_room_reaches_that_room_s_occurrence_of_two() {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
    let (here, there) = (LiveRoomInstance::from_ordinal(1), LiveRoomInstance::from_ordinal(2));
    let mut app = App::new();
    app.add_message::<EncounterCommand>();
    publish_authored_commands(&mut app);
    for room in [here, there] {
        app.world_mut().spawn((Encounter::new(ATTUNEMENT), SimId::encounter(ATTUNEMENT), InRoomInstance(room)));
    }
    let call = prepare(&app, "encounter.signal encounter:symmetry_attunement gravity_down").expect("the verb is published");
    let ask = || RunAuthoredCommand::prepared(&call, ambition_authored_logic::AuthoredAsk::new("probe", "a test"));

    let request = ask();
    assert!(matches!(signal(app.world_mut(), &request.args, &Default::default()), CommandOutcome::Refused(_)), "a signal asked in no room picked one of two");
    assert!(drain(&mut app).is_empty());

    let request = ask().in_room(Some(there));
    assert!(matches!(signal(app.world_mut(), &request.args, &ambition_authored_logic::CommandContext { room: request.room, ..Default::default() }), CommandOutcome::Queued));
    let sent = drain(&mut app);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].room, Some(there), "the signal went to another room's occurrence");
}
