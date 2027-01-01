//! Room definitions by address: the authored catalog and the game's room
//! sources answer one question, "which room is at this address".
//!
//! A [`LiveRoomDefinition`] owns the immutable definition it names. It does
//! not index a table that a later resolution can change, so a live root and
//! a saved rollback frame keep the exact version they were built from for as
//! long as they hold it.

use std::sync::Arc;

use super::{RoomSet, RoomSpec, SharedRooms};

/// A directed exit of a room: a body that leaves through `zone` arrives at
/// the zone `to_zone` of the room at the address `to_room`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct RoomExit {
    pub zone: String,
    pub to_room: String,
    pub to_zone: String,
}

/// What a [`RoomSource`] gives for an address: the room, in the same IR as an
/// authored room, and its exits.
///
/// The exits are the room's complete outgoing links. A source states them
/// without resolving the rooms they lead to.
#[derive(Clone, Debug)]
pub struct ResolvedRoom {
    pub spec: RoomSpec,
    pub exits: Vec<RoomExit>,
}

/// A way that a source opens in an authored room, into one of the source's
/// own rooms ([`RoomSource::openings`]).
#[derive(Clone, Debug)]
pub struct RoomOpening {
    /// The authored room that gets the way.
    pub room: String,
    pub zone: super::LoadingZone,
    pub to_room: String,
    pub to_zone: String,
}

/// Why an address names no room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomRefusal {
    /// No catalog room has this id, and no source owns the address.
    Unknown { address: String },
    /// The source that owns the address refused it, with its reason.
    Refused { address: String, reason: String },
}

impl std::fmt::Display for RoomRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown { address } => write!(f, "no room is at the address `{address}`"),
            Self::Refused { address, reason } => write!(f, "the room `{address}` was refused: {reason}"),
        }
    }
}

impl std::error::Error for RoomRefusal {}

/// A game's provider of rooms that the authored catalog does not list.
///
/// A source owns every address that starts with its [`Self::domain`]. The
/// set refuses, at admission, two sources whose domains overlap and a
/// catalog room whose id is in a domain, so one address has one owner.
///
/// ⛔ `resolve` is a pure function of the admitted inputs that
/// [`Self::identity`] states and of the address. It must not read a global
/// RNG, the clock, the visit order or a cache, because two peers, a replay
/// and a restore resolve the same address independently and must get the same
/// room.
pub trait RoomSource: Send + Sync + 'static {
    /// The address prefix this source owns, e.g. `hotel/`.
    fn domain(&self) -> &str;

    /// The canonical statement of everything `resolve` depends on, except the
    /// address and the catalog: implementation identity and revision,
    /// configuration and seed. The world fingerprint hashes it.
    fn identity(&self) -> String;

    /// A playable address for a catalog template selected for direct travel.
    /// Return `None` for catalog rooms that this source does not represent.
    fn representative_address(&self, _template: &str) -> Option<String> {
        None
    }

    /// The catalog template that the room at `address` is a copy of, for a tool
    /// that edits the room where it is authored.
    fn template_of(&self, _address: &str) -> Option<String> {
        None
    }

    /// Whether the room at `address` is the only copy of its template.
    fn is_sole_copy(&self, _address: &str) -> bool {
        false
    }

    /// The ways into this source's rooms that the authored rooms do not state,
    /// as a function of the authored rooms alone. A world adds each one when
    /// it is built, as a loading zone and an exit of the room it names; the
    /// way back is an exit of the source's own room.
    fn openings(&self, _authored: &[RoomSpec]) -> Vec<RoomOpening> {
        Vec::new()
    }

    /// Where a body whose center is at `at` in the room `from` arrives when it
    /// crosses a [`Boundary`](super::LoadingZonePresentation::Boundary) into
    /// the room `to`, one of which is this source's. `None` keeps the body's
    /// share of the opening's width.
    fn carried(&self, _from: &str, _to: &str, _at: ambition_platformer2d_core::Vec2) -> Option<ambition_platformer2d_core::Vec2> {
        None
    }

    /// What a velocity in the room `from` is in the room `to`, for a body that
    /// arrives at `arrival` in `to` through an edge: the derivative of
    /// [`Self::carried`]. `None` for two rooms that stand the same way at one scale.
    fn carried_motion(&self, _from: &str, _to: &str, _arrival: ambition_platformer2d_core::Vec2) -> Option<ambition_platformer2d_core::Mat2> {
        None
    }

    /// The room at `address`, which starts with [`Self::domain`]. `world` is
    /// the set that asks: its authored catalog holds the templates and their
    /// exits ([`RoomSet::definition_by_id`]).
    fn resolve(&self, address: &str, world: &RoomSet) -> Result<ResolvedRoom, String>;
}

/// The room sources of a set, in no meaningful order (domains do not overlap).
#[derive(Clone, Default)]
pub struct RoomSources(Arc<[Arc<dyn RoomSource>]>);

impl std::fmt::Debug for RoomSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.0.iter().map(|source| source.domain())).finish()
    }
}

impl RoomSources {
    pub fn new(sources: Vec<Arc<dyn RoomSource>>) -> Self {
        Self(sources.into())
    }

    /// The source that owns `address`, if any.
    pub fn owner_of(&self, address: &str) -> Option<&Arc<dyn RoomSource>> {
        self.0.iter().find(|source| address.starts_with(source.domain()))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Arc<dyn RoomSource>> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The domains that overlap: a pair where one domain is a prefix of the
    /// other. Empty for an admissible list.
    pub(crate) fn overlaps(&self) -> Option<(String, String)> {
        for (index, a) in self.0.iter().enumerate() {
            for b in self.0.iter().skip(index + 1) {
                if a.domain().starts_with(b.domain()) || b.domain().starts_with(a.domain()) {
                    return Some((a.domain().to_string(), b.domain().to_string()));
                }
            }
        }
        None
    }
}

#[derive(Clone)]
enum Definition {
    /// A room of an authored catalog, with the catalog version it came from.
    Catalog {
        rooms: SharedRooms,
        exits: Arc<Vec<Vec<RoomExit>>>,
        index: usize,
    },
    /// A room a source resolved.
    Resolved(Arc<Minted>),
}

/// A room a source resolved, counted while it is alive by the set that
/// resolved it ([`super::RoomSet::resolved_alive`]): live roots, rollback
/// frames, prepared plans and any other holder keep it alive.
struct Minted {
    room: ResolvedRoom,
    alive: Option<Arc<std::sync::atomic::AtomicUsize>>,
}

impl Drop for Minted {
    fn drop(&mut self) {
        if let Some(alive) = &self.alive {
            alive.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// Which room definition one live room instantiates.
///
/// A component on the live room root, beside its geometry (OW1 cut 5e). It is
/// the one authority for "which room is this": two live rooms of one session
/// can be two different rooms, or two instances of one. A set mints it by
/// resolving an address ([`super::RoomSet::resolve`]).
///
/// Identity is the address. The value also owns the exact definition, so a
/// holder reads the version it was given even after the set that minted it is
/// replaced.
///
/// Rollback state (`root.live_room_definition`): a rewind across a
/// publication returns the root to the room it was.
#[derive(bevy_ecs::component::Component, Clone)]
pub struct LiveRoomDefinition(Definition);

impl LiveRoomDefinition {
    pub(crate) fn catalog(rooms: SharedRooms, exits: Arc<Vec<Vec<RoomExit>>>, index: usize) -> Self {
        debug_assert!(index < rooms.len());
        Self(Definition::Catalog { rooms, exits, index })
    }

    /// A resolved room, counted in `alive` while any clone of it lives.
    pub(crate) fn resolved(room: ResolvedRoom, alive: Option<&Arc<std::sync::atomic::AtomicUsize>>) -> Self {
        if let Some(alive) = alive {
            alive.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Self(Definition::Resolved(Arc::new(Minted { room, alive: alive.cloned() })))
    }

    /// A definition no set resolves: `spec` with no exits. For a direct host
    /// or a fixture that needs a room identity without a world.
    pub fn standalone(spec: RoomSpec) -> Self {
        Self::resolved(ResolvedRoom { spec, exits: Vec::new() }, None)
    }

    /// A standalone definition of an empty room at `id`. Fixture use only.
    pub fn empty_room(id: &str) -> Self {
        let world = ambition_platformer2d_core::World::new(
            id,
            ambition_platformer2d_core::Vec2::splat(64.0),
            ambition_platformer2d_core::Vec2::ZERO,
            Vec::new(),
        );
        Self::standalone(RoomSpec::new(id, world))
    }

    /// The room's address: its authored id, or the address a source resolved.
    pub fn id(&self) -> &str {
        &self.spec().id
    }

    /// The room definition.
    pub fn spec(&self) -> &RoomSpec {
        match &self.0 {
            Definition::Catalog { rooms, index, .. } => &rooms[*index],
            Definition::Resolved(minted) => &minted.room.spec,
        }
    }

    /// The room's outgoing exits.
    pub fn exits(&self) -> &[RoomExit] {
        match &self.0 {
            Definition::Catalog { exits, index, .. } => &exits[*index],
            Definition::Resolved(minted) => &minted.room.exits,
        }
    }

    /// The room's index in the authored catalog it came from; `None` for a
    /// room a source resolved. A local index for catalog-only questions
    /// (routes over authored rooms), not an identity.
    pub fn catalog_index(&self) -> Option<usize> {
        match &self.0 {
            Definition::Catalog { index, .. } => Some(*index),
            Definition::Resolved(_) => None,
        }
    }

    /// A digest of the complete definition: every field of its spec and its
    /// exits, in their canonical serialized form. Two definitions with one
    /// digest are the same room; the address alone ([`Self::id`]) does not
    /// say that.
    pub fn canonical_digest(&self) -> u64 {
        let spec = ron::ser::to_string(self.spec()).expect("a room spec serializes");
        let exits = ron::ser::to_string(self.exits()).expect("room exits serialize");
        super::implementation_digest(&[spec.as_bytes(), exits.as_bytes()])
    }

    /// The exit through `zone`, if the room has one.
    pub fn exit_through(&self, zone: &str) -> Option<&RoomExit> {
        self.exits().iter().find(|exit| exit.zone == zone)
    }

    /// The point where a body arrives through the zone `zone` of this room,
    /// by the same rule as a transition into that zone. `None` when the room
    /// has no such zone.
    pub fn arrival_at(&self, zone: &str) -> Option<ambition_platformer2d_core::Vec2> {
        let spec = self.spec();
        let zone = spec.loading_zones.iter().find(|candidate| candidate.id == zone)?;
        Some(super::spawn::arrival_from_target_zone(&spec.world, zone))
    }
}

impl PartialEq for LiveRoomDefinition {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Eq for LiveRoomDefinition {}

impl std::hash::Hash for LiveRoomDefinition {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id().hash(state);
    }
}

impl std::fmt::Debug for LiveRoomDefinition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("LiveRoomDefinition").field(&self.id()).finish()
    }
}
