//! Entity-contract + moveset vocabulary — the gameplay-truth schema.
//!
//! Two rules carry the design:
//!
//! - One clock per move: the owner's proper time. Every duration in a
//!   [`MoveSpec`] is seconds of the *owning actor's* clock — its entity dt
//!   (sim dt × whatever dilation that actor experiences: bullet-time, a time
//!   bubble, a relativistic zone). The bound clip's playback is slaved to the
//!   move's normalized phase, so a dilated actor's picture and hit windows
//!   slow together and can never desync. Dilation is a property of the
//!   actor's clock, never of this data — the schema stays
//!   frame-of-reference-free.
//! - Entity-local logical space. Move volumes are authored in the
//!   entity's local coordinates (+x = facing, y = up, origin = body center),
//!   never atlas pixels. Quality tiers rescale render textures; they cannot
//!   touch this data.
//!
//! The engine owns the *primitives* here (window, volume, event, gate,
//! cancel edge); content composes them into moves. A move is data — giving
//! the goblin the player's slash is a re-binding, not a Rust change.
//!
//! Authored as RON (this is Rust/hand-authored data; only Python-authored
//! interchange uses JSON). Headless by construction: no Bevy, no assets —
//! a simulation can parse, validate, and play a move without loading a PNG.

/// The primitives a character's move table is written with.
///
/// This module does not link Bevy: authoring a move is a pure value
/// computation.
pub mod authoring;
/// The hazard-travel family: see the module doc for why it is its own file.
pub mod hazard;

/// The move family's artifact section: its kind, its own version, and the codec
/// that turns a move table into a payload the content envelope can carry.
pub mod launch;
/// The main game's Mana: identity, pool and rate. See the module doc.
pub mod mana;
pub mod move_section;

// Re-exported at the crate root because many call sites in other crates use
// the crate-root names.
pub(crate) use hazard::hazard_of;
pub use hazard::{MoveHazard, ShotLaunch, ThreatTravel, RANGED_ACTION_REACH};

/// The platform-fighter authoring vocabulary: captures, repertoires, counters,
/// tethers, portals and the other technique families, as pure value
/// constructors.
///
/// None of these modules link Bevy. Every shipped moveset calls
/// [`smash_repertoire`] and [`smash_capture`], so an offline builder can author
/// a real move without an engine. Runtime hold state lives in
/// `ambition_characters::smash_hold_state`.
pub mod smash_bolt;
pub mod smash_bomb;
pub mod smash_capture;
pub mod smash_counter;
pub mod smash_lifesteal;
pub mod smash_seeker;
pub mod smash_flyline;
pub mod smash_hit_grab;
pub mod smash_homing;
pub mod smash_form;
pub mod smash_limit;
pub mod smash_mark;
pub mod smash_recoil;
pub mod smash_mine;
pub mod portal_cut;
pub mod smash_portal;
pub mod smash_repertoire;
pub mod smash_ride;
pub mod smash_riposte;
pub mod smash_sleep;
pub mod smash_spring;
pub mod smash_teleport;
pub mod smash_tether;
pub mod smash_time_dilation;
pub mod smash_trapdoor;
pub mod smash_vitality;
pub mod detonate;


use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

pub mod action_scheme;
pub mod brain_profile_ref;
pub mod placements;
pub mod prop_appearance;

pub use brain_profile_ref::{BrainProfileId, BrainProfileRef};

/// The reward/effect represented by a pickup, a chest, or a defeated boss.
///
/// A leaf noun type: `i32` and `String`, no behavior, no Bevy.
/// `ambition_interaction` re-exports it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PickupKind {
    Health { amount: i32 },
    Currency { amount: i32 },
    #[serde(alias = "Ability")]
    Item {
        #[serde(alias = "ability_id")]
        item_id: String,
    },
    StoryFlag { flag: String },
    Custom(String),
}

// ---------------------------------------------------------------------------
// Ability vocabulary: the one effect reference + its opaque params.
// ---------------------------------------------------------------------------

/// Opaque, structured parameters for a technique or prefab. The authored RON is byte-identical
/// to a `Reflect`-typed form, so if a visual move editor ever lands, swapping hydration to the
/// type registry is a mechanical migration — the data survives.
///
/// `Default` is the empty table `{}` (not `Unit`): a paramless `EffectRef`
/// hydrates cleanly into a technique's all-defaults `#[derive(Deserialize)]`
/// param struct.
///
/// A params struct must not contain an enum, and the failure is silent. A
/// Rust enum (also a unit-variant enum) does not survive the `ron::Value`
/// round trip: `from_typed` succeeds, but `hydrate` returns
/// `InvalidValueForType`. A consumer that treats a hydrate failure as "no
/// params" then stops working with only a `warn!`. Use a `bool`, a number, or
/// a string. For a closed set, use a string and validate it in the params
/// type's own `problems()`.
///
/// Write a round-trip probe for each new params type (see
/// `smash_counter::round_trip_probe`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamValue(pub ron::Value);

/// One authored value of a technique's params, as [`ParamValue::leaves`]
/// gives it.
#[derive(Debug, Clone, PartialEq)]
pub enum ParamLeaf {
    Number(f64),
    Text(String),
    Flag(bool),
}

impl Default for ParamValue {
    fn default() -> Self {
        ParamValue(ron::Value::Map(ron::Map::new()))
    }
}

impl ParamValue {
    /// Every authored float field that is not finite, by the path an author reads.
    ///
    /// `NaN`, `inf` and `-inf` are valid RON and hydrate cleanly, so
    /// `check_hydrates::<T>` admits them. A non-finite value in gameplay state
    /// stays there: for example, `ResourceMeter::refill` clamps, and `f32::clamp`
    /// returns `NaN` for a `NaN` input. `body.mana` is rollback-canonical, so the
    /// bad value is also snapshotted and restored.
    ///
    /// The check walks the `ron::Value`, not a typed struct, so it covers every
    /// technique without a list of keys. Integers always map to a finite `f64`, so
    /// they never fail.
    pub fn nonfinite_fields(&self) -> Vec<String> {
        fn walk(value: &ron::Value, path: &str, out: &mut Vec<String>) {
            match value {
                ron::Value::Number(number) => {
                    if !number.into_f64().is_finite() {
                        out.push(if path.is_empty() {
                            "<the value itself>".to_string()
                        } else {
                            path.to_string()
                        });
                    }
                }
                ron::Value::Map(map) => {
                    for (key, child) in map.iter() {
                        let name = match key {
                            ron::Value::String(name) => name.clone(),
                            other => format!("{other:?}"),
                        };
                        let next = if path.is_empty() {
                            name
                        } else {
                            format!("{path}.{name}")
                        };
                        walk(child, &next, out);
                    }
                }
                ron::Value::Seq(items) => {
                    for (index, child) in items.iter().enumerate() {
                        walk(child, &format!("{path}[{index}]"), out);
                    }
                }
                // Walk through an `Option`: `Some(NaN)` is as bad as a bare `NaN`.
                ron::Value::Option(Some(inner)) => walk(inner, path, out),
                ron::Value::Bool(_)
                | ron::Value::Char(_)
                | ron::Value::Option(None)
                | ron::Value::String(_)
                | ron::Value::Bytes(_)
                | ron::Value::Unit => {}
            }
        }
        let mut out = Vec::new();
        walk(&self.0, "", &mut out);
        out
    }

    /// Each authored leaf by the path an author reads (`reach`,
    /// `half_extents[0]`, `hit_sfx`). A map's fields come in the order of
    /// their names (`ron::Map` sorts them), so the order is the same on each
    /// run and does not follow the authored order.
    /// A module that a technique runs in reads its params by these paths: it
    /// has no RON parser. `Some(x)` is the leaf `x`; `None`, `()` and bytes
    /// state no leaf, so a module reads an absent optional as absent.
    pub fn leaves(&self) -> Vec<(String, ParamLeaf)> {
        fn walk(value: &ron::Value, path: &str, out: &mut Vec<(String, ParamLeaf)>) {
            match value {
                ron::Value::Number(number) => out.push((path.to_string(), ParamLeaf::Number(number.into_f64()))),
                ron::Value::String(text) => out.push((path.to_string(), ParamLeaf::Text(text.clone()))),
                ron::Value::Char(c) => out.push((path.to_string(), ParamLeaf::Text(c.to_string()))),
                ron::Value::Bool(flag) => out.push((path.to_string(), ParamLeaf::Flag(*flag))),
                ron::Value::Map(map) => {
                    for (key, child) in map.iter() {
                        let name = match key {
                            ron::Value::String(name) => name.clone(),
                            other => format!("{other:?}"),
                        };
                        let next = if path.is_empty() { name } else { format!("{path}.{name}") };
                        walk(child, &next, out);
                    }
                }
                ron::Value::Seq(items) => {
                    for (index, child) in items.iter().enumerate() {
                        walk(child, &format!("{path}[{index}]"), out);
                    }
                }
                ron::Value::Option(Some(inner)) => walk(inner, path, out),
                ron::Value::Option(None) | ron::Value::Bytes(_) | ron::Value::Unit => {}
            }
        }
        let mut out = Vec::new();
        walk(&self.0, "", &mut out);
        out
    }

    /// The params at `path`, in the path syntax of [`leaves`](Self::leaves)
    /// (`response_params`, `a.b`, `response_params[0]`), or `None` when the
    /// params state nothing there. A technique that answers with another
    /// technique hands on a part of its own params by this path, so the part
    /// keeps its shape (an optional stays optional), which a rebuild from
    /// leaves would not.
    ///
    /// The index matters for a `ParamValue` inside a params struct: RON
    /// writes the newtype as a one-element sequence, so a module sees its
    /// leaves under `response_params[0]` and names that.
    pub fn at(&self, path: &str) -> Option<ParamValue> {
        // `Some(x)` is `x`, as in `leaves`.
        fn present(mut value: &ron::Value) -> &ron::Value {
            while let ron::Value::Option(Some(inner)) = value {
                value = inner;
            }
            value
        }
        let mut value = &self.0;
        for segment in path.split('.') {
            let (key, indices) = match segment.split_once('[') {
                Some((key, indices)) => (key, Some(indices)),
                None => (segment, None),
            };
            if !key.is_empty() {
                let ron::Value::Map(map) = present(value) else {
                    return None;
                };
                value = map.get(&ron::Value::String(key.to_owned()))?;
            } else if indices.is_none() {
                return None;
            }
            for index in indices.into_iter().flat_map(|indices| indices.split('[')) {
                let index: usize = index.strip_suffix(']')?.parse().ok()?;
                let ron::Value::Seq(items) = present(value) else {
                    return None;
                };
                value = items.get(index)?;
            }
        }
        Some(ParamValue(value.clone()))
    }

    /// Parse authored RON param text (`"(rise: 320.0)"`) into a value.
    pub fn parse(ron_text: &str) -> Result<Self, ron::error::SpannedError> {
        Ok(ParamValue(ron::from_str(ron_text)?))
    }

    /// Build params from a technique's own typed struct. This is the inverse
    /// of [`hydrate`](Self::hydrate).
    pub fn from_typed<T: Serialize>(value: &T) -> Result<Self, ron::Error> {
        let text = ron::ser::to_string(value)?;
        ron::from_str(&text)
            .map(ParamValue)
            .map_err(|spanned| spanned.code)
    }

    /// Hydrate these params into a technique/prefab's own `Deserialize` type.
    /// The consumer declares the concrete type; this crate never names it. A
    /// missing required field or a type mismatch fails here (the install-time
    /// param-schema check). `ron::Value` cannot deserialize enums; use string
    /// tags.
    pub fn hydrate<T: serde::de::DeserializeOwned>(&self) -> Result<T, ron::Error> {
        self.0.clone().into_rust()
    }
    /// Did the author write no parameters at all?
    ///
    /// An empty map and a non-map both count as empty: neither supplies a
    /// field. The refusal names the technique, so the author knows which key
    /// dropped the value.
    pub fn is_empty(&self) -> bool {
        match &self.0 {
            ron::Value::Map(map) => map.is_empty(),
            ron::Value::Unit => true,
            _ => false,
        }
    }
}

/// Content-defined technique/effect reference with opaque parameters. Timed
/// events, sustained windows, and on-hit payloads share this vocabulary; the
/// content-owned technique recognizes the key and hydrates its own params.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectRef {
    pub key: String,
    #[serde(default)]
    pub params: ParamValue,
}

impl EffectRef {
    /// A keyed effect with empty params — the common paramless case.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            params: ParamValue::default(),
        }
    }
}

/// A param-schema check for one technique/prefab key: does an authored
/// [`ParamValue`] satisfy the technique's contract?
pub type ParamCheck = fn(&ParamValue) -> Result<(), String>;

/// A check that authored params hydrate into the technique's own `T`.
/// Register it as `registry.register("glider", check_hydrates::<GliderParams>)`.
/// A missing field or a type mismatch then fails at startup, not mid-fight.
pub fn check_hydrates<T: serde::de::DeserializeOwned>(params: &ParamValue) -> Result<(), String> {
    params.hydrate::<T>().map(|_| ()).map_err(|e| e.to_string())
}

/// Install-time param-schema validation registry. A content-owned
/// technique/prefab may register a [`ParamCheck`] under its effect key. The
/// content-validation pass runs every authored [`EffectRef`] through
/// [`validate`](Self::validate), so a param typo fails at startup. An
/// unregistered key always passes.
#[derive(Default)]
pub struct ParamSchemaRegistry {
    checks: BTreeMap<String, ParamCheck>,
}

impl ParamSchemaRegistry {
    /// Register a technique's param check. The last registration for a key
    /// wins; content install is the only caller.
    ///
    /// Replacement is deliberate. `ambition_registry_core::classify` cannot be
    /// used: it compares entries with `PartialEq`, and a [`ParamCheck`] is a
    /// function pointer, which must not be part of a registration's identity.
    /// So no idempotent or conflict case can be detected.
    ///
    /// If a second caller appears, an override silently replaces a validator,
    /// and a param typo the first check caught then passes at startup.
    pub fn register(&mut self, key: impl Into<String>, check: ParamCheck) {
        self.checks.insert(key.into(), check);
    }

    /// True once at least one technique has registered a check.
    pub fn is_empty(&self) -> bool {
        self.checks.is_empty()
    }

    /// Validate one authored effect ref. Unknown keys pass (see the type doc).
    pub fn validate(&self, effect: &EffectRef) -> Result<(), String> {
        match self.checks.get(&effect.key) {
            Some(check) => {
                check(&effect.params).map_err(|e| format!("effect '{}': {e}", effect.key))
            }
            None => Ok(()),
        }
    }

    /// Validate a batch of authored refs; collect every failure (the content
    /// pass reports all typos at once rather than failing on the first).
    pub fn validate_all<'a, I>(&self, refs: I) -> Vec<String>
    where
        I: IntoIterator<Item = &'a EffectRef>,
    {
        refs.into_iter()
            .filter_map(|effect| self.validate(effect).err())
            .collect()
    }
}

/// Where in a move an authored [`EffectRef`] was found.
///
/// It records the path, not only the key, so an author knows which volume or
/// node names the refused technique.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectSite {
    /// `windows[w].volumes[v].on_hit`
    VolumeOnHit { window: usize, volume: usize },
    /// `windows[w].sustain_effect`
    WindowSustain { window: usize },
    /// `events[e].kind = Effect(..)`
    Event { event: usize },
    /// `flow.nodes[n] = Emit { effect, .. }`
    FlowEmit { node: usize },
    /// `beats.beats[b].on_time`
    Beat { beat: usize },
}

impl std::fmt::Display for EffectSite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EffectSite::VolumeOnHit { window, volume } => {
                write!(f, "windows[{window}].volumes[{volume}].on_hit")
            }
            EffectSite::WindowSustain { window } => write!(f, "windows[{window}].sustain_effect"),
            EffectSite::Event { event } => write!(f, "events[{event}].kind"),
            EffectSite::FlowEmit { node } => write!(f, "flow.nodes[{node}]"),
            EffectSite::Beat { beat } => write!(f, "beats.beats[{beat}].on_time"),
        }
    }
}

/// The message road a technique's handler listens on.
///
/// Admission must use the [`EffectSite`] that `MoveSpec::effect_refs` reports.
/// Example: `pogo_bounce` is consumed only from `OnHitEffectMessage`. Authored
/// at a timeline event, a sustain slot or a flow `Emit`, it goes through
/// `MoveEventKind::Effect` into `ActorActionMessage::Special`, which the pogo
/// handler never reads. The move then plays and the technique does nothing.
///
/// The four sites collapse into two deliveries. A handler chooses its delivery
/// when it picks a `MessageReader`, so a declaration of the road stays true
/// when a new site is added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TechniqueDelivery {
    /// Answered from `OnHitEffectMessage` — authored at a volume's `on_hit`.
    OnHit,
    /// Answered from `ActorActionMessage::Special` — authored at a timeline
    /// event, a window's sustain slot, or a flow `Emit` node.
    Action,
    /// Answered on both roads. Rare, and a claim: a handler that reads only one
    /// reader may not declare this.
    Either,
}

impl TechniqueDelivery {
    /// Does an effect authored at `site` reach a handler on this road?
    pub fn reaches(self, site: &EffectSite) -> bool {
        let authored = match site {
            EffectSite::VolumeOnHit { .. } => Self::OnHit,
            EffectSite::WindowSustain { .. }
            | EffectSite::Event { .. }
            | EffectSite::FlowEmit { .. }
            | EffectSite::Beat { .. } => Self::Action,
        };
        matches!(self, Self::Either) || self == authored
    }

    /// How an author would name this road in a diagnostic.
    pub fn describe(self) -> &'static str {
        match self {
            Self::OnHit => "a volume's `on_hit`",
            Self::Action => "a timeline event, a window's sustain slot, or a flow `Emit`",
            Self::Either => "any authored effect site",
        }
    }
}

/// What other authored definitions a technique's params name.
///
/// "Names nothing" is a contract, the same as `Paramless`. Some technique
/// params carry the id of another authored definition (for example
/// `SummonRideParams::character_id` and the `item_id`s). Preparation checks
/// them, so an unknown id fails at preparation and not at fire time (where
/// `preflight_planned_bodies` only logs an error).
///
/// The declaration carries the extractor, so preparation never matches on a
/// technique name. Every variant here is checked.
#[derive(Clone, Copy)]
pub enum NestedReferences {
    /// Names no other authored definition.
    None,
    /// The character ids this effect's params name.
    Characters(fn(&EffectRef) -> Vec<String>),
    /// The held-item ids this effect's params name.
    /// The held-item ids this effect's params name. They are checked against
    /// `held_item_by_id` in `ambition_characters::brain::action_set`.
    HeldItems(fn(&EffectRef) -> Vec<String>),
    /// The effects this effect's params carry for another technique to answer
    /// (a counter's response). Each is admitted as an effect of its own: its
    /// key must be offered and its params must pass that offer's check.
    Effects(fn(&EffectRef) -> Vec<EffectRef>),
}

impl std::fmt::Debug for NestedReferences {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Characters(_) => f.write_str("Characters(..)"),
            Self::HeldItems(_) => f.write_str("HeldItems(..)"),
            Self::Effects(_) => f.write_str("Effects(..)"),
        }
    }
}

impl PartialEq for NestedReferences {
    fn eq(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::None, Self::None)
                | (Self::Characters(_), Self::Characters(_))
                | (Self::HeldItems(_), Self::HeldItems(_))
                | (Self::Effects(_), Self::Effects(_))
        )
    }
}

impl Eq for NestedReferences {}

impl NestedReferences {
    /// The character ids this effect names, or empty when it names none.
    pub fn characters(&self, effect: &EffectRef) -> Vec<String> {
        match self {
            Self::Characters(extract) => extract(effect),
            _ => Vec::new(),
        }
    }

    /// The held-item ids this effect names, or empty when it names none.
    pub fn held_items(&self, effect: &EffectRef) -> Vec<String> {
        match self {
            Self::HeldItems(extract) => extract(effect),
            _ => Vec::new(),
        }
    }

    /// The effects this effect carries for another technique, or empty when
    /// it carries none.
    pub fn effects(&self, effect: &EffectRef) -> Vec<EffectRef> {
        match self {
            Self::Effects(extract) => extract(effect),
            _ => Vec::new(),
        }
    }
}

/// What one capability declares when it installs a technique handler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TechniqueOffer {
    /// Who claims this key — a module path, for the conflict diagnostic.
    pub owner: &'static str,
    /// Whether the key takes authored parameters at all.
    /// Whether the key takes authored parameters at all.
    ///
    /// `Paramless` is a contract, not an absent schema. A technique that takes
    /// nothing must refuse a non-empty map, because silently dropping authored
    /// params hides an author error.
    pub params: TechniqueParams,
    /// What other authored definitions this key's params name. See
    /// [`NestedReferences`]: `None` is a claim, not an omission.
    pub references: NestedReferences,
    /// Which road this technique's handler listens on. See
    /// [`TechniqueDelivery`]: an effect authored at a site this road does not
    /// carry reaches nothing.
    pub delivery: TechniqueDelivery,
}

/// How a technique treats authored parameters.
#[derive(Clone, Copy)]
pub enum TechniqueParams {
    /// Takes none. A non-empty authored map is an error.
    None,
    /// Takes parameters, checked by this function.
    Checked(ParamCheck),
}

impl std::fmt::Debug for TechniqueParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TechniqueParams::None => f.write_str("None"),
            TechniqueParams::Checked(_) => f.write_str("Checked(..)"),
        }
    }
}

impl PartialEq for TechniqueParams {
    /// Two checked declarations are never equal. A [`ParamCheck`] is a
    /// function pointer, and a registration's identity must not contain
    /// process-local values (addresses, `TypeId`s, allocation order): two builds
    /// of the same content must fingerprint equal. So
    /// [`TechniqueSupport::declare`] reports a conflict by key and owner, not by
    /// comparing checks.
    fn eq(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (TechniqueParams::None, TechniqueParams::None)
        )
    }
}

impl Eq for TechniqueParams {}

/// Why an authored [`EffectRef`] is not admissible.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TechniqueRefusal {
    // There is no `Disabled` variant ("declared by a capability this
    // composition did not install"). `TechniqueSupport` stores only installed
    // offers, so nothing could construct it. Telling a typo from a key that
    // another composition installs needs a workspace-wide registry of declared
    // keys, which does not exist yet. Add the variant only with that source.
    /// No installed capability declares this key (for example a typo such as
    /// `smash.teleprot`). This is a data error, known at install time.
    Unknown { key: String },
    /// The technique takes no parameters and the author wrote some.
    UnexpectedParams { key: String, owner: &'static str },
    /// The technique's own check refused these parameters.
    BadParams {
        key: String,
        owner: &'static str,
        detail: String,
    },
    /// The key is installed, but authored somewhere its handler never reads.
    /// The key is installed, but authored at a site its handler never reads.
    /// Example: `pogo_bounce` authored at a timeline event becomes an
    /// `ActorActionMessage::Special`, which the pogo handler never consumes.
    WrongSite {
        key: String,
        owner: &'static str,
        site: String,
        accepts: &'static str,
    },
}

impl std::fmt::Display for TechniqueRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TechniqueRefusal::WrongSite {
                key,
                owner,
                site,
                accepts,
            } => write!(
                f,
                "effect '{key}' is authored at {site}, which its handler ({owner}) \
                 never reads — it answers {accepts}. The move plays and the \
                 technique does nothing"
            ),
            TechniqueRefusal::Unknown { key } => write!(
                f,
                "effect '{key}' names a technique nothing installed declares — a \
                 misspelled key reaches the runtime, matches no handler, and the \
                 move plays and does nothing"
            ),
            TechniqueRefusal::UnexpectedParams { key, owner } => write!(
                f,
                "effect '{key}' ('{owner}') takes no parameters, but parameters \
                 were authored for it — they would be silently dropped"
            ),
            TechniqueRefusal::BadParams { key, owner, detail } => {
                write!(f, "effect '{key}' ('{owner}'): {detail}")
            }
        }
    }
}

/// Two capabilities claiming one technique key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TechniqueConflict {
    pub key: String,
    pub held_by: &'static str,
    pub claimed_by: &'static str,
}

impl std::fmt::Display for TechniqueConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "technique '{}' is declared by '{}' and again by '{}'; one key, one \
             owner — the second declaration would silently replace the first's \
             parameter contract",
            self.key, self.held_by, self.claimed_by
        )
    }
}

/// Which techniques this composition actually installed, and what each one's
/// parameters must look like.
///
/// It replaces [`ParamSchemaRegistry`], which admitted unknown keys and
/// silently overwrote duplicates.
///
/// The capability that installs the handler makes the declaration. A key here
/// means a capability installs the thing that answers it. An absent key means
/// nothing answers it.
#[derive(Default, Clone)]
pub struct TechniqueSupport {
    offers: BTreeMap<String, TechniqueOffer>,
}

impl TechniqueSupport {
    /// Declare that this capability installs the handler for `key`.
    ///
    /// Refuses a second claim on one key instead of replacing it.
    pub fn declare(
        &mut self,
        key: impl Into<String>,
        offer: TechniqueOffer,
    ) -> Result<(), TechniqueConflict> {
        let key = key.into();
        if let Some(held) = self.offers.get(&key) {
            return Err(TechniqueConflict {
                key,
                held_by: held.owner,
                claimed_by: offer.owner,
            });
        }
        self.offers.insert(key, offer);
        Ok(())
    }

    /// Every declared key, in a deterministic order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.offers.keys().map(String::as_str)
    }

    /// What declares this key, if anything does.
    pub fn offer(&self, key: &str) -> Option<&TechniqueOffer> {
        self.offers.get(key)
    }

    /// Is this authored reference admissible against what is installed?
    pub fn admit(&self, effect: &EffectRef) -> Result<(), TechniqueRefusal> {
        self.admit_at(None, effect)
    }

    /// The same, told where the effect was authored.
    ///
    /// Pass the site from `MoveSpec::effect_refs`. Without it, an effect
    /// authored at a site its handler never reads passes (see
    /// [`TechniqueDelivery`]).
    ///
    /// `None` means "site unknown", for a caller that validates a bare
    /// `EffectRef`. Delivery is then not checked.
    pub fn admit_at(
        &self,
        site: Option<&EffectSite>,
        effect: &EffectRef,
    ) -> Result<(), TechniqueRefusal> {
        let Some(offer) = self.offers.get(&effect.key) else {
            return Err(TechniqueRefusal::Unknown {
                key: effect.key.clone(),
            });
        };
        if let Some(site) = site {
            if !offer.delivery.reaches(site) {
                return Err(TechniqueRefusal::WrongSite {
                    key: effect.key.clone(),
                    owner: offer.owner,
                    site: site.to_string(),
                    accepts: offer.delivery.describe(),
                });
            }
        }
        // Check finiteness before the declaration's own predicate. No authored
        // field may hold a non-finite float, so each declaration must not have
        // to remember this. Most declarations use only `check_hydrates::<T>`,
        // and serde builds `NaN` without error.
        let nonfinite = effect.params.nonfinite_fields();
        if !nonfinite.is_empty() {
            return Err(TechniqueRefusal::BadParams {
                key: effect.key.clone(),
                owner: offer.owner,
                detail: format!(
                    "not a finite number: {}. NaN and infinity are valid RON and \
                     hydrate cleanly, so nothing downstream refuses them — and a \
                     non-finite value reaching gameplay state poisons it \
                     permanently rather than misbehaving once",
                    nonfinite.join(", ")
                ),
            });
        }
        match offer.params {
            TechniqueParams::None => {
                if effect.params.is_empty() {
                    Ok(())
                } else {
                    Err(TechniqueRefusal::UnexpectedParams {
                        key: effect.key.clone(),
                        owner: offer.owner,
                    })
                }
            }
            TechniqueParams::Checked(check) => {
                check(&effect.params).map_err(|detail| TechniqueRefusal::BadParams {
                    key: effect.key.clone(),
                    owner: offer.owner,
                    detail,
                })
            }
        }
    }

    /// Every refusal across a batch, so an author sees all of them at once.
    pub fn admit_all<'a, I>(&self, refs: I) -> Vec<TechniqueRefusal>
    where
        I: IntoIterator<Item = &'a EffectRef>,
    {
        refs.into_iter()
            .filter_map(|effect| self.admit(effect).err())
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Moves: the Smash-model timeline.
// ---------------------------------------------------------------------------

/// What a span of a move's timeline means, gameplay-wise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum WindowTag {
    /// Windup — no hits yet; the tell.
    Startup,
    /// The window's volumes are live hitboxes.
    Active,
    /// Follow-through — vulnerable, no hits.
    Recovery,
    /// The owner cannot be hit.
    Invuln,
    /// Return a projectile that touches this region in the move's facing frame.
    ReflectProjectiles {
        shape: VolumeShape,
        speed_scale: f32,
    },
    /// The owner takes hits without hitstun. Super armor: every hit.
    Armor,
    /// Threshold armor: the owner takes hits that deal less than `damage`
    /// without hitstun. A hit at or above `damage` breaks through.
    ///
    /// This is a separate tag, not a field on [`Self::Armor`], so shipped
    /// super-armor moves do not get a threshold they did not choose.
    ///
    /// The comparison is `>=`: to absorb 9 and break on 10, author
    /// `damage: 10`. Each hit is judged alone; small hits do not add up.
    ArmorUnder {
        /// The damage at which a hit breaks through.
        damage: i32,
    },
    /// The move may be canceled into the named moves. `into` entries share
    /// one namespace: literal move ids (`"jab2"`), verbs (`"special"`,
    /// `"attack"`), and classes (`"any_attack"`, `"jump"`, `"dash"`). The
    /// timeline is the cancel table.
    Cancelable {
        into: Vec<String>,
        /// When the escape is legal. The default is `Always`, so older RON
        /// rows parse unchanged.
        #[serde(default)]
        condition: CancelCondition,
        /// Which follow-up takes the successor this window names (the first
        /// move id in `into`). `None`, the default: an undirected follow-up
        /// (a neutral press, the button still held, or the playing move
        /// pressed again), which is a jab chain. `Some(dir)`: a press aimed
        /// `dir`, which takes it instead of the tilt that press would have
        /// played, so a string branches by the stick (a level, a rising and
        /// a low second step). A held basic forward attack can take the
        /// `Some(Forward)` branch. A directed press with no window of its own
        /// plays its tilt as before. `Some(Neutral)` names nothing: the
        /// neutral press is the undirected follow-up.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        press: Option<AttackDir>,
    },
    /// The picture of the move is over. From the start of this window the
    /// body is drawn by what it does (it stands, it walks, it falls), and the
    /// move's row is slaved to the time before it.
    ///
    /// The move still plays: this is the time in which a follow-up can still
    /// come. A swing whose next part is a second swing has a `Cancelable`
    /// window over the same span, and a player who presses again at an easy
    /// pace gets the second swing; after the move ends, a press is the first
    /// swing again. Without this tag that wait is a part of the swing's
    /// picture: the row is stretched over it.
    Settled,
    /// In this window the move's row is the picture of the body ABOVE THE
    /// HIPS. The legs are drawn by what the body does: it walks, it runs, it
    /// jumps, it falls. A body that stands is drawn by the row whole.
    ///
    /// For a move that roots no one (a swing a body walks through): without
    /// this the row's standing legs slide along the floor. A presentation
    /// that draws a body from parts splices the two; one that draws whole
    /// frames draws the row, as before.
    UpperBody,
}

/// The cancel-target class namespace: names an authored `into` entry may use
/// besides a literal move id.
///
/// Derived from [`cancel_names_for`], not restated, so the validator and the
/// runtime accept the same names. Capture inputs and locomotion escapes are added here
/// because `trigger_moveset_moves` passes them directly and not through
/// `cancel_names_for`.
pub fn cancel_class_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = [
        ATTACK_VERB,
        SMASH_VERB,
        SPECIAL_VERB,
        RANGED_VERB,
        GRAB_VERB,
        TAUNT_VERB,
    ]
    .iter()
    .flat_map(|verb| cancel_names_for(verb, false).iter().copied())
    .chain(cancel_names_for(ATTACK_VERB, true).iter().copied())
    // The locomotion escapes are not verbs. The trigger road passes them
    // directly to `cancel_permits(.., &[name])`.
    .chain(["jump", "dash"])
    // A hold accepts each capture verb by its full name.
    .chain([
        CAPTURE_PUMMEL_VERB,
        CAPTURE_THROW_FORWARD_VERB,
        CAPTURE_THROW_BACK_VERB,
        CAPTURE_THROW_UP_VERB,
        CAPTURE_THROW_DOWN_VERB,
    ])
    .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// What one use of a move has done to a body so far.
///
/// Three facts, because a strike has three outcomes. Overlap alone (what the
/// hitbox sweep publishes) cannot tell a blocked hit from a connect.
///
/// `overlapped` without either of the others is a hit still being resolved:
/// the actor road decides on the overlap frame, the player road on the next.
/// A consumer that wants a decision must read `connected` or `blocked`, not
/// the absence of one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MoveContact {
    /// The move's volume overlapped a hurtbox. The staling fact — a move that
    /// hits a shield has been used.
    pub overlapped: bool,
    /// The overlap resolved to a connect: damage or knockback reached a body.
    pub connected: bool,
    /// The overlap resolved to a block: a guard consumed it.
    pub blocked: bool,
}

/// When a [`WindowTag::Cancelable`] escape is legal.
///
/// The overlap marker stales the move on overlap (a move that hits a shield
/// has been used). The resolved facts (connect, block) arrive on their own
/// channels, so nothing is written and then retracted. On the actor road the
/// connect-frame cancel is unchanged, because that road resolves on the
/// overlap frame. Against a player victim, an `OnHit` cancel opens one frame
/// later.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CancelCondition {
    /// Any time the window is open.
    #[default]
    Always,
    /// Only after this move connected with a victim (combo confirm: jab
    /// chains into jab2 on hit).
    OnHit,
    /// Only while the move touched nothing (whiff escape from a missed
    /// heavy's recovery). A blocked move is not a whiff.
    OnWhiff,
    /// Only after a guard absorbed this move (the safe-on-block follow-up).
    /// It reads `BlockedBodyHit`, which the damage resolver publishes.
    OnBlock,
}

impl CancelCondition {
    /// Is this escape legal given the move's contact so far?
    ///
    /// [`MoveSpec::cancel_permits`] and [`MoveSpec::cancel_successors`] both
    /// ask this, so a chain cannot nominate a successor the cancel refuses.
    pub fn permits(self, contact: MoveContact) -> bool {
        match self {
            Self::Always => true,
            Self::OnHit => contact.connected,
            // Test the absence of an overlap, not of a connect. A blocked move
            // must not get the whiff escape.
            Self::OnWhiff => !contact.overlapped,
            Self::OnBlock => contact.blocked,
        }
    }
}

/// An axis-aligned or circular hit volume in entity-local logical space
/// (+x = facing; the runtime mirrors x for a left-facing actor).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum VolumeShape {
    /// Centered at `offset`, extending `half_extents` each way.
    Rect {
        offset: (f32, f32),
        half_extents: (f32, f32),
    },
    /// Centered at `offset` with radius `radius`.
    Circle { offset: (f32, f32), radius: f32 },
}

impl VolumeShape {
    /// This volume on a body `ratio` times the size.
    pub fn scaled(self, ratio: f32) -> Self {
        let by = |(x, y): (f32, f32)| (x * ratio, y * ratio);
        match self {
            Self::Rect { offset, half_extents } => Self::Rect { offset: by(offset), half_extents: by(half_extents) },
            Self::Circle { offset, radius } => Self::Circle { offset: by(offset), radius: radius * ratio },
        }
    }

    /// How far in front of the body this volume reaches, body-local.
    ///
    /// Call this; do not write `offset + half_extent` at a call site, which
    /// can drift. `test_the_grab_reach_is_one_formula` guards the same rule
    /// for capture params.
    pub fn leading_edge_x(&self) -> f32 {
        self.coverage_box().max.0
    }

    /// The body-local box this volume occupies.
    ///
    /// The single spelling of `offset ± half_extent`. [`leading_edge_x`] is a
    /// projection of it; do not write the box out by hand elsewhere.
    ///
    /// [`leading_edge_x`]: VolumeShape::leading_edge_x
    pub fn coverage_box(&self) -> MoveCoverage {
        match *self {
            VolumeShape::Rect {
                offset,
                half_extents,
            } => MoveCoverage {
                min: (offset.0 - half_extents.0, offset.1 - half_extents.1),
                max: (offset.0 + half_extents.0, offset.1 + half_extents.1),
            },
            VolumeShape::Circle { offset, radius } => MoveCoverage {
                min: (offset.0 - radius, offset.1 - radius),
                max: (offset.0 + radius, offset.1 + radius),
            },
        }
    }
}

/// A per-volume override of what a hit does to the body it lands on.
///
/// The two arms are opposites: [`Self::Autolink`] pulls the victim in,
/// [`Self::Windbox`] pushes it away. Targeting, faction and contact resolve
/// the same for both and for an ordinary hit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum VolumeReaction {
    /// Autolink: this volume holds its victim near the attacker and does not
    /// launch it.
    ///
    /// A multi-hit move authors this on its intermediate volumes, so the
    /// victim stays in the next hitbox, and leaves the final volume alone. It
    /// is not a capture: no relationship, no hold clock, no escape, and the
    /// victim keeps every verb.
    Autolink(AutolinkVolume),
    /// Windbox: this volume pushes its victim and does nothing else (no
    /// damage, no hitstun, no shield).
    Windbox(WindboxVolume),
}

pub use ambition_hit_spec::{
    ArmorInteraction, ClashPolicy, HitGuard as VolumeGuard, HitProperties, HitStatus, HitStatusKind, HitTargets, LaunchWeight,
    TechPolicy, VictimPosture,
};

/// One hit volume carried by an [`WindowTag::Active`] window, with its hit
/// payload. Volumes live on their window — where the timeline says they are —
/// not in a parallel list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HitVolume {
    #[serde(default, skip_serializing_if = "HitProperties::is_ordinary")]
    pub properties: HitProperties,
    pub shape: VolumeShape,
    /// Damage dealt on contact.
    pub damage: i32,
    /// Knockback impulse magnitude (engine units; direction is derived from
    /// facing + contact by the combat runtime).
    #[serde(default)]
    pub knockback: f32,
    /// Knockback growth per point of the victim's accumulated damage: the
    /// applied knockback is
    /// `knockback + knockback_growth * victim.damage_taken() / victim.weight`.
    ///
    /// `None`: the stage's ruleset growth applies.
    ///
    /// `Some(g)`: exactly `g`. `Some(0.0)` is fixed knockback, the same at 0%
    /// and at 200%, which multi-hit moves need.
    ///
    /// An `Option`, not an `f32`, because
    /// `ambition_platformer2d::combat::hitbox::resolved_hitbox_knockback_magnitude`
    /// treats zero as "unspecified" and substitutes the stage's value.
    #[serde(default)]
    pub knockback_growth: Option<f32>,
    /// Launch direction override on the OWNER's own axes: `+x` is AWAY from the
    /// owner on the side where the victim stands, `+y` is toward the owner's
    /// feet (its gravity-down). A back air authors `+x` as a forward air does;
    /// a negative `x` pulls the victim in. On a windbox `+x` is the way the
    /// owner faces: wind blows one way. The runtime lowers the vector when the
    /// volume lands, then applies the victim's DI. `None` uses the default
    /// diagonal, away from the source.
    #[serde(default)]
    pub launch_dir: Option<(f32, f32)>,
    /// How this volume's reaction differs from an ordinary hit. `None` is an
    /// ordinary hit.
    ///
    /// One sum type, not two `Option`s, so a volume cannot ask to hold and to
    /// push at once.
    #[serde(default)]
    pub reaction: Option<VolumeReaction>,
    /// A status this volume's accepted hit installs as part of its reaction
    /// (paralysis, burial, freeze, crumple). `None`: the ordinary reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ambition_hit_spec::HitStatus>,
    /// How this volume meets a raised guard. Absent in data: a guard blocks
    /// it, at its damage.
    #[serde(default, skip_serializing_if = "VolumeGuard::is_ordinary")]
    pub guard: VolumeGuard,
    /// Optional technique fired when this volume lands, with owner/victim/contact
    /// context. `None` is an ordinary damage-only volume.
    #[serde(default)]
    pub on_hit: Option<EffectRef>,
    /// Presentation tag for this volume's strike. A bladed swing authors
    /// `"slash_arc"` / `"slash_poke"`. The move runtime draws the slash VFX
    /// from the same spawned volume, so hitbox and slash always agree. It does
    /// not choose collision geometry; `geometry` does. `None` is a silent
    /// volume (boss strikes, hazards). Unknown tags draw the default arc.
    #[serde(default)]
    pub vfx: Option<String>,
    /// The owner's pose shows this volume during the active window.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub depicted_by_owner: bool,
    /// Where this volume's geometry comes from, stated apart from its effect.
    /// Absent in data: the moveset `shape`.
    #[serde(default, skip_serializing_if = "VolumeGeometry::is_moveset")]
    pub geometry: VolumeGeometry,
    /// Authored strike sound id: the sound this attack makes on contact, for
    /// example `"player.slash"` or `"world.rock.hit"`. The string is the
    /// `SfxId` name (lowered via `SfxId::new` at spawn). An id the bank does
    /// not have plays nothing, so it is always safe. `None` uses the victim's
    /// default hurt sound. Spray and debris belong to the victim's
    /// `HurtFeedback`.
    #[serde(default)]
    pub hit_sfx: Option<String>,
}

/// The source of a strike volume's geometry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VolumeGeometry {
    /// The volume's own `shape`.
    #[default]
    Moveset,
    /// The owner's native sprite hit geometry for the move's clip, sampled at
    /// the window's entry; the `shape` stands in where the owner authors none.
    Sprite,
}

impl VolumeGeometry {
    /// The default, which data leaves unwritten.
    pub fn is_moveset(&self) -> bool {
        matches!(self, Self::Moveset)
    }
}

impl HitVolume {
    fn can_hit(&self) -> bool {
        !matches!(self.reaction, Some(VolumeReaction::Windbox(_)))
    }

    /// Where this volume's geometry comes from.
    pub fn geometry_source(&self) -> VolumeGeometry {
        self.geometry
    }

    /// The autolink this volume authors, if its reaction is one.
    pub fn autolink(&self) -> Option<AutolinkVolume> {
        match self.reaction {
            Some(VolumeReaction::Autolink(link)) => Some(link),
            _ => None,
        }
    }

    /// The windbox this volume authors, if its reaction is one.
    pub fn windbox(&self) -> Option<WindboxVolume> {
        match self.reaction {
            Some(VolumeReaction::Windbox(wind)) => Some(wind),
            _ => None,
        }
    }
}

/// A windbox: this volume moves its victim without hurting it.
///
/// It carries no push of its own. The volume's `knockback` and `launch_dir`
/// already say where and how hard it throws, and a second push vector would
/// disagree with them.
///
/// `damage: 0` is authorable, and `damage_floor` keeps it at zero. Without
/// this field, a damageless volume still stuns its victim and spends its
/// hit-once slot. This field removes that difference.
///
/// Targeting, faction and contact resolve the same as for a hit.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct WindboxVolume {
    /// May this volume move the same body again while it stays in the gust?
    ///
    /// `true` opts out of the hit-once set, which stops a long active window
    /// from re-hitting a target every frame. Use it for a sustained wind, not
    /// a one-shot shove.
    #[serde(default)]
    pub repeating: bool,
}

/// The authored half of an autolink pulse: where it holds, how hard, and how
/// much of the attacker's own motion the victim inherits.
///
/// The runtime samples the attacker's velocity at the pulse; it is not
/// authored.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct AutolinkVolume {
    /// Follow point in the attacker's local frame: `x` forward along its facing,
    /// `y` toward its feet — the same local convention `launch_dir` uses.
    pub anchor: (f32, f32),
    /// Share of the attacker's own velocity handed to the victim, `0..=1`.
    /// A rising move needs this: the correction below only closes a gap, and a
    /// fighter climbing fast outruns any gap-closing term.
    #[serde(default = "one")]
    pub carry: f32,
    /// Spring gain on the remaining gap, in 1/s. How hard this move grabs.
    #[serde(default = "default_autolink_pull")]
    pub pull: f32,
    /// Ceiling on the corrective term, engine units/s. The carry is not clamped.
    #[serde(default = "default_autolink_max_speed")]
    pub max_speed: f32,
}

fn one() -> f32 {
    1.0
}

/// A 30 px gap asks for 600 px/s — firm enough to hold through a spin, gentle
/// enough that a victim at arm's length is not snapped.
fn default_autolink_pull() -> f32 {
    20.0
}

/// Above a fast fighter's own run, below anything that would read as a yank.
fn default_autolink_max_speed() -> f32 {
    900.0
}

// ---------------------------------------------------------------------------
// Hurtboxes: body-state and move-clock authored timelines.
// ---------------------------------------------------------------------------

/// One damageable body volume in entity-local logical space.
///
/// Kept distinct from [`HitVolume`] even though both reuse [`VolumeShape`]: a
/// hurtbox carries no attack payload, only what the region does to a strike
/// ([`HurtDefense`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HurtboxVolume {
    pub shape: VolumeShape,
    /// What this region does to a strike that reaches it. Absent in data:
    /// [`HurtDefense::Vulnerable`].
    #[serde(default, skip_serializing_if = "HurtDefense::is_vulnerable")]
    pub defense: HurtDefense,
}

/// What a hurt region does to a strike that reaches it (S0.6, localized
/// intangibility: an arm that a blade passes through while the torso beside
/// it is hit).
///
/// The damageable publisher reads it, so every hit road that asks
/// `strike_reaches_victim` sees it: an intangible region is not published.
/// A strike that also reaches a vulnerable region of the same body lands on
/// that region. A body whose regions are all intangible publishes none, which
/// is the intangible body.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HurtDefense {
    /// A strike that reaches the region lands.
    #[default]
    Vulnerable,
    /// A strike passes through the region.
    Intangible,
}

impl HurtDefense {
    /// The default, which data does not write.
    pub fn is_vulnerable(&self) -> bool {
        *self == Self::Vulnerable
    }
}

/// One piecewise-constant hurtbox keyframe.
///
/// Its volumes remain active from `at_s` until the next keyframe. The clock is
/// supplied by authoritative simulation state: move elapsed time for a move
/// override, hitstun/tumble elapsed time for those pose profiles, or a
/// deterministic locomotion phase. Rendering and decoded sprite frames never
/// participate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HurtboxKeyframe {
    pub at_s: f32,
    pub volumes: Vec<HurtboxVolume>,
}

/// A deterministic, piecewise-constant hurtbox timeline.
///
/// Validation requires a first keyframe at `0.0`, strictly increasing finite
/// times, and at least one non-degenerate volume per keyframe. Those rules make
/// sampling total for every non-negative authoritative clock value and avoid
/// implicit interpolation or fallback gaps.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HurtboxTimeline {
    pub keyframes: Vec<HurtboxKeyframe>,
}

impl HurtboxTimeline {
    /// Sample the most recent keyframe at or before `elapsed_s`.
    ///
    /// A malformed/unvalidated empty timeline or non-finite time returns
    /// `None`. Negative values clamp to the first keyframe so a tiny numerical
    /// underflow at state entry cannot select a different profile.
    pub fn volumes_at(&self, elapsed_s: f32) -> Option<&[HurtboxVolume]> {
        if self.keyframes.is_empty() || !elapsed_s.is_finite() {
            return None;
        }
        let elapsed_s = elapsed_s.max(0.0);
        let index = self
            .keyframes
            .partition_point(|keyframe| keyframe.at_s <= elapsed_s)
            .saturating_sub(1);
        Some(self.keyframes[index].volumes.as_slice())
    }
}

/// Authored hurtbox sources for one body.
///
/// Selection precedence is the settled character rule:
///
/// 1. active move override,
/// 2. current body pose/status profile,
/// 3. default authored body timeline,
/// 4. no authored answer (the runtime may use its sprite-derived bbox
///    compatibility fallback).
///
/// Pose ids intentionally remain an engine/content vocabulary rather than an
/// enum here: idle, run, crouch, shield, hitstun, tumble, airborne, ledge-hang,
/// and future deterministic body states all use the same data shape.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HurtboxDoc {
    #[serde(default)]
    pub default: Option<HurtboxTimeline>,
    #[serde(default)]
    pub poses: BTreeMap<String, HurtboxTimeline>,
    #[serde(default)]
    pub moves: BTreeMap<String, HurtboxTimeline>,
}

impl HurtboxDoc {
    /// Resolve authored volumes using move -> pose -> default precedence.
    pub fn volumes_for(
        &self,
        active_move: Option<(&str, f32)>,
        pose: Option<(&str, f32)>,
    ) -> Option<&[HurtboxVolume]> {
        if let Some((move_id, elapsed_s)) = active_move {
            if let Some(volumes) = self
                .moves
                .get(move_id)
                .and_then(|timeline| timeline.volumes_at(elapsed_s))
            {
                return Some(volumes);
            }
        }
        if let Some((pose_id, elapsed_s)) = pose {
            if let Some(volumes) = self
                .poses
                .get(pose_id)
                .and_then(|timeline| timeline.volumes_at(elapsed_s))
            {
                return Some(volumes);
            }
        }
        self.default
            .as_ref()
            .and_then(|timeline| timeline.volumes_at(0.0))
    }

    /// Validate every authored profile without consulting rendering or assets.
    pub fn validate(&self) -> Vec<HurtboxError> {
        let mut errors = Vec::new();
        if let Some(default) = self.default.as_ref() {
            validate_hurtbox_timeline(HurtboxSource::Default, default, &mut errors);
        }
        for (pose_id, timeline) in &self.poses {
            let source = HurtboxSource::Pose(pose_id.clone());
            if pose_id.trim().is_empty() {
                errors.push(HurtboxError::EmptySourceId {
                    source: source.clone(),
                });
            }
            validate_hurtbox_timeline(source, timeline, &mut errors);
        }
        for (move_id, timeline) in &self.moves {
            let source = HurtboxSource::Move(move_id.clone());
            if move_id.trim().is_empty() {
                errors.push(HurtboxError::EmptySourceId {
                    source: source.clone(),
                });
            }
            validate_hurtbox_timeline(source, timeline, &mut errors);
        }
        errors
    }
}

/// Which authored clock/source owns a malformed hurtbox timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HurtboxSource {
    Default,
    Pose(String),
    Move(String),
}

impl std::fmt::Display for HurtboxSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Default => f.write_str("default"),
            Self::Pose(id) => write!(f, "pose `{id}`"),
            Self::Move(id) => write!(f, "move `{id}`"),
        }
    }
}

/// Structural hurtbox-authoring failures detected before publication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HurtboxError {
    EmptySourceId {
        source: HurtboxSource,
    },
    EmptyTimeline {
        source: HurtboxSource,
    },
    FirstKeyframeNotZero {
        source: HurtboxSource,
    },
    InvalidKeyframeTime {
        source: HurtboxSource,
        index: usize,
    },
    NonIncreasingKeyframeTime {
        source: HurtboxSource,
        index: usize,
    },
    EmptyKeyframe {
        source: HurtboxSource,
        index: usize,
    },
    DegenerateVolume {
        source: HurtboxSource,
        keyframe: usize,
        volume: usize,
    },
}

impl std::fmt::Display for HurtboxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptySourceId { source } => write!(f, "{source}: empty profile id"),
            Self::EmptyTimeline { source } => write!(f, "{source}: empty hurtbox timeline"),
            Self::FirstKeyframeNotZero { source } => {
                write!(f, "{source}: first hurtbox keyframe must start at 0")
            }
            Self::InvalidKeyframeTime { source, index } => {
                write!(f, "{source}: keyframe[{index}] has an invalid time")
            }
            Self::NonIncreasingKeyframeTime { source, index } => write!(
                f,
                "{source}: keyframe[{index}] does not follow a strictly increasing time"
            ),
            Self::EmptyKeyframe { source, index } => {
                write!(f, "{source}: keyframe[{index}] has no hurt volumes")
            }
            Self::DegenerateVolume {
                source,
                keyframe,
                volume,
            } => write!(
                f,
                "{source}: keyframe[{keyframe}] volume[{volume}] is degenerate"
            ),
        }
    }
}

fn validate_hurtbox_timeline(
    source: HurtboxSource,
    timeline: &HurtboxTimeline,
    errors: &mut Vec<HurtboxError>,
) {
    let Some(first) = timeline.keyframes.first() else {
        errors.push(HurtboxError::EmptyTimeline { source });
        return;
    };
    if first.at_s != 0.0 {
        errors.push(HurtboxError::FirstKeyframeNotZero {
            source: source.clone(),
        });
    }
    for (index, keyframe) in timeline.keyframes.iter().enumerate() {
        if !keyframe.at_s.is_finite() || keyframe.at_s < 0.0 {
            errors.push(HurtboxError::InvalidKeyframeTime {
                source: source.clone(),
                index,
            });
        }
        if index > 0 && keyframe.at_s <= timeline.keyframes[index - 1].at_s {
            errors.push(HurtboxError::NonIncreasingKeyframeTime {
                source: source.clone(),
                index,
            });
        }
        if keyframe.volumes.is_empty() {
            errors.push(HurtboxError::EmptyKeyframe {
                source: source.clone(),
                index,
            });
        }
        for (volume, hurtbox) in keyframe.volumes.iter().enumerate() {
            if !valid_volume_shape(hurtbox.shape) {
                errors.push(HurtboxError::DegenerateVolume {
                    source: source.clone(),
                    keyframe: index,
                    volume,
                });
            }
        }
    }
}

fn valid_volume_shape(shape: VolumeShape) -> bool {
    match shape {
        VolumeShape::Rect {
            offset,
            half_extents,
        } => {
            offset.0.is_finite()
                && offset.1.is_finite()
                && half_extents.0.is_finite()
                && half_extents.1.is_finite()
                && half_extents.0 > 0.0
                && half_extents.1 > 0.0
        }
        VolumeShape::Circle { offset, radius } => {
            offset.0.is_finite() && offset.1.is_finite() && radius.is_finite() && radius > 0.0
        }
    }
}

/// One span of a move's timeline. Times are seconds of the owner's proper
/// time, relative to move start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveWindow {
    pub start_s: f32,
    pub end_s: f32,
    pub tag: WindowTag,
    /// Hit volumes live during this window (meaningful for `Active`).
    #[serde(default)]
    pub volumes: Vec<HitVolume>,
    /// The move's motion lock: how much of the owner's steering intent
    /// survives inside this window. `1.0` (the default) leaves steering
    /// unchanged. A value below `1.0` damps it (for example a committed heavy
    /// strike; the boss strike-speed throttle authors this on its Active
    /// window). `0.0` roots the body. The body enforces it at integration
    /// ([`MoveSpec::motion_scale_at`]), so it holds for a brain or a player
    /// controller. It scales intent magnitude, never a world direction.
    #[serde(default = "default_motion_scale")]
    pub motion_scale: f32,
    /// A sustained content effect: while this window is active, an
    /// `Effect { key }` is emitted every frame (not one-shot like a
    /// `MoveEvent`). Use it for a held special such as a lingering beam. The
    /// technique times its own cadence from the per-frame signal. The boss
    /// `apple_rain`-style specials use this. `None` for ordinary windows.
    #[serde(default)]
    pub sustain_effect: Option<EffectRef>,
}

impl MoveWindow {
    fn capture(&self) -> Option<smash_capture::CaptureAttemptParams> {
        self.sustain_effect.as_ref()
            .filter(|effect| effect.key == smash_capture::CAPTURE_ATTEMPT)
            .and_then(|effect| effect.params.hydrate().ok())
    }

    /// Get one contact region per strike or capture in this active window.
    pub fn contact_regions<'a>(
        &'a self,
        strike: &'a dyn Fn(&MoveWindow, &HitVolume) -> Option<MoveCoverage>,
    ) -> impl Iterator<Item = MoveContactRegion> + 'a {
        let active = matches!(self.tag, WindowTag::Active);
        let strikes = self.volumes.iter().filter(move |v| active && v.can_hit())
            .filter_map(move |v| strike(self, v));
        let capture = active.then(|| self.capture()).flatten().map(|params| {
            let (min, max) = params.coverage();
            MoveCoverage { min, max }
        });
        strikes.chain(capture).map(|bounds| MoveContactRegion {
            start_s: self.start_s,
            end_s: self.end_s,
            bounds,
        })
    }
}

/// A timed one-shot on the move timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MoveEventKind {
    /// Play a sound cue by key.
    Sfx { cue: String },
    /// Emit a cosmetic visual effect by id. Unlike [`Effect`](Self::Effect)
    /// (a gameplay technique), this changes only how the move looks. The sim
    /// emits the fact; presentation resolves the id against the rows of the
    /// shipped FX spritesheets (`ambition_sprite_sheet::fx`) and draws that
    /// clip at the owner. A typo is a validation error where a validator runs
    /// (`MoveSpec::presentation_problems`) and a counted miss at draw time
    /// otherwise.
    Vfx {
        effect: String,
        /// Effect rows for specific worn character forms.
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        by_form: std::collections::BTreeMap<String, String>,
        /// Where, body-local: `+x` toward the committed facing, `+y`
        /// gravity-down. This is the convention of
        /// [`Impulse`](Self::Impulse) and every [`HitVolume`] offset, so an
        /// effect can sit on the volume that throws it.
        #[serde(default)]
        at: (f32, f32),
        /// Size as a multiple of the presentation's default effect size
        /// (`1.0`).
        #[serde(default = "default_vfx_scale")]
        scale: f32,
        /// Optional sound override. `None` resolves the cue addressed by the VFX
        /// row itself; use `Some` only when presentation should sound different.
        #[serde(default)]
        sfx: Option<String>,
        /// Does the effect ride the body that threw it? `false` (the default):
        /// it stays where it opened, as a puff of dust or a crack in the floor
        /// should. `true`: it keeps its offset from where the body is DRAWN for
        /// its whole life, as a swing trail of an aerial must, or a fighter
        /// drifting through his own neutral air leaves its circle behind.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        follows: bool,
    },
    /// Emit a content-defined effect (the `Effect` vocabulary / technique seam
    /// resolves it), carrying its opaque params.
    Effect(EffectRef),
    /// Fire the owner's ranged action using live aim/facing at this frame. The
    /// move supplies timing; the dispatcher's `ActionSet.ranged` supplies the shot.
    Ranged,
    /// Timed authored self-displacement in body-local axes (`+x = facing`,
    /// `+y = gravity-down`). Unlike `MoveSpec::start_impulse`, this fires at the
    /// timeline event and may set rather than add velocity, which is required for
    /// recovery moves whose burst follows startup.
    Impulse {
        /// Body-local `(side toward facing, gravity-down)` in engine units/s.
        local: (f32, f32),
        #[serde(default)]
        mode: ImpulseMode,
    },
    /// The owner turns about: from this beat it faces the other way.
    ///
    /// The move keeps the facing it started with (`MovePlayback::facing`), so
    /// its volumes, its impulses and its effects stay where they were
    /// authored: a strike behind the body stays behind where the body faced.
    /// What changes is the body, and so each press after this beat. A back
    /// air that ends in this leaves its owner facing the way it struck, and
    /// the same stick is then "forward".
    ///
    /// An event and not a flag of the move, so the author says WHEN the body
    /// turns: its picture turns at that beat.
    TurnAround,
    /// Put the owner under a timed gravity multiplier: a parasol, a float, a
    /// slow-fall. `scale` multiplies the body's gravity for `seconds`, after
    /// which the movement domain restores it with no second call.
    ///
    /// The move asks and the movement domain owns the regime. So this is a
    /// duration, not an on/off pair: a move that owes an "off" leaks the regime
    /// when it is interrupted, canceled, or rolled back.
    ///
    /// The regime outlives the move on purpose. `seconds` runs from the beat
    /// that fires it, so a parasol opened in a 0.3s animation can hold a body
    /// up for two seconds. A `WindowTag` cannot say this, because a window ends
    /// with its move.
    GravityModifier {
        /// Multiplier on the body's gravity. `1.0` is no change, `0.25` is a
        /// parasol, `0.0` is a hover and is legal.
        scale: f32,
        /// How long it lasts, from this beat. A non-positive value clears the
        /// body's current modifier, so a move can end one early.
        seconds: f32,
    },
    /// Hold the owner's side speed, or both axes in free flight, for `seconds`.
    /// An [`Impulse`](Self::Impulse) at the same beat sets the travel speed.
    /// A duration of `0.0` ends the hold.
    HoldVelocity {
        seconds: f32,
    },
    /// Release the surface that the owner clings to.
    ReleaseGrip,
    /// The owner's drawing comes apart into horizontal lines, or comes
    /// together from them, in `seconds`: the look of a blink, on the pose that
    /// the move draws. It changes only how the move looks. A move that
    /// teleports ends `Apart` where it leaves and starts `Together` where it
    /// arrives.
    Dissolve {
        way: DissolveWay,
        seconds: f32,
    },
}

/// The way of a [`MoveEventKind::Dissolve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DissolveWay {
    /// The body goes.
    Apart,
    /// The body arrives.
    Together,
}

/// How a [`MoveEventKind::Impulse`] meets the velocity the body already had.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImpulseMode {
    /// Add to the current velocity. This is the meaning of
    /// [`MoveSpec::start_impulse`] and the default. Use it for a lunge or a
    /// drift nudge.
    #[default]
    Add,
    /// Replace the velocity. The result does not depend on how fast the body
    /// was falling, which a recovery move needs. It is the only mode a static
    /// reader can price ([`MoveFrameData::lift_speed`]).
    Set,
    /// Replace side speed in the body's frame and keep its down speed.
    SetSide,
}

impl ImpulseMode {
    /// Resolve an impulse in body-local `(side, down)` coordinates.
    pub fn apply_local(self, current: (f32, f32), authored: (f32, f32)) -> (f32, f32) {
        match self {
            Self::Add => (current.0 + authored.0, current.1 + authored.1),
            Self::Set => authored,
            Self::SetSide => (authored.0, current.1),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveEvent {
    /// Seconds (owner's proper time) from move start.
    pub at_s: f32,
    pub kind: MoveEventKind,
}

/// Which semantic clip presents this move, with a declared fallback chain
/// (e.g. `tilt_up → slash → idle`). Resolution happens against the entity's
/// visual (pack or sheet) at bind time; a missing clip degrades presentation,
/// never simulation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipBinding {
    pub clip: String,
    #[serde(default)]
    pub fallbacks: Vec<String>,
}

/// What a move does to its owner's once-per-airtime recovery.
///
/// One enum and not two booleans, so no combination is meaningless.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecoveryUse {
    /// Not a recovery: costs nothing and is refused by nothing.
    #[default]
    None,
    /// The ordinary up-B. Spends the airtime's one recovery and leaves its
    /// owner helpless once the move ends: freefall is the price of the height.
    SpendAndFreefall,
    /// Spends the airtime's one recovery and leaves its owner able to act.
    /// Spends the airtime's one recovery and leaves its owner able to act.
    ///
    /// Use this when the recovery gives a vehicle: the height and control come
    /// together, so the price is the budget alone (the pirate can still swing
    /// from the shark's saddle).
    ///
    /// This is not free. The charge is still spent and refreshes only on a
    /// re-seating cause or a flinching hit. It declines the helpless episode,
    /// not the budget (see `BodyJumpState::post_recovery_helpless`).
    SpendWithoutFreefall,
}

impl RecoveryUse {
    /// Does starting this move cost a recovery charge?
    pub const fn spends(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Does spending the last charge on this move arm the helpless episode?
    pub const fn arms_freefall(self) -> bool {
        matches!(self, Self::SpendAndFreefall)
    }
}

/// The kind of way home this move offers, as its author states it.
///
/// Not every recovery is one commanded burst. A fighter can teleport, and the
/// pirate's up-B summons a steerable shark that gives its rider seconds of
/// movement authority. For both, `lift_speed` reads `0.0`, so the planner needs
/// this authored statement. Do not fake a lift (the planner would certify a
/// rise the move does not give) and do not match on names.
///
/// `None` means "what the frame data implies": a burst when the move commands
/// one, otherwise nothing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum AuthoredRecoveryRoute {
    /// Seconds of movement authority, from something the move summons or
    /// mounts.
    ///
    /// `reach` is authored: "this gets you home from within this far". The
    /// planner cannot see the summoned body's locomotion to derive it.
    SustainedAuthority { seconds: f32, reach: f32 },
    /// A discontinuity: the body is somewhere else, up to `distance` away.
    Teleport { distance: f32 },
    /// The technique can return the body above a support at any distance.
    ReturnToSupport,
    /// A line that bites a ledge within `reach` of the body and takes it
    /// there (`smash.tether_pull`). The move's own rise, if it commands one,
    /// still counts: the line is thrown on top of it.
    Tether { reach: f32 },
}

/// Motion of a free overhead wire. A fixed anchor needs a room query.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WireLift {
    pub at_s: f32,
    pub rope_length: f32,
    pub rise: f32,
    pub lift_s: f32,
    pub max_angle: f32,
    pub swing_accel: f32,
    pub release_rise: f32,
}

/// The resolved way home: the authored statement folded with what the move's
/// frame data implies. The fold happens only in [`MoveSpec::frame_data`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum RecoveryRoute {
    /// This move is no way home.
    #[default]
    None,
    /// One commanded velocity, thrown `at_s` into the move. The ordinary up-B.
    Burst { speed: f32, side: f32, at_s: f32 },
    Wire(WireLift),
    /// A mount with a preferred travel vector in the rider's local frame.
    /// Recovery reach can differ from travel during an approach.
    DirectedRide { reach: f32, travel: (f32, f32) },
    /// See [`AuthoredRecoveryRoute::SustainedAuthority`].
    SustainedAuthority { seconds: f32, reach: f32 },
    /// See [`AuthoredRecoveryRoute::Teleport`].
    Teleport { distance: f32 },
    /// See [`AuthoredRecoveryRoute::ReturnToSupport`].
    ReturnToSupport,
    /// See [`AuthoredRecoveryRoute::Tether`]: the line's `reach`, and the
    /// move's own burst (`speed` `0.0` when it commands none).
    Tether { reach: f32, speed: f32, side: f32, at_s: f32 },
}

impl RecoveryRoute {
    pub fn offers_a_way_home(self) -> bool {
        !matches!(self, Self::None)
    }

    /// How far toward home this route carries the body before it falls
    /// normally again. `0.0` for a burst, whose effect is a velocity the kernel
    /// already simulates.
    pub fn carry(self) -> f32 {
        match self {
            Self::Wire(lift) => lift.rise,
            Self::DirectedRide { reach, .. } | Self::SustainedAuthority { reach, .. } => reach,
            Self::Teleport { distance } => distance,
            Self::Tether { reach, .. } => reach,
            Self::None | Self::Burst { .. } | Self::ReturnToSupport => 0.0,
        }
    }
}

/// What a move does to ledge catching while it plays
/// (`docs/planning/engine/ledge-interaction.md` L5). A body's ruleset decides
/// otherwise; a move overrides it only for as long as it plays, and never the
/// deliberate-descent veto, the catch budget or the release lockouts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MoveLedgeCatch {
    /// The ruleset's catches, unchanged.
    #[default]
    Rules,
    /// No ledge catches the body while the move plays (a dive that should
    /// fall past the edge).
    Refuse,
    /// A lip in reach catches with no stick input at any speed, rising or
    /// falling (a recovery's snap to the edge).
    Snap,
}

impl MoveLedgeCatch {
    pub fn is_rules(&self) -> bool {
        *self == Self::Rules
    }
}

/// Where a move can start.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MoveStance {
    Grounded,
    Airborne,
    #[default]
    Either,
}

/// Whether a move can start while something else owns the body's pose.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WhileHeld {
    #[default]
    Allowed,
    Refused,
}

impl WhileHeld {
    pub fn is_allowed(&self) -> bool {
        *self == Self::Allowed
    }
}

/// Activation gates for a move. Narrow on purpose — add knobs when real
/// moves need them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveGates {
    /// Where the owner must be for the move to start.
    #[serde(default)]
    pub stance: MoveStance,
    /// The owner must grip a ceiling when the move starts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub requires_ceiling_grip: bool,
    /// Distance limits in pixels for the fixed overhead anchor of this move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overhead_anchor: Option<(f32, f32)>,
    /// What this move costs the airtime's one recovery, and what it costs its
    /// owner afterwards.
    ///
    /// Without a recovery budget nothing limits a repeated rising special, and
    /// a fighter could press it forever. `stance` cannot tell the second use
    /// in one airtime from the first.
    ///
    /// Authored, not inferred from a name or an impulse. For a smash fighter,
    /// the repertoire slot applies the default: see `SmashRepertoire`'s
    /// `UpSpecial`.
    #[serde(default)]
    pub recovery: RecoveryUse,
    /// Whether this move can start while something else owns the body's pose
    /// (a saddle, a lift, a grab).
    ///
    /// It is a start condition, not a late veto. Once a move starts, its
    /// authored events are owed, so any refusal must happen before
    /// `start_move` spends the costs. A downstream veto (for example in the
    /// summon translation) lets the move start, spend the recovery and play
    /// its cues, and then do nothing.
    ///
    /// Not a [`RecoveryUse`] arm: cost and permission to begin are separate.
    /// This applies to non-recovery moves too, and a recovery can be castable
    /// from a saddle.
    #[serde(default, skip_serializing_if = "WhileHeld::is_allowed")]
    pub while_held: WhileHeld,
    /// While this move plays, its owner has no steering authority: the
    /// controller's locomotion intent is zeroed and the body keeps only the
    /// motion the move gives it.
    ///
    /// This is the platform-fighter rule for a grounded attack: you cannot
    /// walk out of a jab, a tilt or a smash, and a dash attack slides only on
    /// its own impulse. It is a gate beside `stance`, not a per-window
    /// number, because it is a fact about the stance.
    ///
    /// Default `false`: an action-adventure protagonist that keeps walking
    /// through a slash is a valid feel.
    #[serde(default)]
    pub roots_steering: bool,
    /// While this move plays on the ground, it stops its owner at the end of
    /// the floor (its middle over the last of it) instead of carrying it off.
    ///
    /// The platform fighter's grounded attacks: since Melee a grounded
    /// action slides off an edge only where the move is made to (Ultimate's
    /// cliff stop). A move that should leave the floor says `false`.
    ///
    /// Default `false`: an action-adventure protagonist that walks off a
    /// ledge through its slash is a valid feel (the robot's).
    #[serde(default)]
    pub stops_at_ledge: bool,
    /// What the move does to ledge catching while it plays
    /// ([`MoveLedgeCatch`]). Default: the ruleset's.
    #[serde(default, skip_serializing_if = "MoveLedgeCatch::is_rules")]
    pub ledge_catch: MoveLedgeCatch,
    /// When in the move [`Self::ledge_catch`] holds: seconds from its start,
    /// `(from, until)`. `None`, the default: the whole move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledge_catch_window: Option<(f32, f32)>,
    /// The way home this move offers, when its frame data cannot say. See
    /// [`AuthoredRecoveryRoute`]; `None` leaves the answer to the frame data,
    /// which is where every burst still comes from.
    #[serde(default)]
    pub recovery_route: Option<AuthoredRecoveryRoute>,
    /// What this move costs, as terms that each name the resource they spend.
    /// Empty is free.
    ///
    /// This is the third cost beside [`Self::recovery`] and the weapon
    /// recharge. Each term names its resource: a body that does not hold that
    /// resource cannot pay, so the ruleset cannot silently choose which meter
    /// pays.
    ///
    /// The check is not here. [`Self::permits`] runs in this data crate, which
    /// must not read body state. Refusal and payment happen at acceptance in
    /// `ambition_combat`, beside `afford_recovery`, on both the trigger and
    /// cancel roads. Every term is paid or none is.
    #[serde(default)]
    pub costs: Vec<ambition_resource_spec::ResourceCost>,
    /// The move to run in place of this one when acceptance refuses it, so a
    /// priced press is not a dead button.
    ///
    /// A named move, not a fall through the directional chain: the chain is
    /// keyed by verb, so a refused `special_down` would resolve to the neutral
    /// `special`.
    ///
    /// One hop only. The named move's own `when_refused` is not followed. This
    /// bounds cycles (`a -> b -> a`) without a visited set. If the named move
    /// is also refused, the press is refused.
    ///
    /// The fallback goes through the same acceptance filters as a pressed
    /// move; it is not a way around the gates.
    ///
    /// Names a move id in the same moveset (`MovesetContract::move_by_id`). An
    /// id that matches nothing refuses, like no fallback.
    /// `every_named_move_variant_resolves` guards against typos.
    #[serde(default)]
    pub when_refused: Option<String>,
}

impl MoveGates {
    /// Whether these gates permit activation in the given grounded state. A
    /// grounded-only move is skipped for an airborne body (and vice versa) so
    /// directional resolution falls through to a permitted fallback.
    pub fn permits(&self, grounded: bool) -> bool {
        match self.stance {
            MoveStance::Grounded => grounded,
            MoveStance::Airborne => !grounded,
            MoveStance::Either => true,
        }
    }
}

/// What a move does next, based on what happened before.
///
/// A `MoveSpec` timeline says when something happens on a fixed clock. It
/// cannot say "wait until the strike connects; if it did, continue, else
/// recover". A flow adds that sequence.
///
/// It is deliberately not a language: no variables, arithmetic, expressions,
/// queries or blackboard (see
/// `docs/planning/engine/authored-gameplay-logic-and-orchestration.md`). Four
/// node kinds; transitions are indices into one list.
///
/// The flow owns no state except its cursor. Each operation belongs to another
/// authority: an effect key reaches a technique, and a signal is read from
/// facts the combat road publishes. From `expressive-move-capabilities.md`: a
/// complex move may coordinate many authorities, but it must not become the
/// authority for their state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TechniqueFlow {
    /// The nodes, in authored order. Execution starts at index 0.
    ///
    /// Indices, not names, validated by [`TechniqueFlow::problems`]. The
    /// authored form is small, so indices stay readable.
    pub nodes: Vec<FlowNode>,
}

/// One step of a [`TechniqueFlow`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FlowNode {
    /// Fire a semantic effect and move on in the same tick.
    ///
    /// The effect is an ordinary [`EffectRef`], the same value a window's
    /// `sustain_effect` or an event's `Effect` carries, so a flow can reach
    /// every technique.
    ///
    /// The edge is a `u16` because the cursor (`MovePlayback::flow_node`) is a
    /// `u16`. An `as u16` narrowing would silently wrap node 65,536 to node 0.
    /// With the cursor's own width, the conversion happens once, at the
    /// authoring or deserialization boundary, where an index that does not fit
    /// is a hard error that names the field.
    Emit { effect: EffectRef, then: u16 },
    /// Hold here until a signal arrives, or until the patience runs out.
    ///
    /// The timeout is mandatory: an authored "wait forever" is always a bug.
    ///
    /// The fighter does not get stuck. `MovePlayback::finished()` is
    /// `t >= spec.duration_s`, so the timeline ends the move whatever the flow
    /// is doing. `Finish` stops flow activity but does not remove the move's
    /// recovery, and an unfinished `Wait` does not extend the move. The cost of
    /// an unbounded wait is that every later `Emit` never fires, so the
    /// sequence silently does half its job.
    Wait {
        on: FlowSignal,
        timeout_s: f32,
        /// See [`FlowNode::Emit::then`] for why the edge is the cursor's width.
        then: u16,
        on_timeout: u16,
    },
    /// Take one road or the other, deciding immediately on a fact that is
    /// already true.
    ///
    /// Not a shorthand for `Wait`. A wait suspends and resumes; a branch
    /// resolves in the tick it is reached.
    Branch {
        on: FlowSignal,
        /// See [`FlowNode::Emit::then`] for why the edge is the cursor's width.
        then: u16,
        otherwise: u16,
    },
    /// The flow is over. The move plays out whatever timeline it has left.
    Finish,
}

/// Something a flow can wait for or branch on.
///
/// Every variant must be a fact that another authority already publishes. A
/// signal that needs new state would make the flow the authority for that
/// state. The current signals are the contact facts that `MovePlayback`
/// carries and the damage road decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlowSignal {
    /// This move's own strike overlapped a hurtbox (the staling fact). It is
    /// also true for a blocked strike; to mean "it worked", use
    /// [`Self::Connected`].
    Overlapped,
    /// The overlap resolved to a connect: damage or knockback reached a body.
    Connected,
    /// The overlap resolved to a block: a guard consumed it.
    ///
    /// A parry is not a block. A perfect shield publishes `ParriedBodyHit`,
    /// which reaches no contact field, so a flow that waits here misses a
    /// parry.
    Blocked,
}

impl FlowSignal {
    /// Is this signal true of `contact` right now?
    pub fn satisfied_by(self, contact: MoveContact) -> bool {
        match self {
            FlowSignal::Overlapped => contact.overlapped,
            FlowSignal::Connected => contact.connected,
            FlowSignal::Blocked => contact.blocked,
        }
    }
}

/// The widest version-1 [`TechniqueFlow`] an author may publish.
///
/// This is the version's stated budget; a later version may raise it. Edges
/// are `u16`, the cursor's own width, so a large graph cannot wrap the cursor.
///
/// It bounds dispatch, not cost. It says nothing about what a native handler
/// reached by an `Emit` does; see the owner document's trust boundary.
pub const MAX_TECHNIQUE_FLOW_NODES: usize = 256;

impl TechniqueFlow {
    /// Everything wrong with this flow, as sentences an author can act on.
    ///
    /// Validated where it is authored, because each of these failures is
    /// silent at runtime: an edge past the end of the list, no reachable
    /// `Finish`, a `Wait` that never times out, a node nothing reaches. Each
    /// gives a move that plays and does only part of what it says.
    ///
    /// None of them traps a fighter: the move ends on its own timeline
    /// (`MovePlayback::finished()` is `t >= spec.duration_s`). The harm is
    /// authored intent that never runs, or, for a cycle, an `Emit` fired many
    /// times where the author wrote one.
    ///
    /// Cycles are rejected. Version 1 is a bounded acyclic move-local program;
    /// a repeat belongs in the move's timeline. The per-tick node budget only
    /// limits how fast a loop spins. `reaches_finish` is existential, so it
    /// admits a graph that ends on one branch and loops on the other, and the
    /// branch taken depends on whether the strike connected.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.nodes.is_empty() {
            problems.push("the flow has no nodes, so the move it is on does nothing".to_string());
            return problems;
        }
        let len = self.nodes.len();
        // Bound the graph by the version's budget (see
        // [`MAX_TECHNIQUE_FLOW_NODES`]).
        if len > MAX_TECHNIQUE_FLOW_NODES {
            problems.push(format!(
                "the flow has {len} nodes; version 1 admits at most \
                 {MAX_TECHNIQUE_FLOW_NODES}. A move-local program is meant to be \
                 readable in one screen; a graph this wide is a system that wants \
                 to be authored somewhere else"
            ));
            // Every later check indexes this list; reporting them all against an
            // oversized graph buries the one problem the author has to fix.
            return problems;
        }
        // Take edges from [`Self::successors`], so every check sees the same
        // edges for every `FlowNode` variant.
        for (index, node) in self.nodes.iter().enumerate() {
            for (what, target) in Self::successors(node).into_iter().flatten() {
                if usize::from(target) >= len {
                    problems.push(format!(
                        "node {index}'s `{what}` goes to {target}, past the last node ({})",
                        len - 1
                    ));
                }
            }
            // Require a finite timeout, not only a positive one:
            // `f32::INFINITY > 0.0` is true, and infinity is a "wait forever".
            // `NaN` already fails the positive test; it is named here so the
            // diagnostic shows the value.
            if let FlowNode::Wait { timeout_s, .. } = node {
                if !timeout_s.is_finite() || !(*timeout_s > 0.0) {
                    problems.push(format!(
                        "node {index} waits with a {timeout_s}s timeout, which never \
                     expires — a signal that never comes parks the flow here for \
                     the move's whole remaining window, so every step after this \
                     one silently never runs"
                    ));
                }
            }
        }
        // Check reachability, not presence: a `Finish` that no transition
        // reaches is the same as no `Finish`.
        if !self.reaches_finish() {
            problems.push(
                "no `Finish` is reachable from node 0, so the flow never stops stepping \
                 and keeps acting for the move's whole remaining window — the move still \
                 ends on its own timeline, but nothing an author wrote after the \
                 unreachable `Finish` marks the end of it"
                    .to_string(),
            );
        }
        // Reject cycles. `reaches_finish` is existential, so a branch whose
        // `then` reaches `Finish` and whose `otherwise` loops back passes it.
        if let Some(cycle) = self.first_cycle() {
            problems.push(format!(
                "the flow loops: {} returns to node {}. Version 1 is acyclic — a \
                 repeat belongs in the move's own timeline, not in a program that \
                 can take the looping road on one branch and terminate on the other",
                cycle
                    .iter()
                    .map(|index| format!("node {index}"))
                    .collect::<Vec<_>>()
                    .join(" -> "),
                cycle[0],
            ));
        }
        // A node nothing reaches is authored intent that never runs. Report
        // each one so the diagnostic names the site.
        let reachable = self.reachable_from_start();
        for index in 0..len {
            if !reachable[index] {
                problems.push(format!(
                    "node {index} is unreachable from node 0, so nothing it does can ever happen"
                ));
            }
        }
        problems
    }

    /// The successors of one node, in the order the author wrote them, each
    /// paired with the authored field name it was written under.
    ///
    /// This is the only place the edges are enumerated. Every edge walk in
    /// this type uses it, so a new `FlowNode` variant is seen by every check.
    /// The field name is included because the dangling report needs it.
    fn successors(node: &FlowNode) -> [Option<(&'static str, u16)>; 2] {
        match node {
            FlowNode::Emit { then, .. } => [Some(("then", *then)), None],
            FlowNode::Wait {
                then, on_timeout, ..
            } => [Some(("then", *then)), Some(("on_timeout", *on_timeout))],
            FlowNode::Branch {
                then, otherwise, ..
            } => [Some(("then", *then)), Some(("otherwise", *otherwise))],
            FlowNode::Finish => [None, None],
        }
    }

    /// Which nodes execution can arrive at, starting at node 0.
    fn reachable_from_start(&self) -> Vec<bool> {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![0usize];
        while let Some(index) = stack.pop() {
            let Some(node) = self.nodes.get(index) else {
                continue;
            };
            if seen[index] {
                continue;
            }
            seen[index] = true;
            for (_, target) in Self::successors(node).into_iter().flatten() {
                stack.push(usize::from(target));
            }
        }
        seen
    }

    /// One cycle reachable from node 0, as the path that closes it.
    ///
    /// Returns the nodes from the repeated one round to itself, so the
    /// diagnostic can print the loop an author has to break rather than just
    /// asserting that one exists.
    fn first_cycle(&self) -> Option<Vec<usize>> {
        #[derive(Clone, Copy, PartialEq)]
        enum Mark {
            New,
            OnPath,
            Done,
        }
        let mut mark = vec![Mark::New; self.nodes.len()];
        let mut path: Vec<usize> = Vec::new();
        // Explicit stack of `(node, which successor to try next)`, so a deep
        // chain cannot overflow the call stack.
        let mut stack: Vec<(usize, usize)> = vec![(0, 0)];
        mark[0] = Mark::OnPath;
        path.push(0);
        while let Some((index, edge)) = stack.pop() {
            let Some(node) = self.nodes.get(index) else {
                continue;
            };
            let next = Self::successors(node)
                .into_iter()
                .flatten()
                .nth(edge)
                .map(|(_, target)| usize::from(target))
                .filter(|target| *target < self.nodes.len());
            match next {
                Some(target) => {
                    stack.push((index, edge + 1));
                    match mark[target] {
                        Mark::OnPath => {
                            let start = path
                                .iter()
                                .position(|node| *node == target)
                                .expect("a node marked on-path is on the path");
                            let mut cycle = path[start..].to_vec();
                            cycle.push(target);
                            return Some(cycle);
                        }
                        Mark::Done => {}
                        Mark::New => {
                            mark[target] = Mark::OnPath;
                            path.push(target);
                            stack.push((target, 0));
                        }
                    }
                }
                None => {
                    mark[index] = Mark::Done;
                    if path.last() == Some(&index) {
                        path.pop();
                    }
                }
            }
        }
        None
    }

    /// Can execution starting at node 0 arrive at a [`FlowNode::Finish`]?
    fn reaches_finish(&self) -> bool {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![0usize];
        while let Some(index) = stack.pop() {
            let Some(node) = self.nodes.get(index) else {
                continue;
            };
            if seen[index] {
                continue;
            }
            seen[index] = true;
            if matches!(node, FlowNode::Finish) {
                return true;
            }
            for (_, target) in Self::successors(node).into_iter().flatten() {
                stack.push(usize::from(target));
            }
        }
        false
    }
}

/// A source clip phase (`0..=1`) read from a prepared move
/// ([`MoveSpec::clip_phase_at`]), never a move time. An authored per-frame
/// track selects `floor(phase * frame_count)`.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct ClipPhase(f32);

impl ClipPhase {
    /// A phase stated directly (a fixture, or a reader with no move).
    pub fn new(phase: f32) -> Self {
        Self(phase)
    }

    pub fn get(self) -> f32 {
        self.0
    }
}

/// One ability activation: a clip binding plus the full gameplay meaning of
/// the ability on one timeline. The move timeline is authoritative for both
/// gameplay and presentation — windows advance on the owner's proper time
/// and the bound clip is sampled by normalized move phase.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveSpec {
    /// Stable move id (`"jab"`, `"tilt_up"`, `"sandbag_swat"`).
    pub id: String,
    /// Optional player-facing label. [`MoveSpec::display`] title-cases
    /// [`Self::id`] when absent. Shared move prefabs therefore share this label.
    #[serde(default)]
    pub display_name: Option<String>,
    pub clip: ClipBinding,
    /// Total move time, seconds of the owner's proper time.
    pub duration_s: f32,
    pub windows: Vec<MoveWindow>,
    #[serde(default)]
    pub events: Vec<MoveEvent>,
    #[serde(default)]
    pub gates: MoveGates,
    /// A one-shot body-local velocity add applied when the move is triggered:
    /// the move's self-motion (a jab's lunge, a dash-attack's slide, a
    /// back-air's drift). `(+x = facing, +y = gravity-down)`; the runtime
    /// mirrors x by facing and rotates it into the owner's gravity frame.
    /// `None` is no self-motion.
    #[serde(default)]
    pub start_impulse: Option<(f32, f32)>,
    /// Smash-charge payoff: the multiplier a fully charged release applies to
    /// this move's damage and knockback. The applied scale interpolates
    /// `1.0 → charge_mult` by the charge fraction at release. The field
    /// defaults to `1.0`. Moveset preparation sets the usual payoff for an
    /// ordinary smash with no charge settings.
    #[serde(default = "default_charge_mult")]
    pub charge_mult: f32,
    /// How a chargeable use of this move holds and releases its charge.
    ///
    /// `None` = the derived policy: the hold sits a fraction into the leading
    /// Startup window and lasts [`MoveChargeSpec::DEFAULT_MAX_HOLD_S`].
    /// Authoring one is how a move differs — a slower windup that pays off
    /// sooner, or a charge that cannot be held at all.
    ///
    /// Authoring one also declares that the move charges. A charged shot needs
    /// this: its payoff is the projectile, and it has no melee volume for
    /// [`Self::charge_mult`] to scale. Either statement counts; see
    /// [`Self::charge_policy`].
    ///
    /// [`Self::charge_gesture`] says which press holds it. A use reached
    /// through another verb is never chargeable.
    #[serde(default)]
    pub move_charge: Option<MoveChargeSpec>,
    /// Which press holds this move's charge.
    ///
    /// A smash attack and a held neutral special both freeze a timeline while
    /// a button is down and release when it comes up. They differ only in the
    /// button, so the move names it.
    ///
    /// The default is [`ChargeGesture::Smash`].
    #[serde(default)]
    pub charge_gesture: ChargeGesture,
    /// The stretch of this move's timeline that repeats while its button is
    /// held (the rapid jab, the drill, the flurry).
    ///
    /// `None` is a move that plays once. The loop belongs to playback: a move
    /// says which of its windows repeat and for how long, and the runtime
    /// treats all of them the same.
    #[serde(default)]
    pub repeat: Option<MoveLoop>,
    /// Landing lag: the recovery this move owes if the body touches down
    /// before the move ended. Seconds of the owner's proper time, spent as a
    /// hard control lock.
    ///
    /// An aerial is a commitment: landing mid-move costs recovery.
    ///
    /// `None`: an aerial that lands is an ordinary landing.
    #[serde(default)]
    pub landing_lag_s: Option<f32>,
    /// Auto-cancel: land after this point in the move and pay no landing lag.
    /// Seconds of proper time from the move's start.
    ///
    /// A move thrown early enough that its dangerous part is over by touchdown
    /// lands clean.
    ///
    /// `None`: no auto-cancel window; [`Self::landing_lag_s`] applies whenever
    /// the move is still running. Ignored if no landing lag is authored.
    #[serde(default)]
    pub autocancel_after_s: Option<f32>,
    /// How many times a second this move mirrors the body's drawn sprite while
    /// it plays: a cheap spin.
    ///
    /// Presentation only. It flips the published pose's facing. The body's own
    /// `facing` is unchanged, so hitboxes, launch directions and facing rules
    /// are not affected.
    ///
    /// This is a deliberate placeholder until real rotation art exists.
    ///
    /// `None` (and zero): drawn normally.
    #[serde(default)]
    pub sprite_spin_hz: Option<f32>,
    /// The held item this move brandishes while it plays.
    ///
    /// A draw-and-swing move ("he pulls the gun-sword out and fires it") is one
    /// move, not an equip plus a shot. The item is worn for as long as the
    /// move's clock runs. Then the body's previous item comes back.
    ///
    /// It is not a pickup. Nothing enters or leaves an inventory, and the item
    /// cannot be dropped or thrown. The brandish remembers what it displaced
    /// and restores exactly that.
    ///
    /// `None` for almost every move.
    #[serde(default)]
    pub equips: Option<String>,
    /// The damage of the shot this move fires (its [`MoveEventKind::Ranged`]
    /// beat), in this table's game. The weapon states its damage in the game
    /// it was made for; a table played in another game states its own here
    /// (a borrow's `damage`, a facet's `move_damage`). A charge scales it as
    /// it scales the weapon's own.
    ///
    /// `None`: the weapon's own damage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_damage: Option<i32>,
    /// What happens next, based on what happened before; see
    /// [`TechniqueFlow`].
    ///
    /// `None` for a move whose meaning is its timeline. A flow does not replace
    /// the timeline: windows open, volumes live and events fire as usual. The
    /// flow runs beside them.
    #[serde(default)]
    pub flow: Option<TechniqueFlow>,
    /// The beats a player can press on while this move plays; see
    /// [`MoveBeats`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beats: Option<MoveBeats>,
    /// Where this move's selected seconds fall on its source motion, when
    /// preparation retimed it (a ruleset's `move_timing`). The windows,
    /// events and duration above are already in selected seconds; the clip,
    /// rig and landmarks were drawn against the source timeline, so
    /// [`Self::phase_at`] samples them through this map.
    ///
    /// `None`: the move plays at its source timing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_motion: Option<SourceMotionMap>,
}

/// A monotone piecewise-linear map from a retimed move's selected seconds to
/// its source motion's seconds, kept by preparation.
///
/// Each knot is `[selected_s, source_s]`. The first is `[0, 0]`, and both
/// coordinates never decrease. Past the last knot, the source time is the
/// last knot's. A source span given no selected time (two knots at one
/// selected instant) has no inverse: the clip goes to the span's end at that
/// instant, and never shows the frames between.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceMotionMap {
    pub knots: Vec<[f32; 2]>,
}

impl SourceMotionMap {
    /// The map of a move retimed by `outer`, whose knots take its new
    /// selected seconds to the seconds of the move it was made from, which
    /// may itself be retimed (`prior`). The result goes to source seconds,
    /// exactly: it keeps the knots of both maps.
    pub fn retimed(outer: &[[f32; 2]], prior: Option<&SourceMotionMap>) -> SourceMotionMap {
        let inner = |at: f32| prior.map_or(at, |map| map.source_s(at));
        let mut knots: Vec<[f32; 2]> = outer.iter().map(|&[selected, at]| [selected, inner(at)]).collect();
        if let Some(prior) = prior {
            for &[at, source] in &prior.knots {
                // The new selected instant at which the old move reached `at`.
                for pair in outer.windows(2) {
                    let ([s0, i0], [s1, i1]) = (pair[0], pair[1]);
                    if i1 > i0 && at > i0 && at < i1 {
                        knots.push([s0 + (s1 - s0) * (at - i0) / (i1 - i0), source]);
                        break;
                    }
                }
            }
        }
        knots.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        knots.dedup();
        SourceMotionMap { knots }
    }

    /// The source seconds at selected seconds `selected`.
    pub fn source_s(&self, selected: f32) -> f32 {
        let Some(first) = self.knots.first() else {
            return selected;
        };
        if selected <= first[0] {
            return first[1];
        }
        for pair in self.knots.windows(2) {
            let ([s0, r0], [s1, r1]) = (pair[0], pair[1]);
            if selected <= s1 {
                return if s1 > s0 { r0 + (r1 - r0) * (selected - s0) / (s1 - s0) } else { r1 };
            }
        }
        self.knots.last().map_or(selected, |last| last[1])
    }
}

/// Serde default for [`MoveSpec::charge_mult`]: the multiplicative
/// identity, so every existing move is unscaled (parity).
fn default_charge_mult() -> f32 {
    1.0
}

/// A timed-press skill shot: a move that plays by itself and pays more for an
/// Attack or Special press on each of its beats.
///
/// A press inside a beat's window plays it, and its effect fires on that
/// tick. A press just before the window spoils the beat, so mashing does not
/// play a riff. From the first beat's guard to the last beat's end the press
/// belongs to the riff: it is not buffered as the next action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveBeats {
    /// How far from a beat a press may be, each way, in seconds of the move.
    pub window_s: f32,
    /// How far before a beat's window a press spoils it, in seconds.
    pub guard_s: f32,
    /// In time order, at most [`MoveBeats::MAX`].
    pub beats: Vec<MoveBeat>,
}

/// One beat of a [`MoveBeats`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveBeat {
    /// Seconds from the move's start.
    pub at_s: f32,
    /// The lane it is drawn in. Any press plays any lane.
    #[serde(default)]
    pub lane: u8,
    /// What a press on the beat does.
    pub on_time: EffectRef,
    /// The sound of a press on the beat.
    #[serde(default)]
    pub cue: Option<String>,
}

/// What a press did to a [`MoveBeats`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatPress {
    /// The press played this beat.
    Played(usize),
    /// The press came too early and this beat is lost.
    Spoiled(usize),
}

impl MoveBeats {
    /// The width of the bit set a playback keeps its beats in.
    pub const MAX: usize = 16;

    /// What a press at `t` does, when the beats in `judged` are over.
    pub fn press(&self, t: f32, judged: u16) -> Option<BeatPress> {
        let (index, beat) = self
            .beats
            .iter()
            .enumerate()
            .take(Self::MAX)
            .find(|(index, beat)| judged & (1 << index) == 0 && t <= beat.at_s + self.window_s)?;
        let early = beat.at_s - self.window_s - t;
        if early <= 0.0 {
            Some(BeatPress::Played(index))
        } else if early <= self.guard_s {
            Some(BeatPress::Spoiled(index))
        } else {
            None
        }
    }

    /// Does a press at `t` belong to the riff?
    pub fn owns_press(&self, t: f32) -> bool {
        let (Some(first), Some(last)) = (self.beats.first(), self.beats.last()) else {
            return false;
        };
        t >= first.at_s - self.window_s - self.guard_s && t <= last.at_s + self.window_s
    }

    /// Everything wrong with these beats on a move of `duration_s`.
    pub fn problems(&self, duration_s: f32) -> Vec<String> {
        let mut problems = Vec::new();
        if self.beats.is_empty() || self.beats.len() > Self::MAX {
            problems.push(format!("a riff has 1 to {} beats, not {}", Self::MAX, self.beats.len()));
        }
        if !(self.window_s > 0.0) || !(self.guard_s >= 0.0) {
            problems.push("a beat's window must be positive and its guard not negative".to_string());
        }
        if let Some(last) = self.beats.last().filter(|beat| beat.at_s + self.window_s > duration_s) {
            problems.push(format!("the beat at {}s can not be played in a move of {duration_s}s", last.at_s));
        }
        if self.beats.windows(2).any(|pair| pair[1].at_s - pair[0].at_s < 2.0 * self.window_s) {
            problems.push("two beats are out of order, or so near that their windows meet".to_string());
        }
        problems
    }
}

/// The stretch of a move that repeats while its button is held.
///
/// Authored in the move's own proper time, like every other clock on a
/// [`MoveSpec`]. The loop runs while the button stays down and ends on the
/// release or at [`Self::max_s`], whichever comes first; what the move authors
/// release or at [`Self::max_s`], whichever comes first. What the move
/// authors after [`Self::to_s`] is the finisher the loop exits into, so a
/// flurry that ends in a launcher is one timeline.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MoveLoop {
    /// Where the clock jumps back to.
    pub from_s: f32,
    /// Where it jumps back from.
    pub to_s: f32,
    /// The longest the loop may run before it exits on its own, in seconds of
    /// looped time. A flurry nobody can end is a stall.
    pub max_s: f32,
}

impl MoveLoop {
    /// Is this loop authored coherently — a non-empty stretch with an end?
    pub fn is_live(&self) -> bool {
        self.to_s > self.from_s && self.max_s > 0.0
    }
}

/// How a chargeable move holds: where on its own timeline the charge waits,
/// and how long it may wait before it fires itself.
///
/// Both values are seconds of the owner's proper time, like every clock on a
/// [`MoveSpec`]: a dilated fighter charges as slowly as it swings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MoveChargeSpec {
    /// The instant the timeline freezes while Attack is held.
    pub hold_at_s: f32,
    /// The longest that freeze may last. Reaching it releases the move whether
    /// or not the button is still down, unless [`Self::stores`]. The
    /// auto-release stops a held smash from being a stall.
    pub max_hold_s: f32,
    /// Does a charge survive an interruption and resume on the next use?
    ///
    /// This is the stored shot (the neutral-B charge shot of the genre).
    ///
    /// `true` changes two things:
    ///
    /// - Reaching [`Self::max_hold_s`] does not fire the move. A full charge
    ///   stays loaded until the button comes up or the move is interrupted.
    /// - A use interrupted while still charging banks its charge, and the next
    ///   use of the same move resumes from there.
    ///
    /// Firing consumes the charge; nothing else refunds it. The bank is keyed
    /// by move id, so a stored charge cannot come out of a different move.
    ///
    /// The default is `false` (every smash).
    #[serde(default)]
    pub stores: bool,
    /// Does the freeze root the body?
    ///
    /// `true` for every smash: a charging fighter must not walk or move.
    ///
    /// It is a property of the policy, not of charging. The Performer's
    /// trapdoor freezes its timeline through this mechanic, and the held beat
    /// is travel: she steers under the stage. Rooting that freeze would
    /// remove the move. So each use states its choice.
    ///
    /// The default is `true`.
    #[serde(default = "charge_roots_by_default")]
    pub roots: bool,
    /// What keeps the freeze: the button, or the move.
    #[serde(default)]
    pub sustain: ChargeSustain,
}

/// What holds a frozen timeline frozen.
///
/// One mechanic, two shapes. A charge freezes the timeline and resumes it
/// later; what differs is what decides "later". A smash stays frozen while the
/// button is held; release it and it swings.
///
/// The Performer's trapdoor is the other shape. The held beat is about one
/// second of travel under the stage, which the player can cut short with a new
/// press. The player does not hold the button while steering, so a
/// hold-to-sustain freeze would end after a few ticks.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum ChargeSustain {
    /// The button stays down, and releasing it resumes the move. Every smash,
    /// and the default.
    #[default]
    WhileHeld,
    /// The freeze holds itself, up to the maximum, and a new press ends it.
    UntilPressedAgain,
}

/// Which press holds a move's charge.
///
/// A charge is one mechanic (freeze the timeline while a button is down,
/// release when it comes up) bound to two different buttons. The move says
/// which; the runtime treats both the same.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum ChargeGesture {
    /// The smash gesture. Every smash attack, and the default.
    #[default]
    Smash,
    /// The special press that started the move (the held neutral-B).
    Special,
}

impl MoveChargeSpec {
    /// A full charge takes one second (60 frames at 60Hz). A move that wants a
    /// different commitment authors its own policy.
    pub const DEFAULT_MAX_HOLD_S: f32 = 1.0;

    /// Is this policy capable of holding at all? A zero (or negative) maximum
    /// is how a move says "this smash does not charge".
    pub fn holds(&self) -> bool {
        self.max_hold_s > 0.0
    }

    /// The fraction of a full charge `held_s` of hold time buys, `0..=1`.
    pub fn fraction_for(&self, held_s: f32) -> f32 {
        if self.max_hold_s <= 0.0 {
            return 0.0;
        }
        (held_s / self.max_hold_s).clamp(0.0, 1.0)
    }
}

/// Serde default for [`MoveChargeSpec::roots`]: a charge roots its body, which
/// is what every policy authored before the field meant.
fn charge_roots_by_default() -> bool {
    true
}

/// Serde default for [`MoveEventKind::Vfx::scale`]: the presentation default
/// size, so every effect authored before the field existed draws exactly as it
/// did.
fn default_vfx_scale() -> f32 {
    1.0
}

/// Serde default for [`MoveWindow::motion_scale`]: the multiplicative
/// identity, so every existing window leaves steering untouched (parity).
fn default_motion_scale() -> f32 {
    1.0
}


impl MoveSpec {
    /// When its strike opens: the start of its first Active window, or `0.0`
    /// for a move with none.
    pub fn strike_start_s(&self) -> f32 {
        self.windows
            .iter()
            .find(|w| matches!(w.tag, WindowTag::Active))
            .map_or(0.0, |w| w.start_s)
    }
}

impl MoveSpec {
    /// Every authored [`EffectRef`] this move carries, with the path it sits on.
    ///
    /// Every authored [`EffectRef`] this move carries, with the path it sits on.
    ///
    /// A move names techniques from five places: a volume's `on_hit`, a
    /// window's `sustain_effect`, a timeline event's `Effect`, and a flow
    /// node's `Emit`, and a beat's `on_time`. Validators must see all of them.
    ///
    /// Every level destructures without `..`, so a new field on [`MoveSpec`],
    /// [`MoveWindow`], [`HitVolume`] or [`MoveEventKind`] is a compile error
    /// here. The author of the field must then decide whether it can carry a
    /// technique.
    ///
    /// This walks the expanded move (after prefab expansion and authoring
    /// overrides), so an override that adds a reference is covered.
    pub fn effect_refs(&self) -> Vec<(EffectSite, &EffectRef)> {
        let MoveSpec {
            id: _,
            display_name: _,
            clip: _,
            duration_s: _,
            windows,
            events,
            gates: _,
            start_impulse: _,
            charge_mult: _,
            move_charge: _,
            charge_gesture: _,
            repeat: _,
            landing_lag_s: _,
            autocancel_after_s: _,
            sprite_spin_hz: _,
            equips: _,
            shot_damage: _,
            flow,
            beats,
            // A time map names no technique.
            source_motion: _,
        } = self;
        let mut found: Vec<(EffectSite, &EffectRef)> = Vec::new();
        for (window, w) in windows.iter().enumerate() {
            let MoveWindow {
                start_s: _,
                end_s: _,
                tag: _,
                volumes,
                motion_scale: _,
                sustain_effect,
            } = w;
            for (volume, v) in volumes.iter().enumerate() {
                let HitVolume {
                    shape: _,
                    damage: _,
                    knockback: _,
                    properties: _,
                    knockback_growth: _,
                    launch_dir: _,
                    reaction: _,
                    // A status is hit data, not a technique.
                    status: _,
                    on_hit,
                    vfx: _,
                    depicted_by_owner: _,
                    // Where geometry comes from names no technique.
                    geometry: _,
                    hit_sfx: _,
                    guard: _,
                } = v;
                if let Some(effect) = on_hit {
                    found.push((EffectSite::VolumeOnHit { window, volume }, effect));
                }
            }
            if let Some(effect) = sustain_effect {
                found.push((EffectSite::WindowSustain { window }, effect));
            }
        }
        for (event, e) in events.iter().enumerate() {
            let MoveEvent { at_s: _, kind } = e;
            // Exhaustive on purpose: a `_ => {}` arm would silently admit a
            // future variant that names a technique.
            match kind {
                MoveEventKind::Effect(effect) => {
                    found.push((EffectSite::Event { event }, effect));
                }
                MoveEventKind::Vfx { .. }
                | MoveEventKind::Sfx { .. }
                | MoveEventKind::Ranged
                | MoveEventKind::Impulse { .. }
                | MoveEventKind::TurnAround
                | MoveEventKind::ReleaseGrip
                | MoveEventKind::Dissolve { .. }
                | MoveEventKind::GravityModifier { .. }
                | MoveEventKind::HoldVelocity { .. } => {}
            }
        }
        if let Some(TechniqueFlow { nodes }) = flow {
            for (node, n) in nodes.iter().enumerate() {
                match n {
                    FlowNode::Emit { effect, then: _ } => {
                        found.push((EffectSite::FlowEmit { node }, effect));
                    }
                    FlowNode::Wait { .. } | FlowNode::Branch { .. } | FlowNode::Finish => {}
                }
            }
        }
        for (beat, b) in beats.iter().flat_map(|beats| beats.beats.iter().enumerate()) {
            found.push((EffectSite::Beat { beat }, &b.on_time));
        }
        found
    }

    /// The player-facing label for this move, used by the action scheme to
    /// name the slot: the authored [`Self::display_name`], else a title-cased
    /// `id` (`"sandbag_swat"` → `"Sandbag Swat"`).
    pub fn display(&self) -> String {
        self.display_name
            .clone()
            .unwrap_or_else(|| crate::action_scheme::title_case_id(&self.id))
    }

    /// Validate this move's presentation event ids, so a typo fails at load
    /// and not as a silent missing sound or effect. `vfx_known` is the
    /// injected cosmetic-vfx vocabulary; this crate does not depend on
    /// presentation. Pass `ambition_sprite_sheet::fx::is_authored_effect`,
    /// which reads the shipped FX sheets' baked manifests (pure; no App, no
    /// loaded assets). Returns one problem per bad id:
    /// - a `Vfx { effect }` whose id is not in the cosmetic vocabulary, and
    /// - a `Sfx { cue }` with an empty cue (a blank cue resolves to silence).
    /// An empty result means the presentation is resolvable.
    pub fn presentation_problems(&self, vfx_known: impl Fn(&str) -> bool) -> Vec<String> {
        let mut problems = Vec::new();
        for effect in self.vfx_effects() {
            if !vfx_known(effect) {
                problems.push(format!(
                    "move '{}': Vfx event names unknown cosmetic effect '{}' (no \
                     shipped FX spritesheet has a row by that name)",
                    self.id, effect
                ));
            }
        }
        for ev in &self.events {
            match &ev.kind {
                MoveEventKind::Sfx { cue } if cue.is_empty() => {
                    problems.push(format!(
                        "move '{}': Sfx event has an empty cue (resolves to silence)",
                        self.id
                    ));
                }
                _ => {}
            }
        }
        problems
    }

    /// Every cosmetic effect this move can fire, by name. The install-time
    /// validator and the runtime FX demand both read this (a character-owned
    /// FX sheet is decoded when a realized moveset names one of its rows). Add
    /// any new place a move names an effect here.
    pub fn vfx_effects(&self) -> impl Iterator<Item = &str> {
        self.events.iter().filter_map(|ev| match &ev.kind {
            MoveEventKind::Vfx { effect, by_form, .. } => Some(
                std::iter::once(effect.as_str()).chain(by_form.values().map(String::as_str))
            ),
            _ => None,
        }).flatten()
    }

    /// Does a window the predicate accepts cover proper-time `t`?
    ///
    /// Every defensive window uses this: an authored [`WindowTag::Invuln`] or
    /// [`WindowTag::Armor`] is in force for exactly its span, on the owner's
    /// clock.
    pub fn tagged_window_covers(&self, t: f32, want: fn(&WindowTag) -> bool) -> bool {
        self.windows
            .iter()
            .any(|w| want(&w.tag) && w.start_s <= t && t < w.end_s)
    }

    /// Every window tag in force at proper-time `t`, in authored order.
    ///
    /// Use this, not [`Self::tagged_window_covers`], when the tag carries a
    /// value the caller needs (for example `ArmorUnder`'s threshold).
    pub fn tagged_windows_covering(&self, t: f32) -> impl Iterator<Item = &WindowTag> {
        self.windows
            .iter()
            .filter(move |w| w.start_s <= t && t < w.end_s)
            .map(|w| &w.tag)
    }

    /// The successors this move's live cancel window names at proper-time `t`,
    /// in authored order.
    ///
    /// A `Cancelable` window with `into: ["jab2"]` permits jab2 and also
    /// nominates it. A follow-up press inside that window takes the
    /// nomination and does not restart the playing move. This is a jab chain.
    ///
    /// `press` selects a follow-up: `None` for an undirected one, and
    /// `Some(dir)` for a directed one. Only the windows authored for
    /// that follow-up nominate (`WindowTag::Cancelable::press`).
    pub fn cancel_successors(
        &self,
        t: f32,
        contact: MoveContact,
        press: Option<AttackDir>,
    ) -> impl Iterator<Item = &str> {
        self.windows
            .iter()
            .filter(move |w| w.start_s <= t && t < w.end_s)
            .filter_map(move |w| match &w.tag {
                WindowTag::Cancelable { into, condition, press: answers } => {
                    (*answers == press && condition.permits(contact)).then_some(into)
                }
                _ => None,
            })
            .flatten()
            .map(String::as_str)
    }

    /// The windows carrying `tag`, in declaration order.
    pub fn windows_tagged(
        &self,
        want: fn(&WindowTag) -> bool,
    ) -> impl Iterator<Item = &MoveWindow> {
        self.windows.iter().filter(move |w| want(&w.tag))
    }

    /// The steering-intent scale in force at proper-time `t`: the minimum
    /// [`MoveWindow::motion_scale`] among the windows that contain `t`, and
    /// `1.0` outside every window. The body integrator multiplies the
    /// controller's steering intent by this each tick, so the motion lock
    /// binds every controller of the body.
    pub fn motion_scale_at(&self, t: f32) -> f32 {
        self.windows
            .iter()
            .filter(|w| w.start_s <= t && t < w.end_s)
            .map(|w| w.motion_scale.clamp(0.0, 1.0))
            .fold(1.0, f32::min)
    }

    /// The active hit volumes at proper-time `t` seconds into the move.
    pub fn active_volumes_at(&self, t: f32) -> impl Iterator<Item = &HitVolume> {
        self.windows
            .iter()
            .filter(move |w| matches!(w.tag, WindowTag::Active) && w.start_s <= t && t < w.end_s)
            .flat_map(|w| w.volumes.iter())
    }

    /// The source clip phase at selected move time `t` ([`Self::phase_at`]),
    /// as the one coordinate an authored per-frame track is sampled by
    /// across crates: the live strike and the brain's forecast both ask the
    /// prepared move for it, so neither can pass seconds where a phase is
    /// meant (CLIP3).
    pub fn clip_phase_at(&self, t: f32) -> ClipPhase {
        ClipPhase(self.phase_at(t))
    }

    /// Normalized phase (`0..=1`) at proper-time `t`. Presentation samples the
    /// bound clip by this.
    ///
    /// A retimed move samples its source motion: `t` and the pictured end are
    /// both taken to source seconds through [`Self::source_motion`], so the
    /// clip shows the source frame of each selected beat (its strike at the
    /// selected first Active instant).
    pub fn phase_at(&self, t: f32) -> f32 {
        let pictured = self.pictured_s();
        if pictured <= 0.0 {
            return 1.0;
        }
        match &self.source_motion {
            None => (t / pictured).clamp(0.0, 1.0),
            Some(map) => {
                let end = map.source_s(pictured);
                if end <= 0.0 {
                    return 1.0;
                }
                (map.source_s(t) / end).clamp(0.0, 1.0)
            }
        }
    }

    /// The seconds of the move that its row shows: to its first
    /// [`WindowTag::Settled`] window, or all of it.
    pub fn pictured_s(&self) -> f32 {
        self.windows
            .iter()
            .filter(|w| matches!(w.tag, WindowTag::Settled))
            .map(|w| w.start_s)
            .fold(self.duration_s, f32::min)
    }

    /// Is the move's row the picture of the upper body only at `t`? See
    /// [`WindowTag::UpperBody`].
    pub fn upper_body_at(&self, t: f32) -> bool {
        self.tagged_window_covers(t, |tag| matches!(tag, WindowTag::UpperBody))
    }

    /// Is the move's picture over at `t`? See [`WindowTag::Settled`].
    pub fn settled_at(&self, t: f32) -> bool {
        t >= self.pictured_s() && self.pictured_s() < self.duration_s
    }

    /// Where a charge freezes when the move authors no policy of its own: a
    /// fraction into the leading Startup window, and never at or past the first
    /// Active instant.
    ///
    /// The clamp is the invariant, not a defensive check. A move may author a
    /// zero-width Startup, lay Active before Startup ends, or have no Startup.
    /// In each case the first live volume is the line the freeze must not
    /// cross.
    fn derived_charge_hold_at_s(&self) -> f32 {
        let leading = self
            .windows
            .iter()
            .find(|w| matches!(w.tag, WindowTag::Startup));
        let Some(leading) = leading else {
            // No windup to hold inside: freeze at the move's first instant.
            return 0.0;
        };
        let pose = leading.start_s + (leading.end_s - leading.start_s) * CHARGE_POSE_FRACTION;
        let Some(first_active) = self.first_active_s() else {
            return pose.max(0.0);
        };
        // Strictly before: a freeze on the first Active instant is a defect.
        pose.clamp(0.0, (first_active - CHARGE_POSE_EPSILON_S).max(0.0))
    }

    fn first_active_s(&self) -> Option<f32> {
        self.windows_tagged(|tag| matches!(tag, WindowTag::Active))
            .map(|window| window.start_s)
            .reduce(f32::min)
    }

    /// The charge policy a smash-gesture use of this move plays under, or
    /// `None` when this move does not charge.
    ///
    /// The derived hold point comes from the timeline the move already
    /// authors, so every fighter with a charge multiplier is chargeable
    /// without moveset changes.
    pub fn charge_policy(&self) -> Option<MoveChargeSpec> {
        // Either payoff says this move charges. A charged shot pays in the
        // projectile it releases and has no melee volume for
        // `charge_mult` to scale, so an explicit `move_charge` is its
        // own statement of intent.
        let Some(policy) = self.move_charge.or_else(|| {
            (self.charge_mult > 1.0).then_some(MoveChargeSpec {
                // The charge pose is in the windup, not at the hitbox: a
                // charged smash freezes in its windup and releases into the
                // swing.
                //
                // Active membership is `start_s <= t < end_s`, and smash
                // authoring usually puts Active right after Startup. A freeze
                // at Startup's `end_s` would hold a charge with a live strike
                // volume spawned. So the hold sits a fraction into the windup,
                // strictly before the first Active window. The rest of the
                // windup plays on release.
                hold_at_s: self.derived_charge_hold_at_s(),
                max_hold_s: MoveChargeSpec::DEFAULT_MAX_HOLD_S,
                // A derived policy never stores. A smash charge is a
                // commitment inside one swing; a stored charge must be
                // authored.
                stores: false,
                roots: true,
                sustain: ChargeSustain::WhileHeld,
            })
        }) else {
            return None;
        };
        policy.holds().then_some(policy)
    }

    /// May this move, at proper-time `t` with the given contact, be canceled
    /// into a candidate that answers to any of `names`? The caller supplies
    /// every name the candidate answers to: its verb (`"attack"`,
    /// `"special"`, `"ranged"`), its resolved move id, and its classes
    /// (`"any_attack"` for the attack family; `"jump"`/`"dash"` for the
    /// locomotion escapes). An authored `into` entry matches any of them. A
    /// move with no `Cancelable` window refuses everything.
    pub fn cancel_permits(&self, t: f32, contact: MoveContact, names: &[&str]) -> bool {
        self.windows.iter().any(|w| match &w.tag {
            WindowTag::Cancelable { into, condition, .. } => {
                w.start_s <= t
                    && t < w.end_s
                    && condition.permits(contact)
                    && into.iter().any(|entry| names.contains(&entry.as_str()))
            }
            _ => false,
        })
    }

    /// A capture can have a startup and an active window without a strike volume.
    pub fn attempts_capture(&self) -> bool {
        self.windows.iter().any(|window| {
            window.tag == WindowTag::Active && window.sustain_effect.as_ref()
                .is_some_and(|effect| effect.key == smash_capture::CAPTURE_ATTEMPT)
        })
    }

    fn active_captures(&self) -> impl Iterator<Item = crate::smash_capture::CaptureAttemptParams> + '_ {
        self.windows
            .iter()
            .filter(|w| matches!(w.tag, WindowTag::Active))
            .filter_map(MoveWindow::capture)
    }

    /// The farthest body-local +x edge of an active strike or capture.
    /// Windboxes and spawned hazards do not extend this reach.
    pub fn strike_reach(&self) -> f32 {
        self.strike_bounds().far_side
    }

    /// The reach of the authored contact regions in body-local axes.
    pub fn strike_bounds(&self) -> StrikeReach {
        let (near, far, up, down) = self.windows
            .iter()
            .filter(|w| matches!(w.tag, WindowTag::Active))
            .flat_map(|w| &w.volumes)
            .filter(|v| v.can_hit())
            .fold((f32::INFINITY, 0.0_f32, 0.0_f32, 0.0_f32), |(near, far, up, down), volume| {
                let bounds = volume.shape.coverage_box();
                let inside = if volume.geometry.is_moveset() { bounds.min.0 } else { 0.0 };
                (near.min(inside), far.max(bounds.max.0), up.max(-bounds.min.1), down.max(bounds.max.1))
            });
        let mut reach = StrikeReach { near_side: near.max(0.0), far_side: far, up, down };
        if !near.is_finite() {
            reach.near_side = 0.0;
        }
        for capture in self.active_captures() {
            let (min, _) = capture.coverage();
            reach.near_side = 0.0;
            reach.far_side = reach.far_side.max(capture.reach_x());
            reach.up = reach.up.max(-min.1);
        }
        reach
    }

    /// Time until the first active hit, capture, or sustained hazard.
    /// A hitless move uses its full duration. A counter stance is not a hit.
    pub fn startup_s(&self) -> f32 {
        self.windows.iter()
            .filter(|window| matches!(window.tag, WindowTag::Active)
                && (!window.volumes.is_empty() || window.sustain_effect.as_ref().is_some_and(|effect| {
                    effect.key == crate::smash_capture::CAPTURE_ATTEMPT || crate::hazard::hazard_of(effect).is_some()
                })))
            .map(|window| window.start_s)
            .reduce(f32::min)
            .unwrap_or(self.duration_s)
    }

    /// Derive this move's frame data: the startup / active / recovery /
    /// cancel windows and the strike's reach. A pure derivation from
    /// `windows` + `duration_s`, with no stored state. The fighter brain
    /// reads it to time punishes and spacing; the boss validator reads it to
    /// check telegraph/recovery budgets. All times are proper-time seconds.
    pub fn frame_data(&self) -> MoveFrameData {
        let active_spans: Vec<(f32, f32)> = self
            .windows
            .iter()
            .filter(|w| matches!(w.tag, WindowTag::Active))
            .map(|w| (w.start_s, w.end_s))
            .collect();
        let cancel_windows: Vec<CancelWindow> = self
            .windows
            .iter()
            .filter_map(|w| match &w.tag {
                WindowTag::Cancelable { into, condition, .. } => Some(CancelWindow {
                    start_s: w.start_s,
                    end_s: w.end_s,
                    into: into.clone(),
                    condition: *condition,
                }),
                _ => None,
            })
            .collect();
        let startup_s = self.startup_s();
        // Recovery = from the last Active edge to the move's end.
        let last_active_end = active_spans.iter().map(|(_, e)| *e).fold(0.0_f32, f32::max);
        let recovery_s = (self.duration_s - last_active_end).max(0.0);
        // A push is not a reach. [`authoring::wake`] requires the push to
        // reach further than the hit, so a union over all Active volumes would
        // report the dust's extent as the move's reach (for example
        // `goblin::dirt_kick` would read as an 82px poke whose hit stops at
        // 48px). A brain then presses the push move from a range where it
        // cannot hit, and the push holds that range open. So hittable volumes
        // and [`VolumeReaction::Windbox`] volumes are separate fields.
        let hittable = HitVolume::can_hit;
        let active_volumes = || {
            self.windows
                .iter()
                .filter(|w| matches!(w.tag, WindowTag::Active))
                .flat_map(|w| w.volumes.iter())
        };
        let box_of = |v: &HitVolume| v.shape.coverage_box();
        // A capture is a reach, and it is not in `volumes`.
        // [`smash_capture::CAPTURE_ATTEMPT`] sustains on an Active window's
        // `sustain_effect`. Without this, a grab has no region, and an option
        // scorer reads `coverage: None` as "this move cannot miss". The
        // derivation is here, where the params and key are declared, so a
        // command grab on an ordinary attack verb gets the same answer as the
        // neutral grab.
        let captures = self.attempts_capture();
        let authored = |_: &MoveWindow, v: &HitVolume| Some(box_of(v));
        let contact_regions: std::sync::Arc<[MoveContactRegion]> = self.windows.iter()
            .flat_map(|w| w.contact_regions(&authored)).collect();
        let coverage = contact_regions.iter().map(|region| region.bounds).reduce(MoveCoverage::union);
        let push_coverage = active_volumes().filter(|v| !hittable(v)).map(box_of)
            .reduce(MoveCoverage::union);
        // A shield does not stop a grab, nor a strike the move authors as
        // unblockable (`VolumeGuard::Unblockable`, S0.3): the planner reads
        // the same fact the guard does. A ruleset can still set it for an
        // unblockable this code cannot recognize.
        let ignores_guard = captures
            || active_volumes().any(|v| hittable(v) && v.guard == VolumeGuard::Unblockable);
        // Reach through something the move spawns: see [`hazard_of`]. Ask
        // every authored effect, one-shot events and window sustains alike,
        // because a technique may use either.
        let hazard = self
            .events
            .iter()
            .filter_map(|event| match &event.kind {
                MoveEventKind::Effect(effect) => Some(effect),
                _ => None,
            })
            .chain(self.windows.iter().filter_map(|w| w.sustain_effect.as_ref()))
            .filter_map(hazard_of)
            .chain(self.events.iter().filter_map(|event| {
                matches!(event.kind, MoveEventKind::Ranged)
                    .then_some(MoveHazard::OwnersRangedAction)
            }))
            // A `SustainedAuthority` summon is not a hazard. Recovery authority
            // answers "what movement does this give me"; hazard reach answers
            // "what can this do to them". Example: the admiral's shark is a
            // hitless mobility special, and its `reach` is travel distance.
            // A summon that also threatens must state that as an effect. The
            // travel half is read by [`RecoveryRoute::carry`] on the motion
            // road (see `brain::fighter::options::motion_options`).
            //
            // If a move has two hazards, the farthest-reaching one wins. No
            // shipped move has two; a list would be the general answer.
            .max_by(|a, b| a.reach().total_cmp(&b.reach()));
        // When the threat goes live. This is not `startup_s` for a move that
        // reaches through something it spawns: `startup_s` falls back to the
        // whole duration when there is no Active window, which is the shape
        // of every projectile move. (Example: `polygon_projectile_charge_shot`
        // fires at 0.26s but has `startup_s` 0.58s.) A consumer that leads a
        // moving target by `startup_s` then aims past it.
        //
        // Each threatening road reports its own time: an Active window opens
        // at its `start_s`, a `Ranged` trigger and a hazardous `Effect` fire
        // at their event `at_s`, and a sustained hazard is live for its
        // window. `None` means the move offers the opponent nothing (the same
        // set as `hazard.is_none() && coverage.is_none() &&
        // push_coverage.is_none()`).
        let threat_live_at_s = (coverage.is_some() || push_coverage.is_some())
            .then_some(startup_s)
            .into_iter()
            .chain(self.events.iter().filter_map(|event| match &event.kind {
                MoveEventKind::Ranged => Some(event.at_s),
                MoveEventKind::Effect(effect) => hazard_of(effect).map(|_| event.at_s),
                _ => None,
            }))
            .chain(
                self.windows
                    .iter()
                    .filter(|w| matches!(w.tag, WindowTag::Active))
                    .filter(|w| {
                        w.sustain_effect
                            .as_ref()
                            .is_some_and(|effect| hazard_of(effect).is_some())
                    })
                    .map(|w| w.start_s),
            )
            .fold(None::<f32>, |acc, t| {
                Some(acc.map_or(t, |best: f32| best.min(t)))
            });
        // Push direction. It is authored (`launch_dir`), not derived from
        // geometry, because wind blows one way whichever side the victim came
        // from. A scorer can ask whether the push sends the victim toward a
        // blast line. Body-local, `+x` toward facing, the same frame as
        // `push_coverage`. `None` when the move pushes nobody.
        let push_dir = active_volumes()
            .filter(|v| !hittable(v))
            .find_map(|v| v.launch_dir)
            .map(|(x, y)| {
                let len = (x * x + y * y).sqrt();
                if len > 0.0 {
                    (x / len, y / len)
                } else {
                    (0.0, 0.0)
                }
            });
        // Power: the strongest Active volume, derived like `reach`.
        let max_damage = self
            .windows
            .iter()
            .filter(|w| matches!(w.tag, WindowTag::Active))
            .flat_map(|w| w.volumes.iter())
            .map(|v| v.damage)
            .max()
            .unwrap_or(0);
        let max_knockback = self
            .windows
            .iter()
            .filter(|w| matches!(w.tag, WindowTag::Active))
            .flat_map(|w| w.volumes.iter())
            .map(|v| v.knockback)
            .fold(0.0_f32, f32::max);
        // Keep the launch line, not one scalar. A `max(knockback)` fold drops
        // the growth magnitude, which decides a finisher. Example: the
        // Pugnacious Polygon's forward smash `(162, 3.25)` and up smash
        // `(158, 5.83)` cross at about 2 damage. `LaunchEnvelope::at`
        // evaluates the line against the actual opponent.
        //
        // Only hittable volumes count: a windbox moves a body and finishes
        // nobody.
        let launch = active_volumes()
            .filter(|v| hittable(v))
            .fold(LaunchEnvelope::default(), |envelope, v| {
                envelope.with_volume(v.knockback, v.knockback_growth, v.properties.weight)
            });
        // Lift: the against-gravity speed this move commands of its owner.
        //
        // A policy layer can then recognize a recovery move by its geometry,
        // not its name. `+y` is gravity-down, so lift is `-y`, and it rotates
        // with gravity because it stays in the body frame.
        //
        // Only [`ImpulseMode::Set`] counts. An additive impulse commands no
        // speed (its result depends on the body's velocity), so a jab with a
        // small upward lunge is not a recovery.
        //
        // The sideways half is kept too, because a move that pulls its owner
        // mostly sideways (a grapple line, a slingshot) is not a small rise.
        // Both halves come from the same winning event.
        //
        // A LEVEL THROW COUNTS, with no rise. `blue_streak` sets (860, 0), and
        // a fold that kept only rising events dropped it, so every planner
        // priced the fastest crossing on the grid as a move that carries its
        // owner nowhere — and pressed it at the ledge. A rise still outranks
        // any level throw; among level throws the faster wins. Only a
        // downward throw is left out: it ends in the floor or the pit.
        let (lift_speed, lift_at_s, lift_side) = self
            .events
            .iter()
            .filter_map(|ev| match &ev.kind {
                MoveEventKind::Impulse {
                    local,
                    mode: ImpulseMode::Set,
                } if local.1 <= 0.0 && (local.1 < 0.0 || local.0 != 0.0) => {
                    Some((-local.1, ev.at_s, local.0))
                }
                _ => None,
            })
            // Ties break on the earlier moment, so the answer does not depend
            // on declaration order (ADR 0023).
            .fold(None, |best: Option<(f32, f32, f32)>, (speed, at, side)| {
                let key = (speed, side.abs());
                match best {
                    Some(b) if (b.0, b.2.abs()) > key => Some(b),
                    Some(b) if (b.0, b.2.abs()) == key && b.1 <= at => Some(b),
                    _ => Some((speed, at, side)),
                }
            })
            .unwrap_or((0.0, 0.0, 0.0));
        let counter_stance = self
            .windows
            .iter()
            .filter(|w| matches!(w.tag, WindowTag::Active))
            .find(|w| {
                w.sustain_effect
                    .as_ref()
                    .is_some_and(|effect| effect.key == crate::smash_counter::COUNTER)
            })
            .map(|w| (w.start_s, w.end_s));
        MoveFrameData {
            self_benefit: self.events.iter().find_map(|event| {
                let MoveEventKind::Effect(effect) = &event.kind else { return None };
                match effect.key.as_str() {
                    smash_form::CHANGE_FORM => {
                        let limit = effect.params.hydrate::<smash_form::ChangeFormParams>().ok()?.cpu_at_damage;
                        (limit > 0).then_some(SelfBenefit::Transform { min_damage: limit })
                    }
                    smash_vitality::VITALITY => {
                        let change = effect.params.hydrate::<smash_vitality::VitalityParams>().ok()?.change;
                        (change > 0).then_some(SelfBenefit::Restore { amount: change })
                    }
                    _ => None,
                }
            }),
            counter_stance,
            charge_hold_at_s: self.charge_policy().map(|policy| policy.hold_at_s),
            total_s: self.duration_s,
            startup_s,
            active_spans: active_spans.clone(),
            recovery_s,
            cancel_windows,
            reach: self.strike_reach(),
            ignores_guard,
            hazard,
            threat_live_at_s,
            coverage,
            contact_regions,
            push_coverage,
            push_dir,
            captures,
            max_damage,
            max_knockback,
            launch,
            start_impulse: {
                // The lunge: the impulse at the press, plus any additive
                // impulse that lands before the first strike closes (a grab
                // that winds up in place and then lunges with its box open).
                let (mut x, mut y) = self.start_impulse.unwrap_or((0.0, 0.0));
                if let Some(&(_, closes)) = active_spans.first() {
                    for event in &self.events {
                        if let MoveEventKind::Impulse { local, mode: ImpulseMode::Add } = event.kind {
                            if event.at_s <= closes {
                                x += local.0;
                                y += local.1;
                            }
                        }
                    }
                }
                (x, y)
            },
            roots_steering: self.gates.roots_steering,
            has_timed_motion: self.events.iter().any(|event| {
                matches!(event.kind, MoveEventKind::Impulse { .. } | MoveEventKind::HoldVelocity { .. })
            }),
            lift_speed,
            lift_at_s,
            lift_side,
            // Explicit routes take precedence over motion on the timeline.
            recovery_route: match self.gates.recovery_route {
                Some(AuthoredRecoveryRoute::SustainedAuthority { seconds, reach }) => {
                    RecoveryRoute::SustainedAuthority { seconds, reach }
                }
                Some(AuthoredRecoveryRoute::Teleport { distance }) => {
                    RecoveryRoute::Teleport { distance }
                }
                Some(AuthoredRecoveryRoute::ReturnToSupport) => RecoveryRoute::ReturnToSupport,
                Some(AuthoredRecoveryRoute::Tether { reach }) => RecoveryRoute::Tether {
                    reach,
                    speed: lift_speed,
                    side: lift_side,
                    at_s: lift_at_s,
                },
                // A move that needs the ground is used from the ground: it
                // is no way home, whatever it lifts.
                None if lift_speed > 0.0 && self.gates.stance != MoveStance::Grounded => RecoveryRoute::Burst {
                    speed: lift_speed,
                    side: lift_side,
                    at_s: lift_at_s,
                },
                None if self.gates.stance != MoveStance::Grounded && self.gates.overhead_anchor.is_none() => {
                    self.events.iter().find_map(|event| {
                        let MoveEventKind::Effect(effect) = &event.kind else { return None };
                        if effect.key != smash_flyline::FLYLINE { return None; }
                        let wire = effect.params.hydrate::<smash_flyline::FlylineParams>().ok()?;
                        (wire.rise > 0.0 && wire.lift_s > 0.0).then_some(RecoveryRoute::Wire(WireLift {
                            at_s: event.at_s,
                            rope_length: wire.rope_length,
                            rise: wire.rise,
                            lift_s: wire.lift_s,
                            max_angle: wire.max_swing_deg.to_radians(),
                            swing_accel: wire.swing_accel,
                            release_rise: wire.release_rise,
                        }))
                    }).unwrap_or_default()
                }
                None => RecoveryRoute::None,
            },
        }
    }
}

/// A move's cancel window: the proper-time span during which the move may be
/// canceled into the named move classes/ids, under [`CancelCondition`].
/// Derived from a [`WindowTag::Cancelable`] window.
#[derive(Debug, Clone, PartialEq)]
pub struct CancelWindow {
    pub start_s: f32,
    pub end_s: f32,
    pub into: Vec<String>,
    pub condition: CancelCondition,
}

/// The reach of an active move in body-local pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrikeReach {
    /// The distance to the first contact region along the facing direction.
    pub near_side: f32,
    /// The farthest contact along the facing direction.
    pub far_side: f32,
    /// The farthest contact above the body center.
    pub up: f32,
    /// The farthest contact toward the body's feet.
    pub down: f32,
}

/// The body-local box a move's Active volumes cover, in the same frame the
/// volumes author themselves in: `+x` toward the owner's facing, `+y` toward its
/// feet (so an anti-air's box has a negative `min.1`).
///
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveCoverage {
    pub min: (f32, f32),
    pub max: (f32, f32),
}

impl MoveCoverage {
    pub fn union(self, other: Self) -> Self {
        Self {
            min: (self.min.0.min(other.min.0), self.min.1.min(other.min.1)),
            max: (self.max.0.max(other.max.0), self.max.1.max(other.max.1)),
        }
    }
}

/// The bounds of one contact volume on a half-open interval of move time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveContactRegion {
    pub start_s: f32,
    pub end_s: f32,
    pub bounds: MoveCoverage,
}

/// How far into a smash's leading windup the charge pose sits, as a fraction of
/// that window.
///
/// Early on purpose: a brief windup, then the freeze. A charge must read as
/// "the swing started and stopped", not "the swing is about to land and
/// stopped".
///
/// This is a fallback, not the authoring contract. A charge pose is an
/// animation fact, so it belongs on the move as an explicit
/// `move_charge.hold_at_s` inside its leading Startup. The shipped smash
/// tables author that, and the smash stand-in table's contract test refuses a smash
/// that derives its pose. This value is for a move that says nothing (a boss
/// swing, a fixture, an old table).
///
/// Do not tune it from CPU match results. Charge-pose location is an
/// animation fact; recovery outcomes in a match are emergent balance.
pub const CHARGE_POSE_FRACTION: f32 = 0.50;

/// The margin that keeps a derived charge pose strictly before the first live
/// volume, for a move whose windup is so short that the fraction lands on it.
const CHARGE_POSE_EPSILON_S: f32 = 1.0 / 240.0;

/// The launch lines carried by the move's damage volumes.
/// Each line keeps its own weight policy. The planner uses the contact law.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LaunchEnvelope {
    lines: Vec<(f32, Option<f32>, ambition_hit_spec::LaunchWeight)>,
}

impl LaunchEnvelope {
    pub fn with_volume(mut self, base: f32, growth: Option<f32>, weight: ambition_hit_spec::LaunchWeight) -> Self {
        self.lines.push((base, growth, weight));
        self
    }

    pub fn at(&self, conditions: launch::LaunchConditions) -> f32 {
        self.lines.iter().map(|&(base, growth, weight)| {
            launch::launch_speed(base, growth, launch::LaunchConditions {
                victim_weight: weight.resolve(conditions.victim_weight), ..conditions
            })
        }).fold(0.0, f32::max)
    }

    pub fn grows_under(&self, conditions: launch::LaunchConditions) -> bool {
        self.lines.iter().any(|&(base, growth, _)|
            growth.unwrap_or_else(|| base * conditions.ruleset_growth.max(0.0)) > 0.0)
    }
}

/// A benefit the user can obtain without hitting an opponent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelfBenefit {
    Transform { min_damage: u32 },
    Restore { amount: i32 },
}

/// The queryable frame data of a move, read by the fighter brain and boss
/// validators. A pure derivation by [`MoveSpec::frame_data`] (no storage).
/// All times are the owner's proper-time seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct MoveFrameData {
    pub self_benefit: Option<SelfBenefit>,
    /// Total move length.
    pub total_s: f32,
    /// Where on this move's timeline a smash-gesture use freezes, or `None`
    /// when the move does not charge.
    ///
    /// Not `startup_s`. The hold point is in the windup, before the first hit,
    /// so a reader that wants the charge start must read this.
    pub charge_hold_at_s: Option<f32>,
    /// Time until the first live hit: the tell the opponent reads. A
    /// counter's stance is Active and is not a live hit (see
    /// [`Self::counter_stance`]).
    pub startup_s: f32,
    /// Every Active window's `(start, end)`, in declaration order.
    pub active_spans: Vec<(f32, f32)>,
    /// Time from the last Active window's end to the move's end: the punish
    /// window.
    pub recovery_s: f32,
    /// Cancel windows (`WindowTag::Cancelable`), for combo/chain reasoning.
    pub cancel_windows: Vec<CancelWindow>,
    /// Farthest body-local reach of any Active volume (`+x` toward facing).
    pub reach: f32,
    /// A guard does not stop this move.
    ///
    /// Derived for a capture ([`smash_capture::CAPTURE_ATTEMPT`] is declared
    /// here). A ruleset that authors another unblockable (armor break,
    /// command strike) sets it itself. An ordinary move keeps `false`.
    ///
    /// Genre-neutral: to a planner, unblockables, command grabs and armor
    /// breaks are the same fact: the shield is not the answer.
    pub ignores_guard: bool,
    /// When this move holds a counter's stance ([`smash_counter::COUNTER`]):
    /// `(start, end)` on the move's own timeline. A strike that meets the
    /// stance is answered by the counter's response. `None` for a move with
    /// no stance.
    pub counter_stance: Option<(f32, f32)>,
    /// What this move puts into the world that can hurt somebody. `None` for
    /// most moves.
    ///
    /// The other half of [`Self::coverage`]. A launcher has no Active volume
    /// on its owner's body, so `coverage` is `None` even though the move
    /// reaches far.
    ///
    /// A [`MoveHazard`], not a distance: the hazard's speed lets a consumer
    /// ask when it arrives, and [`MoveHazard::OwnersRangedAction`] is a
    /// request to the layer that can see the body.
    ///
    /// A key that `hazard_of` does not know answers `None`. The admission rule
    /// reads that as "this move offers the opponent nothing" and keeps the
    /// move off the attack menu. The symptom is a new projectile that is never
    /// thrown.
    pub hazard: Option<MoveHazard>,

    /// When this move first offers the opponent anything, on the move's own
    /// timeline. `None` when it offers nothing (a pure-motion move, a buff, a
    /// recovery summon).
    ///
    /// Not `startup_s`, which falls back to the whole move duration when there
    /// is no Active window (every projectile move). Leading a moving target by
    /// `startup_s` aims too far ahead. See the derivation in
    /// [`MoveSpec::frame_data`].
    ///
    /// For an ordinary strike it equals `startup_s`. The two differ only
    /// where the move reaches through something it spawns.
    pub threat_live_at_s: Option<f32>,
    /// The region this move can hit from its own body, body-local. `None`
    /// when the move cannot touch anybody from its own body.
    ///
    /// `None` covers several unrelated cases: a counter (reaches nobody until
    /// struck), a buff or taunt (reaches nobody), a launcher whose damage is a
    /// projectile (may cross the stage), and a pure-motion recovery. Do not
    /// read `None` as "this move cannot miss". Captures are included (see
    /// [`MoveSpec::frame_data`]).
    ///
    /// This is the union of the authored volumes, a 2-D datum, not a 1-D
    /// summary: the vertical game (anti-air, juggle, spike) needs to know the
    /// opponent is above. See also [`Self::lift_side`].
    pub coverage: Option<MoveCoverage>,
    /// Contact bounds at each active interval, in the same frame as `coverage`.
    pub contact_regions: std::sync::Arc<[MoveContactRegion]>,
    /// The region this move can push without hitting: the union of its
    /// [`VolumeReaction::Windbox`] volumes. `None` for most moves.
    ///
    /// Separate from [`Self::coverage`] because "can I hit them from here" and
    /// "can I push them from here" have different answers. `wake` guarantees
    /// the push reaches further, so a merged union would overstate hit reach.
    pub push_coverage: Option<MoveCoverage>,
    /// Which way the shove blows, body-local and unit-length (`+x` toward
    /// facing, `+y` toward the feet), from the windbox volumes' authored
    /// `launch_dir`. `None` when the move shoves nobody.
    ///
    /// A push's value is signed. Coverage says the push reaches the opponent,
    /// not whether it sends them toward the blast line or saves them from it.
    pub push_dir: Option<(f32, f32)>,
    /// The move ATTEMPTS A CAPTURE (an Active window sustains
    /// [`smash_capture::CAPTURE_ATTEMPT`]), whatever button it is bound to — a
    /// command grab on a special is one. A capture holds only a grounded body
    /// and is made only from the ground (`acquire_captures`), so whether it can
    /// land is a question about both bodies' feet, which its region cannot
    /// answer.
    pub captures: bool,
    /// Highest `damage` any Active volume deals: the move's power, so an
    /// option scorer can price a smash above a jab. `0` for a move with no
    /// volume.
    ///
    /// Only the move's own volumes. A scorer should use
    /// [`Self::strongest_hit`], because a launcher's damage is in what it
    /// spawns. This field stays volume-only because the fighter rollout
    /// applies it when the foe is inside [`Self::reach`], where a volume
    /// lands.
    pub max_damage: i32,
    /// Highest flat `knockback` any Active volume applies (the `knockback_growth`
    /// percent-scaling term is the victim's business, not the table's).
    pub max_knockback: f32,
    /// What this move launches for, against an opponent at a given damage.
    ///
    /// A kill question reads this. It is a line because the launch law is
    /// `base + growth * damage`: a set launch never improves, and the largest
    /// `base` is often not the largest launch on a worn opponent.
    pub launch: LaunchEnvelope,
    /// The move's authored lunge, body-local (`+x` toward facing, `+y` per
    /// the authoring convention): its start impulse plus any additive impulse
    /// that lands before its first strike closes, priced as if at the press.
    /// `(0, 0)` when none.
    pub start_impulse: (f32, f32),
    /// The move takes the stick from its owner for its whole length
    /// (`MoveGates::roots_steering`). A body that moves when it starts such a
    /// move slides on with no stick, and a planner prices that slide.
    pub roots_steering: bool,
    /// The timeline applies an impulse or holds velocity.
    pub has_timed_motion: bool,
    /// The against-gravity speed this move commands, from its strongest
    /// [`ImpulseMode::Set`] impulse. `0.0` for moves that do not lift their
    /// owner.
    ///
    /// A recovery policy reads this. A move is a recovery because of what it
    /// does to the body, so a brain, a validator and a recovery probe all use
    /// the same number and need no table of each character's Up-B.
    pub lift_speed: f32,
    /// When the commanded velocity arrives, proper-time seconds from move
    /// start: the windup a body must survive before the burst. `0.0` when the
    /// move commands none.
    pub lift_at_s: f32,
    /// Along-facing component of the commanded velocity, body-local (`+x`
    /// toward facing). Together with [`Self::lift_speed`] this is the
    /// complete 2-D velocity the move throws its owner with; a level throw
    /// has this and no lift.
    pub lift_side: f32,
    /// The resolved way home this move offers: a burst from the fields above,
    /// or the author's stated route.
    ///
    /// One answer, so a planner does not correlate `lift_speed` with a gate.
    /// The fields above describe a burst; this says which kind of route it is.
    pub recovery_route: RecoveryRoute,
}

impl MoveFrameData {
    /// The most one use of this move can take off somebody: its own volumes
    /// or what it puts in the world, whichever is larger.
    ///
    /// An option scorer must use this, not [`Self::max_damage`], which prices
    /// every projectile at zero.
    ///
    /// A `max`, not a sum: a move that swings and throws connects with one of
    /// them on a given body, and the payoff prices one press.
    ///
    /// An unresolved [`MoveHazard::OwnersRangedAction`] contributes nothing,
    /// because its damage is on the body. The kit builder joins the two and
    /// replaces the variant.
    pub fn strongest_hit(&self) -> i32 {
        self.max_damage
            .max(self.hazard.map_or(0, MoveHazard::damage))
    }

    /// The hardest launch this move deals under `conditions`: its volumes'
    /// [`Self::launch`] or what its hazard throws for. The twin of
    /// [`Self::strongest_hit`], for the same reason: a launcher's hit is in
    /// what it spawns, so a volume-only reading priced every shot at no
    /// launch. `launch` stays volume-only, as `max_damage` does.
    pub fn strongest_launch(&self, conditions: launch::LaunchConditions) -> f32 {
        let shot = self
            .hazard
            .and_then(MoveHazard::launch)
            .map_or(0.0, |launch| launch.at(conditions));
        self.launch.at(conditions).max(shot)
    }
}

// ---------------------------------------------------------------------------
// Entities: contract bundles.
// ---------------------------------------------------------------------------

/// Physics body contract: entity-local collision half-extents.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body2dContract {
    pub half_extents: (f32, f32),
}

/// Presentation contract: which visual this entity binds to. `visual_id` is
/// the packer/sheet target name resolved through the sprite pack (or the
/// per-target sheet compatibility path).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresentationContract {
    pub visual_id: String,
}

/// A discrete attack aim direction, reduced from the body-local input axis by
/// the caller (the engine-coordinate threshold stays in the runtime, where the
/// gravity/input frames live). Drives directional move selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackDir {
    /// No directional aim — the plain neutral attack / jab.
    Neutral,
    /// Aimed in the body's facing direction (Smash forward tilt / forward air).
    Forward,
    Up,
    Down,
    /// Aimed away from facing (Smash "back air"). +x is facing, so the runtime
    /// maps `axis.x < 0` here.
    Back,
}

const DASH_SUFFIX: &str = "_dash";

/// The running-stance verb for an attack base. This is the only place the
/// suffix is spelled. Named for the "dash attack", keyed off the body's gait
/// and not off `AbilitySet::dash`.
pub fn dash_stance_verb(base: &str) -> String {
    format!("{base}{DASH_SUFFIX}")
}

/// Verb-id fallback chain for a directional attack, most-specific first. A
/// moveset that authors only `base` still answers every direction; directional
/// and aerial verbs are additive entries in the same vocabulary.
///
/// Examples (`base = "attack"`):
/// - aerial, `Forward`: `attack_air_forward` → `attack_forward` → `attack_air` → `attack`
/// - grounded, `Forward`: `attack_forward` → `attack`
/// - aerial, `Down`:   `attack_air_down` → `attack_down` → `attack_air` → `attack`
/// - grounded, `Down`: `attack_down` → `attack`
/// - grounded, `Neutral`: `attack`
pub fn directional_verb_chain(base: &str, dir: AttackDir, grounded: bool) -> Vec<String> {
    directional_suffixes(base, dir, grounded)
        .map(|suffix| format!("{base}{suffix}"))
        .collect()
}

/// The suffixes of [`directional_verb_chain`], in its order: the chain without
/// the base, so a lookup can compose each id without allocating.
fn directional_suffixes(base: &str, dir: AttackDir, grounded: bool) -> impl Iterator<Item = &'static str> {
    let (dir_suffix, air_dir_suffix) = match dir {
        AttackDir::Neutral => (None, None),
        AttackDir::Forward => (Some("_forward"), Some("_air_forward")),
        AttackDir::Up => (Some("_up"), Some("_air_up")),
        AttackDir::Down => (Some("_down"), Some("_air_down")),
        AttackDir::Back => (Some("_back"), Some("_air_back")),
    };
    // A turn can put the stick behind the fighter on the press tick.
    // Prefer an explicit back special, then use the shared side special.
    let side_special = base == SPECIAL_VERB && dir == AttackDir::Back;
    let airborne = !grounded;
    [
        air_dir_suffix.filter(|_| airborne),
        dir_suffix,
        (side_special && airborne).then_some("_air_forward"),
        side_special.then_some("_forward"),
        airborne.then_some("_air"),
        Some(""),
    ]
    .into_iter()
    .flatten()
}

/// `f` of `base` + `suffix`, composed on the stack. The brains resolve a
/// dozen composed verbs per body per tick, and a `String` each was the
/// largest allocator in `tick_actor_brains`.
fn with_composed_verb<R>(base: &str, suffix: &str, f: impl FnOnce(&str) -> R) -> R {
    let mut buf = [0u8; 64];
    let len = base.len() + suffix.len();
    if len > buf.len() {
        return f(&format!("{base}{suffix}"));
    }
    buf[..base.len()].copy_from_slice(base.as_bytes());
    buf[base.len()..len].copy_from_slice(suffix.as_bytes());
    f(std::str::from_utf8(&buf[..len]).expect("two joined `str`s are UTF-8"))
}

/// The base verb a composed verb id was built from: the inverse of
/// [`directional_verb_chain`] and [`dash_stance_verb`].
///
/// It lives beside the composers because it inverts the same suffix table. Do
/// not split on the first underscore; a base verb may contain one.
///
/// `attack_air_forward` → `attack`, `smash_dash` → `smash`, `special` →
/// `special`. An id with no known suffix is its own base.
pub fn base_verb_of(verb: &str) -> &str {
    // Longest first: `attack_air_forward` must not reduce to `attack_air` by
    // matching `_forward`.
    const SUFFIXES: [&str; 11] = [
        "_air_forward",
        "_air_back",
        "_air_up",
        "_air_down",
        "_air",
        "_dash",
        "_swim",
        "_forward",
        "_back",
        "_up",
        "_down",
    ];
    SUFFIXES
        .iter()
        .find_map(|suffix| verb.strip_suffix(suffix))
        .unwrap_or(verb)
}

/// The cancel namespace a move answers to when it is reached by `base`.
///
/// This is the only place the list lives. A `Cancelable` window names verbs
/// and classes as well as move ids; the trigger road and any cancel-graph
/// exporter both read this.
///
/// A running attack answers to the attack family whatever gesture asked for
/// it: the namespace follows the move that ran, not the button.
///
/// The empty answer means "its own full name only". Grabs, captures, taunts
/// and `ranged` each pass exactly one name on the trigger road. Putting them
/// in the attack family would let `any_attack` cancel into a throw.
pub fn cancel_names_for(base: &str, running_attack: bool) -> &'static [&'static str] {
    match base {
        SPECIAL_VERB => &[SPECIAL_VERB],
        SMASH_VERB if !running_attack => &[SMASH_VERB, ATTACK_VERB, "any_attack"],
        ATTACK_VERB | SMASH_VERB => &[ATTACK_VERB, "any_attack"],
        // Each of these passes exactly one name on its own arm of the trigger
        // road. `grab_dash` reduces to `grab`, which is correct (the grab road
        // takes a running stance). A capture verb does not reduce, so it falls
        // to the empty answer below.
        GRAB_VERB => &[GRAB_VERB],
        RANGED_VERB => &[RANGED_VERB],
        TAUNT_VERB => &[TAUNT_VERB],
        // Empty means "its own full name", not "the attack family". The
        // capture road passes `capture_throw_forward` verbatim, and
        // `base_verb_of` would reduce that to `capture_throw`, which names
        // nothing.
        _ => &[],
    }
}

/// Which reusable character template an actor instantiates.
///
/// A character is an authored template, not a singleton person: `spawn Goblin`
/// three times and `spawn Fretjaw` twice are the same engine operation, one
/// definition and many runtime actors. This id names the definition; the actor's
/// runtime identity is its `SimId`, and the two are never the same question.
///
/// A newtype so the template/instance confusion cannot survive a signature
/// (the same reason `BrainPresetId` exists).
///
/// It lives beside the placement schemas because authoring, the character
/// domain and the runtime all name it. `#[serde(transparent)]` keeps the
/// authored encoding a bare string.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CharacterId(pub String);

impl CharacterId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for CharacterId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl From<String> for CharacterId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl std::fmt::Display for CharacterId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Lets a `BTreeMap<CharacterId, _>` be looked up by `&str`. This is sound
/// because `Ord`/`Eq`/`Hash` on `CharacterId` delegate to the same `String`,
/// so borrowed and owned comparisons agree.
impl std::borrow::Borrow<str> for CharacterId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// The canonical verb id a body's basic melee swing binds to in its moveset.
///
/// The verb ids live beside the moveset contract they key into, not in the
/// runtime that plays moves, so a `CharacterDefinition` can name its verbs
/// without depending on the runtime crate. Re-exported from
/// `ambition_platformer2d::combat::moveset`.

pub const ATTACK_VERB: &str = "attack";
pub const ATTACK_SWIM_VERB: &str = "attack_swim";
/// The verb a body's floor-game getup attack binds to: the move a body starts
/// when its movement step stood it up on the attack press (the step's
/// `GetupAttack`, ACT3). The kernel owns the stand and its invulnerability;
/// combat admits this move like any other. A moveset that binds no getup
/// attack answers the same press with its ordinary attack, so the press
/// starts one move either way.
pub const ATTACK_GETUP_VERB: &str = "attack_getup";
/// The verb a body's ledge attack binds to: the move a body starts when its
/// movement step took the attack press on a ledge hang as the way up (the
/// step's `LedgeGetupAttack`, ACT3). The kernel owns the lift and its
/// intangibility; combat admits this move like any other. A moveset that binds
/// no ledge attack answers the same press with its ordinary attack.
pub const ATTACK_LEDGE_VERB: &str = "attack_ledge";
/// Strong directional attacks use the same authored verb machinery under the
/// distinct `smash` base. A moveset that authors no smash verb falls back to its
/// ordinary attack repertoire.
pub const SMASH_VERB: &str = "smash";
/// The canonical verb id a body's ranged shot binds to in its moveset.
pub const RANGED_VERB: &str = "ranged";

/// The melee verb family: the attack and smash bases and every variant of them
/// (directional, aerial, dash).
pub fn is_melee_verb(verb: &str) -> bool {
    verb == ATTACK_VERB
        || verb.starts_with("attack_")
        || verb == SMASH_VERB
        || verb.starts_with("smash_")
}

/// The ranged verb family: the base and any variant of it.
pub fn is_ranged_verb(verb: &str) -> bool {
    verb == RANGED_VERB || verb.starts_with("ranged_")
}

/// The verb families: the base each verb starts with (`smash_forward` is a
/// `smash`). A hit from a move carries the family of each verb that binds the
/// move, and a death condition can ask for it (`verb.smash`).
pub const VERB_FAMILIES: &[&str] = &["attack", "smash", "special", "ranged", "taunt", "grab", "capture"];

/// The family of `verb`, or `None` when its base is not a verb family.
pub fn verb_family(verb: &str) -> Option<&'static str> {
    let base = verb.split('_').next().unwrap_or(verb);
    VERB_FAMILIES.iter().copied().find(|family| *family == base)
}
/// The canonical verb id a body's signature special binds to in its moveset.
/// `special_pressed` resolves the facing-relative directional `special` chain;
/// a body only has a real special when its moveset authors a matching
/// directional verb or the base verb.
pub const SPECIAL_VERB: &str = "special";
/// The canonical verb id a body's taunt binds to, and the base of its
/// directional chain. Unlike the verbs above, it is not a threat, so a body
/// needs no permission to carry it.
pub const TAUNT_VERB: &str = "taunt";
/// The capture verbs. The grab that establishes a hold, and the moves a
/// captor selects while one exists.
///
/// This crate holds the verb names a press can resolve to; content holds what
/// each one does. When a Smash capability owns its own schema (a
/// character-owned `smash.fighter` facet), these move with it. Until then,
/// one definition here is better than strings copied into a selector and an
/// authoring module.
pub const GRAB_VERB: &str = "grab";
/// The running grab: the standing reach-out performed from a run. Unlike the
/// dash attack (a separate move each fighter authors), it is derived from the
/// fighter's own standing grab. Spelled here because
/// [`MovesetContract::move_for_flat_verb`] needs a `&'static str`;
/// `a_running_grabs_verb_is_the_dash_stance_of_the_grab` pins it to
/// [`dash_stance_verb`].
pub const GRAB_DASH_VERB: &str = "grab_dash";
/// Neutral Attack inside a capture. Repeatable; the hold survives it.
pub const CAPTURE_PUMMEL_VERB: &str = "capture_pummel";
/// Forward Attack inside a capture. Ends the hold at its authored release.
pub const CAPTURE_THROW_FORWARD_VERB: &str = "capture_throw_forward";
/// Back Attack inside a capture.
pub const CAPTURE_THROW_BACK_VERB: &str = "capture_throw_back";
/// Up Attack inside a capture.
pub const CAPTURE_THROW_UP_VERB: &str = "capture_throw_up";
/// Down Attack inside a capture.
pub const CAPTURE_THROW_DOWN_VERB: &str = "capture_throw_down";

/// Moveset contract: the entity's moves plus which input verb activates
/// which move. Re-binding an existing move onto a different actor is a data
/// edit here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovesetContract {
    /// Input verb → move id (e.g. `"attack" → "sandbag_swat"`). BTreeMap for
    /// deterministic iteration (query-order discipline).
    #[serde(default)]
    pub verbs: BTreeMap<String, String>,
    pub moves: Vec<MoveSpec>,
}

impl MovesetContract {
    /// Grow (or shrink) the reach of every move by `ratio`, for a body built
    /// at another size than its table was written for: the hit volumes, the
    /// reflecting faces, and the place and size of the move's effects. Times,
    /// damage, launches and the body's own motion do not change.
    pub fn scale_reach(&mut self, ratio: f32) {
        if !ratio.is_finite() || ratio <= 0.0 { return; }
        for spec in &mut self.moves {
            for window in &mut spec.windows {
                if let WindowTag::ReflectProjectiles { shape, .. } = &mut window.tag {
                    *shape = shape.scaled(ratio);
                }
                for volume in &mut window.volumes {
                    volume.shape = volume.shape.scaled(ratio);
                }
            }
            for event in &mut spec.events {
                if let MoveEventKind::Vfx { at, scale, .. } = &mut event.kind {
                    *at = (at.0 * ratio, at.1 * ratio);
                    *scale *= ratio;
                }
            }
        }
    }

    /// Give ordinary smash strikes a payoff after the move bindings resolve.
    /// An explicit policy or payoff takes priority. A zero maximum disables charge.
    pub fn apply_smash_charge_defaults(&mut self) {
        const FULL_CHARGE_MULTIPLIER: f32 = 1.4;
        let smash_moves: std::collections::BTreeSet<&str> = self.verbs.iter()
            .filter(|(verb, _)| base_verb_of(verb) == SMASH_VERB)
            .map(|(_, id)| id.as_str())
            .collect();
        for mv in &mut self.moves {
            if smash_moves.contains(mv.id.as_str())
                && mv.charge_gesture == ChargeGesture::Smash
                && mv.move_charge.is_none()
                && mv.charge_mult == 1.0
                && mv.first_active_s().is_some_and(|start| start > 0.0)
            {
                mv.charge_mult = FULL_CHARGE_MULTIPLIER;
            }
        }
    }

    /// The moves a `Cancelable` window's `into` list actually admits.
    ///
    /// An authored list such as `["attack", "smash", "any_attack"]` resolves
    /// to moves only against this table, because the answer is the
    /// character's own repertoire. Do not resolve it elsewhere.
    ///
    /// The rule is the trigger road's: a candidate is admitted when the list
    /// names its move id, or any verb-class name it answers to
    /// ([`cancel_names_for`], keyed by the base of every verb that binds it).
    ///
    /// Timing and condition are not checked; see
    /// [`MoveSpec::cancel_permits`]. This answers only "who could this list
    /// mean".
    pub fn cancel_targets(&self, into: &[String]) -> Vec<&MoveSpec> {
        self.moves
            .iter()
            .filter(|candidate| {
                if into.iter().any(|entry| entry == &candidate.id) {
                    return true;
                }
                // Every verb that binds this move, reduced to its base: a move
                // bound as both `attack_forward` and `smash_forward` answers
                // to both namespaces.
                self.verbs
                    .iter()
                    .filter(|(_, target)| *target == &candidate.id)
                    .flat_map(|(verb, _)| {
                        let family = cancel_names_for(base_verb_of(verb), false);
                        if family.is_empty() {
                            // No family means its own full name (not a reduced
                            // base): `capture_throw_forward` answers to
                            // `capture_throw_forward`.
                            vec![verb.as_str()]
                        } else {
                            family.to_vec()
                        }
                    })
                    .any(|name| into.iter().any(|entry| entry == name))
            })
            .collect()
    }

    /// Rename every move this table defines, and every reference to one.
    ///
    /// The traversal belongs to the schema. A move id appears in several
    /// places: `moves[].id`, `verbs`, a `Cancelable` window's `into` list,
    /// and `gates.when_refused`. A new field that carries a move id must be
    /// handled here.
    ///
    /// A verb class is not a move id. `"attack"`, `"any_attack"` and the other
    /// classes are not changed: only names this table defines are renamed, so
    /// the old→new map is built first.
    ///
    /// `rename` is called only for moves this table owns, so a caller may
    /// panic on an id it does not recognize.
    pub fn remap_move_ids(&mut self, rename: impl Fn(&str) -> String) {
        let by_old: BTreeMap<String, String> = self
            .moves
            .iter()
            .map(|mv| (mv.id.clone(), rename(&mv.id)))
            .collect();
        for mv in &mut self.moves {
            mv.id = by_old
                .get(mv.id.as_str())
                .cloned()
                .unwrap_or_else(|| rename(&mv.id));
            for window in &mut mv.windows {
                if let WindowTag::Cancelable { into, .. } = &mut window.tag {
                    for target in into.iter_mut() {
                        if let Some(new) = by_old.get(target.as_str()) {
                            *target = new.clone();
                        }
                    }
                }
            }
            // The refusal fallback carries a move id too. A cloned fighter
            // renames every move, and a fallback left on the original id would
            // resolve to the other copy's move or, silently, to nothing.
            //
            // `get` only, like the cancel targets: an id this table does not
            // own is left as written.
            if let Some(target) = mv.gates.when_refused.as_mut() {
                if let Some(new) = by_old.get(target.as_str()) {
                    *target = new.clone();
                }
            }
        }
        for target in self.verbs.values_mut() {
            *target = by_old
                .get(target.as_str())
                .cloned()
                .unwrap_or_else(|| rename(target));
        }
    }

    /// This table under another fighter's name.
    ///
    /// Each move id's longest matching prefix is replaced by `owner`. The
    /// borrowed table keeps the archetype's frame data and gets the borrower's
    /// move ids, because a move id is what a causal log, a cue table and a
    /// cancel window name: two fighters answering to one id cannot be told
    /// apart. Longest prefix first, so `polygon` cannot claim a
    /// `polygon_brawler` id.
    ///
    /// An id that carries none of the prefixes is an error, and so is a rename
    /// that makes two moves one: renaming only some moves would leave two
    /// fighters sharing a name.
    pub fn under_own_name(mut self, prefixes: &[String], owner: &str) -> Result<Self, String> {
        let mut sorted: Vec<&str> = prefixes.iter().map(String::as_str).collect();
        sorted.sort_by_key(|prefix| std::cmp::Reverse(prefix.len()));
        let renamed = |id: &str| -> Option<String> {
            sorted
                .iter()
                .find_map(|prefix| id.strip_prefix(prefix).map(|rest| format!("{owner}{rest}")))
        };
        let stray = self
            .moves
            .iter()
            .map(|mv| mv.id.as_str())
            .chain(self.verbs.values().map(String::as_str))
            .find(|id| renamed(id).is_none());
        if let Some(stray) = stray {
            return Err(format!(
                "move id `{stray}` carries none of the prefixes {prefixes:?}, so it \
                 cannot be renamed for `{owner}`"
            ));
        }
        self.remap_move_ids(|id| renamed(id).unwrap_or_else(|| id.to_string()));
        let distinct: std::collections::BTreeSet<&str> =
            self.moves.iter().map(|mv| mv.id.as_str()).collect();
        if distinct.len() != self.moves.len() {
            return Err(format!(
                "renaming the table for `{owner}` with prefixes {prefixes:?} makes two \
                 moves one"
            ));
        }
        Ok(self)
    }

    /// This table with a borrower's own table laid over it.
    ///
    /// A move whose id this table already has replaces it where it stands. A
    /// new move is added at the end, in the order `own` lists it. Each verb
    /// `own` binds is rebound, and a move that the rebinding leaves bound to no
    /// verb is dropped, because the borrower replaced it.
    pub fn overlaid_with(mut self, own: &MovesetContract) -> Self {
        for mv in &own.moves {
            match self.moves.iter_mut().find(|slot| slot.id == mv.id) {
                Some(slot) => *slot = mv.clone(),
                None => self.moves.push(mv.clone()),
            }
        }
        for (verb, target) in &own.verbs {
            let Some(displaced) = self.verbs.insert(verb.clone(), target.clone()) else {
                continue;
            };
            if displaced != *target && !self.verbs.values().any(|id| *id == displaced) {
                self.moves.retain(|mv| mv.id != displaced);
            }
        }
        self
    }

    pub fn move_by_id(&self, id: &str) -> Option<&MoveSpec> {
        self.moves.iter().find(|m| m.id == id)
    }

    /// Resolve an input verb to its move, ignoring its gates.
    ///
    /// This answers "does this fighter author the verb at all" (a display row
    /// or an authorship check). A selector that decides what a press starts
    /// must use [`Self::move_for_verb_in_stance`].
    pub fn move_for_verb(&self, verb: &str) -> Option<&MoveSpec> {
        self.move_by_id(self.verbs.get(verb)?)
    }

    /// The move an input verb names, when the body's stance permits it.
    ///
    /// Use this gated lookup in a selector, like
    /// [`Self::move_for_flat_verb`] and [`Self::move_for_directional_verb`].
    /// A bare `move_for_verb` lets an airborne press start a grounded-only
    /// move (for example a grab).
    pub fn move_for_verb_in_stance(&self, verb: &str, grounded: bool) -> Option<&MoveSpec> {
        self.move_for_verb(verb)
            .filter(|mv| mv.gates.permits(grounded))
    }

    /// What an attack press produces, stance included. The dash attack is a
    /// stance, not a direction, so it is checked before the directional chain
    /// and not added to [`AttackDir`].
    ///
    /// Other verbs (special, smash, taunt) have no dash stance. A fighter that
    /// authors no `{base}_dash` resolves through
    /// [`Self::move_for_directional_verb`] only.
    ///
    /// Grab also has a running stance, but it goes through
    /// [`Self::move_for_flat_verb`] because the capture kit is flat.
    pub fn move_for_attack(
        &self,
        base: &str,
        dir: AttackDir,
        grounded: bool,
        running: bool,
    ) -> Option<&MoveSpec> {
        if grounded && running {
            if let Some(mv) = with_composed_verb(base, DASH_SUFFIX, |verb| self.move_for_verb(verb))
                .filter(|mv| mv.gates.permits(grounded))
            {
                return Some(mv);
            }
        }
        self.move_for_directional_verb(base, dir, grounded)
    }

    /// A flat verb's move, preferring its running-stance variant. The sibling
    /// of [`Self::move_for_attack`] for a verb with no directional family (the
    /// capture kit: a throw is not `grab_forward`).
    ///
    /// Only when the variant is bound, as for the dash attack: a contract
    /// without `{base}_dash` resolves its press to `base`.
    /// In the air, `{base}_air` takes precedence when its gates permit it.
    pub fn move_for_flat_verb(
        &self,
        base: &str,
        grounded: bool,
        running: bool,
    ) -> Option<&MoveSpec> {
        if !grounded {
            if let Some(mv) = with_composed_verb(base, "_air", |verb| self.move_for_verb(verb))
                .filter(|mv| mv.gates.permits(false))
            {
                return Some(mv);
            }
        }
        if grounded && running {
            if let Some(mv) = with_composed_verb(base, DASH_SUFFIX, |verb| self.move_for_verb(verb))
                .filter(|mv| mv.gates.permits(grounded))
            {
                return Some(mv);
            }
        }
        // Gated, like the running variant and the directional chain. A
        // standing move whose gates refuse this stance is not an answer.
        self.move_for_verb_in_stance(base, grounded)
    }

    /// Resolve a directional attack to its move: the first verb in the
    /// most-specific → least-specific chain ([`directional_verb_chain`]) that
    /// is authored and whose gates permit the grounded state (a grounded-only
    /// `attack_down` is skipped for an airborne body, falling through to
    /// `attack`). A moveset that authors only `base` answers every direction.
    pub fn move_for_directional_verb(
        &self,
        base: &str,
        dir: AttackDir,
        grounded: bool,
    ) -> Option<&MoveSpec> {
        directional_suffixes(base, dir, grounded).find_map(|suffix| {
            let mv = with_composed_verb(base, suffix, |verb| self.move_for_verb(verb))?;
            mv.gates.permits(grounded).then_some(mv)
        })
    }
}

/// The contracts an entity exposes. All optional: the engine asks "does this
/// entity expose the contract this system consumes?", never "what category
/// is it?". Narrow seed set — grow per real consumer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityContracts {
    #[serde(default)]
    pub body: Option<Body2dContract>,
    /// Simulation-authored damageable body shapes. Absent means the runtime may
    /// use its visible sprite-bounds compatibility fallback.
    #[serde(default)]
    pub hurtboxes: Option<HurtboxDoc>,
    #[serde(default)]
    pub presentation: Option<PresentationContract>,
    /// Another entity's move table, borrowed under this entity's name.
    /// [`Self::moveset`] is then laid over it (see
    /// [`MovesetContract::overlaid_with`]) rather than standing alone. It is
    /// declared before the table so a file states what it borrows first.
    #[serde(default)]
    pub borrows: Option<MovesetBorrow>,
    /// Single moves taken from other entities' tables, as they are, under
    /// their own ids. See [`MovesetTake`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<MovesetTake>,
    #[serde(default)]
    pub moveset: Option<MovesetContract>,
}

/// Moves taken from another entity's table, by id.
///
/// Two fighters that play one move (a shared jab string, a shared taunt)
/// state it once: the owner authors it, and the other names it here. A copy in
/// each file drifts when one copy is tuned.
///
/// The taken moves keep their ids, like a borrow with no prefixes, so a taken
/// move is the same move on both fighters. A taker that also authors a move
/// with a taken id is refused: one id would name two different moves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovesetTake {
    /// The entity whose table holds the moves. It authors its own table.
    pub from: String,
    /// The ids of the moves to take, in the order they join the table.
    pub moves: Vec<String>,
}

/// A move table borrowed from another entity under the borrower's own name.
///
/// A fighter drawn on an archetype's rig plays the archetype's timings. A
/// copy of the table would drift when the archetype is tuned, so the borrower
/// names the archetype and states only what it changes.
///
/// The borrowed moves take the borrower's name and are not shared verbatim.
/// A move id is what a causal log attributes a hit to, what a cue table
/// addresses and what a cancel window names: two fighters that answer to
/// `polygon_jab` cannot be told apart in a trace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovesetBorrow {
    /// The entity whose move table is borrowed. It authors its own table.
    pub archetype: String,
    /// The prefixes the archetype's move ids carry. See
    /// [`MovesetContract::under_own_name`].
    ///
    /// Empty means the borrower wears the table as it is, under the
    /// archetype's move ids. That is allowed only for a borrower that authors
    /// no moves of its own: a borrower that changes a move must rename the
    /// table, or one id would name two different moves.
    pub prefixes: Vec<String>,
    /// The damage of the borrower's HOME game, by the borrower's move id: one
    /// value for each volume of the move that deals damage, in authoring
    /// order. The archetype's damage is in the archetype's home game, and a
    /// borrower whose home game measures damage differently (health, not
    /// percent) states its own here. The frames and the geometry stay the
    /// archetype's. A move that is not named keeps the archetype's damage.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub damage: std::collections::BTreeMap<String, Vec<i32>>,
}

/// One catalog entity: a stable id plus its contract bundle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityDef {
    pub id: String,
    pub contracts: EntityContracts,
}

/// The `schema_version` an authored entity-catalog document must declare.
///
/// Readers must compare it. `ambition_characters::moveset_content_schema`
/// refuses a document from another version and does not read its fields as
/// the current shape.
///
/// It lives with the document, so a schema handler, an exporter and a test do
/// not each spell the number.
pub const ENTITY_CATALOG_SCHEMA_VERSION: u32 = 1;

/// An authored entity-catalog document (one or many entities).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityCatalogDoc {
    pub schema_version: u32,
    pub entities: Vec<EntityDef>,
}

// ---------------------------------------------------------------------------
// Validation: headless, structural, exhaustive.
// ---------------------------------------------------------------------------

/// A structural problem in an authored catalog. Every violation is reported
/// (not just the first) so an author fixes a file in one pass.
#[derive(Debug, Clone, PartialEq)]
pub enum CatalogError {
    InvalidHitProperties { entity: String, mv: String, window: usize },
    DuplicateEntityId {
        id: String,
    },
    DuplicateMoveId {
        entity: String,
        id: String,
    },
    /// A window lies outside `[0, duration_s]` or is inverted.
    ///
    /// A zero-width window (`start_s == end_s`) is legal: a move with no
    /// windup still authors its Startup phase, and the phase readers
    /// (`phase_at`, the synthesized read-model swing) need the window to keep
    /// the timeline three-phase. `simple_melee` with `windup_s: 0.0` emits
    /// one. Every window predicate is the half-open `start_s <= t < end_s`,
    /// so nothing fires inside it.
    WindowOutOfRange {
        entity: String,
        mv: String,
        index: usize,
    },
    /// An authored smash charge freezes the timeline where a strike is already
    /// live, or outside the move's leading windup.
    ///
    /// `rooted_by_charge` is true from the freeze onward and the button may
    /// hold it indefinitely. A hold at or past the first Active instant leaves
    /// a fighter standing still with a live hitbox. Active membership is
    /// `start_s <= t < end_s`, so "at" is already inside.
    ChargeHoldOutsideWindup {
        entity: String,
        mv: String,
        hold_at_s: f32,
        first_active_s: f32,
    },
    /// A windbox volume authors damage, which its contract forbids
    /// (`VolumeReaction::Windbox` pushes and does nothing else).
    ///
    /// Rejected, not silently zeroed: discarding a typed number turns a
    /// content error into a mystery. The error names the move and window.
    WindboxWithDamage {
        entity: String,
        mv: String,
        window: usize,
        damage: i32,
    },
    /// A non-Active window carries hit volumes (they would never fire).
    VolumesOnInactiveWindow {
        entity: String,
        mv: String,
        index: usize,
    },
    /// A `Cancelable { into }` edge names an undeclared move.
    UnknownCancelTarget {
        entity: String,
        mv: String,
        target: String,
    },
    /// A verb maps to an undeclared move.
    UnknownVerbMove {
        entity: String,
        verb: String,
        target: String,
    },
    /// An event fires outside the move's duration.
    EventOutOfRange {
        entity: String,
        mv: String,
        index: usize,
    },
    /// Non-positive move duration.
    NonPositiveDuration {
        entity: String,
        mv: String,
    },
    /// Degenerate volume (non-positive extent/radius).
    DegenerateVolume {
        entity: String,
        mv: String,
        window: usize,
    },
    /// An entity declares a moveset but no presentation clip could ever bind.
    /// (A typo-level error, but structural: an empty clip name is a typo.)
    EmptyClipBinding {
        entity: String,
        mv: String,
    },
    /// A body-state or move-clock hurtbox profile is structurally malformed.
    Hurtbox {
        entity: String,
        problem: HurtboxError,
    },
    /// A move-clock hurtbox override names no move on the same entity.
    UnknownHurtboxMove {
        entity: String,
        move_id: String,
    },
    /// A move-clock hurtbox keyframe cannot be reached before the move ends.
    HurtboxKeyframeOutOfMoveRange {
        entity: String,
        move_id: String,
        index: usize,
    },
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CatalogError::InvalidHitProperties { entity, mv, window } => write!(f, "{entity}/{mv}: window[{window}] has invalid hit properties"),
            CatalogError::DuplicateEntityId { id } => write!(f, "duplicate entity id `{id}`"),
            CatalogError::DuplicateMoveId { entity, id } => {
                write!(f, "{entity}: duplicate move id `{id}`")
            }
            CatalogError::WindowOutOfRange { entity, mv, index } => {
                write!(f, "{entity}/{mv}: window[{index}] outside [0, duration]")
            }
            CatalogError::ChargeHoldOutsideWindup {
                entity,
                mv,
                hold_at_s,
                first_active_s,
            } => {
                write!(
                    f,
                    "{entity}/{mv}: the smash charge freezes at {hold_at_s}s but \
                     a strike goes live at {first_active_s}s — a held charge \
                     would stand inside it"
                )
            }
            CatalogError::WindboxWithDamage {
                entity,
                mv,
                window,
                damage,
            } => {
                write!(
                    f,
                    "{entity}/{mv}: window[{window}] authors a WINDBOX with \
                     damage {damage}. A windbox pushes its victim and does \
                     nothing else — author `damage: 0`, or use an ordinary hit \
                     volume if the contact is meant to hurt"
                )
            }
            CatalogError::VolumesOnInactiveWindow { entity, mv, index } => {
                write!(
                    f,
                    "{entity}/{mv}: window[{index}] carries volumes but is not Active"
                )
            }
            CatalogError::UnknownCancelTarget { entity, mv, target } => {
                write!(
                    f,
                    "{entity}/{mv}: cancel target `{target}` is not a declared move"
                )
            }
            CatalogError::UnknownVerbMove {
                entity,
                verb,
                target,
            } => {
                write!(
                    f,
                    "{entity}: verb `{verb}` maps to undeclared move `{target}`"
                )
            }
            CatalogError::EventOutOfRange { entity, mv, index } => {
                write!(
                    f,
                    "{entity}/{mv}: event[{index}] fires outside the move duration"
                )
            }
            CatalogError::NonPositiveDuration { entity, mv } => {
                write!(f, "{entity}/{mv}: non-positive duration")
            }
            CatalogError::DegenerateVolume { entity, mv, window } => {
                write!(f, "{entity}/{mv}: window[{window}] has a degenerate volume")
            }
            CatalogError::EmptyClipBinding { entity, mv } => {
                write!(f, "{entity}/{mv}: empty clip binding")
            }
            CatalogError::Hurtbox { entity, problem } => {
                write!(f, "{entity}: {problem}")
            }
            CatalogError::UnknownHurtboxMove { entity, move_id } => {
                write!(
                    f,
                    "{entity}: hurtbox override names undeclared move `{move_id}`"
                )
            }
            CatalogError::HurtboxKeyframeOutOfMoveRange {
                entity,
                move_id,
                index,
            } => write!(
                f,
                "{entity}/{move_id}: hurtbox keyframe[{index}] lies after the move duration"
            ),
        }
    }
}

impl EntityCatalogDoc {
    /// Parse a catalog document from RON text.
    pub fn parse(ron_text: &str) -> Result<Self, ron::error::SpannedError> {
        ron::from_str(ron_text)
    }

    /// Serialize to pretty RON (authoring round-trips).
    pub fn to_ron(&self) -> Result<String, ron::Error> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
    }

    /// Structural validation. An empty result means the catalog is sound.
    /// Filesystem-free: clip bindings are checked for shape here. Whether a
    /// clip resolves in the bound visual is the publish-time validator's job.
    pub fn validate(&self) -> Vec<CatalogError> {
        let mut errors = Vec::new();
        let mut seen_entities = HashSet::new();
        for entity in &self.entities {
            if !seen_entities.insert(entity.id.as_str()) {
                errors.push(CatalogError::DuplicateEntityId {
                    id: entity.id.clone(),
                });
            }
            if let Some(hurtboxes) = entity.contracts.hurtboxes.as_ref() {
                errors.extend(hurtboxes.validate().into_iter().map(|problem| {
                    CatalogError::Hurtbox {
                        entity: entity.id.clone(),
                        problem,
                    }
                }));
            }
            let Some(moveset) = &entity.contracts.moveset else {
                if let Some(hurtboxes) = entity.contracts.hurtboxes.as_ref() {
                    errors.extend(hurtboxes.moves.keys().cloned().map(|move_id| {
                        CatalogError::UnknownHurtboxMove {
                            entity: entity.id.clone(),
                            move_id,
                        }
                    }));
                }
                continue;
            };
            let declared: HashSet<&str> = moveset.moves.iter().map(|m| m.id.as_str()).collect();
            if let Some(hurtboxes) = entity.contracts.hurtboxes.as_ref() {
                errors.extend(
                    hurtboxes
                        .moves
                        .keys()
                        .filter(|move_id| !declared.contains(move_id.as_str()))
                        .cloned()
                        .map(|move_id| CatalogError::UnknownHurtboxMove {
                            entity: entity.id.clone(),
                            move_id,
                        }),
                );
                for (move_id, timeline) in &hurtboxes.moves {
                    let Some(mv) = moveset.move_by_id(move_id) else {
                        continue;
                    };
                    errors.extend(
                        timeline
                            .keyframes
                            .iter()
                            .enumerate()
                            .filter(|(_, keyframe)| keyframe.at_s > mv.duration_s)
                            .map(|(index, _)| CatalogError::HurtboxKeyframeOutOfMoveRange {
                                entity: entity.id.clone(),
                                move_id: move_id.clone(),
                                index,
                            }),
                    );
                }
            }
            let mut seen_moves = HashSet::new();
            for mv in &moveset.moves {
                if !seen_moves.insert(mv.id.as_str()) {
                    errors.push(CatalogError::DuplicateMoveId {
                        entity: entity.id.clone(),
                        id: mv.id.clone(),
                    });
                }
                if mv.duration_s <= 0.0 {
                    errors.push(CatalogError::NonPositiveDuration {
                        entity: entity.id.clone(),
                        mv: mv.id.clone(),
                    });
                }
                if mv.clip.clip.is_empty() {
                    errors.push(CatalogError::EmptyClipBinding {
                        entity: entity.id.clone(),
                        mv: mv.id.clone(),
                    });
                }
                for (index, w) in mv.windows.iter().enumerate() {
                    if !(0.0..=mv.duration_s).contains(&w.start_s)
                        || !(0.0..=mv.duration_s).contains(&w.end_s)
                        || w.start_s > w.end_s
                    {
                        errors.push(CatalogError::WindowOutOfRange {
                            entity: entity.id.clone(),
                            mv: mv.id.clone(),
                            index,
                        });
                    }
                    if !w.volumes.is_empty() && !matches!(w.tag, WindowTag::Active) {
                        errors.push(CatalogError::VolumesOnInactiveWindow {
                            entity: entity.id.clone(),
                            mv: mv.id.clone(),
                            index,
                        });
                    }

                    for v in &w.volumes {
                        if !v.properties.is_valid() || v.status.is_some_and(|status| !status.is_valid() || v.windbox().is_some()) {
                            errors.push(CatalogError::InvalidHitProperties { entity: entity.id.clone(), mv: mv.id.clone(), window: index });
                        }
                        let degenerate = match v.shape {
                            VolumeShape::Rect { half_extents, .. } => {
                                half_extents.0 <= 0.0 || half_extents.1 <= 0.0
                            }
                            VolumeShape::Circle { radius, .. } => radius <= 0.0,
                        };
                        if v.damage != 0 && v.windbox().is_some() {
                            errors.push(CatalogError::WindboxWithDamage {
                                entity: entity.id.clone(),
                                mv: mv.id.clone(),
                                window: index,
                                damage: v.damage,
                            });
                        }
                        if degenerate {
                            errors.push(CatalogError::DegenerateVolume {
                                entity: entity.id.clone(),
                                mv: mv.id.clone(),
                                window: index,
                            });
                        }
                    }
                    if let WindowTag::Cancelable { into, .. } = &w.tag {
                        for target in into {
                            if !declared.contains(target.as_str())
                                && !cancel_class_names().contains(&target.as_str())
                            {
                                errors.push(CatalogError::UnknownCancelTarget {
                                    entity: entity.id.clone(),
                                    mv: mv.id.clone(),
                                    target: target.clone(),
                                });
                            }
                        }
                    }
                }
                for (index, ev) in mv.events.iter().enumerate() {
                    if !(0.0..=mv.duration_s).contains(&ev.at_s) {
                        errors.push(CatalogError::EventOutOfRange {
                            entity: entity.id.clone(),
                            mv: mv.id.clone(),
                            index,
                        });
                    }
                }
                // Check only an authored policy. The derived one is clamped
                // before the first Active instant by `derived_charge_hold_at_s`.
                // Authoring overrides that clamp, so this refuses a bad
                // override.
                if let (Some(policy), Some(first_active)) = (mv.move_charge.filter(MoveChargeSpec::holds), mv.first_active_s()) {
                    if policy.hold_at_s >= first_active {
                        errors.push(CatalogError::ChargeHoldOutsideWindup {
                            entity: entity.id.clone(),
                            mv: mv.id.clone(),
                            hold_at_s: policy.hold_at_s,
                            first_active_s: first_active,
                        });
                    }
                }
            }
            for (verb, target) in &moveset.verbs {
                if !declared.contains(target.as_str()) {
                    errors.push(CatalogError::UnknownVerbMove {
                        entity: entity.id.clone(),
                        verb: verb.clone(),
                        target: target.clone(),
                    });
                }
            }
        }
        errors
    }

    pub fn entity(&self, id: &str) -> Option<&EntityDef> {
        self.entities.iter().find(|e| e.id == id)
    }
}

#[cfg(test)]
mod tests;
