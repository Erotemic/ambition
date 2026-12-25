//! Dev checks of `crate::a_transform_choice_changes_the_look_of_the_one_body`: run when you change the transform offers of the frontier or of Hinter's hall conversation.

#![allow(unused_imports)]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::characters::actor::{RecharacterizeBody, CharacterForm};
use bevy::prelude::{Entity, Name};
use crate::a_transform_choice_changes_the_look_of_the_one_body::*;

#[test]
#[ignore = "dev check: change the transform offers of the frontier or of Hinter's hall conversation"]
fn the_bull_and_train_robber_offer_their_forms_in_the_frontier() {
    use crate::alices_reading_reaches_bob::{dialog_active, npc};
    use ambition_platformer2d::combat::transform_beat::TransformBeat;

    for (room, character, other_form, open, close) in [
        ("frontier_livery", "mechanical_bull", "mechanical_bull_minotaur", "Show me the minotaur.", "Show me the bull."),
        ("frontier_sprocket_row", "train_robber", "train_robber_robot", "Show me the robot.", "Show me the locomotive."),
    ] {
        let mut app = app_in_room(room);
        let body = npc(&mut app, character);
        for (choice, form) in [(open, other_form), (close, character)] {
            choose_form_in_conversation(&mut app, body, choice);
            let worn = app.world().get::<CharacterForm>(body).expect("the body stays").id();
            assert_eq!(worn, form);
            assert!(app.world().get::<TransformBeat>(body).is_some());
            assert!(!dialog_active(&app), "the conversation stays open after {choice}");
        }
    }
}


/// The host witness: the shipped presentation app in the Hall, and real key
/// presses. Interact opens his conversation, the arrow keys go to the choice
/// "Put the armor on.", and Enter takes it.
///
/// The two tests above write the `WearRequested` themselves. This one proves
/// the road to it: the choice in `hall.yarn`, its `<<transform>>` command, and
/// the request (REVIEW-1013 item 2).
#[test]
#[ignore = "dev check: change the transform offers of the frontier or of Hinter's hall conversation"]
fn the_armor_choice_of_his_hall_conversation_puts_the_armor_on_him() {
    use crate::alices_reading_reaches_bob::npc;
    use ambition_platformer2d::combat::transform_beat::TransformBeat;

    let mut app = app_in_room(&crate::common::hall_room_for("npc_jeff_hinter"));
    let hinter = npc(&mut app, "npc_jeff_hinter");
    choose_form_in_conversation(&mut app, hinter, "Put the armor on.");

    let worn = app.world().get::<CharacterForm>(hinter).expect("the body stays").id();
    assert_eq!(worn, "npc_jeff_hinter_armored");
    assert!(app.world().get::<TransformBeat>(hinter).is_some());
}


/// Oiler's Hall conversation, as Hinter's: "Show me Max Power." puts him in
/// his max-power form and "Ease back down." takes him out of it, each with
/// the form's `transform` row.
#[test]
#[ignore = "dev check: change the transform offers of the frontier or of Hinter's hall conversation"]
fn oilers_hall_conversation_takes_him_to_max_power_and_back() {
    use crate::alices_reading_reaches_bob::{dialog_active, npc, tap};
    use ambition_platformer2d::combat::transform_beat::TransformBeat;

    let mut app = app_in_room(&crate::common::hall_room_for("npc_oiler"));
    let oiler = npc(&mut app, "npc_oiler");
    for (choice, form) in [("Show me Max Power.", "npc_oiler_buff"), ("Ease back down.", "npc_oiler")] {
        choose_form_in_conversation(&mut app, oiler, choice);
        let worn = app.world().get::<CharacterForm>(oiler).expect("the body stays").id();
        assert_eq!(worn, form, "{choice}");
        assert!(app.world().get::<TransformBeat>(oiler).is_some(), "{choice} played no transform");
        // He says his lines after the change: hear them out, so the next
        // choice is asked in a conversation of its own.
        for _ in 0..20 {
            if !dialog_active(&app) {
                break;
            }
            tap(&mut app, bevy::prelude::KeyCode::Space);
        }
        assert!(!dialog_active(&app), "his conversation did not end after {choice}");
        for _ in 0..30 {
            app.update();
        }
    }
}
