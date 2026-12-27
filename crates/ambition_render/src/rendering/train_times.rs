//! What a station shows of its trains: a signal that clears for a train that
//! leaves, and a board that counts down to it.
//!
//! Both are read from where the live platform is on its path. Nothing here
//! moves a train, and a train that a story holds back is late on the board too.
//!
//! - A sign's text can hold `{train <platform> <east|west>}`: the time until
//!   that platform leaves the stop at the sign that way.
//! - A prop's `present_when` can read `world.flag_set
//!   train.<platform>.<east|west>.clear`: the way out of the stop at the prop
//!   is clear for it. It is true from just before the train leaves until it has
//!   passed.
//! - `world.flag_set train.<platform>.here`: that platform stands at the prop,
//!   and does not leave yet. Coal falls into a tender while it is there.

use ambition_platformer2d_world::{collision::MovingPlatformSet, platforms::MovingPlatformState};
use bevy::prelude::*;

/// The largest distance along x between a sign or a signal and the place where
/// its platform stops: a train is longer than its station.
const AT_THE_STATION: f32 = 2400.0;
/// A signal clears this long before its train leaves.
const CLEARS_SECONDS: f64 = 4.5;
/// The last car has passed the signal this long after the train leaves.
const PASSED_SECONDS: f64 = 7.0;

/// What a station does to a train that is `here` ends this long before it leaves.
const DONE_SECONDS: f64 = 1.2;

const OPEN: &str = "{train ";

/// A platform and the way that it leaves by.
#[derive(Clone, Debug, PartialEq)]
struct Departure {
    platform: String,
    way: f32,
}

impl Departure {
    fn new(platform: &str, way: &str) -> Option<Self> {
        let way = match way {
            "east" => 1.0,
            "west" => -1.0,
            _ => return None,
        };
        Some(Self { platform: platform.to_owned(), way })
    }

    fn of<'a>(&self, mut rooms: impl Iterator<Item = &'a MovingPlatformSet>) -> Option<&'a MovingPlatformState> {
        rooms.find_map(|set| set.0.iter().find(|platform| platform.id == self.platform))
    }
}

/// The authored text of a sign that counts down to trains.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct TrainTimes {
    /// The text before each departure, and the departure.
    parts: Vec<(String, Departure)>,
    rest: String,
    /// The sign's place along x, in the room.
    x: f32,
}

impl TrainTimes {
    /// The times that authored sign text names, if it names one. A name that
    /// cannot be read stays in the text, where its author sees it.
    pub fn for_text(text: &str, x: f32) -> Option<Self> {
        let (mut parts, mut before, mut rest) = (Vec::new(), String::new(), text);
        while let Some((head, tail)) = rest.split_once(OPEN) {
            let named = tail.split_once('}').and_then(|(inside, after)| {
                let (platform, way) = inside.split_once(' ')?;
                Some((Departure::new(platform, way)?, after))
            });
            before.push_str(head);
            match named {
                Some((departure, after)) => {
                    parts.push((std::mem::take(&mut before), departure));
                    rest = after;
                }
                None => {
                    before.push_str(OPEN);
                    rest = tail;
                }
            }
        }
        let rest = before + rest;
        (!parts.is_empty()).then_some(Self { parts, rest, x })
    }

    /// The sign's text, with `time` for each departure.
    fn write(&self, time: impl Fn(&Departure) -> String) -> String {
        let mut text = String::new();
        for (before, departure) in &self.parts {
            text.push_str(before);
            text.push_str(&time(departure));
        }
        text + &self.rest
    }

    /// The text before a train is read: the room that it needs is the same.
    pub fn unread(&self) -> String {
        self.write(|_| "-:--".into())
    }
}

/// How a board says that a train leaves in `seconds`.
fn countdown(seconds: Option<f64>) -> String {
    match seconds {
        None => "HELD".into(),
        Some(seconds) if seconds <= 0.0 => "NOW".into(),
        Some(seconds) => {
            let whole = seconds.ceil() as u64;
            format!("{}:{:02}", whole / 60, whole % 60)
        }
    }
}

/// Write each board, and each view's copy of it, when a second has passed.
pub fn write_train_times(rooms: Query<&MovingPlatformSet>, mut signs: Query<(&TrainTimes, &mut Text2d)>) {
    for (times, mut shown) in &mut signs {
        let text = times.write(|departure| match departure.of(rooms.iter()) {
            Some(train) => countdown(train.next_departure(times.x, AT_THE_STATION, departure.way, 1.5)),
            None => "-:--".into(),
        });
        if shown.0 != text {
            shown.0 = text;
        }
    }
}

/// What a prop at `x` reads of a flag that names a train. `None`: the flag is
/// not about a train.
pub(super) fn train_flag<'a>(flag: &str, x: f32, mut rooms: impl Iterator<Item = &'a MovingPlatformSet>) -> Option<bool> {
    let asked = flag.strip_prefix("train.")?;
    if let Some(platform) = asked.strip_suffix(".here") {
        let train = rooms.find_map(|set| set.0.iter().find(|train| train.id == platform));
        return Some(train.is_some_and(|train| {
            train.last_delta() == ambition_platformer2d_core::Vec2::ZERO
                && (train.pos.x - x).abs() <= AT_THE_STATION
                && !train.leaves_in(DONE_SECONDS)
        }));
    }
    let (platform, way) = asked.strip_suffix(".clear")?.rsplit_once('.')?;
    let departure = Departure::new(platform, way)?;
    Some(departure.of(rooms).is_some_and(|train| {
        train.next_departure(x, AT_THE_STATION, departure.way, PASSED_SECONDS).is_some_and(|seconds| seconds <= CLEARS_SECONDS)
    }))
}
