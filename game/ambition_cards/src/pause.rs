//! The table's rows in the pause menu, and the rules that one of them opens.
//!
//! A player at a table pauses as anywhere else. The menu then has two more
//! rows: the rules of the game, and the way out of it. On a touch screen the
//! table covers the game's own menu button, so the table has one.
//!
//! While a player reads the rules, that player's menu input turns the pages
//! and closes them, and goes no further: the press that closes the rules does
//! not open the pause menu.

use ambition_platformer2d::game_shell::{PauseRow, PauseRowChosen, PauseRows};
use ambition_platformer2d::input::{ParticipantId, SeatMenuFrames};
use bevy::prelude::*;
use bevy_cards::ui::Control;
use bevy_cards::{CardSession, ControlUsed, RulesView, TableCommand, TableGame, TableInputSource, TableView, TableViewer};

use crate::controls::player_of;
use crate::in_world::WatchedTable;

const ACTIVITY: &str = "cards";
const RULES: &str = "cards.rules";
const LEAVE: &str = "cards.leave";

/// Each player at the table has its rows; with no table there are none.
pub(crate) fn publish_the_rows(session: Option<Res<CardSession>>, watched: Res<WatchedTable>, viewers: Query<&TableViewer>, rows: Option<ResMut<PauseRows>>) {
    let Some(mut rows) = rows else { return };
    let mut now = Vec::new();
    if let Some(session) = session {
        let row = |id, label: &str, detail: &str| PauseRow { id, label: label.to_owned(), detail: detail.to_owned() };
        let leaving = match session.spec.game {
            TableGame::Holdem => "Get up from the table. You fold a hand in play.",
            TableGame::Piles { .. } | TableGame::Hands => "Get up from the table.",
        };
        for player in viewers.iter().filter_map(|viewer| player_of(viewer, &watched)) {
            if !session.spec.rules.is_empty() {
                now.push((player, row(RULES, "Rules", "How this game is played.")));
            }
            now.push((player, row(LEAVE, "Leave table", leaving)));
        }
    }
    rows.publish(ACTIVITY, now);
}

/// Do what a player chose in the pause menu.
pub(crate) fn take_the_rows(
    mut chosen: MessageReader<PauseRowChosen>,
    watched: Res<WatchedTable>,
    mut viewers: Query<(&TableViewer, &TableView, &mut RulesView)>,
    mut orders: MessageWriter<TableCommand>,
) {
    for PauseRowChosen { player, row } in chosen.read() {
        let Some((viewer, view, mut rules)) = viewers.iter_mut().find(|(viewer, ..)| player_of(viewer, &watched) == Some(*player)) else { continue };
        match (*row, viewer.seat) {
            (RULES, _) => *rules = RulesView::Open { page: 0 },
            // Nobody gets up from a game that is over: its table closes.
            (LEAVE, Some(_)) if view.session_over.is_some() && !watched.is_open() => {
                orders.write(TableCommand::Close);
            }
            (LEAVE, Some(seat)) => {
                orders.write(TableCommand::Leave { seat });
            }
            _ => {}
        }
    }
}

/// The table's menu button is a press of Start by the player whose view it is
/// in.
pub(crate) fn open_the_menu(
    mut orders: MessageReader<TableCommand>,
    watched: Res<WatchedTable>,
    viewers: Query<(&TableViewer, &TableInputSource)>,
    frames: Option<ResMut<SeatMenuFrames>>,
) {
    let Some(mut frames) = frames else {
        orders.clear();
        return;
    };
    for order in orders.read() {
        let TableCommand::Menu { seat } = *order else { continue };
        let Some((viewer, source)) = viewers.iter().find(|(viewer, _)| viewer.seat == Some(seat)) else { continue };
        // The first player's pointer also reaches the views of seats with no
        // player.
        let player = player_of(viewer, &watched);
        if source.reading || player.is_none() {
            frames.for_seat_mut(player.unwrap_or(ParticipantId::PRIMARY).slot()).start = true;
        }
    }
}

/// A player who reads the rules turns their pages, and closes them.
pub(crate) fn read_the_rules(
    session: Option<Res<CardSession>>,
    watched: Res<WatchedTable>,
    mut viewers: Query<(&TableViewer, &TableInputSource, &mut RulesView)>,
    frames: Option<ResMut<SeatMenuFrames>>,
    mut used: MessageWriter<ControlUsed>,
) {
    let (Some(session), Some(mut frames)) = (session, frames) else { return };
    for (viewer, source, mut rules) in &mut viewers {
        // A menu, a conversation or a cutscene above the table has the input.
        let Some(player) = player_of(viewer, &watched).filter(|_| rules.is_open() && source.reading) else { continue };
        let frame = std::mem::take(frames.for_seat_mut(player.slot()));
        let control = if frame.back || frame.start || frame.select {
            Control::CloseRules
        } else if frame.left || frame.page_left {
            Control::PageBack
        } else if frame.right || frame.page_right {
            Control::PageOn
        } else {
            continue;
        };
        let mut next = *rules;
        next.press(control, session.spec.rules.len());
        if *rules != next {
            *rules = next;
            used.write(ControlUsed(control));
        }
    }
}
