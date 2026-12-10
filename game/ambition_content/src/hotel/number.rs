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

/// How many guest doors a corridor section has.
pub const DOORS_PER_SECTION: u32 = 6;

/// A positive integer room number, canonical: no sign, no leading zero.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoomNumber(BigUint);

/// A nonnegative corridor section index. Section `c` holds rooms
/// `6c + 1` through `6c + 6`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SectionIndex(BigUint);

/// Why a text is not a room number. Each kind has words a player can read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomNumberRefusal {
    Empty,
    /// A character that is not a decimal digit, at a byte offset.
    NotADigit { at: usize, found: char },
    Zero,
    /// More digits than [`MAX_ROOM_NUMBER_DIGITS`].
    TooLong { digits: usize },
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

    /// The section the room is in: `(n - 1) div 6`.
    pub fn section(&self) -> SectionIndex {
        SectionIndex((&self.0 - 1u32) / DOORS_PER_SECTION)
    }

    /// Which door of its section the room has, from 0 (west) to 5 (east).
    pub fn door(&self) -> u32 {
        ((&self.0 - 1u32) % DOORS_PER_SECTION).to_u32().expect("a remainder of 6 fits")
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

impl SectionIndex {
    /// Section 0, the one beside the lobby.
    pub fn first() -> Self {
        Self(BigUint::zero())
    }

    /// Parse a canonical section index: digits, no leading zero except "0".
    /// Refuses a non-canonical spelling so one section has one address.
    pub fn parse_canonical(text: &str) -> Option<Self> {
        let canonical = text == "0" || (!text.is_empty() && !text.starts_with('0'));
        if !canonical || text.len() > MAX_ROOM_NUMBER_DIGITS {
            return None;
        }
        parse_digits(text).ok().map(Self)
    }

    pub fn value(&self) -> &BigUint {
        &self.0
    }

    pub fn is_first(&self) -> bool {
        self.0.is_zero()
    }

    pub fn digits(&self) -> String {
        self.0.to_str_radix(10)
    }

    /// The section to the west; `None` for section 0, whose west is the lobby.
    pub fn west(&self) -> Option<Self> {
        (!self.0.is_zero()).then(|| Self(&self.0 - 1u32))
    }

    /// The section to the east; `None` when its rooms would exceed the budget.
    pub fn east(&self) -> Option<Self> {
        let next = Self(&self.0 + 1u32);
        next.room(DOORS_PER_SECTION - 1).map(|_| next)
    }

    /// The room behind door `door` (0..6) of this section: `6c + door + 1`.
    /// `None` for a door out of range or a number over budget.
    pub fn room(&self, door: u32) -> Option<RoomNumber> {
        if door >= DOORS_PER_SECTION {
            return None;
        }
        RoomNumber::from_biguint(&self.0 * DOORS_PER_SECTION + door + BigUint::one())
    }
}

/// `text` when it fits in `max_chars`, else its first and last digits around
/// a count of its digits, e.g. `1234…7890 (1000 digits)`.
pub fn abbreviate(text: &str, max_chars: usize) -> String {
    if text.len() <= max_chars {
        return text.to_string();
    }
    let note = format!(" ({} digits)", text.len());
    let keep = max_chars.saturating_sub(note.len() + 1).max(2);
    let head = keep.div_ceil(2);
    let tail = keep / 2;
    format!("{}…{}{note}", &text[..head], &text[text.len() - tail..])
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
    fn rooms_map_to_sections_and_doors_and_back_at_every_magnitude() {
        for text in ["1", "6", "7", "1729", &digits_of(10, '1', '0'), &digits_of(100, '7', '3'), &digits_of(500, '2', '9'), &digits_of(1000, '1', '0'), &digits_of(1000, '9', '9')] {
            let room = RoomNumber::parse(text).unwrap();
            let back = room.section().room(room.door()).expect("in budget");
            assert_eq!(back, room, "{text}");
        }
        assert_eq!(RoomNumber::parse("6").unwrap().door(), 5);
        assert_eq!(RoomNumber::parse("7").unwrap().section().digits(), "1");
    }

    #[test]
    fn adjacent_sections_cross_digit_boundaries_without_an_empty_section() {
        // Section 10^999 - 1 to 10^999: a digit is added, not lost.
        let nines = SectionIndex::parse_canonical(&digits_of(999, '9', '9')).unwrap();
        let east = nines.east().expect("in budget");
        assert_eq!(east.digits(), digits_of(1000, '1', '0'));
        assert_eq!(east.west(), Some(nines));
        assert_eq!(SectionIndex::parse_canonical("0").unwrap().west(), None, "section 0's west is the lobby");
        assert_eq!(SectionIndex::parse_canonical("007"), None, "one spelling per section");
        // The last section in budget: its east room, 6c + 6, is the last
        // number of `MAX_ROOM_NUMBER_DIGITS` digits that it can be.
        let largest = BigUint::parse_bytes(digits_of(MAX_ROOM_NUMBER_DIGITS, '9', '9').as_bytes(), 10).unwrap();
        let last = SectionIndex((largest - 6u32) / DOORS_PER_SECTION);
        assert!(last.room(DOORS_PER_SECTION - 1).is_some(), "premise: the last section's rooms are in budget");
        assert_eq!(last.east(), None, "the east of the last section in budget is refused, not wrapped");
    }

    #[test]
    fn a_long_number_abbreviates_on_a_sign_and_keeps_its_ends() {
        let room = RoomNumber::parse(&digits_of(1000, '1', '0')).unwrap();
        let sign = room.sign_text(24);
        assert!(sign.chars().count() <= 24, "{sign}");
        assert!(sign.starts_with('1') && sign.contains("1000 digits"), "{sign}");
        assert_eq!(RoomNumber::parse("1729").unwrap().sign_text(24), "1729");
    }
}
