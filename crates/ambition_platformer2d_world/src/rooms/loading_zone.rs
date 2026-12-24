//! Loading zones — activation rules + readiness.

use ambition_platformer2d_core as ae;

/// How a loading zone should be activated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LoadingZoneActivation {
    /// Walk-off-the-edge transition. Validator requires the zone to
    /// touch a level edge so the player physically walks off the
    /// screen into it. Arrival on the target side is 92px inset
    /// from the matching edge.
    EdgeExit,
    /// Interact-to-enter door. Doesn't require an edge; the player
    /// presses Interact while overlapping the zone to fire the
    /// transition. Arrival on the target side is centered on the
    /// target zone, bottom-26px.
    Door,
    /// Walk-into-the-zone trigger. Like `EdgeExit` (overlap = fire)
    /// but NOT required to touch a level edge — used for portals
    /// and other mid-room walk-through transitions where the
    /// player just steps inside the rectangle and the transition
    /// fires. Arrival uses the same centered-bottom rule as `Door`.
    Walk,
}

impl LoadingZoneActivation {
    /// Canonical parser for authored activation strings. Returns `None` for an
    /// unsupported token so validation can report it instead of guessing a
    /// fallback. Matching is case-insensitive for all variants.
    pub fn from_authored(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "door" => Some(Self::Door),
            "edgeexit" => Some(Self::EdgeExit),
            "walk" => Some(Self::Walk),
            _ => None,
        }
    }

    /// Every spelling an author may write, for a message that can name them.
    pub const AUTHORED_SPELLINGS: &'static [&'static str] = &["Door", "EdgeExit", "Walk"];

    pub fn label(self) -> &'static str {
        match self {
            Self::EdgeExit => "edge exit",
            Self::Door => "door",
            Self::Walk => "walk",
        }
    }
}

/// The zone id prefix that marks a secret way: the room draws no picture or
/// nameplate for it, and the map shows the room behind it only once visited.
/// Both sides of a secret way carry it.
pub const SECRET_ZONE_PREFIX: &str = "secret_";

/// The authored appearance of one loading zone. Discovery remains separate.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LoadingZonePresentation {
    #[default]
    Default,
    /// The scene supplies the picture. Draw no marker or nameplate.
    SceneArt,
    /// The scene supplies the label. Draw the marker with its animation.
    SceneLabel,
    /// The scene supplies the label and selects a door skin.
    SceneDoor { skin: String },
    /// The scene goes on through the zone (a corridor, a stair across a
    /// room's edge): no marker or nameplate, and a body that arrives through
    /// it arrives with no flash and no burst. The edge's two sides each carry
    /// it.
    Continuous,
    /// The line where the world goes on at another scale (the top of a
    /// country's sky, under the space over it): no marker or nameplate. The
    /// room changes under its cover, and a body keeps its place along the
    /// opening as a share of the opening's width. The edge's two sides each
    /// carry it. Only a body that flies goes up through one.
    Boundary,
}

/// A zone whose id starts with this is a byway: open as any other, and not
/// the road a traveler takes while another is as short (a climb over a ridge,
/// a forest beside the public road).
pub const BYWAY_ZONE_PREFIX: &str = "byway_";

/// A zone whose id starts with this leads nowhere on purpose: a body that a
/// scene sends out through it leaves the scene there (`actor.group_exit`).
pub const WAY_OUT_ZONE_PREFIX: &str = "way_out_";

/// A side of a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomSide {
    Left,
    Right,
}

/// A non-colliding rectangular trigger that swaps the active room.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LoadingZone {
    #[serde(default)]
    pub presentation: LoadingZonePresentation,
    pub id: String,
    pub name: String,
    pub activation: LoadingZoneActivation,
    pub aabb: ae::Aabb,
}

impl LoadingZone {
    pub fn shows_marker(&self) -> bool {
        !matches!(
            self.presentation,
            LoadingZonePresentation::SceneArt | LoadingZonePresentation::Continuous | LoadingZonePresentation::Boundary
        ) && !self.is_secret()
    }

    pub fn shows_label(&self) -> bool {
        self.presentation == LoadingZonePresentation::Default && !self.is_secret()
    }

    pub fn door_skin(&self) -> Option<&str> {
        match &self.presentation {
            LoadingZonePresentation::SceneDoor { skin } => Some(skin),
            _ => None,
        }
    }

    /// Whether the body's path reaches this opening. The body's center
    /// need not enter it: an opening can stand at the edge of the room.
    pub fn reached_by(&self, body: ae::Aabb, delta: ae::Vec2) -> bool {
        use ae::AabbExt;
        ae::cast::aabb_path_contacts(body.center(), body.half_size(), delta, self.aabb)
    }

    /// Whether the body's path goes through this opening of a room `width`
    /// wide. The room's side is a line where the scene goes on through a side
    /// exit ([`LoadingZonePresentation::Continuous`]): a body belongs to the
    /// room that its center is in, so it leaves when its center passes the
    /// side. Any other opening is entered on contact ([`Self::reached_by`]).
    pub fn entered_by(&self, width: f32, body: ae::Aabb, delta: ae::Vec2) -> bool {
        self.reached_by(body, delta) && self.passed_by(width, body)
    }

    /// Whether `body` is far enough to go through, for an opening that it
    /// already touches: always, but for a side exit that the scene goes on
    /// through.
    pub fn passed_by(&self, width: f32, body: ae::Aabb) -> bool {
        use ae::AabbExt;
        match self.continuing_side(width) {
            Some(RoomSide::Left) => body.center().x < 0.0,
            Some(RoomSide::Right) => body.center().x > width,
            None => true,
        }
    }

    /// The side of a room `width` wide that this exit stands at, when the
    /// scene goes on through it.
    pub fn continuing_side(&self, width: f32) -> Option<RoomSide> {
        use ae::AabbExt;
        if self.presentation != LoadingZonePresentation::Continuous || !self.is_side_exit() {
            None
        } else if self.aabb.left() <= 0.0 {
            Some(RoomSide::Left)
        } else if self.aabb.right() >= width {
            Some(RoomSide::Right)
        } else {
            None
        }
    }

    /// A secret way ([`SECRET_ZONE_PREFIX`]).
    pub fn is_secret(&self) -> bool {
        self.id.starts_with(SECRET_ZONE_PREFIX)
    }

    pub fn is_ready(&self, wants_interact: bool) -> bool {
        match self.activation {
            LoadingZoneActivation::EdgeExit | LoadingZoneActivation::Walk => true,
            LoadingZoneActivation::Door => wants_interact,
        }
    }

    pub fn hint(&self, _flying: bool) -> String {
        match self.activation {
            LoadingZoneActivation::EdgeExit | LoadingZoneActivation::Walk => {
                format!("{}: {}", self.activation.label(), self.name)
            }
            LoadingZoneActivation::Door => {
                format!(
                    "{}: {} (Interact / double-tap or hold up)",
                    self.activation.label(),
                    self.name
                )
            }
        }
    }
}
