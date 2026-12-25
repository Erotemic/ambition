//! Runtime dialogue option data consumed by the UI view model.
//!
//! Authored dialogue lives in game-owned Yarn content.

/// Option emitted by Yarn `PresentOptions` in the UI renderer's runtime shape.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DialogChoice {
    pub label: String,
    /// Compatibility field; Yarn dispatches through `DialogState.yarn_option_ids`.
    pub next_node: Option<usize>,
    /// Compatibility field; Yarn carries aside text inline.
    pub note: Option<String>,
    /// Compatibility field; Yarn reports closure via `DialogueCompleted`.
    pub close_after: bool,
    /// The option is the story's intended choice: its Yarn line carries the
    /// `#route` tag (story mechanics SM22). A dev playthrough and a test take
    /// it from here, so the route lives in the dialogue, not in test code.
    /// The player is not shown it and is never held to it.
    pub route: bool,
}

/// The Yarn tag that marks the intended choice of an option group.
pub const ROUTE_TAG: &str = "route";

/// Does a line's metadata carry [`ROUTE_TAG`]?
pub fn tagged_route(metadata: &[String]) -> bool {
    metadata.iter().any(|tag| tag.trim_start_matches('#') == ROUTE_TAG)
}
