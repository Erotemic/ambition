//! The rules of each game, for a player to read at its table.
//!
//! The words are data (`assets/data/rules.ron`). The numbers in them are those
//! of the table that is open, so a table with other blinds or fewer battles
//! has rules that say so.

use ambition_tables::war::{WarGame, FACE_DOWN};
use bevy_cards::core::Card;
use bevy_cards::view::amount_text;
use bevy_cards::{CardSessionSpec, RuleLine, RulesPage};
use bevy_rummy_core::{Rummy, CLEAN};
use serde::Deserialize;

use crate::CardGame;

/// The rules of every game.
#[derive(Deserialize)]
struct Book {
    poker: Vec<Page>,
    war: Vec<Page>,
    rummy: Vec<Page>,
}

#[derive(Deserialize)]
struct Page {
    title: String,
    lines: Vec<Line>,
}

#[derive(Deserialize)]
enum Line {
    Words(String),
    Hand { name: String, cards: String, about: String },
}

/// A fact of the open table by its name in the rules; `None` where the table
/// does not have it.
type Fact = (&'static str, Option<String>);

/// The rules at a table of Hold'em.
pub(crate) fn poker(spec: &CardSessionSpec) -> Vec<RulesPage> {
    pages(
        CardGame::Poker,
        &[
            ("small_blind", Some(amount_text(spec.stakes.small_blind))),
            ("big_blind", Some(amount_text(spec.stakes.big_blind))),
            ("target", spec.limits.hero_target.map(amount_text)),
            ("hands", spec.limits.max_hands.map(|hands| hands.to_string())),
        ],
    )
}

/// The rules at a table of War.
pub(crate) fn war(game: &WarGame) -> Vec<RulesPage> {
    pages(
        CardGame::War,
        &[("face_down", Some(FACE_DOWN.to_string())), ("battles", game.war.limit().map(|battles| battles.to_string()))],
    )
}

/// The rules at a table of rummy.
pub(crate) fn rummy(game: &Rummy) -> Vec<RulesPage> {
    pages(
        CardGame::Rummy,
        &[
            ("cards", Some(game.hand_size().to_string())),
            ("most", Some(game.most_to_lay_down().to_string())),
            ("clean", Some(CLEAN.to_string())),
            ("points", Some(game.target().to_string())),
        ],
    )
}

fn pages(game: CardGame, facts: &[Fact]) -> Vec<RulesPage> {
    let book: Book = ron::from_str(include_str!("../assets/data/rules.ron")).expect("rules.ron parses");
    let pages = match game {
        CardGame::Poker => book.poker,
        CardGame::War => book.war,
        CardGame::Rummy => book.rummy,
    };
    let line = |line: Line| match line {
        Line::Words(words) => filled(words, facts).map(RuleLine::Words),
        Line::Hand { name, cards, about } => {
            let cards = Card::parse_list(&cards).expect("the cards of rules.ron are cards");
            Some(RuleLine::Hand { name, cards, about })
        }
    };
    pages.into_iter().map(|page| RulesPage { title: page.title, lines: page.lines.into_iter().filter_map(line).collect() }).collect()
}

/// `words` with each `{fact}` filled in, or `None` when the table lacks one.
fn filled(mut words: String, facts: &[Fact]) -> Option<String> {
    for (name, fact) in facts {
        let place = format!("{{{name}}}");
        if words.contains(&place) {
            words = words.replace(&place, fact.as_ref()?);
        }
    }
    Some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every game has rules, no fact is left unfilled, and a line whose fact
    /// the table lacks is left out.
    #[test]
    fn each_game_has_rules_with_the_facts_of_its_table() {
        let facts = |have: bool| -> Vec<Fact> {
            ["small_blind", "big_blind", "target", "hands", "face_down", "battles", "cards", "most", "clean", "points"].map(|name| (name, have.then(|| "7".to_owned()))).into()
        };
        for game in CardGame::ALL {
            let (all, none) = (pages(game, &facts(true)), pages(game, &facts(false)));
            let words = |pages: &[RulesPage]| -> Vec<String> {
                pages.iter().flat_map(|page| &page.lines).filter_map(|line| if let RuleLine::Words(words) = line { Some(words.clone()) } else { None }).collect()
            };
            assert!(!all.is_empty(), "{game:?}");
            assert!(words(&all).iter().all(|line| !line.contains('{')), "{game:?} names a fact that no table has");
            assert!(words(&none).len() < words(&all).len(), "{game:?}");
        }
    }
}
