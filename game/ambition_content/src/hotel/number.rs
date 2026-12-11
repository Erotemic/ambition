//! Hylbert's room numbers: canonical positive integers of any length the
//! input budget admits.
//!
//! A room number is an arbitrary-precision integer. No conversion to a
//! machine integer or a float occurs, so no hidden ceiling aliases two rooms.
//! The one limit is [`MAX_ROOM_NUMBER_DIGITS`], a work budget on input and
//! arithmetic. An input or a result over that budget is refused, never
//! wrapped or clamped.

use num_bigint::BigUint;
use num_traits::{One, ToPrimitive, Zero};

/// The most decimal digits a room number can have.
///
/// A work budget, not a property of the hotel: the hotel continues past it.
/// It must stay at or above 1,000 digits (the product requirement).
pub const MAX_ROOM_NUMBER_DIGITS: usize = 4096;

/// How many guest rooms a floor has. Floor `f` holds rooms `6f + 1`
/// through `6f + 6`; floor 0 is the lobby's floor.
pub const ROOMS_PER_FLOOR: u32 = 6;

/// A positive integer room number, canonical: no sign, no leading zero.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoomNumber(BigUint);

/// A nonnegative floor number whose first room is in budget. Floor `f`
/// holds rooms `6f + 1` through `6f + 6`; the last floor in budget can hold
/// fewer (its other numbers are over budget, so it has no door for them).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FloorIndex(BigUint);

/// A nonnegative row of Girdle's courtyard. A row has no rooms, so its one
/// limit is the budget on its own digits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CourtyardRow(BigUint);

/// Why a text is not a room number. Each kind has words a player can read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomNumberRefusal {
    Empty,
    /// A character that is not a decimal digit, at a byte offset.
    NotADigit { at: usize, found: char },
    Zero,
    /// More digits than [`MAX_ROOM_NUMBER_DIGITS`].
    TooLong { digits: usize },
    /// A floor whose first room is over the budget: it has no door.
    NoRoomsOnFloor,
}

impl std::fmt::Display for RoomNumberRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "Enter a room number."),
            Self::NotADigit { found, .. } => {
                write!(f, "A room number has only the digits 0 to 9, not '{found}'.")
            }
            Self::Zero => write!(f, "The rooms start at 1. There is no room 0."),
            Self::TooLong { digits } => write!(
                f,
                "That number has {digits} digits. The lift takes at most {MAX_ROOM_NUMBER_DIGITS}."
            ),
            Self::NoRoomsOnFloor => write!(
                f,
                "No room on that floor has a number of {MAX_ROOM_NUMBER_DIGITS} digits or fewer."
            ),
        }
    }
}

impl std::error::Error for RoomNumberRefusal {}

/// Parse canonical decimal digits: spaces at the ends are removed, leading
/// zeros are removed, and anything else that is not a digit is refused.
fn parse_digits(text: &str) -> Result<BigUint, RoomNumberRefusal> {
    let text = text.trim();
    if text.is_empty() {
        return Err(RoomNumberRefusal::Empty);
    }
    if let Some((at, found)) = text.char_indices().find(|(_, c)| !c.is_ascii_digit()) {
        return Err(RoomNumberRefusal::NotADigit { at, found });
    }
    let significant = text.trim_start_matches('0');
    if significant.len() > MAX_ROOM_NUMBER_DIGITS {
        return Err(RoomNumberRefusal::TooLong { digits: significant.len() });
    }
    if significant.is_empty() {
        return Ok(BigUint::zero());
    }
    Ok(BigUint::parse_bytes(significant.as_bytes(), 10).expect("only ASCII digits remain"))
}

fn digit_count(value: &BigUint) -> usize {
    if value.is_zero() { 1 } else { value.to_str_radix(10).len() }
}

impl RoomNumber {
    /// Parse a room number a player or an address gives.
    pub fn parse(text: &str) -> Result<Self, RoomNumberRefusal> {
        let value = parse_digits(text)?;
        if value.is_zero() {
            return Err(RoomNumberRefusal::Zero);
        }
        Ok(Self(value))
    }

    /// Parse the canonical spelling an address uses: digits, no leading
    /// zero, not zero, within budget. One room has one address.
    pub fn parse_canonical(text: &str) -> Option<Self> {
        (!text.starts_with('0') && text.bytes().all(|b| b.is_ascii_digit()))
            .then(|| Self::parse(text).ok())
            .flatten()
    }

    /// Whether the number is a perfect square.
    pub fn is_square(&self) -> bool {
        let root = self.0.sqrt();
        &root * &root == self.0
    }

    /// Whether the decimal digits read the same both ways.
    pub fn is_palindrome(&self) -> bool {
        let digits = self.digits();
        digits.bytes().eq(digits.bytes().rev())
    }

    /// Whether the number is a power of ten (1, 10, 100, ...).
    pub fn is_power_of_ten(&self) -> bool {
        let digits = self.digits();
        digits.starts_with('1') && digits[1..].bytes().all(|b| b == b'0')
    }

    /// A room number from a machine integer; `None` for zero.
    pub fn from_u64(value: u64) -> Option<Self> {
        (value > 0).then(|| Self(BigUint::from(value)))
    }

    /// A room number from an integer value; `None` for zero or over budget.
    pub fn from_biguint(value: BigUint) -> Option<Self> {
        (!value.is_zero() && digit_count(&value) <= MAX_ROOM_NUMBER_DIGITS).then_some(Self(value))
    }

    pub fn value(&self) -> &BigUint {
        &self.0
    }

    /// The canonical decimal digits.
    pub fn digits(&self) -> String {
        self.0.to_str_radix(10)
    }

    /// The floor the room is on: `(n - 1) div 6`.
    pub fn floor(&self) -> FloorIndex {
        FloorIndex((&self.0 - 1u32) / ROOMS_PER_FLOOR)
    }

    /// Which door of its floor the room has, from 0 (west) to 5 (east).
    pub fn door(&self) -> u32 {
        ((&self.0 - 1u32) % ROOMS_PER_FLOOR).to_u32().expect("a remainder of 6 fits")
    }

    /// The abbreviated sign text: the full number when it is short, else its
    /// first and last digits and how many digits it has.
    pub fn sign_text(&self, max_chars: usize) -> String {
        abbreviate(&self.digits(), max_chars)
    }
}

impl std::fmt::Display for RoomNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FloorIndex {
    /// Floor 0: the lobby's floor.
    pub fn ground() -> Self {
        Self(BigUint::zero())
    }

    /// A floor from a machine integer; `None` when it has no room in budget.
    pub fn from_u64(value: u64) -> Option<Self> {
        Self::from_biguint(BigUint::from(value))
    }

    /// A floor from an integer value; `None` when its first room is over
    /// the budget.
    pub fn from_biguint(value: BigUint) -> Option<Self> {
        let floor = Self(value);
        floor.room(0).is_some().then_some(floor)
    }

    /// Parse a floor number a player gives: spaces at the ends and leading
    /// zeros are removed; `0` is the lobby's floor.
    pub fn parse(text: &str) -> Result<Self, RoomNumberRefusal> {
        Self::from_biguint(parse_digits(text)?).ok_or(RoomNumberRefusal::NoRoomsOnFloor)
    }

    /// Parse the canonical spelling an address uses: digits, no leading zero
    /// except `0`. Refuses another spelling, so one floor has one address.
    pub fn parse_canonical(text: &str) -> Option<Self> {
        let canonical = text == "0" || (!text.is_empty() && !text.starts_with('0'));
        if !canonical || text.len() > MAX_ROOM_NUMBER_DIGITS {
            return None;
        }
        Self::parse(text).ok()
    }

    pub fn value(&self) -> &BigUint {
        &self.0
    }

    /// Whether this is floor 0, the lobby's floor.
    pub fn is_ground(&self) -> bool {
        self.0.is_zero()
    }

    pub fn digits(&self) -> String {
        self.0.to_str_radix(10)
    }

    /// The room behind door `door` (0..6) of this floor: `6f + door + 1`.
    /// `None` for a door out of range or a number over budget.
    pub fn room(&self, door: u32) -> Option<RoomNumber> {
        if door >= ROOMS_PER_FLOOR {
            return None;
        }
        RoomNumber::from_biguint(&self.0 * ROOMS_PER_FLOOR + door + BigUint::one())
    }

    /// The floor's rooms in budget, west to east: six, or fewer on the last
    /// floor in budget. Never none: a floor with no room is not a floor.
    pub fn rooms(&self) -> Vec<RoomNumber> {
        (0..ROOMS_PER_FLOOR).map_while(|door| self.room(door)).collect()
    }

    /// The abbreviated sign text of the floor number.
    pub fn sign_text(&self, max_chars: usize) -> String {
        abbreviate(&self.digits(), max_chars)
    }

    /// The floor above, up the stair: `None` past the last floor in budget.
    pub fn above(&self) -> Option<Self> {
        Self::from_biguint(&self.0 + BigUint::one())
    }

    /// The floor below, down the stair: `None` for floor 0 (its stair down
    /// is the lobby).
    pub fn below(&self) -> Option<Self> {
        (!self.is_ground()).then(|| Self(&self.0 - BigUint::one()))
    }
}

impl std::fmt::Display for FloorIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl CourtyardRow {
    /// Row 0, at Girdle's door.
    pub fn first() -> Self {
        Self(BigUint::zero())
    }

    /// Parse a canonical row index: digits, no leading zero except `0`,
    /// within the digit budget.
    pub fn parse_canonical(text: &str) -> Option<Self> {
        let canonical = text == "0" || (!text.is_empty() && !text.starts_with('0'));
        if !canonical || text.len() > MAX_ROOM_NUMBER_DIGITS {
            return None;
        }
        parse_digits(text).ok().map(Self)
    }

    pub fn digits(&self) -> String {
        self.0.to_str_radix(10)
    }

    /// The row to the west; `None` for row 0, whose west is the garden wall.
    pub fn west(&self) -> Option<Self> {
        (!self.0.is_zero()).then(|| Self(&self.0 - 1u32))
    }

    /// The row to the east; `None` when its index is over the digit budget.
    pub fn east(&self) -> Option<Self> {
        let next = &self.0 + 1u32;
        (digit_count(&next) <= MAX_ROOM_NUMBER_DIGITS).then_some(Self(next))
    }
}

/// The shortest number display that still names its ends.
pub const MIN_ABBREVIATION_CHARS: usize = 3;

/// `text` when it fits in `max_chars` characters, else its first and last
/// digits around an ellipsis, with a count of its digits when that fits:
/// `1234…7890 (1000 digits)`, then `123…890 (1000)`, then `12…90`. A display
/// only: the full digits stay the identity, and a reader that must have them
/// reads them, never this text. `max_chars` must be at least
/// [`MIN_ABBREVIATION_CHARS`].
/// The last room in budget: the number of [`MAX_ROOM_NUMBER_DIGITS`] nines.
pub fn last_room() -> RoomNumber {
    RoomNumber::from_biguint(num_traits::pow(BigUint::from(10u8), MAX_ROOM_NUMBER_DIGITS) - BigUint::one())
        .expect("the nines are in budget")
}

pub fn abbreviate(text: &str, max_chars: usize) -> String {
    debug_assert!(max_chars >= MIN_ABBREVIATION_CHARS, "{max_chars} characters cannot show both ends");
    let len = text.chars().count();
    if len <= max_chars {
        return text.to_string();
    }
    let ends = |keep: usize| {
        let (head, tail) = (keep.div_ceil(2), keep / 2);
        let chars: Vec<char> = text.chars().collect();
        let head: String = chars[..head].iter().collect();
        let tail: String = chars[len - tail..].iter().collect();
        format!("{head}…{tail}")
    };
    // A note fits when at least two digits of each end fit beside it.
    for note in [format!(" ({len} digits)"), format!(" ({len})")] {
        let room = max_chars.saturating_sub(note.chars().count() + 1);
        if room >= 4 {
            return format!("{}{note}", ends(room));
        }
    }
    ends(max_chars.max(MIN_ABBREVIATION_CHARS) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digits_of(len: usize, lead: char, fill: char) -> String {
        std::iter::once(lead).chain(std::iter::repeat_n(fill, len - 1)).collect()
    }

    #[test]
    fn a_room_number_is_canonical_and_refuses_what_is_not_a_positive_integer() {
        assert_eq!(RoomNumber::parse(" 0001729 ").unwrap().digits(), "1729");
        assert_eq!(RoomNumber::parse(""), Err(RoomNumberRefusal::Empty));
        assert_eq!(RoomNumber::parse("000"), Err(RoomNumberRefusal::Zero));
        assert!(matches!(RoomNumber::parse("-5"), Err(RoomNumberRefusal::NotADigit { found: '-', .. })));
        assert!(matches!(RoomNumber::parse("1e9"), Err(RoomNumberRefusal::NotADigit { found: 'e', .. })));
        assert!(matches!(RoomNumber::parse("١٢"), Err(RoomNumberRefusal::NotADigit { .. })), "only ASCII digits");
        let over = digits_of(MAX_ROOM_NUMBER_DIGITS + 1, '1', '0');
        assert_eq!(RoomNumber::parse(&over), Err(RoomNumberRefusal::TooLong { digits: MAX_ROOM_NUMBER_DIGITS + 1 }));
        let at_budget = digits_of(MAX_ROOM_NUMBER_DIGITS, '9', '9');
        assert_eq!(RoomNumber::parse(&at_budget).unwrap().digits(), at_budget);
    }

    #[test]
    fn rooms_map_to_floors_and_doors_and_back_at_every_magnitude() {
        for text in ["1", "6", "7", "1729", &digits_of(10, '1', '0'), &digits_of(100, '7', '3'), &digits_of(500, '2', '9'), &digits_of(1000, '1', '0'), &digits_of(1000, '9', '9')] {
            let room = RoomNumber::parse(text).unwrap();
            let back = room.floor().room(room.door()).expect("in budget");
            assert_eq!(back, room, "{text}");
        }
        assert_eq!(RoomNumber::parse("6").unwrap().door(), 5);
        assert!(RoomNumber::parse("6").unwrap().floor().is_ground(), "rooms 1 to 6 are on the lobby's floor");
        assert_eq!(RoomNumber::parse("7").unwrap().floor().digits(), "1");
    }

    #[test]
    fn the_last_floor_in_budget_holds_only_its_rooms_in_budget_and_no_floor_is_empty() {
        let largest = BigUint::parse_bytes(digits_of(MAX_ROOM_NUMBER_DIGITS, '9', '9').as_bytes(), 10).unwrap();
        let last = RoomNumber::from_biguint(largest.clone()).unwrap().floor();
        let rooms = last.rooms();
        assert!(!rooms.is_empty() && rooms.len() < ROOMS_PER_FLOOR as usize, "premise: a partial floor ({})", rooms.len());
        assert_eq!(rooms.last().unwrap().value(), &largest, "its last door is the largest number in budget");
        assert_eq!(last.room(rooms.len() as u32), None, "no door past the budget");
        let beyond = FloorIndex::from_biguint(last.value() + 1u32);
        assert_eq!(beyond, None, "a floor with no room in budget is refused");
        assert_eq!(FloorIndex::parse(&(last.value() + 1u32).to_str_radix(10)), Err(RoomNumberRefusal::NoRoomsOnFloor));
        assert_eq!(FloorIndex::parse(" 000 ").unwrap(), FloorIndex::ground(), "floor 0 is a floor");
        assert_eq!(FloorIndex::parse_canonical("007"), None, "one spelling per floor");
        // A floor whose number crosses a digit boundary has its own rooms.
        let nines = FloorIndex::parse(&digits_of(999, '9', '9')).unwrap();
        assert_eq!(nines.rooms().len(), ROOMS_PER_FLOOR as usize);
    }

    #[test]
    fn the_courtyard_rows_go_on_to_their_own_digit_budget() {
        let first = CourtyardRow::first();
        assert_eq!(first.west(), None, "row 0's west is the garden wall");
        assert_eq!(first.east().unwrap().digits(), "1");
        let last = CourtyardRow::parse_canonical(&digits_of(MAX_ROOM_NUMBER_DIGITS, '9', '9')).unwrap();
        assert_eq!(last.east(), None, "the row past the budget is refused, not wrapped");
        assert_eq!(last.west().unwrap().east(), Some(last.clone()));
        // A row is not limited by a floor's six rooms: the row before the
        // largest in budget leads on to it (a floor that far up has no room).
        let almost = last.west().unwrap();
        assert_eq!(almost.east(), Some(last.clone()));
        assert_eq!(FloorIndex::parse(&last.digits()), Err(RoomNumberRefusal::NoRoomsOnFloor));
    }

    #[test]
    fn a_long_number_abbreviates_on_a_sign_and_keeps_its_ends() {
        let room = RoomNumber::parse(&digits_of(1000, '1', '0')).unwrap();
        let sign = room.sign_text(24);
        assert!(sign.chars().count() <= 24, "{sign}");
        assert!(sign.starts_with('1') && sign.contains("1000 digits"), "{sign}");
        assert_eq!(RoomNumber::parse("1729").unwrap().sign_text(24), "1729");
        // Every budget keeps to its length and shows both ends; the count
        // shows when it fits.
        let text = digits_of(1000, '1', '7');
        for max in MIN_ABBREVIATION_CHARS..40 {
            let shown = abbreviate(&text, max);
            assert!(shown.chars().count() <= max, "{max}: {shown}");
            assert!(shown.starts_with('1') && shown.contains('…'), "{max}: {shown}");
        }
        assert_eq!(abbreviate(&text, 14), "177…777 (1000)");
        assert_eq!(abbreviate(&text, 20), "177…77 (1000 digits)");
        assert_eq!(abbreviate(&text, 3), "1…7");
    }
}
