//! Ambition's day, as its pack states it (`day` in `data/ambition_rules.ron`):
//! how long it is, where its phases begin, and how its light looks under the
//! sky. The town of the Math dimension and Hobford's valley are under the sky.
//! A gate hall, a barrow or an indoor room keeps its lamps.

use ambition_content_schemas::rules::Day;
#[cfg(feature = "render")]
use ambition_render::rendering::daylight::DaylightStyle;
#[cfg(feature = "render")]
use ambition_sprite_sheet::game_assets::ParallaxTheme;
use ambition_combat::events::SetFlagsRequested;
use ambition_persistence::save::AmbitionGameSave;
use ambition_platformer2d_shared_tangle::lifecycle::RoomReplay;
use ambition_platformer2d_shared_tangle::schedule::{Platformer2dSimulationPhase, SimScheduleExt as _};
use ambition_time::{weather::{Climate, Climates}, DayClock, DayCycle};
use bevy::prelude::*;

/// The clock of the pack's `day`.
pub fn day_cycle(day: &Day) -> DayCycle {
    DayCycle {
        day_length_s: day.length_seconds,
        morning_at: day.morning_at,
        day_at: day.day_at,
        evening_at: day.evening_at,
        night_at: day.night_at,
        start_hour: day.start_hour,
    }
}

/// When it rains, as the pack's `day` states it.
pub fn climates(day: &Day) -> Climates {
    Climates(
        day.weather
            .iter()
            .map(|(name, weather)| {
                let weather = weather.clone();
                (name.clone(), Climate {
                    themes: weather.themes,
                    roofs: weather.roofs,
                    chance: weather.chance,
                    hours: weather.hours,
                    strength: weather.strength,
                    storms: weather.storms,
                    wind: weather.wind,
                    dry_days: weather.dry_days,
                })
            })
            .collect(),
    )
}

/// The light of the pack's `day` over a sunlit room: the veil's colour at each
/// hour, and the themes that are under the sky.
#[cfg(feature = "render")]
pub fn daylight(day: &Day) -> DaylightStyle {
    DaylightStyle {
        keys: day.daylight.iter().map(|(hour, (r, g, b, a))| (*hour, Color::srgba(*r, *g, *b, *a))).collect(),
        // The town has white walls. The valley is dark wood and dark green, the
        // West dark brick and red rock.
        sunlit: [
            ("math_town", 1.0),
            ("hobford", 0.72),
            ("hobford_woods", 0.72),
            ("frontier", 0.72),
            ("frontier_siding", 0.72),
            ("frontier_works", 0.72),
            ("frontier_refinery", 0.72),
            ("frontier_salt", 0.72),
        ]
            .map(|(theme, depth)| (ParallaxTheme::new(theme), depth))
            .to_vec(),
    }
}

/// State the light of `day` for Ambition's own rooms. A hosted game has its
/// own light, or none.
#[cfg(feature = "render")]
pub(crate) fn state_daylight(world: &mut World, day: &Day) {
    use ambition_platformer2d_world::scoped_rules::{DeclaredRules, RulesScope};
    world
        .get_resource_or_insert_with(DeclaredRules::<DaylightStyle>::default)
        .restate(RulesScope::UntaggedRooms, Some(daylight(day)));
}

/// The world flag that is set on `weekday` (0 to 6; day 1 is weekday 1, as in
/// `npc_lives.ron`). A placement's `present_when` reads it, so a visitor can
/// come on some days of the week.
pub fn weekday_flag(weekday: u32) -> String {
    format!("calendar.weekday.{weekday}")
}

/// The weekday flags to write on `day`: today's on, and each other one that
/// is still set off.
fn weekday_changes(day: u32, is_set: impl Fn(&str) -> bool) -> Vec<(String, bool)> {
    (0..7)
        .map(|weekday| (weekday_flag(weekday), weekday == day % 7))
        .filter(|(flag, on)| is_set(flag) != *on)
        .collect()
}

/// Keep the weekday flags at the clock's day.
fn keep_the_weekday(book: Option<Res<ambition_platformer2d::lives::life::LifeBook>>, clock: Res<DayClock>, save: Res<AmbitionGameSave>, mut flags: MessageWriter<SetFlagsRequested>) {
    if clock.day == 0 {
        return;
    }
    let mut changes = weekday_changes(clock.day, |flag| save.data().flag(flag));
    // The first clock sample sets the weekday. Only a change from a known
    // day starts a new day in a saved game.
    if let Some(book) = book.filter(|_| changes.iter().any(|(_, on)| !on)) {
        let rooms: std::collections::BTreeSet<_> = book.expeditions.values()
            .flat_map(|trip| &trip.renews).collect();
        changes.extend(rooms.into_iter().map(|room|
            (ambition_persistence::save_data::renew_room_flag(room), true)));
    }
    if !changes.is_empty() {
        flags.write(SetFlagsRequested { changes, reply: None, written: None });
    }
}

pub struct AmbitionDayPlugin;

impl Plugin for AmbitionDayPlugin {
    fn build(&self, app: &mut App) {
        let day = app.world().resource::<crate::tuning::AmbitionTuning>().0.day.clone();
        app.insert_resource(day_cycle(&day));
        app.insert_resource(climates(&day));
        let sim = app.sim_schedule();
        // Where the milestones ask: before the flags of this tick are applied.
        app.add_systems(
            sim,
            keep_the_weekday
                .after(Platformer2dSimulationPhase::Cutscene)
                .before(Platformer2dSimulationPhase::GameplayEffects)
                .run_if(resource_exists::<DayClock>)
                .run_if(resource_exists::<AmbitionGameSave>)
                .run_if(not(resource_exists::<RoomReplay>)),
        );
        // The light is the renderer's veil; the clock is the simulation's.
        #[cfg(feature = "render")]
        state_daylight(app.world_mut(), &day);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The music file names phases by the keys the audio crate accepts; those
    /// are the clock's own.
    #[test]
    fn the_phase_keys_the_music_accepts_are_the_clocks() {
        let clock: Vec<&str> = ambition_time::DayPhase::ALL.iter().map(|phase| phase.key()).collect();
        assert_eq!(clock, ambition_audio::content_schema::DAY_PHASE_KEYS.to_vec());
    }

    #[test]
    fn one_weekday_flag_is_set_and_it_is_todays() {
        let on = |flag: &str| flag == "calendar.weekday.6";
        assert_eq!(weekday_changes(6, on), [], "the day has not changed");
        assert_eq!(
            weekday_changes(7, on),
            [("calendar.weekday.0".to_owned(), true), ("calendar.weekday.6".to_owned(), false)]
        );
    }

    /// Each phase of Ambition's day lasts a while, in its order round the clock.
    #[test]
    fn the_phases_begin_in_order_and_the_session_begins_in_the_morning() {
        let d = day_cycle(&crate::tuning::shipped().day);
        assert!(d.morning_at < d.day_at && d.day_at < d.evening_at && d.evening_at < d.night_at);
        assert_eq!(d.phase_at(d.start_hour), ambition_time::DayPhase::Morning);
    }

    /// The day the game plays is the pack's `day`: an edit to the file is the
    /// next start's clock and light, with no Rust build.
    #[test]
    fn the_day_is_the_pack_files() {
        use ambition_content_schemas::rules::lowered_ambition_rules;
        let mut app = App::new();
        app.insert_resource(crate::tuning::AmbitionTuning(crate::tuning::shipped()));
        app.add_plugins(AmbitionDayPlugin);
        let shipped = crate::tuning::shipped().day;
        assert_eq!(*app.world().resource::<DayCycle>(), day_cycle(&shipped));
        assert_eq!(app.world().resource::<DayCycle>().day_length_s, shipped.length_seconds);
        let declared = app.world().resource::<ambition_platformer2d_world::scoped_rules::DeclaredRules<DaylightStyle>>();
        let lit: Vec<_> = declared.iter().map(|(scope, style)| (scope, style.keys.len())).collect();
        assert_eq!(lit, [(ambition_platformer2d_world::scoped_rules::RulesScope::UntaggedRooms, shipped.daylight.len())]);

        const START: &str = "start_hour: 8.0,";
        let edited = crate::pack::compile_pack_with(|path, text| {
            if path != "data/ambition_rules.ron" {
                return text;
            }
            assert_eq!(text.matches(START).count(), 1, "the probe edits the start hour");
            text.replace(START, "start_hour: 6.5,")
        })
        .expect("an edited day compiles");
        let mut app = App::new();
        app.insert_resource(crate::tuning::AmbitionTuning(lowered_ambition_rules(&edited).expect("the edited pack lowers")));
        app.add_plugins(AmbitionDayPlugin);
        assert_eq!(app.world().resource::<DayCycle>().start_hour, 6.5, "the game does not start on the file's hour");
    }
}
