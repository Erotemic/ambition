//! Playing an instrument (story mechanics SM19). An instrument is a worn
//! row that binds the attack directions to note moves (the Ocarina's
//! `ocarina_note_1` to `_5`), each of which plays one note. A rhythm
//! encounter is a scene that plays a phrase and then, on each beat, asks
//! `actor.playing_move MOVE`: is a player's body playing that note now? The
//! answer reads the body's move playback, which rewinds with the body, so
//! the encounter needs no state of its own.

use bevy::prelude::*;

use ambition_characters::control::DrivingParticipant;
use ambition_combat::moveset::MovePlayback;
use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, PublishCondition, WhyNot,
};

fn playing_move(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(move_id) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`actor.playing_move` takes a move id");
    };
    let Some(mut bodies) = world.try_query_filtered::<&MovePlayback, With<DrivingParticipant>>() else {
        return ConditionOutcome::from_bool(false, || WhyNot::new("actor.playing_move", move_id, "no body is driven"));
    };
    let playing = bodies.iter(world).any(|playback| !playback.settled() && playback.spec.id == move_id);
    ConditionOutcome::from_bool(playing, || WhyNot::new("actor.playing_move", move_id, "no player's body plays it now"))
}

/// Publish `actor.playing_move`.
pub(crate) fn publish(app: &mut App) {
    const MOVE: ParamSpec = ParamSpec {
        name: "move",
        kind: ParamKind::Name,
        summary: "the move id, such as `ocarina_note_3`",
    };
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "playing_move"),
            summary: "true while a body a participant drives plays the move (a rhythm encounter's beat)",
            params: &[MOVE],
        },
        playing_move,
    );
}
