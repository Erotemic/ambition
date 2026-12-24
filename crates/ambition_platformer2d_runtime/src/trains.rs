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
//! A passenger is an NPC whose placement `rides` a car: the first tick that
//! has the body puts it on the car, wherever the timetable has it.

use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor,
    ConditionId, ConditionOutcome, ParamKind, ParamSpec,
};
use ambition_platformer2d_world::collision::MovingPlatformSet;
use ambition_platformer2d_world::placements::BodyStart;
use ambition_platformer2d_world::platforms::timetable::TrainsSeen;
use ambition_platformer2d_world::platforms::MovingPlatformState;
use ambition_platformer2d_actor::body::direction::Posed;
use ambition_platformer2d_core as ae;
use bevy::prelude::{Commands, Entity, Query, Res, ResMut, World};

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
    f64::from(clock.day.saturating_sub(1)) * f64::from(cycle.day_length_s) + f64::from(clock.seconds)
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
