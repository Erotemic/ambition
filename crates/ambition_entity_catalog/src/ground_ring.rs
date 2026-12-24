//! The outline of the rings that open on the floor under a character.

/// The outline a character's ground rings have. A look: no rule reads it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
pub enum RingShape {
    #[default]
    Round,
    /// The Gate Authority's mark, with its point away from the viewer.
    Triangle,
    /// A cell of a honeycomb.
    Hexagon,
}
