//! A seat that navigation drives: the player's own body goes to a goal by the
//! room's surface graph, with the input a person would give.
//!
//! A game's autoplay policy says what it wants this frame ([`AutopilotOrder`]):
//! nothing, one frame of its own input, or a goal. For a goal the autopilot
//! takes the surface graph of the player's room for the player's own body,
//! follows the route with [`RouteFollower`] (the follower every navigating
//! body uses, with `follow_leg`, the rule each leg of the graph was rolled out
//! with), and writes each step's input into [`ScriptedControls`]. So the
//! simulation receives what a hand on a pad gives it: the same seat, the same
//! control gate, the same kernel.
//!
//! The autopilot is an INPUT SOURCE, outside the simulation's timeline, as a
//! person is. Its graphs are built on the async compute pool, never on the
//! main thread: until a graph is there, the seat is at rest. They are kept in
//! a [`NavGraphCache`] by what each one is a function of. The geometry is
//! composed and stamped again only when a part it is composed from changed
//! ([`GraphInputs`]).
//!
//! A goal in the air ([`NavGoal::Fly`]) is flown to: the autopilot turns the
//! body's flight on, plans a route through the room's air (the graph's
//! [`FlightMap`], built with it) and follows it with `follow_flight`. A goal on
//! a surface turns flight off first.
//!
//! The graph is built over what the body collides with that does not move:
//! the room's authored geometry, and the parts of its overlay that do not move
//! ([`ambition_platformer2d_world::collision::RoomCollision::still_overlay`]).
//! Exits that take a body on overlap are avoided: a leg through one would
//! leave the room. Platforms in motion are excluded.

use ambition_platformer2d_core::{ControlButton, ControlButtons};
use bevy::prelude::*;
use bevy::tasks::{futures::check_ready, AsyncComputeTaskPool, Task};

use ambition_platformer2d_core as ae;
use ae::AabbExt;
use ae::navigation::{
    approach_point, follow_flight, leg_stick_y, FlightFacts, FlightProgress, FollowFacts, Followed, LegFacts, LegInput,
    RouteFollower,
};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_platformer2d_shared_tangle::markers::PrimaryPlayer;
use ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay;
use ambition_platformer2d_world::collision::{CollisionWorld, GeometryRevision};
use ambition_platformer2d_world::navigation::{DirectWalk, FlightMap, FlightSearch, NavGraph, NavGraphCache, NavGraphKey, NavMotion};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;

use crate::scripted_input::ScriptedControls;

/// The graphs kept: rooms times the forms the player takes in them.
const GRAPHS_KEPT: usize = 8;
/// After a goal is given up, frames before the autopilot tries it again: the
/// room can change (a gate opens, a block breaks).
const RETRY_FRAMES: u32 = 60;
/// A stick past this is a press of that direction, for the `*_pressed` edges.
const PRESS_THRESHOLD: f32 = 0.5;
/// Frames after a press of the flight toggle before another: the press is an
/// edge, and the simulation takes it on its next tick.
const TOGGLE_FRAMES: u32 = 10;
/// Frames a flight may go without coming nearer its goal before it is planned
/// again from where the body is.
const FLIGHT_STALL_FRAMES: u32 = 90;
/// A point farther than this is "far" to the walk (px), as for a brain.
const FAR_BEYOND: f32 = 160.0;
/// The walk to a far point, as a part of the body's top speed.
const FAR_PACE_FRACTION: f32 = 0.5;
/// The walk to a near point (px/s): slow enough to stop on it.
const NEAR_PACE: f32 = 120.0;

/// Where a goal is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NavGoal {
    /// Stand on the surface under this point, as near to it as the body can.
    Stand(ae::Vec2),
    /// Be in the air with the body's centre at this point, by flight. For a
    /// body that can fly.
    Fly(ae::Vec2),
    /// Enter an opening with the body's collision box. A nearby point
    /// outside the opening does not complete this goal.
    FlyInto(ae::Aabb),
}

/// What the autoplay policy wants of the seat this frame. Written by a game's
/// policy in `scripted_input::AutoplayPolicy`, read by [`drive_autopilot`].
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum AutopilotOrder {
    /// The seat is at rest.
    #[default]
    Idle,
    /// This input, this frame: a press of the game's own (a transformation).
    Press(ae::ControlFrame),
    /// Go to the goal by the room's graph.
    GoTo(NavGoal),
}

/// What the autopilot came to on its last frame. For tests and instruments.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AutopilotStatus {
    #[default]
    Idle,
    /// The graph of the room for this body is being built.
    Building,
    /// On the way to the goal.
    Going,
    /// At the goal.
    Arrived,
    /// No route to the goal, or its legs failed: tried again after a time.
    NoRoute,
    /// The body has no graph in this room (the envelope cannot measure it).
    NoGraph,
}

/// What a graph is a function of in the body: a form with another tuning has
/// another graph.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BodyTuning {
    spec: ae::movement::MotionModelSpec,
    abilities: ae::AbilitySet,
    size: ae::Vec2,
    material: ae::frame::BodyMaterial,
    base_size: ae::BodyBaseSize,
    frame: ae::MotionFrame,
}

/// A flight under way: its route, the point it flies to, and what it was
/// planned for.
#[derive(Default)]
struct Flight {
    search: FlightSearch,
    route: Vec<ae::Vec2>,
    next: usize,
    /// The goal and the graph the route is for. Another of either is planned
    /// again.
    planned: Option<(NavGoal, NavGraphKey)>,
    /// The nearest the body came to the goal, and the frames since.
    nearest: f32,
    since_nearer: u32,
}

impl Flight {
    /// One frame of a flight through `map`, the air of `graph`'s room
    /// (the graph of `key`): plan the route when the goal or the room is new
    /// or the flight is stuck, and fly it.
    fn step(
        &mut self,
        map: &FlightMap,
        graph: &NavGraph,
        key: NavGraphKey,
        goal: NavGoal,
        kin: &ae::BodyKinematics,
        half: ae::Vec2,
    ) -> (LegInput, AutopilotStatus) {
        let (at, arrival_region) = match goal {
            NavGoal::Fly(at) => (at, None),
            NavGoal::FlyInto(opening) => (opening.center(), Some(ae::Aabb { min: opening.min - half, max: opening.max + half })),
            NavGoal::Stand(_) => unreachable!("a flight has an air goal"),
        };
        let distance = (at - kin.pos).length();
        if distance + 1.0 < self.nearest {
            self.nearest = distance;
            self.since_nearer = 0;
        } else {
            self.since_nearer += 1;
        }
        if self.planned != Some((goal, key)) || self.since_nearer > FLIGHT_STALL_FRAMES {
            self.planned = Some((goal, key));
            self.nearest = distance;
            self.since_nearer = 0;
            self.next = 1;
            match arrival_region {
                Some(region) => { map.route_into(kin.pos, region, &mut self.search, &mut self.route); }
                None => { map.route(kin.pos, at, &mut self.search, &mut self.route); }
            }
        }
        if self.route.is_empty() {
            return (LegInput::default(), AutopilotStatus::NoRoute);
        }
        let facts = FlightFacts { center: kin.pos, vel: kin.vel, side: graph.ground.frame.side, down: graph.ground.frame.down, law: map.law, arrival_region,
            in_one_way: map.in_one_way(kin.pos) };
        match follow_flight(&self.route, self.next, &facts) {
            (input, FlightProgress::Going(next)) => {
                self.next = next;
                (input, AutopilotStatus::Going)
            }
            (input, FlightProgress::Arrived) => (input, AutopilotStatus::Arrived),
        }
    }
}

/// A press of the flight toggle, at most one in `TOGGLE_FRAMES`.
fn toggle_flight(wait: &mut u32) -> LegInput {
    if *wait > 0 {
        return LegInput::default();
    }
    *wait = TOGGLE_FRAMES;
    LegInput { fly_toggle: true, ..LegInput::default() }
}

/// A graph that is being built, and the key it is for.
struct PendingGraph {
    key: NavGraphKey,
    /// The graph, and the body's motion when the build measured it.
    task: Task<(Option<Option<NavMotion>>, Option<NavGraph>)>,
}

/// What the graph of the player's room is composed from: the room's authored
/// geometry, the parts of its overlay that do not move, and the exits it
/// avoids. Equal to the last frame's: the same world, so the same key. Each
/// part is compared whole, so a change that keeps a count (a block moved, a
/// water region added in place of a carve) is a change.
struct GraphInputs {
    geometry: GeometryRevision,
    overlay: FeatureEcsWorldOverlay,
    exits: Vec<ae::Aabb>,
}

impl GraphInputs {
    fn same_as(&self, other: &Self) -> bool {
        self.geometry == other.geometry && self.overlay.composes_like(&other.overlay) && self.exits == other.exits
    }
}

/// The autopilot's state: the follower, the graphs and the one being built.
#[derive(Resource)]
pub struct Autopilot {
    follower: RouteFollower,
    graphs: NavGraphCache,
    pending: Option<PendingGraph>,
    /// The graph's inputs and the body on the frame `wanted` was made.
    inputs: Option<GraphInputs>,
    body: Option<BodyTuning>,
    /// The graph of the room as it is now. It is followed once it is built
    /// and no leg is under way: until then the body goes on by `active`.
    wanted: Option<NavGraphKey>,
    /// The graph the follower's legs are from, and the room and body it is
    /// for: in another room, or for another body, it is no graph at all.
    active: Option<NavGraphKey>,
    active_for: Option<(Option<InRoomInstance>, BodyTuning)>,
    /// The goal the follower holds, as the order gave it.
    goal: Option<NavGoal>,
    retry_in: u32,
    /// Frames before a recovery may spend another air jump.
    air_jump_wait: u32,
    flight: Flight,
    /// Frames before the flight toggle may be pressed again.
    toggle_wait: u32,
    last: ae::ControlFrame,
    status: AutopilotStatus,
}

impl Default for Autopilot {
    fn default() -> Self {
        Self {
            follower: RouteFollower::default(),
            graphs: NavGraphCache::with_capacity(GRAPHS_KEPT),
            pending: None,
            inputs: None,
            body: None,
            wanted: None,
            active: None,
            active_for: None,
            goal: None,
            retry_in: 0,
            air_jump_wait: 0,
            flight: Flight::default(),
            toggle_wait: 0,
            last: ae::ControlFrame::default(),
            status: AutopilotStatus::Idle,
        }
    }
}

impl Autopilot {
    pub fn status(&self) -> AutopilotStatus {
        self.status
    }

    /// The graph the autopilot follows now, if it is built.
    pub fn graph(&self) -> Option<&NavGraph> {
        self.active.as_ref().and_then(|key| self.graphs.get(key)).flatten()
    }
}

/// Runs before the sampled input is written into the seat.
#[derive(bevy::ecs::schedule::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AutopilotDrive;

/// Install the autopilot. `scripted_input::install_autoplay` calls it.
pub fn install(app: &mut App) {
    app.init_resource::<AutopilotOrder>();
    app.init_resource::<Autopilot>();
    app.add_systems(ambition_platformer2d_runtime::input_sampling::LocalInputSampling,
        (drive_autopilot, report_autopilot).chain().in_set(AutopilotDrive));
}

type PlayerBody<'a> = (
    &'a ae::BodyKinematics,
    &'a ae::BodyGroundState,
    Option<&'a ae::BodyWallState>,
    &'a ae::movement::MotionModel,
    &'a ae::BodyAbilities,
    &'a ae::BodyBaseSize,
    &'a ResolvedMotionFrame,
    Option<&'a InRoomInstance>,
    &'a ae::BodyFlightState,
);

/// One frame of the autopilot: the order in, the seat's input out.
pub fn drive_autopilot(
    order: Res<AutopilotOrder>,
    mut pilot: ResMut<Autopilot>,
    kernels: Option<Res<ae::movement::MotionKernels>>,
    mut script: ResMut<ScriptedControls>,
    clock: Res<ambition_platformer2d_runtime::input_sampling::LocalInputClock>,
    collision: CollisionWorld,
    specs: Option<LiveRoomSpecs>,
    players: Query<(Entity, PlayerBody), With<PrimaryPlayer>>,
) {
    let pilot = &mut *pilot;
    let goal = match *order {
        AutopilotOrder::Idle => {
            pilot.follower.stop();
            pilot.goal = None;
            pilot.status = AutopilotStatus::Idle;
            script.0 = pilot.edges(LegInput::default());
            return;
        }
        AutopilotOrder::Press(frame) => {
            let frame = if order.is_changed() { frame } else { frame.levels_only() };
            script.0 = frame;
            pilot.last = frame;
            return;
        }
        AutopilotOrder::GoTo(goal) => goal,
    };
    let dt = clock.dt;
    let Ok((entity, (kin, ground, wall, model, abilities, base_size, frame, in_room, flight))) = players.single() else {
        script.0 = pilot.edges(LegInput::default());
        return;
    };
    let Some(room) = collision.room(in_room) else {
        script.0 = pilot.edges(LegInput::default());
        return;
    };
    let motion = frame.get();
    let body = BodyTuning {
        spec: model.spec(),
        abilities: abilities.abilities,
        // The standing shape at the body's scale, not its stance this frame:
        // a crouch is not another body. Keyed by the live size, a drop
        // through a one-way (down, held on the platform) crouched the body,
        // dropped its graph and waited for a new one, frame after frame.
        // Canonical, beside the body's scale: the probe converts its
        // controls by that scale as the runtime does.
        size: base_size.base_size,
        material: kin.material.scale_only(),
        base_size: *base_size,
        frame: motion,
    };

    // The graph's inputs and the body. When both are the last frame's, so is
    // the key: the world is composed and stamped only when one changed.
    let inputs = GraphInputs {
        geometry: room.geometry_revision(),
        overlay: room.still_overlay(),
        exits: specs
            .as_ref()
            .and_then(|specs| specs.spec_of(entity))
            .map(|spec| spec.loading_zones.iter().filter(|zone| {
                // The requested opening is a destination. Other automatic
                // exits remain obstacles to this flight.
                zone.is_ready(false) && !matches!(goal, NavGoal::FlyInto(opening) if opening == zone.aabb)
            }).map(|zone| zone.aabb).collect())
            .unwrap_or_default(),
    };
    let unchanged = pilot.inputs.as_ref().is_some_and(|kept| kept.same_as(&inputs));
    let changed = pilot.wanted.is_none() || !unchanged || pilot.body != Some(body);
    let new_world = changed.then(|| room.still_solids());
    if let Some(world) = &new_world {
        let key = NavGraphKey::new(world, &inputs.exits, body.spec, body.abilities, body.size, body.material, body.base_size, motion);
        pilot.wanted = Some(key);
        pilot.inputs = Some(inputs);
        pilot.body = Some(body);
        if pilot.pending.as_ref().is_some_and(|pending| pending.key != key) {
            pilot.pending = None;
        }
    }
    if let Some(pending) = pilot.pending.as_mut() {
        if let Some((measured, graph)) = check_ready(&mut pending.task) {
            let key = pending.key;
            pilot.pending = None;
            if let Some(measured) = measured {
                pilot.graphs.keep_motion(&key, measured);
            }
            pilot.graphs.insert(key, graph);
        }
    }
    let wanted = pilot.wanted.expect("navigation inputs have a key");
    let direct_walk = match goal {
        NavGoal::Stand(destination) if !flight.fly_enabled => Some(DirectWalk { center: kin.pos, destination }),
        _ => None,
    };
    let committed = pilot.goal == Some(goal) && pilot.follower.committed();
    let cached = pilot.graphs.get(&wanted);
    let needs_links = cached.flatten().is_some_and(|graph| {
        graph.local_only() && (pilot.status == AutopilotStatus::NoRoute
            || (!(committed && pilot.active == Some(wanted))
                && !direct_walk.is_some_and(|walk| graph.can_answer_walk(walk))))
    });
    if (cached.is_none() || needs_links) && pilot.pending.is_none() {
        let world = new_world.unwrap_or_else(|| room.still_solids());
        let exits = pilot.inputs.as_ref().expect("navigation inputs").exits.clone();
        let direct_walk = if needs_links { None } else { direct_walk };
        // Both builds use the background pool, separate from the frame's systems.
        let kernels = kernels.as_deref().cloned();
        let kept = pilot.graphs.kept_motion(&wanted).map(|motion| motion.cloned());
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let body = wanted.probe_body();
            let (measured, motion_of) = match kept {
                Some(kept) => (None, kept),
                None => {
                    let fresh = NavMotion::measure_with(&body, motion, kernels.as_ref());
                    (Some(fresh.clone()), fresh)
                }
            };
            let graph = motion_of.as_ref().and_then(|measured| {
                NavGraph::build_measured_for(&world, &exits, &body, motion, measured, Some(&**AsyncComputeTaskPool::get()), direct_walk)
            });
            (measured, graph)
        });
        pilot.pending = Some(PendingGraph { key: wanted, task });
    }
    if pilot.graph().is_some_and(NavGraph::local_only) && !committed && (pilot.active != Some(wanted) || needs_links) {
        pilot.active = None;
        pilot.follower.stop();
    }
    // The room changed (a block broke, a gate opened): the new graph is
    // followed once it is built, and not in the middle of a leg. A leg under
    // way goes on, and the follower plans again from the new graph after it.
    // In another room, or in another body (a form), the active graph is no
    // graph: drop it at once, and wait for the room's own.
    if pilot.active_for.is_some_and(|active_for| active_for != (in_room.copied(), body)) {
        pilot.active = None;
        pilot.active_for = None;
        pilot.follower.stop();
    }
    if pilot.active != pilot.wanted
        && !needs_links
        && pilot.graphs.get(&wanted).is_some()
        && !pilot.follower.committed()
    {
        pilot.active = pilot.wanted;
        pilot.active_for = Some((in_room.copied(), body));
        pilot.follower.stop();
    }
    let Some(key) = pilot.active else {
        pilot.status = AutopilotStatus::Building;
        script.0 = pilot.edges(LegInput::default());
        return;
    };
    let graph = match pilot.graphs.get(&key) {
        None => {
            pilot.status = AutopilotStatus::Building;
            script.0 = pilot.edges(LegInput::default());
            return;
        }
        Some(None) => {
            pilot.status = AutopilotStatus::NoGraph;
            script.0 = pilot.edges(LegInput::default());
            return;
        }
        Some(Some(graph)) => graph,
    };

    if dt <= 0.0 {
        script.0 = pilot.edges(LegInput::default());
        return;
    }
    pilot.toggle_wait = pilot.toggle_wait.saturating_sub(1);
    let destination = match goal {
        // A goal in the air: take off, then fly the route.
        NavGoal::Fly(_) | NavGoal::FlyInto(_) => {
            pilot.follower.stop();
            pilot.goal = Some(goal);
            let (input, status) = match graph.flight.as_ref() {
                None => (LegInput::default(), AutopilotStatus::NoGraph),
                Some(_) if !flight.fly_enabled => (toggle_flight(&mut pilot.toggle_wait), AutopilotStatus::Going),
                Some(map) => pilot.flight.step(map, graph, key, goal, kin, kin.aabb().half_size()),
            };
            pilot.status = status;
            script.0 = pilot.edges(input);
            return;
        }
        // A surface is walked to: land first. A fly leg of the surface graph
        // flies under way, and turns flight off itself.
        NavGoal::Stand(_) if flight.fly_enabled && !pilot.follower.committed() => {
            pilot.flight.planned = None;
            pilot.status = AutopilotStatus::Going;
            let input = toggle_flight(&mut pilot.toggle_wait);
            script.0 = pilot.edges(input);
            return;
        }
        NavGoal::Stand(destination) => destination,
    };
    let feet = kin.pos + graph.ground.frame.down * graph.ground.half.y;
    // A new goal, or the last one was reached or given up and its wait is
    // over. A leg past its start is not dropped for a new goal: the body is
    // in its run-up or in the air.
    let renew = pilot.goal != Some(goal) || (pilot.follower.goal.is_none() && pilot.retry_in == 0);
    if renew && !pilot.follower.committed() {
        match graph.standing_destination(destination) {
            Some(point) => pilot.follower.go_to(point),
            None => pilot.follower.stop(),
        }
        pilot.goal = Some(goal);
    }
    pilot.retry_in = pilot.retry_in.saturating_sub(1);
    let answer = pilot.follower.needs_route().map(|goal| (goal, graph.next(feet, goal)));
    // A leg's approach is given the time of the pace it is walked at (below);
    // the follower re-prices the rest when the near pace takes over.
    let ahead = pilot.follower.leg.or(match answer {
        Some((_, ae::navigation::NavNext::Leg(leg))) => Some(leg),
        _ => None,
    });
    let walk_pace = |leg: &ae::navigation::NavLeg| {
        let far = (approach_point(leg) - feet).dot(graph.ground.frame.side).abs() > FAR_BEYOND;
        if far { graph.run_speed * FAR_PACE_FRACTION } else { NEAR_PACE.min(graph.run_speed) }
    };
    let facts = FollowFacts {
        leg: LegFacts {
            feet,
            vel: kin.vel,
            on_ground: ground.on_ground,
            side: graph.ground.frame.side,
            down: graph.ground.frame.down,
            dt,
            wall: wall.and_then(|wall| wall.on_wall.then_some(wall.wall_normal_x.signum())),
            // A player runs at its top speed and stops by its own braking.
            approach: graph.approach_law(),
        },
        walk_speed: ahead.as_ref().map_or(graph.run_speed, walk_pace),
        run_speed: graph.run_speed,
        answer,
    };
    let step = pilot.follower.step(&facts);
    pilot.status = match step.followed {
        Followed::Idle if pilot.retry_in > 0 => AutopilotStatus::NoRoute,
        Followed::Idle => AutopilotStatus::Idle,
        Followed::Going => AutopilotStatus::Going,
        Followed::Arrived => AutopilotStatus::Arrived,
        Followed::NoRoute | Followed::ExecutionFailed => {
            pilot.retry_in = RETRY_FRAMES;
            AutopilotStatus::NoRoute
        }
    };
    let input = match step.input {
        // A leg's input that is not at full speed is a fraction of the body's
        // walk, and the walk is the owner's to choose, as a brain's pace is: a
        // body that comes to a point at its top speed runs past it (Mary-O's
        // cosmic form runs at 620 px/s, and ran off the edge a hop starts at).
        Some((mut input, leg)) => {
            if !input.full_speed {
                input.axis *= walk_pace(&leg) / graph.run_speed.max(1.0);
            }
            input
        }
        // In the air with no leg: a leg failed there. Come down where the
        // body can, and not where it falls.
        None if !ground.on_ground => {
            let rise = if abilities.abilities.double_jump { graph.apex_rise } else { 0.0 };
            let toward = pilot.follower.goal.unwrap_or(feet);
            match graph.landing_in_reach(feet, rise, toward) {
                Some(landing) => recover_to(graph, feet, kin.vel, landing, abilities.abilities.double_jump, &mut pilot.air_jump_wait),
                None => LegInput::default(),
            }
        }
        None => LegInput::default(),
    };
    script.0 = pilot.edges(input);
}

/// Frames a going body stands still before the report says so.
const STALL_FRAMES: u32 = 120;

/// Frames between two air jumps of a recovery: a press is an edge, and the
/// jump it gives must rise before the next is judged.
const AIR_JUMP_FRAMES: u32 = 12;

/// The input that brings a body in the air at `feet` down on `landing`: steer
/// to it at full speed, and, with an air jump, spend one when the body falls
/// below the landing's height.
fn recover_to(graph: &NavGraph, feet: ae::Vec2, vel: ae::Vec2, landing: ae::Vec2, air_jump: bool, wait: &mut u32) -> LegInput {
    *wait = wait.saturating_sub(1);
    let along = (landing - feet).dot(graph.ground.frame.side);
    let below = (landing - feet).dot(graph.ground.frame.down);
    let falling = vel.dot(graph.ground.frame.down) > 0.0;
    let jump = air_jump && falling && below < 0.0 && *wait == 0;
    if jump {
        *wait = AIR_JUMP_FRAMES;
    }
    LegInput {
        axis: (along / 16.0).clamp(-1.0, 1.0),
        full_speed: true,
        jump_pressed: jump,
        jump_held: jump || (air_jump && below < 0.0),
        ..LegInput::default()
    }
}

/// One log line for each change of the autopilot's status: what it came to,
/// where the body is, and the graph it follows. Changes are rare.
///
/// Also one line for each death of the driven body: where it was, and the leg
/// it was on. A death under the autopilot is a fact about navigation or about
/// the game's policy, and this line says which leg to look at.
pub fn report_autopilot(
    pilot: Res<Autopilot>,
    mut last: Local<Option<AutopilotStatus>>,
    mut still: Local<(ae::Vec2, u32)>,
    players: Query<(Entity, &ae::BodyKinematics), With<PrimaryPlayer>>,
    deaths: Option<Res<Messages<crate::combat::death_rules::ActorDiedMessage>>>,
) {
    if let (Some(deaths), Ok((player, kin))) = (deaths, players.single()) {
        if deaths.iter_current_update_messages().any(|death| death.victim == player) {
            eprintln!(
                "[autopilot] died at={:?} vel={:?} leg={:?} phase={:?} goal={:?}",
                kin.pos,
                kin.vel,
                pilot.follower.leg.map(|leg| (leg.kind, leg.start, leg.land)),
                pilot.follower.phase,
                pilot.follower.goal
            );
        }
    }
    // A body that does not move while it goes: say once what it is given.
    if let Ok((_, kin)) = players.single() {
        let (at, frames) = *still;
        if pilot.status == AutopilotStatus::Going && (kin.pos - at).length() < 1.0 {
            *still = (at, frames + 1);
            if frames + 1 == STALL_FRAMES {
                eprintln!(
                    "[autopilot] stalled at={:?} vel={:?} input={:?} leg={:?} phase={:?}",
                    kin.pos,
                    kin.vel,
                    pilot.last,
                    pilot.follower.leg.map(|leg| (leg.kind, leg.start, leg.takeoff, leg.land)),
                    pilot.follower.phase
                );
            }
        } else {
            *still = (kin.pos, 0);
        }
    }
    if *last == Some(pilot.status) {
        return;
    }
    *last = Some(pilot.status);
    let at = players.single().map(|(_, kin)| kin.pos).ok();
    let graph = pilot
        .graph()
        .map(|graph| {
            let plan = if graph.local_only() { "local" } else { "full" };
            format!("plan={plan} surfaces={} links={} rollouts={}", graph.ground.surfaces.len(), graph.links.len(), graph.cost.rollouts)
        })
        .unwrap_or_else(|| "no graph".to_owned());
    eprintln!(
        "[autopilot] status={:?} at={at:?} goal={:?} follower_goal={:?} {graph}",
        pilot.status, pilot.goal, pilot.follower.goal
    );
}

impl Autopilot {
    /// `input` as a seat's frame, with the press and release edges against
    /// the last frame, as a device gives them.
    fn edges(&mut self, input: LegInput) -> ae::ControlFrame {
        let last = self.last;
        let axis_y = leg_stick_y(input);
        let frame = ae::ControlFrame {
            axis_x: input.axis,
            axis_y,
            left_pressed: input.axis < -PRESS_THRESHOLD && last.axis_x >= -PRESS_THRESHOLD,
            right_pressed: input.axis > PRESS_THRESHOLD && last.axis_x <= PRESS_THRESHOLD,
            up_pressed: axis_y < -PRESS_THRESHOLD && last.axis_y >= -PRESS_THRESHOLD,
            down_pressed: axis_y > PRESS_THRESHOLD && last.axis_y <= PRESS_THRESHOLD,
            buttons: ControlButtons::NONE
                .press_if(ControlButton::JUMP, input.jump_pressed)
                .hold_if(ControlButton::JUMP, input.jump_held || input.jump_pressed)
                .release_if(ControlButton::JUMP, last.held(ControlButton::JUMP) && !(input.jump_held || input.jump_pressed))
                .press_if(ControlButton::BURST, input.dash_pressed)
                .press_if(ControlButton::UTILITY, input.fly_toggle),
            ..ae::ControlFrame::default()
        };
        self.last = frame;
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::tasks::TaskPool;

    fn room(floor_y: f32) -> ae::RoomGeometry {
        ae::RoomGeometry(ae::World::new(
            "test",
            ae::Vec2::new(400.0, 400.0),
            ae::Vec2::new(50.0, 50.0),
            vec![ae::Block::solid("floor", ae::Vec2::new(0.0, floor_y), ae::Vec2::new(400.0, 20.0))],
        ))
    }

    fn autopilot_in_a_room() -> App {
        AsyncComputeTaskPool::get_or_init(TaskPool::default);
        let mut app = App::new();
        app.insert_resource(ambition_platformer2d_runtime::input_sampling::LocalInputClock { now: 0.0, dt: 1.0 / 60.0 });
        app.init_resource::<ScriptedControls>();
        app.init_resource::<Autopilot>();
        app.insert_resource(AutopilotOrder::GoTo(NavGoal::Stand(ae::Vec2::new(300.0, 360.0))));
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), room(380.0));
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            FeatureEcsWorldOverlay { blocks: vec![ae::Block::solid("crate", ae::Vec2::new(100.0, 340.0), ae::Vec2::new(20.0, 20.0))], ..default() },
        );
        let body = ae::BodyClusterScratch::new_with_abilities(ae::Vec2::new(100.0, 360.0), ae::AbilitySet::default());
        app.world_mut().spawn((
            PrimaryPlayer,
            body.kinematics,
            body.ground,
            body.model,
            body.abilities,
            body.base_size,
            ResolvedMotionFrame::default(),
            body.flight,
        ));
        app.add_systems(Update, drive_autopilot);
        app
    }

    fn wanted(app: &App) -> NavGraphKey {
        app.world().resource::<Autopilot>().wanted.expect("the autopilot wants a graph")
    }

    fn overlay(app: &mut App) -> Mut<'_, FeatureEcsWorldOverlay> {
        let mut overlays = app.world_mut().query::<&mut FeatureEcsWorldOverlay>();
        overlays.single_mut(app.world_mut()).expect("one live room")
    }

    /// The graph the autopilot wants is the graph of the room as it is: a
    /// change to any part the world is composed from gives another key, and a
    /// change that keeps a count is a change. The overlay is filled again each
    /// tick, so a refill with the same contents, and a part that moves (which
    /// the graph is not built over), give the same key.
    #[test]
    fn the_wanted_graph_follows_each_part_of_the_room_it_is_built_over() {
        let mut app = autopilot_in_a_room();
        app.update();
        let first = wanted(&app);

        {
            let mut refilled = overlay(&mut app);
            let crate_block = refilled.blocks[0].clone();
            refilled.clear_engine_contributions();
            refilled.blocks.push(crate_block);
            refilled.blocks.push(ae::Block {
                velocity: ae::Vec2::new(30.0, 0.0),
                ..ae::Block::solid("lift", ae::Vec2::new(200.0, 300.0), ae::Vec2::new(40.0, 10.0))
            });
        }
        app.update();
        assert_eq!(wanted(&app), first, "a refill with the same still parts, and a moving block, re-keyed the graph");

        let mut seen = vec![first];
        let changes: [(&str, fn(&mut App)); 3] = [
            ("water added to the overlay", |app| {
                overlay(app).water_regions.push(ae::WaterRegion::new(
                    ae::Aabb::new(ae::Vec2::new(250.0, 300.0), ae::Vec2::new(60.0, 60.0)),
                    ae::WaterKind::Clear,
                    Default::default(),
                ));
            }),
            ("a contributed block's kind, in the same box", |app| {
                let mut overlay = overlay(app);
                overlay.blocks[0].kind = ae::Block::one_way("crate", ae::Vec2::ZERO, ae::Vec2::ONE).kind;
            }),
            ("an authored block moved, with the same count", |app| {
                ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), room(370.0));
            }),
        ];
        for (change, apply) in changes {
            apply(&mut app);
            app.update();
            let key = wanted(&app);
            assert!(!seen.contains(&key), "{change}: the autopilot kept the graph of the old room");
            seen.push(key);
        }
    }

    /// EXECUTION-COST: a graph for a changed room is built from the body's
    /// motion kept from the first build. The motion is a function of the body
    /// and its frame, not the room, so two rooms' graphs measure it once.
    #[test]
    fn a_second_rooms_graph_reuses_the_bodys_measured_motion() {
        let mut app = autopilot_in_a_room();
        let built = |app: &mut App| {
            for _ in 0..20_000 {
                app.update();
                let pilot = app.world().resource::<Autopilot>();
                if pilot.wanted.is_some_and(|key| pilot.graphs.get(&key).is_some()) {
                    return;
                }
                std::thread::yield_now();
            }
            panic!("the autopilot's graph was not built");
        };
        built(&mut app);
        let first = wanted(&app);
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), room(370.0));
        built(&mut app);
        let pilot = app.world().resource::<Autopilot>();
        assert_ne!(pilot.wanted, Some(first), "premise: the moved floor is another room's graph");
        assert_eq!(pilot.graphs.motion_measures(), 1, "the second room's graph measured the body's motion again");
    }
}
