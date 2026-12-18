#![cfg(feature = "rl_sim")]

use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::{
    characters::actor::{BodyCombat, BodyHealth, CharacterForm, Health},
    combat::{
        components::{ActiveCombatant, ActorAggression, FeatureId, Grudge},
        events::{HitEvent, HitMode, HitSource, HitTarget},
    },
    engine_core as ae,
    entity_catalog::placements::CharacterBrain,
    platformer::{
        authored_logic::{
            AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionId, ConditionOutcome,
        },
        sim_id::SimId,
    },
};
use bevy::prelude::{Entity, World};

use crate::common::{base, fixed_60hz_room_sim};
use crate::the_gate_network::{room_with, save};

const GORDON: &str = "npc_hobford_gordon";
const DUCKWORTH: &str = "npc_hobford_duckworth";
const CRICKET: &str = "npc_hobford_cricket";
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

fn strike(sim: &mut Platformer2dSimHarness, attacker: Entity, body: Entity) {
    let at = sim.world().get::<ae::BodyKinematics>(body).unwrap().pos;
    sim.world_mut().write_message(HitEvent {
        origin: None,
        properties: Default::default(),
        contact: None,
        volume: ae::Aabb::new(at, ae::Vec2::splat(16.0)).into(),
        pieces: Vec::new(),
        damage: 1,
        source: HitSource::Melee,
        attacker: Some(attacker),
        room: None,
        target: HitTarget::Body(body),
        mode: HitMode::Knockback,
        knockback: None,
        status: None,
        ignored_targets: Vec::new(),
        strike_sfx: None,
        attacker_move_instance: None,
    });
    sim.step_n(base(), 2);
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
    world
        .entity_mut(victim)
        .insert(BodyHealth::new(Health::new(3)));
    let at = world.get::<ae::BodyKinematics>(victim).unwrap().pos;
    move_body(world, observer, at - ae::Vec2::new(48.0, 0.0));
    move_body(world, distant, at - ae::Vec2::new(3000.0, 0.0));
    sim.spawn_enemy_character_at(
        "witness_attacker",
        "Raptor",
        (at.x + 64.0, at.y),
        (24.0, 40.0),
        CharacterBrain::Custom("stand_still".into()),
        "npc_raptor_stalker",
    );
    let world = sim.world_mut();
    let mut foes = world.query::<(Entity, &FeatureId, &SimId)>();
    let (source, _, source_id) = foes
        .iter(world)
        .find(|(_, feature, _)| feature.as_str() == "witness_attacker")
        .unwrap();
    let source_id = source_id.clone();
    let duckworth = || AuthoredArg::Name(DUCKWORTH.into());
    let before = sim.world().get::<BodyHealth>(victim).unwrap().current();
    strike(&mut sim, source, victim);
    assert_eq!(
        sim.world().get::<BodyHealth>(victim).unwrap().current(),
        before
    );
    assert!(!knows(sim.world(), "witnessed_harm", GORDON, duckworth()));
    assert_eq!(
        sim.world().get::<ActorAggression>(observer).unwrap().grudge,
        Some(Grudge::Body(source))
    );
    let world = sim.world_mut();
    world.entity_mut(victim).insert(ActiveCombatant);
    world
        .get_mut::<BodyCombat>(victim)
        .unwrap()
        .damage_invuln_timer = 0.0;
    strike(&mut sim, source, victim);
    assert!(sim.world().get::<BodyHealth>(victim).unwrap().current() < before);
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

    move_body(sim.world_mut(), distant, at + ae::Vec2::new(32.0, 0.0));
    sim.world_mut().entity_mut(observer).insert(ActiveCombatant);
    strike(&mut sim, source, observer);
    sim.spawn_enemy_character_at(
        "second_witness_attacker", "Raptor", (at.x + 95.0, at.y), (24.0, 40.0),
        CharacterBrain::Custom("stand_still".into()), "npc_raptor_stalker",
    );
    let second = {
        let world = sim.world_mut();
        world.entity_mut(distant).insert(ActiveCombatant);
        world.query::<(Entity, &FeatureId)>().iter(world)
            .find(|(_, feature)| feature.as_str() == "second_witness_attacker").unwrap().0
    };
    strike(&mut sim, second, distant);
    assert!(knows(sim.world(), "witnessed_harm", GORDON, AuthoredArg::Name(CRICKET.into())));
    assert_eq!(
        sim.world().get::<ActorAggression>(observer).unwrap().grudge,
        Some(Grudge::Body(source)),
        "Gordon keeps defending against the body that struck him"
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
