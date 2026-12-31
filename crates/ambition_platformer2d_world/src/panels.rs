//! Panels as data: a shop, a list, a choice, a yes or no.
//!
//! A game states its panels for its [`RulesScope`](crate::scoped_rules::RulesScope).
//! The simulation opens one for a body and works out a [`PanelView`]
//! (`ambition_platformer2d_runtime::panels`). Every drawer reads only that.
//!
//! The authored form is the `panels` schema (`ambition_engine_schemas`).

use std::collections::BTreeMap;

use ambition_platformer2d_core::ActivityPress;
use bevy_ecs::prelude::Resource;
use serde::Deserialize;

/// The authored FILE kind.
pub const PANELS_SCHEMA: &str = "panels";

/// The most rows of one panel.
pub const MOST_ROWS: usize = 64;
/// The most bytes of one text of a row.
pub const MOST_ROW_TEXT: usize = 200;

/// The panels of a game, by id.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct PanelFile(pub BTreeMap<String, PanelSpec>);

/// How the rows stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum PanelKind {
    /// Rows from the top down.
    #[default]
    List,
    /// A question with its answers side by side.
    Ask,
    /// Small boxes: a picture and a name.
    Grid { columns: u8 },
    /// Large pictures with a title and two lines, side by side.
    Cards,
}

/// The most cards side by side.
const MOST_CARDS: usize = 4;
/// The most answers of an [`PanelKind::Ask`].
const MOST_ANSWERS: usize = 4;

impl PanelKind {
    /// How many of `rows` rows stand side by side.
    pub fn columns(self, rows: usize) -> usize {
        match self {
            Self::List => 1,
            Self::Ask => rows.max(2),
            Self::Grid { columns } => usize::from(columns).max(1),
            Self::Cards => rows.clamp(2, MOST_CARDS),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelSpec {
    pub title: String,
    #[serde(default)]
    pub kind: PanelKind,
    /// Words under the title.
    #[serde(default)]
    pub text: String,
    /// The character that stands beside the rows, by its id. Empty: nobody.
    #[serde(default)]
    pub portrait: String,
    /// The panel shows the coins of the body that opened it.
    #[serde(default)]
    pub purse: bool,
    pub rows: Vec<PanelRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PanelRow {
    /// The name of the row in `activity.ended panel.<id> <key>`.
    pub key: String,
    pub text: String,
    pub detail: String,
    /// `item.<id>` or an asset path. Empty: the picture of the one item that
    /// `trade` gives.
    pub icon: String,
    /// A condition line. The row is absent while the answer is not yes.
    pub when: String,
    pub trade: PanelTrade,
    /// How many times the world has it. 0: no end.
    pub stock: u32,
    /// A command line that runs when the row is taken. `@initiator` is the
    /// body that opened the panel.
    pub run: String,
    /// The panel closes when the row is taken.
    pub closes: bool,
    /// Why a script turned the row off. Empty: it did not.
    #[serde(skip)]
    pub off: String,
}

/// What taking the row exchanges: all of it, or nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PanelTrade {
    pub pay_coins: u32,
    pub receive_coins: u32,
    /// Item ids and counts that the bag gives.
    pub costs: BTreeMap<String, u32>,
    /// Item ids and counts that the bag gets.
    pub grants: BTreeMap<String, u32>,
}

impl PanelTrade {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether `id` can name a panel or a row in a line and in the save.
fn is_a_name(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

impl PanelSpec {
    /// What is wrong with a panel of the name `id`.
    pub fn problems_as(&self, id: &str) -> Vec<String> {
        let name = (!is_a_name(id)).then(|| "an id is 1 to 20 of a-z, 0-9 and _".to_owned());
        name.into_iter().chain(self.problems()).map(|problem| format!("the panel `{id}`: {problem}")).collect()
    }

    fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if matches!(self.kind, PanelKind::Grid { columns } if !(1..=8).contains(&columns)) {
            found.push("a `Grid` has 1 to 8 columns".to_owned());
        }
        if self.kind == PanelKind::Ask && self.rows.len() > MOST_ANSWERS {
            found.push(format!("an `Ask` has at most {MOST_ANSWERS} rows"));
        }
        if self.rows.is_empty() || self.rows.len() > MOST_ROWS {
            found.push(format!("it has {} rows; a panel has 1 to {MOST_ROWS}", self.rows.len()));
        }
        for (at, row) in self.rows.iter().enumerate() {
            let mut problem = |text: String| found.push(format!("the row `{}` ({at}): {text}", row.key));
            if !is_a_name(&row.key) || row.key == LEFT {
                problem(format!("`key` is 1 to 20 of a-z, 0-9 and _, and not `{LEFT}`"));
            }
            if self.rows[..at].iter().any(|earlier| earlier.key == row.key) {
                problem("two rows have this key".into());
            }
            if row.text.is_empty() {
                problem("it has no `text`".into());
            }
            if row.text.len() > MOST_ROW_TEXT || row.detail.len() > MOST_ROW_TEXT {
                problem(format!("a text is longer than {MOST_ROW_TEXT} bytes"));
            }
            if row.trade.costs.values().chain(row.trade.grants.values()).any(|count| *count == 0) {
                problem("`trade` has a count of 0".into());
            }
            if row.trade.costs.keys().any(|item| row.trade.grants.contains_key(item)) {
                problem("`trade` takes and gives the same item".into());
            }
        }
        found
    }
}

impl PanelFile {
    pub fn problems(&self) -> Vec<String> {
        self.0.iter().flat_map(|(id, panel)| panel.problems_as(id)).collect()
    }
}

/// The result of a panel that closed with no row taken.
pub const LEFT: &str = "left";

/// The activity that the panel `id` is, in `activity.ended`.
pub fn activity(id: &str) -> String {
    format!("panel.{id}")
}

/// An open panel as its player sees it now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PanelView {
    pub panel: String,
    pub title: String,
    pub kind: PanelKind,
    pub text: String,
    /// The character beside the rows.
    pub portrait: Option<String>,
    /// The coins to show.
    pub purse: Option<i32>,
    pub rows: Vec<PanelRowView>,
    /// The row under the cursor, in `rows`.
    pub cursor: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelRowView {
    /// The number that a press on this row sends (`PanelPress::Pick`).
    pub number: u16,
    pub key: String,
    pub text: String,
    pub detail: String,
    /// An asset path.
    pub icon: Option<String>,
    /// Coins to pay, or below 0 to receive.
    pub price: i32,
    /// How many are left, of a row with a `stock`.
    pub left: Option<u32>,
    pub state: PanelRowState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelRowState {
    Open,
    /// The row can not be taken now, and why.
    Off(String),
}

/// The open panel of each player, by the number of its seat, in that order.
/// It is worked out each frame; a drawer reads it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PanelViews(pub Vec<(u8, PanelView)>);

/// What a player asks of an open panel: the verbs of its `ActivityPress`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPress {
    /// Move the cursor: right and down, each -1, 0 or 1.
    Step { right: i8, down: i8 },
    /// Take the row under the cursor.
    Accept,
    /// Put the cursor on the row with this number, and take it.
    Pick(u16),
    Leave,
}

impl PanelPress {
    pub fn press(self) -> ActivityPress {
        match self {
            Self::Step { right, down } => ActivityPress::new(1, ((right + 1) as u32) << 2 | (down + 1) as u32),
            Self::Accept => ActivityPress::new(2, 0),
            Self::Pick(row) => ActivityPress::new(3, u32::from(row)),
            Self::Leave => ActivityPress::LEAVE,
        }
    }

    pub fn of(press: ActivityPress) -> Option<Self> {
        let amount = press.amount();
        let part = |bits: u32| (bits & 3).min(2) as i8 - 1;
        Some(match press.verb()? {
            1 => Self::Step { right: part(amount >> 2), down: part(amount) },
            2 => Self::Accept,
            3 => Self::Pick(u16::try_from(amount).ok()?),
            _ if press == ActivityPress::LEAVE => Self::Leave,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_survives_the_wire() {
        for press in [
            PanelPress::Step { right: -1, down: 0 },
            PanelPress::Step { right: 1, down: 0 },
            PanelPress::Step { right: 0, down: 1 },
            PanelPress::Accept,
            PanelPress::Pick(63),
            PanelPress::Leave,
        ] {
            assert_eq!(PanelPress::of(press.press()), Some(press));
        }
        assert_eq!(PanelPress::of(ActivityPress::NONE), None);
    }

    #[test]
    fn a_file_says_what_is_wrong_with_it() {
        let file: PanelFile = ron::from_str(
            r#"{ "smithy": ( title: "Smithy", purse: true, rows: [
                ( key: "sword", text: "Bone sword", trade: ( pay_coins: 12, grants: { "bone_sword": 1 } ), stock: 1 ),
                ( key: "bye", text: "Goodbye", closes: true ),
            ] ) }"#,
        )
        .unwrap();
        assert_eq!(file.problems(), Vec::<String>::new());
        let mut wrong = file.clone();
        let rows = &mut wrong.0.get_mut("smithy").unwrap().rows;
        rows[1].key = "sword".into();
        rows[0].trade.costs.insert("bone_sword".into(), 0);
        let problems = wrong.problems().join("\n");
        for part in ["two rows have this key", "a count of 0", "takes and gives"] {
            assert!(problems.contains(part), "{problems}");
        }
        wrong.0.insert("Big Shop".into(), PanelSpec::default());
        assert!(wrong.problems().iter().any(|problem| problem.contains("an id is 1 to 20")));
        assert!(ron::from_str::<PanelFile>(r#"{ "a": ( title: "", rows: [], colour: 1 ) }"#).is_err());
    }
}
