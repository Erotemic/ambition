//! Hylbert's Hotel: an effectively infinite hotel of numbered rooms, resolved
//! by address through the engine's room sources (`docs/planning/game/hylberts-hotel.md`).

pub mod express;
pub mod number;
pub mod shifting_wing;
pub mod source;

use ambition_platformer2d::world::rooms::{RoomSet, RoomSources};

/// The hotel's world seed: the content of its ordinary rooms is a function
/// of this and the room number. The hotel is one place for every player.
pub const HOTEL_SEED: u64 = 1729;

/// The seeds of the shifting wing that Hylbert offers (`math.yarn`).
pub const SHIFTING_WING_SEEDS: [u64; 2] = [1, 2];

/// Ambition's room sources: the hotel, and its shifting wing.
pub fn room_sources() -> RoomSources {
    RoomSources::new(vec![
        std::sync::Arc::new(source::HylbertHotel::new(HOTEL_SEED)),
        std::sync::Arc::new(shifting_wing::ShiftingWing),
    ])
}

/// Authoring diagnostics for the hotel's templates: a representative room of
/// each kind resolves, and each of its exits leads to a zone that exists in
/// the room it names. Cheap and local: no section is enumerated.
pub fn validate(world: &RoomSet) -> Vec<String> {
    // A world without the hotel (another game's project) has nothing of it
    // to validate: its sources refuse their addresses there, and no room
    // of that world leads to them.
    if world.definition_by_id(source::authored::LOBBY).is_none() {
        return Vec::new();
    }
    use number::{RoomNumber, SectionIndex};
    use source::{corridor_address, guest_address, HotelAddress, HylbertHotel};
    let square = RoomNumber::from_u64(49).expect("not zero");
    let mut addresses = vec![
        corridor_address(&SectionIndex::first()),
        corridor_address(&SectionIndex::first().east().expect("in budget")),
        guest_address(&RoomNumber::from_u64(1).expect("not zero")),
        guest_address(&square),
        guest_address(&HylbertHotel::girdle_room()),
        HotelAddress::Courtyard(SectionIndex::first()).address(),
        HotelAddress::Courtyard(SectionIndex::first().east().expect("in budget")).address(),
    ];
    // Each ordinary template, as the seed chooses one.
    let hotel = HylbertHotel::new(HOTEL_SEED);
    for template in source::authored::GUEST_ROOMS {
        if let Some(room) = (2..10_000).filter_map(RoomNumber::from_u64).find(|room| hotel.guest_template(room) == template) {
            addresses.push(guest_address(&room));
        }
    }
    // Every room of the wings Hylbert offers, in a stay.
    for seed in SHIFTING_WING_SEEDS {
        let rooms = shifting_wing::WingLayout::of_seed(seed).rooms.len();
        addresses.extend((0..rooms).map(|room| shifting_wing::WingAddress { seed, stay: 0, room }.address()));
    }
    let mut problems = Vec::new();
    for address in addresses {
        let room = match world.resolve(&address) {
            Ok(room) => room,
            Err(why) => {
                problems.push(format!("Hylbert's Hotel: {why}"));
                continue;
            }
        };
        for exit in room.exits() {
            if !room.spec().loading_zones.iter().any(|zone| zone.id == exit.zone) {
                problems.push(format!("Hylbert's Hotel: `{address}` has no zone `{}` for its exit to `{}`", exit.zone, exit.to_room));
            }
            match world.resolve(&exit.to_room) {
                Ok(target) if target.spec().loading_zones.iter().any(|zone| zone.id == exit.to_zone) => {}
                Ok(_) => problems.push(format!(
                    "Hylbert's Hotel: `{address}`'s `{}` leads to `{}:{}`, which has no such zone",
                    exit.zone, exit.to_room, exit.to_zone
                )),
                Err(why) => problems.push(format!("Hylbert's Hotel: `{address}`'s `{}`: {why}", exit.zone)),
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::number::RoomNumber;
    use super::source::{GIRDLE_FORMULA, GIRDLE_ROOM};
    use num_bigint::BigUint;

    /// Girdle's room is the Gödel number its source expression states.
    #[test]
    fn girdles_room_is_the_goedel_number_of_its_formula() {
        let number = GIRDLE_FORMULA
            .iter()
            .fold(BigUint::from(1u32), |product, &(prime, code)| product * BigUint::from(prime).pow(code));
        assert_eq!(number.to_str_radix(10), GIRDLE_ROOM);
        assert!(RoomNumber::parse_canonical(GIRDLE_ROOM).is_some(), "a room the lift takes");
    }

    /// The validator's data names the domains and templates the hotel uses.
    #[test]
    fn the_room_sources_data_names_the_hotels_domain_and_templates() {
        use super::source::authored::*;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/data/room_sources.ron"))
            .expect("the content pack declares its room sources");
        assert!(text.contains(&format!("\"{}\"", super::source::DOMAIN)));
        assert!(text.contains(&format!("\"{}\"", super::shifting_wing::DOMAIN)));
        let templates = [LANDING, SECTION, SUITE, GIRDLE_APARTMENT, COURTYARD].into_iter().chain(GUEST_ROOMS);
        for template in templates.chain(super::shifting_wing::authored::TEMPLATES) {
            assert!(text.contains(&format!("\"{template}\"")), "`{template}` is not declared a template");
        }
    }
}
