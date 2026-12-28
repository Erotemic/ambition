//! Room graph and authored room IR.

use ambition_platformer2d_core as ae;
use bevy_ecs::prelude::{Component, Message};

mod admission;
pub mod binding;
#[cfg(test)]
mod binding_tests;
mod camera;
mod definition;
mod entries;
mod door_lock;
pub mod fires;
mod gate_network;
mod gate_portal;
mod shutter;
mod graph;
mod instantiation;
mod loading_zone;
mod room_graph;
mod room_paint;
mod rollback;
pub mod seed;
pub mod set_pieces;
mod spawn;
mod specs;
mod zone_routes;

pub use binding::RoomBindings;
pub use graph::ZoneWay;
pub use entries::{note_room_entries, require_room_entries, RoomEntries, RoomEntriesNoted, RoomEntriesRef, RoomEntry};
pub use definition::{LiveRoomDefinition, ResolvedRoom, RoomExit, RoomOpening, RoomRefusal, RoomSource, RoomSources};
pub use admission::{CrossingAdmission, JourneyRouting};
pub use camera::*;
pub use door_lock::*;
pub use gate_network::*;
pub use gate_portal::*;
pub use shutter::{retract_room_shutters, ShutterPhase, ShutterTimes, ShutterWrites, ZoneShutters};
pub use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
pub use rollback::register_rollback_state;
pub use fires::{RoomFire, RoomFires};
pub use set_pieces::{RoomSetPieces, SetPiece};
pub use loading_zone::*;
pub use ambition_platformer2d_core::room_metadata::*;
pub use room_graph::*;
pub use room_paint::*;
pub use instantiation::{implementation_digest, ENGINE_GENERATION_DIGEST};
pub use spawn::{arrival_across_a_side, arrival_carried_on, arrival_feet, arrives_where_the_scene_goes_on, body_fits, body_walks_in, walk_in_place, edge_crossing_arrival, edge_seam, open_beside_gates, spawn_near_body, validated_spawn};
pub use specs::*;
pub use zone_routes::{ZoneRoute, ZoneRouteConflict, ZoneRouteRefused, ZoneRouteSet, ZoneRoutes, NO_ZONE_ROUTES};
