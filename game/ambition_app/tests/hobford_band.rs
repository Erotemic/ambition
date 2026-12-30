#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::{
    lives::{life::Life, performance::PlayingItem, seating::FurnitureUse},
    characters::actor::CharacterForm,
    held_items::{GroundItem, ItemCustody},
    sprite_sheet::character::PinnedRow,
    time::{DayClock, DayCycle},
};
use bevy::prelude::{Entity, World};

const MUSICIANS: [&str; 3] = ["npc_hobford_bard_mara", "npc_hobford_bard_roan", "npc_hobford_bard_sable"];

fn musician(world: &mut World, name: &str) -> Entity {
    world.query::<(Entity, &CharacterForm)>().iter(world).find(|(_, form)| form.id() == name).unwrap().0
}

fn instrument(world: &mut World, id: &str) -> Entity {
    world.query::<(Entity, &GroundItem)>().iter(world).find(|(_, item)| item.spec.id.as_str() == id).unwrap().0
}

fn row(world: &World, body: Entity) -> Option<&str> {
    world.get::<PinnedRow>(body)?.rows.first().map(String::as_str)
}

/// The player's near hand is over the keys, whatever the length of the arm.
fn assert_hand_on_the_keys(world: &mut World, player: Entity) {
    use ambition_platformer2d::characters::actor::Landmark;
    use ambition_platformer2d::combat::body_landmarks::{BodyLandmarks, LandmarkPose};
    use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
    use ambition_platformer2d::sprite_sheet::{SpriteContent, prop_sheets::PropSheets};

    let room = ambition_platformer2d::world::rooms::live_room_spec_of(world, player).unwrap();
    let piano = room.props.iter().find(|prop| prop.name == "inn_stage_piano").unwrap();
    let frame = world.resource::<PropSheets>()
        .contact_frame(world.resource::<SpriteContent>(), &piano.kind, piano.draw, piano.size).unwrap();
    let keys = piano.pos + Vec2::from_angle(piano.rotation_radians)
        .rotate(frame.point("contact:hands", [piano.flip_x, piano.flip_y]).unwrap());
    let mut landmarks = bevy::ecs::system::SystemState::<BodyLandmarks>::new(world);
    let kin = world.get::<BodyKinematics>(player).unwrap().clone();
    let offset = world.get::<PinnedRow>(player).unwrap().world_offset;
    let hand = landmarks.get(world).unwrap().in_world(player, Landmark::HandNear,
        LandmarkPose::Row { chain: &["band_piano"], elapsed_s: 0.0, looping: true }, &kin)
        .unwrap().unwrap() + offset;
    assert!((hand.x - keys.x).abs() < 0.5 && (hand.y - keys.y).abs() < 6.0, "the hand {hand} must be on the keys {keys}");
}

#[test]
fn the_inn_band_plays_then_returns_the_guitar() {
    let mut sim = fixed_60hz_room_sim("hobford_plough");
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 21.75);
    sim.step(base());
    let [piano, drums, guitar] = MUSICIANS.map(|id| musician(sim.world_mut(), id));
    let item = instrument(sim.world_mut(), "band_guitar");
    let mut performed = false;
    for _ in 0..1600 {
        sim.step(base());
        let world = sim.world();
        if !performed && [piano, drums, guitar].map(|body| row(world, body))
            == [Some("band_piano"), Some("band_drums"), Some("band_guitar")]
        {
            assert!(world.get::<FurnitureUse>(piano).is_some());
            assert!(world.get::<FurnitureUse>(drums).is_some());
            assert!(world.get::<PlayingItem>(guitar).is_some());
            assert!(world.get::<ItemCustody>(item).unwrap().held_by(guitar));
            performed = true;
            assert_hand_on_the_keys(sim.world_mut(), piano);
            continue;
        }
        if performed && world.get::<ItemCustody>(item).unwrap().in_world()
            && world.get::<FurnitureUse>(piano).is_none() && world.get::<FurnitureUse>(drums).is_none()
        {
            assert!(world.get::<PlayingItem>(guitar).is_none());
            assert_eq!(world.get::<CharacterForm>(guitar).unwrap().id(), MUSICIANS[2]);
            return;
        }
    }
    for body in [piano, drums, guitar] {
        eprintln!("{:?}: {:?}", row(sim.world(), body), sim.world().get::<Life>(body));
    }
    panic!("The band must play together and put the guitar down. Performed together: {performed}");
}

#[test]
fn the_guitarist_can_use_the_triangle_if_the_guitar_is_gone() {
    let mut sim = fixed_60hz_room_sim("hobford_plough");
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 18.0);
    sim.step(base());
    let guitar = instrument(sim.world_mut(), "band_guitar");
    sim.world_mut().despawn(guitar);
    let triangle = instrument(sim.world_mut(), "band_triangle");
    let player = musician(sim.world_mut(), MUSICIANS[2]);
    for _ in 0..1200 {
        sim.step(base());
        if row(sim.world(), player) == Some("band_triangle") {
            assert!(sim.world().get::<ItemCustody>(triangle).unwrap().held_by(player));
            return;
        }
    }
    panic!("The triangle stayed unused: {:?}", sim.world().get::<Life>(player));
}

/// Goose walks from the river, climbs to the loft and makes the trio four.
/// At ten he puts the bass down and goes home.
#[test]
fn goose_sits_in_on_bass_then_goes_home() {
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;

    let mut sim = fixed_60hz_room_sim("hobford_plough");
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 18.0);
    sim.world_mut().insert_resource(DormantJourneyPace(64));
    sim.step(base());
    let band = MUSICIANS.map(|id| musician(sim.world_mut(), id));
    let bass = instrument(sim.world_mut(), "band_bass");
    let goose = |world: &mut World| {
        world.query::<(Entity, &CharacterForm)>().iter(world)
            .find(|(_, form)| form.id() == "npc_hobford_goose").map(|(body, _)| body)
    };
    let together = (0..5400).any(|_| {
        sim.step(base());
        let Some(player) = goose(sim.world_mut()) else { return false };
        let world = sim.world();
        band.map(|body| row(world, body)) == [Some("band_piano"), Some("band_drums"), Some("band_guitar")]
            && row(world, player) == Some("band_bass")
            && world.get::<ItemCustody>(bass).unwrap().held_by(player)
    });
    let life = goose(sim.world_mut()).and_then(|body| sim.world().get::<Life>(body));
    assert!(together, "The four must play together. Goose: {life:?}");

    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 21.97);
    let left = (0..5400).any(|_| {
        sim.step(base());
        goose(sim.world_mut()).is_none() && sim.world().get::<ItemCustody>(bass).unwrap().in_world()
    });
    let life = goose(sim.world_mut()).and_then(|body| sim.world().get::<Life>(body));
    assert!(left, "Goose must leave the bass and go home. Goose: {life:?}");
}

/// Two evenings a week Wren walks in from the gate and plays the triangle with
/// the band. On another day they stay at the gate.
#[test]
fn wren_sits_in_on_the_triangle_two_evenings_a_week() {
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;

    for (day, visits) in [(2, true), (3, false)] {
        let mut sim = fixed_60hz_room_sim("hobford_plough");
        let cycle = *sim.world().resource::<DayCycle>();
        *sim.world_mut().resource_mut::<DayClock>() = DayClock { day, ..DayClock::at_hour(&cycle, 18.0) };
        sim.world_mut().insert_resource(DormantJourneyPace(64));
        sim.step(base());
        let band = MUSICIANS.map(|id| musician(sim.world_mut(), id));
        let triangle = instrument(sim.world_mut(), "band_triangle");
        let wren = |world: &mut World| {
            world.query::<(Entity, &CharacterForm)>().iter(world)
                .find(|(_, form)| form.id() == "npc_wren").map(|(body, _)| body)
        };
        let together = (0..5400).any(|_| {
            sim.step(base());
            let Some(player) = wren(sim.world_mut()) else { return false };
            let world = sim.world();
            band.map(|body| row(world, body)) == [Some("band_piano"), Some("band_drums"), Some("band_guitar")]
                && row(world, player) == Some("band_triangle")
                && world.get::<ItemCustody>(triangle).unwrap().held_by(player)
        });
        let life = wren(sim.world_mut()).and_then(|body| sim.world().get::<Life>(body));
        assert_eq!(together, visits, "day {day}. Wren: {life:?}");
        if let Some(body) = wren(sim.world_mut()) {
            let look = sim.world().get::<ambition_platformer2d::characters::actor::WornSkin>(body);
            assert_eq!(look.map(|look| look.id()), Some("npc_wren_hooded"), "the hood is up in Hobford");
        }
    }
}

#[test]
fn a_morning_request_brings_the_band_to_the_stage_once() {
    use ambition_platformer2d::{
        authored_logic::{AuthoredArg, AuthoredAsk, CommandId, RunAuthoredCommand},
        lives::life::LifeLedger,
    };

    let request = |world: &mut World, verb| {
        world.write_message(RunAuthoredCommand::new(
            CommandId::new("band", verb),
            vec![AuthoredArg::Name("hobford_inn".into())],
            AuthoredAsk::new("dialogue", "morning set"),
        ));
    };
    let mut sim = fixed_60hz_room_sim("hobford_plough");
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 8.0);
    sim.step(base());
    let players = MUSICIANS.map(|name| musician(sim.world_mut(), name));
    ambition_platformer2d::platformer::host_intents::write_host_intent(
        sim.world_mut(),
        ambition_platformer2d::authored_logic::AskedLine("band.play hobford_inn".into()),
    );
    sim.step(base());
    let call = sim.world().resource::<LifeLedger>().calls["hobford_inn"].clone();
    let performing = |world: &World| players.iter().any(|body|
        row(world, *body).is_some_and(|name| name.starts_with("band_")));
    for _ in 0..1200 {
        sim.step(base());
        if performing(sim.world()) {
            break;
        }
    }
    assert!(performing(sim.world()), "a musician must reach an instrument");
    request(sim.world_mut(), "play");
    sim.step(base());
    assert_eq!(sim.world().resource::<LifeLedger>().calls["hobford_inn"], call);
    request(sim.world_mut(), "stop");
    sim.step(base());
    assert!(!sim.world().resource::<LifeLedger>().calls.contains_key("hobford_inn"));
    for _ in 0..300 {
        sim.step(base());
    }
    assert!(!performing(sim.world()));
}
