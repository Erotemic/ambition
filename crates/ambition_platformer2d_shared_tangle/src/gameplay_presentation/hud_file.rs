//! A HUD as data: what each readout shows, where its value comes from, and
//! when it is up.
//!
//! A slot that has a [`HudShow`] fills itself: the composition reads its
//! sources ([`HudSources`]) for the body of each view and publishes a
//! [`HudReadout`]. A slot without one is filled by the game's own system. The
//! file (`hud.ron`) and Rust ([`HudSlotSpec::showing`]) make one
//! [`HudDeclaration`].

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde::Deserialize;

use super::{HudAudience, HudDeclaration, HudPlace, HudReadout, HudSlotSpec};

/// The authored FILE kind.
pub const HUD_SCHEMA: &str = "hud";

/// The HUD that the engine ships.
pub const BASIC_HUD: &str = "engine.hud.basic";

/// Above this many pictures, [`HudShow::Pips`] is one picture and a number.
pub const MOST_PIPS: u32 = 20;

/// Pictures that the engine draws with no file.
pub const ENGINE_PICTURES: [&str; 2] = ["engine.heart", "engine.coin"];

/// A value that a source gives.
#[derive(Clone, Debug, PartialEq)]
pub enum HudValue {
    Number(f64),
    Text(String),
}

impl HudValue {
    fn number(&self) -> Option<f64> {
        match self {
            Self::Number(number) if number.is_finite() => Some(*number),
            _ => None,
        }
    }

    fn is_zero(&self) -> bool {
        match self {
            Self::Number(number) => *number == 0.0,
            Self::Text(text) => text.is_empty(),
        }
    }
}

impl From<i32> for HudValue {
    fn from(number: i32) -> Self {
        Self::Number(f64::from(number))
    }
}

/// What a readout shows. A source is a word such as `body.health`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum HudShow {
    /// Words with values in them: `"SCORE {world.score:06}"`. After the colon
    /// are Rust's words for the width and the decimals. `{{` is a brace.
    Text(String),
    /// A bar: `value` of `of`, or `value` alone from 0 to 1.
    Gauge {
        value: String,
        #[serde(default)]
        of: String,
        #[serde(default)]
        text: String,
    },
    /// A row of pictures: `value` of `of`, each picture for `each`. A part of
    /// one is drawn as a part. Without `each`, the row has at most ten. Above
    /// [`MOST_PIPS`], one picture and a number.
    Pips {
        value: String,
        #[serde(default)]
        of: String,
        icon: String,
        #[serde(default)]
        each: f32,
    },
}

/// What one picture of a row stands for, so that `most` has at most ten.
fn worth_of_a_picture(most: f64) -> f64 {
    let mut unit = 1.0;
    loop {
        for each in [1.0, 2.0, 5.0] {
            if most <= 10.0 * each * unit {
                return each * unit;
            }
        }
        unit *= 10.0;
    }
}

/// One piece of a [`HudShow::Text`].
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Words(String),
    Value { source: String, zeros: bool, width: usize, decimals: Option<usize> },
}

fn pieces(text: &str) -> Result<Vec<Piece>, String> {
    let mut found = Vec::new();
    let mut words = String::new();
    let mut rest = text.chars().peekable();
    while let Some(letter) = rest.next() {
        match letter {
            '{' | '}' if rest.peek() == Some(&letter) => {
                rest.next();
                words.push(letter);
            }
            '}' => return Err(format!("{text:?} has a `}}` with no `{{`; write `}}}}` for a brace")),
            '{' => {
                let hole: String = rest.by_ref().take_while(|letter| *letter != '}').collect();
                if !words.is_empty() {
                    found.push(Piece::Words(std::mem::take(&mut words)));
                }
                found.push(value_piece(&hole).ok_or_else(|| {
                    format!("`{{{hole}}}` is not `{{source}}` or `{{source:width.decimals}}`, as `{{world.seconds:03}}`")
                })?);
            }
            letter => words.push(letter),
        }
    }
    if !words.is_empty() {
        found.push(Piece::Words(words));
    }
    Ok(found)
}

fn value_piece(hole: &str) -> Option<Piece> {
    let (source, format) = hole.split_once(':').unwrap_or((hole, ""));
    let (width, decimals) = format.split_once('.').map_or((format, None), |(width, decimals)| (width, Some(decimals)));
    let decimals = match decimals {
        Some(decimals) => Some(decimals.parse().ok().filter(|decimals| *decimals <= 6)?),
        None => None,
    };
    let zeros = width.len() > 1 && width.starts_with('0');
    let width = if width.is_empty() { 0 } else { width.parse().ok().filter(|width| *width <= 24)? };
    (!source.trim().is_empty()).then(|| Piece::Value { source: source.trim().to_owned(), zeros, width, decimals })
}

fn written(value: &HudValue, zeros: bool, width: usize, decimals: Option<usize>) -> String {
    match value {
        HudValue::Text(text) => format!("{text:<width$}"),
        HudValue::Number(number) => {
            let decimals = decimals.unwrap_or(if number.fract() == 0.0 { 0 } else { 1 });
            if zeros { format!("{number:0width$.decimals$}") } else { format!("{number:width$.decimals$}") }
        }
    }
}

impl HudShow {
    /// Each source that this names.
    pub fn sources(&self) -> Vec<String> {
        let of_text = |text: &str| {
            pieces(text).unwrap_or_default().into_iter().filter_map(|piece| match piece {
                Piece::Value { source, .. } => Some(source),
                Piece::Words(_) => None,
            })
        };
        match self {
            Self::Text(text) => of_text(text).collect(),
            Self::Gauge { value, of, text } => {
                let own = [value, of].into_iter().filter(|source| !source.is_empty()).cloned();
                own.chain(of_text(text)).collect()
            }
            Self::Pips { value, of, .. } => {
                [value, of].into_iter().filter(|source| !source.is_empty()).cloned().collect()
            }
        }
    }

    /// The readout, from the value of each source. `None` when one has no
    /// value: the slot then draws nothing.
    fn readout(&self, read: impl Fn(&str) -> Option<HudValue>) -> Option<HudReadout> {
        let fill = |text: &str| {
            pieces(text).ok()?.into_iter().map(|piece| match piece {
                Piece::Words(words) => Some(words),
                Piece::Value { source, zeros, width, decimals } => Some(written(&read(&source)?, zeros, width, decimals)),
            }).collect::<Option<String>>()
        };
        let amount = |source: &str| read(source)?.number();
        Some(match self {
            Self::Text(text) => HudReadout::bare(fill(text)?),
            Self::Gauge { value, of, text } => {
                let most = if of.is_empty() { 1.0 } else { amount(of)? };
                let part = if most > 0.0 { amount(value)? / most } else { 0.0 };
                HudReadout::gauge("", fill(text)?, part as f32)
            }
            Self::Pips { value, of, icon, each } => {
                let now = amount(value)?.max(0.0);
                let most = if of.is_empty() { now } else { amount(of)?.max(0.0) };
                let each = if *each > 0.0 { f64::from(*each) } else { worth_of_a_picture(most) };
                let count = (most / each).ceil();
                if count > f64::from(MOST_PIPS) {
                    let plain = |number: f64| written(&HudValue::Number(number), false, 0, None);
                    let text = if of.is_empty() { plain(now) } else { format!("{} / {}", plain(now), plain(most)) };
                    HudReadout::bare(text).with_icon(icon.clone())
                } else {
                    HudReadout::pips(icon.clone(), (now / each) as f32, count as u32)
                }
            }
        })
    }

    fn problems(&self) -> Vec<String> {
        let text = match self {
            Self::Text(text) | Self::Gauge { text, .. } => pieces(text).err(),
            Self::Pips { each, .. } => {
                (!(each.is_finite() && *each >= 0.0)).then(|| format!("`each` is {each}; it is more than 0"))
            }
        };
        let empty = match self {
            Self::Gauge { value, .. } | Self::Pips { value, .. } => value.is_empty(),
            Self::Text(_) => false,
        };
        text.into_iter().chain(empty.then(|| "`value` names no source".to_owned())).collect()
    }
}

/// One slot of the file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct HudRow {
    show: HudShow,
    #[serde(default)]
    region: HudPlace,
    #[serde(default)]
    icon: String,
    /// A condition line. The slot is up while the answer is yes.
    #[serde(default)]
    when: String,
    #[serde(default)]
    hide_zero: bool,
    /// A dark plate behind the words.
    #[serde(default)]
    plate: bool,
    #[serde(default)]
    size: f32,
    #[serde(default)]
    color: String,
    /// A card over the middle of the view.
    #[serde(default)]
    card: bool,
}

/// The slots in the order of the file.
#[derive(Clone, Debug, Default, PartialEq)]
struct Rows(Vec<(String, HudRow)>);

impl<'de> Deserialize<'de> for Rows {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct InOrder;
        impl<'de> Visitor<'de> for InOrder {
            type Value = Rows;
            fn expecting(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
                out.write_str("a table of slots")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Rows, A::Error> {
                let mut rows = Vec::new();
                while let Some(row) = map.next_entry()? {
                    rows.push(row);
                }
                Ok(Rows(rows))
            }
        }
        from.deserialize_map(InOrder)
    }
}

/// A game's `hud.ron`. With no slot it is an empty HUD.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HudFile {
    /// [`BASIC_HUD`], or empty. A slot of this file replaces the one with its name.
    like: String,
    slots: Rows,
}

impl HudFile {
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if !self.like.is_empty() && self.like != BASIC_HUD {
            found.push(format!("`like` is {:?}; the engine has {BASIC_HUD:?}", self.like));
        }
        for (at, (name, row)) in self.slots.0.iter().enumerate() {
            let mut problem = |text: String| found.push(format!("the slot `{name}`: {text}"));
            if self.slots.0[..at].iter().any(|(earlier, _)| earlier == name) {
                problem("two slots have this name".into());
            }
            row.show.problems().into_iter().for_each(&mut problem);
            if !row.color.is_empty() && hex_color(&row.color).is_none() {
                problem(format!("{:?} is not a colour; write \"#rrggbb\" or \"#rrggbbaa\"", row.color));
            }
            if !(row.size.is_finite() && (0.0..=200.0).contains(&row.size)) {
                problem(format!("`size` is {}; it is from 1 to 200", row.size));
            }
        }
        found
    }

    /// The declaration that the drawer and Rust use.
    pub fn declaration(&self) -> HudDeclaration {
        let mut slots = if self.like == BASIC_HUD { HudDeclaration::basic().slots } else { Vec::new() };
        for (name, row) in &self.slots.0 {
            let mut spec = HudSlotSpec::new(name.as_str()).at(row.region).showing(row.show.clone());
            spec.icon = (!row.icon.is_empty()).then(|| row.icon.clone());
            spec.when = (!row.when.is_empty()).then(|| row.when.clone());
            spec.hide_zero = row.hide_zero;
            spec.plate = row.plate;
            spec.centered = row.card;
            if row.card {
                spec.font_size = 34.0;
            }
            if row.size > 0.0 {
                spec.font_size = row.size;
            }
            if let Some(color) = hex_color(&row.color) {
                spec.color = color;
            }
            match slots.iter().position(|slot| slot.id == spec.id) {
                Some(at) => slots[at] = spec,
                None => slots.push(spec),
            }
        }
        for (order, slot) in slots.iter_mut().enumerate() {
            slot.order = order as u32;
        }
        HudDeclaration { slots }
    }
}

/// `"#rrggbb"` or `"#rrggbbaa"` as sRGB and alpha.
pub fn hex_color(text: &str) -> Option<[f32; 4]> {
    let digits = text.strip_prefix('#').filter(|digits| digits.is_ascii())?;
    let part = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok().map(|part| f32::from(part) / 255.0);
    match digits.len() {
        6 => Some([part(0)?, part(2)?, part(4)?, 1.0]),
        8 => Some([part(0)?, part(2)?, part(4)?, part(6)?]),
        _ => None,
    }
}

/// Whose value a source gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudWhose {
    /// The body that a view follows: two views can show two values.
    Body,
    /// One value for the whole session.
    Shared,
}

/// The body that a readout is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HudSubject {
    pub body: Option<Entity>,
}

/// One word that a readout can show.
#[derive(Clone, Copy)]
pub struct HudSource {
    pub whose: HudWhose,
    pub help: &'static str,
    /// The last argument is the text after the name of a family.
    read: fn(&World, HudSubject, &str) -> Option<HudValue>,
}

/// Every source of this program. A name that ends with a dot is a family:
/// `item.` answers `item.key`.
#[derive(Resource, Clone, Default)]
pub struct HudSources(BTreeMap<&'static str, HudSource>);

impl HudSources {
    pub fn add(&mut self, name: &'static str, whose: HudWhose, help: &'static str, read: fn(&World, HudSubject, &str) -> Option<HudValue>) {
        let source = HudSource { whose, help, read };
        assert!(self.0.insert(name, source).is_none(), "two crates give the HUD source `{name}`");
    }

    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &HudSource)> {
        self.0.iter().map(|(name, source)| (*name, source))
    }

    fn find<'a>(&self, name: &'a str) -> Option<(&HudSource, &'a str)> {
        if let Some(source) = self.0.get(name).filter(|_| !name.ends_with('.')) {
            return Some((source, ""));
        }
        let family = name.find('.').map(|dot| dot + 1)?;
        let rest = &name[family..];
        self.0.get(&name[..family]).filter(|_| !rest.is_empty()).map(|source| (source, rest))
    }

    pub fn read(&self, world: &World, subject: HudSubject, name: &str) -> Option<HudValue> {
        let (source, rest) = self.find(name)?;
        (source.read)(world, subject, rest)
    }

    /// Whether this slot can say another thing to another view.
    pub fn is_about_a_body(&self, spec: &HudSlotSpec) -> bool {
        spec.show.as_ref().is_some_and(|show| {
            show.sources().iter().any(|name| self.find(name).is_some_and(|(source, _)| source.whose == HudWhose::Body))
        }) || spec.when.as_deref().is_some_and(|when| when.contains("@self"))
    }

    /// Each word of `declaration` that no source answers, with the nearest one.
    pub fn problems(&self, declaration: &HudDeclaration) -> Vec<String> {
        let mut found = Vec::new();
        for spec in &declaration.slots {
            for name in spec.show.iter().flat_map(HudShow::sources) {
                if self.find(&name).is_some() {
                    continue;
                }
                let near = self.0.keys().min_by_key(|known| {
                    let head = name.find('.').map_or(name.as_str(), |dot| &name[..=dot]);
                    edits(known, if known.ends_with('.') { head } else { &name })
                }).copied().unwrap_or_default();
                let near = if near.ends_with('.') { format!("{near}<name>") } else { near.to_owned() };
                found.push(format!("the slot `{}`: nothing gives `{name}`; the nearest is `{near}`", spec.id.as_str()));
            }
        }
        found
    }

    /// What `spec` says to a view of `subject`.
    pub fn readout(&self, world: &World, subject: HudSubject, spec: &HudSlotSpec) -> Option<HudReadout> {
        let show = spec.show.as_ref()?;
        let read = |name: &str| self.read(world, subject, name);
        if spec.hide_zero && show.sources().first().and_then(|name| read(name)).is_none_or(|value| value.is_zero()) {
            return None;
        }
        let readout = show.readout(read)?;
        Some(match &spec.icon {
            Some(icon) if readout.icon.is_none() => readout.with_icon(icon.clone()),
            _ => readout,
        })
    }
}

/// The changes of one letter between two words.
fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, from) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, to) in b.iter().enumerate() {
            let changed = corner + usize::from(from != *to);
            corner = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(corner + 1);
        }
    }
    row[b.len()]
}

pub trait HudSourceAppExt {
    /// A word that a HUD file can show, from the crate that owns the value.
    fn hud_source(&mut self, name: &'static str, whose: HudWhose, help: &'static str, read: fn(&World, HudSubject, &str) -> Option<HudValue>) -> &mut Self;
}

impl HudSourceAppExt for App {
    fn hud_source(&mut self, name: &'static str, whose: HudWhose, help: &'static str, read: fn(&World, HudSubject, &str) -> Option<HudValue>) -> &mut Self {
        self.world_mut().get_resource_or_init::<HudSources>().add(name, whose, help, read);
        self
    }
}

/// The systems that publish the values of slots that fill themselves. A drawer
/// runs after it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HudValuesSet;

/// One seat's part of the gameplay rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudSeatView {
    pub audience: HudAudience,
    /// The corners of its view, as fractions of the gameplay rectangle.
    pub min: Vec2,
    pub max: Vec2,
}

/// The seats that have a readout of their own for each slot about a body.
/// Empty while one view shows one body: each slot is then shared.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct HudSeats {
    pub views: Vec<HudSeatView>,
    /// The slots that differ for each seat.
    pub slots: Vec<super::HudSlotId>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay_presentation::{HudFigure, HudSlotId};

    fn sources() -> HudSources {
        let mut sources = HudSources::default();
        sources.add("body.health", HudWhose::Body, "", |_, _, _| Some(HudValue::Number(2.5)));
        sources.add("body.max_health", HudWhose::Body, "", |_, _, _| Some(HudValue::Number(4.0)));
        sources.add("wallet.coins", HudWhose::Body, "", |_, _, _| Some(HudValue::Number(0.0)));
        sources.add("room.name", HudWhose::Shared, "", |_, _, _| Some(HudValue::Text("Cave".into())));
        sources.add("world.", HudWhose::Shared, "", |_, _, key| (key == "seconds").then_some(HudValue::Number(7.25)));
        sources
    }

    fn says(show: HudShow) -> Option<HudReadout> {
        sources().readout(&World::new(), HudSubject::default(), &HudSlotSpec::new("slot").showing(show))
    }

    #[test]
    fn words_hold_values_with_a_width_and_decimals() {
        for (text, wanted) in [
            ("{room.name} {{x}}", "Cave {x}"),
            ("{world.seconds}", "7.2"),
            ("{world.seconds:03.0}", "007"),
            ("{wallet.coins:03}", "000"),
        ] {
            assert_eq!(says(HudShow::Text(text.into())).unwrap().text(), wanted, "{text}");
        }
        assert_eq!(says(HudShow::Text("{world.unwritten}".into())), None, "a value that nobody wrote draws nothing");
        for wrong in ["{", "}", "{}", "{world.seconds:x}"] {
            assert!(!HudShow::Text(wrong.into()).problems().is_empty(), "{wrong}");
        }
    }

    #[test]
    fn a_figure_is_a_part_or_a_row_of_pictures_or_a_number() {
        let (value, of) = ("body.health".to_owned(), "body.max_health".to_owned());
        let gauge = says(HudShow::Gauge { value: value.clone(), of: of.clone(), text: String::new() }).unwrap();
        assert_eq!(gauge.fill(), Some(0.625));
        let pips = |each| says(HudShow::Pips { value: value.clone(), of: of.clone(), icon: "engine.heart".into(), each }).unwrap();
        assert_eq!(pips(1.0).figure, Some(HudFigure::Pips { icon: "engine.heart".into(), full: 2.5, of: 4 }));
        assert_eq!(pips(2.0).figure, Some(HudFigure::Pips { icon: "engine.heart".into(), full: 1.25, of: 2 }));
        for (most, each) in [(3.0, 1.0), (10.0, 1.0), (20.0, 2.0), (47.0, 5.0), (60.0, 10.0), (999.0, 100.0)] {
            assert_eq!(worth_of_a_picture(most), each, "{most}");
        }
        let many = pips(0.1);
        assert_eq!((many.text(), many.icon.as_deref(), many.figure), ("2.5 / 4".into(), Some("engine.heart"), None));
    }

    #[test]
    fn a_file_keeps_its_order_and_names_each_mistake() {
        let file: HudFile = ron::from_str(r##"(slots: {
            "time": (region: "top", show: Text("{world.seconds}"), color: "#ff0000", size: 20.0),
            "coins": (region: "top_right", show: Text("{wallet.coins}"), icon: "engine.coin", hide_zero: true),
        })"##).unwrap();
        assert!(file.problems().is_empty());
        let made = file.declaration();
        assert_eq!(made.slots.iter().map(|slot| slot.id.as_str()).collect::<Vec<_>>(), ["time", "coins"]);
        assert_eq!((made.slots[0].color, made.slots[0].font_size), ([1.0, 0.0, 0.0, 1.0], 20.0));
        assert_eq!(sources().readout(&World::new(), HudSubject::default(), &made.slots[1]), None, "no coins, no count");
        assert!(sources().problems(&made).is_empty());

        let wrong: HudFile = ron::from_str(r#"(slots: {"hp": (show: Text("{body.helth} {word.seconds}"), color: "red")})"#).unwrap();
        assert!(wrong.problems()[0].contains("`hp`") && wrong.problems()[0].contains("red"));
        let problems = sources().problems(&wrong.declaration()).join("; ");
        assert!(problems.contains("`body.health`") && problems.contains("`world.<name>`"), "{problems}");

        assert!(ron::from_str::<HudFile>("()").unwrap().declaration().is_empty());
        let basic: HudFile = ron::from_str(r#"(like: "engine.hud.basic", slots: {"coins": (show: Text("{room.name}"))})"#).unwrap();
        let ids: Vec<HudSlotId> = basic.declaration().slots.into_iter().map(|slot| slot.id).collect();
        assert_eq!(ids, ["hearts", "coins"].map(HudSlotId::from));
    }
}
