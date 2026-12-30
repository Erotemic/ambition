//! Authored actions on the developer page.
use ambition_content_pack::{lowered_rules, rules_schema, PreparedContentPack, SchemaRegistration};

pub const SCHEMA: &str = "developer_triggers";

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub group: String,
    pub label: String,
    pub line: String,
    pub when: Option<String>,
}

pub fn schema() -> SchemaRegistration {
    rules_schema::<Vec<Trigger>>(
        SCHEMA, 1, crate::AMBITION_CAPABILITY, "Commands for the developer page.",
        |rows| rows.iter().enumerate().filter_map(|(i, row)| {
            [row.group.as_str(), &row.label, &row.line].iter().any(|s| s.trim().is_empty())
                .then(|| format!("Row {i} needs a group, label and command."))
        }).collect(),
    )
}

pub fn lowered(pack: &PreparedContentPack) -> &[Trigger] {
    lowered_rules::<Vec<Trigger>>(pack, SCHEMA).map(Vec::as_slice).unwrap_or_default()
}
