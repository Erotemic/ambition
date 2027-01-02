//! Wolfenstein's conductor: it walks the monster and performs his moves.
//!
//! His scripted pattern decides WHICH move and WHEN (its `Special` keys: tell,
//! strike, rest). This decides everything that is the move's own: where he
//! goes, the volume each move swings, the row he is drawn with
//! (`ambition.boss.conducted_pose`).
//!
//! ⭐ THE FIGHT'S SHAPE (`docs/planning/game/bosses.md`, "Wolfenstein — the
//! leash"). He was built to obey, and the wolf in him cannot. He runs on the
//! charge in the bolts of his neck, and each big move spends it. Every cycle
//! ends in the galvanize: lightning on the marks, and then his charge is
//! spent and he goes flat. That is the long punish window. He is a biped the
//! whole fight (Jon, 2026-10-17).
//!
//! - The rake: claws across in front of him, a step on each blow. Two blows,
//!   three from the transition on (the last one high).
//! - The hammer: both fists down; a shock runs the floor both ways. His fists
//!   stick in the floor after it.
//! - The lunge: he drops low, then leaps and bites. He skids, and holds the
//!   landing.
//! - The bound (from the transition on): a lunge into the wall behind you, a
//!   kick off it, and a lunge back. He lands winded.
//! - The howl: a ring that pushes you off him. From the transition on it
//!   calls two Failed Prototypes when none are left.
//! - The galvanize: hands on his bolts; sparks mark three places (one under
//!   you); lightning strikes them. Then he is flat until his next tell.
//! - The arc lash: a hand on a bolt, the other pointing at you; the line he
//!   points along is marked, and the current goes down it. It answers a
//!   player on a gallery or in the air.
//!
//! His room is dark, and he lies asleep on a slab under a sheet (Jon,
//! 2026-11-11: "on a bench with a sheet covering him to start, (sleeping so
//! no tongue and dead droopy eyes), waiting, and then he powers up"), the
//! coils at its sides crackling, until you come near enough to see him (his
//! encounter's `wake_radius`). Then his intro: a beat of dark; the coils fire
//! and their flash shows him on the slab; dark; more lightning; dark; the
//! lights flicker on, the coils strike his bolts, he throws off the sheet,
//! gets down and the power goes through him; he roars in the lightning under his name card
//! (`ambition.boss.stage`); and he leaps back from you, to give you room
//! before the fight. Between the phases
//! lightning strikes him, he shakes, and he howls. At a third of his health
//! (the encounter's enrage) he draws a syringe of serum, drives it into his
//! neck, and the surge grows him (`ambition.boss.scale`). When he dies, the
//! coils pour everything into him in a white flash, and the charge goes out of
//! him: his bolts sputter and the lights flicker with them, he howls once,
//! weakly, and falls; the coils blow and the room goes dark; the last spark;
//! and the lights come back, slowly, on his body.
//!
//! Every volume is measured from his art (the renderer's `wolfenstein`), in
//! the renderer's own frame pixels (its 320 px frame; the sheet publishes it
//! larger) from the frame's top left, and carried into the world by [`PX`]
//! about the middle of his body box, which is his position.

use ambition_boss_special_port::{
    BossConduct, BossConductPort, BossGuard, BossGuardPort, BossScale, BossScalePort, BossStage, BossStagePort,
    BossSummon, BossSummonPort, ConductedPose, ConductedPosePort, DrawnRow, DrawnRowPort, Pose,
};
use ambition_combat_port::{
    AttackMarkPort, BodySoundPort, BurstPort, CuePort, CameraShakePort, HeldDamageBox, HeldDamageBoxPort,
    HeldRay, HeldRayPort, Lightning, LightningAura, LightningAuraPort, LightningPort, RidingHitbox,
    RidingHitboxPort, RidingKnockback, Where,
};
use crate::conduct_kit::{LivePart, ease, ease_out, play, burst, shake, riding};
use crate::cues::{self, cue, cue_toward};
use ambition_extension_sdk::{native_module, 
    phases::BOSS_CONDUCT, record, EntryDescriptor, Fault, Invocation, Limits,
    ModuleDescriptor, Port, SchemaKey, TriggerBinding,
};
use bevy_math::Vec2;

use crate::danger;

/// The behaviour id of the boss it conducts.
pub const WOLFENSTEIN_ID: &str = "wolfenstein_boss";

/// His body box in the art: 165 frame pixels tall.
const BODY_PX: f32 = 165.0;
/// The height of the body his lengths were authored for, in world units.
const AUTHORED_HEIGHT: f32 = 100.0;
/// The middle of his body box (129, 75, 45 x 165 frame pixels): his
/// position.
const BODY_CENTRE: Vec2 = Vec2::new(151.5, 157.5);

/// His body as big as it is in the world. Every volume is measured on his
/// art, and the box he is built with ([`BossConduct::size`]) says how many
/// world units one frame pixel is. Every reach, step and speed authored for
/// a 100-unit body grows with him, so a bigger build and the serum's growth
/// change no number here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// World units per frame pixel.
    px: f32,
}

impl Body {
    /// The body his lengths were authored for: 100 units tall.
    pub const AUTHORED: Body = Body { px: AUTHORED_HEIGHT / BODY_PX };

    /// The body whose box is `height` world units tall.
    pub fn of_height(height: f32) -> Self {
        Self { px: height.max(1.0) / BODY_PX }
    }

    /// How many times the authored body he is.
    pub fn grown(self) -> f32 {
        self.px / Self::AUTHORED.px
    }

    /// A length authored for the 100-unit body, at this one.
    fn len(self, authored: f32) -> f32 {
        authored * self.grown()
    }

    /// A sheet point (pixels, art facing right) as an offset from his
    /// position, unflipped.
    fn art(self, x: f32, y: f32) -> Vec2 {
        (Vec2::new(x, y) - BODY_CENTRE) * self.px
    }

    /// A sheet box (pixels: left, top, right, bottom) as `(centre, half)`
    /// from his position, unflipped.
    fn art_box(self, x0: f32, y0: f32, x1: f32, y1: f32) -> (Vec2, Vec2) {
        let (a, b) = (self.art(x0, y0), self.art(x1, y1));
        ((a + b) * 0.5, (b - a) * 0.5)
    }

    /// His soles (pixel 240): standing, his position is this far above the
    /// floor.
    pub fn feet_below(self) -> f32 {
        self.art(0.0, 240.0).y
    }

    /// How far his body reaches ahead of and behind his position.
    fn body_half(self) -> f32 {
        self.art(172.0, 0.0).x
    }

    /// The bolts in his neck, standing.
    fn bolts(self) -> Vec2 {
        self.art(156.0, 112.0)
    }

    /// His bolts as he lies on his slab (`bench_sleep`, and `bench_wake`
    /// until he sits up): the renderer's bolt point moves by (-51.5, +56.2)
    /// frame pixels from `idle` frame 0 to lying, carried onto [`Self::bolts`].
    fn bench_bolts(self) -> Vec2 {
        self.art(156.0 - 51.5, 112.0 + 56.2)
    }

    /// His bolts as he is down on his hands or doubled over (`flatline`,
    /// `hammer_stuck`, `winded`, `lunge_skid`, `stab_recover`).
    fn low_bolts(self) -> Vec2 {
        self.art(188.0, 161.0)
    }

    /// His body. It hurts to touch only while a move is live.
    pub fn trunk(self) -> (Vec2, Vec2) {
        self.art_box(129.0, 75.0, 174.0, 240.0)
    }
}

/// The far bolt, behind his neck from the near one: the gap the current
/// jumps (authored body).
const FAR_BOLT: Vec2 = Vec2::new(-15.0, 3.0);
/// The ellipse of his aura round his body box, about its middle (authored
/// body).
const AURA_HALF: Vec2 = Vec2::new(34.0, 56.0);

const TRUNK_DAMAGE: i32 = 1;
const TRUNK_KNOCKBACK: f32 = 1.2;
// Short, so that it ends with the strike and not in the window after it.
const TRUNK_REARM: f32 = 0.2;

/// He lurches toward you between moves (`walk`: 8 frames of 125 ms), faster
/// from the transition on.
const WALK_SPEED: f32 = 80.0;
const WALK_SPEED_UNLEASHED: f32 = 120.0;
/// He stops this far (position to you) to rake.
const STANDOFF: f32 = 46.0;

/// The rake: where his claw tips go across in front of him (`rake_a`
/// frames 1-3, `rake_b` 1-3), from his shoulder to a standing player's knees.
impl Body {
    pub fn rake_box(self) -> (Vec2, Vec2) {
        self.art_box(165.0, 95.0, 262.0, 225.0)
    }
}
/// The high last blow of three (`rake_c` frames 4-6): both claws down in
/// front of him from over his head.
impl Body {
    pub fn overhead_box(self) -> (Vec2, Vec2) {
        self.art_box(160.0, 100.0, 298.0, 235.0)
    }
}
const RAKE_DAMAGE: i32 = 1;
const RAKE_KNOCKBACK: f32 = 1.2;
const OVERHEAD_DAMAGE: i32 = 2;
const OVERHEAD_KNOCKBACK: f32 = 1.6;
/// Each blow starts this far into the strike, and steps him this far on.
const BLOW_AT: [f32; 3] = [0.0, 0.3, 0.6];
const BLOW_S: f32 = 0.3;
const RAKE_STEP: f32 = 22.0;

/// The hammer: both fists into the floor in front of him (`hammer_slam`
/// frames 1-3).
impl Body {
    pub fn fists_box(self) -> (Vec2, Vec2) {
        self.art_box(190.0, 190.0, 252.0, 242.0)
    }
}
/// Where the fists meet the floor: the shocks start here.
impl Body {
    fn fists_x(self) -> f32 {
        self.art(232.0, 0.0).x
    }
}
const HAMMER_DAMAGE: i32 = 2;
const HAMMER_KNOCKBACK: f32 = 1.6;
/// A shock runs the floor both ways from his fists (held boxes 0 and 1).
const SHOCK_SPEED: f32 = 460.0;
const SHOCK_HALF: Vec2 = Vec2::new(22.0, 16.0);
const SHOCK_DAMAGE: i32 = 1;
const SHOCK_KNOCKBACK: f32 = 1.1;
const SHOCK_LIFETIME_S: f32 = 4.0;
/// Their boxes' mark slots, past those of the move he makes meanwhile.
const SHOCK_MARKS: u32 = 3;
/// The marks of the floor each shock still has to roll, of the lash, and of the
/// ring that keeps you off his serum.
const LANE_MARKS: u32 = 5;
const LASH_MARK: u32 = 7;
const KEEP_OFF_MARK: u32 = 8;
/// His fists stay in the floor this long after the strike, then he pulls them
/// out (`attack_down` frames 8-9).
const STUCK_S: f32 = 0.7;
const PULL_S: f32 = 0.25;

/// The lunge: his whole body long and low, claws and jaws first (`lunge`).
impl Body {
    pub fn lunge_box(self) -> (Vec2, Vec2) {
        self.art_box(150.0, 92.0, 305.0, 228.0)
    }
}
/// The stab (`stab`, frames 1-5): his near arm out and down at you, the
/// knife hand driving its claws to the height of a body your size.
impl Body {
    pub fn stab_box(self) -> (Vec2, Vec2) {
        self.art_box(212.0, 172.0, 286.0, 238.0)
    }
}
const STAB_DAMAGE: i32 = 2;
const STAB_KNOCKBACK: f32 = 1.4;
/// He steps in at most this far (authored body) as the arm goes out, to put
/// the claws on you; less when you are nearer.
const STAB_STEP: f32 = 70.0;
/// The step is over by this part of the strike (later when he is grown); the claws are live from
/// `STAB_LIVE.0` to `STAB_LIVE.1` of it.
const STAB_STEP_U: f32 = 0.35;
const STAB_LIVE: (f32, f32) = (0.18, 0.62);
/// How long his pattern's stabs strike: the tell draws the ground it covers.
const STAB_S: f32 = 0.5;
/// Overreached after it (`stab_recover`, 8 frames of 80 ms): the opening.
const OVERREACH_S: f32 = 0.64;
const LUNGE_DAMAGE: i32 = 2;
const LUNGE_KNOCKBACK: f32 = 1.5;
/// He bites across this much of the room at most, and stops short of the wall.
/// It was 620, in a slide along the floor at up to 2400 px/s: too far, too
/// fast, and it looked unnatural (Jon, 2026-10-21). Now a leap ([`Leap`]).
const LUNGE_REACH: f32 = 420.0;
/// How long it flies: longer the farther he goes, inside these.
const LUNGE_AIR_S: (f32, f32) = (0.36, 0.62);
/// Every leap crosses the floor at this speed (px/s) and falls at this rate
/// (px/s²), whoever he is after: his weight. "Jumping around too fast" (Jon,
/// 2026-12-22) was an eased curve that peaked at 2800 px/s and never fell.
const LEAP_SPEED: f32 = 800.0;
const LEAP_GRAVITY: f32 = 1300.0;
const WALL_GAP: f32 = 12.0;
/// He slides on this far after the strike, over this long.
const SKID: f32 = 44.0;
const SKID_S: f32 = 0.4;
/// He holds the landing this long, the slide in it, before he can move.
const LANDED_S: f32 = 0.7;

/// The bound: up into the wall behind you (to this high over the floor), a
/// hold on the wall, then a leap back to the floor this far from the wall.
/// The two leaps take the time they need; the hold is what is left of the
/// strike, so he lands on the same beat from any distance.
const BOUND_HIGH: f32 = 130.0;
const BOUND_BACK: f32 = 360.0;
/// A wall farther than this (world px) is out of his reach: he leaps past
/// you to the floor and springs back from it.
const BOUND_REACH: f32 = 560.0;
const BOUND_AIR_S: (f32, f32) = (0.42, 0.72);
const BOUND_BACK_S: f32 = 0.5;

/// A leap from one place to another in a set time: level across, and up and
/// down under one gravity.
#[derive(Clone, Copy, Debug)]
struct Leap {
    from: Vec2,
    to: Vec2,
    air: f32,
}

impl Leap {
    /// In the air as long as [`LEAP_SPEED`] takes, inside `(least, most)`.
    fn new(from: Vec2, to: Vec2, (least, most): (f32, f32)) -> Self {
        Self { from, to, air: ((to.x - from.x).abs() / LEAP_SPEED).clamp(least, most) }
    }

    fn at(self, t: f32) -> Vec2 {
        let t = t.clamp(0.0, self.air);
        let k = t / self.air;
        let straight = self.from + (self.to - self.from) * k;
        straight - Vec2::Y * (0.5 * LEAP_GRAVITY * t * (self.air - t))
    }
}

/// He lands winded: the window after the bound, until his next tell.
const WINDED_S: f32 = 1.6;

/// The howl: a ring round him that pushes you off.
impl Body {
    pub fn howl_box(self) -> (Vec2, Vec2) {
        self.art_box(20.0, 55.0, 283.0, 242.0)
    }
}
const HOWL_DAMAGE: i32 = 1;
const HOWL_KNOCKBACK: f32 = 2.2;
/// From the transition on, a howl calls this many of the pack when none are
/// left.
const PACK: u32 = 2;
const PACK_CHARACTER: &str = "npc_evil_failed_prototype";
const PACK_HALF: [f32; 2] = [18.0, 20.0];
const PACK_HEALTH: u32 = 3;

/// The arc lash: a ray out of the bolts in his neck (his arm points the
/// way), along the line he aims at you, this far or to a wall, through any
/// portal it meets (held ray 5), drawn as a strike.
const LASH_REACH: f32 = 460.0;
const LASH_WIDTH: f32 = 40.0;
const LASH_DAMAGE: i32 = 1;
const LASH_KNOCKBACK: f32 = 1.3;
/// The aim follows you through the tell until this part of it, then holds:
/// the dodge is a read of the line, not a guess.
const LASH_LOCK: f32 = 0.7;
/// It aims no lower than level and no higher than this far up.
const LASH_UP_MAX_DEG: f32 = 80.0;

/// The galvanize: three marks, one under you and one each side; lightning
/// strikes each from the ceiling: a ray down to the floor (held rays 2-4),
/// drawn as a strike.
const MARK_SPREAD: f32 = 230.0;
const BOLT_WIDTH: f32 = 48.0;
const BOLT_DAMAGE: i32 = 2;
const BOLT_KNOCKBACK: f32 = 1.4;
const BOLT_S: f32 = 0.3;

/// The underside of the throne room's ceiling over its floor
/// (`castle_godwin_throne_area.ron`: floor 832, ceiling 48 thick).
const CEILING: f32 = 784.0;

const SHAKE_HAMMER: f32 = 9.0;
const SHAKE_BOLT: f32 = 8.0;
const SHAKE_HOWL: f32 = 5.0;
const SHAKE_LANDING: f32 = 6.0;

const SPARK: [f32; 4] = [1.0, 0.93, 0.72, 1.0];
const ARC: [f32; 4] = [0.66, 0.84, 1.0, 1.0];
const RING: [f32; 4] = [0.90, 0.88, 0.80, 0.9];
/// The serum's acid green.
const SERUM: [f32; 4] = [0.55, 1.0, 0.35, 1.0];

/// Every cue his body makes. ⛔ A cue the bank does not hold plays NOTHING
/// and says nothing: these name cues `sfx.bank.txt` ships. All are his own but
/// the skylight's glass.
pub const BODY: [&str; 12] = [
    SFX_RAKE, SFX_BITE, SFX_LUNGE, SFX_HAMMER, SFX_SHOCK, SFX_HOWL, SFX_ZAP, SFX_STRIKE, SFX_SPUTTER, SFX_STEP, SFX_LAND,
    SFX_GLASS,
];
const SFX_RAKE: &str = "boss.wolfenstein.rake";
const SFX_BITE: &str = "boss.wolfenstein.bite";
const SFX_LUNGE: &str = "boss.wolfenstein.lunge";
const SFX_HAMMER: &str = "boss.wolfenstein.hammer";
const SFX_SHOCK: &str = "boss.wolfenstein.shock";
const SFX_HOWL: &str = "boss.wolfenstein.howl";
/// His lightning (Jon, 2026-10-18: "more like a zap+thunderclap rather than
/// an upward beep ... Not every lightning should thunderclap, but we do it for
/// effect and when there is an impact"): an arc that hits nothing zaps; one
/// that strikes him, or the floor, or opens his intro, strikes.
const SFX_ZAP: &str = "boss.wolfenstein.zap";
const SFX_STRIKE: &str = "boss.wolfenstein.strike";
const SFX_SPUTTER: &str = "boss.wolfenstein.sputter";
const SFX_STEP: &str = "boss.wolfenstein.step";
const SFX_LAND: &str = "boss.wolfenstein.land";
const SFX_GLASS: &str = "vfx.generic_world.ice_shatter";

/// His moves: the `Special` keys his pattern names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Rake,
    RakeThrice,
    Hammer,
    Lunge,
    Bound,
    Howl,
    Galvanize,
    Lash,
    Stab,
}

impl Move {
    pub const ALL: [Move; 9] =
        [Move::Rake, Move::RakeThrice, Move::Hammer, Move::Lunge, Move::Bound, Move::Howl, Move::Galvanize, Move::Lash, Move::Stab];

    pub fn key(self) -> &'static str {
        match self {
            Move::Rake => "wolf_rake",
            Move::RakeThrice => "wolf_rake_thrice",
            Move::Hammer => "wolf_hammer",
            Move::Lunge => "wolf_lunge",
            Move::Bound => "wolf_bound",
            Move::Howl => "wolf_howl",
            Move::Galvanize => "wolf_galvanize",
            Move::Lash => "wolf_lash",
            Move::Stab => "wolf_stab",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mv| mv.key() == key)
    }

    fn code(self) -> u32 {
        Self::ALL.iter().position(|mv| *mv == self).unwrap_or(0) as u32 + 1
    }

    fn of_code(code: u32) -> Option<Self> {
        code.checked_sub(1).and_then(|i| Self::ALL.get(i as usize).copied())
    }

    /// How many blows a rake strikes.
    fn blows(self) -> usize {
        match self {
            Move::RakeThrice => 3,
            _ => 2,
        }
    }
}

record! {
    /// The conductor's memory, on the monster.
    pub struct Conductor = SchemaKey::new(crate::PROVIDER, "wolfenstein.conductor", 8);
    /// The room, measured once.
    1 hall_known: bool,
    2 hall_floor: f32,
    3 hall_left: f32,
    4 hall_right: f32,
    /// The live part, or none.
    5 live: Option<LivePart>,
    10 clock: f32,
    11 ticks: u32,
    /// Where the strike started, and how many of its blows have struck.
    12 step_from: f32,
    13 blows_struck: u32,
    /// The strike's one-shot onset has been spent.
    14 fired: bool,
    /// Where the lunge goes.
    15 lunge_to: f32,
    /// The bound: the wall it goes to, and the floor it comes back to.
    16 wall_x: f32,
    17 bound_back_x: f32,
    18 bound_from_y: f32,
    /// After-states, each with seconds since it began: the skid, the fists
    /// stuck in the floor, winded after the bound, flat after the galvanize.
    19 skid: Option<f32>,
    20 stuck: Option<f32>,
    21 winded: Option<f32>,
    22 flat: Option<f32>,
    /// The shocks rolling the floor: where each is (none when it has hit a
    /// wall), and its generation.
    23 shock_left: Option<f32>,
    24 shock_right: Option<f32>,
    25 shock_generation: u32,
    /// The galvanize's three marks, and its generation.
    26 mark0: f32,
    27 mark1: f32,
    28 mark2: f32,
    29 bolt_generation: u32,
    /// Seconds until his body can hurt again.
    30 trunk_rearm: f32,
    31 stride: f32,
    /// His intro is over (or his first move has started): he fights.
    32 woke: bool,
    /// He has been through a transition: the leash is broken.
    33 unleashed: bool,
    /// Shaking in the lightning between two phases: seconds into it.
    34 rearing: Option<f32>,
    /// How many times a howl has called the pack.
    35 pack_calls: u32,
    /// The lash's aim (a unit direction, unflipped by side: world) and its
    /// generation; where it leaves his hand.
    36 lash_dx: f32,
    37 lash_dy: f32,
    38 lash_generation: u32,
    /// Coming up out of a rake: seconds into it.
    39 recover: Option<f32>,
    /// The serum (his third phase): seconds into it, while it runs.
    40 serum: Option<f32>,
    /// The serum is in him: he is grown, faster, and green with it.
    41 serumed: bool,
    /// Dead: seconds since he died.
    42 dead_for: Option<f32>,
    /// His intro: seconds since his encounter woke (a player came near his
    /// slab). `None` while he sleeps.
    43 intro: Option<f32>,
    /// The leap back from his slab: where it starts and where it lands.
    44 leap_from: f32,
    45 leap_to: f32,
    /// Overreached after a stab: seconds into hauling himself back.
    46 overreached: Option<f32>,
    /// While he takes the serum: seconds until his bolts may throw you back
    /// again.
    47 keep_off: f32,
    /// He has turned round: seconds into coming round (`turn`).
    48 turning: Option<f32>,
    /// Only a body that lived in this room can start the death scene.
    49 lived: bool,
}

type Part = crate::conduct_kit::Part<Move>;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hall {
    floor: f32,
    left: f32,
    right: f32,
}

impl Conductor {
    /// The move being performed and whether it is striking, for tests and
    /// inspectors.
    pub fn performing(&self) -> Option<(Move, bool)> {
        self.part().map(|p| (p.mv, p.striking))
    }

    /// Flat after the galvanize, his charge spent, for tests and inspectors.
    pub fn flat(&self) -> bool {
        self.flat.is_some()
    }

    /// Winded after the bound, for tests and inspectors.
    pub fn winded(&self) -> bool {
        self.winded.is_some()
    }

    /// His fists in the floor after the hammer, for tests and inspectors.
    pub fn stuck(&self) -> bool {
        self.stuck.is_some()
    }

    /// Overreached after a stab.
    pub fn overreached(&self) -> bool {
        self.overreached.is_some()
    }

    /// A shock is rolling the floor, for tests and inspectors.
    pub fn shock_rolling(&self) -> bool {
        self.shock_left.is_some() || self.shock_right.is_some()
    }

    /// The leash is broken (he has been through a transition), for tests and
    /// inspectors.
    pub fn unleashed(&self) -> bool {
        self.unleashed
    }

    fn part(&self) -> Option<Part> {
        self.live.as_ref()?.part(Move::of_code)
    }

    fn set_part(&mut self, part: Option<Part>, remaining: f32) {
        self.live = part.map(|part| LivePart::keep(part, Move::code, remaining));
    }

    /// What the last tick said remains of the live part.
    fn last_remaining(&self) -> f32 {
        self.live.as_ref().map_or(0.0, |live| live.remaining)
    }

    fn marks(&self) -> [f32; 3] {
        [self.mark0, self.mark1, self.mark2]
    }

    /// The lunge's leap, and when in its strike he leaves the floor: he
    /// crouches until then, and lands as it ends.
    fn lunge_leap(&self, stand_y: f32, dur: f32) -> (Leap, f32) {
        let leap = Leap::new(Vec2::new(self.step_from, stand_y), Vec2::new(self.lunge_to, stand_y), LUNGE_AIR_S);
        (leap, (dur - leap.air).max(0.0))
    }

    /// The bound's leap to its wall (or to the floor past you, when `perch_y`
    /// is the floor's), its leap back, and when in its strike that one starts.
    fn bound_leaps(&self, perch_y: f32, stand_y: f32, dur: f32) -> (Leap, Leap, f32) {
        let perch = Vec2::new(self.wall_x, perch_y);
        let out = Leap::new(Vec2::new(self.step_from, self.bound_from_y), perch, BOUND_AIR_S);
        let back = Leap { from: perch, to: Vec2::new(self.bound_back_x, stand_y), air: BOUND_BACK_S };
        (out, back, (dur - BOUND_BACK_S).max(out.air))
    }

    /// In one of his windows: the charge is out of him, and he can be hit.
    fn open(&self) -> bool {
        self.low() || self.recover.is_some()
    }

    /// In a window that has him down on his hands or doubled over.
    fn low(&self) -> bool {
        [self.skid, self.stuck, self.winded, self.flat, self.overreached].iter().any(Option::is_some)
    }

    /// He stands still in a window or a story beat: no walk, no move of his own.
    fn holding_still(&self) -> bool {
        self.skid.is_some()
            || self.stuck.is_some()
            || self.winded.is_some()
            || self.flat.is_some()
            || self.rearing.is_some()
            || self.recover.is_some()
            || self.overreached.is_some()
            || self.serum.is_some()
    }

    /// The serum is running in him (the story beat of his third phase), for
    /// tests and inspectors.
    pub fn taking_the_serum(&self) -> bool {
        self.serum.is_some()
    }

    /// The serum is in him, for tests and inspectors.
    pub fn serumed(&self) -> bool {
        self.serumed
    }
}

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        schemas: vec![Conductor::schema()],
        entries: vec![EntryDescriptor {
            writes: vec![Conductor::KEY],
            requests: vec![
                ConductedPosePort::KEY,
                DrawnRowPort::KEY,
                BurstPort::KEY,
                CuePort::KEY,
                AttackMarkPort::KEY,
                LightningPort::KEY,
                LightningAuraPort::KEY,
                CameraShakePort::KEY,
                BossSummonPort::KEY,
                RidingHitboxPort::KEY,
                HeldDamageBoxPort::KEY,
                HeldRayPort::KEY,
                BodySoundPort::KEY,
                BossGuardPort::KEY,
                BossScalePort::KEY,
                BossStagePort::KEY,
            ],
            limits: Limits { max_requests: 64 },
            ..EntryDescriptor::new(
                "conduct",
                BOSS_CONDUCT,
                TriggerBinding { port: BossConductPort::KEY, selector: WOLFENSTEIN_ID.into() },
                conduct,
            )
        }],
        ..native_module!(crate::PROVIDER, "wolfenstein")
    }
}

/// Lightning from the ceiling at `x` down to `land`, and the sparks where it
/// lands: a strike that shows (the transition's), not one that hurts (a ray).
fn lightning(inv: &mut Invocation<'_>, x: f32, ceiling: f32, land: Vec2) -> Result<(), Fault> {
    let key = format!("strike@{}", x.round() as i32);
    bolt(inv, &key, Where::World([x, ceiling]), Where::World(land.into()), "strike", STRIKE_HOLD_S)?;
    burst(inv, land, 16, 300.0, SPARK, "spark")
}
const STRIKE_HOLD_S: f32 = 0.24;

/// While he takes the serum, nobody comes near (Jon, 2026-10-21: "have
/// lightning push the player away if they try to get too close when that
/// transition is happening, but not so far away where they can't see the
/// presentation"): inside `SERUM_KEEP_OFF` (body px) of his middle a bolt from
/// his neck throws you back, at a fixed speed so the throw is short, at most
/// every `SERUM_THROW_EVERY_S`.
const SERUM_KEEP_OFF: f32 = 150.0;
const SERUM_THROW: (f32, f32) = (520.0, -0.5);
const SERUM_THROW_EVERY_S: f32 = 0.7;
const SERUM_THROW_DAMAGE: i32 = 1;

/// A bolt of `look` from `from` to `to`, held `hold` seconds; asked again
/// under the same `key`, the same bolt held on.
fn bolt(inv: &mut Invocation<'_>, key: &str, from: Where, to: Where, look: &str, hold: f32) -> Result<(), Fault> {
    inv.submit::<LightningPort>(Lightning { key: key.into(), from, to, look: look.into(), glow: None, hold_s: hold })
}

/// Where a stab's step from `from` to `to` has him `t` seconds into a strike of
/// `dur`: fast out and slow in. It starts at twice its mean speed, which is his
/// top speed at most, however far he has grown to step.
fn stab_x(from: f32, to: f32, t: f32, dur: f32) -> f32 {
    let step_s = (dur * STAB_STEP_U).max(2.0 * (to - from).abs() / LEAP_SPEED);
    from + (to - from) * ease_out((t / step_s).min(1.0))
}

/// What his live move is about to hit (`crate::danger`), from its tell until
/// it has hit. `aim` is where he goes, struck now: until the strike it follows
/// you.
#[allow(clippy::too_many_arguments)]
fn warn(inv: &mut Invocation<'_>, c: &Conductor, b: Body, hall: Hall, part: Part, pos: Vec2, side: f32, aim: f32, perch_y: f32) -> Result<(), Fault> {
    let Part { mv, striking, t, dur } = part;
    let u = t / dur;
    let stand_y = hall.floor - b.feet_below();
    let from = Vec2::new(if striking { c.step_from } else { pos.x }, stand_y);
    let (lo, hi) = (Vec2::new(hall.left, hall.floor - CEILING), Vec2::new(hall.right, hall.floor));
    // A box of his art with his position at `at`, facing `side`.
    let placed = |(centre, half): (Vec2, Vec2), at: Vec2, side: f32| danger::within((at + Vec2::new(centre.x * side, centre.y), half), lo, hi);
    let told = if striking { 1.0 } else { u };
    match mv {
        Move::Rake | Move::RakeThrice => {
            let last = mv.blows() - 1;
            let live = BLOW_S * 0.6;
            if !striking || t < BLOW_AT[last] + live {
                let far = from + Vec2::X * side * b.len(RAKE_STEP) * (last as f32 + ease(live / BLOW_S));
                let last_box = if mv == Move::RakeThrice { b.overhead_box() } else { b.rake_box() };
                danger::area(inv, 0, danger::both(placed(b.rake_box(), from, side), placed(last_box, far, side)), told)?;
            }
        }
        // The shocks draw their own ground once they roll.
        Move::Hammer if !striking => {
            danger::area(inv, 0, placed(b.fists_box(), from, side), told)?;
            for (slot, end) in [(0, hall.left), (1, hall.right)] {
                shock_path(inv, slot, b, hall, from.x + side * b.fists_x(), end, told)?;
            }
        }
        Move::Lunge => {
            let to = if striking { c.lunge_to } else { aim };
            let leap = Leap::new(from, Vec2::new(to, stand_y), LUNGE_AIR_S);
            // He crouches into the strike: the light closes as he leaves the floor.
            let told = if striking { 0.7 + 0.3 * t / (dur - leap.air).max(1e-3) } else { 0.7 * u };
            leap_ahead(inv, 0, b, leap, side, told, lo, hi)?;
        }
        Move::Bound => {
            let perch = Vec2::new(c.wall_x, perch_y);
            let out = Leap::new(from, perch, BOUND_AIR_S);
            let back = Leap { from: perch, to: Vec2::new(c.bound_back_x, stand_y), air: BOUND_BACK_S };
            let off = (dur - BOUND_BACK_S).max(out.air);
            let back_side = if c.wall_x > c.bound_back_x { -1.0 } else { 1.0 };
            let told = if striking { 0.4 + 0.6 * t / off } else { 0.4 * u };
            leap_ahead(inv, 1, b, back, back_side, told, lo, hi)?;
        }
        Move::Stab if !striking || u < STAB_LIVE.1 => {
            let to = if striking { c.lunge_to } else { aim };
            let dur = if striking { dur } else { STAB_S };
            let at = |u: f32| Vec2::new(stab_x(from.x, to, u * dur, dur), stand_y);
            let swept = danger::both(placed(b.stab_box(), at(STAB_LIVE.0), side), placed(b.stab_box(), at(STAB_LIVE.1), side));
            danger::area(inv, 0, swept, told)?;
        }
        Move::Howl if !striking || t < 0.3 => danger::area(inv, 0, placed(b.howl_box(), from, side), told)?,
        Move::Galvanize if !striking || t < BOLT_S => {
            for (slot, x) in c.marks().into_iter().enumerate() {
                danger::area(inv, slot as u32, danger::column(x, b.len(BOLT_WIDTH), lo.y, hi.y), told)?;
            }
        }
        Move::Lash if !striking || t < BOLT_S => {
            let hand = pos + Vec2::new(b.bolts().x * side, b.bolts().y);
            let dir = Vec2::new(c.lash_dx, c.lash_dy);
            // To the wall, at most.
            let room = if dir.x < 0.0 { hand.x - hall.left } else { hall.right - hand.x };
            let reach = LASH_REACH.min(room.max(0.0) / dir.x.abs().max(1e-3));
            // It draws in to a line as its aim locks.
            danger::beam(inv, LASH_MARK, hand, hand + dir * reach, b.len(LASH_WIDTH), if striking { 1.0 } else { (u / LASH_LOCK).min(1.0) })?;
        }
        _ => {}
    }
    Ok(())
}

/// Where a leap lands: his body in the air is its own warning.
#[allow(clippy::too_many_arguments)]
fn leap_ahead(inv: &mut Invocation<'_>, slot: u32, b: Body, leap: Leap, side: f32, told: f32, lo: Vec2, hi: Vec2) -> Result<(), Fault> {
    let (centre, half) = b.lunge_box();
    let off = Vec2::new(centre.x * side, centre.y);
    danger::area(inv, slot, danger::within((leap.to + off, half), lo, hi), told)
}

/// The floor a shock still has to roll, from `x` to the wall at `end`.
fn shock_path(inv: &mut Invocation<'_>, slot: u32, b: Body, hall: Hall, x: f32, end: f32, told: f32) -> Result<(), Fault> {
    danger::lane(inv, LANE_MARKS + slot, x, end, hall.floor, b.len(SHOCK_HALF.y) * 2.0, told)
}

/// The current jumping between his neck bolts, for `hold` seconds.
fn neck_arc(inv: &mut Invocation<'_>, b: Body, side: f32, hold: f32) -> Result<(), Fault> {
    arc_at(inv, b, Vec2::new(b.bolts().x * side, b.bolts().y), side, hold)
}

/// [`neck_arc`] with the near bolt at `near` from his position.
fn arc_at(inv: &mut Invocation<'_>, b: Body, near: Vec2, side: f32, hold: f32) -> Result<(), Fault> {
    let far = near + Vec2::new(FAR_BOLT.x * side, FAR_BOLT.y) * b.grown();
    bolt(inv, "neck", Where::Offset(near.into()), Where::Offset(far.into()), "spark_gap", hold)
}

/// Lightning crawling over his whole body, for `hold` seconds.
fn aura(inv: &mut Invocation<'_>, b: Body, scale: f32, hold: f32) -> Result<(), Fault> {
    aura_of(inv, b, scale, hold, None)
}

/// [`aura`], in `glow` (the serum's green) when given.
fn aura_of(inv: &mut Invocation<'_>, b: Body, scale: f32, hold: f32, glow: Option<[f32; 4]>) -> Result<(), Fault> {
    inv.submit::<LightningAuraPort>(LightningAura {
        key: "aura".into(),
        center: [0.0, 0.0],
        half: (AURA_HALF * b.grown() * scale).into(),
        look: "aura".into(),
        glow,
        hold_s: hold,
    })
}
/// A held effect is asked again each tick for a little longer than a tick.
const HOLD_S: f32 = 0.06;

fn conduct(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let wolf: BossConduct = inv.trigger::<BossConductPort>()?.clone();
    // His body, as big as he is built now.
    let b = Body::of_height(wolf.size[1]);
    let dt = inv.dt();
    let mut c = Conductor::load(inv)?;
    if !c.hall_known {
        let Some(h) = wolf.hall else {
            return Ok(());
        };
        c.hall_known = true;
        c.hall_floor = h.floor;
        c.hall_left = h.left;
        c.hall_right = h.right;
    }
    let hall = Hall { floor: c.hall_floor, left: c.hall_left, right: c.hall_right };
    let ceiling = hall.floor - CEILING;
    let mut side = wolf.side;
    c.clock += dt;
    c.ticks = c.ticks.wrapping_add(1);
    let at = Vec2::from(wolf.position);
    let stand_y = hall.floor - b.feet_below();
    let target = wolf.target.map_or(Vec2::new((hall.left + hall.right) * 0.5, hall.floor - 24.0), Vec2::from);
    // Where he can stand: his body inside the room.
    let clamp_x = |x: f32| x.clamp(hall.left + b.body_half() + WALL_GAP, hall.right - b.body_half() - WALL_GAP);
    let face = |x: f32| if target.x < x { -1.0 } else { 1.0 };
    // Where a lunge lands, and a stab steps to, struck now.
    let lunge_to = |side: f32| {
        let reach = (target.x - at.x).abs().clamp(160.0, LUNGE_REACH) + 60.0;
        clamp_x(at.x + side * reach.min(LUNGE_REACH))
    };
    let stab_to = |side: f32| {
        // A step that puts the middle of his claws on you.
        let step = ((target.x - at.x).abs() - b.stab_box().0.x).clamp(0.0, b.len(STAB_STEP));
        clamp_x(at.x + side * step)
    };
    let neck = |pos: Vec2, side: f32| pos + Vec2::new(b.bolts().x * side, b.bolts().y);

    // ── Dead: the coils overload into him and the charge goes out of him;
    // he falls, drawn by the engine, and the room goes dark ──
    if !wolf.alive {
        let start = if c.lived { 0.0 } else { UNSEW_AT + UNSEW_S };
        let t = c.dead_for.map_or(start, |t| t + dt);
        let pos = Vec2::new(at.x, stand_y);
        inv.submit::<ConductedPosePort>(ConductedPose {
            pose: Some(Pose { position: pos.into(), velocity: ((pos - at) / dt).into() }),
            side: Some(side),
        })?;
        // Then his head tears off and rises (the Inugami's conductor takes
        // it from `HEAD_OFF_AT`); his body lies on without it.
        if t >= UNSEW_AT + UNSEW_S {
            inv.submit::<DrawnRowPort>(DrawnRow::body("headless", t, true))?;
            inv.submit::<BossStagePort>(BossStage::default())?;
            c.dead_for = Some(t);
            return c.store(inv);
        }
        inv.submit::<DrawnRowPort>(if t < UNSEW_AT {
            DrawnRow::body_as_engine()
        } else {
            DrawnRow::body("unsewn", t - UNSEW_AT, false)
        })?;
        let was = t - dt;
        let crossed = |at: f32| t >= at && was < at;
        let bolt_at = neck(at, side);
        inv.submit::<BossStagePort>(death_stage_at(t))?;
        // The coils stand where they stood by his slab, at his build.
        let built = if c.serumed { Body::of_height(wolf.size[1] / SERUM_GROWTH) } else { b };
        let coils = coils_of(built, c.leap_from, hall.floor);
        if c.dead_for.is_none() {
            // The killing blow: both coils pour everything into him.
            for (i, coil) in coils.into_iter().enumerate() {
                bolt(inv, &format!("death_overload_{i}"), Where::World(coil.into()), Where::World(bolt_at.into()), "strike", 0.45)?;
                cue(inv, cues::ELECTRIC_ARC, coil, 0.74)?;
            }
            lightning(inv, at.x, ceiling, bolt_at)?;
            play(inv, SFX_STRIKE, bolt_at)?;
            burst(inv, bolt_at, 40, 380.0, if c.serumed { SERUM } else { ARC }, "spark")?;
        }
        if t < DEATH_SPUTTER_S {
            aura_of(inv, b, 1.2 - 0.5 * t / DEATH_SPUTTER_S, HOLD_S, c.serumed.then_some(SERUM))?;
        }
        if t < DEATH_SPUTTER_S && (t / 0.18).floor() != (was / 0.18).floor() {
            // The bolts sputter, less each time.
            let left = 1.0 - t / DEATH_SPUTTER_S;
            burst(inv, bolt_at, (2.0 + 10.0 * left) as u32, 90.0 + 160.0 * left, if c.serumed { SERUM } else { ARC }, "spark")?;
            neck_arc(inv, b, side, 0.06 + 0.1 * left)?;
            if c.dead_for.is_none() {
                play(inv, SFX_SPUTTER, bolt_at)?;
            }
        }
        if crossed(DEATH_HOWL_AT) {
            // A howl that breaks in the middle; a coil reaches for him, once.
            play(inv, SFX_HOWL, bolt_at)?;
            burst(inv, bolt_at, 12, 160.0, RING, "spark")?;
            let coil = coils[if side > 0.0 { 1 } else { 0 }];
            bolt(inv, "death_reach", Where::World(coil.into()), Where::World(bolt_at.into()), "spark_gap", 0.2)?;
            play(inv, SFX_ZAP, coil)?;
        }
        if crossed(DEATH_FALL_AT) {
            let feet = Vec2::new(at.x, hall.floor - 4.0);
            play(inv, SFX_LAND, feet)?;
            shake(inv, SHAKE_LANDING * 1.6)?;
            cue(inv, cues::HEAVY_LANDING, feet, 1.0)?;
            cue(inv, cues::HEAVY_LANDING, feet + Vec2::new(side * b.len(50.0), 0.0), 0.6)?;
        }
        if crossed(DEATH_COILS_BLOW_AT) {
            // The coils blow, and the lights go with them.
            for (i, coil) in coils.into_iter().enumerate() {
                let up = Vec2::new(coil.x, ceiling + 2.0);
                bolt(inv, &format!("death_blow_{i}"), Where::World(coil.into()), Where::World(up.into()), "strike", 0.2)?;
                burst(inv, coil, 30, 340.0, SPARK, "spark")?;
            }
            play(inv, SFX_STRIKE, Vec2::new(c.leap_from, hall.floor - b.len(COIL_HIGH)))?;
            play(inv, SFX_GLASS, Vec2::new(c.leap_from, ceiling))?;
            shake(inv, SHAKE_BOLT)?;
        }
        if crossed(DEATH_LAST_SPARK_AT) {
            // The last of the charge.
            play(inv, SFX_SPUTTER, Vec2::new(at.x, hall.floor - b.len(20.0)))?;
            cue(inv, cues::ELECTRIC_ARC, Vec2::new(at.x + side * b.len(30.0), hall.floor - b.len(20.0)), 0.18)?;
        }
        c.dead_for = Some(t);
        return c.store(inv);
    }

    c.lived = true;
    // ── Asleep on his slab, then his intro ──
    // It ends when its time is up, or when his pattern starts a move.
    if !c.woke {
        if wolf.awake {
            c.intro = Some(c.intro.map_or(0.0, |t| t + dt));
        }
        if c.intro.is_some_and(|t| t >= INTRO_S) || wolf.telegraph.is_some() || wolf.active.is_some() {
            c.woke = true;
            inv.submit::<BossStagePort>(BossStage::default())?;
        } else {
            intro(inv, &mut c, &wolf, b, hall, dt)?;
            return c.store(inv);
        }
    }

    // ── The serum: at the encounter's enrage, once ──
    if wolf.enraged && !c.serumed && c.serum.is_none() && !wolf.between_phases {
        c.serum = Some(0.0);
        c.skid = None;
        c.stuck = None;
        c.winded = None;
        c.flat = None;
        c.recover = None;
        c.overreached = None;
        side = face(at.x);
        // No blow lands on him while he takes it: it is his beat.
        inv.submit::<BossGuardPort>(BossGuard { guarded: true })?;
        play(inv, SFX_HOWL, neck(at, side))?;
    }

    // ── Which part of which move is live ──
    // While he takes the serum, no move of his pattern is performed.
    let live = if c.serum.is_some() { (None, None) } else { (wolf.active.as_ref(), wolf.telegraph.as_ref()) };
    let live = match live {
        (Some(active), _) if Move::from_key(&active.key).is_some() => {
            Move::from_key(&active.key).map(|mv| (mv, true, active.remaining))
        }
        (_, Some(tell)) => Move::from_key(&tell.key).map(|mv| (mv, false, tell.remaining)),
        _ => None,
    };
    let prev = c.part();
    let fresh = live.is_some_and(|(mv, striking, remaining)| {
        ambition_boss_special_port::BossMovePhase { mv, striking, remaining }
            .entered_from(prev.map(|part| (part.mv, part.striking)), c.last_remaining())
    });
    let part = match live {
        Some((mv, striking, remaining)) => {
            if fresh {
                c.woke = true;
                if !striking {
                    // A tell ends every window: he gathers himself and turns
                    // to you.
                    c.skid = None;
                    c.stuck = None;
                    c.winded = None;
                    c.recover = None;
                    c.overreached = None;
                    if c.flat.take().is_some() {
                        // The coils jolt him back up.
                        play(inv, SFX_ZAP, neck(at, side))?;
                        cue(inv, cues::ELECTRIC_ARC, neck(at, side), 0.58)?;
                    }
                    side = face(at.x);
                    if mv == Move::Bound {
                        // The wall behind you, and back the other way; or,
                        // when that wall is out of his reach, the floor past
                        // you. Chosen as he tells it, and shown.
                        let wall = if side > 0.0 {
                            hall.right - b.body_half() - WALL_GAP
                        } else {
                            hall.left + b.body_half() + WALL_GAP
                        };
                        c.wall_x = if (wall - at.x).abs() > BOUND_REACH { clamp_x(at.x + side * BOUND_REACH) } else { wall };
                        c.bound_back_x = clamp_x(c.wall_x - side * BOUND_BACK);
                    }
                    if mv == Move::Galvanize {
                        // One mark under you, one each side of it.
                        let x = target.x.clamp(hall.left + 40.0, hall.right - 40.0);
                        c.mark0 = x;
                        c.mark1 = (x - MARK_SPREAD).max(hall.left + 40.0);
                        c.mark2 = (x + MARK_SPREAD).min(hall.right - 40.0);
                    }
                } else {
                    c.fired = false;
                    c.step_from = at.x;
                    c.blows_struck = 0;
                    match mv {
                        Move::Lunge => c.lunge_to = lunge_to(side),
                        Move::Stab => c.lunge_to = stab_to(side),
                        Move::Bound => c.bound_from_y = at.y,
                        _ => {}
                    }
                }
                Some(Part { mv, striking, t: 0.0, dur: remaining.max(1e-3) })
            } else {
                prev.map(|p| Part { t: p.t + dt, ..p })
            }
        }
        None => None,
    };
    // A strike that ends leaves its window behind it.
    if let (Some(prev), None | Some(Part { striking: false, .. })) = (prev, part) {
        if prev.striking {
            match prev.mv {
                Move::Lunge => {
                    c.skid = Some(0.0);
                    let feet = Vec2::new(at.x, hall.floor - 4.0);
                    play(inv, SFX_LAND, feet)?;
                    shake(inv, SHAKE_LANDING)?;
                    cue(inv, cues::HEAVY_LANDING, feet, 0.6)?;
                }
                Move::Hammer => c.stuck = Some(0.0),
                Move::Bound => {
                    c.winded = Some(0.0);
                    let feet = Vec2::new(at.x, hall.floor - 4.0);
                    play(inv, SFX_LAND, feet)?;
                    shake(inv, SHAKE_LANDING)?;
                    cue(inv, cues::HEAVY_LANDING, feet, 0.7)?;
                }
                Move::Galvanize => {
                    c.flat = Some(0.0);
                    play(inv, SFX_SPUTTER, neck(at, side))?;
                }
                Move::Rake | Move::RakeThrice => c.recover = Some(0.0),
                Move::Stab => c.overreached = Some(0.0),
                _ => {}
            }
        }
    }
    c.set_part(part, live.map_or(0.0, |(_, _, remaining)| remaining));

    // ── Between phases: lightning finds him, he shakes, he howls ──
    if wolf.between_phases {
        if c.rearing.is_none() {
            side = face(at.x);
            c.skid = None;
            c.stuck = None;
            c.winded = None;
            c.flat = None;
            c.unleashed = true;
            play(inv, SFX_STRIKE, neck(at, side))?;
            lightning(inv, at.x, ceiling, neck(at, side))?;
            shake(inv, SHAKE_BOLT)?;
        }
        let t = c.rearing.map_or(0.0, |t| t + dt);
        if t < REAR_SHAKE_S {
            // The bolt holds in his neck while he shakes in it.
            // Both ends ride him, so it stays upright as he staggers.
            let near = Vec2::new(b.bolts().x * side, b.bolts().y);
            let sky = Vec2::new(near.x, ceiling - at.y);
            bolt(inv, "rearing", Where::Offset(sky.into()), Where::Offset(near.into()), "strike", HOLD_S)?;
            aura(inv, b, 1.1, HOLD_S)?;
        }
        if t >= REAR_SHAKE_S && t - dt < REAR_SHAKE_S {
            play(inv, SFX_HOWL, neck(at, side))?;
            burst(inv, neck(at, side), 24, 300.0, RING, "spark")?;
            shake(inv, SHAKE_HOWL)?;
        }
        c.rearing = Some(t);
    } else {
        c.rearing = None;
    }

    // ── The serum: he draws it, drives it in, and the surge grows him ──
    if let Some(t) = c.serum {
        let t = t + dt;
        let was = t - dt;
        let crossed = |at: f32| t >= at && was < at;
        let bolt_at = neck(at, side);
        if crossed(SERUM_INJECT_AT) {
            // The needle goes in between his bolts; the glass breaks.
            play(inv, SFX_ZAP, bolt_at)?;
            play(inv, SFX_GLASS, bolt_at)?;
            shake(inv, SHAKE_HOWL)?;
            burst(inv, bolt_at, 20, 240.0, SERUM, "spark")?;
        }
        let surge_from = SERUM_TELL_S + SERUM_INJECT_S;
        if t >= surge_from {
            // The surge: green current all over him, and he grows.
            let u = ((t - surge_from) / SERUM_SURGE_S).min(1.0);
            inv.submit::<BossScalePort>(BossScale { scale: 1.0 + (SERUM_GROWTH - 1.0) * ease(u) })?;
            aura_of(inv, b, 1.0 + 0.3 * u, HOLD_S, Some(SERUM))?;
            if c.ticks % 4 == 0 {
                burst(inv, at, 6, 220.0, SERUM, "spark")?;
                neck_arc(inv, b, side, HOLD_S)?;
            }
            if (t / 0.4).floor() != (was / 0.4).floor() {
                shake(inv, SHAKE_HOWL)?;
            }
        } else if t >= SERUM_INJECT_AT && c.ticks % 3 == 0 {
            burst(inv, bolt_at, 3, 120.0, SERUM, "spark")?;
        }
        c.keep_off = (c.keep_off - dt).max(0.0);
        danger::ring(inv, KEEP_OFF_MARK, at, b.len(SERUM_KEEP_OFF), 1.0)?;
        if let Some(you) = wolf.target.map(Vec2::from) {
            if c.keep_off <= 0.0 && (you - at).length() < b.len(SERUM_KEEP_OFF) {
                c.keep_off = SERUM_THROW_EVERY_S;
                bolt(inv, "keep_off", Where::Offset(Vec2::new(b.bolts().x * side, b.bolts().y).into()), Where::World(you.into()), "strike", STRIKE_HOLD_S)?;
                play(inv, SFX_ZAP, you)?;
                burst(inv, you, 14, 260.0, SERUM, "spark")?;
                inv.submit::<RidingHitboxPort>(RidingHitbox {
                    offset: (you - at).into(),
                    half_extent: [b.len(24.0), b.len(34.0)],
                    circle_radius: None,
                    damage: SERUM_THROW_DAMAGE,
                    // `x` is away from him, whichever way he faces.
                    knockback: RidingKnockback::LaunchSpeed { base: SERUM_THROW.0, growth: None },
                    launch_dir: Some(ambition_combat_port::Launch::AwayFrom([1.0, SERUM_THROW.1])),
                    lifetime_s: 0.1,
                    name: "wolf_keep_off".into(),
                    follows_owner: true,
                })?;
            }
        }
        if crossed(surge_from + SERUM_SURGE_S * 0.75) {
            // The howl to the sky, and the lightning answers.
            play(inv, SFX_HOWL, bolt_at)?;
            play(inv, SFX_STRIKE, bolt_at)?;
            lightning(inv, at.x, ceiling, bolt_at)?;
            shake(inv, SHAKE_HAMMER * 1.4)?;
            burst(inv, bolt_at, 36, 380.0, SERUM, "spark")?;
            burst(inv, bolt_at, 24, 300.0, RING, "spark")?;
        }
        if t >= surge_from + SERUM_SURGE_S {
            inv.submit::<BossScalePort>(BossScale { scale: SERUM_GROWTH })?;
            inv.submit::<BossGuardPort>(BossGuard { guarded: false })?;
            c.serum = None;
            c.serumed = true;
        } else {
            c.serum = Some(t);
        }
    }

    // ── Where he goes ──
    // The bound's far end: up on its wall, or the floor when the wall was out
    // of his reach.
    let on_wall = [hall.right - b.body_half() - WALL_GAP, hall.left + b.body_half() + WALL_GAP].iter().any(|x| (c.wall_x - x).abs() < 1.0);
    let perch_y = if on_wall { stand_y - b.len(BOUND_HIGH) } else { stand_y };
    let mut walking = false;
    let pos = match part {
        Some(Part { mv: Move::Rake | Move::RakeThrice, striking: true, t, .. }) => {
            let blow = BLOW_AT.iter().take(part.map_or(2, |p| p.mv.blows())).filter(|at| t >= **at).count().max(1);
            let into = t - BLOW_AT[blow - 1];
            let x = c.step_from + side * b.len(RAKE_STEP) * ((blow - 1) as f32 + ease(into / BLOW_S));
            Vec2::new(clamp_x(x), stand_y)
        }
        Some(Part { mv: Move::Lunge, striking: true, t, dur }) => {
            let (leap, off) = c.lunge_leap(stand_y, dur);
            leap.at(t - off)
        }
        Some(Part { mv: Move::Stab, striking: true, t, dur }) => {
            Vec2::new(stab_x(c.step_from, c.lunge_to, t, dur), stand_y)
        }
        Some(Part { mv: Move::Bound, striking: true, t, dur }) => {
            let (out, back, off) = c.bound_leaps(perch_y, stand_y, dur);
            if t < out.air {
                out.at(t)
            } else {
                // On the wall, turned to come back; then back.
                side = if c.wall_x > c.bound_back_x { -1.0 } else { 1.0 };
                back.at(t - off)
            }
        }
        // Telling and the other strikes, he holds his ground.
        Some(_) => Vec2::new(at.x, stand_y),
        None if c.skid.is_some() => {
            let t = c.skid.unwrap_or(0.0);
            let x = clamp_x(c.lunge_to + side * b.len(SKID) * ease_out((t / SKID_S).min(1.0)));
            Vec2::new(x, stand_y)
        }
        None if c.holding_still() => Vec2::new(at.x, stand_y),
        None => {
            // Between moves he turns to you and lurches into raking range.
            side = face(at.x);
            let goal = clamp_x(target.x - side * b.len(STANDOFF));
            let to = goal - at.x;
            let speed = b.len(if c.unleashed { WALK_SPEED_UNLEASHED } else { WALK_SPEED })
                * if c.serumed { SERUM_SPEED } else { 1.0 };
            let stride = speed * dt;
            if to.abs() > stride {
                walking = true;
                Vec2::new(at.x + to.signum() * stride, stand_y)
            } else {
                Vec2::new(goal, stand_y)
            }
        }
    };
    if walking {
        c.stride += dt;
        // A heavy footfall every half-stride (four frames of the walk).
        if c.stride >= 0.5 {
            c.stride -= 0.5;
            let foot = Vec2::new(pos.x, hall.floor - 4.0);
            play(inv, SFX_STEP, foot)?;
            cue(inv, cues::HEAVY_STEP, foot, 1.0)?;
        }
    }

    // ── The strike's own onsets ──
    if let Some(part @ Part { striking: true, .. }) = part {
        let onset = !c.fired;
        c.fired = true;
        match part.mv {
            Move::Rake | Move::RakeThrice => {
                let blows = part.mv.blows();
                while (c.blows_struck as usize) < blows && part.t >= BLOW_AT[c.blows_struck as usize] {
                    let last_high = part.mv == Move::RakeThrice && c.blows_struck as usize == blows - 1;
                    let (volume, damage, knockback) = if last_high {
                        (b.overhead_box(), OVERHEAD_DAMAGE, OVERHEAD_KNOCKBACK)
                    } else {
                        (b.rake_box(), RAKE_DAMAGE, RAKE_KNOCKBACK)
                    };
                    riding(inv, volume, side, damage, knockback, BLOW_S * 0.6, "wolf_rake")?;
                    play(inv, SFX_RAKE, pos + Vec2::new(side * b.body_half() * 2.0, 0.0))?;
                    c.blows_struck += 1;
                }
            }
            Move::Hammer if onset => {
                riding(inv, b.fists_box(), side, HAMMER_DAMAGE, HAMMER_KNOCKBACK, 0.15, "wolf_hammer")?;
                let fists = Vec2::new(pos.x + side * b.fists_x(), hall.floor - 4.0);
                c.shock_generation = c.shock_generation.wrapping_add(1);
                c.shock_left = Some(fists.x);
                c.shock_right = Some(fists.x);
                play(inv, SFX_HAMMER, fists)?;
                play(inv, SFX_SHOCK, fists)?;
                shake(inv, SHAKE_HAMMER)?;
                cue(inv, cues::HEAVY_LANDING, fists, 0.9)?;
            }
            Move::Bound | Move::Stab if onset => {
                play(inv, SFX_LUNGE, pos)?;
            }
            Move::Howl if onset => {
                riding(inv, b.howl_box(), side, HOWL_DAMAGE, HOWL_KNOCKBACK, 0.3, "wolf_howl")?;
                play(inv, SFX_HOWL, neck(pos, side))?;
                shake(inv, SHAKE_HOWL)?;
                burst(inv, neck(pos, side), 28, 340.0, RING, "spark")?;
                if c.unleashed && wolf.minions == 0 {
                    c.pack_calls += 1;
                    for i in 0..PACK {
                        // In from both ends of the room.
                        let x = if i % 2 == 0 { hall.left + 60.0 } else { hall.right - 60.0 };
                        let at = Vec2::new(x, hall.floor - PACK_HALF[1]);
                        inv.submit::<BossSummonPort>(BossSummon {
                            label: "wolfenstein_pack".into(),
                            serial: vec![c.pack_calls, i],
                            position: at.into(),
                            half_size: PACK_HALF,
                            character_id: PACK_CHARACTER.into(),
                            health: Some(PACK_HEALTH),
                            keeps_contact_damage: true,
                            // His own pack: his volumes pass through them.
                            side: ambition_boss_special_port::SummonSide::Boss,
                            holds: Vec::new(),
                        })?;
                        cue(inv, cues::MINION_ARRIVE, at, 1.0)?;
                    }
                }
            }
            Move::Galvanize if onset => {
                c.bolt_generation = c.bolt_generation.wrapping_add(1);
                play(inv, SFX_STRIKE, neck(pos, side))?;
                shake(inv, SHAKE_BOLT)?;
                for x in c.marks() {
                    burst(inv, Vec2::new(x, hall.floor - 4.0), 16, 300.0, SPARK, "spark")?;
                }
            }
            _ => {}
        }
        // The bites ride the body while it flies; crouched, or on the wall, he
        // has not struck yet.
        let crossed = |at: f32| part.t >= at && part.t - dt < at;
        let flying = match part.mv {
            Move::Lunge => {
                let (_, off) = c.lunge_leap(stand_y, part.dur);
                if crossed(off) {
                    let feet = Vec2::new(pos.x, hall.floor - 4.0);
                    play(inv, SFX_LUNGE, pos)?;
                    play(inv, SFX_BITE, pos + Vec2::new(side * b.body_half() * 3.0, 0.0))?;
                    cue(inv, cues::HEAVY_PUSH, feet, 1.0)?;
                }
                part.t >= off
            }
            Move::Bound => {
                let (out, _, off) = c.bound_leaps(perch_y, stand_y, part.dur);
                if crossed(out.air) {
                    // He hits the wall, and holds it.
                    play(inv, SFX_LAND, pos)?;
                    shake(inv, SHAKE_LANDING)?;
                    cue_toward(inv, cues::WALL_CRASH, pos - Vec2::X * side * b.body_half(), 0.5, Vec2::new(side, 0.0))?;
                }
                if crossed(off) {
                    play(inv, SFX_LUNGE, pos)?;
                }
                part.t < out.air || part.t >= off
            }
            _ => false,
        };
        if flying && c.ticks % 4 == 0 {
            riding(inv, b.lunge_box(), side, LUNGE_DAMAGE, LUNGE_KNOCKBACK, 0.1, "wolf_lunge")?;
            cue_toward(inv, cues::HEAVY_SKID, Vec2::new(pos.x, hall.floor - 6.0), 1.0, Vec2::new(-side, -0.25))?;
        }
        // The stab: the knife hand's claws, while the arm is going out.
        let u = part.t / part.dur;
        if part.mv == Move::Stab {
            if u >= STAB_LIVE.0 && u - dt / part.dur < STAB_LIVE.0 {
                play(inv, SFX_RAKE, pos + Vec2::new(side * b.stab_box().0.x, b.stab_box().0.y))?;
            }
            if (STAB_LIVE.0..STAB_LIVE.1).contains(&u) && c.ticks % 4 == 0 {
                riding(inv, b.stab_box(), side, STAB_DAMAGE, STAB_KNOCKBACK, 0.1, "wolf_stab")?;
            }
        }
    }
    // ── The bound shows where he is going: stone comes off his wall ──
    if let Some(Part { mv: Move::Bound, striking: false, .. }) = part {
        if c.ticks % 4 == 0 {
            let at = Vec2::new(c.wall_x + side * (b.body_half() + WALL_GAP), perch_y);
            cue(inv, cues::RUBBLE_TRICKLE, if on_wall { at } else { Vec2::new(c.wall_x, hall.floor - 4.0) }, 1.0)?;
        }
    }
    // ── The galvanize: the sparks on its marks, then the lightning ──
    if let Some(Part { mv: Move::Galvanize, striking, t, .. }) = part {
        if !striking && c.ticks % 3 == 0 {
            for (i, x) in c.marks().into_iter().enumerate() {
                let across = ((c.ticks / 3 + i as u32 * 5) % 5) as f32 / 4.0 * 2.0 - 1.0;
                cue(inv, cues::ELECTRIC_ARC, Vec2::new(x + across * b.len(BOLT_WIDTH) * 0.5, hall.floor - 3.0), 0.24)?;
            }
            // And on his bolts, as the charge builds.
            cue(inv, cues::ELECTRIC_ARC, neck(pos, side), 0.32)?;
        }
        if !striking {
            // The charge builds in his neck, then all over him.
            neck_arc(inv, b, side, HOLD_S)?;
            if t > 0.35 {
                aura(inv, b, 0.85 + 0.3 * (t / 1.2).min(1.0), HOLD_S)?;
            }
        }
        if striking && t < BOLT_S {
            for (slot, x) in c.marks().into_iter().enumerate() {
                inv.submit::<HeldRayPort>(HeldRay {
                    slot: 2 + slot as u32,
                    generation: c.bolt_generation,
                    // Just under the ceiling, so the cast does not start in it.
                    from: Where::World([x, ceiling + 2.0]),
                    toward: [0.0, 1.0],
                    reach: CEILING + 8.0,
                    width: b.len(BOLT_WIDTH),
                    damage: BOLT_DAMAGE,
                    knockback: BOLT_KNOCKBACK,
                    launch_dir: None,
                    lifetime_s: BOLT_S,
                    look: "true_strike".into(),
                    damage_types: Vec::new(),
                    jump: None,
                })?;
            }
        }
    }

    // ── The lash: the aim through the tell, the current down the line ──
    if let Some(Part { mv: Move::Lash, striking, t, dur }) = part {
        let hand = neck(pos, side);
        if !striking && t <= dur * LASH_LOCK {
            // At you, no lower than level, no higher than steep.
            let to = target - hand;
            let ahead = (to.x * side).max(1.0);
            let up = (-to.y).max(0.0);
            let ang = up.atan2(ahead).min(LASH_UP_MAX_DEG.to_radians());
            c.lash_dx = ang.cos() * side;
            c.lash_dy = -ang.sin();
        }
        let dir = Vec2::new(c.lash_dx, c.lash_dy);
        if !striking {
            neck_arc(inv, b, side, HOLD_S)?;
        }
        if striking {
            // The first striking tick, and no other: a new generation is a new
            // ray, and a new ray hits a body again.
            if fresh {
                c.lash_generation = c.lash_generation.wrapping_add(1);
                play(inv, SFX_ZAP, hand)?;
                shake(inv, SHAKE_HOWL)?;
            }
            if t < BOLT_S {
                inv.submit::<HeldRayPort>(HeldRay {
                    slot: 5,
                    generation: c.lash_generation,
                    from: Where::Offset(Vec2::new(b.bolts().x * side, b.bolts().y).into()),
                    toward: dir.into(),
                    reach: LASH_REACH,
                    width: b.len(LASH_WIDTH),
                    damage: LASH_DAMAGE,
                    knockback: LASH_KNOCKBACK,
                    launch_dir: None,
                    lifetime_s: BOLT_S,
                    look: "true_strike".into(),
                    damage_types: Vec::new(),
                    jump: None,
                })?;
            }
        }
    }

    // ── What it is about to hit ──
    if let Some(part) = part {
        let aim = if part.mv == Move::Stab { stab_to(side) } else { lunge_to(side) };
        warn(inv, &c, b, hall, part, pos, side, aim, perch_y)?;
    }

    // ── The shocks roll the floor ──
    for (slot, wave, dir) in [(0u32, &mut c.shock_left, -1.0f32), (1, &mut c.shock_right, 1.0)] {
        let Some(x) = wave.as_mut() else {
            continue;
        };
        *x += dir * SHOCK_SPEED * dt;
        if *x < hall.left + b.len(SHOCK_HALF.x) || *x > hall.right - b.len(SHOCK_HALF.x) {
            *wave = None;
            continue;
        }
        let x = *x;
        shock_path(inv, slot, b, hall, x, if dir < 0.0 { hall.left } else { hall.right }, 0.0)?;
        danger::area(inv, SHOCK_MARKS + slot, (Vec2::new(x, hall.floor - b.len(SHOCK_HALF.y)), SHOCK_HALF * b.grown()), 1.0)?;
        if c.ticks % 2 == 0 {
            cue(inv, cues::GROUND_WAVE, Vec2::new(x, hall.floor - 8.0), 1.0)?;
        }
        inv.submit::<HeldDamageBoxPort>(HeldDamageBox {
            slot,
            generation: c.shock_generation,
            center: [x, hall.floor - b.len(SHOCK_HALF.y)],
            half_extent: (SHOCK_HALF * b.grown()).into(),
            damage: SHOCK_DAMAGE,
            knockback: SHOCK_KNOCKBACK,
            lifetime_s: SHOCK_LIFETIME_S,
        })?;
    }

    // ── The windows run out ──
    for (state, length) in
        [
            (&mut c.skid, LANDED_S),
            (&mut c.stuck, STUCK_S + PULL_S),
            (&mut c.winded, WINDED_S),
            (&mut c.recover, RECOVER_S),
            (&mut c.overreached, OVERREACH_S),
        ]
    {
        if let Some(t) = state.as_mut() {
            *t += dt;
            if *t >= length {
                *state = None;
            }
        }
    }
    if let Some(t) = c.flat.as_mut() {
        // Flat until his next tell.
        *t += dt;
    }
    if c.low() && (c.clock / 0.45).floor() != ((c.clock - dt) / 0.45).floor() {
        // Down in a window, his bolts sputter: hit him now.
        let near = Vec2::new(b.low_bolts().x * side, b.low_bolts().y);
        burst(inv, pos + near, 6, 110.0, SPARK, "spark")?;
        arc_at(inv, b, near, side, 0.1)?;
    }
    let charging = matches!(part, Some(Part { mv: Move::Galvanize, striking: false, .. }));
    if (c.unleashed || c.serumed) && !charging && !c.open() && c.rearing.is_none() && c.serum.is_none() {
        // Unleashed, the current is all over him but in a window, when it is
        // spent (a charge, the transition and the serum ask for their own);
        // with the serum in him it is green.
        aura_of(inv, b, 1.0, HOLD_S, c.serumed.then_some(SERUM))?;
    }

    // ── His body hurts to touch while a strike is live, and not in its tell ──
    c.trunk_rearm -= dt;
    if part.is_some_and(|part| part.striking) && c.trunk_rearm <= 0.0 {
        c.trunk_rearm = TRUNK_REARM;
        riding(inv, b.trunk(), side, TRUNK_DAMAGE, TRUNK_KNOCKBACK, TRUNK_REARM, "wolf_trunk")?;
    }

    // ── Where he is, and what he is drawn as ──
    let flying = matches!(part, Some(Part { mv: Move::Lunge | Move::Bound, striking: true, .. }));
    let conducts = !wolf.driven || flying || c.holding_still();
    if !conducts {
        side = if wolf.facing < 0.0 { -1.0 } else { 1.0 };
    }
    inv.submit::<ConductedPosePort>(ConductedPose {
        pose: conducts.then(|| Pose { position: pos.into(), velocity: ((pos - at) / dt).into() }),
        side: Some(side),
    })?;
    // He turned round between moves: he comes round over `TURN_S`.
    c.turning = c.turning.map(|t| t + dt).filter(|t| *t < TURN_S);
    if side != wolf.side && part.is_none_or(|p| !p.striking) {
        c.turning = Some(0.0);
    }
    let row = drawn_row(&c, part, walking);
    inv.submit::<DrawnRowPort>(DrawnRow::body(row.0, row.1, row.2))?;
    c.store(inv)
}

/// He shakes in the lightning this long between two phases, then howls.
const REAR_SHAKE_S: f32 = 0.9;
/// He comes round over this long when he turns (`turn`).
const TURN_S: f32 = 0.24;
/// He comes up out of a rake over this long (`rake_recover`).
const RECOVER_S: f32 = 0.48;

/// The row he is drawn with: each phase of a move has its own row (the
/// tell, the strike, the hold or the recovery), so the strike's frames play
/// in the strike; then his windows; then walking (on all fours, unleashed)
/// or idling.
///
/// Every row is his sheet's (`wolfenstein.py`): `(name, frame, seconds per
/// frame)`, and the time is `frame * seconds per frame` into the row.
fn drawn_row(c: &Conductor, part: Option<Part>, walking: bool) -> (&'static str, f32, bool) {
    let at = |name, frame: f32, fd: f32| (name, frame * fd, false);
    // Frames `from..to` of a row across `u` (0-1) of a part.
    let span = |name, from: f32, to: f32, fd: f32, u: f32| at(name, from + u.clamp(0.0, 0.999) * (to - from), fd);
    // A tell: the row through its frames over the first part of the tell,
    // then its last frames held (each tell row ends in its trembling hold).
    let tell = |name, frames: f32, fd: f32, u: f32| {
        let k = (u / 0.7).min(1.0);
        span(name, 0.0, frames, fd, k)
    };
    if let Some(t) = c.rearing {
        if t < REAR_SHAKE_S {
            return ("shock", t, true);
        }
        return span("howl", 0.0, 12.0, 0.07, (t - REAR_SHAKE_S) / 0.84);
    }
    if let Some(t) = c.serum {
        return if t < SERUM_TELL_S {
            span("serum_tell", 0.0, 10.0, 0.08, t / SERUM_TELL_S)
        } else if t < SERUM_TELL_S + SERUM_INJECT_S {
            span("serum_inject", 0.0, 10.0, 0.08, (t - SERUM_TELL_S) / SERUM_INJECT_S)
        } else {
            span("serum_surge", 0.0, 20.0, 0.08, (t - SERUM_TELL_S - SERUM_INJECT_S) / SERUM_SURGE_S)
        };
    }
    let u = |p: Part| p.t / p.dur;
    match part {
        Some(p @ Part { mv: Move::Rake | Move::RakeThrice, striking: false, .. }) => tell("rake_tell", 12.0, 0.055, u(p)),
        Some(Part { mv: mv @ (Move::Rake | Move::RakeThrice), striking: true, t, .. }) => {
            let blow = BLOW_AT.iter().take(mv.blows()).filter(|at| t >= **at).count().max(1);
            let into = (t - BLOW_AT[blow - 1]) / BLOW_S;
            match blow {
                1 => span("rake_a", 0.0, 6.0, 0.05, into),
                2 => span("rake_b", 0.0, 6.0, 0.05, into),
                _ => span("rake_c", 0.0, 8.0, 0.055, into),
            }
        }
        Some(p @ Part { mv: Move::Hammer, striking: false, .. }) => tell("hammer_tell", 14.0, 0.07, u(p)),
        Some(p @ Part { mv: Move::Hammer, .. }) => span("hammer_slam", 0.0, 6.0, 0.05, u(p)),
        Some(p @ Part { mv: Move::Lunge | Move::Bound, striking: false, .. }) => tell("lunge_tell", 12.0, 0.06, u(p)),
        // Crouched to the end of his tell's row until he leaves the floor.
        Some(Part { mv: Move::Lunge, t, dur, .. }) => match t - c.lunge_leap(0.0, dur).1 {
            into if into < 0.0 => at("lunge_tell", 11.0, 0.06),
            into => ("lunge", into, true),
        },
        Some(p @ Part { mv: Move::Bound, t, .. }) => {
            // The rows go by time across, which no height changes.
            let (out, _, off) = c.bound_leaps(0.0, 0.0, p.dur);
            if t < out.air {
                span("bound_rise", 0.0, 6.0, 0.06, t / out.air)
            } else if t < off {
                span("bound_wall", 0.0, 4.0, 0.07, (t - out.air) / (off - out.air))
            } else {
                ("bound_dive", t - off, true)
            }
        }
        Some(p @ Part { mv: Move::Howl, striking: false, .. }) => tell("howl_tell", 8.0, 0.1, u(p)),
        Some(Part { mv: Move::Howl, t, .. }) => ("howl", t, true),
        Some(p @ Part { mv: Move::Galvanize, striking: false, t, .. }) => {
            // He takes hold of his bolts; then the charge shakes him, faster.
            if u(p) < 0.3 {
                span("galvanize_tell", 0.0, 3.0, 0.06, u(p) / 0.3)
            } else {
                at("galvanize_tell", 3.0 + ((t / 0.05) as u32 % 7) as f32, 0.06)
            }
        }
        Some(p @ Part { mv: Move::Galvanize, .. }) => span("galvanize", 0.0, 8.0, 0.06, u(p)),
        Some(p @ Part { mv: Move::Lash, striking: false, .. }) => tell("lash_tell", 8.0, 0.08, u(p)),
        Some(p @ Part { mv: Move::Lash, .. }) => span("lash", 0.0, 6.0, 0.06, u(p)),
        Some(p @ Part { mv: Move::Stab, striking: false, .. }) => tell("stab_tell", 8.0, 0.08, u(p)),
        Some(p @ Part { mv: Move::Stab, .. }) => span("stab", 0.0, 6.0, 0.06, u(p)),
        None => {
            if let Some(t) = c.skid {
                span("lunge_skid", 0.0, 12.0, 0.035, t / LANDED_S)
            } else if let Some(t) = c.stuck {
                if t < STUCK_S {
                    ("hammer_stuck", t, true)
                } else {
                    span("hammer_pull", 0.0, 10.0, 0.04, (t - STUCK_S) / PULL_S)
                }
            } else if let Some(t) = c.winded {
                ("winded", t, true)
            } else if let Some(t) = c.recover {
                span("rake_recover", 0.0, 10.0, 0.05, t / RECOVER_S)
            } else if let Some(t) = c.overreached {
                span("stab_recover", 0.0, 12.0, 0.055, t / OVERREACH_S)
            } else if let Some(t) = c.flat {
                // His charge spent: down on his hands, his head hung.
                ("flatline", t, true)
            } else if let Some(t) = c.turning {
                // He comes round: the sheet faces him the new way, and his
                // body follows it.
                span("turn", 0.0, 6.0, 0.04, t / TURN_S)
            } else if walking && c.unleashed {
                // Unleashed, he stalks on all fours.
                ("prowl", c.clock, true)
            } else if walking {
                ("walk", c.clock, true)
            } else {
                ("idle", c.clock, true)
            }
        }
    }
}

/// His intro runs on the clock of `Conductor::intro`, from the tick his
/// encounter wakes. It is as long as his encounter's `intro_seconds` and as
/// his music's `awaken` (16 beats at 116 BPM), so the march starts with the
/// fight.
const INTRO_S: f32 = 8.28;
/// The coils fire: when, and how bright. The first flash shows him on his
/// slab; dark; then more of them.
const FLASHES: [(f32, f32); 5] = [(0.9, 1.0), (2.3, 0.7), (2.55, 0.55), (2.95, 1.0), (3.2, 0.75)];
/// A flash fades with this time constant.
const FLASH_FADE_S: f32 = 0.16;
/// From here the coils charge, faster and faster, until they strike him.
const CHARGE_FROM: f32 = 3.4;
/// The lights flicker on over this long.
const LIGHTS_FROM: f32 = 3.9;
const LIGHTS_S: f32 = 1.5;
/// The coils strike his bolts twice. At the first he wakes and gets up off
/// his slab (`bench_wake`, 20 frames of 80 ms: he throws the sheet off, sits
/// up, drops to the floor); the second is the power going through him, on
/// the floor, at `POWER_U` of the row.
const WAKE_S: f32 = 20.0 * 0.08;
const POWER_U: f32 = 0.66;
/// He has sat up by this part of `bench_wake`.
const SITS_UP_U: f32 = 0.2;
const JOLTS: [f32; 2] = [4.1, 4.1 + POWER_U * WAKE_S];
/// He roars (`howl`, 12 frames of 70 ms) in the lightning.
const ROAR_AT: f32 = JOLTS[0] + WAKE_S;
const ROAR_S: f32 = 0.84;
/// His name card comes in with the roar, holds, and goes.
const CARD_IN: f32 = ROAR_AT + 0.05;
const CARD_IN_S: f32 = 0.35;
const CARD_OUT: f32 = 7.5;
const CARD_OUT_S: f32 = 0.5;
/// He leaps back from you, this far and this high (authored body): up
/// (`jump`), down (`fall`); the landing (`land_hard`) skids him a little
/// further.
const LEAP_AT: f32 = 6.8;
const LEAP_S: f32 = 0.75;
const LEAP_BACK: f32 = 170.0;
const LEAP_HIGH: f32 = 55.0;
const LAND_S: f32 = 0.56;
const LAND_SKID: f32 = 14.0;
/// Asleep, a coil crackles this often.
const DORMANT_ARC_S: f32 = 1.4;
/// The coils beside his slab: their tops, from him (authored body). The
/// throne room puts their middles 150 world units either side of his, their
/// tops 172 over the floor, at his 140-unit build
/// (`game/ambition_map_assets/ambition_content/generators/castle_godwin/make_specs.py`, `COIL_*_X`).
const COIL_SPREAD: f32 = 107.0;
const COIL_HIGH: f32 = 123.0;

/// The tops of the coils either side of his slab at `x`.
fn coils_of(b: Body, x: f32, floor: f32) -> [Vec2; 2] {
    [
        Vec2::new(x - b.len(COIL_SPREAD), floor - b.len(COIL_HIGH)),
        Vec2::new(x + b.len(COIL_SPREAD), floor - b.len(COIL_HIGH)),
    ]
}

/// What he stages around him `t` seconds into his intro (`None` asleep):
/// the dark, the flashes of the coils, the lights flickering on, his card.
pub fn stage_at(t: Option<f32>) -> BossStage {
    let Some(t) = t else {
        return BossStage { lit: 0.0, flash: 0.0, card: 0.0 };
    };
    let flash = FLASHES
        .iter()
        .filter(|(at, _)| t >= *at)
        .map(|(at, bright)| bright * (-(t - at) / FLASH_FADE_S).exp())
        .fold(0.0, f32::max);
    let lamps = if t < LIGHTS_FROM {
        0.0
    } else {
        let u = (t - LIGHTS_FROM) / LIGHTS_S;
        if u >= 1.0 {
            1.0
        } else if catches(t, u) {
            0.35 + 0.65 * ease(u)
        } else {
            0.08 * u
        }
    };
    let card = if t < CARD_IN {
        0.0
    } else if t < CARD_IN + CARD_IN_S {
        ease((t - CARD_IN) / CARD_IN_S)
    } else if t < CARD_OUT {
        1.0
    } else {
        1.0 - ease((t - CARD_OUT) / CARD_OUT_S)
    };
    // A flash lights the room, too.
    BossStage { lit: lamps.max(flash * 0.6), flash, card }
}

/// The lamps catch and fail as they come on, catching more often as they
/// warm (`u`, 0 to 1): a hash of each twentieth of a second.
fn catches(t: f32, u: f32) -> bool {
    let mut k = (t * 20.0) as u32 ^ 0x9E37_79B9;
    k ^= k << 13;
    k ^= k >> 17;
    k ^= k << 5;
    (k % 1000) as f32 / 1000.0 < 0.2 + 0.8 * u
}

/// Frames `from..to` of a row across `u` (0-1) of a beat, `fd` seconds a
/// frame.
fn row_span(name: &'static str, from: f32, to: f32, fd: f32, u: f32) -> (&'static str, f32, bool) {
    (name, (from + u.clamp(0.0, 0.999) * (to - from)) * fd, false)
}

/// Asleep on his slab, and then his intro (the module docs): where he is,
/// what he is drawn as, the coils, the lightning and the stage.
fn intro(inv: &mut Invocation<'_>, c: &mut Conductor, wolf: &BossConduct, b: Body, hall: Hall, dt: f32) -> Result<(), Fault> {
    let at = Vec2::from(wolf.position);
    let stand_y = hall.floor - b.feet_below();
    let ceiling = hall.floor - CEILING;
    let mut side = wolf.side;
    let neck = |pos: Vec2, side: f32| pos + Vec2::new(b.bolts().x * side, b.bolts().y);
    inv.submit::<BossStagePort>(stage_at(c.intro))?;

    let Some(t) = c.intro else {
        // Asleep on his slab: a coil crackles now and then. His box stands on
        // the floor; his rows lie on the slab.
        let coils = coils_of(b, at.x, hall.floor);
        let was = c.clock - dt;
        if (c.clock / DORMANT_ARC_S).floor() != (was / DORMANT_ARC_S).floor() {
            let coil = coils[(c.clock / DORMANT_ARC_S) as usize % 2];
            let up = coil + Vec2::new(0.0, -b.len(22.0));
            bolt(inv, "coil", Where::World(coil.into()), Where::World(up.into()), "spark_gap", 0.08)?;
            cue(inv, cues::ELECTRIC_ARC, coil, 0.18)?;
        }
        let pos = Vec2::new(at.x, stand_y);
        return held_at(inv, at, pos, side, ("bench_sleep", c.clock, true), dt);
    };

    let was = t - dt;
    let crossed = |mark: f32| t >= mark && was < mark;
    let target = wolf.target.map(Vec2::from);
    let face = |x: f32| match target {
        Some(target) if target.x < x => -1.0,
        Some(_) => 1.0,
        None => wolf.side,
    };
    if was < 0.0 {
        // Woken. His slab is here.
        c.leap_from = at.x;
    }
    if crossed(ROAR_AT) {
        // On his feet, he turns to whoever woke him, as he roars. On his
        // slab he lies as he lay: a body lying down does not turn over to
        // face you (Jon, 2026-11-24).
        side = face(at.x);
    }
    let slab_x = if t < LEAP_AT { at.x } else { c.leap_from };
    let coils = coils_of(b, slab_x, hall.floor);
    // He lies on his slab until he sits up, about a fifth of the way into
    // his wake: the charge and the first jolt find his bolts there.
    let lying = t < JOLTS[0] + SITS_UP_U * WAKE_S;
    let bolt_at = if lying { at + Vec2::new(b.bench_bolts().x * side, b.bench_bolts().y) } else { neck(at, side) };

    // The coils fire: across his slab, then at the ceiling.
    for (k, (mark, bright)) in FLASHES.into_iter().enumerate() {
        if !crossed(mark) {
            continue;
        }
        let from = coils[k % 2];
        let to = if k == 0 || k == 3 { coils[1 - k % 2] } else { Vec2::new(from.x, ceiling + 2.0) };
        let key = format!("intro_flash_{k}");
        bolt(inv, &key, Where::World(from.into()), Where::World(to.into()), "strike", 0.12 + 0.1 * bright)?;
        cue(inv, cues::ELECTRIC_ARC, from, 0.25 + 0.4 * bright)?;
        if bright > 0.8 {
            play(inv, SFX_STRIKE, from)?;
            shake(inv, SHAKE_BOLT * 0.6)?;
        } else {
            play(inv, SFX_ZAP, from)?;
        }
    }
    if t < CHARGE_FROM && (t / 0.4).floor() != (was / 0.4).floor() {
        // Between the flashes, the coils crackle.
        cue(inv, cues::ELECTRIC_ARC, coils[(t / 0.4) as usize % 2], 0.24)?;
    }
    if (CHARGE_FROM..JOLTS[0]).contains(&t) {
        // The charge creeps up: an arc from a coil, then more often.
        let every = 0.45 - 0.33 * ((t - CHARGE_FROM) / (JOLTS[0] - CHARGE_FROM));
        if (t / every).floor() != (was / every).floor() {
            let coil = coils[(t / every) as usize % 2];
            let up = coil + Vec2::new(0.0, -b.len(30.0));
            bolt(inv, "coil", Where::World(coil.into()), Where::World(up.into()), "spark_gap", 0.12)?;
            cue(inv, cues::ELECTRIC_ARC, coil, 0.26)?;
            play(inv, SFX_ZAP, coil)?;
        }
        if c.ticks % 6 == 0 {
            cue(inv, cues::ELECTRIC_ARC, bolt_at, 0.18)?;
        }
    }
    for (k, jolt) in JOLTS.into_iter().enumerate() {
        if crossed(jolt) {
            // Both coils strike his bolts.
            for (i, coil) in coils.into_iter().enumerate() {
                let key = format!("coil_strike_{k}_{i}");
                bolt(inv, &key, Where::World(coil.into()), Where::World(bolt_at.into()), "strike", 0.3)?;
            }
            play(inv, SFX_STRIKE, bolt_at)?;
            shake(inv, SHAKE_BOLT)?;
            cue(inv, cues::ELECTRIC_ARC, bolt_at, 0.79)?;
        }
    }
    if (JOLTS[0]..ROAR_AT).contains(&t) {
        aura(inv, b, 0.9, HOLD_S)?;
    }
    if crossed(ROAR_AT) {
        // On his feet: the lightning finds him, and he roars.
        play(inv, SFX_STRIKE, bolt_at)?;
        play(inv, SFX_HOWL, bolt_at)?;
        lightning(inv, at.x, ceiling, bolt_at)?;
        shake(inv, SHAKE_HOWL * 1.6)?;
        burst(inv, bolt_at, 30, 340.0, RING, "spark")?;
        let feet = Vec2::new(at.x, hall.floor - 4.0);
        play(inv, SFX_LAND, feet)?;
        cue(inv, cues::HEAVY_LANDING, feet, 0.6)?;
    }
    if (ROAR_AT..ROAR_AT + ROAR_S).contains(&t) {
        aura(inv, b, 1.15, HOLD_S)?;
        if c.ticks % 4 == 0 {
            neck_arc(inv, b, side, HOLD_S)?;
            cue(inv, cues::ELECTRIC_ARC, bolt_at, 0.53)?;
        }
    }
    let lo = hall.left + b.body_half() + WALL_GAP;
    let hi = hall.right - b.body_half() - WALL_GAP;
    if crossed(LEAP_AT) {
        // Back, away from you: room to set yourself before the fight.
        side = face(at.x);
        c.leap_from = at.x;
        c.leap_to = (at.x - side * b.len(LEAP_BACK)).clamp(lo, hi);
        play(inv, SFX_LUNGE, at)?;
        cue(inv, cues::HEAVY_PUSH, Vec2::new(at.x, hall.floor - 4.0), 0.8)?;
    }
    let landed = LEAP_AT + LEAP_S;
    if crossed(landed) {
        let feet = Vec2::new(c.leap_to, hall.floor - 4.0);
        play(inv, SFX_LAND, feet)?;
        shake(inv, SHAKE_LANDING)?;
        cue(inv, cues::HEAVY_LANDING, feet, 0.8)?;
    }
    let away = if c.leap_to >= c.leap_from { 1.0 } else { -1.0 };
    if t >= LEAP_AT {
        // He faces you, back from you.
        side = -away;
    }
    let skid = |u: f32| (c.leap_to + away * b.len(LAND_SKID) * ease_out(u)).clamp(lo, hi);

    let (pos, row) = if t < LEAP_AT {
        let pos = Vec2::new(at.x, stand_y);
        let row = if t < JOLTS[0] {
            ("bench_sleep", t, true)
        } else if t < ROAR_AT {
            row_span("bench_wake", 0.0, 20.0, 0.08, (t - JOLTS[0]) / WAKE_S)
        } else if t < ROAR_AT + ROAR_S {
            row_span("howl", 0.0, 12.0, 0.07, (t - ROAR_AT) / ROAR_S)
        } else {
            ("idle", t, true)
        };
        (pos, row)
    } else if t < landed {
        let k = (t - LEAP_AT) / LEAP_S;
        let x = c.leap_from + (c.leap_to - c.leap_from) * k;
        let pos = Vec2::new(x, stand_y - b.len(LEAP_HIGH) * 4.0 * k * (1.0 - k));
        let row = if k < 0.5 { row_span("jump", 0.0, 6.0, 0.1, k / 0.5) } else { row_span("fall", 0.0, 6.0, 0.1, (k - 0.5) / 0.5) };
        (pos, row)
    } else if t < landed + LAND_S {
        let u = (t - landed) / LAND_S;
        (Vec2::new(skid(u), stand_y), row_span("land_hard", 0.0, 8.0, 0.07, u))
    } else {
        (Vec2::new(skid(1.0), stand_y), ("idle", t, true))
    };
    held_at(inv, at, pos, side, row, dt)
}

/// Put him at `pos`, facing `side`, drawn with `row`.
fn held_at(inv: &mut Invocation<'_>, at: Vec2, pos: Vec2, side: f32, row: (&'static str, f32, bool), dt: f32) -> Result<(), Fault> {
    inv.submit::<ConductedPosePort>(ConductedPose {
        pose: Some(Pose { position: pos.into(), velocity: ((pos - at) / dt).into() }),
        side: Some(side),
    })?;
    inv.submit::<DrawnRowPort>(DrawnRow::body(row.0, row.1, row.2))
}

/// The serum: he draws the syringe (`serum_tell`), drives it in
/// (`serum_inject`; the needle goes in this far into it), and the surge
/// (`serum_surge`) grows him to `SERUM_GROWTH` times his build.
const SERUM_TELL_S: f32 = 0.8;
const SERUM_INJECT_S: f32 = 0.8;
const SERUM_INJECT_AT: f32 = SERUM_TELL_S + 0.35;
const SERUM_SURGE_S: f32 = 1.6;
const SERUM_GROWTH: f32 = 1.3;
/// With the serum in him he walks this much faster.
const SERUM_SPEED: f32 = 1.25;

/// His death (`death`, 28 frames of 90 ms): the bolts sputter for this long;
/// he howls, weakly; he falls on his face; the last spark.
const DEATH_SPUTTER_S: f32 = 1.3;
const DEATH_HOWL_AT: f32 = 0.9;
const DEATH_FALL_AT: f32 = 1.75;
const DEATH_LAST_SPARK_AT: f32 = 2.4;
/// The flash of the killing blow fades with this time constant.
const DEATH_FLASH_FADE_S: f32 = 0.35;
/// As the charge goes out of him the lights flicker, dimmer and dimmer;
/// when he is down the coils blow and the lights go out; in the dark the
/// last spark; then the lights come back, slowly, on his body.
const DEATH_COILS_BLOW_AT: f32 = DEATH_FALL_AT + 0.15;
const DEATH_DARK: f32 = 0.08;
const DEATH_LIGHTS_FROM: f32 = 3.6;
const DEATH_LIGHTS_S: f32 = 2.2;

/// When the lights are back on his body, the seam round his neck gives
/// (`unsewn`, 14 frames of 80 ms) and his head tears off at `HEAD_OFF_AT`
/// (its 13th frame). The Inugami (`crate::inugami`) rises from it then.
pub const UNSEW_AT: f32 = DEATH_LIGHTS_FROM + DEATH_LIGHTS_S + 0.5;
pub const UNSEW_S: f32 = 14.0 * 0.08;
pub const HEAD_OFF_AT: f32 = UNSEW_AT + 12.0 * 0.08;
/// Where his head lies when he is dead on his face, in his frame pixels: the
/// middle of the box of his skull and its jar (measured on `unsewn` frame
/// 0 against `headless`).
pub const DEAD_HEAD: Vec2 = Vec2::new(218.4, 184.9);
/// His head is drawn this many of his frame pixels to a pixel of its own
/// (`wolfenstein.py`, `HEAD_SIZE`).
pub const HEAD_SIZE: f32 = 1.2;

impl Body {
    /// His dead head, from his position, unflipped.
    pub fn dead_head(self) -> Vec2 {
        self.art(DEAD_HEAD.x, DEAD_HEAD.y)
    }

    /// World units per pixel of his head's own drawing.
    pub fn head_px(self) -> f32 {
        self.px * HEAD_SIZE
    }
}

/// What he stages `t` seconds after he died: the white of the overload, the
/// lights flickering out with him, the dark, and the lights coming back.
pub fn death_stage_at(t: f32) -> BossStage {
    let overload = (-t / DEATH_FLASH_FADE_S).exp();
    let blown = if t >= DEATH_COILS_BLOW_AT { 0.8 * (-(t - DEATH_COILS_BLOW_AT) / FLASH_FADE_S).exp() } else { 0.0 };
    let lit = if t < DEATH_COILS_BLOW_AT {
        // Flickering out: on less and less often, and dimmer.
        let u = t / DEATH_COILS_BLOW_AT;
        if catches(t + 17.0, 1.0 - u) { 1.0 - 0.45 * u } else { 0.25 * (1.0 - u) + DEATH_DARK }
    } else if t < DEATH_LIGHTS_FROM {
        DEATH_DARK
    } else {
        DEATH_DARK + (1.0 - DEATH_DARK) * ease((t - DEATH_LIGHTS_FROM) / DEATH_LIGHTS_S)
    };
    let flash = overload.max(blown);
    BossStage { lit: lit.max(flash * 0.6), flash, card: 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_death_in_this_room_plays_the_scene() {
        use ambition_extension_sdk::{HostParts, InvocationClock, Payload, Tables};
        let module = module();
        let mut wolf = BossConduct {
            position: [600.0, 500.0], velocity: [0.0; 2], facing: 1.0, side: 1.0,
            alive: false, telegraph: None, active: None, target: None,
            hall: Some(ambition_boss_special_port::RoomHall { floor: 800.0, left: 0.0, right: 1600.0 }),
            driven: false, enraged: false, holding: false, minions: 0, between_phases: false,
            room: Some([1600.0, 900.0]), health: 0, struck_recently: false, invulnerable: false, target_body: None,
            size: [140.0, 300.0], awake: false, predecessor: None, reach: None,
            points: vec![], route: vec![], practice: false,
        };
        for lived in [false, true] {
            let mut state = [(Conductor::KEY, Conductor::default().to_record())];
            let (mut bolt, mut dark, mut unsewn) = (false, false, false);
            for tick in 0..=600 {
                wolf.alive = lived && tick == 0;
                wolf.health = i32::from(wolf.alive);
                let mut requests = Vec::new();
                conduct(&mut Invocation::from_host(HostParts {
                    entry: &module.entries[0], clock: InvocationClock::Simulation { tick, dt: 1.0 / 60.0 },
                    occurrence: None, trigger_port: &BossConductPort::KEY, trigger: Payload::Native(&wolf),
                    observations: &[], tables: Tables::Host(&|_, _| None), state: &mut state, requests: &mut requests,
                })).unwrap();
                if wolf.alive { continue; }
                let row = requests.iter().find_map(|r| r.value.downcast_ref::<DrawnRow>()).unwrap();
                let stage = requests.iter().find_map(|r| r.value.downcast_ref::<BossStage>()).unwrap();
                if !lived || tick == 600 {
                    assert_eq!(row.names, ["headless"]);
                    assert_eq!(*stage, BossStage::default());
                    assert!(requests.iter().all(|r| [DrawnRowPort::KEY, BossStagePort::KEY, ConductedPosePort::KEY].contains(&r.port)));
                }
                bolt |= requests.iter().any(|r| r.port == LightningPort::KEY);
                dark |= stage.lit < 0.5;
                unsewn |= row.names == ["unsewn"];
            }
            assert_eq!((bolt, dark, unsewn), (lived, lived, lived));
        }
    }

    /// No leap of his crosses the floor faster than 900 px/s, from any
    /// distance he can go.
    #[test]
    fn his_leaps_have_a_top_speed() {
        for (reach, air) in [(LUNGE_REACH, LUNGE_AIR_S), (BOUND_REACH, BOUND_AIR_S)] {
            for part in 1..=8 {
                let leap = Leap::new(Vec2::ZERO, Vec2::new(reach * part as f32 / 8.0, 0.0), air);
                assert!(leap.to.x / leap.air <= 900.0, "{leap:?}");
            }
        }
        assert!(BOUND_BACK / BOUND_BACK_S <= 900.0);
    }

    /// A standing robot: 48 units tall, its soles on the floor.
    fn robot_at(x: f32) -> (Vec2, Vec2) {
        (Vec2::new(x, Body::AUTHORED.feet_below() - 24.0), Vec2::new(14.0, 24.0))
    }

    fn overlaps((a, ah): (Vec2, Vec2), (b, bh): (Vec2, Vec2)) -> bool {
        ((a - b).abs() - (ah + bh)).cmple(Vec2::ZERO).all()
    }

    /// He stands on the floor: his soles, not his frame, meet it.
    #[test]
    fn his_feet_are_where_his_art_draws_them() {
        assert!((Body::AUTHORED.feet_below() - 50.0).abs() < 0.5, "his 100-unit body box has his soles at its bottom");
    }

    /// Each blow of the rake and the hammer reaches a standing robot where he
    /// stops to rake.
    #[test]
    fn his_blows_reach_a_robot_at_his_standoff() {
        let robot = robot_at(STANDOFF);
        assert!(overlaps(Body::AUTHORED.rake_box(), robot), "the rake");
        assert!(overlaps(Body::AUTHORED.overhead_box(), robot), "the high blow");
        assert!(overlaps(Body::AUTHORED.fists_box(), robot), "the hammer");
        assert!(overlaps(Body::AUTHORED.lunge_box(), robot), "the lunge");
    }

    /// The howl is the answer to a robot that stands in him or behind him.
    #[test]
    fn the_howl_reaches_both_sides_of_him() {
        assert!(overlaps(Body::AUTHORED.howl_box(), robot_at(0.0)));
        assert!(overlaps(Body::AUTHORED.howl_box(), robot_at(-STANDOFF)));
    }

    /// His death is a white flash, the lights flickering out, the dark while
    /// he lies there, and the lights back up at the end.
    #[test]
    fn his_death_flashes_goes_dark_and_comes_back_lit() {
        assert!(death_stage_at(0.0).flash > 0.99);
        let flickers = (0..60).map(|k| death_stage_at(k as f32 * 0.03).lit).collect::<Vec<_>>();
        assert!(flickers.iter().any(|lit| *lit > 0.6) && flickers.iter().any(|lit| *lit < 0.3), "{flickers:?}");
        let dark = death_stage_at(DEATH_LAST_SPARK_AT);
        assert!(dark.lit < 0.15 && dark.flash < 0.05, "{dark:?}");
        let after = death_stage_at(DEATH_LIGHTS_FROM + DEATH_LIGHTS_S + 1.0);
        assert!(after.lit > 0.999 && after.flash < 1e-3 && after.card == 0.0, "{after:?}");
    }
}
