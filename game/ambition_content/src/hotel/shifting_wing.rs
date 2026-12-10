//! The shifting wing: a small seeded dungeon behind Hylbert's desk, made by
//! the same room resolver and construction as the hotel's numbered rooms.
//!
//! Housekeeping rearranges the wing for each stay. A stay's seed chooses the
//! wing's layout: how many halls there are, which rooms they are, which side
//! rooms hang off their doors, a passage that makes a loop, and which of each
//! room's authored guests and chests are in it. The layout is a few rooms,
//! all computed from the seed for each address: no room is enumerated
//! beyond the stay's own, and nothing is cached.
//!
//! Addresses (canonical decimal):
//! `shifting_wing/<seed>/<stay>/<room>`. The stay number keeps each stay's
//! durable state (opened chests, picked-up health) apart from every other
//! stay's, also of the same seed, and from the campaign's rooms: each room's
//! placements are instantiated at its address. Hylbert starts a stay
//! (`<<shifting_wing SEED>>`): the next stay number of that seed that the
//! save has not used, recorded as a save flag.
//!
//! Each room is a template of `math.ldtk`
//! (`generators/math_town/shifting_wing.py`). The templates' zones name no
//! target; this source states them.

use ambition_platformer2d::world::rooms::seed::{RoomSeed, SeededRng};
use ambition_platformer2d::world::rooms::{ResolvedRoom, RoomExit, RoomSet, RoomSource, RoomSpec};

/// The address domain of the shifting wing.
pub const DOMAIN: &str = "shifting_wing/";

/// The most stays of one seed that the save records.
pub const MAX_STAYS: u64 = 10_000;

/// The authored templates and zones (`math.ldtk`).
pub mod authored {
    pub const ENTRY: &str = "math_shifting_entry";
    pub const HALL: &str = "math_shifting_hall";
    pub const GAP: &str = "math_shifting_gap";
    pub const CLOSET: &str = "math_shifting_closet";
    pub const CHECKOUT: &str = "math_shifting_checkout";
    pub const TEMPLATES: [&str; 5] = [ENTRY, HALL, GAP, CLOSET, CHECKOUT];

    pub const WEST: &str = "shifting_west";
    pub const EAST: &str = "shifting_east";
    pub const DOOR_A: &str = "shifting_door_a";
    pub const DOOR_B: &str = "shifting_door_b";
    /// The door back to the lobby, in the entry and at checkout.
    pub const EXIT: &str = "shifting_exit";
}

use authored::*;

/// One room of a stay's layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WingRoom {
    pub template: &'static str,
    /// `(zone, room index, zone there)`: where each used zone leads in the
    /// wing. The exit door leads to the lobby (not listed here).
    pub links: Vec<(&'static str, usize, &'static str)>,
}

/// A stay's layout: the rooms of the wing, in index order. Room 0 is the
/// entry; the main line runs east from it to checkout, and side rooms
/// follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WingLayout {
    pub rooms: Vec<WingRoom>,
}

fn doors_of(template: &str) -> &'static [&'static str] {
    match template {
        ENTRY | GAP | CLOSET => &[DOOR_A],
        HALL => &[DOOR_A, DOOR_B],
        _ => &[],
    }
}

fn shuffle<T>(items: &mut [T], rng: &mut SeededRng) {
    for i in (1..items.len()).rev() {
        let j = rng.below(i as u64 + 1) as usize;
        items.swap(i, j);
    }
}

impl WingLayout {
    /// The layout of seed `seed`: three to five rooms on the main line, one
    /// or two side rooms, and a passage between two rooms of the main line
    /// that are not neighbours when their doors allow it.
    pub fn of_seed(seed: u64) -> Self {
        let mut rng = RoomSeed::derive(seed, "shifting_wing.layout", &[]).rng();
        let middle = 1 + rng.below(3) as usize;
        let mut rooms = vec![WingRoom { template: ENTRY, links: Vec::new() }];
        for _ in 0..middle {
            let template = if rng.below(2) == 0 { HALL } else { GAP };
            rooms.push(WingRoom { template, links: Vec::new() });
        }
        rooms.push(WingRoom { template: CHECKOUT, links: Vec::new() });
        let main = rooms.len();
        for west in 0..main - 1 {
            rooms[west].links.push((EAST, west + 1, WEST));
            rooms[west + 1].links.push((WEST, west, EAST));
        }
        let mut free: Vec<(usize, &'static str)> = (0..main)
            .flat_map(|room| doors_of(rooms[room].template).iter().map(move |door| (room, *door)))
            .collect();
        shuffle(&mut free, &mut rng);
        // A passage between two rooms of the main line that are not
        // neighbours: the wing has a loop.
        let pair = (0..free.len()).find_map(|i| {
            (i + 1..free.len()).find(|&j| free[i].0.abs_diff(free[j].0) >= 2).map(|j| (i, j))
        });
        if let Some((i, j)) = pair {
            let ((a, door_a), (b, door_b)) = (free[i], free[j]);
            rooms[a].links.push((door_a, b, door_b));
            rooms[b].links.push((door_b, a, door_a));
            free.remove(j);
            free.remove(i);
        }
        let closets = 1 + rng.below(2) as usize;
        for (room, door) in free.into_iter().take(closets) {
            let closet = rooms.len();
            rooms.push(WingRoom { template: CLOSET, links: vec![(DOOR_A, room, door)] });
            rooms[room].links.push((door, closet, DOOR_A));
        }
        Self { rooms }
    }
}

/// A room of the wing, by its address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WingAddress {
    pub seed: u64,
    pub stay: u64,
    pub room: usize,
}

fn canonical_u64(text: &str) -> Option<u64> {
    let canonical = text == "0" || (!text.starts_with('0') && !text.is_empty());
    (canonical && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok()).flatten()
}

impl WingAddress {
    pub fn parse(address: &str) -> Option<Self> {
        let mut parts = address.strip_prefix(DOMAIN)?.split('/');
        let seed = canonical_u64(parts.next()?)?;
        let stay = canonical_u64(parts.next()?)?;
        let room = usize::try_from(canonical_u64(parts.next()?)?).ok()?;
        parts.next().is_none().then_some(Self { seed, stay, room })
    }

    pub fn address(&self) -> String {
        format!("{DOMAIN}{}/{}/{}", self.seed, self.stay, self.room)
    }

    /// The entry of stay `stay` of seed `seed`.
    pub fn entry(seed: u64, stay: u64) -> Self {
        Self { seed, stay, room: 0 }
    }
}

/// The save flag that records that stay `stay` of seed `seed` was begun.
pub fn stay_flag(seed: u64, stay: u64) -> String {
    format!("shifting_wing.{seed}.stay.{stay}")
}

/// The next stay of seed `seed` that `begun` does not name. `None` past
/// [`MAX_STAYS`].
pub fn next_stay(seed: u64, begun: impl Fn(&str) -> bool) -> Option<u64> {
    (0..MAX_STAYS).find(|stay| !begun(&stay_flag(seed, *stay)))
}

/// The shifting wing's room source.
#[derive(Clone, Debug, Default)]
pub struct ShiftingWing;

fn exit(zone: &str, to_room: String, to_zone: &str) -> RoomExit {
    RoomExit { zone: zone.to_string(), to_room, to_zone: to_zone.to_string() }
}

/// Take the zone `zone` and its door art out of `spec`.
fn remove_door(spec: &mut RoomSpec, zone: &str) {
    spec.loading_zones.retain(|candidate| candidate.id != zone);
    let art = format!("{zone}_art");
    spec.props.retain(|prop| prop.name != art);
}

/// Keep a seeded part of the room's authored population: at least one of
/// its guests, and its chest one time in two (always in a side room or at
/// checkout, the rooms a player goes out of the way for).
fn populate(spec: &mut RoomSpec, template: &str, rng: &mut SeededRng) {
    let guests = spec.enemy_spawns.len();
    if guests > 0 {
        let mut order: Vec<usize> = (0..guests).collect();
        shuffle(&mut order, rng);
        let keep = 1 + rng.below(guests as u64) as usize;
        let kept: std::collections::BTreeSet<usize> = order.into_iter().take(keep).collect();
        let mut index = 0;
        spec.enemy_spawns.retain(|_| {
            let keep = kept.contains(&index);
            index += 1;
            keep
        });
    }
    let chest = matches!(template, CLOSET | CHECKOUT) || rng.below(2) == 0;
    if !chest {
        spec.placements
            .retain(|record| record.kind() != ambition_entity_catalog::placements::PlacementKind::Chest);
    }
}

impl ShiftingWing {
    fn room(&self, at: WingAddress, world: &RoomSet) -> Result<ResolvedRoom, String> {
        let layout = WingLayout::of_seed(at.seed);
        let room = layout
            .rooms
            .get(at.room)
            .ok_or_else(|| format!("the shifting wing of seed {} has no room {}", at.seed, at.room))?;
        let template = world
            .definition_by_id(room.template)
            .ok_or_else(|| format!("the shifting wing's template `{}` is not authored", room.template))?;
        let address = at.address();
        let mut spec = template.spec().instantiated_at(&address);
        let mut exits: Vec<RoomExit> = room
            .links
            .iter()
            .map(|(zone, to, to_zone)| exit(zone, WingAddress { room: *to, ..at }.address(), to_zone))
            .collect();
        if matches!(room.template, ENTRY | CHECKOUT) {
            exits.push(exit(EXIT, super::source::authored::LOBBY.to_string(), super::source::authored::LOBBY_LIFT));
        }
        for door in doors_of(room.template) {
            if !room.links.iter().any(|(zone, _, _)| zone == door) {
                remove_door(&mut spec, door);
            }
        }
        let mut rng = RoomSeed::derive(at.seed, "shifting_wing.population", &[&(at.room as u64).to_le_bytes()]).rng();
        populate(&mut spec, room.template, &mut rng);
        spec.metadata.title = Some(format!("The shifting wing (arrangement {}): room {}", at.seed, at.room + 1));
        Ok(ResolvedRoom { spec, exits })
    }
}

impl RoomSource for ShiftingWing {
    fn domain(&self) -> &str {
        DOMAIN
    }

    fn identity(&self) -> String {
        format!("shifting_wing v1; {}", ambition_platformer2d::world::rooms::seed::SEED_CONTEXT)
    }

    fn resolve(&self, address: &str, world: &RoomSet) -> Result<ResolvedRoom, String> {
        let at = WingAddress::parse(address).ok_or_else(|| format!("`{address}` is not a room of the shifting wing"))?;
        self.room(at, world)
    }
}

/// The stays asked for and not yet begun, each with its travel ticket. The
/// stay's flag is written only when the crossing commits, so a refused or
/// withdrawn crossing consumes no stay. A stay asked for is reserved while
/// its request is outstanding: a second request takes the next stay, so two
/// requests never begin the same stay.
#[cfg(feature = "ui")]
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct PendingWingStays {
    pub asked: Vec<AskedStay>,
    /// How many tickets the wing has given: each request has a fresh one.
    pub given: u64,
}

#[cfg(feature = "ui")]
impl PendingWingStays {
    /// Reserve the next stay of `seed` that the save has not begun
    /// (`begun`) and no outstanding request holds, with a fresh ticket.
    /// `None` past [`MAX_STAYS`].
    pub fn reserve(
        &mut self,
        seed: u64,
        begun: impl Fn(&str) -> bool,
    ) -> Option<(ambition_platformer2d::session::rooms::TravelTicket, u64)> {
        let asked = |flag: &str| self.asked.iter().any(|asked| asked.seed == seed && stay_flag(seed, asked.stay) == flag);
        let stay = next_stay(seed, |flag| begun(flag) || asked(flag))?;
        self.given += 1;
        let ticket = wing_ticket(self.given);
        self.asked.push(AskedStay { ticket, seed, stay, unanswered: 0 });
        Some((ticket, stay))
    }
}

/// One stay asked for.
#[cfg(feature = "ui")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedStay {
    pub ticket: ambition_platformer2d::session::rooms::TravelTicket,
    pub seed: u64,
    pub stay: u64,
    /// Frames read with no receipt for the ticket.
    pub unanswered: u32,
}

/// Frames a stay waits for its receipt before it is dropped (a session reset
/// forgets the receipts). Longer than a request waits for the lifecycle slot
/// and a receipt is kept.
#[cfg(feature = "ui")]
pub const STAY_RECEIPT_FRAMES: u32 = 1200;

/// The `n`th ticket of the wing: a namespaced number, so the wing's tickets
/// are its own and no two requests share one.
pub fn wing_ticket(n: u64) -> ambition_platformer2d::session::rooms::TravelTicket {
    const WING: u64 = 0x5357_0000_0000_0000;
    ambition_platformer2d::session::rooms::TravelTicket(WING | (n & 0x0000_FFFF_FFFF_FFFF))
}

/// `<<shifting_wing SEED>>`: Hylbert sends the talking seat's body to the
/// entry of the next stay of that seed. The save records the stay when the
/// crossing commits ([`record_begun_wing_stays`]).
#[cfg(feature = "ui")]
#[allow(clippy::too_many_arguments)]
pub fn cmd_shifting_wing(
    In(seed): In<f32>,
    conversation: ambition_conversation::RunnerConversation,
    save: Option<Res<ambition_platformer2d::persistence::save::AmbitionGameSave>>,
    drivers: Query<(Entity, &ambition_platformer2d::characters::control::DrivingParticipant)>,
    bodies: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    mut pending: ResMut<PendingWingStays>,
    mut requests: ambition_platformer2d_shared_tangle::host_intents::HostIntentWriter<
        ambition_platformer2d::session::rooms::RoomTravelRequested,
    >,
) {
    if !(seed.is_finite() && seed >= 0.0) {
        warn!(target: "ambition_conversation::dialog::yarn", "shifting_wing: ignored seed {seed}");
        return;
    }
    let seed = seed as u64;
    let slot = match conversation.input_owner() {
        Some(ambition_input::InputOwner::Participant(id)) => id.slot(),
        _ => ambition_platformer2d::characters::control::PlayerSlot::PRIMARY.0,
    };
    let mut drivers = drivers.iter().filter(|(_, driver)| driver.0 .0 == slot);
    let Some(body) = drivers.next().and_then(|(entity, _)| bodies.id_of(entity)) else {
        return;
    };
    let begun = |flag: &str| save.as_ref().is_some_and(|save| save.data().flag(flag));
    let Some((ticket, stay)) = pending.reserve(seed, begun) else {
        warn!(target: "ambition_conversation::dialog::yarn", "shifting_wing: every stay of seed {seed} is used");
        return;
    };
    requests.write(ambition_platformer2d::session::rooms::RoomTravelRequested {
        body,
        destination: WingAddress::entry(seed, stay).address(),
        arrive_through: Some(EXIT.to_string()),
        ticket: Some(ticket),
    });
}

/// Record each stay whose crossing committed; forget each one whose
/// crossing was refused or withdrawn (its stay is not used).
#[cfg(feature = "ui")]
pub fn record_begun_wing_stays(
    outcomes: Option<Res<ambition_platformer2d::session::rooms::TravelOutcomes>>,
    mut pending: ResMut<PendingWingStays>,
    mut flags: ambition_conversation::NarrativeInputWriter<ambition_combat::SetFlagsRequested>,
) {
    use ambition_platformer2d::session::rooms::TravelOutcome;
    let Some(outcomes) = outcomes else { return };
    pending.asked.retain_mut(|asked| match outcomes.of(asked.ticket) {
        None if outcomes.turned_away(asked.ticket) => {
            warn!(target: "ambition_content::hotel", "shifting_wing: stay {} of seed {} not begun: the travel book is full", asked.stay, asked.seed);
            false
        }
        Some(TravelOutcome::Committed { .. }) => {
            flags.write(ambition_combat::SetFlagsRequested {
                changes: vec![(stay_flag(asked.seed, asked.stay), true)],
                reply: None,
                written: None,
            });
            false
        }
        Some(outcome) if outcome.settled() => {
            info!(target: "ambition_content::hotel", "shifting_wing: stay {} of seed {} not begun: {outcome:?}", asked.stay, asked.seed);
            false
        }
        Some(_) => {
            asked.unanswered = 0;
            true
        }
        None => {
            asked.unanswered += 1;
            if asked.unanswered > STAY_RECEIPT_FRAMES {
                warn!(target: "ambition_content::hotel", "shifting_wing: stay {} of seed {} has no receipt; it is not begun", asked.stay, asked.seed);
                return false;
            }
            true
        }
    });
}

#[cfg(feature = "ui")]
use bevy::prelude::*;

/// Install `<<shifting_wing SEED>>` on the dialogue runner.
#[cfg(feature = "ui")]
pub fn install_shifting_wing_yarn_binding(
    commands: &mut Commands,
    runner: &mut bevy_yarnspinner::prelude::DialogueRunner,
    _mirror: &ambition_dialog::YarnStateMirror,
) {
    let id = commands.register_system(cmd_shifting_wing);
    runner.commands_mut().add_command("shifting_wing", id);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every room of a layout is reached from the entry, every link has its
    /// way back, and the line runs from the entry to checkout.
    fn assert_connected(layout: &WingLayout) {
        let mut seen = vec![false; layout.rooms.len()];
        let mut stack = vec![0];
        while let Some(room) = stack.pop() {
            if std::mem::replace(&mut seen[room], true) {
                continue;
            }
            for (zone, to, to_zone) in &layout.rooms[room].links {
                assert!(
                    layout.rooms[*to].links.contains(&(*to_zone, room, *zone)),
                    "{room}:{zone} -> {to}:{to_zone} has no way back"
                );
                stack.push(*to);
            }
        }
        assert!(seen.iter().all(|seen| *seen), "a room is not reached: {layout:?}");
        assert_eq!(layout.rooms[0].template, ENTRY);
        assert!(layout.rooms.iter().any(|room| room.template == CHECKOUT));
        assert!((4..=9).contains(&layout.rooms.len()), "a small wing: {}", layout.rooms.len());
    }

    #[test]
    fn every_seed_makes_a_small_connected_wing() {
        for seed in 0..500 {
            assert_connected(&WingLayout::of_seed(seed));
        }
    }

    /// The same seed makes the same wing; the two seeds Hylbert offers make
    /// different ones.
    #[test]
    fn a_seed_makes_one_wing_and_seeds_differ() {
        assert_eq!(WingLayout::of_seed(1), WingLayout::of_seed(1));
        assert_ne!(WingLayout::of_seed(1), WingLayout::of_seed(2));
        let loops = (0..200).filter(|seed| {
            let layout = WingLayout::of_seed(*seed);
            let links: usize = layout.rooms.iter().map(|room| room.links.len()).sum::<usize>() / 2;
            links >= layout.rooms.len()
        });
        assert!(loops.count() > 0, "some wings have a loop");
    }

    #[test]
    fn addresses_are_canonical() {
        let at = WingAddress { seed: 2, stay: 13, room: 4 };
        assert_eq!(at.address(), "shifting_wing/2/13/4");
        assert_eq!(WingAddress::parse(&at.address()), Some(at));
        for bad in ["shifting_wing/02/1/0", "shifting_wing/2/1", "shifting_wing/2/1/0/0", "shifting_wing/x/1/0", "hotel/2/1/0"] {
            assert_eq!(WingAddress::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_next_stay_is_the_first_unused() {
        let used = [stay_flag(1, 0), stay_flag(1, 1), stay_flag(2, 0)];
        assert_eq!(next_stay(1, |flag| used.iter().any(|used| used == flag)), Some(2));
        assert_eq!(next_stay(2, |flag| used.iter().any(|used| used == flag)), Some(1));
        assert_eq!(next_stay(3, |flag| used.iter().any(|used| used == flag)), Some(0));
    }

    #[cfg(feature = "ui")]
    #[test]
    fn two_requests_at_once_reserve_two_stays() {
        let mut pending = PendingWingStays::default();
        let begun = |flag: &str| flag == stay_flag(4, 0);
        let (first_ticket, first) = pending.reserve(4, begun).unwrap();
        let (second_ticket, second) = pending.reserve(4, begun).unwrap();
        assert_eq!((first, second), (1, 2), "an outstanding request holds its stay");
        assert_ne!(first_ticket, second_ticket);
        assert_eq!(pending.reserve(5, begun).unwrap().1, 0, "another seed's stays are its own");
        // A settled request lets its stay go.
        pending.asked.retain(|asked| asked.ticket != first_ticket);
        assert_eq!(pending.reserve(4, begun).unwrap().1, 1);
    }
}
