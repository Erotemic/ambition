//! Who sees the player: the small stealth vocabulary of the story mechanics
//! plan (SM9, `docs/planning/game/story-mechanics.md`). The story wants a
//! night operation past a few guards and an optional overheard talk, not a
//! stealth game, so this is one condition, asked when a scene needs it.
//!
//! `watch.sees WATCHER` is true while a live body of the character `WATCHER`
//! sees a body that a participant drives: in the same live room, within
//! [`SIGHT_RANGE`], facing it, and with no solid of the room between their
//! eyes. A scene raises its own alarm (`world.set_flag`) when a guard sees
//! the player; `not watch.sees npc_guard` starts a talk only when no guard
//! does. A body asleep in a pose still faces a way: a scene that wants a
//! sleeping guard poses it to face away.

use bevy::prelude::*;

use ambition_characters::actor::CharacterForm;
use ambition_characters::control::DrivingParticipant;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, PublishCondition, WhyNot,
};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};

/// How far a watcher sees, world units.
pub const SIGHT_RANGE: f32 = 520.0;

/// Whether a watcher at `eye`, facing `facing` (+1 right, -1 left), sees a
/// target at `target` through `solids`.
pub fn sees(solids: Option<&ae::RoomGeometry>, eye: ae::Vec2, facing: f32, target: ae::Vec2) -> bool {
    let toward = target - eye;
    let distance = toward.length();
    if distance > SIGHT_RANGE {
        return false;
    }
    // Facing it: the target is on the side the watcher faces (a body at the
    // watcher's own place is seen).
    if distance > 1.0 && toward.x * facing < 0.0 {
        return false;
    }
    let Some(solids) = solids else { return true };
    match ae::cast::raycast_solids(&solids.0, eye, toward, distance, false) {
        Some((hit, _)) => hit.distance(eye) >= distance - 1.0,
        None => true,
    }
}

fn answer(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(watcher) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`watch.sees` takes a character id");
    };
    let room_of = |entity: Entity| world.get::<InRoomInstance>(entity).map(|at| at.0);
    let Some(mut players) = world.try_query_filtered::<(Entity, &ae::BodyKinematics), With<DrivingParticipant>>() else {
        return ConditionOutcome::unanswerable("no body is driven");
    };
    let players: Vec<(Option<LiveRoomInstance>, ae::Vec2)> =
        players.iter(world).map(|(body, kinematics)| (room_of(body), kinematics.pos)).collect();
    let Some(mut watchers) = world.try_query::<(Entity, &CharacterForm, &ae::BodyKinematics)>() else {
        return ConditionOutcome::unanswerable("no character is live");
    };
    let geometry = |room: Option<LiveRoomInstance>| {
        let mut roots = world.try_query::<(Option<&LiveRoomInstance>, &ae::RoomGeometry)>()?;
        roots.iter(world).find(|(at, _)| at.copied() == room).map(|(_, geometry)| geometry)
    };
    let seen = watchers.iter(world).filter(|(_, form, _)| form.id() == watcher).any(|(body, _, kinematics)| {
        let room = room_of(body);
        // The eye is a little above the body's centre.
        let eye = kinematics.pos + ae::Vec2::new(0.0, -kinematics.canonical_size.y * 0.25);
        players
            .iter()
            .filter(|(player_room, _)| *player_room == room)
            .any(|(_, target)| sees(geometry(room), eye, kinematics.facing.signum(), *target))
    });
    ConditionOutcome::from_bool(seen, || WhyNot::new("watch.sees", watcher, "no body of it sees a player"))
}

/// Publish `watch.sees`.
pub(crate) fn publish(app: &mut App) {
    const WATCHER: ParamSpec = ParamSpec {
        name: "watcher",
        kind: ParamKind::Name,
        summary: "the character id whose bodies watch",
    };
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("watch", "sees"),
            summary: "true while a live body of the character sees a player's body: near, facing it, nothing solid between",
            params: &[WATCHER],
        },
        answer,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_watcher_sees_ahead_within_range_and_not_behind() {
        let eye = ae::Vec2::ZERO;
        assert!(sees(None, eye, 1.0, ae::Vec2::new(200.0, 0.0)));
        assert!(!sees(None, eye, -1.0, ae::Vec2::new(200.0, 0.0)), "behind it");
        assert!(!sees(None, eye, 1.0, ae::Vec2::new(SIGHT_RANGE + 10.0, 0.0)), "too far");
    }
}
