//! A conducted boss: a module that performs a boss's moves itself — where the
//! body goes, what it swings, what it is drawn as — every tick, while the
//! boss's pattern decides WHICH move and WHEN.

use ambition_extension_sdk::wire::{self, WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

/// The trigger port marker for one tick of a conducted boss.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — a boss lives this tick. The entry's selector is the
///   boss's behaviour id (`BossConfig::behavior.id`): the kind of boss, not
///   one placement of it.
/// * **Owner** — `ambition_boss_encounter::extension`.
/// * **Scope** — one invocation for EACH boss whose id is bound, EACH tick
///   with a gameplay step greater than zero, in boss query order.
/// * **Time** — `boss_conduct`: after every non-boss body integrated; the
///   pose a module asks for is the last word before combat reads it.
/// * **Read model** — world units, +Y down. `side` is the side the conductor
///   last chose (`ConductedPose::side`), `1.0` or `-1.0`; at birth it is the
///   side the body was built facing. `telegraph` and `active` are the boss
///   pattern's live `Special` moves and the seconds left in each. `hall` is
///   the floor under the boss and the walls either side of it, in the boss's
///   OWN live room, measured this tick.
///   `holding` says the boss holds a body (`ambition.combat.body_hold`):
///   false once it mashed free, was thrown or released. `minions` counts the
///   living bodies of the boss's own encounter that are not bosses (its
///   summons), in its live room. `between_phases` says the encounter holds
///   its beat between two phases (a transition lock, or the `Transition`
///   phase): the boss is invulnerable and its pattern runs no move. `room`
///   is the size of the boss's live room (its origin is the top left): a
///   boss with no floor under it (one that flies an open sky) stages its
///   moves against the room itself. `health` is the boss's current health.
///   `invulnerable` says the encounter refuses damage to the boss now (a
///   transition lock, or the `Dormant`, `Intro`, `Transition` or `Death`
///   phase): it is wider than `between_phases`. `target_body` is where the
///   tracked body is now and its size; `target` is where the boss last saw
///   it, and the two differ when the body moved after the boss looked. Its
///   `swing` is the move the tracked body plays now (a boss that reads a
///   blow guards it, or strikes when it is over): `None` when it plays none.
///   `size` is the boss's own body size (its feet are `position.y + size.y / 2`).
///   `awake` says the encounter has left `Dormant`: a boss whose encounter
///   has a wake radius sleeps, and its conductor stages its sleep, until a
///   player comes that near. `predecessor` is the boss this one wakes after
///   (`BossSpawnSpec::wakes_after`), in the same live room: where its body
///   is, how big it is, the side it faces, and whether it lives. A successor
///   sleeps until that placement is cleared, and rises from that body; the
///   predecessor's `hall` is where a successor kept apart from it comes in.
///   `reach` is how far the boss's body box can move left, right, up and
///   down before it meets a solid of its live room, each capped at
///   [`REACH_CAP`]: a body inside a solid reaches `0` every way. A boss that
///   flies by a pose of its own steers by it, and sees when it is stuck.
///   `route` is the points of the room's `KinematicPath` whose id is the
///   boss's behaviour id: a way through the room that its author drew.
/// * **Absence** — `target` is `None` when the boss tracks nothing, and
///   `target_body` also when the tracked entity has no body; `hall`
///   is `None` when the room cannot be told or has no floor under the boss;
///   `room` is `None` when the room cannot be told; `predecessor` is `None`
///   for a boss that follows none, and when that boss is not in its room.
///   `reach` is `None` when the room cannot be told.
/// * **Replay** — derived each tick from rollback state.
pub struct BossConductPort;

/// A floor and the walls either side of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomHall {
    /// The floor's top surface.
    pub floor: f32,
    /// Inner faces of the side walls.
    pub left: f32,
    pub right: f32,
}

/// A live `Special` move of the boss's pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveMove {
    pub key: String,
    /// Seconds the pattern says remain in this part.
    pub remaining: f32,
}

/// The boss, at the read cut.
#[derive(Clone, Debug, PartialEq)]
pub struct BossConduct {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    /// The sign of the body's facing.
    pub facing: f32,
    pub side: f32,
    pub alive: bool,
    pub telegraph: Option<LiveMove>,
    pub active: Option<LiveMove>,
    pub target: Option<[f32; 2]>,
    pub hall: Option<RoomHall>,
    /// A participant drives the boss.
    pub driven: bool,
    /// The encounter is in its enrage phase.
    pub enraged: bool,
    /// The boss holds a body.
    pub holding: bool,
    /// Living summons of its encounter, in its live room.
    pub minions: u32,
    /// The encounter holds its beat between two phases: no move runs.
    pub between_phases: bool,
    /// The size of the boss's live room.
    pub room: Option<[f32; 2]>,
    /// The boss's current health.
    pub health: i32,
    /// The encounter refuses damage to the boss now.
    pub invulnerable: bool,
    /// The tracked body, now.
    pub target_body: Option<BodyBox>,
    /// The boss's own body size.
    pub size: [f32; 2],
    /// The encounter has woken: it left `Dormant` (a boss with a wake
    /// radius sleeps until a player comes that near).
    pub awake: bool,
    /// The boss this one wakes after, in its live room.
    pub predecessor: Option<Predecessor>,
    /// How far the body can move `[left, right, up, down]` before it meets
    /// a solid, each at most [`REACH_CAP`].
    pub reach: Option<[f32; 4]>,
    /// The named points of the drawn body (its sheet's `points`), where the
    /// frame last drawn puts them, in world units: the Gram Reaper's core.
    /// Empty for a sheet that publishes none.
    pub points: Vec<DrawnPoint>,
    /// The points of the room's path with this boss's behaviour id, in world
    /// units: the way it hunts through the room. Empty where the room has none.
    pub route: Vec<[f32; 2]>,
    /// A practice copy, in a room of the Hall of Bosses: its fight is the
    /// same, and nothing of the story follows from it.
    pub practice: bool,
}

/// One named point of the drawn body ([`BossConduct::points`]).
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnPoint {
    pub name: String,
    pub at: [f32; 2],
}

/// A decoded move and the part of it that is live.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossMovePhase<M> {
    pub mv: M,
    pub striking: bool,
    pub remaining: f32,
}

impl<M: PartialEq> BossMovePhase<M> {
    /// A changed move, changed part, or reset timer starts a new part.
    pub fn entered_from(&self, previous: Option<(M, bool)>, remaining: f32) -> bool {
        previous.is_none_or(|(mv, striking)| self.mv != mv || self.striking != striking
            || self.remaining > remaining + 1e-3)
    }
}

impl BossConduct {
    /// A known active move takes precedence over the telegraph.
    pub fn move_phase<M>(&self, decode: impl Fn(&str) -> Option<M>) -> Option<BossMovePhase<M>> {
        self.active.as_ref().and_then(|active| decode(&active.key).map(|mv| BossMovePhase {
            mv, striking: true, remaining: active.remaining,
        })).or_else(|| self.telegraph.as_ref().and_then(|tell| decode(&tell.key).map(|mv| BossMovePhase {
            mv, striking: false, remaining: tell.remaining,
        })))
    }
}

/// The farthest [`BossConduct::reach`] looks.
pub const REACH_CAP: f32 = 512.0;

/// The boss a successor wakes after, as the successor sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Predecessor {
    pub position: [f32; 2],
    pub size: [f32; 2],
    /// The side it faces: `1.0` or `-1.0`.
    pub side: f32,
    pub alive: bool,
    /// The hall under it: the floor it fights on and the walls either side.
    pub hall: Option<RoomHall>,
}

/// A body's centre and size, and the move it plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyBox {
    pub position: [f32; 2],
    pub size: [f32; 2],
    pub swing: Option<BodySwing>,
}

/// The move a body plays, as one who watches it sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodySwing {
    /// Seconds since the move started.
    pub since: f32,
    /// Seconds until it can first hurt. 0 when it can hurt now, when it is
    /// past that, and when it never hurts.
    pub hurts_in: f32,
    /// It can hurt now.
    pub live: bool,
    /// Seconds until the move is over.
    pub ends_in: f32,
}

impl Port for BossConductPort {
    /// Version 2 (2026-10-06): `holding` and `minions`. Version 3
    /// (2026-10-06): `between_phases`. Version 4 (2026-10-06): `room`.
    /// Version 5 (2026-10-10): `health`, `invulnerable`, `target_body`.
    /// Version 6 (2026-10-10): `size`. Version 7 (2026-10-12): the
    /// `swing` of `target_body`. Version 8 (2026-10-18): `awake`. Version 9
    /// (2026-10-20): `predecessor`. Version 10 (2026-11-09): `reach`. Version
    /// 11 (2026-11-19): the predecessor's `hall`. Version 12 (2026-12-18):
    /// `points`. Version 13 (2026-12-22): `route`.
    /// Version 14 (2026-12-26): `practice`.
    const KEY: PortKey = PortKey::new("ambition.boss.conduct", 14);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = BossConduct;

    fn encode(v: &BossConduct, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossConduct, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

/// The request port marker for where a conducted boss is, and which side it
/// faces.
///
/// Port card:
///
/// * **Operation** — with a `pose`, put the boss there with that velocity
///   (an external kinematic constraint, ADR 0024) and hold its pose: the
///   body integrator leaves its locomotion alone (`PoseOwnedExternally`).
///   Without one, release the pose to whoever drives the body. Either way,
///   a `side` is the side the boss faces while its pose is held, and the side
///   the next tick's trigger reports; with no `side` the conductor leaves the
///   boss's facing to whoever drives it (a rider: GNU-ton's scholar).
/// * **Version 2** (2026-10-10): `side` is optional.
/// * **Owner** — `ambition_boss_encounter::extension`.
/// * **Scope** — the boss the invocation ran for. A scope that is not a boss
///   is refused.
/// * **Time** — `boss_conduct`, this tick.
pub struct ConductedPosePort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConductedPose {
    pub pose: Option<Pose>,
    pub side: Option<f32>,
}

impl Port for ConductedPosePort {
    const KEY: PortKey = PortKey::new("ambition.boss.conducted_pose", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = ConductedPose;

    fn encode(v: &ConductedPose, out: &mut Vec<u8>) {
        wire::put_bool(out, v.pose.is_some());
        if let Some(p) = v.pose {
            wire::put_vec2(out, p.position);
            wire::put_vec2(out, p.velocity);
        }
        wire::put_opt(out, v.side, wire::put_f32);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<ConductedPose, WireError> {
        let pose = if r.bool()? {
            Some(Pose {
                position: r.vec2()?,
                velocity: r.vec2()?,
            })
        } else {
            None
        };
        Ok(ConductedPose { pose, side: r.opt(WireReader::f32)? })
    }
}

ambition_extension_sdk::port_record! {
    Pose {
        /// The center of the body in world coordinates.
        position: [f32; 2],
        /// The velocity of the body in world units per second.
        velocity: [f32; 2],
    }
}

ambition_extension_sdk::port_record! {
    ConductedPose {
        /// Hold this pose. Omit the pose to release the body to its controller.
        pose: Option<Pose> = None,
        /// Set the facing of the body while it is held.
        side: Option<f32> = None,
    }
}
ambition_extension_sdk::script_port!(ConductedPosePort);

/// The request port marker for a boss's guard: whether its hull turns blows.
///
/// Port card:
///
/// * **Operation** — guard the boss (`guarded`), or drop its guard. A
///   guarded boss takes no HP from melee or projectile hits: they clang off
///   with a spark, the way a puzzle boss's do. The guard holds until changed,
///   so a conductor states it every tick it has an opinion. The Mockingbird
///   keeps its guard up out of reach and drops it when it dives in to bite.
/// * **Owner** — `ambition_boss_encounter::extension` (`BossEncounter::guarded`).
/// * **Scope** — the boss the invocation ran for. A scope that is not a boss
///   is refused.
/// * **Time** — `boss_conduct`, this tick: before combat reads it.
pub struct BossGuardPort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossGuard {
    pub guarded: bool,
}

impl Port for BossGuardPort {
    const KEY: PortKey = PortKey::new("ambition.boss.guard", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossGuard;

    fn encode(v: &BossGuard, out: &mut Vec<u8>) {
        wire::put_bool(out, v.guarded);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossGuard, WireError> {
        Ok(BossGuard { guarded: r.bool()? })
    }
}

ambition_extension_sdk::port_record! {
    BossGuard {
        /// Refuse damage from melee and projectile hits until the guard changes.
        guarded: bool,
    }
}
ambition_extension_sdk::script_port!(BossGuardPort);

/// The request port marker for a boss that stone does not hold.
///
/// * **Value** — [`BossIntangible`]: while `on`, the boss's conducted pose is
///   taken as given, with no sweep against the room's solids, so a spirit
///   flies through walls, floors and ceilings. Holds until changed.
/// * **Owner** — `ambition_boss_encounter::conduct`, lowered into the body
///   fact `PassesSolids`.
/// * **Scope** — the boss the invocation ran for; another scope is ignored.
/// * **Time** — `boss_conduct`, this tick, before its conducted pose is applied.
pub struct BossIntangiblePort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossIntangible {
    pub on: bool,
}

impl Port for BossIntangiblePort {
    const KEY: PortKey = PortKey::new("ambition.boss.intangible", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossIntangible;

    fn encode(v: &BossIntangible, out: &mut Vec<u8>) {
        wire::put_bool(out, v.on);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossIntangible, WireError> {
        Ok(BossIntangible { on: r.bool()? })
    }
}

/// The request port marker for the least health a boss's hits can leave it.
///
/// * **Value** — [`BossHealthFloor`]: `floor` is the health no hit takes it
///   below (`0`: none, a lethal hit kills). A conductor that stages a finish
///   (a last stand, a finishing cutscene) holds its boss at `1`, plays it,
///   and drops the floor for the blow that ends it. Holds until changed.
/// * **Owner** — `ambition_boss_encounter::extension`
///   (`BossEncounter::health_floor`).
/// * **Scope** — the boss the invocation ran for. A scope that is not a boss
///   is refused.
/// * **Time** — `boss_conduct`, this tick: before combat reads it.
pub struct BossHealthFloorPort;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BossHealthFloor {
    pub floor: i32,
}

impl Port for BossHealthFloorPort {
    const KEY: PortKey = PortKey::new("ambition.boss.health_floor", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossHealthFloor;

    fn encode(v: &BossHealthFloor, out: &mut Vec<u8>) {
        wire::put_i32(out, v.floor);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossHealthFloor, WireError> {
        Ok(BossHealthFloor { floor: r.i32()? })
    }
}

/// The request port marker for a boss's size.
///
/// Port card:
///
/// * **Operation** — draw and build the boss at `scale` times the size it was
///   built at: its drawn quad, its body box and its hurt volumes, with its
///   feet where they were. The size holds until changed, so a conductor that
///   grows its boss (a serum, a transformation) states the scale each tick it
///   changes it. `1.0` is the size the boss was built at.
/// * **Owner** — `ambition_boss_encounter::conduct` (`BossEncounter::scale`).
/// * **Scope** — the boss the invocation ran for. A scope that is not a boss
///   is refused.
/// * **Time** — `boss_conduct`, this tick: before movement and combat read
///   the body.
pub struct BossScalePort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossScale {
    pub scale: f32,
}

impl Port for BossScalePort {
    const KEY: PortKey = PortKey::new("ambition.boss.scale", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossScale;

    fn encode(v: &BossScale, out: &mut Vec<u8>) {
        wire::put_f32(out, v.scale);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossScale, WireError> {
        Ok(BossScale { scale: r.f32()? })
    }
}

/// The request port marker for what a boss stages around it: how lit its
/// room is, a flash over the room, and its name card.
///
/// Port card:
///
/// * **Operation** — light the boss's live room at `lit` (0 dark, 1 as the
///   room is lit), flash it white at `flash` (0 none, 1 full), and show the
///   boss's name card (its name and title, large on the screen) at `card` (0
///   hidden, 1 shown). Presentation only: no body, hit or move reads it.
///   Holds until changed, so a conductor states it each tick it changes it.
///   A boss that never states it stands in a lit room with no card.
/// * **Owner** — `ambition_boss_encounter::conduct` (`BossEncounter::stage`);
///   drawn by `ambition_render` (`rendering::boss_stage`).
/// * **Scope** — the boss the invocation ran for. A scope that is not a boss
///   is refused.
/// * **Time** — `boss_conduct`, this tick; drawn this frame.
pub struct BossStagePort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossStage {
    pub lit: f32,
    pub flash: f32,
    pub card: f32,
}

impl Default for BossStage {
    /// A lit room, no flash, no card.
    fn default() -> Self {
        Self { lit: 1.0, flash: 0.0, card: 0.0 }
    }
}

impl Port for BossStagePort {
    const KEY: PortKey = PortKey::new("ambition.boss.stage", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossStage;

    fn encode(v: &BossStage, out: &mut Vec<u8>) {
        wire::put_f32(out, v.lit);
        wire::put_f32(out, v.flash);
        wire::put_f32(out, v.card);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossStage, WireError> {
        Ok(BossStage { lit: r.f32()?, flash: r.f32()?, card: r.f32()? })
    }
}

/// The request port marker for the row a body is drawn with.
///
/// Port card:
///
/// * **Operation** — draw the part with the first of `names` its sheet has,
///   `elapsed` seconds in, looping or holding its last frame; with no names,
///   draw it as the engine would. Presentation: no simulation state reads it,
///   and it is derived again each tick (the module's own clock is the elapsed
///   time).
/// * **Owner** — `ambition_boss_encounter::conduct` (`PinnedRow`).
/// * **Scope** — the body the invocation ran for, the mount it rides, or a
///   limb of that mount's rig ([`DrawnPart`]); or a layer over the body's
///   row (v3: `PinnedRow::layers`, drawn by a body drawn from parts; v5: one
///   in each of `LAYER_SLOTS` slots, each on its own clock); or the
///   body above its hips, over the pose of its legs (v4:
///   `PinnedRow::over_legs`). A part that is not there is refused with a
///   warning.
/// * **Time** — `boss_conduct`.
pub struct DrawnRowPort;

/// How many layers draw over a body's row at one time.
pub const LAYER_SLOTS: u8 = 3;

/// The part a [`DrawnRow`] draws.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawnPart {
    /// The body the invocation ran for.
    Body,
    /// The body that body conducts (fights beside, else rides).
    Mount,
    /// The limb in this slot of that mount's rig.
    Limb(String),
    /// A row drawn OVER the body's row, on its own clock: a ward that circles
    /// it through every row it is drawn in. No names: no layer. (v3) Several
    /// draw together, each in its slot; a higher slot draws over a lower one,
    /// behind the body and before it. (v5; `LAYER_SLOTS` of them)
    Layer(u8),
    /// The body the invocation ran for, above its hips: its legs keep the pose
    /// it is in (it walks, runs, jumps or falls), as a held aim's do. A body
    /// that stands is drawn whole in the row. No names: as the engine would.
    /// (v4)
    UpperBody,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawnRow {
    pub on: DrawnPart,
    /// Rows in order of preference: a sheet without the first is drawn with
    /// the next.
    pub names: Vec<String>,
    pub elapsed: f32,
    pub looping: bool,
}

impl DrawnRow {
    /// Draw the body with one row.
    pub fn body(name: &str, elapsed: f32, looping: bool) -> Self {
        Self { on: DrawnPart::Body, names: vec![name.into()], elapsed, looping }
    }

    /// Draw the body as the engine would.
    pub fn body_as_engine() -> Self {
        Self { on: DrawnPart::Body, names: Vec::new(), elapsed: 0.0, looping: false }
    }
}

impl Port for DrawnRowPort {
    const KEY: PortKey = PortKey::new("ambition.presentation.drawn_row", 5);
    const ROLE: PortRole = PortRole::Request;
    type Value = DrawnRow;

    fn encode(v: &DrawnRow, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<DrawnRow, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

impl ambition_extension_sdk::structure::Field<DrawnPart> for DrawnPart {
    fn shape() -> ambition_extension_sdk::structure::Shape {
        use ambition_extension_sdk::structure::{CaseShape, Shape};
        Shape::Choice(vec![
            CaseShape { name: "body", payload: None, script: "\"body\"" },
            CaseShape { name: "mount", payload: None, script: "\"mount\"" },
            CaseShape { name: "limb", payload: Some(Shape::Text), script: "#{ limb: \"hand_left\" }: a limb of the mount's rig" },
            CaseShape { name: "layer", payload: Some(Shape::U8), script: "#{ layer: 1 }: a layer in that slot; \"layer\" is slot 0" },
            CaseShape { name: "upper_body", payload: None, script: "\"upper_body\": over the pose of the legs" },
        ])
    }
    fn put(v: &DrawnPart, out: &mut Vec<u8>) {
        match v {
            DrawnPart::Body => wire::put_u8(out, 0),
            DrawnPart::Mount => wire::put_u8(out, 1),
            DrawnPart::Limb(slot) => {
                wire::put_u8(out, 2);
                wire::put_str(out, slot);
            }
            DrawnPart::Layer(slot) => {
                wire::put_u8(out, 3);
                wire::put_u8(out, *slot);
            }
            DrawnPart::UpperBody => wire::put_u8(out, 4),
        }
    }
    fn read(r: &mut WireReader<'_>) -> Result<DrawnPart, WireError> {
        Ok(match r.u8()? {
            0 => DrawnPart::Body,
            1 => DrawnPart::Mount,
            2 => DrawnPart::Limb(r.str()?.to_owned()),
            3 => DrawnPart::Layer(r.u8()?),
            4 => DrawnPart::UpperBody,
            other => return Err(WireError::BadTag(other)),
        })
    }
    fn to_script(v: &DrawnPart) -> ambition_extension_sdk::script::ScriptValue {
        use ambition_extension_sdk::script::ScriptValue;
        match v {
            DrawnPart::Body => ScriptValue::Text("body".into()),
            DrawnPart::Mount => ScriptValue::Text("mount".into()),
            DrawnPart::Limb(slot) => ScriptValue::map([("limb", ScriptValue::Text(slot.clone()))]),
            DrawnPart::Layer(0) => ScriptValue::Text("layer".into()),
            DrawnPart::Layer(slot) => ScriptValue::map([("layer", ScriptValue::Int(i64::from(*slot)))]),
            DrawnPart::UpperBody => ScriptValue::Text("upper_body".into()),
        }
    }
    fn from_script(v: &ambition_extension_sdk::script::ScriptValue) -> Result<DrawnPart, String> {
        if let Ok(name) = v.as_text() {
            return match name {
                "body" => Ok(DrawnPart::Body),
                "mount" => Ok(DrawnPart::Mount),
                "layer" => Ok(DrawnPart::Layer(0)),
                "upper_body" => Ok(DrawnPart::UpperBody),
                other => Err(format!("unknown drawn part `{other}`")),
            };
        }
        let fields = ambition_extension_sdk::structure::record_fields(v, &["limb", "layer"])?;
        match fields {
            [(name, slot)] if name == "limb" => Ok(DrawnPart::Limb(slot.as_text()?.to_owned())),
            [(_, slot)] => slot.as_int()?.try_into().map(DrawnPart::Layer).map_err(|_| "a layer's slot is a small whole number".into()),
            _ => Err("a drawn part is a name, #{ limb: .. } or #{ layer: .. }".into()),
        }
    }
}

ambition_extension_sdk::port_record! {
    DrawnRow {
        /// The part drawn: the body, its mount, a limb of the mount, a layer
        /// over the body's row, or the body above its hips.
        on: DrawnPart,
        /// Rows in order of preference: a sheet without the first is drawn
        /// with the next. No names: drawn as the engine would.
        names: Vec<String>,
        /// Seconds into the row.
        elapsed: f32 = 0.0,
        /// Loop the row, or hold its last frame.
        looping: bool = false,
    }
}
ambition_extension_sdk::script_port!(DrawnRowPort);

/// Observe the body the boss conducts, or the boss's own limbs.
///
/// Port card:
///
/// * **Operation** — the body the boss conducts (the one it fights beside,
///   its room's `fights_beside`, else the one it rides): where it is,
///   how fast it moves, its size, the side it faces and whether its art
///   turns with it; its back, when its character authors one
///   (`ambition_mount::BackLedge`), as a world box, and each ledge of
///   one-way ground in it where it is now (a ledge that follows the art
///   where the art has put it); the floor and walls
///   under it in its own live room; and its limbs (its `LimbRig`), each with
///   where it is, its size, where it rests about the mount
///   (`Limb::home_offset`), the health it lost since it was last full,
///   whether the rider holds its pose (`PoseOwnedExternally`), and how many
///   bodies the strike it carries (`ambition.boss.limb_strike`) has hit.
/// * **Owner** — `ambition_boss_encounter::conduct`.
/// * **Scope** — the boss the invocation ran for.
/// * **Time** — `boss_conduct`, at the read cut: after the riders are
///   synced to their mounts.
/// * **Read model** — world units, +Y down; a box is `[min x, min y, max x,
///   max y]`, a ledge is a line `[left x, left y, right x, right y]`. Limbs
///   are in the rig's slot order.
/// * **Absence** — no value without a mount or a limb rig. `back` is `None`
///   when the character has no standing surface;
///   `hall` is `None` when the room cannot be told or has no floor under it.
/// * **Replay** — derived each tick from rollback state.
pub struct MountViewPort;

/// One limb of the mount.
#[derive(Clone, Debug, PartialEq)]
pub struct MountLimb {
    /// The rig's slot name (`hand_left`, `hand_right`).
    pub slot: String,
    pub position: [f32; 2],
    pub size: [f32; 2],
    /// Where it rests, as an offset from the mount's position.
    pub home_offset: [f32; 2],
    /// Its maximum health less its health now.
    pub lost_health: i32,
    /// The rider holds its pose.
    pub held: bool,
    /// Where it touches something solid, when it does: a held limb is
    /// stopped by what it meets, on its own side or through a portal pair it
    /// reaches into, and this is where (in the world, at the far end when it
    /// is through). `None`: it touches nothing.
    pub contact: Option<[f32; 2]>,
    /// How many bodies the strike it carries now has hit: 0 when it carries
    /// none. A new strike (a new generation) starts again at 0, so a count
    /// that grows is a blow that landed.
    pub struck: u32,
}

/// The mount or limb host at the read cut.
#[derive(Clone, Debug, PartialEq)]
pub struct MountView {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub size: [f32; 2],
    pub facing: f32,
    /// Its art does not turn with it (`Unmirrored`).
    pub unmirrored: bool,
    /// Rider center when its feet touch the saddle, if available.
    pub saddle: Option<[f32; 2]>,
    pub back: Option<[f32; 4]>,
    /// Each ledge of one-way ground of its back where it is now, as a line
    /// from its left end to its right end: where a body can stand on it.
    /// Empty for a mount whose character authors no back.
    pub ledges: Vec<[f32; 4]>,
    pub hall: Option<RoomHall>,
    pub limbs: Vec<MountLimb>,
    /// The walkable slope in world coordinates, in segment order. Empty when absent.
    pub slope: Vec<[f32; 2]>,
}

impl Port for MountViewPort {
    const KEY: PortKey = PortKey::new("ambition.boss.mount", 6);
    const ROLE: PortRole = PortRole::Observation;
    type Value = MountView;

    fn encode(v: &MountView, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<MountView, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

/// Request the pose of a limb of the conducted body or of the boss's own rig.
///
/// Port card:
///
/// * **Operation** — with a `hold`, put the limb there with that velocity
///   and facing (an external kinematic constraint, ADR 0024), and hold its
///   pose: the body integrator leaves it alone (`PoseOwnedExternally`), and
///   its ground contact is cleared, so the next step finds the ground again.
///   Without one, let go: the limb keeps where it is and its own vertical
///   speed and falls under its own gravity.
///   A stowed limb follows the host without sweeping from its last position.
/// * **Owner** — `ambition_boss_encounter::conduct`.
/// * **Scope** — the boss the invocation ran for. The limb is `slot` of the
///   rig of the body the boss conducts (`ambition.boss.mount`). A boss that
///   conducts no body, or a slot the rig does not have, is refused with a
///   warning.
/// * **Time** — `boss_conduct`, this tick: the last word before combat
///   reads the limb.
pub struct LimbPosePort;

/// Where a held limb is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimbHold {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    /// `1.0` draws the limb as authored, `-1.0` as its mirror.
    pub facing: f32,
    /// The host draws this limb. The limb's separate body is at rest inside it.
    pub stowed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LimbPose {
    pub slot: String,
    pub hold: Option<LimbHold>,
}

impl Port for LimbPosePort {
    const KEY: PortKey = PortKey::new("ambition.boss.limb_pose", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = LimbPose;

    fn encode(v: &LimbPose, out: &mut Vec<u8>) {
        wire::put_str(out, &v.slot);
        wire::put_opt(out, v.hold, |out, h| {
            wire::put_vec2(out, h.position);
            wire::put_vec2(out, h.velocity);
            wire::put_f32(out, h.facing);
            wire::put_bool(out, h.stowed);
        });
    }

    fn decode(r: &mut WireReader<'_>) -> Result<LimbPose, WireError> {
        Ok(LimbPose {
            slot: r.str()?.to_owned(),
            hold: r.opt(|r| Ok(LimbHold { position: r.vec2()?, velocity: r.vec2()?, facing: r.f32()?, stowed: r.bool()? }))?,
        })
    }
}

/// The request port marker for where the bond of a limb of the body a boss
/// conducts starts.
///
/// Port card:
///
/// * **Operation** — draw the limb's bond (the trail that joins it to its
///   host) from `start`, not from its host's body: a bond that is a module's
///   own (a spell that joins the two portals an arm is in). With no `start`
///   the limb has no bond: it is on its arm, which the mount's picture draws
///   (version 2). Presentation: no simulation state reads it. Asked for each
///   tick: a limb whose bond is not asked for in a tick has its bond from its
///   host's body again.
/// * **Owner** — `ambition_boss_encounter::conduct`, which keeps the limb's
///   `LimbBondStart`. The limb's view carries it.
/// * **Scope** — the boss the invocation ran for; the limb is `slot` of the
///   rig of the body it conducts. A boss that conducts no body, or a slot the rig
///   does not have, is refused with a warning.
/// * **Time** — `boss_conduct`.
pub struct LimbBondPort;

#[derive(Clone, Debug, PartialEq)]
pub struct LimbBond {
    pub slot: String,
    /// Where the bond starts, in world units. `None`: no bond.
    pub start: Option<[f32; 2]>,
}

impl Port for LimbBondPort {
    const KEY: PortKey = PortKey::new("ambition.boss.limb_bond", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = LimbBond;

    fn encode(v: &LimbBond, out: &mut Vec<u8>) {
        wire::put_str(out, &v.slot);
        wire::put_opt(out, v.start, |out, start| wire::put_vec2(out, start));
    }

    fn decode(r: &mut WireReader<'_>) -> Result<LimbBond, WireError> {
        Ok(LimbBond { slot: r.str()?.to_owned(), start: r.opt(|r| r.vec2())? })
    }
}

/// The request port marker for whether a limb of the body a boss conducts can
/// be struck.
///
/// Port card:
///
/// * **Operation** — `open` lets the limb be struck; closed, it refuses
///   damage (its scripted invulnerability). Set each tick the module wants
///   it; the last request of a tick stands, and it stays until the next.
/// * **Owner** — `ambition_boss_encounter::conduct`.
/// * **Scope** — the boss the invocation ran for; the limb is `slot` of the
///   rig of the body it conducts. A boss that conducts no body, or a slot the rig
///   does not have, is refused with a warning.
/// * **Time** — `boss_conduct`, this tick: combat reads it after.
pub struct LimbOpeningPort;

#[derive(Clone, Debug, PartialEq)]
pub struct LimbOpening {
    pub slot: String,
    pub open: bool,
}

impl Port for LimbOpeningPort {
    const KEY: PortKey = PortKey::new("ambition.boss.limb_opening", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = LimbOpening;

    fn encode(v: &LimbOpening, out: &mut Vec<u8>) {
        wire::put_str(out, &v.slot);
        wire::put_bool(out, v.open);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<LimbOpening, WireError> {
        Ok(LimbOpening { slot: r.str()?.to_owned(), open: r.bool()? })
    }
}

/// The request port marker for a blow that a limb of the conducted body took,
/// passed on to the boss.
///
/// Port card:
///
/// * **Operation** — the limb's lost health is healed. With `pass`, unless
///   the encounter refuses damage to the boss now (`BossConduct::invulnerable`),
///   the boss flashes and takes that much damage, and its encounter enters
///   `Death` when the damage kills it. Without `pass` the limb only heals: a
///   blow the module already passed on does not hurt the boss twice.
/// * **Owner** — `ambition_boss_encounter::conduct`.
/// * **Scope** — the boss the invocation ran for; the limb is `slot` of the
///   rig of the body it conducts. A boss that conducts no body, or a slot the rig
///   does not have, is refused with a warning. A limb that lost nothing
///   changes nothing.
/// * **Time** — `boss_conduct`, this tick.
pub struct LimbBlowPort;

#[derive(Clone, Debug, PartialEq)]
pub struct LimbBlow {
    pub slot: String,
    pub pass: bool,
}

impl Port for LimbBlowPort {
    const KEY: PortKey = PortKey::new("ambition.boss.limb_blow", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = LimbBlow;

    fn encode(v: &LimbBlow, out: &mut Vec<u8>) {
        wire::put_str(out, &v.slot);
        wire::put_bool(out, v.pass);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<LimbBlow, WireError> {
        Ok(LimbBlow { slot: r.str()?.to_owned(), pass: r.bool()? })
    }
}

/// The request port marker for a damage box a limb of the conducted rig
/// carries.
///
/// Port card:
///
/// * **Operation** — the limb carries a damage box about its middle, held
///   while it is asked for each tick: a box not asked for in a tick is let
///   go, and a new `generation` replaces it. The box follows the limb, and a
///   portal pair the limb is in cuts it as it cuts the limb
///   (`docs/systems/portals.md`): a fist through
///   a pair hurts at the far end. Each body it reaches is hit once per
///   generation.
/// * **Owner** — `ambition_boss_encounter::conduct`, which keeps the limb's
///   `LimbStrikeBox`.
/// * **Scope** — the boss the invocation ran for; the limb is `slot` of the
///   rig of the body it conducts. A boss that conducts no body, or a slot the rig
///   does not have, is refused with a warning.
/// * **Time** — `boss_conduct`; combat resolves the box this tick.
pub struct LimbStrikePort;

#[derive(Clone, Debug, PartialEq)]
pub struct LimbStrike {
    pub slot: String,
    pub generation: u32,
    pub half_extent: [f32; 2],
    pub damage: i32,
    /// A multiplier over the victim's standard feel-tuned launch.
    pub knockback: f32,
    /// The sound to play when this strike hits a body.
    pub hit_sfx: Option<String>,
}

impl Port for LimbStrikePort {
    const KEY: PortKey = PortKey::new("ambition.boss.limb_strike", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = LimbStrike;

    fn encode(v: &LimbStrike, out: &mut Vec<u8>) {
        wire::put_str(out, &v.slot);
        wire::put_u32(out, v.generation);
        wire::put_vec2(out, v.half_extent);
        wire::put_i32(out, v.damage);
        wire::put_f32(out, v.knockback);
        wire::put_opt(out, v.hit_sfx.as_deref(), wire::put_str);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<LimbStrike, WireError> {
        Ok(LimbStrike {
            slot: r.str()?.to_owned(),
            generation: r.u32()?,
            half_extent: r.vec2()?,
            damage: r.i32()?,
            knockback: r.f32()?,
            hit_sfx: r.opt(|r| Ok(r.str()?.to_owned()))?,
        })
    }
}

/// The request port marker for a launch of the body a boss conducts.
///
/// Port card:
///
/// * **Operation** — launch the mount at `velocity` (world units per second,
///   +Y down), through the body's launch gateway (`BodyFlightState`): the
///   body step spends it. `flinchless` says the launch is the body's own (a
///   hop), not a hit: it does not tumble.
/// * **Owner** — `ambition_boss_encounter::conduct`.
/// * **Scope** — the boss the invocation ran for; the mount is the body it
///   conducts (fights beside, else rides). A boss that conducts no body is
///   refused with a warning.
/// * **Time** — `boss_conduct`; the next body step moves the mount.
pub struct MountLaunchPort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MountLaunch {
    pub velocity: [f32; 2],
    pub flinchless: bool,
}

impl Port for MountLaunchPort {
    const KEY: PortKey = PortKey::new("ambition.boss.mount_launch", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = MountLaunch;

    fn encode(v: &MountLaunch, out: &mut Vec<u8>) {
        wire::put_vec2(out, v.velocity);
        wire::put_bool(out, v.flinchless);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<MountLaunch, WireError> {
        Ok(MountLaunch { velocity: r.vec2()?, flinchless: r.bool()? })
    }
}

/// The request port marker for a walk of the body a boss conducts.
///
/// Port card:
///
/// * **Operation** — the mount walks along the room's floor to `to_x` (world
///   x) at `speed` (world units per second), and stops there; `speed` 0 stops
///   it where it is. A script's walk to a mark (`CommandedMove`): while it
///   walks, its rider does not steer it.
/// * **Owner** — `ambition_boss_encounter::conduct`.
/// * **Scope** — the boss the invocation ran for; the mount is the body it
///   conducts (fights beside, else rides). A boss that conducts no body is
///   refused with a warning.
/// * **Time** — `boss_conduct`; the walk stands until the next request, and
///   the next body step moves the mount.
pub struct MountWalkPort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MountWalk {
    pub to_x: f32,
    pub speed: f32,
}

impl Port for MountWalkPort {
    const KEY: PortKey = PortKey::new("ambition.boss.mount_walk", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = MountWalk;

    fn encode(v: &MountWalk, out: &mut Vec<u8>) {
        wire::put_f32(out, v.to_x);
        wire::put_f32(out, v.speed);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<MountWalk, WireError> {
        Ok(MountWalk { to_x: r.f32()?, speed: r.f32()? })
    }
}

/// The request port marker for a walk of the boss's own body.
///
/// Port card:
///
/// * **Operation** — the boss walks along its floor to `to_x` (world x) at
///   `speed` (world units per second), and stops there; `speed` 0 stops it
///   where it is. A script's walk to a mark (`CommandedMove`), the road a
///   lured boss walks: it moves under its own body step, so it meets walls,
///   falls off ledges and goes through portals as any walking body does.
///   The value is a [`MountWalk`]: the same walk, of the boss itself.
/// * **Owner** — `ambition_boss_encounter::conduct`.
/// * **Scope** — the boss the invocation ran for. A scope that is not a boss
///   is refused.
/// * **Time** — `boss_conduct`; the walk stands until the next request, and
///   the next body step moves the boss.
pub struct BossWalkPort;

impl Port for BossWalkPort {
    const KEY: PortKey = PortKey::new("ambition.boss.walk", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = MountWalk;

    fn encode(v: &MountWalk, out: &mut Vec<u8>) {
        MountWalkPort::encode(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<MountWalk, WireError> {
        MountWalkPort::decode(r)
    }
}

/// The request port marker for a drive of the boss's own body: the script
/// holds its velocity.
///
/// Port card:
///
/// * **Operation** — the boss moves at `velocity` (world units per second,
///   +Y down) under its own body step, so it meets walls and floors and goes
///   through portals as any moving body does. The drive holds until the next
///   request; one with no velocity gives the body back to its pattern. A boss
///   is a free mover with direct velocity, so the drive is its velocity
///   target, written on the same control road as a walk
///   ([`BossWalkPort`]): the body step clamps it to the body's flight
///   terminal. The body has no gravity: a script that wants an arc adds its
///   own (`velocity[1] += g * dt`) each tick. A car drives this way.
///   A drive releases the saddle pose until the drive ends.
/// * **Owner** — `ambition_boss_encounter::conduct`
///   (`ambition_characters::control::CommandedVelocity`).
/// * **Scope** — the boss the invocation ran for. A scope that is not a boss
///   is refused.
/// * **Time** — `boss_conduct`; the next body step moves the boss.
pub struct BossDrivePort;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BossDrive {
    pub velocity: Option<[f32; 2]>,
}

impl Port for BossDrivePort {
    const KEY: PortKey = PortKey::new("ambition.boss.drive", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossDrive;

    fn encode(v: &BossDrive, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossDrive, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    BossDrive {
        /// The velocity to hold (world units per second, +Y down). Omit it to
        /// give the body back to its pattern.
        velocity: Option<[f32; 2]> = None,
    }
}
ambition_extension_sdk::script_port!(BossDrivePort);

/// The request port marker for a beaten boss's yield: it lives on, out of the
/// fight, and talks.
///
/// Port card:
///
/// * **Operation** — the boss yields
///   (`ambition_boss_encounter::yield_boss`): its body lives again at full
///   health and takes no blows, strikes no more, talks as the character
///   `character`, and Interact enters the Yarn node `dialogue`. Its encounter
///   stays beaten and its placement stays cleared, so the arena stays open.
///   The yield waits for the boss's defeat to be recorded: until its
///   placement reads cleared (in its room's held save where rooms rewind
///   alone), a request does nothing, so a script asks on each tick it wants
///   the yield (the end of a finale) and the first one after the record
///   yields. A yielded boss is not changed again, and asking again is not an
///   error.
/// * **Owner** — `ambition_boss_encounter::yielding`.
/// * **Scope** — the boss the invocation ran for. A scope that is not a boss
///   is refused, and so is one that is alive and not yielded (a boss yields
///   only from its defeat).
/// * **Time** — `boss_conduct`; the body is changed when the tick's commands
///   apply.
pub struct BossYieldPort;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BossYield {
    pub character: String,
    pub dialogue: String,
}

impl Port for BossYieldPort {
    const KEY: PortKey = PortKey::new("ambition.boss.yield", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossYield;

    fn encode(v: &BossYield, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossYield, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    BossYield {
        /// The character the yielded body talks as (its catalog id).
        character: String,
        /// The Yarn node Interact enters.
        dialogue: String,
    }
}
ambition_extension_sdk::script_port!(BossYieldPort);

/// The request port marker for a launch of the body a boss fights.
///
/// Port card:
///
/// * **Operation** — launch the boss's target at `velocity` (world units per
///   second, +Y down), through the body's launch gateway (`BodyFlightState`):
///   the body step spends it. It is the reaction of a blow on the body that
///   struck (two blows that meet throw both back): `flinchless` says it does
///   not tumble.
/// * **Owner** — `ambition_boss_encounter::conduct`.
/// * **Scope** — the boss the invocation ran for; the body is its target. A
///   boss with no target is refused with a warning.
/// * **Time** — `boss_conduct`; the next body step moves the body.
pub struct FoeLaunchPort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoeLaunch {
    pub velocity: [f32; 2],
    pub flinchless: bool,
}

impl Port for FoeLaunchPort {
    const KEY: PortKey = PortKey::new("ambition.boss.foe_launch", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = FoeLaunch;

    fn encode(v: &FoeLaunch, out: &mut Vec<u8>) {
        wire::put_vec2(out, v.velocity);
        wire::put_bool(out, v.flinchless);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<FoeLaunch, WireError> {
        Ok(FoeLaunch { velocity: r.vec2()?, flinchless: r.bool()? })
    }
}

/// The request port marker for a worn gear that a body puts on or takes off.
///
/// Port card:
///
/// * **Operation** — with `on`, the body wears the gear `gear` (a
///   `worn_gear` row: a space helmet): its equipment row (the gear id, in the
///   gear's exclusive slot) goes into the body's `WornEquipment`, and replaces
///   the gear in that slot. Without `on`, the body takes the gear off. A body
///   that already wears it (or does not) changes nothing. The render draws
///   the gear on the body's anchor part (`docs/systems/worn-gear.md`).
/// * **Owner** — `ambition_boss_encounter::conduct`.
/// * **Scope** — the boss the invocation ran for, the mount it rides, or the
///   body it targets ([`Wearer`]). A body that is not there, or a gear id that
///   no content declares, is refused with a warning.
/// * **Time** — `boss_conduct`; the gear stays on until a request takes it
///   off. The equipment row is rollback state.
pub struct WearPort;

/// The body a [`Wear`] puts a gear on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wearer {
    /// The boss the invocation ran for.
    Boss,
    /// The mount that boss rides.
    Mount,
    /// The body that boss targets.
    Target,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wear {
    pub who: Wearer,
    /// The gear id (a `worn_gear` row).
    pub gear: String,
    /// Put it on (`true`) or take it off.
    pub on: bool,
}

impl Port for WearPort {
    const KEY: PortKey = PortKey::new("ambition.boss.wear", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = Wear;

    fn encode(v: &Wear, out: &mut Vec<u8>) {
        wire::put_u8(
            out,
            match v.who {
                Wearer::Boss => 0,
                Wearer::Mount => 1,
                Wearer::Target => 2,
            },
        );
        wire::put_str(out, &v.gear);
        wire::put_bool(out, v.on);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Wear, WireError> {
        let who = match r.u8()? {
            0 => Wearer::Boss,
            1 => Wearer::Mount,
            2 => Wearer::Target,
            other => return Err(WireError::BadTag(other)),
        };
        Ok(Wear { who, gear: r.str()?.to_owned(), on: r.bool()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round<P: Port>(v: &P::Value) -> P::Value {
        let mut out = Vec::new();
        P::encode(v, &mut out);
        let mut r = WireReader::new(&out);
        let back = P::decode(&mut r).unwrap();
        r.finish().unwrap();
        back
    }

    #[test]
    fn move_phase_edges_distinguish_continuation_recovery_and_timer_reset() {
        let tell = BossMovePhase { mv: "lash", striking: false, remaining: 1.0 };
        let strike = BossMovePhase { striking: true, ..tell };
        assert!(tell.entered_from(None, 0.0));
        assert!(!tell.entered_from(Some(("lash", false)), 1.1));
        assert!(strike.entered_from(Some(("lash", false)), 0.1));
        assert!(!strike.entered_from(Some(("lash", true)), 1.1));
        assert!(strike.entered_from(Some(("lash", true)), 0.2));
        assert!(strike.entered_from(Some(("slam", true)), 1.0));
        assert!(strike.entered_from(None, 0.0));
        assert!(tell.entered_from(Some(("lash", true)), 0.0));
    }

    #[test]
    fn the_conduct_values_survive_the_wire() {
        let conduct = BossConduct {
            position: [1.0, 2.0],
            velocity: [3.0, -4.0],
            facing: -1.0,
            side: 1.0,
            alive: true,
            telegraph: Some(LiveMove { key: "noodle_lash".into(), remaining: 0.5 }),
            active: None,
            target: Some([9.0, 8.0]),
            hall: Some(RoomHall { floor: 900.0, left: 10.0, right: 1500.0 }),
            driven: false,
            enraged: true,
            holding: true,
            minions: 3,
            between_phases: true,
            room: Some([1280.0, 720.0]),
            health: -2,
            invulnerable: true,
            target_body: Some(BodyBox {
                position: [9.5, 7.0],
                size: [24.0, 40.0],
                swing: Some(BodySwing { since: 0.1, hurts_in: 0.05, live: false, ends_in: 0.3 }),
            }),
            size: [40.0, 60.0],
            awake: true,
            predecessor: Some(Predecessor { position: [600.0, 780.0], size: [84.0, 140.0], side: -1.0, alive: false, hall: Some(RoomHall { floor: 900.0, left: 40.0, right: 1200.0 }) }),
            reach: Some([12.0, REACH_CAP, 0.0, 33.5]),
            points: vec![DrawnPoint { name: "core".into(), at: [3.5, -7.25] }],
            route: vec![[0.0, 1.0], [2.5, -3.0]],
            practice: true,
        };
        assert_eq!(round::<BossConductPort>(&conduct), conduct);
        use ambition_extension_sdk::script::ScriptPort;
        assert_eq!(BossConductPort::from_script(&BossConductPort::to_script(&conduct)).unwrap(), conduct);
        let at_rest = BossConduct { target_body: Some(BodyBox { position: [1.0, 2.0], size: [3.0, 4.0], swing: None }), ..conduct.clone() };
        assert_eq!(round::<BossConductPort>(&at_rest), at_rest);
        let bare = BossConduct { telegraph: None, active: Some(LiveMove { key: "x".into(), remaining: 1.0 }), target: None, hall: None, target_body: None, predecessor: None, reach: None, points: Vec::new(), route: Vec::new(), ..conduct };
        assert_eq!(round::<BossConductPort>(&bare), bare);
        for guarded in [false, true] {
            assert_eq!(round::<BossGuardPort>(&BossGuard { guarded }), BossGuard { guarded });
        }
        for pose in [None, Some(Pose { position: [1.0, 1.0], velocity: [0.0, 2.0] })] {
            for side in [None, Some(-1.0)] {
                let v = ConductedPose { pose, side };
                assert_eq!(round::<ConductedPosePort>(&v), v);
            }
        }
        for on in [DrawnPart::Body, DrawnPart::Mount, DrawnPart::Limb("hand_left".into()), DrawnPart::Layer(0), DrawnPart::Layer(2), DrawnPart::UpperBody] {
            for names in [Vec::new(), vec!["hit".to_string(), "rest".to_string()]] {
                let v = DrawnRow { on: on.clone(), names, elapsed: 0.25, looping: true };
                assert_eq!(round::<DrawnRowPort>(&v), v);
            }
        }
    }

    #[test]
    fn a_mount_view_survives_the_wire() {
        let fist = MountLimb {
            slot: "hand_left".into(),
            position: [700.0, 1000.0],
            size: [130.0, 100.0],
            home_offset: [-270.0, -70.0],
            lost_health: 3,
            held: true,
            contact: Some([700.0, 1050.0]),
            struck: 1,
        };
        let view = MountView {
            position: [900.0, 1040.0],
            velocity: [0.0, -520.0],
            size: [439.4, 414.7],
            facing: -1.0,
            unmirrored: true,
            saddle: Some([950.0, 930.0]),
            back: Some([692.0, 1030.25, 1069.0, 1044.25]),
            ledges: vec![[692.0, 1030.25, 800.0, 1030.25], [960.0, 1028.0, 1069.0, 1032.0]],
            hall: Some(RoomHall { floor: 1250.0, left: 48.0, right: 1800.0 }),
            limbs: vec![fist.clone(), MountLimb { slot: "hand_right".into(), held: false, lost_health: 0, contact: None, struck: 0, ..fist }],
            slope: vec![[10.0, 20.0], [30.0, 40.0]],
        };
        assert_eq!(round::<MountViewPort>(&view), view);
        use ambition_extension_sdk::script::ScriptPort;
        assert_eq!(MountViewPort::from_script(&MountViewPort::to_script(&view)).unwrap(), view);
        let bare = MountView { saddle: None, back: None, ledges: Vec::new(), hall: None, limbs: Vec::new(), ..view };
        assert_eq!(round::<MountViewPort>(&bare), bare);
        for flinchless in [false, true] {
            let launch = MountLaunch { velocity: [0.0, -520.0], flinchless };
            assert_eq!(round::<MountLaunchPort>(&launch), launch);
            let walk = MountWalk { to_x: if flinchless { -40.5 } else { 900.0 }, speed: 135.0 };
            assert_eq!(round::<MountWalkPort>(&walk), walk);
            let foe = FoeLaunch { velocity: [12.0, -340.0], flinchless };
            assert_eq!(round::<FoeLaunchPort>(&foe), foe);
            for who in [Wearer::Boss, Wearer::Mount, Wearer::Target] {
                let wear = Wear { who, gear: "space_helmet".into(), on: flinchless };
                assert_eq!(round::<WearPort>(&wear), wear);
            }
        }
        for flag in [false, true] {
            let opening = LimbOpening { slot: "hand_left".into(), open: flag };
            assert_eq!(round::<LimbOpeningPort>(&opening), opening);
            let bond = LimbBond { slot: "hand_left".into(), start: flag.then_some([12.5, 840.25]) };
            assert_eq!(round::<LimbBondPort>(&bond), bond);
            let blow = LimbBlow { slot: "hand_right".into(), pass: flag };
            assert_eq!(round::<LimbBlowPort>(&blow), blow);
            let strike = LimbStrike {
                slot: "hand_right".into(),
                generation: 3,
                half_extent: [40.0, 30.0],
                damage: if flag { 2 } else { -1 },
                knockback: 1.4,
                hit_sfx: flag.then(|| "test.contact".into()),
            };
            assert_eq!(round::<LimbStrikePort>(&strike), strike);
        }
        for hold in [None, Some(LimbHold { position: [630.0, 970.0], velocity: [12.0, -3.0], facing: -1.0, stowed: false })] {
            let v = LimbPose { slot: "hand_left".into(), hold };
            assert_eq!(round::<LimbPosePort>(&v), v);
        }
    }
}

mod script;
