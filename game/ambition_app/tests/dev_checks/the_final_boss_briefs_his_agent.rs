//! What comes before and after the final boss's fight on the story's stage: he
//! briefs Full Stack before the first chord, and when he has walked off, the
//! band is alive and will talk.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter, BossEncounterPhase};
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::combat::components::ActorInteraction;
use ambition_platformer2d::conversation::ActiveConversation;
use ambition_platformer2d::cutscene::ActiveCutscene;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::interaction::InteractionKind;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::sprite_sheet::character::PinnedRow;
use bevy::prelude::Entity;

fn stage() -> Platformer2dSimHarness {
    Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options("boss_main_stage")).unwrap()
}

/// The first phase he is in that is not `Dormant`, or `None`.
fn phase(sim: &mut Platformer2dSimHarness) -> Option<BossEncounterPhase> {
    let world = sim.world_mut();
    let phase = world.query::<&BossEncounter>().iter(world).next()?.encounter.as_ref()?.phase;
    (phase != BossEncounterPhase::Dormant).then_some(phase)
}

fn briefing(sim: &Platformer2dSimHarness) -> bool {
    sim.world().resource::<ActiveCutscene>().iter().any(|playing| playing.script_id() == "boss_vibe_kill")
}

/// The Yarn nodes that the bodies of the room talk with.
fn talkers(sim: &mut Platformer2dSimHarness) -> Vec<(String, Entity)> {
    let world = sim.world_mut();
    let mut nodes: Vec<_> = world
        .query::<(Entity, &ActorInteraction)>()
        .iter(world)
        .filter_map(|(body, talk)| match &talk.interactable.kind {
            InteractionKind::Npc { dialogue_id: Some(node), .. } => Some((node.clone(), body)),
            _ => None,
        })
        .collect();
    nodes.sort();
    nodes
}

/// He sleeps as a boss until the briefing is over, however long the player
/// reads, and then the fight begins.
#[test]
#[ignore = "dev check: run when you change the scenes round the final boss's fight"]
fn the_fight_waits_for_the_briefing() {
    let mut sim = stage();
    // Nobody answers: the lines stay up.
    sim.step_n(AgentAction::default(), 60 * 12);
    assert!(briefing(&sim));
    assert_eq!(phase(&mut sim), None, "he fights under his own briefing");
    let begun = (0..60 * 20).any(|frame| {
        sim.step(AgentAction { confirm: frame % 30 == 0, ..Default::default() });
        phase(&mut sim).is_some()
    });
    assert!(begun, "the briefing ended and he did not wake");
    assert!(!briefing(&sim));
}

/// Scout walks out over the crowd during the briefing and waits in front of
/// him, and has the stick again when the briefing ends.
#[test]
#[ignore = "dev check: run when you change the scenes round the final boss's fight"]
fn the_player_walks_up_to_him_while_he_talks() {
    use ambition_platformer2d::characters::control::CommandedMove;
    use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
    let at = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let (body, kin, walk) =
            world.query_filtered::<(Entity, &BodyKinematics, Option<&CommandedMove>), PrimaryPlayerOnly>().single(world).unwrap();
        (body, kin.pos, walk.is_some())
    };
    let mut sim = stage();
    let start = at(&mut sim).1;
    sim.step_n(AgentAction::default(), 60 * 10);
    assert!(briefing(&sim));
    let (_, there, _) = at(&mut sim);
    assert!((there.x - 900.0).abs() < 12.0, "from {start} to {there}");
    assert!((there.y - start.y).abs() < 2.0, "he stays on the truss: {start} to {there}");
    for frame in 0..60 * 20 {
        if !briefing(&sim) {
            break;
        }
        sim.step(AgentAction { confirm: frame % 30 == 0, ..Default::default() });
    }
    sim.step_n(AgentAction::default(), 2);
    assert!(!at(&mut sim).2, "the walk goes with the scene");
    sim.step_n(AgentAction { move_x: -1.0, ..Default::default() }, 30);
    assert!(at(&mut sim).1.x < there.x - 30.0, "the stick moves him again");
}

/// When he is beaten, the band rests: each of them talks, stands at the size
/// of its character, and Full Stack draws himself again. It is so on a later
/// visit too.
#[test]
#[ignore = "dev check: run when you change the scenes round the final boss's fight"]
fn the_band_talks_when_he_is_gone() {
    let mut sim = stage();
    for frame in 0..60 * 14 {
        sim.step(AgentAction { confirm: frame % 30 == 0, ..Default::default() });
    }
    assert!(talkers(&mut sim).is_empty(), "nobody talks in the fight: {:?}", talkers(&mut sim));
    let world = sim.world_mut();
    let boss = world.query::<(Entity, &BossConfig)>().iter(world).next().unwrap().0;
    let tall = world.get::<BodyKinematics>(boss).unwrap().size().y;
    assert!((tall - 92.15).abs() < 1.0, "he is 190 cm, which is 92 units: {tall}");
    world.get_mut::<BodyHealth>(boss).unwrap().health.current = 1;
    // The fighters are still there while he makes his exit, and none is doubled.
    let clauses = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        world.query::<&CharacterForm>().iter(world).filter(|worn| worn.id() == "npc_clause").count()
    };
    let mut frames = 0;
    let mut still_performing = true;
    while !sim.world().resource::<AmbitionGameSave>().data().flag("boss_band_rests") {
        sim.step(AgentAction { confirm: frames % 30 == 0, ..Default::default() });
        assert_eq!(clauses(&mut sim), 1, "Clause, {frames} ticks after the last blow");
        let world = sim.world_mut();
        still_performing = world
            .query::<(&CharacterForm, &PinnedRow)>()
            .iter(world)
            .any(|(worn, row)| ["npc_clause", "npc_wren", "npc_geppetto"].contains(&worn.id()) && row.is_pinned());
        frames += 1;
        assert!(frames < 60 * 60, "his exit did not end");
    }
    assert!(!still_performing, "a fighter holds the last row of the fight after he left");
    sim.step_n(AgentAction::default(), 60);
    assert_eq!(clauses(&mut sim), 1, "the resident took the fighter's place");
    let nodes = ["boss_band_clause", "boss_band_full_stack", "boss_band_geppetto", "boss_band_wren"];
    let after = talkers(&mut sim);
    assert_eq!(after.iter().map(|(node, _)| node.as_str()).collect::<Vec<_>>(), nodes);
    let stack = after[1].1;
    assert!(sim.world().get::<PinnedRow>(stack).is_none_or(|row| !row.is_pinned()), "Full Stack holds a row that nothing moves");
    // He stands behind the play, and a press in front of him opens his words.
    let at = sim.world().get::<BodyKinematics>(stack).unwrap().pos;
    sim.teleport_player((at.x - 60.0, 1088.0 - 24.0));
    sim.step_n(AgentAction::default(), 20);
    sim.step(AgentAction { interact: true, interact_held: true, ..Default::default() });
    sim.step_n(AgentAction::default(), 10);
    let talk = format!("{:?}", sim.world().resource::<ActiveConversation>().clone());
    assert!(talk.contains("full_stack"), "Interact in front of Full Stack: {talk}");
}

/// A body that stands on a giant's shoulders talks to the giant.
#[test]
#[ignore = "dev check: run when you change the scenes round the final boss's fight"]
fn a_giant_answers_from_under_your_feet() {
    let mut hall = crate::common::fixed_60hz_room_sim("hall_of_boss_characters");
    hall.step_n(AgentAction::default(), 60);
    for (giant, right) in [("npc_giant_gnu_whole", 250.0), ("npc_full_stack", 150.0)] {
        let world = hall.world_mut();
        let (at, half) = world
            .query::<(&CharacterForm, &BodyKinematics)>()
            .iter(world)
            .find(|(worn, _)| worn.id() == giant)
            .map(|(_, kin)| (kin.pos, kin.size().y / 2.0))
            .unwrap_or_else(|| panic!("the hall stands no {giant}"));
        hall.teleport_player((at.x + right, at.y - half - 40.0));
        hall.step_n(AgentAction::default(), 40);
        hall.step(AgentAction { interact: true, interact_held: true, ..Default::default() });
        hall.step_n(AgentAction::default(), 10);
        let who = giant.trim_start_matches("npc_").trim_end_matches("_whole");
        let talk = format!("{:?}", hall.world().resource::<ActiveConversation>().clone());
        assert!(talk.contains(who), "Interact on the shoulders of {giant}: {talk}");
        // Out of the talk, for the next giant.
        for frame in 0..60 * 8 {
            hall.step(AgentAction { confirm: frame % 20 == 0, ..Default::default() });
        }
    }
}
