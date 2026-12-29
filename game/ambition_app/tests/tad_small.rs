//! The Shadow Clan can get to the cutout without alerting the watch.

use crate::alices_reading_reaches_bob::{converse, flag, npc, tap};
use crate::common::walk::{fight, the_base_kit, Keys};
use crate::common::world::{a_session_in, go, go_to, quest_completed, stand_primary_at};
use ambition_platformer2d::{engine_core::Vec2, world::rooms::{DoorLockPhases, ShutterPhase}};
use bevy::prelude::{App, KeyCode};

fn advance_to(app: &mut App, event: &str) {
    for _ in 0..100 {
        if flag(app, event) { return; }
        tap(app, KeyCode::Space);
        for _ in 0..6 { app.update(); }
    }
    panic!("did not reach {event}");
}

fn join() -> App {
    let mut app = a_session_in("tad_crag");
    the_base_kit(&mut Keys::new(&mut app));
    converse(&mut app, "npc_ninja_shadow_oni_leader", &["Count me in."]);
    assert!(flag(&app, "tad_joined"));
    app
}

fn infiltrate() -> App {
    let mut app = join();
    go_to(&mut app, Vec2::new(1100.0, 588.0), "the moustache");
    go_to(&mut app, Vec2::new(1040.0, 348.0), "the roof");
    go(&mut app, "tad_laboratory", Some("crag_vent"));
    advance_to(&mut app, "tad_inside");
    assert!(!flag(&app, "tad_break_in_seen"));
    go_to(&mut app, Vec2::new(1632.0, 424.0), "the cutout");
    tap(&mut app, KeyCode::KeyF);
    advance_to(&mut app, "tad_break_in_seen");
    assert!(!flag(&app, "tad_alarm"));
    app
}

fn check_exits(app: &App, phase: ShutterPhase) {
    let locks = app.world().resource::<DoorLockPhases>();
    for zone in ["hangar_high", "hangar_low", "hangar_chute"] {
        assert_eq!(locks.phase(zone), phase, "{zone}");
    }
}

#[test]
fn the_watch_hears_scout_on_the_floor() {
    use ambition_platformer2d::combat::components::ActorDisposition;
    use ambition_platformer2d::persistence::save::AmbitionGameSave;

    let mut app = join();
    go(&mut app, "tad_laboratory", Some("crag_front_door"));
    advance_to(&mut app, "tad_inside");
    stand_primary_at(&mut app, Vec2::new(1160.0, 744.0));
    advance_to(&mut app, "tad_alarm");
    assert!(flag(&app, "tad_watch_busy"));
    fight(&mut Keys::new(&mut app),
        |world, entity| world.get::<ActorDisposition>(entity).is_some_and(|foe| foe.is_hostile()),
        |world| !world.resource::<AmbitionGameSave>().data().flag("tad_watch_busy"),
        Vec2::new(1300.0, 744.0), 1200).expect("Scout can silence the watch");
    assert!(!flag(&app, "tad_break_in_seen"));
}

#[test]
fn roo_can_cut_the_burner_instead_of_pinning_the_foot() {
    let mut app = infiltrate();
    converse(&mut app, "npc_pirate_admiral", &["Pull the fuse."]);
    go(&mut app, "tad_hangar", Some("lab_low"));
    advance_to(&mut app, "tad_fight_started");
    assert!(flag(&app, "tad_heart_disconnected"));
    assert!(!flag(&app, "tad_stomp_disconnected"));
    assert!(!quest_completed(&app, "tad_break_in"));
}

#[test]
fn the_docked_remote_brings_down_the_flying_robot() {
    use ambition_platformer2d::{characters::actor::BodyHealth, engine_core::BodyKinematics};
    use ambition_platformer2d::characters::brain::BossAttackState;
    use crate::common::world::{break_the_wall, wall_broken};
    use crate::neighbor_prefetch_prepares_rooms::alice;

    let mut app = infiltrate();
    let scout = alice(&mut app);
    app.world_mut().get_mut::<BodyHealth>(scout).unwrap().health.max = 100;
    app.world_mut().get_mut::<BodyHealth>(scout).unwrap().health.current = 100;
    converse(&mut app, "npc_ninja_shadow_oni_leader", &["Slide the pin through the catch."]);
    go(&mut app, "tad_hangar", Some("lab_high"));
    advance_to(&mut app, "tad_fight_started");
    for _ in 0..140 { app.update(); }
    check_exits(&app, ShutterPhase::Shut);
    let robot = npc(&mut app, "npc_tad_large");
    let pin = app.world().get::<ambition_platformer2d::sprite_sheet::character::PinnedRow>(robot);
    assert!(!pin.is_some_and(|pin| pin.rows.iter().any(|row| row == "dormant")));
    let height = |app: &bevy::prelude::App| app.world().get::<BodyKinematics>(robot).unwrap().pos.y;
    let floor = height(&app);
    assert_eq!(wall_broken(&mut app, "tad_remote"), None);
    let allies = ["npc_pirate_admiral", "npc_ninja_shadow_oni_leader"].map(|id| npc(&mut app, id));
    let mut fought = [false; 2];
    let mut attacks = Vec::new();
    for _ in 0..450 {
        app.update();
        for (i, ally) in allies.iter().enumerate() {
            fought[i] |= app.world().get::<ambition_platformer2d::combat::moveset::MovePlayback>(*ally).is_some()
                || app.world().get::<ambition_platformer2d::engine_core::BodyDodgeState>(*ally).is_some_and(|d| d.cooldown > 0.0);
        }
        let attack = app.world().get::<BossAttackState>(robot).unwrap();
        if let Some(profile) = &attack.active_profile {
            let key = profile.move_id();
            if attacks.last() != Some(&key) {
                attacks.push(key);
            }
        }
    }
    assert!(fought.into_iter().all(|active| active), "Roo and Zorlack must both act: {fought:?}");
    assert!(attacks.starts_with(&["side_sweep".to_owned(), "full_body_pulse".to_owned()]), "{attacks:?}");
    assert!(!attacks.iter().any(|key| key == "floor_slam"));
    fight(&mut Keys::new(&mut app), |_, entity| entity == robot,
        |world| world.get::<BodyHealth>(robot).unwrap().health.ratio() <= 0.60,
        Vec2::new(880.0, 970.0), 1500).expect("Scout can force takeoff");
    for _ in 0..100 {
        tap(&mut app, KeyCode::Space);
        for _ in 0..6 { app.update(); }
        if flag(&app, "tad_remote_docked") && height(&app) < floor - 100.0 { break; }
    }
    assert!(flag(&app, "tad_remote_docked"));
    assert!(height(&app) < floor - 100.0, "ground {floor}, air {}", height(&app));
    break_the_wall(&mut app, "tad_remote", Vec2::new(1380.0, 680.0), 1.0);
    for _ in 0..60 {
        tap(&mut app, KeyCode::Space);
        for _ in 0..6 { app.update(); }
        if flag(&app, "tad_fight_over") { break; }
    }
    assert!(flag(&app, "tad_remote_broken"));
    assert!(flag(&app, "tad_fight_over"));
    app.update();
    assert!(quest_completed(&app, "tad_break_in"));
    for _ in 0..90 { app.update(); }
    check_exits(&app, ShutterPhase::Open);
}
