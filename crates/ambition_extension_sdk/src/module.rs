//! Module and entry descriptors. Admission reads these; it never calls an
//! entry to find out what it does.

use crate::digest::Digest;
use crate::invoke::{Fault, Invocation};
use crate::port::PortKey;
use crate::schema::{SchemaKey, StateSchema};
use crate::{ApiVersion, Name};

/// The namespaced identity of a module.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleKey {
    pub provider: Name,
    pub key: Name,
}

impl ModuleKey {
    pub const fn new(provider: &'static str, key: &'static str) -> Self {
        Self {
            provider: Name::Borrowed(provider),
            key: Name::Borrowed(key),
        }
    }
}

impl std::fmt::Display for ModuleKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}::{}", self.provider, self.key)
    }
}

/// Where the executable code of a module comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CodeIdentity {
    /// Rust code linked into the host executable. Its identity is the host
    /// build. A change to it rebuilds the host, so this is NOT the no-relink
    /// procedural loop; it is the native semantic reference (I4).
    /// `build` is absent in portable declarations. The host sets it from its
    /// running executable. A target without a readable artifact reports `None`.
    StaticNative { crate_name: Name, version: Name, build: Option<[u8; 32]> },
    /// A loaded executable: its ABI name and the digest of its exact bytes.
    /// A guest says `Loaded` with digest 0; the host that loads the bytes
    /// fills the digest in.
    Loaded { abi: Name, digest: u64 },
}

/// A public semantic phase, for example `technique_execution`. A phase is a
/// fact the host guarantees (inputs ready, consume barrier not passed), not
/// the name of a private system.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Phase(pub Name);

impl Phase {
    pub const fn new(name: &'static str) -> Self {
        Self(Name::Borrowed(name))
    }
}

/// The public phases a host can offer. Each states what is TRUE when an
/// entry in it runs, not which private system runs it.
pub mod phases {
    use super::Phase;
    /// A local view selects its framing once per presentation frame.
    pub const CAMERA_POLICY: Phase = Phase::new("camera_policy");

    /// A body's move or brain has asked for a keyed technique this tick.
    /// Guarantees: the asking body's kinematics and target for this tick are
    /// settled; requests submitted here are consumed THIS tick, before the
    /// projectile and effect executors run. In the Ambition runtime this is
    /// `CombatSet::ContentSpecials`.
    pub const TECHNIQUE_EXECUTION: Phase = Phase::new("technique_execution");

    /// A body uses the item it holds this tick. Guarantees: the body's
    /// control frame, kinematics and gravity frame for this tick are settled;
    /// requests submitted here are consumed THIS tick, before the effect and
    /// projectile executors run. In the Ambition runtime this is
    /// `ItemPickupSet::WieldedAbilities`.
    pub const WIELDED_USE: Phase = Phase::new("wielded_use");

    /// A module-owned entity lives this tick (it was spawned by a request,
    /// and its lifetime is not over). Guarantees: the entity's lifetime is
    /// aged by this tick's step; a body's kinematics for this tick are
    /// settled; an entity spawned in `wielded_use` this tick exists; requests
    /// submitted here are consumed THIS tick, before the effect and
    /// projectile executors run. In the Ambition runtime this is
    /// `ItemPickupSet::WieldedAbilities`, after `wielded_use`.
    pub const MODULE_ENTITY_TICK: Phase = Phase::new("module_entity_tick");

    /// A conducted boss lives this tick. Guarantees: every non-boss body has
    /// integrated, and the boss's pattern state for this tick is settled; a
    /// pose asked for here is the last word before combat reads it, and
    /// requests submitted here are consumed THIS tick. In the Ambition
    /// runtime this is `WorldPrepSet::AfterIntegrate`.
    pub const BOSS_CONDUCT: Phase = Phase::new("boss_conduct");

    /// A body whose brain is a custom key decides this tick. Guarantees: the
    /// brains of this tick have run and published their control frames, and
    /// each body's target is settled; a control contribution asked for here
    /// is in the body's frame before the control gate, so a restriction on
    /// the body applies to it as it does to the brain's own frame; requests
    /// submitted here are consumed THIS tick, before the body integrates. In
    /// the Ambition runtime this is after `ActorDecisionSet::Publish` and
    /// before `PlayerInputSet::ControlGate`.
    pub const ACTOR_THINK: Phase = Phase::new("actor_think");

    /// A body that player bodies touch decides what the touch does.
    /// Guarantees: the bodies have integrated this tick, so each box is
    /// where it is now; requests submitted here are consumed THIS tick,
    /// before the shared contact damage reads the bodies, so a body that a
    /// rule defeats hurts nobody in this tick. In the Ambition runtime this
    /// is in `WorldPrepSet::AfterIntegrate` and before
    /// `WorldPrepSet::ContactDamage`.
    pub const BODY_CONTACT: Phase = Phase::new("body_contact");

    /// A body reacts to how this tick's hits came out (a parry it caught, an
    /// effect its strike carried). Guarantees: this tick's hits are resolved,
    /// so a reaction reads the hit of this tick and never a leftover of the
    /// last (a rewind clears a leftover, and a reaction to it would happen on
    /// one pass and not the other); requests submitted here are consumed
    /// THIS tick. A technique a reaction asks for is pressed for the next
    /// tick. In the Ambition runtime this is `CombatSet::ContentFlavor`,
    /// between `Resolve` and `Settle`.
    pub const HIT_REACTION: Phase = Phase::new("hit_reaction");
}

/// The trigger port that starts an entry, and the selector inside that port
/// (for example the special-action key `echo_fan`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TriggerBinding {
    pub port: PortKey,
    pub selector: Name,
}

/// Deterministic limits for one invocation of an entry. A module that goes
/// past a limit faults; machine load never decides the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Limits {
    pub max_requests: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self { max_requests: 64 }
    }
}

/// What the host does with an IDLE trigger: one the trigger's domain marks as
/// having nothing to act on this tick (for the boss special trigger: the key
/// is neither pressed nor telegraphed).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum IdlePolicy {
    /// Call the entry anyway.
    #[default]
    Invoke,
    /// Do not call the entry; put each of its declared BODY-attached records
    /// back to its initial value. A session-attached record keeps its value:
    /// it is not the idle body's to end. For an entry whose rule is "an idle tick ends what I was
    /// doing", this is the same result without the call, and it is what makes
    /// a loaded module cost nothing on the ticks it has nothing to do.
    ResetState,
    /// As [`IdlePolicy::ResetState`], but the listed records KEEP their values:
    /// what continues from one strike to the next (a lane sequence, a summon
    /// counter). Each listed schema must be one the entry writes.
    ResetStateExcept(Vec<SchemaKey>),
    /// Skip an idle trigger when every record the entry writes is initial.
    /// Call the entry if it still has state to update.
    SkipIfInitial,
}

impl IdlePolicy {
    /// The records a reset policy restores on an idle tick.
    pub fn resets<'a>(&'a self, writes: &'a [SchemaKey]) -> Option<impl Iterator<Item = &'a SchemaKey> + 'a> {
        let keep: &[SchemaKey] = match self {
            IdlePolicy::Invoke | IdlePolicy::SkipIfInitial => return None,
            IdlePolicy::ResetState => &[],
            IdlePolicy::ResetStateExcept(keep) => keep,
        };
        Some(writes.iter().filter(move |key| !keep.contains(key)))
    }
}

/// The function an entry runs. The in-process Rust binding calls it directly.
pub type EntryFn = fn(&mut Invocation<'_>) -> Result<(), Fault>;

/// Where an entry's code is.
#[derive(Clone, Copy, Debug)]
pub enum EntryCode {
    /// A Rust function in this process.
    Native(EntryFn),
    /// Entry number `index` of a loaded module. The host's backend for that
    /// module runs it; the descriptor alone cannot.
    Loaded { index: u32 },
}

/// A parameter that a move states for this entry
/// (`params: ({ "reach": 140.0 })`). Content admission checks each move
/// against it.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamSpec {
    pub name: Name,
    /// `bool`, `f32`, `vec2` or a text.
    pub kind: crate::FieldKind,
    /// The value when a move leaves it out. `None`: each move states it.
    pub initial: Option<crate::Value>,
}

impl ParamSpec {
    /// `Err` says why no move can state this parameter.
    pub fn validate(&self) -> Result<(), String> {
        if !matches!(self.kind, crate::FieldKind::Bool | crate::FieldKind::F32 | crate::FieldKind::Vec2 | crate::FieldKind::Text { .. }) {
            return Err(format!("the parameter `{}` is not a bool, f32, vec2 or text", self.name));
        }
        match &self.initial {
            Some(value) => value.conforms(&self.kind, 0).map_err(|error| format!("the parameter `{}`: {error}", self.name)),
            None => Ok(()),
        }
    }

    fn put(&self, out: &mut Vec<u8>) {
        crate::wire::put_str(out, &self.name);
        self.kind.put(out);
        crate::wire::put_opt(out, self.initial.as_ref(), |out, value| value.put_wire(out));
    }

    fn read(r: &mut crate::wire::WireReader<'_>) -> Result<Self, crate::wire::WireError> {
        let name = r.str()?.to_owned().into();
        let kind = crate::FieldKind::read(r)?;
        let initial = r.opt(|r| crate::Value::read_wire(&kind, r))?;
        Ok(Self { name, kind, initial })
    }
}

/// One entry point of a module.
#[derive(Clone, Debug)]
pub struct EntryDescriptor {
    /// Stable inside the module.
    pub key: Name,
    pub phase: Phase,
    pub trigger: TriggerBinding,
    /// Observation ports the entry reads.
    pub reads: Vec<PortKey>,
    /// Conditions that the host answers before each call.
    pub asks: Vec<crate::AskSpec>,
    /// Tables of the game that the entry reads, by name.
    pub tables: Vec<Name>,
    /// Each observation owner decodes its own settings at admission.
    pub queries: Vec<(PortKey, Vec<u8>)>,
    /// What a move states for this entry: legal on a trigger whose value has
    /// authored params (`move_effect`, `struck`).
    pub params: Vec<ParamSpec>,
    /// Schemas whose records the entry may read and write.
    pub writes: Vec<SchemaKey>,
    /// Request ports the entry submits to.
    pub requests: Vec<PortKey>,
    /// Entries (`provider::module/entry`) that must run before this one in the
    /// same phase. Admission refuses a cycle.
    pub after: Vec<Name>,
    /// Statically required action_result entry paths in this module.
    pub replies: Vec<Name>,
    pub limits: Limits,
    pub on_idle: IdlePolicy,
    pub run: EntryCode,
}

impl EntryDescriptor {
    pub fn query<P: crate::script::QueryPort>(&mut self, settings: P::Settings) {
        if !self.reads.contains(&P::KEY) {
            self.reads.push(P::KEY);
        }
        let mut bytes = Vec::new();
        crate::structure::put(&settings, &mut bytes);
        self.queries.push((P::KEY, bytes));
    }

    /// Admission replaces this declaration with the requests that the phase offers.
    pub const PHASE_REQUESTS: PortKey = PortKey::new("phase.*", 0);


    /// A native entry that reads, writes and asks for nothing. State the rest
    /// with the struct update syntax:
    /// `EntryDescriptor { requests, ..EntryDescriptor::new(..) }`.
    pub fn new(key: impl Into<Name>, phase: Phase, trigger: TriggerBinding, run: EntryFn) -> Self {
        Self {
            key: key.into(),
            phase,
            trigger,
            reads: Vec::new(),
            writes: Vec::new(),
            requests: Vec::new(),
            after: Vec::new(),
            replies: Vec::new(),
            asks: Vec::new(),
            queries: Vec::new(),
            tables: Vec::new(),
            params: Vec::new(),
            limits: Limits::default(),
            on_idle: IdlePolicy::default(),
            run: EntryCode::Native(run),
        }
    }
}

/// A [`ModuleDescriptor`] of Rust code in the calling crate, with no state and
/// no entries yet. A macro, because `env!` must name the crate that calls it.
#[macro_export]
macro_rules! native_module {
    ($provider:expr, $key:expr) => {
        $crate::ModuleDescriptor {
            key: $crate::ModuleKey::new($provider, $key),
            api: $crate::API_VERSION,
            code: $crate::CodeIdentity::StaticNative {
                build: None,
                crate_name: env!("CARGO_PKG_NAME").into(),
                version: env!("CARGO_PKG_VERSION").into(),
            },
            schemas: Vec::new(),
            entries: Vec::new(),
        }
    };
}

/// The complete declaration of a module.
#[derive(Clone, Debug)]
pub struct ModuleDescriptor {
    pub key: ModuleKey,
    pub api: ApiVersion,
    pub code: CodeIdentity,
    pub schemas: Vec<StateSchema>,
    pub entries: Vec<EntryDescriptor>,
}

impl ModuleDescriptor {
    /// A presentation module has at least one entry and no simulation entries.
    pub fn is_presentation(&self) -> bool {
        !self.entries.is_empty() && self.entries.iter().all(|entry| entry.phase == phases::CAMERA_POLICY)
    }

    /// The full name of one of this module's entries: `provider::module/entry`.
    pub fn entry_path(&self, entry: &EntryDescriptor) -> String {
        format!("{}/{}", self.key, entry.key)
    }

    /// The mechanical identity of the descriptor: everything admission reads,
    /// with schema shapes by digest. The entry function pointer is not part of
    /// it — the code identity stands for the code.
    pub fn identity_digest(&self) -> u64 {
        let mut d = Digest::new();
        d.str(&self.key.provider).str(&self.key.key);
        d.u16(self.api.major).u16(self.api.minor);
        match &self.code {
            CodeIdentity::StaticNative {
                crate_name,
                version,
                build,
            } => {
                d.u8(1).str(crate_name).str(version).u8(u8::from(build.is_some()));
                if let Some(build) = build { d.bytes(build); }
            }
            CodeIdentity::Loaded { abi, digest } => {
                d.u8(2).str(abi).u64(*digest);
            }
        }
        d.u32(self.schemas.len() as u32);
        for schema in &self.schemas {
            d.u64(schema.shape_digest());
        }
        d.u32(self.entries.len() as u32);
        for entry in &self.entries {
            d.str(&entry.key).str(&entry.phase.0);
            d.str(&entry.trigger.port.name)
                .u16(entry.trigger.port.version)
                .str(&entry.trigger.selector);
            for list in [&entry.reads, &entry.requests] {
                d.u32(list.len() as u32);
                for port in list {
                    d.str(&port.name).u16(port.version);
                }
            }
            d.u32(entry.writes.len() as u32);
            for key in &entry.writes {
                key.digest_into(&mut d);
            }
            d.u32(entry.after.len() as u32);
            for after in &entry.after {
                d.str(after);
            }
            d.u32(entry.replies.len() as u32);
            for reply in &entry.replies { d.str(reply); }
            d.u32(entry.asks.len() as u32);
            for ask in &entry.asks { d.str(&ask.name).str(&ask.line); }
            d.u32(entry.queries.len() as u32);
            for (key, bytes) in &entry.queries {
                d.str(&key.name).u16(key.version).u32(bytes.len() as u32).bytes(bytes);
            }
            d.u32(entry.tables.len() as u32);
            for table in &entry.tables { d.str(table); }
            d.u32(entry.params.len() as u32);
            for param in &entry.params {
                let mut bytes = Vec::new();
                param.put(&mut bytes);
                d.bytes(&bytes);
            }
            d.u32(entry.limits.max_requests);
            match &entry.on_idle {
                IdlePolicy::Invoke => {
                    d.u8(0);
                }
                IdlePolicy::ResetState => {
                    d.u8(1);
                }
                IdlePolicy::ResetStateExcept(keep) => {
                    d.u8(2).u32(keep.len() as u32);
                    for key in keep {
                        key.digest_into(&mut d);
                    }
                }
                IdlePolicy::SkipIfInitial => { d.u8(3); }
            }
        }
        d.finish()
    }
}

impl ModuleDescriptor {
    /// The descriptor on the wire. Entry code is not encoded: a decoded
    /// descriptor's entries are `EntryCode::Loaded` in declaration order.
    pub fn put(&self, out: &mut Vec<u8>) {
        use crate::wire::*;
        put_str(out, &self.key.provider);
        put_str(out, &self.key.key);
        put_u16(out, self.api.major);
        put_u16(out, self.api.minor);
        put_u32(out, self.schemas.len() as u32);
        for schema in &self.schemas {
            schema.put(out);
        }
        put_u32(out, self.entries.len() as u32);
        for entry in &self.entries {
            put_str(out, &entry.key);
            put_str(out, &entry.phase.0);
            entry.trigger.port.put(out);
            put_str(out, &entry.trigger.selector);
            for list in [&entry.reads, &entry.requests] {
                put_u32(out, list.len() as u32);
                for port in list {
                    port.put(out);
                }
            }
            put_u32(out, entry.writes.len() as u32);
            for key in &entry.writes {
                key.put(out);
            }
            put_u32(out, entry.after.len() as u32);
            for after in &entry.after {
                put_str(out, after);
            }
            put_u32(out, entry.replies.len() as u32);
            for reply in &entry.replies { put_str(out, reply); }
            crate::AskSpec::put_list(&entry.asks, out);
            put_u32(out, entry.queries.len() as u32);
            for (port, bytes) in &entry.queries {
                port.put(out);
                crate::wire::put_bytes(out, bytes);
            }
            put_u32(out, entry.tables.len() as u32);
            for table in &entry.tables { put_str(out, table); }
            put_u32(out, entry.params.len() as u32);
            for param in &entry.params { param.put(out); }
            put_u32(out, entry.limits.max_requests);
            match &entry.on_idle {
                IdlePolicy::Invoke => put_u8(out, 0),
                IdlePolicy::ResetState => put_u8(out, 1),
                IdlePolicy::ResetStateExcept(keep) => {
                    put_u8(out, 2);
                    put_u32(out, keep.len() as u32);
                    for key in keep {
                        key.put(out);
                    }
                }
                IdlePolicy::SkipIfInitial => put_u8(out, 3),
            }
        }
    }

    /// Decode a descriptor that a loaded module published. Its code identity
    /// is `Loaded` with digest 0 until the host fills it in.
    pub fn read(r: &mut crate::wire::WireReader<'_>, abi: &'static str) -> Result<Self, crate::wire::WireError> {
        let key = ModuleKey {
            provider: r.str()?.to_owned().into(),
            key: r.str()?.to_owned().into(),
        };
        let api = ApiVersion {
            major: r.u16()?,
            minor: r.u16()?,
        };
        let n = r.read_len()?;
        let schemas = (0..n)
            .map(|_| StateSchema::read(r))
            .collect::<Result<Vec<_>, _>>()?;
        let n = r.read_len()?;
        let mut entries = Vec::with_capacity(n.min(256));
        for index in 0..n {
            let key: Name = r.str()?.to_owned().into();
            let phase = Phase(r.str()?.to_owned().into());
            let port = PortKey::read(r)?;
            let selector: Name = r.str()?.to_owned().into();
            let mut lists = [Vec::new(), Vec::new()];
            for list in &mut lists {
                let m = r.read_len()?;
                *list = (0..m).map(|_| PortKey::read(r)).collect::<Result<_, _>>()?;
            }
            let [reads, requests] = lists;
            let m = r.read_len()?;
            let writes = (0..m).map(|_| SchemaKey::read(r)).collect::<Result<_, _>>()?;
            let m = r.read_len()?;
            let after = (0..m)
                .map(|_| r.str().map(|s| Name::from(s.to_owned())))
                .collect::<Result<_, _>>()?;
            let m = r.read_len()?;
            let replies = (0..m).map(|_| r.str().map(|s| Name::from(s.to_owned())))
                .collect::<Result<_, _>>()?;
            let asks = crate::AskSpec::read_list(r)?;
            let m = r.read_len()?;
            let queries = (0..m).map(|_| Ok((PortKey::read(r)?, r.bytes()?.to_vec())))
                .collect::<Result<Vec<_>, crate::wire::WireError>>()?;
            let m = r.read_len()?;
            let tables = (0..m).map(|_| r.str().map(|s| Name::from(s.to_owned()))).collect::<Result<_, _>>()?;
            let m = r.read_len()?;
            let params = (0..m).map(|_| ParamSpec::read(r)).collect::<Result<_, _>>()?;
            let limits = Limits {
                max_requests: r.u32()?,
            };
            let on_idle = match r.u8()? {
                0 => IdlePolicy::Invoke,
                1 => IdlePolicy::ResetState,
                2 => {
                    let n = r.read_len()?;
                    IdlePolicy::ResetStateExcept((0..n).map(|_| SchemaKey::read(r)).collect::<Result<_, _>>()?)
                }
                3 => IdlePolicy::SkipIfInitial,
                other => return Err(crate::wire::WireError::BadTag(other)),
            };
            entries.push(EntryDescriptor {
                key,
                phase,
                trigger: TriggerBinding { port, selector },
                reads,
                writes,
                requests,
                after,
                replies,
                asks,
                tables,
                queries,
                params,
                limits,
                on_idle,
                run: EntryCode::Loaded {
                    index: index as u32,
                },
            });
        }
        Ok(Self {
            key,
            api,
            code: CodeIdentity::Loaded {
                abi: Name::Borrowed(abi),
                digest: 0,
            },
            schemas,
            entries,
        })
    }
}
