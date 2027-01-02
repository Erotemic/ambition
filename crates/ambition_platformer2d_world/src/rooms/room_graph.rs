//! RoomSpec + the transition graph types.

use super::*;

/// Complete room data used by the Bevy sandbox.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RoomSpec {
    pub id: String,
    pub world: ae::World,
    pub loading_zones: Vec<LoadingZone>,
    pub metadata: RoomMetadata,
    pub camera_zones: Vec<CameraZoneSpec>,
    /// Parts of the room whose ground has its own look. Render-only: see
    /// [`LookZoneSpec`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub look_zones: Vec<LookZoneSpec>,
    /// LDtk-authored path index for platforms, hazards, NPC patrols,
    /// camera rails, and future scripted room beats.
    pub kinematic_paths: Vec<KinematicPathSpec>,
    /// LDtk-authored moving platforms for this area. This is the
    /// complete platform set for gameplay: empty means the room has
    /// no moving platforms.
    pub moving_platforms: Vec<crate::platforms::MovingPlatformState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cabins: Vec<crate::cabins::Cabin>,
    /// LDtk-authored decorative props. Render-only — see [`PropSpec`].
    pub props: Vec<PropSpec>,
    /// LDtk-authored spatial scenery cards. Render-only — see [`SceneryCardSpec`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenery: Vec<SceneryCardSpec>,
    /// The posts, beams and railings of the room's built structures.
    /// Render-only, as props are: see [`StructurePiece`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub structures: Vec<StructurePiece>,
    /// LDtk-authored ground held-items (gauntlet / weapon pickups). See
    /// [`GroundItemSpec`].
    pub ground_items: Vec<GroundItemSpec>,
    /// LDtk-authored heal/save shrines. See [`ShrineSpec`].
    pub shrines: Vec<ShrineSpec>,
    /// LDtk-authored localized-gravity zones. See [`GravityZoneSpec`].
    pub gravity_zones: Vec<GravityZoneSpec>,

    // Generic placement families lower through `placements`; the typed vectors
    // below are domain-specific room facets that still need direct access here.
    pub enemy_spawns: Vec<Authored<crate::rooms::EnemySpawnSpec>>,
    pub boss_spawns: Vec<Authored<crate::rooms::BossSpawnSpec>>,
    pub debug_labels: Vec<Authored<crate::debug_label::DebugLabel>>,
    /// Lamps: what a dark room's light map draws (presentation only).
    #[serde(default)]
    pub lights: Vec<Authored<crate::light_source::LightSource>>,
    #[serde(default)]
    pub sounds: Vec<Authored<crate::sound_source::SoundSource>>,
    /// ADR 0020 authored mount links: `(rider_id, mount_id)` pairs. A rider
    /// `EnemySpawn` with a `mounted_on` entity-ref emits one; after the room's
    /// actors spawn, the room construction planner turns each pair into a planned
    /// `ambition.mount` relation, matched by
    /// `FeatureId` and installs the `RidingOn`/`MountSlot` link.
    pub mount_links: Vec<(String, String)>,
    /// Authored placement records consumed by the lowering registry.
    pub placements: Vec<crate::placements::PlacementRecord>,
    /// Authored encounter trigger volumes in this room (at most one today).
    /// Carried so `load_encounter_specs` can read a ROOM rather than an
    /// `LdtkProject` — see [`crate::rooms::EncounterTriggerSpec`].
    pub encounter_triggers: Vec<crate::rooms::EncounterTriggerSpec>,
    /// Authored encounter lock walls in this room (at most one today).
    pub lock_walls: Vec<crate::rooms::EncounterLockWallSpec>,
    /// Authored `Switch` command lines in this room. Most switches have none.
    pub switch_commands: Vec<crate::rooms::SwitchCommandSpec>,
    /// Authored cutscene trigger volumes in this room.
    #[serde(default)]
    pub cutscene_triggers: Vec<crate::rooms::CutsceneTriggerSpec>,
    /// The tiles that the map paints. Render-only, and not serialized: see
    /// [`RoomPaint`](crate::rooms::RoomPaint).
    #[serde(skip)]
    pub paint: crate::rooms::RoomPaint,
    /// The scripts of the placed objects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub object_scripts: Vec<crate::object_templates::ObjectScript>,
}

/// The prop sheet kinds named by the room's props, scenery cards and placements.
pub fn room_prop_kinds(room: &RoomSpec) -> impl Iterator<Item = &str> {
    room_prop_kinds_in(room, |_, _, _| true)
}

/// Select fixed scenery by its horizontal span and depth. A moving
/// platform can reach any view, so keep its sheet for the whole room.
pub fn room_prop_kinds_in<'a>(
    room: &'a RoomSpec,
    visible: impl Fn(f32, f32, f32) -> bool + Copy + 'a,
) -> impl Iterator<Item = &'a str> {
    use ambition_entity_catalog::placements::PlacementSchema;
    room.props
        .iter()
        .filter(move |prop| {
            let half = prop.size.length() * 0.5;
            visible(prop.pos.x - half, prop.pos.x + half, -prop.scenery_depth.unwrap_or_default())
        })
        .map(|prop| prop.kind.as_str())
        .chain(room.scenery.iter().filter(move |card| {
            let [left, _, front] = card.point(0.0, 0.0);
            let [right, _, back] = card.point(1.0, 1.0);
            visible(left, right, -front.min(back))
        }).map(|card| card.kind.as_str()))
        .chain(room.lock_walls.iter().filter_map(|wall| wall.look.as_deref()))
        .chain(room.moving_platforms.iter().filter_map(|platform| platform.visual.as_deref()))
        .chain(room.placements.iter().filter_map(|placement| match &placement.schema {
            PlacementSchema::Pickup(pickup) => pickup.sprite.as_deref(),
            PlacementSchema::Chest(chest) => chest.look.as_deref(),
            PlacementSchema::Hazard(hazard) => {
                hazard.look.as_deref().filter(|look| *look != ambition_entity_catalog::placements::HAZARD_LOOK_NONE)
            }
            PlacementSchema::Breakable(breakable) => breakable.look(),
            _ => None,
        }))
}

impl RoomSpec {
    /// The theme names of the parts of the room whose ground has its own look
    /// (`LookZoneSpec`), each once.
    pub fn look_zone_terrains(&self) -> std::collections::BTreeSet<&str> {
        self.look_zones.iter().map(|zone| zone.terrain.as_str()).collect()
    }

    /// The door skin that each shown loading zone names.
    pub fn door_skins(&self) -> impl Iterator<Item = &str> {
        self.loading_zones.iter().filter(|zone| zone.shows_marker()).filter_map(|zone| zone.door_skin())
    }

    /// A room with the given geometry and no authored entities. The starting
    /// point for generated rooms, fixtures, and demo shells; authored paths
    /// (LDtk) fill every list from the map instead.
    pub fn new(id: impl Into<String>, world: ae::World) -> Self {
        Self {
            id: id.into(),
            world,
            loading_zones: Vec::new(),
            metadata: RoomMetadata::default(),
            camera_zones: Vec::new(),
            look_zones: Vec::new(),
            kinematic_paths: Vec::new(),
            moving_platforms: Vec::new(),
            props: Vec::new(),
            scenery: Vec::new(),
            structures: Vec::new(),
            ground_items: Vec::new(),
            shrines: Vec::new(),
            gravity_zones: Vec::new(),
            cabins: Vec::new(),
            enemy_spawns: Vec::new(),
            boss_spawns: Vec::new(),
            debug_labels: Vec::new(),
            lights: Vec::new(),
            sounds: Vec::new(),
            mount_links: Vec::new(),
            placements: Vec::new(),
            encounter_triggers: Vec::new(),
            lock_walls: Vec::new(),
            switch_commands: Vec::new(),
            cutscene_triggers: Vec::new(),
            paint: Default::default(),
            object_scripts: Vec::new(),
        }
    }

    /// What the boss placement `id` states, if this room has it.
    pub fn boss_spec(&self, id: &str) -> Option<&crate::rooms::BossSpawnSpec> {
        self.boss_spawns.iter().find(|boss| boss.id == id).map(|boss| &boss.payload)
    }

    /// The boss that fights beside the enemy placement `partner`, or `None`.
    pub fn partner_boss_of(&self, partner: &str) -> Option<&str> {
        self.boss_spawns
            .iter()
            .find(|boss| boss.payload.fights_beside.as_deref() == Some(partner))
            .map(|boss| boss.id.as_str())
    }

    /// The full-collision blocks of this room that `body` is inside: a body
    /// built there starts in the floor or in a wall. One-way platforms are
    /// not counted (a body may stand through one). Empty for a body clear of
    /// them.
    pub fn embeds(&self, body: ae::Aabb) -> Vec<ae::Aabb> {
        use ae::AabbExt;
        self.world
            .blocks
            .iter()
            .filter(|block| ae::collision_semantics::is_full_collision_surface(block.kind))
            .map(|block| block.aabb)
            .filter(|block| body.strict_intersects(*block))
            .collect()
    }

    /// `body` put on the surface of this room that supports it, as the room is
    /// when it starts. `None` when the room has no answer.
    ///
    /// A placement uses this to start its body on the ground
    /// ([`crate::rooms::SpawnGrounding`]). The surfaces are:
    ///
    /// - the collision blocks that a body can rest on;
    /// - each moving platform, where it starts;
    /// - each breakable platform that blocks movement;
    /// - each line that a body can walk on (a slope), under the body's feet as
    ///   a walker has it. A line that a body boards only with Up held (a stair
    ///   beside a street) counts only when it is below the feet.
    ///
    /// A body above a surface is moved down to it. A body whose lower half is
    /// in a surface is moved up onto it: a placement that is drawn some pixels
    /// low starts in its floor, and the first tick pushes it out (or drops it
    /// through a one-way platform).
    ///
    /// The answer is `None`, and the caller keeps the placement, when:
    ///
    /// - no surface is under `body`;
    /// - `body` touches a gravity zone, because down is the zone's to state;
    /// - `body` is in a surface to more than half of its height, or the place
    ///   on top of that surface is in a different surface.
    ///
    /// A body that already rests on a surface is returned where it is.
    pub fn settled_on_ground(&self, body: ae::Aabb) -> Option<ae::Aabb> {
        use ae::AabbExt;

        let in_a_gravity_zone = self.gravity_zones.iter().any(|zone| {
            body.strict_intersects(ae::Aabb::new(zone.center, zone.half_extent))
        });
        if in_a_gravity_zone {
            return None;
        }
        let blocks = self
            .world
            .blocks
            .iter()
            .filter(|block| ae::collision_semantics::is_support_surface(block.kind))
            .map(|block| block.aabb);
        let platforms = self.moving_platforms.iter().map(|platform| platform.aabb());
        let breakables = self.placements.iter().filter_map(|record| match &record.schema {
            ambition_entity_catalog::placements::PlacementSchema::Breakable(breakable)
                if breakable.collision.blocks_movement() =>
            {
                Some(record.aabb)
            }
            _ => None,
        });
        let surfaces: Vec<ae::Aabb> = blocks.chain(platforms).chain(breakables).collect();
        let holds = |body: ae::Aabb| surfaces.iter().filter(move |surface| body.strict_intersects(**surface));

        let higher = |a: Option<ae::Aabb>, b: Option<ae::Aabb>| {
            a.into_iter().chain(b).min_by(|a, b| a.bottom().total_cmp(&b.bottom()))
        };
        // The first line down from the middle of the body.
        let line = ae::walkable_lines::lines_under_feet(
            &self.world,
            body,
            ae::Vec2::Y,
            body.height() * 0.5,
            self.world.size.y,
            0.0,
        )
        .into_iter()
        .filter(|line| self.world.chains[line.chain].boarding == ae::Boarding::Auto || line.feet_coord >= body.bottom())
        .map(|line| body.translated(ae::Vec2::new(0.0, line.feet_coord - body.bottom())))
        .filter(|on_it| holds(*on_it).next().is_none())
        .min_by(|a, b| a.bottom().total_cmp(&b.bottom()));

        // The highest surface that the body is in.
        if let Some(top) = holds(body).map(|surface| surface.top()).min_by(f32::total_cmp) {
            if top < body.center().y {
                return None;
            }
            let lifted = body.translated(ae::Vec2::new(0.0, top - body.bottom()));
            return higher(holds(lifted).next().is_none().then_some(lifted), line);
        }
        // The room is as tall as the longest fall in it.
        let reach = ae::Vec2::new(0.0, self.world.size.y + body.height());
        let landed = surfaces
            .iter()
            .filter_map(|surface| body.sweep_hit(reach, *surface))
            .map(|hit| hit.time_of_impact)
            .min_by(f32::total_cmp)
            .map(|first| body.translated(reach * first));
        higher(landed, line)
    }
}

/// Why a room set could not be built.
///
/// An unresolvable start room refuses; there is no fallback to room 0. An empty
/// `rooms` refuses, because `active = start = 0` would index nothing and make
/// [`RoomSet::activation_spec`] and the room-set rollback checksum panic later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomSetRefused {
    /// No rooms at all, so no index can name a live one.
    NoRooms { start_room: String },
    /// The named start room is not in the set. The ids that ARE present are
    /// carried because the usual cause is a typo or a stale id, and a refusal
    /// that does not say what WAS there sends its reader back to the map.
    UnknownStartRoom {
        start_room: String,
        rooms: Vec<String>,
    },
    /// Two rooms answer to one id, so the set holds two answers to *"which
    /// room is this"*.
    ///
    /// The constructor's `by_id` is a `HashMap`, so a duplicate insert keeps
    /// the last room; [`RoomSet::room_index_by_id`] is a linear `position()`,
    /// so it returns the first. With two rooms named `"lab"`, start and
    /// authored links would resolve to room 1 while `set_activation_by_id("lab")`
    /// would go to room 0.
    ///
    /// No shipped content has a duplicate. OW1 separates the room definition
    /// from the live occurrence, and a definition id that names two
    /// definitions cannot be the stable half of that pair.
    DuplicateRoomId {
        id: String,
        first: usize,
        second: usize,
    },
    /// Two room sources claim overlapping address domains.
    OverlappingSources { first: String, second: String },
    /// A catalog room's id is in a source's domain, so the address would
    /// have two owners.
    CatalogRoomInSourceDomain { id: String, domain: String },
}

impl std::fmt::Display for RoomSetRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoRooms { start_room } => write!(
                f,
                "a room set holding no rooms cannot start in `{start_room}`, or \
                 anywhere else"
            ),
            Self::UnknownStartRoom { start_room, rooms } => write!(
                f,
                "no room is named `{start_room}`; this set holds {rooms:?}"
            ),
            Self::DuplicateRoomId { id, first, second } => write!(
                f,
                "two rooms are named `{id}` (indices {first} and {second}); the id lookup \
                 would answer {first} and the link/start resolution would answer {second}, \
                 so the set holds two answers to which room this is"
            ),
            Self::OverlappingSources { first, second } => write!(
                f,
                "the room sources `{first}` and `{second}` claim overlapping address domains"
            ),
            Self::CatalogRoomInSourceDomain { id, domain } => write!(
                f,
                "the authored room `{id}` is in the domain `{domain}` of a room source, \
                 so its address would have two owners"
            ),
        }
    }
}

impl std::error::Error for RoomSetRefused {}

/// Authored directed connection between loading zones in runtime rooms.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RoomLink {
    pub from_room: String,
    pub from_zone: String,
    pub to_room: String,
    pub to_zone: String,
    pub bidirectional: bool,
}

impl RoomLink {
    /// A door: each of the two `(room, zone)` leads to the other.
    pub fn both_ways(a: (&str, &str), b: (&str, &str)) -> Self {
        Self { bidirectional: true, ..Self::one_way(a, b) }
    }

    /// The zone `from` leads to `to`, and there is no way back.
    pub fn one_way(from: (&str, &str), to: (&str, &str)) -> Self {
        Self {
            from_room: from.0.to_string(),
            from_zone: from.1.to_string(),
            to_room: to.0.to_string(),
            to_zone: to.1.to_string(),
            bidirectional: false,
        }
    }
}

/// The end of a [`RoomLink`] that names nothing in a set of rooms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnresolvedEnd {
    SourceRoom,
    SourceZone,
    TargetRoom,
    TargetZone,
}

/// A [`RoomLink`] with an end that does not resolve, and which end.
#[derive(Clone, Debug, PartialEq)]
pub struct UnresolvedLink {
    pub link: RoomLink,
    pub end: UnresolvedEnd,
}

impl std::fmt::Display for UnresolvedLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let RoomLink {
            from_room,
            from_zone,
            to_room,
            to_zone,
            ..
        } = &self.link;
        match self.end {
            UnresolvedEnd::SourceRoom => write!(
                f,
                "a link to '{to_room}:{to_zone}' starts in unknown room '{from_room}'"
            ),
            UnresolvedEnd::SourceZone => write!(
                f,
                "a link to '{to_room}:{to_zone}' starts in missing zone '{from_room}:{from_zone}'"
            ),
            UnresolvedEnd::TargetRoom => write!(
                f,
                "LoadingZone '{from_room}:{from_zone}' targets unknown room '{to_room}'"
            ),
            UnresolvedEnd::TargetZone => write!(
                f,
                "LoadingZone '{from_room}:{from_zone}' targets missing zone '{to_room}:{to_zone}'"
            ),
        }
    }
}

/// The links whose ends do not resolve in `rooms`, in the order of `links`.
///
/// This is the one judge of "does this link name a room and a zone that
/// exist". A source end is checked before a target end, and a room before its
/// zone, so each link gives one answer for each end.
///
/// An unresolved link is not always an error. A partial set (one room alone,
/// or a world without the rooms that a different provider adds) keeps the
/// exits of its rooms, and [`RoomSet::try_from_parts`] drops them with a
/// warning. A caller that holds the complete game makes each one an error.
pub fn unresolved_links(rooms: &[RoomSpec], links: &[RoomLink]) -> Vec<UnresolvedLink> {
    let room = |id: &str| rooms.iter().find(|room| room.id == id);
    let has_zone =
        |room: &RoomSpec, zone: &str| room.loading_zones.iter().any(|candidate| candidate.id == zone);
    let mut unresolved = Vec::new();
    for link in links {
        let mut report = |end| {
            unresolved.push(UnresolvedLink {
                link: link.clone(),
                end,
            })
        };
        match room(&link.from_room) {
            None => report(UnresolvedEnd::SourceRoom),
            Some(from) if !has_zone(from, &link.from_zone) => report(UnresolvedEnd::SourceZone),
            Some(_) => {}
        }
        match room(&link.to_room) {
            None => report(UnresolvedEnd::TargetRoom),
            Some(to) if !has_zone(to, &link.to_zone) => report(UnresolvedEnd::TargetZone),
            Some(_) => {}
        }
    }
    unresolved
}

/// A door that does nothing: a loading zone that no link starts or ends at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnjoinedZone {
    pub room: String,
    pub zone: String,
}

impl std::fmt::Display for UnjoinedZone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the loading zone '{}' of room '{}' leads nowhere, and nothing arrives through it", self.zone, self.room)
    }
}

/// The loading zones of `rooms` that no link of `links` joins, in the order of
/// the rooms. A zone that leads nowhere on purpose ([`WAY_OUT_ZONE_PREFIX`]) is
/// not one of them. Ask it of a complete game: another part can hold the link.
///
/// [`WAY_OUT_ZONE_PREFIX`]: super::WAY_OUT_ZONE_PREFIX
pub fn unjoined_zones(rooms: &[RoomSpec], links: &[RoomLink]) -> Vec<UnjoinedZone> {
    let joined: std::collections::BTreeSet<(&str, &str)> = links
        .iter()
        .flat_map(|link| [(link.from_room.as_str(), link.from_zone.as_str()), (link.to_room.as_str(), link.to_zone.as_str())])
        .collect();
    rooms
        .iter()
        .flat_map(|room| room.loading_zones.iter().map(move |zone| (room, zone)))
        .filter(|(room, zone)| {
            !zone.id.starts_with(super::WAY_OUT_ZONE_PREFIX) && !joined.contains(&(room.id.as_str(), zone.id.as_str()))
        })
        .map(|(room, zone)| UnjoinedZone { room: room.id.clone(), zone: zone.id.clone() })
        .collect()
}

/// One hop of a route over rooms ([`RoomSet::route`]): leave room `from`
/// by its zone `zone`, and arrive in room `to`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomHop {
    pub from: usize,
    pub zone: String,
    pub to: usize,
    /// A dial at this hop's source ring, before the body enters it.
    /// `None` uses the opening's authored link.
    pub dial: Option<Vec<super::gate_network::GateSymbol>>,
}

/// Resolved transition from a room to the room its zone leads to.
#[derive(Clone, Debug)]
pub struct RoomTransition {
    pub zone: LoadingZone,
    /// The room the body arrives in, resolved when the crossing is read.
    pub target: LiveRoomDefinition,
    /// The zone of the target room the body comes out of.
    pub target_zone: String,
    pub arrival: ae::Vec2,
}

/// Presentation-neutral SFX cue reference carried by room IR and room messages.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RoomSfxId(String);

impl RoomSfxId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Bevy message emitted when a room's contents finish STAGING — written by
/// the registry-aware room-placement choke point every staging path uses
/// (initial session build, room transitions, sandbox reset, and LDtk
/// hot-reload restage). The JD4 seam for imperative per-room content
/// staging: a content system reads this instead of change-detecting the
/// active room id or hooking the engine's spawn internals.
///
/// Written via `Commands`, so readers observe it once the staging commands
/// have applied — the room's feature entities are already live.
#[derive(Message, Clone, Debug)]
pub struct RoomLoaded {
    /// The staged room's id (`RoomSpec::id` — the LDtk active-area id).
    pub room_id: String,
}

/// The rooms of a [`RoomSet`], shared by every clone of the set.
///
/// The set is rollback state, so each saved frame clones it. A clone of a
/// plain vector copied every room of the world: 12% of a sync test's time,
/// measured 2026-12-03. A clone of this shares the rooms.
///
/// It reads as a `Vec<RoomSpec>`, and only its set writes it: through
/// [`RoomSet::edit_room`], which keeps each room's id. A write copies the
/// rooms once, away from every clone, so a saved frame keeps the rooms it
/// saved. It has no public constructor, so a set's catalog is the one built
/// with its id index and exits.
#[derive(Clone, Debug)]
pub struct SharedRooms(std::sync::Arc<Vec<RoomSpec>>);

impl SharedRooms {
    pub(crate) fn new(rooms: Vec<RoomSpec>) -> Self {
        Self(std::sync::Arc::new(rooms))
    }

    /// Whether both are one list: no room was edited between them. A restored
    /// frame shares its list with the frame it was saved from.
    pub fn is_the_list_of(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }

    /// Put `room` at `index`. Only [`RoomSet::edit_room`] calls this, with
    /// the room's id unchanged.
    pub(crate) fn replace(&mut self, index: usize, room: RoomSpec) {
        std::sync::Arc::make_mut(&mut self.0)[index] = room;
    }

    /// The rooms, owned: moved out when no clone shares them, copied otherwise.
    pub fn into_vec(self) -> Vec<RoomSpec> {
        std::sync::Arc::unwrap_or_clone(self.0)
    }
}

impl std::ops::Deref for SharedRooms {
    type Target = Vec<RoomSpec>;

    fn deref(&self) -> &Vec<RoomSpec> {
        &self.0
    }
}

impl IntoIterator for SharedRooms {
    type Item = RoomSpec;
    type IntoIter = std::vec::IntoIter<RoomSpec>;

    fn into_iter(self) -> Self::IntoIter {
        self.into_vec().into_iter()
    }
}

impl<'a> IntoIterator for &'a SharedRooms {
    type Item = &'a RoomSpec;
    type IntoIter = std::slice::Iter<'a, RoomSpec>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

/// The session's world of rooms: an authored catalog, and the room sources
/// that resolve addresses the catalog does not list.
///
/// [`RoomSet::resolve`] is the one road from an address to a definition. A
/// finite catalog keeps local indices for catalog-only questions (routes
/// over authored rooms, layout warnings); no live identity depends on them.
#[derive(Component, Clone, Debug)]
pub struct RoomSet {
    /// The authored catalog, read-only: a room changes only through
    /// [`RoomSet::edit_room`], which keeps its id, so the id index and the
    /// exits stay the catalog's.
    ///
    /// Shared between clones: see [`SharedRooms`]. Read through
    /// [`RoomSet::rooms`].
    pub(crate) rooms: SharedRooms,
    /// The catalog rooms of named anchors. An ambiguous anchor has no room.
    pub(crate) anchor_rooms: std::sync::Arc<std::sync::OnceLock<std::collections::BTreeMap<String, Option<String>>>>,
    /// Where the catalog authors each placement: its room's index, and its
    /// index in that room. Read through [`RoomSet::placement`].
    pub(crate) placements: std::sync::Arc<std::sync::OnceLock<std::collections::HashMap<String, (usize, usize)>>>,
    /// Each catalog room's exits, by catalog index: every authored link that
    /// starts in it, including links to addresses a source resolves.
    pub(crate) exits: std::sync::Arc<Vec<Vec<RoomExit>>>,
    /// Catalog index by authored id.
    pub(crate) by_id: std::sync::Arc<std::collections::HashMap<String, usize>>,
    /// The game's room sources, by address domain.
    pub(crate) sources: RoomSources,
    /// Which room a session activates into, read through
    /// [`RoomSet::activation_definition`] and written through
    /// [`RoomSet::set_activation`] / [`RoomSet::set_activation_by_id`].
    ///
    /// ⛔ A PREPARED FACT, NOT A LIVE ONE. Which definition a live room
    /// instantiates is that room's own [`LiveRoomDefinition`], on its root:
    /// two live rooms can instantiate two definitions (OW1 cut 5e). This
    /// field is read only when a session activates, and hot reload
    /// normalizes it to the room it reloads from (it is not `start`).
    pub(crate) activation: Activation,
    pub(crate) explicit_opening: bool,
    /// Index of the catalog room the player starts in on a fresh sandbox,
    /// read through [`RoomSet::start`] and written through
    /// [`RoomSet::set_start_by_id`].
    pub(crate) start: usize,
    /// The live room the session's next publication mints (OW1 cut 5a).
    ///
    /// One counter for the session, not one per live room root. A root that
    /// advanced its own instance would mint #1 while another root already is
    /// #1, and two live rooms would share an identity. It only moves forward,
    /// so a retired live room's identity is never reused. Read through
    /// [`RoomSet::next_live_room`], moved by [`RoomSet::mint_live_room`].
    pub(crate) next_live_room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    /// How many definitions this set (or a clone) resolved are alive: see
    /// [`RoomSet::resolved_alive`]. Not simulation state.
    pub(crate) minted: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

/// The room a set activates into: a catalog room, read from the current
/// catalog, or a room a source resolved.
#[derive(Clone, Debug)]
pub(crate) enum Activation {
    Catalog(usize),
    Resolved(LiveRoomDefinition),
}

/// The definition of THE live room: [`SoleLiveRoom`]'s twin for the room set.
///
/// ⚠ **THE ONE-LIVE-ROOM READ, NAMED AS THE DEBT IT IS.** Its root half is a
/// `Single`, so the system does not run while two rooms are live. That is
/// right for a reader that has not said WHICH room it means. A reader with a
/// subject reads the subject's root's [`LiveRoomDefinition`] and asks
/// [`RoomSet::spec`] (OW1 cut 5e).
///
/// [`SoleLiveRoom`]: ambition_platformer2d_shared_tangle::lifecycle::SoleLiveRoom
#[derive(bevy_ecs::system::SystemParam)]
pub struct SoleLiveRoomSpec<'w, 's> {
    rooms: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<'w, 's, RoomSet>,
    live: ambition_platformer2d_shared_tangle::lifecycle::SoleLiveRoom<'w, 's, LiveRoomDefinition>,
}

impl SoleLiveRoomSpec<'_, '_> {
    /// The live room's definition.
    pub fn spec(&self) -> &RoomSpec {
        self.live.spec()
    }

    /// Which definition the live room instantiates.
    pub fn definition(&self) -> &LiveRoomDefinition {
        &self.live
    }

    /// The session's room set.
    pub fn rooms(&self) -> &RoomSet {
        &self.rooms
    }

    /// Whether the live room became another room, or the set was replaced,
    /// since this system last ran.
    pub fn is_changed(&self) -> bool {
        use bevy_ecs::change_detection::DetectChanges;
        self.live.is_changed() || self.rooms.is_changed()
    }
}

/// The definition of the live room an entity is in: the reader WITH a
/// subject, where [`SoleLiveRoomSpec`] is the reader without one.
///
/// The entity's live room comes from [`LiveRooms::of`]: its
/// `InRoomInstance` stamp, its root identity, or the sole live room.
/// The definition is on that room's root. So two live rooms answer for each
/// body, and one live room answers as the sole read did (OW1 cut 6a).
///
/// [`LiveRooms::of`]: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms::of
#[derive(bevy_ecs::system::SystemParam)]
pub struct LiveRoomSpecs<'w, 's> {
    rooms: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<'w, 's, RoomSet>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms<'w, 's>,
    roots: bevy_ecs::system::Query<
        'w,
        's,
        (
            &'static ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
            &'static LiveRoomDefinition,
        ),
        bevy_ecs::query::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
}

impl<'w, 's> LiveRoomSpecs<'w, 's> {
    /// Whether some live room has the definition `id`.
    pub fn is_live(&self, id: &str) -> bool {
        self.roots.iter().any(|(_, definition)| definition.spec().id == id)
    }

    /// A traveler can approach an edge to leave. A route inside the room
    /// cannot jump through that edge or walk off it to a lower floor.
    pub fn edge_barriers(
        &self,
        room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    ) -> Vec<ambition_platformer2d_core::Aabb> {
        self.definition_in(room).into_iter()
            .flat_map(|definition| &definition.spec().loading_zones)
            .filter(|zone| zone.activation == super::LoadingZoneActivation::EdgeExit)
            .map(|zone| zone.aabb)
            .collect()
    }

    /// Whether the session's room set was replaced since this system last ran.
    pub fn set_is_changed(&self) -> bool {
        use bevy_ecs::change_detection::DetectChanges;
        self.rooms.is_changed()
    }

    /// Which definition the live room `entity` is in instantiates. `None`
    /// when its live room cannot be told or has no definition seated.
    pub fn definition_of(&self, entity: bevy_ecs::entity::Entity) -> Option<&LiveRoomDefinition> {
        let room = self.live.of(entity)?;
        self.definition_in(room)
    }

    /// The authored spec of the live room `entity` is in. `None` when
    /// [`Self::definition_of`] is `None`.
    pub fn spec_of(&self, entity: bevy_ecs::entity::Entity) -> Option<&RoomSpec> {
        self.definition_of(entity).map(LiveRoomDefinition::spec)
    }

    /// Read the specs for a batch of subjects. Reuse the lookup while the
    /// subjects are in the same live room.
    pub fn specs_for_subjects<'a>(&'a self) -> impl FnMut(
        bevy_ecs::entity::Entity,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    ) -> Option<&'a RoomSpec> + use<'a, 'w, 's> {
        let mut previous_room = None;
        let mut spec = None;
        move |entity, stamp| {
            let room = stamp.map(|stamp| stamp.0).or_else(|| self.live.of(entity));
            if room != previous_room {
                previous_room = room;
                spec = room
                    .and_then(|room| self.definition_in(room))
                    .map(LiveRoomDefinition::spec);
            }
            spec
        }
    }

    /// The session's room set.
    pub fn rooms(&self) -> &RoomSet {
        &self.rooms
    }

    /// How far `at` is from the middle of the nearest door that `body`
    /// overlaps in the live room of `entity`, or `None` when it is in no
    /// door. A door is a [`LoadingZoneActivation::Door`] zone: the kind a
    /// press opens.
    ///
    /// One press can be for a door or for a body to talk to. The nearer of
    /// the two takes it, and both the door and the conversation ask this
    /// distance, so the two cannot both take one press.
    ///
    /// Measured by [`door_distance`], which the door's own transition asks too.
    pub fn nearest_door_under(
        &self,
        entity: bevy_ecs::entity::Entity,
        body: ae::Aabb,
        at: ae::Vec2,
    ) -> Option<f32> {
        self.nearest_door_zone_under(entity, body, at).map(|(_, distance)| distance)
    }

    /// [`Self::nearest_door_under`], naming the door's zone too.
    pub fn nearest_door_zone_under(
        &self,
        entity: bevy_ecs::entity::Entity,
        body: ae::Aabb,
        at: ae::Vec2,
    ) -> Option<(&LoadingZone, f32)> {
        use ae::AabbExt as _;
        self.spec_of(entity)?
            .loading_zones
            .iter()
            .filter(|zone| {
                matches!(zone.activation, LoadingZoneActivation::Door) && body.strict_intersects(zone.aabb)
            })
            .map(|zone| (zone, door_distance(zone.aabb, at)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Which live room an entity is in, by the rule every reader here uses.
    pub fn live(&self) -> &ambition_platformer2d_shared_tangle::lifecycle::LiveRooms<'_, '_> {
        &self.live
    }

    /// Every live room and the spec it instantiates.
    pub fn live_specs(&self) -> Vec<(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, &RoomSpec)> {
        self.roots
            .iter()
            .map(|(live, definition)| (*live, definition.spec()))
            .collect()
    }

    /// Which definition live room `room` instantiates. `None` when no live
    /// room is `room`.
    pub fn definition_in(
        &self,
        room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    ) -> Option<&LiveRoomDefinition> {
        self.roots
            .iter()
            .find(|(live, _)| **live == room)
            .map(|(_, definition)| definition)
    }

    /// The room a crossing leaves: the live room its subject was recorded in
    /// (OW1 cut 6b). A crossing with no subject, or a subject in no live
    /// room, leaves the sole live room, and there is none when two are live.
    pub fn left_by(
        &self,
        subject: Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId>,
    ) -> Option<&LiveRoomDefinition> {
        self.definition_named(subject.and_then(|subject| subject.room))
    }

    /// Which definition live room `room` instantiates; with no room named,
    /// the sole live room's, and none when two are live.
    pub fn definition_named(
        &self,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> Option<&LiveRoomDefinition> {
        match room {
            Some(room) => self.definition_in(room),
            None => self.roots.single().ok().map(|(_, definition)| definition),
        }
    }

    /// The definition every live room instantiates, one per live room.
    pub fn live_definitions(&self) -> impl Iterator<Item = &LiveRoomDefinition> + '_ {
        self.live_rooms().map(|(_, definition)| definition)
    }

    /// Every live room, and the definition it instantiates.
    pub fn live_rooms(
        &self,
    ) -> impl Iterator<Item = (ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, &LiveRoomDefinition)> + '_
    {
        self.roots.iter().map(|(live, definition)| (*live, definition))
    }

    /// Whether the room set was replaced since this system last ran.
    pub fn is_changed(&self) -> bool {
        use bevy_ecs::change_detection::DetectChanges;
        self.rooms.is_changed()
    }
}

/// The live room of the primary seat and the definition it instantiates: the
/// reader for presentation that has one viewer, such as the map and the
/// developer HUD.
///
/// The room is [`PrimaryLiveRoom`]: the room of the primary body, and with no
/// primary body, the sole live room. So two live rooms answer with the
/// primary body's room, where [`SoleLiveRoomSpec`] answers with none.
///
/// [`PrimaryLiveRoom`]: ambition_platformer2d_shared_tangle::body::PrimaryLiveRoom
#[derive(bevy_ecs::system::SystemParam)]
pub struct PrimaryLiveRoomSpec<'w, 's> {
    specs: LiveRoomSpecs<'w, 's>,
    primary: ambition_platformer2d_shared_tangle::body::PrimaryLiveRoom<'w, 's>,
}

impl PrimaryLiveRoomSpec<'_, '_> {
    /// The live room of the primary seat. `None` when no room can be told.
    pub fn room(&self) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
        self.primary.get()
    }

    /// The definition the primary seat's live room instantiates.
    pub fn definition(&self) -> Option<&LiveRoomDefinition> {
        self.room().and_then(|room| self.specs.definition_in(room))
    }

    /// The authored spec of the primary seat's live room.
    pub fn spec(&self) -> Option<&RoomSpec> {
        self.definition().map(LiveRoomDefinition::spec)
    }

    /// The session's room set.
    pub fn rooms(&self) -> &RoomSet {
        self.specs.rooms()
    }

    /// Whether the room set was replaced since this system last ran. A
    /// crossing of the primary body changes no resource, so a reader that
    /// skips work keeps the room it last showed.
    pub fn is_changed(&self) -> bool {
        self.specs.is_changed()
    }
}

/// [`LiveRoomSpecs::left_by`] at an exclusive-world boundary: the definition
/// of the live room a crossing by `subject` leaves.
pub fn live_room_definition_left_by<'w>(
    world: &'w bevy_ecs::world::World,
    subject: Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId>,
) -> Option<&'w LiveRoomDefinition> {
    live_room_definition_in(world, subject.and_then(|subject| subject.room))
}

/// Which definition live room `room` instantiates, at an exclusive-world
/// boundary. With no room named, the sole live room's, and none when two
/// are live.
pub fn live_room_definition_in(
    world: &bevy_ecs::world::World,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
) -> Option<&LiveRoomDefinition> {
    let Some(room) = room else {
        return sole_live_room_definition(world);
    };
    let mut roots = world.try_query_filtered::<
        (
            &ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
            &LiveRoomDefinition,
        ),
        bevy_ecs::query::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >()?;
    roots
        .iter(world)
        .find(|(live, _)| **live == room)
        .map(|(_, definition)| definition)
}

/// The live room that instantiates the room `id`, at an exclusive-world
/// boundary. A room has at most one live room (`DefinitionAlreadyLive`), so
/// the answer is unique. `None` when no live room stands in `id`.
///
/// The keyed read for a question about a named room: with one live room it is
/// [`sole_live_room_definition`]'s answer when that room is `id`, and with two
/// it still answers.
pub fn live_room_standing_in(
    world: &bevy_ecs::world::World,
    id: &str,
) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
    let definition = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<RoomSet>(world)?
        .definition_by_id(id)?;
    let mut roots = world.try_query_filtered::<
        (
            &ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
            &LiveRoomDefinition,
        ),
        bevy_ecs::query::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >()?;
    roots
        .iter(world)
        .find(|(_, live)| **live == definition)
        .map(|(instance, _)| *instance)
}

/// The ids of the rooms every live room instantiates, in instance order, at an
/// exclusive-world boundary.
pub fn live_room_ids(world: &bevy_ecs::world::World) -> Vec<String> {
    let Some(mut roots) = world.try_query_filtered::<
        (
            &ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
            &LiveRoomDefinition,
        ),
        bevy_ecs::query::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >() else {
        return Vec::new();
    };
    let mut live: Vec<_> = roots.iter(world).map(|(instance, definition)| (*instance, definition.id().to_string())).collect();
    live.sort_by_key(|(instance, _)| *instance);
    live.into_iter().map(|(_, id)| id).collect()
}

/// The sole live room's definition, at an exclusive-world boundary. `None`
/// with no live session, no live room, or two live rooms. The same debt as
/// [`SoleLiveRoomSpec`].
pub fn sole_live_room_definition(world: &bevy_ecs::world::World) -> Option<&LiveRoomDefinition> {
    ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<LiveRoomDefinition>(
        world,
    )
}

/// The spec of the live room `entity` is in, at an exclusive-world boundary:
/// its `InRoomInstance` stamp or its root identity. An entity with neither
/// is in the sole live room, and in none when two are live.
pub fn live_room_spec_of(world: &bevy_ecs::world::World, entity: bevy_ecs::entity::Entity) -> Option<&RoomSpec> {
    use ambition_platformer2d_shared_tangle::lifecycle::{
        InRoomInstance, LiveRoomInstance, RoomInstanceRoot, live_room_of,
    };
    let root = world.get::<LiveRoomInstance>(entity)
        .filter(|_| world.get::<RoomInstanceRoot>(entity).is_some());
    let room = live_room_of(world.get::<InRoomInstance>(entity), root);
    live_room_definition_in(world, room).map(LiveRoomDefinition::spec)
}

/// The sole live room's spec, at an exclusive-world boundary. See
/// [`sole_live_room_definition`].
pub fn sole_live_room_spec(world: &bevy_ecs::world::World) -> Option<&RoomSpec> {
    sole_live_room_definition(world).map(LiveRoomDefinition::spec)
}

/// Put `rooms` on the session root and seat its activation room as the
/// definition of the sole live room, creating either root when absent. The
/// one road for a direct host or a fixture: a set with no live room seated
/// answers no "which room is this" question.
pub fn insert_room_set(world: &mut bevy_ecs::world::World, rooms: RoomSet) -> bevy_ecs::entity::Entity {
    let definition = rooms.activation_definition();
    let root = ambition_platformer2d_shared_tangle::lifecycle::insert_session_world_component(world, rooms);
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(world, definition);
    root
}

/// The catalog room at `index` of the session's room set, for a direct host
/// or a fixture. `None` with no room set or no room at that index.
pub fn session_catalog_definition(world: &bevy_ecs::world::World, index: usize) -> Option<LiveRoomDefinition> {
    ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<RoomSet>(world)?.definition(index)
}

/// Seat each live room root on the session set's current definition of its
/// room, as the publication that replaces a set does. For a direct host or a
/// fixture that rewrote the set in place: a live root keeps the version it
/// was built from until it is reseated.
pub fn reseat_live_rooms(world: &mut bevy_ecs::world::World) {
    let Some(rooms) = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<RoomSet>(world).cloned()
    else {
        return;
    };
    let Some(mut roots) = world.try_query_filtered::<
        (bevy_ecs::entity::Entity, &LiveRoomDefinition),
        bevy_ecs::query::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >() else {
        return;
    };
    let seated: Vec<_> = roots
        .iter(world)
        .filter_map(|(root, definition)| Some((root, rooms.definition_by_id(definition.id())?)))
        .collect();
    for (root, definition) in seated {
        world.entity_mut(root).insert(definition);
    }
}

/// Seat the sole live room as the session's room with this authored id, for
/// a direct host or a fixture. `None` when the session has no room set or no
/// room with that id; nothing is written then.
pub fn seat_sole_live_room_by_id(
    world: &mut bevy_ecs::world::World,
    id: &str,
) -> Option<LiveRoomDefinition> {
    let definition =
        ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<RoomSet>(world)?
            .definition_by_id(id)?;
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(world, definition.clone());
    Some(definition)
}

#[cfg(test)]
mod live_room_lookup_tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{
        InRoomInstance, LiveRoomInstance, sole_live_room_entity, spawn_live_room,
    };

    #[test]
    fn room_roots_resolve_their_own_specs_through_both_readers() {
        let mut world = bevy_ecs::world::World::new();
        let room = |id| RoomSpec::new(
            id,
            ae::World::new(id, ae::Vec2::splat(1000.0), ae::Vec2::ZERO, Vec::new()),
        );
        insert_room_set(&mut world, RoomSet::from_parts_or_panic(
            "first", vec![room("first"), room("second")], Vec::new(),
        ));
        let first = LiveRoomInstance::ACTIVATION;
        let first_root = sole_live_room_entity(&world).expect("the first room is live");
        let second = first.next();
        let second_definition = session_catalog_definition(&world, 1).expect("the set has a second room");
        let second_root = spawn_live_room(&mut world, second, second_definition);
        let first_resident = world.spawn(InRoomInstance(first)).id();
        let second_resident = world.spawn(InRoomInstance(second)).id();
        let unscoped = world.spawn_empty().id();
        let cases = [
            (first_root, "first"), (second_root, "second"),
            (first_resident, "first"), (second_resident, "second"),
        ];
        let mut state = bevy_ecs::system::SystemState::<LiveRoomSpecs>::new(&mut world);
        let specs = state.get(&world).expect("the room queries are valid");
        for (entity, expected) in cases {
            assert_eq!(specs.spec_of(entity).map(|spec| spec.id.as_str()), Some(expected));
            assert_eq!(live_room_spec_of(&world, entity).map(|spec| spec.id.as_str()), Some(expected));
        }
        assert!(specs.spec_of(unscoped).is_none());
        assert!(live_room_spec_of(&world, unscoped).is_none());
    }
}

/// How far `at` is from the middle of the door `door`: the press's one
/// measure, asked by the conversation, the prompt and the door's transition,
/// so a press cannot be refused by both a door and a body to talk to.
///
/// ⛔ THE MIDDLE IS THE DOOR'S LONG AXIS, NOT ITS CENTRE POINT. A door is
/// as tall as what walks through it, and a jungle arch is 146 px tall: its
/// centre stood 49 px above the feet of a traveller in its opening, so a
/// ranger 33 px away won every press made from inside the arch, which
/// never fired (`the_jungles_arches_chain_along_the_trail`). Measured to
/// the axis, a body inside a door is as far from it as it is off its
/// middle across it, whatever the door's height or the room's gravity.
pub fn door_distance(door: ae::Aabb, at: ae::Vec2) -> f32 {
    use ae::AabbExt as _;
    let (center, half) = (door.center(), door.half_size());
    let along = if half.y >= half.x {
        ae::Vec2::new(center.x, at.y.clamp(center.y - half.y, center.y + half.y))
    } else {
        ae::Vec2::new(at.x.clamp(center.x - half.x, center.x + half.x), center.y)
    };
    along.distance(at)
}

#[cfg(test)]
mod settled_on_ground_tests {
    use super::*;
    use ae::AabbExt;

    /// A room 400 wide and 300 tall, with a floor whose top is at 250.
    fn room(mut blocks: Vec<ae::Block>) -> RoomSpec {
        blocks.push(ae::Block::solid(
            "floor",
            ae::Vec2::new(0.0, 250.0),
            ae::Vec2::new(400.0, 50.0),
        ));
        RoomSpec::new(
            "fixture",
            ae::World::new("fixture", ae::Vec2::new(400.0, 300.0), ae::Vec2::ZERO, blocks),
        )
    }

    /// A box 28 wide and 28 tall with its feet at `feet`.
    fn placed(x: f32, feet: f32) -> ae::Aabb {
        ae::aabb_from_min_size(ae::Vec2::new(x, feet - 28.0), ae::Vec2::new(28.0, 28.0))
    }

    fn feet(body: ae::Aabb) -> f32 {
        body.bottom()
    }

    #[test]
    fn a_box_above_the_floor_is_moved_down_to_it() {
        let settled = room(Vec::new()).settled_on_ground(placed(100.0, 214.0)).expect("a floor is under it");
        assert_eq!(feet(settled), 250.0);
        assert_eq!(settled.left(), 100.0, "it moves down only");
    }

    #[test]
    fn a_box_on_the_floor_stays_where_it_is() {
        let body = placed(100.0, 250.0);
        assert_eq!(room(Vec::new()).settled_on_ground(body), Some(body));
    }

    #[test]
    fn the_first_surface_under_the_box_holds_it() {
        let step = ae::Block::solid("step", ae::Vec2::new(110.0, 200.0), ae::Vec2::new(60.0, 50.0));
        let ledge = ae::Block::one_way("ledge", ae::Vec2::new(200.0, 150.0), ae::Vec2::new(60.0, 8.0));
        let room = room(vec![step, ledge]);
        // Half of the box is over the step: the step holds it.
        assert_eq!(feet(room.settled_on_ground(placed(100.0, 120.0)).unwrap()), 200.0);
        // A platform that a body lands on from above holds it also.
        assert_eq!(feet(room.settled_on_ground(placed(210.0, 120.0)).unwrap()), 150.0);
        // A box under that platform does not go up to it.
        assert_eq!(feet(room.settled_on_ground(placed(210.0, 230.0)).unwrap()), 250.0);
    }

    /// Measured 2026-10-08 in `basement_enemies`: five of its eight enemies
    /// were placed 6 to 15 px in a platform. Three were pushed out on the
    /// first tick, and two fell through the platform to the floor, 116 px.
    #[test]
    fn a_box_with_its_feet_in_a_surface_is_moved_up_onto_it() {
        let ledge = ae::Block::one_way("ledge", ae::Vec2::new(90.0, 150.0), ae::Vec2::new(200.0, 8.0));
        let low_roof = ae::Block::solid("roof", ae::Vec2::new(200.0, 110.0), ae::Vec2::new(90.0, 20.0));
        let room = room(vec![ledge, low_roof]);
        assert_eq!(feet(room.settled_on_ground(placed(100.0, 161.0)).unwrap()), 150.0, "11 px in the ledge");
        assert_eq!(feet(room.settled_on_ground(placed(100.0, 256.0)).unwrap()), 250.0, "6 px in the floor");
        assert_eq!(
            room.settled_on_ground(placed(100.0, 170.0)),
            None,
            "more than half of the box is under the top of the ledge"
        );
        assert_eq!(
            room.settled_on_ground(placed(210.0, 161.0)),
            None,
            "the place on top of the ledge is in the roof (130 to 150 is 20 px, the box is 28)"
        );
    }

    #[test]
    fn a_moving_platform_holds_the_box_where_the_platform_starts() {
        let mut room = room(Vec::new());
        let platform = crate::platforms::MovingPlatformState::from_authored(
            ae::Vec2::new(100.0, 180.0),
            ae::Vec2::new(64.0, 12.0),
            80.0,
            40.0,
        );
        let top = platform.aabb().top();
        let over_it = platform.aabb().center().x - 14.0;
        room.moving_platforms.push(platform);
        assert!(top < 250.0, "premise: the platform is above the floor ({top})");
        assert_eq!(feet(room.settled_on_ground(placed(over_it, top - 30.0)).unwrap()), top);
    }

    #[test]
    fn the_room_has_no_answer_over_a_pit_in_a_wall_or_in_a_gravity_zone() {
        let pit = RoomSpec::new(
            "pit",
            ae::World::new("pit", ae::Vec2::new(400.0, 300.0), ae::Vec2::ZERO, Vec::new()),
        );
        assert_eq!(pit.settled_on_ground(placed(100.0, 100.0)), None, "nothing is under it");

        // The wall's top is at 60, above the centre (86) of the box.
        let wall = ae::Block::solid("wall", ae::Vec2::new(90.0, 60.0), ae::Vec2::new(60.0, 60.0));
        assert_eq!(room(vec![wall]).settled_on_ground(placed(100.0, 100.0)), None, "it starts in a wall");

        let mut lifted = room(Vec::new());
        lifted.gravity_zones.push(crate::rooms::GravityZoneSpec {
            id: "zone".to_string(),
            name: "zone".to_string(),
            center: ae::Vec2::new(110.0, 100.0),
            half_extent: ae::Vec2::new(40.0, 40.0),
            dir: ae::Vec2::new(0.0, -1.0),
            oscillate_amplitude: 0.0,
            oscillate_freq: 0.0,
        });
        assert_eq!(lifted.settled_on_ground(placed(100.0, 100.0)), None, "down is the zone's to state");
        assert_eq!(feet(lifted.settled_on_ground(placed(300.0, 100.0)).unwrap()), 250.0, "outside the zone");
    }
}
