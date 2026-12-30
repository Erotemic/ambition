//! Dev checks of `crate::the_art_dimension`: run when you change the rooms, people or mechanisms of the Art dimension.

#![allow(unused_imports)]

use std::collections::BTreeSet;
use crate::common::{base, fixed_60hz_room_options, finish_passages};
use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::ldtk_map::LdtkProject;
use crate::common::world::{a_session_in, go_to, live_room, talk};
use crate::the_art_dimension::*;

#[test]
#[ignore = "dev check: change the rooms, people or mechanisms of the Art dimension"]
fn each_room_of_the_art_dimension_places_its_cast() {
    for &(id, cast) in CAST {
        let mut sim = room(id);
        for (kind, count) in cast {
            assert_eq!(wearing(&mut sim, kind), *count, "`{id}` places {count} `{kind}`");
        }
    }
}


/// The yellow pigment is on the scaffold in the garden. Taken, it opens the
/// yellow door of the colour gate; the cyan and the magenta doors stand.
#[test]
#[ignore = "dev check: change the rooms, people or mechanisms of the Art dimension"]
fn a_pigment_opens_its_own_door_of_the_colour_gate_and_no_other() {
    use ambition_platformer2d::interaction::PickupKind;
    use ambition_platformer2d::item_runtime::pickups::PickupFeature;

    let mut sim = room("art_sculpture_garden");
    // The control: before a pigment is taken, each door stands.
    for colour in ["cyan", "magenta", "yellow"] {
        assert!(stands(&mut sim, &format!("art_colour_gate_{colour}")), "the {colour} door stands at first: {:?}", standing(&mut sim));
    }
    assert!(!flag(&mut sim, "art_pigment_yellow"), "the yellow pigment is not taken yet");
    let yellow = centre_of::<PickupFeature>(&mut sim, "yellow pigment", |feature| {
        matches!(&feature.pickup.kind, PickupKind::StoryFlag { flag } if flag == "art_pigment_yellow")
    });
    sim.teleport_player(yellow);
    for _ in 0..20 {
        sim.step(base());
    }
    assert!(flag(&mut sim, "art_pigment_yellow"), "a body on the yellow pigment takes it");
    for _ in 0..10 {
        sim.step(base());
    }
    for (colour, opened) in [("cyan", false), ("magenta", false), ("yellow", true)] {
        assert_eq!(stands(&mut sim, &format!("art_colour_gate_{colour}")), !opened, "with yellow, the {colour} door: {:?}", standing(&mut sim));
    }
}


/// The grate over the plaza's drain stands until the lever under it, in the
/// caverns, is pulled: a way up that opens from the far side.
#[test]
#[ignore = "dev check: change the rooms, people or mechanisms of the Art dimension"]
fn the_lever_in_the_caverns_opens_the_plaza_drain() {
    use ambition_platformer2d::interaction_runtime::switches::SwitchFeature;
    use ambition_platformer2d::engine_core::AabbExt as _;

    // The control: a plaza with the lever never pulled has its grate.
    let mut plaza = room("art_painters_plaza");
    assert!(stands(&mut plaza, "art_plaza_drain_grate"), "the drain's grate stands at first: {:?}", standing(&mut plaza));

    let mut sim = room("art_inkfall_caverns");
    let lever = centre_of::<SwitchFeature>(&mut sim, "drain lever", |feature| feature.activation.id == "art_drain_lever");
    sim.teleport_player(lever);
    sim.step(base());
    sim.step(AgentAction { interact: true, ..base() });
    for _ in 0..5 {
        sim.step(base());
    }
    // Up the shaft to the plaza: the edge across the caverns' roof.
    let shaft = crate::common::zone_to(&mut sim, "art_painters_plaza");
    let centre = shaft.aabb.center();
    sim.teleport_player((centre.x, centre.y));
    let mut arrived = String::new();
    for _ in 0..120 {
        arrived = sim.step(base()).active_room;
        if arrived == "art_painters_plaza" {
            break;
        }
    }
    assert_eq!(arrived, "art_painters_plaza", "up the drain's shaft from the caverns is the plaza");
    finish_passages(&mut sim);
    for _ in 0..10 {
        sim.step(base());
    }
    assert!(!stands(&mut sim, "art_plaza_drain_grate"), "with the lever pulled, the grate is open: {:?}", standing(&mut sim));
}


/// A rider who stands on the palette lift in the plaza is carried up through
/// the roof and comes out in the sketchbook cliffs, where the hatch over the
/// shaft holds it.
#[test]
#[ignore = "dev check: change the rooms, people or mechanisms of the Art dimension"]
fn the_palette_lift_carries_a_rider_up_to_the_cliffs() {
    use ambition_platformer2d::platformer::markers::PrimaryPlayer;
    use bevy::prelude::With;

    let mut app = a_session_in("art_painters_plaza");
    // The walker's map is the room's still geometry: it walks to the floor
    // under the lift, and the hop onto it is a placement.
    go_to(&mut app, UNDER_THE_LIFT, "the floor under the palette lift");
    let half = {
        let mut query = app.world_mut().query_filtered::<&ae::BodyKinematics, With<PrimaryPlayer>>();
        query.iter(app.world()).next().expect("gameplay has a primary player").size().y * 0.5
    };
    {
        let mut query = app
            .world_mut()
            .query_filtered::<(ae::BodyClusterQueryData, &mut ambition_platformer2d::actor::MotionModel), With<PrimaryPlayer>>();
        let world = app.world_mut();
        let (mut cluster_item, mut motion_model) = query.iter_mut(world).next().expect("gameplay has a primary player");
        let mut clusters = cluster_item.as_clusters_mut();
        let onto = ae::Vec2::new(LIFT_TOP.x, LIFT_TOP.y - half - 1.0);
        ae::movement::transit_body(&mut motion_model, &mut clusters, onto, ae::movement::TransitVelocity::Zero);
    }
    let mut rooms = vec![live_room(&mut app)];
    for _ in 0..60 * 15 {
        app.update();
        let room = live_room(&mut app);
        if rooms.last() != Some(&room) {
            rooms.push(room);
        }
    }
    assert_eq!(rooms, ["art_painters_plaza", "art_sketchbook_cliffs"], "the rider's rooms on the way up, and it stays up");
}


/// The Curator stands by the ring and talks (`dialogue/sandbox/art.yarn`):
/// a player walks over, presses Interact, and is offered the first question.
#[test]
#[ignore = "dev check: change the rooms, people or mechanisms of the Art dimension"]
fn the_curator_by_the_ring_talks() {
    let mut app = a_session_in("art_painters_plaza");
    assert_eq!(talk(&mut app, "npc_art_curator", "What is this place?"), "What is this place?");
}


/// The concert hall's stage is shut by three bars, one for each chime of the
/// reach. Two chimes leave the third bar up; the third opens the stage.
#[test]
#[ignore = "dev check: change the rooms, people or mechanisms of the Art dimension"]
fn the_three_chimes_of_the_reach_open_the_concert_halls_stage() {
    const BARS: [&str; 3] = ["art_chord_bar_do", "art_chord_bar_mi", "art_chord_bar_sol"];
    // The control: a hall whose chimes were never struck has all its bars.
    let mut hall = room("art_concert_hall");
    for bar in BARS {
        assert!(stands(&mut hall, bar), "`{bar}` stands at first: {:?}", standing(&mut hall));
    }

    let mut sim = room("art_resonant_reach");
    press(&mut sim, "art_chime_do");
    press(&mut sim, "art_chime_mi");
    assert_eq!(crate::common::walk_through_the_door_to(&mut sim, "art_concert_hall"), "art_concert_hall");
    for _ in 0..10 {
        sim.step(base());
    }
    for (bar, open) in [("art_chord_bar_do", true), ("art_chord_bar_mi", true), ("art_chord_bar_sol", false)] {
        assert_eq!(stands(&mut sim, bar), !open, "after do and mi, `{bar}`: {:?}", standing(&mut sim));
    }

    assert_eq!(crate::common::walk_through_the_door_to(&mut sim, "art_resonant_reach"), "art_resonant_reach");
    press(&mut sim, "art_chime_sol");
    assert_eq!(crate::common::walk_through_the_door_to(&mut sim, "art_concert_hall"), "art_concert_hall");
    for _ in 0..10 {
        sim.step(base());
    }
    for bar in BARS {
        assert!(!stands(&mut sim, bar), "with the chord struck, `{bar}` is open: {:?}", standing(&mut sim));
    }
}


/// The deeps' pit has no bridge until the crane's lever is pulled; then its
/// three planks stand over the fire.
#[test]
#[ignore = "dev check: change the rooms, people or mechanisms of the Art dimension"]
fn the_cranes_lever_swings_the_bridge_over_the_pit() {
    const PLANKS: [&str; 3] = ["art_deeps_bridge_0", "art_deeps_bridge_1", "art_deeps_bridge_2"];
    let mut sim = room("art_workshop_deeps");
    // The control: before the lever, nothing spans the pit.
    for plank in PLANKS {
        assert!(!stands(&mut sim, plank), "`{plank}` is not there before the lever: {:?}", standing(&mut sim));
    }
    press(&mut sim, "art_bridge_crane");
    for _ in 0..10 {
        sim.step(base());
    }
    for plank in PLANKS {
        assert!(stands(&mut sim, plank), "with the lever pulled, `{plank}` spans the pit: {:?}", standing(&mut sim));
    }
}


/// The endings of the library: both doors stand until the Author writes one,
/// and the curtain of the amphitheatre stands until the audition is over.
#[test]
#[ignore = "dev check: change the rooms, people or mechanisms of the Art dimension"]
fn the_endings_and_the_curtain_wait_for_their_story() {
    let mut library = room("art_library_of_endings");
    for door in ["art_library_door_happy", "art_library_door_sad"] {
        assert!(stands(&mut library, door), "`{door}` stands before an ending is written: {:?}", standing(&mut library));
    }
    let mut stage = room("art_amphitheatre");
    assert!(stands(&mut stage, "art_amphi_curtain"), "the curtain is down before the audition: {:?}", standing(&mut stage));
}


/// The eraser switches of the concept sheets: in the cliffs and in the
/// studio, a wall of scribble stands until its eraser is pulled.
#[test]
#[ignore = "dev check: change the rooms, people or mechanisms of the Art dimension"]
fn an_eraser_rubs_out_its_wall_of_scribble() {
    for (room_id, eraser, wall) in [
        ("art_sketchbook_cliffs", "art_eraser_cliffs", "art_cliffs_scribble"),
        ("art_curators_studio", "art_eraser_studio", "art_studio_scribble"),
    ] {
        let mut sim = room(room_id);
        assert!(stands(&mut sim, wall), "`{wall}` stands before the eraser: {:?}", standing(&mut sim));
        press(&mut sim, eraser);
        for _ in 0..10 {
            sim.step(base());
        }
        assert!(!stands(&mut sim, wall), "with `{eraser}` pulled, `{wall}` is rubbed out: {:?}", standing(&mut sim));
    }
}


/// The space set of the Picture Palace: MAL-9000 will not open the pod bay
/// door, and the door stands until MAL's memory module is pulled.
#[test]
#[ignore = "dev check: change the rooms, people or mechanisms of the Art dimension"]
fn pulling_mals_memory_opens_the_pod_bay_door() {
    let mut sim = room("art_picture_palace");
    assert!(stands(&mut sim, "art_pod_bay_door"), "the pod bay door stands at first: {:?}", standing(&mut sim));
    press(&mut sim, "art_mal_memory");
    for _ in 0..10 {
        sim.step(base());
    }
    assert!(!stands(&mut sim, "art_pod_bay_door"), "with MAL's memory pulled, the pod bay door is open: {:?}", standing(&mut sim));
}

#[test]
#[ignore = "dev check: issue the museum pass at the desk"]
fn geppetto_issues_the_museum_pass() {
    use crate::alices_reading_reaches_bob::converse;
    use ambition_platformer2d::items::{OwnedItems, test_item};
    let mut app = a_session_in("museum_first_gallery");
    let pass = test_item("museumpass");
    assert_eq!(app.world_mut().resource_mut::<OwnedItems>().take(pass, 1), 1);
    converse(&mut app, "npc_geppetto", &["Why is the last gallery closed?", "May I have it?"]);
    assert!(app.world().resource::<OwnedItems>().has(pass));
}

#[test]
#[ignore = "dev check: walk the museum tour"]
fn geppetto_leads_both_wings_and_returns_to_the_register() {
    use crate::alices_reading_reaches_bob::{flag, npc, talk_and_choose};
    use crate::common::world::arrive_in;
    use ambition_platformer2d::platformer::sim_id::SimId;

    let mut app = a_session_in("museum_first_gallery");
    let guide = "npc_geppetto";
    let body = npc(&mut app, guide);
    let id = app.world().get::<SimId>(body).unwrap().clone();
    for (choice, destination, arrival) in [
        ("Show me the west wing.", "museum_storeroom", "museum_at_stores"),
        ("Take me to Eight Steps.", "museum_steps", "museum_at_strip"),
        ("Take me to the Matinee.", "museum_matinee", "museum_at_matinee"),
        ("Take me to the robot cases.", "museum_orrery", "museum_at_orrery"),
        ("Let's go back to the Grand Hall.", "museum_first_gallery", "museum_at_desk"),
        ("Show me the east wing.", "museum_early_works", "museum_at_early"),
        ("Take me to The Ascent of Sprite.", "museum_alice_and_bob", "museum_at_pairs"),
        ("Take me to The First Morning.", "museum_first_morning", "museum_at_morning"),
        ("Let's go back to the Grand Hall.", "museum_first_gallery", "museum_at_desk"),
    ] {
        talk_and_choose(&mut app, guide, choice);
        arrive_in(&mut app, destination);
        // The guide waits if the visitor stays at the entrance or on the balcony.
        let visitor = crate::neighbor_prefetch_prepares_rooms::alice(&mut app);
        let room = ambition_platformer2d::world::rooms::live_room_spec_of(app.world(), visitor).unwrap();
        let stop = room.debug_labels.iter().find(|label| label.name == "tour_stop").unwrap().payload.position;
        crate::common::world::stand_primary_at(&mut app, stop);
        for _ in 0..60 * 90 {
            if flag(&app, arrival) {
                break;
            }
            app.update();
        }
        assert!(flag(&app, arrival), "the guide did not reach {destination} at {stop:?}. Journey: {:?}",
            app.world().resource::<ambition_platformer2d::actors::body::journey::Journeys>().records.get(&id));
        let body = npc(&mut app, guide);
        assert_eq!(app.world().get::<SimId>(body), Some(&id));
    }
}

#[test]
#[ignore = "dev check: walk the museum with a companion"]
fn geppetto_follows_the_visitor_who_invited_him() {
    use crate::alices_reading_reaches_bob::{converse, flag, npc, talk_and_choose};
    use crate::common::world::arrive_in;
    use ambition_platformer2d::platformer::sim_id::SimId;

    let mut app = a_session_in("museum_first_gallery");
    let guide = "npc_geppetto";
    let body = npc(&mut app, guide);
    let id = app.world().get::<SimId>(body).unwrap().clone();
    talk_and_choose(&mut app, guide, "I'll lead. Will you come along?");
    for (room, question, answer) in [
        ("museum_early_works", "Tell me about them.", "Garrett"),
        ("museum_alice_and_bob", "What white labcoat?", "changed again"),
    ] {
        arrive_in(&mut app, room);
        wait_for_guide(&mut app, &id, room);
        let lines = converse(&mut app, guide, &[question]);
        assert!(lines.iter().any(|line| line.contains(answer)), "{room}: {lines:?}");
        assert!(flag(&app, "museum_following"));
    }
    talk_and_choose(&mut app, guide, "Take me to The First Morning.");
    assert!(!flag(&app, "museum_following"));
}

fn wait_for_guide(app: &mut bevy::prelude::App, id: &ambition_platformer2d::platformer::sim_id::SimId, room: &str) {
    use ambition_platformer2d::platformer::sim_id::SimId;
    let visitor = crate::neighbor_prefetch_prepares_rooms::alice(app);
    for _ in 0..60 * 30 {
        app.update();
        let world = app.world_mut();
        let here = world.get::<ae::BodyKinematics>(visitor).unwrap().pos;
        let mut bodies = world.query::<(bevy::prelude::Entity, &SimId, &ae::BodyKinematics)>();
        for (entity, who, body) in bodies.iter(world) {
            if who == id && here.distance(body.pos) < 120.0
                && ambition_platformer2d::world::rooms::live_room_spec_of(world, entity).is_some_and(|spec| spec.id == room)
            {
                return;
            }
        }
    }
    panic!("Geppetto did not follow the visitor into {room}");
}
