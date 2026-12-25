//! Mae sees what a player breaks at the Wet Whistle and keeps a bill, which
//! saves, and which the player pays or works off.

use ambition_platformer2d::{
    authored_logic::{AuthoredArg, AuthoredAsk, CommandId, ConditionCatalog, ConditionId, ConditionOutcome, RunAuthoredCommand},
    breakables::BreakableFeature,
    characters::{actor::BodyWallet, control::DrivingParticipant},
    combat::{
        components::{CenteredAabb, FeatureId},
        events::{HitEvent, HitMode, HitSource, HitTarget},
    },
    lives::property::owed,
    platformer::sim_id::SimId,
};
use bevy::prelude::{Entity, With};

use crate::common::base;
use crate::the_gate_network::{room_with, save};

const WHISTLE: &str = "frontier_wet_whistle";
const MAE: &str = "npc_frontier_barkeep";
type Sim = ambition_app::Platformer2dSimHarness;

fn player(sim: &mut Sim) -> (Entity, SimId) {
    let world = sim.world_mut();
    let (body, id) = world.query_filtered::<(Entity, &SimId), With<DrivingParticipant>>().single(world).unwrap();
    (body, id.clone())
}

/// Break the prop whose id starts with `name`, with a blow of the player.
fn smash(sim: &mut Sim, name: &str) {
    let (attacker, _) = player(sim);
    let world = sim.world_mut();
    let (prop, volume) = world.query::<(Entity, &FeatureId, &CenteredAabb, &BreakableFeature)>().iter(world)
        .find(|(_, id, _, prop)| id.as_str().starts_with(name) && !prop.broken())
        .map(|(entity, _, bounds, _)| (entity, bounds.aabb()))
        .unwrap_or_else(|| panic!("no whole `{name}` in the saloon"));
    world.write_message(HitEvent {
        origin: None,
        properties: Default::default(),
        contact: None,
        volume: volume.into(),
        pieces: Vec::new(),
        damage: 9,
        source: HitSource::Melee,
        attacker: Some(attacker),
        room: None,
        target: HitTarget::Feature(prop),
        mode: HitMode::Knockback,
        knockback: None,
        status: None,
        ignored_targets: Vec::new(),
        strike_sfx: None,
        attacker_move_instance: None,
    });
    sim.step_n(base(), 3);
    assert!(sim.world().get::<BreakableFeature>(prop).is_none_or(BreakableFeature::broken), "`{name}` breaks");
}

fn bill(sim: &mut Sim) -> i32 {
    let (_, id) = player(sim);
    owed(sim.world(), MAE, &id)
}

fn mae_and(who: SimId) -> Vec<AuthoredArg> {
    vec![AuthoredArg::Name(MAE.into()), AuthoredArg::Reference(who)]
}

fn holds(sim: &mut Sim, question: &str) -> bool {
    let (_, id) = player(sim);
    let ask = AuthoredAsk::new("test", "mae");
    let answer = sim.world().resource::<ConditionCatalog>()
        .evaluate(sim.world(), &ConditionId::new("resident", question), &mae_and(id), &ask);
    matches!(answer, ConditionOutcome::Satisfied)
}

fn run(sim: &mut Sim, command: &str) {
    let (_, id) = player(sim);
    let ask = AuthoredAsk::new("test", "mae");
    sim.world_mut().write_message(RunAuthoredCommand::new(CommandId::new("resident", command), mae_and(id), ask));
    sim.step_n(base(), 2);
}

/// The mirror is past her patience: she puts the player in the street, once
/// for a bill, and the player can go back in and settle it.
#[test]
fn mae_throws_out_who_breaks_the_mirror() {
    let mut sim = room_with(WHISTLE, Default::default());
    smash(&mut sim, "whistle_mirror");
    assert!(holds(&mut sim, "out_of_patience"));
    for frame in 0..60 * 20 {
        if sim.observation().active_room == "frontier_main_street" && save(&mut sim).flag("west_landed_in_the_street") {
            break;
        }
        sim.step(ambition_app::AgentAction { confirm: frame % 10 == 0, ..base() });
    }
    assert_eq!(sim.observation().active_room, "frontier_main_street");
    for frame in 0..60 * 6 {
        sim.step(ambition_app::AgentAction { confirm: frame % 10 == 0, ..base() });
    }
    assert!(sim.observation().player_pos.0 > 416.0 + 80.0, "thrown clear of the door: {:?}", sim.observation().player_pos);
    // Back in: she does not do it twice.
    let saved = save(&mut sim);
    drop(sim);
    let mut sim = room_with(WHISTLE, saved);
    sim.step_n(base(), 60 * 4);
    assert_eq!((sim.observation().active_room.as_str(), bill(&mut sim)), (WHISTLE, 40));
    run(&mut sim, "forgive");
    assert!(!holds(&mut sim, "out_of_patience"));
}

#[test]
fn mae_keeps_a_bill_and_takes_payment_or_work() {
    let mut sim = room_with(WHISTLE, Default::default());
    smash(&mut sim, "whistle_marshal_portrait");
    assert_eq!(bill(&mut sim), 0, "nobody is charged for the Marshal's picture");
    smash(&mut sim, "whistle_mug");
    smash(&mut sim, "whistle_mug");
    assert_eq!(bill(&mut sim), 2);
    assert!(holds(&mut sim, "is_owed") && !holds(&mut sim, "bars"));
    smash(&mut sim, "whistle_mirror");
    assert_eq!(bill(&mut sim), 42);
    assert!(holds(&mut sim, "bars"));

    // The save keeps it. She has thrown the player out already.
    let mut saved = save(&mut sim);
    saved.set_flag("west_thrown_out", true);
    saved.set_flag("west_landed_in_the_street", true);
    drop(sim);
    let mut sim = room_with(WHISTLE, saved.clone());
    assert_eq!(bill(&mut sim), 42);

    // Money pays it, when there is enough.
    let (body, _) = player(&mut sim);
    sim.world_mut().get_mut::<BodyWallet>(body).unwrap().balance = 41;
    assert!(!holds(&mut sim, "can_settle"));
    run(&mut sim, "settle");
    assert_eq!((bill(&mut sim), sim.world().get::<BodyWallet>(body).unwrap().balance), (42, 41), "she takes no part of it");
    sim.world_mut().get_mut::<BodyWallet>(body).unwrap().balance = 50;
    run(&mut sim, "settle");
    assert_eq!((bill(&mut sim), sim.world().get::<BodyWallet>(body).unwrap().balance), (0, 8));
    drop(sim);

    // And so does work.
    let mut sim = room_with(WHISTLE, saved);
    run(&mut sim, "forgive");
    assert_eq!(bill(&mut sim), 0);
    drop(sim);

    // The brawl of the date goes on nobody's bill.
    let mut brawl = ambition_platformer2d::session::AmbitionGameSaveData::default();
    brawl.set_flag("west_whistle_fight", true);
    let mut sim = room_with(WHISTLE, brawl);
    smash(&mut sim, "whistle_mug");
    assert_eq!(bill(&mut sim), 0);
}
