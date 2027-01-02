//! A module a script declares itself (scripting audit P3, step 3): a module
//! the game does not link, with its whole declaration in the script.
//!
//! The script defines `fn declare()` (`module` is a word Rhai reserves),
//! which returns the declaration as a
//! table. It is called once, when the file loads, under the same limits as
//! an entry; its result is the module's descriptor, and admission checks it
//! as it checks any module's.
//!
//! ```text
//! fn declare() {
//!     #{
//!         provider: "drill",
//!         key: "turret_tally",
//!         schemas: [
//!             #{ key: "turret_tally.count", attachment: "body",
//!                fields: [ #{ tag: 1, name: "ticks", kind: "u32" } ] },
//!         ],
//!         entries: [
//!             #{ key: "tally", phase: "module_entity_tick",
//!                trigger: #{ port: "module_entity_tick", selector: "sentry" },
//!                writes: ["turret_tally.count"], requests: [], limit: 1 },
//!         ],
//!     }
//! }
//!
//! fn tally() { ... }
//! ```
//!
//! A field's `kind` is a scalar (`bool`, `u32`, `i32`, `u64`, `f32`,
//! `vec2`), a reference to a body or an item by its identity (`body`,
//! `item`), `opt <kind>`, or `seq <max length> <kind>` (`seq 16 opt item`).
//!
//! Ports are named as scripts name them (`projectile`, `sound`,
//! `module_entity_tick`: docs/sdk/script-ports.md); a schema is named by its
//! key (`key@revision` when the module declares two revisions of it), and its
//! provider and the module's are one. In `this.state` an entry's schema is its
//! key's last segment, or its whole key when two schemas the entry writes
//! share that segment (`EntryStateNames`). Defaults: a schema is
//! body-attached, transient, revision 1; an entry's limit is 8 requests and
//! it runs on an idle trigger. Use `idle: "reset"` to reset its records.
//! Use `idle: "skip_if_initial"` to skip an idle call if all its records
//! have their initial values. Each declared entry needs a script function.
//!
//! `asks: #{ open: "world.switch_on a and not world.switch_on b" }` gives
//! `this.asks.open`: `true`, `false`, or `()` when nobody can answer. A line
//! that names an unknown condition refuses the module.
//!
//! `tables: ["levels"]` gives `this.tables.levels.<row>.<field>`: rows of the
//! game's `script_tables`, which a script reads and cannot change.
//!
//! `params: [#{ name: "reach", kind: "f32", initial: 90.0 }]` states what a move
//! that calls the entry may write. No `initial` means that each move states it.

use ambition_extension_sdk::script::ScriptPorts;
use ambition_extension_sdk::{
    AskSpec, Attachment, CodeIdentity, EntryCode, EntryDescriptor, FieldDecl, FieldKind, IdlePolicy, Limits, ModuleDescriptor,
    ModuleKey, Name, ParamSpec, Phase, PortKey, SaveEligibility, SchemaKey, StateSchema, TriggerBinding, Value, API_VERSION,
};
use rhai::{Dynamic, Map};

/// The phases a declaration may name.
const PHASES: &[Phase] = &[
    ambition_extension_sdk::phases::CAMERA_POLICY,
    ambition_extension_sdk::phases::TECHNIQUE_EXECUTION,
    ambition_extension_sdk::phases::WIELDED_USE,
    ambition_extension_sdk::phases::MODULE_ENTITY_TICK,
    ambition_extension_sdk::phases::BOSS_CONDUCT,
    ambition_extension_sdk::phases::ACTOR_THINK,
    ambition_extension_sdk::phases::BODY_CONTACT,
    ambition_extension_sdk::phases::HIT_REACTION,
];

/// The descriptor a `declare()` table declares. Each entry's code is the
/// script's (`EntryCode::Loaded`).
pub fn descriptor(table: &Dynamic, ports: &ScriptPorts) -> Result<ModuleDescriptor, String> {
    let table = keyed(table, "declare()", &["provider", "key", "schemas", "entries", "commands"])?;
    let provider = text(&table, "provider", "declare()")?;
    let key = text(&table, "key", "declare()")?;
    let mut schemas = Vec::new();
    for (n, schema) in list(&table, "schemas")?.iter().enumerate() {
        schemas.push(schema_of(schema, &provider, &format!("schemas[{n}]"))?);
    }
    // `key` names the schema with that key; `key@revision` one revision of
    // it, which is required when the module declares more than one.
    let schema_key = |name: &str, at: &str| -> Result<SchemaKey, String> {
        let (key, revision) = match name.rsplit_once('@') {
            Some((key, revision)) => (key, Some(revision.parse::<u32>()
                .map_err(|_| format!("{at}: \"{name}\": the revision after `@` is not a number"))?)),
            None => (name, None),
        };
        let found: Vec<&StateSchema> = schemas
            .iter()
            .filter(|s: &&StateSchema| s.key.key == key && revision.is_none_or(|r| s.key.revision == r))
            .collect();
        match found[..] {
            [schema] => Ok(schema.key.clone()),
            [] => Err(format!("{at}: \"{name}\" is not one of this module's schemas")),
            _ => {
                let spelled: Vec<String> = found.iter().map(|s| format!("{key}@{}", s.key.revision)).collect();
                Err(format!("{at}: \"{name}\" names {} revisions; write one of {spelled:?}", found.len()))
            }
        }
    };
    let port = |alias: &str, at: &str| -> Result<PortKey, String> {
        ports.by_alias(alias).map(|p| p.key.clone()).ok_or_else(|| {
            let known: Vec<&str> = ports.entries().iter().map(|e| e.alias.as_ref()).collect();
            format!("{at}: no port is named \"{alias}\" for scripts (they are {known:?})")
        })
    };
    let mut entries = Vec::new();
    let mut declared = list(&table, "entries")?;
    // A command is an entry with a named trigger. It uses the same limits,
    // observations, records and request permissions as other entries.
    for (index, command) in list(&table, "commands")?.iter().enumerate() {
        let at = format!("commands[{index}]");
        let mut row = keyed(command, &at, &[
            "name", "runs", "doc", "args", "reads", "writes", "requests", "after", "replies", "asks", "tables", "limit",
        ])?;
        let name = text(&row, "name", &at)?;
        let runs = text(&row, "runs", &at)?;
        let mut settings = Map::new();
        for field in ["doc", "args"] {
            if let Some(value) = row.remove(field) {
                settings.insert(field.into(), value);
            }
        }
        row.remove("name");
        row.remove("runs");
        let mut trigger = Map::new();
        trigger.insert("port".into(), "authored_command".into());
        trigger.insert("selector".into(), name.into());
        row.insert("key".into(), runs.into());
        row.insert("phase".into(), "actor_think".into());
        row.insert("trigger".into(), Dynamic::from_map(trigger));
        row.insert("authored_command".into(), Dynamic::from_map(settings));
        declared.push(Dynamic::from_map(row));
    }
    for (index, entry) in declared.iter().enumerate() {
        let at = format!("entries[{index}]");
        let mut fields = vec![
            "key", "phase", "trigger", "reads", "writes", "requests", "after", "replies", "asks", "tables", "params", "limit", "idle",
        ];
        fields.extend(ports.entries().iter().filter(|p| p.query.is_some()).map(|p| p.alias.as_ref()));
        let entry = keyed(entry, &at, &fields)?;
        let phase_name = text(&entry, "phase", &at)?;
        let phase = PHASES.iter().find(|p| p.0 == phase_name).cloned().ok_or_else(|| {
            let known: Vec<&str> = PHASES.iter().map(|p| p.0.as_ref()).collect();
            format!("{at}: phase \"{phase_name}\" is not one of {known:?}")
        })?;
        let trigger = keyed(
            entry.get("trigger").ok_or_else(|| format!("{at}: no trigger"))?,
            &format!("{at}.trigger"),
            &["port", "selector"],
        )?;
        let trigger = TriggerBinding {
            port: port(&text(&trigger, "port", &format!("{at}.trigger"))?, &format!("{at}.trigger"))?,
            selector: Name::Owned(text(&trigger, "selector", &format!("{at}.trigger"))?),
        };
        let names = |field: &str| -> Result<Vec<String>, String> {
            list(&entry, field)?
                .iter()
                .map(|v| v.clone().into_string().map_err(|t| format!("{at}.{field}: expected names, got {t}")))
                .collect()
        };
        let writes = names("writes")?.iter().map(|n| schema_key(n, &format!("{at}.writes"))).collect::<Result<Vec<_>, _>>()?;
        let mut reads = names("reads")?.iter().map(|n| port(n, &format!("{at}.reads"))).collect::<Result<Vec<_>, _>>()?;
        let requests = if entry.get("requests").and_then(|v| v.clone().into_string().ok()).as_deref() == Some("phase") {
            vec![ambition_extension_sdk::EntryDescriptor::PHASE_REQUESTS]
        } else {
            names("requests")?.iter().map(|n| port(n, &format!("{at}.requests"))).collect::<Result<Vec<_>, _>>()?
        };
        let after = names("after")?.into_iter().map(Name::Owned).collect();
        let asks = match entry.get("asks") {
            None => Vec::new(),
            Some(asks) => map(asks, &format!("{at}.asks"))?
                .into_iter()
                .map(|(name, line)| {
                    let line = line.into_string().map_err(|t| format!("{at}.asks.{name}: expected a condition line, got {t}"))?;
                    Ok(AskSpec::new(name.to_string(), line))
                })
                .collect::<Result<Vec<_>, String>>()?,
        };
        let params = list(&entry, "params")?.iter().enumerate().map(|(n, value)| {
            let at = format!("{at}.params[{n}]");
            let param = keyed(value, &at, &["name", "kind", "initial"])?;
            let kind = kind_of(&text(&param, "kind", &at)?).map_err(|e| format!("{at}.kind: {e}"))?;
            let initial = param.get("initial").map(|v| initial_of(v, &kind)).transpose().map_err(|e| format!("{at}.initial: {e}"))?;
            Ok(ParamSpec { name: Name::Owned(text(&param, "name", &at)?), kind, initial })
        }).collect::<Result<Vec<_>, String>>()?;
        let limit = match entry.get("limit") {
            None => 8,
            Some(v) => v.as_int().map_err(|t| format!("{at}.limit: expected a number, got {t}"))?,
        };
        let on_idle = match entry.get("idle").map(|v| v.clone().into_string()) {
            None => IdlePolicy::Invoke,
            Some(Ok(s)) if s == "invoke" => IdlePolicy::Invoke,
            Some(Ok(s)) if s == "reset" => IdlePolicy::ResetState,
            Some(Ok(s)) if s == "skip_if_initial" => IdlePolicy::SkipIfInitial,
            Some(other) => return Err(format!("{at}.idle: expected \"invoke\", \"reset\", or \"skip_if_initial\", got {other:?}")),
        };
        let mut queries = Vec::new();
        for port in ports.entries() {
            let Some(encode) = port.query else { continue };
            let Some(value) = entry.get(port.alias.as_ref()) else { continue };
            let bytes = encode(&crate::from_dynamic(value.clone())?)
                .map_err(|reason| format!("{at}.{}: {reason}", port.alias))?;
            queries.push((port.key.clone(), bytes));
            if port.key != trigger.port && !reads.contains(&port.key) {
                reads.push(port.key.clone());
            }
        }
        entries.push(EntryDescriptor {
            queries,
            key: Name::Owned(text(&entry, "key", &at)?),
            phase,
            trigger,
            reads,
            writes,
            requests,
            after,
            replies: names("replies")?.into_iter().map(Name::Owned).collect(),
            asks,
            tables: names("tables")?.into_iter().map(Name::Owned).collect(),
            params,
            limits: Limits { max_requests: u32::try_from(limit).map_err(|_| format!("{at}.limit: {limit} is out of range"))? },
            on_idle,
            run: EntryCode::Loaded { index: index as u32 },
        });
    }
    if entries.is_empty() {
        return Err("declare(): declares no entries".into());
    }
    Ok(ModuleDescriptor {
        key: ModuleKey { provider: Name::Owned(provider), key: Name::Owned(key) },
        api: API_VERSION,
        code: CodeIdentity::Loaded { abi: crate::ABI.into(), digest: 0 },
        schemas,
        entries,
    })
}

fn schema_of(value: &Dynamic, provider: &str, at: &str) -> Result<StateSchema, String> {
    let table = keyed(value, at, &["key", "revision", "attachment", "save", "fields"])?;
    let attachment = match optional_text(&table, "attachment", at)?.as_deref() {
        None | Some("body") => Attachment::Body,
        Some("session") => Attachment::Session,
        Some("view") => Attachment::View,
        Some(other) => return Err(format!("{at}.attachment: expected \"body\", \"session\", or \"view\", got \"{other}\"")),
    };
    let save = match optional_text(&table, "save", at)?.as_deref() {
        None | Some("transient") => SaveEligibility::Transient,
        Some("checkpoint") => SaveEligibility::Checkpoint,
        Some("durable") => SaveEligibility::Durable,
        Some(other) => {
            return Err(format!("{at}.save: expected \"transient\", \"checkpoint\" or \"durable\", got \"{other}\""))
        }
    };
    let revision = match table.get("revision") {
        None => 1,
        Some(v) => v.as_int().map_err(|t| format!("{at}.revision: expected a number, got {t}"))?,
    };
    let fields = fields_of(&list(&table, "fields")?, at, 0)?;
    let schema = StateSchema {
        key: SchemaKey {
            provider: Name::Owned(provider.to_owned()),
            key: Name::Owned(text(&table, "key", at)?),
            revision: u32::try_from(revision).map_err(|_| format!("{at}.revision: {revision} is out of range"))?,
        },
        attachment,
        save,
        fields,
    };
    schema.validate().map_err(|e| format!("{at}: {e:?}"))?;
    Ok(schema)
}

fn fields_of(values: &[Dynamic], at: &str, depth: usize) -> Result<Vec<FieldDecl>, String> {
    values.iter().enumerate().map(|(n, value)| {
        let at = format!("{at}.fields[{n}]");
        let field = keyed(value, &at, &["tag", "name", "kind", "initial"])?;
        let kind = kind_dynamic(field.get("kind").ok_or_else(|| format!("{at}: no kind"))?, &at, depth)?;
        let tag = field.get("tag").ok_or_else(|| format!("{at}: no tag"))?
            .as_int().map_err(|t| format!("{at}.tag: expected a number, got {t}"))?;
        let initial = match field.get("initial") {
            None => kind.initial(),
            Some(v) => initial_of(v, &kind).map_err(|e| format!("{at}.initial: {e}"))?,
        };
        Ok(FieldDecl {
            tag: u16::try_from(tag).map_err(|_| format!("{at}.tag: {tag} is out of range"))?,
            name: Name::Owned(text(&field, "name", &at)?), kind, initial,
        })
    }).collect()
}

fn kind_dynamic(value: &Dynamic, at: &str, depth: usize) -> Result<FieldKind, String> {
    if depth >= ambition_extension_sdk::MAX_SCHEMA_DEPTH {
        return Err(format!("{at}.kind: too much nesting"));
    }
    if let Ok(text) = value.clone().into_string() {
        return kind_of(&text).map_err(|e| format!("{at}.kind: {e}"));
    }
    let table = map(value, &format!("{at}.kind"))?;
    if table.len() == 1 {
        if let Some(fields) = table.get("record") {
            let fields = fields.clone().into_array().map_err(|t| format!("{at}.kind.record: expected fields, got {t}"))?;
            return Ok(FieldKind::Record(fields_of(&fields, &format!("{at}.kind.record"), depth + 1)?));
        }
        if let Some(inner) = table.get("opt") {
            return Ok(FieldKind::opt(kind_dynamic(inner, &format!("{at}.kind.opt"), depth + 1)?));
        }
    }
    if table.len() == 2 {
        if let (Some(bound), Some(inner)) = (table.get("seq"), table.get("of")) {
            let n = bound.as_int().map_err(|t| format!("{at}.kind.seq: expected a bound, got {t}"))?;
            let max_len = u32::try_from(n).map_err(|_| format!("{at}.kind.seq: {n} is out of range"))?;
            return Ok(FieldKind::seq(kind_dynamic(inner, &format!("{at}.kind.of"), depth + 1)?, max_len));
        }
    }
    Err(format!("{at}.kind: expected text, #{{record: fields}}, #{{opt: kind}}, or #{{seq: bound, of: kind}}"))
}

/// [`FieldKind::parse`], for a declaration's text.
pub fn kind_of(text: &str) -> Result<FieldKind, String> {
    FieldKind::parse(text)
}

/// The first value of a field. A record's fields that the table leaves out keep
/// their own first values.
fn initial_of(value: &Dynamic, kind: &FieldKind) -> Result<Value, String> {
    let wrong = || format!("expected {kind:?}, got {}", value.type_name());
    Ok(match kind {
        FieldKind::Opt(_) if value.is_unit() => Value::Opt(None),
        FieldKind::Opt(inner) => Value::some(initial_of(value, inner)?),
        FieldKind::Seq { elem, max_len } => {
            let items = value.clone().into_array().map_err(|_| wrong())?;
            if items.len() > *max_len as usize { return Err("sequence exceeds its bound".into()); }
            Value::Seq(items.iter().enumerate().map(|(i, v)| initial_of(v, elem)
                .map_err(|e| format!("[{i}]: {e}"))).collect::<Result<_, _>>()?)
        }
        FieldKind::Record(fields) => {
            let table = map(value, "record")?;
            if let Some(name) = table.keys().find(|name| !fields.iter().any(|f| f.name == name.as_str())) {
                return Err(format!("{name}: no such field"));
            }
            Value::Record(ambition_extension_sdk::Record::from_values(fields.iter().map(|f| {
                match table.get(f.name.as_ref()) {
                    Some(v) => initial_of(v, &f.kind).map_err(|e| format!("{}: {e}", f.name)),
                    None => Ok(f.initial.clone()),
                }
            }).collect::<Result<_, _>>()?))
        }
        // One value: read as a state's value is, so `1` is a number too.
        kind => ambition_extension_sdk::script::value_from_script(kind, &crate::from_dynamic(value.clone())?)?,
    })
}

/// [`map`] of a table that has only the keys of `known`: a misspelt key would
/// else leave its default in place with no message.
fn keyed(value: &Dynamic, at: &str, known: &[&str]) -> Result<Map, String> {
    let table = map(value, at)?;
    match table.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => Err(format!("{at}: \"{key}\" is not one of {known:?}")),
        None => Ok(table),
    }
}

fn map(value: &Dynamic, at: &str) -> Result<Map, String> {
    value.clone().try_cast::<Map>().ok_or_else(|| format!("{at}: expected a table, got {}", value.type_name()))
}

fn text(table: &Map, field: &str, at: &str) -> Result<String, String> {
    optional_text(table, field, at)?.ok_or_else(|| format!("{at}: no {field}"))
}

fn optional_text(table: &Map, field: &str, at: &str) -> Result<Option<String>, String> {
    table
        .get(field)
        .map(|v| v.clone().into_string().map_err(|t| format!("{at}.{field}: expected text, got {t}")))
        .transpose()
}

fn list(table: &Map, field: &str) -> Result<Vec<Dynamic>, String> {
    match table.get(field) {
        None => Ok(Vec::new()),
        Some(v) => v.clone().into_array().map_err(|t| format!("{field}: expected a list, got {t}")),
    }
}


#[cfg(test)]
mod tests {
    use super::kind_of;
    use ambition_extension_sdk::{FieldKind, RefKind};

    #[test]
    fn a_declared_kind_reads_as_its_words_say() {
        assert_eq!(kind_of("u32"), Ok(FieldKind::U32));
        assert_eq!(kind_of("seq 16 opt item"), Ok(FieldKind::seq(FieldKind::opt(FieldKind::Ref(RefKind::Item)), 16)));
        assert_eq!(kind_of("opt body"), Ok(FieldKind::opt(FieldKind::Ref(RefKind::Body))));
        assert!(kind_of("seq body").is_err(), "a sequence states its length");
        assert!(kind_of("u32 u32").is_err(), "nothing follows a whole kind");
        assert!(kind_of("string").is_err());
    }
}
