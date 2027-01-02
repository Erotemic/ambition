#![cfg(feature = "rl_sim")]
//! The whole trip to the salt mine with the player's own inputs and live
//! enemies: the inn, the road, the vermin, the key, the chained door, the
//! drop, three carrots, the bars, the seam and the way out to the forest. It
//! is played alone and with the party, and the party costs no time.

use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter};
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::held_items::LooseProp;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::sprite_sheet::character::PinnedRow;
use bevy::prelude::{Entity, World};

use crate::common::scenario::Scenario;
use crate::common::walk::{fight, the_base_kit, the_player, the_players_room_id, walk_through, walk_to, Pad, Press, Walker};
use crate::hobford_expedition::{flag_in, PARTY};

const SLUG: &str = "intro_salt_run_great_slug";
const ROAD: [&str; 7] = ["intro_hobford", "hobford_lower_meadow", "intro_high_meadow", "intro_woods", "intro_wake_room", "intro_salt_adit", "intro_salt_run"];
const PIT_FLOOR: f32 = 528.0;
/// The walk may cost this many ticks more with company (3 s).
const COMPANY_MAY_COST: usize = 180;

/// The pad, with a count of its ticks and of the player's deaths.
struct Trip<'a> {
    pad: Pad<'a>,
    ticks: usize,
    deaths: usize,
    lowest: i32,
}

impl Walker for Trip<'_> {
    fn world(&self) -> &World { self.pad.world() }
    fn world_mut(&mut self) -> &mut World { self.pad.world_mut() }
    fn step(&mut self, press: Press) {
        self.ticks += 1;
        self.pad.step(press);
        let player = the_player(self.world_mut());
        let health = self.world().get::<BodyHealth>(player).map_or(0, |health| health.current());
        self.deaths += usize::from(health <= 0 && self.lowest > 0);
        self.lowest = self.lowest.min(health);
    }
}

impl Trip<'_> {
    fn player(&mut self) -> Entity { the_player(self.world_mut()) }
    fn body(&mut self) -> ae::BodyKinematics {
        let player = self.player();
        *self.world().get::<ae::BodyKinematics>(player).expect("the player has a body")
    }
    fn wait(&mut self, ticks: usize) { for _ in 0..ticks { self.step(Press::default()); } }
    fn interact(&mut self) {
        for held in [true, true, false] { self.step(Press { interact: held, ..Press::default() }); }
        self.wait(20);
    }
    fn party_near(&mut self) -> Vec<String> {
        let player = self.player();
        let room = the_players_room_id(self.world(), player);
        let world = self.world_mut();
        let bodies: Vec<_> = world.query::<(Entity, &CharacterForm, &ae::BodyKinematics)>().iter(world)
            .filter(|(_, form, _)| PARTY.contains(&form.id())).map(|(e, form, kin)| (e, form.id().to_owned(), kin.pos)).collect();
        bodies.into_iter().filter(|(e, ..)| the_players_room_id(world, *e) == room)
            .map(|(_, who, at)| format!("{} {:.0},{:.0}", who.trim_start_matches("npc_"), at.x, at.y)).collect()
    }
}

fn start(with_party: bool) -> ambition_app::Platformer2dSimHarness {
    let mut scene = Scenario::in_room("hobford_plough");
    the_base_kit(&mut Pad::new(&mut scene.sim));
    crate::hobford_expedition::set_hour(scene.sim.world_mut(), 6.0);
    scene.sim.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag("intro_wake_seen", true);
    if with_party {
        scene.run("expedition.start salt_mine_check").unwrap();
        let player = the_player(scene.sim.world_mut());
        let who = scene.sim.world().get::<CharacterForm>(player).unwrap().id().to_owned();
        scene.run(&format!("expedition.join salt_mine_check {who}")).unwrap();
        scene.until("expedition.approaching salt_mine_check", 10.0).unwrap();
    }
    scene.sim
}

fn vermin(world: &World, body: Entity) -> bool {
    world.get::<CharacterForm>(body).is_some_and(|form| match form.id() {
        "giant_rat" | "plague_rat" | "salt_elemental" => true,
        // On the roof it is out of reach.
        "giant_spider" => world.get::<ae::BodyKinematics>(body).is_some_and(|kin| kin.pos.y > 330.0),
        _ => false,
    })
}

/// The place and the vertical half of the slug, until it is calm.
fn the_slug(world: &mut World) -> Option<(ae::Vec2, i32, String)> {
    world.query::<(&BossConfig, &BossEncounter, &ae::BodyKinematics, &BodyHealth)>().iter(world)
        .find(|(config, ..)| config.id == SLUG)
        .map(|(_, boss, kin, health)| (kin.pos, health.current(), format!("{:?}", boss.encounter_phase())))
}

fn calm(world: &World) -> bool {
    world.resource::<AmbitionGameSave>().data().boss_is_cleared(SLUG)
}

/// Cut the carrots one after the other. Stand under the root that is farthest
/// from the slug, jump and strike up. Jump over the slug when it comes near.
fn feed_the_slug(trip: &mut Trip) {
    let began = trip.ticks;
    let mut aim: Option<f32> = None;
    let mut cut_at = None;
    let mut told = String::new();
    let mut on_floor = 0;
    while !calm(trip.world()) {
        assert!(trip.ticks - began < 60 * 150, "the slug is not calm after 150 s: {:?}, {told}", the_slug(trip.world_mut()));
        let me = trip.body();
        let Some((slug, hp, phase)) = the_slug(trip.world_mut()) else { trip.wait(1); continue };
        if phase != told {
            let party = trip.party_near();
            eprintln!("  slug {phase} hp {hp} at {:.0}, tick {} of the fight; party {party:?}", slug.x, trip.ticks - began);
            told = phase;
        }
        let world = trip.world_mut();
        let (mut hung, mut loose) = (Vec::new(), 0);
        for (prop, kin) in world.query::<(&LooseProp, &ae::BodyKinematics)>().iter(world) {
            if prop.hung { hung.push(kin.pos.x) } else { loose += 1 }
        }
        let player = trip.player();
        let on_ground = trip.world().get::<ae::BodyGroundState>(player).is_some_and(|ground| ground.on_ground);
        // A cut carrot is eaten before the next one is cut.
        if loose > 0 { cut_at = Some(trip.ticks); }
        if loose != on_floor {
            eprintln!("    tick {}: {loose} loose, {} hung, slug {:.0} hp {hp}", trip.ticks - began, hung.len(), slug.x);
            on_floor = loose;
        }
        let wait = loose > 0 || cut_at.is_some_and(|at| trip.ticks - at < 90);
        // A dazed slug is an opening: go past it.
        let world = trip.world_mut();
        let harmless = world.query::<(&BossConfig, &PinnedRow)>().iter(world)
            .any(|(config, pin)| config.id == SLUG && pin.rows.first().is_some_and(|row| row == "dazed"));
        let near = !harmless && (slug.x - me.pos.x).abs() < 210.0;
        if near && on_ground && me.pos.y > 430.0 {
            // Jump over it, away from the closer wall.
            let away = if me.pos.x < 420.0 { 1.0 } else if me.pos.x > 1380.0 { -1.0 } else { (me.pos.x - slug.x).signum() };
            let over = away * (slug.x - me.pos.x) > 0.0;
            for tick in 0..if over { 44 } else { 12 } {
                trip.step(Press { axis: away, jump_pressed: over && tick == 0, jump_held: over && tick < 30, ..Press::default() });
            }
            aim = None;
            continue;
        }
        let goal = if wait {
            // Stand clear of the meal.
            if slug.x > 850.0 { 300.0 } else { 1400.0 }
        } else {
            *aim.get_or_insert_with(|| hung.iter().copied()
                .max_by(|a, b| (a - slug.x).abs().total_cmp(&(b - slug.x).abs())).unwrap_or(1400.0))
        };
        let off = goal - me.pos.x;
        if !wait && off.abs() < 10.0 && on_ground {
            for tick in 0..50 {
                trip.step(Press { up: true, jump_pressed: tick == 0, jump_held: tick < 24, attack: tick == 8, ..Press::default() });
            }
            aim = None;
            continue;
        }
        trip.step(Press { axis: if off.abs() < 10.0 { 0.0 } else if off.abs() < 30.0 { 0.35 * off.signum() } else { off.signum() }, ..Press::default() });
    }
}

/// Play the trip. Answers the tick of each stage.
fn play(with_party: bool) -> Vec<(&'static str, usize)> {
    let mut sim = start(with_party);
    let mut trip = Trip { pad: Pad::new(&mut sim), ticks: 0, deaths: 0, lowest: i32::MAX };
    let mut stages = Vec::new();
    let mut stage = |trip: &mut Trip, name: &'static str| {
        let party = trip.party_near();
        eprintln!("[{}] {name} at {} ({:.1} s), lowest health {}, party {party:?}", if with_party { "party" } else { "alone" },
            trip.ticks, trip.ticks as f32 / 60.0, trip.lowest);
        stages.push((name, trip.ticks));
    };
    for room in ROAD {
        walk_through(&mut trip, room).unwrap_or_else(|why| panic!("to {room}: {why}"));
    }
    stage(&mut trip, "the mine");
    fight(&mut trip, vermin, |world| {
        // The last of them is the plague rat, by the chest.
        let mut all = world.try_query::<(Entity, &CharacterForm, &BodyHealth)>().unwrap();
        !all.iter(world).any(|(body, _, health)| health.alive() && vermin(world, body))
    }, ae::Vec2::new(3700.0, 374.0), 60 * 120).unwrap_or_else(|why| panic!("the vermin: {why}"));
    stage(&mut trip, "the vermin are dead");
    walk_to(&mut trip, ae::Vec2::new(3936.0, 374.0)).unwrap();
    trip.interact();
    trip.wait(60);
    stage(&mut trip, "the key");
    walk_through(&mut trip, "intro_salt_cavern").unwrap_or_else(|why| panic!("the chained door: {why}"));
    stage(&mut trip, "the gallery");
    walk_to(&mut trip, ae::Vec2::new(420.0, PIT_FLOOR - 24.0)).unwrap_or_else(|why| panic!("the drop: {why}"));
    stage(&mut trip, "the pit");
    feed_the_slug(&mut trip);
    // The bars go up when the slug lies down.
    for _ in 0..600 {
        if !super::the_fantasy_country::gate_stands(trip.world_mut(), "salt_cavern_bars") { break; }
        trip.wait(1);
    }
    stage(&mut trip, "the slug is calm");
    walk_through(&mut trip, "intro_salt_roots").unwrap_or_else(|why| panic!("the bars: {why}"));
    walk_to(&mut trip, ae::Vec2::new(600.0, 170.0)).unwrap();
    stage(&mut trip, "the seam");
    if with_party {
        the_wage(&mut trip);
        stage(&mut trip, "the wage");
    }
    walk_through(&mut trip, "hobford_ga_viaduct").unwrap_or_else(|why| panic!("the forest exit: {why}"));
    stage(&mut trip, "the forest");
    assert_eq!(trip.deaths, 0, "the trip is played without a death");
    stages
}

/// Talk to Duckworth at the seam, and answer until he has paid.
fn the_wage(trip: &mut Trip) {
    let player = trip.player();
    let coins = |trip: &Trip| trip.world().get::<ambition_platformer2d::characters::actor::BodyWallet>(player).map_or(0, |purse| purse.balance);
    let before = coins(trip);
    for _ in 0..60 * 40 {
        if flag_in(trip.world(), "until_rest.salt_mine_wage") { break; }
        let world = trip.world_mut();
        let Some((body, kin)) = world.query::<(Entity, &CharacterForm, &ae::BodyKinematics)>().iter(world)
            .find(|(_, form, _)| form.id() == "npc_hobford_duckworth").map(|(body, _, kin)| (body, *kin)) else { trip.wait(1); continue };
        if the_players_room_id(trip.world(), body) != "intro_salt_roots" { trip.wait(1); continue }
        // Go to his side, past the others, and speak to him when he stands.
        let off = kin.pos.x + 18.0 - trip.body().pos.x;
        if off.abs() > 12.0 {
            trip.step(Press { axis: off.signum(), ..Press::default() });
            continue;
        }
        if kin.vel.x.abs() > 20.0 { trip.wait(1); continue }
        trip.interact();
        let talk = trip.world().resource::<ambition_platformer2d::dialog::DialogState>();
        eprintln!("  at {} Scout speaks: {} says {:?}", trip.ticks, talk.speaker_character_id(), talk.body());
        // The pad has no menu button: press the talk's own. The first answer
        // stays in the party.
        for tick in 0..600 {
            if tick % 20 == 0 {
                let mut talk = trip.world_mut().resource_mut::<ambition_platformer2d::dialog::DialogState>();
                if !talk.active() { break; }
                talk.confirm_or_advance();
            }
            trip.step(Press::default());
        }
    }
    assert!(flag_in(trip.world(), "until_rest.salt_mine_wage"), "Duckworth did not pay: {:?}", trip.party_near());
    assert_eq!(coins(trip), before + 5);
}

#[test]
#[ignore = "dev check: run when you change the salt mine, its party or its fight"]
fn the_salt_mine_is_played_from_the_inn_to_the_forest_alone_and_with_the_party() {
    // One after the other: two sessions at one time need too much memory.
    let alone = if std::env::var_os("AMBITION_TRIP_PARTY_ONLY").is_some_and(|value| !value.is_empty()) { Vec::new() } else { play(false) };
    let together = play(true);
    if alone.is_empty() { return; }
    let at = |stages: &[(&str, usize)], name: &str| stages.iter().find(|(stage, _)| *stage == name).unwrap().1;
    for (name, tick) in &alone {
        eprintln!("{name}: alone {tick}, with the party {}", at(&together, name));
    }
    let (solo, company) = (at(&alone, "the seam"), at(&together, "the seam"));
    assert!(company <= solo + COMPANY_MAY_COST, "company costs {} ticks", company - solo);
}
