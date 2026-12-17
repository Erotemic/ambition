//! Where things sit at the table: a fixed design canvas, the table's shape,
//! and each seat's anchors.
//!
//! The canvas is 1920 by 1080 units with its origin at the centre and +y up;
//! the table camera shows all of it on any window shape (extra room appears at
//! the edges). The viewer sits at the bottom edge, facing the table: the
//! human player's cards are drawn large at the bottom, and the other seats sit
//! around the far side, behind the table.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const CANVAS: Vec2 = Vec2::new(1920.0, 1080.0);

/// Depth bands, back to front. Everything at the table draws between these.
pub mod depth {
    pub const BACKDROP: f32 = 0.0;
    pub const BACKDROP_DRESSING: f32 = 5.0;
    /// A seated character: behind the table, in front of the room.
    pub const CHARACTER: f32 = 20.0;
    pub const TABLE: f32 = 40.0;
    pub const FELT_MARKS: f32 = 42.0;
    pub const CHIPS: f32 = 50.0;
    pub const CARDS_ON_TABLE: f32 = 60.0;
    /// The near rail: in front of the felt and of what lies on it.
    pub const RAIL_FRONT: f32 = 90.0;
    /// A seated character's arms and the cards in its hands: over the table's
    /// far edge.
    pub const CHARACTER_HANDS: f32 = 95.0;
    pub const PLATES: f32 = 110.0;
    pub const HERO_CARDS: f32 = 130.0;
    pub const FLYING: f32 = 150.0;
    pub const BUBBLES: f32 = 170.0;
}

/// One seat's anchors, in canvas units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeatLayout {
    /// Where the seated character's feet line meets its chair: the point a
    /// character's art is anchored at.
    pub anchor: Vec2,
    /// The character's scale relative to its art's authored size.
    pub scale: f32,
    /// The character faces right (+1) or left (-1); three-quarter art is drawn
    /// facing right.
    pub facing: f32,
    /// Where its two cards lie on the felt.
    pub cards: Vec2,
    /// The size of a card on the felt there.
    pub card_scale: f32,
    /// Its stack of chips.
    pub stack: Vec2,
    /// Where its bets are placed: between it and the pot.
    pub bet: Vec2,
    /// Its name plate.
    pub plate: Vec2,
    /// Where it looks when it looks at the middle.
    pub gaze: Vec2,
    /// The dealer button's place when it has the button.
    pub button: Vec2,
    /// Its speech bubble's tail point.
    pub speech: Vec2,
    /// The hero seat: no character, big cards at the bottom.
    pub hero: bool,
}

/// The whole table's layout.
#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableLayout {
    /// The felt's ellipse: centre and radii.
    pub felt_center: Vec2,
    pub felt_radii: Vec2,
    pub board: [Vec2; 5],
    pub board_card_scale: f32,
    pub pot: Vec2,
    /// Where cards come from when they are dealt (the dealer's deck).
    pub deck: Vec2,
    /// Seats by table seat index.
    pub seats: Vec<SeatLayout>,
    /// The hero's two cards, large.
    pub hero_cards: [Vec2; 2],
    pub hero_card_scale: f32,
}

/// The height of a card in canvas units at `card_scale` 1.
pub const CARD_SIZE: Vec2 = Vec2::new(125.0, 175.0);

impl TableLayout {
    /// The standard layout for `seats` seats with the hero at `hero` (or no
    /// hero: everyone sits around the far side).
    pub fn standard(seats: usize, hero: Option<usize>) -> TableLayout {
        let felt_center = Vec2::new(0.0, -70.0);
        let felt_radii = Vec2::new(820.0, 330.0);
        let others: Vec<usize> = (0..seats).filter(|&s| Some(s) != hero).collect();
        let n = others.len().max(1);
        // The far side of the table, from the hero's left around to its right:
        // the seats after the hero, in turn order, so play passes left to right.
        let order: Vec<usize> = match hero {
            Some(h) => (1..seats).map(|i| (h + i) % seats).collect(),
            None => others.clone(),
        };
        let mut layouts: Vec<Option<SeatLayout>> = vec![None; seats];
        for (i, &seat) in order.iter().enumerate() {
            // Angle across the far half of the ellipse: from 200 degrees (far
            // left, lower) to -20 (far right, lower).
            let t = if n == 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
            let spread = match n {
                1 => 0.0,
                2 => 0.55,
                3 => 0.78,
                _ => 0.92,
            };
            let angle = std::f32::consts::PI * (0.5 + spread * (0.5 - t) * 1.25);
            let on_rim = felt_center + Vec2::new(angle.cos() * felt_radii.x, angle.sin() * felt_radii.y);
            let inward = (felt_center - on_rim).normalize_or_zero();
            let side = angle.cos();
            // A seat further around the side sits closer to the viewer: larger.
            let nearness = 1.0 - angle.sin().clamp(0.0, 1.0);
            let scale = 1.0 + 0.18 * nearness;
            layouts[seat] = Some(SeatLayout {
                anchor: on_rim + Vec2::new(side * 40.0, 60.0 + 10.0 * nearness),
                scale,
                facing: if side > 0.15 { -1.0 } else { 1.0 },
                cards: on_rim + inward * 95.0 + Vec2::new(0.0, -10.0),
                card_scale: 0.55 + 0.08 * nearness,
                stack: on_rim + inward * 70.0 + Vec2::new(side * 115.0 + if side.abs() < 0.2 { 120.0 } else { 0.0 }, -18.0),
                bet: on_rim + inward * 190.0,
                plate: on_rim + Vec2::new(0.0, -2.0) + inward * 8.0,
                gaze: felt_center,
                button: on_rim + inward * 140.0 + Vec2::new(-side * 70.0 - if side.abs() < 0.2 { 80.0 } else { 0.0 }, 0.0),
                speech: on_rim + Vec2::new(side * -40.0, 330.0 * scale),
                hero: false,
            });
        }
        if let Some(h) = hero {
            let near = felt_center + Vec2::new(0.0, -felt_radii.y);
            layouts[h] = Some(SeatLayout {
                anchor: near + Vec2::new(0.0, -200.0),
                scale: 1.0,
                facing: 1.0,
                cards: Vec2::new(0.0, -400.0),
                card_scale: 1.4,
                stack: near + Vec2::new(-300.0, 70.0),
                bet: near + Vec2::new(0.0, 150.0),
                plate: near + Vec2::new(-300.0, -10.0),
                gaze: felt_center,
                button: near + Vec2::new(210.0, 95.0),
                speech: near + Vec2::new(0.0, 200.0),
                hero: true,
            });
        }
        let board_y = felt_center.y + 20.0;
        let board_card_scale = 0.9;
        let step = CARD_SIZE.x * board_card_scale + 16.0;
        let board = std::array::from_fn(|i| Vec2::new((i as f32 - 2.0) * step, board_y));
        TableLayout {
            felt_center,
            felt_radii,
            board,
            board_card_scale,
            pot: Vec2::new(0.0, board_y + CARD_SIZE.y * board_card_scale * 0.5 + 70.0),
            deck: felt_center + Vec2::new(felt_radii.x * 0.62, 40.0),
            seats: layouts.into_iter().map(|l| l.expect("every seat laid out")).collect(),
            hero_cards: [Vec2::new(-80.0, -425.0), Vec2::new(80.0, -425.0)],
            hero_card_scale: 1.45,
        }
    }

    /// A card's resting pose at a seat's place on the felt (`index` 0 or 1).
    pub fn seat_card(&self, seat: usize, index: usize) -> Transform {
        let s = &self.seats[seat];
        if s.hero {
            let at = self.hero_cards[index];
            let tilt = if index == 0 { 0.07 } else { -0.07 };
            return Transform::from_xyz(at.x, at.y, depth::HERO_CARDS + index as f32)
                .with_rotation(Quat::from_rotation_z(tilt))
                .with_scale(Vec3::splat(self.hero_card_scale));
        }
        let offset = (index as f32 - 0.5) * CARD_SIZE.x * s.card_scale * 0.42;
        let tilt = (index as f32 - 0.5) * -0.16;
        Transform::from_xyz(s.cards.x + offset, s.cards.y, depth::CARDS_ON_TABLE + index as f32 * 0.1)
            .with_rotation(Quat::from_rotation_z(tilt))
            .with_scale(Vec3::splat(s.card_scale))
    }

    pub fn board_card(&self, slot: usize) -> Transform {
        let at = self.board[slot];
        Transform::from_xyz(at.x, at.y, depth::CARDS_ON_TABLE + slot as f32 * 0.1)
            .with_scale(Vec3::splat(self.board_card_scale))
    }

    pub fn deck_pose(&self) -> Transform {
        Transform::from_xyz(self.deck.x, self.deck.y, depth::CARDS_ON_TABLE + 5.0)
            .with_rotation(Quat::from_rotation_z(0.25))
            .with_scale(Vec3::splat(0.5))
    }
}
