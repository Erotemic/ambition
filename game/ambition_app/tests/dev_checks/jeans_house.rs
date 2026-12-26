//! The house of Jean, Garrett's mother, in the Dinosaur dimension
//! (`generators/primeval_jean`, `primeval.yarn` `primeval_jean`,
//! `npc_lives.ron` `jean_day`).

use ambition_platformer2d::actors::body::direction::Posed;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::lives::{life::Life, seating::FurnitureUse};
use ambition_platformer2d::time::{DayClock, DayCycle};
use ambition_platformer2d::world::rooms::live_room_spec_of;
use bevy::prelude::{Insert, On, Query, ResMut, Resource};

use crate::alices_reading_reaches_bob::{converse, flag};
use crate::common::world::{a_session_in, go};
use crate::common::{base, fixed_60hz_room_options};
use crate::the_barrow_king_keeps_a_cartographer::set_flags;

const JEAN: &str = "npc_jean";
const GARDEN: &str = "primeval_jeans_garden";
const KITCHEN: &str = "primeval_jeans_house";
const PARLOUR: &str = "primeval_jeans_parlour";
const BEDROOM: &str = "primeval_jeans_bedroom";

/// From the trailhead, in at the small door, through the house, and out again.
#[test]
#[ignore = "dev check: change the rooms or the talk of Jean's house"]
fn the_house_is_walked_from_the_trailhead_to_the_bedroom_and_back() {
    let mut app = a_session_in("primeval_trailhead");
    go(&mut app, GARDEN, Some("primeval_trailhead_west"));
    go(&mut app, KITCHEN, Some("jeans_garden_door"));
    go(&mut app, PARLOUR, Some("jeans_kitchen_east"));
    go(&mut app, BEDROOM, Some("jeans_parlour_east"));
    go(&mut app, PARLOUR, Some("jeans_bedroom_west"));
    go(&mut app, KITCHEN, Some("jeans_parlour_west"));
    go(&mut app, GARDEN, Some("jeans_house_door"));
}

#[derive(Resource, Default)]
struct Rows(Vec<String>);

/// She is sad when Garrett is spoken of, and glad of Scout. Her body shows
/// both, and she is herself again when the talk ends.
#[test]
#[ignore = "dev check: change the rooms or the talk of Jean's house"]
fn jean_grieves_for_garrett_and_is_glad_of_scout() {
    let mut app = a_session_in(KITCHEN);
    set_flags(&mut app, &["intro_creator_dead", "knows.npc_alice.dennis"]);
    app.init_resource::<Rows>();
    app.add_observer(|on: On<Insert, Posed>, posed: Query<(&Posed, &CharacterForm)>, mut rows: ResMut<Rows>| {
        if let Some((posed, _)) = posed.get(on.entity).ok().filter(|(_, form)| form.id() == JEAN) {
            rows.0.push(posed.row.clone());
        }
    });
    let lines = converse(&mut app, JEAN, &["I'm sorry about Garrett.", "What was he like?", "I should go."]);
    assert!(lines.iter().any(|line| line.contains("posted him a card")), "{lines:?}");
    assert!(lines.iter().any(|line| line.contains("grandmother")), "{lines:?}");
    let rows = std::mem::take(&mut app.world_mut().resource_mut::<Rows>().0);
    let at = |row: &str| rows.iter().position(|seen| seen == row).unwrap_or_else(|| panic!("no `{row}` in {rows:?}"));
    assert!(at("forlorn") < at("talk_tender"), "{rows:?}");
    at("talk_sad");
    let world = app.world_mut();
    let still_posed = world.query::<(&Posed, &CharacterForm)>().iter(world).any(|(_, form)| form.id() == JEAN);
    assert!(!still_posed, "Jean keeps a pose after the talk");
    assert!(flag(&app, "jean_met_scout"));
    let lines = converse(&mut app, JEAN, &["I should go."]);
    assert!(lines.iter().any(|line| line.contains("There you are")), "{lines:?}");
}

/// Before Alice knows of Garrett's death, Jean does not know.
#[test]
#[ignore = "dev check: change the rooms or the talk of Jean's house"]
fn jean_does_not_know_before_alice() {
    let mut app = a_session_in(KITCHEN);
    set_flags(&mut app, &["intro_creator_dead"]);
    let lines = converse(&mut app, JEAN, &["Who is the card for?"]);
    assert!(lines.iter().any(|line| line.contains("one every month")), "{lines:?}");
    assert!(!flag(&app, "jean_met_scout"));
}

/// At nine in the evening she walks through both arches and goes to bed.
#[test]
#[ignore = "dev check: change the rooms or the talk of Jean's house"]
fn jean_walks_to_her_bed_and_sleeps() {
    use ambition_app::rl_sim::AmbitionSim as _;
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(BEDROOM).with_start_hour(20.5)).unwrap();
    sim.world_mut().insert_resource(ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace(16));
    sim.step_n(base(), 30);
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 21.1);
    let mut seen = None;
    for _ in 0..60 * 120 {
        sim.step(base());
        let world = sim.world_mut();
        let body = world.query::<(bevy::prelude::Entity, &CharacterForm)>().iter(world).find(|(_, form)| form.id() == JEAN).map(|(body, _)| body);
        let Some(body) = body else { continue };
        seen = Some((live_room_spec_of(world, body).map(|room| room.id.clone()), world.get::<Life>(body).map(|life| format!("{life:?}"))));
        if world.get::<FurnitureUse>(body).is_some() {
            assert_eq!(live_room_spec_of(world, body).unwrap().id, BEDROOM);
            return;
        }
    }
    panic!("Jean did not go to bed: {seen:?}");
}
