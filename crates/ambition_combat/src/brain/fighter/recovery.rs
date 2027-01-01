//! Lower fighter perception and body capabilities into the shared movement-kernel
//! recovery probe.
//!
//! The probe searches the buttons-only baseline and each authored recovery route,
//! returning whether this steering policy found a route within its bounded horizon.
//! A negative result is not proof that the body cannot recover; movement external to
//! the kernel is outside this model. Terrain is limited to perceived geometry and the
//! stage envelope uses zero blast margins, so the probe does not plan with information
//! the fighter cannot observe.
use ambition_platformer2d_core as ae;

use ambition_characters::perception::{SolidKind, WorldView};

/// How long the probe watches.
pub const RECOVERY_PROBE_SECONDS: f32 = 2.0;

/// Body capabilities passed directly to the movement recovery kernel.
/// Routes are kept separate: the kit states what the body can do, while a route
/// states one authored action to probe from the current position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyKit {
    pub abilities: ae::AbilitySet,
    pub movement: ae::MovementTuning,
    /// The model the body is stepped by. `None` steps it by the axis law
    /// built from `movement`, which is wrong for any other model: a momentum
    /// rider flown as an axis body steers its air like somebody else.
    pub model: Option<ae::MotionModelSpec>,
}

/// Where a rolled line left the ground, in the terms the kernel needs to take it
/// from there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecoveryQuery {
    pub pos: ae::Vec2,
    pub vel: ae::Vec2,
    /// Mid-air jumps this line has NOT spent. A line that burned its jump
    /// getting into trouble is asked about the body it left behind, not the one
    /// it started as.
    pub air_jumps_left: u8,
}

/// How many authored routes one lens will spend kernel time on.
///
/// a bound, not a taste. Each route is a whole `probe_recovery` — three
/// efforts of up to [`RECOVERY_PROBE_SECONDS`] — and the lens is queried once
/// per rolled movement line, so the cost is linear in this number. Three plus
/// the buttons-only baseline is four searches per query, which is what a body
/// with a real repertoire needs (a recovery, a stall, and one more) and far
/// short of the dozen a full kit would offer.
///
/// the routes are ordered by [`ambition_characters::brain::fighter::options::lifting_candidates`] and the
/// cut is a prefix of that order, so which three get probed never depends on
/// iteration luck (ADR 0023).
pub const MAX_PROBED_ROUTES: usize = 3;

/// Which route got the body home, and what the search saw.
///
/// `route` is the whole product: `None` with a positive outlook means *"you
/// are getting back without throwing anything"*, `Some(i)` names the route that
/// worked, and `None` with a negative means no search this lens ran found
/// anything. Those are three different instructions to a caller and the old
/// boolean could express one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteVerdict {
    pub outlook: ae::movement::recovery::RecoveryOutlook,
    /// Index into the routes this lens was built with.
    pub route: Option<usize>,
}

impl RouteVerdict {
    pub fn regained(self) -> bool {
        self.outlook.regained()
    }
}

/// A decision's recovery lens, lowered the first time a question needs it.
///
/// The lowering allocates one [`ae::Block`] per perceived solid. A grounded
/// decision outside Recovery asks nothing of it unless a rolled line leaves
/// the ground or a chosen move throws its owner, so a decision holds the
/// recipe and builds at most once, on the first question.
pub struct PreparedLens<'a> {
    built: std::cell::OnceCell<Option<RecoveryLens>>,
    build: std::cell::Cell<Option<Box<dyn FnOnce() -> Option<RecoveryLens> + 'a>>>,
}

impl<'a> PreparedLens<'a> {
    /// Build with `build` on the first [`Self::get`].
    pub fn lazy(build: impl FnOnce() -> Option<RecoveryLens> + 'a) -> Self {
        Self {
            built: std::cell::OnceCell::new(),
            build: std::cell::Cell::new(Some(Box::new(build))),
        }
    }

    /// A lens already in hand, or none.
    pub fn ready(lens: Option<RecoveryLens>) -> Self {
        Self {
            built: std::cell::OnceCell::from(lens),
            build: std::cell::Cell::new(None),
        }
    }

    pub fn get(&self) -> Option<&RecoveryLens> {
        self.built
            .get_or_init(|| self.build.take().and_then(|build| build()))
            .as_ref()
    }
}

/// A perceived stage plus a body's kit and the routes it could press, ready to
/// answer recovery questions.
///
/// Built at most once per decision ([`PreparedLens`]) and queried per rolled
/// line: the world lowering is the expensive half and it does not change
/// between the lines of a single decision.
#[derive(Clone, Debug)]
pub struct RecoveryLens {
    pub(super) custom_motion: Option<std::sync::Arc<(ae::MotionModel, ae::movement::MotionKernels)>>,
    world: ae::World,
    /// The stage box's own origin, subtracted from everything. `ae::World` is a
    /// `0..size` box while a [`ambition_characters::perception::StageView`] is an AABB
    /// anywhere, so the lowering TRANSLATES rather than assuming the two agree.
    /// Translation changes no distance, no velocity and no gravity direction, so
    /// the verdict is unchanged by it.
    origin: ae::Vec2,
    kit: BodyKit,
    frame: ae::MotionFrame,
    body_size: ae::Vec2,
    /// `+1` or `-1` along `frame.side()`. Two mirrored bodies have opposite
    /// facings, so a tie that the facing decides stays mirrored (Q49).
    facing: f32,
    /// The buttons-only search. Every armed search is this one plus a burst, so
    /// the horizon and timestep can never differ between routes.
    probe: ae::movement::recovery::RecoveryProbe,
    /// the displacements this body could throw, in probe order. Capped at
    /// [`MAX_PROBED_ROUTES`].
    routes: Vec<ambition_entity_catalog::RecoveryRoute>,
}

/// How far past `room` the `death` envelope reaches, as the kernel's three
/// margins: along `down` (fall), across it (side) and against it (rise). An
/// infinite reach is `None` — the kernel's "this direction is not a blast zone".
///
/// `down` is read on its dominant axis, the inverse of the builder that made
/// `death` from the margins, so the two agree for every axis-aligned gravity.
fn margins_beyond(
    room: ae::Aabb,
    death: ae::Aabb,
    down: ae::Vec2,
) -> (f32, Option<f32>, Option<f32>) {
    let finite = |margin: f32| (margin.is_finite()).then_some(margin.max(0.0));
    let beyond_max = death.max - room.max;
    let beyond_min = room.min - death.min;
    let (fall, rise, side) = if down.y.abs() >= down.x.abs() {
        if down.y >= 0.0 {
            (beyond_max.y, beyond_min.y, beyond_max.x.max(beyond_min.x))
        } else {
            (beyond_min.y, beyond_max.y, beyond_max.x.max(beyond_min.x))
        }
    } else if down.x >= 0.0 {
        (beyond_max.x, beyond_min.x, beyond_max.y.max(beyond_min.y))
    } else {
        (beyond_min.x, beyond_max.x, beyond_max.y.max(beyond_min.y))
    };
    // The fall margin is never open in the kernel: a world always has a bottom.
    let fall = if fall.is_finite() {
        fall.max(0.0)
    } else {
        ae::World::DEFAULT_FALL_OUT_MARGIN
    };
    (fall, finite(side), finite(rise))
}

impl RecoveryLens {
    /// Lower a view, a kit and a set of routes into something
    /// [`ae::movement::recovery::probe_recovery`] can be run against.
    ///
    /// `None` when the view names no stage (there is no envelope to fall out of),
    /// when the stage is degenerate, or when the body's gravity is zero — a
    /// free-mover has no fall to recover from and the frame cannot be built.
    ///
    /// `routes` may be empty, and for every seat that is not a platform
    /// fighter it is. An empty set leaves the lens exactly as it was before any
    /// of this existed: one buttons-only search, bounded by
    /// [`ae::movement::recovery::RecoveryPolicy::DRIFT_AND_JUMP`].
    pub fn from_view(
        view: &WorldView,
        kit: BodyKit,
        routes: &[ambition_entity_catalog::RecoveryRoute],
        dt: f32,
    ) -> Option<Self> {
        let stage = view.stage;
        if !stage.is_known() {
            return None;
        }
        let size = stage.bounds.max - stage.bounds.min;
        if !(size.x > 0.0 && size.y > 0.0) {
            return None;
        }
        let down = view.self_view.gravity_down.normalize_or_zero();
        let frame = ae::MotionFrame::from_acceleration(down * kit.movement.gravity)?;
        let origin = stage.bounds.min;
        // Ordered exactly as the view lists them, which is the order the room's
        // own `world.blocks` were in (ADR 0023: no iteration luck).
        // ⛔ A solid this body passes (`open_for_self`: a gate open to it) is
        // no floor and no wall to it, as the floor queries already read it.
        // Lowered, the forecast landed the body on a gate it falls through.
        let blocks = view
            .terrain
            .iter()
            .filter(|solid| !solid.open_for_self)
            .map(|solid| {
                let min = solid.aabb.min - origin;
                let extent = solid.aabb.max - solid.aabb.min;
                match solid.kind {
                    // A blink wall is full collision to a body that cannot blink
                    // through it, and whether it CAN is the kernel's call, not
                    // this lowering's — perception has already distilled the tier
                    // away, so the conservative solid is what is left.
                    SolidKind::Solid | SolidKind::BlinkWall => {
                        ae::Block::solid("perceived", min, extent)
                    }
                    SolidKind::OneWay => ae::Block::one_way("perceived", min, extent),
                    SolidKind::Hazard => ae::Block::hazard("perceived", min, extent),
                }
            })
            .collect();
        // ⛔⛔ THE LENS DIES WHERE THE GAME DIES, and the game dies PAST the
        // room, not at it. The kernel resets a body beyond the room plus the
        // margins the stage authored, and Smash authors 400 px each side and
        // 240 above and below. This lens killed at the room box: measured
        // 2026-10-29 in the George mirror, 64 of one seat's 131 failed searches
        // began from a body outside the room, alive, with the platform in view
        // — every route refused from a position the game had not lost. The
        // margins are the death line less the room, read off the same view, on
        // the axis gravity names; an edge the stage never closed stays open
        // here too.
        let (fall, side, rise) = margins_beyond(stage.bounds, view.death_line(), down);
        let mut world = ae::World::new("perceived stage", size, ae::Vec2::ZERO, blocks)
            .with_fall_out_margin(fall);
        if let Some(side) = side {
            world = world.with_side_out_margin(side);
        }
        if let Some(rise) = rise {
            world = world.with_rise_out_margin(rise);
        }
        Some(Self {
            custom_motion: None,
            world,
            origin,
            kit,
            frame,
            body_size: view.self_view.half_extent * 2.0,
            facing: if view.self_view.facing < 0.0 { -1.0 } else { 1.0 },
            probe: ae::movement::recovery::RecoveryProbe::seconds(RECOVERY_PROBE_SECONDS, dt),
            routes: routes.iter().take(MAX_PROBED_ROUTES).copied().collect(),
        })
    }

    /// The body this lens probes, as this line left it.
    fn scratch(&self, at: RecoveryQuery) -> ae::BodyClusterScratch {
        // the velocity is said at CONSTRUCTION, not patched on after: the whole
        // point of this scratch is "the body as this line left it", and its speed
        // is part of that state rather than a change to it.
        let mut body =
            ae::BodyClusterScratch::new_with_abilities(at.pos - self.origin, self.kit.abilities)
                .with_velocity(at.vel);
        // The body's OWN movement law, not the engine default a scratch body is
        // born with. A character that authors its own gravity, air accel or jump
        // is probed as itself, and by its own model.
        body.model = match (&self.custom_motion, self.kit.model) {
            (Some(entry), _) => entry.0.clone(),
            (None, Some(spec)) => ae::MotionModel::of_spec(spec),
            (None, None) => ae::MotionModel::axis_swept(self.kit.movement.axis_swept_params()),
        };
        body.kinematics.canonical_size = self.body_size;
        body.base_size.base_size = self.body_size;
        body.ground.on_ground = false;
        // NOT a refresh. `new_with_abilities` hands out a full air-jump budget
        // and the question is about the body as this line left it — a line that
        // already spent its jump must be probed without it.
        body.jump.air_jumps_available = at.air_jumps_left;
        body
    }

    /// This lens's search, armed with one BURST's displacement.
    fn armed(&self, speed: f32, side: f32, after_s: f32) -> ae::movement::recovery::RecoveryProbe {
        // ⭐ AN ARMED SEARCH WATCHES UNTIL ITS BODY LANDS OR DIES. A burst
        // lifts the body, so the plain search's two seconds can end with it
        // still in the air over the stage, a negative that is neither a
        // landing nor a reset. Measured 2026-12-01, George mirror:
        // `excluded_middle` (1020 px/s after 0.18 s) under gravity 1150 and a
        // 310 px/s fall cap is airborne for about 2.5 s beside the stage.
        // The bound: the windup, the rise to the apex, and a fall from that
        // apex through the world's whole height and both vertical margins at
        // the body's own fall cap (plus the time to reach the cap). Past it
        // the body has landed or left the world, and a search that does
        // either sooner stops sooner, so only the arcs that outlived the
        // plain search cost more.
        let gravity = self.kit.movement.gravity;
        let fall_cap = self.kit.movement.max_fall_speed;
        let arc_s = if gravity > 0.0 && fall_cap > 0.0 && speed > 0.0 {
            let rise_s = speed / gravity;
            let apex = speed * speed / (2.0 * gravity);
            let edges = &self.world.edges;
            let drop = apex + self.world.size.y + edges.fall + edges.rise.unwrap_or(0.0);
            after_s + rise_s + fall_cap / gravity + drop / fall_cap
        } else {
            0.0
        };
        let probe = if arc_s.is_finite() && arc_s > self.probe.steps as f32 * self.probe.dt {
            ae::movement::recovery::RecoveryProbe::seconds(arc_s, self.probe.dt)
        } else {
            self.probe
        };
        probe.with_policy(
            ae::movement::recovery::RecoveryPolicy::drift_jump_and_burst(
                ae::movement::recovery::RecoveryBurst {
                    // Body-local: `+y` is toward the feet, so a lift is negative,
                    // and `+x` is toward the facing the effort is steering.
                    local: ae::Vec2::new(side, -speed),
                    // The windup, in kernel steps of THIS probe.
                    at_step: (after_s / self.probe.dt.max(f32::EPSILON)).round().max(0.0) as usize,
                },
            ),
        )
    }

    /// The nearest thing in this lens's world a body could come to rest on, in
    /// lens coordinates. `None` for a perceived stage with no solids at all.
    fn nearest_support(&self, from: ae::Vec2) -> Option<ae::Vec2> {
        self.world
            .blocks
            .iter()
            // Nobody rests on a hazard.
            .filter(|block| block.kind != ae::BlockKind::Hazard)
            .map(|block| {
                let aabb = block.aabb;
                let clamped = ae::Vec2::new(
                    from.x.clamp(aabb.min.x, aabb.max.x),
                    from.y.clamp(aabb.min.y, aabb.max.y),
                );
                (clamped, clamped.distance_squared(from))
            })
            .min_by(|a, b| {
                // The offset along the side the body faces.
                let ahead = |point: ae::Vec2| (point - from).dot(self.frame.side()) * self.facing;
                a.1.partial_cmp(&b.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    // ⛔ MIRROR (Q49): two supports at one distance were told
                    // apart by `(x, y)` only, so the left one won for both
                    // mirrored bodies. The support on the side the body faces
                    // wins. The `(x, y)` order is left for two points at one
                    // offset along the side, which a reflection does not swap.
                    .then_with(|| ahead(b.0).total_cmp(&ahead(a.0)))
                    .then_with(|| {
                        (a.0.x, a.0.y)
                            .partial_cmp(&(b.0.x, b.0.y))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
            })
            .map(|(point, _)| point)
    }

    /// ⭐⭐ A ROUTE THAT CARRIES THE BODY, ASKED THE SAME WAY A BURST IS.
    ///
    /// A teleport and a summoned steerable mount differ in every way except the
    /// one this search is about: each puts the body up to `carry` closer to
    /// something it can stand on, and then it is an ordinary falling body again
    /// — which is the half the kernel is the authority on. So the carry is
    /// applied to the POSITION and the buttons-only probe answers from there.
    ///
    /// ⛔ IT DOES NOT SIMULATE THE RIDE. Seconds of steering under a live
    /// opponent is not a thing this probe models, and pretending to would make
    /// the search confidently wrong. What it models is the claim the author
    /// made: *this gets you home from within this far*. The COST of the route —
    /// a teleport is instant and a five-second ride is five seconds of being
    /// shot at — is a different question and belongs to the scorer.
    ///
    /// ⛔ AND IT CARRIES NO VELOCITY. A body that arrives somewhere else arrives
    /// there having stopped, which is what both roads actually do.
    fn carried(&self, at: RecoveryQuery, carry: Option<f32>) -> ae::movement::recovery::RecoveryOutlook {
        let here = at.pos - self.origin;
        let landed = match self.nearest_support(here) {
            Some(support) => {
                // ⛔ AIMED ABOVE THE LEDGE, NOT AT IT. The nearest point ON a
                // solid is inside the solid as far as the kernel is concerned,
                // and a body dropped there resets rather than lands. A ride ends
                // by putting its rider OVER something and letting go, which is a
                // body-height against gravity from the surface it is over.
                let target = support - self.frame.down() * self.body_size.y;
                let toward = (target - here).normalize_or_zero();
                carry.map_or(target, |reach| here + toward * reach.min(target.distance(here)))
            }
            None => here,
        };
        let moved = RecoveryQuery {
            pos: landed + self.origin,
            vel: ae::Vec2::ZERO,
            air_jumps_left: at.air_jumps_left,
        };
        let body = self.scratch(moved);
        self.probe_buttons(&body)
    }

    /// A tether from `at`: its move's burst, when that alone gets home;
    /// otherwise the line, which takes her up to `reach` toward the nearest
    /// support. The line is judged from where she throws the move, before
    /// the burst lifts her, so it never certifies more than the line reaches.
    fn tethered(
        &self,
        at: RecoveryQuery,
        body: &ae::BodyClusterScratch,
        reach: f32,
        speed: f32,
        side: f32,
        at_s: f32,
    ) -> ae::movement::recovery::RecoveryOutlook {
        if speed > 0.0 {
            let burst = self.search(body, self.armed(speed, side, at_s));
            if burst.regained() {
                return burst;
            }
        }
        self.carried(at, Some(reach))
    }

    /// ASK THE KERNEL WHICH OF THIS BODY'S ACTIONS IS USEFUL FROM HERE.
    ///
    /// The buttons-only search first, then each route in order, stopping at the
    /// first one that regains support.
    ///
    /// That makes a scalar into a recovery ontology: any move with a positive lift is *the way
    /// home*, a tiny rising aerial outranks a grapple that trades its energy for distance, and the
    /// route that would actually have worked is never explored. Usefulness is a question about the
    /// CURRENT STATE and the only authority on it is the movement kernel, so the kernel is asked.
    ///
    /// the buttons-only baseline goes first on purpose. A body that is
    /// already getting home does not need to throw anything, and a caller told
    /// so can save the move — which is a real fighting-game fact (spending your
    /// recovery early is how you die to an edgeguard) that fell out of the
    /// ordering rather than being encoded.
    ///
    /// the negative belongs to the LAST search run. When nothing regains,
    /// the outlook returned is the widest search's, and its
    /// `NoSupportFoundBy { search, .. }` names that policy — so a consumer
    /// reading `bounded_by()` learns what the final attempt spent, not what
    /// every attempt spent. Still a bounded claim, and now bounded by a strictly
    /// wider search than before.
    pub fn best_route(&self, at: RecoveryQuery) -> RouteVerdict {
        let body = self.scratch(at);
        let mut last = self.probe_buttons(&body);
        if last.regained() {
            return RouteVerdict {
                outlook: last,
                route: None,
            };
        }
        for (index, route) in self.routes.iter().enumerate() {
            let Some(outlook) = self.probe_route(at, &body, *route) else { continue };
            last = outlook;
            if last.regained() {
                return RouteVerdict {
                    outlook: last,
                    route: Some(index),
                };
            }
        }
        RouteVerdict {
            outlook: last,
            route: None,
        }
    }

    /// Whether the buttons alone bring the body home from `at`: the first
    /// search of [`Self::best_route`], for a caller that does not ask which
    /// move would help when they do not. The other searches cost far more.
    pub fn drifts_home(&self, at: RecoveryQuery) -> bool {
        self.probe_buttons(&self.scratch(at)).regained()
    }

    fn probe_buttons(&self, body: &ae::BodyClusterScratch) -> ae::movement::recovery::RecoveryOutlook {
        self.search(body, self.probe)
    }

    /// `probe`, with the effort that steers toward the nearest support first:
    /// the lens asks whether support is regained, and that effort is the one
    /// most likely to say so without the others.
    fn search(
        &self,
        body: &ae::BodyClusterScratch,
        probe: ae::movement::recovery::RecoveryProbe,
    ) -> ae::movement::recovery::RecoveryOutlook {
        let probe = probe.toward(self.homeward(body.kinematics.pos));
        ae::movement::recovery::probe_recovery_with(&self.world, body, self.frame, probe,
            self.custom_motion.as_ref().map(|entry| &entry.1), |_, _| {})
    }

    /// The side the nearest support is on, or `0` above or below it.
    fn homeward(&self, from: ae::Vec2) -> f32 {
        self.nearest_support(from).map_or(0.0, |support| {
            let across = (support - from).dot(self.frame.side());
            if across.abs() < 1.0 { 0.0 } else { across }
        })
    }

    /// Whether THROWING `route` from `at` still regains support: the route's own
    /// search, without the buttons-only one first. `true` for a route that moves
    /// nothing.
    ///
    /// The question an attack asks of a move that is also a way home: the lens
    /// is the only part of the brain that knows the body's own gravity, and a
    /// rise that leaves through the top dies there however well it hits.
    pub fn route_survives(
        &self,
        at: RecoveryQuery,
        route: ambition_entity_catalog::RecoveryRoute,
    ) -> bool {
        self.probe_route(at, &self.scratch(at), route).is_none_or(|outlook| outlook.regained())
    }

    fn probe_route(
        &self,
        at: RecoveryQuery,
        body: &ae::BodyClusterScratch,
        route: ambition_entity_catalog::RecoveryRoute,
    ) -> Option<ae::movement::recovery::RecoveryOutlook> {
        use ambition_entity_catalog::RecoveryRoute;
        use ae::movement::recovery::probe_recovery_with;
        Some(match route {
            RecoveryRoute::None => return None,
            RecoveryRoute::Burst { speed, side, at_s } => {
                self.search(body, self.armed(speed, side, at_s))
            }
            RecoveryRoute::Tether { reach, speed, side, at_s } => self.tethered(at, body, reach, speed, side, at_s),
            RecoveryRoute::ReturnToSupport => self.carried(at, None),
            RecoveryRoute::Wire(wire) => {
                let catch = (wire.at_s / self.probe.dt).round() as usize;
                let rate = ae::movement::winch_rate_for(wire.rise, wire.lift_s, wire.release_rise);
                probe_recovery_with(&self.world, body, self.frame, self.probe.toward(self.homeward(body.kinematics.pos)),
                    self.custom_motion.as_ref().map(|entry| &entry.1), |step, scratch| {
                    if step == catch {
                        ae::catch_the_wire(
                            &mut scratch.model, scratch.kinematics.pos, self.frame, wire.rope_length,
                            wire.lift_s, rate, wire.max_angle, wire.swing_accel, wire.release_rise,
                        );
                    }
                })
            }
            carrying => self.carried(at, Some(carrying.carry())),
        })
    }

    /// Drive the real kernel from `at` and report what it found, over every
    /// route this body owns.
    pub fn outlook(&self, at: RecoveryQuery) -> ae::movement::recovery::RecoveryOutlook {
        self.best_route(at).outlook
    }

    /// [`Self::outlook`], reduced to the one bit the veto spends.
    pub fn regains_support(&self, at: RecoveryQuery) -> bool {
        self.best_route(at).regained()
    }
}

#[cfg(test)]
mod tests;
