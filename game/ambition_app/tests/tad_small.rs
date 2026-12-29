//! Each control in the laboratory disables one move in the hangar.

use crate::alices_reading_reaches_bob::{converse, flag, npc, tap};
use crate::common::world::{a_session_in, go, quest_completed};
use ambition_platformer2d::actors::body::direction::Posed;
use bevy::prelude::KeyCode;

#[test]
fn each_route_disables_its_own_move() {
    for (speaker, choice, exit, expected) in [
        ("npc_pirate_admiral", "Pull the fuse.", "lab_low", ["boot", "stomp", "stunned"]),
        ("npc_ninja_shadow_oni_leader", "Slide the pin through the catch.", "lab_high", ["boot", "stunned", "heart"]),
    ] {
        let mut app = a_session_in("tad_laboratory");
        converse(&mut app, speaker, &[choice]);
        go(&mut app, "tad_hangar", Some(exit));
        let robot = npc(&mut app, "npc_tad_large");
        let mut moves = Vec::new();
        for _ in 0..80 {
            tap(&mut app, KeyCode::Space);
            for _ in 0..6 {
                app.update();
            }
            if let Some(pose) = app.world().get::<Posed>(robot) {
                let row = pose.row.as_str();
                if matches!(row, "boot" | "stomp" | "heart" | "stunned") && moves.last().map(String::as_str) != Some(row) {
                    moves.push(row.to_owned());
                }
            }
            if flag(&app, "tad_demonstration_seen") {
                break;
            }
        }
        assert!(flag(&app, "tad_demonstration_seen"), "{moves:?}");
        app.update();
        assert!(!quest_completed(&app, "tad_break_in"));
        assert_eq!(moves, expected, "{exit}");
    }
}

#[test]
fn the_docked_remote_brings_down_the_flying_robot() {
    use ambition_platformer2d::{characters::actor::BodyHealth, engine_core::{BodyKinematics, Vec2}};
    use ambition_platformer2d::characters::brain::BossAttackState;
    use crate::common::world::{break_the_wall, wall_broken};
    use crate::common::walk::{fight, Keys};
    use crate::neighbor_prefetch_prepares_rooms::alice;

    let mut app = a_session_in("tad_laboratory");
    let scout = alice(&mut app);
    app.world_mut().get_mut::<BodyHealth>(scout).unwrap().health.max = 100;
    app.world_mut().get_mut::<BodyHealth>(scout).unwrap().health.current = 100;
    converse(&mut app, "npc_ninja_shadow_oni_leader", &["Slide the pin through the catch."]);
    go(&mut app, "tad_hangar", Some("lab_high"));
    converse(&mut app, "npc_pirate_tad_small", &["Go on. Press it again. (Fight Tad Large)"]);
    for _ in 0..140 { app.update(); }
    assert!(flag(&app, "tad_fight_started"));
    let robot = npc(&mut app, "npc_tad_large");
    let height = |app: &bevy::prelude::App| app.world().get::<BodyKinematics>(robot).unwrap().pos.y;
    let floor = height(&app);
    assert_eq!(wall_broken(&mut app, "tad_remote"), None);
    let mut attacks = Vec::new();
    for _ in 0..450 {
        app.update();
        let attack = app.world().get::<BossAttackState>(robot).unwrap();
        if let Some(profile) = &attack.active_profile {
            let key = profile.move_id();
            if attacks.last() != Some(&key) {
                attacks.push(key);
            }
        }
    }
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
}
