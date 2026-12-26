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

/// Each owned room of the game has its owner in it, and a thing to break for
/// each price.
#[test]
fn every_price_is_of_a_thing_that_stands_there() {
    use ambition_platformer2d::lives::property::PropertyBook;
    let mut sim = room_with(WHISTLE, Default::default());
    let world = sim.world_mut();
    let specs = world.query::<&ambition_platformer2d::world::rooms::RoomSet>().single(world).unwrap().clone();
    for (id, property) in &sim.world().resource::<PropertyBook>().0 {
        let room = specs.rooms().iter().find(|room| room.id == *id).unwrap_or_else(|| panic!("no room `{id}`"));
        let placed = format!("{:?}", room.placements);
        assert!(placed.contains(&property.owner), "`{}` stands in `{id}`", property.owner);
        for thing in property.worth.keys() {
            assert!(placed.contains(thing.as_str()), "`{id}` has a `{thing}`");
        }
    }
}

/// The grocer goes out at ten. What breaks then goes on nobody's bill: she
/// finds it, and the player can own up.
#[test]
fn the_grocer_finds_what_broke_while_she_was_out() {
    use ambition_platformer2d::time::{DayClock, DayCycle};
    const SHOP: &str = "frontier_capital_lobby_arcade_grocer";
    const TILLY: &str = "npc_capital_grocer";
    let hour = |sim: &mut Sim, hour: f32| {
        let cycle = *sim.world().resource::<DayCycle>();
        *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, hour);
    };
    let there = |sim: &mut Sim| {
        let world = sim.world_mut();
        world.query::<&ambition_platformer2d::characters::actor::CharacterForm>().iter(world).any(|form| form.id() == TILLY)
    };
    let wonders = |sim: &Sim| {
        let ask = AuthoredAsk::new("test", "tilly");
        let answer = sim.world().resource::<ConditionCatalog>()
            .evaluate(sim.world(), &ConditionId::new("resident", "wonders_who"), &[AuthoredArg::Name(TILLY.into())], &ask);
        matches!(answer, ConditionOutcome::Satisfied)
    };
    let mut sim = room_with(SHOP, Default::default());
    hour(&mut sim, 10.2);
    for _ in 0..60 * 20 {
        if !there(&mut sim) { break }
        sim.step(base());
    }
    assert!(!there(&mut sim), "she has gone to the market");
    smash(&mut sim, &format!("{SHOP}_jars"));
    let (_, me) = player(&mut sim);
    assert_eq!(owed(sim.world(), TILLY, &me), 0, "nobody saw it");
    assert!(!wonders(&sim));
    // Her walk to the market and back takes a minute. On a new morning she is
    // at the counter, with the day before in the ledger.
    let day_before = serde_json::to_value(save(&mut sim)).unwrap();
    let mut morning = serde_json::to_value(ambition_platformer2d::session::AmbitionGameSaveData::default()).unwrap();
    morning["durable_sections"] = serde_json::json!({ "actor.property_owed": day_before["durable_sections"]["actor.property_owed"] });
    let morning = serde_json::from_value(morning).unwrap();
    drop(sim);
    let mut sim = room_with(SHOP, morning);
    sim.step_n(base(), 60 * 3);
    assert!(there(&mut sim) && wonders(&sim), "she is back, and has found it");
    let args = vec![AuthoredArg::Name(TILLY.into()), AuthoredArg::Reference(me.clone())];
    sim.world_mut().write_message(RunAuthoredCommand::new(CommandId::new("resident", "own_up"), args, AuthoredAsk::new("test", "tilly")));
    sim.step_n(base(), 2);
    assert_eq!((owed(sim.world(), TILLY, &me), wonders(&sim)), (3, false));
}
