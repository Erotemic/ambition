//! The game's tables as a script reads them.
//!
//! A table and a row are values with no setter, so a script cannot change
//! one, and reading a field copies that field only.

use std::sync::Arc;

use ambition_extension_sdk::script::field_to_script;
use ambition_extension_sdk::{EntryTables, ScriptTable, TableRow};
use rhai::{Array, Dynamic, Engine, EvalAltResult, Map};

#[derive(Clone)]
struct Table(Arc<ScriptTable>);

#[derive(Clone)]
struct Row(TableRow);

type Read = Result<Dynamic, Box<EvalAltResult>>;

pub(crate) fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Table>("a table of the game")
        .register_type_with_name::<Row>("a row of a table")
        .register_indexer_get(|table: &mut Table, row: &str| -> Read {
            table.0.row(row).map(|row| Dynamic::from(Row(row))).ok_or_else(|| {
                let names: Vec<&str> = table.0.names().take(12).collect();
                format!("the table has no row `{row}` (it has {}: {names:?})", table.0.len()).into()
            })
        })
        .register_indexer_get(|row: &mut Row, field: &str| -> Read {
            let (decl, value) = row.0.fields().find(|(decl, _)| decl.name == field).ok_or_else(|| {
                let names: Vec<&str> = row.0.fields().map(|(decl, _)| decl.name.as_ref()).collect();
                Box::<EvalAltResult>::from(format!("a row of this table has no field `{field}` (it has {names:?})"))
            })?;
            Ok(crate::to_dynamic(field_to_script(&decl.kind, value)?))
        })
        .register_fn("contains", |table: &mut Table, row: &str| table.0.row(row).is_some())
        .register_fn("names", |table: &mut Table| -> Array { table.0.names().map(|name| name.to_owned().into()).collect() });
}

/// `this.tables` of one call.
pub(crate) fn of_call(tables: &EntryTables) -> Dynamic {
    Dynamic::from_map(tables.iter().map(|(name, table)| (name.as_ref().into(), Dynamic::from(Table(table.clone())))).collect::<Map>())
}
