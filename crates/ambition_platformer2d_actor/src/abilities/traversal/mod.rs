//! Authored-world traversal that shares the `abilities/` directory name and
//! nothing else. See the parent module for why these stayed.

/// The authored flyline a MOVE fires: a wire, a winch, and a pendulum.
/// ⛔ NOT beside [`teleport`] in behaviour — it picks no destination and moves
/// nothing; the kernel's `integrate_wire_clusters` owns every pixel of it.
pub mod flyline;
/// The authored teleport a MOVE fires, with the ledge assist a recovery needs.
/// Its destination rule, `blink_target`, is the core's
/// (`ambition_platformer2d_core::movement`), which a held blink asks too.
pub mod teleport;
pub mod trapdoor;
