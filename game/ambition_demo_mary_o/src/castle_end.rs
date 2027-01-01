//! The end of a castle: a switch, the fall of the bridge, a gate, and who waits past it.
//!
//! A castle has no pole. Its goal is a switch (the block [`GOAL_SWITCH`]) past
//! the bridge of its boss, and a wall with a gate in it (the block
//! [`GOAL_GATE`]) is past the switch. A body takes the switch when it LANDS on
//! it. Then the end of the castle plays, one beat after the other
//! ([`CastleBeat`]), and each beat has its time, so the player sees each thing
//! (Jon, 2026-10-12: "There should be a sequence of beats to this so it
//! doesn't happen in a blink of an eye"): the switch goes down, charges go off
//! on the bridge, the planks break one by one, the lava takes the boss, the
//! gate opens, she walks to the one she saved, he thanks her, and the level
//! waits before it goes.
//!
//! The beat is a phase of the sequence of the level
//! ([`FlagPhase::Castle`]), so it rewinds with the sequence, and each reader
//! of "the level is at its end" (the clock, the hold on her controls, the
//! tally) reads it as it reads a pole. The level gives the bridge one view
//! that does not move (`Level.arena`), so each beat is in it.

use ambition_platformer2d::{actor::{BodyHealth, Invulnerability}, character::CharacterForm};
use ambition_platformer2d::character::{claim_control_hold, ControlHold, ControlHolds};
use ambition_platformer2d::actor::ActorConfig;
use ambition_platformer2d::cutscene::{CutsceneBeat, CutsceneScript, CutsceneTriggerQueue};
use ambition_platformer2d as ae;
use ambition_platformer2d::sim::DrivingParticipant;
use ambition_platformer2d::session::{LiveRoomInstance, LiveRoomOf, LiveRooms};
use ambition_platformer2d::effects::{FireworksRequest, FxRequest, VfxMessage, VfxWriter};
use ambition_platformer2d::world::rooms::{LiveRoomSpecs, RoomSpec};
use bevy::prelude::*;

use crate::flag::{FlagDrive, FlagPhase, FlagSequence};

/// The name of the block that is the switch of a castle.
pub const GOAL_SWITCH: &str = "goal_switch";
/// The name of the prop that draws the switch.
pub const SWITCH_ART: &str = "goal_switch_art";
/// The row of the sheet of the switch when it is down.
#[cfg_attr(not(feature = "render"), allow(dead_code))]
const PRESSED_ROW: &str = "pressed";
/// The side of the square the switch is drawn in, in world px. The base of the
/// square is on the floor, and the top of the button is the top of the block.
pub const SWITCH_ART_PX: f32 = 48.0;
/// How far the button goes down, in world px: the difference of its two rows.
const PRESS_DROP: f32 = 15.0;

/// The name of the block that is the gate of a castle.
pub const GOAL_GATE: &str = "goal_gate";
/// The name of the prop that draws the gate.
pub const GATE_ART: &str = "goal_gate_art";
/// The rows of the sheet of the gate, from down to up in the wall. The gate
/// that is down is the `idle` row: the engine draws no prop without one.
const GATE_ROWS: [&str; 6] = ["idle", "rise_1", "rise_2", "rise_3", "rise_4", "open"];

/// The cutscene in which the one she saved thanks her: a script of the pack's
/// `data/cutscenes/castle.ron`.
pub const RESCUE_CUTSCENE: &str = "mary_o_castle_rescue";
/// The character of the catalog that waits past the gate.
pub const RESCUED_CHARACTER_ID: &str = "mary_o_robot";


/// The beats of the end of a castle, in their sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CastleBeat {
    /// She is on the switch, and it goes down under her.
    Pressed,
    /// Charges go off along the bridge. Each plank is whole.
    Charges,
    /// The planks break one by one, from the switch.
    BridgeFalls,
    /// The boss falls, and the lava takes it.
    BossFalls,
    /// The boss is dead. Nothing moves.
    Aftermath,
    /// The gate goes up in the wall.
    GateOpens,
    /// She walks from the switch to the one she saved.
    Walks,
    /// He thanks her.
    Thanks,
    /// The level waits, so the player has the time of the victory.
    Victory,
}

impl CastleBeat {
    /// The seconds of a beat that ends on time. A beat with `None` ends on a
    /// fact of the world ([`CastleFacts`]).
    fn seconds(self, mary_o_pack: &ambition_platformer2d::content::PreparedContentPack, rules: &crate::rules::MaryORules,) -> Option<f32> {
        let castle = rules.castle_end;
        let beats = castle.beats;
        match self {
            Self::Pressed => Some(beats.pressed),
            Self::Charges => Some(beats.charges),
            Self::BridgeFalls | Self::BossFalls | Self::Walks => None,
            Self::Aftermath => Some(beats.aftermath),
            Self::GateOpens => Some(beats.gate_opens),
            Self::Thanks => Some(rescue_line_seconds(mary_o_pack) + beats.thanks_after_line),
            Self::Victory => Some(beats.victory),
        }
    }

    fn next(self) -> Option<Self> {
        Some(match self {
            Self::Pressed => Self::Charges,
            Self::Charges => Self::BridgeFalls,
            Self::BridgeFalls => Self::BossFalls,
            Self::BossFalls => Self::Aftermath,
            Self::Aftermath => Self::GateOpens,
            Self::GateOpens => Self::Walks,
            Self::Walks => Self::Thanks,
            Self::Thanks => Self::Victory,
            Self::Victory => return None,
        })
    }

    /// Which way she looks: at the bridge while it falls, and then at him.
    /// On the switch she looks the way she came to it.
    fn she_looks(self) -> Option<f32> {
        match self {
            Self::Pressed => None,
            beat if beat <= Self::Aftermath => Some(-1.0),
            _ => Some(1.0),
        }
    }
}


/// The switch of a castle, and where the end of the castle takes her.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastleGoal {
    /// The box of the switch. Its top is the top of the button, up.
    pub switch: ae::observation::Aabb,
    /// The x at which she stops, before the one she saved.
    pub stand_x: f32,
}

/// What a body does at the switch this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stomper {
    pub pos: ae::movement::Vec2,
    pub vel: ae::movement::Vec2,
    pub half: ae::movement::Vec2,
    /// The body stands on a thing.
    pub on_ground: bool,
}

impl Stomper {
    /// Did this body land on `switch`? Its feet are on the top of the switch,
    /// and it does not go up. A body that is over the switch, or at its side,
    /// did not press it (Jon, 2026-10-12: "the button triggers if you are
    /// above it, it doesn't work as a button that you stomp on").
    pub fn landed_on(&self, switch: &ae::observation::Aabb) -> bool {
        let feet = self.pos.y + self.half.y;
        self.on_ground
            && self.vel.y >= 0.0
            && (feet - switch.min.y).abs() <= 2.0
            && self.pos.x + self.half.x > switch.min.x
            && self.pos.x - self.half.x < switch.max.x
    }
}

/// The facts of the world that end a beat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CastleFacts {
    /// A plank of the bridge is whole.
    pub planks_left: bool,
    /// A boss of the castle is alive.
    pub boss_left: bool,
}

/// The end of a castle, as a pure function of `(state, goal, body, facts, dt)`.
///
/// Returns where the body is this tick, as [`crate::flag::step_flag_sequence`]
/// does for a pole. `None` in `Idle`: the player still plays.
pub fn step_castle_ending(mary_o_pack: &ambition_platformer2d::content::PreparedContentPack, rules: &crate::rules::MaryORules, seq: &mut FlagSequence,
    goal: &CastleGoal,
    body: Stomper,
    facts: CastleFacts,
    dt: f32,
) -> Option<FlagDrive> {
    // The body the sequence drives is the one IT last put down.
    let at = seq.driven.unwrap_or(body.pos);
    let out = step_beat(mary_o_pack, rules, seq, goal, Stomper { pos: at, ..body }, facts, dt);
    seq.driven = out.map(|drive| drive.pos);
    out
}

fn step_beat(mary_o_pack: &ambition_platformer2d::content::PreparedContentPack, rules: &crate::rules::MaryORules, seq: &mut FlagSequence,
    goal: &CastleGoal,
    body: Stomper,
    facts: CastleFacts,
    dt: f32,
) -> Option<FlagDrive> {
    let switch = goal.switch;
    let still = |pos: ae::movement::Vec2| {
        Some(FlagDrive {
            pos,
            vel: ae::movement::Vec2::ZERO,
            on_pole: false,
        })
    };
    // Her centre when her feet are on the button, `down` px under its top.
    let on_button = |down: f32| switch.min.y + down - body.half.y;
    let (score, beat, since) = match seq.phase {
        FlagPhase::Idle => {
            if !body.landed_on(&switch) {
                return None;
            }
            seq.phase = FlagPhase::Castle {
                score: rules.castle_end.switch_score,
                beat: CastleBeat::Pressed,
                since: 0.0,
            };
            // On the button, and not on its edge: it goes down under her.
            let x = body.pos.x.clamp(switch.min.x + body.half.x * 0.5, switch.max.x - body.half.x * 0.5);
            return still(ae::movement::Vec2::new(x, on_button(0.0)));
        }
        FlagPhase::Castle { score, beat, since } => (score, beat, since + dt),
        // A pole is not the goal of a castle, and after the tally she stays.
        _ => return still(body.pos),
    };

    let mut drive = FlagDrive {
        pos: body.pos,
        vel: ae::movement::Vec2::ZERO,
        on_pole: false,
    };
    let done = match beat {
        CastleBeat::Pressed => {
            drive.pos.y = on_button((since * rules.castle_end.press_speed).min(PRESS_DROP));
            false
        }
        CastleBeat::BridgeFalls => !facts.planks_left,
        CastleBeat::BossFalls => !facts.boss_left,
        CastleBeat::Walks => {
            let floor = switch.max.y - body.half.y;
            let x = (body.pos.x + rules.flag.walk_off_speed * dt).min(goal.stand_x.max(body.pos.x));
            // Off the button when her middle is past its edge.
            let y = if x < switch.max.x {
                body.pos.y
            } else {
                (body.pos.y + rules.castle_end.step_down_speed * dt).min(floor)
            };
            let arrived = x >= goal.stand_x && y >= floor;
            drive.pos = ae::movement::Vec2::new(x, y);
            if !arrived {
                drive.vel = ae::movement::Vec2::new(rules.flag.walk_off_speed, 0.0);
            }
            arrived
        }
        _ => false,
    };
    let done = done || beat.seconds(mary_o_pack, rules).is_some_and(|seconds| since >= seconds);
    seq.phase = match (done, beat.next()) {
        (false, _) => FlagPhase::Castle { score, beat, since },
        (true, Some(next)) => FlagPhase::Castle {
            score,
            beat: next,
            since: 0.0,
        },
        (true, None) => FlagPhase::Tallied { score },
    };
    Some(drive)
}

/// The box of the switch of a room, if the room ends on one.
pub fn room_switch(room: &RoomSpec) -> Option<ae::observation::Aabb> {
    block_named(room, GOAL_SWITCH)
}

fn block_named(room: &RoomSpec, name: &str) -> Option<ae::observation::Aabb> {
    room.world
        .blocks
        .iter()
        .find(|block| block.name == name)
        .map(|block| block.aabb)
}

/// The pack's cutscenes (`data/cutscenes/*.ron`).
pub fn cutscenes(mary_o_pack: &ambition_platformer2d::content::PreparedContentPack) -> &[CutsceneScript] {
    cutscenes_in(mary_o_pack)
}

fn cutscenes_in(pack: &ambition_platformer2d::content::PreparedContentPack) -> &[CutsceneScript] {
    ambition_platformer2d::cutscene::content_schema::lowered_cutscenes(pack)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// The script of the rescue, as the pack states it.
pub fn rescue_script(mary_o_pack: &ambition_platformer2d::content::PreparedContentPack) -> &CutsceneScript {
    rescue_script_in(mary_o_pack)
}

fn rescue_script_in(pack: &ambition_platformer2d::content::PreparedContentPack) -> &CutsceneScript {
    cutscenes_in(pack)
        .iter()
        .find(|script| script.id == RESCUE_CUTSCENE)
        .unwrap_or_else(|| panic!("the pack's cutscenes have no `{RESCUE_CUTSCENE}`"))
}

/// What he says: the banner of the rescue.
pub fn rescue_line(mary_o_pack: &ambition_platformer2d::content::PreparedContentPack) -> &str {
    rescue_line_in(mary_o_pack)
}

fn rescue_line_in(pack: &ambition_platformer2d::content::PreparedContentPack) -> &str {
    rescue_script_in(pack)
        .beats
        .iter()
        .find_map(|beat| match beat {
            CutsceneBeat::Banner { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("`{RESCUE_CUTSCENE}` shows no banner, so he says nothing"))
}

/// How long his line is on the screen: the banners of the rescue.
fn rescue_line_seconds(mary_o_pack: &ambition_platformer2d::content::PreparedContentPack) -> f32 {
    rescue_script(mary_o_pack)
        .beats
        .iter()
        .map(|beat| match beat {
            CutsceneBeat::Banner { seconds, .. } => *seconds,
            _ => 0.0,
        })
        .sum()
}

/// Put the pack's cutscenes in the library of the app, one time, when the app
/// is built: a provider gives the library the rows of its own ids.
pub fn install(app: &mut App) {
    crate::pack::PACK.state_cutscenes(app, crate::provider::MARY_O_EXPERIENCE);
    app.add_message::<FxRequest>();
    app.add_message::<FireworksRequest>();
    let sim = ambition_platformer2d::sim::SimScheduleExt::sim_schedule(app);
    app.configure_sets(sim, CastleEnding.run_if(a_live_room_has_a_switch));
}

/// The castle ending's rules: each acts only in a room with the switch, so
/// they run only there. The room's blocks are searched for the switch once a
/// tick, for all of them, instead of once in each.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CastleEnding;

/// Run condition of [`CastleEnding`]: a live room has a switch.
fn a_live_room_has_a_switch(rooms: Option<LiveRoomSpecs>, sequences: Query<Entity, With<FlagSequence>>) -> bool {
    rooms.is_some_and(|rooms| sequences.iter().any(|root| rooms.spec_of(root).and_then(room_switch).is_some()))
}

/// Each live room with a switch: its root, its instance, its switch and its
/// sequence. A castle is a live room's (O5): nothing here reads another
/// room's sequence or a body the game calls controlled.
fn castles<'a>(
    rooms: Option<&LiveRoomSpecs>,
    sequences: &'a Query<(Entity, &LiveRoomInstance, &FlagSequence)>,
) -> Vec<(Entity, LiveRoomInstance, ae::observation::Aabb, &'a FlagSequence)> {
    sequences
        .iter()
        .filter_map(|(root, room, sequence)| Some((root, *room, room_switch(rooms?.spec_of(root)?)?, sequence)))
        .collect()
}

/// Drive the end of a castle, and her body with it.
///
/// It is to a switch what `flag::run_flag_sequence` is to a pole. From the
/// switch to the tally she is where the beat puts her, nothing hurts her, and
/// each boss of her room stops where it is: it throws nothing more, and it
/// falls with its plank.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn run_castle_ending(
    poses: ambition_platformer2d::actor::BodyPoseAdmission,
    time: Res<ambition_platformer2d::sim::WorldTime>,
    rooms: Option<LiveRoomSpecs>,
    live: LiveRooms,
    broken: Option<Res<crate::bricks::BrokenBricks>>,
    geometry: LiveRoomOf<ae::world::RoomGeometry>,
    mut commands: Commands,
    mut sequences: Query<(Entity, &LiveRoomInstance, &mut FlagSequence)>,
    participants: Query<(Entity, &DrivingParticipant)>,
    mut bodies: Query<(
        Entity,
        &mut ae::actor::BodyKinematics,
        Option<&mut ae::movement::SweepSample>,
        Option<&ae::actor::BodyGroundState>,
        Option<&mut ae::actor::BodyModeState>,
        Option<&mut BodyHealth>,
        Option<&ActorConfig>,
        Option<&CharacterForm>,
    )>,
    mut holds: Query<&mut ControlHolds>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let rules_row = crate::rules::mary_o_rules(&packs);
    let rules: &crate::rules::MaryORules = &rules_row;
    let mary_o_generation = packs.of(&crate::pack::PACK);
    let mary_o_pack: &ambition_platformer2d::content::PreparedContentPack = &mary_o_generation;
    for (root, room, mut sequence) in &mut sequences {
        let Some(switch) = rooms.as_ref().and_then(|rooms| rooms.spec_of(root)).and_then(room_switch) else {
            continue;
        };
        let room = *room;
        // The others of this room: each boss, and the one she saved.
        let mut boss_left = false;
        let mut bosses = Vec::new();
        let mut he_is_at = None;
        for (entity, kin, _, _, _, health, config, worn) in &bodies {
            if live.of(entity) != Some(room) {
                continue;
            }
            if worn.is_some_and(|worn| worn.id() == RESCUED_CHARACTER_ID) {
                he_is_at = Some(kin.pos.x);
            }
            let is_boss = config.is_some_and(|config| crate::void_lizard::is_void_lizard_brain(&config.brain));
            if !is_boss || !health.is_some_and(|health| health.alive()) {
                continue;
            }
            boss_left = true;
            bosses.push(entity);
        }
        let planks_left = match (broken.as_deref(), geometry.in_room(room)) {
            (Some(broken), Some(room_geometry)) => crate::bricks::planks_left(broken, room, room_geometry).next().is_some(),
            _ => false,
        };
        let goal = CastleGoal {
            switch,
            // With nobody past the gate, she walks off as she does from a pole.
            stand_x: he_is_at.map_or(switch.max.x + rules.flag.walk_off_px, |x| x - rules.castle_end.stand_before_him),
        };
        let facts = CastleFacts { planks_left, boss_left };
        for (her, slot) in crate::flag::goal_takers(&sequence, room, &live, &participants) {
            let Ok((_, mut kin, mut sweep, ground, mode, health, ..)) = bodies.get_mut(her) else {
                continue;
            };
            let stomper = Stomper {
                pos: kin.pos,
                vel: kin.vel,
                half: kin.size() * 0.5,
                on_ground: ground.is_some_and(|ground| ground.on_ground),
            };
            let in_the_beats = sequence.castle_beat().is_some();
            let mut candidate = *sequence;
            let drive = step_castle_ending(mary_o_pack, rules, &mut candidate, &goal, stomper, facts, time.sim_dt());
            if let Some(drive) = &drive {
                if crate::flag::drive_her(&poses, her, drive, &mut kin, sweep.as_deref_mut(), mode).is_err() {
                    break;
                }
            }
            if candidate.active() && candidate.taker.is_none() {
                candidate.taker = Some(slot);
            }
            *sequence = candidate;
            crate::flag::hold_her_while_the_sequence_runs(
                &mut commands,
                her,
                &sequence,
                holds.get_mut(her).ok().as_deref_mut(),
            );
            if sequence.active() {
                for boss in &bosses { claim_control_hold(&mut commands, *boss, ControlHold::Sequence); }
            }
            // Nothing hurts her from the switch to the tally. The claim is taken on
            // the tick the beats start and released on the tick they end: another
            // owner of the same reason keeps its claim in each other tick.
            let now = sequence.castle_beat().is_some();
            if let Some(mut health) = health.filter(|_| now != in_the_beats) {
                health.health.invulnerable.set(Invulnerability::SCRIPTED, now);
            }
            if let Some(drive) = drive {
                let looks = sequence.castle_beat().and_then(|(beat, _)| beat.she_looks());
                if let Some(side) = looks.filter(|side| drive.vel.x == 0.0 && kin.facing != *side) {
                    kin.facing = side;
                }
            }
            if sequence.taker.is_some() {
                break;
            }
        }
    }
}

/// Charges go off along the bridge before it breaks.
///
/// On the first tick of [`CastleBeat::Charges`], one show of explosions is
/// asked for, along the planks of her room and a small distance over them.
/// The presentation spreads them over the beat.
pub fn charges_go_off_on_the_bridge(
    sequences: Query<(Entity, &LiveRoomInstance, &FlagSequence)>,
    rooms: Option<LiveRoomSpecs>,
    broken: Option<Res<crate::bricks::BrokenBricks>>,
    geometry: LiveRoomOf<ae::world::RoomGeometry>,
    mut fireworks: MessageWriter<FireworksRequest>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let rules_row = crate::rules::mary_o_rules(&packs);
    let rules: &crate::rules::MaryORules = &rules_row;
    let mary_o_generation = packs.of(&crate::pack::PACK);
    let mary_o_pack: &ambition_platformer2d::content::PreparedContentPack = &mary_o_generation;
    for (_, room, _, sequence) in castles(rooms.as_ref(), &sequences) {
        if sequence.castle_beat() == Some((CastleBeat::Charges, 0.0)) {
            charges_go_off_in(mary_o_pack, rules, room, broken.as_deref(), &geometry, &mut fireworks);
        }
    }
}

fn charges_go_off_in(
    mary_o_pack: &ambition_platformer2d::content::PreparedContentPack,
    rules: &crate::rules::MaryORules,
    room: LiveRoomInstance,
    broken: Option<&crate::bricks::BrokenBricks>,
    geometry: &LiveRoomOf<ae::world::RoomGeometry>,
    fireworks: &mut MessageWriter<FireworksRequest>,
) {
    let (Some(broken), Some(room_geometry)) = (broken, geometry.in_room(room)) else {
        return;
    };
    // The bridge: from its first plank to its last, and the top of its deck.
    let Some((left, right, deck)) = crate::bricks::planks_left(broken, room, room_geometry)
        .map(|plank| (plank.aabb.min.x, plank.aabb.max.x, plank.aabb.min.y))
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1), a.2.min(b.2)))
    else {
        return;
    };
    let mut show = FireworksRequest::around(Some(room), ae::movement::Vec2::new((left + right) * 0.5, deck));
    let look = rules.effects.bridge_fireworks;
    show.count = look.count;
    show.spread = ae::movement::Vec2::new((right - left) * look.across_share, look.height_px);
    show.duration = CastleBeat::Charges.seconds(mary_o_pack, rules).unwrap_or(1.0);
    fireworks.write(show);
}

/// The lava takes the boss.
///
/// After the switch is taken, a Void Lizard of her room that is in the lava
/// goes down at a fixed speed, with a splash each few ticks, and dies when it
/// is under: the lava is drawn over a body, so it is seen to go in, and its
/// death is one large splash. With no lava under it, it dies a few tiles
/// under the floor. One that did not fall dies `castle_end.boss_fall_limit_seconds` after its
/// bridge is gone. So the switch is a sure end of the boss, also when a post
/// held it up.
#[allow(clippy::type_complexity)]
pub fn the_lava_takes_the_boss(
    poses: ambition_platformer2d::actor::BodyPoseAdmission,
    sequences: Query<(Entity, &LiveRoomInstance, &FlagSequence)>,
    rooms: Option<LiveRoomSpecs>,
    live: LiveRooms,
    tick: Option<Res<ambition_platformer2d::sim::SimTick>>,
    mut vfx: VfxWriter,
    mut explosions: MessageWriter<FxRequest>,
    mut bosses: Query<(Entity, &ActorConfig, &mut ae::actor::BodyKinematics)>,
    // The lava's death is a defeat no hit caused (CR3): health to zero and
    // the death recorded as the placement says, with no bounty and no drops.
    // The splash and the explosion below are the lava's own.
    mut defeats: ambition_platformer2d::actors::body::UnstruckDefeats,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let rules_row = crate::rules::mary_o_rules(&packs);
    let rules: &crate::rules::MaryORules = &rules_row;
    for (root, castle, switch, sequence) in castles(rooms.as_ref(), &sequences) {
    let Some((beat, since)) = sequence.castle_beat() else {
        continue;
    };
    let pools = rooms
        .as_ref()
        .and_then(|rooms| rooms.spec_of(root))
        .map(crate::scenery::lava_pools_of)
        .unwrap_or_default();
    let out_of_time = beat > CastleBeat::BossFalls || (beat == CastleBeat::BossFalls && since > rules.castle_end.boss_fall_limit_seconds);
    let room = Some(castle);
    // The base of the switch is the line of the floor.
    let floor = switch.max.y;
    for (entity, config, mut kin) in &mut bosses {
        if !crate::void_lizard::is_void_lizard_brain(&config.brain) || !defeats.alive(entity) {
            continue;
        }
        if live.of(entity) != room {
            continue;
        }
        let (top, feet) = (kin.pos.y - kin.size().y * 0.5, kin.pos.y + kin.size().y * 0.5);
        let lava = pools
            .iter()
            .map(|(_, pool)| *pool)
            .find(|pool| kin.pos.x >= pool.min.x && kin.pos.x <= pool.max.x);
        let dies_at = match lava {
            _ if out_of_time => Some(kin.pos),
            Some(pool) if feet >= pool.min.y => {
                // In the lava: down at a fixed speed, and no way to the side.
                // The lava holds the speed; the step moves the body.
                let at = kin.pos;
                let desired = ae::actor::BodyKinematics { pos: at,
                    vel: ae::movement::Vec2::new(0.0, rules.castle_end.sink_speed), ..*kin };
                if poses.constrain(entity, &mut kin, None, desired).is_err() { continue; }
                if tick.as_ref().is_some_and(|tick| tick.get() % rules.castle_end.splash_ticks == 0) {
                    vfx.for_room(room).write(rules.effects.lava_splash.at(ae::movement::Vec2::new(kin.pos.x, pool.min.y)));
                }
                (top > pool.min.y + rules.castle_end.sunk_under).then_some(ae::movement::Vec2::new(kin.pos.x, pool.min.y))
            }
            None if top > floor + rules.castle_end.fallen_under => Some(kin.pos),
            _ => None,
        };
        let Some(at) = dies_at else {
            continue;
        };
        if !defeats.defeat(entity) {
            continue;
        }
        // Its death is seen: one explosion where it went, and the lava it throws.
        let effects = &rules.effects;
        explosions.write(
            FxRequest::classic(room, at)
                .with_scale(effects.boss_death_explosion_scale)
                .from_source(crate::provider::MARY_O_EXPERIENCE.into()),
        );
        vfx.for_room(room).write(effects.boss_death.at(at));
    }
    }
}

/// The gate opens when the boss is dead.
///
/// The art of the gate goes up through its rows in [`CastleBeat::GateOpens`]
/// (`dress_the_goal`). When it is up, its block is marked broken: the same
/// mark takes a broken brick out of the room, and it is whole again in the
/// next attempt. So the gate is a wall until the end of the castle opens it.
pub fn the_gate_opens(
    sequences: Query<(Entity, &LiveRoomInstance, &FlagSequence)>,
    rooms: Option<LiveRoomSpecs>,
    mut broken: ResMut<crate::bricks::BrokenBricks>,
    mut vfx: VfxWriter,
    mut sfx: ambition_platformer2d::effects::BodySfxWriter,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let rules_row = crate::rules::mary_o_rules(&packs);
    let rules: &crate::rules::MaryORules = &rules_row;
    for (root, room, _, sequence) in castles(rooms.as_ref(), &sequences) {
    let Some(gate) = rooms
        .as_ref()
        .and_then(|rooms| rooms.spec_of(root))
        .and_then(|room| block_named(room, GOAL_GATE))
    else {
        continue;
    };
    let base = ae::movement::Vec2::new((gate.min.x + gate.max.x) * 0.5, gate.max.y);
    let mut clank = |at: ae::movement::Vec2| {
        sfx.write_from(
            crate::provider::MARY_O_EXPERIENCE,
            ambition_platformer2d::effects::SfxMessage::Hit { pos: at },
        );
    };
    if sequence.castle_beat() == Some((CastleBeat::GateOpens, 0.0)) {
        // It comes off the floor.
        clank(base);
        vfx.for_room(Some(room)).write(VfxMessage::Cue(ambition_platformer2d::effects::CueAt::new(
            ambition_platformer2d::effects::ParticleCue::GateLift,
            base,
        )));
    }
    if gate_row(rules, sequence) == GATE_ROWS[GATE_ROWS.len() - 1] && broken.mark(room, GOAL_GATE) {
        clank(ae::movement::Vec2::new(base.x, gate.min.y));
    }
    }
}

/// The row of the sheet of the gate for the state of the sequence.
fn gate_row(rules: &crate::rules::MaryORules, sequence: &FlagSequence) -> &'static str {
    let last = GATE_ROWS.len() - 1;
    let row = match sequence.phase {
        FlagPhase::Castle { beat, .. } if beat < CastleBeat::GateOpens => 0,
        FlagPhase::Castle {
            beat: CastleBeat::GateOpens,
            since,
        .. } => (1 + (since / rules.castle_end.gate_step_seconds) as usize).min(last),
        FlagPhase::Castle { .. } | FlagPhase::Tallied { .. } => last,
        _ => 0,
    };
    GATE_ROWS[row]
}

/// The one she saved thanks her.
///
/// On the first tick of [`CastleBeat::Thanks`], his cutscene is asked for. The
/// beat is as long as his line, and the level does not wait for a button.
pub fn the_robot_thanks_her(
    sequences: Query<(Entity, &LiveRoomInstance, &FlagSequence)>,
    rooms: Option<LiveRoomSpecs>,
    queue: Option<ResMut<CutsceneTriggerQueue>>,
) {
    // A world with no cutscenes (a test of one rule) ends its castle with no line.
    let Some(mut queue) = queue else {
        return;
    };
    // His scene is his room's: each castle asks for its own.
    for (_, room, _, sequence) in castles(rooms.as_ref(), &sequences) {
        if sequence.castle_beat() == Some((CastleBeat::Thanks, 0.0)) {
            queue.request_in(RESCUE_CUTSCENE, room.ordinal());
        }
    }
}

/// The one she saved looks at her.
///
/// He stands and does not turn of his own will, so his side is written here,
/// each tick, from where she is.
pub fn he_looks_at_her(
    sequences: Query<(&LiveRoomInstance, &FlagSequence)>,
    participants: Query<(Entity, &DrivingParticipant)>,
    live: LiveRooms,
    mut bodies: Query<(Entity, &mut ae::actor::BodyKinematics, Option<&CharacterForm>)>,
) {
    // In each room, the one who took its goal, or the first seat there.
    let mut hers = Vec::new();
    for (room, sequence) in &sequences {
        let Some((her, _)) = crate::flag::goal_takers(sequence, *room, &live, &participants).into_iter().next() else {
            continue;
        };
        if let Ok((_, kin, _)) = bodies.get(her) {
            hers.push((*room, kin.pos.x));
        }
    }
    for (entity, mut kin, worn) in &mut bodies {
        if !worn.is_some_and(|worn| worn.id() == RESCUED_CHARACTER_ID) {
            continue;
        }
        let Some((_, her_x)) = hers.iter().find(|(room, _)| live.of(entity) == Some(*room)) else {
            continue;
        };
        let side = if *her_x < kin.pos.x { -1.0 } else { 1.0 };
        if kin.facing != side {
            kin.facing = side;
        }
    }
}

#[cfg(feature = "render")]
/// The switch shows that it is down, and the gate shows how far it is up.
///
/// Derived from the sequence each frame, so a rewind to before the switch puts
/// the button up and the gate down again.
pub fn dress_the_goal(
    mut commands: Commands,
    sequences: Query<(&LiveRoomInstance, &FlagSequence)>,
    live: LiveRooms,
    props: Query<(
        Entity,
        &ambition_platformer2d::render::rendering::PropVisual,
        Option<&ambition_platformer2d::render::rendering::PropClip>,
    )>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let rules_row = crate::rules::mary_o_rules(&packs);
    let rules: &crate::rules::MaryORules = &rules_row;
    use ambition_platformer2d::render::rendering::PropClip;
    for (entity, prop, clip) in &props {
        // The sequence of the prop's own room.
        let sequence = sequences.iter().find(|(room, _)| live.of(entity) == Some(**room)).map(|(_, sequence)| sequence);
        let row = match prop.name.as_str() {
            SWITCH_ART => sequence.is_some_and(|sequence| sequence.active()).then_some(PRESSED_ROW),
            GATE_ART => Some(sequence.map_or(GATE_ROWS[0], |sequence| gate_row(rules, sequence))),
            _ => continue,
        };
        let wanted = row.map(|row| {
            PropClip(ambition_platformer2d::sim_view::ClipRequest::only(row))
        });
        match wanted {
            Some(wanted) if clip != Some(&wanted) => {
                commands.entity(entity).insert(wanted);
            }
            None if clip.is_some() => {
                commands.entity(entity).remove::<PropClip>();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const HALF: ae::movement::Vec2 = ae::movement::Vec2::new(12.0, 16.0);

    fn goal() -> CastleGoal {
        CastleGoal {
            switch: ae::observation::Aabb::new(ae::movement::Vec2::new(118.0, 378.0), ae::movement::Vec2::new(18.0, 22.0)),
            stand_x: 260.0,
        }
    }

    fn on_the_switch(goal: &CastleGoal) -> Stomper {
        Stomper {
            pos: ae::movement::Vec2::new(118.0, goal.switch.min.y - HALF.y),
            vel: ae::movement::Vec2::ZERO,
            half: HALF,
            on_ground: true,
        }
    }

    /// Jon, 2026-10-12: "the button triggers if you are above it, it doesn't
    /// work as a button that you stomp on, which it should."
    #[test]
    fn only_a_body_that_lands_on_the_switch_presses_it() {
        let goal = goal();
        let landed = on_the_switch(&goal);
        let facts = CastleFacts::default();
        for (what, body) in [
            ("over it, in the air", Stomper { pos: landed.pos - ae::movement::Vec2::new(0.0, 60.0), on_ground: false, ..landed }),
            ("on a thing high over it", Stomper { pos: landed.pos - ae::movement::Vec2::new(0.0, 96.0), ..landed }),
            ("on the floor at its side", Stomper { pos: ae::movement::Vec2::new(80.0, goal.switch.max.y - HALF.y), ..landed }),
            ("up through its top", Stomper { vel: ae::movement::Vec2::new(0.0, -200.0), ..landed }),
        ] {
            let mut seq = FlagSequence::default();
            assert_eq!(step_castle_ending(&crate::pack::PACK.prepared(), &crate::rules::shipped_rules(), &mut seq, &goal, body, facts, DT), None, "a body {what} pressed the switch");
            assert_eq!(seq.phase, FlagPhase::Idle, "a body {what} pressed the switch");
        }
        let mut seq = FlagSequence::default();
        assert!(step_castle_ending(&crate::pack::PACK.prepared(), &crate::rules::shipped_rules(), &mut seq, &goal, landed, facts, DT).is_some());
        assert_eq!(seq.castle_beat(), Some((CastleBeat::Pressed, 0.0)));
    }

    /// Jon, 2026-10-12: "There should be a sequence of beats to this so it
    /// doesn't happen in a blink of an eye." Each beat comes in its sequence,
    /// the beats that wait for the world wait for it, and she ends before him,
    /// on the floor.
    #[test]
    fn the_beats_come_in_their_sequence_and_each_takes_its_time() {
        let goal = goal();
        let body = on_the_switch(&goal);
        let mut seq = FlagSequence::default();
        let mut seen = vec![];
        let mut ticks_in = std::collections::BTreeMap::<CastleBeat, u32>::new();
        let mut at = body.pos;
        for tick in 0..3000 {
            // The bridge takes one second to fall, and the boss one more.
            let facts = CastleFacts { planks_left: tick < 200, boss_left: tick < 320 };
            let drive = step_castle_ending(&crate::pack::PACK.prepared(), &crate::rules::shipped_rules(), &mut seq, &goal, body, facts, DT).expect("the sequence drives her");
            at = drive.pos;
            let Some((beat, _)) = seq.castle_beat() else {
                break;
            };
            if seen.last() != Some(&beat) {
                seen.push(beat);
            }
            *ticks_in.entry(beat).or_default() += 1;
            if beat <= CastleBeat::Walks {
                assert!(!seq.plays_the_cue(), "{beat:?} is the beat: the castle's own music plays until she reaches him");
            }
            if beat <= CastleBeat::BridgeFalls {
                assert!(facts.planks_left, "{beat:?} is the beat and the bridge is gone");
            }
            if beat >= CastleBeat::Aftermath {
                assert!(!facts.boss_left, "{beat:?} is the beat and the boss is alive");
            }
        }
        use CastleBeat::*;
        assert_eq!(seen, [Pressed, Charges, BridgeFalls, BossFalls, Aftermath, GateOpens, Walks, Thanks, Victory]);
        assert!(matches!(seq.phase, FlagPhase::Tallied { .. }), "the end of the castle has no end: {:?}", seq.phase);
        for (beat, ticks) in &ticks_in {
            assert!(*ticks >= 30, "{beat:?} was {ticks} ticks: the player does not see it");
        }
        // The cue starts with his thanks and ends by the end of the tally, so
        // the castle waits for nothing.
        let rules = crate::rules::shipped_rules();
        let heard = (ticks_in[&Thanks] + ticks_in[&Victory]) as f32 * DT + rules.level.cycle_dwell_seconds;
        assert!(heard >= rules.flag.victory_music_seconds, "the level waits for the cue: {heard} s of it are played");
        assert_eq!(at, ae::movement::Vec2::new(goal.stand_x, goal.switch.max.y - HALF.y), "she is not before him, on the floor");
    }

    /// The gate is a wall until the boss is dead, and it does not close again.
    #[test]
    fn the_gate_is_down_until_its_beat_and_up_after_it() {
        let phase = |beat, since| FlagSequence {
            phase: FlagPhase::Castle { score: 0, beat, since },
            ..Default::default()
        };
        assert_eq!(gate_row(&crate::rules::shipped_rules(), &FlagSequence::default()), "idle");
        assert_eq!(gate_row(&crate::rules::shipped_rules(), &phase(CastleBeat::Aftermath, 0.9)), "idle");
        assert_eq!(gate_row(&crate::rules::shipped_rules(), &phase(CastleBeat::GateOpens, 0.0)), "rise_1");
        assert_eq!(gate_row(&crate::rules::shipped_rules(), &phase(CastleBeat::GateOpens, 0.9)), "open");
        assert_eq!(gate_row(&crate::rules::shipped_rules(), &phase(CastleBeat::Walks, 0.0)), "open");
        let tallied = FlagSequence { phase: FlagPhase::Tallied { score: 0 }, ..Default::default() };
        assert_eq!(gate_row(&crate::rules::shipped_rules(), &tallied), "open");
    }
}
