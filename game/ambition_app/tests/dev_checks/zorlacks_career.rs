//! Zorlack 65536 gets a job (`docs/planning/game/business-dimension.md`,
//! "Zorlack's vacancy").
//!
//! The end of his story with the clan opens the vacancy (no quest sets that
//! flag yet, so this check sets it). The player hears of the post from Rhea,
//! takes the lead to Zorlack in the Shadow Dojo, finds him in the warehouse of
//! Surprise Supplies, walks out to the loading dock and holds it, and brings
//! him the news. He is then in his office at Slop Solutions, and he buys the
//! firm for Janet.

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::combat::components::EncounterMob;
use ambition_platformer2d::engine_core as ae;
use bevy::prelude::App;

use crate::alices_reading_reaches_bob::{flag, tap};
use crate::common::walk::{fight, Keys};
use crate::common::world::{a_session_in, choose, go, open_talk, settle};
use crate::the_barrow_king_keeps_a_cartographer::set_flags;

const ZORLACK: &str = "npc_ninja_shadow_oni_leader";
/// The same man at work, in his tie.
const AT_WORK: &str = "npc_ninja_shadow_oni_leader_business";
const SHOP: &str = "business_surprise_supplies";
const DOCK: &str = "business_loading_dock";
const TAKEOVER: &str = "business_supplies.takeover";

fn held(world: &bevy::prelude::World) -> bool {
    world.resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().encounter(TAKEOVER)
        == ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared
}

/// Whether the character `id` has a body in the world.
fn npc_stands(app: &mut App, id: &str) -> bool {
    let world = app.world_mut();
    world.query::<&CharacterForm>().iter(world).any(|worn| worn.id() == id)
}

/// Open the talk of `who` and take each of `choices` in turn.
fn take(app: &mut App, who: &str, choices: &[&str]) {
    open_talk(app, who);
    for choice in choices {
        choose(app, choice);
    }
}

#[test]
#[ignore = "dev check: change Surprise Supplies, its dock, or Zorlack's talks"]
fn zorlack_is_hired_and_then_promoted() {
    let mut app = a_session_in(SHOP);
    assert!(!npc_stands(&mut app, ZORLACK), "nobody has the post at the start");
    set_flags(&mut app, &["zorlack_clan_story_done"]);
    take(&mut app, "npc_business_rhea_ream", &["I read the sign outside."]);
    assert!(flag(&app, "business_vacancy_known"), "Rhea says what she needs");
    drop(app);

    let mut app = a_session_in("ninja_dojo");
    set_flags(&mut app, &["zorlack_clan_story_done", "business_vacancy_known"]);
    take(
        &mut app,
        ZORLACK,
        &[
            "Surprise Supplies is looking for a shipping lead.",
            "\"Must lead a team. Must protect a shipment. Must stay calm when something jumps out.\"",
            "\"Own uniform an advantage.\"",
            "They'd be lucky to have you.",
        ],
    );
    for _ in 0..40 {
        tap(&mut app, bevy::prelude::KeyCode::Space);
        if flag(&app, "business_vacancy_filled") {
            break;
        }
    }
    assert!(flag(&app, "business_vacancy_filled"), "he goes for the post");
    settle(&mut app);
    assert!(!npc_stands(&mut app, ZORLACK), "he leaves the dojo");
    drop(app);

    let mut app = a_session_in(SHOP);
    set_flags(&mut app, &["business_vacancy_known", "business_vacancy_filled"]);
    settle(&mut app);
    assert!(npc_stands(&mut app, AT_WORK), "he is in the warehouse");
    go(&mut app, DOCK, Some("shop_to_dock"));
    let frames = fight(
        &mut Keys::new(&mut app),
        |world, body| world.get::<EncounterMob>(body).is_some(),
        held,
        ae::Vec2::new(760.0, 600.0),
        60 * 240,
    )
    .unwrap_or_else(|e| panic!("the loading dock: {e}"));
    eprintln!("[zorlack] the dock was held in {frames} frames");
    settle(&mut app);
    settle(&mut app);
    go(&mut app, SHOP, Some("dock_to_shop"));
    take(&mut app, AT_WORK, &["The dock is safe.", "Take it."]);
    for _ in 0..40 {
        tap(&mut app, bevy::prelude::KeyCode::Space);
        if flag(&app, "business_zorlack_promoted") {
            break;
        }
    }
    assert!(flag(&app, "business_zorlack_promoted"), "Slop Solutions has him");
    settle(&mut app);
    assert!(!npc_stands(&mut app, AT_WORK), "he leaves the warehouse");
    drop(app);

    // The epilogue: he buys the firm, and Janet has a desk by the stair.
    let mut app = a_session_in("business_slop_works");
    set_flags(&mut app, &["business_vacancy_known", "business_vacancy_filled", "business_zorlack_promoted"]);
    settle(&mut app);
    assert!(npc_stands(&mut app, AT_WORK), "he has the office");
    assert!(!npc_stands(&mut app, "npc_business_janet"), "Janet is at the shop");
    take(&mut app, AT_WORK, &["What's in the folder?", "You'd do that to Janet?", "So you'll all work together again."]);
    for _ in 0..40 {
        tap(&mut app, bevy::prelude::KeyCode::Space);
        if flag(&app, "business_merged") {
            break;
        }
    }
    settle(&mut app);
    assert!(flag(&app, "business_merged"), "the takeover is done");
    assert!(npc_stands(&mut app, "npc_business_janet"), "Janet starts today");
}
