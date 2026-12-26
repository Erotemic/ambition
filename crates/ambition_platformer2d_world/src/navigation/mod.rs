//! Platformer navigation: where a body can stand in a room, and how it gets
//! from one place to the next, measured by the movement kernel it really runs.
//!
//! - [`envelope`]: how far and how high one body's jump and walk-off go.
//! - [`surfaces`]: the standing surfaces of a room for a body's size.
//! - [`graph`]: routes over estimated and measured legs between supports.
//! - [`flight`]: the air of a room for a flying body, and the routes of a
//!   flight through it, kept in the room's graph.
//! - [`cache`]: the graphs in use, kept by what each one is a function of.
//!
//! The leg itself and the rule that follows it are in
//! `ambition_platformer2d_core::navigation`, so a brain and the graph use one
//! rule. See `docs/planning/engine/platformer-navigation-and-reachability.md`.

mod approximate;
pub mod cache;
pub mod envelope;
pub mod flight;
pub mod graph;
pub mod surfaces;

pub use cache::{geometry_stamp, GeometryStamps, BuiltNavGraph, NavBand, NavGraphCache, NavGraphKey, NavGraphOrder};
pub use envelope::{ArcSample, EnvelopeProbe, TraversalEnvelope};
pub use flight::{FlightMap, FlightSearch, FLIGHT_CELL};
pub use graph::{DirectWalk, LinkEvidence, NavGraph, NavLink, NavMotion, RefinementWork};
pub use surfaces::{standing_surfaces, GroundMap, NavFrame, StandSurface};
