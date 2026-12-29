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
        assert!(quest_completed(&app, "tad_break_in"));
        assert_eq!(moves, expected, "{exit}");
    }
}
