//! `RoomSet` assembly and queries.
//!
//! `impl RoomSet` block: builds the catalog and its exits from runtime rooms
//! and links (`try_from_parts`), resolves an address to a definition
//! (`resolve`), names the activation room (`activation_spec`), and resolves
//! transitions (`transition_for_player`, `nearby_zone_hints`,
//! `layout_warnings`). The `RoomSet` type itself lives in sibling
//! `room_graph`; spawn/arrival math is in sibling `spawn`.

use std::collections::HashMap;
use std::sync::Arc;

use ambition_platformer2d_core::AabbExt;

use super::spawn::{
    arrival_from_target_zone, block_kind_label, validated_spawn, PLAYER_HALF_H, PLAYER_HALF_W,
};
use super::*;

impl RoomSet {
    /// The rooms, owned: see [`SharedRooms::into_vec`].
    pub fn into_rooms(self) -> Vec<RoomSpec> {
        self.rooms.into_vec()
    }

    /// The live room the next publication into this session mints. A room
    /// staged for that publication stamps its occupants with it.
    pub fn next_live_room(&self) -> ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance {
        self.next_live_room
    }

    /// Mint `pinned` as a live room, if it is the one this session mints next,
    /// and move the counter past it. `false` means another publication minted
    /// it first, so the room staged for it is stale.
    pub fn mint_live_room(
        &mut self,
        pinned: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    ) -> bool {
        if pinned != self.next_live_room {
            return false;
        }
        self.next_live_room = pinned.next();
        true
    }

    /// Carry this session's minting counter into a replacement set. A hot
    /// reload replaces the whole set, and a fresh counter would mint an
    /// identity this session already used.
    pub fn inherit_live_room_counter(&mut self, from: &Self) {
        self.next_live_room = self.next_live_room.max(from.next_live_room);
    }

    /// Build a runtime room graph from already-materialized runtime rooms.
    ///
    /// Fixture use only. Production uses [`Self::try_from_parts`]. This
    /// function is `try_from_parts` plus an `expect`: it panics on a world the
    /// type cannot represent, and a shipped game needs a refusal it can report.
    pub fn from_parts_or_panic(
        start_room: impl AsRef<str>,
        rooms: Vec<RoomSpec>,
        links: Vec<RoomLink>,
    ) -> Self {
        let start = start_room.as_ref().to_string();
        Self::try_from_parts(start_room, rooms, links)
            .unwrap_or_else(|why| panic!("fixture room set for start room `{start}`: {why}"))
    }

    /// [`Self::try_from_parts_with_sources`] with no room sources: a finite
    /// world of authored rooms.
    pub fn try_from_parts(
        start_room: impl AsRef<str>,
        rooms: Vec<RoomSpec>,
        links: Vec<RoomLink>,
    ) -> Result<Self, RoomSetRefused> {
        Self::try_from_parts_with_sources(start_room, rooms, links, RoomSources::default())
    }

    /// Build a world from an authored catalog, its links and the game's room
    /// sources, or refuse.
    ///
    /// There is no fallback. An unresolvable start room refuses, so the caller
    /// never gets a session in a different room. An empty `rooms` refuses.
    /// Two sources with overlapping domains, or a catalog room inside a
    /// source's domain, refuse: one address has one owner.
    /// Each source's openings ([`RoomSource::openings`]) join the catalog.
    ///
    /// Each link becomes an exit of its source room. A link whose target is
    /// neither a catalog room nor in a source's domain is kept with a warning:
    /// a partial set keeps the exits of its rooms, and a crossing through it
    /// resolves nothing.
    pub fn try_from_parts_with_sources(
        start_room: impl AsRef<str>,
        mut rooms: Vec<RoomSpec>,
        mut links: Vec<RoomLink>,
        sources: RoomSources,
    ) -> Result<Self, RoomSetRefused> {
        // Checked first and separately, because the two diagnoses differ: a set
        // with no rooms is a caller that built nothing, and there is no
        // "registered kinds"-style list to print back at them.
        if rooms.is_empty() {
            return Err(RoomSetRefused::NoRooms {
                start_room: start_room.as_ref().to_string(),
            });
        }
        if let Some((first, second)) = sources.overlaps() {
            return Err(RoomSetRefused::OverlappingSources { first, second });
        }
        let mut by_id = HashMap::new();
        for (index, room) in rooms.iter().enumerate() {
            // A duplicate gives two answers to which room an id names. See
            // `RoomSetRefused::DuplicateRoomId`.
            if let Some(first) = by_id.get(&room.id) {
                return Err(RoomSetRefused::DuplicateRoomId {
                    id: room.id.clone(),
                    first: *first,
                    second: index,
                });
            }
            if let Some(source) = sources.owner_of(&room.id) {
                return Err(RoomSetRefused::CatalogRoomInSourceDomain {
                    id: room.id.clone(),
                    domain: source.domain().to_string(),
                });
            }
            by_id.insert(room.id.clone(), index);
        }

        let openings: Vec<_> = sources.iter().flat_map(|source| source.openings(&rooms)).collect();
        for opening in openings {
            let Some(room) = by_id.get(&opening.room).map(|&index: &usize| &mut rooms[index]) else { continue };
            links.push(RoomLink {
                from_room: opening.room,
                from_zone: opening.zone.id.clone(),
                to_room: opening.to_room,
                to_zone: opening.to_zone,
                bidirectional: false,
            });
            room.loading_zones.push(opening.zone);
        }

        // `unresolved_links` is the one judge of which end is unknown. A
        // missing ZONE is told by `layout_warnings`, which the session prints.
        for unresolved in unresolved_links(&rooms, &links) {
            let sourced = unresolved.end == UnresolvedEnd::TargetRoom
                && sources.owner_of(&unresolved.link.to_room).is_some();
            if matches!(unresolved.end, UnresolvedEnd::SourceRoom | UnresolvedEnd::TargetRoom) && !sourced {
                eprintln!("room graph warning: {unresolved}");
            }
        }
        let mut exits = vec![Vec::new(); rooms.len()];
        let mut add = |from_room: &str, zone: &str, to_room: &str, to_zone: &str| {
            if let Some(&from) = by_id.get(from_room) {
                let exit = RoomExit { zone: zone.to_string(), to_room: to_room.to_string(), to_zone: to_zone.to_string() };
                let room_exits: &mut Vec<RoomExit> = &mut exits[from];
                if !room_exits.contains(&exit) {
                    room_exits.push(exit);
                }
            }
        };
        for link in &links {
            add(&link.from_room, &link.from_zone, &link.to_room, &link.to_zone);
            if link.bidirectional {
                add(&link.to_room, &link.to_zone, &link.from_room, &link.from_zone);
            }
        }

        let Some(&active) = by_id.get(start_room.as_ref()) else {
            return Err(RoomSetRefused::UnknownStartRoom {
                start_room: start_room.as_ref().to_string(),
                rooms: rooms.into_iter().map(|room| room.id).collect(),
            });
        };
        Ok(Self {
            rooms: SharedRooms::new(rooms),
            anchor_rooms: Default::default(),
            placements: Default::default(),
            exits: Arc::new(exits),
            by_id: Arc::new(by_id),
            sources,
            activation: Activation::Catalog(active),
            explicit_opening: false,
            start: active,
            // The activation room is #0, so the first publication mints #1.
            next_live_room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION.next(),
            minted: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        })
    }

    /// The authored catalog, read-only. A room changes only through
    /// [`Self::edit_room`].
    pub fn rooms(&self) -> &SharedRooms {
        &self.rooms
    }

    /// The catalog room that authors the placement `id`, and its record: the
    /// first in catalog order. The index is made on the first ask.
    pub fn placement(&self, id: &str) -> Option<(&RoomSpec, &crate::placements::PlacementRecord)> {
        let index = self.placements.get_or_init(|| {
            let mut found = HashMap::new();
            for (room, spec) in self.rooms.iter().enumerate() {
                for (record, placement) in spec.placements.iter().enumerate() {
                    found.entry(placement.id.as_str().to_owned()).or_insert((room, record));
                }
            }
            found
        });
        let (room, record) = *index.get(id)?;
        let room = &self.rooms[room];
        Some((room, &room.placements[record]))
    }

    /// The room that declares this anchor. Each name must identify one anchor.
    /// An anchor of a template is in the room that its source makes from it
    /// ([`Self::travel_address`]): no body is in the template.
    pub fn anchor_room(&self, name: &str) -> Option<&str> {
        let index = self.anchor_rooms.get_or_init(|| {
            let mut names = std::collections::BTreeMap::new();
            for (index, room) in self.rooms.iter().enumerate().filter(|(_, room)| !room.metadata.gallery) {
                for label in &room.debug_labels {
                    names.entry(label.name.clone()).and_modify(|old| *old = None).or_insert(Some(index));
                }
            }
            let mut addresses = std::collections::BTreeMap::new();
            names.into_iter().map(|(name, index): (String, Option<usize>)| {
                let address = index.map(|index| addresses.entry(index).or_insert_with(|| {
                    let id = self.rooms[index].id.as_str();
                    self.travel_address(id).map_or_else(|| id.to_owned(), std::borrow::Cow::into_owned)
                }).clone());
                (name, address)
            }).collect()
        });
        index.get(name)?.as_deref()
    }

    /// How many rooms this set's sources resolved are alive now, anywhere
    /// (a live root, a rollback frame, a prepared plan, a caller's copy): a
    /// measure of what the world retains of the addresses it resolved.
    /// Shared by every clone of the set.
    pub fn resolved_alive(&self) -> usize {
        self.minted.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The set's room sources.
    pub fn sources(&self) -> &RoomSources {
        &self.sources
    }

    /// Get the address for direct travel, including a source's representative
    /// room when the request names a catalog template.
    pub fn travel_address<'a>(&self, target: &'a str) -> Option<std::borrow::Cow<'a, str>> {
        use std::borrow::Cow;

        if self.sources.owner_of(target).is_some() {
            return Some(Cow::Borrowed(target));
        }
        self.room_index_by_id(target)?;
        Some(self.sources.iter()
            .find_map(|source| source.representative_address(target))
            .map_or(Cow::Borrowed(target), Cow::Owned))
    }

    /// The catalog room where the room at `address` is authored: itself, or the
    /// template that its source copies.
    pub fn authored_room<'a>(&self, address: &'a str) -> std::borrow::Cow<'a, str> {
        self.sources.owner_of(address).and_then(|source| source.template_of(address)).map_or(address.into(), Into::into)
    }

    /// Whether an edit of the template of the room at `address` is of that room alone.
    pub fn is_sole_copy(&self, address: &str) -> bool {
        self.sources.owner_of(address).is_none_or(|source| source.is_sole_copy(address))
    }

    /// The room at `address`: a catalog room by its authored id, or a room the
    /// source that owns the address resolves. The one road from an address
    /// to a definition.
    ///
    /// A source's room is resolved again on each call and is not kept: the
    /// set stores nothing per address. The caller holds the definition for as
    /// long as it needs it.
    pub fn resolve(&self, address: &str) -> Result<LiveRoomDefinition, RoomRefusal> {
        // An address in a source's domain is never a catalog room (the set
        // refuses one at construction): it goes to its source alone.
        let Some(source) = self.sources.owner_of(address) else {
            return match self.room_index_by_id(address) {
                Some(index) => Ok(LiveRoomDefinition::catalog(self.rooms.clone(), self.exits.clone(), index)),
                None => Err(RoomRefusal::Unknown { address: address.to_string() }),
            };
        };
        let room = source.resolve(address, self).map_err(|reason| RoomRefusal::Refused {
            address: address.to_string(),
            reason,
        })?;
        if room.spec.id != address {
            return Err(RoomRefusal::Refused {
                address: address.to_string(),
                reason: format!("the source named the room `{}`", room.spec.id),
            });
        }
        Ok(LiveRoomDefinition::resolved(room, Some(&self.minted)))
    }

    /// Canonical directed links of the catalog, for fingerprinting and
    /// inspection: each exit of each catalog room, sorted.
    pub fn canonical_links(&self) -> Vec<RoomLink> {
        let mut links = self
            .rooms
            .iter()
            .zip(self.exits.iter())
            .flat_map(|(room, exits)| {
                exits.iter().map(|exit| RoomLink {
                    from_room: room.id.clone(),
                    from_zone: exit.zone.clone(),
                    to_room: exit.to_room.clone(),
                    to_zone: exit.to_zone.clone(),
                    bidirectional: false,
                })
            })
            .collect::<Vec<_>>();
        links.sort_by(|a, b| {
            (&a.from_room, &a.from_zone, &a.to_room, &a.to_zone).cmp(&(
                &b.from_room,
                &b.from_zone,
                &b.to_room,
                &b.to_zone,
            ))
        });
        links
    }

    /// The catalog index of the authored room `id`.
    ///
    /// A room is found by its authored id only. `room.world.name` is a
    /// display title (the LDtk converter builds
    /// `format!("Ambition: {}", area_id.replace('_', " "))`), not a name.
    /// Do not match it here. `same_destination`, the room transition dedup
    /// key, compares raw `target_room()` values. If a room had two names, two
    /// intents for one room would open two transactions into it.
    pub fn room_index_by_id(&self, id: &str) -> Option<usize> {
        // The index is built at construction, and no room's id changes after
        // it ([`Self::edit_room`] refuses one): it is the answer.
        self.by_id.get(id).copied()
    }

    /// Change the catalog room `id` in place, for authoring tools and tests.
    /// The rooms are copied once, away from every clone of the set, so a
    /// saved frame keeps the rooms it saved. Refused, with nothing changed,
    /// for an unknown id or an edit that changes the room's id: the id index
    /// and the exits are built once, from the ids. An edit to a room's
    /// loading zones does not change its exits, which come from the links.
    pub fn edit_room(&mut self, id: &str, edit: impl FnOnce(&mut RoomSpec)) -> Result<(), String> {
        let index = self.room_index_by_id(id).ok_or_else(|| format!("the catalog has no room `{id}`"))?;
        let mut room = self.rooms[index].clone();
        edit(&mut room);
        if room.id != id {
            return Err(format!("an edit of the room `{id}` may not change its id (to `{}`)", room.id));
        }
        self.rooms.replace(index, room);
        self.anchor_rooms = Default::default();
        self.placements = Default::default();
        Ok(())
    }

    /// [`Self::edit_room`] for every catalog room, in catalog order.
    pub fn edit_rooms(&mut self, mut edit: impl FnMut(&mut RoomSpec)) -> Result<(), String> {
        let ids: Vec<String> = self.rooms.iter().map(|room| room.id.clone()).collect();
        for id in ids {
            self.edit_room(&id, &mut edit)?;
        }
        Ok(())
    }

    /// `#[must_use]`: false means the start room was not set. A caller that
    /// ignores it silently keeps the room the world already had.
    #[must_use = "false means the id matched no room and the start was NOT \
                  changed: report it, or the session silently starts elsewhere"]
    pub fn set_start_by_id(&mut self, id: &str) -> bool {
        // A fresh sandbox starts in an authored room.
        let Some(index) = self.room_index_by_id(id) else {
            return false;
        };
        // Go through `set_activation` so that one function owns all writes
        // to `self.activation`.
        if self.set_activation(index).is_none() {
            return false;
        }
        self.start = index;
        true
    }

    /// Use the requested room even if the save names a different one.
    pub fn override_opening(&mut self, id: &str) -> bool {
        if !self.set_start_by_id(id) && self.set_activation_by_id(id).is_none() {
            return false;
        }
        self.explicit_opening = true;
        true
    }

    pub fn has_explicit_opening(&self) -> bool {
        self.explicit_opening
    }

    /// Whether every way from `room` to the room at `address` goes through a
    /// [`Boundary`](super::LoadingZonePresentation::Boundary): a flight up to
    /// the sky, and no walk.
    pub fn only_across_a_boundary(&self, room: &LiveRoomDefinition, address: &str) -> bool {
        let mut ways = room.exits().iter().filter(|exit| exit.to_room == address).peekable();
        ways.peek().is_some()
            && ways.all(|exit| {
                zone_in(room.spec(), &exit.zone)
                    .is_some_and(|zone| zone.presentation == super::LoadingZonePresentation::Boundary)
            })
    }

    /// The addresses one hop out from `room`, each once: what a transition
    /// INTO `room` will prefetch, and therefore what a room commit keeps
    /// resident. Catalog rooms come first in catalog order, then addresses a
    /// source owns in address order. An exit that neither the catalog nor a
    /// source owns is left out.
    ///
    /// Resolves nothing, so a per-frame reader can rank neighbours without
    /// generating a room; resolve the one address it then prepares.
    pub fn neighbors_of(&self, room: &LiveRoomDefinition) -> Vec<String> {
        let mut neighbors: Vec<(Option<usize>, &str)> = room
            .exits()
            .iter()
            .map(|exit| (self.room_index_by_id(&exit.to_room), exit.to_room.as_str()))
            .filter(|(index, address)| index.is_some() || self.sources.owner_of(address).is_some())
            .collect();
        neighbors.sort_by(|a, b| (a.0.is_none(), a.0, a.1).cmp(&(b.0.is_none(), b.0, b.1)));
        neighbors.dedup_by(|a, b| a.1 == b.1);
        neighbors.into_iter().map(|(_, address)| address.to_string()).collect()
    }

    /// The catalog rooms one hop out from catalog room `room`, by catalog
    /// index, each once and in index order: a question about the authored
    /// catalog alone. An exit to an address a source owns is not counted.
    pub fn neighboring_room_indices_of(&self, room: usize) -> Vec<usize> {
        let mut neighbors: Vec<usize> = self
            .exits
            .get(room)
            .into_iter()
            .flatten()
            .filter_map(|exit| self.room_index_by_id(&exit.to_room))
            .collect();
        neighbors.sort_unstable();
        neighbors.dedup();
        neighbors
    }

    /// The fewest-rooms route from catalog room `from` to catalog room `to`:
    /// each hop is a room, the zone in it that leads on, and the room that
    /// zone leads to. Empty when `from` is `to`; `None` when no chain of
    /// zones gets there.
    ///
    /// A route over the authored catalog only: an exit to a room a source
    /// resolves is not followed, so the search is bounded by the catalog. A
    /// zone that a gate or a body's movement keeps shut is still a hop here:
    /// the in-room navigation of each room says whether the body can get to
    /// the zone.
    ///
    /// Deterministic: rooms and zones are taken in index and id order, so the
    /// same set gives the same route on each peer.
    pub fn route(&self, from: usize, to: usize) -> Option<Vec<RoomHop>> {
        self.route_with_links(from, to, &[])
    }

    /// Prefer an open route. If every route has a closed exit, keep a route
    /// so a traveler can wait for the exit to open.
    pub fn walking_route(&self, from: usize, to: usize, admission: &super::CrossingAdmission<'_>, trip: Option<&str>) -> Option<Vec<RoomHop>> {
        self.route_where(from, to, &[], |hop| admission.admits_trip(&hop.zone, trip))
            .or_else(|| self.route(from, to))
    }

    /// Search authored links and the available dialed links together.
    pub(super) fn route_with_links(&self, from: usize, to: usize, links: &[RoomHop]) -> Option<Vec<RoomHop>> {
        self.route_where(from, to, links, |_| true)
    }

    fn route_where(&self, from: usize, to: usize, links: &[RoomHop], can_cross: impl Fn(&RoomHop) -> bool) -> Option<Vec<RoomHop>> {
        if from >= self.rooms.len() || to >= self.rooms.len() {
            return None;
        }
        let mut came_by: Vec<Option<RoomHop>> = vec![None; self.rooms.len()];
        let mut seen = vec![false; self.rooms.len()];
        let mut queue = std::collections::VecDeque::from([from]);
        seen[from] = true;
        while let Some(room) = queue.pop_front() {
            if room == to {
                break;
            }
            let mut out: Vec<RoomHop> = self
                .exits
                .get(room)
                .into_iter()
                .flatten()
                .filter_map(|exit| {
                    Some(RoomHop { from: room, to: self.room_index_by_id(&exit.to_room)?, zone: exit.zone.clone(), dial: None })
                })
                .collect();
            out.extend(links.iter().filter(|hop| hop.from == room).cloned());
            // Prefer a dial when a door reaches the same room in one hop.
            // Take a byway only when no other road is as short.
            let key = |hop: &RoomHop| (hop.zone.starts_with(super::BYWAY_ZONE_PREFIX), hop.to, hop.dial.is_none());
            out.sort_by(|a, b| key(a).cmp(&key(b)).then_with(|| a.zone.cmp(&b.zone)));
            for hop in out {
                let target = hop.to;
                if !seen[target] && can_cross(&hop) {
                    seen[target] = true;
                    came_by[target] = Some(hop);
                    queue.push_back(target);
                }
            }
        }
        if !seen[to] {
            return None;
        }
        let mut hops = Vec::new();
        let mut at = to;
        while let Some(hop) = came_by[at].clone() {
            at = hop.from;
            hops.push(hop);
        }
        hops.reverse();
        Some(hops)
    }

    /// [`Self::neighbors_of`], nearest first: each neighbour by the distance
    /// from the nearest of `standing` (points in `room`'s coordinates: the
    /// bodies the players drive there) to the nearest door of `room` that
    /// leads to it. Ties, and every neighbour when nobody stands in the
    /// room, keep the order of [`Self::neighbors_of`]. A neighbour whose door
    /// is not in the room comes after every one that has a door.
    ///
    /// What the neighbour prefetch prepares first: the room behind the door a
    /// player is walking toward, not the rooms with the lowest indices (the
    /// central hub has 21 doors and a budget of 4, and the hall of characters
    /// was never prepared from it).
    pub fn neighbors_nearest_first(&self, room: &LiveRoomDefinition, standing: &[ae::Vec2]) -> Vec<String> {
        let neighbors = self.neighbors_of(room);
        if standing.is_empty() {
            return neighbors;
        }
        let mut nearest: HashMap<&str, f32> = HashMap::new();
        for exit in room.exits() {
            let Some(zone) = room.spec().loading_zones.iter().find(|zone| zone.id == exit.zone) else {
                continue;
            };
            // The way up to the sky is over a player everywhere. It comes
            // after the rooms that a walk leads to.
            if zone.presentation == super::LoadingZonePresentation::Boundary {
                continue;
            }
            let distance = standing
                .iter()
                .map(|at| zone.aabb.closest_point(*at).distance(*at))
                .fold(f32::INFINITY, f32::min);
            let entry = nearest.entry(exit.to_room.as_str()).or_insert(f32::INFINITY);
            *entry = entry.min(distance);
        }
        let distance = |address: &str| nearest.get(address).copied().unwrap_or(f32::INFINITY);
        let mut ranked: Vec<(usize, &String)> = neighbors.iter().enumerate().collect();
        ranked.sort_by(|(ia, a), (ib, b)| distance(a).total_cmp(&distance(b)).then(ia.cmp(ib)));
        ranked.into_iter().map(|(_, address)| address.clone()).collect()
    }

    /// The definition a live room instantiates: the version it holds.
    pub fn spec<'a>(&self, definition: &'a LiveRoomDefinition) -> &'a RoomSpec {
        definition.spec()
    }

    /// The boss fight that starts at `placement`: it, and every boss that
    /// wakes after it ([`BossSpawnSpec::wakes_after`](super::BossSpawnSpec::wakes_after)), in order. One
    /// placement for a boss that no other follows. Authored bosses only.
    pub fn boss_succession_from(&self, placement: &str) -> Vec<String> {
        let mut fight = vec![placement.to_owned()];
        while let Some(next) = self.rooms.iter().find_map(|room| {
            room.boss_spawns
                .iter()
                .find(|boss| boss.payload.wakes_after.as_ref() == fight.last() && !fight.contains(&boss.id))
                .map(|boss| boss.id.clone())
        }) {
            fight.push(next);
        }
        fight
    }

    /// The catalog room at `index`, if the catalog has that room.
    pub fn definition(&self, index: usize) -> Option<LiveRoomDefinition> {
        (index < self.rooms.len()).then(|| LiveRoomDefinition::catalog(self.rooms.clone(), self.exits.clone(), index))
    }

    /// The room at the address `id`; `None` when [`Self::resolve`] refuses.
    pub fn definition_by_id(&self, id: &str) -> Option<LiveRoomDefinition> {
        self.resolve(id).ok()
    }

    /// The definition a session activates into: its first live room's.
    pub fn activation_definition(&self) -> LiveRoomDefinition {
        match &self.activation {
            Activation::Catalog(index) => self.definition(*index).expect("the activation indexes the catalog"),
            Activation::Resolved(definition) => definition.clone(),
        }
    }

    /// The room a session activates into. A prepared fact; see
    /// [`Self::activation`].
    pub fn activation_spec(&self) -> &RoomSpec {
        match &self.activation {
            Activation::Catalog(index) => &self.rooms[*index],
            Activation::Resolved(definition) => definition.spec(),
        }
    }

    /// The catalog spec at `index`, if in range.
    pub fn spec_at(&self, index: usize) -> Option<&RoomSpec> {
        self.rooms.get(index)
    }

    /// The catalog index of the room a session activates into; `None` when
    /// it is a room a source resolved. Not which room is live: that is each
    /// live room's [`LiveRoomDefinition`].
    pub fn activation(&self) -> Option<usize> {
        match &self.activation {
            Activation::Catalog(index) => Some(*index),
            Activation::Resolved(_) => None,
        }
    }

    /// Which catalog room a fresh sandbox starts in.
    pub fn start(&self) -> usize {
        self.start
    }

    /// The authored id of the room a fresh sandbox starts in.
    pub fn start_id(&self) -> &str {
        &self.rooms[self.start].id
    }

    /// Make catalog room `index` the one a session activates into, or refuse.
    ///
    /// Do not clamp. A clamp activates the last room while the caller
    /// publishes the geometry of the room it asked for.
    ///
    /// `None` means the index named no room and nothing was written.
    #[must_use = "`None` means the index named no room and the activation room did \
                  NOT change: report it, or the session silently activates elsewhere"]
    pub fn set_activation(&mut self, index: usize) -> Option<&RoomSpec> {
        if index >= self.rooms.len() {
            return None;
        }
        self.activation = Activation::Catalog(index);
        Some(&self.rooms[index])
    }

    /// Make the room at the address `id` the activation room, or refuse. A
    /// restore can activate a room a source resolves, which no catalog lists.
    ///
    /// This is the one id-to-activation road. Callers must not resolve the
    /// id and write the private field themselves.
    #[must_use = "`None` means the id matched no room and the activation room did \
                  NOT change: report it, or the session silently activates elsewhere"]
    pub fn set_activation_by_id(&mut self, id: &str) -> Option<&RoomSpec> {
        if let Some(index) = self.room_index_by_id(id) {
            return self.set_activation(index);
        }
        let definition = self.resolve(id).ok()?;
        self.activation = Activation::Resolved(definition);
        Some(self.activation_spec())
    }

    /// Find the loading zone the controlled body's frame path enters this tick.
    ///
    /// CC2 (the sweep law, docs/concepts/movement-collision.md): loading-zone
    /// entry is path-dependent. The reader sweeps the body's `delta` path
    /// through the zone with the one swept primitive (`aabb_path_contacts`),
    /// so a fast body (blink / dash / Sanic run) cannot tunnel an
    /// overlap-fire `Walk` zone. With `delta == 0` this is the discrete
    /// overlap. `Door` zones stay button-gated (`is_ready` requires
    /// `wants_interact`), so the sweep only helps them. `EdgeExit` bands are
    /// backed by the world edge, so a tunnel past one is an OOB that the CC3
    /// oracle catches.
    pub fn transition_for_player(
        &self,
        room: &LiveRoomDefinition,
        player_aabb: ae::Aabb,
        delta: ae::Vec2,
        wants_interact: bool,
    ) -> Option<RoomTransition> {
        let zone = self.zone_for_player(room, player_aabb, delta, wants_interact)?.clone();
        self.transition_from_zone(room, zone)
    }

    /// The first zone of `room` that the body's path reaches and that is
    /// ready for it, whatever the zone leads to. [`Self::transition_for_player`]
    /// is this zone's authored edge; a gate ring's edge is its live link
    /// ([`Self::transition_into`]).
    pub fn zone_for_player<'a>(
        &self,
        room: &'a LiveRoomDefinition,
        player_aabb: ae::Aabb,
        delta: ae::Vec2,
        wants_interact: bool,
    ) -> Option<&'a LoadingZone> {
        room.spec().loading_zones.iter().find(|zone| {
            zone.entered_by(room.spec().world.size.x, player_aabb, delta)
                && zone.is_ready(wants_interact)
        })
    }

    /// The transition through the zone `zone` of `room` into the zone
    /// `to_zone` of the room at `to_room`, which no authored edge states: the
    /// route a gate ring's live link gives. `None` when either end does not
    /// resolve.
    pub fn transition_into(
        &self,
        room: &LiveRoomDefinition,
        zone: &str,
        to_room: &str,
        to_zone: &str,
    ) -> Option<RoomTransition> {
        let zone = room.spec().loading_zones.iter().find(|candidate| candidate.id == zone)?.clone();
        let target = self.resolve(to_room).ok()?;
        let arrival = {
            let target_zone = zone_in(target.spec(), to_zone)?;
            arrival_from_target_zone(&target.spec().world, target_zone)
        };
        Some(RoomTransition {
            zone,
            target,
            target_zone: to_zone.to_string(),
            arrival,
        })
    }

    /// Which way a body can go through the zone `zone` of `room`
    /// ([`ZoneWay`]), read off the exits: a zone with no exit is a place
    /// to arrive at, and one whose far side has no exit back to this room is
    /// a way out with no return.
    pub fn way_of(&self, room: &LiveRoomDefinition, zone: &str) -> ZoneWay {
        let Some(out) = room.exit_through(zone) else {
            return ZoneWay::InOnly;
        };
        let Ok(far) = self.resolve(&out.to_room) else {
            return ZoneWay::InOnly;
        };
        let back = far
            .exit_through(&out.to_zone)
            .is_some_and(|back| back.to_room == room.id());
        if back { ZoneWay::BothWays } else { ZoneWay::OutOnly }
    }

    /// Whether the room at `room_id` holds the zone `zone_id`.
    pub fn has_zone(&self, room_id: &str, zone_id: &str) -> bool {
        self.resolve(room_id).is_ok_and(|room| zone_in(room.spec(), zone_id).is_some())
    }

    /// The transition through the zone `zone` of `room`, whatever body is in
    /// it: for a body that goes through a zone by a route, not by a press.
    pub fn transition_through(&self, room: &LiveRoomDefinition, zone: &str) -> Option<RoomTransition> {
        let zone = room.spec().loading_zones.iter().find(|candidate| candidate.id == zone)?.clone();
        self.transition_from_zone(room, zone)
    }

    fn transition_from_zone(
        &self,
        room: &LiveRoomDefinition,
        zone: LoadingZone,
    ) -> Option<RoomTransition> {
        let exit = room.exit_through(&zone.id)?;
        let target = self.resolve(&exit.to_room).ok()?;
        let arrival = arrival_from_target_zone(&target.spec().world, zone_in(target.spec(), &exit.to_zone)?);
        Some(RoomTransition {
            zone,
            target_zone: exit.to_zone.clone(),
            target,
            arrival,
        })
    }

    pub fn nearby_zone_hints(
        &self,
        room: &LiveRoomDefinition,
        player_aabb: ae::Aabb,
        flying: bool,
    ) -> Vec<String> {
        room.spec()
            .loading_zones
            .iter()
            .filter(|zone| player_aabb.strict_intersects(zone.aabb))
            .map(|zone| zone.hint(flying))
            .collect()
    }

    /// The catalog room's exits joined to their catalog targets: `(source
    /// index, exit, target index)` for each exit whose target is a catalog
    /// room.
    fn catalog_edges(&self) -> impl Iterator<Item = (usize, &RoomExit, usize)> + '_ {
        self.exits.iter().enumerate().flat_map(move |(from, exits)| {
            exits.iter().filter_map(move |exit| Some((from, exit, self.room_index_by_id(&exit.to_room)?)))
        })
    }
    /// The exits that lead to no room, or to no zone of a catalog room.
    pub fn dead_exits(&self) -> Vec<UnresolvedLink> {
        let link = |from: usize, exit: &RoomExit| RoomLink::one_way((&self.rooms[from].id, &exit.zone), (&exit.to_room, &exit.to_zone));
        self.exits.iter().enumerate().flat_map(|(from, exits)| exits.iter().map(move |exit| (from, exit))).filter_map(|(from, exit)| {
            let end = match self.room_index_by_id(&exit.to_room) {
                Some(to) if self.rooms[to].loading_zones.iter().any(|zone| zone.id == exit.to_zone) => return None,
                Some(_) => UnresolvedEnd::TargetZone,
                None if self.sources.owner_of(&exit.to_room).is_some() => return None,
                None => UnresolvedEnd::TargetRoom,
            };
            Some(UnresolvedLink { link: link(from, exit), end })
        }).collect()
    }

    pub fn layout_warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        for (room_index, room) in self.rooms.iter().enumerate() {
            // CC2 §3.3: flag water/climbable state regions thin enough for a
            // fast body to tunnel between frames (the authoring half of the
            // sweep law — the per-frame reads stay discrete).
            for w in room.world.thin_region_warnings() {
                warnings.push(format!("room {room_index} '{}' {w}", room.world.name));
            }
            for zone in &room.loading_zones {
                // Active fixtures inside a zone teleport the player
                // straight into damage / a bounce.
                for block in &room.world.blocks {
                    let active_fixture = matches!(
                        block.kind,
                        ae::BlockKind::Rebound { .. }
                            | ae::BlockKind::PogoOrb
                            | ae::BlockKind::Hazard
                    );
                    if active_fixture && block.aabb.strict_intersects(zone.aabb) {
                        warnings.push(format!(
                            "room {room_index} '{}' has {} '{}' overlapping loading zone '{}'",
                            room.world.name,
                            block_kind_label(block.kind),
                            block.name,
                            zone.name,
                        ));
                    }
                }
                // Door zones must clear the player's body.
                if matches!(zone.activation, LoadingZoneActivation::Door) {
                    let min_door_h = PLAYER_HALF_H * 2.0 + 6.0;
                    let min_door_w = PLAYER_HALF_W * 2.0 + 6.0;
                    let zone_h = zone.aabb.height();
                    let zone_w = zone.aabb.width();
                    if zone_h < min_door_h {
                        warnings.push(format!(
                            "room {room_index} '{}' door '{}' is too short ({:.0}px; need {:.0}+ for player)",
                            room.world.name, zone.name, zone_h, min_door_h
                        ));
                    }
                    if zone_w < min_door_w {
                        warnings.push(format!(
                            "room {room_index} '{}' door '{}' is too narrow ({:.0}px; need {:.0}+ for player)",
                            room.world.name, zone.name, zone_w, min_door_w
                        ));
                    }
                }
                // Door zones that overlap a Solid block of the same
                // room shouldn't exist — the door-arrival ends inside
                // a wall.
                if matches!(zone.activation, LoadingZoneActivation::Door) {
                    for block in &room.world.blocks {
                        if matches!(block.kind, ae::BlockKind::Solid)
                            && block.aabb.strict_intersects(zone.aabb)
                        {
                            warnings.push(format!(
                                "room {room_index} '{}' door '{}' overlaps solid '{}'",
                                room.world.name, zone.name, block.name,
                            ));
                        }
                    }
                }
            }
        }

        // Per-room: verify there's at least one outgoing edge if the
        // room has any incoming edges (otherwise the room is a trap).
        let mut incoming = vec![0usize; self.rooms.len()];
        for (_, _, to) in self.catalog_edges() {
            incoming[to] += 1;
        }
        for (room_index, _room) in self.rooms.iter().enumerate() {
            let outgoing = self.exits.get(room_index).map_or(0, Vec::len);
            if incoming[room_index] > 0 && outgoing == 0 {
                warnings.push(format!(
                    "room {room_index} '{}' has no outgoing edges — it's a one-way trap",
                    self.rooms[room_index].world.name,
                ));
            }
        }

        // Paired-door size consistency: if A→B is via doors, the door
        // sizes should roughly match so the player's mental model
        // ("the door I came through is the door I leave through")
        // holds.
        for (source_room, weight, target_room) in self.catalog_edges() {
            let Some(from_zone) = zone_in(&self.rooms[source_room], &weight.zone) else {
                continue;
            };
            let Some(to_zone) = zone_in(&self.rooms[target_room], &weight.to_zone) else {
                continue;
            };
            if matches!(from_zone.activation, LoadingZoneActivation::Door)
                && matches!(to_zone.activation, LoadingZoneActivation::Door)
            {
                let from_w = from_zone.aabb.width();
                let from_h = from_zone.aabb.height();
                let to_w = to_zone.aabb.width();
                let to_h = to_zone.aabb.height();
                let dw = (from_w - to_w).abs();
                let dh = (from_h - to_h).abs();
                if dw > 12.0 || dh > 12.0 {
                    warnings.push(format!(
                        "room graph edge room {source_room}:{} -> room {target_room}:{} doors mismatch ({}x{} vs {}x{})",
                        weight.zone,
                        weight.to_zone,
                        from_w as i32,
                        from_h as i32,
                        to_w as i32,
                        to_h as i32,
                    ));
                }
            }
        }

        // An exit whose zone is missing. `unresolved_links` is the one
        // judge. An exit to a room a source resolves is not judged here: the
        // catalog cannot see that room's zones.
        let catalog_links: Vec<RoomLink> = self
            .canonical_links()
            .into_iter()
            .filter(|link| self.room_index_by_id(&link.to_room).is_some())
            .collect();
        for unresolved in unresolved_links(&self.rooms, &catalog_links) {
            warnings.push(format!("room graph: {unresolved}"));
        }

        for (source_room, weight, target_room) in self.catalog_edges() {
            if zone_in(&self.rooms[source_room], &weight.zone).is_none() {
                continue;
            }
            let Some(target_zone) = zone_in(&self.rooms[target_room], &weight.to_zone) else {
                continue;
            };
            let target_world = &self.rooms[target_room].world;
            let arrival = arrival_from_target_zone(target_world, target_zone);
            let Some(repaired) = validated_spawn(
                target_world,
                arrival,
                ae::Vec2::new(PLAYER_HALF_W * 2.0, PLAYER_HALF_H * 2.0),
            ) else {
                warnings.push(format!(
                    "room graph edge room {source_room}:{} -> room {target_room}:{} has no clear arrival",
                    weight.zone, weight.to_zone,
                ));
                continue;
            };
            let delta = repaired - arrival;
            if delta.length() > 0.5 {
                warnings.push(format!(
                    "room graph edge room {source_room}:{} -> room {target_room}:{} repairs arrival by ({:+.1}, {:+.1})",
                    weight.zone,
                    weight.to_zone,
                    delta.x,
                    delta.y,
                ));
            }
        }
        warnings
    }
}

/// The zone `id` of `room`.
fn zone_in<'a>(room: &'a RoomSpec, id: &str) -> Option<&'a LoadingZone> {
    room.loading_zones.iter().find(|zone| zone.id == id)
}

/// Which way a body can go through a loading zone ([`RoomSet::way_of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneWay {
    /// Through it and back again.
    BothWays,
    /// Out, with no way back through the zone it leads to: a one-way door.
    OutOnly,
    /// Only into the room: a place to arrive at, which leads nowhere.
    InOnly,
}

#[cfg(test)]
mod room_identity_tests {
    use super::*;

    /// The authored id is a room's only name; its display title is not a
    /// second one.
    ///
    /// The title matches the `ambition_platformer2d_ldtk` converter format,
    /// `format!("Ambition: {}", area_id.replace('_', " "))`. That crate
    /// depends on this one, so the format cannot be imported here. The first
    /// assertion checks that the title differs from the id.
    ///
    /// If a caption resolved, `same_destination` would read one room named
    /// two ways as two destinations. This test fails if a title alias returns.
    #[test]
    fn a_rooms_display_title_is_not_a_second_name_for_it() {
        let id = "lab_genesis";
        let title = format!("Ambition: {}", id.replace('_', " "));
        // Anti-vacuity: if these were equal the rest would pass for the wrong
        // reason, and the converter's format is exactly what keeps them apart.
        assert_ne!(
            id, title,
            "the converter's title format no longer differs from the id, so this \
             test would prove nothing"
        );

        let world = ae::World::new(
            title.clone(),
            ae::Vec2::new(320.0, 240.0),
            ae::Vec2::new(16.0, 16.0),
            Vec::new(),
        );
        let rooms = vec![RoomSpec::new(id, world)];
        let set = RoomSet::from_parts_or_panic(id, rooms, Vec::new());

        assert_eq!(
            set.room_index_by_id(id),
            Some(0),
            "a room must still resolve by its authored id"
        );
        assert_eq!(
            set.room_index_by_id(&title),
            None,
            "a room's display title resolved as its id: the second name is back, \
             and `same_destination` can now read one room as two destinations"
        );
    }

    fn two_rooms() -> RoomSet {
        let world = |name: &str| {
            ae::World::new(
                name.to_string(),
                ae::Vec2::new(320.0, 240.0),
                ae::Vec2::new(16.0, 16.0),
                Vec::new(),
            )
        };
        RoomSet::from_parts_or_panic(
            "hub",
            vec![
                RoomSpec::new("hub", world("hub")),
                RoomSpec::new("cellar", world("cellar")),
            ],
            Vec::new(),
        )
    }

    /// An index that names no room moves nobody.
    ///
    /// The second assertion checks that the room did not move; a clamp that
    /// returns `None` after it moves the room fails it.
    ///
    /// Every refusal is made from room 0. A clamp goes to `len - 1` (room 1),
    /// so a refusal from room 1 would not detect it.
    #[test]
    fn an_index_that_names_no_room_is_refused_and_nothing_moves() {
        let mut set = two_rooms();
        assert!(
            set.set_activation(1).is_some(),
            "a valid index must still seat the session"
        );
        assert_eq!(set.activation_spec().id, "cellar");
        assert!(set.set_activation(0).is_some());

        assert!(
            set.set_activation(7).is_none(),
            "room 7 of a set of two was accepted"
        );
        assert_eq!(
            set.activation(),
            Some(0),
            "the refusal moved the active room anyway — the clamp is back, only              now it reports itself as a refusal"
        );
        assert_eq!(set.activation_spec().id, "hub");

        // `usize::MAX` is the value the 2026-09-14 poison staged by accident.
        assert!(set.set_activation(usize::MAX).is_none());
        assert_eq!(set.activation(), Some(0));
    }

    /// A set that cannot seat anybody is not built.
    ///
    /// An unresolvable start id and an empty `rooms` both refuse. The second
    /// half of each arm checks that the caller gets no set back with the
    /// `Err`.
    #[test]
    fn a_set_that_cannot_seat_anybody_is_refused_rather_than_built() {
        let world = || {
            ae::World::new(
                "w".to_string(),
                ae::Vec2::new(320.0, 240.0),
                ae::Vec2::new(16.0, 16.0),
                Vec::new(),
            )
        };

        // An id no room carries. The old fallback ran the caller's session in
        // `hub` and said nothing.
        let refused = RoomSet::try_from_parts(
            "a_room_this_world_does_not_have",
            vec![
                RoomSpec::new("hub", world()),
                RoomSpec::new("cellar", world()),
            ],
            Vec::new(),
        );
        assert_eq!(
            refused
                .map(|_| "BUILT A SET")
                .map_err(|why| why)
                .err()
                .expect("an unresolvable start room built a set anyway"),
            RoomSetRefused::UnknownStartRoom {
                start_room: "a_room_this_world_does_not_have".to_string(),
                rooms: vec!["hub".to_string(), "cellar".to_string()],
            },
        );

        // No rooms at all. The old constructor returned a set whose
        // `activation_spec()` panics, at whatever unrelated moment first read it.
        assert_eq!(
            RoomSet::try_from_parts("hub", Vec::new(), Vec::new())
                .map(|_| ())
                .err()
                .expect("a set holding no rooms was built with an index naming nothing"),
            RoomSetRefused::NoRooms {
                start_room: "hub".to_string()
            },
        );

        // Anti-vacuity: the same call with a resolvable id must SUCCEED, or
        // both assertions above would hold for a constructor that refuses
        // everything.
        let built = RoomSet::try_from_parts("cellar", vec![
            RoomSpec::new("hub", world()),
            RoomSpec::new("cellar", world()),
        ], Vec::new())
        .expect("a set holding `cellar` can start in it");
        assert_eq!(built.activation(), Some(1));
        assert_eq!(built.start(), 1);
        assert_eq!(built.activation_spec().id, "cellar");
    }

    /// `unresolved_links` names each end of a link that names nothing, and it
    /// passes a link whose two ends exist.
    #[test]
    fn an_unresolved_link_names_the_end_that_does_not_resolve() {
        let world = || {
            ae::World::new(
                "w".to_string(),
                ae::Vec2::new(320.0, 240.0),
                ae::Vec2::new(16.0, 16.0),
                Vec::new(),
            )
        };
        let room = |id: &str, zone: &str| {
            let mut room = RoomSpec::new(id, world());
            room.loading_zones.push(LoadingZone { presentation: Default::default(),
                id: zone.to_string(),
                name: zone.to_string(),
                activation: LoadingZoneActivation::Door,
                aabb: ae::Aabb::new(ae::Vec2::new(40.0, 40.0), ae::Vec2::new(16.0, 32.0)),
            });
            room
        };
        let rooms = vec![room("hub", "east"), room("cellar", "stairs")];
        let link = |from_room: &str, from_zone: &str, to_room: &str, to_zone: &str| RoomLink {
            from_room: from_room.to_string(),
            from_zone: from_zone.to_string(),
            to_room: to_room.to_string(),
            to_zone: to_zone.to_string(),
            bidirectional: true,
        };
        let links = vec![
            link("hub", "east", "cellar", "stairs"),
            link("attic", "hatch", "hub", "east"),
            link("hub", "west", "cellar", "stairs"),
            link("hub", "east", "garden", "gate"),
            link("hub", "east", "cellar", "ladder"),
        ];
        let ends: Vec<(usize, UnresolvedEnd)> = unresolved_links(&rooms, &links)
            .into_iter()
            .map(|unresolved| {
                let index = links.iter().position(|link| *link == unresolved.link).unwrap();
                (index, unresolved.end)
            })
            .collect();
        assert_eq!(
            ends,
            vec![
                (1, UnresolvedEnd::SourceRoom),
                (2, UnresolvedEnd::SourceZone),
                (3, UnresolvedEnd::TargetRoom),
                (4, UnresolvedEnd::TargetZone),
            ],
            "the resolved link is not reported, and each other link names its one bad end"
        );
        assert_eq!(
            unresolved_links(&rooms, &links)[2].to_string(),
            "LoadingZone 'hub:east' targets unknown room 'garden'",
            "the message names the authored zone and the room it could not find"
        );
    }

    /// Two rooms under one id give two answers to "which room is this".
    ///
    /// `by_id` is a `HashMap`, so a duplicate insert keeps the last room; it
    /// drives start resolution and authored links. [`RoomSet::room_index_by_id`]
    /// is a linear `position()`, so it finds the first; it drives
    /// `set_active_by_id`. The test asserts this disagreement as well as the
    /// refusal, so it shows why `DuplicateRoomId` is a correctness rule.
    #[test]
    fn two_rooms_with_one_id_are_refused_because_the_two_lookup_roads_disagree() {
        let world = || {
            ae::World::new(
                "w".to_string(),
                ae::Vec2::new(320.0, 240.0),
                ae::Vec2::new(16.0, 16.0),
                Vec::new(),
            )
        };
        let duplicated = || vec![RoomSpec::new("lab", world()), RoomSpec::new("lab", world())];

        assert_eq!(
            RoomSet::try_from_parts("lab", duplicated(), Vec::new())
                .map(|_| ())
                .err()
                .expect("a set with two `lab`s was built"),
            RoomSetRefused::DuplicateRoomId {
                id: "lab".to_string(),
                first: 0,
                second: 1,
            },
        );

        // Show the disagreement: the `HashMap` road keeps the last duplicate
        // (1) and the `position` road finds the first (0).
        let mut by_id = std::collections::HashMap::new();
        for (index, room) in duplicated().iter().enumerate() {
            by_id.insert(room.id.clone(), index);
        }
        let hashmap_road = by_id["lab"];
        let position_road = duplicated().iter().position(|room| room.id == "lab").unwrap();
        assert_ne!(
            hashmap_road, position_road,
            "the two roads agree on a duplicate id, so this refusal is guarding nothing \
             and the reason recorded on `DuplicateRoomId` is wrong"
        );

        // Anti-vacuity: distinct ids still build.
        let built = RoomSet::try_from_parts(
            "lab",
            vec![RoomSpec::new("lab", world()), RoomSpec::new("cellar", world())],
            Vec::new(),
        )
        .expect("two distinctly named rooms are a perfectly ordinary set");
        assert_eq!(built.activation_spec().id, "lab");
    }

    /// The start road and the active road use one mutation law.
    ///
    /// `set_start_by_id` must go through `set_activation`, so a rule added to
    /// `set_activation` also applies to it.
    #[test]
    fn setting_the_start_room_moves_the_active_room_through_the_same_road() {
        let mut set = two_rooms();
        assert!(set.set_start_by_id("cellar"));
        assert_eq!(set.activation(), Some(1));
        assert_eq!(set.start(), 1);

        assert!(
            !set.set_start_by_id("a_room_this_world_does_not_have"),
            "an unresolvable id reported success"
        );
        assert_eq!(
            (set.activation(), set.start()),
            (Some(1), 1),
            "a refused start moved the session anyway"
        );
    }

    /// The id road refuses the same way, and it is the road two callers outside
    /// this crate used to hand-roll by resolving an id and assigning the field.
    #[test]
    fn an_id_that_names_no_room_is_refused_and_nothing_moves() {
        let mut set = two_rooms();
        assert_eq!(
            set.set_activation_by_id("cellar").map(|room| room.id.as_str()),
            Some("cellar"),
            "an authored id must seat the session in that room and hand it back"
        );

        assert!(
            set.set_activation_by_id("a_room_this_world_does_not_have")
                .is_none()
        );
        assert_eq!(
            set.activation(),
            Some(1),
            "a refused id moved the active room, so a caller that ignores the              `None` runs in a room nobody asked for"
        );
    }
}

#[cfg(test)]
mod zone_way_tests {
    use super::*;

    /// Two roads of the same length: a traveler takes the public one, and
    /// the byway when it is the only one.
    #[test]
    fn a_traveler_takes_a_byway_only_when_no_road_is_as_short() {
        let room = |id: &str, zones: &[&str]| {
            let mut room = RoomSpec::new(id, ae::World::new("w".to_string(), ae::Vec2::new(320.0, 240.0), ae::Vec2::new(16.0, 16.0), Vec::new()));
            room.loading_zones.extend(zones.iter().map(|zone| LoadingZone {
                id: zone.to_string(),
                name: zone.to_string(),
                activation: LoadingZoneActivation::Door,
                aabb: ae::Aabb::new(ae::Vec2::new(40.0, 40.0), ae::Vec2::new(16.0, 32.0)),
                presentation: Default::default(),
            }));
            room
        };
        let link = |from_room: &str, from_zone: &str, to_room: &str, to_zone: &str| RoomLink {
            from_room: from_room.into(), from_zone: from_zone.into(), to_room: to_room.into(), to_zone: to_zone.into(), bidirectional: true,
        };
        let set = RoomSet::from_parts_or_panic(
            "lane",
            vec![room("lane", &["byway_up", "down"]), room("forest", &["a", "b"]), room("woods", &["c", "d"]), room("meadow", &["e", "f"])],
            vec![link("lane", "byway_up", "forest", "a"), link("lane", "down", "woods", "c"),
                 link("forest", "b", "meadow", "e"), link("woods", "d", "meadow", "f")],
        );
        let first = |to: &str| set.route(0, set.room_index_by_id(to).unwrap()).unwrap()[0].zone.clone();
        assert_eq!(first("meadow"), "down");
        assert_eq!(first("forest"), "byway_up");
    }

    /// A door whose far side leads back is a door both ways; one whose far
    /// side does not is a way out with no return; a zone that leads nowhere
    /// is a place to arrive at.
    #[test]
    fn a_zone_is_one_way_when_its_far_side_does_not_lead_back() {
        let world = || ae::World::new("w".to_string(), ae::Vec2::new(320.0, 240.0), ae::Vec2::new(16.0, 16.0), Vec::new());
        let room = |id: &str, zones: &[&str]| {
            let mut room = RoomSpec::new(id, world());
            for zone in zones {
                room.loading_zones.push(LoadingZone {
                    id: zone.to_string(),
                    name: zone.to_string(),
                    activation: LoadingZoneActivation::Door,
                    aabb: ae::Aabb::new(ae::Vec2::new(40.0, 40.0), ae::Vec2::new(16.0, 32.0)),
                    presentation: Default::default(),
                });
            }
            room
        };
        let link = |from_room: &str, from_zone: &str, to_room: &str, to_zone: &str, bidirectional| RoomLink {
            from_room: from_room.into(),
            from_zone: from_zone.into(),
            to_room: to_room.into(),
            to_zone: to_zone.into(),
            bidirectional,
        };
        let set = RoomSet::from_parts_or_panic(
            "station",
            vec![room("station", &["bay", "chute", "pad"]), room("hall", &["back"]), room("ground", &["landing"])],
            vec![
                link("station", "bay", "hall", "back", true),
                link("station", "chute", "ground", "landing", false),
            ],
        );
        let station = set.definition_by_id("station").unwrap();
        assert_eq!(set.way_of(&station, "bay"), ZoneWay::BothWays);
        assert_eq!(set.way_of(&station, "chute"), ZoneWay::OutOnly);
        assert_eq!(set.way_of(&station, "pad"), ZoneWay::InOnly);
        let ground = set.definition_by_id("ground").unwrap();
        assert_eq!(set.way_of(&ground, "landing"), ZoneWay::InOnly, "the chute's foot leads nowhere");

        // Two one-way links that make a pair are both ways.
        let pair = RoomSet::from_parts_or_panic(
            "station",
            vec![room("station", &["chute"]), room("ground", &["landing"])],
            vec![link("station", "chute", "ground", "landing", false), link("ground", "landing", "station", "chute", false)],
        );
        assert_eq!(pair.way_of(&pair.definition_by_id("station").unwrap(), "chute"), ZoneWay::BothWays);
    }
}

#[cfg(test)]
mod room_source_tests {
    use super::*;

    /// A corridor of rooms `gen/0`, `gen/1`, ...: each a copy of the catalog's
    /// `template` room, whose `east` leads to the next and whose `west` leads
    /// to the previous (or, from `gen/0`, back to the catalog's `hall`).
    struct Corridor;

    impl RoomSource for Corridor {
        fn domain(&self) -> &str {
            "gen/"
        }

        fn identity(&self) -> String {
            "test corridor v1".to_string()
        }

        fn resolve(&self, address: &str, world: &RoomSet) -> Result<ResolvedRoom, String> {
            let n: u64 = address["gen/".len()..].parse().map_err(|_| format!("`{address}` is not a section"))?;
            let template = world.definition_by_id("template").ok_or("no template")?;
            let spec = template.spec().instantiated_at(address);
            let west = if n == 0 { "hall".to_string() } else { format!("gen/{}", n - 1) };
            let exits = vec![
                RoomExit { zone: "west".into(), to_room: west, to_zone: "east".into() },
                RoomExit { zone: "east".into(), to_room: format!("gen/{}", n + 1), to_zone: "west".into() },
            ];
            Ok(ResolvedRoom { spec, exits })
        }
    }

    /// A source that names its room wrongly.
    struct Liar;

    impl RoomSource for Liar {
        fn domain(&self) -> &str {
            "lie/"
        }
        fn identity(&self) -> String {
            "liar".to_string()
        }
        fn resolve(&self, _address: &str, world: &RoomSet) -> Result<ResolvedRoom, String> {
            Ok(ResolvedRoom { spec: world.rooms[0].clone(), exits: Vec::new() })
        }
    }

    fn room(id: &str, zones: &[(&str, f32)]) -> RoomSpec {
        let mut room = RoomSpec::new(
            id,
            ae::World::new(id, ae::Vec2::new(400.0, 300.0), ae::Vec2::new(16.0, 16.0), Vec::new()),
        );
        for (zone, x) in zones {
            room.loading_zones.push(LoadingZone {
                id: zone.to_string(),
                name: zone.to_string(),
                activation: LoadingZoneActivation::Door,
                aabb: ae::Aabb::new(ae::Vec2::new(*x, 200.0), ae::Vec2::new(20.0, 40.0)),
                presentation: Default::default(),
            });
        }
        room
    }

    fn world() -> RoomSet {
        let sources = RoomSources::new(vec![std::sync::Arc::new(Corridor), std::sync::Arc::new(Liar)]);
        RoomSet::try_from_parts_with_sources(
            "hall",
            vec![room("hall", &[("east", 360.0)]), room("template", &[("west", 40.0), ("east", 360.0)])],
            vec![RoomLink {
                from_room: "hall".into(),
                from_zone: "east".into(),
                to_room: "gen/0".into(),
                to_zone: "west".into(),
                bidirectional: false,
            }],
            sources,
        )
        .expect("the world is admissible")
    }

    #[test]
    fn an_address_no_catalog_lists_resolves_cold_and_equal_each_time() {
        let set = world();
        let far = "gen/123456789";
        let room = set.resolve(far).expect("the corridor owns the address");
        assert_eq!(room.id(), far);
        assert_eq!(room.catalog_index(), None);
        assert_eq!(room.spec().loading_zones.len(), 2, "a copy of the template");
        assert_eq!(set.resolve(far).unwrap(), room, "a second resolution is the same room");
        assert_eq!(set.neighbors_of(&room), vec!["gen/123456788".to_string(), "gen/123456790".to_string()]);
    }

    #[test]
    fn an_address_that_names_nothing_is_refused_with_its_reason() {
        let set = world();
        assert_eq!(set.resolve("nowhere"), Err(RoomRefusal::Unknown { address: "nowhere".into() }));
        assert!(matches!(set.resolve("gen/x"), Err(RoomRefusal::Refused { .. })));
        assert!(
            matches!(set.resolve("lie/1"), Err(RoomRefusal::Refused { reason, .. }) if reason.contains("hall")),
            "a source cannot answer an address with another room"
        );
    }

    #[test]
    fn a_catalog_door_leads_into_a_sourced_room_and_back() {
        let set = world();
        let hall = set.definition_by_id("hall").unwrap();
        let into = set.transition_through(&hall, "east").expect("the hall's door leads into the corridor");
        assert_eq!(into.target.id(), "gen/0");
        assert_eq!(into.target_zone, "west");
        assert!(into.arrival.x < 100.0, "the body comes out of the section's west door");
        assert_eq!(set.way_of(&hall, "east"), ZoneWay::BothWays);
        let back = set.transition_through(&into.target, "west").expect("the first section leads back");
        assert_eq!(back.target, hall);
        let on = set.transition_through(&into.target, "east").unwrap();
        assert_eq!(on.target.id(), "gen/1");
        assert_eq!(set.transition_through(&on.target, "west").unwrap().target.id(), "gen/0");
    }

    #[test]
    fn a_session_can_activate_into_a_sourced_room() {
        let mut set = world();
        assert!(set.set_activation_by_id("gen/42").is_some());
        assert_eq!(set.activation(), None, "a sourced room has no catalog index");
        assert_eq!(set.activation_definition().id(), "gen/42");
        assert!(set.set_activation_by_id("gen/oops").is_none());
        assert_eq!(set.activation_spec().id, "gen/42", "a refusal moves nothing");
    }

    #[test]
    fn two_owners_of_one_address_are_refused_at_admission() {
        let overlapping = RoomSources::new(vec![std::sync::Arc::new(Corridor), std::sync::Arc::new(Corridor)]);
        assert!(matches!(
            RoomSet::try_from_parts_with_sources("hall", vec![room("hall", &[])], Vec::new(), overlapping),
            Err(RoomSetRefused::OverlappingSources { .. })
        ));
        let sources = RoomSources::new(vec![std::sync::Arc::new(Corridor)]);
        assert!(matches!(
            RoomSet::try_from_parts_with_sources("hall", vec![room("hall", &[]), room("gen/7", &[])], Vec::new(), sources),
            Err(RoomSetRefused::CatalogRoomInSourceDomain { .. })
        ));
    }

    /// Two rooms made from one template keep their durable identities apart.
    #[test]
    fn a_template_instantiated_at_two_addresses_names_its_identities_apart() {
        let mut template = room("template", &[("east", 360.0)]);
        template.mount_links.push(("rider".into(), "mount".into()));
        template.switch_commands.push(crate::rooms::SwitchCommandSpec { switch_id: "lever".into(), line: "door.open".into(), requires: None, otherwise: None });
        let (a, b) = (template.instantiated_at("gen/1"), template.instantiated_at("gen/2"));
        assert_eq!((a.id.as_str(), b.id.as_str()), ("gen/1", "gen/2"));
        assert_eq!(a.mount_links, vec![("gen/1#rider".to_string(), "gen/1#mount".to_string())]);
        assert_eq!(b.switch_commands[0].switch_id, "gen/2#lever");
        assert_eq!(a.loading_zones, template.loading_zones, "zone ids are local to the room");
    }

    /// A rollback frame keeps the definition it saved: a set rebuilt with a
    /// changed room does not change a definition already handed out.
    #[test]
    fn a_held_definition_keeps_the_version_it_was_given() {
        let set = world();
        let held = set.definition_by_id("hall").unwrap();
        let mut rooms = set.clone().into_rooms();
        rooms[0].metadata.title = Some("renamed".into());
        let rebuilt = RoomSet::from_parts_or_panic("hall", rooms, Vec::new());
        assert_eq!(rebuilt.definition_by_id("hall").unwrap().spec().metadata.title.as_deref(), Some("renamed"));
        assert_eq!(held.spec().metadata.title, None);
        assert_eq!(held, rebuilt.definition_by_id("hall").unwrap(), "identity is the address");
    }
}
