#![cfg(feature = "rl_sim")]

use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::{
    characters::actor::CharacterForm,
    combat::{
        components::{ActorAggression, Grudge},
        HitIdentity, HitSource,
    },
    damage::{BodyHitResolution, BodyHitResolved},
    engine_core as ae,
    platformer::{
        authored_logic::{
            AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionId, ConditionOutcome,
        },
        lifecycle::live_room_of,
        sim_id::SimId,
    },
    time::SimTick,
};
use bevy::prelude::{Entity, World};

use crate::common::{base, fixed_60hz_room_sim};
use crate::the_gate_network::{room_with, save};

const GORDON: &str = "npc_hobford_gordon";
const DUCKWORTH: &str = "npc_hobford_duckworth";
const CRICKET: &str = "npc_hobford_cricket";
const TALLOW: &str = "npc_valley_innkeeper";
const INN: &str = "hobford_plough";

fn resident(world: &mut World, name: &str) -> Entity {
    let mut cast = world.query::<(Entity, &CharacterForm)>();
    cast.iter(world)
        .find(|(_, form)| form.id() == name)
        .unwrap()
        .0
}

fn move_body(world: &mut World, body: Entity, at: ae::Vec2) {
    let mut bodies = world.query::<(
        ae::BodyClusterQueryData,
        &mut ambition_platformer2d::actor::MotionModel,
    )>();
    let (mut clusters, mut model) = bodies.get_mut(world, body).unwrap();
    ae::movement::transit_body(
        &mut model,
        &mut clusters.as_clusters_mut(),
        at,
        ae::movement::TransitVelocity::Zero,
    );
}

fn report(
    sim: &mut Platformer2dSimHarness,
    attacker: Entity,
    body: Entity,
    resolution: BodyHitResolution,
) {
    let world = sim.world_mut();
    let identity = |body| HitIdentity {
        id: world.get::<SimId>(body).cloned(),
        room: live_room_of(world.get(body), world.get(body)),
        session: None,
    };
    let hit = BodyHitResolved {
        projectile: None,
        body,
        attacker: Some(attacker),
        identity: identity(body),
        attacker_identity: Some(identity(attacker)),
        observed_at: world.resource::<SimTick>().0 + 1,
        resolution,
        source: HitSource::Projectile,
        raw_damage: 1,
        damage_types: Default::default(),
        attacker_move_instance: None,
        ray_jump: None,
    };
    world.write_message(hit);
    sim.step(base());
}

fn knows(world: &World, question: &str, observer: &str, subject: AuthoredArg) -> bool {
    matches!(
        world.resource::<ConditionCatalog>().evaluate(
            world,
            &ConditionId::new("resident", question),
            &[AuthoredArg::Name(observer.into()), subject],
            &AuthoredAsk::new("test", "read what the witness knows"),
        ),
        ConditionOutcome::Satisfied
    )
}

#[test]
fn friends_remember_harm_by_a_non_player_body() {
    let mut sim = fixed_60hz_room_sim(INN);
    sim.step(base());
    let world = sim.world_mut();
    let victim = resident(world, DUCKWORTH);
    let observer = resident(world, GORDON);
    let distant = resident(world, CRICKET);
    let source = resident(world, TALLOW);
    let source_id = world.get::<SimId>(source).unwrap().clone();
    let at = world.get::<ae::BodyKinematics>(victim).unwrap().pos;
    move_body(world, observer, at - ae::Vec2::new(48.0, 0.0));
    move_body(world, source, at + ae::Vec2::new(32.0, 0.0));
    move_body(world, distant, at - ae::Vec2::new(3000.0, 0.0));

    report(&mut sim, source, victim, BodyHitResolution::Protected);
    let duckworth = || AuthoredArg::Name(DUCKWORTH.into());
    assert!(!knows(sim.world(), "witnessed_harm", GORDON, duckworth()));
    report(
        &mut sim,
        source,
        victim,
        BodyHitResolution::Damaged {
            damage: 1,
            died: false,
        },
    );
    assert!(knows(sim.world(), "witnessed_harm", GORDON, duckworth()));
    assert!(!knows(sim.world(), "witnessed_death", GORDON, duckworth()));
    assert!(!knows(sim.world(), "witnessed_harm", CRICKET, duckworth()));
    assert!(knows(
        sim.world(),
        "distrusts",
        GORDON,
        AuthoredArg::Reference(source_id.clone())
    ));
    assert_eq!(
        sim.world().get::<ActorAggression>(observer).unwrap().grudge,
        Some(Grudge::Body(source))
    );

    let saved = save(&mut sim);
    drop(sim);
    let sim = room_with(INN, saved);
    assert!(knows(sim.world(), "witnessed_harm", GORDON, duckworth()));
    assert!(knows(
        sim.world(),
        "distrusts",
        GORDON,
        AuthoredArg::Reference(source_id)
    ));
}
