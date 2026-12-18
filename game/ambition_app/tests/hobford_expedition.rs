#![cfg(feature = "rl_sim")]

use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::{
    actors::body::journey::Journeys,
    platformer::{
        authored_logic::{
            AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionId, ConditionOutcome,
        },
        lifecycle::{AuthoredOccurrences, OccurrenceWhereabouts},
    },
    runtime::journey_dormancy::DormantJourneyPace,
    time::{DayClock, DayCycle},
};
use bevy::prelude::World;

use crate::common::{base, fixed_60hz_room_sim};
use crate::the_gate_network::{room_with, save};

const MEADOW: &str = "intro_high_meadow";
const INN: &str = "hobford_plough";
const MILLSTREAM: &str = "intro_millstream";

fn set_hour(world: &mut World, hour: f32) {
    let mut clock = DayClock::at_hour(world.resource::<DayCycle>(), hour);
    clock.day = 3;
    *world.resource_mut::<DayClock>() = clock;
}

fn until(sim: &mut Platformer2dSimHarness, ticks: usize, mut done: impl FnMut(&World) -> bool) {
    for _ in 0..ticks {
        sim.step(base());
        if done(sim.world()) {
            return;
        }
    }
    panic!(
        "the party did not reach its next phase: {:?}",
        sim.world().resource::<Journeys>().records
    );
}

fn reported_return(world: &World) -> bool {
    matches!(
        world.resource::<ConditionCatalog>().evaluate(
            world,
            &ConditionId::new("expedition", "returned"),
            &[AuthoredArg::Name("millstream_trail_check".into())],
            &AuthoredAsk::new("test", "did the party return"),
        ),
        ConditionOutcome::Satisfied
    )
}

#[test]
fn the_trail_party_finishes_while_scout_is_elsewhere() {
    let mut sim = fixed_60hz_room_sim(MEADOW);
    sim.step(base());
    set_hour(sim.world_mut(), 10.2);
    let outward = |world: &World| {
        world
            .resource::<Journeys>()
            .records
            .values()
            .filter(|trip| trip.place.starts_with("@millstream_trail_"))
            .count()
    };
    until(&mut sim, 30, |world| outward(world) == 2);
    let party = sim
        .world()
        .resource::<Journeys>()
        .records
        .iter()
        .filter(|(_, trip)| trip.place.starts_with("@millstream_trail_"))
        .map(|(id, _)| id.clone())
        .collect::<Vec<_>>();
    assert!(!reported_return(sim.world()));

    let saved = save(&mut sim);
    drop(sim);
    let mut sim = room_with(MEADOW, saved);
    assert_eq!(outward(sim.world()), 2);
    sim.world_mut().insert_resource(DormantJourneyPace(240));
    until(&mut sim, 1600, |world| {
        outward(world) == 0
            && party.iter().all(|id| {
                matches!(world.resource::<AuthoredOccurrences>().whereabouts(id),
            Some(OccurrenceWhereabouts::Placed { room, .. }) if room == MILLSTREAM)
            })
    });
    assert!(!reported_return(sim.world()));
    sim.step_n(base(), 30);
    set_hour(sim.world_mut(), 10.8);
    until(&mut sim, 600, reported_return);
    for id in party {
        assert!(
            matches!(sim.world().resource::<AuthoredOccurrences>().whereabouts(&id),
            Some(OccurrenceWhereabouts::Placed { room, .. }) if room == INN)
        );
    }
    assert!(reported_return(room_with(MEADOW, save(&mut sim)).world()));
}
