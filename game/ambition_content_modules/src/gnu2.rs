//! GNU2's conductor: the giant's armored sequel, which GNU-ton calls in at
//! his enrage (GNUTON-GNU2-FINALE).
//!
//! GNU2 is a boss placement of GNU-ton's arena, held in a sealed cell under
//! its floor, out of the camera's zone. It sleeps until GNU-ton enrages (or is
//! beaten: `successors_wake: Enraged`). Awake, it opens a pair of portals
//! (`ambition.portal.held_pair`): one end in the cell's east wall facing
//! west, the other in the arena's west wall facing east, each taller than
//! it. It walks east into the one and comes out of the other still walking
//! east (`ambition.boss.walk`), and the pair closes once it is wholly out.
//! The game glues a pair by a rotation (`PortalTuning`'s `Rotation`), and two
//! ends that face opposite ways are the identity under it: up stays up. Two
//! ends facing the same way are a half turn, which brought GNU2 into the hall
//! on its back. A boss flies (no gravity), so it walks level, and each end is
//! centred where its body passes.
//!
//! In the arena, GNU2 takes a position next to the first giant. Its back
//! gives the fighters another standing surface.

use ambition_boss_special_port::{BossConduct, BossConductPort, BossWalkPort, DrawnPart, DrawnRow, DrawnRowPort,
    LimbHold, LimbPose, LimbPosePort, LimbStrike, LimbStrikePort, MountView, MountViewPort, MountWalk, RoomHall};
use ambition_combat_port::{BodySound, BodySoundPort, Burst, BurstPort, CameraShake, CameraShakePort, EffectPort, Place};
use ambition_extension_sdk::{
    phases::BOSS_CONDUCT, record, CodeIdentity, EntryCode, EntryDescriptor, Fault, IdlePolicy, Invocation, Limits,
    ModuleDescriptor, ModuleKey, Port, SchemaKey, TriggerBinding, API_VERSION,
};
use ambition_portal_port::{HeldPortalPair, HeldPortalPairPort, PortalEnd};
use bevy_math::Vec2;
use crate::gnu_ton::choreography::{Cue, Hall, Move, Stage, blows::{self, Arm, Exit}};
use crate::gnu_ton::conductor::{SFX_LAND, SFX_WHOOSH, outlet_contact, surface_impact};

/// The behaviour id of the boss it conducts.
pub const GNU2_ID: &str = "gnu2";
/// The row drawn during the walk through the entrance.
pub const ENTRY_WALK_ROW: &str = "armed_walk";

/// The giant's stride (world units a second), as GNU-ton's giant walks.
pub const WALK_SPEED: f32 = 135.0;
/// It does not walk for less than this.
const WALK_MIN: f32 = 24.0;
/// Its walk row is drawn while it moves faster than this.
const WALKING: f32 = 20.0;
/// Distance between the giants' bodies when they stand in formation.
const FLANK_GAP: f32 = 144.0;

/// The entrance pair and the clearance around its body.
const ENTRY_PAIR_SLOT: u32 = 0;
const ENTRY_PAD: f32 = 40.0;
/// How far over the hall's floor its feet come out of the far end. Its
/// placement holds it as far over the cell's floor: it does not fall, and a
/// body that is not standing is stopped by a face its feet only touch, which
/// is where each floor meets the plane of the end it passes.
const EXIT_LIFT: f32 = 2.0;
/// How far past the hall's wall its back is when it has come through.
const CLEAR: f32 = 8.0;
/// Feet within this of the arena's floor: it is in the hall.
const ARRIVED: f32 = 48.0;

/// Called, it is heard before it is seen: the view goes to the west wall
/// while its steps come nearer behind it (one each `ENTRY_STEP`), then the
/// pair opens (Jon, 2026-12-09: "establish the entrance location early
/// enough to frame it smoothly").
const ENTRY_TELL: f32 = 1.7;
const ENTRY_STEP: f32 = 0.55;
const ARRIVAL_POSE: f32 = 0.85;
const PUNCH_PAIR_SLOT: u32 = 1;
const PUNCH_TELL: f32 = 0.80;
const PUNCH_GAP: f32 = 5.5;

const SFX_STOMP: &str = "boss.gnu_ton.stomp";
const SFX_SNORT: &str = "boss.gnu_ton.snort";
const SFX_PORTAL_OPEN: &str = "boss.gnu_ton.portal_open";
const DUST: [f32; 4] = [0.55, 0.45, 0.35, 1.0];

record! {
    /// The conductor's memory, on GNU2.
    pub struct Conductor = SchemaKey::new(crate::PROVIDER, "gnu2.conductor", 3);
    /// The arena's floor and walls (its predecessor's hall), once seen: the
    /// predecessor may be gone by the time it is called.
    1 arena_known: bool,
    2 arena_floor: f32,
    3 arena_left: f32,
    4 arena_right: f32,
    /// The pair's two ends, fixed when it was opened; and whether it is.
    5 pair_open: bool,
    6 near_at: [f32; 2],
    7 far_at: [f32; 2],
    8 half_length: f32,
    /// It has come into the arena.
    9 arrived: bool,
    15 walk_t: f32,
    16 rest_t: f32,
    23 entry_t: f32,
    24 arrival_t: f32,
    25 flank: f32,
    26 in_formation: bool,
    27 punch_t: Option<f32>,
    28 punch_wait: f32,
    29 punch_arm: u32,
    30 punch_outlet: [f32; 2],
    31 punch_way: [f32; 2],
    32 punch_generation: u32,
    33 last_fist: Option<[f32; 2]>,
    34 punch_contact: bool,
    35 entry_art_min: Option<[f32; 2]>,
    36 entry_art_max: [f32; 2],
}

/// The entrance walk's art bounds relative to the body center, in world units.
pub struct EntranceArtPort;

impl Port for EntranceArtPort {
    const KEY: ambition_extension_sdk::PortKey = ambition_extension_sdk::PortKey::new("ambition.gnu2.entrance_art", 1);
    const ROLE: ambition_extension_sdk::PortRole = ambition_extension_sdk::PortRole::Observation;
    type Value = [f32; 4];

    fn encode(value: &Self::Value, bytes: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, bytes);
    }

    fn decode(reader: &mut ambition_extension_sdk::wire::WireReader<'_>) -> Result<Self::Value, ambition_extension_sdk::wire::WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}

/// GNU-ton can give the escort a turn to attack.
pub struct ScholarReadyPort;

impl Port for ScholarReadyPort {
    const KEY: ambition_extension_sdk::PortKey = ambition_extension_sdk::PortKey::new("ambition.gnu2.scholar_ready", 1);
    const ROLE: ambition_extension_sdk::PortRole = ambition_extension_sdk::PortRole::Observation;
    type Value = bool;

    fn encode(value: &bool, bytes: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, bytes);
    }

    fn decode(reader: &mut ambition_extension_sdk::wire::WireReader<'_>) -> Result<bool, ambition_extension_sdk::wire::WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}

impl Conductor {
    /// The arena it fights in, once seen.
    pub fn arena(&self) -> Option<RoomHall> {
        self.arena_known.then_some(RoomHall { floor: self.arena_floor, left: self.arena_left, right: self.arena_right })
    }

    /// GNU2 has reached its first standing position in the arena.
    pub fn in_formation(&self) -> bool {
        self.in_formation
    }

    pub fn punching(&self) -> bool {
        self.punch_t.is_some()
    }

    pub fn needs_entrance_art(&self) -> bool {
        !self.arrived && self.entry_art_min.is_none()
    }

    fn entrance_bounds(&self, size: [f32; 2]) -> [f32; 4] {
        self.entry_art_min.map_or_else(|| body_bounds(size), |[left, top]| {
            let [right, bottom] = self.entry_art_max;
            [left, top, right, bottom]
        })
    }

    /// GNU2 is in view and still approaching its place in the hall.
    pub fn exhibition(&self, y: f32) -> bool {
        self.arena().is_some_and(|hall| y < hall.floor)
            && (self.pair_open || (self.arrived && !self.in_formation))
    }

    /// Called and not yet in the hall: where it will come out of the hall's
    /// west wall, a body of `size` standing on the floor there. The view
    /// frames it before the pair opens (Jon, 2026-12-09: "the camera should
    /// anticipate the arrival").
    pub fn entrance(&self, size: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
        let hall = self.arena().filter(|_| self.entry_t > 0.0 && !self.arrived)?;
        let [_, top, right, _] = self.entrance_bounds(size);
        let center = hall.floor - size[1] * 0.5 - EXIT_LIFT;
        Some(([hall.left, center + top], [hall.left + (size[0] * 1.2).max(right), hall.floor]))
    }

    /// The pair's ends while it is open, for tests and inspectors.
    pub fn entry_pair(&self) -> Option<([f32; 2], [f32; 2])> {
        self.pair_open.then_some((self.near_at, self.far_at))
    }
}

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        key: ModuleKey::new(crate::PROVIDER, "gnu2"),
        api: API_VERSION,
        code: CodeIdentity::StaticNative {
            build: None,
            crate_name: env!("CARGO_PKG_NAME").into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        schemas: vec![Conductor::schema()],
        entries: vec![EntryDescriptor {
            replies: Vec::new(),
            key: "conduct".into(),
            phase: BOSS_CONDUCT,
            trigger: TriggerBinding { port: BossConductPort::KEY, selector: GNU2_ID.into() },
            reads: vec![MountViewPort::KEY, ScholarReadyPort::KEY, EntranceArtPort::KEY],
            writes: vec![Conductor::KEY],
            requests: vec![
                BossWalkPort::KEY,
                DrawnRowPort::KEY,
                HeldPortalPairPort::KEY,
                CameraShakePort::KEY,
                BurstPort::KEY,
                BodySoundPort::KEY,
                EffectPort::KEY,
                LimbPosePort::KEY,
                LimbStrikePort::KEY,
            ],
            after: Vec::new(),
            limits: Limits { max_requests: 12 },
            on_idle: IdlePolicy::Invoke,
            run: EntryCode::Native(conduct),
        }],
    }
}

fn walk(inv: &mut Invocation<'_>, to_x: f32, speed: f32) -> Result<(), Fault> {
    inv.submit::<BossWalkPort>(MountWalk { to_x, speed })
}

fn stand(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    walk(inv, 0.0, 0.0)
}

fn row(inv: &mut Invocation<'_>, name: &str, elapsed: f32, looping: bool) -> Result<(), Fault> {
    inv.submit::<DrawnRowPort>(DrawnRow::body(name, elapsed, looping))
}

fn dust(inv: &mut Invocation<'_>, at: [f32; 2], count: u32, speed: f32) -> Result<(), Fault> {
    inv.submit::<BurstPort>(Burst { at, count, speed, color: DUST, kind: "dust".into() })
}

fn play(inv: &mut Invocation<'_>, cue: &str, at: [f32; 2]) -> Result<(), Fault> {
    inv.submit::<BodySoundPort>(BodySound { cue: cue.into(), at: Place::World(at) })
}

/// An upright end whose line is centred on `at`, its room side `side`.
fn upright(at: [f32; 2], half_length: f32, side: f32) -> PortalEnd {
    PortalEnd { at, normal: [side, 0.0], half_length, half_thickness: None }
}

fn body_bounds([width, height]: [f32; 2]) -> [f32; 4] {
    [-width * 0.5, -height * 0.5, width * 0.5, height * 0.5]
}

/// The center offset and half length of the entrance opening.
fn entrance_opening(height: f32, [_, art_top, _, art_bottom]: [f32; 4]) -> (f32, f32) {
    let half = height * 0.5;
    let top = (-half).min(art_top) - ENTRY_PAD;
    let bottom = half.max(art_bottom) + ENTRY_PAD;
    ((top + bottom) * 0.5, (bottom - top) * 0.5)
}

fn conduct(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let b: BossConduct = inv.trigger::<BossConductPort>()?.clone();
    let dt = inv.dt();
    let mut c = Conductor::load(inv)?;
    let [x, y] = b.position;
    let [w, h] = b.size;
    let feet = y + h * 0.5;
    let rig = match inv.observe::<MountViewPort>() {
        Ok(rig) => Some(rig.clone()),
        Err(Fault::MissingObservation(_)) => None,
        Err(fault) => return Err(fault),
    };
    if let Some(rig) = &rig {
        for limb in &rig.limbs {
            inv.submit::<DrawnRowPort>(DrawnRow {
                on: DrawnPart::Limb(limb.slot.clone()), names: vec!["none".into()], elapsed: 0.0, looping: false,
            })?;
        }
        if c.punch_t.is_none() || !b.alive {
            hold_fists(inv, rig, None)?;
        }
    }

    // The arena is its predecessor's hall: seen while GNU-ton fights, kept.
    if let Some(hall) = b.predecessor.and_then(|p| p.hall) {
        c.arena_known = true;
        c.arena_floor = hall.floor;
        c.arena_left = hall.left;
        c.arena_right = hall.right;
    }
    // A GNU2 with no arena to come into fights where it stands.
    let arena = c.arena().or(b.hall);
    if b.awake && c.needs_entrance_art() {
        let [left, top, right, bottom] = match inv.observe::<EntranceArtPort>() {
            Ok(bounds) => *bounds,
            Err(Fault::MissingObservation(_)) => body_bounds(b.size),
            Err(fault) => return Err(fault),
        };
        c.entry_art_min = Some([left, top]);
        c.entry_art_max = [right, bottom];
    }
    let art = c.entrance_bounds(b.size);
    let trailing = (w * 0.5).max(-art[0]);
    // Its feet at the arena's floor: it is in the hall's chart.
    let in_hall = c.arena().is_some_and(|hall| (feet - hall.floor).abs() <= ARRIVED);
    if !c.arrived {
        // Keep walking until the trailing art clears the opening.
        c.arrived = match c.arena() {
            Some(hall) => in_hall && x - trailing > hall.left + CLEAR && x < hall.right,
            None => b.awake,
        };
    }

    if !b.alive {
        stand(inv)?;
        c.pair_open = false;
        c.punch_t = None;
        inv.submit::<DrawnRowPort>(DrawnRow::body_as_engine())?;
        return c.store(inv);
    }

    // ── Asleep in its cell ──
    if !b.awake {
        stand(inv)?;
        c.rest_t += dt;
        row(inv, "armed_rest", c.rest_t, true)?;
        return c.store(inv);
    }

    // ── Called: the pair, and the walk through it ──
    if !c.arrived {
        if c.entry_t == 0.0 {
            if let Some(hall) = c.arena() {
                play(inv, SFX_SNORT, [hall.left, hall.floor - h * 0.5])?;
                inv.submit::<CameraShakePort>(CameraShake { amplitude_px: 7.0 })?;
            }
        }
        let before = c.entry_t;
        c.entry_t += dt;
        // Its steps, louder as it nears the wall; then each stride through.
        let steps = |t: f32| (t / ENTRY_STEP).floor();
        if steps(c.entry_t) > steps(before) {
            if let Some(hall) = c.arena() {
                let near = (c.entry_t / ENTRY_TELL).min(1.0);
                play(inv, SFX_STOMP, [hall.left, hall.floor])?;
                inv.submit::<CameraShakePort>(CameraShake { amplitude_px: 5.0 + 9.0 * near })?;
            }
        }
        if c.entry_t < ENTRY_TELL {
            stand(inv)?;
            row(inv, "armed_roar", c.entry_t, false)?;
            return c.store(inv);
        }
        if let (false, Some(hall), Some(reach)) = (c.pair_open, c.arena(), b.reach) {
            // Each end is centred where its body passes and reaches past it
            // both ways: a body cut by the plane past an end snags on it (a
            // body passes an opening only whole). It comes out with its feet
            // `EXIT_LIFT` over the hall's floor. The near end is in the
            // cell's east wall, ahead of it; the far one in the hall's west wall.
            let (offset, half_length) = entrance_opening(h, art);
            c.half_length = half_length;
            c.near_at = [x + w * 0.5 + reach[1], y + offset];
            c.far_at = [hall.left, hall.floor - h * 0.5 - EXIT_LIFT + offset];
            c.pair_open = true;
            play(inv, SFX_PORTAL_OPEN, c.far_at)?;
            play(inv, SFX_SNORT, b.position)?;
        }
        if c.pair_open {
            inv.submit::<HeldPortalPairPort>(HeldPortalPair {
                slot: ENTRY_PAIR_SLOT,
                ends: [
                    upright(c.near_at, c.half_length, -1.0),
                    upright(c.far_at, c.half_length, 1.0),
                ],
                looks: [24, 25],
                closes_on_use: false,
                opening_s: 0.0, frame_cast: false, guide_rims: false,
            })?;
        }
        // East into the cell's wall, and on east out of the hall's: the pair
        // maps east to east. Its middle past the near end is the tick before
        // the pair takes it: what it is told now it does on the far side.
        let through = in_hall || c.pair_open && x > c.near_at[0];
        let to = match c.arena() {
            Some(hall) if through => hall.left + w.max(trailing + 2.0 * CLEAR),
            _ => c.near_at[0] + w,
        };
        walk(inv, to, WALK_SPEED)?;
        c.walk_t += dt;
        row(inv, ENTRY_WALK_ROW, c.walk_t, true)?;
        return c.store(inv);
    }
    // Close the entrance when the whole body clears it.
    if c.pair_open {
        c.pair_open = false;
        play(inv, SFX_STOMP, [x, feet])?;
        dust(inv, [x, feet], 32, 300.0)?;
        inv.submit::<CameraShakePort>(CameraShake { amplitude_px: 24.0 })?;
    }
    c.arrival_t += dt;
    if c.arrival_t < ARRIVAL_POSE {
        stand(inv)?;
        row(inv, "armed_roar", c.arrival_t, false)?;
        return c.store(inv);
    }

    let mark = arena.zip(b.predecessor).map(|(hall, scholar)| {
        let left = hall.left + w * 0.5 + 16.0;
        let right = (hall.right - w * 0.5 - 16.0).max(left);
        let distance = w + FLANK_GAP;
        if c.flank == 0.0 {
            let room_left = scholar.position[0] - left;
            let room_right = right - scholar.position[0];
            c.flank = if room_left >= distance || room_left >= room_right { -1.0 } else { 1.0 };
        }
        (scholar.position[0] + c.flank * distance).clamp(left, right)
    });
    let has_rider = b.predecessor.is_some_and(|scholar| scholar.alive
        && (scholar.position[0] - x).abs() < w * 0.5 + 20.0 && scholar.position[1] < y);
    let has_boarder = b.target_body.is_some_and(|body| (body.position[0] - x).abs() < w * 0.5 + 20.0
        && body.position[1] + body.size[1] * 0.5 < feet - 70.0);
    c.in_formation |= mark.is_some_and(|mark| (mark - x).abs() <= WALK_MIN);
    let carries_fighter = c.in_formation && (has_rider || has_boarder);
    if let (Some(hall), Some(rig)) = (arena, rig.as_ref()) {
        if c.in_formation && perform_punch(inv, &mut c, &b, rig, hall, !carries_fighter, dt)? {
            stand(inv)?;
            return c.store(inv);
        }
    }
    match mark {
        Some(mark) if !carries_fighter && (mark - x).abs() > WALK_MIN => walk(inv, mark, WALK_SPEED)?,
        _ => stand(inv)?,
    }
    if b.velocity[0].abs() > WALKING {
        c.walk_t += dt;
        row(inv, if b.velocity[0] > 0.0 { "armed_walk" } else { "armed_walk_back" }, c.walk_t, true)?;
    } else {
        c.walk_t = 0.0;
        c.rest_t += dt;
        row(inv, "armed_rest", c.rest_t, true)?;
    }
    c.store(inv)
}

fn hold_fists(inv: &mut Invocation<'_>, rig: &MountView, striking: Option<(&str, Vec2, Vec2)>) -> Result<(), Fault> {
    for limb in &rig.limbs {
        let pose = striking.filter(|(slot, ..)| *slot == limb.slot);
        let (position, velocity) = pose
            .map_or((rig.position, [0.0, 0.0]), |(_, pos, vel)| (pos.to_array(), vel.to_array()));
        inv.submit::<LimbPosePort>(LimbPose { slot: limb.slot.clone(), hold: Some(LimbHold {
            position, velocity, facing: if limb.slot == blows::FIST_LEFT { -1.0 } else { 1.0 },
            stowed: pose.is_none(),
        }) })?;
    }
    Ok(())
}

fn perform_punch(inv: &mut Invocation<'_>, c: &mut Conductor, b: &BossConduct, rig: &MountView,
                 hall: RoomHall, can_start: bool, dt: f32) -> Result<bool, Fault> {
    let giant = Vec2::from_array(b.position);
    c.punch_wait = (c.punch_wait - dt).max(0.0);
    if c.punch_t.is_none() {
        let Some(target) = b.target_body.filter(|body| body.position[1] + body.size[1] * 0.5 > hall.floor - 160.0)
        else { return Ok(false) };
        let aim = Vec2::from_array(target.position);
        if !can_start || c.punch_wait > 0.0 || b.velocity[0].abs() > WALKING || (aim.x - giant.x).abs() > 1000.0 {
            return Ok(false);
        }
        match inv.observe::<ScholarReadyPort>() {
            Ok(&true) => {}
            Ok(&false) | Err(Fault::MissingObservation(_)) => return Ok(false),
            Err(fault) => return Err(fault),
        }
        let arm = blows::arm((aim.x - giant.x).signum(), None, false);
        let blow = Exit::Up.blow(arm);
        let limb = blows::limb(blow);
        let Some(fist) = rig.limbs.iter().find(|body| body.slot == limb.slot) else { return Ok(false) };
        let stage = Stage {
            hall: Hall { floor: hall.floor, left: hall.left, right: hall.right },
            homes: [giant; 2], scholar: giant, fist: Vec2::from_array(fist.size),
        };
        let side = blows::side(&stage, giant, Vec2::from_array(b.size), blow, Exit::Down, aim);
        let Some((outlet, way)) = blows::far_end(&stage, giant, Vec2::from_array(b.size), blow, Exit::Down, side, aim, 1.0)
        else { return Ok(false) };
        c.punch_t = Some(0.0);
        c.punch_arm = arm.code();
        c.punch_outlet = outlet.to_array();
        c.punch_way = way.to_array();
        c.punch_generation = c.punch_generation.wrapping_add(1);
        c.punch_contact = false;
        play(inv, "boss.gnu_ton.blow_windup", b.position)?;
        play(inv, SFX_PORTAL_OPEN, c.punch_outlet)?;
    }
    let t = c.punch_t.unwrap_or_default();
    let Some(arm) = Arm::of_code(c.punch_arm) else { return Ok(false) };
    // The arm rises into a horizontal mouth. The fist falls from the other mouth.
    let blow = Exit::Up.blow(arm);
    let limb = blows::limb(blow);
    let strike = blows::strike_for_open(&limb, PUNCH_TELL);
    if t >= PUNCH_TELL + strike {
        c.punch_t = None;
        c.punch_wait = PUNCH_GAP;
        c.last_fist = None;
        hold_fists(inv, rig, None)?;
        return Ok(false);
    }
    let striking = t >= PUNCH_TELL;
    let cue = Cue { mv: Move::PortalPunch, striking, t: if striking { t - PUNCH_TELL } else { t },
        dur: if striking { strike } else { PUNCH_TELL }, tel_dur: PUNCH_TELL, beat_t: t, clock: t };
    let part = striking.then(|| blows::part(&limb, cue.t, strike - cue.t));
    let (rows, elapsed, looping) = blows::gnu(blow, true, &cue, part);
    inv.submit::<DrawnRowPort>(DrawnRow {
        on: DrawnPart::Body, names: rows.iter().map(|name| (*name).into()).collect(), elapsed, looping,
    })?;
    let near = giant + limb.line;
    let normal = limb.normal.normalize_or_zero();
    let half = limb.half * blows::opening(&cue, &limb);
    if half > 0.0 {
        let end = |at, normal| PortalEnd { at, normal, half_length: half, half_thickness: None };
        inv.submit::<HeldPortalPairPort>(HeldPortalPair { slot: PUNCH_PAIR_SLOT,
            ends: [end(near.to_array(), normal.to_array()), end(c.punch_outlet, c.punch_way)],
            looks: [24, 25], closes_on_use: false,
            opening_s: 0.0, frame_cast: false, guide_rims: false,
        })?;
    }
    if let Some(body) = rig.limbs.iter().find(|body| body.slot == limb.slot) {
        let depth = part.and_then(|part| blows::depth(&limb, part));
        let (pos, vel) = blows::limb_path(near, -normal, Vec2::from_array(body.size), giant, depth, c.last_fist.map(Vec2::from_array), dt);
        hold_fists(inv, rig, depth.map(|_| (limb.slot, pos, vel)))?;
        c.last_fist = depth.map(|_| pos.to_array());
        if part.is_some_and(|part| blows::hurts(&limb, part)) {
            inv.submit::<LimbStrikePort>(LimbStrike { slot: limb.slot.into(), generation: c.punch_generation,
                half_extent: limb.strike_half.to_array(), damage: limb.damage, knockback: limb.knockback,
                hit_sfx: Some(SFX_LAND.into()) })?;
            let way = Vec2::from_array(c.punch_way);
            c.punch_contact |= body.struck > 0;
            if !c.punch_contact {
                if let Some(at) = outlet_contact(body, Vec2::from_array(c.punch_outlet), way, limb.half) {
                    c.punch_contact = true;
                    surface_impact(inv, at, way, (at.y - hall.floor).abs() <= 2.0, false, false)?;
                }
            }
        }
    }
    if let Some(blows::Part::Strike(elapsed)) = part {
        if blows::comes_through(&limb, elapsed - dt, elapsed) {
            play(inv, SFX_WHOOSH, c.punch_outlet)?;
        }
    }
    c.punch_t = Some(t + dt);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upright_end_is_centred_where_it_is_asked() {
        let end = upright([100.0, 628.0], 272.0, 1.0);
        assert_eq!(end.at, [100.0, 628.0]);
        assert_eq!(end.normal, [1.0, 0.0]);
    }
}
