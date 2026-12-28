//! Named groups of placed things (`object_templates`), which an author puts in
//! a room as one thing.
//!
//! A template is expanded, not interpreted: [`ObjectTemplate::expand`] gives
//! the parts as if the author had placed each one by hand. So each part has
//! its native owner (a switch, a lock wall, an enemy), and its save, its
//! rewind and its reload. No object of the group exists while the game runs.
//!
//! In a text of a part, `{name}` is the value of a parameter, or the id of a
//! part or of what a slot names. A text that is only `{name}` keeps the type of
//! the parameter. `{name.ref}` is for a field that is a reference in the map
//! editor. `{id}` is the id of the placed object, `{flip_x}` whether it is
//! mirrored, and `{{` is a brace.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// The schema id of a file of templates.
pub const OBJECT_TEMPLATES_SCHEMA: &str = "object_templates";

/// The templates of a game, by name.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct ObjectTemplates(pub BTreeMap<String, ObjectTemplate>);

impl ObjectTemplates {
    /// The templates of a file, for a game with no content pack.
    pub fn from_ron(text: &str) -> Result<Self, Vec<String>> {
        let templates: Self = ron::from_str(text).map_err(|error| vec![error.to_string()])?;
        let problems = object_template_problems(&templates);
        if problems.is_empty() { Ok(templates) } else { Err(problems) }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectTemplate {
    /// What each placed object can say.
    #[serde(default)]
    pub params: BTreeMap<String, ParamSpec>,
    /// The box of the object in the map editor, in pixels. A mirrored object
    /// is mirrored in it.
    pub size: (i32, i32),
    /// The things of the room that a placed object names, in this order.
    #[serde(default)]
    pub slots: Vec<String>,
    pub parts: BTreeMap<String, ObjectPart>,
    #[serde(default)]
    pub scripts: Vec<PartScript>,
}

/// A script module that runs for one part.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartScript {
    /// The part, or the slot, that it runs for.
    pub on: String,
    /// `provider::module`.
    pub module: String,
    /// The name of the binding on its part, which `call_object` asks for.
    /// Absent is the name of the part.
    #[serde(default)]
    pub key: Option<String>,
    /// The entries to use. Empty is each one that an object can run.
    #[serde(default)]
    pub entries: Vec<String>,
    /// Other parts and slots whose facts (`object_broken`) it hears.
    #[serde(default)]
    pub hears: Vec<String>,
}

/// One value that a placed object can say.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ParamSpec {
    Int {
        default: i64,
        #[serde(default = "least")]
        min: i64,
        #[serde(default = "most")]
        max: i64,
    },
    Float {
        default: f64,
        #[serde(default = "below_all")]
        min: f64,
        #[serde(default = "above_all")]
        max: f64,
    },
    Bool {
        default: bool,
    },
    Text {
        default: String,
        /// The only values it can have. Empty is any text.
        #[serde(default)]
        one_of: Vec<String>,
    },
}

fn least() -> i64 {
    i64::MIN
}

fn most() -> i64 {
    i64::MAX
}

fn below_all() -> f64 {
    f64::NEG_INFINITY
}

fn above_all() -> f64 {
    f64::INFINITY
}

/// One placed thing of a template.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectPart {
    /// What it is: the name of an entity of the map editor (`Switch`).
    pub noun: String,
    /// Its upper left corner in the box of the template, in pixels.
    #[serde(default)]
    pub at: (i32, i32),
    pub size: (i32, i32),
    /// The fields of that entity.
    #[serde(default)]
    pub fields: BTreeMap<String, FieldValue>,
}

/// The value of one field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl std::fmt::Display for FieldValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bool(value) => value.fmt(f),
            Self::Int(value) => value.fmt(f),
            Self::Float(value) => value.fmt(f),
            Self::Text(value) => value.fmt(f),
        }
    }
}

/// A thing of the room that a slot names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedThing {
    /// Its id in the game.
    pub id: String,
    /// What a reference of the map editor holds.
    pub reference: String,
}

/// One use of a template in a room.
#[derive(Clone, Debug, Default)]
pub struct ObjectUse<'a> {
    /// The id of the placed object.
    pub id: &'a str,
    /// Its upper left corner, in pixels.
    pub at: (i32, i32),
    pub flip_x: bool,
    /// What differs from the defaults, as text ([`read_params`]).
    pub params: Vec<(String, String)>,
    /// What each slot of the template names, in its order.
    pub slots: Vec<Option<NamedThing>>,
}

/// One part of a placed object, as the author would place it by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpandedPart {
    /// `<object>/<part>`. So an order changes nothing, and a renamed part is
    /// another thing.
    pub id: String,
    pub noun: String,
    pub at: (i32, i32),
    pub size: (i32, i32),
    pub fields: BTreeMap<String, FieldValue>,
}

/// The scripts of a placed object, as its room keeps them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectScript {
    /// The id of the object.
    pub object: String,
    /// The name of the binding on its part.
    pub key: String,
    pub on: String,
    pub module: String,
    pub entries: Vec<String>,
    pub hears: Vec<String>,
    /// Each part and slot, by its name: the references of the script.
    pub things: Vec<ScriptThing>,
    /// The parameters of the object, and its `id`.
    pub values: Vec<(String, FieldValue)>,
}

/// A thing of the room that a script knows by a name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptThing {
    pub name: String,
    /// The placement ids that it can have. The first that the room has is it.
    pub placements: Vec<String>,
}

/// What a placed object puts in its room.
#[derive(Clone, Debug, PartialEq)]
pub struct Expansion {
    pub parts: Vec<ExpandedPart>,
    pub scripts: Vec<ObjectScript>,
}

/// The names that each template has.
const OWN_NAMES: [&str; 2] = ["id", "flip_x"];

impl ParamSpec {
    fn default(&self) -> FieldValue {
        match self {
            Self::Int { default, .. } => FieldValue::Int(*default),
            Self::Float { default, .. } => FieldValue::Float(*default),
            Self::Bool { default } => FieldValue::Bool(*default),
            Self::Text { default, .. } => FieldValue::Text(default.clone()),
        }
    }

    /// The value that `text` states, or why it states none.
    fn read(&self, text: &str) -> Result<FieldValue, String> {
        let value = match self {
            Self::Int { .. } => text.parse().map(FieldValue::Int).map_err(|_| "a whole number"),
            Self::Float { .. } => {
                text.parse().ok().filter(|value: &f64| value.is_finite()).map(FieldValue::Float).ok_or("a number")
            }
            Self::Bool { .. } => text.parse().map(FieldValue::Bool).map_err(|_| "true or false"),
            Self::Text { .. } => Ok(FieldValue::Text(text.to_owned())),
        }
        .map_err(|wanted| format!("is `{text}`; it is {wanted}"))?;
        self.check(&value)?;
        Ok(value)
    }

    fn check(&self, value: &FieldValue) -> Result<(), String> {
        fn within<T: PartialOrd + std::fmt::Display>(value: T, min: &T, max: &T) -> Result<(), String> {
            if value < *min {
                Err(format!("is {value}, and {min} is the least"))
            } else if value > *max {
                Err(format!("is {value}, and {max} is the most"))
            } else {
                Ok(())
            }
        }
        match (self, value) {
            (Self::Int { min, max, .. }, FieldValue::Int(value)) => within(*value, min, max),
            (Self::Float { min, max, .. }, FieldValue::Float(value)) => within(*value, min, max),
            (Self::Text { one_of, .. }, FieldValue::Text(value)) if !one_of.is_empty() && !one_of.contains(value) => {
                Err(format!("is `{value}`; it is one of {}", one_of.join(", ")))
            }
            _ => Ok(()),
        }
    }
}

/// A piece of a text of a template.
enum Piece<'a> {
    Plain(&'a str),
    Name(&'a str),
}

/// The pieces of `text`, or why it cannot be read.
fn pieces(text: &str) -> Result<Vec<Piece<'_>>, String> {
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        pieces.push(Piece::Plain(&rest[..at]));
        if let Some(after) = rest[at..].strip_prefix("{{") {
            pieces.push(Piece::Plain("{"));
            rest = after;
            continue;
        }
        let end = rest[at..].find('}').ok_or_else(|| format!("`{text}` has a `{{` with no `}}`; write `{{{{` for a brace"))?;
        pieces.push(Piece::Name(rest[at + 1..at + end].trim()));
        rest = &rest[at + end + 1..];
    }
    pieces.push(Piece::Plain(rest));
    pieces.retain(|piece| !matches!(piece, Piece::Plain("")));
    Ok(pieces)
}

fn fill(text: &str, value_of: &dyn Fn(&str) -> Result<FieldValue, String>) -> Result<FieldValue, String> {
    let pieces = pieces(text)?;
    if let [Piece::Name(name)] = pieces[..] {
        return value_of(name);
    }
    let mut out = String::new();
    for piece in pieces {
        match piece {
            Piece::Plain(text) => out.push_str(text),
            Piece::Name(name) => out.push_str(&value_of(name)?.to_string()),
        }
    }
    Ok(FieldValue::Text(out))
}

/// The parameters that `price=5; look=gate` states.
pub fn read_params(text: &str) -> Result<Vec<(String, String)>, String> {
    text.split([';', '\n'])
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (name, value) =
                line.split_once('=').ok_or_else(|| format!("`params` has `{line}`; write `name=value; name=value`"))?;
            Ok((name.trim().to_owned(), value.trim().to_owned()))
        })
        .collect()
}

impl ObjectTemplate {
    /// The parts of the object that `place` puts in a room, or each reason why
    /// it cannot be there. One bad value refuses the whole object.
    pub fn expand(&self, place: &ObjectUse<'_>) -> Result<Expansion, Vec<String>> {
        let mut problems = Vec::new();
        let mut values: BTreeMap<&str, FieldValue> =
            self.params.iter().map(|(name, spec)| (name.as_str(), spec.default())).collect();
        for (name, text) in &place.params {
            let Some((name, spec)) = self.params.get_key_value(name) else {
                problems.push(format!("there is no parameter `{name}`; it has {}", listed(self.params.keys())));
                continue;
            };
            match spec.read(text) {
                Ok(value) => {
                    values.insert(name, value);
                }
                Err(why) => problems.push(format!("the parameter `{name}` {why}")),
            }
        }
        if place.slots.len() > self.slots.len() {
            problems.push(format!("`slots` names {} things, and the template has {}", place.slots.len(), self.slots.len()));
        }
        values.insert("id", FieldValue::Text(place.id.to_owned()));
        values.insert("flip_x", FieldValue::Bool(place.flip_x));
        let part_id = |key: &str| format!("{}/{key}", place.id);
        // A part has the id that it states, and that text can use no part.
        let mut part_ids = BTreeMap::new();
        for (key, part) in &self.parts {
            let own = match part.fields.get("id") {
                Some(FieldValue::Text(text)) => fill(text, &|name| {
                    values.get(name).cloned().ok_or_else(|| format!("`id` uses `{{{name}}}`, which is not a parameter"))
                }),
                Some(other) => Ok(other.clone()),
                None => Ok(FieldValue::Text(part_id(key))),
            };
            match own {
                Ok(id) => {
                    part_ids.insert(key.as_str(), id.to_string());
                }
                Err(why) => problems.push(format!("part `{key}`: {why}")),
            }
        }
        let value_of = |name: &str| -> Result<FieldValue, String> {
            if let Some(value) = values.get(name) {
                return Ok(value.clone());
            }
            let (base, reference) = name.strip_suffix(".ref").map_or((name, false), |base| (base, true));
            if let Some(id) = part_ids.get(base) {
                return Ok(FieldValue::Text(if reference { part_id(base) } else { id.clone() }));
            }
            let slot = self.slots.iter().position(|slot| slot == base).ok_or_else(|| format!("there is no `{{{name}}}`"))?;
            let thing = place.slots.get(slot).cloned().flatten().ok_or_else(|| format!("the slot `{base}` names nothing"))?;
            Ok(FieldValue::Text(if reference { thing.reference } else { thing.id }))
        };
        let mut parts = Vec::new();
        for (key, part) in &self.parts {
            let mut fields = BTreeMap::new();
            for (field, value) in &part.fields {
                let filled = match value {
                    FieldValue::Text(text) if field != "id" => fill(text, &value_of),
                    other => Ok(other.clone()),
                };
                match filled {
                    Ok(value) => {
                        fields.insert(field.clone(), value);
                    }
                    Err(why) => problems.push(format!("part `{key}`, field `{field}`: {why}")),
                }
            }
            if let Some(id) = part_ids.get(key.as_str()) {
                fields.insert("id".to_owned(), FieldValue::Text(id.clone()));
            }
            let x = if place.flip_x { self.size.0 - part.at.0 - part.size.0 } else { part.at.0 };
            parts.push(ExpandedPart {
                id: part_id(key),
                noun: part.noun.clone(),
                at: (place.at.0 + x, place.at.1 + part.at.1),
                size: part.size,
                fields,
            });
        }
        let ids = |own: &str, other: String| {
            let mut ids = vec![own.to_owned(), other];
            ids.dedup();
            ids
        };
        let things: Vec<ScriptThing> = part_ids
            .iter()
            .map(|(name, id)| ScriptThing { name: (*name).to_owned(), placements: ids(id, part_id(name)) })
            .chain(self.slots.iter().zip(&place.slots).filter_map(|(name, thing)| {
                let thing = thing.as_ref()?;
                Some(ScriptThing { name: name.clone(), placements: ids(&thing.id, thing.reference.clone()) })
            }))
            .collect();
        let scripts = self.scripts.iter().map(|script| ObjectScript {
            object: place.id.to_owned(),
            key: script.key.as_ref().unwrap_or(&script.on).clone(),
            on: script.on.clone(),
            module: script.module.clone(),
            entries: script.entries.clone(),
            hears: script.hears.clone(),
            things: things.clone(),
            values: values.iter().map(|(name, value)| ((*name).to_owned(), value.clone())).collect(),
        });
        if problems.is_empty() { Ok(Expansion { scripts: scripts.collect(), parts }) } else { Err(problems) }
    }
}

fn listed<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let names: Vec<&str> = names.map(String::as_str).collect();
    if names.is_empty() { "none".to_owned() } else { names.join(", ") }
}

/// Each value of the templates that no placed object could use, with the
/// template, the part and the field.
pub fn object_template_problems(templates: &ObjectTemplates) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, template) in &templates.0 {
        let mut say = |what: String| problems.push(format!("template `{name}`: {what}"));
        if template.parts.is_empty() {
            say("it has no parts".into());
        }
        if template.size.0 <= 0 || template.size.1 <= 0 {
            say(format!("`size` is {:?}; both sides are over 0", template.size));
        }
        let mut names = BTreeSet::new();
        for own in OWN_NAMES.into_iter().chain(
            template.params.keys().chain(&template.slots).chain(template.parts.keys()).map(String::as_str),
        ) {
            if !names.insert(own) {
                say(format!("two things have the name `{own}`; a parameter, a slot and a part need names of their own"));
            }
            if own.is_empty() || own.contains(['{', '}', '/', '.', '=', ';']) {
                say(format!("`{own}` is not a name; do not use {{ }} / . = ;"));
            }
        }
        for (param, spec) in &template.params {
            if let Err(why) = spec.check(&spec.default()) {
                say(format!("the default of `{param}` {why}"));
            }
        }
        let mut used = BTreeSet::new();
        for (key, part) in &template.parts {
            if part.noun.trim().is_empty() {
                say(format!("part `{key}` has no `noun`"));
            }
            if part.noun == "Object" {
                say(format!("part `{key}` is an `Object`; a template has no template in it"));
            }
            if part.size.0 <= 0 || part.size.1 <= 0 {
                say(format!("part `{key}`: `size` is {:?}; both sides are over 0", part.size));
            }
            for (field, value) in &part.fields {
                let FieldValue::Text(text) = value else { continue };
                match pieces(text) {
                    Err(why) => say(format!("part `{key}`, field `{field}`: {why}")),
                    Ok(pieces) => {
                        for piece in pieces {
                            let Piece::Name(name) = piece else { continue };
                            let base = name.strip_suffix(".ref").unwrap_or(name);
                            used.insert(base.to_owned());
                            if !names.contains(base) {
                                say(format!("part `{key}`, field `{field}`: there is no `{{{name}}}`"));
                            }
                        }
                    }
                }
            }
        }
        let mut bound = BTreeSet::new();
        for script in &template.scripts {
            let key = script.key.as_ref().unwrap_or(&script.on);
            if !bound.insert((&script.on, key)) {
                say(format!("two scripts on `{}` have the key `{key}`; give one a `key` of its own", script.on));
            }
            if script.module.split("::").count() != 2 || script.module.contains('/') {
                say(format!("the script on `{}` has the module `{}`; write `provider::module`", script.on, script.module));
            }
            for name in std::iter::once(&script.on).chain(&script.hears) {
                if !template.parts.contains_key(name) && !template.slots.contains(name) {
                    say(format!("the script `{}` names `{name}`, which is not a part or a slot", script.module));
                }
            }
        }
        // A script gets each parameter and each slot.
        let unused = template.params.keys().chain(&template.slots).filter(|name| template.scripts.is_empty() && !used.contains(*name));
        for unused in unused {
            say(format!("nothing uses `{unused}`"));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn templates(text: &str) -> ObjectTemplates {
        ron::from_str(text).expect("the templates parse")
    }

    const GATE: &str = r#"{ "toll_gate": (
        params: { "price": Int(default: 3, min: 0, max: 99), "look": Text(default: "gate", one_of: ["gate", "door"]) },
        size: (64, 96),
        slots: ["guard"],
        parts: {
            "gate": (noun: "LockWall", at: (40, 0), size: (16, 96), fields: { "gated_by": "{id}.paid", "look": "{look}" }),
            "lever": (noun: "Switch", at: (0, 64), size: (16, 32), fields: {
                "name": "Pay {price} {{coins}", "cost": "{price}", "mirrored": "{flip_x}", "requires_facing": true,
                "opens": "{gate}", "rider": "{guard.ref}", "watch": "{guard}",
            }),
        },
    ) }"#;

    fn place<'a>(id: &'a str, params: &'a str) -> ObjectUse<'a> {
        let guard = NamedThing { id: "old_guard".into(), reference: "iid-7".into() };
        ObjectUse { id, at: (100, 200), params: read_params(params).unwrap(), slots: vec![Some(guard)], ..Default::default() }
    }

    #[test]
    fn a_placed_object_is_its_parts_with_its_own_values() {
        let templates = templates(GATE);
        assert_eq!(object_template_problems(&templates), Vec::<String>::new());
        let gate = &templates.0["toll_gate"];
        let parts = gate.expand(&place("north", "price=5; look = door")).expect("it expands").parts;
        assert_eq!(parts.iter().map(|part| part.id.as_str()).collect::<Vec<_>>(), ["north/gate", "north/lever"]);
        assert_eq!((parts[0].at, parts[1].at), ((140, 200), (100, 264)));
        let text = |value: &str| FieldValue::Text(value.into());
        assert_eq!(parts[0].fields["gated_by"], text("north.paid"));
        assert_eq!(parts[0].fields["look"], text("door"));
        let lever = &parts[1].fields;
        assert_eq!(lever["name"], text("Pay 5 {coins}"));
        assert_eq!(lever["cost"], FieldValue::Int(5), "a text that is only a parameter keeps its type");
        assert_eq!((&lever["opens"], &lever["watch"], &lever["rider"]), (&text("north/gate"), &text("old_guard"), &text("iid-7")));
        let other = gate.expand(&ObjectUse { flip_x: true, ..place("south", "") }).unwrap().parts;
        assert_eq!((other[0].at, other[1].at), ((108, 200), (148, 264)), "mirrored in its box");
        assert_eq!((&other[1].fields["cost"], &other[1].fields["mirrored"]), (&FieldValue::Int(3), &FieldValue::Bool(true)));
        assert!(parts.iter().all(|part| other.iter().all(|other| part.id != other.id)), "two objects share no id");
    }

    #[test]
    fn one_bad_value_refuses_the_object_and_is_named() {
        let templates = templates(GATE);
        let gate = &templates.0["toll_gate"];
        for (params, wanted) in [
            ("price=120", "`price` is 120, and 99 is the most"),
            ("price=few", "a whole number"),
            ("look=wall", "one of gate, door"),
            ("cost=1", "no parameter `cost`; it has look, price"),
        ] {
            let why = gate.expand(&place("north", params)).unwrap_err().join("\n");
            assert!(why.contains(wanted), "{params}: {why}");
        }
        assert!(read_params("price").unwrap_err().contains("name=value"));
        let why = gate.expand(&ObjectUse { slots: vec![None], ..place("north", "") }).unwrap_err().join("\n");
        assert!(why.contains("the slot `guard` names nothing"), "{why}");
    }

    #[test]
    fn a_template_that_no_object_can_use_is_named_with_its_field() {
        let templates = templates(
            r#"{ "bad": (
                params: { "price": Int(default: 9, max: 5), "spare": Bool(default: true), "sign": Text(default: "") },
                size: (0, 16),
                parts: { "sign": (noun: "Prop", size: (16, 16), fields: { "kind": "{look}", "name": "{price" }) },
            ) }"#,
        );
        let problems = object_template_problems(&templates).join("\n");
        for wanted in [
            "`size` is (0, 16)", "two things have the name `sign`", "the default of `price` is 9, and 5 is the most",
            "part `sign`, field `kind`: there is no `{look}`", "field `name`: `{price` has a `{` with no `}`", "nothing uses `spare`",
        ] {
            assert!(problems.contains(wanted), "{wanted}: {problems}");
        }
    }
}
