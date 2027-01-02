//! The weather: rain and storms over the places of a game.
//!
//! The day clock sets the weather. A story can hold a sky and give it a
//! start time. A strike of lightning is a function of the clock too. Each view
//! and each machine with that clock sees the same one.
//!
//! It is what is in the air, and changes nothing that a body does.

use std::collections::BTreeMap;

use bevy::prelude::*;

/// The weather over a place now, each part from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sky {
    pub rain: f32,
    /// Dry particles carried by the wind.
    pub dust: f32,
    /// How often lightning strikes.
    pub storm: f32,
    /// How closed the sky is.
    pub cloud: f32,
    /// How wet the ground is: it stays wet after the rain.
    pub wet: f32,
}

impl Sky {
    pub const DRIZZLE: Self = Self { dust: 0.0, rain: 0.3, storm: 0.0, cloud: 0.6, wet: 1.0 };
    pub const RAIN: Self = Self { dust: 0.0, rain: 0.7, storm: 0.0, cloud: 0.9, wet: 1.0 };
    pub const STORM: Self = Self { dust: 0.0, rain: 1.0, storm: 1.0, cloud: 1.0, wet: 1.0 };
    /// The rain has gone and the street is wet.
    pub const AFTER: Self = Self { dust: 0.0, rain: 0.0, storm: 0.0, cloud: 0.15, wet: 0.7 };

    pub const DUST: Self = Self { rain: 0.0, storm: 0.0, cloud: 0.0, wet: 0.0, dust: 1.0 };

    /// The weather that a tool or a story names.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "clear" => Self::default(),
            "drizzle" | "drizzle_in" => Self::DRIZZLE,
            "rain" => Self::RAIN,
            "storm" | "storm_in" | "storm_intro" => Self::STORM,
            "after" => Self::AFTER,
            "dust" => Self::DUST,
            _ => return None,
        })
    }

    pub fn is_clear(&self) -> bool {
        *self == Self::default()
    }

    fn most(self, other: Self) -> Self {
        Self {
            rain: self.rain.max(other.rain),
            dust: self.dust.max(other.dust),
            storm: self.storm.max(other.storm),
            cloud: self.cloud.max(other.cloud),
            wet: self.wet.max(other.wet),
        }
    }
}

/// How it rains in one place.
#[derive(Clone, Debug, PartialEq)]
pub struct Climate {
    /// The room themes that are under this sky.
    pub themes: Vec<String>,
    /// A named room takes precedence over its theme.
    pub rooms: Vec<String>,
    /// The wind carries dust in place of rain.
    pub dry_wind: bool,
    /// The room themes that this rain is heard over.
    pub roofs: Vec<String>,
    /// How often one of the four parts of a day has rain.
    pub chance: f32,
    /// How many hours it rains, at least and at most.
    pub hours: (u32, u32),
    pub strength: (f32, f32),
    /// How many of the rains are storms.
    pub storms: f32,
    /// The side that the wind blows to: -1 or 1.
    pub wind: f32,
    /// This many days from the start of a game have no rain.
    pub dry_days: u32,
}

/// The climates of a game, by name.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Climates(pub BTreeMap<String, Climate>);

/// The parts that a day is cut in: at most one rain in each.
const PARTS: u32 = 4;
const PART_HOURS: u32 = 24 / PARTS;

/// One rain, in seconds of the clock.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shower {
    from: f64,
    to: f64,
    strength: f32,
    storm: bool,
}

fn dice(seed: u64, salt: u64) -> f32 {
    // SplitMix64.
    let mut z = seed.wrapping_add(salt.wrapping_mul(0x9e37_79b9_7f4a_7c15)).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

impl Climate {
    /// The rain of part `part` of all time, if it has one.
    fn shower(&self, name: &str, part: u64, hour: f64) -> Option<Shower> {
        if part < u64::from(self.dry_days) * u64::from(PARTS) {
            return None;
        }
        let seed = name.bytes().fold(part.wrapping_mul(0x100_0000_01b3), |seed, byte| (seed ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3));
        if dice(seed, 1) >= self.chance {
            return None;
        }
        let pick = |salt, low: u32, high: u32| low + (dice(seed, salt) * (high.saturating_sub(low) + 1) as f32) as u32;
        let long = pick(2, self.hours.0.max(1), self.hours.1).min(PART_HOURS);
        let start = part * u64::from(PART_HOURS) + u64::from(pick(3, 0, PART_HOURS - long));
        let storm = dice(seed, 4) < self.storms;
        let strength = self.strength.0 + (self.strength.1 - self.strength.0) * dice(seed, 5);
        Some(Shower {
            from: start as f64 * hour,
            to: (start + u64::from(long)) as f64 * hour,
            strength: if storm { strength.max(0.8) } else { strength },
            storm,
        })
    }
}

impl Shower {
    /// The sky `at` seconds. A storm is heard before it comes, and the street
    /// is wet after it.
    fn sky(&self, at: f64) -> Sky {
        let since = (at - self.from) as f32;
        let left = (self.to - at) as f32;
        let up = |from: f32, over: f32| ((since - from) / over).clamp(0.0, 1.0);
        let down = |before_end: f32, over: f32| ((left - before_end) / over + 1.0).clamp(0.0, 1.0);
        let few = 0.14 * f32::from(since >= 0.0);
        let soaked = up(0.0, 40.0);
        Sky {
            dust: 0.0,
            rain: (few + (self.strength - few).max(0.0) * up(12.0, 15.0)).min(self.strength) * down(25.0, 25.0),
            storm: if !self.storm {
                0.0
            } else if since < 0.0 {
                0.4 * f32::from(since > -45.0)
            } else {
                f32::from(since > 30.0 && left > 40.0)
            },
            cloud: (0.5 + 0.5 * self.strength) * up(-45.0, 40.0) * down(0.0, 40.0),
            wet: soaked * down(0.0, 150.0),
        }
    }
}

impl Climates {
    /// The climate whose sky rooms of `theme` are under.
    pub fn over(&self, theme: &str) -> Option<(&str, &Climate)> {
        self.0.iter().find(|(_, climate)| climate.themes.iter().any(|named| named == theme)).map(|(name, climate)| (name.as_str(), climate))
    }

    pub fn over_room(&self, room: &str, theme: &str) -> Option<(&str, &Climate)> {
        self.0.iter().find(|(_, c)| c.rooms.iter().any(|id| id == room))
            .map(|(name, c)| (name.as_str(), c)).or_else(|| self.over(theme))
    }

    /// The climate whose rain is heard on the roof of rooms of `theme`.
    pub fn on_the_roof_of(&self, theme: &str) -> Option<(&str, &Climate)> {
        self.0.iter().find(|(_, climate)| climate.roofs.iter().any(|named| named == theme)).map(|(name, climate)| (name.as_str(), climate))
    }

    /// The weather of climate `name` at `seconds` of the clock
    /// ([`crate::DayClock::seconds_in_all`]).
    pub fn sky(&self, name: &str, seconds: f64, cycle: &crate::DayCycle) -> Sky {
        let Some(climate) = self.0.get(name).filter(|_| cycle.day_length_s > 0.0) else { return Sky::default() };
        let hour = f64::from(cycle.day_length_s) / 24.0;
        let part = (seconds / (hour * f64::from(PART_HOURS))).max(0.0) as u64;
        let sky = (part.saturating_sub(1)..=part + 1)
            .filter_map(|part| climate.shower(name, part, hour))
            .fold(Sky::default(), |sky, shower| sky.most(shower.sky(seconds)));
        if climate.dry_wind { Sky { dust: sky.rain, ..Sky::default() } } else { sky }
    }
}

/// One start per climate. A save keeps the destination. A rewind also
/// takes the start time and the sky at that time back with the clock.
#[derive(Resource, Clone, Debug, Default)]
pub struct WeatherChanges(BTreeMap<String, Change>);

#[derive(Clone, Debug)]
struct Change {
    state: String,
    start: f64,
    from: Sky,
}

impl WeatherChanges {
    pub fn select(&mut self, name: &str, state: &str, start: f64, from: Sky) {
        if matches!(state, "drizzle_in" | "storm_in" | "storm_intro") {
            self.0.insert(name.into(), Change { state: state.into(), start, from });
        } else {
            self.0.remove(name);
        }
    }
}

impl Change {
    fn sample(&self, seconds: f64, target: Sky) -> (Sky, Option<Strike>) {
        let t = (seconds - self.start) as f32;
        let intro = self.state == "storm_intro";
        // A staged storm starts in dry air. Other changes keep
        // the rain that is in the air when the next change starts.
        let from = if intro { Sky::default() } else { self.from };
        let ease = |delay: f32, span: f32| {
            let x = ((t - delay) / span).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let blend = |a: f32, b: f32, x: f32| a * (1.0 - x) + b * x;
        let rain = ease(if intro { 2.4 } else { 1.0 }, 4.0);
        let sky = Sky {
            cloud: blend(from.cloud, target.cloud, ease(0.0, if intro { 0.5 } else { 2.5 })),
            rain: blend(from.rain, target.rain, rain),
            wet: blend(from.wet, target.wet, rain),
            dust: blend(from.dust, target.dust, rain),
            storm: blend(from.storm, target.storm, rain),
        };
        // Keep the first strike until its thunder has arrived. Do not
        // replay a strike from the clock slot before the storm began.
        let lightning = if intro && t < SLOT as f32 {
            (t >= 0.5).then_some(Strike {
                slot: self.start.to_bits() | (1 << 63),
                at: self.start + 0.5,
                far: 0.32,
                side: 0.35,
            })
        } else {
            let earliest = self.start + if intro { SLOT } else { 1.0 };
            strike(seconds, sky.storm).filter(|s| s.at >= earliest)
        };
        (sky, lightning)
    }
}

impl ambition_snapshot::snapshot::SnapshotState for WeatherChanges {
    fn encode(&self, out: &mut Vec<u8>) {
        use ambition_snapshot::snapshot::{put_f32, put_str, put_u32, put_u64};
        put_u32(out, self.0.len() as u32);
        for (name, change) in &self.0 {
            put_str(out, name);
            put_str(out, &change.state);
            put_u64(out, change.start.to_bits());
            let Sky { rain, storm, cloud, wet, dust } = change.from;
            for value in [rain, storm, cloud, wet, dust] {
                put_f32(out, value);
            }
        }
    }

    fn decode(r: &mut ambition_snapshot::snapshot::Reader<'_>) -> Option<Self> {
        let mut changes = Self::default();
        for _ in 0..r.u32()? {
            let name = r.str()?;
            let state = r.str()?;
            let start = f64::from_bits(r.u64()?);
            let from = Sky { rain: r.f32()?, storm: r.f32()?, cloud: r.f32()?, wet: r.f32()?, dust: r.f32()? };
            changes.select(name, state, start, from);
        }
        Some(changes)
    }
}

impl Climates {
    /// The weather of a climate at the given time. A region has at most
    /// one active state. Read it once for both the sky and the lightning.
    pub fn sample<'a>(
        &self,
        name: &str,
        clock: &crate::DayClock,
        cycle: &crate::DayCycle,
        changes: Option<&WeatherChanges>,
        flags: impl IntoIterator<Item = &'a str>,
    ) -> (Sky, Option<Strike>) {
        let seconds = clock.seconds_in_all(cycle);
        let held = flags.into_iter().find_map(|flag| {
            flag.strip_prefix("region.weather_")?.strip_prefix(name)?.strip_prefix('.')
        });
        let sky = match held.and_then(Sky::named) {
            Some(target) => {
                if let Some(change) = changes.and_then(|all| all.0.get(name)) {
                    if seconds >= change.start && held == Some(change.state.as_str()) {
                        return change.sample(seconds, target);
                    }
                }
                target
            }
            None => self.sky(name, seconds, cycle),
        };
        (sky, strike(seconds, sky.storm))
    }
}

/// One strike of lightning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// Which one it is: the same number is the same strike.
    pub slot: u64,
    /// When it strikes, in seconds of the clock.
    pub at: f64,
    /// 0 is over you, 1 is far away.
    pub far: f32,
    /// Where in the width of a view, from 0 to 1.
    pub side: f32,
}

/// The time that has at most one strike.
const SLOT: f64 = 9.0;

/// The last strike at or before `seconds`, if this storm has one in this slot.
pub fn strike(seconds: f64, storm: f32) -> Option<Strike> {
    if storm <= 0.0 { return None; }
    let slot = (seconds / SLOT).max(0.0) as u64;
    let roll = |salt| dice(slot.wrapping_mul(0x2545_f491_4f6c_dd1d), salt);
    // A storm that is still on its way is far off.
    let far = if storm < 0.5 { 0.9 } else { roll(3) };
    let strike = Strike { slot, at: slot as f64 * SLOT + 1.0 + 3.0 * f64::from(roll(2)), far, side: roll(4) };
    (roll(1) < 0.3 + 0.35 * storm && strike.at <= seconds).then_some(strike)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: f64 = 60.0;

    fn cycle() -> crate::DayCycle {
        crate::DayCycle { day_length_s: 1440.0, morning_at: 5.0, day_at: 10.0, evening_at: 17.0, night_at: 21.0, start_hour: 8.0 }
    }

    fn climate() -> Climate {
        Climate { rooms: vec![], dry_wind: false, themes: vec!["moor".into()], roofs: vec!["inn".into()], chance: 0.35, hours: (2, 5), strength: (0.35, 1.0), storms: 0.35, wind: -1.0, dry_days: 1 }
    }

    /// It rains about as often as the climate says, never on a dry day, and
    /// each rain ends in the part of the day that it began in.
    #[test]
    fn rain_comes_as_often_as_its_climate_says() {
        let climate = climate();
        let showers: Vec<_> = (0..8000).map(|part| climate.shower("moor", part, HOUR)).collect();
        assert!(showers[..4].iter().all(Option::is_none), "the first day is dry");
        let rains = showers.iter().flatten().count() as f32 / showers.len() as f32;
        assert!((rains - 0.35).abs() < 0.03, "{rains}");
        for (part, shower) in showers.iter().enumerate() {
            let Some(shower) = shower else { continue };
            let from = part as f64 * 6.0 * HOUR;
            assert!(shower.from >= from && shower.to <= from + 6.0 * HOUR && shower.to - shower.from >= 2.0 * HOUR);
        }
    }

    /// The clouds come before the rain, and the ground is wet after it.
    #[test]
    fn a_storm_arrives_and_goes_in_order() {
        let storm = Shower { from: 1000.0, to: 1200.0, strength: 1.0, storm: true };
        let sky = |at| storm.sky(at);
        assert!(sky(940.0).is_clear() && sky(1400.0).is_clear());
        assert!(sky(990.0).cloud > 0.5 && sky(990.0).rain == 0.0 && sky(990.0).storm > 0.0);
        assert!(sky(1005.0).rain > 0.0 && sky(1005.0).rain < 0.2);
        assert_eq!((sky(1100.0).rain, sky(1100.0).storm, sky(1100.0).wet), (1.0, 1.0, 1.0));
        assert_eq!((sky(1201.0).rain, sky(1201.0).storm), (0.0, 0.0));
        assert!(sky(1230.0).wet > 0.5);
    }

    #[test]
    fn two_strikes_are_never_close() {
        let mut last: Option<Strike> = None;
        let mut strikes = 0;
        for tenth in 0..900_000u32 {
            let Some(now) = strike(f64::from(tenth) * 0.1, 1.0) else { continue };
            if last.is_some_and(|last| last.slot == now.slot) {
                continue;
            }
            assert!(last.is_none_or(|last| now.at - last.at >= 5.0));
            strikes += 1;
            last = Some(now);
        }
        assert!(strikes > 5000, "{strikes}");
        assert_eq!(strike(500.0, 0.0), None);
    }

    #[test]
    fn a_new_front_starts_from_the_current_rain_and_clear_cancels_it() {
        let climates = Climates::default();
        let mut changes = WeatherChanges::default();
        let at = |changes: &WeatherChanges, seconds, state| {
            let clock = crate::DayClock { day: 1, seconds };
            climates.sample("coast", &clock, &cycle(), Some(changes), [state])
        };
        changes.select("coast", "storm_in", 0.0, Sky::default());
        let (part, _) = at(&changes, 3.0, "region.weather_coast.storm_in");
        assert!(part.rain > 0.0 && part.rain < Sky::STORM.rain);
        changes.select("coast", "drizzle_in", 3.0, part);
        assert_eq!(at(&changes, 3.0, "region.weather_coast.drizzle_in").0, part);
        changes.select("coast", "storm_intro", 4.0, part);
        assert!(at(&changes, 5.0, "region.weather_coast.storm_intro").1.is_some());
        changes.select("coast", "clear", 5.0, Sky::default());
        for seconds in [5.0, 7.0, 20.0] {
            assert_eq!(at(&changes, seconds, "region.weather_coast.clear"), (Sky::default(), None));
        }
    }

    #[test]
    fn a_dry_front_has_no_water_or_lightning() {
        let mut dry = climate();
        dry.dry_wind = true;
        dry.chance = 1.0;
        dry.hours = (6, 6);
        dry.storms = 0.0;
        dry.dry_days = 0;
        let climates = Climates([("west".into(), dry)].into());
        let sky = climates.sky("west", f64::from(cycle().day_length_s) / 8.0, &cycle());
        assert!(sky.dust > 0.0);
        assert_eq!(Sky { dust: 0.0, ..sky }, Sky::default());
    }

    /// The same clock gives the same sky, and a place with no climate is clear.
    #[test]
    fn the_sky_is_that_of_the_clock() {
        let climates = Climates([("moor".to_owned(), climate())].into());
        let wet = (0..50_000).map(|at| climates.sky("moor", f64::from(at) * 7.0, &cycle())).filter(|sky| sky.rain > 0.0).count();
        assert!(wet > 5_000 && wet < 15_000, "{wet}");
        assert_eq!(climates.sky("moor", 5000.0, &cycle()), climates.sky("moor", 5000.0, &cycle()));
        assert!(climates.sky("desert", 5000.0, &cycle()).is_clear());
        let held = ["region.weather_moorland.rain", "region.weather_moor.storm"];
        let clock = crate::DayClock::at_hour(&cycle(), 8.0);
        assert_eq!(climates.sample("moor", &clock, &cycle(), None, held).0, Sky::STORM, "a story holds it");
        assert!(climates.sample("moor", &clock, &cycle(), None, []).0.is_clear(), "the first day is dry");
        assert_eq!(climates.over("moor").map(|(name, _)| name), Some("moor"));
        assert_eq!(climates.on_the_roof_of("inn").map(|(name, _)| name), Some("moor"));
    }
}
