//! Fight discovery: run a boss fight headlessly and say what happens in it, in
//! numbers.
//!
//! A fight is MEASURED before it is polished. This drives the player against a
//! boss in its real arena under a few policies (stand still, random input, a
//! scripted aggressor, the fighter brain at three levels), records every tick through the one combat serializer
//! ([`CombatObservation`]), and writes:
//!
//! * a CHOREOGRAPHY — the boss's beats in order: the move, its telegraph, its
//!   strike, and the rest that follows. Read off [`BossAttackState`], the boss's
//!   published live move, so it describes any pattern- or conductor-driven boss
//!   that publishes one, not only GNU-ton;
//! * a `FightReport`-shaped summary (`docs/planning/engine/boss-design.md` §4):
//!   outcome, time to kill, hits taken and which move dealt them, threat
//!   density per phase, punish windows against punishes landed, and dead time;
//! * FINDINGS — the holes those numbers point at, each naming the rule it
//!   applies. They are prompts for a designer, not a verdict: the bands are
//!   first guesses until a fight Jon rates calibrates them.
//!
//! ⛔ Nothing here resolves a volume. Threat and punishability come from the
//! observation rows, which come from `CombatGeometryView`; health and the live
//! move are read off the components the game itself reads.
//!
//! ```text
//! cargo run -p ambition_app_tools --features game --release --bin fight_discovery -- \
//!     --room gnu_ton_arena [--policy all|sandbag|random|aggressor|fighters] \
//!     [--seconds 180] [--seeds 2] [--out target/fight_discovery]
//! ```

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{BufWriter, Write as _};
use std::path::PathBuf;

use ambition_app::rl_sim::{
    ambition_sim_composition, AgentAction, AgentObservation, Platformer2dSimHarness,
    Platformer2dSimHarnessOptions, TimestepMode,
};
use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter, ConductedSequence};
use ambition_platformer2d::characters::brain::boss_pattern::BossEncounterPhase;
use ambition_platformer2d::characters::actor::{BodyHealth, LimbRig};
use ambition_platformer2d::mount::RidingOn;
use ambition_platformer2d::characters::brain::{BossAttackProfile, BossAttackState};
use ambition_platformer2d::combat::events::{HitEvent, HitTarget};
use ambition_platformer2d::damage::BodyHitResolved;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::runtime::InputStreamRecorder;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::portal::{PlacedPortal, PortalBodyTransited, PortalRooms, PortalTransfer};
use bevy::ecs::{message::MessageCursor, system::SystemState};
use ambition_sim_harness::combat_observation::{sim_id_of, CombatObservation, ScenarioRoles};
use ambition_platformer2d::actor::{SpawnActorKind, SpawnActorRequest};
use ambition_platformer2d::characters::actor::{ActorFaction, BodyCombat, CharacterForm};
use ambition_platformer2d::characters::brain::fighter::{FighterBrainProfile, FighterCfg, FighterState};
use ambition_platformer2d::characters::brain::{AssignedBrain, Brain, StateMachineCfg};
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::combat::death_rules::OutOfPlay;
use ambition_platformer2d::cutscene::ActiveCutscene;
use ambition_platformer2d::combat::feel::FeelTuning;
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use bevy::prelude::{Entity, World};

const DT: f32 = 1.0 / 60.0;
/// The rungs that `--policy fighters` climbs: a beginner, a regular and an expert.
const FIGHTER_LEVELS: [u8; 3] = [2, 5, 9];

// ── Options ──────────────────────────────────────────────────────────────────

struct Options {
    room: String,
    boss: Option<String>,
    aim_at_boss: bool,
    use_rising_portals: bool,
    policies: Vec<Policy>,
    seconds: f32,
    seeds: u64,
    out: PathBuf,
    library: Option<String>,
    record: bool,
    replay: Option<ae::InputStream>,
    rollback: bool,
}

fn parse_options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut room = None;
    let mut boss = None;
    let mut aim_at_boss = false;
    let mut use_rising_portals = false;
    let mut policy = "all".to_string();
    let mut seconds = 180.0;
    let mut seeds = 2;
    let mut out = None;
    let mut library = None;
    let mut record = false;
    let mut replay = None;
    let mut rollback = false;
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| usage(&format!("{arg} needs a value")));
        match arg.as_str() {
            "--room" => room = Some(value()),
            "--boss" => boss = Some(value()),
            "--aim-at-boss" => aim_at_boss = true,
            "--use-rising-portals" => use_rising_portals = true,
            "--policy" => policy = value(),
            "--seconds" => seconds = value().parse().unwrap_or_else(|_| usage("--seconds is a number")),
            "--seeds" => seeds = value().parse().unwrap_or_else(|_| usage("--seeds is a count")),
            "--out" => out = Some(PathBuf::from(value())),
            "--library" => library = Some(value()),
            "--record" => record = true,
            "--rollback" => rollback = true,
            "--replay" => {
                let path = value();
                let text = std::fs::read_to_string(&path).unwrap_or_else(|error| usage(&format!("{path}: {error}")));
                let stream: ae::InputStream = serde_json::from_str(&text)
                    .unwrap_or_else(|error| usage(&format!("{path}: {error}")));
                stream.validate().unwrap_or_else(|error| usage(&format!("{path}: {error}")));
                if stream.tick_hz != 60 || stream.slot_count() != Some(1) {
                    usage("--replay needs a 60 Hz recording with one seat");
                }
                replay = Some(stream);
            }
            "-h" | "--help" => usage(""),
            other => usage(&format!("unknown argument {other}")),
        }
    }
    let room = room.unwrap_or_else(|| usage("--room is required"));
    let policies = match policy.as_str() {
        _ if replay.is_some() => {
            seeds = 1;
            vec![Policy::Replay]
        }
        "all" => vec![Policy::Sandbag, Policy::Random, Policy::Aggressor],
        "fighters" => FIGHTER_LEVELS.map(Policy::Fighter).to_vec(),
        word => vec![Policy::parse(word).unwrap_or_else(|| usage(&format!("unknown policy {word}")))],
    };
    let out = out.unwrap_or_else(|| PathBuf::from("target/fight_discovery").join(&room));
    Options { room, boss, aim_at_boss, use_rising_portals, policies, seconds, seeds, out, library, record, replay, rollback }
}

fn usage(problem: &str) -> ! {
    if !problem.is_empty() {
        eprintln!("fight_discovery: {problem}");
    }
    eprintln!(
        "usage: fight_discovery --room <arena> [--boss <id>] [--policy all|sandbag|sentry|dodge|random|aggressor|summons|ranged|fighters|fighter1..fighter9] [--aim-at-boss] [--use-rising-portals] \
         [--seconds N] [--seeds N] [--out DIR] [--library PATH] [--record] [--replay INPUT.json] [--rollback]"
    );
    std::process::exit(2);
}

// ── Player policies ──────────────────────────────────────────────────────────

/// Who holds the controller: floors, a crude opponent, and the fighter brain,
/// which reads the boss through its own senses and reacts as its level does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Policy {
    /// No input: what the boss does to someone who does nothing.
    Sandbag,
    /// Approach the boss, then stand still.
    Sentry,
    /// Approach, then move away from a marked attack or jump a low mark.
    Dodge,
    /// Seeded random stick, jump and attack.
    Random,
    /// Walks at the nearest thing it can hurt, jumps at it, swings and pogos.
    Aggressor,
    /// Attack the nearest live summon while the boss guards.
    Summons,
    /// Charge and release the equipped projectile while facing the target.
    Ranged,
    /// The fighter brain at this level, in a body like the player's that
    /// takes the player's place (see [`seat_fighter`]).
    Fighter(u8),
    /// Use a recorded input stream.
    Replay,
}

impl Policy {
    fn parse(word: &str) -> Option<Self> {
        match word {
            "sandbag" => Some(Self::Sandbag),
            "sentry" => Some(Self::Sentry),
            "dodge" => Some(Self::Dodge),
            "random" => Some(Self::Random),
            "aggressor" => Some(Self::Aggressor),
            "summons" => Some(Self::Summons),
            "ranged" => Some(Self::Ranged),
            _ => word.strip_prefix("fighter")?.parse().ok().filter(|level| (1..=9).contains(level)).map(Self::Fighter),
        }
    }

    fn as_str(self) -> String {
        match self {
            Self::Fighter(level) => return format!("fighter{level}"),
            Self::Sandbag => "sandbag",
            Self::Sentry => "sentry",
            Self::Dodge => "dodge",
            Self::Random => "random",
            Self::Aggressor => "aggressor",
            Self::Summons => "summons",
            Self::Ranged => "ranged",
            Self::Replay => "replay",
        }
        .to_string()
    }
}

/// A portal the player can enter, with an exit higher up that brings them
/// closer to the target.
#[derive(Clone, Copy, Debug)]
struct PortalGoal {
    pos: ae::Vec2,
    half_length: f32,
    normal: ae::Vec2,
}

/// A mouth whose front faces the player, at most a jump above them, whose
/// partner is higher and nearer the target. Any orientation: a punch pair's
/// mouth at the giant's shoulder faces sideways and still leads to its back.
fn rising_portal(
    obs: &AgentObservation,
    target: ae::Vec2,
    portals: &[&PlacedPortal],
) -> Option<PortalGoal> {
    let player = ae::Vec2::from(obs.player_pos);
    if player.y < target.y + 70.0 {
        return None;
    }
    portals.iter().copied().filter(|entry| {
        (player - entry.pos).dot(entry.normal) > 0.0
            && entry.pos.y < player.y + 40.0 && entry.pos.y > player.y - 180.0
            && entry.half_length > 0.5 * obs.player_size.0.min(obs.player_size.1)
            && portals.iter().any(|exit| {
                exit.channel == entry.channel.partner() && exit.normal.y < 0.5
                    && exit.pos.y < entry.pos.y - 70.0
                    && exit.pos.distance_squared(target) < player.distance_squared(target)
            })
    }).min_by(|a, b| {
        a.pos.distance_squared(player).total_cmp(&b.pos.distance_squared(player))
    }).map(|portal| PortalGoal { pos: portal.pos, half_length: portal.half_length, normal: portal.normal })
}

struct Driver {
    policy: Policy,
    rng: u64,
    tick: u64,
    /// The tick in each cycle on which a periodic press comes: the seed
    /// shifts the aggressor's timing, so seeds give different fights.
    beat: u64,
    held_x: f32,
    jump_hold: u32,
    arrived: bool,
}

impl Driver {
    fn new(policy: Policy, seed: u64) -> Self {
        Self { policy, rng: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, tick: 0, beat: 1 + seed % 7, held_x: 0.0, jump_hold: 0, arrived: false }
    }

    fn next(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f32 / (1u64 << 53) as f32
    }

    fn act(
        &mut self, obs: &AgentObservation, aim: Option<ae::Vec2>, route: Option<PortalGoal>, leaving: Option<f32>,
    ) -> AgentAction {
        self.tick += 1;
        let mut action = AgentAction::default();
        let player = ae::Vec2::from(obs.player_pos);
        match self.policy {
            Policy::Sandbag | Policy::Replay | Policy::Fighter(_) => {}
            Policy::Sentry | Policy::Dodge => {
                if let Some(aim) = aim {
                    let dx = aim.x - player.x;
                    self.arrived |= dx.abs() < 210.0;
                    if !self.arrived {
                        steer(&mut action, dx.signum());
                    }
                }
            }
            Policy::Random => {
                if self.tick % 12 == 1 {
                    self.held_x = [-1.0, 0.0, 1.0][(self.next() * 3.0) as usize % 3];
                    if self.next() < 0.25 {
                        self.jump_hold = 18;
                        action.jump = true;
                    }
                    if self.next() < 0.35 {
                        action.attack = true;
                        action.down_pressed = self.next() < 0.2;
                    }
                }
                steer(&mut action, self.held_x);
            }
            Policy::Ranged => {
                if let Some(aim) = aim {
                    let dx = aim.x - player.x;
                    if dx.abs() > 280.0 || obs.facing * dx < 0.0 {
                        steer(&mut action, dx.signum());
                    }
                    let charge = self.tick % 96;
                    action.projectile = charge == 1;
                    action.projectile_held = (1..70).contains(&charge);
                    action.projectile_released = charge == 70;
                }
            }
            Policy::Aggressor | Policy::Summons => {
                if let Some(side) = leaving {
                    steer(&mut action, side);
                    action.dash = obs.dash_charges > 0 && obs.player_vel.0 * side < 90.0 && self.tick % 8 == 1;
                } else if let Some(entry) = route.filter(|entry| entry.normal.y > 0.9) {
                    // A mouth overhead: stand under it and jump up into it.
                    let dx = entry.pos.x - player.x;
                    let vx = obs.player_vel.0;
                    let lateral = ((dx - 0.12 * vx) / 40.0).clamp(-1.0, 1.0);
                    steer(&mut action, lateral);
                    let span = (entry.half_length - obs.player_size.0 * 0.5).min(20.0);
                    if obs.on_ground && self.jump_hold == 0 && dx.abs() < span && vx.abs() < 110.0 {
                        self.jump_hold = 30;
                        action.jump = true;
                    }
                } else if let Some(entry) = route {
                    // A mouth that faces sideways: run into it, and jump when
                    // it hangs above the player's head.
                    steer(&mut action, -entry.normal.x.signum());
                    let above = player.y - entry.pos.y > obs.player_size.1 * 0.5;
                    if above && obs.on_ground && self.jump_hold == 0 && (entry.pos.x - player.x).abs() < 120.0 {
                        self.jump_hold = 22;
                        action.jump = true;
                    }
                } else if let Some(aim) = aim {
                    let d = aim - player;
                    steer(&mut action, if d.x.abs() > 48.0 { d.x.signum() } else { 0.0 });
                    let close = d.x.abs() < 90.0 && d.y.abs() < 110.0;
                    if close && self.tick % 10 == self.beat {
                        action.attack = true;
                    }
                    if d.y < -80.0 && obs.on_ground && self.jump_hold == 0 {
                        self.jump_hold = 22;
                        action.jump = true;
                    }
                    // Above it and falling: pogo.
                    if !obs.on_ground && d.y > 30.0 && d.x.abs() < 60.0 && self.tick % 8 == 1 {
                        action.down_pressed = true;
                        action.move_y = 1.0;
                        action.attack = true;
                    }
                }
            }
        }
        if self.jump_hold > 0 {
            self.jump_hold -= 1;
            action.jump_held = true;
        }
        action.attack_held = action.attack;
        action
    }
}

fn steer(action: &mut AgentAction, x: f32) {
    action.move_x = x;
    action.left_pressed = x < 0.0;
    action.right_pressed = x > 0.0;
}

// ── One tick of the record ───────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Telegraph,
    Strike,
}

#[derive(Clone, Debug)]
struct Tick {
    t: f32,
    phase: String,
    beat: Option<(String, Stage)>,
    boss_hp: i32,
    boss_alive: bool,
    /// The boss entity still exists. A live content reload or another session
    /// restart removes it with health left; that is not a defeat.
    boss_present: bool,
    player_hp: i32,
    player_resets: u32,
    /// Bounding area (px²) of every harmful volume the boss side owns now.
    threat_area: f32,
    /// A harmful boss-side volume overlaps the player now (by the engine's own
    /// intersection, `overlaps`).
    threat_on_player: bool,
    /// A boss-side body offers a hurtbox now.
    punishable: bool,
    /// Which boss-side bodies offer a hurtbox now (their sim ids).
    hittable: Vec<String>,
    /// Where the aggressor tries to attack.
    aim: Option<ae::Vec2>,
    /// Which boss-side body that nearest hurtbox belongs to (as `hittable`
    /// names it): where a blow landing now most likely landed.
    nearest: Option<String>,
    /// Where the player is, and whether it stands on something: a hit dealt
    /// from the floor, from raised ground (a ledge, a mount's back) or in the
    /// air are different fights.
    player_pos: ae::Vec2,
    player_grounded: bool,
    route: Option<PortalGoal>,
    transfer: Option<PortalTransfer>,
}

fn profile_name(profile: &BossAttackProfile) -> String {
    match profile {
        BossAttackProfile::Strike(key) | BossAttackProfile::Special(key) => key.clone(),
    }
}

fn find_boss(world: &mut World, wanted: Option<&str>) -> Option<Entity> {
    let mut query = world.query::<(Entity, &BossConfig)>();
    query
        .iter(world)
        .find(|(_, config)| wanted.is_none_or(|id| config.behavior.id == id))
        .map(|(entity, _)| entity)
}

/// The boss's side of the fight: the boss, what it rides, and the limbs of
/// either (GNU-ton's fists are the gnu's limbs and own their own strikes).
///
/// ⛔ The observation's `subject_owned` role covers what the BOSS owns; a limb
/// is its own body and owns its own hitbox, so without this its strikes read as
/// scenery and a fight that hits you with its fists reads as threat-free.
/// Each entry is (sim id, the role a reader is told: `boss`, `mount`,
/// `limb:<slot>`).
fn boss_side(world: &World, boss: Entity) -> Vec<(String, String)> {
    let mount = world.get::<RidingOn>(boss).map(|riding| riding.mount);
    let mut bodies = vec![(boss, "boss".to_string())];
    bodies.extend(mount.map(|m| (m, "mount".to_string())));
    for host in [Some(boss), mount].into_iter().flatten() {
        if let Some(rig) = world.get::<LimbRig>(host) {
            bodies.extend(rig.limbs.iter().map(|(slot, limb)| (*limb, format!("limb:{slot}"))));
        }
    }
    bodies
        .into_iter()
        .filter_map(|(entity, name)| sim_id_of(world, entity).map(|id| (id, name)))
        .collect()
}

fn find_player(world: &mut World) -> Option<Entity> {
    let mut query = world.query_filtered::<Entity, PrimaryPlayerOnly>();
    query.iter(world).next()
}

/// Put a body with the player's character, health and verbs where the player
/// stands, and drive it with the fighter brain at `level`.
///
/// A brain decides for an actor, and the home body is not one, so the home body
/// goes out of play. The stand-in is on the player's side, so the boss and its
/// conductor take it for their target as they take any ally.
fn seat_fighter(sim: &mut Platformer2dSimHarness, home: Entity, level: u8, seed: u64) -> Entity {
    const ID: &str = "fight_discovery_stand_in";
    let world = sim.world_mut();
    let character = world.get::<CharacterForm>(home).expect("the player wears a character").0.clone();
    let body = world.get::<ae::BodyKinematics>(home).expect("the player has a body");
    let (pos, half_size) = (body.pos, body.half_extent());
    world.write_message(SpawnActorRequest {
        id: ID.into(),
        name: "Stand-in".into(),
        pos,
        half_size,
        faction: ActorFaction::Player,
        grudge_against: None,
        kind: SpawnActorKind::Enemy { brain: CharacterBrain::Custom(character.as_str().into()), character },
    });
    sim.step(AgentAction::default());
    let world = sim.world_mut();
    let fighter = world
        .query::<(Entity, &FeatureId)>()
        .iter(world)
        .find_map(|(entity, id)| id.as_str().contains(ID).then_some(entity))
        .expect("the stand-in is built in the arena");
    let mut cfg = FighterCfg::new(FighterBrainProfile::engine_default(level));
    // The shield is a fighting game's verb (Jon, 2026-12-22).
    cfg.raises_guard = false;
    let state = FighterState::new(&cfg, seed + 1);
    let health = world.get::<BodyHealth>(home).expect("the player has health").clone();
    let abilities = world.get::<ae::BodyAbilities>(home).expect("the player has verbs").clone();
    world.entity_mut(fighter).insert((
        Brain::StateMachine(StateMachineCfg::Fighter { cfg: Box::new(cfg), state: Box::new(state) }),
        AssignedBrain,
        health,
        abilities,
    ));
    world.entity_mut(home).insert(OutOfPlay);
    fighter
}

/// Skip the scene that the room's entry starts: it holds the fight until a
/// player presses through it. The story of the scene still runs.
fn skip_entry_scene(sim: &mut Platformer2dSimHarness) {
    const LONGEST_S: f32 = 30.0;
    for _ in 0..(LONGEST_S / DT) as usize {
        let mut scenes = sim.world_mut().resource_mut::<ActiveCutscene>();
        if !scenes.is_playing() {
            return;
        }
        scenes.iter_mut().for_each(|scene| scene.runtime.begin_skip());
        sim.step(AgentAction::default());
    }
    let scenes = sim.world().resource::<ActiveCutscene>();
    let names: Vec<_> = scenes.iter().map(|scene| scene.runtime.script.id.as_str()).collect();
    eprintln!("the entry scene still plays after {LONGEST_S} s: {names:?}");
}

/// Walk the player at a boss that sleeps until someone comes near. The fighter
/// brain has no opponent before the boss wakes, so it takes the seat after.
fn walk_to_the_fight(sim: &mut Platformer2dSimHarness, boss: Entity, seed: u64) {
    const LONGEST_S: f32 = 30.0;
    let mut driver = Driver::new(Policy::Aggressor, seed);
    for _ in 0..(LONGEST_S / DT) as usize {
        let world = sim.world();
        let asleep = world.get::<BossEncounter>(boss)
            .is_some_and(|encounter| encounter.encounter_phase() == BossEncounterPhase::Dormant);
        if !asleep {
            return;
        }
        let aim = world.get::<ae::BodyKinematics>(boss).map(|body| body.pos);
        let action = driver.act(&sim.observation(), aim, None, None);
        sim.step(action);
    }
    eprintln!("the boss still sleeps after {LONGEST_S} s of walking at it");
}

/// The player's mercy after a hit: an actor's blows follow each other, and a
/// player's do not.
fn grant_mercy(world: &mut World, fighter: Entity) {
    let seconds = FeelTuning::default().knockback_invulnerability_time;
    if let Some(mut combat) = world.get_mut::<BodyCombat>(fighter) {
        combat.grant_protection(seconds);
    }
}

fn observe(
    world: &mut World, boss: Entity, player: Entity, obs: &AgentObservation, t: f32,
    aim_at_boss: bool, record: bool,
) -> (Tick, serde_json::Value) {
    let beat = world.get::<BossAttackState>(boss).and_then(|state| {
        state
            .active_profile
            .as_ref()
            .map(|p| (profile_name(p), Stage::Strike))
            .or_else(|| state.telegraph_profile.as_ref().map(|p| (profile_name(p), Stage::Telegraph)))
    });
    let phase = world
        .get::<BossEncounter>(boss)
        .map_or_else(|| "?".to_string(), |encounter| format!("{:?}", encounter.encounter_phase()));
    let boss_present = world.get::<BodyHealth>(boss).is_some();
    let (boss_hp, boss_alive) = world
        .get::<BodyHealth>(boss)
        .map_or((0, false), |health| (health.current(), health.alive()));
    let boss_pos = world.get::<ae::BodyKinematics>(boss).map(|kin| kin.pos);
    let player_id = sim_id_of(world, player);
    let side = boss_side(world, boss);
    let roles = ScenarioRoles::of(Some(boss), Some(player)).resolve(world);
    let mut rows = CombatObservation::capture(world, &roles).to_json();
    let boss_damageable = boss_alive && !world.get::<BossEncounter>(boss).is_some_and(|s| s.guarded)
        && !world.get::<BodyHealth>(boss).is_some_and(|h| h.health.invulnerable.any());

    let on_boss_side = |row: &serde_json::Value, id_key: &str| {
        matches!(row["role"].as_str(), Some("subject" | "subject_owned"))
            || row[id_key].as_str().is_some_and(|id| side.iter().any(|(s, _)| s == id))
    };
    let mut threat_area = 0.0;
    let mut threat_on_player = false;
    for strike in rows["strikes"].as_array().into_iter().flatten() {
        if !on_boss_side(strike, "owner_id") || strike["damage"].as_i64().unwrap_or(0) <= 0 {
            continue;
        }
        let half = &strike["half"];
        threat_area += 4.0 * half[0].as_f64().unwrap_or(0.0) as f32 * half[1].as_f64().unwrap_or(0.0) as f32;
        let overlaps = strike["overlaps"].as_array().into_iter().flatten();
        threat_on_player |= overlaps.filter_map(|v| v.as_str()).any(|id| Some(id) == player_id.as_deref());
    }
    let player_pos = world.get::<ae::BodyKinematics>(player).map_or(ae::Vec2::from(obs.player_pos), |body| body.pos);
    let player_hp = world.get::<BodyHealth>(player).map_or(0, |health| health.current());
    let player_grounded = world.get::<ae::BodyGroundState>(player).is_some_and(|ground| ground.on_ground);
    let mut punishable = false;
    let mut hittable = Vec::new();
    let mut aim: Option<ae::Vec2> = None;
    let mut nearest: Option<String> = None;
    // Body rows are flat: `hurtboxes` and `hurtbox_source` sit beside `role`.
    for body in rows["bodies"].as_array().into_iter().flatten() {
        if !on_boss_side(body, "id") || body["hurtbox_source"].as_str() == Some("intangible") {
            continue;
        }
        if body["role"].as_str() == Some("subject") && !boss_damageable {
            continue;
        }
        for hurtbox in body["hurtboxes"].as_array().into_iter().flatten() {
            let Some(pos) = hurtbox["pos"].as_array() else { continue };
            punishable = true;
            if let Some(id) = body["id"].as_str() {
                let name = side.iter().find(|(s, _)| s == id).map_or(id, |(_, name)| name.as_str());
                if !hittable.iter().any(|h| h == name) {
                    hittable.push(name.to_string());
                }
            }
            let at = ae::Vec2::new(pos[0].as_f64().unwrap_or(0.0) as f32, pos[1].as_f64().unwrap_or(0.0) as f32);
            if aim.is_none_or(|best| at.distance(player_pos) < best.distance(player_pos)) {
                aim = Some(at);
                nearest = body["id"]
                    .as_str()
                    .map(|id| side.iter().find(|(s, _)| s == id).map_or(id, |(_, name)| name.as_str()).to_string());
            }
        }
    }
    let tick = Tick {
        t,
        phase,
        beat,
        boss_hp,
        boss_alive,
        boss_present,
        player_hp,
        player_resets: obs.resets,
        threat_area,
        threat_on_player,
        punishable,
        hittable,
        aim: if aim_at_boss { boss_pos } else { aim.or(boss_pos) },
        nearest,
        player_pos,
        player_grounded,
        route: None,
        transfer: None,
    };
    (tick, if record { rows["strikes"].take() } else { serde_json::Value::Null })
}

fn dodge(world: &World, boss: Entity, obs: &AgentObservation, action: &mut AgentAction) {
    use ambition_platformer2d::vfx::vfx::AttackMarks;
    let at = ae::Vec2::from(obs.player_pos);
    let mark = world.get_resource::<AttackMarks>().into_iter().flat_map(|marks| &marks.0)
        .filter(|m| m.key.owner == boss)
        .filter(|m| (at.x - m.center.x).abs() < m.half.x + 24.0 && (at.y - m.center.y).abs() < m.half.y + 24.0)
        .max_by(|a, b| a.progress.total_cmp(&b.progress));
    let Some(mark) = mark else {
        if let Some(body) = world.get::<ae::BodyKinematics>(boss) {
            let dx = at.x - body.pos.x;
            let winding_up = world.get::<BossAttackState>(boss).is_some_and(|s| s.telegraph_profile.is_some());
            if winding_up && dx.abs() < 160.0 {
                steer(action, dx.signum());
            }
        }
        return;
    };
    if mark.half.y < 44.0 && obs.on_ground {
        action.jump = true;
        action.jump_held = true;
    } else {
        let left = mark.center.x - mark.half.x;
        let right = mark.center.x + mark.half.x;
        let use_left = left > 50.0 && (right > obs.world_size.0 - 50.0 || at.x - left < right - at.x);
        steer(action, if use_left { -1.0 } else { 1.0 });
    }
}

// ── The run ──────────────────────────────────────────────────────────────────

struct Run {
    policy: Policy,
    seed: u64,
    arena_area: f32,
    ticks: Vec<Tick>,
    outcome: &'static str,
}

fn run(options: &Options, policy: Policy, seed: u64) -> Run {
    let mut harness = Platformer2dSimHarnessOptions::default()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room(options.room.clone());
    if options.rollback {
        harness = harness.with_sync_test_rollback();
    }
    let mut sim = Platformer2dSimHarness::build(harness, |app, harness| {
        if let Some(path) = &options.library {
            ambition_platformer2d::content::libraries::install(
                app.world_mut(), std::path::Path::new("."), std::slice::from_ref(path), None,
            )?;
        }
        ambition_sim_composition(app, harness)
    })
        .unwrap_or_else(|error| panic!("the arena `{}` builds headlessly: {error}", options.room));
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    skip_entry_scene(&mut sim);
    let world = sim.world_mut();
    let boss = find_boss(world, options.boss.as_deref())
        .unwrap_or_else(|| panic!("no boss{} in `{}`", options.boss.as_ref().map_or(String::new(), |b| format!(" `{b}`")), options.room));
    let player = find_player(world).expect("the arena seats a player");
    let player = match policy {
        Policy::Fighter(level) => {
            walk_to_the_fight(&mut sim, boss, seed);
            seat_fighter(&mut sim, player, level, seed)
        }
        _ => player,
    };
    let world = sim.world_mut();
    let mut portal_query = SystemState::<(PortalRooms, bevy::prelude::Query<(Entity, &PlacedPortal)>)>::new(world);
    let mut portal_messages = MessageCursor::<PortalBodyTransited>::default();
    let mut hit_messages = MessageCursor::<HitEvent>::default();
    let mut resolved = MessageCursor::<BodyHitResolved>::default();
    let recording = options.out.join(format!("{}_seed{seed}", policy.as_str()));
    let mut trace = options.record.then(|| {
        world.resource_mut::<InputStreamRecorder>().arm_single_player(60);
        BufWriter::new(std::fs::File::create(recording.with_extension("ticks.jsonl")).expect("create tick log"))
    });
    let first = sim.observation();
    let arena_area = first.world_size.0 * first.world_size.1;
    let mut driver = Driver::new(policy, seed);
    let mut ticks = Vec::new();
    let mut aim = sim.world().get::<ae::BodyKinematics>(boss).map(|k| k.pos);
    let mut outcome = "timeout";
    let frames = options.replay.as_ref().map_or((options.seconds / DT) as usize, ae::InputStream::len);
    let trace_portals = std::env::var_os("AMBITION_TRACE_RISING_PORTAL").is_some();
    let mut previous_body_move = None;
    let mut fighter_control = false;
    let mut hit_watch = 0u32;
    // Clear the mouth before steering back toward a target over it.
    let mut exit_goal: Option<(usize, f32, f32)> = None;
    for frame in 0..frames {
        let previous = sim.observation();
        let route = aim.filter(|_| options.use_rising_portals && matches!(policy, Policy::Aggressor))
            .and_then(|target| {
                let (rooms, portals) = portal_query.get(sim.world_mut()).ok()?;
                let room = rooms.of(player);
                let local: Vec<_> = portals.iter()
                    .filter_map(|(entity, portal)| (rooms.of(entity) == room).then_some(portal))
                    .collect();
                rising_portal(&previous, target, &local)
            });
        exit_goal = exit_goal.filter(|&(start, goal, side)| {
            !previous.on_ground && frame - start < 40 && (goal - previous.player_pos.0) * side > 0.0
        });
        let mut action = driver.act(&previous, aim, route, exit_goal.map(|(_, _, side)| side));
        if policy == Policy::Dodge {
            dodge(sim.world(), boss, &previous, &mut action);
        }
        if let Some(goal) = route.filter(|_| trace_portals) {
            eprintln!("portal approach t={:.2} player={:?} velocity={:?} grounded={} steer={:.2} jump={} entry={:?} half={:.1}",
                frame as f32 * DT, previous.player_pos, previous.player_vel, previous.on_ground,
                action.move_x, action.jump, goal.pos, goal.half_length);
        }
        let obs = if let Some(stream) = &options.replay {
            sim.step_frame(stream.frames[frame].slots[0])
        } else {
            sim.step(action)
        };
        if obs.active_room != options.room {
            outcome = "left_the_arena";
            break;
        }
        let world = sim.world_mut();
        if trace_portals && route.is_some() {
            if let Some(refusal) = world.get::<ae::BodyFrameOutput>(player)
                .and_then(|output| output.events.motion_refusal.as_ref())
            {
                eprintln!("portal approach t={:.2} refused={refusal:?}", frame as f32 * DT);
            }
        }
        let (mut tick, strikes) = observe(world, boss, player, &obs, frame as f32 * DT, options.aim_at_boss, options.record);
        if let Some(trace) = &mut trace {
            let row = trace_tick(world, boss, player, &obs, &tick, &mut resolved, strikes);
            serde_json::to_writer(&mut *trace, &row).expect("write tick");
            writeln!(trace).expect("end tick");
        }
        let independent = world.get::<ConductedSequence>(boss).is_some();
        if fighter_control != independent {
            let body = world.get::<ae::BodyKinematics>(boss).map(|body| body.pos);
            eprintln!("t={:.2} {} fighter control={independent} body={body:?} player={:?}",
                tick.t, tick.phase, tick.player_pos);
            fighter_control = independent;
            previous_body_move = None;
        }
        if independent {
            if let Some(control) = world.get::<ambition_platformer2d::characters::control::ActorControl>(boss) {
                let frame = &control.0;
                if frame.melee_pressed() || frame.special_pressed() || frame.grab_pressed() {
                    eprintln!("t={:.2} {} body attack press", tick.t, tick.phase);
                }
            }
            if let Some(playback) = world.get::<ambition_platformer2d::actor::MovePlayback>(boss) {
                if previous_body_move != Some(playback.instance) {
                    eprintln!("t={:.2} {} body move {}", tick.t, tick.phase, playback.spec.id);
                    previous_body_move = Some(playback.instance);
                }
            }
        }
        if let Some(messages) = world.get_resource::<bevy::prelude::Messages<HitEvent>>() {
            if std::env::var_os("AMBITION_TRACE_BOSS_HITS").is_some() {
                if hit_watch > 0 {
                    hit_watch -= 1;
                    let combat = world.get::<ambition_platformer2d::characters::actor::BodyCombat>(boss);
                    eprintln!("t={:.2}   boss_vel={:?} boss_pos={:?} player_vel={:?} held={:?} hitstun={:?} hitstop={:?} armor={:?}", tick.t,
                        world.get::<ae::BodyKinematics>(boss).map(|k| k.vel), world.get::<ae::BodyKinematics>(boss).map(|k| k.pos), obs.player_vel,
                        world.get::<ae::PoseOwnedExternally>(boss), combat.map(|c| c.hitstun_timer), combat.map(|c| c.hitstop_timer), combat.map(|c| c.armor));
                }
                for hit in hit_messages.clone().read(messages).filter(|hit| hit.target == HitTarget::Body(boss)) {
                    eprintln!("t={:.2} boss hit damage={} source={:?} attacker={:?} boss_vel={:?} player_vel={:?}", tick.t, hit.damage, hit.source, hit.attacker,
                        world.get::<ae::BodyKinematics>(boss).map(|k| k.vel), obs.player_vel);
                    hit_watch = 8;
                }
            }
            let contacts = hit_messages.read(messages).filter(|hit| independent
                && hit.attacker == Some(boss) && hit.target == HitTarget::Body(player)
                && hit.attacker_move_instance.is_some() && hit.attacker_move_instance == previous_body_move).count();
            if contacts > 0 {
                eprintln!("t={:.2} {} body strike contacts={contacts}", tick.t, tick.phase);
            }
        }
        tick.route = route;
        tick.transfer = world.get_resource::<bevy::prelude::Messages<PortalBodyTransited>>()
            .and_then(|messages| portal_messages.read(messages).filter(|event| event.body == player).last())
            .map(|event| event.transfer);
        if let Some(transfer) = tick.transfer.filter(|transfer| {
            route.is_some() && transfer.exit_pos.y < transfer.entry_pos.y - 70.0
        }) {
            let side = transfer.exit_vel.x.signum();
            let clearance = transfer.exit.half_length + previous.player_size.0 * 0.5;
            exit_goal = Some((frame, transfer.exit.frame.origin.x + side * clearance, side));
        }
        if let Some(transfer) = tick.transfer.filter(|_| trace_portals) {
            eprintln!("portal transfer t={:.2} {} {:?} to {:?}, velocity {:?}",
                tick.t, tick.phase, transfer.entry_pos, transfer.exit_pos, transfer.exit_vel);
        }
        aim = if matches!(policy, Policy::Summons | Policy::Ranged)
            && world.get::<BossEncounter>(boss).is_some_and(|s| s.guarded)
        {
            ambition_platformer2d::boss_encounter::conduct::roster_of(world, boss)
                .into_iter().flat_map(|r| r.summons).filter(|s| s.alive)
                .map(|s| ae::Vec2::from(s.position))
                .min_by(|a, b| a.distance_squared(tick.player_pos).total_cmp(&b.distance_squared(tick.player_pos)))
                .or(tick.aim)
        } else {
            tick.aim
        };
        if !tick.boss_present {
            outcome = "session_restarted";
            break;
        }
        let (boss_down, player_down) = (!tick.boss_alive, tick.player_resets > first.resets || tick.player_hp <= 0);
        if matches!(policy, Policy::Fighter(_)) && ticks.last().is_some_and(|last: &Tick| tick.player_hp < last.player_hp) {
            grant_mercy(sim.world_mut(), player);
        }
        ticks.push(tick);
        if boss_down {
            outcome = "boss_defeated";
            break;
        }
        if player_down {
            outcome = "player_defeated";
            break;
        }
    }
    if let Some(mut trace) = trace {
        trace.flush().expect("finish tick log");
        let inputs = sim.world_mut().resource_mut::<InputStreamRecorder>().finish().expect("armed");
        inputs.validate().expect("contiguous input recording");
        let path = recording.with_extension("inputs.json");
        let file = std::fs::File::create(path).expect("create input recording");
        serde_json::to_writer(BufWriter::new(file), &inputs).expect("write input recording");
    }
    let world = sim.world();
    if let Some(faults) = world.get_resource::<ambition_platformer2d::extension::ExtensionFaults>() {
        for record in faults.recent.iter().rev().take(4).rev() {
            eprintln!("  extension fault at {} in {}: {:?}", record.tick, record.entry, record.fault);
        }
    }
    Run { policy, seed, arena_area, ticks, outcome }
}

fn trace_tick(
    world: &World, boss: Entity, player: Entity, obs: &AgentObservation, tick: &Tick,
    resolved: &mut MessageCursor<BodyHitResolved>,
    strikes: serde_json::Value,
) -> serde_json::Value {
    use ambition_platformer2d::boss_encounter::conduct::roster_of;
    use ambition_platformer2d::combat::components::TurnsBlows;
    use ambition_platformer2d::extension::BodyRecords;
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    use ambition_platformer2d::sprite_sheet::{shared_baked_sheet_registry, SpriteContent};
    use ambition_platformer2d::vfx::vfx::AttackMarks;
    use serde_json::json;

    let kinematics = world.get::<ae::BodyKinematics>(boss);
    let fighter = world.get::<ae::BodyKinematics>(player);
    let state = world.get::<BossEncounter>(boss);
    let health = world.get::<BodyHealth>(boss);
    let guard = world.get::<TurnsBlows>(boss).copied().unwrap_or_default();
    let pin = world.get::<PinnedRow>(boss);
    let frame = pin.and_then(|pin| {
        use ambition_platformer2d::boss_encounter::{ecs::sprite_target_for_boss, BossCatalog};
        let catalog = world.get_resource::<BossCatalog>()?;
        let config = world.get::<BossConfig>(boss)?;
        let target = sprite_target_for_boss(catalog, &config.behavior);
        let sheet = shared_baked_sheet_registry(world.get_resource::<SpriteContent>()?).get(target)?;
        let row = pin.rows.iter().find_map(|name| sheet.rows.iter().find(|row| &row.animation == name))?;
        Some(pin.frame_in(row.frame_count as usize, row.duration_secs))
    });
    let summons: Vec<_> = roster_of(world, boss).into_iter().flat_map(|r| r.summons)
        .map(|s| json!({ "label": s.label, "id": s.serial, "pos": s.position, "hp": s.health, "alive": s.alive }))
        .collect();
    let marks: Vec<_> = world.get_resource::<AttackMarks>().into_iter().flat_map(|m| &m.0)
        .filter(|m| m.key.owner == boss)
        .map(|m| json!({ "slot": m.key.slot, "pos": m.center.to_array(), "half": m.half.to_array(),
            "progress": m.progress, "active": m.active }))
        .collect();
    let mut hits = Vec::new();
    if let Some(messages) = world.get_resource::<bevy::prelude::Messages<BodyHitResolved>>() {
        hits.extend(resolved.read(messages).map(|h| json!({
            "target": if h.body == boss { "boss" } else if h.body == player { "player" } else { "other" },
            "id": sim_id_of(world, h.body), "attacker": h.attacker.and_then(|e| sim_id_of(world, e)),
            "source": format!("{:?}", h.source),
            "result": format!("{:?}", h.resolution), "damage": h.resolution.damage_applied(),
        })));
    }
    let records: BTreeMap<_, _> = world.get::<BodyRecords>(boss).into_iter().flat_map(|r| r.records())
        .map(|r| (format!("{}.{}", r.key.provider, r.key.key), format!("{:?}", r.record.values()))).collect();
    json!({
        "tick": world.resource::<ambition_platformer2d::time::SimTick>().get(),
        "time_s": tick.t,
        "phase": tick.phase,
        "move": tick.beat.as_ref().map(|(name, stage)| json!([name, format!("{stage:?}")])),
        "boss": {
            "pos": kinematics.map(|k| k.pos.to_array()), "vel": kinematics.map(|k| k.vel.to_array()),
            "hp": tick.boss_hp, "guarded": state.is_some_and(|s| s.guarded),
            "reception": format!("{guard:?}"),
            "invulnerable": health.is_some_and(|h| h.health.invulnerable.any()),
            "row": pin.and_then(|p| p.rows.first()), "row_s": pin.map(|p| p.elapsed), "frame": frame,
        },
        "player": { "pos": fighter.map(|k| k.pos.to_array()), "vel": fighter.map(|k| k.vel.to_array()),
            "hp": tick.player_hp, "resets": obs.resets },
        "summons": summons, "marks": marks, "hits": hits, "records": records, "strikes": strikes,
        "threat_area": tick.threat_area, "threat_on_player": tick.threat_on_player,
    })
}

// ── What the record says ─────────────────────────────────────────────────────

/// Standing this far above the lowest ground the player stood on is standing on
/// raised ground (a ledge, a mount's back), not the floor.
const STANCE_RAISED_PX: f32 = 24.0;

/// One occurrence of a move: its telegraph, its strike, and the quiet after it.
#[derive(Clone, Debug)]
struct Beat {
    profile: String,
    phase: String,
    start: f32,
    telegraph_s: f32,
    strike_s: f32,
    rest_after_s: f32,
    /// Something other than the boss's own next move ended it: the record
    /// stopped (a kill, the time cap) or the encounter changed phase inside it,
    /// which restarts the script. Its strike or rest is a cut-off, not a length
    /// the pattern chose, so the per-move medians leave it out.
    cut: bool,
}

/// Cut the record into beats. A beat starts when the live move changes or when
/// a strike gives way to a telegraph (the same move again is a new beat).
fn beats(ticks: &[Tick]) -> Vec<Beat> {
    let mut out: Vec<Beat> = Vec::new();
    let mut last: Option<(String, Stage)> = None;
    for tick in ticks {
        match (&tick.beat, &last) {
            (Some((profile, stage)), previous) => {
                let fresh = match previous {
                    None => true,
                    Some((was, was_stage)) => {
                        was != profile || (*was_stage == Stage::Strike && *stage == Stage::Telegraph)
                    }
                };
                if fresh {
                    // The phase changing as the next move starts ends the one
                    // before it too: the new phase's script started the move.
                    if let Some(before) = out.last_mut() {
                        before.cut |= before.phase != tick.phase;
                    }
                    out.push(Beat {
                        profile: profile.clone(),
                        phase: tick.phase.clone(),
                        start: tick.t,
                        telegraph_s: 0.0,
                        strike_s: 0.0,
                        rest_after_s: 0.0,
                        cut: false,
                    });
                }
                let beat = out.last_mut().expect("a beat was just started");
                beat.cut |= beat.phase != tick.phase;
                match stage {
                    Stage::Telegraph => beat.telegraph_s += DT,
                    Stage::Strike => beat.strike_s += DT,
                }
            }
            (None, _) => {
                if let Some(beat) = out.last_mut() {
                    beat.rest_after_s += DT;
                    beat.cut |= beat.phase != tick.phase;
                }
            }
        }
        last = tick.beat.clone();
    }
    // The record ended inside the last beat: whatever it measured was cut off.
    if let Some(last) = out.last_mut() {
        last.cut = true;
    }
    out
}

/// Maximal runs of ticks where `pred` holds, as (start index, end index exclusive).
fn runs(ticks: &[Tick], pred: impl Fn(&Tick) -> bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, tick) in ticks.iter().enumerate() {
        match (pred(tick), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, ticks.len()));
    }
    out
}

fn median(mut values: Vec<f32>) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f32::total_cmp);
    values[values.len() / 2]
}

struct Summary {
    json: serde_json::Value,
    beats: Vec<Beat>,
}

fn summarize(run: &Run) -> Summary {
    let ticks = &run.ticks;
    let beats = beats(ticks);
    let duration = ticks.len() as f32 * DT;
    // Hits taken and dealt, as health drops between ticks; a hit taken is
    // charged to the move live on that tick.
    let mut hits_taken = 0;
    let mut damage_taken = 0;
    let mut damage_sources: BTreeMap<String, i32> = BTreeMap::new();
    let mut hits_dealt = 0;
    let mut damage_dealt = 0;
    // Where the player's damage landed: the move live when the boss lost
    // health, or the rest after the last one, and the phase it fell in. A phase
    // that loses its health far faster than the others is one the player skips.
    let mut damage_windows: BTreeMap<String, i32> = BTreeMap::new();
    let mut hit_sizes: Vec<i32> = Vec::new();
    // The floor is the lowest ground the player stood on (y grows downward).
    let floor_y = ticks
        .iter()
        .filter(|t| t.player_grounded)
        .map(|t| t.player_pos.y)
        .fold(f32::NEG_INFINITY, f32::max);
    let mut hit_stances: BTreeMap<String, i32> = BTreeMap::new();
    // Every hit dealt: when, how much, where the player stood.
    let mut hit_log: Vec<serde_json::Value> = Vec::new();
    let mut hp_lost_by_phase: BTreeMap<String, i32> = BTreeMap::new();
    let mut last_move: Option<&str> = None;
    for pair in ticks.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if let Some((profile, _)) = &a.beat {
            last_move = Some(profile.as_str());
        }
        if b.player_hp < a.player_hp {
            hits_taken += 1;
            damage_taken += a.player_hp - b.player_hp;
            let source = b.beat.as_ref().or(a.beat.as_ref()).map_or("between_moves", |(p, _)| p.as_str());
            *damage_sources.entry(source.to_string()).or_default() += a.player_hp - b.player_hp;
        }
        if b.boss_hp < a.boss_hp {
            hits_dealt += 1;
            damage_dealt += a.boss_hp - b.boss_hp;
            hit_sizes.push(a.boss_hp - b.boss_hp);
            let stance = if !a.player_grounded {
                "air"
            } else if a.player_pos.y < floor_y - STANCE_RAISED_PX {
                "raised ground"
            } else {
                "floor"
            };
            let struck = a.nearest.as_deref().unwrap_or("?");
            *hit_stances.entry(format!("{stance} -> {struck}")).or_default() += a.boss_hp - b.boss_hp;
            hit_log.push(serde_json::json!({
                "t": b.t, "damage": a.boss_hp - b.boss_hp, "phase": b.phase,
                "player": [a.player_pos.x, a.player_pos.y], "grounded": a.player_grounded, "struck": struck,
                "live": b.beat.as_ref().map(|(p, _)| p.clone()),
            }));
            let window = match b.beat.as_ref().or(a.beat.as_ref()) {
                Some((profile, _)) => profile.clone(),
                None => format!("after {}", last_move.unwrap_or("nothing")),
            };
            *damage_windows.entry(window).or_default() += a.boss_hp - b.boss_hp;
            *hp_lost_by_phase.entry(b.phase.clone()).or_default() += a.boss_hp - b.boss_hp;
        }
    }
    // Threat density and time, per phase.
    let mut per_phase: BTreeMap<String, (f32, f32, f32)> = BTreeMap::new();
    for tick in ticks {
        let entry = per_phase.entry(tick.phase.clone()).or_default();
        entry.0 += DT;
        entry.1 += tick.threat_area / run.arena_area.max(1.0);
        entry.2 += if tick.threat_area > 0.0 { 1.0 } else { 0.0 };
    }
    let phases: serde_json::Map<String, serde_json::Value> = per_phase
        .iter()
        .map(|(phase, (seconds, density, threatened))| {
            let n = (seconds / DT).max(1.0);
            (
                phase.clone(),
                serde_json::json!({
                    "seconds": seconds,
                    "threat_density": density / n,
                    "threatened_fraction": threatened / n,
                    "boss_hp_lost": hp_lost_by_phase.get(phase).copied().unwrap_or(0),
                }),
            )
        })
        .collect();
    // Punish windows: runs where the boss side offers a hurtbox. Converted when
    // the boss lost health inside one.
    let windows = runs(ticks, |t| t.punishable);
    let converted = windows
        .iter()
        .filter(|(s, e)| ticks[*s].boss_hp > ticks[e.saturating_sub(1).max(*s)].boss_hp)
        .count();
    let punish_seconds: f32 = windows.iter().map(|(s, e)| (e - s) as f32 * DT).sum();
    // Dead time: no move live and nothing harmful out.
    let dead = ticks.iter().filter(|t| t.beat.is_none() && t.threat_area <= 0.0).count() as f32 * DT;
    // Exposure: seconds a harmful boss-side volume overlapped the player. Far
    // more exposure than hits means the i-frames or hit rules are absorbing it.
    let exposed = ticks.iter().filter(|t| t.threat_on_player).count() as f32 * DT;
    // How much of the fight each boss-side body can be hit. A body hittable
    // all fight long is not a punish window; it is no defence.
    let mut hittable: BTreeMap<String, f32> = BTreeMap::new();
    for tick in ticks {
        for id in &tick.hittable {
            *hittable.entry(id.clone()).or_default() += DT / duration.max(DT);
        }
    }
    let json = serde_json::json!({
        "policy": run.policy.as_str(),
        "seed": run.seed,
        "outcome": run.outcome,
        "duration_s": duration,
        "time_to_kill_s": (run.outcome == "boss_defeated").then_some(duration),
        "hits_taken": hits_taken,
        "damage_taken": damage_taken,
        "damage_sources": damage_sources,
        "hits_dealt": hits_dealt,
        "damage_dealt": damage_dealt,
        "damage_windows": damage_windows,
        "hit_sizes": hit_sizes,
        "hit_stances": hit_stances,
        "hit_log": hit_log,
        "boss_hp": [ticks.first().map_or(0, |t| t.boss_hp), ticks.last().map_or(0, |t| t.boss_hp)],
        "player_hp": [ticks.first().map_or(0, |t| t.player_hp), ticks.iter().map(|t| t.player_hp).min().unwrap_or(0), ticks.last().map_or(0, |t| t.player_hp)],
        "phases": phases,
        "punish_windows": windows.len(),
        "punish_windows_converted": converted,
        "punish_seconds": punish_seconds,
        "dead_time_s": dead,
        "exposed_s": exposed,
        "hittable_fraction": hittable,
        "beats": beats.len(),
    });
    Summary { json, beats }
}

// ── Findings ─────────────────────────────────────────────────────────────────

/// One move's shape across every run.
struct MoveShape {
    /// Occurrences, cut ones included.
    beats: usize,
    /// Of those, the ones something else ended (see [`Beat::cut`]).
    cut: usize,
    /// Medians over the WHOLE beats only; `None` when every beat was cut.
    telegraph: Option<f32>,
    strike: Option<f32>,
    rest: Option<f32>,
    phases: Vec<String>,
}

/// Per-move shape across every run.
fn move_table(all: &[(Run, Summary)]) -> BTreeMap<String, MoveShape> {
    let mut grouped: BTreeMap<String, (Vec<&Beat>, Vec<String>)> = BTreeMap::new();
    for (_, summary) in all {
        for beat in &summary.beats {
            let entry = grouped.entry(beat.profile.clone()).or_default();
            entry.0.push(beat);
            if !entry.1.contains(&beat.phase) {
                entry.1.push(beat.phase.clone());
            }
        }
    }
    grouped
        .into_iter()
        .map(|(profile, (beats, phases))| {
            let whole: Vec<&&Beat> = beats.iter().filter(|b| !b.cut).collect();
            let of = |f: fn(&Beat) -> f32| {
                (!whole.is_empty()).then(|| median(whole.iter().map(|b| f(b)).collect()))
            };
            let shape = MoveShape {
                beats: beats.len(),
                cut: beats.len() - whole.len(),
                telegraph: of(|b| b.telegraph_s),
                strike: of(|b| b.strike_s),
                rest: of(|b| b.rest_after_s),
                phases,
            };
            (profile, shape)
        })
        .collect()
}

/// The holes the numbers point at. Each names its rule; thresholds are first
/// guesses (boss-design.md §3/§4) until a rated fight calibrates them.
fn findings(all: &[(Run, Summary)]) -> Vec<String> {
    let mut out = Vec::new();
    let push = |out: &mut Vec<String>, line: String| {
        if !out.contains(&line) {
            out.push(line);
        }
    };
    for (profile, shape) in move_table(all) {
        // Only whole beats say what the pattern chose.
        let (Some(tel), Some(strike), Some(rest)) = (shape.telegraph, shape.strike, shape.rest) else {
            continue;
        };
        let n = shape.beats - shape.cut;
        if tel > 0.0 && tel < 0.35 {
            push(&mut out, format!("`{profile}`: telegraph {tel:.2}s (x{n}) is under 0.35s — hard to read before it lands (telegraph grammar)."));
        }
        if tel == 0.0 {
            push(&mut out, format!("`{profile}`: no telegraph at all (x{n}) — nothing to read (telegraph grammar)."));
        }
        if rest < 0.2 && strike > 0.0 {
            push(&mut out, format!("`{profile}`: {rest:.2}s of rest after its strike (x{n}) — no punish window follows it (commitment rule)."));
        }
        if rest > 2.5 {
            push(&mut out, format!("`{profile}`: {rest:.2}s of quiet after it (x{n}) — dead air (pacing)."));
        }
    }
    for (run, summary) in all {
        let j = &summary.json;
        // Per policy, not per seed: the same finding from two seeds is one finding.
        let label = run.policy.as_str().to_string();
        let duration = j["duration_s"].as_f64().unwrap_or(0.0) as f32;
        let dead = j["dead_time_s"].as_f64().unwrap_or(0.0) as f32;
        if duration > 0.0 && dead / duration > 0.3 {
            push(&mut out, format!("{label}: {:.0}% of the fight is dead time (no move, no threat).", 100.0 * dead / duration));
        }
        let windows = j["punish_windows"].as_u64().unwrap_or(0);
        let converted = j["punish_windows_converted"].as_u64().unwrap_or(0);
        if run.policy == Policy::Aggressor && windows > 0 && converted * 4 < windows {
            push(&mut out, format!("{label}: converted {converted} of {windows} punish windows — the windows may not be reachable or long enough."));
        }
        let taken = j["damage_taken"].as_i64().unwrap_or(0).max(1) as f32;
        for (source, damage) in j["damage_sources"].as_object().into_iter().flatten() {
            let share = damage.as_i64().unwrap_or(0) as f32 / taken;
            if share > 0.5 && taken >= 3.0 {
                push(&mut out, format!("{label}: `{source}` dealt {:.0}% of all damage taken (damage-source diversity).", share * 100.0));
            }
        }
        for (body, fraction) in j["hittable_fraction"].as_object().into_iter().flatten() {
            if fraction.as_f64().unwrap_or(0.0) > 0.9 {
                push(&mut out, format!("{label}: `{body}` can be hit {:.0}% of the fight — no defence, so every window is a punish window (commitment rule).", 100.0 * fraction.as_f64().unwrap_or(0.0)));
            }
        }
        if run.policy == Policy::Aggressor && run.outcome == "boss_defeated" && duration < 30.0 {
            push(&mut out, format!("{label}: a scripted swinger kills it in {duration:.1}s — faster than the choreography can show itself (time-to-kill band)."));
        }
        if run.policy == Policy::Sandbag && run.outcome == "timeout" {
            let start = j["player_hp"][0].as_f64().unwrap_or(0.0) as f32;
            let rate = j["damage_taken"].as_f64().unwrap_or(0.0) as f32 / duration.max(DT);
            if rate > 0.0 && start / rate > 120.0 {
                push(&mut out, format!("{label}: it deals {:.1} HP/min to a player who does nothing; killing their {start:.0} HP would take {:.0}s (threat rule).", rate * 60.0, start / rate));
            }
        }
        if run.policy == Policy::Sandbag && run.outcome == "timeout" && j["hits_taken"].as_i64() == Some(0) {
            push(&mut out, format!("{label}: a player who does nothing is never hit — the fight does not come to them."));
        }
        let phases = j["phases"].as_object().cloned().unwrap_or_default();
        let densities: Vec<(String, f64)> = phases
            .iter()
            .map(|(p, v)| (p.clone(), v["threat_density"].as_f64().unwrap_or(0.0)))
            .collect();
        for pair in densities.windows(2) {
            if pair[1].1 + 1e-6 < pair[0].1 && pair[0].0.starts_with("Phase") && pair[1].0.starts_with("Phase") {
                push(&mut out, format!("{label}: threat density falls from {} ({:.3}) to {} ({:.3}) — the fight should escalate.", pair[0].0, pair[0].1, pair[1].0, pair[1].1));
            }
        }
    }
    out
}

// ── Report ───────────────────────────────────────────────────────────────────

fn report(options: &Options, all: &[(Run, Summary)]) -> String {
    let mut md = String::new();
    let _ = writeln!(md, "# Fight discovery: `{}`\n", options.room);
    let _ = writeln!(md, "Generated by `fight_discovery` ({} s cap, {} seed(s) per policy). Numbers are measured; findings are heuristics with named rules.\n", options.seconds, options.seeds);
    if options.aim_at_boss {
        let _ = writeln!(md, "The aggressor aims at the boss's body (`--aim-at-boss`).\n");
    }
    let _ = writeln!(md, "## Runs\n");
    let _ = writeln!(md, "| policy | seed | outcome | duration | hits taken | damage dealt | boss hp | punish windows (converted) | dead time |");
    let _ = writeln!(md, "|---|---|---|---|---|---|---|---|---|");
    for (run, summary) in all {
        let j = &summary.json;
        let _ = writeln!(
            md,
            "| {} | {} | {} | {:.1}s | {} | {} | {} → {} | {} ({}) | {:.1}s |",
            run.policy.as_str(),
            run.seed,
            run.outcome,
            j["duration_s"].as_f64().unwrap_or(0.0),
            j["hits_taken"],
            j["damage_dealt"],
            j["boss_hp"][0],
            j["boss_hp"][1],
            j["punish_windows"],
            j["punish_windows_converted"],
            j["dead_time_s"].as_f64().unwrap_or(0.0),
        );
    }
    let _ = writeln!(md, "\n## Results by policy\n");
    let _ = writeln!(md, "| policy | win rate | median hits taken | median time to kill | punish conversion |\n|---|---|---|---|---|");
    for policy in &options.policies {
        let of: Vec<&serde_json::Value> = all.iter().filter(|(run, _)| run.policy == *policy).map(|(_, s)| &s.json).collect();
        let wins: Vec<f32> = of.iter().filter_map(|j| j["time_to_kill_s"].as_f64()).map(|t| t as f32).collect();
        let sum = |key: &str| of.iter().filter_map(|j| j[key].as_u64()).sum::<u64>();
        let _ = writeln!(md, "| {} | {}/{} | {:.0} | {} | {}/{} |", policy.as_str(), wins.len(), of.len(),
            median(of.iter().filter_map(|j| j["hits_taken"].as_f64()).map(|h| h as f32).collect()),
            if wins.is_empty() { "—".to_string() } else { format!("{:.1}s", median(wins.clone())) },
            sum("punish_windows_converted"), sum("punish_windows"));
    }
    let _ = writeln!(md, "\n## Moves (all runs)\n");
    let _ = writeln!(
        md,
        "Medians are over WHOLE beats: one the record's end or a phase change cut off (`cut`) measured the interruption, not a length the pattern chose.\n"
    );
    let _ = writeln!(md, "| move | beats | telegraph (median) | strike (median) | rest after (median) | phases |");
    let _ = writeln!(md, "|---|---|---|---|---|---|");
    for (profile, shape) in move_table(all) {
        let secs = |v: Option<f32>| v.map_or("—".to_string(), |v| format!("{v:.2}s"));
        let beats = match shape.cut {
            0 => shape.beats.to_string(),
            cut => format!("{} ({cut} cut)", shape.beats),
        };
        let _ = writeln!(
            md,
            "| `{profile}` | {beats} | {} | {} | {} | {} |",
            secs(shape.telegraph),
            secs(shape.strike),
            secs(shape.rest),
            shape.phases.join(", ")
        );
    }
    let _ = writeln!(md, "\n## Threat by phase\n");
    let _ = writeln!(md, "| policy | seed | phase | seconds | threat density | threatened | boss hp lost |");
    let _ = writeln!(md, "|---|---|---|---|---|---|---|");
    for (run, summary) in all {
        for (phase, v) in summary.json["phases"].as_object().into_iter().flatten() {
            let _ = writeln!(
                md,
                "| {} | {} | {phase} | {:.1} | {:.4} | {:.0}% | {} |",
                run.policy.as_str(),
                run.seed,
                v["seconds"].as_f64().unwrap_or(0.0),
                v["threat_density"].as_f64().unwrap_or(0.0),
                100.0 * v["threatened_fraction"].as_f64().unwrap_or(0.0),
                v["boss_hp_lost"].as_i64().unwrap_or(0),
            );
        }
    }
    let _ = writeln!(md, "\n## How much of the fight each boss-side body can be hit\n");
    for (run, summary) in all {
        let list: Vec<String> = summary.json["hittable_fraction"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| format!("`{k}` {:.0}%", 100.0 * v.as_f64().unwrap_or(0.0)))
            .collect();
        let _ = writeln!(md, "- {} seed {}: {}", run.policy.as_str(), run.seed, if list.is_empty() { "none".to_string() } else { list.join(", ") });
    }
    let _ = writeln!(md, "\n## Where the damage came from\n");
    for (run, summary) in all {
        let sources = summary.json["damage_sources"].as_object().cloned().unwrap_or_default();
        if !sources.is_empty() {
            let list: Vec<String> = sources.iter().map(|(k, v)| format!("`{k}` {v}")).collect();
            let _ = writeln!(md, "- {} seed {}: {}", run.policy.as_str(), run.seed, list.join(", "));
        }
    }
    let _ = writeln!(md, "\n## Where the player's damage landed\n");
    let _ = writeln!(md, "The move live when the boss lost health, or the rest after one; then where the player stood (the floor, raised ground such as a ledge or a mount's back, or the air) and the nearest boss-side body it could have struck.\n");
    for (run, summary) in all {
        let windows = summary.json["damage_windows"].as_object().cloned().unwrap_or_default();
        if !windows.is_empty() {
            let list: Vec<String> = windows.iter().map(|(k, v)| format!("`{k}` {v}")).collect();
            let _ = writeln!(md, "- {} seed {}: {}", run.policy.as_str(), run.seed, list.join(", "));
        }
        let stances = summary.json["hit_stances"].as_object().cloned().unwrap_or_default();
        if !stances.is_empty() {
            let list: Vec<String> = stances.iter().map(|(k, v)| format!("`{k}` {v}")).collect();
            let _ = writeln!(md, "  - from: {}", list.join(", "));
        }
    }
    if options.use_rising_portals {
        let _ = writeln!(md, "\n## Portal approaches\n");
        for (run, _) in all.iter().filter(|(run, _)| matches!(run.policy, Policy::Aggressor)) {
            let mut approaching = false;
            for (index, tick) in run.ticks.iter().enumerate() {
                if let Some(goal) = tick.route.filter(|_| !approaching) {
                    let _ = writeln!(md, "- Seed {}, {:.2}s, {}. The player at {:?} aims for {:?}.",
                        run.seed, tick.t, tick.phase, tick.player_pos, goal.pos);
                }
                approaching = tick.route.is_some();
                if let Some(transfer) = tick.transfer {
                    let _ = writeln!(md, "- {:.2}s, {}. Crossed at {:?} with {:?} px/s. Exited at {:?} with {:?} px/s.",
                        tick.t, tick.phase, transfer.entry_pos, transfer.entry_vel, transfer.exit_pos, transfer.exit_vel);
                    if let Some(landing) = run.ticks[index..].iter().take_while(|later| {
                        later.phase == tick.phase && (later.t == tick.t || later.transfer.is_none())
                    }).find(|later| later.player_grounded) {
                        let _ = writeln!(md, "  - {:.2}s. Landed at {:?}.", landing.t, landing.player_pos);
                    }
                }
            }
        }
    }
    // The choreography: the longest run shows the most of the boss's sequence.
    if let Some((run, summary)) = all.iter().max_by_key(|(r, _)| r.ticks.len()) {
        let _ = writeln!(md, "\n## Choreography ({} seed {}, {} beats)\n", run.policy.as_str(), run.seed, summary.beats.len());
        let _ = writeln!(md, "```text");
        let _ = writeln!(md, "   t(s)  phase        move                  telegraph  strike  rest-after");
        let mut phase = String::new();
        for beat in &summary.beats {
            if beat.phase != phase {
                phase = beat.phase.clone();
                let _ = writeln!(md, "  ── {phase} ──");
            }
            let _ = writeln!(
                md,
                "  {:6.1}  {:<11}  {:<20}  {:>8.2}s  {:>5.2}s  {:>8.2}s{}",
                beat.start,
                beat.phase,
                beat.profile,
                beat.telegraph_s,
                beat.strike_s,
                beat.rest_after_s,
                if beat.cut { "  (cut)" } else { "" }
            );
        }
        let _ = writeln!(md, "```");
    }
    let _ = writeln!(md, "\n## Findings\n");
    let found = findings(all);
    if found.is_empty() {
        let _ = writeln!(md, "- none of the heuristics fired");
    }
    for finding in found {
        let _ = writeln!(md, "- {finding}");
    }
    md
}

fn main() {
    let options = parse_options();
    std::fs::create_dir_all(&options.out).expect("the output directory can be created");
    let mut all = Vec::new();
    for policy in &options.policies {
        for seed in 0..options.seeds {
            eprintln!("fight_discovery: {} {} seed {seed}", options.room, policy.as_str());
            let run = run(&options, *policy, seed);
            let summary = summarize(&run);
            let path = options.out.join(format!("{}_seed{seed}.json", policy.as_str()));
            let beats: Vec<serde_json::Value> = summary
                .beats
                .iter()
                .map(|b| {
                    serde_json::json!({
                        "move": b.profile, "phase": b.phase, "t": b.start,
                        "telegraph_s": b.telegraph_s, "strike_s": b.strike_s, "rest_after_s": b.rest_after_s,
                        "cut": b.cut,
                    })
                })
                .collect();
            let body = serde_json::json!({ "summary": summary.json, "choreography": beats });
            std::fs::write(&path, serde_json::to_string_pretty(&body).expect("json")).expect("write run");
            eprintln!("  {} after {:.1}s", run.outcome, run.ticks.len() as f32 * DT);
            all.push((run, summary));
        }
    }
    let md = report(&options, &all);
    let path = options.out.join("report.md");
    std::fs::write(&path, &md).expect("write report");
    println!("{md}");
    eprintln!("fight_discovery: wrote {}", path.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(t: f32, beat: Option<(&str, Stage)>) -> Tick {
        Tick {
            t,
            phase: "Phase1".into(),
            beat: beat.map(|(p, s)| (p.to_string(), s)),
            boss_hp: 10,
            boss_alive: true,
            boss_present: true,
            player_hp: 5,
            player_resets: 0,
            threat_area: 0.0,
            threat_on_player: false,
            punishable: false,
            hittable: Vec::new(),
            aim: None,
            nearest: None,
            player_pos: ae::Vec2::ZERO,
            player_grounded: true,
            route: None,
            transfer: None,
        }
    }

    #[test]
    fn the_same_move_twice_is_two_beats_and_the_quiet_belongs_to_the_one_before() {
        use Stage::*;
        let script = [
            Some(("slam", Telegraph)),
            Some(("slam", Strike)),
            None,
            Some(("slam", Telegraph)),
            Some(("slam", Strike)),
            Some(("sweep", Telegraph)),
        ];
        let ticks: Vec<Tick> = script.iter().enumerate().map(|(i, b)| tick(i as f32 * DT, *b)).collect();
        let found = beats(&ticks);
        let names: Vec<&str> = found.iter().map(|b| b.profile.as_str()).collect();
        assert_eq!(names, ["slam", "slam", "sweep"]);
        assert!((found[0].rest_after_s - DT).abs() < 1e-6, "one quiet tick after the first slam");
        assert_eq!(found[1].rest_after_s, 0.0, "the second slam runs straight into the sweep");
    }

    /// A beat ended by something other than the boss's next move measured the
    /// interruption. The fight ending on a kill read as "no rest after the
    /// pair slam" (0.00s, its strike cut at 0.72 of 2.0s), and a phase change
    /// restarting the script read the same way; both fired the commitment
    /// finding for a move whose authored rest is 0.8s.
    #[test]
    fn a_beat_the_record_or_a_phase_change_ends_is_cut_and_left_out_of_the_medians() {
        use Stage::*;
        let mut ticks = Vec::new();
        let mut push = |phase: &str, beat: Option<(&str, Stage)>| {
            let mut t = tick(ticks.len() as f32 * DT, beat);
            t.phase = phase.into();
            ticks.push(t);
        };
        // A whole slam: telegraph, strike, 3 quiet ticks, then the sweep.
        push("Phase1", Some(("slam", Telegraph)));
        push("Phase1", Some(("slam", Strike)));
        for _ in 0..3 {
            push("Phase1", None);
        }
        push("Phase1", Some(("sweep", Telegraph)));
        push("Phase1", Some(("sweep", Strike)));
        // The phase changes inside the sweep's rest — the change lands on a
        // quiet tick, so the sweep's last tick is already Phase2 (the shape
        // the pair slam had before Enrage in every run)…
        push("Phase1", None);
        push("Phase2", None);
        push("Phase2", Some(("slam", Telegraph)));
        // …and the record ends three ticks into a strike (longer than the whole
        // slam's one, so counting it would move the median).
        for _ in 0..3 {
            push("Phase2", Some(("slam", Strike)));
        }
        let found = beats(&ticks);
        let cut: Vec<(&str, bool)> = found.iter().map(|b| (b.profile.as_str(), b.cut)).collect();
        assert_eq!(cut, [("slam", false), ("sweep", true), ("slam", true)]);

        let run = Run { policy: Policy::Sandbag, seed: 0, arena_area: 1.0, ticks, outcome: "timeout" };
        let summary = Summary { json: serde_json::Value::Null, beats: found };
        let table = move_table(&[(run, summary)]);
        let slam = &table["slam"];
        assert_eq!((slam.beats, slam.cut), (2, 1));
        assert!((slam.rest.expect("one whole slam") - 3.0 * DT).abs() < 1e-6, "the whole slam's rest, not the cut one's 0");
        assert!((slam.strike.expect("one whole slam") - DT).abs() < 1e-6, "the whole slam's strike, not the cut one's");
        assert_eq!(table["sweep"].rest, None, "every sweep was cut: nothing to say about its rest");
    }
}
