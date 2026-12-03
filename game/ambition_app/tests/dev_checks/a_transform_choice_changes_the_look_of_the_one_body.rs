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
    use ambition_platformer2d::actors::body::transform_beat::TransformBeat;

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
    use ambition_platformer2d::actors::body::transform_beat::TransformBeat;

    let mut app = app_in_room("hall_of_characters");
    let hinter = npc(&mut app, "npc_jeff_hinter");
    choose_form_in_conversation(&mut app, hinter, "Put the armor on.");

    let worn = app.world().get::<CharacterForm>(hinter).expect("the body stays").id();
    assert_eq!(worn, "npc_jeff_hinter_armored");
    assert!(app.world().get::<TransformBeat>(hinter).is_some());
}

