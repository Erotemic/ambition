//! Looks that a game states as rows: an effect on the picture of a character,
//! of a prop, or of a body while it holds a status.
//!
//! A look is presentation and no rule reads it. Who has one comes from facts
//! that the simulation holds (the character, the kind of a prop, the statuses
//! of a body), so a rewind gives it back with them.
//!
//! The authored forms are the `looks` and `look_shader` schemas
//! (`ambition_engine_schemas`). `ambition_render` draws them.

use std::collections::BTreeMap;
use std::sync::Arc;

use bevy_ecs::prelude::*;
use serde::{Deserialize, Deserializer};

use crate::scoped_rules::{DeclaredRules, RulesScope};
use crate::ui_theme::{Hex, Ink};

/// The authored FILE kind of the rows.
pub const LOOKS_SCHEMA: &str = "looks";
/// The authored FILE kind of one shader.
pub const LOOK_SHADER_SCHEMA: &str = "look_shader";

/// The most effects of a row, and the numbers and colours of a shader.
pub const MAX_EFFECTS: usize = 4;
pub const MAX_PARAMS: usize = 8;
pub const MAX_COLORS: usize = 4;

/// What a look shader can use, and what draws with it. The author's text comes
/// between the two.
pub const SHADER_PRELUDE: &str = include_str!("looks/prelude.wgsl");

/// The looks that a game has without a row, by id.
const ENGINE_LOOKS: &str = include_str!("looks/engine.ron");

/// The shaders that a row of any game can name.
pub const ENGINE_SHADERS: &[(&str, &str)] = &[("engine:glass", include_str!("looks/glass.wgsl"))];

/// The text of an engine shader.
fn engine_shader(path: &str) -> Option<&'static str> {
    ENGINE_SHADERS.iter().find(|(name, _)| *name == path).map(|(_, text)| *text)
}

/// Whether `path` is a shader of the engine and not a file of the pack.
pub fn is_engine_shader(path: &str) -> bool {
    path.starts_with("engine:")
}

fn stated<'de, D: Deserializer<'de>, T: Deserialize<'de>>(field: D) -> Result<Option<T>, D::Error> {
    T::deserialize(field).map(Some)
}

/// One effect on a picture. Lengths are world units.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum LookEffect {
    /// Multiply by a colour.
    Tint(Hex),
    /// Turn the hue, in degrees.
    Hue(f32),
    /// 0 is grey, 1 is no change.
    Saturate(f32),
    /// Only the shape, in one colour.
    Silhouette(Hex),
    /// 0 is not visible, 1 is no change.
    Alpha(f32),
    /// A line around the shape.
    Outline { color: Hex, px: f32 },
    /// A soft light around the shape. `pulse_hz` 0 is still.
    Glow {
        color: Hex,
        px: f32,
        #[serde(default)]
        pulse_hz: f32,
    },
    /// Parts are gone: 0 none, 1 all. The edge of what is left has the colour.
    Dissolve { amount: f32, edge: Hex },
    /// The picture bends from side to side.
    Wave { px: f32, hz: f32 },
    /// To a colour and back.
    Flash { color: Hex, hz: f32 },
    /// Each shade of one colour of the picture becomes that shade of another.
    /// `range` is how far from `from` a colour can be, as a part of its hue and
    /// saturation: 0 only that one, 1 all.
    Palette {
        from: Hex,
        to: Hex,
        #[serde(default = "near")]
        range: f32,
    },
}

fn near() -> f32 {
    0.25
}

impl LookEffect {
    /// The operation, its numbers and its colour, as the shader reads them.
    pub fn encoded(self) -> ([f32; 4], Ink) {
        const NONE: Ink = [1.0; 4];
        match self {
            Self::Tint(Hex(ink)) => ([1.0, 0.0, 0.0, 0.0], ink),
            Self::Hue(degrees) => ([2.0, degrees, 0.0, 0.0], NONE),
            Self::Saturate(factor) => ([3.0, factor, 0.0, 0.0], NONE),
            Self::Silhouette(Hex(ink)) => ([4.0, 0.0, 0.0, 0.0], ink),
            Self::Alpha(alpha) => ([5.0, alpha, 0.0, 0.0], NONE),
            Self::Outline { color: Hex(ink), px } => ([6.0, px, 0.0, 0.0], ink),
            Self::Glow { color: Hex(ink), px, pulse_hz } => ([7.0, px, pulse_hz, 0.0], ink),
            Self::Dissolve { amount, edge: Hex(ink) } => ([8.0, amount, 0.0, 0.0], ink),
            Self::Wave { px, hz } => ([9.0, px, hz, 0.0], NONE),
            Self::Flash { color: Hex(ink), hz } => ([10.0, hz, 0.0, 0.0], ink),
            // The colour that goes takes the numbers, and the range the alpha.
            Self::Palette { from: Hex([r, g, b, _]), to: Hex([tr, tg, tb, _]), range } => ([11.0, r, g, b], [tr, tg, tb, range]),
        }
    }

    /// How far past the picture it draws.
    fn reach(self) -> f32 {
        match self {
            Self::Outline { px, .. } | Self::Glow { px, .. } | Self::Wave { px, .. } => px,
            _ => 0.0,
        }
    }

    fn problem(self) -> Option<String> {
        let ([_, a, b, _], _) = self.encoded();
        let wrong = !a.is_finite() || !b.is_finite() || match self {
            Self::Hue(_) => false,
            Self::Palette { range, .. } => !(0.0..=1.0).contains(&range),
            Self::Alpha(amount) | Self::Dissolve { amount, .. } => !(0.0..=1.0).contains(&amount),
            Self::Outline { px, .. } | Self::Glow { px, .. } | Self::Wave { px, .. } => !(0.0..=32.0).contains(&px) || b < 0.0,
            _ => a < 0.0,
        };
        wrong.then(|| format!("{self:?} has a number that cannot be drawn (an amount is 0 to 1, a length 0 to 32)"))
    }
}

/// Who has a look.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WornBy {
    /// Character ids.
    pub characters: Vec<String>,
    /// Kinds of prop.
    pub props: Vec<String>,
    /// Looks of a shot (`projectile_visuals`), by their ids.
    pub projectiles: Vec<String>,
    /// A body has it while it holds one of these statuses.
    pub statuses: Vec<String>,
}

/// One row of `looks.ron`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LookRow {
    pub worn_by: WornBy,
    /// Effects, in order, in place of `shader`.
    pub mix: Vec<LookEffect>,
    /// A WGSL file of the pack (`look_shader`), by its path, or a shader of
    /// the engine ([`ENGINE_SHADERS`]).
    #[serde(deserialize_with = "stated")]
    pub shader: Option<String>,
    /// Numbers and colours for the shader.
    pub params: Vec<f32>,
    pub colors: Vec<Hex>,
    /// A second picture for the shader, by its path: `picture(uv)`. The look
    /// comes when the picture is loaded.
    #[serde(deserialize_with = "stated")]
    pub picture: Option<String>,
    /// World units around the picture that the shader draws on.
    pub reach: f32,
    /// What a slow machine draws in place of a shader or a glow.
    #[serde(deserialize_with = "stated")]
    pub plain: Option<Hex>,
    /// Seconds to come and to go.
    pub fade_s: f32,
    /// The highest of the looks that a body could have is the one it has.
    pub priority: i32,
}

/// A game's `looks.ron`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct LookFile(BTreeMap<String, LookRow>);

impl LookFile {
    pub fn problems(&self) -> Vec<String> {
        let engine = engine_rows();
        let mut out = Vec::new();
        for (id, row) in &self.0 {
            let mut say = |what: String| out.push(format!("look {id:?}: {what}"));
            if id.starts_with("engine.") && !engine.0.contains_key(id) {
                say(format!("the engine has {:?}", engine.0.keys().collect::<Vec<_>>()));
            }
            if row.mix.is_empty() == row.shader.is_none() {
                say("state `mix` or `shader`, one of the two".into());
            }
            if let Some(path) = row.shader.as_deref().filter(|path| is_engine_shader(path) && engine_shader(path).is_none()) {
                say(format!("no shader {path:?}; the engine has {:?}", ENGINE_SHADERS.iter().map(|(name, _)| name).collect::<Vec<_>>()));
            }
            if row.mix.len() > MAX_EFFECTS { say(format!("`mix` has {} effects; the most is {MAX_EFFECTS}", row.mix.len())); }
            if row.params.len() > MAX_PARAMS { say(format!("the most `params` is {MAX_PARAMS}")); }
            if row.colors.len() > MAX_COLORS { say(format!("the most `colors` is {MAX_COLORS}")); }
            if row.shader.is_none() && !(row.params.is_empty() && row.colors.is_empty()) { say("`params` and `colors` are for a `shader`".into()); }
            if row.picture.is_some() && row.shader.is_none() { say("`picture` is for a `shader`".into()); }
            if row.picture.as_deref().is_some_and(|path| path.trim().is_empty()) { say("`picture` names no file".into()); }
            if row.params.iter().chain([&row.fade_s]).any(|number| !number.is_finite()) || row.fade_s < 0.0 || !(0.0..=64.0).contains(&row.reach) {
                say("`fade_s` is 0 or more, `reach` is 0 to 64, and each number is finite".into());
            }
            row.mix.iter().filter_map(|effect| effect.problem()).for_each(&mut say);
        }
        out
    }

    pub fn rows(&self) -> impl Iterator<Item = (&str, &LookRow)> {
        self.0.iter().map(|(id, row)| (id.as_str(), row))
    }
}

fn engine_rows() -> LookFile {
    ron::from_str(ENGINE_LOOKS).expect("the engine's looks are valid")
}

/// Each `look_shader` of a pack: its path, and its text.
pub type LookShaders = BTreeMap<String, Arc<str>>;

/// One look, as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub id: String,
    pub row: LookRow,
    /// The text of `row.shader`.
    pub shader: Option<Arc<str>>,
}

impl Look {
    /// World units around the picture.
    pub fn reach(&self) -> f32 {
        self.row.mix.iter().map(|effect| effect.reach()).fold(self.row.reach, f32::max)
    }
}

/// The looks of a game: its rows over the engine's. Strongest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Looks(Arc<Vec<Look>>);

impl Default for Looks {
    fn default() -> Self {
        Self::of(&LookFile::default(), &LookShaders::default())
    }
}

impl Looks {
    /// A row whose shader the pack does not have is a problem that the schema
    /// reports; here the row is absent.
    pub fn of(file: &LookFile, shaders: &LookShaders) -> Self {
        let mut rows = engine_rows().0;
        rows.extend(file.0.clone());
        let mut looks: Vec<Look> = rows.into_iter().filter_map(|(id, row)| {
            let shader = match &row.shader {
                Some(path) => Some(match engine_shader(path) {
                    Some(text) => text.into(),
                    None => shaders.get(path)?.clone(),
                }),
                None => None,
            };
            Some(Look { id, row, shader })
        }).collect();
        looks.sort_by_key(|look| std::cmp::Reverse(look.row.priority));
        Self(Arc::new(looks))
    }

    /// The look of a body: that of a status comes before that of a character
    /// with the same priority.
    pub fn of_body(&self, character: Option<&str>, holds: impl Fn(&str) -> bool) -> Option<&Look> {
        let held = self.0.iter().find(|look| look.row.worn_by.statuses.iter().any(|status| holds(status)));
        let own = character.and_then(|id| self.of_character(id));
        match (held, own) {
            (Some(held), Some(own)) if own.row.priority > held.row.priority => Some(own),
            (held, own) => held.or(own),
        }
    }

    pub fn of_character(&self, id: &str) -> Option<&Look> {
        self.0.iter().find(|look| look.row.worn_by.characters.iter().any(|worn| worn == id))
    }

    pub fn of_prop(&self, kind: &str) -> Option<&Look> {
        self.0.iter().find(|look| look.row.worn_by.props.iter().any(|worn| worn == kind))
    }

    pub fn of_projectile(&self, visual: &str) -> Option<&Look> {
        self.0.iter().find(|look| look.row.worn_by.projectiles.iter().any(|worn| worn == visual))
    }

    pub fn get(&self, id: &str) -> Option<&Look> {
        self.0.iter().find(|look| look.id == id)
    }
}

/// State the looks for the rooms of `scope`, in place of what the scope stated
/// before. `None` withdraws them.
pub fn state_looks(world: &mut World, scope: RulesScope, file: Option<&LookFile>, shaders: Option<&LookShaders>) {
    let none = LookShaders::new();
    let looks = file.map(|file| Looks::of(file, shaders.unwrap_or(&none)));
    world.get_resource_or_insert_with(DeclaredRules::<Looks>::default).restate(scope, looks);
}

/// The look that the game of a character gives it. A character that visits the
/// room of another game keeps its look there, as it keeps its art.
pub fn look_of_cast<'a>(declared: &'a DeclaredRules<Looks>, character: &str) -> Option<&'a Look> {
    declared.declared().find_map(|looks| looks.of_character(character))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_changes_the_look_of_a_character_until_it_ends() {
        let file: LookFile = ron::from_str(
            r##"{
                "stone": (worn_by: (characters: ["golem"]), mix: [Saturate(0.0)]),
                "burning": (worn_by: (statuses: ["my_game.burn"]), mix: [Glow(color: "#ff7a1a", px: 6.0), Tint("#ffddaa")]),
                "royal": (worn_by: (characters: ["king"]), mix: [Outline(color: "#ffd700", px: 1.0)], priority: 5),
            }"##,
        ).unwrap();
        assert_eq!(file.problems(), Vec::<String>::new());
        let looks = Looks::of(&file, &LookShaders::new());
        let id = |character, holds: bool| looks.of_body(Some(character), |status| holds && status == "my_game.burn").map(|look| look.id.as_str());
        assert_eq!([id("golem", false), id("golem", true), id("king", true), id("nobody", false)], [Some("stone"), Some("burning"), Some("royal"), None]);
        assert_eq!(looks.get("burning").unwrap().reach(), 6.0);
    }

    #[test]
    fn a_wrong_row_is_named() {
        let file: LookFile = ron::from_str(r##"{ "a": (), "engine.nothing": (mix: [Alpha(2.0)]), "b": (shader: "x.wgsl", mix: [Hue(1.0)]) }"##).unwrap();
        let problems = file.problems().join("\n");
        for part in ["look \"a\": state `mix` or `shader`", "the engine has", "Alpha(2.0)", "look \"b\": state"] {
            assert!(problems.contains(part), "{part} in {problems}");
        }
        assert_eq!(engine_rows().problems(), Vec::<String>::new());
    }
}
