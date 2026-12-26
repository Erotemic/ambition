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
use ambition_platformer2d_shared_tangle::lifecycle::{live_room_of, InRoomInstance, LiveRoomInstance};
use ambition_authored_logic::{
    AuthoredArg, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, PublishCondition, WhyNot,
};

fn playing_move(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    playing_move_where(world, args, |_| true)
}

/// `actor.playing_move` as the live room `room` reads it: a body in another
/// live room plays for its own room. A body in no live room (a player that a
/// crossing holds) is heard by every room.
fn playing_move_in(world: &World, room: LiveRoomInstance, args: &[AuthoredArg]) -> ConditionOutcome {
    playing_move_where(world, args, |of| of.is_none_or(|of| of == room))
}

fn playing_move_where(world: &World, args: &[AuthoredArg], heard: impl Fn(Option<LiveRoomInstance>) -> bool) -> ConditionOutcome {
    let Some(move_id) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`actor.playing_move` takes a move id");
    };
    let Some(mut bodies) = world.try_query_filtered::<(&MovePlayback, Option<&InRoomInstance>), With<DrivingParticipant>>() else {
        return ConditionOutcome::from_bool(false, || WhyNot::new("actor.playing_move", move_id, "no body is driven"));
    };
    let playing = bodies
        .iter(world)
        .any(|(playback, stamp)| !playback.settled() && playback.spec.id == move_id && heard(live_room_of(stamp, None)));
    ConditionOutcome::from_bool(playing, || WhyNot::new("actor.playing_move", move_id, "no player's body plays it now"))
}

/// Publish `actor.playing_move`.
pub(crate) fn publish(app: &mut App) {
    const MOVE: ParamSpec = ParamSpec {
        name: "move",
        kind: ParamKind::Name,
        summary: "the move id, such as `ocarina_note_3`",
    };
    app.publish_room_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "playing_move"),
            summary: "true while a body a participant drives plays the move (a rhythm encounter's beat)",
            params: &[MOVE],
        },
        playing_move,
        playing_move_in,
    );
}
