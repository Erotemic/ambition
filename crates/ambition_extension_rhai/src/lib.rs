//! The Rhai backend of the extension host.
//!
//! A script supplies the entries of a module the game already declares: the
//! module's descriptor (its entries, phases, ports, schemas and limits) is
//! the declared one, and the script gives the code. An entry the script
//! defines (a function named like the entry, with no parameters) runs from
//! the script; an entry it does not define runs the module's native code, so
//! a module can move to script one entry at a time.
//!
//! Or a script declares a module of its own, which the game does not link:
//! its `fn declare()` returns the declaration ([`declare`]), and every entry
//! is the script's.
//!
//! An entry runs with the invocation bound as `this`:
//!
//! ```text
//! fn turret() {
//!     let c = this.state.cadence;
//!     c.cooldown_s -= this.dt;
//!     ...
//!     this.requests.push(#{ port: "sound", value: #{ cue: "world.rock.hit", at: this.trigger.position } });
//!     this.state.cadence = c;
//! }
//! ```
//!
//! (`inv` fields: [`ambition_extension_sdk::script`].) The SDK decodes and
//! encodes the invocation exactly as for a compiled guest, so every check a
//! compiled module meets applies; a fault stages nothing.
//!
//! What the engine is configured to guarantee:
//!
//! - **The engine's numbers.** `f32_float`; and float comparisons are exact
//!   ([`exact_float_comparisons`]): Rhai's built-ins compare within
//!   `f32::EPSILON`, which fired the sentry a tick early in the bake-off.
//! - **No hidden state or input.** A Rhai function cannot see a mutable
//!   global, each invocation gets a fresh scope and a fresh `this`, there is
//!   no clock (`no_time`). Libraries use captured source, with no file input at runtime.
//! - **Bounded work.** An operation budget, call depth, expression depth and
//!   data sizes; a script that exceeds one faults.
//! - **Early refusal.** A syntax error or an undeclared variable refuses the
//!   file when it loads (`strict_variables`); reading a field a table lacks
//!   is an error, not `()`.

use std::sync::Arc;

pub mod declare;
mod tables;
mod source;
pub use source::{LibraryLimits, LibrarySource};

use ambition_extension_host::ModuleBackend;
use ambition_extension_sdk::EntryTables;
use ambition_extension_sdk::script::{ScriptPorts, ScriptValue, invoke_script};
use ambition_extension_sdk::{EntryCode, ModuleDescriptor, ModuleKey};
use rhai::{AST, Dynamic, Engine, FLOAT, INT};

/// The code identity's ABI: the language and the engine configuration that
/// gives a script its meaning. A change to the configuration (the number
/// type, the comparisons, the binding) is a new ABI name.
pub const ABI: &str = "rhai-f32-exact/5";

/// The operations one invocation may spend.
pub const DEFAULT_MAX_OPERATIONS: u64 = 200_000;

struct ScriptedModule {
    /// The declared module, with its native code: an entry the script does
    /// not define runs it.
    native: ModuleDescriptor,
    ast: AST,
    /// For each entry, whether the script defines it.
    scripted: Vec<bool>,
    /// For each entry, its schemas' names in `this.state`.
    state: Vec<ambition_extension_sdk::script::EntryStateNames>,
}

/// One prepared script's modules, ready to run.
pub struct RhaiModules {
    engine: Arc<Engine>,
    modules: Vec<ScriptedModule>,
    keys: Vec<ModuleKey>,
    ports: Arc<ScriptPorts>,
    /// The file, for diagnostics.
    source: Arc<str>,
}

/// The configured engine (see the crate documentation).
pub fn engine(max_operations: u64) -> Engine {
    let mut engine = Engine::new();
    engine.set_max_operations(max_operations);
    engine.set_max_call_levels(32);
    engine.set_max_expr_depths(64, 64);
    set_value_limits(&mut engine, LibraryLimits::default());
    engine.set_strict_variables(true);
    engine.set_fail_on_invalid_map_property(true);
    tables::register(&mut engine);
    engine.set_module_resolver(rhai::module_resolvers::DummyModuleResolver::new());
    exact_float_comparisons(&mut engine);
    engine
}

fn set_value_limits(engine: &mut Engine, limits: LibraryLimits) {
    engine.set_max_string_size(limits.max_value_text_bytes);
    engine.set_max_array_size(limits.max_value_collection_entries);
    engine.set_max_map_size(limits.max_value_collection_entries);
}

/// `request(alias, value)`: the request `#{ port: alias, value }` with its
/// value checked against the port's description and its defaults filled, for
/// `this.requests.push(..)`. A misspelt field, a wrong kind, a port that is
/// not a request, or no such port is an error AT THE CALL, so it names the
/// script's line and column. (A plain map pushed to `this.requests` is
/// checked too, but only after the entry returns, without a position.)
fn register_request(engine: &mut Engine, ports: Arc<ScriptPorts>) {
    engine.register_fn(
        "request",
        move |alias: &str, value: rhai::Map| -> Result<rhai::Map, Box<rhai::EvalAltResult>> {
            let entry = ports.by_alias(alias).ok_or_else(|| {
                let names: Vec<&str> = ports
                    .entries()
                    .iter()
                    .filter(|e| e.role == ambition_extension_sdk::PortRole::Request)
                    .map(|e| e.alias.as_ref())
                    .collect();
                format!("request: no port named `{alias}` (the request ports are {names:?})")
            })?;
            if entry.role != ambition_extension_sdk::PortRole::Request {
                return Err(format!("request: `{alias}` is not a request port").into());
            }
            let checked = from_dynamic(Dynamic::from_map(value))
                .and_then(|v| (entry.check)(&v))
                .map_err(|e| format!("request `{alias}`: {e}"))?;
            let mut request = rhai::Map::new();
            request.insert("port".into(), Dynamic::from(alias.to_owned()));
            request.insert("value".into(), to_dynamic(checked));
            Ok(request)
        },
    );
}

/// Rhai's built-in float comparisons are tolerant: within `f32::EPSILON`,
/// absolute when either side is zero, relative otherwise (`1.1e-8 > 0.0` is
/// false). The engine compares exactly, and so must its scripts. The
/// `unchecked` feature would compare exactly but also drop the operation
/// budget; instead the fast built-in operators are turned off and exact
/// comparisons registered for every float pairing.
pub fn exact_float_comparisons(engine: &mut Engine) {
    engine.set_fast_operators(false);
    macro_rules! exact {
        ($op:literal, $f:expr) => {
            engine.register_fn($op, |a: FLOAT, b: FLOAT| -> bool { $f(a, b) });
            engine.register_fn($op, |a: FLOAT, b: INT| -> bool { $f(a, b as FLOAT) });
            engine.register_fn($op, |a: INT, b: FLOAT| -> bool { $f(a as FLOAT, b) });
        };
    }
    exact!("==", |a: FLOAT, b: FLOAT| a == b);
    exact!("!=", |a: FLOAT, b: FLOAT| a != b);
    exact!(">", |a: FLOAT, b: FLOAT| a > b);
    exact!(">=", |a: FLOAT, b: FLOAT| a >= b);
    exact!("<", |a: FLOAT, b: FLOAT| a < b);
    exact!("<=", |a: FLOAT, b: FLOAT| a <= b);
}

/// Captured script and library code, ready for module binding.
pub struct PreparedScript {
    engine: Arc<Engine>,
    ast: AST,
    ports: Arc<ScriptPorts>,
    source: Arc<str>,
    digest: u64,
    libraries: Vec<String>,
}

impl PreparedScript {
    /// Prepare a source file with no external libraries.
    pub fn new(
        source: &str,
        text: &str,
        ports: ScriptPorts,
        max_operations: u64,
    ) -> Result<Self, String> {
        Self::with_libraries(source, text, ports, max_operations, LibraryLimits::default(), |id| {
            Err(format!("no source provider supplies {id:?}"))
        })
    }

    /// Capture and compile every imported library before binding or invocation.
    /// IDs are bundle-relative paths. The reader is used only during preparation.
    pub fn with_libraries(
        source: &str,
        text: &str,
        ports: ScriptPorts,
        max_operations: u64,
        limits: LibraryLimits,
        mut read: impl FnMut(&str) -> Result<LibrarySource, String>,
    ) -> Result<Self, String> {
        let ports = Arc::new(ports);
        let mut engine = engine(max_operations);
        set_value_limits(&mut engine, limits);
        register_request(&mut engine, ports.clone());
        let compiled = source::compile(&mut engine, source, text, limits, &mut read)?;
        let mut identity = ambition_extension_sdk::digest::Digest::new();
        identity.str("ambition.rhai.execution/1").u64(compiled.digest).u64(max_operations)
            .u64(limits.max_imports as u64).u64(limits.max_value_text_bytes as u64)
            .u64(limits.max_value_collection_entries as u64);
        Ok(Self {
            engine: Arc::new(engine),
            ast: compiled.entry,
            ports,
            source: Arc::from(source),
            digest: identity.finish(),
            libraries: compiled.libraries,
        })
    }

    /// The captured library IDs, in stable order.
    pub fn libraries(&self) -> &[String] { &self.libraries }

    /// Bind a declared source module. Every entry must be defined in the source.
    pub fn bind_declared(&self) -> Result<(Arc<RhaiModules>, Vec<ModuleDescriptor>), String> {
        self.bind(self.declaration()?, true)
    }

    /// Bind the source declaration, or select a linked module by file stem.
    pub fn bind_file(
        &self,
        stem: &str,
        linked: &[ambition_extension_host::DeclaredModule],
    ) -> Result<(Arc<RhaiModules>, Vec<ModuleDescriptor>), String> {
        let own_declaration = declares_a_module(&self.ast);
        let declared = if own_declaration {
            self.declaration()?
        } else {
            module_for_file(stem, linked)?.clone()
        };
        self.bind(declared, own_declaration)
    }

    fn declaration(&self) -> Result<ModuleDescriptor, String> {
        if !declares_a_module(&self.ast) {
            return Err(format!(
                "{}: declares no module (no `fn declare()`)",
                self.source
            ));
        }
        let table: Dynamic = self
            .engine
            .call_fn(&mut rhai::Scope::new(), &self.ast, "declare", ())
            .map_err(|e| format!("{}: declare(): {e}", self.source))?;
        declare::descriptor(&table, &self.ports).map_err(|e| format!("{}: {e}", self.source))
    }

    fn bind(
        &self,
        mut native: ModuleDescriptor,
        require_all: bool,
    ) -> Result<(Arc<RhaiModules>, Vec<ModuleDescriptor>), String> {
        let scripted: Vec<bool> = native
            .entries
            .iter()
            .map(|entry| {
                self.ast
                    .iter_functions()
                    .any(|f| f.name == entry.key.as_ref() && f.params.is_empty())
            })
            .collect();
        if require_all {
            if let Some((missing, _)) = native
                .entries
                .iter()
                .zip(&scripted)
                .find(|(_, scripted)| !**scripted)
            {
                return Err(format!(
                    "{}: declares entry \"{}\" and defines no function `{}()` for it",
                    self.source, missing.key, missing.key
                ));
            }
        }
        if !scripted.iter().any(|s| *s) {
            let names: Vec<&str> = native.entries.iter().map(|e| e.key.as_ref()).collect();
            return Err(format!(
                "{}: defines none of the entries of module {} (functions with no parameters named {names:?})",
                self.source, native.key
            ));
        }
        // Only an entry the script runs needs script names; a native entry
        // keeps its own records whatever their short names.
        let state = scripted
            .iter()
            .enumerate()
            .map(|(entry, scripted)| match scripted {
                true => ambition_extension_sdk::script::EntryStateNames::of(&native, entry),
                false => Ok(Default::default()),
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("{}: {e}", self.source))?;
        let mut declared = native.clone();
        // The guest can encode each script request. The host admits only the
        // subset that the phase offers and checks each returned request.
        for entry in &mut native.entries {
            if entry.requests == [ambition_extension_sdk::EntryDescriptor::PHASE_REQUESTS] {
                entry.requests = self.ports.entries().iter()
                    .filter(|port| port.role == ambition_extension_sdk::PortRole::Request)
                    .map(|port| port.key.clone()).collect();
            }
        }
        declared.code = ambition_extension_sdk::CodeIdentity::Loaded {
            abi: ABI.into(),
            digest: self.digest,
        };
        for (index, entry) in declared.entries.iter_mut().enumerate() {
            entry.run = EntryCode::Loaded {
                index: index as u32,
            };
        }
        let keys = vec![native.key.clone()];
        let backend = Arc::new(RhaiModules {
            engine: self.engine.clone(),
            modules: vec![ScriptedModule {
                native,
                ast: self.ast.clone(),
                scripted,
                state,
            }],
            keys,
            ports: self.ports.clone(),
            source: Arc::from(format!("{} (generation {:016x})", self.source, self.digest)),
        });
        Ok((backend, vec![declared]))
    }
}

impl RhaiModules {
    /// Compile `text` as the code of `native`. Entries absent from the script
    /// keep their native code. A syntax error names `source` and its position.
    pub fn load(
        source: &str,
        text: &str,
        native: ModuleDescriptor,
        ports: ScriptPorts,
        max_operations: u64,
    ) -> Result<(Arc<Self>, Vec<ModuleDescriptor>), String> {
        PreparedScript::new(source, text, ports, max_operations)?.bind(native, false)
    }

    /// Compile a script that declares its own module through `fn declare()`.
    /// Every declared entry must have a function in the script.
    pub fn load_declared(
        source: &str,
        text: &str,
        ports: ScriptPorts,
        max_operations: u64,
    ) -> Result<(Arc<Self>, Vec<ModuleDescriptor>), String> {
        PreparedScript::new(source, text, ports, max_operations)?.bind_declared()
    }

    /// Compile one file. Its declaration supplies the module when present.
    /// Otherwise, `stem` selects a linked module. Compilation precedes lookup
    /// so invalid source always reports its syntax error and position.
    pub fn load_file(
        source: &str,
        text: &str,
        stem: &str,
        linked: &[ambition_extension_host::DeclaredModule],
        ports: ScriptPorts,
        max_operations: u64,
    ) -> Result<(Arc<Self>, Vec<ModuleDescriptor>), String> {
        PreparedScript::new(source, text, ports, max_operations)?.bind_file(stem, linked)
    }

    /// Whether entry `entry` of module `module` runs from the script.
    pub fn is_scripted(&self, module: u32, entry: u32) -> bool {
        self.modules
            .get(module as usize)
            .and_then(|m| m.scripted.get(entry as usize))
            .copied()
            .unwrap_or(false)
    }
}

impl ModuleBackend for RhaiModules {
    fn invoke(&self, module: u32, entry: u32, input: &[u8], tables: &EntryTables) -> Result<Vec<u8>, String> {
        let m = self
            .modules
            .get(module as usize)
            .ok_or_else(|| format!("no module {module}"))?;
        if !m.scripted.get(entry as usize).copied().unwrap_or(false) {
            return Ok(ambition_extension_sdk::abi::invoke_one(
                &m.native, entry, input, ambition_extension_sdk::Tables::Here(tables),
            ));
        }
        Ok(invoke_script(
            &m.native,
            entry,
            input,
            self.ports.as_ref(),
            &m.state[entry as usize],
            |key, inv| {
                let mut this = to_dynamic(inv);
                if let Ok(mut this) = this.as_map_mut() {
                    this.insert("tables".into(), tables::of_call(tables));
                }
                let options = rhai::CallFnOptions::new()
                    .eval_ast(true)
                    .bind_this_ptr(&mut this);
                let _: Dynamic = self
                    .engine
                    .call_fn_with_options(options, &mut rhai::Scope::new(), &m.ast, key, ())
                    .map_err(|e| format!("{}: {e}", self.source))?;
                // The tables are the host's: they do not leave the script.
                if let Ok(mut this) = this.as_map_mut() {
                    this.remove("tables");
                }
                from_dynamic(this).map_err(|e| format!("{}: inv: {e}", self.source))
            },
        ))
    }

    fn module_index(&self, key: &ModuleKey) -> Option<u32> {
        self.keys
            .iter()
            .position(|known| known == key)
            .map(|index| index as u32)
    }
}

/// Whether the compiled script declares its own module (`fn declare()`).
pub fn declares_a_module(ast: &AST) -> bool {
    ast.iter_functions()
        .any(|f| f.name == "declare" && f.params.is_empty())
}

/// A script value as a Rhai value.
pub fn to_dynamic(value: ScriptValue) -> Dynamic {
    match value {
        ScriptValue::Unit => Dynamic::UNIT,
        ScriptValue::Bool(v) => Dynamic::from_bool(v),
        ScriptValue::Int(v) => Dynamic::from_int(v as INT),
        ScriptValue::Num(v) => Dynamic::from_float(v as FLOAT),
        ScriptValue::Text(v) => Dynamic::from(v),
        ScriptValue::List(items) => Dynamic::from_array(items.into_iter().map(to_dynamic).collect()),
        ScriptValue::Map(fields) => Dynamic::from_map(
            fields
                .into_iter()
                .map(|(k, v)| (k.into(), to_dynamic(v)))
                .collect(),
        ),
    }
}

/// A Rhai value as a script value. An unsupported value gives an error that
/// identifies its type.
pub fn from_dynamic(value: Dynamic) -> Result<ScriptValue, String> {
    if value.is_unit() {
        return Ok(ScriptValue::Unit);
    }
    if let Ok(v) = value.as_bool() {
        return Ok(ScriptValue::Bool(v));
    }
    if let Ok(v) = value.as_int() {
        return Ok(ScriptValue::Int(v as i64));
    }
    if let Ok(v) = value.as_float() {
        return Ok(ScriptValue::Num(v as f32));
    }
    if value.is_string() {
        return Ok(ScriptValue::Text(value.into_string().map_err(|t| format!("text: {t}"))?));
    }
    if value.is_array() {
        let items = value.into_array().map_err(|t| format!("list: {t}"))?;
        return Ok(ScriptValue::List(
            items.into_iter().map(from_dynamic).collect::<Result<_, _>>()?,
        ));
    }
    if value.is_map() {
        let map = value.cast::<rhai::Map>();
        return Ok(ScriptValue::Map(
            map.into_iter()
                .map(|(k, v)| Ok((k.into(), from_dynamic(v)?)))
                .collect::<Result<_, String>>()?,
        ));
    }
    Err(format!(
        "a value of type {} cannot leave a script",
        value.type_name()
    ))
}

/// The linked module a script file supplies code for: the file's stem names
/// it, by key (`sentry.rhai`) or by provider and key (`ambition.sentry.rhai`).
/// No match, or a key two providers share, is an error naming the choices.
pub fn module_for_file<'a>(
    stem: &str,
    linked: &'a [ambition_extension_host::DeclaredModule],
) -> Result<&'a ModuleDescriptor, String> {
    let matches: Vec<&ModuleDescriptor> = linked
        .iter()
        .map(|m| &m.descriptor)
        .filter(|d| {
            stem == d.key.key.as_ref() || stem == format!("{}.{}", d.key.provider, d.key.key)
        })
        .collect();
    match matches.as_slice() {
        [one] => Ok(one),
        [] => {
            let mut names: Vec<String> = linked
                .iter()
                .map(|m| m.descriptor.key.key.to_string())
                .collect();
            names.sort();
            names.dedup();
            Err(format!(
                "the game links no module named {stem:?}; it links {names:?}"
            ))
        }
        many => Err(format!(
            "{stem:?} names {} linked modules ({:?}): name the file <provider>.<key>",
            many.len(),
            many.iter().map(|d| d.key.to_string()).collect::<Vec<_>>()
        )),
    }
}

#[cfg(test)]
mod tests {
    use ambition_extension_sdk::*;

    struct Tick;
    impl Port for Tick {
        const KEY: PortKey = PortKey::new("test.tick", 1);
        const ROLE: PortRole = PortRole::Trigger;
        type Value = u32;
        fn encode(value: &u32, out: &mut Vec<u8>) { wire::put_u32(out, *value); }
        fn decode(r: &mut wire::WireReader<'_>) -> Result<u32, wire::WireError> { r.u32() }
    }
    ambition_extension_sdk::script_port!(Tick);

    const CLOCK: &str = r#"
        fn declare() {
            #{ provider: "test", key: "clock",
               schemas: [#{ key: "count", attachment: "body", fields: [
                   #{tag: 1, name: "ticks", kind: "u32"}
               ]}],
               entries: [#{ key: "tick", phase: "actor_think",
                   trigger: #{ port: "tick", selector: "clock" },
                   writes: ["count"], asks: #{ open: "world.switch_on a", shut: "world.switch_on b" },
                   tables: ["levels"], params: [#{ name: "reach", kind: "f32", initial: 90 }], limit: 1
               }]
            }
        }
        fn tick() { this.state.count.ticks += 1; }
    "#;

    fn native_clock() -> ModuleDescriptor {
        ModuleDescriptor {
            key: ModuleKey::new("test", "clock"), api: API_VERSION,
            code: CodeIdentity::StaticNative { build: None, crate_name: "clock".into(), version: "1".into() },
            schemas: vec![StateSchema {
                key: SchemaKey::new("test", "count", 1), attachment: Attachment::Body,
                save: SaveEligibility::Transient, fields: vec![FieldDecl::new(1, "ticks", FieldKind::U32)],
            }],
            entries: vec![EntryDescriptor {
                replies: Vec::new(),
                asks: vec![AskSpec::new("shut", "world.switch_on b"), AskSpec::new("open", "world.switch_on a")],
                queries: Vec::new(),
                tables: vec!["levels".into()],
                params: vec![ParamSpec { name: "reach".into(), kind: FieldKind::F32, initial: Some(Value::F32(90.0)) }],
                key: "tick".into(), phase: phases::ACTOR_THINK,
                trigger: TriggerBinding { port: Tick::KEY, selector: "clock".into() },
                reads: vec![], writes: vec![SchemaKey::new("test", "count", 1)], requests: vec![], after: vec![],
                limits: Limits { max_requests: 1 }, on_idle: IdlePolicy::Invoke,
                run: EntryCode::Native(|inv| {
                    let record = inv.state(&SchemaKey::new("test", "count", 1))?;
                    let count = record.get(FieldRef(0)).unwrap().as_u32().unwrap();
                    record.set(FieldRef(0), Value::U32(count + 1)).unwrap();
                    Ok(())
                }),
            }],
        }
    }

    fn declared_clock(text: &str) -> ModuleDescriptor {
        let mut ports = script::ScriptPorts::default();
        ports.add::<Tick>("tick");
        super::RhaiModules::load_declared("clock.rhai", text, ports, super::DEFAULT_MAX_OPERATIONS)
            .unwrap().1.remove(0)
    }

    /// A script reads the game's rows by name, a mistake names what there is,
    /// and no call can change a row for the next one.
    #[test]
    fn a_script_reads_a_table_and_cannot_change_it() {
        use ambition_extension_host::ModuleBackend as _;
        let shape = vec![FieldDecl::new(1, "seconds", FieldKind::U32), FieldDecl::new(2, "wind", FieldKind::Vec2)];
        let row = |seconds| Record::from_values(vec![Value::U32(seconds), Value::Vec2([0.0, -1.5])]);
        let table = ScriptTable::new(shape, [("one".into(), row(90)), ("two".into(), row(120))]).unwrap();
        let tables = [(Name::from("levels"), std::sync::Arc::new(table))];
        let run = |body: &str| {
            let text = CLOCK.replace("this.state.count.ticks += 1;", body);
            let mut ports = script::ScriptPorts::default();
            ports.add::<Tick>("tick");
            let (backend, modules) =
                super::RhaiModules::load_declared("clock.rhai", &text, ports, super::DEFAULT_MAX_OPERATIONS).unwrap();
            let state = [(modules[0].schemas[0].key.clone(), modules[0].schemas[0].initial_record())];
            let mut trigger = Vec::new();
            Tick::encode(&1, &mut trigger);
            let mut answers = Vec::new();
            ask::AnswersPort::encode(&vec![("open".into(), Some(true)), ("shut".into(), None)], &mut answers);
            let input = abi::InvocationInput {
                clock: InvocationClock::Simulation { tick: 1, dt: 0.1 },
                occurrence: None,
                trigger_port: &Tick::KEY,
                trigger: &trigger,
                observations: &[(ask::AnswersPort::KEY, answers)],
                state: &state,
            }
            .encode();
            let output = backend.invoke(0, 0, &input, &tables).unwrap();
            match abi::read_output(&output, |_| Some(&modules[0].schemas[0])).unwrap() {
                abi::InvocationOutput::Ok { state, .. } => Ok(state[0].1.get(FieldRef(0)).unwrap().as_u32().unwrap()),
                abi::InvocationOutput::Fault(message) => Err(message),
            }
        };
        assert_eq!(run("this.state.count.ticks = this.tables.levels.two.seconds;"), Ok(120));
        assert_eq!(run("let name = \"one\"; this.state.count.ticks = this.tables.levels[name].seconds;"), Ok(90));
        assert_eq!(run("if this.tables.levels.one.wind[1] < -1.0 { this.state.count.ticks = 7; }"), Ok(7));
        assert_eq!(
            run("for name in this.tables.levels.names() { this.state.count.ticks += this.tables.levels[name].seconds; }"),
            Ok(210)
        );
        assert_eq!(run("if !this.tables.levels.contains(\"six\") && this.asks.open { this.state.count.ticks = 1; }"), Ok(1));
        assert!(run("let x = this.tables.levels.six.seconds;").unwrap_err().contains("no row `six`"));
        assert!(run("let x = this.tables.levels.one.secnds;").unwrap_err().contains("no field `secnds`"));
        for change in [
            "this.tables.levels.one.seconds = 1;",
            "this.tables.levels.one = 1;",
            "this.tables.levels.one.wind[0] = 5.0;",
            "let row = this.tables.levels.one; row.seconds = 1;",
        ] {
            let _ = run(change);
            assert_eq!(run("this.state.count.ticks = this.tables.levels.one.seconds;"), Ok(90), "after {change}");
        }
        assert!(run("this.tables.levels.one.seconds = 1;").is_err(), "a write that does nothing must say so");
        assert!(run("this.state.count.ticks = this.tables.levels.one;").is_err());
    }

    #[test]
    fn an_independent_rhai_declaration_matches_rust_and_reports_state_drift() {
        let native = native_clock();
        let script = declared_clock(CLOCK);
        assert_ne!(native.code, script.code);
        assert_eq!(native.semantic_bytes(), script.semantic_bytes());
        assert!(native.semantic_differences(&script).is_empty());
        for (from, to, field) in [
            ("\"body\"", "\"session\"", ".attachment"),
            ("\"u32\"", "\"i32\"", ".kind"),
            ("limit: 1", "limit: 2", ".limits"),
            ("switch_on b", "switch_on c", ".asks"),
            ("\"levels\"", "\"waves\"", ".tables"),
            ("initial: 90", "initial: 91", ".params"),
        ] {
            let candidate = declared_clock(&CLOCK.replace(from, to));
            let differences = native.semantic_differences(&candidate);
            assert!(differences.iter().any(|d| d.path.ends_with(field)), "{differences:?}");
        }
    }

    #[test]
    #[allow(dead_code)]
    fn nested_declarations_match_portable_values_and_check_initials() {
        record_value! { struct Task; 1 title: String [max 32], 2 progress: u32 }
        record! { struct Tasks = SchemaKey::new("test", "count", 1);
            1 active: Option<Task>, 2 queue: Vec<Task> [max 4] }
        let declaration = r#"
            #{tag: 1, name: "active", kind: #{opt: task}},
            #{tag: 2, name: "queue", kind: #{seq: 4, of: task}}
        "#;
        let task = r#"let task = #{record: [
            #{tag: 1, name: "title", kind: "text 32"},
            #{tag: 2, name: "progress", kind: "u32"}
        ]};"#;
        let source = CLOCK.replace("fn declare() {", &format!("fn declare() {{ {task}"))
            .replace("#{tag: 1, name: \"ticks\", kind: \"u32\"}", declaration);
        let mut native = native_clock();
        native.schemas = vec![Tasks::schema()];
        let declared = declared_clock(&source);
        assert!(native.semantic_differences(&declared).is_empty());
        let initialized = declared_clock(&source.replace(
            "kind: #{seq: 4, of: task}", "kind: #{seq: 4, of: task}, initial: [#{title: \"build\"}]"));
        let value = Tasks::from_record(&initialized.schemas[0].initial_record()).unwrap();
        assert_eq!(value.queue, vec![Task { title: "build".into(), progress: 0 }]);
        let bad = source.replace("name: \"progress\"", "name: \"title\"");
        let mut ports = script::ScriptPorts::default();
        ports.add::<Tick>("tick");
        let error = super::RhaiModules::load_declared("bad.rhai", &bad, ports, super::DEFAULT_MAX_OPERATIONS)
            .err().unwrap();
        assert!(error.contains("DuplicateName"), "{error}");
    }

    #[test]
    fn invalid_source_reports_its_position_before_native_lookup() {
        let error = super::RhaiModules::load_file(
            "new_mechanic.rhai",
            "fn declare() {\n    let value = ;\n}",
            "new_mechanic",
            &[],
            Default::default(),
            super::DEFAULT_MAX_OPERATIONS,
        )
        .err()
        .expect("the invalid source is refused");
        assert!(
            error.contains("new_mechanic.rhai") && error.contains("line 2"),
            "{error}"
        );
        assert!(!error.contains("links no module"), "{error}");
    }
}
