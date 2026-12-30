//! The boss domain's extension trigger port.
//!
//! Port card (`docs/planning/engine/extension-domain-contracts.md`):
//!
//! * **Operation** — whether a boss's pattern pressed `Special(<key>)` this
//!   tick. The entry's selector is the key.
//! * **Owner** — `ambition_boss_encounter::extension::queue_boss_special_casts`
//!   reads `ActorActionMessage::Special` and the boss's components.
//! * **Scope** — one invocation for EACH boss, EACH tick the phase runs, for
//!   each bound key, with [`BossCaster::pressed`]. A boss pattern presses a
//!   special on every tick of its beat, so a technique that acts once per
//!   beat must see the ticks with no press to know that a beat ended. (The
//!   simulation tick cannot tell it: it also advances while gameplay is
//!   suspended, and a beat continues across a pause.) Several presses of one
//!   key by one boss in one tick are one press; the last gives the move use.
//! * **Time** — `technique_execution`. Kinematics and the tracked target are
//!   this tick's settled values.
//! * **Read model** — world units, +Y DOWN (the engine's frame: top-left
//!   origin); `facing` is the sign of the body's
//!   facing (`1.0` or `-1.0`). `telegraphing` is true while the boss's
//!   pattern telegraphs THIS key, the ticks before the presses.
//! * **Version 2** (2026-10-01): adds `telegraphing`, and gives the authored
//!   `projectile_offset` itself instead of one technique's origin made from
//!   it — the echo fan adds it as is, the eye beam mirrors it by facing.
//! * **Version 3** (2026-10-01): adds the boss's combat box (`body_center`,
//!   `body_half_size`), the box its hits are judged against; a stomp's
//!   shock line stands on its bottom face.
//! * **Version 4** (2026-10-01): adds `room_size`, the size of the live room
//!   the boss is in (OW1 cut 7n: a technique sizes its volley by the boss's
//!   OWN room, never by "the" room).
//! * **Absence** — `target` is `None` when the boss tracks nothing.
//!   `room_size` is `None` when the boss's live room cannot be told.
//! * **Idle** — an invocation is IDLE when the key is neither pressed nor
//!   telegraphed. An entry that declares `IdlePolicy::ResetState` is not
//!   called on those ticks; its records go back to their initial values.
//! * **Replay** — the value is derived each tick from rollback state; the
//!   port keeps nothing between ticks.

use ambition_extension_sdk::wire::{self, WireReader, WireError};
use ambition_extension_sdk::{Port, PortKey, PortRole};

/// The trigger port marker.
pub struct BossSpecialCast;

impl Port for BossSpecialCast {
    const KEY: PortKey = PortKey::new("ambition.boss.special_cast", 5);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = BossCaster;

    fn encode(v: &BossCaster, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossCaster, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

/// The boss that pressed the special, at the read cut.
#[derive(Clone, Debug, PartialEq)]
pub struct BossCaster {
    /// True when the boss pressed the selector key this tick.
    pub pressed: bool,
    /// True while the boss's pattern telegraphs the selector key.
    pub telegraphing: bool,
    /// How far through its telegraph the pattern is, zero to one: one when
    /// the strike comes. Zero while it does not telegraph the selector key.
    pub telegraph_progress: f32,
    /// False when the boss has no health left.
    pub alive: bool,
    /// The body's position.
    pub position: [f32; 2],
    /// `1.0` faces +x, `-1.0` faces -x.
    pub facing: f32,
    /// The boss's authored projectile-origin offset from its position, as
    /// authored (not mirrored by facing).
    pub projectile_offset: [f32; 2],
    /// The centre of the boss's combat box.
    pub body_center: [f32; 2],
    /// The half size of the boss's combat box. Its feet are at
    /// `body_center.y + body_half_size.y` (+Y is down).
    pub body_half_size: [f32; 2],
    /// The centre of the body the boss tracks, or the tracked point when the
    /// target is not a body.
    pub target: Option<[f32; 2]>,
    /// The size of the live room the boss is in. Its playable area is
    /// `0..room_size` in world units.
    pub room_size: Option<[f32; 2]>,
}

ambition_extension_sdk::port_record! {
    BossCaster {
        /// The pattern requests this move now.
        pressed: bool,
        /// The pattern warns of this move now.
        telegraphing: bool,
        /// How far through that telegraph the pattern is, from zero to one.
        telegraph_progress: f32,
        /// The boss has health left.
        alive: bool,
        /// Body centre in world units, +Y down.
        position: [f32; 2],
        /// The body's facing sign.
        facing: f32,
        /// Authored projectile offset, before facing applies.
        projectile_offset: [f32; 2],
        /// Combat box centre in world units.
        body_center: [f32; 2],
        /// Combat box half size.
        body_half_size: [f32; 2],
        /// Tracked target position, or unit when absent.
        target: Option<[f32; 2]>,
        /// The scope's live room size, or unit when absent.
        room_size: Option<[f32; 2]>,
    }
}

ambition_extension_sdk::script_port!(BossSpecialCast);

/// The boss domain's summon request port.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — bring a character into the boss's encounter: a minion.
/// * **Owner** — `ambition_boss_encounter::extension`, which lowers it into
///   `SummonRequest` → character construction, the summon executor's one road.
/// * **Scope and grant** — only a BOSS can summon: a request for a body
///   that is not a boss is refused. The minion joins the boss's encounter.
///   It fights on the side [`SummonSide`] names: the boss's own, the
///   enemies', or the player's (an ally who comes to the player's aid; the
///   boss accepts its hits as it accepts the player's).
/// * **Status** — `holds` names the statuses the body holds from birth
///   (`SummonSpec::holds`): the module bound to such a status ticks the body
///   in `technique_execution` (`ambition.body.status_tick`).
/// * **Identity** — the minion's id is `<label>:<boss id>:<serial…>`, joined
///   with `:`. The module gives the label and the serial (a strike counter,
///   from its own records, so a rollback replays the same ids); the boss id
///   comes from the boss. An empty label, or one with a `:`, is refused.
/// * **Time** — offered in `technique_execution`. The summon executor makes
///   the minion this tick.
/// * **Read model** — world units, +Y down.
/// * **Result** — submitted is not applied: a `character_id` that names no
///   character makes a generic body. No acknowledgement port yet.
pub struct BossSummonPort;

/// A minion a boss module asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct BossSummon {
    /// The id namespace: a stable name of the technique's summons.
    pub label: String,
    /// The minion's number in that namespace, for the boss.
    pub serial: Vec<u32>,
    pub position: [f32; 2],
    pub half_size: [f32; 2],
    /// The character the minion is made from.
    pub character_id: String,
    /// Health for this minion; `None` keeps the character's own.
    pub health: Option<u32>,
    /// Whether the minion keeps the character's contact hazard.
    pub keeps_contact_damage: bool,
    /// The side the minion fights on.
    pub side: SummonSide,
    /// The statuses the minion holds from birth.
    pub holds: Vec<String>,
}

/// The side a summoned body fights on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SummonSide {
    /// An enemy like any other (`HitSide::Enemy`).
    #[default]
    Enemy,
    /// The boss's own side (`HitSide::Boss`): the boss's own volumes pass
    /// through it.
    Boss,
    /// The player's side (`HitSide::Player`): its hits land on the boss.
    Player,
}

// The script names the same three factions as the native request.
impl ambition_extension_sdk::structure::Field<SummonSide> for SummonSide {
    fn shape() -> ambition_extension_sdk::structure::Shape {
        ambition_extension_sdk::structure::Shape::Text
    }
    fn put(value: &SummonSide, out: &mut Vec<u8>) {
        wire::put_u8(out, match value { Self::Enemy => 0, Self::Boss => 1, Self::Player => 2 });
    }
    fn read(r: &mut WireReader<'_>) -> Result<SummonSide, WireError> {
        Ok(match r.u8()? {
            0 => Self::Enemy, 1 => Self::Boss, 2 => Self::Player,
            n => return Err(WireError::BadTag(n)),
        })
    }
    fn to_script(value: &SummonSide) -> ambition_extension_sdk::script::ScriptValue {
        ambition_extension_sdk::script::ScriptValue::Text(match value {
            Self::Enemy => "enemy", Self::Boss => "boss", Self::Player => "player",
        }.into())
    }
    fn from_script(value: &ambition_extension_sdk::script::ScriptValue) -> Result<SummonSide, String> {
        match value.as_text()? {
            "enemy" => Ok(Self::Enemy), "boss" => Ok(Self::Boss), "player" => Ok(Self::Player),
            other => Err(format!("unknown summon side `{other}`")),
        }
    }
}

ambition_extension_sdk::port_record! {
    BossSummon {
        label: String,
        serial: Vec<u32>,
        position: [f32; 2],
        half_size: [f32; 2],
        character_id: String,
        health: Option<u32> = None,
        keeps_contact_damage: bool = false,
        side: SummonSide = SummonSide::Enemy,
        holds: Vec<String> = Vec::new(),
    }
}
ambition_extension_sdk::script_port!(BossSummonPort);

ambition_extension_sdk::port_record! {
    BossDismissSummon {
        label: String,
        serial: Vec<u32>,
    }
}
ambition_extension_sdk::script_port!(BossDismissSummonPort);

ambition_extension_sdk::port_record! {
    BossPlaceSummon {
        label: String,
        serial: Vec<u32>,
        position: [f32; 2],
    }
}
ambition_extension_sdk::script_port!(BossPlaceSummonPort);

ambition_extension_sdk::port_record! {
    BossPerform {
        label: String,
        serial: Vec<u32>,
        /// The row of its sheet the minion plays. Omit the row to let it go into the fight.
        row: Option<String> = None,
        /// Whether a hit leaves it at 1 health and does not end it.
        spared: bool = false,
    }
}
ambition_extension_sdk::script_port!(BossPerformPort);

ambition_extension_sdk::port_record! {
    BossSizeSummon {
        label: String,
        serial: Vec<u32>,
        /// How tall it stands, in world units.
        height: f32,
    }
}
ambition_extension_sdk::script_port!(BossSizeSummonPort);

/// Read the current phase and the bodies this boss summoned in its live room.
/// Only actual constructed bodies are included, not submitted requests.
/// Entries are in label and serial order. Dead bodies can still be present.
/// The adapter verifies the spawn parent as well as the feature identity.
pub struct BossRosterPort;

#[derive(Clone, Debug, PartialEq)]
pub struct BossRoster {
    pub phase: String,
    pub summons: Vec<BossSummonView>,
    /// Live opponents in this room, in order of distance from the boss.
    pub challengers: Vec<Challenger>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Challenger {
    pub position: [f32; 2],
    pub size: [f32; 2],
    pub controlled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BossSummonView {
    pub label: String,
    pub serial: Vec<u32>,
    pub position: [f32; 2],
    pub health: i32,
    pub alive: bool,
}

ambition_extension_sdk::port_record! {
    BossSummonView {
        label: String,
        serial: Vec<u32>,
        position: [f32; 2],
        health: i32,
        alive: bool,
    }
}
ambition_extension_sdk::port_record! {
    Challenger {
        position: [f32; 2],
        size: [f32; 2],
        controlled: bool,
    }
}
ambition_extension_sdk::port_record! {
    BossRoster {
        phase: String,
        challengers: Vec<Challenger>,
        summons: Vec<BossSummonView>,
    }
}
impl Port for BossRosterPort {
    const KEY: PortKey = PortKey::new("ambition.boss.roster", 2);
    const ROLE: PortRole = PortRole::Observation;
    type Value = BossRoster;
    fn encode(v: &BossRoster, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<BossRoster, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}
ambition_extension_sdk::script_port!(BossRosterPort);

impl Port for BossSummonPort {
    /// Version 3 (2026-10-21): `side` replaces `on_boss_side` and can be
    /// the player's; `holds`.
    const KEY: PortKey = PortKey::new("ambition.boss.summon", 3);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossSummon;

    fn encode(v: &BossSummon, out: &mut Vec<u8>) {
        wire::put_str(out, &v.label);
        wire::put_u32(out, v.serial.len() as u32);
        for n in &v.serial {
            wire::put_u32(out, *n);
        }
        wire::put_vec2(out, v.position);
        wire::put_vec2(out, v.half_size);
        wire::put_str(out, &v.character_id);
        wire::put_opt(out, v.health, wire::put_u32);
        wire::put_bool(out, v.keeps_contact_damage);
        wire::put_u8(
            out,
            match v.side {
                SummonSide::Enemy => 0,
                SummonSide::Boss => 1,
                SummonSide::Player => 2,
            },
        );
        wire::put_u32(out, v.holds.len() as u32);
        for kind in &v.holds {
            wire::put_str(out, kind);
        }
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossSummon, WireError> {
        let label = r.str()?.to_owned();
        let len = r.u32()?;
        let serial = (0..len).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
        Ok(BossSummon {
            label,
            serial,
            position: r.vec2()?,
            half_size: r.vec2()?,
            character_id: r.str()?.to_owned(),
            health: r.opt(WireReader::u32)?,
            keeps_contact_damage: r.bool()?,
            side: match r.u8()? {
                0 => SummonSide::Enemy,
                1 => SummonSide::Boss,
                2 => SummonSide::Player,
                n => return Err(WireError::BadTag(n)),
            },
            holds: {
                let len = r.u32()?;
                (0..len).map(|_| r.str().map(str::to_owned)).collect::<Result<Vec<_>, _>>()?
            },
        })
    }
}

/// The boss domain's request port for sending away a minion of its own.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — the boss's minion named by `label` and `serial` (the
///   pair its [`BossSummonPort`] request gave it) leaves the world: a band
///   member who puts down an instrument to be called into the fight.
/// * **Owner** — `ambition_boss_encounter::extension`.
/// * **Scope and grant** — only a BOSS, and only a body it summoned: the
///   minion's id is the boss's (`<label>:<boss id>:<serial…>`) and the
///   simulation made it with the boss as its parent. A request that names
///   no such body changes nothing.
/// * **Time** — `technique_execution` and `boss_conduct`; the body is gone
///   before the next tick.
/// * **Result** — submitted is not applied: no acknowledgement port.
pub struct BossDismissSummonPort;

/// The minion a boss sends away: the `label` and `serial` it was summoned with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BossDismissSummon {
    pub label: String,
    pub serial: Vec<u32>,
}

impl BossDismissSummon {
    /// The minion's id for the boss `boss_id`, as [`BossSummon::id`] gives it.
    pub fn id(&self, boss_id: &str) -> Option<String> {
        minion_id(&self.label, &self.serial, boss_id)
    }
}

impl Port for BossDismissSummonPort {
    const KEY: PortKey = PortKey::new("ambition.boss.dismiss_summon", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossDismissSummon;

    fn encode(v: &BossDismissSummon, out: &mut Vec<u8>) {
        wire::put_str(out, &v.label);
        wire::put_u32(out, v.serial.len() as u32);
        for n in &v.serial {
            wire::put_u32(out, *n);
        }
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossDismissSummon, WireError> {
        let label = r.str()?.to_owned();
        let len = r.u32()?;
        let serial = (0..len).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
        Ok(BossDismissSummon { label, serial })
    }
}

/// The boss domain's request port for moving a minion of its own.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — the boss's minion named by `label` and `serial` (the
///   pair its [`BossSummonPort`] request gave it) is put at `position` (its
///   centre, world px) and stilled: a piece the boss slides, such as a
///   crystal a struck blow shoves along its track. The boss says where; the
///   move is not swept, so the boss keeps it inside its arena.
/// * **Owner** — `ambition_boss_encounter::extension`.
/// * **Scope and grant** — only a BOSS, and only a body it summoned (as
///   [`BossDismissSummonPort`]). A request that names no such body changes
///   nothing.
/// * **Time** — `boss_conduct`; the body is there before the next tick.
/// * **Result** — submitted is not applied: no acknowledgement port. The
///   roster reads the body where it is.
pub struct BossPlaceSummonPort;

/// Where a boss puts one of its minions.
#[derive(Clone, Debug, PartialEq)]
pub struct BossPlaceSummon {
    pub label: String,
    pub serial: Vec<u32>,
    pub position: [f32; 2],
}

impl BossPlaceSummon {
    /// The minion's id for the boss `boss_id`, as [`BossSummon::id`] gives it.
    pub fn id(&self, boss_id: &str) -> Option<String> {
        minion_id(&self.label, &self.serial, boss_id)
    }
}

impl Port for BossPlaceSummonPort {
    const KEY: PortKey = PortKey::new("ambition.boss.place_summon", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossPlaceSummon;

    fn encode(v: &BossPlaceSummon, out: &mut Vec<u8>) {
        wire::put_str(out, &v.label);
        wire::put_u32(out, v.serial.len() as u32);
        for n in &v.serial {
            wire::put_u32(out, *n);
        }
        wire::put_f32(out, v.position[0]);
        wire::put_f32(out, v.position[1]);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossPlaceSummon, WireError> {
        let label = r.str()?.to_owned();
        let len = r.u32()?;
        let serial = (0..len).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
        let position = [r.f32()?, r.f32()?];
        Ok(BossPlaceSummon { label, serial, position })
    }
}

/// The boss domain's request port for a minion that performs before it fights.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — with a `row`, the boss's minion named by `label` and
///   `serial` plays that row of its sheet in a loop and takes no part in the
///   fight: it does not act, its touch does not hurt, and nothing can hurt
///   it. With no `row`, the minion stops and fights as it was summoned to.
///   It is one body throughout.
/// * **Owner** — `ambition_boss_encounter::extension`.
/// * **Scope and grant** — only a BOSS, and only a body it summoned (as
///   [`BossDismissSummonPort`]). A request that names no such body changes
///   nothing, so a boss can ask before the summon is built.
/// * **Time** — `boss_conduct`. A performance continues until a request with
///   no `row`; a repeated request changes nothing. `spared` holds for the tick
///   of the request, so a boss that spares a minion asks on every tick.
/// * **Result** — submitted is not applied: no acknowledgement port.
pub struct BossPerformPort;

/// What one of a boss's minions plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BossPerform {
    pub label: String,
    pub serial: Vec<u32>,
    pub row: Option<String>,
    pub spared: bool,
}

impl BossPerform {
    /// The minion's id for the boss `boss_id`, as [`BossSummon::id`] gives it.
    pub fn id(&self, boss_id: &str) -> Option<String> {
        minion_id(&self.label, &self.serial, boss_id)
    }
}

impl Port for BossPerformPort {
    const KEY: PortKey = PortKey::new("ambition.boss.perform", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossPerform;

    fn encode(v: &BossPerform, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossPerform, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

/// The boss domain's request port for how tall a minion stands.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — the boss's minion named by `label` and `serial` stands
///   `height` world units tall, with its width, its drawing and its hurt
///   volumes in proportion and its feet where they were. A character has one
///   size in the world; this is its size on one boss's stage.
/// * **Owner** — `ambition_boss_encounter::extension`.
/// * **Scope and grant** — only a BOSS, and only a body it summoned (as
///   [`BossDismissSummonPort`]). A request that names no such body changes
///   nothing, so a boss can ask before the summon is built.
/// * **Time** — `boss_conduct`. A repeated request changes nothing.
/// * **Result** — submitted is not applied: no acknowledgement port.
pub struct BossSizeSummonPort;

#[derive(Clone, Debug, PartialEq)]
pub struct BossSizeSummon {
    pub label: String,
    pub serial: Vec<u32>,
    pub height: f32,
}

impl BossSizeSummon {
    /// The minion's id for the boss `boss_id`, as [`BossSummon::id`] gives it.
    pub fn id(&self, boss_id: &str) -> Option<String> {
        minion_id(&self.label, &self.serial, boss_id)
    }
}

impl Port for BossSizeSummonPort {
    const KEY: PortKey = PortKey::new("ambition.boss.size_summon", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BossSizeSummon;

    fn encode(v: &BossSizeSummon, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BossSizeSummon, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

impl BossSummon {
    /// The minion's id for the boss `boss_id`, or `None` when the label is
    /// refused.
    pub fn id(&self, boss_id: &str) -> Option<String> {
        minion_id(&self.label, &self.serial, boss_id)
    }
}

/// The id of the minion that the boss `boss_id` summoned with this name, or
/// `None` when the label is refused.
fn minion_id(label: &str, serial: &[u32], boss_id: &str) -> Option<String> {
    if label.is_empty() || label.contains(':') {
        return None;
    }
    let mut id = format!("{label}:{boss_id}");
    for n in serial {
        id.push(':');
        id.push_str(&n.to_string());
    }
    Some(id)
}

pub mod conduct;
pub use conduct::{
    BodyBox, BodySwing, REACH_CAP, BossMovePhase, BossConduct, BossConductPort, DrawnPoint, Predecessor, BossGuard, BossGuardPort, BossVitals, BossIntangible, BossIntangiblePort, BossVitalsPort, BossScale, BossScalePort, BossStage, BossStagePort, ConductedPose, ConductedPosePort, DrawnPart, DrawnRow, DrawnRowPort,
    LimbBlow, LimbBlowPort, LimbBond, LimbBondPort, LimbHold, LimbOpening, LimbOpeningPort, LimbPose, LimbPosePort, LimbStrike, LimbStrikePort, MountLaunch, MountLaunchPort, MountWalk, MountWalkPort, BossDrive, BossDrivePort, BossWalkPort, BossYield, BossYieldPort, FoeLaunch, FoeLaunchPort, LiveMove, MountLimb, MountView, MountViewPort, Pose, RoomHall, Wear, WearPort, Wearer,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summon_id_is_label_boss_and_serial() {
        let mut s = BossSummon {
            label: "gradient_sentinel_cascade".into(),
            serial: vec![3, 1],
            position: [0.0, 0.0],
            half_size: [1.0, 1.0],
            character_id: "npc_ai_slop".into(),
            health: None,
            keeps_contact_damage: true,
            side: SummonSide::Enemy,
            holds: Vec::new(),
        };
        assert_eq!(s.id("gs").as_deref(), Some("gradient_sentinel_cascade:gs:3:1"));
        s.label = "a:b".into();
        assert_eq!(s.id("gs"), None);
        s.label = String::new();
        assert_eq!(s.id("gs"), None);
    }

    #[test]
    fn a_summon_survives_the_wire() {
        let s = BossSummon {
            label: "x".into(),
            serial: vec![7],
            position: [1.5, -2.0],
            half_size: [3.0, 4.0],
            character_id: "npc".into(),
            health: Some(9),
            keeps_contact_damage: false,
            side: SummonSide::Player,
            holds: vec!["a".into(), "b".into()],
        };
        let mut out = Vec::new();
        BossSummonPort::encode(&s, &mut out);
        let mut r = WireReader::new(&out);
        assert_eq!(BossSummonPort::decode(&mut r).unwrap(), s);
        r.finish().unwrap();
    }
}

#[cfg(test)]
mod roster_script_tests {
    use super::*;
    use ambition_extension_sdk::script::ScriptPort;

    #[test]
    fn summon_and_roster_script_forms_preserve_identity() {
        let summon = BossSummon {
            label: "reaper_basis".into(), serial: vec![5, 2],
            position: [320.0, 540.0], half_size: [21.0, 21.0],
            character_id: "gram_reaper_basis_node".into(), health: Some(2),
            keeps_contact_damage: false, side: SummonSide::Boss, holds: vec![],
        };
        assert_eq!(BossSummonPort::from_script(&BossSummonPort::to_script(&summon)).unwrap(), summon);
        let dismissal = BossDismissSummon { label: summon.label.clone(), serial: summon.serial.clone() };
        assert_eq!(BossDismissSummonPort::from_script(&BossDismissSummonPort::to_script(&dismissal)).unwrap(), dismissal);
        let placed = BossPlaceSummon { label: summon.label.clone(), serial: summon.serial.clone(), position: [12.5, -3.0] };
        assert_eq!(BossPlaceSummonPort::from_script(&BossPlaceSummonPort::to_script(&placed)).unwrap(), placed);
        let mut bytes = Vec::new();
        BossPlaceSummonPort::encode(&placed, &mut bytes);
        assert_eq!(BossPlaceSummonPort::decode(&mut WireReader::new(&bytes)).unwrap(), placed);
        for (row, spared) in [(Some("band_drums".to_owned()), false), (None, true)] {
            let plays = BossPerform { label: summon.label.clone(), serial: summon.serial.clone(), row, spared };
            assert_eq!(BossPerformPort::from_script(&BossPerformPort::to_script(&plays)).unwrap(), plays);
            let mut bytes = Vec::new();
            BossPerformPort::encode(&plays, &mut bytes);
            assert_eq!(BossPerformPort::decode(&mut WireReader::new(&bytes)).unwrap(), plays);
        }
        let roster = BossRoster { phase: "phase2".into(),
            challengers: vec![Challenger { position: [32.0, 18.0], size: [14.0, 20.0], controlled: true }],
            summons: vec![BossSummonView {
            label: summon.label.clone(), serial: summon.serial.clone(), position: summon.position,
            health: 0, alive: false,
        }] };
        assert_eq!(BossRosterPort::from_script(&BossRosterPort::to_script(&roster)).unwrap(), roster);
        let mut bytes = Vec::new();
        BossRosterPort::encode(&roster, &mut bytes);
        let mut reader = WireReader::new(&bytes);
        assert_eq!(BossRosterPort::decode(&mut reader).unwrap(), roster);
        reader.finish().unwrap();
    }
}
