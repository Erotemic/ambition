#![cfg(feature = "rl_sim")]
//! Hobford's grocer, tailor, merchant, miller and smith keep the days
//! `npc_lives.ron` gives them: each sets off for the place the hour names
//! (`grocer_day`, `tailor_day`, `import_day`, `miller_day`, `smith_day`,
//! `shepherd_day`). The other residents and hours are in
//! `dev_checks/hobfords_days.rs`.

use crate::common::{base, fixed_60hz_room_options};
use ambition_app::Platformer2dSimHarness;
use ambition_app::rl_sim::AmbitionSim as _;
use ambition_platformer2d::actors::body::journey::Journeys;
use ambition_platformer2d::lives::life::Life;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::platformer::sim_id::SimId;

/// What the resident `character` in `room` sets out to do when the day
/// begins at `hour`: its plan's steps, what it is doing, its facts, and the
/// place of its journey when the place is in another room.
fn plan_at(room: &str, character: &str, hour: f32) -> String {
    plan_with(fixed_60hz_room_options(room).with_start_hour(hour), room, character)
}

fn plan_with(options: ambition_app::rl_sim::Platformer2dSimHarnessOptions, room: &str, character: &str) -> String {
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the room boots");
    sim.step_n(base(), 10);
    let world = sim.world_mut();
    let mut cast = world.query::<(&SimId, &CharacterForm, &Life)>();
    let found = cast.iter(world).find(|(_, form, _)| form.id() == character)
        .map(|(id, _, life)| (id.clone(), format!("steps {:?} doing {:?} facts {:?}", life.steps, life.doing, life.facts)));
    // Gone from the room: its journey says where.
    let journeys = world.resource::<Journeys>();
    match found {
        Some((id, life)) => format!("{life} journey {:?}", journeys.records.get(&id).map(|journey| &journey.place)),
        None => format!("not in {room}; journeys {:?}",
                        journeys.records.values().map(|journey| (&journey.room, &journey.place)).collect::<Vec<_>>()),
    }
}

/// `character` in `room`, its day begun at `hour`, is on the window `window`
/// of its day: its plan names the window, or it set off for `place`.
pub(crate) fn keeps(room: &str, character: &str, hour: f32, window: &str, place: &str) {
    let plan = plan_at(room, character, hour);
    assert!(plan.contains(window) || plan.contains(place),
            "{character} at {hour}: neither `{window}` nor `{place}`: {plan}");
}

/// His stall has no roof: while it rains he is at the Drover's Rest.
#[test]
fn gherkin_goes_in_from_the_rain() {
    let under = |sky: &str| {
        let mut save = ambition_platformer2d::persistence::save_data::AmbitionGameSaveData::default();
        save.set_flag(format!("region.weather_hobford.{sky}"), true);
        plan_with(fixed_60hz_room_options("intro_hobford").with_start_hour(8.0).with_save(save), "intro_hobford", "npc_hobford_gherkin")
    };
    let inn = "journey Some(\"@inn_common_arrival\")";
    let (clear, rain) = (under("clear"), under("rain"));
    assert!(clear.contains("opened_stall") && !clear.contains(inn), "control: {clear}");
    assert!(rain.contains(inn), "he stays out: {rain}");
}

#[test]
fn temper_keeps_his_counter_and_spends_the_evening_at_the_inn() {
    keeps("hobford_gate_goods", "dwarf_smith", 12.0, "kept_the_counter", "@temper_trade_counter");
    keeps("hobford_gate_goods", "dwarf_smith", 19.0, "evening_at_the_inn", "@inn_common_arrival");
}

/// Their days bring two residents together, and Scout overhears them: at
/// Temper's counter at eleven, Tuppence comes to argue the order
/// (`hobford_the_new_model` in `overheard.ron`).
#[test]
fn scout_overhears_tuppence_and_temper_argue_the_order() {
    use ambition_app::AmbitionSim as _;
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("hobford_gate_goods").with_start_hour(10.9))
        .expect("the room boots");
    sim.step_n(base(), 10);
    sim.teleport_player((620.0, 352.0 - 24.0));
    let mut heard = Vec::new();
    for _ in 0..9000 {
        sim.step(base());
        let view = &sim.world().resource::<ambition_content::overheard::OverheardView>().0;
        if view.active && !view.body.is_empty() && heard.last() != Some(&view.speaker_character_id) {
            heard.push(view.speaker_character_id.clone());
        }
        if heard.len() >= 3 {
            break;
        }
    }
    assert!(heard.len() >= 3 && heard.iter().all(|who| who == "dwarf_smith" || who == "npc_valley_trader"),
            "Scout did not overhear Tuppence and Temper: {heard:?}");
}

/// `character` sets out from `from` in the evening and is asleep in a bed of
/// `home` when Scout calls there at night.
pub(crate) fn sleeps(from: &str, home: &str, character: &str) {
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    use ambition_platformer2d::time::DayClock;

    // The day starts in the evening. A clock set forward leaves a resident on
    // the road of an errand that the morning gave.
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(from).with_start_hour(22.1))
        .expect("the room boots");
    sim.step_n(base(), 30);
    crate::common::world::arrive_in(sim.app_mut(), home);
    let mut last = String::new();
    for _ in 0..7200 {
        sim.step(base());
        let world = sim.world_mut();
        let mut cast = world.query::<(&CharacterForm, &Life, Option<&PinnedRow>, &ambition_platformer2d::engine_core::BodyKinematics)>();
        if let Some((_, life, row, kin)) = cast.iter(world).find(|(form, ..)| form.id() == character) {
            if row.is_some_and(|row| row.rows == ["sleep"]) {
                assert!(life.claim.as_deref().is_some_and(|bed| bed.contains("bed")), "{character} sleeps in {:?}", life.claim);
                return;
            }
            last = format!("at {:?}, doing {:?}, claim {:?}, steps {:?}, row {:?}", kin.pos, life.doing, life.claim, life.steps, row.map(|row| &row.rows));
        }
    }
    let id = ambition_platformer2d::actors::body::journey::canonical_occurrence(sim.world_mut(), character);
    let world = sim.world();
    let whereabouts = id.as_ref().ok().and_then(|id| world.resource::<ambition_platformer2d::platformer::lifecycle::AuthoredOccurrences>().whereabouts(id).cloned());
    let journey = id.as_ref().ok().and_then(|id| world.resource::<Journeys>().records.get(id).cloned());
    panic!("{character} did not go to bed in {home}: {last}; placed {whereabouts:?}; journey {journey:?}; clock {:?}", world.resource::<DayClock>());
}

#[test]
fn kit_and_agnes_sleep_in_the_rented_home() {
    sleeps("intro_hobford", "hobford_rented_home", "npc_hobford_kit");
    sleeps("intro_hobford", "hobford_rented_home", "npc_hobford_agnes");
}
