//! The final boss's fight (`rhai/bossofthegame.rhai`): a player cuts his notes
//! and he misses them, enough mistakes put him down, and a player that stays
//! beside him is thrown off.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter};
use ambition_platformer2d::characters::actor::{BodyHealth, Invulnerability};
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::extension::sdk::{SchemaKey, Value};
use ambition_platformer2d::extension::BodyRecords;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::projectiles::LiveProjectile;
use bevy::prelude::{Entity, With};

const SHOW: SchemaKey = SchemaKey::new("ambition", "bossofthegame.show", 1);
/// The feet of a body on Full Stack's top or a truss.
const LANE: f32 = 608.0;

struct Fight {
    sim: Platformer2dSimHarness,
    boss: Entity,
    player: Entity,
}

#[derive(Clone, Copy, Debug)]
struct Show {
    mistakes: u32,
    broken: u32,
    flub_s: f32,
}

impl Fight {
    /// The practice stage, awake, with the player on the lane at `x`.
    fn new(check_distance: Option<usize>, x: f32) -> Self {
        let mut options = crate::common::fixed_60hz_room_options("hall_bossofthegame_stage");
        if let Some(distance) = check_distance {
            options = options.with_sync_test_rollback_settings(distance, 12);
        }
        let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
        sim.step_n(AgentAction::default(), 160);
        let world = sim.world_mut();
        let boss = world.query::<(Entity, &BossConfig)>().iter(world).find(|(_, config)| config.behavior.id == "bossofthegame").unwrap().0;
        let player = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
        world.get_mut::<BodyHealth>(player).unwrap().health.invulnerable.set(Invulnerability::SCRIPTED, true);
        sim.teleport_player((x, LANE - 24.0));
        sim.rebase_rollback_history().unwrap();
        Self { sim, boss, player }
    }

    fn show(&self) -> Show {
        let records = self.sim.world().get::<BodyRecords>(self.boss).unwrap();
        let values = records.get(&SHOW).expect("his show is on").values();
        let (Value::U32(mistakes), Value::U32(broken), Value::F32(flub_s)) = (&values[1], &values[2], &values[4]) else { panic!("{values:?}") };
        Show { mistakes: *mistakes, broken: *broken, flub_s: *flub_s }
    }

    fn at(&self, body: Entity) -> bevy::math::Vec2 {
        self.sim.world().get::<BodyKinematics>(body).unwrap().pos
    }

    fn resolve(&self) -> i32 {
        self.sim.world().get::<BodyHealth>(self.boss).unwrap().health.current
    }

    /// Whether a shot is in front of the player, near enough to cut.
    fn a_shot_comes(&mut self) -> bool {
        let me = self.at(self.player);
        let world = self.sim.world_mut();
        world.query_filtered::<&BodyKinematics, With<LiveProjectile>>().iter(world).any(|shot| {
            (shot.pos.y - me.y).abs() < 34.0 && (shot.pos.x - me.x).abs() < 74.0 && (me.x - shot.pos.x) * shot.vel.x > 0.0
        })
    }
}

/// Face him from the west truss, and cut what comes.
#[test]
fn a_player_that_cuts_his_notes_breaks_his_streak() {
    let mut fight = Fight::new(Some(1), 900.0);
    // A tap toward him, to face him.
    fight.sim.step(AgentAction { move_x: 1.0, ..Default::default() });
    let full = fight.resolve();
    let mut wait = 0;
    for _ in 0..60 * 45 {
        let swing = wait == 0 && fight.a_shot_comes();
        wait = if swing { 14 } else { (wait as i32 - 1).max(0) };
        fight.sim.step(AgentAction { attack: swing, attack_held: swing, ..Default::default() });
        let show = fight.show();
        if show.broken > 0 {
            assert!(show.mistakes >= 6, "{show:?}");
            assert_eq!(fight.resolve(), full, "no blow landed: the notes did it");
            assert!(show.flub_s > 3.0, "{show:?}");
            // He gets up by himself, and plays on.
            fight.sim.step_n(AgentAction::default(), 60 * 4);
            assert_eq!(fight.show().flub_s, 0.0);
            return;
        }
    }
    panic!("45 seconds of cuts did not break his streak: {:?}", fight.show());
}

/// A player that stands and swings at him is thrown off, and does not end the
/// fight from one place.
#[test]
fn a_player_that_stays_beside_him_is_thrown_off() {
    let mut fight = Fight::new(None, 1370.0);
    // The blast throws only a body that it can hit.
    let player = fight.player;
    fight.sim.world_mut().get_mut::<BodyHealth>(player).unwrap().health.invulnerable.set(Invulnerability::SCRIPTED, false);
    fight.sim.step(AgentAction { move_x: 1.0, ..Default::default() });
    let full = fight.resolve();
    let mut farthest: f32 = 0.0;
    for frame in 0..60 * 6 {
        let swing = frame % 16 == 0;
        fight.sim.step(AgentAction { attack: swing, attack_held: swing, ..Default::default() });
        farthest = farthest.max((fight.at(fight.player).x - fight.at(fight.boss).x).abs());
    }
    assert!(farthest > 180.0, "thrown {farthest} from him");
    let taken = full - fight.resolve();
    assert!(taken > 0 && taken < full / 3, "{taken} of {full} in six seconds");
}

/// The knee slide takes him to his other shoulder, and he stays on Full Stack.
#[test]
fn he_slides_from_one_shoulder_to_the_other() {
    let mut fight = Fight::new(None, 420.0);
    let home = fight.at(fight.boss).x;
    let (mut least, mut most) = (home, home);
    for _ in 0..60 * 20 {
        fight.sim.step(AgentAction::default());
        let at = fight.at(fight.boss);
        (least, most) = (least.min(at.x), most.max(at.x));
        let feet = at.y + fight.sim.world().get::<BodyKinematics>(fight.boss).unwrap().canonical_size.y * 0.5;
        assert!((feet - LANE).abs() < 3.0, "his feet are at {feet}");
    }
    assert!((home - most).abs() < 2.0 && (most - least - 280.0).abs() < 4.0, "from {least} to {most}");
}

/// At the end he plays one last solo. No blow reaches him until enough of its
/// notes are cut; then he is down, and a blow does.
#[test]
fn the_last_solo_is_beaten_by_cutting_it() {
    let mut fight = Fight::new(None, 900.0);
    fight.sim.step(AgentAction { move_x: 1.0, ..Default::default() });
    fight.sim.world_mut().get_mut::<BodyHealth>(fight.boss).unwrap().health.current = 8;
    let last = |fight: &Fight| {
        let records = fight.sim.world().get::<BodyRecords>(fight.boss).unwrap();
        matches!(records.get(&SHOW).unwrap().values()[17], Value::Bool(true))
    };
    let guarded = |fight: &Fight| fight.sim.world().get::<BodyHealth>(fight.boss).unwrap().health.invulnerable.any();
    let mut frames = 0;
    while !last(&fight) {
        fight.sim.step(AgentAction::default());
        frames += 1;
        assert!(frames < 60 * 20, "the last solo did not start: {:?}", fight.show());
    }
    let broken = fight.show().broken;
    let mut wait = 0;
    for _ in 0..60 * 60 {
        let swing = wait == 0 && fight.a_shot_comes();
        wait = if swing { 14 } else { (wait as i32 - 1).max(0) };
        fight.sim.step(AgentAction { attack: swing, attack_held: swing, ..Default::default() });
        if fight.show().broken > broken {
            assert_eq!(fight.resolve(), 8, "nothing but his mistakes hurt him");
            fight.sim.step_n(AgentAction::default(), 3);
            assert!(!guarded(&fight), "he is open once he is down");
            return;
        }
    }
    panic!("a minute of cuts did not beat the last solo: {:?}", fight.show());
}

/// The end of the show on the story's stage: he gets up, comes down off Full
/// Stack, and walks out through the green room's door.
#[test]
fn he_walks_out_to_the_green_room() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options("boss_main_stage")).unwrap();
    // A press every half second answers every line.
    let step = |sim: &mut Platformer2dSimHarness, frame: u32| {
        sim.step(AgentAction { confirm: frame % 30 == 0, ..Default::default() });
    };
    for frame in 0..60 * 12 {
        step(&mut sim, frame);
    }
    let world = sim.world_mut();
    let boss = world.query::<(Entity, &BossConfig)>().iter(world).find(|(_, config)| config.behavior.id == "bossofthegame").unwrap().0;
    let home = world.get::<BodyKinematics>(boss).unwrap().pos;
    world.get_mut::<BodyHealth>(boss).unwrap().health.current = 0;
    let _ = world.get_mut::<BossEncounter>(boss).unwrap().encounter.as_mut().expect("the show is on").kill();
    let mut farthest = home.x;
    for frame in 0..60 * 40 {
        step(&mut sim, frame);
        let world = sim.world();
        // A body that crosses into a room that is not live is despawned.
        let Some(body) = world.get::<BodyKinematics>(boss) else {
            assert!(farthest > 2400.0, "he left from {farthest}, not by the door");
            return;
        };
        farthest = farthest.max(body.pos.x);
    }
    panic!("he is still on the stage; he got from {home} to x {farthest}");
}
