//! Authored moving platforms: the spec an editor writes, the motion it
//! resolves to, and the runtime state the simulation advances.
//!
//! Moving platforms are ordinary deterministic world geometry. They contribute
//! solid blocks to the collision world each frame, carry riders and ledge
//! contacts by [`MovingPlatformState::last_delta`], and can host a portal face.
//! The authoritative state lives here in the world crate; the Bevy visual is a
//! read-model projection of it.

pub mod drive;
pub mod timetable;
pub mod obstruction;
mod simulation;
pub use simulation::{
    ExternalLiftRiders, ExternalOccupant, MovingPlatformStep, install_moving_platform_simulation, sense_external_lift_riders,
};

use crate::rooms::KinematicPathSpec;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt;

/// Sweep span used when an author places a platform and states no motion.
///
/// The engine owns its defaults, so an empty field has one meaning that does
/// not depend on the adapter.
pub const DEFAULT_SWEEP_DX: f32 = 240.0;
/// Travel speed used when an author states none.
pub const DEFAULT_PLATFORM_SPEED: f32 = 130.0;

/// How an authored platform moves — exactly one motion, decided when the room
/// is authored.
///
/// Motion is one variant, not a set of optional fields with a precedence
/// rule. A precedence rule makes every wrong combination silent, and an author
/// cannot see it from inside LDtk. [`AuthoredPlatformMotion::classify`]
/// refuses ambiguous combinations and names the fields in the message.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum MovingPlatformMotionSpec {
    /// Horizontal ping-pong across `dx` from the authored position. Sign is the
    /// direction the platform first travels.
    Sweep { dx: f32, speed: f32 },
    /// Follow a room-local [`KinematicPathSpec`], which owns its own speed.
    Path { path_id: String },
    /// A wrapping vertical loop — the paternoster / "infinite elevator".
    ///
    /// `dy` works like a sweep's span: magnitude is the shaft, sign is the
    /// direction of travel. World y is down-positive (the LDtk conversion keeps
    /// it), so a descending elevator has a positive `dy`. A loop never
    /// reverses, so a run of them reads as one elevator.
    ///
    /// When anchored, the authored position is a phase within a shared shaft.
    /// `None` anchors the shaft at the platform, which suits a lone lift.
    VerticalLoop {
        dy: f32,
        anchor_y: Option<f32>,
        speed: f32,
    },
    /// A wrapping HORIZONTAL loop, the sideways sibling of
    /// [`Self::VerticalLoop`]: a flock that leaves one side of the room and
    /// comes back in at the other, bobbing as it flies (the Mockingbird's
    /// sharks, fleeing across a sky that never stops).
    ///
    /// `dx` is the lane: magnitude is its length, sign the direction of
    /// travel. Anchored, the authored position is a phase within a shared
    /// lane (`anchor_x` is its left end); `None` starts the lane at the
    /// platform. `bob` is how far it rises and falls about its authored
    /// height, over [`BOB_PERIOD_S`].
    HorizontalLoop {
        dx: f32,
        anchor_x: Option<f32>,
        speed: f32,
        bob: f32,
    },
    /// A lift that waits for a rider: it rests where it was authored until a
    /// body stands on it, then carries it `dy` (negative rises) at `speed`
    /// and, once there, comes back down to rest the way it went. A ride out of
    /// a room through its ceiling: a shark that swoops down for you.
    ///
    /// `called`: a switch drives it instead of a rider. It waits at either
    /// stop and moves only when sent ([`MovingPlatformState::send`]), to the
    /// stop it is not at.
    Lift {
        dy: f32,
        speed: f32,
        #[serde(default)]
        called: bool,
    },
}

/// How long a [`MovingPlatformMotionSpec::HorizontalLoop`] takes to rise and
/// fall once.
pub const BOB_PERIOD_S: f32 = 2.6;

/// The fastest a ONE-WAY platform may climb (px/s). The one-way landing rule
/// compares a body's previous feet with the surface's CURRENT face; a face
/// that rose further than `ONE_WAY_CROSSING_SLOP` in one tick would leave its
/// own rider below it, and the rider would fall through. At 60 Hz the slop
/// (8 px) allows 480 px/s; this keeps a margin.
pub const MAX_ONE_WAY_CLIMB: f32 = 420.0;

/// The motion fields an editor can write on one platform, before they are known
/// to describe a coherent motion.
///
/// This is the adapter-facing shape: an LDtk converter fills in whichever fields
/// the author touched and asks [`Self::classify`] what they mean. Nothing
/// downstream of `classify` can observe an ambiguous platform.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuthoredPlatformMotion {
    pub sweep_dx: Option<f32>,
    pub speed: Option<f32>,
    pub path_id: Option<String>,
    pub loop_dy: Option<f32>,
    pub loop_anchor_y: Option<f32>,
    pub loop_dx: Option<f32>,
    pub loop_anchor_x: Option<f32>,
    pub bob: Option<f32>,
    pub lift_dy: Option<f32>,
    /// A switch sends the lift instead of a rider (`lift_called`).
    pub lift_called: Option<bool>,
}

impl AuthoredPlatformMotion {
    /// Decide which motion these fields describe, or say why they describe none.
    ///
    /// Stating nothing is legal and means a default sweep — an author who drops
    /// a platform into a room gets a platform that moves. Stating two motions is
    /// not legal, because there is no honest way to guess which one was meant.
    pub fn classify(self) -> Result<MovingPlatformMotionSpec, String> {
        let path_id = self.path_id.and_then(|value| {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        });

        let mut authored = Vec::new();
        if self.sweep_dx.is_some() {
            authored.push("sweep_dx");
        }
        if path_id.is_some() {
            authored.push("path_id");
        }
        if self.loop_dy.is_some() {
            authored.push("loop_dy");
        }
        if self.loop_dx.is_some() {
            authored.push("loop_dx");
        }
        if self.lift_dy.is_some() {
            authored.push("lift_dy");
        }
        if authored.len() > 1 {
            return Err(format!(
                "authors {} at once, but a platform has exactly one motion — \
                 keep the field for the motion you want and clear the others",
                authored.join(" and ")
            ));
        }

        if self.loop_anchor_y.is_some() && self.loop_dy.is_none() {
            return Err(
                "authors loop_min_y without loop_dy — the anchor names where a \
                 wrapping shaft starts, so on its own it describes no motion at \
                 all"
                .to_string(),
            );
        }

        if self.loop_anchor_x.is_some() && self.loop_dx.is_none() {
            return Err("authors loop_min_x without loop_dx — the anchor names where a \
                 wrapping lane starts, so on its own it describes no motion at all"
                .to_string());
        }
        if self.lift_called == Some(true) && self.lift_dy.is_none() {
            return Err("authors lift_called without lift_dy — only a lift is sent by a switch".to_string());
        }
        if self.bob.is_some() && self.loop_dx.is_none() {
            return Err("authors bob without loop_dx — only a horizontal loop bobs".to_string());
        }
        if let Some(dx) = self.loop_dx {
            if dx.abs() <= f32::EPSILON {
                return Err("authors loop_dx of zero — a lane with no length never moves; \
                     give it a signed length (positive travels RIGHT) or clear it"
                    .to_string());
            }
            return Ok(MovingPlatformMotionSpec::HorizontalLoop {
                dx,
                anchor_x: self.loop_anchor_x,
                speed: self.speed.unwrap_or(DEFAULT_PLATFORM_SPEED),
                bob: self.bob.unwrap_or(0.0),
            });
        }
        if let Some(dy) = self.lift_dy {
            if dy.abs() <= f32::EPSILON {
                return Err("authors lift_dy of zero — a lift that goes nowhere; give it a \
                     signed rise (negative travels UP) or clear it"
                    .to_string());
            }
            return Ok(MovingPlatformMotionSpec::Lift {
                dy,
                speed: self.speed.unwrap_or(DEFAULT_PLATFORM_SPEED),
                called: self.lift_called.unwrap_or(false),
            });
        }

        if let Some(dy) = self.loop_dy {
            if dy.abs() <= f32::EPSILON {
                return Err(
                    "authors loop_dy of zero — a shaft with no span never moves; \
                     give it a signed height (positive travels DOWN) or clear it"
                        .to_string(),
                );
            }
            return Ok(MovingPlatformMotionSpec::VerticalLoop {
                dy,
                anchor_y: self.loop_anchor_y,
                speed: self.speed.unwrap_or(DEFAULT_PLATFORM_SPEED),
            });
        }

        if let Some(path_id) = path_id {
            // The path owns its speed, so a `speed` written here does nothing.
            if self.speed.is_some() {
                return Err(format!(
                    "follows path '{path_id}' and also authors speed, but a \
                     path carries its own speed — set it on the KinematicPath"
                ));
            }
            return Ok(MovingPlatformMotionSpec::Path { path_id });
        }

        Ok(MovingPlatformMotionSpec::Sweep {
            dx: self.sweep_dx.unwrap_or(DEFAULT_SWEEP_DX),
            speed: self.speed.unwrap_or(DEFAULT_PLATFORM_SPEED),
        })
    }
}

/// An authored moving-platform declaration before path references are resolved.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MovingPlatformSpec {
    pub id: String,
    pub name: String,
    pub start_pos: ae::Vec2,
    pub size: ae::Vec2,
    pub motion: MovingPlatformMotionSpec,
    /// The sheet it is drawn as (a registered prop sheet kind, such as
    /// `burning_flying_shark`); `None` draws the plain platform.
    #[serde(default)]
    pub visual: Option<String>,
    /// A body jumps up through it and lands on top (a shark's back), instead
    /// of striking its underside. Its climb is held to [`MAX_ONE_WAY_CLIMB`].
    #[serde(default)]
    pub one_way: bool,
    /// It is a plank, not a box: a line across its width through its centre,
    /// which may turn ([`PlatformTurn`]). A body stands on it as on any line
    /// (`walkable_lines`), and a portal on it rides it.
    #[serde(default)]
    pub line: Option<PlatformTurn>,
    /// How it meets a body it would overconstrain (crushing C2/C3); `None`
    /// takes the crush policy's word for it, by name or the game's default.
    #[serde(default)]
    pub authority: Option<ae::crush::SurfaceAuthority>,
    /// It takes another form while it waits at a stop.
    #[serde(default)]
    pub stands_up: Option<StandsUp>,
}

/// A platform on a timetable that takes another form at each stop that is
/// long enough, and has its ordinary one again before it leaves: a locomotive
/// that is a robot.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StandsUp {
    /// The start of the ids of the platforms that change together. A body on
    /// any of them is a rider.
    pub group: String,
    /// The rows of its sheet: it stands up, it stands, it folds.
    pub up: String,
    pub stand: String,
    pub down: String,
    /// How long `up` and `down` each take.
    pub seconds: f32,
    pub riders: FormRiders,
    /// It goes a part of its way on its feet.
    #[serde(default)]
    pub walk: Option<FormWalk>,
}

/// The legs of its path that a platform goes in its other form: a locomotive
/// that walks to the other end of its train. Its riders cannot keep it from
/// leaving: those who are still on it then fall off.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FormWalk {
    /// The row of its sheet.
    pub row: String,
    /// The points of its path that it leaves on foot.
    pub from: Vec<usize>,
}

/// The shortest time that it stands between `up` and `down`.
const LEAST_STAND_S: f64 = 1.2;
/// How long a platform is at its stop before it stands up. Those who get off
/// have time to, and a body that a scene puts on it is on it by then.
const SETTLED_S: f64 = 1.5;
/// How long it is folded before it leaves: long enough to whistle.
const FOLDED_BEFORE_S: f64 = 1.2;
/// How long before it must stand up to walk away it stops waiting for riders.
const LAST_CALL_S: f64 = 0.5;

impl StandsUp {
    /// `<group> <up> <stand> <down> <seconds> <wait|drop|crush> [<walk> <points>]`.
    /// The points are numbers with commas between them.
    pub fn parse(text: &str) -> Result<Self, String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let refused = || format!("`stands_up: {text}` is not `<group> <up row> <standing row> <down row> <seconds> <wait|drop|crush> [<walking row> <points>]`");
        let (words, walk) = match words[..] {
            [.., row, from] if words.len() == 8 => {
                let from = from.split(',').map(str::parse).collect::<Result<_, _>>().map_err(|_| refused())?;
                (&words[..6], Some(FormWalk { row: row.into(), from }))
            }
            _ => (&words[..], None),
        };
        let [group, up, stand, down, seconds, riders] = words[..] else { return Err(refused()) };
        let seconds = seconds.parse::<f32>().ok().filter(|seconds| seconds.is_finite() && *seconds > 0.0).ok_or_else(refused)?;
        let riders = FormRiders::named(riders).ok_or_else(refused)?;
        Ok(Self { group: group.into(), up: up.into(), stand: stand.into(), down: down.into(), seconds, riders, walk })
    }
}

/// How a plank platform turns about its centre.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PlatformTurn {
    /// It keeps level.
    #[default]
    Level,
    /// It turns round and round, `deg_per_s` (`+` turns its right end down).
    Spin { deg_per_s: f32 },
    /// It tilts to `deg` each way and back, once every `period_s`.
    Swing { deg: f32, period_s: f32 },
}

impl PlatformTurn {
    /// Its angle (radians) `t` seconds into its turning.
    pub fn angle_at(self, t: f32) -> f32 {
        match self {
            Self::Level => 0.0,
            Self::Spin { deg_per_s } => deg_per_s.to_radians() * t,
            Self::Swing { deg, period_s } => deg.to_radians() * (std::f32::consts::TAU * t / period_s.max(0.05)).sin(),
        }
    }
}

/// A plank platform's turning ([`MovingPlatformSpec::line`]): how it turns,
/// how long it has turned, and its angle now and its change this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Plank {
    pub turn: PlatformTurn,
    pub turned_s: f32,
    pub angle: f32,
    pub last_turn: f32,
}

impl MovingPlatformSpec {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        start_pos: ae::Vec2,
        size: ae::Vec2,
        motion: MovingPlatformMotionSpec,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            start_pos,
            size,
            motion,
            visual: None,
            one_way: false,
            line: None,
            authority: None,
            stands_up: None,
        }
    }

    /// Let it stand up at its stops ([`Self::stands_up`]).
    pub fn with_stands_up(mut self, stands_up: Option<StandsUp>) -> Self {
        self.stands_up = stands_up;
        self
    }

    /// Make it a plank that turns so ([`Self::line`]).
    pub fn with_line(mut self, line: Option<PlatformTurn>) -> Self {
        self.line = line;
        self
    }

    /// Draw it as `visual` (a registered prop sheet kind).
    pub fn with_visual(mut self, visual: Option<String>) -> Self {
        self.visual = visual;
        self
    }

    /// Make it one-way ([`Self::one_way`]).
    pub fn with_one_way(mut self, one_way: bool) -> Self {
        self.one_way = one_way;
        self
    }

    pub fn resolve(self, paths: &[KinematicPathSpec]) -> Result<MovingPlatformState, String> {
        let (visual, one_way, line, authority, stands_up) =
            (self.visual.clone(), self.one_way, self.line, self.authority, self.stands_up.clone());
        if one_way {
            let climb = match &self.motion {
                MovingPlatformMotionSpec::VerticalLoop { speed, .. } | MovingPlatformMotionSpec::Lift { speed, .. } => {
                    *speed
                }
                MovingPlatformMotionSpec::HorizontalLoop { bob, .. } => {
                    bob.abs() * std::f32::consts::TAU / BOB_PERIOD_S
                }
                MovingPlatformMotionSpec::Sweep { .. } => 0.0,
                // A path owns its speed; its climb is its own business.
                MovingPlatformMotionSpec::Path { .. } => 0.0,
            };
            if climb > MAX_ONE_WAY_CLIMB {
                return Err(format!(
                    "MovingPlatform '{}' is one-way but climbs at {climb} px/s; above \
                     {MAX_ONE_WAY_CLIMB} its own rider is left below its face and falls through",
                    self.name
                ));
            }
        }
        self.resolve_motion(paths).map(|mut state| {
            state.visual = visual;
            state.one_way = one_way;
            state.plank = line.map(|turn| Plank { turn, ..Plank::default() });
            state.authority = authority;
            state.stands_up = stands_up;
            state
        })
    }

    fn resolve_motion(self, paths: &[KinematicPathSpec]) -> Result<MovingPlatformState, String> {
        match self.motion {
            MovingPlatformMotionSpec::Path { path_id } => {
                let Some(path_spec) = paths.iter().find(|path| path.matches_id(&path_id)) else {
                    let known = paths
                        .iter()
                        .flat_map(|path| path.resolution_aliases())
                        .collect::<Vec<_>>()
                        .join(", ");
                    return Err(format!(
                        "MovingPlatform '{}' references unknown path_id '{}' (known: [{}])",
                        self.name, path_id, known
                    ));
                };
                MovingPlatformState::from_path(self.id, self.name.clone(), self.size, &path_spec.path)
                    .map(|state| state.on_timetable(path_spec.timetable))
                    .map_err(|fault| format!("MovingPlatform '{}' path '{}': {fault}", self.name, path_id))
            }
            MovingPlatformMotionSpec::VerticalLoop {
                dy,
                anchor_y,
                speed,
            } => {
                let (min_y, max_y) = match anchor_y {
                    Some(base) => (base, base + dy.abs()),
                    None => {
                        let end_y = self.start_pos.y + dy;
                        (self.start_pos.y.min(end_y), self.start_pos.y.max(end_y))
                    }
                };
                Ok(MovingPlatformState::from_vertical_loop(
                    self.id,
                    self.name,
                    self.start_pos,
                    self.size,
                    min_y,
                    max_y,
                    speed,
                    // positive dy travels toward +y, which is DOWN.
                    dy > 0.0,
                ))
            }
            MovingPlatformMotionSpec::HorizontalLoop { dx, anchor_x, speed, bob } => {
                let (min_x, max_x) = match anchor_x {
                    Some(base) => (base, base + dx.abs()),
                    None => {
                        let end_x = self.start_pos.x + dx;
                        (self.start_pos.x.min(end_x), self.start_pos.x.max(end_x))
                    }
                };
                Ok(MovingPlatformState::from_horizontal_loop(
                    self.id,
                    self.name,
                    self.start_pos,
                    self.size,
                    (min_x, max_x),
                    speed,
                    dx > 0.0,
                    bob,
                ))
            }
            MovingPlatformMotionSpec::Lift { dy, speed, called } => {
                let lift = MovingPlatformState::lift(self.id, self.name, self.start_pos, self.size, dy, speed);
                Ok(if called { lift.sent_by_switch() } else { lift })
            }
            MovingPlatformMotionSpec::Sweep { dx, speed } => Ok(MovingPlatformState::from_sweep(
                self.id,
                self.name,
                self.start_pos,
                self.size,
                dx,
                speed,
            )),
        }
    }
}

/// Runtime state for one LDtk-authored moving platform.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MovingPlatformState {
    pub id: String,
    pub name: String,
    pub pos: ae::Vec2,
    pub size: ae::Vec2,
    motion: MovingPlatformMotion,
    /// Displacement applied by the most recent [`Self::update`] advance.
    last_delta: ae::Vec2,
    /// The sheet it is drawn as (`MovingPlatformSpec::visual`).
    #[serde(default)]
    pub visual: Option<String>,
    /// One-way (`MovingPlatformSpec::one_way`).
    #[serde(default)]
    pub one_way: bool,
    /// A plank, and its turning (`MovingPlatformSpec::line`): it collides as a
    /// line ([`Self::as_collision_line`]), not a box.
    #[serde(default)]
    pub plank: Option<Plank>,
    /// Its own crush authority (`MovingPlatformSpec::authority`).
    #[serde(default)]
    pub authority: Option<ae::crush::SurfaceAuthority>,
    /// The fraction of its authored speed it moves at: 1 is as authored, 0
    /// stops it where it is (story mechanics SM1 T3). Authored logic sets it
    /// ([`Self::set_throttle`]); a rider is carried at the throttled speed.
    #[serde(default = "full_throttle")]
    throttle: f32,
    /// The fraction its rail section allows (story mechanics SM17): 1 while
    /// the section runs, less while it is degraded, 0 while it is closed. The
    /// runtime sets it each tick from the section's state; it multiplies
    /// [`Self::throttle`].
    #[serde(default = "full_throttle")]
    line: f32,
    /// Its path keeps a timetable, and the platform has not yet taken its
    /// place from the clock ([`Self::keep_timetable`]).
    #[serde(default)]
    timetable_due: bool,
    /// The form it has now, when that is not its ordinary one
    /// ([`Self::change_form`]).
    #[serde(default)]
    form: Option<PlatformForm>,
    /// (`MovingPlatformSpec::stands_up`).
    #[serde(default)]
    pub stands_up: Option<StandsUp>,
}

/// A form of a platform that is not its ordinary one: a locomotive that
/// stands up. It is no footing while it has one.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlatformForm {
    /// The row of its sheet that shows it.
    pub row: String,
    /// How long the change takes, and how much of that is left, in seconds.
    /// While some is left its works move.
    pub seconds: f32,
    pub left: f32,
    pub riders: FormRiders,
}

impl PlatformForm {
    /// How far the change has gone, from 0 to 1.
    pub fn progress(&self) -> f32 {
        if self.seconds > 0.0 { (1.0 - self.left / self.seconds).clamp(0.0, 1.0) } else { 1.0 }
    }
}

/// What a platform that changes its form does about who is on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FormRiders {
    /// It cannot change while a body stands on it.
    #[default]
    Wait,
    /// It changes, and they fall off.
    Drop,
    /// It changes, and its moving works kill a player who is on them.
    Crush,
}

impl FormRiders {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "wait" => Self::Wait,
            "drop" => Self::Drop,
            "crush" => Self::Crush,
            _ => return None,
        })
    }
}

/// How deep the works of a changing platform are, under its top.
const WORKS_DEPTH: f32 = 32.0;

fn full_throttle() -> f32 {
    1.0
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
enum MovingPlatformMotion {
    Driven(Box<drive::Drive>),
    Sweep {
        min_x: f32,
        max_x: f32,
        speed: f32,
        dir: f32,
    },
    /// A prescribed mover on a prepared path; its phase is the continuation.
    Path {
        path: ambition_platformer2d_core::PreparedPath,
        phase: ambition_platformer2d_core::PathPhase,
    },
    /// A one-way vertical loop — the paternoster / "infinite elevator".
    ///
    /// Moves continuously in one vertical direction and wraps to the opposite
    /// end instead of reversing.
    ///
    /// It wraps where the other variants reverse. A reversing platform is a
    /// lift; a wrapping one is a conveyor of lifts (step off the top, another
    /// arrives from below).
    Loop {
        min_y: f32,
        max_y: f32,
        speed: f32,
        /// `+1` travels toward +y, `-1` toward -y. Constant for the lifetime of
        /// the platform: this motion never reverses.
        ///
        /// +y is down. The LDtk conversion does not flip the axis, so `+1`
        /// descends on screen.
        dir: f32,
    },
    /// A one-way horizontal loop that bobs: it wraps where a sweep reverses.
    SideLoop {
        min_x: f32,
        max_x: f32,
        speed: f32,
        /// `+1` travels right, `-1` left.
        dir: f32,
        /// The height it bobs about, how far, and how far into the bob.
        base_y: f32,
        bob: f32,
        bob_t: f32,
    },
    /// A lift that waits for a rider (`MovingPlatformMotionSpec::Lift`).
    Lift {
        rest_y: f32,
        /// Where it carries a rider to.
        end_y: f32,
        speed: f32,
        /// A body stood on it at the last advance ([`MovingPlatformState::set_ridden`]).
        ridden: bool,
        stage: LiftStage,
        /// A switch sends it, not a rider: it waits at both stops.
        #[serde(default)]
        called: bool,
    },
    /// A carrier that comes up under a falling body, lifts it to `rise_to_y`
    /// and then flies off with the flock, out past `gone_x`: the fall rescue.
    Ferry {
        rise_to_y: f32,
        rise_speed: f32,
        drift: f32,
        gone_x: f32,
    },
}

/// Where a [`MovingPlatformMotion::Lift`] is in its round trip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LiftStage {
    Resting,
    Carrying,
    /// A called lift waiting at its far stop for the next send.
    Parked,
    Returning,
}

impl MovingPlatformState {
    /// Build from LDtk-authored AABB + sweep range. Kept as a test/helper
    /// constructor for simple horizontal platforms; runtime LDtk conversion now
    /// goes through `MovingPlatformSpec` (see same module) so optional
    /// `path_id` references can be resolved against the active area's
    /// `KinematicPathSpec` index.
    pub fn from_authored(start_pos: ae::Vec2, size: ae::Vec2, sweep_dx: f32, speed: f32) -> Self {
        Self::from_sweep(
            "moving_platform",
            "Moving Platform",
            start_pos,
            size,
            sweep_dx,
            speed,
        )
    }

    pub fn from_sweep(
        id: impl Into<String>,
        name: impl Into<String>,
        start_pos: ae::Vec2,
        size: ae::Vec2,
        sweep_dx: f32,
        speed: f32,
    ) -> Self {
        let (min_x, max_x) = if sweep_dx >= 0.0 {
            (start_pos.x, start_pos.x + sweep_dx)
        } else {
            (start_pos.x + sweep_dx, start_pos.x)
        };
        let dir = if sweep_dx >= 0.0 { 1.0 } else { -1.0 };
        Self {
            id: id.into(),
            name: name.into(),
            pos: start_pos,
            size,
            motion: MovingPlatformMotion::Sweep {
                min_x,
                max_x,
                speed: speed.max(0.0),
                dir,
            },
            last_delta: ae::Vec2::ZERO,
            visual: None,
            one_way: false,
            plank: None,
            authority: None,
            throttle: 1.0,
            line: 1.0,
            timetable_due: false,
            form: None,
            stands_up: None,
        }
    }

    /// A wrapping vertical loop between `min_y` and `max_y`.
    ///
    /// `speed` is magnitude; `downward` picks the direction. A run of these with
    /// staggered `start_pos` values along the same span is the elevator shaft.
    ///
    /// The parameter is `downward`, not `rising`, because +y is down.
    pub fn from_vertical_loop(
        id: impl Into<String>,
        name: impl Into<String>,
        start_pos: ae::Vec2,
        size: ae::Vec2,
        min_y: f32,
        max_y: f32,
        speed: f32,
        downward: bool,
    ) -> Self {
        let (min_y, max_y) = if min_y <= max_y {
            (min_y, max_y)
        } else {
            (max_y, min_y)
        };
        Self {
            id: id.into(),
            name: name.into(),
            pos: start_pos,
            size,
            motion: MovingPlatformMotion::Loop {
                min_y,
                max_y,
                speed: speed.max(0.0),
                dir: if downward { 1.0 } else { -1.0 },
            },
            last_delta: ae::Vec2::ZERO,
            visual: None,
            one_way: false,
            plank: None,
            authority: None,
            throttle: 1.0,
            line: 1.0,
            timetable_due: false,
            form: None,
            stands_up: None,
        }
    }

    /// A platform on `path`, placed at its seed (pose and phase start
    /// together). A path that cannot be prepared refuses the platform.
    pub fn from_path(
        id: impl Into<String>,
        name: impl Into<String>,
        size: ae::Vec2,
        path: &ambition_platformer2d_core::KinematicPath,
    ) -> Result<Self, ambition_platformer2d_core::PathFault> {
        let path = ambition_platformer2d_core::PreparedPath::prepare(path)?;
        let phase = path.seed();
        Ok(Self {
            id: id.into(),
            name: name.into(),
            pos: path.position(phase),
            size,
            motion: MovingPlatformMotion::Path { path, phase },
            last_delta: ae::Vec2::ZERO,
            visual: None,
            one_way: false,
            plank: None,
            authority: None,
            throttle: 1.0,
            line: 1.0,
            timetable_due: false,
            form: None,
            stands_up: None,
        })
    }

    /// A wrapping horizontal loop between `min_x` and `max_x` that bobs `bob`
    /// about its authored height. Its bob starts at a phase taken from where
    /// it starts in the lane, so a flock does not bob in step.
    #[allow(clippy::too_many_arguments)]
    pub fn from_horizontal_loop(
        id: impl Into<String>,
        name: impl Into<String>,
        start_pos: ae::Vec2,
        size: ae::Vec2,
        (min_x, max_x): (f32, f32),
        speed: f32,
        rightward: bool,
        bob: f32,
    ) -> Self {
        let (min_x, max_x) = if min_x <= max_x { (min_x, max_x) } else { (max_x, min_x) };
        let span = (max_x - min_x).max(1.0);
        Self {
            id: id.into(),
            name: name.into(),
            pos: start_pos,
            size,
            motion: MovingPlatformMotion::SideLoop {
                min_x,
                max_x,
                speed: speed.max(0.0),
                dir: if rightward { 1.0 } else { -1.0 },
                base_y: start_pos.y,
                bob,
                bob_t: ((start_pos.x - min_x) / span).rem_euclid(1.0) * BOB_PERIOD_S,
            },
            last_delta: ae::Vec2::ZERO,
            visual: None,
            one_way: false,
            plank: None,
            authority: None,
            throttle: 1.0,
            line: 1.0,
            timetable_due: false,
            form: None,
            stands_up: None,
        }
    }

    /// A lift resting at `start_pos` that carries a rider `dy` at `speed`.
    pub fn lift(
        id: impl Into<String>,
        name: impl Into<String>,
        start_pos: ae::Vec2,
        size: ae::Vec2,
        dy: f32,
        speed: f32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            pos: start_pos,
            size,
            motion: MovingPlatformMotion::Lift {
                rest_y: start_pos.y,
                end_y: start_pos.y + dy,
                speed: speed.max(1.0),
                ridden: false,
                stage: LiftStage::Resting,
                called: false,
            },
            last_delta: ae::Vec2::ZERO,
            visual: None,
            one_way: false,
            plank: None,
            authority: None,
            throttle: 1.0,
            line: 1.0,
            timetable_due: false,
            form: None,
            stands_up: None,
        }
    }

    /// A rescue carrier, spawned under a falling body at `start_pos`: it
    /// rises to `rise_to_y` at `rise_speed`, then flies at `drift` (px/s,
    /// signed) until it is past `gone_x`, where it is spent
    /// ([`Self::is_spent`]).
    #[allow(clippy::too_many_arguments)]
    pub fn ferry(
        id: impl Into<String>,
        name: impl Into<String>,
        start_pos: ae::Vec2,
        size: ae::Vec2,
        rise_to_y: f32,
        rise_speed: f32,
        drift: f32,
        gone_x: f32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            pos: start_pos,
            size,
            motion: MovingPlatformMotion::Ferry {
                rise_to_y,
                rise_speed: rise_speed.max(1.0),
                drift,
                gone_x,
            },
            last_delta: ae::Vec2::ZERO,
            visual: None,
            one_way: false,
            plank: None,
            authority: None,
            throttle: 1.0,
            line: 1.0,
            timetable_due: false,
            form: None,
            stands_up: None,
        }
    }

    /// Draw it as `visual` (a registered prop sheet kind).
    pub fn with_visual(mut self, visual: impl Into<String>) -> Self {
        self.visual = Some(visual.into());
        self
    }

    /// Make it one-way: a body jumps up through it and lands on top.
    pub fn one_way(mut self) -> Self {
        self.one_way = true;
        self
    }

    /// Tell a lift whether a body stands on it. The advance asks before each
    /// [`Self::update`]; any other motion ignores it.
    /// Move at `fraction` of the authored speed from now on: 0 stops it, 1
    /// restores it. A negative or non-finite fraction is taken as 0.
    pub fn set_throttle(&mut self, fraction: f32) {
        self.throttle = if fraction.is_finite() { fraction.max(0.0) } else { 0.0 };
    }

    /// Take another form, or `None` for its ordinary one.
    pub fn change_form(&mut self, form: Option<PlatformForm>) {
        self.form = form;
    }

    /// The next step of standing up or folding at a stop, where the platform
    /// is one that does ([`StandsUp`]). `ridden`: a body stands on its group.
    /// Its timetable says when it must be folded, so it always leaves in its
    /// ordinary form. A form that a script gave it is the script's.
    pub fn stand_up_at_stop(&mut self, ridden: bool) {
        let Some(act) = &self.stands_up else { return };
        let turn = f64::from(act.seconds);
        let on_foot = self.is_on_foot(true);
        if self.asks_who_rides() && ridden && !(on_foot && self.leaves_in(turn + LAST_CALL_S)) {
            return;
        }
        let row = |row: &str, seconds: f32| {
            Some(PlatformForm { row: row.to_owned(), seconds, left: seconds, riders: act.riders })
        };
        let next = match &self.form {
            // A room that shows it when it is on its way finds it on its feet.
            None if on_foot && (self.leaves_in(turn * 0.5) || self.last_delta != ae::Vec2::ZERO && self.is_on_foot(false)) => row(&act.stand, 0.0),
            None => {
                if !self.can_stand_up(act) {
                    return;
                }
                row(&act.up, act.seconds)
            }
            Some(form) if form.left > 0.0 => return,
            Some(form) if form.row == act.up => row(&act.stand, 0.0),
            Some(form) if form.row == act.stand && !on_foot && self.leaves_in(turn + FOLDED_BEFORE_S) => row(&act.down, act.seconds),
            Some(form) if form.row == act.down => None,
            Some(_) => return,
        };
        self.form = next;
    }

    /// Whether it has stood at its stop for long enough, and has the time to
    /// stand up and fold before it leaves.
    fn can_stand_up(&self, act: &StandsUp) -> bool {
        self.last_delta == ae::Vec2::ZERO
            && self.speed_fraction() > 0.0
            && !self.timetable_due
            && matches!(&self.motion, MovingPlatformMotion::Path { path, phase, .. } if path.stood_for(*phase, SETTLED_S))
            && !self.leaves_in(if self.is_on_foot(true) {
                f64::from(act.seconds)
            } else {
                2.0 * f64::from(act.seconds) + LEAST_STAND_S + FOLDED_BEFORE_S
            })
    }

    /// Whether it goes the leg that it is on on foot ([`FormWalk`]). At a stop
    /// that is the leg it came by, or with `leaves` the one it leaves by.
    fn is_on_foot(&self, leaves: bool) -> bool {
        let Some(walk) = self.stands_up.as_ref().and_then(|act| act.walk.as_ref()) else { return false };
        let MovingPlatformMotion::Path { path, phase } = &self.motion else { return false };
        !self.timetable_due && walk.from.contains(&path.leg(*phase, leaves))
    }

    /// The row of its walk, while it walks.
    pub fn walks(&self) -> Option<&str> {
        let walk = self.stands_up.as_ref()?.walk.as_ref()?;
        (self.last_delta != ae::Vec2::ZERO && self.has_stood_up()).then_some(walk.row.as_str())
    }

    /// How far it is on the leg that it walks, from 0 to 1, when it is drawn at `x`.
    pub fn walked(&self, x: f32) -> Option<f32> {
        self.walks()?;
        let MovingPlatformMotion::Path { path, phase } = &self.motion else { return None };
        let (points, leg) = (path.points(), path.leg(*phase, false));
        let (from, to) = (points[leg % points.len()].x, points[(leg + 1) % points.len()].x);
        ((to - from).abs() > 1.0).then(|| ((x - from) / (to - from)).clamp(0.0, 1.0))
    }

    /// The way that it faces, over 0 for east: the way it goes, or the way it
    /// came to its stop. `None` for one that is not turned by its walk.
    pub fn turned_to(&self) -> Option<f32> {
        self.stands_up.as_ref()?.walk.as_ref()?;
        self.working_way(0.0).map(|way| way.x).filter(|x| *x != 0.0)
    }

    /// Whether only a body on its group keeps it from standing up now
    /// ([`Self::stand_up_at_stop`]).
    pub fn asks_who_rides(&self) -> bool {
        self.form.is_none()
            && self.stands_up.as_ref().is_some_and(|act| act.riders == FormRiders::Wait && self.can_stand_up(act))
    }

    pub fn form(&self) -> Option<&PlatformForm> {
        self.form.as_ref()
    }

    /// It stands in its other form: the change is over, and it has not begun
    /// to change back.
    pub fn has_stood_up(&self) -> bool {
        self.form.as_ref().is_some_and(|form| {
            form.left <= 0.0 && self.stands_up.as_ref().is_none_or(|act| form.row == act.stand)
        })
    }

    /// A body can stand on it: it has its ordinary form.
    pub fn is_footing(&self) -> bool {
        self.form.is_none()
    }

    /// The box of its works while they move and kill who is on them.
    pub fn crushing_works(&self) -> Option<ae::Aabb> {
        self.form.as_ref().filter(|form| form.riders == FormRiders::Crush && form.left > 0.0)?;
        let top = self.pos.y - self.size.y * 0.5;
        Some(ae::Aabb::new(ae::Vec2::new(self.pos.x, top + WORKS_DEPTH * 0.5 - 1.0), ae::Vec2::new(self.size.x * 0.5, WORKS_DEPTH * 0.5 + 1.0)))
    }

    /// The fraction of its authored speed it moves at ([`Self::set_throttle`]).
    pub fn throttle(&self) -> f32 {
        self.throttle
    }

    /// Mark it as on a timetabled path: [`Self::keep_timetable`] places it.
    pub fn on_timetable(mut self, timetable: bool) -> Self {
        self.timetable_due = timetable && matches!(self.motion, MovingPlatformMotion::Path { .. });
        self
    }

    /// Whether it waits to take its place from the clock.
    pub fn timetable_due(&self) -> bool {
        self.timetable_due
    }

    /// Take the place a timetabled train has `seconds` after its seed, once
    /// (story mechanics SM1 T4). It is a placement, not travel: a rider is
    /// not carried by it.
    pub fn keep_timetable(&mut self, seconds: f64) {
        self.take_its_place(|path| path.phase_after(seconds));
    }

    /// Take the place of a train that another room had at `phase` `seconds`
    /// ago, in place of the one the clock gives ([`Self::keep_timetable`]).
    pub fn go_on_from(&mut self, phase: ae::PathPhase, seconds: f64) {
        self.take_its_place(|path| path.phase_from(phase, seconds));
    }

    /// Take the place of a train that stands at its line's first station.
    pub fn stand_at_the_start(&mut self) {
        self.take_its_place(|_| ae::PathPhase(0.0));
    }

    /// While it stands at its path's first point and is not on its timetable,
    /// wait there for the timetable ([`ae::PreparedPath::rejoined`]).
    pub fn rejoin_timetable(&mut self, seconds: f64) {
        if let MovingPlatformMotion::Path { path, phase } = &mut self.motion {
            if let Some(due) = path.rejoined(*phase, seconds) {
                *phase = due;
            }
        }
    }

    /// The seconds from `phase` until it is next at its line's first station.
    pub fn seconds_to_the_start(&self, phase: ae::PathPhase) -> f64 {
        match &self.motion {
            MovingPlatformMotion::Path { path, .. } => path.seconds_to_the_start(phase),
            _ => f64::INFINITY,
        }
    }

    /// The seconds until the timetable has it at its line's first station,
    /// `seconds` after its seed. `None` for a platform on no path.
    pub fn next_start(&self, seconds: f64) -> Option<f64> {
        match &self.motion {
            MovingPlatformMotion::Path { path, .. } => Some(path.seconds_to_the_start(path.phase_after(seconds))),
            _ => None,
        }
    }

    /// Does its path have it stand at the first point at `phase`?
    pub fn stands_at_the_start_in(&self, phase: ae::PathPhase) -> bool {
        matches!(&self.motion, MovingPlatformMotion::Path { path, .. } if path.stands_at_the_start(phase))
    }

    /// Where it is on its path.
    pub fn path_phase(&self) -> Option<ae::PathPhase> {
        match &self.motion {
            MovingPlatformMotion::Path { phase, .. } => Some(*phase),
            _ => None,
        }
    }

    /// The way it goes. While it stands, the way it came, and from `ready`
    /// seconds before it leaves, the way it leaves by.
    pub fn working_way(&self, ready: f64) -> Option<ae::Vec2> {
        let MovingPlatformMotion::Path { path, phase, .. } = &self.motion else { return None };
        Some(if self.last_delta != ae::Vec2::ZERO {
            self.last_delta.normalize_or_zero()
        } else if self.leaves_in(ready) {
            path.heading(*phase)
        } else {
            path.arrival(*phase)
        })
    }

    /// Whether it stands at a stop now and its timetable takes it away in
    /// `seconds`.
    pub fn leaves_in(&self, seconds: f64) -> bool {
        match &self.motion {
            MovingPlatformMotion::Path { path, phase, .. } => {
                self.last_delta == ae::Vec2::ZERO
                    && self.speed_fraction() > 0.0
                    && path.position(path.phase_from(*phase, seconds)).distance(path.position(*phase)) > 0.5
            }
            _ => false,
        }
    }

    /// The seconds until it next leaves a stop within `reach` of `x` to the
    /// east (`way` over 0) or to the west. It is less than 0 for `ago` seconds
    /// after it has left. `None` while its line is closed or a story holds it,
    /// and for a platform that never leaves there that way.
    pub fn next_departure(&self, x: f32, reach: f32, way: f32, ago: f64) -> Option<f64> {
        let MovingPlatformMotion::Path { path, phase, .. } = &self.motion else { return None };
        let fraction = f64::from(self.speed_fraction());
        if fraction <= 0.0 {
            return None;
        }
        path.departures(path.phase_from(*phase, -ago * fraction))
            .filter(|leaves| (leaves.place.x - x).abs() <= reach && leaves.way.x * way > 0.0)
            .map(|leaves| leaves.seconds / fraction - ago)
            .min_by(f64::total_cmp)
    }

    fn take_its_place(&mut self, place: impl FnOnce(&ae::PreparedPath) -> ae::PathPhase) {
        if !self.timetable_due {
            return;
        }
        self.timetable_due = false;
        if let MovingPlatformMotion::Path { path, phase } = &mut self.motion {
            *phase = place(path);
            self.pos = path.position(*phase);
            self.last_delta = ae::Vec2::ZERO;
        }
    }

    /// Set the fraction its rail section allows (see the `line` field).
    pub fn set_line(&mut self, fraction: f32) {
        self.line = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
    }

    /// The fraction of its authored speed it moves at, its rail section's
    /// limit included.
    pub fn speed_fraction(&self) -> f32 {
        self.throttle * self.line
    }

    pub fn set_ridden(&mut self, on: bool) {
        if let MovingPlatformMotion::Lift { ridden, .. } = &mut self.motion {
            *ridden = on;
        }
    }

    /// Make a lift one a switch sends: it waits at both stops and ignores
    /// riders. Any other motion is unchanged.
    pub fn sent_by_switch(mut self) -> Self {
        if let MovingPlatformMotion::Lift { called, .. } = &mut self.motion {
            *called = true;
        }
        self
    }

    /// Send a called lift to the stop it is not at. Answers whether it left:
    /// a lift already travelling, a rider's lift and any other motion stay as
    /// they are.
    pub fn send(&mut self) -> bool {
        let MovingPlatformMotion::Lift { called: true, stage, .. } = &mut self.motion else {
            return false;
        };
        *stage = match *stage {
            LiftStage::Resting => LiftStage::Carrying,
            LiftStage::Parked => LiftStage::Returning,
            LiftStage::Carrying | LiftStage::Returning => return false,
        };
        true
    }

    /// How far this platform may push past a body's clearance under
    /// `policy`, `None` when it is unstoppable. Only a platform with an
    /// allowance may stall, so only its pushes are admitted against bodies
    /// (crushing C3) and through its portals (C5).
    pub fn stall_allowance(&self, policy: &ae::crush::CrushPolicy) -> Option<f32> {
        policy.platform_authority(&self.name, self.authority, self.is_lift()).allowance_px()
    }

    /// Whether it is on a route that it travels at all: a floor that a map
    /// states as a platform has a speed of 0.
    pub fn can_travel(&self) -> bool {
        match &self.motion {
            MovingPlatformMotion::Path { path, .. } => path.speed() != 0.0,
            _ => true,
        }
    }

    /// Whether this is a lift (so the advance asks whether it is ridden).
    pub fn is_lift(&self) -> bool {
        matches!(self.motion, MovingPlatformMotion::Lift { .. })
    }

    /// Where a lift is in its round trip; `None` for any other motion.
    pub fn lift_stage(&self) -> Option<LiftStage> {
        match self.motion {
            MovingPlatformMotion::Lift { stage, .. } => Some(stage),
            _ => None,
        }
    }

    /// A ferry that has flown past its end: its rescue is over and whoever
    /// launched it takes it away.
    pub fn is_spent(&self) -> bool {
        match self.motion {
            MovingPlatformMotion::Ferry { drift, gone_x, rise_to_y, .. } => {
                self.pos.y <= rise_to_y + 0.5
                    && if drift < 0.0 { self.pos.x < gone_x } else { self.pos.x > gone_x }
            }
            _ => false,
        }
    }

    /// How fast it flies sideways, when it does (world px/s; negative is
    /// left). `None` for a motion with no sideways heading (a lift, a shaft, a
    /// path).
    pub fn velocity_x(&self) -> Option<f32> {
        match &self.motion {
            MovingPlatformMotion::Sweep { dir, speed, .. } | MovingPlatformMotion::SideLoop { dir, speed, .. } => {
                Some(dir * speed)
            }
            MovingPlatformMotion::Ferry { drift, .. } if *drift != 0.0 => Some(*drift),
            _ => None,
        }
    }

    /// Whether it is a rescue ferry.
    pub fn is_ferry(&self) -> bool {
        matches!(self.motion, MovingPlatformMotion::Ferry { .. })
    }

    /// The lane a horizontally-LOOPING platform runs in, as `(min_x, max_x)`.
    pub fn horizontal_loop_span(&self) -> Option<(f32, f32)> {
        match self.motion {
            MovingPlatformMotion::SideLoop { min_x, max_x, .. } => Some((min_x, max_x)),
            _ => None,
        }
    }

    /// Displacement applied by the most recent [`Self::update`] advance. Read by
    /// the per-entity player tick (platform-ride / ledge-carry) so the advance can
    /// run once per frame instead of being interleaved with per-body logic.
    pub fn last_delta(&self) -> ae::Vec2 {
        self.last_delta
    }

    /// Does it stay where it is: no motion of its own carries or turns it?
    /// A sweep, a path or a swing is at rest at each end and moves again, so
    /// it is not still there. A lift moves only with a rider, and is still
    /// while it waits for one.
    pub fn is_still(&self) -> bool {
        let turns = self.plank.is_some_and(|plank| plank.turn != PlatformTurn::Level);
        let carried = match &self.motion {
            MovingPlatformMotion::Driven(trip) => trip.elapsed < trip.seconds,
            MovingPlatformMotion::Sweep { min_x, max_x, speed, .. }
            | MovingPlatformMotion::SideLoop { min_x, max_x, speed, .. } => max_x > min_x && *speed != 0.0,
            MovingPlatformMotion::Loop { min_y, max_y, speed, .. } => max_y > min_y && *speed != 0.0,
            // A prepared path has positive length and speed.
            MovingPlatformMotion::Path { .. } => true,
            MovingPlatformMotion::Lift { stage, .. } => !matches!(stage, LiftStage::Resting | LiftStage::Parked),
            MovingPlatformMotion::Ferry { .. } => true,
        };
        !turns && !carried
    }

    /// Advance the platform and return its displacement this frame. Also records
    /// it as [`Self::last_delta`] for readers that run after the advance.
    pub fn update(&mut self, dt: f32) -> ae::Vec2 {
        if let Some(form) = self.form.as_mut().filter(|form| form.left > 0.0) {
            form.left = (form.left - dt).max(0.0);
        }
        let dt = dt * self.throttle * self.line;
        let old = self.pos;
        // A wrap is a position change that is not movement, and `last_delta`
        // carries the rider. The wrapping arm must report its real travel, or
        // `pos - old` gives the rider the whole span in one frame, in the
        // wrong direction. Reversing arms move continuously, so their position
        // difference is their travel.
        let mut carried: Option<ae::Vec2> = None;
        match &mut self.motion {
            MovingPlatformMotion::Driven(trip) => self.pos = trip.step(dt),
            MovingPlatformMotion::Sweep {
                min_x,
                max_x,
                speed,
                dir,
            } => {
                self.pos.x += *speed * *dir * dt;
                if self.pos.x > *max_x {
                    self.pos.x = *max_x;
                    *dir = -1.0;
                } else if self.pos.x < *min_x {
                    self.pos.x = *min_x;
                    *dir = 1.0;
                }
            }
            MovingPlatformMotion::Path { path, phase } => {
                // A prescribed platform accepts its whole proposal here; its
                // phase and pose commit together.
                if let Some(interval) = path.propose(*phase, dt) {
                    *phase = interval.end(path);
                    self.pos = path.position(*phase);
                }
            }
            MovingPlatformMotion::Loop {
                min_y,
                max_y,
                speed,
                dir,
            } => {
                let step = ae::Vec2::new(0.0, *speed * *dir * dt);
                self.pos += step;
                let span = *max_y - *min_y;
                if span > 0.0 {
                    if self.pos.y > *max_y {
                        self.pos.y -= span;
                    } else if self.pos.y < *min_y {
                        self.pos.y += span;
                    }
                }
                // The TRAVEL, never the teleport.
                carried = Some(step);
            }
            MovingPlatformMotion::SideLoop {
                min_x,
                max_x,
                speed,
                dir,
                base_y,
                bob,
                bob_t,
            } => {
                *bob_t = (*bob_t + dt).rem_euclid(BOB_PERIOD_S);
                let y = *base_y + *bob * (std::f32::consts::TAU * *bob_t / BOB_PERIOD_S).sin();
                let step = ae::Vec2::new(*speed * *dir * dt, y - self.pos.y);
                self.pos += step;
                let span = *max_x - *min_x;
                if span > 0.0 {
                    if self.pos.x > *max_x {
                        self.pos.x -= span;
                    } else if self.pos.x < *min_x {
                        self.pos.x += span;
                    }
                }
                carried = Some(step);
            }
            MovingPlatformMotion::Lift {
                rest_y,
                end_y,
                speed,
                ridden,
                stage,
                called,
            } => {
                let toward = |from: f32, to: f32, max: f32| from + (to - from).clamp(-max, max);
                match stage {
                    LiftStage::Resting => {
                        self.pos.y = *rest_y;
                        if *ridden && !*called {
                            *stage = LiftStage::Carrying;
                        }
                    }
                    LiftStage::Carrying => {
                        self.pos.y = toward(self.pos.y, *end_y, *speed * dt);
                        if (self.pos.y - *end_y).abs() < 0.5 {
                            if *called {
                                self.pos.y = *end_y;
                                *stage = LiftStage::Parked;
                            } else {
                                *stage = LiftStage::Returning;
                            }
                        }
                    }
                    LiftStage::Parked => self.pos.y = *end_y,
                    LiftStage::Returning => {
                        // A rider's lift comes back a little slower: it swoops
                        // down to wait again. A called lift keeps its speed.
                        let back = if *called { *speed } else { *speed * 0.8 };
                        self.pos.y = toward(self.pos.y, *rest_y, back * dt);
                        if (self.pos.y - *rest_y).abs() < 0.5 {
                            self.pos.y = *rest_y;
                            *stage = LiftStage::Resting;
                        }
                    }
                }
            }
            MovingPlatformMotion::Ferry {
                rise_to_y,
                rise_speed,
                drift,
                ..
            } => {
                if self.pos.y > *rise_to_y {
                    // Rising, easing in to its height over its last 80 px.
                    let left = self.pos.y - *rise_to_y;
                    let v = (*rise_speed * (left / 80.0).clamp(0.25, 1.0)).min(left / dt.max(1e-4));
                    self.pos.y -= v * dt;
                } else {
                    self.pos.x += *drift * dt;
                }
            }
        }
        self.last_delta = carried.unwrap_or(self.pos - old);
        if let Some(plank) = &mut self.plank {
            plank.turned_s += dt;
            let angle = plank.turn.angle_at(plank.turned_s);
            plank.last_turn = angle - plank.angle;
            plank.angle = angle;
        }
        self.last_delta
    }

    /// A plank's collision: the line across its width through its centre, at
    /// its angle, carrying what stands on it by this tick's move and turn.
    /// `None` for a box platform.
    pub fn as_collision_line(&self) -> Option<ae::SurfaceChain> {
        let plank = self.plank?;
        let (sin, cos) = plank.angle.sin_cos();
        let half = ae::Vec2::new(cos, sin) * (self.size.x * 0.5);
        let mut line = ae::SurfaceChain::open(self.id.clone(), vec![self.pos - half, self.pos + half]);
        line.velocity = self.last_delta;
        line.turn = plank.last_turn;
        line.pivot = self.pos;
        // The platform's visual draws it.
        line.hidden = true;
        Some(line)
    }

    /// A plank's angle now (radians); zero for a box.
    pub fn angle(&self) -> f32 {
        self.plank.map_or(0.0, |plank| plank.angle)
    }

    pub fn aabb(&self) -> ae::Aabb {
        ae::Aabb::new(self.pos, self.size * 0.5)
    }

    /// The shaft a vertically-LOOPING platform runs in, as `(min_y, max_y)`.
    ///
    /// `None` for every other motion — a sweep and a path REVERSE at their limits, which is
    /// visible on purpose.
    pub fn vertical_loop_span(&self) -> Option<(f32, f32)> {
        match self.motion {
            MovingPlatformMotion::Loop { min_y, max_y, .. } => Some((min_y, max_y)),
            _ => None,
        }
    }

    /// Direction of travel, +1 or -1. For path-driven platforms this reports
    /// the playback direction (not a local tangent sign), which is enough for
    /// trace/HUD readers that want to surface motion phase.
    pub fn direction(&self) -> f32 {
        match &self.motion {
            MovingPlatformMotion::Driven(trip) => (trip.to.x - trip.from.x).signum(),
            MovingPlatformMotion::Sweep { dir, .. } => *dir,
            MovingPlatformMotion::Path { path, phase } => path.direction(*phase) as f32,
            MovingPlatformMotion::Loop { dir, .. } => *dir,
            MovingPlatformMotion::SideLoop { dir, .. } => *dir,
            MovingPlatformMotion::Lift { stage, .. } => {
                if *stage == LiftStage::Returning {
                    -1.0
                } else {
                    1.0
                }
            }
            MovingPlatformMotion::Ferry { drift, .. } => drift.signum(),
        }
    }

    /// The collision face this platform presents this frame: a two-axis `BlinkWall{Soft}`
    /// solid, or a `OneWay` surface when authored so. The one-way landing rule compares a
    /// body's previous feet with the CURRENT support face, which is frame-consistent only
    /// while the face moves less than `ONE_WAY_CROSSING_SLOP` a tick: a one-way platform's
    /// climb is held under [`MAX_ONE_WAY_CLIMB`] when it is resolved.
    pub fn as_collision_block(&self) -> ae::Block {
        ae::Block {
            // The platform's LDtk iid IS its durable identity (§3.6
            // `GeoSource::Placement`) — the CC6 portal host ref resolves
            // moving hosts through it per frame.
            id: ae::GeoId::placement(ae::PlacementId::new(self.id.clone()), 0),
            name: self.name.clone(),
            aabb: self.aabb(),
            // This frame's displacement — the collision sweep carries any body
            // resting on this platform by it, so riding is emergent + uniform.
            velocity: self.last_delta,
            // Moving platforms are ordinary solids for walking/riding because
            // `BlockKind::BlinkWall` still resolves as solid collision on both
            // axes. They are deliberately *not* hard blink blockers: if the
            // player has the soft blink-through upgrade, blink pathing may pass
            // through the moving platform just like a soft blink membrane.
            kind: if self.one_way {
                ae::BlockKind::OneWay
            } else {
                ae::BlockKind::BlinkWall {
                    tier: ae::BlinkWallTier::Soft,
                }
            },
            drag: ae::Vec2::ZERO,
            art_color: None,
        }
    }

    /// The platform AABB before the latest [`Self::update`] displacement.
    ///
    /// Moving platforms advance once near the beginning of the frame, before the
    /// per-body simulation phase, so a contact fact stored last tick still
    /// describes where the platform WAS. [`Self::is_supporting_body`] matches
    /// both poses for that reason.
    pub fn previous_aabb(&self) -> ae::Aabb {
        self.aabb().translated(-self.last_delta)
    }

    /// Detect whether a body is supported by this platform under the active
    /// acceleration frame.
    ///
    /// `on_ground` remains a relative term: the caller has already decided that
    /// the body's feet are supported this frame. This helper answers whether this
    /// moving platform is the support by comparing the body's feet face to the
    /// platform's anti-feet/head face in side/down coordinates.
    pub fn is_supporting_body(
        &self,
        body: ae::Aabb,
        on_ground: bool,
        gravity_dir: ae::Vec2,
    ) -> bool {
        if !on_ground || !self.is_footing() {
            return false;
        }
        support_contact_matches(body, self.aabb(), gravity_dir)
            || support_contact_matches(body, self.previous_aabb(), gravity_dir)
    }

}

fn projected_half(half: ae::Vec2, axis: ae::Vec2) -> f32 {
    half.x * axis.x.abs() + half.y * axis.y.abs()
}

fn side_overlap_len(a: ae::Aabb, b: ae::Aabb, frame: ae::AccelerationFrame) -> f32 {
    let a_center = a.center().dot(frame.side);
    let b_center = b.center().dot(frame.side);
    let a_half = projected_half(a.half_size(), frame.side);
    let b_half = projected_half(b.half_size(), frame.side);
    (a_center + a_half).min(b_center + b_half) - (a_center - a_half).max(b_center - b_half)
}

fn support_contact_matches(body: ae::Aabb, support: ae::Aabb, gravity_dir: ae::Vec2) -> bool {
    let frame = ae::AccelerationFrame::new(gravity_dir);
    let overlap = side_overlap_len(body, support, frame);
    if overlap <= 3.0 {
        return false;
    }
    let body_down = body.center().dot(frame.down);
    let support_down = support.center().dot(frame.down);
    let body_feet = body_down + projected_half(body.half_size(), frame.down);
    let support_head = support_down - projected_half(support.half_size(), frame.down);
    (body_feet - support_head).abs() <= 6.0
}

/// Return the active room's LDtk-authored moving platforms.
///
/// No compatibility platform is synthesized here: if an active area has no
/// `MovingPlatform` entities, the room has no moving platforms. That keeps LDtk
/// as the sole gameplay source of truth for platform placement.
pub fn moving_platforms_for_room(room: &crate::rooms::RoomSpec) -> Vec<MovingPlatformState> {
    room.moving_platforms.clone()
}

/// Return a temporary collision world with all current moving platforms inserted.
///
/// The inserted blocks are solid for normal collision, but blink-passable for
/// upgraded blink pathing. This keeps debug previews, blink destination
/// resolution, and actual movement collision in agreement.
pub fn world_with_moving_platforms(
    world: &ae::World,
    platforms: &[MovingPlatformState],
) -> ae::World {
    // The room's lists are shared, and the platforms are a layer over them.
    let mut collision_world = world.clone();
    // A box platform is a block; a plank is a line.
    collision_world.blocks.add_all(
        platforms
            .iter()
            .filter(|platform| platform.plank.is_none())
            .filter(|platform| platform.is_footing())
            .map(MovingPlatformState::as_collision_block),
    );
    collision_world
        .chains
        .add_all(platforms.iter().filter(|platform| platform.is_footing()).filter_map(MovingPlatformState::as_collision_line));
    collision_world
}

#[cfg(test)]
mod tests;

/// The object occurrence of a lift a script made (`create_mechanism`): what
/// its caller retires to take the lift away alone. The lift itself is the
/// row `platform` names (its construction identity) in its room's
/// [`crate::collision::MovingPlatformSet`], where the platform domain moves
/// it; this entity is its identity among objects. When it goes, by any road,
/// the row goes with it ([`a_retired_lift_leaves_its_room`]).
#[derive(bevy_ecs::component::Component, Clone, Debug, PartialEq, Eq)]
pub struct MechanismLift {
    pub platform: String,
}

/// Saved with its occurrence: a lift recreated by a room restore must still
/// name its row, or its next retirement leaves the platform behind.
impl ae::snapshot::SnapshotState for MechanismLift {
    fn encode(&self, out: &mut Vec<u8>) {
        ae::snapshot::put_str(out, &self.platform);
    }

    fn decode(reader: &mut ae::snapshot::Reader<'_>) -> Option<Self> {
        Some(Self { platform: reader.str()?.to_owned() })
    }
}

/// A lift's occurrence that leaves takes its row out of its own live room's
/// platform set, and out of no other room's: the same identity can name a
/// row in another live copy of the room.
pub fn a_retired_lift_leaves_its_room(
    removed: bevy_ecs::observer::On<bevy_ecs::lifecycle::Remove, MechanismLift>,
    mut commands: bevy_ecs::system::Commands,
    lifts: bevy_ecs::system::Query<(&MechanismLift, &ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance)>,
    mut roots: bevy_ecs::system::Query<
        (&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, &mut crate::collision::MovingPlatformSet),
        bevy_ecs::query::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
) {
    let Ok((lift, room)) = lifts.get(removed.entity) else { return };
    for (live, mut set) in &mut roots {
        if *live == room.0 && set.0.iter().any(|row| row.id == lift.platform) {
            for mut row in set.0.extract_if(.., |row| row.id == lift.platform) {
                if let Some(reply) = row.take_drive_reply() {
                    commands.queue(move |world: &mut bevy_ecs::world::World| {
                        ambition_platformer2d_shared_tangle::action_results::publish_outcome(
                            world, Some(&reply), &drive::GONE, Vec::new(),
                        );
                    });
                }
            }
        }
    }
}
