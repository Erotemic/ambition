//! Trains under authored control (story mechanics SM1 cut T3).
//!
//! A train is the moving platforms of one live room whose id or name starts
//! with the train's name, such as the cars `frontier_siding_trestle_freight_car_0`
//! to `_3`. `world.set_train_speed` sets the fraction of the authored speed
//! all its cars move at, so the cars keep their spacing; `world.train_stopped`
//! reads it. The throttle lives on the live platforms, so a rewind restores
//! it. A room that is published again starts its trains at full speed: a
//! stop that must outlast the room is a rail-section state.
//!
//! A rail section (SM17) is a region named `rail_<section>`, put in a state
//! with `world.set_region rail_<section> STATE`. Every tick each live car
//! takes the limit of the longest section whose name starts its id:
//! `closed` stops it, `degraded` halves it, any other state lets it run.
//! The state is a save flag, so it outlasts the room, and a train in a room
//! that loads later obeys it from its first tick. A closed line's train that
//! no room shows goes back to its line's first station.
//!
//! A train on a timetabled path (LDtk `mode: "Timetable"` for a loop, SM1 T4,
//! or `"Shuttle"` for a line that goes out and back) takes its
//! place from the day clock on its room's first tick: it is where a loop that
//! never stopped would be, so a train keeps time while no room shows it, and a
//! wait moves it on. The day clock's total seconds are its timetable. A train
//! that something put off its timetable stays off it from room to room
//! ([`TrainsSeen`]), until it stands at its line's first station: it waits
//! there for the timetable, and leaves on time.
//!
//! A station is a waypoint with a wait (`x,y,seconds` in the path's `points`).
//! Give each car its own copy of the path, moved by the car's place in the
//! train: the cars then stop, stand and leave together. Give each room its own
//! copy of the line, moved by the room's place: all rooms then agree.
//!
//! A car can change its form: a locomotive that stands up. One whose placement
//! `stands_up` does it at each long stop, and is folded when its timetable
//! takes it away; `world.change_train` does it for a scene. It is no footing until it is itself again. The command says what it
//! does about its riders: it waits for them, drops them or crushes them. A
//! train that is only unwilling asks `world.train_is_empty` first.
//!
//! A passenger is an NPC whose placement `rides` a car: the first tick that
//! has the body puts it on the car, wherever the timetable has it.

use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor,
    ConditionId, ConditionOutcome, ParamKind, ParamSpec,
};
use ambition_platformer2d_world::collision::MovingPlatformSet;
use ambition_characters::{actor::CharacterForm, control::DrivingParticipant};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_platformer2d_world::placements::{BodyStart, Ride, VoiceOf};
use ambition_platformer2d_world::platforms::timetable::TrainsSeen;
use ambition_platformer2d_world::platforms::{FormRiders, MovingPlatformState, PlatformForm};
use ambition_platformer2d_actor::body::direction::Posed;
use ambition_platformer2d_core as ae;
use bevy::prelude::{Commands, Entity, Has, Mut, Query, Res, ResMut, World};

const DOMAIN: &str = "world";

const TRAIN: ParamSpec = ParamSpec {
    name: "train",
    kind: ParamKind::Name,
    summary: "the start of the id or name its cars share, such as `frontier_siding_trestle_freight_car`",
};

const FRACTION: ParamSpec = ParamSpec {
    name: "fraction",
    kind: ParamKind::Number,
    summary: "the fraction of the authored speed: 0 stops the train, 1 is full speed, at most 2",
};

/// Is `platform` a car of `train`?
pub fn is_car_of(platform: &MovingPlatformState, train: &str) -> bool {
    !train.is_empty() && (platform.id.starts_with(train) || platform.name.starts_with(train))
}

/// `world.set_train_speed(train, fraction)`: see the module page.
pub fn set_train_speed_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "set_train_speed"),
        summary: "move every car of a train at a fraction of its authored speed; 0 stops it",
        params: &[TRAIN, FRACTION],
    }
}

/// `world.set_train_speed`: refuses when no live room has a car of the train.
pub fn set_train_speed(world: &mut World, args: &[AuthoredArg], _: &CommandContext) -> CommandOutcome {
    let Some(train) = args[0].as_name() else {
        return CommandOutcome::refused("`world.set_train_speed` takes a train name");
    };
    let Some(fraction) = args[1].as_number().filter(|value| (0.0..=2.0).contains(value)) else {
        return CommandOutcome::refused("`fraction` must be from 0 to 2");
    };
    let mut cars = 0;
    let mut rooms = world.query::<&mut MovingPlatformSet>();
    for mut set in rooms.iter_mut(world) {
        for platform in set.0.iter_mut().filter(|platform| is_car_of(platform, train)) {
            platform.set_throttle(fraction as f32);
            cars += 1;
        }
    }
    if cars == 0 {
        return CommandOutcome::refused(format!("no live room has a car of train `{train}`"));
    }
    CommandOutcome::Done
}

/// `world.train_stopped(train)`: true while every car of the train is
/// stopped by `world.set_train_speed`.
pub fn train_stopped_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "train_stopped"),
        summary: "true while every car of the train is held at speed 0",
        params: &[TRAIN],
    }
}

/// `world.train_stopped`: unanswerable when no live room has a car of the train.
pub fn train_stopped(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(train) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`world.train_stopped` takes a train name");
    };
    let mut cars = 0;
    let mut moving = 0;
    let Some(mut rooms) = world.try_query::<&MovingPlatformSet>() else {
        return ConditionOutcome::unanswerable("this world has no moving platforms");
    };
    for set in rooms.iter(world) {
        for platform in set.0.iter().filter(|platform| is_car_of(platform, train)) {
            cars += 1;
            if platform.speed_fraction() > 0.0 {
                moving += 1;
            }
        }
    }
    if cars == 0 {
        return ConditionOutcome::unanswerable(format!("no live room has a car of train `{train}`"));
    }
    ConditionOutcome::from_bool(moving == 0, || {
        ambition_authored_logic::WhyNot::new(
            "world.train_stopped",
            train,
            "a car of the train moves",
        )
    })
}

/// `world.wait_for_train(train)`: pass the time until the timetable has the
/// train at its line's first station, about to leave. Every train of the live
/// rooms is then on time, and the people on a car stay on it. A scene covers
/// the cut.
pub fn wait_for_train_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "wait_for_train"),
        summary: "pass the time until a train that keeps a timetable is next at its line's first station; every train is then on time, and a scene covers the cut",
        params: &[TRAIN],
    }
}

/// `world.wait_for_train`: refuses when no live room has a car of the train on a path.
pub fn wait_for_train(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(train) = args[0].as_name() else {
        return CommandOutcome::refused("`world.wait_for_train` takes a train name");
    };
    let (Some(clock), Some(cycle)) =
        (world.get_resource::<ambition_time::DayClock>().copied(), world.get_resource::<ambition_time::DayCycle>().copied())
    else {
        return CommandOutcome::refused("the world has no day clock");
    };
    let now = timetable_seconds(&clock, &cycle);
    let mut rooms = world.query::<(&LiveRoomInstance, &mut MovingPlatformSet)>();
    let wait = rooms.iter(world).flat_map(|(_, set)| &set.0).filter(|car| is_car_of(car, train))
        .filter_map(|car| car.next_start(now)).find(|wait| wait.is_finite());
    let Some(wait) = wait else {
        return CommandOutcome::refused(format!("no live room has a car of train `{train}` on a line it comes back along"));
    };
    let mut bodies = world.query::<(Entity, &InRoomInstance, &ae::BodyKinematics, &ae::BodyGroundState)>();
    let riders: Vec<(Entity, Ride)> = bodies.iter(world)
        .filter_map(|(body, at, kin, ground)| {
            let (_, set) = rooms.iter(world).find(|(room, _)| **room == at.0)?;
            let car = set.0.iter().filter(|car| car.path_phase().is_some())
                .find(|car| car.is_supporting_body(kin.aabb(), ground.on_ground, ae::Vec2::Y))?;
            Some((body, Ride { platform: car.id.clone(), along: kin.pos.x - car.pos.x }))
        })
        .collect();
    for (body, ride) in riders {
        world.entity_mut(body).insert(BodyStart { rides: Some(ride), ..Default::default() });
    }
    let hours = wait / f64::from(cycle.day_length_s.max(f32::EPSILON)) * 24.0;
    crate::world_facts::jump_clock(world, context.room, crate::world_facts::waited(clock, &cycle, hours as f32), &cycle);
    world.resource_scope(|world, mut seen: Mut<TrainsSeen>| {
        seen.take_new_places(rooms.iter_mut(world).flat_map(|(_, set)| &mut set.into_inner().0));
    });
    CommandOutcome::Done
}

/// `actor.ride(who, platform, along)`: put a person on a moving platform,
/// wherever it is now. For a cut that a scene hides: the body does not walk.
pub fn ride_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new("actor", "ride"),
        summary: "put a person on a moving platform at once, wherever it is now; a scene covers the cut",
        params: &[
            ParamSpec { name: "who", kind: ParamKind::Individual, summary: "a character id, a role of the scene, or `players` for each player, side by side" },
            PLATFORM,
            ParamSpec { name: "along", kind: ParamKind::Number, summary: "the place on it, from 0 at its west end to 1 at its east end" },
        ],
    }
}

/// `actor.ride`: refuses when the person or the platform is not in the room.
pub fn ride(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(platform), Some(along)) = (args[1].as_name(), args[2].as_number().filter(|at| (0.0..=1.0).contains(at))) else {
        return CommandOutcome::refused("`actor.ride` takes a person, a platform and a place on it from 0 to 1");
    };
    let named = args[0].as_name();
    let mut people = world.query::<(Entity, &SimId, &CharacterForm, &InRoomInstance, Has<DrivingParticipant>)>();
    let mut found: Vec<_> = people.iter(world)
        .filter(|(_, id, form, at, driven)| match args[0].as_reference() {
            Some(who) => *id == who,
            None => (named == Some(form.id()) || named == Some("players") && *driven) && context.room.is_none_or(|room| at.0 == room),
        })
        .map(|(body, id, _, at, _)| (id.clone(), body, at.0))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    if found.is_empty() || found.len() > 1 && named != Some("players") {
        return CommandOutcome::refused(format!("`actor.ride` needs one person, and found {}", found.len()));
    }
    for (beside, (_, body, room)) in found.into_iter().enumerate() {
        let mut rooms = world.query::<(&LiveRoomInstance, &MovingPlatformSet)>();
        let width = rooms.iter(world)
            .filter(|(live, _)| **live == room)
            .find_map(|(_, set)| set.0.iter().find(|car| car.id == platform).map(|car| car.size.x));
        let Some(width) = width else {
            return CommandOutcome::refused(format!("the room has no moving platform `{platform}`"));
        };
        let mut bodies = world.query::<(&mut ae::movement::MotionModel, ae::BodyClusterQueryData)>();
        if let Ok((mut model, mut cluster)) = bodies.get_mut(world, body) {
            let mut clusters = cluster.as_clusters_mut();
            let here = clusters.kinematics.pos;
            ae::movement::transit_body(&mut model, &mut clusters, here, ae::movement::TransitVelocity::Zero);
        }
        let at = ((along as f32 - 0.5) * width - 36.0 * beside as f32).max(-0.5 * width);
        let rides = Some(Ride { platform: platform.to_owned(), along: at });
        world.entity_mut(body).insert(BodyStart { rides, ..Default::default() });
    }
    CommandOutcome::Done
}

/// `world.change_train(train, row, seconds, riders)`: see [`change_train`].
pub fn change_train_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "change_train"),
        summary: "give the cars of a train another form, a row of their sheet; they are no footing until the row is `rest`, their ordinary form",
        params: &[
            TRAIN,
            ParamSpec { name: "row", kind: ParamKind::Name, summary: "the row of the sheet that shows the form, or `rest`" },
            ParamSpec { name: "seconds", kind: ParamKind::Number, summary: "how long the change takes: the row plays once in that time. With 0 it loops" },
            ParamSpec { name: "riders", kind: ParamKind::Name, summary: "`wait`: refuse while a body stands on it; `drop`: they fall off; `crush`: its moving works kill a player who is on them" },
        ],
    }
}

/// `world.change_train`: refuses when no live room has a car of the train,
/// and with `wait` while a body stands on one.
pub fn change_train(world: &mut World, args: &[AuthoredArg], _: &CommandContext) -> CommandOutcome {
    let (Some(train), Some(row), Some(seconds), Some(riders)) = (
        args[0].as_name(),
        args[1].as_name(),
        args[2].as_number().filter(|seconds| (0.0..=60.0).contains(seconds)),
        args[3].as_name().and_then(FormRiders::named),
    ) else {
        return CommandOutcome::refused("`world.change_train` takes a train, a row, 0 to 60 seconds, and `wait`, `drop` or `crush`");
    };
    match riders_of(world, train) {
        None => return CommandOutcome::refused(format!("no live room has a car of train `{train}`")),
        Some(aboard) if aboard > 0 && riders == FormRiders::Wait => {
            return CommandOutcome::refused(format!("{aboard} bodies stand on train `{train}`, and it waits for them"));
        }
        Some(_) => {}
    }
    let seconds = seconds as f32;
    let form = (row != "rest").then(|| PlatformForm { row: row.to_owned(), seconds, left: seconds, riders });
    let mut rooms = world.query::<&mut MovingPlatformSet>();
    for mut set in rooms.iter_mut(world) {
        for car in set.0.iter_mut().filter(|car| is_car_of(car, train)) {
            car.change_form(form.clone());
        }
    }
    CommandOutcome::Done
}

/// How many bodies stand on the cars of `train`, or `None` when no live room
/// has one.
fn riders_of(world: &World, train: &str) -> Option<usize> {
    let mut rooms = world.try_query::<(&LiveRoomInstance, &MovingPlatformSet)>()?;
    let cars: Vec<_> = rooms.iter(world)
        .flat_map(|(room, set)| set.0.iter().filter(|car| is_car_of(car, train)).map(move |car| (*room, car)))
        .collect();
    if cars.is_empty() {
        return None;
    }
    let aboard = world.try_query::<(&InRoomInstance, &ae::BodyKinematics, &ae::BodyGroundState)>().map_or(0, |mut bodies| {
        bodies.iter(world)
            .filter(|(at, kin, ground)| cars.iter()
                .any(|(room, car)| *room == at.0 && car.is_supporting_body(kin.aabb(), ground.on_ground, ae::Vec2::Y)))
            .count()
    });
    Some(aboard)
}

/// `world.train_is_empty(train)`: for a train that will not change while
/// somebody is on it, and says so.
pub fn train_is_empty_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "train_is_empty"),
        summary: "true while no body stands on a car of the train",
        params: &[TRAIN],
    }
}

/// `world.train_is_empty`: unanswerable when no live room has a car of the train.
pub fn train_is_empty(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(train) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`world.train_is_empty` takes a train name");
    };
    let Some(aboard) = riders_of(world, train) else {
        return ConditionOutcome::unanswerable(format!("no live room has a car of train `{train}`"));
    };
    ConditionOutcome::from_bool(aboard == 0, || {
        ambition_authored_logic::WhyNot::new("world.train_is_empty", train, format!("{aboard} bodies stand on it"))
    })
}

/// Each tick, before the platforms advance: a car that stands up at its stops
/// takes the next step of that (`MovingPlatformSpec::stands_up`).
pub fn stand_up_at_stops(
    mut rooms: Query<(&LiveRoomInstance, &mut MovingPlatformSet)>,
    bodies: Query<(&InRoomInstance, &ae::BodyKinematics, &ae::BodyGroundState)>,
) {
    for (room, mut set) in &mut rooms {
        if set.0.iter().all(|car| car.stands_up.is_none()) {
            continue;
        }
        // Only a train that waits for its riders asks who stands on it.
        let waits = |car: &&MovingPlatformState| car.stands_up.as_ref().is_some_and(|act| act.riders == FormRiders::Wait);
        let asked = set.0.iter().any(|car| waits(&car));
        let standing: Vec<ae::Aabb> =
            bodies.iter().filter(|_| asked).filter(|(at, _, ground)| at.0 == *room && ground.on_ground).map(|(_, kin, _)| kin.aabb()).collect();
        // The cars of one train share its group, so it is asked for once.
        let mut groups: Vec<(&str, bool)> = Vec::new();
        let ridden: Vec<bool> = set
            .0
            .iter()
            .map(|car| {
                let Some(act) = car.stands_up.as_ref().filter(|_| waits(&car)) else { return false };
                if let Some((_, ridden)) = groups.iter().find(|(group, _)| *group == act.group) {
                    return *ridden;
                }
                let ridden = set
                    .0
                    .iter()
                    .filter(|other| other.id.starts_with(&act.group))
                    .any(|other| standing.iter().any(|body| other.is_supporting_body(*body, true, ae::Vec2::Y)));
                groups.push((&act.group, ridden));
                ridden
            })
            .collect();
        for (car, ridden) in set.0.iter_mut().zip(ridden) {
            car.stand_up_at_stop(ridden);
        }
    }
}

/// Each tick, after the platforms advance: the moving works of a car that
/// changes its form kill each player in them ([`FormRiders::Crush`]).
pub fn crush_in_the_works(
    rooms: Query<(&LiveRoomInstance, &MovingPlatformSet)>,
    players: Query<(Entity, &InRoomInstance, &ae::BodyKinematics), bevy::prelude::With<DrivingParticipant>>,
    mut hits: bevy::prelude::MessageWriter<ambition_combat::events::HitEvent>,
) {
    use ae::AabbExt;
    for (room, set) in &rooms {
        for works in set.0.iter().filter_map(MovingPlatformState::crushing_works) {
            for (body, _, kin) in players.iter().filter(|(_, at, kin)| at.0 == *room && kin.aabb().strict_intersects(works)) {
                hits.write(crate::obstructions::lethal_crush(body, kin, Some(*room)));
            }
        }
    }
}

const PLATFORM: ParamSpec = ParamSpec { name: "platform", kind: ParamKind::Name, summary: "the id of a moving platform of the room, such as `frontier_salt_line_box`" };

/// `actor.on_platform(who, platform, from, to)`: which part of a moving
/// platform a body stands on.
pub fn on_platform_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new("actor", "on_platform"),
        summary: "a live role stands on the part of a moving platform between two places on it",
        params: &[
            ParamSpec { name: "who", kind: ParamKind::Individual, summary: "a role of the scene" },
            PLATFORM,
            ParamSpec { name: "from", kind: ParamKind::Number, summary: "a place on it, from 0 at its west end to 1 at its east end" },
            ParamSpec { name: "to", kind: ParamKind::Number, summary: "a place on it that is further east" },
        ],
    }
}

pub fn on_platform(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let [AuthoredArg::Occupant(who, room), AuthoredArg::Name(platform), AuthoredArg::Number(from), AuthoredArg::Number(to)] = args else {
        return ConditionOutcome::unanswerable("actor.on_platform needs a bound role, a platform and two places on it");
    };
    let Some((mut bodies, mut rooms)) = world.try_query::<(&SimId, &InRoomInstance, &ae::BodyKinematics, &ae::BodyGroundState)>()
        .zip(world.try_query::<(&LiveRoomInstance, &MovingPlatformSet)>())
    else {
        return ConditionOutcome::unanswerable("this world has no moving platforms");
    };
    let Some(car) = rooms.iter(world).filter(|(live, _)| *live == room)
        .find_map(|(_, set)| set.0.iter().find(|car| car.id == *platform))
    else {
        return ConditionOutcome::unanswerable(format!("the room has no moving platform `{platform}`"));
    };
    let along = bodies.iter(world).find(|(id, at, ..)| *id == who && at.0 == *room)
        .filter(|(.., kin, ground)| car.is_supporting_body(kin.aabb(), ground.on_ground, ae::Vec2::Y))
        .map(|(.., kin, _)| f64::from((kin.pos.x - car.pos.x) / car.size.x.max(1.0) + 0.5));
    ConditionOutcome::from_bool(along.is_some_and(|along| (*from..=*to).contains(&along)), || {
        ambition_authored_logic::WhyNot::new("actor.on_platform", platform.clone(), format!("the body is at {along:?} of it"))
    })
}

/// `world.train_stands(train)`: true while no car of the train moves, at a
/// station or held.
pub fn train_stands_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "train_stands"),
        summary: "true while no car of the train moves: it waits at a station, or it is held",
        params: &[TRAIN],
    }
}

/// `world.train_stands`: unanswerable when no live room has a car of the train.
pub fn train_stands(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(train) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`world.train_stands` takes a train name");
    };
    let Some(mut rooms) = world.try_query::<&MovingPlatformSet>() else {
        return ConditionOutcome::unanswerable("this world has no moving platforms");
    };
    let mut cars = rooms.iter(world).flat_map(|set| &set.0).filter(|car| is_car_of(car, train)).peekable();
    if cars.peek().is_none() {
        return ConditionOutcome::unanswerable(format!("no live room has a car of train `{train}`"));
    }
    ConditionOutcome::from_bool(cars.all(|car| car.last_delta() == ae::Vec2::ZERO), || {
        ambition_authored_logic::WhyNot::new("world.train_stands", train, "a car of the train moves")
    })
}

/// The region name prefix of a rail section.
pub const RAIL_SECTION_PREFIX: &str = "rail_";

/// The fraction a rail section in `state` allows.
pub fn rail_state_fraction(state: &str) -> f32 {
    match state {
        "closed" => 0.0,
        "degraded" => 0.5,
        _ => 1.0,
    }
}

/// The rail sections' states that the save holds, as `(section, state)`.
fn rail_sections(save: &ambition_persistence::save::AmbitionGameSave) -> Vec<(String, String)> {
    let prefix = format!("region.{RAIL_SECTION_PREFIX}");
    save.data()
        .flags()
        .iter()
        .filter(|flag| flag.on)
        .filter_map(|flag| flag.id.strip_prefix(&prefix))
        .filter_map(|rest| rest.split_once('.'))
        .map(|(section, state)| (section.to_owned(), state.to_owned()))
        .collect()
}

/// The limit on `car` from the longest matching section.
pub fn rail_limit(car_id: &str, sections: &[(String, String)]) -> f32 {
    sections
        .iter()
        .filter(|(section, _)| !section.is_empty() && car_id.starts_with(section.as_str()))
        .max_by_key(|(section, _)| section.len())
        .map_or(1.0, |(_, state)| rail_state_fraction(state))
}

/// Each tick, before the platforms advance: every live car takes its rail
/// section's limit.
pub fn hold_rail_sections(save: Option<Res<ambition_persistence::save::AmbitionGameSave>>, mut rooms: Query<&mut MovingPlatformSet>) {
    let sections = save.map(|save| rail_sections(&save)).unwrap_or_default();
    for mut set in &mut rooms {
        for platform in set.0.iter_mut() {
            platform.set_line(rail_limit(&platform.id, &sections));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_section_sets_the_limit() {
        let sections = vec![
            ("frontier".to_owned(), "degraded".to_owned()),
            ("frontier_siding".to_owned(), "closed".to_owned()),
        ];
        assert_eq!(rail_limit("frontier_siding_trestle_freight_car_0", &sections), 0.0);
        assert_eq!(rail_limit("frontier_mesa_lift", &sections), 0.5);
        assert_eq!(rail_limit("hub_lift", &sections), 1.0);
    }
}

/// The day clock as one count of seconds: a timetable's time.
pub fn timetable_seconds(clock: &ambition_time::DayClock, cycle: &ambition_time::DayCycle) -> f64 {
    clock.seconds_in_all(cycle)
}

/// Each tick, before the platforms advance: a timetabled platform that has
/// not yet taken its place goes on from where a room last showed it, or takes
/// it from the day clock (seconds 0 without one).
pub fn keep_timetables(
    clock: Option<Res<ambition_time::DayClock>>,
    cycle: Option<Res<ambition_time::DayCycle>>,
    save: Option<Res<ambition_persistence::save::AmbitionGameSave>>,
    mut seen: ResMut<TrainsSeen>,
    mut rooms: Query<&mut MovingPlatformSet>,
) {
    let running = clock.is_some() && cycle.is_some();
    let seconds = match (clock, cycle) {
        (Some(clock), Some(cycle)) => timetable_seconds(&clock, &cycle),
        _ => 0.0,
    };
    let sections = save.map(|save| rail_sections(&save)).unwrap_or_default();
    for mut set in &mut rooms {
        if set.0.iter().any(MovingPlatformState::timetable_due) {
            seen.place(&mut set.0, seconds, |car| rail_limit(car, &sections));
        }
        if running {
            seen.rejoin(&mut set.0, seconds);
        }
    }
    seen.see(rooms.iter().flat_map(|set| &set.0), seconds);
}

/// Each tick, after the platforms may change their forms: a platform's voice
/// ([`VoiceOf`]) is where the platform is, and answers while it stands.
pub fn voices_follow_their_platforms(
    rooms: Query<(Entity, &MovingPlatformSet)>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut voices: Query<(Entity, &mut VoiceOf, &mut ae::BodyKinematics, Option<&mut ae::CenteredAabb>)>,
) {
    for (body, mut voice, mut kin, bounds) in &mut voices {
        let room = live.of(body);
        let platform = rooms
            .iter()
            .filter(|(root, _)| live.of(*root) == room)
            .find_map(|(_, set)| set.0.iter().find(|platform| platform.id == voice.ride.platform));
        let answers = platform.is_some_and(MovingPlatformState::has_stood_up);
        if voice.answers != answers {
            voice.answers = answers;
        }
        let Some(platform) = platform else { continue };
        let away = ae::Vec2::new(platform.pos.x + voice.ride.along, voice.y) - kin.pos;
        if away != ae::Vec2::ZERO {
            ae::movement::carry_body(&mut kin, None, away);
        }
        if kin.vel != ae::Vec2::ZERO {
            kin.vel = ae::Vec2::ZERO;
        }
        if let Some(mut bounds) = bounds.filter(|bounds| bounds.center != kin.pos) {
            bounds.center = kin.pos;
        }
    }
}

/// Each tick, after the timetables: a body that has just been built starts
/// as its placement says ([`BodyStart`]). A rider is put on top of its
/// platform, wherever the platform is now.
pub fn start_placed_bodies(
    rooms: Query<(Entity, &MovingPlatformSet)>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut bodies: Query<(Entity, &BodyStart, &mut ae::BodyKinematics, Option<&mut ae::CenteredAabb>)>,
    mut commands: Commands,
) {
    for (body, start, mut kin, bounds) in &mut bodies {
        let mut entity = commands.entity(body);
        entity.remove::<BodyStart>();
        if let Some(row) = &start.pose {
            entity.insert(Posed { row: row.clone(), since: 0, looping: true, during_hold: false });
        }
        if let Some(facing) = start.facing {
            kin.facing = facing.sign();
        }
        let Some(ride) = &start.rides else { continue };
        if start.voice {
            entity.insert((VoiceOf { ride: ride.clone(), y: kin.pos.y, answers: false }, ae::DepthPlane::BEHIND));
            continue;
        }
        let room = live.of(body);
        let platform = rooms
            .iter()
            .filter(|(root, _)| live.of(*root) == room)
            .find_map(|(_, set)| set.0.iter().find(|platform| platform.id == ride.platform));
        if let Some(platform) = platform {
            let top = platform.pos.y - platform.size.y * 0.5;
            let seat = ae::Vec2::new(platform.pos.x + ride.along, top - kin.size().y * 0.5);
            let from_its_marker = seat - kin.pos;
            ae::movement::carry_body(&mut kin, None, from_its_marker);
            // A talk that came over the edge reads the box on this tick.
            if let Some(mut bounds) = bounds {
                bounds.center = kin.pos;
            }
        }
    }
}
