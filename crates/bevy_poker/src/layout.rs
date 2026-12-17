//! Where things sit at the table: a fixed design canvas, the table's shape,
//! and each seat's anchors.
//!
//! The canvas is 1920 by 1080 units with its origin at the centre and +y up;
//! the table camera shows all of it on any window shape (extra room appears at
//! the edges). The viewer looks across the table from behind its near rail.
//! The human player's character sits at a near corner of the table, turned
//! toward the middle, with its cards (drawn large), its chips, its name and
//! the action controls beside it; the other seats sit around the far side,
//! behind the table.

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
    /// The human's character at its near corner: in front of the felt and
    /// what lies on it, behind the near rail.
    pub const HERO_CHARACTER: f32 = 70.0;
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
    /// The human's seat: at a near corner, its cards large.
    pub hero: bool,
    /// The depth band its character draws in.
    #[serde(default = "character_depth")]
    pub depth: f32,
}

fn character_depth() -> f32 {
    depth::CHARACTER
}

/// Which near corner of the table the human's character sits at. The action
/// controls are on the same side, beyond its cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeroCorner {
    #[default]
    NearLeft,
    NearRight,
}

impl HeroCorner {
    /// -1 for the left, +1 for the right.
    pub fn side(self) -> f32 {
        match self {
            HeroCorner::NearLeft => -1.0,
            HeroCorner::NearRight => 1.0,
        }
    }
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
    #[serde(default)]
    pub hero_corner: HeroCorner,
    /// The hero's nameboard: a panel across the bottom of its corner, in
    /// front of its character's waist, which holds its name plate and its
    /// face button. A seated sheet is cut a little under the table line;
    /// the near rail does not cover that cut at a near corner, the board
    /// does.
    #[serde(default)]
    pub hero_board: Option<Rect>,
}

/// The height of a card in canvas units at `card_scale` 1.
pub const CARD_SIZE: Vec2 = Vec2::new(125.0, 175.0);

impl TableLayout {
    /// The standard layout for `seats` seats with the hero at `hero` (or no
    /// hero: everyone sits across the far side).
    ///
    /// The hero's character sits at the near left corner, in front of the
    /// felt and behind the near rail, turned to the middle. The other seats
    /// sit in a row across the far side, behind the rail, as people across a
    /// card table do, moved away from the hero's corner; a seat further out
    /// to the side is nearer the viewer, so it sits lower and is drawn larger.
    pub fn standard(seats: usize, hero: Option<usize>) -> TableLayout {
        Self::with_corner(seats, hero, HeroCorner::default())
    }

    /// The standard layout with the hero's character at `corner`.
    pub fn with_corner(seats: usize, hero: Option<usize>, corner: HeroCorner) -> TableLayout {
        let felt_center = Vec2::new(0.0, -235.0);
        let felt_radii = Vec2::new(900.0, 290.0);
        let rail = Vec2::new(954.0, 323.0);
        let others: Vec<usize> = (0..seats).filter(|&s| Some(s) != hero).collect();
        let n = others.len().max(1);
        // From the hero's left to its right: the seats after the hero, in
        // turn order, so play passes left to right across the far side.
        let order: Vec<usize> = match hero {
            Some(h) => (1..seats).map(|i| (h + i) % seats).collect(),
            None => others.clone(),
        };
        let board_y = felt_center.y + 32.0;
        let pot = Vec2::new(0.0, board_y + 112.0);
        let spread = match n {
            1 => 0.0,
            2 => 0.42,
            3 => 0.62,
            _ => 0.7,
        };
        let side = corner.side();
        // The far side's row moves away from the hero's corner, so that no
        // one sits just over its head.
        let shift = if hero.is_some() { -side * 0.12 } else { 0.0 };
        let mut layouts: Vec<Option<SeatLayout>> = vec![None; seats];
        for (i, &seat) in order.iter().enumerate() {
            let t = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 * 2.0 - 1.0 };
            let x = (t * spread + shift).clamp(-0.84, 0.84) * rail.x;
            let along = (1.0 - (x / rail.x).powi(2)).max(0.0).sqrt();
            let rim_y = felt_center.y + rail.y * along;
            let nearness = 1.0 - along;
            let scale = 1.0 + 0.35 * nearness;
            // Toward the middle of the table, across.
            let toward = if x.abs() < 1.0 { 1.0 } else { -x.signum() };
            // A seat straight across keeps the middle clear for the pot and
            // its label: its cards to one side, its stack to the other.
            let across = x.abs() < 1.0;
            let cards = if across { Vec2::new(130.0, rim_y - 108.0) } else { Vec2::new(x * 0.94, rim_y - 108.0 - 30.0 * nearness) };
            layouts[seat] = Some(SeatLayout {
                anchor: Vec2::new(x, rim_y),
                scale,
                facing: toward,
                cards,
                card_scale: 0.6 + 0.12 * nearness,
                stack: if across { Vec2::new(-130.0, cards.y - 6.0) } else { cards + Vec2::new(-toward * 140.0, -6.0) },
                bet: if across { cards + Vec2::new(0.0, -70.0) } else { cards.lerp(pot, 0.38) + Vec2::new(0.0, -12.0) },
                // Beside the character at its chest, on the side away from
                // the middle: clear of its hands, its cards and its bets. On
                // the hero's side the hero's character rises there, so the
                // plate goes on the middle's side.
                // Inside the frame: the view is the table's width.
                plate: Vec2::new(
                    (x - if hero.is_some() && x * side > 0.0 { -toward } else { toward } * 175.0 * scale).clamp(-850.0, 850.0),
                    rim_y + 70.0,
                ),
                gaze: felt_center,
                button: cards + Vec2::new(toward * 30.0, -100.0),
                speech: Vec2::new(x + toward * 60.0, rim_y + 360.0 * scale),
                hero: false,
                depth: depth::CHARACTER,
            });
        }
        // The hero's corner, mirrored for the right: its character at the
        // near rail, turned to the middle; toward the middle from it, its
        // cards, then its chips; the action bar beyond them.
        let mirror = |x: f32| -side * x;
        let hero_cards = {
            let (a, b) = (mirror(-440.0), mirror(-272.0));
            [Vec2::new(a.min(b), -400.0), Vec2::new(a.max(b), -400.0)]
        };
        let mut hero_board = None;
        if let Some(h) = hero {
            let x = mirror(-700.0);
            let along = (1.0 - (x / rail.x).powi(2)).max(0.0).sqrt();
            layouts[h] = Some(SeatLayout {
                // The near rail crosses its waist; it sits a little above the
                // rail's line, being nearest the viewer.
                anchor: Vec2::new(x, felt_center.y - rail.y * along + 30.0),
                scale: 1.6,
                facing: -side,
                cards: Vec2::new(mirror(-356.0), -400.0),
                card_scale: 1.3,
                stack: Vec2::new(mirror(-150.0), -462.0),
                // Toward the pot from its chips, under the board.
                bet: Vec2::new(mirror(-80.0), -335.0),
                // On its nameboard, beside the face set's button.
                plate: Vec2::new(mirror(-640.0), -492.0),
                gaze: felt_center,
                // Between its cards and its bets.
                button: Vec2::new(mirror(-150.0), -298.0),
                // Over its head.
                speech: Vec2::new(mirror(-640.0), -20.0),
                hero: true,
                depth: depth::HERO_CHARACTER,
            });
            // Past the frame's edge and bottom, for wider and taller windows;
            // its top edge just over the character's table line.
            let top = felt_center.y - rail.y * along + 30.0 - 16.0;
            hero_board = Some(Rect::new(mirror(-1300.0), -800.0, mirror(-548.0), top));
        }
        let board_card_scale = 0.82;
        let step = CARD_SIZE.x * board_card_scale + 14.0;
        let board = std::array::from_fn(|i| Vec2::new((i as f32 - 2.0) * step, board_y));
        TableLayout {
            felt_center,
            felt_radii,
            board,
            board_card_scale,
            pot,
            // Beside the board, on the side away from the hero's corner, short
            // of the cards of the seats across.
            deck: Vec2::new(side * -430.0, board_y - 45.0),
            seats: layouts.into_iter().map(|l| l.expect("every seat laid out")).collect(),
            hero_cards,
            hero_card_scale: 1.24,
            hero_corner: corner,
            hero_board,
        }
    }

    /// A card's resting pose at a seat's place on the felt (`index` 0 or 1).
    pub fn seat_card(&self, seat: usize, index: usize) -> Transform {
        let s = &self.seats[seat];
        if s.hero {
            let at = self.hero_cards[index];
            let tilt = if index == 0 { 0.1 } else { -0.09 };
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
            .with_rotation(Quat::from_rotation_z(-0.06))
            .with_scale(Vec3::splat(self.board_card_scale * 0.92))
    }
}
