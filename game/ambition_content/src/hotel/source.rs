//! The hotel's room source: every floor's corridor, guest room and
//! courtyard row, resolved from its address and the authored templates.
//!
//! Addresses (canonical decimal, no leading zero):
//!
//! - `hotel/floor/<f>`: the corridor of floor `f` (from 0), rooms
//!   `6f+1..=6f+6`. Floor 0's corridor opens off the lobby; every other
//!   floor's corridor has the lift's landing at its west end. No corridor
//!   leads to another floor: the lift does.
//! - `hotel/guest/<n>`: guest room `n` (from 1).
//! - `hotel/courtyard/<k>`: courtyard row `k` (from 0), behind Girdle's
//!   apartment.
//!
//! Each room is a template of `math.ldtk` instantiated at its address
//! ([`RoomSpec::instantiated_at`]), so the content is authored in the map,
//! and its exits are stated here from the address alone. A template authors
//! no exit of its own (`check_world_graph_is_navigable.py`). No floor is
//! enumerated.

use ambition_platformer2d::world::rooms::seed::RoomSeed;
use ambition_platformer2d::world::rooms::{BackdropLayers, ResolvedRoom, RoomExit, RoomSet, RoomSource, RoomSpec};
use num_traits::ToPrimitive;

use super::number::{CourtyardRow, FloorIndex, RoomNumber, MAX_ROOM_NUMBER_DIGITS, ROOMS_PER_FLOOR};

/// The address domain the hotel owns.
pub const DOMAIN: &str = "hotel/";
const FLOOR: &str = "hotel/floor/";
const GUEST: &str = "hotel/guest/";
const COURTYARD: &str = "hotel/courtyard/";

/// The authored rooms and zones the hotel is made of (`math.ldtk`, written by
/// `game/ambition_map_assets/ambition_content/generators/math_town/make_specs.py`).
pub mod authored {
    pub const LOBBY: &str = "math_hotel_lobby";
    /// The lobby's way east into floor 0's corridor.
    pub const LOBBY_TO_ROOMS: &str = "math_hotel_lobby_east";
    /// The lobby's lift doors: floor 0's landing.
    pub const LOBBY_LIFT: &str = "math_hotel_lobby_lift";
    /// The lift's cabin, and its doors.
    pub const LIFT: &str = "math_hotel_lift";
    pub const LIFT_DOOR: &str = "math_hotel_lift_door";
    /// Floor 0's corridor, off the lobby.
    pub const GROUND_FLOOR: &str = "math_hotel_corridor";
    /// Every other floor's corridor.
    pub const FLOOR: &str = "math_hotel_floor";
    /// Ordinary guest rooms, chosen by the room's seed.
    pub const GUEST_ROOMS: [&str; 2] = ["math_hotel_guest_room", "math_hotel_guest_room_twin"];
    /// A suite: the room of a perfect square.
    pub const SUITE: &str = "math_hotel_guest_suite";
    /// Girdle's apartment, with its kitchen and the door to the courtyard.
    pub const GIRDLE_APARTMENT: &str = "math_hotel_girdle_apartment";
    /// A row of the courtyard where the orange trees grow.
    pub const COURTYARD: &str = "math_hotel_courtyard";
    /// The named guests' rooms on floor 0, by their numbers.
    pub const RESIDENTS: [(u64, &str); 3] =
        [(3, "math_hotel_room_barber"), (4, "math_hotel_room_furrier"), (6, "math_hotel_room_goras")];
    /// Each named guest's nameplate, on their door and in their room.
    pub const RESIDENT_NAMES: [(u64, &str); 3] = [(3, "Barber"), (4, "Furrier"), (6, "Goras")];
    /// Every template the hotel copies to its addresses.
    pub const TEMPLATES: [&str; 10] = [
        GROUND_FLOOR,
        FLOOR,
        GUEST_ROOMS[0],
        GUEST_ROOMS[1],
        SUITE,
        GIRDLE_APARTMENT,
        COURTYARD,
        RESIDENTS[0].1,
        RESIDENTS[1].1,
        RESIDENTS[2].1,
    ];

    /// A corridor's way west: down the stair to the floor below (floor 0's:
    /// to the lobby).
    pub const CORRIDOR_WEST: &str = "corridor_west";
    /// A corridor's way east, at the top of its stair: to the floor above.
    pub const CORRIDOR_EAST: &str = "corridor_east";
    /// The wall the last floor in budget has where its way east would be.
    pub const EAST_CAP: &str = "east_cap";
    /// A floor's lift doors, at the west end of its corridor.
    pub const LIFT_LANDING: &str = "lift_landing";
    /// `guest_door_0` .. `guest_door_5`, west to east.
    pub const GUEST_DOOR: &str = "guest_door_";
    /// A guest room's door back to its corridor.
    pub const ROOM_DOOR: &str = "guest_room_door";
    /// The apartment's door to the courtyard, and each courtyard row's
    /// door back to the apartment.
    pub const COURTYARD_DOOR: &str = "courtyard_door";
    pub const COURTYARD_SIGN: &str = "courtyard_sign";
    pub const COURTYARD_WEST: &str = "courtyard_west";
    pub const COURTYARD_EAST: &str = "courtyard_east";

    /// The debug labels a generated room writes its numbers on.
    pub const DOOR_SIGN: &str = "guest_door_sign_";
    pub const FLOOR_SIGN: &str = "corridor_sign";
    /// The words over each end of a corridor: up the stair, and down.
    pub const STAIR_UP_SIGN: &str = "stair_up_sign";
    pub const STAIR_DOWN_SIGN: &str = "stair_down_sign";
    pub const ROOM_SIGN: &str = "guest_room_sign";
    /// An ordinary room's occupancy card, and the group of the occupant's
    /// luggage.
    pub const STATE_SIGN: &str = "guest_room_state";
    pub const LUGGAGE: &str = "luggage";
    /// The start of the name of a prop that is one variant of a group:
    /// `pick.<group>.<variant>.<k>` (`make_specs.py` `pick`).
    pub const PICK: &str = "pick.";
    /// The start of the character id of each guest of the pool; a guest room
    /// authors the whole pool and keeps at most one.
    pub const GUEST_POOL: &str = "npc_hotel_guest_";
    /// A corridor's housekeeping: the cart, and the housekeeper by it.
    pub const HOUSEKEEPING_CART: &str = "housekeeping_cart";
    pub const HOUSEKEEPER: &str = "npc_hotel_housekeeper";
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
    Floor(FloorIndex),
    Guest(RoomNumber),
    Courtyard(CourtyardRow),
}

impl HotelAddress {
    /// Parse a canonical hotel address; `None` for any other spelling.
    pub fn parse(address: &str) -> Option<Self> {
        if let Some(floor) = address.strip_prefix(FLOOR) {
            return FloorIndex::parse_canonical(floor).map(Self::Floor);
        }
        if let Some(number) = address.strip_prefix(GUEST) {
            return RoomNumber::parse_canonical(number).map(Self::Guest);
        }
        if let Some(row) = address.strip_prefix(COURTYARD) {
            return CourtyardRow::parse_canonical(row).map(Self::Courtyard);
        }
        None
    }

    /// The canonical address.
    pub fn address(&self) -> String {
        match self {
            Self::Floor(floor) => format!("{FLOOR}{}", floor.digits()),
            Self::Guest(room) => format!("{GUEST}{}", room.digits()),
            Self::Courtyard(row) => format!("{COURTYARD}{}", row.digits()),
        }
    }
}

/// The character id of an NPC placement.
fn npc_of(record: &ambition_platformer2d::world::placements::PlacementRecord) -> Option<&str> {
    use ambition_platformer2d::entity_catalog::placements::PlacementSchema;
    use ambition_platformer2d::world::rooms::InteractionKindSpec;
    match &record.schema {
        PlacementSchema::Interactable(spec) => match &spec.kind {
            InteractionKindSpec::Npc { character_id, .. } => character_id.as_deref(),
            _ => None,
        },
        _ => None,
    }
}

/// The group and variant of a furniture prop named `pick.<group>.<variant>.<k>`.
fn pick_of(name: &str) -> Option<(&str, &str)> {
    let mut parts = name.strip_prefix(authored::PICK)?.split('.');
    Some((parts.next()?, parts.next()?))
}

/// The address of guest room `room`.
pub fn guest_address(room: &RoomNumber) -> String {
    HotelAddress::Guest(room.clone()).address()
}

/// The address of floor `floor`'s corridor.
pub fn floor_address(floor: &FloorIndex) -> String {
    HotelAddress::Floor(floor.clone()).address()
}

/// Where the lift's doors open at floor `floor`: `(room, zone)`. Floor 0's
/// landing is the lobby; every other floor's is the west end of its
/// corridor.
pub fn landing(floor: &FloorIndex) -> (String, String) {
    if floor.is_ground() {
        (authored::LOBBY.to_string(), authored::LOBBY_LIFT.to_string())
    } else {
        (floor_address(floor), authored::LIFT_LANDING.to_string())
    }
}

/// The id of the corridor zone at door `door` (0 to 5) of a floor.
pub fn guest_door(door: u32) -> String {
    format!("{}{door}", authored::GUEST_DOOR)
}

fn exit(zone: impl Into<String>, to_room: impl Into<String>, to_zone: impl Into<String>) -> RoomExit {
    RoomExit { zone: zone.into(), to_room: to_room.into(), to_zone: to_zone.into() }
}

fn corridor_layers(floor: &FloorIndex) -> BackdropLayers {
    const SKIES: [&str; 3] = ["hotel_town_dusk", "hotel_corridor_moonlight", "hotel_corridor_dawn"];
    const GALLERIES: [&str; 3] = [
        "hotel_corridor_gallery",
        "hotel_corridor_colonnade",
        "hotel_corridor_conservatory",
    ];
    const RAILS: [&str; 2] = ["hotel_corridor_balustrade", "hotel_corridor_verdigris"];
    const PAIRS: usize = SKIES.len() * GALLERIES.len();
    const COMBINATIONS: u32 = (PAIRS * RAILS.len()) as u32;

    let style = (floor.value() % COMBINATIONS).to_usize().expect("the style index fits");
    let sky = style % SKIES.len();
    let gallery = (style / SKIES.len() + sky) % GALLERIES.len();
    let rail = (style / PAIRS + gallery) % RAILS.len();
    BackdropLayers {
        sky: Some(SKIES[sky].into()),
        near_background: Some(GALLERIES[gallery].into()),
        foreground: Some(RAILS[rail].into()),
        ..BackdropLayers::default()
    }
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

    fn floor(&self, floor: &FloorIndex, world: &RoomSet) -> Result<ResolvedRoom, String> {
        use authored::*;
        let template = Self::template(world, if floor.is_ground() { GROUND_FLOOR } else { FLOOR })?;
        let address = floor_address(floor);
        let mut spec = template.spec().instantiated_at(&address);
        spec.metadata.visual_profile.backdrop_layers.merge(corridor_layers(floor));
        // The hotel is a helix, unrolled: a corridor's west end is the top
        // of the floor below's stair (floor 0's: the lobby), and its stair
        // climbs east to the floor above. Every floor but 0 has the lift's
        // landing; its doors go to the cabin, whose own doors open where the
        // cabin stops (`super::lift`).
        let mut exits = vec![match floor.below() {
            None => exit(CORRIDOR_WEST, LOBBY, LOBBY_TO_ROOMS),
            Some(below) => exit(CORRIDOR_WEST, floor_address(&below), CORRIDOR_EAST),
        }];
        if !floor.is_ground() {
            exits.push(exit(LIFT_LANDING, LIFT, LIFT_DOOR));
        }
        match floor.above() {
            Some(above) => exits.push(exit(CORRIDOR_EAST, floor_address(&above), CORRIDOR_WEST)),
            // The last floor in budget: its stair ends at a wall where the
            // way up was.
            None => {
                if let Some(zone) = spec.loading_zones.iter().find(|zone| zone.id == CORRIDOR_EAST) {
                    let (min, size) = (zone.aabb.min, zone.aabb.max - zone.aabb.min);
                    spec.world.blocks.push(ambition_platformer2d::engine_core::Block::solid(EAST_CAP, min, size));
                }
                spec.loading_zones.retain(|zone| zone.id != CORRIDOR_EAST);
            }
        }
        let rooms = floor.rooms();
        for (door, room) in rooms.iter().enumerate() {
            exits.push(exit(guest_door(door as u32), guest_address(room), ROOM_DOOR));
            sign(&mut spec, &format!("{DOOR_SIGN}{door}"), door_sign(room));
        }
        if !self.housekept(floor) {
            spec.props.retain(|prop| prop.name != HOUSEKEEPING_CART);
            spec.placements.retain(|record| npc_of(record) != Some(HOUSEKEEPER));
        }
        // The last floor in budget has fewer rooms: the doors past its last
        // number are not there (no zone, so no drawn door, and no sign).
        for door in rooms.len() as u32..ROOMS_PER_FLOOR {
            spec.loading_zones.retain(|zone| zone.id != guest_door(door));
            spec.debug_labels.retain(|label| label.name != format!("{DOOR_SIGN}{door}"));
        }
        let (first, last) = (rooms.first().expect("a floor has a room"), rooms.last().expect("a floor has a room"));
        let text = format!(
            "Floor {} · rooms {} to {}",
            floor.sign_text(DOOR_SIGN_CHARS),
            first.sign_text(DOOR_SIGN_CHARS),
            last.sign_text(DOOR_SIGN_CHARS)
        );
        sign(&mut spec, FLOOR_SIGN, text.clone());
        // Each end of the corridor says where it leads.
        let up = floor.above().map(|above| format!("Floor {} \u{25B2}", above.sign_text(DOOR_SIGN_CHARS))).unwrap_or_default();
        sign(&mut spec, STAIR_UP_SIGN, up);
        let down = match floor.below() {
            Some(below) => format!("\u{25BC} Floor {}", below.sign_text(DOOR_SIGN_CHARS)),
            None => "\u{25BC} Lobby".to_string(),
        };
        sign(&mut spec, STAIR_DOWN_SIGN, down);
        spec.metadata.title = Some(format!("Hylbert's Hotel: {}", text.to_lowercase()));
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
        if let Some((_, template)) = RESIDENTS.iter().find(|(number, _)| room.value() == &num_bigint::BigUint::from(*number)) {
            return template;
        }
        if room.is_square() {
            return SUITE;
        }
        let mut rng = RoomSeed::derive(self.seed, "hotel.guest.template", &[room.digits().as_bytes()]).rng();
        GUEST_ROOMS[rng.below(GUEST_ROOMS.len() as u64) as usize]
    }

    /// Whether the housekeeper is at work on `floor` (her cart by the last
    /// doors): one floor in three, chosen by its seed.
    pub fn housekept(&self, floor: &FloorIndex) -> bool {
        RoomSeed::derive(self.seed, "hotel.floor.housekeeping", &[floor.digits().as_bytes()]).rng().below(3) == 0
    }

    /// The guest of the pool who stays in ordinary room `room`, when it is
    /// occupied: one of `pool` (the template's pool, in order), chosen by
    /// its seed.
    pub fn guest_of<'a>(&self, room: &RoomNumber, pool: &[&'a str]) -> Option<&'a str> {
        let mut rng = RoomSeed::derive(self.seed, "hotel.guest.who", &[room.digits().as_bytes()]).rng();
        (!pool.is_empty()).then(|| pool[rng.below(pool.len() as u64) as usize])
    }

    /// Whether ordinary room `room` has a guest in it: two rooms in three,
    /// chosen by its seed.
    pub fn occupied(&self, room: &RoomNumber) -> bool {
        RoomSeed::derive(self.seed, "hotel.guest.occupancy", &[room.digits().as_bytes()]).rng().below(3) != 0
    }

    /// Keep one variant of each furniture group of `spec` (props named
    /// `pick.<group>.<variant>.<k>`), chosen by the seed of `room` and the
    /// group: every prop of that variant stays, the other variants' props
    /// go. A vacant room (`occupied` false) keeps no luggage.
    fn furnish(&self, spec: &mut RoomSpec, room: &RoomNumber, occupied: bool) {
        use authored::*;
        use std::collections::{BTreeMap, BTreeSet};
        let mut groups: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for prop in &spec.props {
            if let Some((group, variant)) = pick_of(&prop.name) {
                groups.entry(group).or_default().insert(variant);
            }
        }
        let chosen: BTreeMap<String, String> = groups
            .into_iter()
            .map(|(group, variants)| {
                let variants: Vec<&str> = variants.into_iter().collect();
                let mut rng = RoomSeed::derive(self.seed, "hotel.guest.furnish", &[room.digits().as_bytes(), group.as_bytes()]).rng();
                (group.to_string(), variants[rng.below(variants.len() as u64) as usize].to_string())
            })
            .collect();
        spec.props.retain(|prop| match pick_of(&prop.name) {
            None => true,
            Some((LUGGAGE, _)) if !occupied => false,
            Some((group, variant)) => chosen.get(group).is_some_and(|keep| keep == variant),
        });
        // The guest: one of the pool in an occupied room, none in a vacant one.
        let pool: Vec<String> = spec
            .placements
            .iter()
            .filter_map(npc_of)
            .filter(|id| id.starts_with(GUEST_POOL))
            .map(str::to_string)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let pool: Vec<&str> = pool.iter().map(String::as_str).collect();
        let guest = occupied.then(|| self.guest_of(room, &pool)).flatten().map(str::to_string);
        spec.placements.retain(|record| match npc_of(record) {
            Some(id) if id.starts_with(GUEST_POOL) => guest.as_deref() == Some(id),
            _ => true,
        });
    }

    fn guest(&self, room: &RoomNumber, world: &RoomSet) -> Result<ResolvedRoom, String> {
        use authored::*;
        let template_id = self.guest_template(room);
        let template = Self::template(world, template_id)?;
        let address = guest_address(room);
        let mut spec = template.spec().instantiated_at(&address);
        let named = resident_name(room).map(|name| format!(" · {name}")).unwrap_or_default();
        sign(&mut spec, ROOM_SIGN, format!("Room {}{named}{}", room.sign_text(ROOM_SIGN_CHARS), pattern_note(room)));
        let occupied = GUEST_ROOMS.contains(&template_id) && self.occupied(room);
        if GUEST_ROOMS.contains(&template_id) {
            sign(&mut spec, STATE_SIGN, if occupied { "Do not disturb" } else { "Vacant" }.to_string());
        }
        self.furnish(&mut spec, room, occupied);
        spec.metadata.title = Some(if template_id == GIRDLE_APARTMENT {
            "Hylbert's Hotel: Girdle's apartment".to_string()
        } else {
            format!("Hylbert's Hotel: room {}", room.sign_text(DOOR_SIGN_CHARS))
        });
        let mut exits = vec![exit(ROOM_DOOR, floor_address(&room.floor()), guest_door(room.door()))];
        if template_id == GIRDLE_APARTMENT {
            exits.push(exit(COURTYARD_DOOR, HotelAddress::Courtyard(CourtyardRow::first()).address(), COURTYARD_DOOR));
        }
        Ok(ResolvedRoom { spec, exits })
    }

    fn courtyard(&self, row: &CourtyardRow, world: &RoomSet) -> Result<ResolvedRoom, String> {
        use authored::*;
        let template = Self::template(world, COURTYARD)?;
        let address = HotelAddress::Courtyard(row.clone()).address();
        let mut spec = template.spec().instantiated_at(&address);
        spec.metadata.title = Some(format!(
            "Girdle's courtyard: row {}",
            super::number::abbreviate(&row.digits(), DOOR_SIGN_CHARS)
        ));
        // Only row 0 has the gate to the apartment: the apartment's door
        // comes back to row 0, so a gate in any other row would be a way out
        // with no return (the engine marks it so). A body walks the rows
        // back west, as it walked them east.
        let mut exits = Vec::new();
        if row.west().is_none() {
            exits.push(exit(COURTYARD_DOOR, guest_address(&Self::girdle_room()), COURTYARD_DOOR));
        } else {
            spec.loading_zones.retain(|zone| zone.id != COURTYARD_DOOR);
            spec.debug_labels.retain(|label| label.name != COURTYARD_SIGN);
        }
        if let Some(west) = row.west() {
            exits.push(exit(COURTYARD_WEST, HotelAddress::Courtyard(west).address(), COURTYARD_EAST));
        } else {
            // Row 0's west is the garden wall: no way there.
            spec.loading_zones.retain(|zone| zone.id != COURTYARD_WEST);
        }
        if let Some(east) = row.east() {
            exits.push(exit(COURTYARD_EAST, HotelAddress::Courtyard(east).address(), COURTYARD_WEST));
        } else {
            spec.loading_zones.retain(|zone| zone.id != COURTYARD_EAST);
        }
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

/// The named guest whose room `room` is, if one is.
pub fn resident_name(room: &RoomNumber) -> Option<&'static str> {
    authored::RESIDENT_NAMES
        .iter()
        .find(|(number, _)| room.value() == &num_bigint::BigUint::from(*number))
        .map(|(_, name)| *name)
}

/// The sign over a guest room's door: its number, and a named guest's name.
pub fn door_sign(room: &RoomNumber) -> String {
    match resident_name(room) {
        Some(name) => format!("{} · {name}", room.sign_text(DOOR_SIGN_CHARS)),
        None => room.sign_text(DOOR_SIGN_CHARS),
    }
}

/// Write `text` on the debug label `name` of `spec`, when the template has it.
fn sign(spec: &mut RoomSpec, name: &str, text: String) {
    if let Some(label) = spec.debug_labels.iter_mut().find(|label| label.name == name) {
        label.payload.text = text;
    }
}

/// The digest of the hotel's generator code: this file and the numbers.
/// List every file `resolve` reads, and no other.
pub const IMPLEMENTATION: u64 = ambition_platformer2d::world::rooms::implementation_digest(&[
    include_bytes!("source.rs"),
    include_bytes!("number.rs"),
]);

impl RoomSource for HylbertHotel {
    fn domain(&self) -> &str {
        DOMAIN
    }

    /// The algorithm's version (a deliberate compatibility decision), its
    /// configuration and seed, the digest of the code `resolve` runs (this
    /// file, the numbers, and the engine's seeding and instantiation) and the
    /// seed context. The templates are catalog rooms, hashed by the world.
    fn identity(&self) -> String {
        format!(
            "hylbert_hotel v2; seed {}; rooms per floor {ROOMS_PER_FLOOR}; digits {MAX_ROOM_NUMBER_DIGITS}; girdle {GIRDLE_ROOM}; implementation {IMPLEMENTATION:016x}; engine {:016x}; {}",
            self.seed,
            ambition_platformer2d::world::rooms::ENGINE_GENERATION_DIGEST,
            ambition_platformer2d::world::rooms::seed::SEED_CONTEXT,
        )
    }

    fn resolve(&self, address: &str, world: &RoomSet) -> Result<ResolvedRoom, String> {
        match HotelAddress::parse(address) {
            Some(HotelAddress::Floor(floor)) => self.floor(&floor, world),
            Some(HotelAddress::Guest(room)) => self.guest(&room, world),
            Some(HotelAddress::Courtyard(row)) => self.courtyard(&row, world),
            None => Err(format!("`{address}` is not a room of the hotel")),
        }
    }
}
