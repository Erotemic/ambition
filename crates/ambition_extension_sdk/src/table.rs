//! The tables of a game that an entry reads: rows of one shape, by name.
//!
//! A table is content. The host gives each entry the tables it names in
//! `tables`; an entry reads a row and cannot change one. A linked module and a
//! script read the host's own rows. A compiled guest asks for one row at a
//! time, so no call copies a table.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::schema::{check_fields, put_fields, read_fields, read_record_fields, FieldDecl, Record, Value};
use crate::wire::{decode_all, WireError};
use crate::{Fault, Name};

/// Rows of one shape, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptTable {
    shape: Arc<[FieldDecl]>,
    rows: BTreeMap<String, Arc<Record>>,
}

impl ScriptTable {
    /// `Err` names the row that does not fit the shape.
    pub fn new(shape: Vec<FieldDecl>, rows: impl IntoIterator<Item = (String, Record)>) -> Result<Self, String> {
        let rows = rows
            .into_iter()
            .map(|(name, record)| {
                check_fields(&shape, &record).map_err(|error| format!("row `{name}`: {error}"))?;
                Ok((name, Arc::new(record)))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self { shape: shape.into(), rows })
    }

    pub fn row(&self, name: &str) -> Option<TableRow> {
        self.rows.get(name).map(|values| TableRow { shape: self.shape.clone(), values: values.clone() })
    }

    /// The names of the rows, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.rows.keys().map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// One row of a table.
#[derive(Clone, Debug, PartialEq)]
pub struct TableRow {
    shape: Arc<[FieldDecl]>,
    values: Arc<Record>,
}

impl TableRow {
    pub fn fields(&self) -> impl Iterator<Item = (&FieldDecl, &Value)> {
        self.shape.iter().zip(self.values.values())
    }

    /// The value of `field`, or a fault that names it.
    pub fn get(&self, field: &str) -> Result<&Value, Fault> {
        self.fields()
            .find(|(decl, _)| decl.name == field)
            .map(|(_, value)| value)
            .ok_or_else(|| Fault::Module(format!("a table row has no field `{field}`").into()))
    }

    /// The number of `field`: any number kind.
    pub fn number(&self, field: &str) -> Result<f32, Fault> {
        match self.get(field)? {
            Value::F32(v) => Ok(*v),
            Value::U32(v) => Ok(*v as f32),
            Value::I32(v) => Ok(*v as f32),
            _ => Err(Fault::Module(format!("the table field `{field}` is not a number").into())),
        }
    }

    pub fn text(&self, field: &str) -> Result<&str, Fault> {
        self.get(field)?
            .as_text()
            .ok_or_else(|| Fault::Module(format!("the table field `{field}` is not text").into()))
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        put_fields(&self.shape, &mut out);
        self.values.put_wire(&mut out);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        decode_all(bytes, |r| {
            let shape = read_fields(r, 0)?;
            let values = read_record_fields(&shape, r)?;
            Ok(Self { shape: shape.into(), values: Arc::new(values) })
        })
    }
}

/// The tables of one entry, in the order of its `tables`.
pub type EntryTables = [(Name, Arc<ScriptTable>)];

/// Where an invocation reads its rows.
#[derive(Clone, Copy)]
pub enum Tables<'a> {
    Here(&'a EntryTables),
    /// A compiled guest asks its host: table, row, then the row's bytes.
    Host(&'a dyn Fn(&str, &str) -> Option<Vec<u8>>),
}

impl Tables<'_> {
    pub(crate) fn row(&self, table: &str, row: &str) -> Result<Option<TableRow>, Fault> {
        match self {
            Self::Here(tables) => Ok(tables.iter().find(|(name, _)| name == table).and_then(|(_, table)| table.row(row))),
            Self::Host(ask) => ask(table, row)
                .map(|bytes| TableRow::decode(&bytes))
                .transpose()
                .map_err(|error| Fault::Module(format!("row `{row}` of table `{table}` does not decode: {error}").into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FieldKind;

    #[test]
    fn a_row_crosses_the_wire_and_a_wrong_kind_names_its_row() {
        let shape = vec![FieldDecl::new(1, "seconds", FieldKind::U32), FieldDecl::new(2, "name", FieldKind::Text { max_bytes: 8 })];
        let row = |seconds| Record::from_values(vec![seconds, Value::Text("Pit".into())]);
        let table = ScriptTable::new(shape.clone(), [("one".into(), row(Value::U32(90)))]).unwrap();
        let one = table.row("one").unwrap();
        assert_eq!(TableRow::decode(&one.encode()).unwrap(), one);
        assert_eq!((one.number("seconds").unwrap(), one.text("name").unwrap()), (90.0, "Pit"));
        assert!(table.row("two").is_none());
        assert!(ScriptTable::new(shape, [("bad".into(), row(Value::Bool(true)))]).unwrap_err().contains("row `bad`"));
    }
}
