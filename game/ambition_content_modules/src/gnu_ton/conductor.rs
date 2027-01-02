//! GNU-ton's conductor: it performs the scholar's moves with the giant gnu's
//! fists. Migrated from the native conductor (fast-iteration I4).
//!
//! The scholar's scripted pattern decides WHICH move and WHEN (its `Special`
//! keys). This decides the rest: where each fist goes (the choreography), what
//! it hits, when it is an opening, what each body is drawn as, the gnu's buck
//! and its stomp's shocks, and eureka. It reads the gnu and its fists through
//! `ambition.boss.mount`, and writes them through the limb and mount ports.
//!
//! The giant's arms: the fight starts with them ON it (phase 1), and its fists
//! are in its picture. It punches down into a portal by its shoulder, and the
//! fist comes out of the pair's far line, over the player; the pair is a real
//! one, so the player can go up through it to the giant's back. When the
//! encounter leaves phase 1 the arms go into two lines that close on them
//! (the clamp), and from then the fists are bodies of their own. This module
//! asks the portal domain for the pair of the punch each tick it is open
//! (`ambition.portal.held_pair`), and for each look line each tick it is
//! there (`ambition.portal.light_line`).

use ambition_boss_special_port::{
    BossConduct, BossConductPort, BossDrive, BossDrivePort, BossGuard, BossGuardPort, BossYield, BossYieldPort, ConductedPose, ConductedPosePort, DrawnPart, DrawnRow, DrawnRowPort,
    LimbBond, LimbBondPort, LimbHold, LimbOpening, LimbOpeningPort, LimbPose, LimbPosePort, LimbStrike,
    LimbStrikePort, MountWalk, MountWalkPort,
    MountView, MountViewPort, Pose as BodyPose,
};
use ambition_combat_port::{
    BodySound, BodySoundPort, Burst, BurstPort, CuePort, CameraShake, CameraShakePort, Effect, EffectPort, HeldDamageBox, HeldDamageBoxPort,
    Place, RidingHitbox,
    RidingHitboxPort, RidingKnockback, SpeechBubble, SpeechBubblePort,
};
use ambition_portal_port::{HeldPairOutcome, HeldPortalPair, HeldPortalPairPort, HeldPortalPairsPort, LightLine, LightLinePort, LineOnLimb, PortalEnd};
use crate::cues;
use ambition_extension_sdk::{native_module, 
    phases::BOSS_CONDUCT, record, EntryDescriptor, Fault, Invocation, Limits,
    ModuleDescriptor, Port, SchemaKey, TriggerBinding,
};
use ambition_projectile_spec::{ProjectileSpawn, ProjectileSpawnPort};
use bevy_math::Vec2;

use super::choreography::blows::{self, Arm, Blow, Exit};
use super::choreography::{self as ch, Cue, Fist, Hall, Latch, Move, Pose, Stage};

/// The behaviour id of the boss it conducts.
pub const GNU_TON_ID: &str = "gnu_ton_rider";

/// A release point above a tree platform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppleTree {
    pub branch: [f32; 2],
    pub platform_y: f32,
}

ambition_extension_sdk::port_record! {
    AppleTree {
        branch: [f32; 2],
        platform_y: f32,
    }
}

/// Branch positions and platform heights in the live arena.
pub struct AppleTreesPort;

/// The second giant's shoulder line in the arena.
#[derive(Clone, Debug, PartialEq)]
pub struct EscortBack {
    pub center: [f32; 2],
    pub back: [f32; 4],
    pub ledges: Vec<[f32; 4]>,
    pub speed_x: f32,
    pub punching: bool,
}

ambition_extension_sdk::port_record! {
    EscortBack {
        center: [f32; 2],
        back: [f32; 4],
        ledges: Vec<[f32; 4]>,
        speed_x: f32,
        punching: bool,
    }
}

pub struct EscortBackPort;

impl Port for EscortBackPort {
    const KEY: ambition_extension_sdk::PortKey = ambition_extension_sdk::PortKey::new("ambition.gnu_ton.escort_back", 3);
    const ROLE: ambition_extension_sdk::PortRole = ambition_extension_sdk::PortRole::Observation;
    type Value = EscortBack;

    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, out);
    }

    fn decode(reader: &mut ambition_extension_sdk::wire::WireReader<'_>) -> Result<Self::Value, ambition_extension_sdk::wire::WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}

impl Port for AppleTreesPort {
    const KEY: ambition_extension_sdk::PortKey = ambition_extension_sdk::PortKey::new("ambition.gnu_ton.apple_trees", 1);
    const ROLE: ambition_extension_sdk::PortRole = ambition_extension_sdk::PortRole::Observation;
    type Value = Vec<AppleTree>;

    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, out);
    }

    fn decode(reader: &mut ambition_extension_sdk::wire::WireReader<'_>) -> Result<Self::Value, ambition_extension_sdk::wire::WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}

/// The fighter's available strikes and the threat from the target's move.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct DuelOptions {
    pub ground: u32,
    pub air: u32,
    pub incoming: bool,
    pub protected: bool,
    pub committed: bool,
}

pub struct DuelChoicePort;

impl Port for DuelChoicePort {
    const KEY: ambition_extension_sdk::PortKey = ambition_extension_sdk::PortKey::new("ambition.gnu_ton.duel_choice", 4);
    const ROLE: ambition_extension_sdk::PortRole = ambition_extension_sdk::PortRole::Observation;
    type Value = DuelOptions;

    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        use ambition_extension_sdk::wire::{put_bool, put_u32};
        put_u32(out, value.ground);
        put_u32(out, value.air);
        put_bool(out, value.incoming);
        put_bool(out, value.protected);
        put_bool(out, value.committed);
    }

    fn decode(reader: &mut ambition_extension_sdk::wire::WireReader<'_>) -> Result<Self::Value, ambition_extension_sdk::wire::WireError> {
        Ok(DuelOptions {
            ground: reader.u32()?,
            air: reader.u32()?,
            incoming: reader.bool()?,
            protected: reader.bool()?,
            committed: reader.bool()?,
        })
    }
}

/// The scholar has transferred through his pursuit pair.
pub struct EscapeTransitPort;

impl Port for EscapeTransitPort {
    const KEY: ambition_extension_sdk::PortKey = ambition_extension_sdk::PortKey::new("ambition.gnu_ton.escape_transit", 1);
    const ROLE: ambition_extension_sdk::PortRole = ambition_extension_sdk::PortRole::Observation;
    type Value = bool;

    fn encode(value: &bool, out: &mut Vec<u8>) {
        ambition_extension_sdk::wire::put_bool(out, *value);
    }

    fn decode(reader: &mut ambition_extension_sdk::wire::WireReader<'_>) -> Result<bool, ambition_extension_sdk::wire::WireError> {
        reader.bool()
    }
}

/// The phase its entry runs in: a system of the game that reads its record in
/// the same tick is ordered after this phase's requests are lowered.
pub use ambition_extension_sdk::phases::BOSS_CONDUCT as CONDUCT_PHASE;

/// The limb slot of each fist (`ambition_characters::actor::LimbSlot`).
const FIST_SLOTS: [&str; 2] = ["hand_left", "hand_right"];

/// A falling or swinging fist.
const FIST_DAMAGE: i32 = 2;
const FIST_KNOCKBACK: f32 = 1.4;
/// The hit volume is a little smaller than the drawn fist: a graze is not a hit.
const FIST_HIT_SCALE: f32 = 0.84;
/// A long move re-arms its hit this often, so it can land again once the
/// player's mercy frames are over.
const REARM: f32 = 0.9;
/// The time that the buck can hit a rider.
const BUCK_WINDOW: f32 = 0.16;
/// The buck THROWS whoever stands on its back off it: a light hit over the
/// back that launches up and away from him. A hit's hitstun is what makes a
/// throw a throw: a rebound pad was steered back by the player's air control.
const BUCK_THROW_SPEED: f32 = 720.0;
/// Up and out, `x` away from him.
const BUCK_THROW_DIR: [f32; 2] = [0.75, -0.66];
const BUCK_DAMAGE: i32 = 1;
const BUCK_REACH: f32 = 48.0;
/// The gnu's reflex: from his hurt to the throw (its snort and rear-up), the
/// whole of it (its `buck` row), and the rest before it can throw again.
const REFLEX_TELL: f32 = 0.35;
const REFLEX_LEN: f32 = 0.56;
const REFLEX_COOLDOWN: f32 = 4.0;
/// The stomp's shock: a floor wave each way.
const WAVE_SPEED: f32 = 540.0;
const WAVE_HALF: Vec2 = Vec2::new(26.0, 20.0);
const WAVE_DAMAGE: i32 = 2;
const WAVE_KNOCKBACK: f32 = 1.3;
const WAVE_LIFETIME_S: f32 = 6.0;
/// The held-box slots: one for each fist, then one for each shock.
const FIST_BOX_SLOT: u32 = 0;
const WAVE_BOX_SLOT: u32 = 2;
const WAVES: usize = 4;
/// The held portal pair's slot: the pair of the punch.
const PUNCH_PAIR_SLOT: u32 = 0;
/// The slots of the apple rain pairs.
const CATCH_PAIR_SLOTS: [u32; 2] = [2, 3];
const INK: [f32; 4] = [1.0, 0.86, 0.45, 0.95];
const WARNING: [f32; 4] = [1.0, 0.42, 0.25, 1.0];
const GOLD: [f32; 4] = [1.0, 0.84, 0.2, 1.0];
/// The dust where he lands on the back.
const DUST: [f32; 4] = [0.86, 0.8, 0.68, 0.9];
const SFX_SNORT: &str = "boss.gnu_ton.snort";
const SFX_CHARGE: &str = "boss.gnu_ton.charge";
const SFX_STOMP: &str = "boss.gnu_ton.stomp";
/// The blows through a pair: the limb drawn back, the pair opening, the swing,
/// a blow that lands on a body, a fist into the floor, a hoof that strikes.
const SFX_WINDUP: &str = "boss.gnu_ton.blow_windup";
const SFX_PORTAL_OPEN: &str = "boss.gnu_ton.portal_open";
pub(crate) const SFX_WHOOSH: &str = "boss.gnu_ton.blow_whoosh";
pub(crate) const SFX_LAND: &str = "boss.gnu_ton.blow_land";
const SFX_FLOOR: &str = "boss.gnu_ton.blow_floor";
const SFX_HOOF: &str = "boss.gnu_ton.hoof_kick";
/// The time the giant holds its pose after a hit.
const LAND_FREEZE: f32 = 0.11;
const FLOOR_SHAKE: f32 = 11.0;
const HAMMER_LAND_FREEZE: f32 = 0.16;
const HAMMER_FLOOR_SHAKE: f32 = 22.0;
const HAMMER_FLOOR_FREEZE: f32 = 0.07;
/// Under this part of his health a hammer into the floor sends a shock along
/// it each way, as the giant's stomp does: the fight's second lesson.
const QUAKE_UNDER: f32 = 0.86;
/// The authored effects of a blow (the sheet `gnu_ton_blow_fx`, which the
/// giant owns): the star where the limb will come out as it draws back the
/// last of the way, the lines of speed as it comes out of the far line, a
/// fist into the floor, and a blow that lands on a body. Each scale is of the
/// game's effect square (56 world units).
const FX_GLINT: &str = "gnu_blow_glint";
const FX_STREAK: &str = "gnu_blow_streak";
const FX_QUAKE: &str = "gnu_hammer_quake";
const FX_IMPACT: &str = "gnu_blow_impact";
/// The golden apple of the end, and when (seconds into its row) it hits.
const FX_APPLE: &str = "gnu_apple_bonk";
/// His power, at the enrage.
const FX_POWER: &str = "gnu_power_up";
const POWER_SCALE: f32 = 3.2;
const APPLE_SCALE: f32 = 7.0;
const APPLE_HITS: f32 = 14.0 * 0.055 * 0.42;
const GLINT_SCALE: f32 = 1.5;
const STREAK_SCALE: f32 = 3.2;
// Seen in the arena at 6 and 4: the dust stood higher than the giant's fist
// and hid it for all of its time in the floor (the opening).
const QUAKE_SCALE: f32 = 4.0;
const STOMP_QUAKE_SCALE: f32 = 3.0;
const IMPACT_SCALE: f32 = 3.0;
/// The quake's floor is this far under the middle of its square (the art's
/// floor line, 120 of its 512 design units).
const QUAKE_FLOOR: f32 = 120.0 / 512.0;
/// The side of the effect square, in world units, at scale 1.
const FX_SIZE: f32 = 56.0;
/// The index of the hoof in the per-limb rows of the record (after the fists).
const HOOF: usize = 2;
/// A fist's size when the gnu has none.
const DEFAULT_FIST: Vec2 = Vec2::new(130.0, 100.0);

/// Eureka, start to finish: the apple, the tumble, the daze, the climb. The
/// pattern's Rest after the apple rain is authored at least this long.
pub const EUREKA_LEN: f32 = ch::eureka::APPLE + ch::eureka::TUMBLE + ch::eureka::DAZED + 0.4;

record! {
    /// The conductor's memory, on the scholar.
    pub struct Conductor = SchemaKey::new(crate::PROVIDER, "gnu_ton.conductor", 3);
    /// The latch holds where the fists stood when it first conducted.
    1 seated: bool,
    /// The hall under the gnu, last measured.
    2 hall_known: bool,
    3 hall_floor: f32,
    4 hall_left: f32,
    5 hall_right: f32,
    /// The live part: its move (`code`, 0 for none), whether striking,
    /// seconds into it, its telegraph's length and seconds into its beat.
    6 part_move: u32,
    7 part_striking: bool,
    8 part_t: f32,
    9 part_tel_dur: f32,
    10 part_beat_t: f32,
    /// Last tick's time remaining in the live part: a part that restarts
    /// (the same move twice in a row) shows as this jumping back up.
    11 last_remaining: f32,
    /// The latch: the aim, the lead (`code`, 0 for none), where each fist
    /// stood when the beat began, and the curve's phase.
    12 latch_aim: [f32; 2],
    13 latch_lead: u32,
    14 latch_from: Vec<[f32; 2]> [max 2],
    15 curve_phase: f32,
    /// Each fist's own aim (a pair's follower keeps tracking after the lead).
    16 aims: Vec<[f32; 2]> [max 2],
    17 next_lead: u32,
    18 clock: f32,
    19 ticks: u32,
    /// Seconds since the fists last had a beat: they ease home over it.
    20 resting: f32,
    /// Each fist's last pose: where it was, and whether it was stuck.
    21 last_pos: Vec<Option<[f32; 2]>> [max 3],
    22 last_stuck: Vec<bool> [max 2],
    /// The gnu's own reflex: seconds into it, and the rest before the next.
    24 reflex: Option<f32>,
    25 reflex_cooldown: f32,
    /// His health last tick: a drop is a hit.
    26 last_health: Option<i32>,
    /// Each fist's hit volume: held, when it was armed, and its generation.
    /// (The two fists, then the hoof.)
    27 armed: Vec<bool> [max 3],
    28 armed_at: Vec<f32> [max 3],
    29 fist_generation: Vec<u32> [max 3],
    /// The stomp's shocks: where each is (none when gone), which way, and the
    /// generation of its held box.
    30 wave_x: Vec<Option<f32>> [max 4],
    31 wave_dir: Vec<f32> [max 4],
    32 wave_generation: Vec<u32> [max 4],
    /// Where eureka drops him.
    33 landing: [f32; 2],
    /// Eureka held his pose last tick: release it when it ends.
    34 posed: bool,
    /// The giant's arms are in their two lines, and its fists are bodies of
    /// their own. Not yet: its arms are on it (phase 1).
    35 loosed: bool,
    /// Seconds into the clamp: the arms go into their lines.
    36 clamp: Option<f32>,
    /// The punch's pair is open: its near line (by the giant's shoulder, the
    /// fist goes down into it) and its far line (the fist comes down out of it).
    37 punch_open: bool,
    38 punch_near: [f32; 2],
    39 punch_far: [f32; 2],
    /// The lines that are a look and no way through: the left shoulder's, the
    /// right shoulder's, the left wrist's, the right wrist's.
    40 lines: Vec<Option<[f32; 2]>> [max 4],
    /// Half the length of each of them: wide when it opens, tight on the arm
    /// after the clamp.
    41 line_half: Vec<f32> [max 4],
    /// What he has said (a bit for each line of `Bark`): he says each once.
    42 said: u32,
    /// The blows he took from the giant's back while its arms are on it,
    /// since it last threw.
    43 back_blows: u32,
    // 44 and 45 were his two shoulders and the hop between them.
    /// The duel on the giant's back: he fights (the game suppresses the
    /// pattern's own move then), the move he chose (a place in
    /// `ch::arms::DUEL_MOVES` and 1; 0 is none), a count of his choices, and
    /// the seconds until the next.
    46 dueling: bool,
    47 duel_move: u32,
    48 duel_turn: u32,
    49 duel_wait: f32,
    /// Seconds into the giant taking its arm back out of a punch that the
    /// duel cut short.
    50 pull: Option<f32>,
    /// In the duel his book is up: a blow on him does nothing.
    51 guard: bool,
    /// On the back he is a fighter on a platform. Where he is when he is not
    /// in his saddle: from the saddle (so he goes with the giant).
    52 off: Option<[f32; 2]>,
    /// What he does there (the code of a `Footing`), and seconds into it.
    53 footing: u32,
    54 footing_t: f32,
    /// His speed in the air, when a blow launched him.
    55 air: [f32; 2],
    /// Where a roll, a way back or a hop to the saddle started and ends
    /// (from the saddle), and how long it is.
    56 path_from: [f32; 2],
    57 path_to: [f32; 2],
    58 path_len: f32,
    /// The most health he had: the part of it he lost makes a blow launch
    /// him farther.
    59 full_health: i32,
    /// The blow through the pair (`blows`): its exit (`Exit::code`, 0 for
    /// none) and the side it goes to; the blows begun; the exit of the one
    /// before (no blow is the same as the one before).
    60 blow_exit: u32,
    61 blow_side: f32,
    62 blow_count: u32,
    63 last_exit: u32,
    /// The bodies its strike had hit last tick: a count that grows is a land.
    64 blow_struck: u32,
    /// It landed: its end is not a miss.
    65 blow_landed: bool,
    /// A land holds the blow still: seconds of that left, and the seconds of
    /// the strike it held.
    66 freeze: f32,
    67 lag: f32,
    /// The normals of the pair's near and far line, and how open it is.
    68 near_normal: [f32; 2],
    69 far_normal: [f32; 2],
    70 opening: f32,
    /// The arm of the blow (`Arm::code`, 0 for the leg), the arm of the last
    /// blow of an arm and when it ended: a blow soon after is the next of a
    /// combination, and the other arm throws it.
    71 blow_arm: u32,
    72 last_arm: u32,
    73 last_blow_end: f32,
    /// The blow touched the arena floor.
    74 floored: bool,
    /// The star of its tell was shown.
    76 glinted: bool,
    /// The giant walks to a mark between its blows (`ch::stride`): where (none:
    /// it stands), seconds into its walk row, and the seconds before it may
    /// walk again.
    77 walk_to: Option<f32>,
    78 walk_t: f32,
    79 walk_wait: f32,
    /// Seconds the player has stood on its back: it looks round at him.
    80 look_t: f32,
    /// Seconds into the end of the fight (`ch::finale`), and where he was
    /// when he was beaten.
    82 finale_t: Option<f32>,
    83 finale_from: [f32; 2],
    /// Phase 3 (`ch::call`): seconds since the call began (none: not in
    /// the beat before the enrage).
    84 call_t: Option<f32>,
    /// His arrival (`ch::arrival`): seconds into it (none: before the hall
    /// woke, or after it), and whether it has played.
    85 arrive_t: Option<f32>,
    86 arrived: bool,
    /// How far into its walk row its hooves have stepped, in the row's
    /// seconds: the distance it has walked over `stride::SPEED`, so a hoof
    /// on the floor stands still on it as the body speeds up and slows down.
    /// From the start of a walk; it runs on while the body slides to a stop.
    87 stride: f32,
    /// Seconds it has been drawn at rest with its arms on: the rest row
    /// starts at its first frame, where a blow's last row ends.
    88 rest_t: f32,
    89 rain_origins: Vec<[f32; 2]> [max 2],
    90 rain_outlet_y: f32,
    91 rain_wave: u32,
    /// Source mouth y and outlet x for each branch.
    92 rain_mouths: Vec<[f32; 2]> [max 2],
    93 escape_t: Option<f32>,
    94 escape_from: [f32; 2],
    95 escape_to: [f32; 2],
    96 escape_dir: f32,
    97 escape_driving: bool,
    98 escape_ready_at: f32,
    99 on_escort: bool,
    101 escape_to_escort: bool,
    102 escort_anchor: Option<[f32; 2]>,
    103 stomp_route: Option<f32>,
    104 stomp_x: f32,
    105 eureka_seen: bool,
    106 rain_follow: f32,
    108 escape_crossed: bool,
    109 stomp_upper: [f32; 2],
    /// The recovery pair is vertical when the scholar starts on the floor.
    110 recovery_pair: bool,
    111 recovery_fall: bool,
    112 surface_hit: bool,
    /// The scholar is free to fight with his own controller.
    113 fighter_duel: bool,
    114 stomp_exit_side: f32,
    /// The scholar can resume fighter control when a scripted action ends.
    115 fighter_duel_started: bool,
    /// Seconds the fighter has stood on the hall floor with no foe in reach.
    116 stranded: f32,
    /// Seconds into the turn from phase 1 to phase 2 (`ch::arms::TURN`): its
    /// apple rain, then the clamp. None outside it.
    118 phase_turn: Option<f32>,
}

/// What he does on the giant's back when he is not in his saddle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    /// He stands where he is.
    Stand,
    /// He goes to the player along the back.
    Walk,
    /// He rolls through the player.
    Roll,
    /// A blow launched him: he is in the air and can do nothing.
    Launched,
    /// He landed, and does not act yet.
    Land,
    /// The blow threw him off the back: he comes back to it.
    Recover,
    /// He walks to his saddle along the same shoulder.
    Home,
    /// He hops over the neck from one shoulder to the other: over it is no
    /// ground.
    Hop,
}

impl Footing {
    const ALL: [Footing; 8] = [
        Footing::Stand,
        Footing::Walk,
        Footing::Roll,
        Footing::Launched,
        Footing::Land,
        Footing::Recover,
        Footing::Home,
        Footing::Hop,
    ];

    fn code(self) -> u32 {
        Self::ALL.iter().position(|f| *f == self).unwrap_or(0) as u32
    }
}

/// What he says at the turns of the fight, once each.
#[derive(Clone, Copy)]
enum Bark {
    /// The first punch through the pair begins.
    Punch,
    /// The player is on the giant's back while its arms are on it.
    Boarded,
    /// The clamp begins.
    Clamp,
    /// The lines are tight on the arms.
    Clamped,
    /// The first kick through a pair.
    Kick,
    /// The first blow of a combination: the other arm follows.
    Combo,
}

impl Bark {
    fn text(self) -> &'static str {
        match self {
            Bark::Punch => "Observe: action at a distance.",
            Bark::Boarded => "Off the shoulders of my giant!",
            Bark::Clamp => "Enough! Hold still.",
            Bark::Clamped => "Now we shall be rigorous.",
            Bark::Kick => "Every action, an equal kick!",
            Bark::Combo => "And for every action... another!",
        }
    }
}

fn say(inv: &mut Invocation<'_>, c: &mut Conductor, bark: Bark, head: Vec2) -> Result<(), Fault> {
    let bit = 1u32 << bark as u32;
    if c.said & bit != 0 {
        return Ok(());
    }
    c.said |= bit;
    inv.submit::<SpeechBubblePort>(SpeechBubble { at: a(head - Vec2::new(0.0, 30.0)), text: bark.text().to_string() })
}

/// The part of a beat being performed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    mv: Move,
    striking: bool,
    t: f32,
    tel_dur: f32,
    beat_t: f32,
}

fn move_code(mv: Move) -> u32 {
    Move::ALL.iter().position(|m| *m == mv).unwrap_or(0) as u32 + 1
}

fn move_of_code(code: u32) -> Option<Move> {
    code.checked_sub(1).and_then(|i| Move::ALL.get(i as usize).copied())
}

fn fist_code(fist: Option<Fist>) -> u32 {
    match fist {
        None => 0,
        Some(Fist::Left) => 1,
        Some(Fist::Right) => 2,
    }
}

fn fist_of_code(code: u32) -> Option<Fist> {
    match code {
        1 => Some(Fist::Left),
        2 => Some(Fist::Right),
        _ => None,
    }
}

fn v(a: [f32; 2]) -> Vec2 {
    Vec2::from(a)
}

fn a(v: Vec2) -> [f32; 2] {
    [v.x, v.y]
}

impl Conductor {
    /// The move being performed and whether it is striking, for tests and
    /// inspectors.
    pub fn performing(&self) -> Option<(Move, bool)> {
        self.part().map(|p| (p.mv, p.striking))
    }

    /// The hall under the gnu, last measured.
    pub fn hall(&self) -> Option<Hall> {
        self.hall_known.then_some(Hall { floor: self.hall_floor, left: self.hall_left, right: self.hall_right })
    }

    /// A record that has not conducted yet holds no per-fist rows: give it
    /// each one, in its starting state.
    fn sized(mut self) -> Self {
        self.latch_from.resize(2, [0.0; 2]);
        self.aims.resize(2, [0.0; 2]);
        self.last_stuck.resize(2, false);
        self.last_pos.resize(3, None);
        self.armed.resize(3, false);
        self.armed_at.resize(3, 0.0);
        self.fist_generation.resize(3, 0);
        self.wave_x.resize(WAVES, None);
        self.wave_dir.resize(WAVES, 0.0);
        self.wave_generation.resize(WAVES, 0);
        self.lines.resize(4, None);
        self.line_half.resize(4, 0.0);
        self
    }

    /// The blow whose pair is open, and whether it landed on a body.
    pub fn blow(&self) -> Option<(Exit, bool)> {
        Exit::of_code(self.blow_exit).filter(|_| self.punch_open).map(|exit| (exit, self.blow_landed))
    }

    /// The active limb and whether it hit the floor.
    pub fn blow_limb(&self) -> Option<(Blow, bool)> {
        self.active_exit().and(self.blow_kind()).map(|blow| (blow, self.floored))
    }

    /// Where the giant walks to between its blows (none: it stands).
    pub fn walk_to(&self) -> Option<f32> {
        self.walk_to
    }

    /// The giant is in a phase transition with GNU-ton.
    pub fn exhibition(&self) -> bool {
        self.phase_turn.is_some() || self.clamp.is_some() || self.call_t.is_some()
    }

    /// From the turn to phase 2 until he is beaten, the view holds the giant
    /// and the room its fists work in (Jon, 2026-12-09: "the camera should
    /// remain zoomed out during Phase 2").
    pub fn frames_the_giant(&self) -> bool {
        (self.phase_turn.is_some() || self.loosed) && self.finale_t.is_none()
    }

    /// The apple rain that plays: its seconds and whether it rains (else its
    /// pairs open). A rain of the pattern, or the one that opens the turn.
    fn rain_cue(&self) -> Option<(f32, bool)> {
        match self.part() {
            Some(part) if part.mv == Move::AppleRain => Some((part.t, part.striking)),
            _ => self.phase_turn.filter(|t| *t < ch::arms::CLAMP_AT).map(|t| {
                if t < ch::arms::TURN_RAIN_TELL { (t, false) } else { (t - ch::arms::TURN_RAIN_TELL, true) }
            }),
        }
    }

    /// Schedule the escort's punch in a rest between the main giant's attacks.
    /// It also comes while the scholar fights under the shared fighter.
    pub fn allows_escort_punch(&self) -> bool {
        self.part().is_none() && !self.exhibition() && (!self.dueling || self.fighter_duel) && self.escape_t.is_none()
            && self.stomp_route.is_none() && self.rain_follow == 0.0 && self.reflex.is_none()
            && self.wave_x.iter().all(Option::is_none) && self.footing() != Footing::Recover
    }

    /// Seconds into the end of the fight (`ch::finale`), once he is beaten.
    pub fn finale(&self) -> Option<f32> {
        self.finale_t
    }

    fn active_exit(&self) -> Option<Exit> {
        let mv = self.part()?.mv;
        Exit::of_code(self.blow_exit).filter(|_| mv == Move::PortalKick || (mv == Move::PortalPunch && !self.loosed))
    }

    /// The blow of the record: its exit thrown by its arm.
    fn blow_kind(&self) -> Option<Blow> {
        Exit::of_code(self.blow_exit).map(|exit| exit.blow(Arm::of_code(self.blow_arm).unwrap_or(Arm::Right)))
    }

    /// The pair of the punch, when it is open: its near line and its far line.
    pub fn punch_pair(&self) -> Option<[Vec2; 2]> {
        self.punch_open.then(|| [v(self.punch_near), v(self.punch_far)])
    }

    /// The duel on the giant's back: whether he fights now, and the move of his
    /// table he chose (its id, and the count of his choices: a new count is a
    /// new move).
    pub fn duel(&self) -> (bool, Option<(&'static str, u32)>) {
        let chosen = (self.duel_move as usize)
            .checked_sub(1)
            .and_then(|i| ch::arms::DUEL_MOVES.get(i))
            .map(|(id, ..)| (*id, self.duel_turn));
        (self.dueling, chosen)
    }

    pub fn fighter_duel(&self) -> bool {
        self.fighter_duel
    }

    /// What he does on the back.
    pub fn footing(&self) -> Footing {
        Footing::ALL.get(self.footing as usize).copied().unwrap_or(Footing::Stand)
    }

    fn step_to(&mut self, footing: Footing) {
        self.footing = footing.code();
        self.footing_t = 0.0;
    }

    /// A blow launched him and he has not his feet under him yet: a move of
    /// his that plays is stopped, whatever part of it plays.
    pub fn reels(&self) -> bool {
        matches!(self.footing(), Footing::Launched | Footing::Land | Footing::Recover)
    }

    /// The lines that are a look and no way through (see `lines`): the middle
    /// of each, and half its length.
    pub fn look_lines(&self) -> [Option<(Vec2, f32)>; 4] {
        std::array::from_fn(|i| {
            let half = self.line_half.get(i).copied().unwrap_or(0.0);
            self.lines.get(i).copied().flatten().map(|at| (v(at), half))
        })
    }

    fn part(&self) -> Option<Part> {
        move_of_code(self.part_move).map(|mv| Part {
            mv,
            striking: self.part_striking,
            t: self.part_t,
            tel_dur: self.part_tel_dur,
            beat_t: self.part_beat_t,
        })
    }

    fn set_part(&mut self, part: Option<Part>) {
        let p = part.unwrap_or(Part { mv: Move::ALL[0], striking: false, t: 0.0, tel_dur: 0.0, beat_t: 0.0 });
        self.part_move = part.map_or(0, |p| move_code(p.mv));
        self.part_striking = p.striking;
        self.part_t = p.t;
        self.part_tel_dur = p.tel_dur;
        self.part_beat_t = p.beat_t;
    }

    fn latch(&self) -> Latch {
        Latch {
            aim: v(self.latch_aim),
            lead: fist_of_code(self.latch_lead),
            from: [v(self.latch_from[0]), v(self.latch_from[1])],
            curve_phase: self.curve_phase,
        }
    }

    fn set_latch(&mut self, latch: Latch) {
        self.latch_aim = a(latch.aim);
        self.latch_lead = fist_code(latch.lead);
        self.latch_from = vec![a(latch.from[0]), a(latch.from[1])];
        self.curve_phase = latch.curve_phase;
    }

    /// Latch the fists where they stand (left, right), so the first beat eases
    /// each one from there.
    fn seat(&mut self, fists: [Vec2; 2]) {
        self.latch_aim = a((fists[0] + fists[1]) * 0.5);
        self.latch_from = vec![a(fists[0]), a(fists[1])];
        self.aims = vec![a(fists[0]), a(fists[1])];
        self.seated = true;
    }
}

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        schemas: vec![Conductor::schema()],
        entries: vec![EntryDescriptor {
            reads: vec![MountViewPort::KEY, AppleTreesPort::KEY, EscortBackPort::KEY, DuelChoicePort::KEY, EscapeTransitPort::KEY, HeldPortalPairsPort::KEY],
            writes: vec![Conductor::KEY],
            requests: vec![
                ConductedPosePort::KEY,
                BossDrivePort::KEY,
                BossYieldPort::KEY,
                EffectPort::KEY,
                BossGuardPort::KEY,
                DrawnRowPort::KEY,
                LimbPosePort::KEY,
                LimbOpeningPort::KEY,
                LimbBondPort::KEY,
                LimbStrikePort::KEY,
                MountWalkPort::KEY,
                CameraShakePort::KEY,
                HeldDamageBoxPort::KEY,
                HeldPortalPairPort::KEY,
                ProjectileSpawnPort::KEY,
                LightLinePort::KEY,
                RidingHitboxPort::KEY,
                BurstPort::KEY,
                CuePort::KEY,
                BodySoundPort::KEY,
                SpeechBubblePort::KEY,
            ],
            // The telegraph ink alone is up to 58 sparks in a tick.
            limits: Limits { max_requests: 128 },
            // A living scholar is never idle.
            ..EntryDescriptor::new(
                "conduct",
                BOSS_CONDUCT,
                TriggerBinding { port: BossConductPort::KEY, selector: GNU_TON_ID.into() },
                conduct,
            )
        }],
        ..native_module!(crate::PROVIDER, "gnu_ton")
    }
}

fn duel_options(inv: &Invocation<'_>) -> Result<DuelOptions, Fault> {
    match inv.observe::<DuelChoicePort>() {
        Ok(options) => Ok(*options),
        Err(Fault::MissingObservation(_)) => Ok(DuelOptions::default()),
        Err(fault) => Err(fault),
    }
}

/// The live part of the scholar's move: its `Special` key, whether it is
/// striking, and the time left in it.
fn live_part(scholar: &BossConduct) -> Option<(Move, bool, f32)> {
    if let Some(mv) = scholar.active.as_ref().and_then(|m| Move::from_key(&m.key).map(|mv| (mv, m.remaining))) {
        return Some((mv.0, true, mv.1));
    }
    scholar.telegraph.as_ref().and_then(|m| Move::from_key(&m.key).map(|mv| (mv, false, m.remaining)))
}

/// Where each fist rests: its limb's rest about the gnu. A missing fist rests
/// at its twin's mirror.
fn homes(giant: Vec2, offsets: [Option<Vec2>; 2]) -> [Vec2; 2] {
    let mirror = |v: Vec2| Vec2::new(-v.x, v.y);
    let right = offsets[1].or(offsets[0].map(mirror)).unwrap_or(Vec2::ZERO);
    let left = offsets[0].unwrap_or(mirror(right));
    [giant + left, giant + right]
}

fn spark(inv: &mut Invocation<'_>, at: Vec2, color: [f32; 4], count: u32, speed: f32) -> Result<(), Fault> {
    inv.submit::<BurstPort>(Burst { at: a(at), count, speed, color, kind: "spark".into() })
}

/// An authored effect at `at`, at `scale` of the effect square, its +X
/// turned along `way` (world units, +y down).
fn effect(inv: &mut Invocation<'_>, fx: &str, at: Vec2, scale: f32, way: Vec2) -> Result<(), Fault> {
    inv.submit::<EffectPort>(Effect { at: Place::World(a(at)), fx: fx.into(), scale, angle: way.y.atan2(way.x) })
}

/// Report a solid surface in the path out of the portal.
pub(crate) fn outlet_contact(body: &ambition_boss_special_port::MountLimb, outlet: Vec2, way: Vec2, half: f32) -> Option<Vec2> {
    body.contact.map(v).filter(|point| {
        let offset = *point - outlet;
        offset.dot(way) > 1.0 && offset.perp_dot(way).abs() <= half
    })
}

/// Play one reaction at the surface the limb touches.
pub(crate) fn surface_impact(inv: &mut Invocation<'_>, at: Vec2, way: Vec2, floor: bool, hammer: bool, kick: bool) -> Result<(), Fault> {
    let shake = if hammer && floor { HAMMER_FLOOR_SHAKE } else { FLOOR_SHAKE };
    inv.submit::<CameraShakePort>(CameraShake { amplitude_px: shake })?;
    if floor {
        let scale = if hammer { QUAKE_SCALE } else { STOMP_QUAKE_SCALE };
        effect(inv, FX_QUAKE, at - Vec2::Y * (FX_SIZE * scale * QUAKE_FLOOR), scale, Vec2::X)?;
        cues::cue(inv, cues::HEAVY_LANDING, at, 1.0)?;
    } else {
        effect(inv, FX_IMPACT, at, IMPACT_SCALE, way)?;
    }
    play(inv, if kick { SFX_HOOF } else { SFX_FLOOR }, at)
}

fn impact(
    inv: &mut Invocation<'_>,
    c: &mut Conductor,
    limb: &blows::Limb,
    part: blows::Part,
    blow: Blow,
    body: &ambition_boss_special_port::MountLimb,
    floor: f32,
) -> Result<Option<Vec2>, Fault> {
    let hammer = blow.is_hammer();
    if body.struck > c.blow_struck && !c.blow_landed {
        c.blow_landed = true;
        c.freeze = if hammer { HAMMER_LAND_FREEZE } else { LAND_FREEZE };
    }
    c.blow_struck = body.struck;
    if c.blow_landed || c.surface_hit || !blows::hurts(limb, part) {
        return Ok(None);
    }
    let way = v(c.far_normal);
    let Some(at) = outlet_contact(body, v(c.punch_far), way, limb.half) else {
        return Ok(None);
    };
    c.surface_hit = true;
    c.floored = (at.y - floor).abs() <= 2.0;
    surface_impact(inv, at, way, c.floored, hammer, blow == Blow::Kick)?;
    if hammer && c.floored {
        c.freeze = HAMMER_FLOOR_FREEZE;
        return Ok(Some(at));
    }
    Ok(None)
}

fn play(inv: &mut Invocation<'_>, cue: &str, at: Vec2) -> Result<(), Fault> {
    inv.submit::<BodySoundPort>(BodySound { cue: cue.into(), at: Place::World(a(at)) })
}

fn draw(inv: &mut Invocation<'_>, on: DrawnPart, row: Option<(&[&str], f32, bool)>) -> Result<(), Fault> {
    let (names, elapsed, looping) = row.map_or((Vec::new(), 0.0, false), |(rows, elapsed, looping)| {
        (rows.iter().map(|r| (*r).to_string()).collect(), elapsed, looping)
    });
    inv.submit::<DrawnRowPort>(DrawnRow { on, names, elapsed, looping })
}

fn fist_part(fist: Fist) -> DrawnPart {
    DrawnPart::Limb(FIST_SLOTS[fist.index()].into())
}

/// The giant's back as it is now: its span, its top where the highest of the
/// ledges on its line is (they lift and lean with the giant's art).
fn back_now(giant: &MountView) -> Option<[f32; 4]> {
    let [x0, top, x1, bottom] = giant.back?;
    let on_line = giant
        .ledges
        .iter()
        .filter(|[ax, ay, bx, by]| ax.max(*bx) > x0 && ax.min(*bx) < x1 && (ay.min(*by) - top).abs() <= ch::arms::BACK_LINE)
        .map(|[_, ay, _, by]| ay.min(*by))
        .reduce(f32::min);
    let lifted = on_line.unwrap_or(top);
    Some([x0, lifted, x1, bottom + lifted - top])
}

/// The arm of a blow on the giant's own side of its pair, from the shoulder
/// to the near line, hurts while the blow does (for `lifetime_s`): the
/// portal is how a blow reaches far, and a body within the arm's reach (on
/// his back) is struck by the arm itself, and thrown as the buck throws (to
/// clear the other shoulder).
fn arm_sweep(inv: &mut Invocation<'_>, scholar: Vec2, shoulder: Vec2, near: Vec2, limb: &blows::Limb, lifetime_s: f32) -> Result<(), Fault> {
    let pad = limb.strike_half;
    let (lo, hi) = (shoulder.min(near) - pad, shoulder.max(near) + pad);
    let center = (lo + hi) * 0.5;
    inv.submit::<RidingHitboxPort>(RidingHitbox {
        offset: a(center - scholar),
        half_extent: a((hi - lo) * 0.5),
        circle_radius: None,
        damage: limb.damage,
        knockback: RidingKnockback::LaunchSpeed { base: BUCK_THROW_SPEED, growth: None },
        launch_dir: Some(ambition_combat_port::LaunchDirection::AwayFromSource(BUCK_THROW_DIR)),
        lifetime_s,
        name: "gnu_ton_arm_sweep".into(),
        follows_owner: true,
    })
}

/// The buck's throw: a light hit over each half of the gnu's back, the moment
/// it bucks, throwing outward along that half. It is the giant's strike, so it
/// stays over the back (`follows_owner: false`): riding the scholar, it flew
/// off the back with him when the same blow launched him. It reaches from the
/// back at rest, where a rider stands, up past the back as it rears: a rising
/// shoulder does not carry its rider up with it.
fn buck(inv: &mut Invocation<'_>, scholar: Vec2, giant: &MountView) -> Result<(), Fault> {
    let (Some([min_x, lifted, max_x, _]), Some([_, rest, _, _])) = (back_now(giant), giant.back) else {
        return Ok(());
    };
    let (top, bottom) = (lifted.min(rest) - BUCK_REACH, lifted.max(rest));
    let middle = (min_x + max_x) * 0.5;
    let half = Vec2::new((max_x - min_x) * 0.25, (bottom - top) * 0.5);
    for side in [-1.0, 1.0] {
        let center = Vec2::new(middle + side * half.x, (top + bottom) * 0.5);
        inv.submit::<RidingHitboxPort>(RidingHitbox {
            offset: a(center - scholar),
            half_extent: a(half),
            circle_radius: None,
            damage: BUCK_DAMAGE,
            knockback: RidingKnockback::LaunchSpeed { base: BUCK_THROW_SPEED, growth: None },
            launch_dir: Some(ambition_combat_port::LaunchDirection::World([side * 0.9, -0.45])),
            lifetime_s: BUCK_WINDOW,
            name: "gnu_ton_buck_throw".into(),
            follows_owner: false,
        })?;
    }
    Ok(())
}

fn conduct(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let scholar: BossConduct = inv.trigger::<BossConductPort>()?.clone();
    // A scholar who rides nothing has no fists to conduct.
    let giant = match inv.observe::<MountViewPort>() {
        Ok(giant) => giant.clone(),
        Err(Fault::MissingObservation(_)) => return Ok(()),
        Err(fault) => return Err(fault),
    };
    let dt = inv.dt();
    let mut c = Conductor::load(inv)?.sized();
    let primary_saddle = giant.saddle.map_or(v(scholar.position), v);
    let escort = if scholar.enraged {
        match inv.observe::<EscortBackPort>() {
            Ok(back) => Some(back.clone()),
            Err(Fault::MissingObservation(_)) => None,
            Err(fault) => return Err(fault),
        }
    } else { None };
    let escort_saddle = escort.as_ref().map(|back| Vec2::new(back.center[0], back.center[1] - scholar.size[1] * 0.5));
    c.escort_anchor = escort_saddle.map(a);
    if dt <= 0.0 {
        // A tick with no time keeps what is open: a pair or a line that is
        // not asked for in a tick is closed.
        hold_punch_pair(inv, &c)?;
        hold_apple_pairs(inv, &c)?;
        hold_escape_pair(inv, &c)?;
        hold_stomp_route(inv, &c)?;
        if !scholar.alive {
            return Ok(());
        }
        hold_look_lines(inv, &c)?;
        return bond_fists(inv, &c, &giant);
    }
    // The hall under the gnu, measured every tick: the pair can be carried
    // into another room, and fists posed against the last room's floor fall
    // out of this one.
    // A tick with no measure of the hall keeps the last one: returning here
    // would ask for no pair and no line this tick, and close them all.
    let Some(hall) = giant.hall.map(|h| Hall { floor: h.floor, left: h.left, right: h.right }).or_else(|| c.hall()) else {
        return Ok(());
    };
    c.hall_known = true;
    c.hall_floor = hall.floor;
    c.hall_left = hall.left;
    c.hall_right = hall.right;
    let limb = |fist: Fist| giant.limbs.iter().find(|l| l.slot == FIST_SLOTS[fist.index()]);
    if !scholar.alive {
        if c.escape_driving {
            inv.submit::<BossDrivePort>(BossDrive::default())?;
            c.escape_driving = false;
        }
        c.escape_t = None;
        finale(inv, &mut c, &scholar, &giant, hall, dt)?;
        return c.store(inv);
    }
    c.clock += dt;
    c.ticks = c.ticks.wrapping_add(1);
    // His arrival plays once, when the hall wakes. A fight that wakes in its
    // enrage (a test, a debug start) has none.
    if scholar.awake && !c.arrived {
        c.arrived = true;
        c.arrive_t = (!scholar.enraged).then_some(0.0);
    }
    let arriving = match c.arrive_t {
        Some(t) if t + dt < ch::arrival::LEN => {
            c.arrive_t = Some(t + dt);
            Some(t + dt)
        }
        Some(_) => {
            c.arrive_t = None;
            None
        }
        None => None,
    };
    let clock = c.clock;
    let ticks = c.ticks;
    let scholar_pos = v(scholar.position);
    if c.on_escort && escort.is_none() {
        c.on_escort = false;
        c.off = Some(a(scholar_pos - primary_saddle));
    }
    let saddle = escort_saddle.filter(|_| c.on_escort).unwrap_or(primary_saddle);
    let (duel_back, duel_ledges) = escort.as_ref().filter(|_| c.on_escort)
        .map_or((giant.back, giant.ledges.as_slice()), |back| (Some(back.back), back.ledges.as_slice()));
    let scholar_size = v(scholar.size);
    let giant_pos = v(giant.position);
    let giant_size = v(giant.size);

    let fist_size = Fist::BOTH.iter().find_map(|f| limb(*f).map(|l| v(l.size))).unwrap_or(DEFAULT_FIST);
    let current: [Vec2; 2] = std::array::from_fn(|i| limb(Fist::BOTH[i]).map_or(giant_pos, |l| v(l.position)));
    let rests = std::array::from_fn(|i| limb(Fist::BOTH[i]).map(|l| v(l.home_offset)));
    // The drawing faces one way; a giant that is turned has each place on
    // the other side.
    let turn = if giant.unmirrored || giant.facing >= 0.0 { 1.0 } else { -1.0 };
    let from_giant = |offset: Vec2| giant_pos + Vec2::new(offset.x * turn, offset.y);
    // The line each fist's arm is in: the shoulder on its own side.
    let shoulder_of = |fist: Fist| usize::from(fist.side() * turn > 0.0);
    let shoulder = |fist: Fist| from_giant(ch::arms::SHOULDER_LINES[shoulder_of(fist)]);
    let mut stage = Stage { hall, homes: homes(giant_pos, rests), scholar: scholar_pos, fist: fist_size };
    if c.loosed || c.clamp.is_some() {
        // A fist that is a body of its own rests out from the line its arm is in.
        stage.homes = std::array::from_fn(|i| from_giant(ch::arms::rest(shoulder_of(Fist::BOTH[i]))));
    }
    if !c.seated {
        // A fist that is gone starts at its home.
        c.seat(std::array::from_fn(|i| limb(Fist::BOTH[i]).map_or(stage.homes[i], |l| v(l.position))));
    }
    let aim_now = scholar.target.map_or(scholar_pos, v);
    let head = scholar_pos - Vec2::new(0.0, scholar_size.y * 0.5);

    // ── Which part of which beat, and did it just begin? ──
    // In the call (the beat before the enrage, `ch::call`) he performs no
    // move: the pattern's move of the phase before is not his now.
    let live = live_part(&scholar).filter(|_| !scholar.between_phases && c.clamp.is_none()
        && !escort.as_ref().is_some_and(|escort| escort.punching)
        && c.footing() != Footing::Recover);
    c.stomp_route = c.stomp_route.map(|left| left - dt).filter(|left| *left > 0.0 && !scholar.between_phases);
    c.rain_follow = (c.rain_follow - dt).max(0.0);
    let previous = c.part();
    let in_eureka = previous.is_some_and(|p| p.mv == Move::Eureka);
    let rain_ended = previous.is_some_and(|p| p.mv == Move::AppleRain && p.striking)
        && live.is_none_or(|(mv, ..)| mv != Move::AppleRain);
    if rain_ended { c.rain_follow = 0.85; }
    match live {
        // The rain is over and the golden apple is falling: EUREKA plays out
        // over the Rest the pattern leaves after the rain.
        None if rain_ended && !c.eureka_seen && !c.dueling && !scholar.between_phases => {
            c.eureka_seen = true;
            c.set_part(Some(Part { mv: Move::Eureka, striking: true, t: 0.0, tel_dur: 0.0, beat_t: 0.0 }));
            c.last_remaining = EUREKA_LEN;
            c.latch_from = vec![a(current[0]), a(current[1])];
            let side = if aim_now.x < giant_pos.x { -1.0 } else { 1.0 };
            let x = giant_pos.x + side * (giant_size.x * 0.5 + 50.0);
            let x = x.clamp(hall.left + 40.0, hall.right - 40.0);
            c.landing = [x, hall.floor - scholar_size.y * 0.5];
        }
        None if in_eureka && c.last_remaining > dt => {
            c.part_t += dt;
            c.part_beat_t += dt;
            c.last_remaining -= dt;
        }
        None => {
            if previous.is_some() {
                c.latch_from = vec![a(current[0]), a(current[1])];
                c.resting = 0.0;
                c.set_part(None);
            } else {
                c.resting += dt;
            }
        }
        Some((mv, striking, remaining)) => {
            let same = previous.is_some_and(|p| p.mv == mv && p.striking == striking)
                && remaining <= c.last_remaining + 1e-3;
            if same {
                c.part_t += dt;
                c.part_beat_t += dt;
            } else {
                let follows_telegraph = previous.is_some_and(|p| p.mv == mv && !p.striking && striking);
                match previous.filter(|_| follows_telegraph) {
                    Some(p) => {
                        c.set_part(Some(Part { mv, striking, t: 0.0, tel_dur: p.t + dt, beat_t: p.beat_t + dt }));
                    }
                    None => {
                        // A new beat: latch what it needs.
                        let lead = fist_of_code(c.next_lead).unwrap_or(Fist::Left);
                        c.next_lead = fist_code(Some(lead.other()));
                        c.set_latch(Latch {
                            aim: aim_now,
                            lead: Some(lead),
                            from: current,
                            curve_phase: ch::fluxions::phase_for(&stage, aim_now.x, lead.side()),
                        });
                        c.aims = vec![a(aim_now); 2];
                        if mv == Move::AppleRain {
                            begin_rain(inv, &mut c, &scholar, hall, giant_pos.x, aim_now)?;
                        }
                        if matches!(mv, Move::PortalPunch | Move::PortalKick) {
                            // The blow is chosen by where the player is: the
                            // limb, and the far line's place and angle.
                            let feet = scholar.target_body.map_or(aim_now.y, |b| b.position[1] + b.size[1] * 0.5);
                            let high = hall.floor - feet > blows::HIGH;
                            let near = (aim_now.x - giant_pos.x).abs() < giant_size.x * 0.5 + blows::NEAR;
                            let kick = mv == Move::PortalKick;
                            let combo = c.last_blow_end > 0.0 && clock - c.last_blow_end < blows::COMBO_GAP;
                            let direct = scholar.target_body.filter(|_| !kick && !c.loosed).and_then(|body| {
                                let local = (v(body.position) - giant_pos) * Vec2::new(turn, 1.0);
                                blows::direct_punch(local, v(body.size) * 0.5, c.blow_count)
                            });
                            let (exit, arm) = direct.unwrap_or_else(|| {
                                let exit = blows::choose(kick, high, near, Exit::of_code(c.last_exit), c.blow_count);
                                let drawn_side = (aim_now.x - giant_pos.x).signum() * turn;
                                let arm = if c.blow_count == 0 { Arm::Right } else { blows::arm(drawn_side, Arm::of_code(c.last_arm), combo) };
                                (exit, arm)
                            });
                            let blow = exit.blow(arm);
                            let (side, outlet) = if direct.is_some() {
                                let limb = blows::limb(blow);
                                (0.0, Some((from_giant(limb.line), -limb.normal * Vec2::new(turn, 1.0))))
                            } else {
                                let side = blows::side(&stage, giant_pos, giant_size, blow, exit, aim_now);
                                (side, blows::far_end(&stage, giant_pos, giant_size, blow, exit, side, aim_now, turn))
                            };
                            let (far, way) = outlet.unwrap_or((aim_now, Vec2::Y));
                            c.punch_open = direct.is_none() && outlet.is_some();
                            c.blow_exit = if outlet.is_some() { exit.code() } else { 0 };
                            c.blow_arm = if kick { 0 } else { arm.code() };
                            c.floored = false;
                            c.surface_hit = false;
                            c.glinted = false;
                            c.blow_side = side;
                            if c.punch_open { c.last_exit = exit.code(); }
                            c.blow_count = c.blow_count.wrapping_add(1);
                            c.punch_far = a(far);
                            c.far_normal = a(way);
                            c.blow_landed = false;
                            c.blow_struck = 0;
                            c.freeze = 0.0;
                            c.lag = 0.0;
                            // Not a punch the pattern starts after the clamp began.
                            if kick {
                                say(inv, &mut c, Bark::Kick, head)?;
                            } else if combo {
                                say(inv, &mut c, Bark::Combo, head)?;
                            } else if !c.loosed && c.clamp.is_none() {
                                say(inv, &mut c, Bark::Punch, head)?;
                            }
                            play(inv, SFX_WINDUP, giant_pos)?;
                            if c.punch_open { play(inv, SFX_PORTAL_OPEN, far)?; }
                        }
                        c.set_part(Some(Part { mv, striking, t: 0.0, tel_dur: 0.0, beat_t: 0.0 }));
                    }
                }
                if striking {
                    // The strike's own onset.
                    match mv {
                        Move::Buck => {
                            buck(inv, scholar_pos, &giant)?;
                            play(inv, SFX_SNORT, giant_pos)?;
                        }
                        Move::Stomp => {
                            let feet = Vec2::new(giant_pos.x, hall.floor - WAVE_HALF.y);
                            let dir = if aim_now.x < giant_pos.x { -1.0 } else { 1.0 };
                            let start = feet.x + dir * giant_size.x * 0.5;
                            if let Some(slot) = c.wave_x.iter().position(Option::is_none) {
                                c.wave_x[slot] = Some(start);
                                c.wave_dir[slot] = dir;
                                c.wave_generation[slot] = c.wave_generation[slot].wrapping_add(1);
                            }
                            c.stomp_x = (aim_now.x + dir * STOMP_ROUTE_APPROACH)
                                .clamp(hall.left + 68.0, hall.right - 68.0);
                            let shoulders = ch::arms::Shoulders::of(duel_ledges, duel_back, saddle);
                            let offset = scholar_pos.x - saddle.x + dir * ch::arms::EDGE * 3.0;
                            let exit_offset = shoulders.nearest_place(offset, ch::arms::EDGE);
                            let exit_x = saddle.x + exit_offset;
                            let shoulder_y = shoulder_top(duel_ledges, duel_back, exit_x)
                                .map_or(saddle.y, |top| top - scholar_size.y * 0.5);
                            let head_clearance = (scholar_size.y * 0.5).max(ESCAPE_PORTAL_HALF) + 12.0;
                            c.stomp_upper = [exit_x, shoulder_y - head_clearance];
                            c.stomp_exit_side = shoulders.nearest(exit_offset).map_or(0.0, |side| {
                                let (lo, hi) = shoulders.span(side, 0.0);
                                let to_middle = (lo + hi) * 0.5 - exit_offset;
                                (to_middle / 65.0).clamp(-0.36, 0.36)
                            });
                            // The recovery pair is a road up too, and the two can cross.
                            if !c.recovery_pair && c.footing() != Footing::Recover {
                                c.stomp_route = Some(STOMP_ROUTE_S);
                            }
                            inv.submit::<CameraShakePort>(CameraShake { amplitude_px: 17.0 })?;
                            play(inv, SFX_STOMP, feet)?;
                            cues::cue(inv, cues::HEAVY_LANDING, feet, 0.9)?;
                        }
                        _ => {}
                    }
                }
            }
            c.last_remaining = remaining;
        }
    }

    // ── The giant's arms: on it, or in their lines ──
    if !c.loosed {
        // The turn to phase 2: an apple rain while the view widens, then the
        // clamp (`ch::arms::TURN`).
        if scholar.between_phases && c.phase_turn.is_none() && c.clamp.is_none() {
            c.phase_turn = Some(0.0);
            c.reflex = None;
            c.pull = None;
            c.wave_x.fill(None);
            begin_rain(inv, &mut c, &scholar, hall, giant_pos.x, aim_now)?;
            play(inv, SFX_CHARGE, head)?;
        }
        if c.phase_turn.is_some_and(|t| t + dt >= ch::arms::CLAMP_AT) && c.clamp.is_none() {
            c.clamp = Some(0.0);
            for fist in Fist::BOTH {
                play(inv, SFX_PORTAL_OPEN, shoulder(fist))?;
                play(inv, SFX_PORTAL_OPEN, stage.home(fist))?;
            }
            play(inv, SFX_SNORT, giant_pos)?;
            say(inv, &mut c, Bark::Clamp, head)?;
        }
        // A move of the free fists, with no clamp before it (a fight that
        // starts late): the arms are in their lines now.
        let skipped = c.clamp.is_none() && (scholar.enraged || live.is_some_and(|(mv, ..)| mv.frees_the_fists()));
        let through = c.clamp.is_some_and(|t| t + dt >= ch::arms::CLAMP_THROUGH);
        if skipped || through {
            c.loosed = true;
            // Each fist comes out of its line where it rests.
            c.latch_from = vec![a(stage.homes[0]), a(stage.homes[1])];
            c.last_pos = vec![None; 3];
            for fist in Fist::BOTH {
                spark(inv, stage.home(fist), GOLD, 16, 240.0)?;
            }
        }
    }
    // The turn's clock runs on through the clamp, past the moment the fists
    // are loose.
    if let Some(t) = c.phase_turn {
        let next = t + dt;
        if t < ch::arms::CLAMP_AT && next >= ch::arms::CLAMP_AT {
            c.rain_follow = 0.85;
        }
        c.phase_turn = (next < ch::arms::TURN).then_some(next);
    }
    if let Some(t) = c.clamp {
        if t < ch::arms::CLAMP_THROUGH && t + dt >= ch::arms::CLAMP_THROUGH {
            // The fists come through their side lines: the turn's punch.
            for fist in Fist::BOTH {
                play(inv, SFX_WHOOSH, stage.home(fist))?;
            }
        }
        if t < ch::arms::SNAP && t + dt >= ch::arms::SNAP {
            // The lines clamp shut on the arms: the giant's fists are its
            // own bodies from here. A flash at each seam, a heavy blow.
            for fist in Fist::BOTH {
                let wrist = stage.home(fist) - Vec2::new(fist.side() * ch::arms::WRIST_LINE, 0.0);
                spark(inv, shoulder(fist), GOLD, 30, 320.0)?;
                spark(inv, wrist, GOLD, 24, 280.0)?;
                effect(inv, FX_POWER, shoulder(fist), POWER_SCALE * 0.6, Vec2::X)?;
                effect(inv, FX_POWER, wrist, POWER_SCALE * 0.5, Vec2::X)?;
                play(inv, SFX_FLOOR, wrist)?;
            }
            inv.submit::<CameraShakePort>(CameraShake { amplitude_px: 30.0 })?;
            play(inv, SFX_LAND, giant_pos)?;
            play(inv, SFX_SNORT, giant_pos)?;
            say(inv, &mut c, Bark::Clamped, head)?;
        }
        c.clamp = (t + dt < ch::arms::CLAMP).then_some(t + dt);
    }
    let arms_on = !c.loosed;
    // A direct punch uses the same limb path and has no portal pair.
    let exit = c.active_exit();
    let blow = exit.and(c.blow_kind());
    let blow_limb = blow.map(blows::limb);
    c.punch_open &= exit.is_some();
    if let Some(blow_limb) = blow_limb.as_ref() {
        c.punch_near = a(from_giant(blow_limb.line));
        c.near_normal = [blow_limb.normal.x * turn, blow_limb.normal.y];
    }

    // ── The fists ──
    let part = c.part();
    let lead = fist_of_code(c.latch_lead).unwrap_or(Fist::Left);
    let cue = part.map(|p| Cue {
        mv: p.mv,
        striking: p.striking,
        t: p.t,
        dur: p.t + c.last_remaining,
        tel_dur: p.tel_dur,
        beat_t: p.beat_t,
        clock,
    });

    // The far line of a blow follows the player through the tell while the
    // pair is shut, then stays.
    if let (Some(exit), Some(_)) =
        (exit.filter(|_| c.punch_open), cue.as_ref().filter(|cue| blow_limb.as_ref().is_some_and(|limb| blows::tracking(cue, limb))))
    {
        let blow = blow.unwrap_or(Blow::Hammer);
        if let Some((far, way)) = blows::far_end(&stage, giant_pos, giant_size, blow, exit, c.blow_side, aim_now, turn) {
            c.punch_far = a(far);
            c.far_normal = a(way);
        }
    }
    // The pair eases open through the tell, and closed at the end.
    c.opening = cue
        .as_ref()
        .filter(|_| c.punch_open)
        .zip(c.blow_kind())
        .map_or(1.0, |(cue, blow)| blows::opening(cue, &blows::limb(blow)));
    // A blow that landed holds still.
    let advancing = c.freeze <= 0.0;
    if !advancing {
        c.freeze -= dt;
        c.lag += dt;
    }
    // The tell opens the pair. Only the strike drives the limb through it.
    let part_now = cue.as_ref().filter(|cue| cue.striking).zip(blow_limb.as_ref())
        .map(|(cue, limb)| blows::part(limb, cue.t - c.lag, cue.dur - cue.t));

    // ── The gnu's reflex: hurt its rider from its back and it throws you ──
    let hurt = c.last_health.is_some_and(|hp| scholar.health < hp);
    let hearts = c.last_health.map_or(0, |hp| hp - scholar.health);
    c.last_health = Some(scholar.health);
    c.reflex_cooldown = (c.reflex_cooldown - dt).max(0.0);
    let foe_on_back = scholar.target_body.is_some_and(|body| {
        let feet = body.position[1] + body.size[1] * 0.5;
        shoulder_top(duel_ledges, duel_back, body.position[0]).is_some_and(|top| (feet - top).abs() <= 5.0)
    });
    if foe_on_back && arms_on {
        say(inv, &mut c, Bark::Boarded, head)?;
    }
    // The fight on the back: the player is on it, or over it in a jump.
    let foe_over_back = duel_back.is_some_and(|[min_x, min_y, max_x, _]| {
        scholar.target_body.is_some_and(|body| {
            let feet = body.position[1] + body.size[1] * 0.5;
            let x = body.position[0];
            let top = shoulder_top(duel_ledges, duel_back, x).unwrap_or(min_y);
            (top - ch::arms::OVER_THE_BACK..=top + 4.0).contains(&feet) && (min_x..=max_x).contains(&x)
        })
    });
    if in_eureka && c.part().is_none_or(|part| part.mv != Move::Eureka) {
        c.off = Some(a(scholar_pos - saddle));
        c.air = [0.0, 0.0];
        c.escape_ready_at = c.clock;
        c.step_to(Footing::Recover);
    }
    let mut me = scholar_pos;
    let to_player = scholar.target_body.map(|body| v(body.position) - me);
    // The shoulders of the back, from the saddle: where he can stand. Over
    // the neck between them is no ground.
    let shoulders = ch::arms::Shoulders::of(duel_ledges, duel_back, saddle);
    c.full_health = c.full_health.max(scholar.health);
    // With its arms on it the giant lets him take blows, and throws at the
    // third. Each blow launches him away from it.
    let struck = hurt && foe_over_back && !c.escape_driving && c.footing() != Footing::Recover;
    if struck && !c.on_escort {
        c.back_blows += 1;
    }
    let throws = struck && !c.loosed && !c.on_escort && !scholar.between_phases
        && c.back_blows >= ch::arms::BLOWS_BEFORE_BUCK;
    if struck && !c.fighter_duel {
        if c.escape_t.is_some_and(|t| t < ESCAPE_TELL) {
            c.escape_t = None;
        }
        let away = if to_player.is_some_and(|to| to.x > 0.0) { -1.0 } else { 1.0 };
        let lost = 1.0 - scholar.health as f32 / c.full_health.max(1) as f32;
        c.off = Some(a(me - saddle));
        c.air = a(ch::arms::launch(away, c.back_blows.max(1), hearts, lost));
        c.step_to(Footing::Launched);
        spark(inv, me, GOLD, 10, 220.0)?;
    }
    if throws && c.reflex.is_none() && c.reflex_cooldown <= 0.0 {
        c.reflex = Some(0.0);
        c.back_blows = 0;
        play(inv, SFX_SNORT, giant_pos)?;
    }
    // ── He is a body on the back: the launch, the landing, the way back ──
    c.footing_t += dt;
    match (c.footing(), c.off.map(v)) {
        (Footing::Launched, Some(at)) => {
            let vel = v(c.air) + Vec2::new(0.0, ch::arms::GRAVITY * dt);
            let mut to = at + vel * dt;
            // The walls of the hall, and its floor.
            to.x = to.x.clamp(hall.left + scholar_size.x * 0.5 - saddle.x, hall.right - scholar_size.x * 0.5 - saddle.x);
            let floor = hall.floor - scholar_size.y * 0.5 - saddle.y;
            c.air = a(vel);
            let surface = shoulder_top(duel_ledges, duel_back, saddle.x + to.x)
                .map(|y| y - scholar_size.y * 0.5 - saddle.y);
            if let Some(surface) = surface.filter(|&surface| vel.y > 0.0 && at.y <= surface && to.y >= surface) {
                to.y = surface;
                c.air = [0.0, 0.0];
                c.step_to(Footing::Land);
                spark(inv, saddle + to + Vec2::new(0.0, scholar_size.y * 0.5), DUST, 8, 120.0)?;
            } else if vel.y > 0.0 && to.y >= ch::arms::RECOVER_UNDER.min(floor) {
                to.y = to.y.min(floor);
                c.air = [0.0, vel.y.min(RECOVERY_FALL_SPEED)];
                c.escape_ready_at = c.clock;
                c.step_to(Footing::Recover);
            }
            c.off = Some(a(to));
        }
        (Footing::Land, _) if c.footing_t >= ch::arms::LAND => c.step_to(Footing::Stand),
        (Footing::Recover, Some(at)) if !c.escape_driving => {
            let floor = hall.floor - scholar_size.y * 0.5 - saddle.y;
            c.air[1] = (c.air[1] + ch::arms::GRAVITY * dt).min(RECOVERY_FALL_SPEED);
            c.off = Some([at.x, (at.y + c.air[1] * dt).min(floor)]);
        }
        (Footing::Roll, Some(at)) => {
            c.off = Some([ch::arms::roll(c.path_from[0], c.path_to[0], c.footing_t), at.y]);
            if c.footing_t >= ch::arms::ROLL {
                c.step_to(Footing::Stand);
            }
        }
        (Footing::Home, Some(at)) => {
            let step = ch::arms::WALK * dt;
            if at.x.abs() <= step {
                c.off = None;
                c.step_to(Footing::Stand);
            } else {
                c.off = Some([at.x - at.x.signum() * step, at.y]);
            }
        }
        (Footing::Hop, Some(at)) => {
            let u = c.footing_t / c.path_len.max(0.01);
            let to = ch::arms::hop_across(v(c.path_from), v(c.path_to), u);
            c.air = a((to - at) / dt.max(1e-4));
            c.off = Some(a(to));
            if u >= 1.0 {
                c.air = [0.0, 0.0];
                c.step_to(Footing::Land);
                spark(inv, saddle + to + Vec2::new(0.0, scholar_size.y * 0.5), DUST, 6, 100.0)?;
            }
        }
        _ => {}
    }
    me = saddle + c.off.map_or(Vec2::ZERO, v);
    let to_player = scholar.target_body.map(|body| v(body.position) - me);
    let escape = if c.fighter_duel && !c.recovery_pair && c.escape_t.is_none() {
        false
    } else if c.recovery_pair || (c.footing() == Footing::Recover && c.escape_t.is_none()) {
        recover_through_portal(inv, &mut c, &scholar, &shoulders, duel_ledges, duel_back, saddle, hall, dt)?
    } else if c.part().is_some_and(|part| part.mv == Move::Eureka) && c.escape_t.is_none() {
        false
    } else {
        shoulder_escape(inv, &mut c, &giant, escort.as_ref(), &scholar, &shoulders, primary_saddle, saddle, foe_over_back, dt)?
    };
    let saddle = escort_saddle.filter(|_| c.on_escort).unwrap_or(primary_saddle);
    let on_his_feet = matches!(c.footing(), Footing::Stand | Footing::Walk);
    // The move the player plays, and whether he is near enough for it to
    // be a blow at him.
    let foe_swing = scholar.target_body.and_then(|body| body.swing);
    let foe_near = to_player.is_some_and(|to| to.x.abs() <= ch::arms::REACT_REACH && to.y.abs() <= ch::arms::REACT_REACH * 0.6);
    let options = duel_options(inv)?;
    // ── The duel: with the player on the back, he fights ──
    let was_dueling = c.dueling;
    let can_duel = c.clamp.is_none() && !scholar.between_phases && arriving.is_none()
        && c.part().is_none_or(|part| part.mv != Move::Eureka);
    // Let the body finish its attack if the target leaves the shoulder.
    let finishing = can_duel && was_dueling && options.committed && !escape && c.reflex.is_none()
        && (on_his_feet || matches!(c.footing(), Footing::Hop | Footing::Land));
    c.dueling = can_duel && (foe_over_back || finishing);
    // After the clamp the shared fighter controls the scholar, in Phase 2 and
    // in the enrage. The conductor takes him back only for a scripted beat:
    // the clamp, the call, his arrival, eureka, the giant's buck, a scripted
    // return to the giant and the finale.
    let fighter_duel = c.loosed && can_duel && !escape && c.reflex.is_none() && !scholar.driven;
    let was_fighter = c.fighter_duel;
    let entering_duel = (foe_over_back || foe_near)
        && matches!(c.footing(), Footing::Stand | Footing::Walk | Footing::Land);
    c.fighter_duel = fighter_duel && (c.fighter_duel_started || entering_duel);
    c.fighter_duel_started |= c.fighter_duel;
    // A fighter on the hall floor fights a foe that is on the floor near him.
    // Otherwise he returns to the giant through a portal pair that stays open
    // for a pursuer.
    let on_hall_floor = scholar.position[1] + scholar_size.y * 0.5 >= hall.floor - 6.0;
    let foe_on_floor_near = scholar.target_body.is_some_and(|body| {
        body.position[1] + body.size[1] * 0.5 >= hall.floor - 40.0
            && (body.position[0] - scholar.position[0]).abs() <= FLOOR_FIGHT_REACH
    });
    c.stranded = if c.fighter_duel && on_hall_floor && !foe_on_floor_near { c.stranded + dt } else { 0.0 };
    // A stomp's route up can cross the recovery pair, and then the pair fizzles:
    // he waits until the route is closed.
    if c.stranded >= STRANDED_S && c.stomp_route.is_none() && !shoulders.0.is_empty() {
        c.fighter_duel = false;
        c.stranded = 0.0;
        c.off = Some(a(scholar_pos - saddle));
        c.air = [0.0, 0.0];
        c.escape_ready_at = c.clock;
        c.step_to(Footing::Recover);
    }
    if was_fighter || c.fighter_duel {
        c.off = Some(a(scholar_pos - saddle));
    }
    // He reads a blow that comes: with no move of his own, his book goes up
    // and stays up until the blow is over.
    let reads = c.dueling
        && !escape
        && on_his_feet
        && c.reflex.is_none()
        && c.duel_move == 0
        && options.incoming
        && foe_swing.is_some_and(|s| s.since >= ch::arms::REACT);
    if c.fighter_duel {
        c.dueling = foe_over_back || foe_near || options.committed;
        c.duel_move = 0;
        c.duel_wait = ch::arms::DUEL_READY;
    } else if finishing && c.footing() == Footing::Land {
        c.duel_wait -= dt;
    } else if c.dueling && c.footing() == Footing::Hop && c.reflex.is_none() && !escape {
        if c.duel_move == 0 && c.footing_t >= 0.10 && options.air != 0 {
            c.duel_move = options.air;
            c.duel_turn = c.duel_turn.wrapping_add(1);
        }
        c.duel_wait = ch::arms::DUEL_READY;
    } else if escape {
        c.duel_move = 0;
        c.duel_wait = ch::arms::DUEL_READY;
    } else if !c.dueling || !on_his_feet || c.reflex.is_some() {
        // No player on the back, or he is in the air, or the giant throws:
        // no move.
        c.duel_move = 0;
        if c.footing() != Footing::Roll {
            c.duel_wait = c.duel_wait.max(if c.dueling { ch::arms::DUEL_STAGGER } else { ch::arms::DUEL_READY });
        }
        if c.footing() == Footing::Walk {
            c.step_to(Footing::Stand);
        }
        // The fight on the back is over: he goes to his saddle.
        let over = c.clamp.is_some() || c.footing_t >= ch::arms::HOME_AFTER;
        if !c.dueling && c.footing() == Footing::Stand && over
            && c.off.is_some_and(|at| shoulders.under(at[0]).is_some_and(|side| shoulders.under(0.0) == Some(side)))
        {
            c.step_to(Footing::Home);
        }
    } else {
        if reads {
            // He does not start a move into a blow he reads.
            c.duel_wait = c.duel_wait.max(dt * 1.5);
        }
        c.duel_wait -= dt;
        let playing = (c.duel_move as usize).checked_sub(1);
        let since = playing.and_then(|i| ch::arms::DUEL_MOVES.get(i)).map_or(0.0, |(_, gap, _)| gap - c.duel_wait);
        // The player's blow is over and he is still in it: he strikes now,
        // if his own move and the time to punish it are over.
        let closed = playing.and_then(|i| ch::arms::DUEL_MOVES.get(i)).is_none_or(|(_, _, open)| since >= *open);
        let missed = foe_swing.is_some_and(|s| !s.live && s.hurts_in <= 0.0 && s.ends_in >= ch::arms::PUNISH_LEAST);
        if !options.committed && closed && missed && foe_near {
            c.duel_wait = 0.0;
        }
        // The dash attack: he slides on, the way he ran.
        if playing == Some(ch::arms::DASH_ATTACK) && since < ch::arms::DASH_SLIDE + dt {
            let u = ch::ease(since / ch::arms::DASH_SLIDE);
            c.off = Some([c.path_from[0] + (c.path_to[0] - c.path_from[0]) * u, c.path_from[1]]);
        }
        if !options.committed && c.duel_wait <= 0.0 {
            let here = c.off.map_or(Vec2::ZERO, v);
            let turn = c.duel_turn;
            match to_player {
                // The player is at his elbow: he rolls through him.
                Some(to) if ch::arms::duel_rolls(to, turn) => {
                    // A roll stays on his shoulder.
                    let (low, high) = shoulders.nearest(here.x).map_or((here.x, here.x), |i| shoulders.span(i, ch::arms::EDGE));
                    let past = here.x + to.x + to.x.signum() * ch::arms::ROLL_PAST;
                    // With no room behind the player, he rolls away from him.
                    let away = here.x - to.x.signum() * 2.0 * ch::arms::ROLL_PAST;
                    let goal = if (low..=high).contains(&past) { past } else { away.clamp(low, high) };
                    c.off = Some(a(here));
                    c.path_from = a(here);
                    c.path_to = [goal, 0.0];
                    c.duel_move = 0;
                    c.duel_turn = turn.wrapping_add(1);
                    c.duel_wait = ch::arms::ROLL_THEN;
                    c.step_to(Footing::Roll);
                }
                Some(to) => match options.ground.checked_sub(1).map(|index| index as usize) {
                    Some(choice) => {
                        c.duel_move = choice as u32 + 1;
                        c.duel_turn = turn.wrapping_add(1);
                        c.duel_wait = ch::arms::DUEL_MOVES[choice].1;
                        if c.footing() == Footing::Walk {
                            c.step_to(Footing::Stand);
                        }
                    }
                    None if options.protected && foe_near => {
                        c.duel_move = 0;
                        c.duel_wait = dt;
                        if c.footing() == Footing::Walk {
                            c.step_to(Footing::Stand);
                        }
                    }
                    // He ran, and the player is near: he strikes out of the run.
                    None if c.footing() == Footing::Walk
                        && c.air[0].abs() > ch::arms::WALK * dt * 1.5
                        && to.x.abs() <= ch::arms::DASH_ATTACK_FROM =>
                    {
                        c.duel_move = ch::arms::DASH_ATTACK as u32 + 1;
                        c.duel_turn = turn.wrapping_add(1);
                        c.duel_wait = ch::arms::DUEL_MOVES[ch::arms::DASH_ATTACK].1;
                        let to_x = here.x + to.x - to.x.signum() * ch::arms::DASH_SLIDE_TO;
                        c.path_from = a(here);
                        let (low, high) = shoulders.nearest(here.x).map_or((here.x, here.x), |i| shoulders.span(i, ch::arms::EDGE));
                        c.path_to = [to_x.clamp(low, high), here.y];
                        c.step_to(Footing::Stand);
                    }
                    // Out of his reach: he goes to the player.
                    None => {
                        c.duel_move = 0;
                        c.duel_wait = 0.0;
                        // A run that started is a run to its end.
                        let ran = c.footing() == Footing::Walk && c.air[0].abs() > ch::arms::WALK * dt * 1.5;
                        let speed = if ran || to.x.abs() > ch::arms::RUN_FROM { ch::arms::RUN } else { ch::arms::WALK };
                        let mine = shoulders.nearest(here.x);
                        let (low, high) = mine.map_or((here.x, here.x), |i| shoulders.span(i, ch::arms::EDGE));
                        let x = (here.x + to.x.signum() * speed * dt).clamp(low, high);
                        // The player is on the other shoulder and he is at
                        // the end of his: he hops over the neck to it.
                        let theirs = shoulders.under(here.x + to.x).filter(|theirs| Some(*theirs) != mine);
                        let at_end = (x - here.x).abs() < 1e-3 && ((to.x < 0.0 && x <= low + 1e-3) || (to.x > 0.0 && x >= high - 1e-3));
                        if let (Some(theirs), true) = (theirs, at_end) {
                            let (lo, hi) = shoulders.span(theirs, ch::arms::EDGE);
                            let land = if to.x < 0.0 { hi } else { lo };
                            c.off = Some(a(here));
                            c.path_from = a(here);
                            c.path_to = [land, here.y];
                            c.path_len = ch::arms::HOP_ACROSS;
                            c.duel_move = 0;
                            c.air = [0.0, 0.0];
                            c.step_to(Footing::Hop);
                        } else {
                            c.air = [x - here.x, 0.0];
                            c.off = Some([x, here.y]);
                            if c.footing() != Footing::Walk {
                                c.step_to(Footing::Walk);
                            }
                        }
                    }
                },
                None => {
                    c.duel_move = 0;
                    c.duel_wait = 0.15;
                }
            }
        }
        if c.footing() == Footing::Stand {
            // He stands in the fight: this is not the wait for the way home.
            c.footing_t = 0.0;
        }
    }
    // After his move and the time to punish it, his book is up until he
    // chooses again; and in the middle of a roll.
    let rolls_safe = c.footing() == Footing::Roll && (ch::arms::ROLL_SAFE.0..ch::arms::ROLL_SAFE.1).contains(&c.footing_t);
    c.guard = !c.fighter_duel && (rolls_safe
        || reads
        || (c.dueling
            && on_his_feet
            && !options.committed
            && c.reflex.is_none()
            && !escape
            && (c.duel_move as usize).checked_sub(1).and_then(|i| ch::arms::DUEL_MOVES.get(i)).is_some_and(|(_, gap, open)| gap - c.duel_wait >= *open)));
    inv.submit::<BossGuardPort>(BossGuard { guarded: c.guard })?;
    // The duel cut a punch short: the giant takes its arm back.
    if c.dueling && !was_dueling && previous.is_some_and(|p| matches!(p.mv, Move::PortalPunch | Move::PortalKick) && p.striking) {
        c.pull = Some(0.0);
    }
    if let Some(t) = c.pull {
        let recover = blows::limb(c.blow_kind().unwrap_or(Blow::Hammer)).recover;
        c.pull = (t + dt < recover).then_some(t + dt);
    }
    // Where he is when he is not in his saddle, and his speed there.
    let shoulder_pose = (c.off.is_some() || c.on_escort).then(|| {
        let mut at = saddle + v(c.off.unwrap_or_default());
        if matches!(c.footing(), Footing::Stand | Footing::Walk | Footing::Land | Footing::Roll | Footing::Home) {
            let (back, ledges) = escort.as_ref().filter(|_| c.on_escort)
                .map_or((giant.back, giant.ledges.as_slice()), |back| (Some(back.back), back.ledges.as_slice()));
            if let Some(top) = shoulder_top(ledges, back, at.x) {
                at.y = top - scholar_size.y * 0.5;
            }
        }
        at
    });
    let shoulder_vel = match c.footing() {
        Footing::Launched | Footing::Hop => c.air,
        _ => [0.0, 0.0],
    };
    if let Some(t) = c.reflex {
        let next = t + dt;
        if t < REFLEX_TELL && next >= REFLEX_TELL {
            // The throw rides him where he is: on a shoulder, or between them.
            buck(inv, shoulder_pose.unwrap_or(scholar_pos), &giant)?;
        }
        c.reflex = (next < REFLEX_LEN).then_some(next);
        if c.reflex.is_none() {
            c.reflex_cooldown = REFLEX_COOLDOWN;
        }
    }

    // ── Phase 3: he calls the giant's sequel ──
    let launch_t = call(inv, &mut c, &scholar, dt)?;

    // ── The giant walks between its blows, and looks round at its back ──
    // Anywhere on it (its back, the slope, a horn): it does not walk from
    // under him.
    let foe_on_giant = scholar.target_body.is_some_and(|body| {
        let feet = body.position[1] + body.size[1] * 0.5;
        (body.position[0] - giant_pos.x).abs() < giant_size.x * 0.5 + 20.0 && feet < hall.floor - 40.0
    });
    let free = cue.is_none()
        && c.reflex.is_none()
        && c.clamp.is_none()
        && c.escape_t.is_none()
        && c.footing() != Footing::Recover
        && c.stomp_route.is_none()
        && !c.dueling
        && c.pull.is_none()
        && !foe_on_giant
        && launch_t.is_none()
        && arriving.is_none();
    c.walk_wait = (c.walk_wait - dt).max(0.0);
    if free && c.walk_to.is_none() && c.walk_wait <= 0.0 {
        c.walk_to = ch::stride::mark(giant_pos.x, giant_size.x * 0.5, aim_now.x, hall.left, hall.right);
        c.walk_t = 0.0;
        c.stride = 0.0;
    }
    let giant_vel = v(giant.velocity);
    c.stride += giant_vel.x.abs() * dt / ch::stride::SPEED;
    // After its walk it slides to a stop; it is drawn walking until it stands.
    let sliding = giant_vel.x.abs() > ch::stride::STANDING;
    if let Some(to) = c.walk_to {
        // It stops at its mark, when a beat begins, or when it cannot get there.
        if !free || (giant_pos.x - to).abs() <= ch::stride::ARRIVED || c.walk_t > ch::stride::STEP / ch::stride::SPEED * 2.0 {
            c.walk_to = None;
            c.walk_wait = ch::stride::PAUSE;
        }
    }
    match c.walk_to {
        Some(to) => {
            c.walk_t += dt;
            inv.submit::<MountWalkPort>(MountWalk { to_x: to, speed: ch::stride::SPEED })?;
        }
        None => inv.submit::<MountWalkPort>(MountWalk { to_x: giant_pos.x, speed: 0.0 })?,
    }
    c.look_t = if foe_on_back { c.look_t + dt } else { 0.0 };

    // ── What he and the gnu are drawn as ──
    let t = c.footing_t;
    match (c.clamp, c.footing()) {
        _ if c.fighter_duel => draw(inv, DrawnPart::Body, None)?,
        // He comes in and leaps onto the shoulders.
        _ if arriving.is_some() => draw(inv, DrawnPart::Body, Some(ch::arrival::scholar_rows(arriving.unwrap_or(0.0))))?,
        // He calls GNU2.
        _ if launch_t.is_some() => draw(inv, DrawnPart::Body, Some(ch::call::scholar_rows(launch_t.unwrap_or(0.0))))?,
        // A blow launched him: he is thrown, then he tumbles.
        _ if c.recovery_pair && c.escape_driving && (c.recovery_fall || c.escape_crossed) =>
            draw(inv, DrawnPart::Body, Some((&["fall", "boss_tumble"], t, true)))?,
        _ if escape && c.escape_driving => draw(inv, DrawnPart::Body, Some((&["run", "walk"], clock, true)))?,
        _ if escape => draw(inv, DrawnPart::Body, Some((&["invoke", "brace"], c.escape_t.unwrap_or_default(), false)))?,
        (_, Footing::Launched) if t < ch::arms::LAUNCH_ROW => draw(inv, DrawnPart::Body, Some((&["launch", "hit_heavy", "hit"], t, false)))?,
        (_, Footing::Launched) => draw(inv, DrawnPart::Body, Some((&["fall", "boss_tumble"], t - ch::arms::LAUNCH_ROW, true)))?,
        (_, Footing::Land) => draw(inv, DrawnPart::Body, Some((&["land", "brace"], t, false)))?,
        (_, Footing::Recover) => draw(inv, DrawnPart::Body, Some((&["fall", "brace"], t, false)))?,
        (_, Footing::Roll) => draw(inv, DrawnPart::Body, Some((&["roll", "spot_dodge", "brace"], t, false)))?,
        // He hops over the neck: up, then down onto the other shoulder.
        (_, Footing::Hop) if t < c.path_len * 0.5 => draw(inv, DrawnPart::Body, Some((&["jump", "launch", "special_up"], t, false)))?,
        (_, Footing::Hop) => draw(inv, DrawnPart::Body, Some((&["fall", "jump"], t - c.path_len * 0.5, true)))?,
        // He goes to his saddle.
        (_, Footing::Home) => draw(inv, DrawnPart::Body, Some((&["walk", "idle"], t, true)))?,
        // The turn's rain is his spell.
        (None, _) if c.phase_turn.is_some_and(|t| t < ch::arms::CLAMP_AT) => draw(inv, DrawnPart::Body, Some((&["invoke"], c.phase_turn.unwrap_or(0.0), false)))?,
        // He calls the two lines that take the arms, and closes them.
        (Some(t), _) if t < ch::arms::SNAP => draw(inv, DrawnPart::Body, Some((&["invoke"], t, false)))?,
        (_, Footing::Walk) if c.air[0].abs() > ch::arms::WALK * dt * 1.5 => draw(inv, DrawnPart::Body, Some((&["run", "walk", "idle"], clock, true)))?,
        (_, Footing::Walk) => draw(inv, DrawnPart::Body, Some((&["walk", "idle"], clock, true)))?,
        // His book is up.
        _ if c.guard => draw(inv, DrawnPart::Body, Some((&["shield_hold", "brace"], clock, true)))?,
        // His stance in the fight.
        _ if c.dueling && cue.is_none() => draw(inv, DrawnPart::Body, Some((&["idle"], clock, true)))?,
        _ => draw(inv, DrawnPart::Body, ch::rows::scholar(cue.as_ref()))?,
    }
    let blow_row = blow.zip(cue.as_ref()).map(|(blow, cue)| blows::gnu(blow, arms_on, cue, part_now));
    let mut resting = false;
    match (c.reflex, c.clamp) {
        // He comes in: it looks round at him, and roars when he is up.
        _ if arriving.is_some() => draw(inv, DrawnPart::Mount, Some(ch::arrival::gnu_rows(arriving.unwrap_or(0.0), arms_on)))?,
        // The call: it roars for its sequel.
        _ if launch_t.is_some() => draw(inv, DrawnPart::Mount, Some(ch::call::gnu_rows(launch_t.unwrap_or(0.0), arms_on)))?,
        // The reflex rears and bucks, whatever his fists are doing.
        (Some(t), _) if arms_on => draw(inv, DrawnPart::Mount, Some((&["armed_buck", "buck"], t, false)))?,
        (Some(t), _) => draw(inv, DrawnPart::Mount, Some((&["buck"], t, false)))?,
        // The turn's rain: it roars while the apples fall.
        (None, None) if c.phase_turn.is_some_and(|t| t < ch::arms::CLAMP_AT) => draw(inv, DrawnPart::Mount, Some(ch::call::gnu_rows(c.phase_turn.unwrap_or(0.0), arms_on)))?,
        (None, Some(t)) if t < ch::arms::CLAMP_TELL => draw(inv, DrawnPart::Mount, Some((&["armed_rest"], t, false)))?,
        (None, Some(t)) if t < ch::arms::CLAMP_THROUGH => draw(inv, DrawnPart::Mount, Some((&["clamp"], t - ch::arms::CLAMP_TELL, false)))?,
        (None, Some(t)) if t < ch::arms::SNAP => draw(inv, DrawnPart::Mount, Some((&["rest"], 0.0, false)))?,
        // The lines closed on its arms: it flinches.
        (None, Some(t)) => draw(inv, DrawnPart::Mount, Some((&["hit"], t - ch::arms::SNAP, false)))?,
        // A blow through the pair: its tell, its strike, its hold, its way back.
        (None, None) if blow_row.is_some() => draw(inv, DrawnPart::Mount, blow_row)?,
        // It walks: forward the way its art faces, or back. Its hooves step
        // with the distance it covers (`stride`), not the time it walks.
        (None, None) if c.walk_to.is_some() || (sliding && cue.is_none()) => {
            let heading = c.walk_to.map_or(giant_vel.x, |to| to - giant_pos.x);
            let forward = heading * turn > 0.0;
            draw(inv, DrawnPart::Mount, Some((ch::stride::rows(forward, arms_on), c.stride, true)))?
        }
        // The player on its back: it looks round at him.
        (None, None) if c.look_t > 0.0 && cue.is_none() => {
            draw(inv, DrawnPart::Mount, Some((ch::stride::look_back(arms_on), c.look_t, false)))?
        }
        (None, None) if arms_on => match c.pull.filter(|_| cue.is_none()) {
            Some(t) => {
                let blow = c.blow_kind().unwrap_or(Blow::Hammer);
                draw(inv, DrawnPart::Mount, Some((blows::rows(blow, true)[3], t, false)))?
            }
            None => {
                resting = !cue.as_ref().is_some_and(|cue| cue.mv == Move::Buck && cue.striking);
                draw(inv, DrawnPart::Mount, Some(ch::arms::gnu(cue.as_ref(), c.rest_t)))?
            }
        },
        (None, None) => draw(inv, DrawnPart::Mount, ch::rows::gnu(cue.as_ref()))?,
    }
    c.rest_t = if resting { c.rest_t + dt } else { 0.0 };
    let mut poses = [Pose::idle(Vec2::ZERO); 2];
    for fist in Fist::BOTH {
        let i = fist.index();
        if let Some(cue) = cue.as_ref() {
            if ch::tracking(cue, lead, fist) {
                let to = aim_now - v(c.aims[i]);
                let step = ch::demonstrate::TRACK_SPEED * dt;
                c.aims[i] = a(v(c.aims[i]) + if to.length() <= step { to } else { to.normalize() * step });
            }
        }
        let latch = Latch { aim: v(c.aims[i]), ..c.latch() };
        // The turn's punch: the fist drives out of its side line and the
        // clamp yanks it back.
        if let Some(t) = c.clamp.filter(|_| c.loosed) {
            let home = stage.home(fist);
            poses[i] = Pose { pos: home + Vec2::new(fist.side() * ch::arms::punch_out(t), 0.0),
                harmful: ch::arms::punching_out(t), stuck: false };
            continue;
        }
        poses[i] = match cue.as_ref() {
            Some(cue) => ch::perform(&stage, &latch, fist, cue),
            None => {
                let home = ch::idle(&stage, fist, clock).pos;
                let ease = ch::ease(c.resting / 0.6);
                Pose::idle(latch.from[i] + (home - latch.from[i]) * ease)
            }
        };
    }

    // ── The limbs on the giant: its fists while its arms are on it, and its hoof ──
    // The giant's picture draws each whole, its arm or its leg too; the limb's
    // body is where its fist (its hoof) is, posed as if there were no portal:
    // past the near line while the limb is in it, and the pair carries the
    // body, its strike and the giant's picture of it to the far line
    // (`docs/systems/portals.md`). A limb that
    // is not on its way through waits inside the giant. Its own sheet draws
    // nothing. The limbs carry the strike through the pair.
    let near = v(c.punch_near);
    let way = v(c.far_normal);
    // The tell's last pull: a star where the limb will come out.
    if let (Some(cue), Some(_)) = (cue.as_ref().filter(|cue| !cue.striking), blow) {
        if !c.glinted && blows::tell(cue) >= blows::HITCH_AT {
            c.glinted = true;
            effect(inv, FX_GLINT, v(c.punch_far), GLINT_SCALE, way)?;
        }
    }
    let mut quake_at = None;
    let inward = -v(c.near_normal);
    let mut on_giant: Vec<(usize, &str, f32)> =
        Fist::BOTH.into_iter().filter(|_| arms_on).map(|fist| (fist.index(), FIST_SLOTS[fist.index()], fist.side())).collect();
    on_giant.push((HOOF, blows::HOOF, 1.0));
    for (i, slot, facing) in on_giant {
        let Some(body) = giant.limbs.iter().find(|l| l.slot == slot) else {
            continue;
        };
        let driven = blow_limb.as_ref().filter(|l| l.slot == slot).zip(part_now);
        let depth = driven.and_then(|(l, part)| blows::depth(l, part));
        // A limb setting out from inside the giant first comes to the near
        // line on its axis, whole on this side of it. Its body is swept to
        // the pose, and a sweep that crossed the plane off the axis would
        // meet a rim of the opening, which is solid, and stay there.
        let (pos, vel) = blows::limb_path(near, inward, v(body.size), giant_pos, depth, c.last_pos[i].map(v), dt);
        inv.submit::<LimbPosePort>(LimbPose { slot: slot.into(), hold: Some(LimbHold { position: a(pos), velocity: a(vel), facing, stowed: depth.is_none() }) })?;
        draw(inv, DrawnPart::Limb(slot.into()), Some(ch::arms::NO_FIST))?;
        inv.submit::<LimbOpeningPort>(LimbOpening { slot: slot.into(), open: false })?;
        match driven.filter(|(l, part)| blows::hurts(l, *part)) {
            Some((l, part)) => {
                if !c.armed[i] {
                    c.armed[i] = true;
                    c.armed_at[i] = clock;
                    c.fist_generation[i] = c.fist_generation[i].wrapping_add(1);
                    // The arm on his own side of the pair hurts too: a body
                    // on his back that the arm swings through is struck.
                    if let Some(&fist) = Fist::BOTH.get(i) {
                        let left = blows::strike_time(l, part).map_or(l.hold, |t| l.strike + l.hold - t);
                        arm_sweep(inv, scholar_pos, shoulder(fist), near, l, left.max(dt))?;
                    }
                }
                // The limb carries its strike: where it is through the pair,
                // the strike hurts there.
                inv.submit::<LimbStrikePort>(LimbStrike {
                    slot: slot.into(),
                    generation: c.fist_generation[i],
                    half_extent: a(l.strike_half),
                    damage: l.damage,
                    knockback: l.knockback,
                    hit_sfx: Some(if blow == Some(Blow::Kick) { SFX_HOOF } else { SFX_LAND }.into()),
                })?;
            }
            None => c.armed[i] = false,
        }
        if let (Some((l, part)), Some(kind)) = (driven, blow) {
            // The lines of speed as it comes out of the far line.
            if let blows::Part::Strike(t) = part {
                if advancing && blows::comes_through(l, t - dt, t) {
                    effect(inv, FX_STREAK, v(c.punch_far), STREAK_SCALE, way)?;
                    play(inv, SFX_WHOOSH, v(c.punch_far))?;
                }
            }
            if let Some(arm) = kind.arm() {
                // An arm's blow ends now (or later): the next blow soon after
                // is the other arm's.
                c.last_arm = arm.code();
                c.last_blow_end = clock;
            }
            quake_at = impact(inv, &mut c, l, part, kind, body, hall.floor)?;
        }
        if i < 2 {
            poses[i] = Pose::idle(pos);
            c.last_stuck[i] = false;
        }
        // Only a driven limb has a place to move from: one at rest sits in the
        // giant, and its first driven tick is a placement, not travel. Read as
        // travel it is a velocity of the whole jump in a tick, and a body
        // drawn ahead of its tick is drawn that far past where it is.
        c.last_pos[i] = depth.map(|_| a(pos));
    }
    // Hurt, he puts more into the hammer: it sends a shock along the floor
    // each way, as the giant's stomp does.
    let worn = scholar.health as f32 <= c.full_health.max(1) as f32 * QUAKE_UNDER;
    if let Some(at) = quake_at.filter(|_| worn) {
        for dir in [-1.0, 1.0] {
            let Some(slot) = c.wave_x.iter().position(Option::is_none) else {
                break;
            };
            c.wave_x[slot] = Some(at.x + dir * blows::limb(Blow::Hammer).strike_half.x);
            c.wave_dir[slot] = dir;
            c.wave_generation[slot] = c.wave_generation[slot].wrapping_add(1);
        }
    }

    // ── The fists that are bodies of their own ──
    for fist in Fist::BOTH.into_iter().filter(|_| !arms_on) {
        let i = fist.index();
        let pose = poses[i];
        let Some(body) = limb(fist) else {
            continue;
        };
        let slot = FIST_SLOTS[i].to_string();
        let vel = c.last_pos[i].map_or(Vec2::ZERO, |last| (pose.pos - v(last)) / dt);
        // Chirality by anatomy: the sheet draws the fist wrist-left,
        // knuckles-right. The right fist is drawn as authored and the left as
        // its mirror, whichever side of the gnu a move carries it to.
        inv.submit::<LimbPosePort>(LimbPose {
            slot: slot.clone(),
            hold: Some(LimbHold { position: a(pose.pos), velocity: a(vel), facing: fist.side(), stowed: false }),
        })?;
        draw(inv, fist_part(fist), Some(ch::rows::fist(&pose, clock)))?;

        let landed = pose.stuck && !(c.last_pos[i].is_some() && c.last_stuck[i]);
        inv.submit::<LimbOpeningPort>(LimbOpening { slot, open: false })?;

        // Its hit volume.
        if pose.harmful {
            if !c.armed[i] || clock - c.armed_at[i] >= REARM {
                c.armed[i] = true;
                c.armed_at[i] = clock;
                c.fist_generation[i] = c.fist_generation[i].wrapping_add(1);
            }
            inv.submit::<HeldDamageBoxPort>(HeldDamageBox {
                slot: FIST_BOX_SLOT + i as u32,
                generation: c.fist_generation[i],
                center: a(pose.pos),
                half_extent: a(v(body.size) * 0.5 * FIST_HIT_SCALE),
                damage: FIST_DAMAGE,
                knockback: FIST_KNOCKBACK,
                lifetime_s: REARM + 0.5,
            })?;
        } else {
            c.armed[i] = false;
        }

        // Impact.
        if landed {
            let at = Vec2::new(pose.pos.x, hall.floor);
            let heavy = pose.harmful;
            cues::cue(inv, cues::HEAVY_LANDING, at, if heavy { 0.8 } else { 0.35 })?;
            if heavy {
                play(inv, SFX_STOMP, at)?;
            }
        }
        c.last_pos[i] = Some(a(pose.pos));
        c.last_stuck[i] = pose.stuck;
    }

    // ── The lines that are a look: one at each shoulder, one behind each wrist ──
    let shoulders = c.loosed || c.clamp.is_some();
    // When he is dazed his spell has no hold: the lines come open, and flicker.
    let dazed = cue.as_ref().is_some_and(|cue| {
        cue.mv == Move::Eureka && cue.striking && ch::eureka::part(cue.t) == ch::eureka::Part::Dazed
    });
    let tight = ch::arms::tight(c.clamp) - if dazed { ch::arms::dazed_slack(clock) } else { 0.0 };
    for fist in Fist::BOTH {
        let i = fist.index();
        let open = c.clamp.map_or(1.0, |t| ch::ease(t / (ch::arms::CLAMP_TELL * 0.8)));
        c.line_half[i] = open * (ch::arms::SHOULDER_WIDE + (ch::arms::SHOULDER_TIGHT - ch::arms::SHOULDER_WIDE) * tight);
        c.line_half[2 + i] = open * (ch::arms::WRIST_WIDE + (ch::arms::WRIST_TIGHT - ch::arms::WRIST_WIDE) * tight);
        c.lines[i] = shoulders.then(|| a(shoulder(fist)));
        // The wrist of a fist is on the side of it that is not its own side.
        let fist_pos = if c.loosed { poses[i].pos } else { stage.home(fist) };
        let wrist = fist_pos - Vec2::new(fist.side() * ch::arms::WRIST_LINE, 0.0);
        c.lines[2 + i] = (shoulders && limb(fist).is_some()).then(|| a(wrist));
    }

    // ── Telegraph ink ──
    if let (Some(cue), true) = (cue.as_ref(), ticks % 3 == 0) {
        ink(inv, &c, cue, lead, &stage, &poses, fist_size)?;
    }
    // The cradle's clack.
    if let Some(cue) = cue.as_ref() {
        if cue.mv == Move::Cradle && cue.striking && ch::cradle::clacks((cue.t - dt).max(0.0), cue.t, cue.dur) {
            let at = (poses[0].pos + poses[1].pos) * 0.5;
            spark(inv, at, GOLD, 14, 260.0)?;
            play(inv, SFX_STOMP, at)?;
        }
    }

    // ── His arrival: from the ledge by the top door to the saddle ──
    if let Some(t) = arriving {
        let half_h = scholar_size.y * 0.5;
        let ledge = Vec2::new(hall.left + ch::arrival::LEDGE_IN, hall.floor - ch::arrival::LEDGE_OVER_FLOOR - half_h);
        let before = t - dt;
        if before < ch::arrival::STAND && t >= ch::arrival::STAND * 0.2 && before < ch::arrival::STAND * 0.2 {
            inv.submit::<SpeechBubblePort>(SpeechBubble {
                at: a(ledge - Vec2::new(0.0, half_h + 30.0)),
                text: "You'll not catch me! GNU, ARISE!".to_string(),
            })?;
        }
        let landed_at = ch::arrival::STAND + ch::arrival::LEAP;
        if before < landed_at && t >= landed_at {
            effect(inv, FX_POWER, saddle, POWER_SCALE, Vec2::X)?;
            inv.submit::<CameraShakePort>(CameraShake { amplitude_px: 22.0 })?;
            play(inv, SFX_CHARGE, saddle)?;
            play(inv, SFX_SNORT, giant_pos)?;
            cues::cue(inv, cues::HEAVY_PUSH, saddle + Vec2::new(0.0, half_h), 1.0)?;
            inv.submit::<SpeechBubblePort>(SpeechBubble {
                at: a(saddle - Vec2::new(0.0, half_h + 30.0)),
                text: "Behold: the shoulders of a GIANT!".to_string(),
            })?;
        }
        match ch::arrival::place(t, ledge, saddle) {
            Some(at) => {
                inv.submit::<ConductedPosePort>(ConductedPose {
                    pose: Some(BodyPose { position: a(at), velocity: [0.0, 0.0] }),
                    side: None,
                })?;
                c.posed = true;
            }
            None if c.posed => {
                inv.submit::<ConductedPosePort>(ConductedPose { pose: None, side: None })?;
                c.posed = false;
            }
            None => {}
        }
    }
    // ── Eureka: the scholar himself leaves the saddle ──
    match cue.filter(|cue| cue.mv == Move::Eureka && cue.striking && arriving.is_none()) {
        Some(cue) => {
            let head = saddle - Vec2::new(0.0, scholar_size.y * 0.5);
            match ch::eureka::part(cue.t) {
                ch::eureka::Part::AppleFalling(f) => {
                    let apple = head - Vec2::new(0.0, 320.0 * (1.0 - f * f));
                    spark(inv, apple, GOLD, 3, 6.0)?;
                    if cue.t + dt >= ch::eureka::APPLE {
                        spark(inv, head, GOLD, 30, 280.0)?;
                        play(inv, SFX_SNORT, head)?;
                        inv.submit::<SpeechBubblePort>(SpeechBubble {
                            at: a(head - Vec2::new(0.0, 30.0)),
                            text: "Eureka!".to_string(),
                        })?;
                    }
                }
                ch::eureka::Part::Dazed => {
                    if ticks % 4 == 0 {
                        let top = v(c.landing) - Vec2::new(0.0, scholar_size.y * 0.5 + 12.0);
                        for k in 0..3 {
                            let angle = clock * 5.0 + k as f32 * std::f32::consts::TAU / 3.0;
                            spark(inv, top + Vec2::new(angle.cos() * 26.0, angle.sin() * 8.0), GOLD, 1, 4.0)?;
                        }
                    }
                }
                _ => {}
            }
            let pos = ch::eureka::scholar(saddle, v(c.landing), cue.t);
            inv.submit::<ConductedPosePort>(ConductedPose {
                pose: Some(BodyPose { position: a(pos), velocity: [0.0, 0.0] }),
                // His facing is the gnu's rider's, not the conductor's.
                side: None,
            })?;
            c.posed = true;
        }
        None => match shoulder_pose {
            // His arrival poses him.
            _ if arriving.is_some() => {}
            _ if c.escape_driving || c.fighter_duel => {
                inv.submit::<ConductedPosePort>(ConductedPose { pose: None, side: None })?;
                c.posed = false;
            }
            // He is on the giant's other shoulder, or on his way to one.
            Some(at) => {
                inv.submit::<ConductedPosePort>(ConductedPose {
                    pose: Some(BodyPose { position: a(at), velocity: shoulder_vel }),
                    side: None,
                })?;
                c.posed = true;
            }
            // He stands at his seat on the giant's shoulder, and goes where it
            // goes. Nothing carries him: he is his own body, and his
            // conductor keeps him at his post.
            None => {
                inv.submit::<ConductedPosePort>(ConductedPose {
                    pose: Some(BodyPose { position: a(saddle), velocity: giant.velocity }),
                    side: None,
                })?;
                c.posed = true;
            }
        },
    }

    // ── The stomp's shocks roll out along the floor ──
    for slot in 0..WAVES {
        let Some(x) = c.wave_x[slot] else {
            continue;
        };
        let x = x + c.wave_dir[slot] * WAVE_SPEED * dt;
        if x < hall.left + WAVE_HALF.x || x > hall.right - WAVE_HALF.x {
            c.wave_x[slot] = None;
            continue;
        }
        c.wave_x[slot] = Some(x);
        let center = Vec2::new(x, hall.floor - WAVE_HALF.y);
        inv.submit::<HeldDamageBoxPort>(HeldDamageBox {
            slot: WAVE_BOX_SLOT + slot as u32,
            generation: c.wave_generation[slot],
            center: a(center),
            half_extent: a(WAVE_HALF),
            damage: WAVE_DAMAGE,
            knockback: WAVE_KNOCKBACK,
            lifetime_s: WAVE_LIFETIME_S,
        })?;
        if ticks % 2 == 0 {
            cues::cue(inv, cues::GROUND_WAVE, center + Vec2::new(0.0, WAVE_HALF.y * 0.5), 0.6)?;
        }
    }
    hold_punch_pair(inv, &c)?;
    hold_apple_pairs(inv, &c)?;
    release_apples(inv, &mut c)?;
    hold_escape_pair(inv, &c)?;
    hold_stomp_route(inv, &c)?;
    hold_look_lines(inv, &c)?;
    bond_fists(inv, &c, &giant)?;
    c.store(inv)
}

/// The trail of each fist is part of his spell: it joins the two lines the
/// arm is in, from the shoulder's line (after phase 1). A fist on its arm
/// has none: the arm joins it. A loose fist with no line has its trail from
/// the giant: no start is asked for.
fn bond_fists(inv: &mut Invocation<'_>, c: &Conductor, giant: &MountView) -> Result<(), Fault> {
    let lines = c.look_lines();
    for fist in Fist::BOTH {
        let i = fist.index();
        if !giant.limbs.iter().any(|l| l.slot == FIST_SLOTS[i]) {
            continue;
        }
        // A fist on its arm (phase 1, through the punch's pair or not) is
        // joined by the arm, which the giant draws: it has no trail.
        let start = if c.loosed {
            match lines[i] {
                Some((at, _)) => Some(a(at)),
                None => continue,
            }
        } else {
            None
        };
        inv.submit::<LimbBondPort>(LimbBond { slot: FIST_SLOTS[i].into(), start })?;
    }
    // The hoof is on its leg, which the giant draws: it has no trail.
    if giant.limbs.iter().any(|l| l.slot == blows::HOOF) {
        inv.submit::<LimbBondPort>(LimbBond { slot: blows::HOOF.into(), start: None })?;
    }
    Ok(())
}

/// The colour of each look line, in the order of `look_lines`. A line has
/// the colour of the end of the punch it looks like: a shoulder's is blue
/// (24), a wrist's is orange (25).
const LOOK_LINE_LOOKS: [u8; 4] = [24, 24, 25, 25];
/// The side of each look line that the room is on. The giant is between his
/// two shoulders' lines; a fist is out from its wrist's line, away from him.
const LOOK_LINE_NORMALS: [[f32; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [-1.0, 0.0], [1.0, 0.0]];

/// The lines at his shoulders and behind his wrists are a look and no way
/// through: ask the portal domain to draw each one that the record has, in
/// the slot of its place in `look_lines`. Each is ON its arm's cut: a
/// shoulder's on the stump the giant's picture publishes, a wrist's on the
/// cut of its fist's picture. The presentation puts it there, as wide as the
/// arm, and over it.
fn hold_look_lines(inv: &mut Invocation<'_>, c: &Conductor) -> Result<(), Fault> {
    for (slot, placed) in c.look_lines().into_iter().enumerate() {
        let Some((at, half)) = placed else {
            continue;
        };
        inv.submit::<LightLinePort>(LightLine {
            slot: slot as u32,
            at: a(at),
            normal: LOOK_LINE_NORMALS[slot],
            length: half * 2.0,
            look: LOOK_LINE_LOOKS[slot],
            on_limb: c.clamp.is_none().then(|| LineOnLimb { limb: FIST_SLOTS[slot % 2].to_owned(), on_its_body: slot >= 2 }),
        })?;
    }
    Ok(())
}

/// The pair of a blow is a real pair of portals: ask the portal domain to
/// keep it for this tick, where the record says its lines are, as open as the
/// record says. The giant's limb goes into the near line, and comes out of
/// the far line; a body that goes into the far line comes out of the near
/// line. Its ends are blue and orange (channels 24 and 25), a look only.
fn hold_punch_pair(inv: &mut Invocation<'_>, c: &Conductor) -> Result<(), Fault> {
    let (Some([near, far]), Some(blow)) = (c.punch_pair(), c.blow_kind()) else {
        return Ok(());
    };
    // A pair that is not open is not asked for: it is closed.
    if c.opening <= 0.0 {
        return Ok(());
    }
    let half = blows::limb(blow).half * c.opening.min(1.0);
    let end = |at: Vec2, normal: [f32; 2]| PortalEnd { at: a(at), normal, half_length: half, half_thickness: None };
    inv.submit::<HeldPortalPairPort>(HeldPortalPair {
        slot: PUNCH_PAIR_SLOT,
        ends: [end(near, c.near_normal), end(far, c.far_normal)],
        looks: [24, 25],
        closes_on_use: false,
        opening_s: 0.0, frame_cast: false, guide_rims: false,
    })
}

const STOMP_ROUTE_S: f32 = 3.1;
/// Floor travel from the stomp target to the new entrance.
const STOMP_ROUTE_APPROACH: f32 = 96.0;
/// Height of the opening above the hall floor.
const STOMP_ROUTE_HEIGHT: f32 = 84.0;

fn hold_stomp_route(inv: &mut Invocation<'_>, c: &Conductor) -> Result<(), Fault> {
    let Some(left) = c.stomp_route else { return Ok(()) };
    let half = 54.0 * ch::ease((STOMP_ROUTE_S - left) / 0.33) * ch::ease(left / 0.25);
    if half <= 0.0 {
        return Ok(());
    }
    inv.submit::<HeldPortalPairPort>(HeldPortalPair {
        slot: 5,
        ends: [
            PortalEnd { at: c.stomp_upper, normal: [c.stomp_exit_side, -1.0], half_length: half, half_thickness: None },
            PortalEnd { at: [c.stomp_x, c.hall_floor - STOMP_ROUTE_HEIGHT], normal: [0.0, 1.0], half_length: half, half_thickness: None },
        ],
        looks: [24, 25],
        closes_on_use: false,
        opening_s: 0.0, frame_cast: false, guide_rims: false,
    })
}

pub const ESCAPE_PAIR_SLOT: u32 = 4;
const ESCAPE_PORTAL_HALF: f32 = 67.0;
const ESCAPE_TELL: f32 = 0.36;
const ESCAPE_TIMEOUT: f32 = 0.95;
const ESCAPE_LENGTH: f32 = 1.95;
const RECOVERY_FALL_SPEED: f32 = 420.0;
const RECOVERY_LEAD: f32 = 200.0;
/// The gap between a standing body's head and the lowest point of a return exit.
const HEAD_CLEARANCE: f32 = 12.0;
/// Seconds a fighter stands on the hall floor, out of a foe's reach, before
/// it returns to the giant.
const STRANDED_S: f32 = 1.2;
/// A return pair to the giant stays open this long, so that a pursuer can
/// follow him up.
const RETURN_PAIR_LENGTH: f32 = 4.5;
/// On the hall floor, a fighter fights a foe on the floor within this distance.
const FLOOR_FIGHT_REACH: f32 = 420.0;

fn hold_escape_pair(inv: &mut Invocation<'_>, c: &Conductor) -> Result<(), Fault> {
    let Some(t) = c.escape_t else { return Ok(()) };
    let length = if c.recovery_pair { RETURN_PAIR_LENGTH } else { ESCAPE_LENGTH };
    let half = ESCAPE_PORTAL_HALF * ch::ease(t / 0.26) * ch::ease((length - t) / 0.26);
    if half <= 0.0 {
        return Ok(());
    }
    let normal = if c.recovery_pair && c.recovery_fall { [0.0, 1.0] } else { [c.escape_dir, 0.0] };
    inv.submit::<HeldPortalPairPort>(HeldPortalPair {
        slot: ESCAPE_PAIR_SLOT,
        ends: [
            PortalEnd { at: c.escape_from, normal: a(-v(normal)), half_length: half, half_thickness: None },
            PortalEnd { at: c.escape_to, normal, half_length: half, half_thickness: None },
        ],
        looks: [24, 25],
        closes_on_use: false,
        opening_s: 0.0, frame_cast: false, guide_rims: false,
    })
}

fn escape_pair_open(inv: &Invocation<'_>) -> Result<bool, Fault> {
    match inv.observe::<HeldPortalPairsPort>() {
        Ok(held) => Ok(held.pairs.iter().any(|pair| pair.slot == ESCAPE_PAIR_SLOT
            && pair.module == "ambition::gnu_ton" && pair.outcome == HeldPairOutcome::Open)),
        Err(Fault::MissingObservation(_)) => Ok(false),
        Err(fault) => Err(fault),
    }
}

fn escaped(inv: &Invocation<'_>) -> Result<bool, Fault> {
    match inv.observe::<EscapeTransitPort>() {
        Ok(&crossed) => Ok(crossed),
        Err(Fault::MissingObservation(_)) => Ok(false),
        Err(fault) => Err(fault),
    }
}

fn recover_through_portal(
    inv: &mut Invocation<'_>, c: &mut Conductor, scholar: &BossConduct, shoulders: &ch::arms::Shoulders,
    ledges: &[[f32; 4]], back: Option<[f32; 4]>, saddle: Vec2, hall: Hall, dt: f32,
) -> Result<bool, Fault> {
    let at = v(scholar.position);
    let half = v(scholar.size) * 0.5;
    if let Some(t) = c.escape_t {
        let next = t + dt;
        let length = if c.recovery_pair { RETURN_PAIR_LENGTH } else { ESCAPE_LENGTH };
        c.escape_t = (next < length && !scholar.between_phases).then_some(next);
        if c.escape_driving {
            c.escape_crossed |= escaped(inv)?;
            let exit = v(c.escape_to);
            let clear = if c.recovery_fall { at.y >= exit.y + half.y + 2.0 }
                else { (at.x - exit.x) * c.escape_dir >= half.x + 2.0 };
            let landed = c.escape_crossed && shoulder_top(ledges, back, at.x)
                .is_some_and(|top| at.y + half.y >= top - 2.0);
            if landed || next >= 1.4 || scholar.between_phases {
                inv.submit::<BossDrivePort>(BossDrive::default())?;
                c.escape_driving = false;
                c.off = Some(a(at - saddle));
                if landed {
                    c.step_to(Footing::Land);
                } else {
                    c.escape_t = None;
                    c.escape_ready_at = c.clock + 0.5;
                }
                return Ok(true);
            }
            if c.escape_crossed && clear {
                inv.submit::<BossDrivePort>(BossDrive { velocity: Some([0.0, 295.0]) })?;
            }
            return Ok(true);
        }
        if t < ESCAPE_TELL && next >= ESCAPE_TELL && !scholar.between_phases {
            if !escape_pair_open(inv)? {
                c.escape_t = None;
                c.escape_ready_at = c.clock + 0.5;
                return Ok(false);
            }
            let velocity = if c.recovery_fall { [0.0, RECOVERY_FALL_SPEED] } else { [c.escape_dir * 215.0, 0.0] };
            inv.submit::<BossDrivePort>(BossDrive { velocity: Some(velocity) })?;
            c.escape_driving = true;
            return Ok(true);
        }
        return Ok(t < ESCAPE_TELL && c.escape_t.is_some());
    }
    c.recovery_pair = false;
    if c.footing() != Footing::Recover || scholar.between_phases || shoulders.0.is_empty()
        || c.clock < c.escape_ready_at {
        return Ok(false);
    }
    let floor = hall.floor - half.y;
    let falling = at.y + RECOVERY_LEAD <= floor;
    if !falling && at.y < floor - 2.0 {
        return Ok(false);
    }
    let x = saddle.x + shoulders.nearest_place(at.x - saddle.x, half.x + 12.0);
    let Some(top) = shoulder_top(ledges, back, x) else { return Ok(false) };
    let dir = if at.x + 76.0 < hall.right { 1.0 } else { -1.0 };
    c.escape_from = if falling { [at.x, at.y + RECOVERY_LEAD] } else { [at.x + dir * 42.0, floor] };
    // The exit hangs over the shoulder, clear of a standing body's head: the
    // pair stays open for a pursuer, and a mouth across the standing space
    // would take whoever walks the shoulder back to the floor.
    c.escape_to = if falling { [x, top - 2.0 * half.y - 30.0] }
        else { [x - dir * (half.x + 5.0), top - 2.0 * half.y - HEAD_CLEARANCE - ESCAPE_PORTAL_HALF] };
    c.escape_dir = dir;
    c.escape_t = Some(0.0);
    c.escape_crossed = false;
    c.recovery_pair = true;
    c.recovery_fall = falling;
    play(inv, SFX_PORTAL_OPEN, v(c.escape_from))?;
    Ok(true)
}

fn shoulder_top(ledges: &[[f32; 4]], back: Option<[f32; 4]>, x: f32) -> Option<f32> {
    let [left, top, right, _] = back?;
    if !(left..=right).contains(&x) {
        return None;
    }
    let mut has_shoulders = false;
    for &[x0, y0, x1, y1] in ledges {
        if (y0.min(y1) - top).abs() > ch::arms::BACK_LINE {
            continue;
        }
        has_shoulders = true;
        if x0 != x1 && (x0.min(x1)..=x0.max(x1)).contains(&x) {
            return Some(y0 + (y1 - y0) * (x - x0) / (x1 - x0));
        }
    }
    (!has_shoulders).then_some(top)
}

fn shoulder_escape(
    inv: &mut Invocation<'_>, c: &mut Conductor, giant: &MountView, escort: Option<&EscortBack>, scholar: &BossConduct,
    shoulders: &ch::arms::Shoulders, primary: Vec2, saddle: Vec2, foe_over_back: bool, dt: f32,
) -> Result<bool, Fault> {
    if let Some(t) = c.escape_t {
        let t = t + dt;
        c.escape_t = (t < ESCAPE_LENGTH && !scholar.between_phases).then_some(t);
        let exit = v(c.escape_to);
        let actual = v(scholar.position);
        if c.escape_driving {
            c.escape_crossed |= escaped(inv)?;
        }
        let through = c.escape_crossed && (actual.x - exit.x) * c.escape_dir >= scholar.size[0] * 0.5 + 2.0;
        if c.escape_driving && (through || t >= ESCAPE_TIMEOUT || scholar.between_phases) {
            inv.submit::<BossDrivePort>(BossDrive::default())?;
            c.escape_driving = false;
            if through {
                c.on_escort = c.escape_to_escort;
            }
            let stand = c.escort_anchor.filter(|_| c.on_escort).map_or(primary, v);
            c.off = Some(a(actual - stand));
            if through || shoulders.under(actual.x - stand.x).is_some() {
                c.step_to(Footing::Land);
            } else {
                c.step_to(Footing::Recover);
                c.escape_t = None;
                c.escape_ready_at = c.clock + 0.5;
            }
            return Ok(true);
        }
        if scholar.between_phases {
            return Ok(false);
        }
        if t - dt < ESCAPE_TELL && t >= ESCAPE_TELL {
            if !escape_pair_open(inv)? {
                c.escape_t = None;
                c.escape_ready_at = c.clock + 0.7;
                return Ok(false);
            }
            inv.submit::<BossDrivePort>(BossDrive { velocity: Some([c.escape_dir * 215.0, 0.0]) })?;
            c.escape_driving = true;
        }
        return Ok(t < ESCAPE_TELL || c.escape_driving);
    }
    if !foe_over_back || scholar.between_phases || scholar.driven || c.clamp.is_some() || c.reflex.is_some()
        || c.clock < c.escape_ready_at || c.duel_turn < 2 || c.duel_wait > dt
        || giant.velocity[0].abs() > ch::stride::STANDING
        || c.on_escort && escort.is_some_and(|back| back.speed_x.abs() > ch::stride::STANDING)
        || !matches!(c.footing(), Footing::Stand | Footing::Walk) || shoulders.0.is_empty()
    {
        return Ok(false);
    }
    let at = v(scholar.position);
    let Some(side) = shoulders.under(at.x - saddle.x) else { return Ok(false) };
    let (left, right) = shoulders.span(side, 4.0);
    let offset = at.x - saddle.x;
    let dir = if right - offset > offset - left { 1.0 } else { -1.0 };
    let from_x = offset + dir * 40.0;
    if !(left..=right).contains(&from_x) {
        return Ok(false);
    }
    let other_giant = escort.is_some_and(|back| back.speed_x.abs() <= ch::stride::STANDING);
    if !other_giant && shoulders.0.len() != 2 {
        return Ok(false);
    }
    let (destination, ledges, back) = if other_giant && !c.on_escort {
        let escort = escort.expect("the second giant is in the arena");
        (c.escort_anchor.map_or(primary, v), escort.ledges.as_slice(), Some(escort.back))
    } else if other_giant {
        (primary, giant.ledges.as_slice(), giant.back)
    } else {
        let ledges = if c.on_escort { escort.map_or(&[][..], |back| back.ledges.as_slice()) } else { giant.ledges.as_slice() };
        let back = if c.on_escort { escort.map(|back| back.back) } else { giant.back };
        (saddle, ledges, back)
    };
    let targets = ch::arms::Shoulders::of(ledges, back, destination);
    if targets.0.is_empty() {
        return Ok(false);
    }
    let target = if other_giant { usize::from(at.x > destination.x) * (targets.0.len() - 1) } else { 1 - side };
    let (exit_left, exit_right) = targets.span(target.min(targets.0.len() - 1), 14.0);
    let exit_x = if dir > 0.0 { exit_left } else { exit_right };
    let x = destination.x + exit_x;
    let exit_y = shoulder_top(ledges, back, x).unwrap_or(destination.y + scholar.size[1] * 0.5);
    c.escape_from = [saddle.x + from_x, at.y];
    c.escape_to = [x, exit_y - scholar.size[1] * 0.5 - 1.0];
    c.escape_to_escort = c.on_escort != other_giant;
    c.escape_dir = dir;
    c.escape_t = Some(0.0);
    c.escape_crossed = false;
    c.escape_ready_at = c.clock + 7.0;
    c.off = Some(a(at - saddle));
    play(inv, SFX_PORTAL_OPEN, v(c.escape_from))?;
    Ok(true)
}

const APPLE_PORTAL_HALF: f32 = 48.0;
const APPLE_PORTAL_GAP: f32 = 134.0;
const APPLE_WAVE_INTERVAL: f32 = 0.44;
const APPLE_WAVES: u32 = 3;

fn apple_pairs(hall: Hall, mut trees: Vec<AppleTree>, giant_x: f32, aim_x: f32, outlet_y: f32)
    -> impl Iterator<Item = ([f32; 2], [f32; 2])>
{
    let lo = hall.left + APPLE_PORTAL_HALF + 12.0;
    let hi = (hall.right - APPLE_PORTAL_HALF - 12.0).max(lo);
    let aim = aim_x.clamp(lo, hi);
    let away = if aim < giant_x { -1.0 } else { 1.0 };
    trees.sort_by(|a, b| (a.branch[0] - giant_x).abs().total_cmp(&(b.branch[0] - giant_x).abs()));
    let beside = [aim + away * APPLE_PORTAL_GAP, aim - away * APPLE_PORTAL_GAP];
    let exits: Vec<_> = [aim].into_iter().chain(beside.into_iter().find(|x| (lo..=hi).contains(x)))
        .filter(|outlet_x| trees.iter().all(|tree| {
            let mouth_y = tree.platform_y - 36.0;
            (outlet_y - mouth_y).abs() > 28.0 || (outlet_x - tree.branch[0]).abs() >= 2.0 * APPLE_PORTAL_HALF + 12.0
        }))
        .collect();
    trees.into_iter().zip(exits).map(|(tree, exit)| (tree.branch, [tree.platform_y - 36.0, exit]))
}

/// Latch an apple rain: its pairs from the branches to over the player.
fn begin_rain(inv: &mut Invocation<'_>, c: &mut Conductor, scholar: &BossConduct, hall: Hall, giant_x: f32, aim: Vec2)
    -> Result<(), Fault>
{
    let trees = match inv.observe::<AppleTreesPort>() {
        Ok(trees) => trees.clone(),
        Err(Fault::MissingObservation(_)) => Vec::new(),
        Err(fault) => return Err(fault),
    };
    let feet = scholar.target_body.map_or(aim.y, |body| body.position[1] + body.size[1] * 0.5);
    c.rain_outlet_y = (feet - 120.0).clamp(80.0, hall.floor - 110.0);
    (c.rain_origins, c.rain_mouths) = apple_pairs(hall, trees, giant_x, aim.x, c.rain_outlet_y).unzip();
    c.rain_wave = 0;
    for (&[x, _], &[y, _]) in c.rain_origins.iter().zip(&c.rain_mouths) {
        play(inv, SFX_PORTAL_OPEN, Vec2::new(x, y))?;
    }
    Ok(())
}

fn hold_apple_pairs(inv: &mut Invocation<'_>, c: &Conductor) -> Result<(), Fault> {
    let open = match c.rain_cue() {
        Some((_, true)) => 1.0,
        Some((t, false)) => ch::ease(t / 0.45),
        None => ch::ease(c.rain_follow / 0.25),
    };
    if open <= 0.0 {
        return Ok(());
    }
    for (slot, (&[x, _], &[y, outlet])) in CATCH_PAIR_SLOTS.into_iter().zip(c.rain_origins.iter().zip(&c.rain_mouths)) {
        let end = |at, normal| PortalEnd { at, normal, half_length: APPLE_PORTAL_HALF * open, half_thickness: None };
        inv.submit::<HeldPortalPairPort>(HeldPortalPair {
            slot,
            ends: [end([x, y], [0.0, -1.0]), end([outlet, c.rain_outlet_y], [0.0, 1.0])],
            looks: [24, 25],
            closes_on_use: false,
            opening_s: 0.0, frame_cast: false, guide_rims: false,
        })?;
    }
    Ok(())
}

fn release_apples(inv: &mut Invocation<'_>, c: &mut Conductor) -> Result<(), Fault> {
    let Some((t, true)) = c.rain_cue() else { return Ok(()) };
    if c.rain_wave >= APPLE_WAVES || t < 0.1 + c.rain_wave as f32 * APPLE_WAVE_INTERVAL {
        return Ok(());
    }
    let offset = [0.0, -22.0, 22.0][c.rain_wave as usize];
    c.rain_wave += 1;
    for &[x, y] in &c.rain_origins {
        inv.submit::<ProjectileSpawnPort>(ProjectileSpawn {
            reply: None,
            properties: Default::default(),
            guard: Default::default(),
            origin: Vec2::new(x + offset, y - 10.0),
            dir: Vec2::Y,
            speed: 50.0,
            damage: 1,
            max_lifetime: 4.0,
            half_extent: Vec2::new(14.0, 16.0),
            gravity: 540.0,
            visual_id: "apple".into(),
            bounces: 0,
            bounce_on_world_contact: false,
            splash_half_extent: 0.0,
            boomerang_return_s: None,
        })?;
    }
    Ok(())
}

/// Phase 3 (`ch::call`): in the beat before the enrage he calls the giant's
/// sequel, GNU2. GNU2 is a boss of its own, asleep in a cell under the
/// arena's floor until his encounter enrages (`successors_wake: Enraged`);
/// then it comes in through a pair of its own (`crate::gnu2`). Returns the
/// seconds into the call while it plays.
fn call(inv: &mut Invocation<'_>, c: &mut Conductor, scholar: &BossConduct, dt: f32) -> Result<Option<f32>, Fault> {
    let low = scholar.health * 2 < c.full_health;
    if !(scholar.between_phases && low && c.loosed) {
        c.call_t = None;
        return Ok(None);
    }
    let prev = c.call_t.unwrap_or(-dt);
    let t = prev + dt;
    c.call_t = Some(t);
    if prev < ch::call::SAY && t >= ch::call::SAY {
        let head = v(scholar.position) - Vec2::new(0.0, scholar.size[1] * 0.5);
        play(inv, SFX_CHARGE, head)?;
        inv.submit::<SpeechBubblePort>(SpeechBubble {
            at: a(head - Vec2::new(0.0, 30.0)),
            text: "Every great work has a sequel. GNU2!".to_string(),
        })?;
    }
    Ok(Some(t))
}

/// Beaten (`ch::finale`): he falls from its shoulder, and lets his fists go.
/// The giant gathers him to its chest and holds him, its head low; it roars;
/// an apple falls on his head, he wakes, and it sets him back on its
/// shoulder, where the two of them are at rest.
fn finale(
    inv: &mut Invocation<'_>,
    c: &mut Conductor,
    scholar: &BossConduct,
    giant: &MountView,
    hall: Hall,
    dt: f32,
) -> Result<(), Fault> {
    use ch::finale::{self as fin, Part as FinalePart};
    let giant_pos = v(giant.position);
    let giant_size = v(giant.size);
    let turn = if giant.unmirrored || giant.facing >= 0.0 { 1.0 } else { -1.0 };
    let half_h = scholar.size[1] * 0.5;
    let prev = c.finale_t;
    let t = match prev {
        Some(t) => t + dt,
        None => {
            c.finale_from = scholar.position;
            // A scholar who was never conducted alive (his arena entered
            // again after he was beaten) starts at rest: the end is not
            // played twice.
            if c.clock == 0.0 { fin::LEN } else { 0.0 }
        }
    };
    c.finale_t = Some(t);
    // The moment `at` of the end passes in this tick.
    let crossed = |at: f32| match prev {
        Some(p) => p < at && t >= at,
        None => at <= 0.0,
    };
    let floor_x = (giant_pos.x + turn * fin::FALLS).clamp(hall.left + 40.0, hall.right - 40.0);
    let floor = Vec2::new(floor_x, hall.floor - half_h);
    let cradle = giant_pos + Vec2::new(fin::CRADLE.x * turn, fin::CRADLE.y);
    let saddle = giant.saddle.map_or(v(scholar.position), v);
    match fin::scholar(t, v(c.finale_from), floor, cradle, saddle) {
        Some(at) => {
            inv.submit::<ConductedPosePort>(ConductedPose {
                pose: Some(BodyPose { position: a(at), velocity: [0.0, 0.0] }),
                side: None,
            })?;
            c.posed = true;
        }
        None if c.posed => {
            inv.submit::<ConductedPosePort>(ConductedPose { pose: None, side: None })?;
            c.posed = false;
        }
        None => {}
    }
    draw(inv, DrawnPart::Body, Some(fin::scholar_rows(t)))?;
    draw(inv, DrawnPart::Mount, Some(fin::gnu_rows(t)))?;
    inv.submit::<MountWalkPort>(MountWalk { to_x: giant_pos.x, speed: 0.0 })?;
    // His fists: he lets them go as he falls; then the giant draws them back
    // into its arms, which hold him.
    let falling = matches!(fin::part(t), FinalePart::Fall(_));
    for fist in Fist::BOTH {
        let i = fist.index();
        c.armed[i] = false;
        if !giant.limbs.iter().any(|l| l.slot == FIST_SLOTS[i]) {
            continue;
        }
        if falling {
            draw(inv, fist_part(fist), Some((&["hit", "rest"], 0.0, false)))?;
            inv.submit::<LimbPosePort>(LimbPose { slot: FIST_SLOTS[i].into(), hold: None })?;
        } else {
            let hold = LimbHold { position: giant.position, velocity: [0.0, 0.0], facing: fist.side(), stowed: true };
            inv.submit::<LimbPosePort>(LimbPose { slot: FIST_SLOTS[i].into(), hold: Some(hold) })?;
            draw(inv, fist_part(fist), Some(ch::arms::NO_FIST))?;
        }
    }
    // The hoof is on its leg: it stays in the giant, and is not drawn.
    if giant.limbs.iter().any(|l| l.slot == blows::HOOF) {
        let hold = LimbHold { position: giant.position, velocity: [0.0, 0.0], facing: 1.0, stowed: true };
        inv.submit::<LimbPosePort>(LimbPose { slot: blows::HOOF.into(), hold: Some(hold) })?;
        draw(inv, DrawnPart::Limb(blows::HOOF.into()), Some(ch::arms::NO_FIST))?;
    }
    // The moments of it.
    let head_of = |at: Vec2| at - Vec2::new(0.0, half_h);
    let giant_head = giant_pos + Vec2::new(150.0 * turn, -giant_size.y * 0.5 - 180.0);
    if crossed(fin::FALL) {
        cues::cue(inv, cues::HEAVY_LANDING, Vec2::new(floor.x, hall.floor), 0.65)?;
        play(inv, SFX_FLOOR, floor)?;
    }
    let roar_at = fin::FALL + fin::GATHER + fin::GRIEVE;
    if crossed(fin::FALL + fin::GATHER + 0.4) {
        inv.submit::<SpeechBubblePort>(SpeechBubble { at: a(giant_head), text: "Mmrrh...".to_string() })?;
    }
    if crossed(roar_at + 0.3) {
        // Grief, and then rage: it roars, and the hall shakes with it.
        inv.submit::<CameraShakePort>(CameraShake { amplitude_px: 34.0 })?;
        play(inv, SFX_SNORT, giant_head)?;
        play(inv, SFX_STOMP, giant_pos)?;
        for side in [-1.0, 1.0] {
            let at = Vec2::new(giant_pos.x + side * giant_size.x * 0.55, hall.floor);
            let size = FX_SIZE * QUAKE_SCALE;
            effect(inv, FX_QUAKE, at - Vec2::new(0.0, size * QUAKE_FLOOR), QUAKE_SCALE, Vec2::X)?;
        }
        inv.submit::<SpeechBubblePort>(SpeechBubble { at: a(giant_head), text: "RRRAAAWWRRR!".to_string() })?;
    }
    let apple_at = roar_at + fin::ROAR;
    if crossed(apple_at) {
        // The apple falls on his head: the effect's head is its middle.
        effect(inv, FX_APPLE, head_of(cradle), APPLE_SCALE, Vec2::X)?;
    }
    if crossed(apple_at + APPLE_HITS) {
        spark(inv, head_of(cradle), GOLD, 24, 240.0)?;
        play(inv, SFX_SNORT, head_of(cradle))?;
        inv.submit::<SpeechBubblePort>(SpeechBubble { at: a(head_of(cradle) - Vec2::new(0.0, 30.0)), text: "...Eureka?".to_string() })?;
    }
    if crossed(apple_at + fin::APPLE + fin::WAKE * 0.6) {
        inv.submit::<SpeechBubblePort>(SpeechBubble {
            at: a(head_of(saddle) - Vec2::new(0.0, 30.0)),
            text: "I yield. A body at rest stays at rest.".to_string(),
        })?;
    }
    // At rest: he yields, and talks as the scholar. The boss domain waits for
    // his defeat to be recorded, so he asks on each tick from here.
    if t >= fin::LEN {
        inv.submit::<BossYieldPort>(BossYield { character: SCHOLAR.into(), dialogue: AT_REST_DIALOGUE.into() })?;
    }
    Ok(())
}

/// The character he talks as when he has yielded.
pub const SCHOLAR: &str = "npc_gnu_ton";

/// The Yarn node Interact enters when the player talks to him after his
/// defeat.
pub const AT_REST_DIALOGUE: &str = "gnu_ton_at_rest";

/// The telegraph's ink: what each move draws in the air before it strikes.
fn ink(
    inv: &mut Invocation<'_>,
    c: &Conductor,
    cue: &Cue,
    lead: Fist,
    stage: &Stage,
    poses: &[Pose; 2],
    fist_size: Vec2,
) -> Result<(), Fault> {
    let hall = stage.hall;
    match cue.mv {
        Move::PortalPunch | Move::PortalKick if !cue.striking && c.punch_open => {
            // A dotted line from the far line along the way the limb will
            // come, as far as it reaches: the colour of a warning when the
            // line has locked.
            let (far, way) = (v(c.punch_far), v(c.far_normal));
            let reach = c.blow_kind().map_or(0.0, |b| blows::limb(b).reach()) * 1.6;
            let tracking = c.blow_kind().is_some_and(|b| blows::tracking(cue, &blows::limb(b)));
            let colour = if tracking { INK } else { WARNING };
            for k in 1..=6 {
                let at = far + way * (reach * k as f32 / 6.0);
                if at.y <= hall.floor {
                    spark(inv, at, colour, 1, 4.0)?;
                }
            }
        }
        Move::Demonstrate | Move::DemonstratePair => {
            // A plumb line from each hovering fist to where it will land.
            for fist in Fist::BOTH {
                let pose = poses[fist.index()];
                let aiming = cue.mv == Move::DemonstratePair || fist == lead;
                if !aiming || pose.stuck || pose.harmful {
                    continue;
                }
                let top = pose.pos.y + fist_size.y * 0.5;
                let locked = !ch::tracking(cue, lead, fist);
                for k in 1..=6 {
                    let y = top + (hall.floor - top) * k as f32 / 6.0;
                    spark(inv, Vec2::new(pose.pos.x, y), if locked { WARNING } else { INK }, 1, 4.0)?;
                }
            }
        }
        Move::Pendulum | Move::Cradle => {
            // The strings.
            for fist in Fist::BOTH {
                let swinging = cue.mv == Move::Cradle || fist == lead;
                if !swinging {
                    continue;
                }
                let pose = poses[fist.index()];
                let latch = Latch { aim: v(c.aims[fist.index()]), ..c.latch() };
                let pivot = match cue.mv {
                    Move::Pendulum => ch::pendulum::pivot(stage, &latch),
                    _ => Vec2::new(hall.center_x() + fist.side() * fist_size.x * 0.5, hall.floor - ch::cradle::PIVOT_HEIGHT),
                };
                for k in 0..8 {
                    let p = pivot + (pose.pos - pivot) * (k as f32 / 8.0);
                    spark(inv, p, INK, 1, 3.0)?;
                }
            }
        }
        Move::Fluxions | Move::FluxionsPair if !cue.striking => {
            // He writes the curve before he traces it.
            let drawn = ch::fluxions::drawn(cue.t, cue.dur);
            let mirrors: &[bool] = if cue.mv == Move::FluxionsPair { &[false, true] } else { &[false] };
            for &mirror in mirrors {
                let dots = (28.0 * drawn).ceil() as usize;
                for k in 0..=dots {
                    let u = drawn * k as f32 / dots.max(1) as f32;
                    let p = ch::fluxions::point(stage, &c.latch(), u, mirror);
                    spark(inv, p + Vec2::new(0.0, fist_size.y * 0.5), INK, 1, 3.0)?;
                }
                if drawn < 1.0 {
                    let head = ch::fluxions::point(stage, &c.latch(), drawn, mirror);
                    spark(inv, head + Vec2::new(0.0, fist_size.y * 0.5), GOLD, 3, 20.0)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}
