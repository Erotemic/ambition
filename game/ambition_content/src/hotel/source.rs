//! The hotel's room source: every corridor section, guest room and courtyard
//! section, resolved from its address and the authored templates.
//!
//! Addresses (canonical decimal, no leading zero):
//!
//! - `hotel/corridor/<c>`: corridor section `c` (from 0), rooms `6c+1..=6c+6`.
//! - `hotel/guest/<n>`: guest room `n` (from 1).
//! - `hotel/courtyard/<k>`: courtyard section `k` (from 0), behind Girdle's
//!   apartment.
//!
//! Each room is a template of `math.ldtk` instantiated at its address
//! ([`RoomSpec::instantiated_at`]), so the content is authored in the map,
//! and its exits are stated here from the address alone. No section is
//! enumerated: section `c` names its neighbours `c - 1` and `c + 1`.

use ambition_platformer2d::world::rooms::seed::RoomSeed;
use ambition_platformer2d::world::rooms::{ResolvedRoom, RoomExit, RoomSet, RoomSource, RoomSpec};

use super::number::{RoomNumber, SectionIndex, DOORS_PER_SECTION, MAX_ROOM_NUMBER_DIGITS};

/// The address domain the hotel owns.
pub const DOMAIN: &str = "hotel/";
const CORRIDOR: &str = "hotel/corridor/";
const GUEST: &str = "hotel/guest/";
const COURTYARD: &str = "hotel/courtyard/";

/// The authored rooms and zones the hotel is made of (`math.ldtk`, written by
/// `game/ambition_map_assets/ambition_content/generators/math_town/make_specs.py`).
pub mod authored {
    pub const LOBBY: &str = "math_hotel_lobby";
    /// The lobby's way east into the rooms.
    pub const LOBBY_TO_ROOMS: &str = "math_hotel_lobby_east";
    /// The lobby's lift door: where a service lift comes out.
    pub const LOBBY_LIFT: &str = "math_hotel_lobby_lift";
    /// The lift, a room off the lobby, and its door: every section's service
    /// lift comes back here, where the panel takes another number.
    pub const LIFT: &str = "math_hotel_lift";
    pub const LIFT_DOOR: &str = "math_hotel_lift_door";
    /// Section 0: the landing, with the hotel's named residents and the
    /// haunted wing's door.
    pub const LANDING: &str = "math_hotel_corridor";
    /// Every other section.
    pub const SECTION: &str = "math_hotel_corridor_section";
    /// Ordinary guest rooms, chosen by the room's seed.
    pub const GUEST_ROOMS: [&str; 2] = ["math_hotel_guest_room", "math_hotel_guest_room_twin"];
    /// A suite: the room of a perfect square.
    pub const SUITE: &str = "math_hotel_guest_suite";
    /// Girdle's apartment, with its kitchen and the door to the courtyard.
    pub const GIRDLE_APARTMENT: &str = "math_hotel_girdle_apartment";
    /// A section of the courtyard where the orange trees grow.
    pub const COURTYARD: &str = "math_hotel_courtyard";

    pub const CORRIDOR_WEST: &str = "corridor_west";
    pub const CORRIDOR_EAST: &str = "corridor_east";
    pub const SERVICE_LIFT: &str = "service_lift";
    /// `guest_door_0` .. `guest_door_5`, west to east.
    pub const GUEST_DOOR: &str = "guest_door_";
    /// A guest room's door back to its corridor.
    pub const ROOM_DOOR: &str = "guest_room_door";
    /// The apartment's door to the courtyard, and each courtyard section's
    /// door back to the apartment.
    pub const COURTYARD_DOOR: &str = "courtyard_door";
    pub const COURTYARD_WEST: &str = "courtyard_west";
    pub const COURTYARD_EAST: &str = "courtyard_east";

    /// The debug labels a generated room writes its numbers on.
    pub const DOOR_SIGN: &str = "guest_door_sign_";
    pub const SECTION_SIGN: &str = "corridor_sign";
    pub const ROOM_SIGN: &str = "guest_room_sign";
    /// An ordinary room's occupancy card, and the occupant's luggage.
    pub const STATE_SIGN: &str = "guest_room_state";
    pub const LUGGAGE: &str = "guest_luggage";
}

/// Girdle's room: the Gödel number of `□∃x G(x)`, the conclusion of the
/// ontological argument, under the symbol codes □ = 1, ∃ = 2, x = 3, G = 4,
/// ( = 5, ) = 6 and the prime-power encoding `2^c1 · 3^c2 · 5^c3 · …`.
///
/// As the story says: a result under its axioms does not identify the
/// Creator or the FSM, and it is no gate address. It is a room number.
pub const GIRDLE_FORMULA: [(u32, u32); 7] = [(2, 1), (3, 2), (5, 3), (7, 4), (11, 5), (13, 3), (17, 6)];

/// [`GIRDLE_FORMULA`]'s number, which a test recomputes.
pub const GIRDLE_ROOM: &str = "46138310684631787371750";

/// The most characters of a room number a door sign shows before it
/// abbreviates.
pub const DOOR_SIGN_CHARS: usize = 14;

/// The most characters of the number a room's own sign shows. A longer
/// number shows its first and last digits and its length; the express
/// lift's display shows every digit.
pub const ROOM_SIGN_CHARS: usize = 32;

/// A hotel address, parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotelAddress {
    Corridor(SectionIndex),
    Guest(RoomNumber),
    Courtyard(SectionIndex),
}

impl HotelAddress {
    /// Parse a canonical hotel address; `None` for any other spelling.
    pub fn parse(address: &str) -> Option<Self> {
        if let Some(section) = address.strip_prefix(CORRIDOR) {
            return SectionIndex::parse_canonical(section).map(Self::Corridor);
        }
        if let Some(number) = address.strip_prefix(GUEST) {
            return RoomNumber::parse_canonical(number).map(Self::Guest);
        }
        if let Some(section) = address.strip_prefix(COURTYARD) {
            return SectionIndex::parse_canonical(section).map(Self::Courtyard);
        }
        None
    }

    /// The canonical address.
    pub fn address(&self) -> String {
        match self {
            Self::Corridor(section) => format!("{CORRIDOR}{}", section.digits()),
            Self::Guest(room) => format!("{GUEST}{}", room.digits()),
            Self::Courtyard(section) => format!("{COURTYARD}{}", section.digits()),
        }
    }
}

/// The address of guest room `room`.
pub fn guest_address(room: &RoomNumber) -> String {
    HotelAddress::Guest(room.clone()).address()
}

/// The address of corridor section `section`.
pub fn corridor_address(section: &SectionIndex) -> String {
    HotelAddress::Corridor(section.clone()).address()
}

/// The id of the corridor zone at door `door` (0 to 5) of a section.
pub fn guest_door(door: u32) -> String {
    format!("{}{door}", authored::GUEST_DOOR)
}

fn exit(zone: impl Into<String>, to_room: impl Into<String>, to_zone: impl Into<String>) -> RoomExit {
    RoomExit { zone: zone.into(), to_room: to_room.into(), to_zone: to_zone.into() }
}

/// Hylbert's Hotel, seeded.
#[derive(Clone, Debug)]
pub struct HylbertHotel {
    seed: u64,
}

impl HylbertHotel {
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// Girdle's room number.
    pub fn girdle_room() -> RoomNumber {
        RoomNumber::parse_canonical(GIRDLE_ROOM).expect("the constant is canonical")
    }

    fn template(world: &RoomSet, id: &str) -> Result<ambition_platformer2d::world::rooms::LiveRoomDefinition, String> {
        world.definition_by_id(id).ok_or_else(|| format!("the hotel's template `{id}` is not authored"))
    }

    /// The template's own authored exits whose zones this room does not
    /// state: a landing's door to the haunted wing.
    fn authored_exits(template: &ambition_platformer2d::world::rooms::LiveRoomDefinition, stated: &[RoomExit]) -> Vec<RoomExit> {
        template.exits().iter().filter(|exit| stated.iter().all(|own| own.zone != exit.zone)).cloned().collect()
    }

    fn corridor(&self, section: &SectionIndex, world: &RoomSet) -> Result<ResolvedRoom, String> {
        use authored::*;
        let template = Self::template(world, if section.is_first() { LANDING } else { SECTION })?;
        let address = corridor_address(section);
        let mut spec = template.spec().instantiated_at(&address);
        let mut exits = vec![match section.west() {
            None => exit(CORRIDOR_WEST, LOBBY, LOBBY_TO_ROOMS),
            Some(west) => exit(CORRIDOR_WEST, corridor_address(&west), CORRIDOR_EAST),
        }];
        if let Some(east) = section.east() {
            exits.push(exit(CORRIDOR_EAST, corridor_address(&east), CORRIDOR_WEST));
        }
        // The landing is the lobby's neighbour; every other section has a
        // service lift back to the lift, where the panel takes another number.
        if !section.is_first() {
            exits.push(exit(SERVICE_LIFT, LIFT, LIFT_DOOR));
        }
        let rooms: Vec<RoomNumber> = (0..DOORS_PER_SECTION).filter_map(|door| section.room(door)).collect();
        for (door, room) in rooms.iter().enumerate() {
            exits.push(exit(guest_door(door as u32), guest_address(room), ROOM_DOOR));
            sign(&mut spec, &format!("{DOOR_SIGN}{door}"), room.sign_text(DOOR_SIGN_CHARS));
        }
        if let (Some(first), Some(last)) = (rooms.first(), rooms.last()) {
            let text = format!("Rooms {} to {}", first.sign_text(DOOR_SIGN_CHARS), last.sign_text(DOOR_SIGN_CHARS));
            sign(&mut spec, SECTION_SIGN, text.clone());
            spec.metadata.title = Some(format!("Hylbert's Hotel: {}", text.to_lowercase()));
        }
        exits.extend(Self::authored_exits(&template, &exits));
        Ok(ResolvedRoom { spec, exits })
    }

    /// Which template guest room `room` is made from. Girdle's number is his
    /// apartment; a perfect square is a suite; any other room is chosen by
    /// its seed.
    pub fn guest_template(&self, room: &RoomNumber) -> &'static str {
        use authored::*;
        if *room == Self::girdle_room() {
            return GIRDLE_APARTMENT;
        }
        if room.is_square() {
            return SUITE;
        }
        let mut rng = RoomSeed::derive(self.seed, "hotel.guest.template", &[room.digits().as_bytes()]).rng();
        GUEST_ROOMS[rng.below(GUEST_ROOMS.len() as u64) as usize]
    }

    /// Whether ordinary room `room` has a guest in it: two rooms in three,
    /// chosen by its seed.
    pub fn occupied(&self, room: &RoomNumber) -> bool {
        RoomSeed::derive(self.seed, "hotel.guest.occupancy", &[room.digits().as_bytes()]).rng().below(3) != 0
    }

    fn guest(&self, room: &RoomNumber, world: &RoomSet) -> Result<ResolvedRoom, String> {
        use authored::*;
        let template_id = self.guest_template(room);
        let template = Self::template(world, template_id)?;
        let address = guest_address(room);
        let mut spec = template.spec().instantiated_at(&address);
        sign(&mut spec, ROOM_SIGN, format!("Room {}{}", room.sign_text(ROOM_SIGN_CHARS), pattern_note(room)));
        if GUEST_ROOMS.contains(&template_id) {
            let occupied = self.occupied(room);
            sign(&mut spec, STATE_SIGN, if occupied { "Do not disturb" } else { "Vacant" }.to_string());
            if !occupied {
                spec.props.retain(|prop| prop.name != LUGGAGE);
            }
        }
        spec.metadata.title = Some(if template_id == GIRDLE_APARTMENT {
            "Hylbert's Hotel: Girdle's apartment".to_string()
        } else {
            format!("Hylbert's Hotel: room {}", room.sign_text(DOOR_SIGN_CHARS))
        });
        let mut exits = vec![exit(ROOM_DOOR, corridor_address(&room.section()), guest_door(room.door()))];
        if template_id == GIRDLE_APARTMENT {
            exits.push(exit(COURTYARD_DOOR, HotelAddress::Courtyard(SectionIndex::first()).address(), COURTYARD_DOOR));
        }
        exits.extend(Self::authored_exits(&template, &exits));
        Ok(ResolvedRoom { spec, exits })
    }

    fn courtyard(&self, section: &SectionIndex, world: &RoomSet) -> Result<ResolvedRoom, String> {
        use authored::*;
        let template = Self::template(world, COURTYARD)?;
        let address = HotelAddress::Courtyard(section.clone()).address();
        let mut spec = template.spec().instantiated_at(&address);
        spec.metadata.title = Some(format!(
            "Girdle's courtyard: row {}",
            super::number::abbreviate(&section.digits(), DOOR_SIGN_CHARS)
        ));
        // Every section has a gate back to the apartment, so no walk back
        // through the rows is needed.
        let apartment = guest_address(&Self::girdle_room());
        let mut exits = vec![exit(COURTYARD_DOOR, apartment.clone(), COURTYARD_DOOR)];
        if let Some(west) = section.west() {
            exits.push(exit(COURTYARD_WEST, HotelAddress::Courtyard(west).address(), COURTYARD_EAST));
        }
        if let Some(east) = section.east() {
            exits.push(exit(COURTYARD_EAST, HotelAddress::Courtyard(east).address(), COURTYARD_WEST));
        }
        exits.extend(Self::authored_exits(&template, &exits));
        Ok(ResolvedRoom { spec, exits })
    }
}

/// What the room's sign says about its number's pattern: a power of ten is
/// round, and a number that reads the same both ways is a palindrome. Each
/// test is linear in the digits.
fn pattern_note(room: &RoomNumber) -> &'static str {
    if room.is_power_of_ten() {
        " (a round number)"
    } else if room.digits().len() > 1 && room.is_palindrome() {
        " (a palindrome)"
    } else {
        ""
    }
}

/// Write `text` on the debug label `name` of `spec`, when the template has it.
fn sign(spec: &mut RoomSpec, name: &str, text: String) {
    if let Some(label) = spec.debug_labels.iter_mut().find(|label| label.name == name) {
        label.payload.text = text;
    }
}

impl RoomSource for HylbertHotel {
    fn domain(&self) -> &str {
        DOMAIN
    }

    fn identity(&self) -> String {
        format!(
            "hylbert_hotel v1; seed {}; doors {DOORS_PER_SECTION}; digits {MAX_ROOM_NUMBER_DIGITS}; girdle {GIRDLE_ROOM}; {}",
            self.seed,
            ambition_platformer2d::world::rooms::seed::SEED_CONTEXT,
        )
    }

    fn resolve(&self, address: &str, world: &RoomSet) -> Result<ResolvedRoom, String> {
        match HotelAddress::parse(address) {
            Some(HotelAddress::Corridor(section)) => self.corridor(&section, world),
            Some(HotelAddress::Guest(room)) => self.guest(&room, world),
            Some(HotelAddress::Courtyard(section)) => self.courtyard(&section, world),
            None => Err(format!("`{address}` is not a room of the hotel")),
        }
    }
}
