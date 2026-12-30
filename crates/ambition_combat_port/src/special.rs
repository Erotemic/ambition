//! The ports of a fighter's special: what a special move does when its fighter
//! presses it, decided by a module in `technique_execution`
//! (`ambition_extension_sdk::phases::TECHNIQUE_EXECUTION`).
//!
//! A move authors an effect at a timeline event, a window's sustain slot or a
//! flow `Emit` node (`TechniqueDelivery::Action`). When the key of that effect
//! is bound by a module, the module decides what it does, from the fighter's
//! facts and the params the move authors. A game's special can then be a
//! module and not Rust in the demo crate.

use ambition_extension_sdk::wire::{self, WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

/// The trigger port marker for an effect of a move: a move (data) calls a
/// module.
///
/// Port card:
///
/// * **Operation** — a body pressed the special whose effect key is the
///   selector this tick. The selector is the key a move authors
///   (`Special("smash.riposte_strike")`).
/// * **Owner** — `ambition_combat::extension::special`, which reads
///   `ActorActionMessage::Special`.
/// * **Scope** — one invocation for each press: a body that presses one key
///   two times in one tick is invoked two times, in the order of the
///   presses. A body that pressed nothing is not invoked.
/// * **Time** — `technique_execution`. The body's kinematics are this tick's
///   settled values.
/// * **Read model** — world units, +Y down. `facing` is the sign of the
///   body's facing (`1.0` or `-1.0`). `driven`: a player steers the body.
///   `move_id` is the move that asked, or empty when a brain or an item did. `params` are the move's authored params
///   for this effect, each leaf by the path an author reads (`reach`,
///   `half_extents[0]`, `hit_sfx`), a map's fields in the order of their
///   names (`ParamValue::leaves`). An absent optional states no leaf.
/// * **Replay** — the value is derived from this tick's messages; the port
///   keeps nothing between ticks.
pub struct MoveEffectPort;

/// One authored value of a special's params.
#[derive(Clone, Debug, PartialEq)]
pub enum SpecialParam {
    Number(f32),
    Text(String),
    Flag(bool),
}

/// What a move's module reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoveEffect {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub size: [f32; 2],
    pub facing: f32,
    pub driven: bool,
    pub move_id: String,
    pub params: Vec<(String, SpecialParam)>,
}

ambition_extension_sdk::port_record! {
    MoveEffect {
        /// The body's centre.
        position: [f32; 2],
        velocity: [f32; 2],
        /// The body's full width and height.
        size: [f32; 2],
        /// `1.0` or `-1.0`.
        facing: f32,
        /// A player steers the body.
        driven: bool,
        /// The move that asked; empty when no move did.
        move_id: String,
        /// What the move states, with the names that it uses and the first
        /// values of what it leaves out.
        params: Vec<(String, SpecialParam)> as Params,
    }
}

ambition_extension_sdk::script_port!(MoveEffectPort);

/// Authored params: their leaves by path on the wire (`half_extents[0]`), and
/// the author's own shape in a script (`params.half_extents[0]`).
pub struct Params;

impl ambition_extension_sdk::structure::Field<Vec<(String, SpecialParam)>> for Params {
    fn shape() -> ambition_extension_sdk::structure::Shape {
        ambition_extension_sdk::structure::Shape::Map(Box::new(
            <SpecialParam as ambition_extension_sdk::structure::Field<SpecialParam>>::shape(),
        ))
    }
    fn put(v: &Vec<(String, SpecialParam)>, out: &mut Vec<u8>) {
        put_params(out, v);
    }
    fn read(r: &mut WireReader<'_>) -> Result<Vec<(String, SpecialParam)>, WireError> {
        read_params(r)
    }
    fn to_script(v: &Vec<(String, SpecialParam)>) -> ambition_extension_sdk::script::ScriptValue {
        use ambition_extension_sdk::script::ScriptValue as S;
        let mut root = S::Map(Vec::new());
        for (path, value) in v {
            let mut at = &mut root;
            for step in steps(path) {
                at = match step {
                    Step::Name(name) => {
                        if !matches!(at, S::Map(_)) { *at = S::Map(Vec::new()); }
                        let S::Map(fields) = at else { unreachable!("set above") };
                        let index = fields.iter().position(|(key, _)| key == name).unwrap_or_else(|| {
                            fields.push((name.to_owned(), S::Unit));
                            fields.len() - 1
                        });
                        &mut fields[index].1
                    }
                    Step::Index(index) => {
                        if !matches!(at, S::List(_)) { *at = S::List(Vec::new()); }
                        let S::List(items) = at else { unreachable!("set above") };
                        while items.len() <= index { items.push(S::Unit); }
                        &mut items[index]
                    }
                };
            }
            *at = <SpecialParam as ambition_extension_sdk::structure::Field<SpecialParam>>::to_script(value);
        }
        root
    }
    fn from_script(v: &ambition_extension_sdk::script::ScriptValue) -> Result<Vec<(String, SpecialParam)>, String> {
        use ambition_extension_sdk::script::ScriptValue as S;
        fn walk(v: &S, path: String, out: &mut Vec<(String, SpecialParam)>) -> Result<(), String> {
            match v {
                S::Unit => {}
                S::Map(fields) => {
                    for (key, value) in fields {
                        walk(value, if path.is_empty() { key.clone() } else { format!("{path}.{key}") }, out)?;
                    }
                }
                S::List(items) => {
                    for (index, value) in items.iter().enumerate() {
                        walk(value, format!("{path}[{index}]"), out)?;
                    }
                }
                leaf => {
                    let value = <SpecialParam as ambition_extension_sdk::structure::Field<SpecialParam>>::from_script(leaf)
                        .map_err(|e| format!("`{path}`: {e}"))?;
                    out.push((path, value));
                }
            }
            Ok(())
        }
        if !matches!(v, S::Map(_)) {
            return Err(format!("expected a table, got {}", v.kind()));
        }
        let mut out = Vec::new();
        walk(v, String::new(), &mut out)?;
        Ok(out)
    }
}

enum Step<'a> {
    Name(&'a str),
    Index(usize),
}

/// The steps of a leaf's path. A list index above 64 is read as a name, so a
/// path cannot ask for a large list.
fn steps(path: &str) -> Vec<Step<'_>> {
    let mut steps = Vec::new();
    for segment in path.split('.') {
        let mut parts = segment.split('[');
        if let Some(name) = parts.next().filter(|name| !name.is_empty()) {
            steps.push(Step::Name(name));
        }
        for index in parts {
            match index.strip_suffix(']').and_then(|index| index.parse().ok()).filter(|index| *index < 64) {
                Some(index) => steps.push(Step::Index(index)),
                None => steps.push(Step::Name(index)),
            }
        }
    }
    steps
}

/// The first value of a declared parameter, as leaves.
pub fn declared_leaves(name: &str, value: &ambition_extension_sdk::Value) -> Vec<(String, SpecialParam)> {
    use ambition_extension_sdk::Value;
    match value {
        Value::Bool(v) => vec![(name.to_owned(), SpecialParam::Flag(*v))],
        Value::F32(v) => vec![(name.to_owned(), SpecialParam::Number(*v))],
        Value::Text(v) => vec![(name.to_owned(), SpecialParam::Text(v.clone()))],
        Value::Vec2(v) => (0..2).map(|i| (format!("{name}[{i}]"), SpecialParam::Number(v[i]))).collect(),
        _ => Vec::new(),
    }
}

/// The parameter that a leaf's path belongs to.
pub fn param_name(path: &str) -> &str {
    path.split(['.', '[']).next().unwrap_or(path)
}

/// How much of its longest hold a held move had, `0.0` to `1.0`. The host adds it to the params of
/// a move that can be held.
pub const HELD_SHARE: &str = "held_share";

impl MoveEffect {
    /// The number at `path`, or `None` when the move states none there.
    pub fn number(&self, path: &str) -> Option<f32> {
        number_at(&self.params, path)
    }

    /// The number at `path`, or a fault that names the path.
    pub fn need(&self, path: &'static str) -> Result<f32, ambition_extension_sdk::Fault> {
        self.number(path).ok_or(ambition_extension_sdk::Fault::Module(path.into()))
    }

    /// The text at `path`, or `None` when the move states none there.
    pub fn text(&self, path: &str) -> Option<&str> {
        text_at(&self.params, path)
    }

    /// The flag at `path`, or `None` when the move states none there.
    pub fn flag(&self, path: &str) -> Option<bool> {
        flag_at(&self.params, path)
    }
}

/// The number at `path` of authored params, or `None` when they state none
/// there.
pub fn number_at(params: &[(String, SpecialParam)], path: &str) -> Option<f32> {
    params.iter().find_map(|(at, value)| match value {
        SpecialParam::Number(n) if at == path => Some(*n),
        _ => None,
    })
}

/// The text at `path` of authored params, or `None` when they state none
/// there.
pub fn text_at<'a>(params: &'a [(String, SpecialParam)], path: &str) -> Option<&'a str> {
    params.iter().find_map(|(at, value)| match value {
        SpecialParam::Text(text) if at == path => Some(text.as_str()),
        _ => None,
    })
}

/// The flag at `path` of authored params, or `None` when they state none
/// there.
pub fn flag_at(params: &[(String, SpecialParam)], path: &str) -> Option<bool> {
    params.iter().find_map(|(at, value)| match value {
        SpecialParam::Flag(flag) if at == path => Some(*flag),
        _ => None,
    })
}

/// Authored params on the wire: a count, then each path and its tagged value.
/// On the wire a tag (0 number, 1 text, 2 flag) and the value; a script
/// writes the number, text or bool itself.
impl ambition_extension_sdk::structure::Field<SpecialParam> for SpecialParam {
    fn shape() -> ambition_extension_sdk::structure::Shape {
        use ambition_extension_sdk::structure::{CaseShape, Shape};
        Shape::Choice(vec![
            CaseShape { name: "number", payload: Some(Shape::F32), script: "a number" },
            CaseShape { name: "text", payload: Some(Shape::Text), script: "text" },
            CaseShape { name: "flag", payload: Some(Shape::Bool), script: "a bool" },
        ])
    }
    fn put(v: &SpecialParam, out: &mut Vec<u8>) {
        match v {
            SpecialParam::Number(n) => {
                wire::put_u8(out, 0);
                wire::put_f32(out, *n);
            }
            SpecialParam::Text(text) => {
                wire::put_u8(out, 1);
                wire::put_str(out, text);
            }
            SpecialParam::Flag(flag) => {
                wire::put_u8(out, 2);
                wire::put_bool(out, *flag);
            }
        }
    }
    fn read(r: &mut WireReader<'_>) -> Result<SpecialParam, WireError> {
        Ok(match r.u8()? {
            0 => SpecialParam::Number(r.f32()?),
            1 => SpecialParam::Text(r.str()?.to_owned()),
            2 => SpecialParam::Flag(r.bool()?),
            tag => return Err(WireError::BadTag(tag)),
        })
    }
    fn to_script(v: &SpecialParam) -> ambition_extension_sdk::script::ScriptValue {
        use ambition_extension_sdk::script::ScriptValue as S;
        match v {
            SpecialParam::Number(n) => S::Num(*n),
            SpecialParam::Text(t) => S::Text(t.clone()),
            SpecialParam::Flag(f) => S::Bool(*f),
        }
    }
    fn from_script(v: &ambition_extension_sdk::script::ScriptValue) -> Result<SpecialParam, String> {
        use ambition_extension_sdk::script::ScriptValue as S;
        match v {
            S::Num(_) | S::Int(_) => <f32 as ambition_extension_sdk::structure::Field<f32>>::from_script(v).map(SpecialParam::Number),
            S::Text(t) => Ok(SpecialParam::Text(t.clone())),
            S::Bool(b) => Ok(SpecialParam::Flag(*b)),
            other => Err(format!("expected a number, text or a bool, got {}", other.kind())),
        }
    }
}

pub(crate) fn put_params(out: &mut Vec<u8>, params: &[(String, SpecialParam)]) {
    wire::put_u32(out, params.len() as u32);
    for (path, value) in params {
        wire::put_str(out, path);
        match value {
            SpecialParam::Number(n) => {
                wire::put_u8(out, 0);
                wire::put_f32(out, *n);
            }
            SpecialParam::Text(text) => {
                wire::put_u8(out, 1);
                wire::put_str(out, text);
            }
            SpecialParam::Flag(flag) => {
                wire::put_u8(out, 2);
                wire::put_bool(out, *flag);
            }
        }
    }
}

pub(crate) fn read_params(r: &mut WireReader<'_>) -> Result<Vec<(String, SpecialParam)>, WireError> {
    let count = r.read_len()?;
    let mut params = Vec::with_capacity(count);
    for _ in 0..count {
        let path = r.str()?.to_owned();
        let value = match r.u8()? {
            0 => SpecialParam::Number(r.f32()?),
            1 => SpecialParam::Text(r.str()?.to_owned()),
            2 => SpecialParam::Flag(r.bool()?),
            tag => return Err(WireError::BadTag(tag)),
        };
        params.push((path, value));
    }
    Ok(params)
}

impl Port for MoveEffectPort {
    const KEY: PortKey = PortKey::new("ambition.combat.move_effect", 1);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = MoveEffect;

    fn encode(v: &MoveEffect, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<MoveEffect, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

/// The request port marker for a strike that follows its body.
///
/// Port card:
///
/// * **Operation** — put a damage box on the body the invocation ran for,
///   `forward` from its centre (`x` along its facing, `y` toward its feet),
///   which follows the body for `lifetime_s`. It is the body's own strike: the
///   body is not hit, and its side decides whom the strike hurts. `knockback`
///   is a share of the victim's feel-tuned launch. `hit_sound` is the cue a
///   hit plays (`"player.slash"`); without one, the victim's own hurt sound
///   plays. `launch` is where the hit throws, in the same axes as `forward`;
///   without one, it throws away from the body.
/// * **Owner** — `ambition_combat::extension::special`, which spawns it as a
///   move's own volume (`strike::spawn_body_strike`).
/// * **Scope** — the body the invocation ran for.
/// * **Time** — `technique_execution`, this tick: the strike exists before
///   this tick's hit resolution.
/// * **Read model** — world units, in the body's own frame: a body in turned
///   gravity strikes in its turned frame.
pub struct BodyStrikePort;

#[derive(Clone, Debug, PartialEq)]
pub struct BodyStrike {
    pub forward: [f32; 2],
    pub half_extent: [f32; 2],
    pub damage: i32,
    pub knockback: f32,
    pub lifetime_s: f32,
    pub hit_sound: Option<String>,
    pub launch: Option<[f32; 2]>,
}

impl Port for BodyStrikePort {
    const KEY: PortKey = PortKey::new("ambition.combat.body_strike", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = BodyStrike;

    fn encode(v: &BodyStrike, out: &mut Vec<u8>) {
        wire::put_vec2(out, v.forward);
        wire::put_vec2(out, v.half_extent);
        wire::put_i32(out, v.damage);
        wire::put_f32(out, v.knockback);
        wire::put_f32(out, v.lifetime_s);
        wire::put_opt(out, v.hit_sound.as_deref(), wire::put_str);
        wire::put_opt(out, v.launch, wire::put_vec2);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BodyStrike, WireError> {
        Ok(BodyStrike {
            forward: r.vec2()?,
            half_extent: r.vec2()?,
            damage: r.i32()?,
            knockback: r.f32()?,
            lifetime_s: r.f32()?,
            hit_sound: r.opt(|r| r.str().map(str::to_owned))?,
            launch: r.opt(WireReader::vec2)?,
        })
    }
}

/// The request port marker for a sleep over an area around the body.
///
/// Port card:
///
/// * **Operation** — every other body of the invoking body's live room whose
///   box meets the area falls asleep for at least `duration_s`: it cannot
///   act until the time runs out or its own presses buy the time back (the
///   game's mash rule). A body that already sleeps longer keeps its time, so
///   two pulses do not add up to a sleep nobody wakes from. The area is
///   `forward` from the body's centre (`x` along its facing, `y` toward its
///   feet) with the half extents `half_extent`.
/// * **Owner** — `ambition_combat::extension::special`, which writes
///   `BodyCombat::sleep_timer`.
/// * **Scope** — the body the invocation ran for. It never falls asleep.
/// * **Time** — `technique_execution`, this tick: a body caught now cannot
///   act from this tick.
/// * **Read model** — world units, in the body's own frame: a body in turned
///   gravity sings into its turned frame.
pub struct SleepAreaPort;

#[derive(Clone, Debug, PartialEq)]
pub struct SleepArea {
    pub forward: [f32; 2],
    pub half_extent: [f32; 2],
    pub duration_s: f32,
}

impl Port for SleepAreaPort {
    const KEY: PortKey = PortKey::new("ambition.combat.sleep_area", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = SleepArea;

    fn encode(v: &SleepArea, out: &mut Vec<u8>) {
        wire::put_vec2(out, v.forward);
        wire::put_vec2(out, v.half_extent);
        wire::put_f32(out, v.duration_s);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<SleepArea, WireError> {
        Ok(SleepArea { forward: r.vec2()?, half_extent: r.vec2()?, duration_s: r.f32()? })
    }
}

/// The request port marker for a strike that seizes the body it struck.
///
/// Port card:
///
/// * **Operation** — the body `striker` names (a credit:
///   [`crate::Struck::striker`]) grabs the body the invocation ran for, the
///   one its strike struck, and holds it at `hold_offset` (the striker's
///   local frame: +x the way it faces, +y toward its feet), as its grab
///   would. The seize REPLACES the reaction of the hit that caused it: that
///   hit's launch, velocity, stun and recoil lock are dropped; its damage
///   stays. It is judged by every rule a grab is (both bodies on the ground,
///   neither already holding or held, the damage relation, one captor and
///   one captive a tick, a mutual grab is a parry) except the reach: the
///   strike already found the body. The reaction is dropped when the hold is
///   granted, not when the seize is asked: a seize those rules refuse, or one
///   that loses the body to another grab, leaves the hit as it was. A shield that turns the strike aside turns the seize
///   aside with it: a blocked strike lands nothing, so nothing is struck.
///   A credit that names no body is refused.
/// * **Owner** — `ambition_combat::extension::reaction`, through the
///   capture relation (`ambition_combat::capture`).
/// * **Scope** — the body the invocation ran for: in `hit_reaction`, the body
///   a strike struck.
/// * **Time** — `hit_reaction`, after the strike's own reaction; the hold
///   begins this tick, when grabs are acquired.
pub struct SeizeStruckPort;

#[derive(Clone, Debug, PartialEq)]
pub struct SeizeStruck {
    pub striker: u64,
    pub hold_offset: [f32; 2],
}

impl Port for SeizeStruckPort {
    const KEY: PortKey = PortKey::new("ambition.combat.seize_struck", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = SeizeStruck;

    fn encode(v: &SeizeStruck, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<SeizeStruck, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    SeizeStruck {
        /// The credit of the body that struck and now seizes.
        striker: u64,
        /// Where the seized body is held, in the striker's local frame (world units).
        hold_offset: [f32; 2],
    }
}

ambition_extension_sdk::script_port!(SeizeStruckPort);

/// The request port marker for mending a body a strike names.
///
/// Port card:
///
/// * **Operation** — the body `body` names (a credit: [`crate::Struck::striker`]
///   or [`crate::BlastPort`]'s) mends `amount` health: its pool refills, up
///   to its max, and its damage meter falls by as much, to no lower than 0,
///   so in a match its percent falls. It is not a hit and undoes none: stun,
///   launch and invulnerability are left alone. A body out of play is not
///   mended. An amount that is not above 0, or a credit that names no body in
///   the world, is refused.
/// * **Owner** — `ambition_combat::extension::reaction`, through the body's
///   `BodyHealth::heal`.
/// * **Scope** — any body the credit names; the invocation's own scope (in
///   `hit_reaction`, the struck body) does not limit it, because the body a
///   lifesteal mends is the one that struck.
/// * **Time** — `hit_reaction`, in the tick the strike landed.
pub struct MendPort;

#[derive(Clone, Debug, PartialEq)]
pub struct Mend {
    pub body: u64,
    pub amount: i32,
}

impl Port for MendPort {
    const KEY: PortKey = PortKey::new("ambition.combat.mend", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = Mend;

    fn encode(v: &Mend, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Mend, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    Mend {
        /// The credit of the body that mends.
        body: u64,
        /// Health it mends (health points).
        amount: i32,
    }
}

ambition_extension_sdk::script_port!(MendPort);

/// The request port marker for a strike's cost to the body that struck.
///
/// Port card:
///
/// * **Operation** — the body `body` names (a credit: [`crate::Struck::striker`])
///   pays `amount` health as a PRICE, not an injury (`BodyHealth::spend`):
///   its damage meter advances as an injury's would (in a match, its percent
///   rises), its pool falls but never below 1, and the payment kills
///   nobody, is credited to nobody, stuns nothing and ignores
///   invulnerability. A body that can afford less pays what it can. A body
///   out of play does not pay. An amount that is not above 0, or a credit
///   that names no body in the world, is refused.
/// * **Owner** — `ambition_combat::extension::reaction`, through the body's
///   `BodyHealth::spend`.
/// * **Scope** — any body the credit names; in `hit_reaction` the invocation
///   ran for the struck body, and the body that pays is the one that struck.
/// * **Time** — `hit_reaction`, in the tick the strike landed.
pub struct RecoilPort;

#[derive(Clone, Debug, PartialEq)]
pub struct Recoil {
    pub body: u64,
    pub amount: i32,
}

impl Port for RecoilPort {
    const KEY: PortKey = PortKey::new("ambition.combat.recoil", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = Recoil;

    fn encode(v: &Recoil, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Recoil, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    Recoil {
        /// The credit of the body that pays.
        body: u64,
        /// Health it pays (health points).
        amount: i32,
    }
}

ambition_extension_sdk::script_port!(RecoilPort);

/// The request port marker for a refill of one of the body's resources.
///
/// Port card:
///
/// * **Operation** — add `amount` to the resource named `resource` (a
///   resource id, for example `smash.limit`) of the body the invocation ran
///   for, up to the resource's cap. A body that holds no resource of that
///   name gains nothing: the request names what it fills, not whatever pool
///   the body has. An amount that is not finite or is below 0 is refused: a
///   refill only adds.
/// * **Owner** — `ambition_combat::extension::special`, through the body's
///   `ActorResources`.
/// * **Scope** — the body the invocation ran for.
/// * **Time** — `technique_execution`; the level is changed before the
///   phase's end, so a move that reads it next tick sees it.
pub struct RefillResourcePort;

#[derive(Clone, Debug, PartialEq)]
pub struct RefillResource {
    pub resource: String,
    pub amount: f32,
}

impl Port for RefillResourcePort {
    const KEY: PortKey = PortKey::new("ambition.resources.refill", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = RefillResource;

    fn encode(v: &RefillResource, out: &mut Vec<u8>) {
        wire::put_str(out, &v.resource);
        wire::put_f32(out, v.amount);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<RefillResource, WireError> {
        Ok(RefillResource { resource: r.str()?.to_owned(), amount: r.f32()? })
    }
}

/// The request port marker for a change of form: the body wears another look
/// of its own character.
///
/// Port card:
///
/// * **Operation** — the body the invocation ran for wears the catalog row
///   `character` from now on: its kit, its body and its sheet are that row's,
///   resolved under the terms of any match it is seated in. `character` must
///   be a look of the same character as what the body wears now (both rows are
///   the character or name it in `form_of`); any other row is refused with a
///   warning, so a special changes a fighter's form and never makes it
///   somebody else. A body that already wears `character` changes nothing.
///   A `toggle_skin` request names a skin of the current form. A second
///   request for that skin removes it. This does not change the kit or body.
///   When the new look's sheet has a `transform` row, the body plays it as a
///   transform beat, untouchable, as a conversation's `<<transform>>` does.
/// * **Owner** — `ambition_platformer2d_runtime::form_change`, through the
///   combat's wear (`ambition_combat::wear::wear_look`).
/// * **Scope** — the body the invocation ran for.
/// * **Time** — `technique_execution`. The form is written at once; the kit
///   and body are applied on the next tick, and the beat begins then. The
///   form and the beat are rollback state.
pub struct ChangeFormPort;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeForm {
    /// The catalog row the body wears.
    pub character: String,
    /// Toggle this skin. The request must name a skin of the current form.
    pub toggle_skin: bool,
}

impl Port for ChangeFormPort {
    const KEY: PortKey = PortKey::new("ambition.body.change_form", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = ChangeForm;

    fn encode(v: &ChangeForm, out: &mut Vec<u8>) {
        wire::put_str(out, &v.character);
        wire::put_bool(out, v.toggle_skin);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<ChangeForm, WireError> {
        Ok(ChangeForm { character: r.str()?.to_owned(), toggle_skin: r.bool()? })
    }
}

/// The request port marker for a parry window held open.
///
/// Port card:
///
/// * **Operation** — the body the invocation ran for parries any qualifying
///   attack for at least `window_s` from now (its guard's parry window is the
///   longer of the one it has and this one). With `absorbs_projectiles`, it
///   also absorbs a projectile for as long. It does not raise the body's
///   shield: a parry window is not a guard, so it buys no blocking and costs
///   no guard. A window that is not finite or not more than 0 is refused.
/// * **Owner** — `ambition_combat::extension::special`, through the body's
///   `BodyShieldState`.
/// * **Scope** — the body the invocation ran for.
/// * **Time** — `technique_execution`, before the tick's hits resolve, so a
///   window asked for this tick catches this tick's attack. A stance that
///   asks every tick it is live holds the window open, since the window
///   decays.
pub struct ParryWindowPort;

#[derive(Clone, Debug, PartialEq)]
pub struct ParryWindow {
    pub window_s: f32,
    pub absorbs_projectiles: bool,
}

ambition_extension_sdk::port_record! {
    ParryWindow {
        /// The positive duration in simulation seconds.
        window_s: f32,
        absorbs_projectiles: bool = false,
    }
}
impl Port for ParryWindowPort {
    const KEY: PortKey = PortKey::new("ambition.combat.parry_window", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = ParryWindow;
    fn encode(value: &ParryWindow, out: &mut Vec<u8>) { ambition_extension_sdk::structure::put(value, out); }
    fn decode(reader: &mut WireReader<'_>) -> Result<ParryWindow, WireError> { ambition_extension_sdk::structure::read(reader) }
}
ambition_extension_sdk::script_port!(ParryWindowPort);

/// The observation port marker for the stick a fighter's move aimed with.
///
/// Port card:
///
/// * **Operation** — the stick direction the fighter's playing move latched
///   (an aimed special): world space, as the screen shows it, not mirrored
///   by facing. The live stick of an aimed special is neutral, because the
///   move roots the body, so the latched one is the aim.
/// * **Owner** — `ambition_combat::extension::special`.
/// * **Scope** — the fighter.
/// * **Time** — `technique_execution`.
/// * **Absence** — never absent: `stick` is `None` when no playing move
///   latched one.
pub struct AimedStickPort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimedStick {
    pub stick: Option<[f32; 2]>,
}

impl Port for AimedStickPort {
    const KEY: PortKey = PortKey::new("ambition.fighter.aimed_stick", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = AimedStick;

    fn encode(v: &AimedStick, out: &mut Vec<u8>) {
        wire::put_opt(out, v.stick, wire::put_vec2);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<AimedStick, WireError> {
        Ok(AimedStick { stick: r.opt(WireReader::vec2)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A parry window decodes to what was encoded.
    #[test]
    fn a_parry_window_crosses_the_wire_unchanged() {
        let window = ParryWindow { window_s: 0.05, absorbs_projectiles: true };
        let mut bytes = Vec::new();
        ParryWindowPort::encode(&window, &mut bytes);
        assert_eq!(ParryWindowPort::decode(&mut WireReader::new(&bytes)).unwrap(), window);
    }

    /// An aimed stick decodes to what was encoded.
    #[test]
    fn an_aimed_stick_crosses_the_wire_unchanged() {
        for stick in [None, Some([-0.5, 1.0])] {
            let mut bytes = Vec::new();
            AimedStickPort::encode(&AimedStick { stick }, &mut bytes);
            assert_eq!(AimedStickPort::decode(&mut WireReader::new(&bytes)).unwrap(), AimedStick { stick });
        }
    }

    /// A refill decodes to what was encoded.
    #[test]
    fn a_refill_crosses_the_wire_unchanged() {
        let refill = RefillResource { resource: "smash.limit".into(), amount: 12.5 };
        let mut bytes = Vec::new();
        RefillResourcePort::encode(&refill, &mut bytes);
        assert_eq!(RefillResourcePort::decode(&mut WireReader::new(&bytes)).unwrap(), refill);
    }

    /// A sleep area decodes to what was encoded.
    #[test]
    fn a_sleep_area_crosses_the_wire_unchanged() {
        let area = SleepArea { forward: [12.0, -3.0], half_extent: [70.0, 40.0], duration_s: 1.4 };
        let mut bytes = Vec::new();
        SleepAreaPort::encode(&area, &mut bytes);
        assert_eq!(SleepAreaPort::decode(&mut WireReader::new(&bytes)).unwrap(), area);
    }

    /// A special and a strike decode to what was encoded.
    #[test]
    fn a_special_and_a_strike_cross_the_wire_unchanged() {
        let special = MoveEffect {
            position: [10.0, -4.0],
            facing: -1.0,
            params: vec![
                ("damage".to_owned(), SpecialParam::Number(9.0)),
                ("hit_sfx".to_owned(), SpecialParam::Text("player.slash".to_owned())),
                ("armed".to_owned(), SpecialParam::Flag(true)),
                ("half_extents[0]".to_owned(), SpecialParam::Number(12.0)),
                ("half_extents[1]".to_owned(), SpecialParam::Number(5.0)),
                ("cloud.tint".to_owned(), SpecialParam::Text("red".to_owned())),
            ],
            ..Default::default()
        };
        let mut bytes = Vec::new();
        MoveEffectPort::encode(&special, &mut bytes);
        assert_eq!(MoveEffectPort::decode(&mut WireReader::new(&bytes)).unwrap(), special);
        assert_eq!(special.number("damage"), Some(9.0));
        assert_eq!(special.text("hit_sfx"), Some("player.slash"));
        assert_eq!(special.number("hit_sfx"), None, "a text is not a number");

        // A script reads the author's own shape, and what it writes back is
        // the same leaves.
        use ambition_extension_sdk::structure::Field;
        let scripted = Params::to_script(&special.params);
        assert_eq!(scripted.point("half_extents"), Ok([12.0, 5.0]));
        assert_eq!(scripted.field("cloud").unwrap().text("tint"), Ok("red"));
        assert_eq!(Params::from_script(&scripted).unwrap(), special.params);

        for hit_sound in [Some("player.slash".to_owned()), None] {
            let strike = BodyStrike {
                forward: [30.0, 0.0],
                half_extent: [18.0, 12.0],
                damage: 9,
                knockback: 1.2,
                lifetime_s: 0.15,
                launch: hit_sound.is_some().then_some([-1.0, -0.4]),
                hit_sound,
            };
            let mut bytes = Vec::new();
            BodyStrikePort::encode(&strike, &mut bytes);
            assert_eq!(BodyStrikePort::decode(&mut WireReader::new(&bytes)).unwrap(), strike);
        }
    }
}

/// The occurrence of the move that currently owns the body.
pub struct PlayingMovePort;

impl Port for PlayingMovePort {
    const KEY: PortKey = PortKey::new("ambition.fighter.playing_move", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = Option<u32>;

    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        wire::put_opt(out, *value, wire::put_u32);
    }

    fn decode(reader: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        reader.opt(WireReader::u32)
    }
}
