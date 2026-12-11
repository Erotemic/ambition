//! Hylbert's Hotel, in the Math dimension's town
//! (`game/ambition_map_assets/ambition_content/generators/math_town/make_specs.py`).
//!
//! Jon (2026-10-30): "hylberts hotel is something we should build tonight".
//! The player walks by keys (`common::walk`) from Euclid Street through the
//! hotel's door into the lobby, east into the corridor of rooms, on east
//! through its far end (which comes back in at its near end: there is always
//! one more room), then west back to the lobby and out to the street.
//!
//! In the ballroom, Monty Carlo's game show (Jon, 2026-10-30: "finish the
//! monty hall game"): the player plays rounds by talking to him. The stage
//! shows each answer (`rhai/monty_show.rhai`): a door's panel goes up on a
//! goat or on A NEW CAR, which wakes, runs the host down and is fought on
//! the stage (Jon, 2026-11-30).

use ambition_platformer2d::engine_core as ae;
use bevy::prelude::KeyCode;

use crate::common::walk::{Keys, Press, Walker};
use crate::alices_reading_reaches_bob::{dialog_active, flag, npc, tap};
use crate::common::world::{a_session_in, clear_the_foes, go, go_to, live_room, talk};

const STREET: &str = "math_town_street";
const LOBBY: &str = "math_hotel_lobby";
const CORRIDOR: &str = "math_hotel_corridor";
const LIFT: &str = "math_hotel_lift";
const SPECTRAL_LANDING: &str = "math_hotel_spectral_landing";
const SPECTRAL_SERVICE: &str = "math_hotel_service_landing";
const REAPER_HALL: &str = "math_hotel_gram_reaper";
const REAPER: &str = "hylbert_hotel.gram_reaper";

fn protect_the_walker(app: &mut bevy::prelude::App) {
    use ambition_platformer2d::characters::actor::{BodyHealth, Invulnerability};
    let world = app.world_mut();
    let mut q = world.query_filtered::<&mut BodyHealth, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
    for mut health in q.iter_mut(world) {
        health.health.invulnerable.set(Invulnerability::SCRIPTED, true);
    }
}

#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn the_haunted_wing_is_walkable_and_its_service_lift_opens_from_the_far_end() {
    use ambition_platformer2d::characters::actor::CharacterForm;
    let mut app = a_session_in(CORRIDOR);
    protect_the_walker(&mut app);
    go(&mut app, SPECTRAL_LANDING, Some("math_hotel_corridor_spectral"));
    assert!(standing_walls(&mut app).contains("math_hotel_spectral_landing_lift_lock"));
    let mut cast = std::collections::BTreeSet::new();
    for room in [SPECTRAL_LANDING, "math_hotel_eigen_gallery", "math_hotel_spectral_gap", "math_hotel_shifted_suites", SPECTRAL_SERVICE] {
        if live_room(&mut app) != room {
            go(&mut app, room, None);
        }
        let world = app.world_mut();
        let mut q = world.query::<&CharacterForm>();
        cast.extend(q.iter(world).map(|worn| worn.id().to_owned()));
    }
    for enemy in ["eigenghost", "decomposing_specter", "spectral_perturbation", "shift_operator"] {
        assert!(cast.contains(enemy), "the dungeon did not build {enemy}");
    }
    go_to(&mut app, ae::Vec2::new(332.0, 552.0), "the service lift breaker");
    tap(&mut app, bevy::prelude::KeyCode::KeyF);
    for _ in 0..30 { app.update(); }
    go(&mut app, SPECTRAL_LANDING, Some("math_hotel_service_landing_lift"));
    assert!(!standing_walls(&mut app).contains("math_hotel_spectral_landing_lift_lock"));
    go(&mut app, SPECTRAL_SERVICE, Some("math_hotel_spectral_landing_service"));
    go(&mut app, REAPER_HALL, Some("math_hotel_service_landing_east"));
    assert!(standing_walls(&mut app).contains("hylbert_reaper_treasury_seal"));
}

#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn the_haunted_guests_can_hurt_a_body_in_the_gallery() {
    use ambition_platformer2d::characters::actor::BodyHealth;
    let mut app = a_session_in("math_hotel_eigen_gallery");
    let hp = |app: &mut bevy::prelude::App| {
        let world = app.world_mut();
        world.query_filtered::<&BodyHealth, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>()
            .single(world).expect("the player has health").health.current
    };
    let before = hp(&mut app);
    for _ in 0..600 {
        if hp(&mut app) < before { return; }
        Keys::new(&mut app).step(Press { axis: 1.0, ..Press::default() });
    }
    panic!("the haunted guests never hurt the body beside them");
}

#[test]
#[ignore = "dev check: Gram Reaper live guard, node destruction, and reconstitution"]
fn a_complete_live_basis_is_required_for_the_gram_reapers_guard() {
    use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter};
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    use bevy::prelude::{App, Entity};

    fn sample(app: &mut App) -> (bool, Vec<(Entity, ae::Vec2, String)>) {
        let world = app.world_mut();
        let mut bosses = world.query::<(&BossConfig, &BossEncounter)>();
        let guarded = bosses.iter(world).any(|(c, s)| c.id == REAPER && s.guarded);
        let mut nodes = world.query::<(Entity, &FeatureId, &BodyHealth, &ae::BodyKinematics)>();
        let live = nodes.iter(world).filter_map(|(entity, id, hp, body)| {
            (id.0.starts_with(&format!("reaper_basis:{REAPER}:")) && hp.alive())
                .then(|| (entity, body.pos, id.0.clone()))
        }).collect();
        (guarded, live)
    }
    fn hit(app: &mut App, body: Entity, at: ae::Vec2, damage: i32) {
        app.world_mut().write_message(HitEvent { status: None, origin: None,
            properties: Default::default(), contact: None, pieces: Vec::new(),
            volume: ae::Aabb::new(at, ae::Vec2::splat(21.0)).into(),
            damage, source: HitSource::Melee, attacker: None, room: None,
            target: HitTarget::Body(body), mode: HitMode::Knockback, knockback: None,
            ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
        });
    }
    let mut app = a_session_in(REAPER_HALL);
    protect_the_walker(&mut app);
    go_to(&mut app, ae::Vec2::new(680.0, 672.0), "the Reaper's reach");
    let mut first = Vec::new();
    let mut formed = None;
    for _ in 0..600 {
        let (guarded, nodes) = sample(&mut app);
        let world = app.world_mut();
        let mut bosses = world.query::<(Entity, &BossConfig, &BodyHealth, &ae::BodyKinematics)>();
        let boss = bosses.iter(world).find_map(|(entity, config, hp, kin)| {
            (config.id == REAPER && !hp.health.invulnerable.any()).then_some((entity, kin.pos, hp.current()))
        });
        if guarded && boss.is_some() {
            assert_eq!(nodes.len(), 3, "guard must have three observed living bodies");
            formed = boss;
            first = nodes;
            break;
        }
        app.update();
    }
    assert_eq!(first.len(), 3, "basis never formed");
    let (boss, at, hp) = formed.expect("the protected boss has no phase immunity");
    for (node, _, _) in &first {
        assert_eq!(app.world().get::<InRoomInstance>(*node), app.world().get::<InRoomInstance>(boss));
    }
    hit(&mut app, boss, at, 1);
    app.update();
    assert_eq!(app.world().get::<BodyHealth>(boss).unwrap().current(), hp);
    for (node, at, _) in first.iter().take(2) {
        hit(&mut app, *node, *at, 99);
    }
    let mut opened = false;
    for _ in 0..60 {
        app.update();
        let (guarded, nodes) = sample(&mut app);
        if !guarded && nodes.is_empty() { opened = true; break; }
    }
    assert!(opened, "destroying a node did not collapse the entire basis");
    let at = app.world().get::<ae::BodyKinematics>(boss).unwrap().pos;
    hit(&mut app, boss, at, 1);
    app.update();
    assert!(app.world().get::<BodyHealth>(boss).unwrap().current() < hp);
    // Allow command propagation but insist that protection cannot be
    // restored as soon as the old 0.88 s recovery clip would have ended.
    for _ in 0..60 {
        app.update();
        assert!(!sample(&mut app).0, "guard returned before the punish interval");
    }
    let mut restored = false;
    for _ in 0..600 {
        app.update();
        let (guarded, nodes) = sample(&mut app);
        if guarded {
            assert_eq!(nodes.len(), 3);
            assert!(nodes.iter().all(|(_, _, id)| first.iter().all(|(_, _, old)| id != old)),
                "reconstitution reused a destroyed generation");
            restored = true;
            break;
        }
    }
    assert!(restored, "replacement basis did not become protected");

    go(&mut app, SPECTRAL_SERVICE, None);
    go(&mut app, REAPER_HALL, Some("math_hotel_service_landing_east"));
    go_to(&mut app, ae::Vec2::new(680.0, 672.0), "the Reaper's reach");
    for _ in 0..600 {
        let (guarded, nodes) = sample(&mut app);
        if guarded && nodes.len() == 3 {
            return;
        }
        assert!(nodes.len() <= 3, "another basis survived re-entry");
        app.update();
    }
    panic!("the Reaper did not restore a complete basis after re-entry");
}

#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn defeating_the_gram_reaper_opens_the_treasury_and_keeps_it_open() {
    use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter};
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    use ambition_platformer2d::persistence::{save::AmbitionGameSave, save_data::PersistedEncounterState};
    let mut app = a_session_in(REAPER_HALL);
    protect_the_walker(&mut app);
    assert!(standing_walls(&mut app).contains("hylbert_reaper_treasury_seal"));
    go_to(&mut app, ae::Vec2::new(680.0, 672.0), "the Reaper's reach");
    let mut struck = false;
    for _ in 0..600 {
        let target = {
            let world = app.world_mut();
            let mut q = world.query::<(bevy::prelude::Entity, &BossConfig, &BossEncounter, &ae::BodyKinematics)>();
            q.iter(world).find_map(|(entity, config, status, body)| {
                (config.id == REAPER && !status.guarded && status.encounter.as_ref().is_some_and(|phase| !phase.boss_invulnerable()))
                    .then_some((entity, body.pos))
            })
        };
        if let Some((reaper, at)) = target {
            app.world_mut().write_message(HitEvent { status: None,
                origin: None,
                properties: Default::default(),
                contact: None,
                pieces: Vec::new(), volume: ae::Aabb::new(at, ae::Vec2::splat(200.0)).into(),
                damage: 9999, source: HitSource::Melee, attacker: None, room: None,
                target: HitTarget::Body(reaper), mode: HitMode::Knockback, knockback: None,
                ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
            });
            struck = true;
            app.update();
            break;
        }
        app.update();
    }
    assert!(struck, "the authored Reaper never entered a vulnerable phase");
    for _ in 0..600 {
        app.update();
        if matches!(app.world().resource::<AmbitionGameSave>().data().boss(REAPER), PersistedEncounterState::Cleared) { break; }
    }
    assert!(matches!(app.world().resource::<AmbitionGameSave>().data().boss(REAPER), PersistedEncounterState::Cleared));
    for _ in 0..30 { app.update(); }
    assert!(!standing_walls(&mut app).contains("hylbert_reaper_treasury_seal"));
    go(&mut app, "math_hotel_spectral_treasury", Some("math_hotel_gram_reaper_east"));
    go(&mut app, REAPER_HALL, Some("math_hotel_spectral_treasury_west"));
    assert!(!standing_walls(&mut app).contains("hylbert_reaper_treasury_seal"));
}

#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn the_corridor_of_hylberts_hotel_always_has_one_more_room() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, STREET, Some("math_hotel_lobby_door"));
    go(&mut app, LOBBY, Some("math_hotel_lobby_street"));
    go(&mut app, CORRIDOR, Some("math_hotel_lobby_east"));
    // On east through its far end, twice: each time it comes back in at its
    // near end, and it is still the corridor.
    for lap in 0..2 {
        go_to(&mut app, ae::Vec2::new(1540.0, 360.0), "the corridor's far end");
        let mut came_back_in = false;
        {
            let mut keys = Keys::new(&mut app);
            for _ in 0..240 {
                keys.step(Press { axis: 1.0, ..Press::default() });
                let world = keys.world_mut();
                let body = world
                    .query_filtered::<bevy::prelude::Entity, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
                    .single(world)
                    .expect("one primary player");
                if world.get::<ae::BodyKinematics>(body).is_some_and(|kin| kin.pos.x < 400.0) {
                    came_back_in = true;
                    break;
                }
            }
        }
        assert!(came_back_in, "lap {lap}: walking east out of the corridor did not bring the player back in at its west end");
        assert_eq!(live_room(&mut app), CORRIDOR, "lap {lap}: the far end led out of the corridor");
    }
    go(&mut app, LOBBY, Some("math_hotel_corridor_west"));
}

/// The lift only goes up: its car carries the rider out of the top of the
/// shaft, the top comes back in at the bottom, and the car is waiting there.
#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn hylberts_lift_only_goes_up() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, LIFT, Some("math_hotel_lobby_lift"));
    go(&mut app, LOBBY, Some("math_hotel_lift_door"));
    go(&mut app, LIFT, Some("math_hotel_lobby_lift"));
    // Onto the car (its top 68 over the bottom of the 1600-tall shaft).
    {
        use ambition_platformer2d::platformer::markers::PrimaryPlayer;
        use bevy::prelude::With;
        let half = {
            let mut query = app.world_mut().query_filtered::<&ae::BodyKinematics, With<PrimaryPlayer>>();
            query.iter(app.world()).next().expect("a primary player").size().y * 0.5
        };
        let mut query = app.world_mut().query_filtered::<(ae::BodyClusterQueryData, &mut ambition_platformer2d::actor::MotionModel), With<PrimaryPlayer>>();
        let world = app.world_mut();
        let (mut cluster_item, mut motion_model) = query.iter_mut(world).next().expect("a primary player");
        let mut clusters = cluster_item.as_clusters_mut();
        ae::movement::transit_body(&mut motion_model, &mut clusters, ae::Vec2::new(384.0, 1600.0 - 68.0 - half - 1.0), ae::movement::TransitVelocity::Zero);
    }
    // Rising, then low again (it came round), twice.
    let mut laps = 0;
    let mut was_high = false;
    for _ in 0..60 * 40 {
        app.update();
        assert_eq!(live_room(&mut app), LIFT, "the lift let the rider out");
        let world = app.world_mut();
        let y = world
            .query_filtered::<&ae::BodyKinematics, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
            .single(world)
            .expect("one primary player")
            .pos
            .y;
        if y < 400.0 {
            was_high = true;
        } else if was_high && y > 1300.0 {
            laps += 1;
            was_high = false;
            if laps == 2 {
                break;
            }
        }
    }
    assert_eq!(laps, 2, "the rider did not come round the shaft twice");
}

/// The corridor's guests talk: the barber, Furrier and Python Goras, each at
/// a door (`math.yarn`'s `hotel_*`).
#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn the_guests_of_hylberts_hotel_talk() {
    let mut app = a_session_in(CORRIDOR);
    talk(&mut app, "npc_paradox_barber", "Do you shave the guests?");
    talk(&mut app, "npc_joseph_furrier", "Which room are you in?");
    talk(&mut app, "npc_python_goras", "What's wrong with beans?");
}

// ---- The ballroom's game show (`math.yarn` `hotel_monty_carlo`) ----------

const BALLROOM: &str = "math_hotel_ballroom";
const MONTY: &str = "npc_math_monty";
const PRIZE_CASE: &str = "math_hotel_prize_case";

/// The gate walls that stand in the live room, by id.
fn standing_walls(app: &mut bevy::prelude::App) -> std::collections::BTreeSet<String> {
    ambition_platformer2d::platformer::lifecycle::sole_live_room_component::<ambition_platformer2d::world::FeatureEcsWorldOverlay>(app.world())
        .expect("the live room has a collision overlay")
        .gate_solids
        .iter()
        .filter_map(|solid| solid.name.strip_prefix("gated_lock:").map(str::to_owned))
        .collect()
}

/// What stands behind the open doors: the goat and the parked car are actors
/// placed `present_when` the round's flag, so this names the ones built.
fn the_prizes_here(app: &mut bevy::prelude::App) -> std::collections::BTreeSet<String> {
    let world = app.world_mut();
    world
        .query::<&ambition_platformer2d::characters::actor::CharacterForm>()
        .iter(world)
        .map(|worn| worn.0.to_string())
        .filter(|id| id == "npc_math_goat" || id == "npc_math_car")
        .collect()
}

/// The behaviour ids of the bosses in the session.
fn the_bosses_here(app: &mut bevy::prelude::App) -> Vec<String> {
    let world = app.world_mut();
    world
        .query::<&ambition_platformer2d::boss_encounter::BossConfig>()
        .iter(world)
        .map(|config| config.behavior.id.clone())
        .collect()
}

/// The one door of 1, 2 and 3 whose flag `pattern` (`{}` the door) is set.
fn the_door_flagged(app: &bevy::prelude::App, pattern: &str) -> u8 {
    let doors: Vec<u8> = (1..=3).filter(|n| flag(app, &pattern.replace("{}", &n.to_string()))).collect();
    assert_eq!(doors.len(), 1, "exactly one door has `{pattern}`; these do: {doors:?}");
    doors[0]
}

/// Press through the lines until the talk offers choices; answers them.
fn the_choices(app: &mut bevy::prelude::App) -> Vec<String> {
    for _ in 0..40 {
        let offered: Vec<String> = app
            .world()
            .resource::<ambition_platformer2d::dialog::DialogState>()
            .options()
            .iter()
            .map(|choice| choice.label.clone())
            .collect();
        if !offered.is_empty() {
            return offered;
        }
        tap(app, KeyCode::Space);
    }
    panic!("the talk offered no choices");
}

/// Take the choice `label` with the arrow keys and Confirm (Space; Enter is Start).
fn choose(app: &mut bevy::prelude::App, label: &str) {
    let offered = the_choices(app);
    let wanted = offered
        .iter()
        .position(|offered| offered == label)
        .unwrap_or_else(|| panic!("the talk does not offer `{label}`; it offers {offered:?}"));
    let selected = |app: &bevy::prelude::App| app.world().resource::<ambition_platformer2d::dialog::DialogState>().selected_option();
    for _ in 0..offered.len() {
        if selected(app) == wanted {
            break;
        }
        tap(app, KeyCode::ArrowDown);
    }
    assert_eq!(selected(app), wanted, "the arrow keys did not reach `{label}`");
    tap(app, KeyCode::Space);
    for _ in 0..4 {
        app.update();
    }
}

/// One round of the show, as it came out.
#[derive(Debug)]
struct Round {
    pick: u8,
    /// The door Monty opened before the player chose to stay or switch.
    goat: u8,
    car: u8,
    switched: bool,
    won: bool,
}

/// Run frames until `done` holds; at most `frames`.
fn until(app: &mut bevy::prelude::App, frames: u32, what: &str, done: impl Fn(&mut bevy::prelude::App) -> bool) {
    for _ in 0..frames {
        if done(app) {
            return;
        }
        app.update();
    }
    assert!(done(app), "{what} (after {frames} frames)");
}

/// Press through the talk until it closes.
fn press_through(app: &mut bevy::prelude::App) {
    for _ in 0..40 {
        if !dialog_active(app) {
            break;
        }
        tap(app, KeyCode::Space);
    }
    assert!(!dialog_active(app), "the talk did not end");
}

fn host_here(app: &mut bevy::prelude::App) -> bool {
    let world = app.world_mut();
    world
        .query::<&ambition_platformer2d::characters::actor::CharacterForm>()
        .iter(world)
        .any(|worn| worn.0.to_string() == MONTY)
}

/// Walk to Monty, play a round: pick door `pick`, then switch or stay. Each
/// answer is staged (`monty_show.rhai`) between the talks: the host's goat
/// door goes up, then he asks; the final door goes up, then a lost round
/// ends with his talk, and a won one with the car, awake, running him down.
fn play(app: &mut bevy::prelude::App, pick: u8, switch: bool) -> Round {
    let at = {
        let body = npc(app, MONTY);
        app.world().get::<ae::BodyKinematics>(body).expect("Monty stands on the stage").pos
    };
    go_to(app, at, MONTY);
    tap(app, KeyCode::KeyF);
    for _ in 0..30 {
        if dialog_active(app) {
            break;
        }
        app.update();
    }
    assert!(dialog_active(app), "Interact beside Monty did not open his talk");
    choose(app, "Let's play!");
    press_through(app);
    // The stage fades out, makes itself ready, fades in, and he deals.
    until(app, 60 * 10, "the stage was made ready and the host dealt", |app| dialog_active(app));
    assert!(
        (1..=3).all(|n| !flag(app, &format!("monty_open_{n}"))) && !flag(app, "monty_won"),
        "a new show starts with every door down and the case locked"
    );
    choose(app, &format!("Door number {pick}."));
    press_through(app);
    // The stage opens a goat door; then he asks.
    until(app, 60 * 20, "the host's door went up and he asked again", |app| dialog_active(app));
    let offered = the_choices(app);
    let goat = the_door_flagged(app, "monty_open_{}");
    assert!(flag(app, &format!("monty_goat_{goat}")), "door {goat} was opened on a goat");
    let other = 6 - pick - goat;
    assert_eq!(
        offered[..2],
        [format!("Switch to door number {other}."), format!("Stay with door number {pick}.")],
        "Monty offers the other shut door, or the pick"
    );
    choose(app, &offered[if switch { 0 } else { 1 }]);
    press_through(app);
    // The final door goes up: A NEW CAR (it wakes), or a goat, the car's
    // door, and his last word.
    until(app, 60 * 30, "the final door went up", |app| flag(app, "monty_car_go") || dialog_active(app));
    let won = flag(app, "monty_won");
    if won {
        until(app, 60 * 8, "the car ran the host down", |app| !host_here(app));
    } else {
        press_through(app);
    }
    for _ in 0..30 {
        app.update();
    }
    let open = (1..=3).filter(|n| flag(app, &format!("monty_open_{n}"))).count();
    assert_eq!(open, if won { 2 } else { 3 }, "a lost show opens every door; a won one the host's and the car's");
    // A won car is the prize (`monty_prize_N`), awake; a lost one is parked
    // (`monty_car_N`).
    let car = the_door_flagged(app, if won { "monty_prize_{}" } else { "monty_car_{}" });
    assert!((1..=3).all(|n| !flag(app, &format!("monty_car_{n}")) || !won), "a won car is not also parked");
    assert_eq!(
        (1..=3).filter(|n| flag(app, &format!("monty_goat_{n}"))).count(),
        if won { 1 } else { 2 },
        "a goat behind each open door but the car's"
    );
    Round { pick, goat, car, switched: switch, won }
}

/// After a won show the car is fought on the stage, and the host is gone.
/// Take the car away, call the fight over, and come back in: the host is on
/// stage again, for the next show.
fn the_show_goes_on(app: &mut bevy::prelude::App) {
    clear_the_foes(app);
    app.world_mut()
        .resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut()
        .set_flag("monty_car_go", false);
    go(app, LOBBY, Some("math_hotel_ballroom_door"));
    go(app, BALLROOM, Some("math_hotel_lobby_ballroom"));
    assert!(host_here(app), "the host is on stage again");
}

/// ⭐ THE SHOW IS HONEST. Each round Monty opens a door that is neither the
/// pick nor the car, and so switching wins exactly when the first pick was
/// wrong (2 times in 3) and staying exactly when it was right. The car is
/// not always behind one door, and the prize case is open only after a win.
#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn monty_opens_a_goat_and_switching_wins_when_the_first_pick_was_wrong() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, BALLROOM, Some("math_hotel_lobby_ballroom"));
    assert!(standing_walls(&mut app).contains(PRIZE_CASE), "the prize case is shut before a show");
    let mut cars = std::collections::BTreeSet::new();
    for (pick, switch) in [(1, true), (2, false), (3, true), (1, false), (2, true), (3, false)] {
        let round = play(&mut app, pick, switch);
        assert_ne!(round.goat, round.pick, "{round:?}: Monty opened the door that was picked");
        assert_ne!(round.goat, round.car, "{round:?}: Monty opened the car's door");
        assert_eq!(round.won, round.switched != (round.pick == round.car), "{round:?}: the round broke the law of the show");
        assert_eq!(
            !standing_walls(&mut app).contains(PRIZE_CASE),
            round.won,
            "{round:?}: the prize case is open exactly after a win"
        );
        cars.insert(round.car);
        if round.won {
            the_show_goes_on(&mut app);
        }
    }
    assert_eq!(cars.len(), 3, "in six shows the car was behind only {cars:?}");
}

/// Before a show the stage is shut: no goat, no car. A won show ends on
/// the car, awake on the stage (the boss A NEW CAR!, not the parked prize),
/// a goat behind the host's door, and the prize case open: its chest gives
/// its money.
#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn a_winner_finds_the_car_and_takes_the_prize() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, BALLROOM, Some("math_hotel_lobby_ballroom"));
    let prizes = the_prizes_here(&mut app);
    let bosses = the_bosses_here(&mut app);
    assert!(prizes.is_empty() && bosses.is_empty(), "before a show nothing stands behind the doors: {prizes:?}, {bosses:?}");

    // Switch until a round is won (2 times in 3; the shows go round in thirds).
    let round = (0..4)
        .map(|_| play(&mut app, 1, true))
        .find(|round| round.won)
        .expect("switching won no show in four");
    let bosses = the_bosses_here(&mut app);
    let prizes = the_prizes_here(&mut app);
    assert!(
        bosses == ["new_car".to_string()] && prizes == ["npc_math_goat".to_string()].into(),
        "after a win, the car behind door {} and a goat behind door {}: {bosses:?}, {prizes:?}",
        round.car,
        round.goat
    );

    // The prize: the chest in the open case.
    clear_the_foes(&mut app);
    let balance = |app: &mut bevy::prelude::App| {
        let world = app.world_mut();
        world
            .query_filtered::<&ambition_platformer2d::characters::actor::BodyWallet, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
            .single(world)
            .map_or(0, |wallet| wallet.balance)
    };
    let before = balance(&mut app);
    go_to(&mut app, ae::Vec2::new(198.0, 713.0), "the prize case");
    tap(&mut app, KeyCode::KeyF);
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(balance(&mut app) - before, 200, "the chest in the prize case gave its money");
}
