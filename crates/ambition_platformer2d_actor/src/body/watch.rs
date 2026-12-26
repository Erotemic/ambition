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
//!
//! `watch.alert WATCHER LEVEL` reads a guard's alert from what it already
//! keeps, with no new state: `alarmed` while it sees a player, `suspicious`
//! while its perception memory still holds a foe that left its view (the
//! memory fades by itself), `calm` otherwise. The condition is true at that
//! level or a higher one. `watch.unobserved` is true while no hostile body
//! (an enemy, a boss, or a body whose brain is hostile) sees a player: a
//! talk to overhear starts only then.

use bevy::prelude::*;

use ambition_characters::actor::{ActorFaction, CharacterForm};
use ambition_characters::brain::Brain;
use ambition_characters::perception::PerceptionMemory;
use ambition_characters::control::DrivingParticipant;
use ambition_platformer2d_core as ae;
use ambition_authored_logic::{
    AuthoredArg, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, PublishCondition, WhyNot,
};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};

/// How far a watcher sees, world units.
pub const SIGHT_RANGE: f32 = 520.0;

/// Whether a watcher at `eye`, facing `facing` (+1 right, -1 left), sees a
/// target at `target` through `solids`.
pub fn sees(solids: Option<&ae::World>, eye: ae::Vec2, facing: f32, target: ae::Vec2) -> bool {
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
    match ae::cast::raycast_solids(solids, eye, toward, distance, false) {
        Some((hit, _)) => hit.distance(eye) >= distance - 1.0,
        None => true,
    }
}

/// The eye of a body: a little above its centre.
pub fn eye_of(pos: ae::Vec2, size: ae::Vec2) -> ae::Vec2 {
    pos + ae::Vec2::new(0.0, -size.y * 0.25)
}

/// A guard's alert, lowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Alert {
    Calm,
    Suspicious,
    Alarmed,
}

impl Alert {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "calm" => Some(Self::Calm),
            "suspicious" => Some(Self::Suspicious),
            "alarmed" => Some(Self::Alarmed),
            _ => None,
        }
    }
}

/// Does the body `body` see a body that a participant drives? A body with no
/// health left sees nothing. `None` when no body is driven.
fn body_sees_a_player(world: &World, body: Entity) -> Option<bool> {
    if !is_alive(world, body) {
        return Some(false);
    }
    let room_of = |entity: Entity| world.get::<InRoomInstance>(entity).map(|at| at.0);
    let mut players = world.try_query_filtered::<(Entity, &ae::BodyKinematics), With<DrivingParticipant>>()?;
    let kinematics = world.get::<ae::BodyKinematics>(body)?;
    let room = room_of(body);
    let geometry = {
        let mut roots = world.try_query::<(Option<&LiveRoomInstance>, &ae::RoomGeometry)>();
        roots.as_mut().and_then(|roots| roots.iter(world).find(|(at, _)| at.copied() == room).map(|(_, geometry)| geometry))
    };
    let eye = eye_of(kinematics.pos, kinematics.canonical_size);
    Some(
        players
            .iter(world)
            .filter(|(player, _)| *player != body && room_of(*player) == room)
            .any(|(_, target)| sees(geometry.map(|geometry| &geometry.0), eye, kinematics.facing.signum(), target.pos)),
    )
}

fn is_alive(world: &World, body: Entity) -> bool {
    world.get::<ambition_characters::actor::BodyHealth>(body).is_none_or(|health| health.alive())
}

/// The live bodies of the character `watcher` that no participant drives.
fn bodies_of(world: &World, watcher: &str) -> Vec<Entity> {
    let Some(mut forms) = world.try_query_filtered::<(Entity, &CharacterForm), Without<DrivingParticipant>>() else {
        return Vec::new();
    };
    forms.iter(world).filter(|(_, form)| form.id() == watcher).map(|(body, _)| body).collect()
}

/// The alert of one body (see the module page). A dead one is calm.
pub fn alert_of(world: &World, body: Entity) -> Alert {
    if !is_alive(world, body) {
        return Alert::Calm;
    }
    if body_sees_a_player(world, body).unwrap_or(false) {
        return Alert::Alarmed;
    }
    match world.get::<PerceptionMemory>(body) {
        Some(memory) if memory.0.last_known_hostile().is_some() => Alert::Suspicious,
        _ => Alert::Calm,
    }
}

fn answer(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(watcher) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`watch.sees` takes a character id");
    };
    if world.try_query::<&DrivingParticipant>().is_none() {
        return ConditionOutcome::unanswerable("no body is driven");
    }
    let seen = bodies_of(world, watcher).into_iter().any(|body| body_sees_a_player(world, body).unwrap_or(false));
    ConditionOutcome::from_bool(seen, || WhyNot::new("watch.sees", watcher, "no body of it sees a player"))
}

fn alert(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(watcher), Some(level)) = (args[0].as_name(), args[1].as_name().and_then(Alert::from_key)) else {
        return ConditionOutcome::unanswerable("`watch.alert` takes a character id and calm, suspicious or alarmed");
    };
    let highest = bodies_of(world, watcher).into_iter().map(|body| alert_of(world, body)).max();
    let Some(highest) = highest else {
        return ConditionOutcome::unanswerable(format!("no body of `{watcher}` is live"));
    };
    ConditionOutcome::from_bool(highest >= level, || {
        WhyNot::new("watch.alert", watcher, "its alert is lower than that")
    })
}

/// Is `body` hostile to the players: an enemy, a boss, or a hostile brain?
fn hostile(world: &World, body: Entity) -> bool {
    world.get::<ActorFaction>(body).is_some_and(|faction| faction.is_hostile_side())
        || world.get::<Brain>(body).is_some_and(Brain::is_hostile)
}

/// The highest alert of the hostile bodies in `room`: the room's own alert,
/// which its music can follow (`RoomMusicBinding::alert_states`).
pub fn alert_in_room(world: &World, room: LiveRoomInstance) -> Alert {
    let Some(mut bodies) =
        world.try_query_filtered::<(Entity, &InRoomInstance), (With<ae::BodyKinematics>, Without<DrivingParticipant>)>()
    else {
        return Alert::Calm;
    };
    bodies
        .iter(world)
        .filter(|(body, at)| at.0 == room && hostile(world, *body))
        .map(|(body, _)| alert_of(world, body))
        .max()
        .unwrap_or(Alert::Calm)
}

fn unobserved(world: &World, _: &[AuthoredArg]) -> ConditionOutcome {
    let Some(mut bodies) = world.try_query_filtered::<Entity, (With<ae::BodyKinematics>, Without<DrivingParticipant>)>() else {
        return ConditionOutcome::Satisfied;
    };
    let watched = bodies
        .iter(world)
        .any(|body| hostile(world, body) && body_sees_a_player(world, body).unwrap_or(false));
    ConditionOutcome::from_bool(!watched, || WhyNot::new("watch.unobserved", "player", "a hostile body sees a player"))
}

/// Publish `watch.sees`, `watch.alert` and `watch.unobserved`.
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
    const LEVEL: ParamSpec = ParamSpec {
        name: "level",
        kind: ParamKind::Name,
        summary: "calm, suspicious or alarmed; true at this level or a higher one",
    };
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("watch", "alert"),
            summary: "true while a body of the character is at least this alert: alarmed sees a player, suspicious remembers a foe",
            params: &[WATCHER, LEVEL],
        },
        alert,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("watch", "unobserved"),
            summary: "true while no hostile body (enemy, boss or hostile brain) sees a player's body",
            params: &[],
        },
        unobserved,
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

    #[test]
    fn alert_levels_are_ordered() {
        assert!(Alert::Alarmed > Alert::Suspicious && Alert::Suspicious > Alert::Calm);
        assert_eq!(Alert::from_key("suspicious"), Some(Alert::Suspicious));
        assert_eq!(Alert::from_key("panicked"), None);
    }
}
