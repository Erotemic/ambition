//! Where things sit at the table: the part of the canvas a view shows, the
//! table's shape, and each seat's anchors.
//!
//! Positions are in canvas units, with the origin at the middle of the view
//! and +y up. The composition is designed for a frame of 1920 by 1080 units
//! ([`CANVAS`]). A view of any size shows a frame of its own shape
//! ([`frame_for`]), and the layout is composed for that frame
//! ([`TableLayout::fit`]), not scaled from the canvas:
//!
//! - A view shows all of the canvas, and more on its longer side, while a
//!   unit takes at least [`MIN_PIXELS_PER_UNIT`]. A smaller view shows less,
//!   so that names, amounts and cards stay legible.
//! - The composition is built up from the frame's bottom edge: the
//!   player's cards, the line of its hand, the board, the far seats' cards,
//!   the far rail, the far seats. A short frame makes the cards, the gaps
//!   and the far seats smaller, and gives the room less. A tall frame gives
//!   half of its extra height to the felt and half to the room.
//! - A narrow frame makes the table narrower: it fills the frame's width,
//!   the far seats come closer together and get smaller, and their name
//!   plates move from beside them onto their chests, a row of plates above
//!   the board.
//! - The player's corner keeps its distances from the frame's side edge
//!   (the canvas's, in a frame wider than the canvas), so its nameboard
//!   reaches the frame's corner, where a host's controls beside it are.
//!
//! The viewer looks across the table from behind its near rail. The human
//! player's character sits at a near corner of the table, turned toward the
//! middle, with its cards (drawn large), its chips, its name and the action
//! controls beside it; the other seats sit around the far side, behind the
//! table.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// The design frame: 1920 by 1080 units.
pub const CANVAS: Vec2 = Vec2::new(1920.0, 1080.0);

/// The fewest pixels a canvas unit takes. A view too small to show all of
/// the canvas at this size shows less of it.
pub const MIN_PIXELS_PER_UNIT: f32 = 0.5;

/// Half the table's size at the rail's outer edge, in the design frame.
const RAIL: Vec2 = Vec2::new(954.0, 323.0);
/// Half the felt's size inside the rail, in the design frame.
const FELT: Vec2 = Vec2::new(900.0, 290.0);

/// The band along the frame's top kept clear of the far seats' heads: a host
/// or the plugin's controls are there.
const TOP_BAND: f32 = 90.0;
/// How high a far seat's character rises over the far rail, at scale 1.
const FAR_HEAD: f32 = 340.0;
/// How far under the far rail a far seat's cards reach, at scale 1.
const FAR_CARDS: f32 = 160.5;

/// The part of the canvas a view of `view` logical pixels shows, centred on
/// the origin: the whole canvas and more on the view's longer side, or less
/// where a unit would take fewer than [`MIN_PIXELS_PER_UNIT`].
pub fn frame_for(view: Vec2) -> Vec2 {
    let view = view.max(Vec2::ONE);
    view * (CANVAS / view).max_element().min(1.0 / MIN_PIXELS_PER_UNIT)
}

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
    /// The human's character at its near corner: in front of the felt, what
    /// lies on it and the near rail, as one sitting at the table's corner.
    pub const HERO_CHARACTER: f32 = 92.0;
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

fn canvas() -> Vec2 {
    CANVAS
}

/// A name plate's size where there is room for it.
pub const PLATE: Vec2 = Vec2::new(216.0, 68.0);

fn plate_size() -> Vec2 {
    PLATE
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

/// The whole table's layout, for one viewer (on the viewer's entity).
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableLayout {
    /// The part of the canvas the view shows, centred on the origin.
    #[serde(default = "canvas")]
    pub frame: Vec2,
    /// The felt's ellipse: centre and radii.
    pub felt_center: Vec2,
    pub felt_radii: Vec2,
    pub board: [Vec2; 5],
    pub board_card_scale: f32,
    pub pot: Vec2,
    /// Where the pot's amount reads.
    pub pot_label: Vec2,
    /// A name plate's size: narrower where the far seats sit close.
    #[serde(default = "plate_size")]
    pub plate_size: Vec2,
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
    /// front of its character's waist, which holds all of its name plate and
    /// its face button. A seated sheet is cut a little under the table line;
    /// at a near corner, where the character is in front of the rail, the
    /// board covers that cut.
    #[serde(default)]
    pub hero_board: Option<Rect>,
}

/// The height of a card in canvas units at `card_scale` 1.
pub const CARD_SIZE: Vec2 = Vec2::new(125.0, 175.0);

const HERO_CARD_TILTS: [f32; 2] = [0.1, -0.09];

impl TableLayout {
    /// The layout for the design frame with `seats` seats and the hero at
    /// `hero` (or no hero: everyone sits across the far side).
    ///
    /// The hero's character sits at the near left corner, in front of the
    /// felt and behind the near rail, turned to the middle. The other seats
    /// sit in a row across the far side, behind the rail, as people across a
    /// card table do, moved away from the hero's corner; a seat further out
    /// to the side is nearer the viewer, so it sits lower and is drawn larger.
    pub fn standard(seats: usize, hero: Option<usize>) -> TableLayout {
        Self::with_corner(seats, hero, HeroCorner::default())
    }

    /// The layout for the design frame with the hero's character at `corner`.
    pub fn with_corner(seats: usize, hero: Option<usize>, corner: HeroCorner) -> TableLayout {
        Self::fit(seats, hero, corner, CANVAS)
    }

    /// The layout for a view of `view` logical pixels.
    pub fn for_view(seats: usize, hero: Option<usize>, corner: HeroCorner, view: Vec2) -> TableLayout {
        Self::fit(seats, hero, corner, frame_for(view))
    }

    /// The layout composed for a frame of `frame` canvas units (see the
    /// module's rules).
    pub fn fit(seats: usize, hero: Option<usize>, corner: HeroCorner, frame: Vec2) -> TableLayout {
        let (w, h) = (frame.x, frame.y);
        // 0 for the design frame or larger, 1 for a frame two thirds of it.
        let narrow = ((CANVAS.x - w) / (CANVAS.x / 3.0)).clamp(0.0, 1.0);
        let short = ((CANVAS.y - h) / (CANVAS.y / 3.0)).clamp(0.0, 1.0);
        let tall = (h - CANVAS.y).max(0.0);
        let bottom = -h * 0.5;
        let side = corner.side();
        // A point `d` in from the hero's side edge: the frame's, or the
        // canvas's in a frame wider than the canvas.
        let edge = side * w.min(CANVAS.x) * 0.5;
        let inward = |d: f32| edge - side * d;

        // Up from the bottom edge: the hero's cards; a line for its hand, in
        // words; the board; room for the far seats' cards; the far rail.
        let hero_card_scale = 1.24 * (1.0 - 0.12 * short);
        let board_card_scale = 0.82 * (1.0 - 0.12 * short);
        let hero_h = CARD_SIZE.y * hero_card_scale;
        let board_h = CARD_SIZE.y * board_card_scale;
        let tilted_half_height = HERO_CARD_TILTS.into_iter().map(|tilt| {
            let (sin, cos) = tilt.sin_cos();
            (sin.abs() * CARD_SIZE.x + cos.abs() * CARD_SIZE.y) * hero_card_scale * 0.5
        }).fold(0.0, f32::max);
        let hero_y = bottom + tilted_half_height + (11.5 * (1.0 - short)).max(5.0);
        let board_y = hero_y + hero_h * 0.5 + 60.75 - 21.0 * short + board_h * 0.5;
        let board_top = board_y + board_h * 0.5;
        let felt_gap = 34.75 + tall * 0.5;
        // The far seats, their cards and the room above them take what is
        // left under a band at the top for a row of controls: never more
        // than at the design frame.
        let far = ((h * 0.5 - TOP_BAND - board_top - felt_gap) / (FAR_HEAD + FAR_CARDS)).clamp(0.4, 1.0);
        let far_rail = board_top + felt_gap + FAR_CARDS * far;
        let near_rail = bottom - 18.0;
        // In a narrow frame the table fills the frame's width.
        let rail = Vec2::new(RAIL.x + (w * 0.5 - 24.0 - RAIL.x) * narrow, (far_rail - near_rail) * 0.5);
        let felt_center = Vec2::new(0.0, (far_rail + near_rail) * 0.5);
        let felt_radii = rail * FELT / RAIL;

        let others: Vec<usize> = (0..seats).filter(|&s| Some(s) != hero).collect();
        let n = others.len().max(1);
        // From the hero's left to its right: the seats after the hero, in
        // turn order, so play passes left to right across the far side.
        let order: Vec<usize> = match hero {
            Some(h) => (1..seats).map(|i| (h + i) % seats).collect(),
            None => others.clone(),
        };
        // In a narrow frame the board moves toward the far side, clear of
        // the hero's character.
        let board_x = -side * 40.0 * narrow;
        // Over the board, and its amount over it: lower in a short frame,
        // under the far seats' plates.
        let pot = Vec2::new(board_x, board_y + 100.0 - 30.0 * short);
        let pot_label = pot + Vec2::Y * (96.0 - 40.0 * short);
        let spread = match n {
            1 => 0.0,
            2 => 0.42,
            3 => 0.62,
            4 => 0.7,
            // As wide as the side's limit allows with the shift below.
            _ => 0.72,
        };
        // The far side's row moves away from the hero's corner, so that no
        // one sits just over its head.
        let shift = if hero.is_some() { -side * 0.12 } else { 0.0 };
        // Seats closer together than six at the design frame are smaller.
        let room = if n > 1 { rail.x * 2.0 * spread / (n - 1) as f32 } else { rail.x };
        let crowd = (room / 330.0).clamp(0.7, 1.0);
        // A plate beside its character where the seats have room for it,
        // on its chest where it would cover the next seat: the plates make
        // a row above the board.
        let beside = ((room - 360.0) / 80.0).clamp(0.0, 1.0);
        // Plates on the chests of close seats are narrower than their room.
        let plate_size = Vec2::new(PLATE.x.min(room - 8.0).max(150.0), PLATE.y);
        let plate_reach = w.min(CANVAS.x) * 0.5 - 110.0;
        let mut layouts: Vec<Option<SeatLayout>> = vec![None; seats];
        for (i, &seat) in order.iter().enumerate() {
            let t = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 * 2.0 - 1.0 };
            let x = (t * spread + shift).clamp(-0.84, 0.84) * rail.x;
            let along = (1.0 - (x / rail.x).powi(2)).max(0.0).sqrt();
            let rim_y = felt_center.y + rail.y * along;
            let nearness = 1.0 - along;
            let scale = (1.0 + 0.35 * nearness) * far * crowd;
            // Toward the middle of the table, across.
            let toward = if x.abs() < 1.0 { 1.0 } else { -x.signum() };
            // A seat across, near the middle, keeps the middle clear for the
            // pot and its label: its cards to one side, its stack to the
            // other.
            let across = (x - pot.x).abs() < 160.0;
            let cards = if across {
                Vec2::new(pot.x + 165.0, rim_y - 108.0 * far)
            } else {
                Vec2::new(x * 0.94, rim_y - (108.0 + 30.0 * nearness) * far)
            };
            // Beside the character at its chest, on the side away from the
            // middle: clear of its hands, its cards and its bets. On the
            // hero's side the hero's character rises there, so the plate
            // goes on the middle's side. Inside the frame.
            let away = if hero.is_some() && x * side > 0.0 { -toward } else { toward };
            layouts[seat] = Some(SeatLayout {
                anchor: Vec2::new(x, rim_y),
                scale,
                facing: toward,
                cards,
                card_scale: (0.6 + 0.12 * nearness) * far,
                stack: if across { Vec2::new(pot.x - 165.0, cards.y - 6.0) } else { cards + Vec2::new(-toward * 140.0 * far, -6.0) },
                bet: if across { cards + Vec2::new(0.0, -70.0 * far) } else { cards.lerp(pot, 0.38) + Vec2::new(0.0, -12.0) },
                plate: Vec2::new((x - away * 175.0 * scale * beside).clamp(-plate_reach, plate_reach), rim_y + 70.0 * far * crowd),
                gaze: felt_center,
                // On the hero's side its character's head rises over the
                // cards' outer side: there the button goes further in.
                button: cards + Vec2::new(toward * if hero.is_some() && x * side > 0.0 { 120.0 } else { 30.0 }, -100.0 * far),
                speech: Vec2::new(x + toward * 60.0, rim_y + 360.0 * scale),
                hero: false,
                depth: depth::CHARACTER,
            });
        }
        // The hero's corner: its character at the near rail, turned to the
        // middle; toward the middle from it, its cards, then its chips; the
        // action bar beyond them.
        let hero_cards = {
            let (a, b) = (inward(550.0), inward(718.0));
            [Vec2::new(a.min(b), hero_y), Vec2::new(a.max(b), hero_y)]
        };
        let mut hero_board = None;
        if let Some(h) = hero {
            // In a narrow frame, nearer the edge and smaller: clear of the
            // board.
            let x = inward(260.0 - 50.0 * narrow);
            let along = (1.0 - (x / rail.x).powi(2)).max(0.0).sqrt();
            // The near rail crosses its waist; it sits a little above the
            // rail's line, being nearest the viewer.
            let anchor = Vec2::new(x, felt_center.y - rail.y * along + 30.0);
            let scale = 1.6 * (1.0 - 0.35 * short) * (1.0 - 0.12 * narrow);
            layouts[h] = Some(SeatLayout {
                anchor,
                scale,
                facing: -side,
                cards: Vec2::new(inward(634.0), hero_y),
                card_scale: 1.3 * (1.0 - 0.12 * short),
                stack: Vec2::new(inward(850.0), hero_y - 42.0),
                // Toward the pot from its chips, under the line of its hand.
                bet: Vec2::new(inward(880.0), hero_y + 55.0),
                // On its nameboard, beside the face set's button.
                plate: Vec2::new(inward(344.0), bottom + 48.0),
                gaze: felt_center,
                // Beside its bets, toward the middle, past the line of its hand.
                button: Vec2::new(inward(970.0), hero_y + 130.0),
                // Over its head.
                speech: Vec2::new(x + side * -60.0, anchor.y + 252.5 * scale),
                hero: true,
                depth: depth::HERO_CHARACTER,
            });
            // Past the frame's edge and bottom; its top edge just over the
            // character's table line.
            let (a, b) = (inward(-340.0), inward(462.0));
            hero_board = Some(Rect::new(a.min(b), bottom - 260.0, a.max(b), anchor.y - 16.0));
        }
        let step = CARD_SIZE.x * board_card_scale + 14.0;
        let board = std::array::from_fn(|i| Vec2::new(board_x + (i as f32 - 2.0) * step, board_y));
        TableLayout {
            frame,
            felt_center,
            felt_radii,
            board,
            board_card_scale,
            pot,
            pot_label,
            plate_size,
            // Beside the board, on the side away from the hero's corner, short
            // of the cards of the seats across.
            deck: Vec2::new(side * -430.0, board_y - 69.0),
            seats: layouts.into_iter().map(|l| l.expect("every seat laid out")).collect(),
            hero_cards,
            hero_card_scale,
            hero_corner: corner,
            hero_board,
        }
    }

    /// The table's size relative to the design frame's: the table's art is
    /// drawn stretched by it.
    pub fn table_stretch(&self) -> Vec2 {
        self.felt_radii / FELT
    }

    /// Where the hero's hand reads, in words: in the strip between the board
    /// and its cards, from near the outer edge of its cards toward the middle.
    /// The point is the line's outer end; `true` if the line runs to the
    /// right of it.
    pub fn hero_hand_line(&self) -> (Vec2, bool) {
        let board_bottom = self.board[0].y - CARD_SIZE.y * self.board_card_scale * 0.5;
        let cards_top = self.hero_cards[0].y + CARD_SIZE.y * self.hero_card_scale * 0.5;
        // In from the cards' outer edge, clear of the character's head when
        // it leans in.
        let half_width = CARD_SIZE.x * self.hero_card_scale * 0.5 - 48.0;
        let y = (board_bottom + cards_top) * 0.5;
        match self.hero_corner {
            HeroCorner::NearLeft => (Vec2::new(self.hero_cards[0].x - half_width, y), true),
            HeroCorner::NearRight => (Vec2::new(self.hero_cards[1].x + half_width, y), false),
        }
    }

    /// A card's resting pose at a seat's place on the felt (`index` 0 or 1).
    pub fn seat_card(&self, seat: usize, index: usize) -> Transform {
        let s = &self.seats[seat];
        if s.hero {
            let at = self.hero_cards[index];
            let tilt = HERO_CARD_TILTS[index];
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

    /// The width from the inner edge of the hero's cards to the frame's far
    /// side edge: the room for the action controls beside them.
    pub fn room_beside_hand(&self) -> f32 {
        let half_card = CARD_SIZE.x * self.hero_card_scale * 0.5;
        let inner = match self.hero_corner {
            HeroCorner::NearLeft => -self.hero_cards[1].x,
            HeroCorner::NearRight => self.hero_cards[0].x,
        };
        self.frame.x * 0.5 + inner - half_card
    }

    /// A hole card's pose once its seat has shown it: lifted toward the
    /// middle and a little larger, so that the hand reads from across the
    /// table. The hero's own cards stay where they are.
    pub fn shown_card(&self, seat: usize, index: usize) -> Transform {
        let mut pose = self.seat_card(seat, index);
        if !self.seats[seat].hero {
            let toward = (self.felt_center - pose.translation.truncate()).normalize_or_zero() * 30.0;
            pose.translation += toward.extend(0.0);
            pose.scale = Vec3::splat(self.seats[seat].card_scale * 1.25);
        }
        pose
    }

    pub fn board_card(&self, slot: usize) -> Transform {
        let at = self.board[slot];
        Transform::from_xyz(at.x, at.y, depth::CARDS_ON_TABLE + slot as f32 * 0.1)
            .with_scale(Vec3::splat(self.board_card_scale))
    }

    /// In a game of piles the cards are all there is to watch, so they are
    /// larger than a board's.
    fn pile_card_scale(&self, seat: usize) -> f32 {
        if self.seats[seat].hero { self.hero_card_scale * 0.72 } else { self.board_card_scale * 1.15 }
    }

    /// Where a seat's own pile of cards stands.
    pub fn pile_pose(&self, seat: usize) -> Transform {
        let mut pose = self.seat_card(seat, 0);
        pose.rotation = Quat::from_rotation_z(-0.05);
        pose.scale = Vec3::splat(self.pile_card_scale(seat));
        pose
    }

    /// The place of the `index`th card that a seat lays in a round. Each lies
    /// over the last, a step along. The other seats lay toward the middle, and
    /// the hero lays beside its pile, clear of the result line.
    pub fn laid_card(&self, seat: usize, index: usize) -> Transform {
        let s = &self.seats[seat];
        let pile = self.pile_pose(seat).translation.truncate();
        let scale = self.pile_card_scale(seat);
        let middle = Vec2::new(self.felt_center.x, self.board[2].y);
        let along = if pile.x <= middle.x { 1.0 } else { -1.0 };
        let base = if s.hero { pile + Vec2::new(CARD_SIZE.x * scale * 1.2 * along, 0.0) } else { pile.lerp(middle, 0.42) };
        let step = Vec2::new(CARD_SIZE.x * scale * 0.3 * along, -CARD_SIZE.y * scale * 0.05);
        let at = base + step * index as f32;
        Transform::from_xyz(at.x, at.y, depth::CARDS_ON_TABLE + 1.0 + index as f32 * 0.1)
            .with_rotation(Quat::from_rotation_z(((seat * 7 + index * 5) % 5) as f32 * 0.03 - 0.06))
            .with_scale(Vec3::splat(scale))
    }

    pub fn deck_pose(&self) -> Transform {
        Transform::from_xyz(self.deck.x, self.deck.y, depth::CARDS_ON_TABLE + 5.0)
            .with_rotation(Quat::from_rotation_z(-0.06))
            .with_scale(Vec3::splat(self.board_card_scale * 0.92))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test matrix: full screens, Steam Deck, two side by side, two one
    /// over the other, four in quarters, on 1280 by 720 and 1920 by 1080.
    const VIEWS: [Vec2; 8] = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1280.0, 800.0),
        Vec2::new(780.0, 355.0),
        Vec2::new(640.0, 720.0),
        Vec2::new(1280.0, 360.0),
        Vec2::new(640.0, 360.0),
        Vec2::new(960.0, 1080.0),
        Vec2::new(1920.0, 540.0),
    ];

    fn boxed(center: Vec2, size: Vec2) -> Rect {
        Rect::from_center_size(center, size)
    }

    fn inside(frame: Vec2, r: Rect) -> bool {
        let half = frame * 0.5 + Vec2::splat(0.5);
        r.min.x >= -half.x && r.max.x <= half.x && r.min.y >= -half.y && r.max.y <= half.y
    }

    #[test]
    fn a_view_shows_its_shape_and_keeps_units_legible() {
        for view in VIEWS {
            let frame = frame_for(view);
            assert!((frame.x / frame.y - view.x / view.y).abs() < 1e-4, "{view}: {frame}");
            assert!(view.x / frame.x >= MIN_PIXELS_PER_UNIT - 1e-4, "{view}: {frame}");
            // All of the canvas, unless a unit would be too small.
            if (view / CANVAS).min_element() >= MIN_PIXELS_PER_UNIT {
                assert!(frame.x >= CANVAS.x - 0.01 && frame.y >= CANVAS.y - 0.01, "{view}: {frame}");
            }
        }
        // The design frame is the design composition.
        assert_eq!(TableLayout::for_view(4, Some(0), HeroCorner::NearLeft, Vec2::new(1280.0, 720.0)), TableLayout::standard(4, Some(0)));
    }

    #[test]
    fn every_view_holds_its_table() {
        for view in VIEWS {
            for seats in [2, 4, 6] {
                for hero in [Some(0), Some(seats - 1), None] {
                    for corner in [HeroCorner::NearLeft, HeroCorner::NearRight] {
                        let l = TableLayout::for_view(seats, hero, corner, view);
                        let at = format!("{view} with {seats} seats, hero {hero:?} at {corner:?}");
                        let board_card = CARD_SIZE * l.board_card_scale;
                        for slot in l.board {
                            assert!(inside(l.frame, boxed(slot, board_card)), "{at}: a board card leaves the frame");
                        }
                        if let Some(hero) = hero {
                            for index in 0..2 {
                                let card = l.seat_card(hero, index);
                                for x in [-0.5, 0.5] {
                                    for y in [-0.5, 0.5] {
                                        let corner = card.transform_point((CARD_SIZE * Vec2::new(x, y)).extend(0.0)).truncate();
                                        assert!(inside(l.frame, Rect::from_corners(corner, corner)), "{at}: a hero card leaves the frame at {corner}");
                                        assert!(corner.y < l.board[0].y - board_card.y * 0.5, "{at}: the hero's cards reach the board");
                                    }
                                }
                            }
                            // The hero's character, drawn over the felt,
                            // leaves the board's near end clear.
                            let me = &l.seats[hero];
                            let near_end = l.board.iter().map(|b| (b.x - me.anchor.x).abs()).fold(f32::MAX, f32::min) - board_card.x * 0.5;
                            assert!(near_end >= 120.0 * me.scale, "{at}: the hero's character reaches the board ({near_end})");
                        }
                        let plates: Vec<Rect> = l.seats.iter().map(|s| boxed(s.plate, l.plate_size)).collect();
                        for (i, a) in plates.iter().enumerate() {
                            assert!(inside(l.frame, *a), "{at}: seat {i}'s plate leaves the frame");
                            for (j, b) in plates.iter().enumerate().skip(i + 1) {
                                assert!(a.intersect(*b).is_empty(), "{at}: the plates of seats {i} and {j} overlap");
                            }
                        }
                        for (i, s) in l.seats.iter().enumerate().filter(|(_, s)| !s.hero) {
                            // A far seat's head, at its scale, under the band
                            // along the top.
                            let head = s.anchor.y + FAR_HEAD * s.scale / (1.0 + 0.35 * (1.0 - (1.0 - (s.anchor.x / (l.felt_radii.x * RAIL.x / FELT.x)).powi(2)).max(0.0).sqrt()));
                            assert!(head <= l.frame.y * 0.5 - TOP_BAND + 1.0, "{at}: seat {i}'s head reaches the top band ({head})");
                        }
                    }
                }
            }
        }
    }
}
