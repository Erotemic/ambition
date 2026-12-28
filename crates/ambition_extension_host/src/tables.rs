//! The tables of the games (`script_tables`): the content of each provider,
//! and which of them an entry's `tables` names.

use std::collections::BTreeMap;
use std::sync::Arc;

use ambition_extension_sdk::{FieldDecl, FieldKind, Name, Record, ScriptTable, Value};
use bevy::prelude::*;

use crate::{Admitted, AdmittedEntry, Refusal};

/// The schema of a pack's tables.
pub const SCRIPT_TABLES_SCHEMA: &str = "script_tables";

/// Bounds for the tables of one pack.
pub const MAX_TABLES: usize = 64;
pub const MAX_ROWS: usize = 4096;
pub const MAX_BYTES: u64 = 256 * 1024;

/// The tables of one provider, by name.
pub type ProviderTables = BTreeMap<String, Arc<ScriptTable>>;

/// A pack's tables as an author writes them.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(transparent)]
pub struct AuthoredTables(BTreeMap<String, AuthoredTable>);

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthoredTable {
    /// Each field and its kind, in the words of script state.
    shape: BTreeMap<String, String>,
    rows: BTreeMap<String, ron::Value>,
}

impl AuthoredTables {
    /// The tables, or every problem, each with its table and row.
    pub fn prepare(&self) -> Result<ProviderTables, Vec<String>> {
        let mut problems = Vec::new();
        let mut tables = ProviderTables::new();
        for (name, authored) in &self.0 {
            match authored.prepare() {
                Ok(table) => {
                    tables.insert(name.clone(), Arc::new(table));
                }
                Err(found) => problems.extend(found.into_iter().map(|problem| format!("the table `{name}`: {problem}"))),
            }
        }
        let rows: usize = self.0.values().map(|table| table.rows.len()).sum();
        let bytes: usize = tables
            .values()
            .flat_map(|table| table.names().filter_map(|row| table.row(row)))
            .map(|row| row.encode().len())
            .sum();
        if self.0.len() > MAX_TABLES || rows > MAX_ROWS || bytes as u64 > MAX_BYTES {
            problems.push(format!(
                "{} tables, {rows} rows and {bytes} bytes; a pack has at most {MAX_TABLES}, {MAX_ROWS} and {MAX_BYTES}",
                self.0.len()
            ));
        }
        if problems.is_empty() { Ok(tables) } else { Err(problems) }
    }

    pub fn problems(&self) -> Vec<String> {
        self.prepare().err().unwrap_or_default()
    }
}

impl AuthoredTable {
    fn prepare(&self) -> Result<ScriptTable, Vec<String>> {
        let mut problems = Vec::new();
        let mut shape = Vec::new();
        for (tag, (field, words)) in self.shape.iter().enumerate() {
            match FieldKind::parse(words) {
                Ok(kind) if names_a_live_thing(&kind) => {
                    problems.push(format!("the field `{field}`: a table holds content, not a reference to a live thing"));
                }
                Ok(kind) => shape.push(FieldDecl { tag: tag as u16 + 1, name: Name::Owned(field.clone()), initial: kind.initial(), kind }),
                Err(problem) => problems.push(format!("the field `{field}`: {problem}")),
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        let mut rows = Vec::new();
        for (name, row) in &self.rows {
            match record(&shape, row) {
                Ok(record) => rows.push((name.clone(), record)),
                Err(problem) => problems.push(format!("row `{name}`: {problem}")),
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        ScriptTable::new(shape, rows).map_err(|problem| vec![problem])
    }
}

fn names_a_live_thing(kind: &FieldKind) -> bool {
    match kind {
        FieldKind::Object | FieldKind::Ref(_) => true,
        FieldKind::Opt(inner) | FieldKind::Seq { elem: inner, .. } => names_a_live_thing(inner),
        _ => false,
    }
}

/// A row states each field of the shape. An `opt` field may be left out.
fn record(shape: &[FieldDecl], row: &ron::Value) -> Result<Record, String> {
    let ron::Value::Map(stated) = row else {
        return Err("write `( field: value, .. )`".into());
    };
    let mut stated: BTreeMap<&str, &ron::Value> = stated
        .iter()
        .map(|(key, value)| match key {
            ron::Value::String(key) => Ok((key.as_str(), value)),
            _ => Err("a field name is not text".to_owned()),
        })
        .collect::<Result<_, _>>()?;
    let values = shape
        .iter()
        .map(|field| match stated.remove(field.name.as_ref()) {
            Some(stated) => value(&field.kind, stated).map_err(|problem| format!("`{}`: {problem}", field.name)),
            None if matches!(field.kind, FieldKind::Opt(_)) => Ok(Value::Opt(None)),
            None => Err(format!("it does not state `{}`", field.name)),
        })
        .collect::<Result<_, _>>()?;
    match stated.keys().next() {
        Some(extra) => Err(format!("the shape has no field `{extra}`")),
        None => Ok(Record::from_values(values)),
    }
}

fn value(kind: &FieldKind, stated: &ron::Value) -> Result<Value, String> {
    let wrong = || format!("{stated:?} is not a value of this field's kind");
    let whole = || match stated {
        ron::Value::Number(number) if number.into_f64().fract() == 0.0 => Ok(number.into_f64()),
        _ => Err(wrong()),
    };
    let within = |low: f64, high: f64| whole().and_then(|n| if (low..=high).contains(&n) { Ok(n) } else { Err(wrong()) });
    Ok(match (kind, stated) {
        (FieldKind::Bool, ron::Value::Bool(v)) => Value::Bool(*v),
        (FieldKind::U32, _) => Value::U32(within(0.0, f64::from(u32::MAX))? as u32),
        (FieldKind::I32, _) => Value::I32(within(f64::from(i32::MIN), f64::from(i32::MAX))? as i32),
        (FieldKind::U64, _) => Value::U64(within(0.0, (1u64 << 53) as f64)? as u64),
        (FieldKind::F32, ron::Value::Number(number)) => Value::F32(number.into_f64() as f32),
        (FieldKind::Vec2, ron::Value::Seq(items)) => match items.as_slice() {
            [ron::Value::Number(x), ron::Value::Number(y)] => Value::Vec2([x.into_f64() as f32, y.into_f64() as f32]),
            _ => return Err(wrong()),
        },
        (FieldKind::Text { .. }, ron::Value::String(text)) => Value::Text(text.clone()),
        (FieldKind::Opt(_), ron::Value::Option(None)) => Value::Opt(None),
        (FieldKind::Opt(inner), ron::Value::Option(Some(stated))) => Value::some(value(inner, stated)?),
        (FieldKind::Opt(inner), stated) => Value::some(value(inner, stated)?),
        (FieldKind::Seq { elem, .. }, ron::Value::Seq(items)) => {
            Value::Seq(items.iter().map(|item| value(elem, item)).collect::<Result<_, _>>()?)
        }
        _ => return Err(wrong()),
    })
}

/// Every provider's tables in this App. Content: only a pack's statement
/// writes it.
#[derive(Resource, Clone, Debug, Default)]
pub struct ScriptTables(BTreeMap<String, ProviderTables>);

impl ScriptTables {
    /// `provider`'s tables are now `tables`; another provider's stay.
    pub fn state(&mut self, provider: &str, tables: ProviderTables) {
        self.0.insert(provider.to_owned(), tables);
    }

    /// The table that a module of `provider` means by `name`: its own
    /// provider's, else the only one with the name. `provider:name` names one
    /// exactly.
    pub fn resolve(&self, provider: &str, name: &str) -> Result<&Arc<ScriptTable>, String> {
        let of = |provider: &str, name: &str| self.0.get(provider).and_then(|tables| tables.get(name));
        if let Some((provider, name)) = name.split_once(':') {
            return of(provider, name).ok_or_else(|| format!("`{provider}` states no such table"));
        }
        if let Some(own) = of(provider, name) {
            return Ok(own);
        }
        let mut stated = self.0.iter().filter_map(|(provider, tables)| tables.get(name).map(|table| (provider, table)));
        match (stated.next(), stated.next()) {
            (Some((_, table)), None) => Ok(table),
            (Some((one, _)), Some((other, _))) => {
                Err(format!("`{one}` and `{other}` both state it; write `{one}:{name}` or `{other}:{name}`"))
            }
            (None, _) => Err("no pack states it in its `script_tables`".into()),
        }
    }

    /// Every entry of `admitted` that names a table nothing states.
    pub fn unresolved(&self, admitted: &Admitted) -> Vec<Refusal> {
        let mut refusals = Vec::new();
        for entry in &admitted.entries {
            let view = entry.descriptor.phase == ambition_extension_sdk::phases::CAMERA_POLICY;
            for name in &entry.descriptor.tables {
                let reason = if view {
                    "a camera entry reads no tables".to_owned()
                } else {
                    match self.resolve(&entry.module.provider, name) {
                        Ok(_) => continue,
                        Err(reason) => reason,
                    }
                };
                refusals.push(Refusal::Table { entry: entry.path.clone(), table: name.to_string(), reason });
            }
        }
        refusals
    }

    /// The tables that `entry` named, for one call.
    pub(crate) fn of(tables: Option<&Self>, entry: &AdmittedEntry) -> Vec<(Name, Arc<ScriptTable>)> {
        let Some(tables) = tables else { return Vec::new() };
        entry
            .descriptor
            .tables
            .iter()
            .filter_map(|name| Some((name.rsplit(':').next()?.to_owned().into(), tables.resolve(&entry.module.provider, name).ok()?.clone())))
            .collect()
    }
}

pub(crate) fn check(world: &World, admitted: &Admitted) -> Result<(), Vec<Refusal>> {
    let refusals = match world.get_resource::<ScriptTables>() {
        Some(tables) => tables.unresolved(admitted),
        None => ScriptTables::default().unresolved(admitted),
    };
    if refusals.is_empty() { Ok(()) } else { Err(refusals) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn authored(text: &str) -> AuthoredTables {
        ron::from_str(text).unwrap()
    }

    const LEVELS: &str = r#"{ "levels": (
        shape: { "seconds": "u32", "name": "text 40", "boss": "opt text 40", "wind": "vec2" },
        rows: { "level_1": ( seconds: 90, name: "The Pit", wind: (0.0, -1.5) ),
                "level_2": ( seconds: 120, name: "Up", boss: Some("ogre"), wind: (1.0, 0.0) ) } ) }"#;

    #[test]
    fn a_table_has_typed_rows_and_each_mistake_names_its_row() {
        let tables = authored(LEVELS).prepare().unwrap();
        let row = tables["levels"].row("level_2").unwrap();
        assert_eq!(row.number("seconds").unwrap(), 120.0);
        assert_eq!(row.get("wind").unwrap().as_vec2(), Some([1.0, 0.0]));
        assert_eq!(row.get("boss").unwrap().as_opt().unwrap().unwrap().as_text(), Some("ogre"));
        for (from, to, says) in [
            ("seconds: 90", "seconds: \"long\"", "row `level_1`: `seconds`"),
            ("seconds: 90", "seconds: -1", "row `level_1`: `seconds`"),
            ("name: \"The Pit\", ", "", "does not state `name`"),
            ("name: \"Up\"", "name: \"Up\", mood: 1", "no field `mood`"),
            ("\"u32\"", "\"u33\"", "the field `seconds`"),
            ("\"u32\"", "\"body\"", "live thing"),
        ] {
            let problems = authored(&LEVELS.replacen(from, to, 1)).problems().join("; ");
            assert!(problems.contains(says) && problems.contains("`levels`"), "{to}: {problems}");
        }
    }

    #[test]
    fn a_name_means_the_modules_own_table_first() {
        let tables = authored(LEVELS).prepare().unwrap();
        let mut stated = ScriptTables::default();
        assert!(stated.resolve("a", "levels").is_err());
        stated.state("a", tables.clone());
        assert!(stated.resolve("script", "levels").is_ok(), "the only table with the name");
        stated.state("b", tables);
        assert!(stated.resolve("a", "levels").is_ok());
        assert!(stated.resolve("script", "levels").unwrap_err().contains("`a:levels`"));
        assert!(stated.resolve("script", "b:levels").is_ok());
    }
}
