//! Games where each seat holds a hand of cards ([`TableGame::Hands`]): a
//! stock to draw from, a pile of thrown cards, and hands that keep their
//! order.
//!
//! The host plays the game and sends what the table looks like after each
//! step ([`HandsView`]). The cards are matched to it: a card that is already
//! drawn moves to its new place, a card that nobody has seen yet comes from
//! the stock, and a card of the last deal goes back to it.
//!
//! [`TableGame::Hands`]: crate::session::TableGame::Hands

use bevy::prelude::*;
use bevy_poker_core::{Card, Seat};

use crate::layout::{depth, HeroCorner, TableLayout, CARD_SIZE};
use crate::motion::{Ease, Flip, Motion, PresentationClock};
use crate::scene::{card_rest, spawn_card, CardSlot, Stage, TableCard};
use crate::session::TableCommand;
use crate::skin::TableSkin;
use crate::ui::BetSize;
use crate::view::TableView;
use crate::viewer::{InView, TableViewer};
use crate::TableAudioCue;

/// One seat's cards, in the order that it holds them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeatHand {
    /// `None`: a card whose face the viewer may not see.
    pub cards: Vec<Option<Card>>,
    /// The sizes of the groups that the hand begins with. There is a gap
    /// after each.
    pub groups: Vec<usize>,
}

/// What the table waits for a seat to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandAsk {
    /// Draw from the stock, or take the card on the thrown ones.
    Draw,
    /// Throw a card. For each card of the hand: whether it can be thrown,
    /// and whether the hand can be laid down with it.
    Throw { may: Vec<bool>, lay_down: Vec<bool> },
    /// Go on, by a button with these words.
    GoOn(String),
}

/// What the last step was, for its sounds and the faces round the table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HandsNews {
    #[default]
    Nothing,
    Dealt,
    Drew(Seat),
    Threw(Seat),
    LaidDown(Seat),
    Won(Seat),
}

/// The table of such a game after a step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HandsView {
    pub hands: Vec<SeatHand>,
    pub stock: usize,
    /// The last is on the top.
    pub thrown: Vec<Card>,
    /// Every hand is shown to every seat.
    pub open: bool,
    /// What each seat's plate says under its name.
    pub tallies: Vec<String>,
    pub to_move: Option<Seat>,
    /// The seat that is asked, and what for.
    pub ask: Option<(Seat, HandAsk)>,
    /// The line over the hero's cards, for each seat.
    pub hints: Vec<String>,
    pub result: Option<String>,
    pub winner: Option<Seat>,
    pub news: HandsNews,
}

impl HandsView {
    /// The table as `viewer`'s seat may see it. A spectator sees every card.
    pub fn visible_to(&self, viewer: Option<Seat>) -> Self {
        let mut seen = self.clone();
        let Some(viewer) = viewer else { return seen };
        seen.ask = seen.ask.filter(|(seat, _)| *seat == viewer);
        for (seat, hand) in seen.hands.iter_mut().enumerate() {
            if seat != viewer && !self.open {
                hand.cards.fill(None);
                hand.groups.clear();
            }
        }
        for (seat, hint) in seen.hints.iter_mut().enumerate() {
            if seat != viewer {
                hint.clear();
            }
        }
        seen
    }
}

/// What a seat does in such a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandPlay {
    Draw,
    TakeThrown,
    Throw { card: Card, lay_down: bool },
    GoOn,
}

/// A place in a hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Held {
    pub seat: Seat,
    pub index: usize,
    /// The cards in the hand.
    pub of: usize,
    /// The gaps before this card, and in the hand.
    pub gaps: (u8, u8),
    pub open: bool,
    /// The card that its player has marked.
    pub marked: bool,
}

/// How many thrown cards are drawn: the top one, and what shows under it.
const THROWN_SHOWN: usize = 4;
/// The backs that the stock is drawn as.
const STOCK_SHOWN: usize = 4;
/// The width beside the hero's hand that the buttons take.
const BUTTONS: f32 = 590.0;

impl TableLayout {
    fn between(&self, slot: f32) -> Vec2 {
        self.board[2] + Vec2::X * (slot * (self.board[1].x - self.board[0].x))
    }

    pub fn stock_pose(&self) -> Transform {
        let at = self.between(-0.62);
        Transform::from_xyz(at.x, at.y, depth::CARDS_ON_TABLE).with_scale(Vec3::splat(self.board_card_scale))
    }

    /// The `index`th from the bottom of the thrown cards that are drawn.
    pub fn thrown_pose(&self, index: usize) -> Transform {
        let at = self.between(0.62) + Vec2::new(index as f32 * 3.0, index as f32 * 1.5);
        Transform::from_xyz(at.x, at.y, depth::CARDS_ON_TABLE + 1.0 + index as f32 * 0.1)
            .with_rotation(Quat::from_rotation_z(((index * 5 + 2) % 4) as f32 * 0.035 - 0.05))
            .with_scale(Vec3::splat(self.board_card_scale))
    }

    pub fn held_pose(&self, held: Held) -> Transform {
        let s = &self.seats[held.seat];
        let steps = held.of.saturating_sub(1).max(1) as f32;
        if s.hero {
            // Beside its character, as far as the buttons.
            let scale = self.hero_card_scale * 0.88;
            let width = CARD_SIZE.x * scale;
            let side = self.hero_corner.side();
            let outer = match self.hero_corner {
                HeroCorner::NearLeft => self.hero_cards[0].x,
                HeroCorner::NearRight => self.hero_cards[1].x,
            };
            let room = (-side * (self.frame.x * 0.5 - BUTTONS.min(self.frame.x * 0.3)) - outer).abs() - width * 0.5;
            let gap = width * 0.16;
            let step = ((room - gap * f32::from(held.gaps.1)) / steps).min(width * 0.7).max(18.0);
            let whole = step * steps + gap * f32::from(held.gaps.1);
            let left = if side < 0.0 { outer } else { outer - whole };
            let at = Vec2::new(
                left + step * held.index as f32 + gap * f32::from(held.gaps.0),
                self.hero_cards[0].y - 6.0 + if held.marked { 34.0 } else { 0.0 },
            );
            return Transform::from_xyz(at.x, at.y, depth::HERO_CARDS + held.index as f32 * 0.2).with_scale(Vec3::splat(scale));
        }
        let scale = s.card_scale * if held.open { 1.12 } else { 0.86 };
        let width = CARD_SIZE.x * scale;
        let (step, gap) = if held.open { (width * 0.36, width * 0.22) } else { (width * 0.2, 0.0) };
        let whole = step * (held.of.max(1) - 1) as f32 + gap * f32::from(held.gaps.1);
        let along = step * held.index as f32 + gap * f32::from(held.gaps.0) - whole * 0.5;
        let fan = if held.open { 0.0 } else { -0.05 * (held.index as f32 - steps * 0.5) };
        let x = if held.open { s.cards.x.clamp(whole * 0.5 + width * 0.6 - self.frame.x * 0.5, self.frame.x * 0.5 - whole * 0.5 - width * 0.6) } else { s.cards.x };
        Transform::from_xyz(x + along, s.cards.y - (fan * 40.0).abs(), depth::CARDS_ON_TABLE + 2.0 + held.index as f32 * 0.1)
            .with_rotation(Quat::from_rotation_z(fan))
            .with_scale(Vec3::splat(scale))
    }
}

/// Every card that a viewer must see, and its face.
fn wanted(view: &HandsView, hero: Option<Seat>, mark: usize) -> Vec<(CardSlot, Option<Card>)> {
    let marks = matches!(view.ask, Some((_, HandAsk::Throw { .. })));
    let mut cards = Vec::new();
    for (seat, hand) in view.hands.iter().enumerate() {
        let of = hand.cards.len();
        // A gap after each group, but not after the last card.
        let ends: Vec<usize> = hand.groups.iter().scan(0, |end, size| { *end += size; Some(*end) }).filter(|end| *end < of).collect();
        for (index, face) in hand.cards.iter().enumerate() {
            let before = ends.iter().filter(|end| **end <= index).count() as u8;
            let held = Held {
                seat,
                index,
                of,
                gaps: (before, ends.len() as u8),
                open: view.open,
                marked: marks && Some(seat) == hero && index == mark,
            };
            cards.push((CardSlot::Held(held), *face));
        }
    }
    let from = view.thrown.len().saturating_sub(THROWN_SHOWN);
    cards.extend(view.thrown[from..].iter().enumerate().map(|(index, card)| (CardSlot::Thrown(index), Some(*card))));
    cards
}

fn seat_of(slot: CardSlot) -> Option<Seat> {
    if let CardSlot::Held(held) = slot { Some(held.seat) } else { None }
}

/// Which drawn card becomes each wanted one. In order: the same card where it
/// was, the same face, a back of the same hand, a card that went into a hand
/// face down, and a
/// back that is shown now. The rest come from the stock.
fn matched(wanted: &[(CardSlot, Option<Card>)], drawn: &[(CardSlot, Option<Card>)]) -> Vec<Option<usize>> {
    let mut given = vec![None; wanted.len()];
    let mut free = vec![true; drawn.len()];
    type Same = fn((CardSlot, Option<Card>), (CardSlot, Option<Card>)) -> bool;
    let passes: [Same; 5] = [
        |want, have| want == have,
        |want, have| want.1.is_some() && want.1 == have.1,
        |want, have| want.1.is_none() && have.1.is_none() && seat_of(want.0) == seat_of(have.0),
        // Somebody took the card that was thrown.
        |want, have| want.1.is_none() && matches!(have.0, CardSlot::Thrown(_)),
        // A hidden card is thrown, or its hand is shown.
        |want, have| want.1.is_some() && have.1.is_none() && (matches!(want.0, CardSlot::Thrown(_)) || seat_of(want.0) == seat_of(have.0)),
    ];
    for same in passes {
        for (at, want) in wanted.iter().enumerate() {
            if given[at].is_none() {
                let found = (0..drawn.len()).find(|&i| free[i] && same(*want, drawn[i]));
                if let Some(i) = found {
                    free[i] = false;
                    given[at] = Some(i);
                }
            }
        }
    }
    given
}

/// Move each viewer's cards to where its view has them.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn lay_out_hands(
    mut commands: Commands,
    skin: Option<Res<TableSkin>>,
    clock: Res<PresentationClock>,
    viewers: Query<(Entity, &TableViewer, &TableView, &TableLayout, &BetSize), Or<(Changed<TableView>, Changed<BetSize>)>>,
    mut cards: Query<(Entity, &mut TableCard, &Transform, Option<&Motion>, &InView)>,
) {
    let Some(skin) = skin else { return };
    for (viewer, seen_by, view, layout, bet) in &viewers {
        let Some(table) = &view.hands else { continue };
        let stage = Stage::of(&skin, viewer, seen_by);
        let want = wanted(table, seen_by.seat, bet.mark);
        let drawn: Vec<(Entity, CardSlot, Option<Card>, bool, Transform)> = cards
            .iter()
            .filter(|(_, card, _, motion, v)| {
                let leaves = motion.is_some_and(|motion| motion.on_arrive == crate::motion::OnArrive::Despawn);
                v.0 == viewer && !leaves && matches!(card.slot, CardSlot::Held(_) | CardSlot::Thrown(_))
            })
            .map(|(entity, card, at, ..)| (entity, card.slot, card.face, card.face_up, *at))
            .collect();
        let given = matched(&want, &drawn.iter().map(|card| (card.1, card.2)).collect::<Vec<_>>());
        let deals = table.news == HandsNews::Dealt;
        let stock = layout.stock_pose();
        for (order, (&(slot, face), have)) in want.iter().zip(&given).enumerate() {
            let late = if deals { order as f32 * 0.035 } else { 0.0 };
            let to = card_rest(layout, &TableCard { slot, face, face_up: face.is_some() });
            let flying = |at: Transform| Motion::new(at, to, if clock.finish_all { 0.0 } else { 0.28 }).ease(Ease::OutCubic);
            match have.map(|i| &drawn[i]) {
                Some(&(entity, was, had, up, at)) => {
                    let Ok((_, mut card, ..)) = cards.get_mut(entity) else { continue };
                    if (was, had) == (slot, face) {
                        continue;
                    }
                    card.slot = slot;
                    if face.is_some() != had.is_some() {
                        card.face = face;
                        if up != face.is_some() {
                            commands.entity(entity).insert(Flip::new(face.is_some(), 0.06, 0.2));
                        }
                    }
                    let far = at.translation.truncate().distance(to.translation.truncate());
                    commands.entity(entity).insert(if far > 200.0 { flying(at).arc(22.0) } else { flying(at) });
                }
                None => {
                    let card = spawn_card(&mut commands, &stage, slot, face, stock);
                    commands.entity(card).insert(flying(stock).delay(late).arc(20.0));
                    if face.is_some() {
                        commands.entity(card).insert(Flip::new(true, late + 0.12, 0.2));
                    }
                }
            }
        }
        // What nothing wants: under the other thrown cards, or of the last deal.
        for (i, &(entity, _, _, up, at)) in drawn.iter().enumerate() {
            if given.contains(&Some(i)) {
                continue;
            }
            if deals {
                commands.entity(entity).insert(Motion::new(at, stock, 0.3).arc(16.0).then_despawn());
                if up {
                    commands.entity(entity).insert(Flip::new(false, 0.0, 0.2));
                }
            } else {
                commands.entity(entity).despawn();
            }
        }
    }
}

/// One of the backs that the stock is drawn as.
#[derive(Component)]
pub(crate) struct StockCard(pub usize);

/// The stock gets lower as it is drawn from.
pub(crate) fn draw_the_stock(viewers: Query<&TableView, Changed<TableView>>, mut stock: Query<(&StockCard, &InView, &mut Visibility)>) {
    for (card, in_view, mut shown) in &mut stock {
        let Some(table) = viewers.get(in_view.0).ok().and_then(|view| view.hands.as_ref()) else { continue };
        let want = if table.stock > card.0 * 9 { Visibility::Inherited } else { Visibility::Hidden };
        shown.set_if_neq(want);
    }
}

pub(crate) fn stock_cards() -> impl Iterator<Item = StockCard> {
    (0..STOCK_SHOWN).map(StockCard)
}

/// A press on the table itself: a card of the hero's marks it, and a second
/// press throws it. The stock and the thrown card are drawn by a press on them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn press_the_cards(
    windows: Query<&Window>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    touches: Option<Res<Touches>>,
    cameras: Query<(&Camera, &GlobalTransform)>,
    buttons: Query<&Interaction>,
    mut viewers: Query<(&TableViewer, &TableView, &TableLayout, &crate::rules::RulesView, &crate::input::TableInputSource, &mut BetSize, &mut crate::ui::LeaveAsked)>,
    mut orders: MessageWriter<TableCommand>,
) {
    let clicked = mouse.is_some_and(|mouse| mouse.just_pressed(MouseButton::Left));
    let touched = touches.and_then(|touches| touches.iter_just_pressed().next().map(|touch| touch.position()));
    let Some(at) = touched.or_else(|| windows.iter().find_map(|window| window.cursor_position()).filter(|_| clicked)) else { return };
    // A button under the finger takes the press.
    if buttons.iter().any(|interaction| *interaction != Interaction::None) {
        return;
    }
    for (viewer, view, layout, rules, source, mut bet, mut leave) in &mut viewers {
        let (Some(seat), Some(table)) = (viewer.seat, &view.hands) else { continue };
        if !source.reading || rules.is_open() {
            continue;
        }
        let Some((camera, place)) = cameras.get(viewer.camera).ok() else { continue };
        let area = camera.logical_viewport_rect();
        if area.is_some_and(|area| !area.contains(at)) {
            continue;
        }
        let Ok(at) = camera.viewport_to_world_2d(place, at) else { continue };
        let on = |pose: Transform| {
            let half = CARD_SIZE * pose.scale.truncate() * 0.5;
            let off = (at - pose.translation.truncate()).abs();
            off.x <= half.x && off.y <= half.y
        };
        let play = match &table.ask {
            Some((_, HandAsk::Draw)) if on(layout.stock_pose()) => Some(HandPlay::Draw),
            Some((_, HandAsk::Draw)) if on(layout.thrown_pose(0)) => Some(HandPlay::TakeThrown),
            Some((_, HandAsk::Throw { may, .. })) => {
                let mine = wanted(table, Some(seat), bet.mark);
                // The rightmost card lies on the others.
                let touched = mine.iter().rev().find_map(|(slot, card)| match slot {
                    CardSlot::Held(held) if held.seat == seat && on(layout.held_pose(*held)) => Some((held.index, *card)),
                    _ => None,
                });
                match touched {
                    Some((index, Some(card))) if index == bet.mark && may[index] => Some(HandPlay::Throw { card, lay_down: false }),
                    Some((index, _)) => {
                        *leave = default();
                        bet.mark = index;
                        None
                    }
                    None => None,
                }
            }
            _ => None,
        };
        if let Some(play) = play {
            *leave = default();
            orders.write(TableCommand::Hand { seat, play });
        }
    }
}

/// The sound of a step.
pub(crate) fn news_sound(news: HandsNews, cards: usize) -> Option<TableAudioCue> {
    match news {
        HandsNews::Nothing => None,
        HandsNews::Dealt => Some(TableAudioCue::Deal { cards }),
        HandsNews::Drew(_) | HandsNews::Threw(_) => Some(TableAudioCue::Deal { cards: 1 }),
        HandsNews::LaidDown(_) => Some(TableAudioCue::Reveal),
        HandsNews::Won(_) => Some(TableAudioCue::Win { amount: 0 }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(hands: &[&[u8]], thrown: &[u8], viewer: Seat) -> Vec<(CardSlot, Option<Card>)> {
        let card = |index: &u8| Card::from_index(*index).unwrap();
        let view = HandsView {
            hands: hands.iter().map(|hand| SeatHand { cards: hand.iter().map(|c| Some(card(c))).collect(), ..default() }).collect(),
            thrown: thrown.iter().map(card).collect(),
            ..default()
        };
        wanted(&view.visible_to(Some(viewer)), Some(viewer), 0)
    }

    /// Each step moves the cards that are there: a thrown card leaves the hand
    /// it was in, a taken one joins the hand that took it, and only a card
    /// from the stock is new.
    #[test]
    fn a_step_moves_the_cards_that_are_drawn() {
        let new = |before: &[(CardSlot, Option<Card>)], after: &[(CardSlot, Option<Card>)]| {
            matched(after, before).iter().filter(|have| have.is_none()).count()
        };
        let start = table(&[&[1, 2], &[3, 4]], &[5], 0);
        let threw = table(&[&[1, 2], &[3]], &[5, 4], 0);
        assert_eq!(new(&start, &threw), 0, "the other seat's card goes to the thrown ones");
        let took = table(&[&[1, 2], &[3, 4, 5]], &[], 0);
        assert_eq!(new(&start, &took), 0, "the thrown card goes into the other hand");
        let drew = table(&[&[1, 2, 9], &[3, 4]], &[5], 0);
        assert_eq!(new(&start, &drew), 1, "one card comes from the stock");
    }
}
