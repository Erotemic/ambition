//! Rows that an activity adds to the pause menus: a card table's rules, and the way out of it.
//!
//! The activity publishes the rows of each player who takes part
//! ([`PauseRows`]) and reads back the one a player chose ([`PauseRowChosen`]).
//! Each pause menu that serves a player (the shell's, or a game's own) shows
//! that player's rows and closes when one is chosen. No menu knows what a row
//! means.
//!
//! This module is not gated on `basic_presentation`, so an activity can publish
//! its rows in a composition that draws no menu.

use std::collections::BTreeMap;

use ambition_input::ParticipantId;
use bevy::prelude::*;

/// One row. Its id is unique among all activities (`cards.rules`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PauseRow {
    pub id: &'static str,
    pub label: String,
    /// The line beside or under it.
    pub detail: String,
}

/// The rows each activity adds now.
#[derive(Resource, Clone, Debug, Default)]
pub struct PauseRows(BTreeMap<&'static str, Vec<(ParticipantId, PauseRow)>>);

impl PauseRows {
    /// The rows of `activity`, in place of those it had. An activity that is
    /// over publishes none.
    pub fn publish(&mut self, activity: &'static str, rows: Vec<(ParticipantId, PauseRow)>) {
        if rows.is_empty() {
            self.0.remove(activity);
        } else {
            self.0.insert(activity, rows);
        }
    }

    /// The rows in the menu of `player`, in order.
    pub fn of(&self, player: ParticipantId) -> impl Iterator<Item = &PauseRow> {
        self.0.values().flatten().filter(move |(owner, _)| *owner == player).map(|(_, row)| row)
    }
}

/// `player` chose the row `row`. The menu has closed.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PauseRowChosen {
    pub player: ParticipantId,
    pub row: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_player_has_its_own_rows_until_the_activity_is_over() {
        let row = |id| PauseRow { id, label: String::new(), detail: String::new() };
        let mut rows = PauseRows::default();
        rows.publish("cards", vec![(ParticipantId(0), row("cards.rules")), (ParticipantId(1), row("cards.leave"))]);
        let ids = |rows: &PauseRows, player| rows.of(ParticipantId(player)).map(|row| row.id).collect::<Vec<_>>();
        assert_eq!(ids(&rows, 0), ["cards.rules"]);
        assert_eq!(ids(&rows, 1), ["cards.leave"]);
        rows.publish("cards", Vec::new());
        assert!(ids(&rows, 0).is_empty());
    }
}
