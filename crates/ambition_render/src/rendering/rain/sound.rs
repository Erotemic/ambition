//! What is heard of the weather: one bed of rain, the drips of the eaves after
//! it, and thunder that comes after its strike.
//!
//! There is one pair of ears: those of the first local view. A game in a split
//! has one mix, and two beds of rain in it are only a louder one.

use bevy::prelude::*;

use ambition_camera_presentation::CameraShakeState;
use ambition_platformer2d_shared_tangle::{camera_ease::CameraShakeTuning, lifecycle::LiveRoomInstance};
use ambition_sfx::{ids, AudioContextOwner, SfxEmissionContext, SfxEmitter, SfxId, SfxLoopKey, SfxLoopWriter, SfxMessage, SfxWriter};
use ambition_sim_view::LocalViewId;
use ambition_time::weather::Strike;

use super::{DryViews, RoomSkies, RoomSky};
use crate::rendering::camera::coverage::GameplayOutputs;

const RAIN: SfxLoopKey = SfxLoopKey(0x5241_494e_4245_4430);
const EAVES: SfxLoopKey = SfxLoopKey(0x5241_494e_4541_5645);
/// One bed goes into the next in this time.
const CROSS_FADE: f32 = 1.5;
/// Who comes to a place this long after the thunder began there does not hear it.
const LATE: f32 = 0.6;

/// What the weather sounded like on the last run.
#[derive(Default)]
pub struct HeardWeather {
    /// The audio context it belongs to; a new one starts it afresh.
    owner: Option<AudioContextOwner>,
    bed: Option<SfxId>,
    eaves: bool,
    /// The strike whose thunder was last heard, so a rewind does not play it twice.
    thunder: Option<u64>,
}

/// The bed of rain for a place. A downpour goes on until it is well under
/// where it began, so rain at that strength does not change its bed all the time.
fn bed(sky: &RoomSky, covered: bool, before: Option<SfxId>) -> Option<SfxId> {
    let rain = sky.sky.rain;
    let downpour = if before == Some(ids::AMBIENT_RAIN_DOWNPOUR_LOOP) { 0.45 } else { 0.55 };
    if rain <= 0.02 {
        None
    } else if covered {
        Some(ids::AMBIENT_RAIN_ROOF_LOOP)
    } else if rain > downpour {
        Some(ids::AMBIENT_RAIN_DOWNPOUR_LOOP)
    } else {
        Some(ids::AMBIENT_RAIN_STREET_LOOP)
    }
}

/// The thunder of a strike `t` seconds after it, once its sound has come here.
fn thunder(strike: &Strike, t: f32) -> Option<SfxId> {
    let since = t - (0.15 + 4.5 * strike.far);
    (0.0..LATE).contains(&since)
        .then_some(if strike.far < 0.35 { ids::AMBIENT_THUNDER_CRACK } else { ids::AMBIENT_THUNDER_ROLL })
}

/// Play the weather that the first local view is in.
#[allow(clippy::too_many_arguments)]
pub fn hear_the_weather(
    skies: Res<RoomSkies>,
    dry: Res<DryViews>,
    views: Query<(Entity, &LocalViewId)>,
    outputs: GameplayOutputs,
    context: Option<Res<SfxEmissionContext>>,
    mut sfx: Option<SfxWriter>,
    mut loops: Option<SfxLoopWriter>,
    mut shake: Option<ResMut<CameraShakeState>>,
    shake_look: ambition_platformer2d_world::game_look::Look<CameraShakeTuning>,
    mut heard: Local<HeardWeather>,
) {
    let owner = context.as_deref().and_then(SfxEmissionContext::owner);
    if heard.owner != owner {
        *heard = HeardWeather { owner, ..default() };
    }
    let calm = skies.open.is_empty() && skies.indoors.is_empty();
    let place: Option<(LiveRoomInstance, &RoomSky, bool)> = (!calm).then(|| {
        let view = views.iter().min_by_key(|(_, id)| **id)?.0;
        let room = outputs.view_bounds().get(&view)?.0.room;
        let open = skies.open.get(&room).map(|sky| (room, sky, dry.0.contains(&view)));
        open.or_else(|| skies.indoors.get(&room).map(|sky| (room, sky, true)))
    }).flatten();

    let now = place.and_then(|(_, sky, covered)| bed(sky, covered, heard.bed));
    let dripping = place.is_some_and(|(_, sky, _)| sky.sky.wet > 0.15 && sky.sky.rain < 0.2);
    if let Some(loops) = loops.as_mut() {
        for (key, now, before) in [
            (RAIN, now, heard.bed),
            (EAVES, dripping.then_some(ids::AMBIENT_RAIN_EAVES_LOOP), heard.eaves.then_some(ids::AMBIENT_RAIN_EAVES_LOOP)),
        ] {
            match now {
                Some(id) => loops.hold(key, id, SfxEmitter::Global, CROSS_FADE),
                None if before.is_some() => loops.stop(key, CROSS_FADE),
                None => {}
            }
        }
    }
    (heard.bed, heard.eaves) = (now, dripping);

    let Some((room, sky, _)) = place else { return };
    let Some((strike, t)) = &sky.strike else { return };
    let Some(id) = thunder(strike, *t).filter(|_| heard.thunder != Some(strike.slot)) else { return };
    heard.thunder = Some(strike.slot);
    if let Some(sfx) = sfx.as_mut() {
        sfx.write(SfxMessage::Play { id, emitter: SfxEmitter::Global });
    }
    if let (Some(shake), true) = (shake.as_mut(), id == ids::AMBIENT_THUNDER_CRACK) {
        shake.kick_in(Some(room), 6.0 * (1.0 - strike.far), shake_look.of_room(room));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_time::weather::Sky;

    /// The bed of rain is that of the place, and does not go to and fro at the
    /// edge of a downpour.
    #[test]
    fn a_place_has_the_rain_that_falls_there() {
        let at = |rain| RoomSky { sky: Sky { rain, ..Sky::RAIN }, ..default() };
        assert_eq!(bed(&at(0.0), false, None), None);
        assert_eq!(bed(&at(0.5), false, None), Some(ids::AMBIENT_RAIN_STREET_LOOP));
        assert_eq!(bed(&at(0.9), false, None), Some(ids::AMBIENT_RAIN_DOWNPOUR_LOOP));
        assert_eq!(bed(&at(0.5), false, Some(ids::AMBIENT_RAIN_DOWNPOUR_LOOP)), Some(ids::AMBIENT_RAIN_DOWNPOUR_LOOP));
        assert_eq!(bed(&at(0.9), true, None), Some(ids::AMBIENT_RAIN_ROOF_LOOP));
    }

    #[test]
    fn only_the_staged_storm_has_thunder_before_the_rain() {
        use ambition_time::{weather::{Climates, WeatherChanges}, DayClock, DayCycle};
        let cycle = DayCycle {
            day_length_s: 1440.0, morning_at: 5.0, day_at: 10.0,
            evening_at: 17.0, night_at: 21.0, start_hour: 8.0,
        };
        let climates = Climates::default();
        let mut changes = WeatherChanges::default();
        for mode in ["drizzle_in", "storm_in", "storm_intro"] {
            changes.select("coast", mode, 0.0, Sky::default());
            let selected = format!("region.weather_coast.{mode}");
            let mut heard = false;
            let mut building = false;
            let target = Sky::named(mode).unwrap();
            let mut last = Sky::default();
            for tick in 0..600 {
                let clock = DayClock { day: 1, seconds: tick as f32 / 60.0 };
                let (sky, strike) = climates.sample("coast", &clock, &cycle, Some(&changes), [selected.as_str()]);
                last = sky;
                if sky.rain == 0.0 {
                    if let Some(bolt) = strike {
                        let age = (clock.seconds_in_all(&cycle) - bolt.at) as f32;
                        heard |= thunder(&bolt, age).is_some();
                    }
                } else if sky.rain < target.rain {
                    building = true;
                }
            }
            assert_eq!(last, target);
            assert!(building);
            assert_eq!(heard, mode == "storm_intro");
        }
    }

    /// The further the strike, the later its thunder, and all of it comes
    /// before the next strike can.
    #[test]
    fn thunder_comes_after_its_light() {
        let first = |far| (0..90).map(|tenth| tenth as f32 * 0.1).find(|t| thunder(&Strike { slot: 1, at: 0.0, far, side: 0.5 }, *t).is_some());
        assert!(first(0.0).unwrap() < 0.3);
        assert!(first(0.5).unwrap() > 2.0);
        assert!(first(0.95).unwrap() < 4.8);
        let kind = |far, t| thunder(&Strike { slot: 1, at: 0.0, far, side: 0.5 }, t);
        assert_eq!(kind(0.0, 0.3), Some(ids::AMBIENT_THUNDER_CRACK));
        assert_eq!(kind(0.9, 4.3), Some(ids::AMBIENT_THUNDER_ROLL));
        assert_eq!(kind(0.0, 3.0), None, "it is over");
    }
}
