//! Beaten, GNU-ton yields and talks: his conductor asks the boss domain
//! (`ambition.boss.yield`) at the end of his finale.
//!
//! His defeat is not his death: his finale puts him back on the giant's
//! shoulder, and at its end his fight is over and he is a person to talk to.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness, TimestepMode};
use ambition_content::bosses::gnu_ton::{conductor_of, GNU_TON_ID};
use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter, BossEncounterPhase};
use ambition_platformer2d::characters::actor::{BodyHealth, Invulnerability};
use ambition_platformer2d::combat::components::{ActorAggression, ActorDisposition, ActorInteraction, FeatureId};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::persistence::save_data::PersistedEncounterState;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::*;

const ARENA: &str = "gnu_ton_arena";
const PLACEMENT: &str = "hall.gnu_ton";

fn scholar(sim: &mut Platformer2dSimHarness) -> Entity {
    let world = sim.world_mut();
    world
        .query::<(Entity, &BossConfig)>()
        .iter(world)
        .find_map(|(entity, config)| (config.behavior.id == GNU_TON_ID).then_some(entity))
        .expect("GNU-ton is in the arena")
}

fn phase(sim: &Platformer2dSimHarness, body: Entity) -> BossEncounterPhase {
    sim.world().get::<BossEncounter>(body).expect("his encounter").encounter_phase()
}

fn yielded(sim: &Platformer2dSimHarness, body: Entity) -> bool {
    sim.world().get::<ActorInteraction>(body).is_some()
}

fn player_health(sim: &mut Platformer2dSimHarness) -> i32 {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<&BodyHealth, PrimaryPlayerOnly>();
    q.single(world).expect("the player").current()
}

/// ⭐ Jon, 2026-12-09: defeating GNU-ton ends the fight but does not take him
/// away. His finale plays and he is not talkable in it; at its end he yields:
/// the same body, alive, on the giant's shoulder, at peace, and Interact beside
/// him opens his talk. The fight's record is kept: he stays beaten, his
/// placement cleared, the arena open, and nothing conducts or frames him.
#[test]
fn beaten_he_yields_at_the_end_of_his_finale_and_the_player_can_talk_to_him() {
    let opts = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room(ARENA);
    let mut sim = Platformer2dSimHarness::new_with_options(opts).expect("the gnu-ton arena builds headlessly");
    let him = scholar(&mut sim);
    // His arrival and intro: a death in the intro is not a won fight.
    let mut ticks = 0;
    while matches!(phase(&sim, him), BossEncounterPhase::Dormant | BossEncounterPhase::Intro) {
        assert!(ticks < 1200, "the premise: his intro ends");
        sim.step(AgentAction::default());
        ticks += 1;
    }
    assert!(!yielded(&sim, him), "the premise: he does not talk in his fight");
    {
        // As a lethal hit kills him.
        let world = sim.world_mut();
        let mut health = world.get_mut::<BodyHealth>(him).expect("his health");
        health.health.current = 0;
    }
    // His finale plays, and he does not talk in it.
    let mut finale_ticks = 0;
    while !yielded(&sim, him) {
        assert!(finale_ticks < 60 * 12, "he did not yield after his finale: {:?}", conductor_of(sim.world(), him).and_then(|v| v.finale));
        assert!(sim.world().get_entity(him).is_ok(), "his body went: defeat is not death");
        sim.step(AgentAction::default());
        finale_ticks += 1;
    }
    assert!(conductor_of(sim.world(), him).and_then(|view| view.finale).is_some(), "he yielded with no finale");
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }

    // The fight's record is kept.
    let world = sim.world();
    assert_eq!(world.resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().boss(PLACEMENT), PersistedEncounterState::Cleared);
    assert_eq!(phase(&sim, him), BossEncounterPhase::Death, "his encounter stays beaten");
    // He lives, out of the fight.
    let health = *world.get::<BodyHealth>(him).expect("his health");
    assert!(health.alive(), "a yielded body lives: {health:?}");
    assert!(health.health.invulnerable.holds(Invulnerability::SCRIPTED), "a blow does not reach a yielded body");
    assert_eq!(world.get::<ActorDisposition>(him), Some(&ActorDisposition::Peaceful));
    assert!(!world.get::<ActorAggression>(him).expect("his aggression").is_aggressive());
    // Nothing conducts him: his finale's clock stops where he yielded.
    let stopped = conductor_of(world, him).and_then(|view| view.finale);
    // He rests on his giant's shoulder: he does not ride it, its ledge holds
    // him up where his finale left him.
    let (giant, rides) = ambition_platformer2d::boss_encounter::conduct::conducted_host(world, him).expect("his giant");
    assert!(!rides, "he rides his giant: the arena authors them as partners");
    let (his, its) = (world.get::<ae::BodyKinematics>(him).expect("his body"), world.get::<ae::BodyKinematics>(giant).expect("its body"));
    {
        let (his, its) = (his.aabb(), its.aabb());
        let x = (his.min.x + his.max.x) * 0.5;
        assert!(
            (its.min.x..=its.max.x).contains(&x) && his.max.y <= (its.min.y + its.max.y) * 0.5,
            "he does not rest on his giant: he stands at {his:?}, it at {its:?}"
        );
    }
    // Both of them breathe: nothing conducts them, and each rest still plays.
    {
        use ambition_platformer2d::sprite_sheet::character::PinnedRow;
        let shown = |sim: &Platformer2dSimHarness| {
            [him, giant].map(|body| {
                let pin = sim.world().get::<PinnedRow>(body).expect("its row");
                assert!(pin.is_pinned() && pin.looping, "it is not at rest: {pin:?}");
                pin.elapsed
            })
        };
        let before = shown(&sim);
        for _ in 0..30 {
            sim.step(AgentAction::default());
        }
        let after = shown(&sim);
        for (was, is) in before.into_iter().zip(after) {
            assert!((is - was - 0.5).abs() < 0.02, "a rest is held on one frame: {was} then {is}");
        }
    }
    let world = sim.world();
    // No bar: he is not fought.
    let id = world.get::<FeatureId>(him).expect("his id").as_str().to_string();
    let fought = world.resource::<ambition_platformer2d::sim_view::BossRenderIndex>().get(&id).map(|view| view.fighting);
    assert_eq!(fought, Some(false), "a yielded boss shows no health bar");
    // The view is the ordinary one: no exhibition frame holds him or his giant.
    let framed = {
        let world = sim.world_mut();
        world.query_filtered::<Entity, With<ambition_platformer2d::sim_view::camera_snapshot::FrameAlongside>>().iter(world).count()
    };
    assert_eq!(framed, 0, "the camera still frames the encounter");
    // The arena is open.
    {
        let world = sim.world_mut();
        let mut q = world.query_filtered::<
            &ambition_platformer2d::world::FeatureEcsWorldOverlay,
            With<ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot>,
        >();
        let overlay = q.single(world).expect("the arena's overlay");
        assert!(overlay.climbable_carves.is_empty(), "the arena's ladder is hidden after the fight");
    }

    // Beside him, nothing hurts the player, and Interact opens his talk.
    let at = sim.world().get::<ae::BodyKinematics>(him).expect("his body").pos;
    let before = player_health(&mut sim);
    let mut opened = None;
    for _ in 0..90 {
        sim.teleport_player((at.x - 40.0, at.y));
        sim.step(AgentAction { interact: true, interact_held: true, ..crate::common::base() });
        sim.step(crate::common::base());
        opened = sim
            .world()
            .get_resource::<ambition_platformer2d::conversation::ActiveConversation>()
            .and_then(|active| active.conversations().find(|live| live.talker == Some(him)).map(|live| live.instance.node().to_string()));
        if opened.is_some() {
            break;
        }
    }
    assert_eq!(opened.as_deref(), Some(ambition_content::bosses::gnu_ton::AT_REST_DIALOGUE), "Interact beside him opens no talk with him");
    assert_eq!(player_health(&mut sim), before, "something hurt the player beside a yielded GNU-ton");
    assert_eq!(conductor_of(sim.world(), him).and_then(|view| view.finale), stopped, "a conductor still runs on him");
}
