//! The Inugami's conductor: Wolfenstein's head, risen as a spirit, and its
//! fight.
//!
//! Its scripted pattern decides WHICH move and WHEN (its `Special` keys:
//! tell, strike, rest). This decides everything that is the move's own: where
//! it flies, the volume each move swings, the fire it throws, the row it is
//! drawn with (`ambition.boss.conducted_pose`).
//!
//! ⭐ THE FIGHT'S SHAPE (`docs/planning/game/bosses.md`, "The Inugami").
//! Jon (2026-10-20): "the head resurrects as an inugami and you fight the
//! floating spectral head as an additional boss". The regime sewed a wolf's
//! head onto a soldier and gave it orders. When the soldier dies, the wolf is
//! free: the seam round his neck pops, the head tears off his body, and the
//! red ghost fire of an inugami catches in it. It is its own boss (its own
//! placement, health, name card and save record) that sleeps until his
//! placement is cleared (`BossConfig::wakes_after`), and it rises from where
//! his body lies (`BossConduct::predecessor`).
//!
//! Its identity (Jon, 2026-10-22, "it just doesn't have a strong boss
//! identity or attack patterns"): a hunting dog of the regime, set free. Each
//! move is a hunting dog's verb, and each reads from its shape and its fire.
//!
//! - The stalk: between moves it keeps a hunting distance at your height and
//!   paces you.
//! - The lunge (`inu_bite`): it gathers back, jaws open, then darts straight
//!   at you and snaps. It skids past and shakes its head: the window.
//! - The pounce (`inu_dive`): it climbs over you, points its nose down and
//!   drops; a shock runs the floor both ways, and its teeth are in the floor:
//!   the long window.
//! - The storm (`inu_storm`): it was his head, and his lightning is still in
//!   it (Jon, 2026-10-24: "Lightning should still be a theme in the inugami
//!   fight"). It throws its head back, three marks spark on the floor (one
//!   under you, one each side), and lightning strikes each from the vault.
//! - The howl: it throws its head back, and a ring pushes you off it. From
//!   the transition on, lightning answers the howl on each side of it.
//! - The broken leash (`inu_leash`, its signature): the stitches at its neck
//!   burn and a ghost chain unrolls; its tip cracks along the floor from
//!   behind it to in front of it: jump it as it passes you. Then the chain
//!   falls slack and it pants: a window.
//! - The gutter: its fire is spent once in a long cycle. It sinks to the
//!   floor and lies there, dim, until its next tell kindles it again.
//!
//! ⭐ THE WARD AND THE CHASE (Jon, 2026-10-24). It has no ghost fire round
//! it in its first phase: it is hit as any boss. At its transition the blue
//! hitodama kindle round it (`warded`): while they burn it cannot be hurt,
//! and they are what make you run. It crashes through the arena's wall and
//! hunts you down the drop and west under the castle to the final hall, the
//! room's end farthest from where it rose. There Morinu comes to your aid
//! (`crate::morinu`): her spell breaks the ward, and you fight it there.
//!
//! When it dies the fire goes out of it, the spirit leaves as a wisp, and
//! his own head drops to the floor.
//!
//! Every volume is measured on its sheet (the renderer's
//! `wolfenstein_inugami`), in the head's own pixels from the middle of its
//! body box (the skull, the muzzle, the ruff and the jar), and carried into
//! the world by [`Head`].

use ambition_boss_special_port::{
    BossConduct, BossConductPort, BossGuard, BossGuardPort, BossHealthFloor, BossHealthFloorPort, BossIntangible, BossIntangiblePort, BossScale, BossScalePort,
    BossStage, BossStagePort, BossSummon, BossSummonPort, ConductedPose, ConductedPosePort, DrawnRow, DrawnRowPort, Pose, Predecessor, SummonSide, Wear,
    WearPort, Wearer,
};
use ambition_combat_port::{
    AttackMarkPort, BodySound, BodySoundPort, Burst, BurstPort, CuePort, CameraShake, CameraShakePort, HeldDamageBox, HeldDamageBoxPort, HeldRay,
    HeldRayPort, Effect, EffectPort, Lightning, LightningPort, Place, RidingHitbox, RidingHitboxPort, RidingKnockback, Spot,
};
use crate::cues::{self, cue, cue_toward};
use ambition_extension_sdk::{
    phases::BOSS_CONDUCT, record, CodeIdentity, EntryCode, EntryDescriptor, Fault, IdlePolicy, Invocation, Limits,
    ModuleDescriptor, ModuleKey, Port, SchemaKey, TriggerBinding, API_VERSION,
};
use bevy_math::Vec2;

use crate::{danger, wolfenstein};
mod chase;

/// The behaviour id of the boss it conducts.
pub const INUGAMI_ID: &str = "wolfenstein_inugami";

/// Its body box on its sheet, in head pixels: 55 tall, its middle this far
/// from the middle of the head.
const BODY_PX: f32 = 55.0;
const BODY_MID: Vec2 = Vec2::new(3.0, -10.5);

/// Its body as big as it is now: world units per head pixel, from its body
/// box ([`BossConduct::size`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    k: f32,
}

impl Head {
    pub fn of_height(height: f32) -> Self {
        Self { k: height.max(1.0) / BODY_PX }
    }

    /// A length in head pixels, in world units.
    fn len(self, px: f32) -> f32 {
        px * self.k
    }

    /// A head point (pixels, art facing right) as an offset from its
    /// position, unflipped.
    fn art(self, x: f32, y: f32) -> Vec2 {
        (Vec2::new(x, y) - BODY_MID) * self.k
    }

    fn art_box(self, x0: f32, y0: f32, x1: f32, y1: f32) -> (Vec2, Vec2) {
        let (a, b) = (self.art(x0, y0), self.art(x1, y1));
        ((a + b) * 0.5, (b - a) * 0.5)
    }

    /// Its jaws, level (the bite).
    pub fn jaws(self) -> (Vec2, Vec2) {
        self.art_box(6.0, -8.0, 28.0, 14.0)
    }

    /// Its jaws, nose down (the dive): the head turns about its own middle.
    pub fn jaws_down(self) -> (Vec2, Vec2) {
        self.art_box(-17.0 + BODY_MID.x, 16.5 + BODY_MID.y, 5.0 + BODY_MID.x, 38.5 + BODY_MID.y)
    }

    /// How far under its position its chin is when it lies on the floor
    /// (its `guttered` and dead rows).
    pub fn lying_low(self) -> f32 {
        self.art(0.0, 22.0).y
    }

    /// Its neck, where his stitches were: the leash comes out of it.
    fn neck(self) -> Vec2 {
        self.art(-4.0, 24.0)
    }
}

/// Where a body of the predecessor's dead head is, and how big its head is
/// drawn there: the Inugami rises from it at that size.
fn dead_head_of(p: &Predecessor) -> (Vec2, f32) {
    let body = wolfenstein::Body::of_height(p.size[1]);
    let off = body.dead_head();
    (Vec2::from(p.position) + Vec2::new(off.x * p.side, off.y), body.head_px())
}

/// THE STALK. Between moves it keeps a hunting distance at your height: this
/// far to your side (head pixels: a giant head keeps a giant's distance), its
/// bottom `STALK_CLEAR` over your feet, and it paces you, `STALK_PACE` head
/// pixels either way at `STALK_PACE_HZ`.
const STALK_DX: f32 = 80.0;
const STALK_CLEAR: f32 = 24.0;
const STALK_PACE: f32 = 14.0;
const STALK_PACE_HZ: f32 = 0.35;
const HOVER_SPEED: f32 = 150.0;
const HOVER_SPEED_FRENZIED: f32 = 210.0;
/// The top of the room it flies to, over its floor.
const CEILING: f32 = 740.0;
/// Its room's side walls.
const WALL: f32 = 16.0;

/// It dives from this high over you (world units), or the top of the room.
const DIVE_HIGH: f32 = 440.0;
/// THE FINAL HALL: the `FINAL_W` at the end of its room farthest from where
/// it rose, where the fight is finished (phase 2 and the enrage).
const FINAL_W: f32 = 1600.0;
/// Its transition: it howls and its ward kindles round it for `FLARE_S`,
/// then it crashes through the arena's wall on the way out (Jon, 2026-10-22:
/// "maybe when he enrages he crashes into a wall so you can do the run and
/// chase"): the wall of its arena farther from where it rose. It goes at the
/// wall at `CRASH_SPEED`, and the wall breaks when the encounter's second
/// phase starts (the wall's `boss.past_first_phase`). Then it draws back off
/// the wall, `RECOIL` and up to the vault, so you can get under it to the gap.
const FLARE_S: f32 = 0.9;
const CRASH_SPEED: f32 = 1300.0;
const RECOIL: f32 = 320.0;
const RECOIL_SPEED: f32 = 520.0;
/// THE RUN (Jon, 2026-12-22): it hunts along the room's route at its own
/// pace (`chase`), so the distance to it is your doing. It swells until it
/// fills the passage, `CHASE_HEIGHT` tall, so there is no getting round it:
/// you run. Her talismans shrink it back to a size you can fight
/// (`CHASE_SHRINK_RATE`).
const CHASE_HEIGHT: f32 = 560.0;
/// How fast it swells into the passage, and how fast her talismans shrink it
/// (scale per second).
const CHASE_GROW_RATE: f32 = 0.9;
const CHASE_SHRINK_RATE: f32 = 1.4;
/// Its jaws in the run, from its face forward and as low as you stand: they
/// close on a runner it reaches for `RUN_SNAP_S`, and throw them on their way.
const RUN_JAWS: f32 = 70.0;
/// Past its body, up and down: its route runs as much as this over the floor
/// steps, and a runner under its chin is in its jaws.
const JAWS_LOW: f32 = 48.0;
const RUN_SNAP_S: f32 = 0.3;
/// While you have not left the arena, lightning strikes your feet this often.
const RUN_BEAT_S: f32 = 2.4;
/// It howls over the final hall for this long when it comes into it.
const ARRIVE_S: f32 = 1.1;
/// What stands on its way breaks: a thin box over its height at its middle, a
/// little past its body so it takes the boards it flies over, this often.
const SMASH_TICKS: u32 = 6;
const SMASH_HALF: f32 = 40.0;
const SMASH_OVER: f32 = 24.0;
/// Its lightning on the run (`chase::lightning` says where): a mark sparking
/// for `RUN_BOLT_TELL_S`, then a strike out of the air from `RUN_BOLT_HIGH`
/// over your feet down to the floor.
const RUN_BOLT_TELL_S: f32 = 0.7;
const RUN_BOLT_HIGH: f32 = 460.0;
const BITE_REACH: f32 = 560.0;
const BITE_DAMAGE: i32 = 2;
const BITE_KNOCKBACK: f32 = 1.4;
/// Past you: it tumbles and shakes its head (`bite_miss`, 12 x 70 ms).
const MISS_S: f32 = 0.84;
const MISS_DRIFT: f32 = 40.0;

const DIVE_DAMAGE: i32 = 2;
const DIVE_KNOCKBACK: f32 = 1.6;
/// It is over you for the part of the tell after this.
const DIVE_RISE_U: f32 = 0.6;
/// Its teeth in the floor (`buried`), then it wrenches them out
/// (`pull_free`, 6 x 70 ms).
const BURIED_S: f32 = 1.5;
const PULL_S: f32 = 0.42;
/// How deep its teeth go into the floor, head pixels.
const SINK_PX: f32 = 6.0;

/// THE STORM, in place of the pack (Jon, 2026-10-24: no ghost fire round it
/// but in the chase, and lightning stays the fight's theme): three marks on
/// the floor, one under you and one `MARK_SPREAD` each side, spark through
/// its tell; then lightning strikes each from `STORM_HIGH` over the floor (a
/// ray down to the floor, `BOLT_WIDTH` wide) for `BOLT_S`.
const MARK_SPREAD: f32 = 240.0;
const STORM_HIGH: f32 = 760.0;
const BOLT_WIDTH: f32 = 48.0;
const BOLT_DAMAGE: i32 = 2;
const BOLT_KNOCKBACK: f32 = 1.4;
const BOLT_S: f32 = 0.3;

/// THE BROKEN LEASH, its signature: a ghost chain from its neck, its tip
/// `LEASH_REACH` of its body heights out, cracks along the floor from behind
/// it to in front of it. Only the tip hurts (`LEASH_TIP_HALF`): the chain over
/// it is fire, drawn. Then it falls slack for `LEASH_SLACK_S`, and the head
/// pants: a window.
const LEASH_REACH: f32 = 2.2;
const LEASH_TIP_HALF: Vec2 = Vec2::new(34.0, 20.0);
const LEASH_DAMAGE: i32 = 2;
const LEASH_KNOCKBACK: f32 = 1.3;
const LEASH_LINKS: u32 = 9;
const LEASH_SLACK_S: f32 = 1.2;

/// The pounce's shock along the floor, both ways from where its teeth go in.
const SHOCK_SPEED: f32 = 420.0;
const SHOCK_HALF: Vec2 = Vec2::new(22.0, 16.0);
const SHOCK_DAMAGE: i32 = 1;
const SHOCK_KNOCKBACK: f32 = 1.1;
const SHOCK_LIFETIME_S: f32 = 4.0;
/// Held damage box and ray slots: the two shocks, the leash's tip, the
/// storm's three bolts, the run's bolt.
const SLOT_SHOCK: [u32; 2] = [0, 1];
const SLOT_LEASH: u32 = 2;
const SLOT_STORM: [u32; 3] = [3, 4, 5];
const SLOT_RUN_BOLT: u32 = 6;
/// Mark slots (`crate::danger`), apart from the volumes': the move's own box,
/// and the run's jaws.
const MARK_MOVE: u32 = 7;
/// The way it goes, the floor each shock still has to roll, and the howl.
const MARK_WAY: u32 = 8;
const MARK_LANES: u32 = 9;
const MARK_HOWL: u32 = 11;

const HOWL_DAMAGE: i32 = 1;
const HOWL_KNOCKBACK: f32 = 2.2;
/// The ring's radius, in its body heights.
const HOWL_RADIUS: f32 = 0.9;

/// It swells as the fight goes on: from the transition, and more at the
/// enrage (Jon, 2026-10-20: "the head should also get bigger in the fight"),
/// this much of its build each second.
const SWELL_FRENZIED: f32 = 1.15;
const SWELL_ENRAGED: f32 = 1.3;
const SWELL_RATE: f32 = 0.25;

/// It comes up out of the floor over this long when it kindles again
/// (`rekindle`, 6 x 60 ms).
const REKINDLE_S: f32 = 0.36;

const SHAKE_DIVE: f32 = 9.0;
const SHAKE_HOWL: f32 = 5.0;
const SHAKE_TEAR: f32 = 6.0;

/// Morinu comes to your aid when it has howled over the final hall and you
/// are in it (Jon, 2026-10-24: "The ninja is who dispels the flames and lets
/// you fight once you reach the end of the hall"; `crate::morinu`). She comes
/// beside you, `ALLY_BESIDE` toward it, `ALLY_OVER` over your middle, and no
/// nearer a wall of the hall than `ALLY_WALL`: her lines are drawn over her,
/// in view. Her spell holds it from when she comes; it breaks its ward at
/// `morinu::DISPEL_AT_S` and shakes itself free over `DISPEL_S`.
const ALLY_BESIDE: f32 = 70.0;
const ALLY_OVER: f32 = 30.0;
const ALLY_WALL: f32 = 220.0;
/// For its finish you are close on it, so there is no room between you: she
/// comes this far off its side, and this far across from you. A line over
/// your body is dimmed, and hers tells you to strike.
const SEALER_OFF_IT: f32 = 90.0;
const SEALER_OFF_YOU: f32 = 120.0;
const DISPEL_S: f32 = 0.9;
/// She comes when it has stalked you to within this across (world px): her
/// spell, its ward breaking and you are in one picture.
const ALLY_NEAR: f32 = 400.0;
/// Her health: she does not stay long enough to fall.
const ALLY_HEALTH: u32 = 200;

/// Its fire, and dust.
const FIRE: [f32; 4] = [1.0, 0.36, 0.34, 1.0];
const FIRE_CORE: [f32; 4] = [1.0, 0.88, 0.84, 1.0];
/// Its hitodama are blue: cold fire about the red head (Jon, 2026-10-20).
const WARD_FIRE: [f32; 4] = [0.45, 0.75, 1.0, 1.0];
/// Its lightning: his own colours.
const SPARK: [f32; 4] = [1.0, 0.93, 0.72, 1.0];
/// Morinu's talismans: white paper.
const PAPER: [f32; 4] = [0.98, 0.96, 0.88, 1.0];
/// Her talismans pasted on it (a `worn_gear` row): from when her spell breaks
/// its ward until its spirit leaves it, they say it can be hurt (Jon,
/// 2026-10-29: "the ghost will get pasted with a few talismans, and that will
/// be an additional visual cue that the boss is vulnerable again").
pub const SEALED: &str = "morinu_ofuda";

/// Its howl, a described one (the SFX renderer's `howl` mode), at three
/// sizes: lower as it grows (Jon, 2026-10-21: "pitch shift them down for the
/// inugami especially as it grows in size"). The pitch is over its size: 520
/// Hz at its build, 452 at 1.15x, 400 at 1.3x.
const SFX_HOWLS: [(f32, &str); 3] =
    [(1.08, "boss.inugami.howl"), (1.22, "boss.inugami.howl_large"), (f32::INFINITY, "boss.inugami.howl_giant")];

/// Every cue it plays: each must have a recipe, or it plays silence.
pub const SOUNDS: [&str; 15] = [
    SFX_HOWLS[0].1, SFX_HOWLS[1].1, SFX_HOWLS[2].1, SFX_BITE, SFX_DART, SFX_SLAM, SFX_WHIP, SFX_GUTTER,
    SFX_CATCH, SFX_STING, SFX_SHOCK, SFX_PANT, SFX_ZAP, SFX_STRIKE, SFX_WARD_BREAK,
];

/// The theremin of his march, as the seam round his neck pops: the cue that
/// something is wrong with the head (Jon, 2026-10-22). Iron Toccata comes in
/// when the head tears off (`music_intro_from` of its encounter).
const SFX_STING: &str = "boss.inugami.unsewn_sting";
/// The first stitch pops this long into his `unsewn` row (frame 4 of 14, 80 ms).
const FIRST_STITCH: f32 = 0.28;

/// The howl for a head built at `scale` times its build.
pub fn howl_cue(scale: f32) -> &'static str {
    SFX_HOWLS.iter().find(|(below, _)| scale < *below).map_or(SFX_HOWLS[2].1, |(_, cue)| cue)
}
const SFX_BITE: &str = "boss.trex.chomp";
const SFX_DART: &str = "enemy.burning_flying_shark.flame_flyby";
const SFX_SLAM: &str = "boss.trex.stomp";
/// His lightning: a mark that sparks zaps, a bolt that lands strikes.
const SFX_ZAP: &str = "boss.wolfenstein.zap";
const SFX_STRIKE: &str = "boss.wolfenstein.strike";
/// Its ward breaks under her spell.
const SFX_WARD_BREAK: &str = "vfx.generic_world.ice_shatter";
const SFX_WHIP: &str = "boss.trex.tail_whip";
const SFX_SHOCK: &str = "vfx.explosion.shockwave";
const SFX_PANT: &str = "boss.trex.growl_chuff_a";
const SFX_GUTTER: &str = "ability.fire.power_down";
const SFX_CATCH: &str = "ability.fire.release";

/// Its moves: the `Special` keys of its pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// The lunge.
    Bite,
    /// The pounce.
    Dive,
    /// Lightning on three marks.
    Storm,
    Howl,
    Leash,
    Gutter,
}

impl Move {
    pub const ALL: [Move; 6] = [Move::Bite, Move::Dive, Move::Storm, Move::Howl, Move::Leash, Move::Gutter];

    pub fn key(self) -> &'static str {
        match self {
            Move::Bite => "inu_bite",
            Move::Dive => "inu_dive",
            Move::Storm => "inu_storm",
            Move::Howl => "inu_howl",
            Move::Leash => "inu_leash",
            Move::Gutter => "inu_gutter",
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
}

record! {
    /// The conductor's memory, on the head.
    pub struct Conductor = SchemaKey::new(crate::PROVIDER, "inugami.conductor", 9);
    /// The room, measured once.
    1 hall_known: bool,
    2 hall_floor: f32,
    3 hall_left: f32,
    4 hall_right: f32,
    /// The live part: its move (`Move::code`, 0 for none), whether striking,
    /// seconds into it, and its full length.
    5 part_move: u32,
    6 part_striking: bool,
    7 part_t: f32,
    8 part_dur: f32,
    9 last_remaining: f32,
    10 clock: f32,
    11 ticks: u32,
    /// The strike's one-shot onset has been spent.
    12 fired: bool,
    /// Where the move started and where it goes.
    13 from_x: f32,
    14 from_y: f32,
    15 to_x: f32,
    16 to_y: f32,
    /// After-states, each with seconds since it began.
    17 miss: Option<f32>,
    18 buried: Option<f32>,
    19 guttered: Option<f32>,
    20 rekindle: Option<f32>,
    /// Its rise is over (or its first move has started): it fights.
    21 woke: bool,
    /// It has been through the transition.
    22 frenzied: bool,
    /// Flaring between two phases: seconds into it.
    23 rearing: Option<f32>,
    /// Seconds since its encounter woke; `None` while it sleeps.
    24 intro: Option<f32>,
    /// Seconds since it died.
    25 dead_for: Option<f32>,
    /// It has been alive in this room (a head built dead was never seen to
    /// die: it lies where it fell).
    26 lived: bool,
    /// Where it rises from (the dead head), and how big it is there.
    27 rise_x: f32,
    28 rise_y: f32,
    29 rise_scale: f32,
    30 rise_known: bool,
    /// Its size now, as a part of its build.
    31 scale: f32,
    /// Its size when it died: it shrinks from it to his head's.
    32 dying_scale: f32,
    /// Its howl when it comes into the final hall: seconds into it.
    33 appear: Option<f32>,
    /// Morinu: whether it has called her (once).
    35 ally_called: bool,
    /// The run to the final hall after its transition: seconds into it.
    36 run: Option<f32>,
    /// It is in the final hall: it ran you there, on its own wings. Until
    /// then it flies the whole room.
    37 arrived: bool,
    /// Its crash into the arena's wall has hit the wall.
    38 crashed: bool,
    /// Where the run's bolt will strike, while it sparks: its x, its floor and
    /// seconds into its tell.
    40 run_bolt_x: f32,
    /// Its leash fallen slack, it pants: seconds into it.
    41 slack: Option<f32>,
    /// The pounce's shocks rolling the floor (their x), and the floor's line.
    42 shock_left: Option<f32>,
    43 shock_right: Option<f32>,
    44 shock_floor: f32,
    /// The generation of its held damage boxes (a new shock, a new whip).
    45 box_generation: u32,
    /// Its last bite in the run: seconds since it.
    46 bitten: Option<f32>,
    /// It has set off after you: you had your head start.
    48 set_off: bool,
    /// Its ward of blue fire is lit: no blow hurts it.
    49 warded: bool,
    /// Morinu's spell holds it: seconds since she came.
    50 binding: Option<f32>,
    /// The storm's marks on the floor (their x), and the floor's line.
    51 marks: Vec<f32> [max 3],
    52 marks_floor: f32,
    /// The generation of its held rays (a new storm, a new run bolt).
    53 bolt_generation: u32,
    /// This transition crashes out of the arena (the first; a later one only
    /// rears where it is).
    54 rear_crash: bool,
    /// The run's bolt: its floor, and seconds into its tell.
    55 run_bolt_floor: f32,
    56 run_bolt: Option<f32>,
    /// The ward's own clock: seconds since it kindled, while it burns and
    /// while it is blown out. Its spirits circle on it, whatever row the head
    /// is drawn in (`ward_layer`).
    57 ward_t: Option<f32>,
    /// The side it was drawn facing, and seconds into its turn round when it
    /// turns (`turned`).
    58 drawn_side: f32,
    59 turning: Option<f32>,
    /// How far along the room's route its middle is, and you are.
    60 run_head: f32,
    61 run_you: f32,
    /// Its finish: brought to the last of its strength in the final hall, it
    /// bursts into its invincible fire again and Morinu seals it. Seconds
    /// into it.
    66 finish: Option<f32>,
    /// Her great seal has struck: the next blow ends it, in hellfire.
    67 exposed: bool,
    /// Seconds since her great seal closed round it (its ring is drawn
    /// while it lies guttered under it).
    68 sealed: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    mv: Move,
    striking: bool,
    t: f32,
    dur: f32,
}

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

    /// Its teeth in the floor after the dive, for tests and inspectors.
    pub fn buried(&self) -> bool {
        self.buried.is_some()
    }

    /// Its fire spent, on the floor, for tests and inspectors.
    pub fn guttered(&self) -> bool {
        self.guttered.is_some()
    }

    /// It has risen and fights, for tests and inspectors.
    pub fn woke(&self) -> bool {
        self.woke
    }

    /// It has called Morinu to your aid, for tests and inspectors.
    pub fn ally_called(&self) -> bool {
        self.ally_called
    }

    /// Its leash fallen slack (the window after the whip), for tests and
    /// inspectors.
    pub fn slack(&self) -> bool {
        self.slack.is_some()
    }

    /// Its ward of blue fire is lit (no blow hurts it), for tests and
    /// inspectors.
    pub fn warded(&self) -> bool {
        self.warded
    }

    /// It hunts you to the final hall, for tests and inspectors.
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    fn part(&self) -> Option<Part> {
        Move::of_code(self.part_move).map(|mv| Part { mv, striking: self.part_striking, t: self.part_t, dur: self.part_dur })
    }

    fn set_part(&mut self, part: Option<Part>) {
        let p = part.unwrap_or(Part { mv: Move::Bite, striking: false, t: 0.0, dur: 0.0 });
        self.part_move = part.map_or(0, |p| p.mv.code());
        self.part_striking = p.striking;
        self.part_t = p.t;
        self.part_dur = p.dur;
    }
}

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        key: ModuleKey::new(crate::PROVIDER, "inugami"),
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
            trigger: TriggerBinding { port: BossConductPort::KEY, selector: INUGAMI_ID.into() },
            reads: Vec::new(),
            writes: vec![Conductor::KEY],
            requests: vec![
                ConductedPosePort::KEY,
                DrawnRowPort::KEY,
                BurstPort::KEY,
                CuePort::KEY,
                AttackMarkPort::KEY,
                CameraShakePort::KEY,
                RidingHitboxPort::KEY,
                HeldDamageBoxPort::KEY,
                HeldRayPort::KEY,
                LightningPort::KEY,
                EffectPort::KEY,
                BodySoundPort::KEY,
                BossGuardPort::KEY,
                BossHealthFloorPort::KEY,
                BossIntangiblePort::KEY,
                BossScalePort::KEY,
                BossStagePort::KEY,
                BossSummonPort::KEY,
                WearPort::KEY,
            ],
            after: Vec::new(),
            limits: Limits { max_requests: 64 },
            on_idle: IdlePolicy::Invoke,
            run: EntryCode::Native(conduct),
        }],
    }
}

/// `v` within `lo..=hi`, or their middle when the room is too small for the
/// body (`lo > hi`): a body pushed where its bounds cross, as a head drawn
/// after you through the arena's floor, is not a fault (`f32::clamp` panics).
fn within(v: f32, lo: f32, hi: f32) -> f32 {
    if lo > hi {
        (lo + hi) * 0.5
    } else {
        v.clamp(lo, hi)
    }
}

/// A flash of `peak` that dies away over a quarter of a second, `t` after it,
/// and is out at the end of [`FLASH_S`].
fn flash_after(t: f32, peak: f32) -> f32 {
    if t >= FLASH_S {
        0.0
    } else {
        peak * (-t / 0.25).exp()
    }
}
const FLASH_S: f32 = 0.8;

/// How near a solid it lets itself come (px).
const STEER_MARGIN: f32 = 6.0;

/// Where a body at `at` that wants to be at `want`, on its way to `goal`,
/// goes when it can move `reach` (`[left, right, up, down]`) before it meets
/// a solid: as far as the solid lets it, and round it with what is left, over
/// or under a wall toward the goal's height and along a floor or ceiling
/// toward the goal's side, else the more open way. A body in a solid already
/// (it reaches nothing any way) goes on out of it as it wanted.
fn steer(at: Vec2, want: Vec2, goal: Vec2, reach: Option<[f32; 4]>) -> Vec2 {
    let Some([left, right, up, down]) = reach else {
        return want;
    };
    if left.max(right).max(up).max(down) <= 0.0 {
        return want;
    }
    let room = |r: f32| (r - STEER_MARGIN).max(0.0);
    let (left, right, up, down) = (room(left), room(right), room(up), room(down));
    let step = want - at;
    let mut out = Vec2::new(step.x.clamp(-left, right), step.y.clamp(-up, down));
    let blocked = step - out;
    // Which way round: toward the goal on the free axis, if that way is
    // open, else the more open way.
    let way = |to_goal: f32, minus: f32, plus: f32| {
        let toward = if to_goal.abs() > 8.0 { to_goal.signum() } else if plus > minus { 1.0 } else { -1.0 };
        let open = |dir: f32| if dir < 0.0 { minus } else { plus };
        if open(toward) > 0.0 { toward } else { -toward }
    };
    if blocked.x.abs() > 0.5 {
        // A wall: over it, or under.
        let dir = way(goal.y - at.y, up, down);
        out.y = (out.y + dir * blocked.x.abs()).clamp(-up, down);
    }
    if blocked.y.abs() > 0.5 {
        // A floor or a ceiling: along it.
        let dir = way(goal.x - at.x, left, right);
        out.x = (out.x + dir * blocked.y.abs()).clamp(-left, right);
    }
    at + out
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

fn play(inv: &mut Invocation<'_>, cue: &str, at: Vec2) -> Result<(), Fault> {
    inv.submit::<BodySoundPort>(BodySound { cue: cue.into(), at: ambition_combat_port::Place::World(at.into()) })
}

fn shake(inv: &mut Invocation<'_>, amplitude_px: f32) -> Result<(), Fault> {
    inv.submit::<CameraShakePort>(CameraShake { amplitude_px })
}

fn burst(inv: &mut Invocation<'_>, at: Vec2, count: u32, speed: f32, color: [f32; 4], kind: &str) -> Result<(), Fault> {
    inv.submit::<BurstPort>(Burst { at: at.into(), count, speed, color, kind: kind.into() })
}

/// A volume riding its body, from an unflipped box turned to `side`.
#[allow(clippy::too_many_arguments)]
fn riding(
    inv: &mut Invocation<'_>,
    (centre, half): (Vec2, Vec2),
    side: f32,
    circle: Option<f32>,
    damage: i32,
    knockback: f32,
    life: f32,
    name: &str,
) -> Result<(), Fault> {
    inv.submit::<RidingHitboxPort>(RidingHitbox {
        offset: Vec2::new(centre.x * side, centre.y).into(),
        half_extent: half.into(),
        circle_radius: circle,
        damage,
        knockback: RidingKnockback::FeelScale(knockback),
        launch_dir: None,
        lifetime_s: life,
        name: name.into(),
        follows_owner: true,
    })
}

/// Lightning out of the air at `x`, from `high` over the floor's line
/// `floor` down to the floor: a ray in `slot` that hurts for `life`, drawn as
/// a strike, and the sparks where it lands.
fn bolt_down(inv: &mut Invocation<'_>, slot: u32, generation: u32, x: f32, floor: f32, high: f32, life: f32) -> Result<(), Fault> {
    bolt_down_with_launch(inv, slot, generation, x, floor, high, life, None)
}

fn bolt_down_with_launch(inv: &mut Invocation<'_>, slot: u32, generation: u32, x: f32, floor: f32, high: f32, life: f32,
    launch_dir: Option<ambition_combat_port::LaunchDirection>) -> Result<(), Fault> {
    inv.submit::<HeldRayPort>(HeldRay {
        slot,
        generation,
        from: Spot::World([x, floor - high]),
        toward: [0.0, 1.0],
        reach: high + 8.0,
        width: BOLT_WIDTH,
        damage: BOLT_DAMAGE,
        knockback: BOLT_KNOCKBACK,
        launch_dir,
        lifetime_s: life,
        look: "true_strike".into(),
        damage_types: Vec::new(),
        jump: None,
    })?;
    burst(inv, Vec2::new(x, floor - 4.0), 14, 300.0, SPARK, "spark")
}

/// A mark on the floor where its lightning will strike: sparks, and an arc
/// that does not hurt from over it.
fn mark(inv: &mut Invocation<'_>, x: f32, floor: f32, k: u32, ticks: u32) -> Result<(), Fault> {
    if ticks % 3 == k % 3 {
        let across = ((ticks / 3 + k * 5) % 5) as f32 / 4.0 * 2.0 - 1.0;
        cue(inv, cues::ELECTRIC_ARC, Vec2::new(x + across * BOLT_WIDTH * 0.5, floor - 3.0), 0.24)?;
    }
    Ok(())
}

/// The column its lightning will strike down (`crate::danger`).
fn bolt_ahead(inv: &mut Invocation<'_>, slot: u32, x: f32, floor: f32, high: f32, told: f32) -> Result<(), Fault> {
    danger::area(inv, slot, danger::column(x, BOLT_WIDTH, floor - high, floor), told)
}

/// Where the howl's two bolts strike, for a head at `x`.
fn howl_bolts(x: f32, height: f32, hall: Hall) -> [(u32, f32); 2] {
    let out = height * HOWL_RADIUS + 60.0;
    [(SLOT_STORM[0], x - out), (SLOT_STORM[2], x + out)].map(|(slot, x)| (slot, within(x, hall.left + 40.0, hall.right - 40.0)))
}

/// A dive's end at `x`: its teeth in the floor.
fn dive_end(h: Head, x: f32, floor: f32) -> Vec2 {
    let (centre, half) = h.jaws_down();
    Vec2::new(x, floor - centre.y - half.y + h.len(SINK_PX))
}

/// The floor a shock still has to roll, from `x` to the wall at `end`.
fn shock_path(inv: &mut Invocation<'_>, side: u32, floor: f32, x: f32, end: f32, told: f32) -> Result<(), Fault> {
    danger::lane(inv, MARK_LANES + side, x, end, floor, SHOCK_HALF.y * 2.0, told)
}

/// What its live move is about to hit (`crate::danger`), from its tell until
/// it has hit. `bite_to` is where a bite goes, struck now: until the strike it
/// follows you.
#[allow(clippy::too_many_arguments)]
fn warn(inv: &mut Invocation<'_>, c: &Conductor, h: Head, height: f32, hall: Hall, part: Part, pos: Vec2, side: f32, bite_to: Vec2) -> Result<(), Fault> {
    let Part { mv, striking, t, dur } = part;
    let told = if striking { 1.0 } else { t / dur };
    let from = if striking { Vec2::new(c.from_x, c.from_y) } else { pos };
    let to = Vec2::new(c.to_x, c.to_y);
    // Nothing it does reaches under the floor.
    let (lo, hi) = (Vec2::new(hall.left, f32::MIN), Vec2::new(hall.right, hall.floor));
    match mv {
        Move::Bite => {
            let to = if striking { to } else { bite_to };
            let side = if to.x < from.x { -1.0 } else { 1.0 };
            let (centre, half) = h.jaws();
            let off = Vec2::new(centre.x * side, centre.y);
            danger::beam(inv, MARK_WAY, from + off, to + off, half.y * 2.0, told)?;
            danger::area(inv, MARK_MOVE, danger::within((to + off, half), lo, hi), told)?;
        }
        Move::Dive => {
            // Its drop, from over you, and the shocks it sends along the floor.
            let over = if striking { from } else { to };
            let end = dive_end(h, over.x, hall.floor);
            let (centre, half) = h.jaws_down();
            let off = Vec2::new(centre.x * side, centre.y);
            danger::beam(inv, MARK_WAY, over + off, end + off, half.x * 2.0, told)?;
            danger::area(inv, MARK_MOVE, danger::within((end + off, half), lo, hi), told)?;
            for (side, wall) in [(0, hall.left), (1, hall.right)] {
                shock_path(inv, side, hall.floor, over.x, wall, told)?;
            }
        }
        Move::Storm if !striking || t < BOLT_S => {
            for (k, x) in c.marks.iter().enumerate() {
                bolt_ahead(inv, SLOT_STORM[k.min(2)], *x, c.marks_floor, STORM_HIGH, told)?;
            }
        }
        Move::Howl if !striking || t < 0.3 => {
            danger::ring(inv, MARK_HOWL, pos, height * HOWL_RADIUS, told)?;
            if c.frenzied {
                for (slot, x) in howl_bolts(pos.x, height, hall) {
                    bolt_ahead(inv, slot, x, hall.floor, STORM_HIGH, told)?;
                }
            }
        }
        Move::Leash => {
            // The floor its tip sweeps, and the tip: it starts behind it.
            let half = LEASH_TIP_HALF * c.scale;
            let y = hall.floor - LEASH_TIP_HALF.y;
            let along = |u: f32| Vec2::new(pos.x + side * LEASH_REACH * height * (2.0 * u - 1.0), y);
            let u = if striking { ease(t / dur) } else { 0.0 };
            danger::lane(inv, MARK_WAY, along(u).x, along(1.0).x, hall.floor, half.y * 2.0, told)?;
            danger::area(inv, MARK_MOVE, danger::within((along(u), half), lo, hi), told)?;
        }
        _ => {}
    }
    Ok(())
}

/// A strike that shows and does not hurt: from `from` to `to`.
fn arc(inv: &mut Invocation<'_>, key: &str, from: Vec2, to: Vec2, hold: f32) -> Result<(), Fault> {
    inv.submit::<LightningPort>(Lightning {
        key: key.into(),
        from: Spot::World(from.into()),
        to: Spot::World(to.into()),
        look: "spark_gap".into(),
        glow: None,
        hold_s: hold,
    })
}

impl Conductor {
    /// End the tick: say whether stone holds it, and keep its state. Warded
    /// or running you down it is a spirit, and the room's solids do not hold
    /// it (`ambition.boss.intangible`); fighting or fallen, they do.
    fn done(self, inv: &mut Invocation<'_>) -> Result<(), Fault> {
        let on = self.dead_for.is_none() && (self.warded || self.run.is_some());
        inv.submit::<BossIntangiblePort>(BossIntangible { on })?;
        self.store(inv)
    }
}

/// Build it at `scale` times its build (`ambition.boss.scale`), when that
/// changes.
fn set_scale(c: &mut Conductor, inv: &mut Invocation<'_>, scale: f32) -> Result<(), Fault> {
    if (c.scale - scale).abs() > 1e-4 {
        c.scale = scale;
        inv.submit::<BossScalePort>(BossScale { scale })?;
    }
    Ok(())
}

/// A row drawn over its own: its name, seconds in, looping.
type Layer = (&'static str, f32, bool);

/// What it wears over its row, each on a clock of its own: its flame and
/// lightning, and its ward's spirits over them.
#[derive(Clone, Copy, Default)]
struct Worn {
    flame: Option<Layer>,
    spirits: Option<Layer>,
}

/// Put it at `pos`, facing `side`, drawn with `row`, and `worn` over it.
#[allow(clippy::too_many_arguments)]
fn held_at(
    inv: &mut Invocation<'_>,
    at: Vec2,
    pos: Vec2,
    side: f32,
    row: (&'static str, f32, bool),
    worn: Worn,
    dt: f32,
) -> Result<(), Fault> {
    inv.submit::<ConductedPosePort>(ConductedPose {
        pose: Some(Pose { position: pos.into(), velocity: ((pos - at) / dt.max(1e-4)).into() }),
        side: Some(side),
    })?;
    inv.submit::<DrawnRowPort>(DrawnRow { names: drawn_names(row.0), ..DrawnRow::body(row.0, row.1, row.2) })?;
    for (slot, layer) in [(0, worn.flame), (1, worn.spirits)] {
        let (names, elapsed, looping) = layer.map_or((Vec::new(), 0.0, false), |(name, t, looping)| (drawn_names(name), t, looping));
        inv.submit::<DrawnRowPort>(DrawnRow { on: ambition_boss_special_port::DrawnPart::Layer(slot), names, elapsed, looping })?;
    }
    Ok(())
}

/// Its finish (Jon, 2026-11-11: "'Killing' him or bringing him to 1 health
/// after this should trigger a cutscene. IW should burst into his invincible
/// state again with full blue AND green SSJ2 lightning and then [Morinu]
/// should come and cast a bigger talisman spell, tell the player he is weak
/// and strike now, and then the next strike cinematically kills the boss").
/// Held at one health from her first spell, it bursts into its fire with its
/// lightning (`ssj2_full`) for `FINISH_CALL_S`, then calls her back; her
/// great seal lands `morinu::GREAT_SEAL_AT_S` later, it shakes free of its
/// fire (`dispel`), and falls guttered: the next blow kills it.
const FINISH_CALL_S: f32 = 1.4;
const FINISH_SEAL_S: f32 = FINISH_CALL_S + crate::morinu::GREAT_SEAL_AT_S;
/// It rises a little as it bursts.
const FINISH_RISE: f32 = 40.0;
/// Its lightning, both his colours and the spirit's green.
const FINISH_LAYER: &str = "ssj2_full";
const GREEN: [f32; 4] = [0.45, 1.0, 0.55, 1.0];
/// In the chase its ward burns with green lightning through it (Jon,
/// 2026-11-11): the flame and its bolts under the spirits' ring.
const CHASE_FLAME: &str = "ssj2_green";
/// The finishing blow burns it in hellfire and it evaporates into the ether
/// (`hellfire_death`, 28 x 70 ms, its last frame empty): nothing is left to
/// fall.
const HELLFIRE_ROW: &str = "hellfire_death";
const HELLFIRE_S: f32 = 28.0 * 0.07;
/// Her great seal's ring of talismans (`morinu_great_seal`): it closes round
/// the head as her seal strikes, holds while it lies guttered, and bursts and
/// burns with the killing blow. The ring is `SEAL_RING` of the effect's
/// square across, drawn a little wider than the head.
/// The wrap's last frame is empty: the hold starts on the frame before it.
const SEAL_WRAP: (&str, f32) = ("great_seal_wrap", 13.0 * 0.045);
const SEAL_HOLD: (&str, f32) = ("great_seal_hold", 12.0 * 0.07);
const SEAL_BREAK: &str = "great_seal_break";
const SEAL_RING: f32 = 0.8;
const SEAL_ROOM: f32 = 1.15;
/// The world size of an effect's square at scale 1 (`ambition_render::fx`).
const FX_WORLD: f32 = 56.0;
const HELLFIRE: [f32; 4] = [1.0, 0.25, 0.08, 1.0];
const EMBER: [f32; 4] = [1.0, 0.62, 0.2, 1.0];

/// Her seal's ring round the head at `at`, a little wider than its box.
fn seal_ring(inv: &mut Invocation<'_>, fx: &str, at: Vec2, half: Vec2) -> Result<(), Fault> {
    let scale = 2.0 * half.max_element() * SEAL_ROOM / (FX_WORLD * SEAL_RING);
    inv.submit::<EffectPort>(Effect { at: Place::World(at.into()), fx: fx.into(), scale, angle: 0.0 })
}

/// Where she comes for its finish, across: clear of the head at `it` (`half`
/// of it across) and of `you`, on your side of it, or on the other side where
/// `walls` leave no room on yours.
fn sealer_x(it: f32, half: f32, you: f32, walls: (f32, f32)) -> f32 {
    let yours = if you < it { -1.0 } else { 1.0 };
    let place = |side: f32| {
        let off_it = it + side * (half + SEALER_OFF_IT);
        // Where you are too near that, she is on the far side of you.
        if (off_it - you).abs() < SEALER_OFF_YOU { you + side * SEALER_OFF_YOU } else { off_it }
    };
    [place(yours), place(-yours)]
        .into_iter()
        .find(|x| (walls.0..=walls.1).contains(x))
        .unwrap_or_else(|| within(place(yours), walls.0, walls.1))
}

/// Her ring holds round it, drawn again each time its loop comes round,
/// once the ring has closed (`sealed` seconds ago, `dt` this tick).
fn hold_seal(inv: &mut Invocation<'_>, sealed: f32, dt: f32, at: Vec2, half: Vec2) -> Result<(), Fault> {
    let lap = |s: f32| ((s - SEAL_WRAP.1) / SEAL_HOLD.1).floor();
    if sealed >= SEAL_WRAP.1 && (sealed - dt < SEAL_WRAP.1 || lap(sealed) > lap(sealed - dt)) {
        seal_ring(inv, SEAL_HOLD.0, at, half)?;
    }
    Ok(())
}

/// A row, then the row a sheet without it draws instead: its finish's rows
/// are drawn as its older ones where they are not published.
fn drawn_names(name: &str) -> Vec<String> {
    let instead = match name {
        HELLFIRE_ROW => Some("death"),
        FINISH_LAYER => Some("ward_ring"),
        _ => None,
    };
    std::iter::once(name).chain(instead).map(str::to_string).collect()
}

/// How long its spirits take to go round once (`wolfenstein_inugami`'s
/// `SPIRIT_TURN_S`), and the beat of the ring: its four spirits are where
/// they were each quarter turn.
const RING_TURN_S: f32 = 1.12;
const RING_BEAT_S: f32 = RING_TURN_S / 4.0;

/// Its ward's spirits, a layer over its row on the ward's own clock: they
/// catch while it kindles, circle while it burns, and are blown out when
/// Morinu's spell breaks it. Each ring row starts its spirits where the
/// last left them, so they circle on through every row the head is drawn
/// in (Jon, 2026-10-25: the ring "jumping where one warded row hands over
/// to the next").
fn ward_layer(c: &Conductor) -> Option<Layer> {
    let w = c.ward_t?;
    let at_dispel = crate::morinu::DISPEL_AT_S;
    if let Some(b) = c.binding.filter(|b| *b >= at_dispel) {
        // Its spirits were on a beat when she cast (she is called on one):
        // the row starts them there, and its own clock is past it by as much
        // as the ward's was.
        let past_beat = (w - b + at_dispel).rem_euclid(RING_BEAT_S);
        return Some(("ward_ring_dispel", past_beat + b - at_dispel, false));
    }
    match c.rearing {
        Some(t) if c.rear_crash && t < FLARE_S => Some(("ward_ring_kindle", w, false)),
        _ if c.warded => Some(("ward_ring", w, true)),
        _ => None,
    }
}

/// The flame it hunts in: while its ward burns and the run is on.
fn chase_flame(c: &Conductor) -> Option<Layer> {
    let ring = ward_layer(c)?.0;
    (ring == "ward_ring" && c.run.is_some()).then_some((CHASE_FLAME, c.ward_t?, true))
}

/// How long it takes to turn round (`turn`, 8 x 30 ms).
const TURN_S: f32 = 0.24;

/// The rows it turns round in: where it floats, hunts or draws up to a move.
/// Anywhere else (a strike, a crash, its spell) it faces the new way at once.
fn turns_in(row: &str) -> bool {
    matches!(row, "idle" | "drift" | "hunt" | "bite_tell" | "dive_tell" | "storm_tell" | "howl_tell" | "leash_tell")
}

/// `row`, or its turn round when it has just come to face the other way
/// (Jon, 2026-10-25: it flipped). `facing`: the side it is drawn facing
/// this tick.
fn turned(c: &mut Conductor, facing: f32, row: (&'static str, f32, bool), dt: f32) -> (&'static str, f32, bool) {
    if c.drawn_side != 0.0 && facing != c.drawn_side && turns_in(row.0) {
        c.turning = Some(0.0);
    }
    c.drawn_side = facing;
    match c.turning {
        Some(t) if t < TURN_S && turns_in(row.0) => {
            c.turning = Some(t + dt);
            ("turn", t, false)
        }
        _ => {
            c.turning = None;
            row
        }
    }
}

/// Frames `from..to` of a row across `u` (0-1) of a part.
fn span(name: &'static str, from: f32, to: f32, fd: f32, u: f32) -> (&'static str, f32, bool) {
    (name, (from + u.clamp(0.0, 0.999) * (to - from)) * fd, false)
}

/// The rise runs on `Conductor::intro`, from the tick its encounter woke
/// (the tick after its predecessor's death settled). It is as long as its
/// encounter's `intro_seconds`.
const INTRO_S: f32 = 9.9;
/// The rise itself (`rise`, 22 x 80 ms): it rises this far from his body.
const RISE_S: f32 = 22.0 * 0.08;
const RISE_UP: f32 = 160.0;
/// Over the part of the rise from the fire catching, it grows from the size
/// his head was drawn at to its own.
const GROW_FROM: f32 = 0.22;
const GROW_TO: f32 = 0.5;
/// The room in its red light, while it fights.
const SPIRIT_LIT: f32 = 0.72;
/// Its death (`death`, 26 x 90 ms): the spirit leaves at this part of it,
/// and the head falls to the floor between these parts.
const DEATH_S: f32 = 26.0 * 0.09;
const DEATH_LEAVES_U: f32 = 0.44;
const DEATH_FALL: (f32, f32) = (0.44, 0.66);

/// When its rise starts, from its wake: when his head tears off his body,
/// or at once for a head that follows no body.
fn rise_at(inu: &BossConduct) -> f32 {
    if inu.predecessor.is_some() {
        wolfenstein::HEAD_OFF_AT
    } else {
        0.0
    }
}

/// How lit the room is `t` into its rise (1 before it), and its name card.
pub fn rise_stage_at(t: f32, rise_at: f32) -> BossStage {
    let u = (t - rise_at) / RISE_S;
    let lit = 1.0 - (1.0 - SPIRIT_LIT) * ease(u);
    let flash = if u >= GROW_FROM { 0.5 * (-(t - rise_at - GROW_FROM * RISE_S) / 0.25).exp() } else { 0.0 };
    let card_in = rise_at + 0.82 * RISE_S;
    let card = if t < card_in { 0.0 } else if t < INTRO_S - 0.5 { ((t - card_in) / 0.35).min(1.0) } else { ((INTRO_S - t) / 0.5).clamp(0.0, 1.0) };
    BossStage { lit, flash: flash.max(0.0), card }
}

fn conduct(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let inu: BossConduct = inv.trigger::<BossConductPort>()?.clone();
    let h = Head::of_height(inu.size[1]);
    let dt = inv.dt();
    let mut c = Conductor::load(inv)?;
    if !c.hall_known {
        let Some(hall) = inu.hall else {
            return Ok(());
        };
        c.hall_known = true;
        c.hall_floor = hall.floor;
        c.hall_left = hall.left;
        c.hall_right = hall.right;
        c.scale = 1.0;
    }
    // It flies the whole room: the floor is the one under it now (the
    // gallery has steps and rubble), and its bounds across are the room's
    // walls, or the final hall's once the chase is over.
    //
    // Stone does not hold it, so its middle can be in a wall (the lintel over
    // the drain's alcove, at the end of the final hall), and the floor found
    // from there is the top of that stone: the roof of the castle, where it
    // went and could not come back from. A floor over its middle is not under
    // it: it keeps the last one it had.
    let under = inu.hall.map(|hall| hall.floor).filter(|floor| *floor > inu.position[1]);
    let floor = under.unwrap_or(c.hall_floor);
    c.hall_floor = floor;
    let room_w = inu.room.map_or(c.hall_right + WALL, |room| room[0]);
    let at = Vec2::from(inu.position);
    let mut side = inu.side;
    let built = Head::of_height(inu.size[1] / c.scale.max(0.1));
    // Where it rises from: his head, at his head's size, followed until it
    // tears off; or where it was placed, at its own size.
    let before_rise = !c.woke && c.intro.is_none_or(|t| t < rise_at(&inu));
    if before_rise || !c.rise_known {
        c.rise_known = true;
        let (from, head_px) = inu.predecessor.as_ref().map_or((at, built.k), dead_head_of);
        c.rise_x = from.x;
        c.rise_y = from.y;
        c.rise_scale = (head_px / built.k).clamp(0.2, 1.0);
        if let Some(p) = &inu.predecessor {
            side = p.side;
        }
    }
    let rise_from = Vec2::new(c.rise_x, c.rise_y);
    // The final hall: the end of its room farthest from where it rose.
    let toward_final = if c.rise_x < room_w * 0.5 { 1.0 } else { -1.0 };
    let (final_lo, final_hi) = if toward_final > 0.0 { (room_w - FINAL_W, room_w - WALL) } else { (WALL, FINAL_W) };
    let in_final_hall = |x: f32| x >= final_lo && x <= final_hi;
    // The run crosses the room; then the hall holds it. ⛔ Not "it is
    // frenzied and not running": it is frenzied from the first tick of its
    // transition, before its run, and the hall's bounds put it 7000 px down
    // the castle on that tick (Jon, 2026-10-22: "The head still teleports to
    // the other side").
    let in_final = c.arrived;
    let (lo, hi) = if in_final { (final_lo, final_hi) } else { (WALL, room_w - WALL) };
    let hall = Hall { floor, left: lo, right: hi };
    let half = Vec2::new(inu.size[0], inu.size[1]) * 0.5;
    // Chasing you it flies the whole room, up the tower too; in the final
    // hall it keeps under the hall's sky.
    let top = if in_final { (hall.floor - CEILING).max(48.0) } else { 48.0 } + half.y;
    let ground = hall.floor - h.lying_low();
    c.clock += dt;
    c.ticks = c.ticks.wrapping_add(1);
    let target = inu.target_body.as_ref().map(|body| body.position).or(inu.target).map_or(Vec2::new((hall.left + hall.right) * 0.5, hall.floor - 24.0), Vec2::from);
    let clamp = |p: Vec2| {
        Vec2::new(
            within(p.x, hall.left + half.x + 8.0, hall.right - half.x - 8.0),
            within(p.y, top, hall.floor - half.y - 8.0),
        )
    };
    // A bite from `at`: straight at where you are now, a little past you, and
    // the side it faces.
    let bite_to = |at: Vec2, side: f32| {
        let aim = (target - at).normalize_or(Vec2::X * side);
        let reach = ((target - at).length() + 120.0).min(BITE_REACH);
        (clamp(at + aim * reach), if aim.x < 0.0 { -1.0 } else { 1.0 })
    };
    let room_bottom = inu.room.map_or(hall.floor, |room| room[1]);
    // On the run it is a spirit that stone does not hold: only its middle
    // keeps in the room, so a head swollen to fill the passage still reaches
    // a runner at the room's end or on its floor.
    let spirit = |p: Vec2| Vec2::new(within(p.x, WALL, room_w - WALL), within(p.y, 48.0, room_bottom - 8.0));
    let face = |x: f32| if target.x < x { -1.0 } else { 1.0 };
    // The arena's wall on its way out, as it is measured under it now (the
    // gate stands in it until the second phase): the one farther from where
    // it rose. It crashes into it, its face against the wall.
    let walls = inu.hall.map_or((hall.left, hall.right), |w| (w.left, w.right));
    let crash_dir = if walls.1 - c.rise_x > c.rise_x - walls.0 { 1.0 } else { -1.0 };
    let crash_wall = if crash_dir > 0.0 { walls.1 } else { walls.0 };
    let crash_at = |at: Vec2| Vec2::new(crash_wall - crash_dir * half.x, at.y);
    // Your feet, under the box it tracks.
    let feet = inu.target_body.as_ref().map_or(target.y + 24.0, |b| b.position[1] + b.size[1] * 0.5);
    // ── Dead: the fire goes out of it, the spirit leaves, his head drops ──
    if !inu.alive {
        let lived = c.lived;
        let t = c.dead_for.map_or(if lived { 0.0 } else { DEATH_S }, |t| t + dt);
        let was = t - dt;
        let crossed = |u: f32| t >= u * DEATH_S && was < u * DEATH_S;
        // When the spirit leaves it, it is his head again, at his head's size.
        let left = ((t / DEATH_S - DEATH_LEAVES_U) / 0.1).clamp(0.0, 1.0);
        if c.dead_for.is_none() {
            c.dying_scale = c.scale;
        }
        let giant = if lived { c.dying_scale } else { c.rise_scale };
        let shrunk = giant + (c.rise_scale - giant) * ease(left);
        set_scale(&mut c, inv, shrunk)?;
        if c.dead_for.is_none() && lived {
            play(inv, howl_cue(c.scale), at)?;
            burst(inv, at, 30, 300.0, FIRE, "spark")?;
            if c.exposed {
                // The blow bursts her ring: its talismans burn up.
                seal_ring(inv, SEAL_BREAK, at, half)?;
            }
        }
        // Killed by the blow her great seal left it open to, it burns in
        // hellfire and evaporates, her talismans burning on it.
        let hellfire = lived && c.exposed;
        if hellfire && t < HELLFIRE_S && c.ticks % 3 == 0 {
            burst(inv, at + Vec2::new(0.0, half.y * 0.4), 6, 260.0, HELLFIRE, "spark")?;
            burst(inv, at - Vec2::new(0.0, half.y * 0.3), 4, 180.0, EMBER, "streak")?;
        }
        if crossed(DEATH_LEAVES_U) {
            play(inv, SFX_GUTTER, at)?;
            burst(inv, at, 40, 340.0, if hellfire { HELLFIRE } else { FIRE_CORE }, "spark")?;
            shake(inv, SHAKE_TEAR)?;
            // Her talismans have done their work: they come off with the spirit
            // (burnt, after a finish).
            inv.submit::<WearPort>(Wear { who: Wearer::Boss, gear: SEALED.into(), on: false })?;
            burst(inv, at, 16, 260.0, if hellfire { EMBER } else { PAPER }, "streak")?;
        }
        if crossed(DEATH_FALL.1) && !hellfire {
            let chin = Vec2::new(at.x, hall.floor - 4.0);
            play(inv, SFX_SLAM, chin)?;
            cue(inv, cues::HEAVY_LANDING, chin, 0.55)?;
        }
        // A head built dead lies by his body; one that died falls where it was.
        if c.dead_for.is_none() {
            c.from_y = at.y;
        }
        let x = if lived { at.x } else { within(rise_from.x + side * h.len(30.0), hall.left + half.x, hall.right - half.x) };
        let from_y = if lived { c.from_y } else { ground };
        let u = ((t / DEATH_S - DEATH_FALL.0) / (DEATH_FALL.1 - DEATH_FALL.0)).clamp(0.0, 1.0);
        // Landed, it lies where its body came to rest. Held on the floor's line
        // it shook: each tick the floor put it back up 4 px and the pose put it
        // down again (Jon, 2026-10-21: "The head also shakes violently after
        // you do kill it").
        let y = if hellfire {
            // It burns where it was struck.
            c.from_y
        } else if t / DEATH_S < DEATH_FALL.0 {
            if lived { at.y } else { ground }
        } else if u >= 1.0 && t - dt >= DEATH_FALL.1 * DEATH_S {
            at.y
        } else {
            from_y + (ground - from_y) * u * u
        };
        let lit = SPIRIT_LIT + (1.0 - SPIRIT_LIT) * ease((t - DEATH_LEAVES_U * DEATH_S) / 2.0);
        inv.submit::<BossStagePort>(BossStage { lit: if lived { lit } else { 1.0 }, flash: 0.0, card: 0.0 })?;
        c.dead_for = Some(t);
        c.warded = false;
        c.ward_t = None;
        let row = if hellfire { HELLFIRE_ROW } else { "death" };
        held_at(inv, at, Vec2::new(x, y), side, (row, t, false), Worn::default(), dt)?;
        return c.done(inv);
    }
    c.lived = true;

    // ── Asleep in his body, then the rise ──
    if !c.woke {
        if inu.awake {
            c.intro = Some(c.intro.map_or(0.0, |t| t + dt));
        }
        // A try after a death in the hunt opens in the transition: it is up
        // already, whole, and kindles.
        if inu.between_phases || c.intro.is_some_and(|t| t >= INTRO_S) || inu.telegraph.is_some() || inu.active.is_some() {
            c.woke = true;
            set_scale(&mut c, inv, 1.0)?;
            inv.submit::<BossStagePort>(BossStage { lit: SPIRIT_LIT, flash: 0.0, card: 0.0 })?;
        } else {
            rise(inv, &mut c, &inu, rise_from, side, dt)?;
            return c.done(inv);
        }
    }

    // ── Which part of which move is live ──
    // While it runs you to the hall, howls over it and waits there warded
    // for Morinu, and while her spell holds it, its pattern waits. (Its
    // pattern let in between them started a pounce that her spell cut off,
    // and the pounce's window put it 196 px down in one tick: measured
    // 2026-10-24.)
    let live = match (inu.active.as_ref(), inu.telegraph.as_ref()) {
        _ if c.run.is_some() || c.rearing.is_some() || c.appear.is_some() || c.binding.is_some() || (c.arrived && c.warded) => None,
        (Some(active), _) if Move::from_key(&active.key).is_some() => Move::from_key(&active.key).map(|mv| (mv, true, active.remaining)),
        (_, Some(tell)) => Move::from_key(&tell.key).map(|mv| (mv, false, tell.remaining)),
        _ => None,
    };
    let prev = c.part();
    let fresh = match (prev, live) {
        (Some(prev), Some((mv, striking, remaining))) => prev.mv != mv || prev.striking != striking || remaining > c.last_remaining + 1e-3,
        (None, Some(_)) => true,
        _ => false,
    };
    let part = match live {
        Some((mv, striking, remaining)) => {
            if fresh {
                c.woke = true;
                c.fired = false;
                c.from_x = at.x;
                c.from_y = at.y;
                if !striking {
                    // A tell ends every window, and kindles a spent fire.
                    c.miss = None;
                    c.buried = None;
                    if c.guttered.take().is_some() {
                        c.rekindle = Some(0.0);
                        play(inv, SFX_CATCH, at)?;
                        burst(inv, at, 24, 280.0, FIRE, "spark")?;
                    }
                    c.slack = None;
                    side = face(at.x);
                    if mv == Move::Dive {
                        // Over you, near the top of the room.
                        let over = clamp(Vec2::new(target.x, (target.y - DIVE_HIGH).max(top)));
                        c.to_x = over.x;
                        c.to_y = over.y;
                    }
                    if mv == Move::Storm {
                        // One mark under you, one each side.
                        let x = within(target.x, hall.left + 40.0, hall.right - 40.0);
                        c.marks = [x - MARK_SPREAD, x, x + MARK_SPREAD]
                            .into_iter()
                            .map(|m| within(m, hall.left + 40.0, hall.right - 40.0))
                            .collect();
                        c.marks_floor = hall.floor;
                    }
                    // Its tell's own sound is its pattern's (`telegraph.cue`).
                } else {
                    match mv {
                        Move::Bite => {
                            let (to, bite_side) = bite_to(at, side);
                            c.to_x = to.x;
                            c.to_y = to.y;
                            side = bite_side;
                        }
                        Move::Dive => {
                            c.to_x = at.x;
                            c.to_y = dive_end(h, at.x, hall.floor).y;
                        }
                        Move::Storm => {
                            c.bolt_generation = c.bolt_generation.wrapping_add(1);
                        }
                        Move::Leash => {
                            // A new whip: its tip is a new held box.
                            c.box_generation = c.box_generation.wrapping_add(1);
                        }
                        Move::Gutter => {
                            c.to_x = at.x;
                            c.to_y = ground;
                        }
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
                Move::Bite => c.miss = Some(0.0),
                Move::Dive => c.buried = Some(0.0),
                Move::Gutter => c.guttered = Some(0.0),
                Move::Leash => {
                    c.slack = Some(0.0);
                    play(inv, SFX_PANT, at)?;
                }
                _ => {}
            }
        }
    }
    c.set_part(part);
    c.last_remaining = live.map_or(0.0, |(_, _, remaining)| remaining);

    // ── Between phases: it howls; the first time its ward kindles ──
    // Its crash is its own and outlasts the encounter's beat: the beat can be
    // over before it reaches the wall (measured 2026-11-19 by
    // `examples/inugami_e2e.rs`: the run began in the arena's middle, the wall
    // never struck).
    let route = chase::Route::new(&inu.route, at, Vec2::new((final_lo + final_hi) * 0.5, at.y));
    let crash_pending = c.rear_crash && c.rearing.is_some() && !c.crashed;
    if inu.between_phases || crash_pending {
        if c.rearing.is_none() {
            side = face(at.x);
            c.miss = None;
            c.buried = None;
            c.guttered = None;
            c.slack = None;
            // The first transition crashes out of the arena; a later one
            // only rears where it is.
            c.rear_crash = !c.frenzied;
            c.frenzied = true;
            play(inv, howl_cue(c.scale), at)?;
            burst(inv, at, 40, 360.0, FIRE, "spark")?;
            shake(inv, SHAKE_HOWL)?;
            inv.submit::<BossStagePort>(BossStage { lit: SPIRIT_LIT, flash: 0.4, card: 0.0 })?;
            if c.rear_crash {
                // Its ward kindles round it: the blue fire that makes you run.
                c.warded = true;
                c.ward_t = Some(0.0);
                inv.submit::<BossGuardPort>(BossGuard { guarded: true })?;
                play(inv, SFX_CATCH, at)?;
            }
        }
        let t = c.rearing.map_or(0.0, |t| t + dt);
        // The flash of its howl dies away (a stage's flash holds until it is
        // set again: held, it washed the picture white for the whole
        // transition).
        inv.submit::<BossStagePort>(BossStage { lit: SPIRIT_LIT, flash: flash_after(t, 0.4), card: 0.0 })?;
        if c.rear_crash && c.ticks % 4 == 0 && t < FLARE_S {
            burst(inv, at, 4, 220.0, WARD_FIRE, "spark")?;
        }
        if t >= FLARE_S && t - dt < FLARE_S {
            burst(inv, at, 30, 320.0, FIRE_CORE, "spark")?;
        }
        // It meets the arena's wall: stone and fire, and a slam.
        if c.rear_crash && t >= FLARE_S && !c.crashed && (crash_at(at) - at).x.abs() < 2.0 {
            c.crashed = true;
            let face = Vec2::new(at.x + crash_dir * half.x, at.y);
            play(inv, SFX_SLAM, face)?;
            cue_toward(inv, cues::WALL_CRASH, face, 1.0, Vec2::new(-crash_dir, 0.0))?;
            burst(inv, face, 24, 300.0, WARD_FIRE, "spark")?;
            shake(inv, SHAKE_DIVE * 1.5)?;
        }
        c.rearing = Some(t);
    } else if c.rearing.take().is_some() {
        inv.submit::<BossStagePort>(BossStage { lit: SPIRIT_LIT, flash: 0.0, card: 0.0 })?;
        if c.rear_crash {
            // The wall is down (the second phase): it hunts you through the
            // gap, the way it crashed.
            c.run = Some(0.0);
            c.run_head = route.nearest(at, None);
            c.run_you = c.run_head;
            c.bitten = None;
            c.set_off = false;
        }
    }

    // ── The run: it hunts you to the final hall ──
    // It comes into the hall on its own wings, after you: if you are there
    // first, it is still hunting you there (Jon, 2026-10-22: "if you get to the
    // final arena before he does he just teleports there, that is no good").
    // Its middle, not its whole box: swollen to fill the passage, it is wider
    // than the hall's end it comes into.
    let head_home = in_final_hall(at.x);
    if let Some(t) = c.run {
        let t = t + dt;
        if head_home {
            // In the hall: it howls over it, and the fight goes on there.
            c.run = None;
            c.bitten = None;
            c.run_bolt = None;
            c.arrived = true;
            c.appear = Some(0.0);
            // Its jaws close on the way you came in by.
            play(inv, SFX_BITE, at)?;
            shake(inv, SHAKE_DIVE)?;
            play(inv, howl_cue(c.scale), at)?;
            burst(inv, at, 30, 320.0, WARD_FIRE, "spark")?;
        } else {
            c.run_you = route.nearest(target, Some(c.run_you));
            c.bitten = c.bitten.map(|b| b + dt).filter(|b| *b < chase::BITE_REST_S);
            c.set_off |= c.run_you - c.run_head - half.x > chase::HEAD_START;
            if c.set_off {
                c.run_head = chase::advance(&route, c.run_head, c.run_you, half.x, c.bitten, dt);
            }
            let forward = route.at(c.run_head).1;
            // It reaches you: its jaws close, and throw you on along your way.
            let across = forward.x.abs() > 0.7;
            let (offset, jaws) = if across {
                (Vec2::new(half.x, 0.0), Vec2::new(RUN_JAWS, half.y + JAWS_LOW))
            } else {
                (Vec2::new(0.0, half.y), Vec2::new(half.x, RUN_JAWS))
            };
            let gap = c.run_you - c.run_head - half.x;
            if c.set_off && c.bitten.is_none() && gap < chase::BITE_NEAR {
                c.bitten = Some(0.0);
                inv.submit::<RidingHitboxPort>(RidingHitbox {
                    offset: (offset * if across { forward.x.signum() } else { 1.0 }).into(),
                    half_extent: jaws.into(),
                    circle_radius: None,
                    damage: BITE_DAMAGE,
                    knockback: RidingKnockback::LaunchSpeed { base: 420.0, growth: None },
                    launch_dir: Some(ambition_combat_port::LaunchDirection::World(chase::escape_launch(forward).into())),
                    lifetime_s: RUN_SNAP_S,
                    name: "Inugami ghost fire".into(),
                    follows_owner: true,
                })?;
                play(inv, SFX_DART, at)?;
                play(inv, SFX_BITE, at)?;
                shake(inv, SHAKE_HOWL)?;
            }
            // What stands on its way breaks as it goes through: the box is at
            // its middle, behind its face, where no runner is.
            if c.set_off && c.ticks % SMASH_TICKS == 0 {
                let across = forward.x.abs() > 0.7;
                inv.submit::<RidingHitboxPort>(RidingHitbox {
                    offset: [0.0, 0.0],
                    half_extent: if across { [SMASH_HALF, half.y + SMASH_OVER] } else { [half.x, SMASH_HALF] },
                    circle_radius: None,
                    damage: BITE_DAMAGE,
                    knockback: RidingKnockback::FeelScale(1.0),
                    launch_dir: None,
                    lifetime_s: SMASH_TICKS as f32 * dt,
                    name: "Inugami through stone".into(),
                    follows_owner: true,
                })?;
            }
            // Lightning strikes the way ahead on the stretches that are its
            // lesson, and at your feet while you are still in the arena.
            let ahead_by = chase::lightning(route.length() - c.run_you);
            let every = if c.set_off { chase::LIGHTNING_BEAT_S } else { RUN_BEAT_S };
            let beat = (t / every).floor() != ((t - dt) / every).floor();
            let ahead = route.at(c.run_you + ahead_by.unwrap_or(0.0));
            if c.run_bolt.is_none() && beat && (ahead_by.is_some() || !c.set_off) {
                c.run_bolt = Some(0.0);
                c.run_bolt_x = if c.set_off { ahead.0.x } else { target.x };
                c.run_bolt_floor = feet;
                play(inv, SFX_ZAP, Vec2::new(c.run_bolt_x, feet))?;
            }
            if let Some(b) = c.run_bolt {
                let b = b + dt;
                if b < RUN_BOLT_TELL_S + BOLT_S {
                    bolt_ahead(inv, SLOT_RUN_BOLT, c.run_bolt_x, c.run_bolt_floor, RUN_BOLT_HIGH, b / RUN_BOLT_TELL_S)?;
                }
                if b < RUN_BOLT_TELL_S {
                    mark(inv, c.run_bolt_x, c.run_bolt_floor, 0, c.ticks)?;
                } else if b < RUN_BOLT_TELL_S + BOLT_S {
                    if b - dt < RUN_BOLT_TELL_S {
                        c.bolt_generation = c.bolt_generation.wrapping_add(1);
                        play(inv, SFX_STRIKE, Vec2::new(c.run_bolt_x, c.run_bolt_floor))?;
                        shake(inv, SHAKE_HOWL)?;
                    }
                    bolt_down_with_launch(inv, SLOT_RUN_BOLT, c.bolt_generation, c.run_bolt_x, c.run_bolt_floor, RUN_BOLT_HIGH, RUN_BOLT_TELL_S + BOLT_S - b,
                        Some(ambition_combat_port::LaunchDirection::World(chase::escape_launch(forward).into())))?;
                }
                c.run_bolt = if b >= RUN_BOLT_TELL_S + BOLT_S { None } else { Some(b) };
            }
            if c.ticks % 6 == 0 {
                burst(inv, at, 3, 200.0, WARD_FIRE, "spark")?;
            }
            c.run = Some(t);
        }
    }

    // ── Morinu comes to your aid in the final hall: her spell breaks its ward ──
    // Measured from its face: swollen to fill the passage it stalks you from
    // farther off, and you are as near it.
    let near = (at.x - target.x).abs() - half.x < ALLY_NEAR;
    // She is called on a beat of the ward's ring, so her spell breaks it with
    // its spirits where its `ward_ring_dispel` row starts them.
    let on_beat = c.ward_t.is_none_or(|w| (w + crate::morinu::DISPEL_AT_S).rem_euclid(RING_BEAT_S) < dt);
    if c.arrived && c.warded && !c.ally_called && c.appear.is_none() && in_final_hall(target.x) && near && on_beat {
        c.ally_called = true;
        c.binding = Some(0.0);
        let toward_it = if at.x < target.x { -1.0 } else { 1.0 };
        let x = within(target.x + toward_it * ALLY_BESIDE, hall.left + ALLY_WALL, hall.right - ALLY_WALL);
        let y = within(target.y - ALLY_OVER, top, hall.floor - 80.0);
        inv.submit::<BossSummonPort>(BossSummon {
            label: "morinu".into(),
            serial: Vec::new(),
            position: [x, y],
            half_size: crate::morinu::HALF_SIZE,
            character_id: crate::morinu::MORINU_ID.into(),
            health: Some(ALLY_HEALTH),
            keeps_contact_damage: false,
            side: SummonSide::Player,
            holds: vec![crate::morinu::VISIT.into()],
        })?;
    }
    if let Some(b) = c.binding {
        let b = b + dt;
        let at_dispel = crate::morinu::DISPEL_AT_S;
        if b >= at_dispel && b - dt < at_dispel {
            // The ward breaks: its blows land from here, and her talismans
            // stay on it to say so.
            c.warded = false;
            inv.submit::<BossGuardPort>(BossGuard { guarded: false })?;
            inv.submit::<WearPort>(Wear { who: Wearer::Boss, gear: SEALED.into(), on: true })?;
            play(inv, SFX_WARD_BREAK, at)?;
            play(inv, SFX_GUTTER, at)?;
            burst(inv, at, 60, 420.0, WARD_FIRE, "spark")?;
            burst(inv, at, 24, 300.0, FIRE_CORE, "streak")?;
            shake(inv, SHAKE_TEAR)?;
        }
        if b >= at_dispel {
            // The flash of its ward breaking, dying away.
            inv.submit::<BossStagePort>(BossStage { lit: SPIRIT_LIT, flash: flash_after(b - at_dispel, 0.5), card: 0.0 })?;
        }
        c.binding = if b >= at_dispel + DISPEL_S { None } else { Some(b) };
        if c.binding.is_none() {
            // Blown out: the ward is gone.
            c.ward_t = None;
        }
    }

    // ── Its finish: held at its last strength, it bursts; she seals it ──
    if c.ally_called && !c.warded && !c.exposed {
        // From her first spell no blow takes its last strength: that is its
        // finish's to take.
        inv.submit::<BossHealthFloorPort>(BossHealthFloor { floor: 1 })?;
        if c.finish.is_none() && inu.health <= 1 {
            c.finish = Some(0.0);
            c.part_move = 0;
            c.miss = None;
            c.buried = None;
            c.guttered = None;
            c.slack = None;
            c.from_x = at.x;
            c.from_y = at.y;
            inv.submit::<BossGuardPort>(BossGuard { guarded: true })?;
            play(inv, howl_cue(c.scale), at)?;
            play(inv, SFX_CATCH, at)?;
            burst(inv, at, 60, 420.0, WARD_FIRE, "spark")?;
            burst(inv, at, 40, 380.0, GREEN, "spark")?;
            shake(inv, SHAKE_TEAR)?;
        }
    }
    if let Some(f) = c.finish {
        let t = f + dt;
        let crossed = |s: f32| t >= s && f < s;
        c.finish = Some(t);
        let rise = ease((t / FINISH_CALL_S).min(1.0));
        let pos = clamp(Vec2::new(c.from_x, c.from_y - h.len(FINISH_RISE) * rise));
        // Its lightning crawls over it and leaps off it, blue and green.
        if c.ticks % 4 == 0 {
            let k = c.ticks as f32 * 0.37;
            let r = half.length() * 0.9;
            let a = Vec2::new(k.cos(), k.sin()) * r;
            arc(inv, "inugami_finish", pos + a, pos - a.perp() * 0.8, 0.1)?;
            burst(inv, pos, 4, 300.0, if c.ticks % 8 == 0 { GREEN } else { WARD_FIRE }, "spark")?;
        }
        if c.ticks % 20 == 0 {
            play(inv, SFX_ZAP, pos)?;
        }
        inv.submit::<BossStagePort>(BossStage { lit: SPIRIT_LIT, flash: flash_after(t, 0.6), card: 0.0 })?;
        if crossed(FINISH_CALL_S) {
            // She comes back, clear of you both, and casts her great seal.
            let x = sealer_x(pos.x, half.x, target.x, (hall.left + ALLY_WALL, hall.right - ALLY_WALL));
            let y = within(target.y - ALLY_OVER, top, hall.floor - 80.0);
            inv.submit::<BossSummonPort>(BossSummon {
                label: "morinu_great_seal".into(),
                serial: Vec::new(),
                position: [x, y],
                half_size: crate::morinu::HALF_SIZE,
                character_id: crate::morinu::MORINU_ID.into(),
                health: Some(ALLY_HEALTH),
                keeps_contact_damage: false,
                side: SummonSide::Player,
                holds: vec![crate::morinu::GREAT_SEAL.into()],
            })?;
        }
        if crossed(FINISH_SEAL_S) {
            // Her seal strikes: its fire goes out, its last strength is open.
            c.exposed = true;
            c.sealed = Some(0.0);
            seal_ring(inv, SEAL_WRAP.0, pos, half)?;
            inv.submit::<BossGuardPort>(BossGuard { guarded: false })?;
            inv.submit::<BossHealthFloorPort>(BossHealthFloor { floor: 0 })?;
            inv.submit::<WearPort>(Wear { who: Wearer::Boss, gear: SEALED.into(), on: true })?;
            play(inv, SFX_WARD_BREAK, pos)?;
            play(inv, SFX_GUTTER, pos)?;
            burst(inv, pos, 60, 420.0, PAPER, "streak")?;
            burst(inv, pos, 30, 300.0, GREEN, "spark")?;
            shake(inv, SHAKE_TEAR)?;
        }
        let (row, layer) = if t < FINISH_CALL_S {
            (("ward_kindle", t, false), Some((FINISH_LAYER, t, true)))
        } else if t < FINISH_SEAL_S {
            (("ward_bound", t - FINISH_CALL_S, true), Some((FINISH_LAYER, t, true)))
        } else {
            (span("dispel", 0.0, 12.0, 0.075, (t - FINISH_SEAL_S) / DISPEL_S), None)
        };
        if t >= FINISH_SEAL_S + DISPEL_S {
            // Its fire spent, it falls guttered: strike now.
            c.finish = None;
            c.guttered = Some(0.0);
            c.from_x = pos.x;
            c.from_y = pos.y;
        }
        if let Some(s) = c.sealed.as_mut().filter(|_| t > FINISH_SEAL_S) {
            *s += dt;
            hold_seal(inv, *s, dt, pos, half)?;
        }
        let row = turned(&mut c, side, row, dt);
        held_at(inv, at, pos, side, row, Worn { flame: layer, spirits: None }, dt)?;
        return c.done(inv);
    }

    if let Some(s) = c.sealed.as_mut() {
        *s += dt;
        // It is held under her ring while it lies guttered; once it kindles
        // and moves again only her talismans on it are left.
        if c.guttered.is_some() {
            let s = *s;
            hold_seal(inv, s, dt, at, half)?;
        }
    }
    for timer in [&mut c.miss, &mut c.buried, &mut c.guttered, &mut c.rekindle, &mut c.appear, &mut c.slack, &mut c.ward_t] {
        if let Some(t) = timer.as_mut() {
            *t += dt;
        }
    }
    if c.rekindle.is_some_and(|t| t >= REKINDLE_S) {
        c.rekindle = None;
    }
    if c.appear.is_some_and(|t| t >= ARRIVE_S) {
        // It has howled over the hall: it waits there for you, warded.
        c.appear = None;
        shake(inv, SHAKE_HOWL)?;
        burst(inv, at, 40, 360.0, WARD_FIRE, "spark")?;
    }
    if c.miss.is_some_and(|t| t >= MISS_S) {
        c.miss = None;
    }
    if c.buried.is_some_and(|t| t >= BURIED_S + PULL_S) {
        c.buried = None;
    }
    if c.slack.is_some_and(|t| t >= LEASH_SLACK_S) {
        c.slack = None;
    }

    // ── It swells as the fight goes on ──
    // Warded, it swells to fill the passage it hunts you down; her
    // talismans break the ward and it shrinks back to its fighting size.
    let fighting = if inu.enraged { SWELL_ENRAGED } else if c.frenzied { SWELL_FRENZIED } else { 1.0 };
    let built = inu.size[1] / c.scale.max(0.1);
    let swell = if c.warded { fighting.max(CHASE_HEIGHT / built.max(1.0)) } else { fighting };
    if c.scale < swell {
        let rate = if c.warded { CHASE_GROW_RATE } else { SWELL_RATE };
        let grown = (c.scale + rate * dt).min(swell);
        set_scale(&mut c, inv, grown)?;
    } else if c.scale > swell {
        let shrunk = (c.scale - CHASE_SHRINK_RATE * dt).max(swell);
        set_scale(&mut c, inv, shrunk)?;
    }

    // ── Where it goes ──
    let from = Vec2::new(c.from_x, c.from_y);
    let to = Vec2::new(c.to_x, c.to_y);
    let bob = 8.0 * (c.clock * 2.2).sin();
    let hover = |side: f32| {
        // It stalks you: at your height, a hunting distance to your side,
        // pacing. In the final hall, while you are not in it yet, it waits
        // over its middle.
        let waiting = in_final && (target.x < final_lo || target.x > final_hi);
        let pace = h.len(STALK_PACE) * (c.clock * std::f32::consts::TAU * STALK_PACE_HZ).sin();
        let goal = if waiting {
            Vec2::new((final_lo + final_hi) * 0.5, top + h.len(20.0) + bob)
        } else {
            Vec2::new(target.x - side * h.len(STALK_DX) + pace, feet - STALK_CLEAR - half.y + bob * 0.5)
        };
        let speed = if c.frenzied { HOVER_SPEED_FRENZIED } else { HOVER_SPEED };
        let goal = clamp(goal);
        let step = goal - at;
        let stride = speed * dt;
        let next = if step.length() > stride { at + step.normalize() * stride } else { goal };
        // Round what is in its way, as it steers.
        steer(at, next, goal, inu.reach)
    };
    // A position the run's lunge sets over its hunt.
    let pos = match part {
        Some(Part { mv: Move::Bite, striking: true, t, dur }) => from + (to - from) * ease_out(t / dur),
        Some(Part { mv: Move::Dive, striking: false, t, dur }) => from + (to - from) * ease(t / (dur * DIVE_RISE_U)),
        Some(Part { mv: Move::Dive, striking: true, t, dur }) => {
            let u = (t / dur).min(1.0);
            from + (to - from) * u * u
        }
        Some(Part { mv: Move::Gutter, striking: false, t, dur }) => {
            let u = t / dur;
            Vec2::new(at.x, from.y + (ground - from.y) * u * u)
        }
        Some(Part { mv: Move::Gutter, striking: true, .. }) => Vec2::new(at.x, ground),
        Some(Part { striking: true, .. }) => at,
        Some(_) => {
            side = face(at.x);
            hover(side)
        }
        None if c.buried.is_some() => {
            let t = c.buried.unwrap_or(0.0);
            Vec2::new(at.x, to.y - h.len(SINK_PX + 10.0) * ease((t - BURIED_S) / PULL_S))
        }
        None if c.guttered.is_some() => Vec2::new(at.x, ground),
        // Its leash slack, it pants where it is.
        None if c.slack.is_some() => at,
        None if c.miss.is_some() => {
            let t = c.miss.unwrap_or(0.0);
            let along = (to - from).normalize_or(Vec2::ZERO);
            // It tumbles on past you, slowing.
            at + along * (MISS_DRIFT / MISS_S) * (1.0 - t / MISS_S).max(0.0) * dt
        }
        None if c.rearing.is_some() => {
            // It flares where it is, then goes at the wall; off it, it draws
            // back up under the vault, so you can get under it to the gap. A
            // later transition only rears where it is.
            let (goal, speed) = if !c.rear_crash || c.rearing.is_some_and(|t| t < FLARE_S) {
                (at, 0.0)
            } else if !c.crashed {
                side = crash_dir;
                (crash_at(at), CRASH_SPEED)
            } else {
                side = crash_dir;
                (Vec2::new(crash_wall - crash_dir * (half.x + RECOIL), top + h.len(8.0)), RECOIL_SPEED)
            };
            let step = goal - at;
            let stride = speed * dt;
            if step.length() > stride { at + step.normalize() * stride } else { goal }
        }
        None if c.appear.is_some() || c.binding.is_some() => at,
        None if c.run.is_some() => {
            // It turns with the route, and keeps its side down the shaft.
            let (place, way) = route.at(c.run_head);
            if way.x.abs() > 0.2 {
                side = way.x.signum();
            }
            place
        }
        None => {
            side = face(at.x);
            hover(side)
        }
    };
    // It keeps over the floor under its middle, except on its route, which
    // goes down past that floor.
    let pos = if c.run.is_some() { spirit(pos) } else { clamp(pos).min(Vec2::new(f32::MAX, ground)) };
    // A new floor height must use the same flight limit as the route,
    // and so must its arrival: it comes into the hall swollen to fill the
    // passage, and the hall's box takes it in at a flight, not in one tick.
    let pos = if c.run.is_some() || c.appear.is_some() { at.move_towards(pos, chase::MAX_SPEED * dt) } else { pos };

    // ── The strike's own onsets ──
    if let Some(part @ Part { striking: true, .. }) = part {
        let onset = !c.fired;
        c.fired = true;
        match part.mv {
            Move::Bite if onset => {
                riding(inv, h.jaws(), side, None, BITE_DAMAGE, BITE_KNOCKBACK, part.dur, "inu_bite")?;
                play(inv, SFX_DART, pos)?;
                play(inv, SFX_BITE, pos + Vec2::new(side * h.len(20.0), 0.0))?;
            }
            Move::Dive if onset => {
                riding(inv, h.jaws_down(), side, None, DIVE_DAMAGE, DIVE_KNOCKBACK, part.dur + 0.1, "inu_dive")?;
                play(inv, SFX_DART, pos)?;
            }
            Move::Storm => {
                // Lightning strikes each of its marks from over the floor.
                if part.t < BOLT_S {
                    for (k, x) in c.marks.clone().into_iter().enumerate() {
                        bolt_down(inv, SLOT_STORM[k.min(2)], c.bolt_generation, x, c.marks_floor, STORM_HIGH, BOLT_S - part.t)?;
                    }
                }
                if onset {
                    play(inv, SFX_STRIKE, Vec2::new(target.x, c.marks_floor))?;
                    shake(inv, SHAKE_DIVE)?;
                }
            }
            Move::Leash => {
                // The chain from its neck down to the floor under it, and
                // along the floor to its tip, which sweeps from behind it to
                // in front of it. The tip hurts; the chain is fire.
                let u = (part.t / part.dur).clamp(0.0, 1.0);
                let reach = LEASH_REACH * inu.size[1];
                let tip_x = pos.x + side * reach * (2.0 * ease(u) - 1.0);
                let floor = hall.floor - LEASH_TIP_HALF.y;
                let neck = h.neck();
                let neck = pos + Vec2::new(neck.x * side, neck.y);
                let under = Vec2::new(pos.x, floor);
                let tip = Vec2::new(tip_x, floor);
                if onset {
                    play(inv, SFX_WHIP, pos)?;
                }
                if c.ticks % 2 == 0 {
                    for k in 0..=LEASH_LINKS {
                        let f = k as f32 / LEASH_LINKS as f32;
                        let link = if f < 0.4 { neck + (under - neck) * (f / 0.4) } else { under + (tip - under) * ((f - 0.4) / 0.6) };
                        burst(inv, link, 1, 40.0, FIRE, "spark")?;
                    }
                    burst(inv, tip, 3, 160.0, FIRE_CORE, "spark")?;
                }
                inv.submit::<HeldDamageBoxPort>(HeldDamageBox {
                    slot: SLOT_LEASH,
                    generation: c.box_generation,
                    center: tip.into(),
                    half_extent: (LEASH_TIP_HALF * c.scale).into(),
                    damage: LEASH_DAMAGE,
                    knockback: LEASH_KNOCKBACK,
                    lifetime_s: part.dur + 0.1,
                })?;
            }
            Move::Howl if onset => {
                let radius = inu.size[1] * HOWL_RADIUS;
                riding(inv, (Vec2::ZERO, Vec2::splat(radius)), side, Some(radius), HOWL_DAMAGE, HOWL_KNOCKBACK, 0.3, "inu_howl")?;
                play(inv, howl_cue(c.scale), pos)?;
                shake(inv, SHAKE_HOWL)?;
                burst(inv, pos, 30, 360.0, FIRE_CORE, "spark")?;
                // From the transition lightning answers the howl, a bolt each
                // side of it.
                if c.frenzied {
                    c.bolt_generation = c.bolt_generation.wrapping_add(1);
                    for (slot, x) in howl_bolts(pos.x, inu.size[1], hall) {
                        bolt_down(inv, slot, c.bolt_generation, x, hall.floor, STORM_HIGH, BOLT_S)?;
                    }
                    play(inv, SFX_STRIKE, pos)?;
                }
            }
            Move::Gutter if onset => {
                play(inv, SFX_SLAM, Vec2::new(pos.x, hall.floor - 4.0))?;
                cue(inv, cues::HEAVY_LANDING, Vec2::new(pos.x, hall.floor - 4.0), 0.5)?;
            }
            _ => {}
        }
    }
    // The dive lands: its teeth go into the floor, and a shock runs the
    // floor both ways.
    if c.buried.is_some_and(|t| t <= dt) {
        let jaws = Vec2::new(pos.x, hall.floor - 4.0);
        play(inv, SFX_SLAM, jaws)?;
        play(inv, SFX_SHOCK, jaws)?;
        shake(inv, SHAKE_DIVE)?;
        cue(inv, cues::HEAVY_LANDING, jaws, 0.85)?;
        burst(inv, jaws, 16, 260.0, FIRE, "spark")?;
        c.box_generation = c.box_generation.wrapping_add(1);
        c.shock_left = Some(pos.x);
        c.shock_right = Some(pos.x);
        c.shock_floor = hall.floor;
    }
    // The shocks roll the floor to its walls.
    for (slot, wave, dir) in [(SLOT_SHOCK[0], &mut c.shock_left, -1.0f32), (SLOT_SHOCK[1], &mut c.shock_right, 1.0)] {
        let Some(x) = wave.as_mut() else {
            continue;
        };
        *x += dir * SHOCK_SPEED * dt;
        if *x < hall.left + SHOCK_HALF.x || *x > hall.right - SHOCK_HALF.x {
            *wave = None;
            continue;
        }
        let x = *x;
        let (side, wall) = if dir < 0.0 { (0, hall.left) } else { (1, hall.right) };
        shock_path(inv, side, c.shock_floor, x, wall, 0.0)?;
        danger::area(inv, slot, (Vec2::new(x, c.shock_floor - SHOCK_HALF.y), SHOCK_HALF), 1.0)?;
        if c.ticks % 2 == 0 {
            cue(inv, cues::GROUND_WAVE, Vec2::new(x, c.shock_floor - 8.0), 0.9)?;
            burst(inv, Vec2::new(x, c.shock_floor - 8.0), 2, 160.0, FIRE, "spark")?;
        }
        inv.submit::<HeldDamageBoxPort>(HeldDamageBox {
            slot,
            generation: c.box_generation,
            center: [x, c.shock_floor - SHOCK_HALF.y],
            half_extent: SHOCK_HALF.into(),
            damage: SHOCK_DAMAGE,
            knockback: SHOCK_KNOCKBACK,
            lifetime_s: SHOCK_LIFETIME_S,
        })?;
    }

    if let Some(part) = part {
        warn(inv, &c, h, inu.size[1], hall, part, pos, side, bite_to(pos, side).0)?;
    }

    // Its storm's tell: the marks spark, and his lightning crawls over it.
    if let Some(Part { mv: Move::Storm, striking: false, .. }) = part {
        for (k, x) in c.marks.clone().into_iter().enumerate() {
            mark(inv, x, c.marks_floor, k as u32, c.ticks)?;
        }
        if c.ticks % 5 == 0 {
            let ear = |x: f32, y: f32| pos + Vec2::new(h.art(x, y).x * side, h.art(x, y).y);
            arc(inv, "storm_ears", ear(-10.0, -34.0), ear(12.0, -30.0), 0.1)?;
            play(inv, SFX_ZAP, pos)?;
        }
    }
    let row = drawn_row(&c, part);
    // The side it is drawn facing is the one it faces now: the side asked
    // for here is drawn from the next tick (filmed 2026-10-25: started on
    // the asking tick, the turn's first frame was drawn the old way round).
    let row = turned(&mut c, inu.side, row, dt);
    let worn = Worn { flame: chase_flame(&c), spirits: ward_layer(&c) };
    held_at(inv, at, pos, side, row, worn, dt)?;
    c.done(inv)
}

/// The rise: hidden in his body until his head tears off; then its fire
/// catches, it grows to its own size, rises, and howls under its name.
#[allow(clippy::too_many_arguments)]
fn rise(
    inv: &mut Invocation<'_>,
    c: &mut Conductor,
    inu: &BossConduct,
    from: Vec2,
    side: f32,
    dt: f32,
) -> Result<(), Fault> {
    let at = Vec2::from(inu.position);
    let Some(t) = c.intro else {
        // Asleep: it is still his head, on his body.
        set_scale(c, inv, c.rise_scale)?;
        return held_at(inv, at, from, side, ("unseen", 0.0, true), Worn::default(), dt);
    };
    let start = rise_at(inu);
    let was = t - dt;
    let crossed = |s: f32| t >= s && was < s;
    inv.submit::<BossStagePort>(rise_stage_at(t, start))?;
    let sting = if inu.predecessor.is_some() { wolfenstein::UNSEW_AT + FIRST_STITCH } else { 0.0 };
    if crossed(sting) {
        play(inv, SFX_STING, from)?;
    }
    if t < start {
        set_scale(c, inv, c.rise_scale)?;
        return held_at(inv, at, from, side, ("unseen", 0.0, true), Worn::default(), dt);
    }
    let u = (t - start) / RISE_S;
    let grow = ((u - GROW_FROM) / (GROW_TO - GROW_FROM)).clamp(0.0, 1.0);
    set_scale(c, inv, c.rise_scale + (1.0 - c.rise_scale) * ease(grow))?;
    if crossed(start) {
        burst(inv, from, 20, 220.0, FIRE, "spark")?;
    }
    if crossed(start + GROW_FROM * RISE_S) {
        // The fire catches in it.
        play(inv, SFX_CATCH, at)?;
        burst(inv, at, 40, 340.0, FIRE, "spark")?;
        shake(inv, SHAKE_TEAR)?;
    }
    if crossed(start + 0.82 * RISE_S) {
        play(inv, howl_cue(c.scale), at)?;
        burst(inv, at, 30, 360.0, FIRE_CORE, "spark")?;
        shake(inv, SHAKE_HOWL)?;
    }
    let pos = from - Vec2::new(0.0, RISE_UP * ease(u.min(1.0)));
    let row = if u < 1.0 { span("rise", 0.0, 22.0, 0.08, u) } else { ("idle", t, true) };
    held_at(inv, at, pos, side, row, Worn::default(), dt)
}

/// The row it is drawn with: each phase of a move has its own row; then its
/// windows; then its float.
fn drawn_row(c: &Conductor, part: Option<Part>) -> (&'static str, f32, bool) {
    let u = |p: Part| p.t / p.dur;
    let tell = |name, frames: f32, fd: f32, u: f32| span(name, 0.0, frames, fd, (u / 0.7).min(1.0));
    if let Some(t) = c.rekindle {
        return span("rekindle", 0.0, 6.0, 0.06, t / REKINDLE_S);
    }
    if let Some(t) = c.binding {
        // Her spell holds it, then its ward breaks.
        let at = crate::morinu::DISPEL_AT_S;
        return if t < at { ("ward_bound", t, true) } else { span("dispel", 0.0, 12.0, 0.075, (t - at) / DISPEL_S) };
    }
    if let Some(t) = c.rearing {
        // It howls as its ward kindles, then goes at the wall jaws first.
        return match (c.rear_crash, t < FLARE_S) {
            (true, true) => span("ward_kindle", 0.0, 12.0, 0.075, t / FLARE_S),
            (true, false) => ("crash", t - FLARE_S, true),
            (false, _) => ("howl", t, false),
        };
    }
    if let Some(t) = c.appear {
        // It howls over the hall it came into.
        return ("howl", t, false);
    }
    if let Some(b) = c.bitten.filter(|_| c.run.is_some()) {
        // Its jaws close at your back, and it shakes its head.
        return if b < RUN_SNAP_S {
            span("bite", 0.0, 8.0, 0.05, b / RUN_SNAP_S)
        } else {
            span("bite_miss", 0.0, 12.0, 0.07, (b - RUN_SNAP_S) / (chase::BITE_REST_S - RUN_SNAP_S))
        };
    }
    if let Some(t) = c.run {
        // It hunts: ears back, low, at a run.
        return ("hunt", t, true);
    }
    match part {
        Some(p @ Part { mv: Move::Bite, striking: false, .. }) => tell("bite_tell", 8.0, 0.07, u(p)),
        Some(p @ Part { mv: Move::Bite, .. }) => span("bite", 0.0, 8.0, 0.05, u(p)),
        Some(p @ Part { mv: Move::Dive, striking: false, .. }) => tell("dive_tell", 8.0, 0.08, u(p)),
        Some(Part { mv: Move::Dive, t, .. }) => ("dive", t, true),
        Some(p @ Part { mv: Move::Storm, striking: false, .. }) => tell("storm_tell", 10.0, 0.08, u(p)),
        Some(Part { mv: Move::Storm, t, .. }) => ("howl", t, false),
        Some(p @ Part { mv: Move::Leash, striking: false, .. }) => span("leash_tell", 0.0, 10.0, 0.08, u(p)),
        Some(p @ Part { mv: Move::Leash, .. }) => span("leash_whip", 0.0, 10.0, 0.06, u(p)),
        Some(p @ Part { mv: Move::Howl, striking: false, .. }) => tell("howl_tell", 6.0, 0.08, u(p)),
        Some(Part { mv: Move::Howl, t, .. }) => ("howl", t, false),
        Some(p @ Part { mv: Move::Gutter, striking: false, .. }) => span("gutter", 0.0, 10.0, 0.08, u(p)),
        Some(Part { mv: Move::Gutter, t, .. }) => ("guttered", t, true),
        None => {
            if let Some(t) = c.buried {
                if t < BURIED_S {
                    ("buried", t, true)
                } else {
                    span("pull_free", 0.0, 6.0, 0.07, (t - BURIED_S) / PULL_S)
                }
            } else if let Some(t) = c.guttered {
                ("guttered", t, true)
            } else if let Some(t) = c.slack {
                ("leash_slack", t, true)
            } else if let Some(t) = c.miss {
                span("bite_miss", 0.0, 12.0, 0.07, t / MISS_S)
            } else {
                ("idle", c.clock, true)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Round a wall, a ceiling and a floor, and out of the stone it is in.
    #[test]
    fn it_steers_round_what_is_in_its_way() {
        let at = Vec2::ZERO;
        let open = Some([512.0; 4]);
        assert_eq!(steer(at, Vec2::new(10.0, 0.0), Vec2::new(500.0, 0.0), open), Vec2::new(10.0, 0.0), "nothing in the way");

        // A wall 8 to the right (2 past its margin): it goes up over it, the
        // goal being level; down when its goal is below.
        let wall = Some([512.0, 8.0, 512.0, 512.0]);
        let over = steer(at, Vec2::new(10.0, 0.0), Vec2::new(500.0, 0.0), wall);
        assert_eq!(over.x, 2.0);
        assert!(over.y < -7.0, "over the wall: {over}");
        let under = steer(at, Vec2::new(10.0, 0.0), Vec2::new(500.0, 300.0), wall);
        assert!(under.y > 7.0, "under, toward the goal: {under}");
        // ...and down when the way up is shut too.
        let corner = steer(at, Vec2::new(10.0, 0.0), Vec2::new(500.0, -300.0), Some([512.0, 8.0, 0.0, 512.0]));
        assert!(corner.y > 7.0 && corner.x <= 2.0, "out of the corner the open way: {corner}");

        // A ceiling over it: along it toward the goal's side.
        let ceiling = steer(at, Vec2::new(0.0, -10.0), Vec2::new(-400.0, -500.0), Some([512.0, 512.0, 4.0, 512.0]));
        assert!(ceiling.x < -9.0 && ceiling.y == 0.0, "along the ceiling: {ceiling}");

        // In the stone already it goes on out as it wanted.
        assert_eq!(steer(at, Vec2::new(10.0, 3.0), Vec2::new(500.0, 0.0), Some([0.0; 4])), Vec2::new(10.0, 3.0));
        assert_eq!(steer(at, Vec2::new(10.0, 3.0), Vec2::new(500.0, 0.0), None), Vec2::new(10.0, 3.0));
    }

    fn overlaps((a, ah): (Vec2, Vec2), (b, bh): (Vec2, Vec2)) -> bool {
        ((a - b).abs() - (ah + bh)).cmple(Vec2::ZERO).all()
    }

    /// Its jaws are in front of it and its dive's jaws under it.
    #[test]
    fn its_jaws_are_where_its_art_draws_them() {
        let h = Head::of_height(212.0);
        let (jaws, _) = h.jaws();
        assert!(jaws.x > 0.0, "the bite is ahead of it: {jaws:?}");
        let (down, half) = h.jaws_down();
        assert!(down.y - half.y > 0.0, "the dive's jaws are under its middle: {down:?} {half:?}");
    }

    /// The bite reaches a robot it darts at, at the end of its dash.
    #[test]
    fn the_bite_lands_on_what_it_darts_at() {
        let h = Head::of_height(212.0);
        let robot = (Vec2::new(h.jaws().0.x, 0.0), Vec2::new(14.0, 24.0));
        assert!(overlaps(h.jaws(), robot));
    }

    /// It rises from his dead head at his head's size: smaller than its own.
    #[test]
    fn it_rises_from_his_head_at_his_heads_size() {
        let p = Predecessor { position: [600.0, 760.0], size: [84.0, 140.0], side: 1.0, alive: false, hall: None };
        let (at, head_px) = dead_head_of(&p);
        assert!(at.x > 600.0, "his head lies ahead of his middle when he faces right: {at:?}");
        let scale = head_px / Head::of_height(212.0).k;
        assert!((0.15..0.5).contains(&scale), "a giant head rises from his small one: {scale}");
    }

    /// The rise dims the room to its red light and shows its name only
    /// once it has risen.
    #[test]
    fn its_rise_dims_the_room_and_names_it() {
        let start = wolfenstein::HEAD_OFF_AT;
        assert!(rise_stage_at(start - 0.1, start).lit > 0.999 && rise_stage_at(start - 0.1, start).card == 0.0);
        let named = rise_stage_at(start + RISE_S + 0.3, start);
        assert!(named.card > 0.9 && named.lit < SPIRIT_LIT + 0.01, "{named:?}");
        assert!(INTRO_S > start + RISE_S, "the intro covers the rise");
    }

    /// It howls lower as it grows: its build, then its frenzy's 1.15x, then
    /// its enrage's 1.3x.
    #[test]
    fn its_howl_is_lower_as_it_grows() {
        assert_eq!(howl_cue(0.4), "boss.inugami.howl");
        assert_eq!(howl_cue(1.0), "boss.inugami.howl");
        assert_eq!(howl_cue(SWELL_FRENZIED), "boss.inugami.howl_large");
        assert_eq!(howl_cue(SWELL_ENRAGED), "boss.inugami.howl_giant");
    }

    /// For its finish she stands clear of the head and of you, wherever you
    /// are about it, and between the walls: her line is not over your body.
    #[test]
    fn the_sealer_stands_clear_of_the_head_and_of_you() {
        let (half, walls) = (116.0, (220.0, 1380.0));
        for it in [320.0, 700.0, 1000.0, 1405.0] {
            for you in (0..=16).map(|k| k as f32 * 100.0) {
                let x = sealer_x(it, half, you, walls);
                assert!((walls.0..=walls.1).contains(&x), "in the hall: it {it}, you {you}, she {x}");
                assert!((x - it).abs() >= half + SEALER_OFF_IT - 0.1, "off the head: it {it}, you {you}, she {x}");
                assert!((x - you).abs() >= SEALER_OFF_YOU - 0.1, "off you: it {it}, you {you}, she {x}");
            }
        }
    }
}
