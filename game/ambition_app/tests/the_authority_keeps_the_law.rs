//! The baggage clerk must see the theft. The bill follows the opener.
#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::{
    authored_logic::{AuthoredArg, AuthoredAsk, CommandId, RunAuthoredCommand},
    characters::{actor::CharacterForm, control::DrivingParticipant},
    combat::components::{CenteredAabb, FeatureName},
    engine_core::BodyKinematics,
    lives::law::LawLedger,
    platformer::sim_id::SimId,
    world_items::containers::{ChestFeature, Opened},
};
use bevy::prelude::{Entity, With};

use crate::common::base;
use crate::the_gate_network::{room, room_id, room_with, save};

const HALL: &str = "authority_concourse";
const LAW: &str = "gate_authority";
type Sim = Platformer2dSimHarness;

fn player(sim: &mut Sim) -> SimId {
    let w = sim.world_mut();
    w.query_filtered::<&SimId, With<DrivingParticipant>>()
        .single(w)
        .unwrap()
        .clone()
}

fn fine(sim: &mut Sim) -> i32 {
    let who = player(sim);
    sim.world().resource::<LawLedger>().owed(LAW, &who)
}

fn take_bag(facing: f32) -> Sim {
    let mut sim = room(HALL);
    let w = sim.world_mut();
    let (bag, at) = w
        .query_filtered::<(Entity, &FeatureName, &CenteredAabb), With<ChestFeature>>()
        .iter(w)
        .find(|(_, name, _)| name.0.as_str() == "a bag that is not yours")
        .map(|(body, _, bounds)| (body, bounds.center))
        .unwrap();
    sim.teleport_player((at.x, at.y));
    sim.step(base());
    let w = sim.world_mut();
    let (_, mut clerk) = w
        .query::<(&CharacterForm, &mut BodyKinematics)>()
        .iter_mut(w)
        .find(|(form, _)| form.id() == "npc_authority_baggage")
        .unwrap();
    clerk.facing = facing;
    sim.step(AgentAction {
        interact: true,
        ..base()
    });
    sim.step_n(base(), 2);
    assert!(sim.world().get::<Opened>(bag).is_some());
    sim
}

fn choose(sim: &mut Sim, verb: &'static str) {
    let who = player(sim);
    sim.world_mut().write_message(RunAuthoredCommand::new(
        CommandId::new("law", verb),
        vec![AuthoredArg::Name(LAW.into()), AuthoredArg::Reference(who)],
        AuthoredAsk::new("test", verb),
    ));
    sim.step_n(base(), 3);
}

#[test]
fn the_clerk_has_to_see_the_theft() {
    assert_eq!(fine(&mut take_bag(-1.0)), 0);
    let mut seen = take_bag(1.0);
    assert_eq!(fine(&mut seen), 50);
    let mut loaded = room_with(HALL, save(&mut seen));
    assert_eq!(fine(&mut loaded), 50);
    choose(&mut loaded, "let_off");
    assert_eq!(fine(&mut loaded), 0);
}

#[test]
fn a_sentence_returns_the_offender_to_the_plaza() {
    let mut sim = take_bag(1.0);
    choose(&mut sim, "jail");
    sim.step_n(base(), 100);
    assert_eq!(room_id(&mut sim), "authority_holding");
    assert_eq!(fine(&mut sim), 50);
    let mut sim = room_with("authority_holding", save(&mut sim));
    choose(&mut sim, "serve");
    sim.step_n(base(), 100);
    assert_eq!(room_id(&mut sim), "authority_plaza");
    assert_eq!(fine(&mut sim), 0);
}

#[test]
fn the_bars_hold_but_one_blow_opens_the_baggage_vent() {
    let cell = "authority_holding";
    let mut sim = take_bag(1.0);
    choose(&mut sim, "jail");
    sim.step_n(base(), 100);
    assert_eq!(room_id(&mut sim), cell);
    sim.step_n(
        AgentAction {
            move_x: -1.,
            ..base()
        },
        90,
    );
    let left = sim.observation().player_pos.0;
    assert!(
        left > 656. && left < 715.,
        "the bars stop the walk at {left}"
    );
    let walk = AgentAction {
        move_x: 1.,
        ..base()
    };
    sim.step_n(walk, 175);
    let right = sim.observation().player_pos.0;
    assert_eq!(room_id(&mut sim), cell);
    assert!(
        right > 1030. && right < 1090.,
        "the grate stops the walk at {right}"
    );
    sim.step(AgentAction {
        attack: true,
        ..base()
    });
    for _ in 0..180 {
        sim.step(walk);
        if room_id(&mut sim) == HALL {
            sim.step_n(base(), 10);
            assert_eq!(fine(&mut sim), 60);
            return;
        }
    }
    panic!(
        "the vent did not open at {:?}",
        sim.observation().player_pos
    );
}

fn driver(sim: &mut Sim) -> Entity {
    let w = sim.world_mut();
    w.query_filtered::<Entity, With<DrivingParticipant>>()
        .single(w)
        .unwrap()
}

#[test]
fn payment_takes_the_whole_fine_once() {
    use ambition_platformer2d::characters::actor::BodyWallet;
    let mut sim = take_bag(1.);
    let body = driver(&mut sim);
    sim.world_mut().get_mut::<BodyWallet>(body).unwrap().balance = 49;
    choose(&mut sim, "pay");
    assert_eq!(fine(&mut sim), 50);
    assert_eq!(sim.world().get::<BodyWallet>(body).unwrap().balance, 49);
    sim.world_mut().get_mut::<BodyWallet>(body).unwrap().balance = 120;
    choose(&mut sim, "pay");
    choose(&mut sim, "pay");
    assert_eq!(fine(&mut sim), 0);
    assert_eq!(sim.world().get::<BodyWallet>(body).unwrap().balance, 70);
}

#[test]
fn a_lethal_blow_during_resistance_ends_in_custody() {
    use ambition_platformer2d::{
        characters::actor::{BodyCombat, BodyHealth, BodyWallet},
        combat::events::{
            HitEvent, HitMode, HitSource, HitTarget, PendingPlayerHitEvents, StagedPlayerHit,
        },
        engine_core as ae,
    };
    let mut sim = take_bag(1.);
    choose(&mut sim, "resist");
    assert_eq!(fine(&mut sim), 70);
    let player = driver(&mut sim);
    sim.world_mut()
        .get_mut::<BodyHealth>(player)
        .unwrap()
        .health
        .current = 3;
    sim.world_mut()
        .get_mut::<BodyCombat>(player)
        .unwrap()
        .damage_invuln_timer = 0.;
    sim.world_mut()
        .get_mut::<BodyWallet>(player)
        .unwrap()
        .balance = 80;
    sim.world_mut()
        .resource_mut::<PendingPlayerHitEvents>()
        .0
        .push(StagedPlayerHit {
            reaction_replaced: false,
            event: HitEvent {
                status: None,
                origin: None,
                properties: Default::default(),
                contact: None,
                pieces: Vec::new(),
                strike_sfx: None,
                volume: ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::splat(8.0)).into(),
                damage: 5,
                source: HitSource::Melee,
                attacker: None,
                room: None,
                target: HitTarget::Body(player),
                mode: HitMode::Knockback,
                knockback: None,
                ignored_targets: Vec::new(),
                attacker_move_instance: None,
            },
            attacker_id: None,
            victim_id: None,
        });

    sim.step_n(base(), 100);
    assert_eq!(room_id(&mut sim), "authority_holding");
    let body = driver(&mut sim);
    assert_eq!(sim.world().get::<BodyWallet>(body).unwrap().balance, 80);
    assert!(sim.world().get::<BodyHealth>(body).unwrap().current() > 1);
    assert_eq!(fine(&mut sim), 70);
}

#[test]
fn the_guard_challenges_the_offender_even_with_a_closer_listener() {
    use crate::a_playthrough_of_the_persistent_world::join_the_second_seat;
    use crate::alices_reading_reaches_bob::npc;
    use crate::common::world::{a_session_accepting_joins_in, stand_body_at};
    use ambition_platformer2d::conversation::ActiveConversation;

    let mut app = a_session_accepting_joins_in(HALL);
    let second = join_the_second_seat(&mut app);
    let first = crate::neighbor_prefetch_prepares_rooms::alice(&mut app);
    let guard = npc(&mut app, "npc_authority_soldier_female");
    let k = app.world().get::<BodyKinematics>(guard).unwrap();
    let at = k.pos;
    let side = ambition_platformer2d::engine_core::Vec2::new(k.facing.signum(), 0.);
    stand_body_at(&mut app, first, at + side * 30.);
    stand_body_at(&mut app, second, at + side * 100.);
    let who = app.world().get::<SimId>(second).unwrap().clone();
    app.world_mut().write_message(RunAuthoredCommand::new(
        CommandId::new("law", "report"),
        vec![
            AuthoredArg::Name(LAW.into()),
            AuthoredArg::Reference(who),
            AuthoredArg::Name("resisting".into()),
        ],
        AuthoredAsk::new("test", "challenge"),
    ));
    for _ in 0..150 {
        app.update();
        let talk = app.world().resource::<ActiveConversation>();
        if talk.of_body(guard).is_some() {
            assert!(talk.of_body(second).is_some());
            assert!(talk.of_body(first).is_none());
            return;
        }
    }
    panic!("the guard did not challenge the offender");
}
