//! The navigation advisor: what a body that navigates can know of its room,
//! this tick.
//!
//! [`advise_navigation`] answers the current navigation questions. It sends
//! the live position of the feet for each retained leg. The brain gets the
//! advice in its `BrainSnapshot`.
//!
//! The graph ([`ambition_platformer2d_world::navigation::NavGraph`]) is a pure
//! function of the room's authored geometry, the body's tuning and its motion
//! frame. [`RoomNavigation`] keeps it, built whole on first use, so it is the
//! same on each peer and after each rewind, and no part of a snapshot.
//!
//! In a room wider than [`NavBand`] divides, and in a busy room
//! ([`BUSY_SURFACES`]), a graph that takes long is built on another thread. When it can be used is a fact of the simulation, and not of
//! the machine: [`map_ticks`] ticks after the body first asked
//! ([`AwaitedMaps`], which a rewind restores). A machine that is late waits.
//!
//! NOT SEEN: geometry that is not authored in the room (a gate, a breakable,
//! a sandbox solid) and a platform that moves. A leg such a thing stops fails,
//! and the brain plans again.

use std::collections::BTreeMap;

use ambition_platformer2d_core as ae;
use ae::navigation::{ErrandSight, NavAdvice, NavNext, NavigationMethod, NavigationTask, RouteWait};
use ae::Vec2;
use ambition_characters::brain::ApproachDemand;
use ambition_platformer2d_world::navigation::{BuiltNavGraph, GroundMap, NavBand, NavGraph, NavGraphCache, NavGraphKey, NavGraphOrder, RefinementWork};
use bevy::prelude::{Entity, Query, ResMut, Resource};

/// How far beside its target a body stands, past its own width (px).
const TARGET_ROOM: f32 = 12.0;
/// A target this far above a surface, or less, stands over it (px).
const TARGET_DEPTH: f32 = 160.0;
/// The most graphs kept: rooms times body tunings that navigate in them.
const GRAPHS_KEPT: usize = 32;
const REFINEMENTS_PER_LEG: usize = 4;

/// How long a body of a wide room waits for the graph of `key` (ticks). In the
/// longest room (57,344 px) one thread of an optimized build needs 0.05 to 1.5 s
/// for the graph of a band, 3.9 s for one flier, and 2 to 15 s for the whole room.
/// The graph of a busy room that is not wide needs up to about a second.
pub fn map_ticks(key: &NavGraphKey, wide_room: bool) -> u64 {
    match (wide_room, key.band_index()) {
        (false, _) => 90,
        (true, Some(_)) => 240,
        (true, None) => 900,
    }
}

/// A room with more surfaces than this for a body has a graph that takes too
/// long for one tick. The work grows with the pairs of surfaces.
const BUSY_SURFACES: usize = 16;

/// The graphs whose first question a body remembers.
const MAPS_AWAITED: usize = 4;

/// A question that a body did not repeat for this long is forgotten (ticks).
/// While it is known its graph stays in the cache ([`AwaitedMaps::live`]), so a
/// graph that can be used is not built in the tick. Longer than each
/// [`map_ticks`].
const QUESTION_KEPT: u64 = 1800;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Question {
    key: NavGraphKey,
    first: u64,
    last: u64,
}

/// The graphs a body of a wide room asked for last, and the ticks of the first
/// question and the last one for each.
#[derive(bevy::prelude::Component, Clone, Debug, Default, PartialEq)]
pub struct AwaitedMaps(Vec<Question>);

impl AwaitedMaps {
    /// Whether the graph of `key` can be used at `tick`. The first question is
    /// noted.
    fn is_due(&mut self, key: NavGraphKey, wide_room: bool, tick: u64) -> bool {
        self.0.retain(|question| tick <= question.last + QUESTION_KEPT);
        if let Some(question) = self.0.iter_mut().find(|question| question.key == key) {
            question.last = tick;
            return tick >= question.first + map_ticks(&key, wide_room);
        }
        if self.0.len() >= MAPS_AWAITED {
            let oldest = (0..self.0.len()).min_by_key(|&at| self.0[at].last).unwrap_or(0);
            self.0.remove(oldest);
        }
        self.0.push(Question { key, first: tick, last: tick });
        false
    }

    /// The graphs that the body can still use with no new wait.
    fn live(&self, tick: u64) -> impl Iterator<Item = NavGraphKey> + '_ {
        self.0.iter().filter(move |question| tick <= question.last + QUESTION_KEPT).map(|question| question.key)
    }

    /// For the checksum of a rewind.
    pub fn fingerprint(&self) -> u64 {
        self.0.iter().fold(self.0.len() as u64, |sum, Question { key, first, last }| {
            ae::navigation::mix(sum ^ key.room_stamp() ^ (first << 20) ^ (last << 42) ^ key.band_index().map_or(u64::MAX, |band| band as u64))
        })
    }
}

/// The threads that build the graphs asked for ahead of their tick.
struct MapBuilder {
    orders: std::sync::mpsc::Sender<NavGraphOrder>,
    /// The key alone: that build panicked, and the graph is built when it is due.
    built: std::sync::Mutex<std::sync::mpsc::Receiver<Result<BuiltNavGraph, NavGraphKey>>>,
    pending: Vec<NavGraphKey>,
}

impl MapBuilder {
    fn start() -> Option<Self> {
        let (orders, work) = std::sync::mpsc::channel::<NavGraphOrder>();
        let (done, built) = std::sync::mpsc::channel();
        let work = std::sync::Arc::new(std::sync::Mutex::new(work));
        // One of four CPUs: the game needs the others.
        let threads = std::thread::available_parallelism().map_or(1, |cpus| (cpus.get() / 4).clamp(1, 4));
        let started = (0..threads).filter(|_| {
            let (work, done) = (work.clone(), done.clone());
            std::thread::Builder::new().name("route-maps".into()).spawn(move || loop {
                let order = work.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).recv();
                let Ok(order) = order else { break };
                let key = order.key();
                let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| order.build())).map_err(|_| key);
                if done.send(built).is_err() {
                    break;
                }
            }).is_ok()
        }).count();
        (started > 0).then_some(Self { orders, built: std::sync::Mutex::new(built), pending: Vec::new() })
    }
}

/// This tick's advice, by body. Written again each tick, before the brains
/// decide; a body with no entry has the default (no place, no answer).
#[derive(Resource, Default)]
pub struct NavigationAdvice {
    // Ordered: an instrument that reads each row must read them in one order.
    by_body: BTreeMap<Entity, NavAdvice>,
}

impl NavigationAdvice {
    pub fn of(&self, body: Entity) -> NavAdvice {
        self.by_body.get(&body).copied().unwrap_or_default()
    }

    /// Each body advised this tick, in entity order. For instruments.
    pub fn iter(&self) -> impl Iterator<Item = (Entity, &NavAdvice)> {
        self.by_body.iter().map(|(body, advice)| (*body, advice))
    }
}

/// The surface graphs in use: a derived cache, never rollback state. Each
/// graph is built whole on first use, so it is the same on each peer and
/// after each rewind.
#[derive(Resource)]
pub struct RoomNavigation {
    graphs: NavGraphCache,
    /// The graphs a body was advised from this tick. For instruments: a
    /// graph that is kept and not in use is no fact about the room now.
    in_use: Vec<NavGraphKey>,
    by_body: BTreeMap<Entity, NavGraphKey>,
    /// Each live room's geometry stamp, folded again only when the room's
    /// geometry is written.
    stamps: ambition_platformer2d_world::navigation::GeometryStamps,
    questions: u64,
    refinement: RefinementWork,
    /// Started on the first order.
    builder: Option<MapBuilder>,
    /// A copy of the last world an order was for, by its stamp.
    ordered_world: Option<(u64, std::sync::Arc<ae::World>)>,
}

impl Default for RoomNavigation {
    fn default() -> Self {
        Self {
            graphs: NavGraphCache::with_capacity(GRAPHS_KEPT),
            in_use: Vec::new(),
            by_body: BTreeMap::new(),
            stamps: Default::default(),
            questions: 0,
            refinement: RefinementWork::default(),
            builder: None,
            ordered_world: None,
        }
    }
}

impl RoomNavigation {
    pub fn questions(&self) -> u64 {
        self.questions
    }

    pub fn ground_preparations(&self) -> u64 {
        self.graphs.ground_preparations()
    }

    pub fn motion_measures(&self) -> u64 {
        self.graphs.motion_measures()
    }

    pub fn builds(&self) -> u64 {
        self.graphs.builds()
    }

    pub fn preparation_work(&self) -> ambition_platformer2d_world::navigation::graph::BuildCost {
        self.graphs.preparation_work()
    }

    pub fn refinement_work(&self) -> RefinementWork {
        self.refinement
    }

    /// How many graphs are kept. For tests and instruments.
    pub fn len(&self) -> usize {
        self.graphs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.graphs.is_empty()
    }

    /// The graphs a body was advised from on the last tick.
    pub fn graphs_in_use(&self) -> impl Iterator<Item = &NavGraph> {
        self.graphs
            .iter()
            .filter(|(key, _)| self.in_use.contains(key))
            .filter_map(|(_, graph)| graph)
    }

    /// The graphs in use built from a world and exits with the stamp
    /// `room` ([`ambition_platformer2d_world::navigation::geometry_stamp`]).
    pub fn graphs_in_use_stamped(&self, room: u64) -> impl Iterator<Item = &NavGraph> {
        self.graphs
            .iter()
            .filter(move |(key, _)| key.room_stamp() == room && self.in_use.contains(key))
            .filter_map(|(_, graph)| graph)
    }

    /// The graphs that were built. For tests and instruments.
    pub fn graphs(&self) -> impl Iterator<Item = &NavGraph> {
        self.graphs.iter().filter_map(|(_, graph)| graph)
    }

    /// Have the graph of `key` built on the builder's thread, unless it is kept
    /// or ordered.
    fn order_ahead(&mut self, world: &ae::World, exits: &[ae::Aabb], key: NavGraphKey) {
        if self.graphs.get(&key).is_some() || self.builder.as_ref().is_some_and(|builder| builder.pending.contains(&key)) {
            return;
        }
        if self.builder.is_none() {
            self.builder = MapBuilder::start();
        }
        // With no thread, the graph is built when it is due.
        if self.builder.is_none() {
            return;
        }
        let stamp = key.room_stamp();
        let world = match &self.ordered_world {
            Some((known, world)) if *known == stamp => world.clone(),
            _ => std::sync::Arc::new(world.clone()),
        };
        self.ordered_world = Some((stamp, world.clone()));
        let order = self.graphs.order(key, world, exits);
        if let Some(builder) = &mut self.builder {
            if builder.orders.send(order).is_ok() {
                builder.pending.push(key);
            }
        }
    }

    /// Keep the graphs the builder finished. With `due`, wait for that one if
    /// it is ordered.
    fn take_built(&mut self, due: Option<NavGraphKey>) {
        let Some(builder) = &mut self.builder else { return };
        let mut lost = false;
        while !builder.pending.is_empty() {
            let wait = due.is_some_and(|key| builder.pending.contains(&key));
            let built = {
                let from = builder.built.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                if wait { from.recv().map_err(|_| true) } else {
                    from.try_recv().map_err(|error| error == std::sync::mpsc::TryRecvError::Disconnected)
                }
            };
            match built {
                Ok(Ok(built)) => {
                    builder.pending.retain(|key| *key != built.key);
                    self.graphs.keep_built(built);
                }
                Ok(Err(failed)) => builder.pending.retain(|key| *key != failed),
                Err(disconnected) => {
                    lost = disconnected;
                    break;
                }
            }
        }
        if lost {
            self.builder = None;
        }
    }

    /// The graph for a body of this tuning, in this room and this motion
    /// frame: kept, or built whole now. `None`: the body has no graph there.
    fn graph_of(&mut self, world: &ae::World, exits: &[ae::Aabb], key: NavGraphKey) -> Option<&NavGraph> {
        if !self.in_use.contains(&key) {
            self.in_use.push(key);
        }
        if self.graphs.get(&key).is_none() {
            self.take_built(Some(key));
        }
        self.graphs.get_or_build_measured(key, world, exits,
            bevy::tasks::AsyncComputeTaskPool::try_get().map(|pool| &**pool))
    }
}

#[derive(Clone, Copy)]
enum TaskPlace {
    Result(ErrandSight),
    InRoom(Vec2),
    Door { point: Vec2, depth: f32 },
}

impl Default for TaskPlace {
    fn default() -> Self {
        Self::Result(ErrandSight::NoRequest)
    }
}

impl TaskPlace {
    fn sight(
        self,
        map: &GroundMap,
        feet: Vec2,
        failed_goal: Option<Vec2>,
        check: impl FnOnce(usize, usize, Vec2) -> Result<(), ErrandSight>,
    ) -> ErrandSight {
        let (target, depth) = match self {
            Self::Result(result) => return result,
            Self::InRoom(point) => (point, TARGET_DEPTH),
            Self::Door { point, depth } => (point, depth),
        };
        let Some(from) = map.surface_at(feet) else {
            return ErrandSight::Waiting(RouteWait::Unsupported);
        };
        let Some(to) = map.surface_under(target, depth) else {
            return ErrandSight::Waiting(RouteWait::Unsupported);
        };
        let place = map.point_on(to, map.frame.along(target));
        if failed_goal == Some(place) {
            return ErrandSight::ExecutionFailed;
        }
        if let Err(result) = check(from, to, place) {
            return result;
        }
        match self {
            Self::Door { .. } => ErrandSight::Door(place),
            _ => ErrandSight::At(place),
        }
    }
}

/// OBSERVE: write this tick's [`NavAdvice`] for each body whose brain
/// navigates.
pub fn advise_navigation(
    cabins: ambition_platformer2d_world::cabins::CabinAccess,
    mut commands: bevy::prelude::Commands,
    tick: Option<bevy::prelude::Res<ambition_time::SimTick>>,
    mut awaited: Query<&mut AwaitedMaps>,
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    time: bevy::prelude::Res<ambition_time::WorldTime>,
    // The room graph and the live rooms, for an errand item in another room.
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    (mut cache, kernels): (ResMut<RoomNavigation>, Option<bevy::prelude::Res<ae::movement::MotionKernels>>),
    (mut advice, elbow): (ResMut<NavigationAdvice>, bevy::prelude::Res<super::elbow_room::ElbowRoom>),
    bodies: Query<
        (
            Entity,
            &ambition_characters::brain::Brain,
            &ae::movement::MotionModel,
            &ae::BodyAbilities,
            &ae::BodyKinematics,
            &ae::BodyGroundState,
            &ae::BodyBaseSize,
            &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
            // Whom the body attends to, when it has a foe: the same read-model
            // its brain's `target_pos` comes from.
            Option<&ambition_combat::components::ActorTarget>,
            Option<&super::errand::Errand>,
            Option<&super::visit::Visit>,
            // Whether the body may leave the live rooms for its errand: a
            // body with durable whereabouts.
            Option<&ambition_combat::actor_tuning::ActorConfig>,
            Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
            (
                bevy::prelude::Has<super::dormancy::Dormant>,
                bevy::prelude::Has<ambition_characters::control::DrivingParticipant>,
                // Held or walked by another controller: its brain's follower
                // takes no leg this tick (`RouteFollower::withhold`).
                bevy::prelude::Has<ambition_characters::control::ControlHolds>,
                bevy::prelude::Has<ambition_characters::control::CommandedMove>,
                Option<&super::journey::Journey>,
                Option<&super::lead::Leading>,
            ),
        ),
    >,
    // Where an errand item lies when it lies in no live room.
    ledger: Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
    // The items an errand can name: in the world, by their stable identity.
    items: Query<(
        Entity,
        &ambition_platformer2d_shared_tangle::sim_id::SimId,
        &ae::BodyKinematics,
        &ambition_held_items::ItemCustody,
    )>,
    // The players, for a body with no foe: it attends to the nearest one in
    // its room. A peaceful body has no combat target, and a companion keeps
    // near a friend.
    players: Query<
        (Entity, &ae::BodyKinematics),
        bevy::prelude::With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
    >,
    // Whom a companion follows.
    leaders: Query<(
        Entity,
        &ambition_platformer2d_shared_tangle::sim_id::SimId,
        &ae::BodyKinematics,
        &ae::movement::MotionModel,
    )>,
) {
    advice.by_body.clear();
    cache.in_use.clear();
    if let Some(table) = kernels.as_deref() { cache.graphs.bind_kernels(table); }
    cache.graphs.begin_demand();
    cache.by_body.clear();
    let tick = tick.map_or(0, |tick| tick.0);
    for maps in &awaited {
        for key in maps.live(tick) {
            cache.graphs.demand(key);
        }
    }
    cache.take_built(None);
    let mut room_edges = std::collections::HashMap::new();
    for (entity, brain, model, abilities, kinematics, ground, base_size, frame, target, errand, visit, config, origin, (dormant, driven, held, commanded, journey, leading)) in &bodies {
        let dt = time.sim_dt() * freeze.scale_of(entity);
        if dt <= 0.0 {
            continue;
        }
        let Some(mut request) = brain.navigation_request(dt, ground.on_ground) else {
            continue;
        };
        // A body the movement kernel has not stepped yet has the motion model
        // it was born with. The integrator writes the body's own tuning into
        // the model on each step (`step_body`), so before the first step the
        // model is of a body that does not exist, and a graph for it is a
        // build for nothing (measured: 54 to 112 ms for each dog). The kernel
        // marks the body's ground contact on that first step.
        if !ground.contact_initialized {
            continue;
        }
        if dormant || driven || held || commanded {
            // A task owner can still need an answer while the brain cannot decide
            // or its decision is not executed.
            request = Default::default();
        }
        let pending_errand = errand.filter(|errand| errand.outcome == super::errand::ErrandOutcome::Pending);
        let pending_visit = visit.filter(|visit| visit.outcome == super::visit::VisitOutcome::Pending);
        // Keep the visit and its exit. Let a jump finish before the body waits.
        if ground.on_ground && pending_errand.is_none() && pending_visit.is_some_and(|v| v.paused) {
            continue;
        }
        // It waits for the player it leads, the same way, and looks at them.
        if let Some(leading) = leading.filter(|leading| ground.on_ground && leading.waits()) {
            advice.by_body.insert(entity, NavAdvice { feet: kinematics.pos, look_at: Some(leading.player_at), ..NavAdvice::default() });
            continue;
        }
        let lead_pace = leading.and_then(|leading| leading.pace);
        let live_room = rooms.of(entity);
        let selected = target.filter(|target| target.entity.is_some()).map(|target| target.pos);
        let attended = match request.approach {
            ApproachDemand::None => None,
            ApproachDemand::CombatTarget => selected,
            ApproachDemand::Nearby(_) | ApproachDemand::Any => selected.or_else(|| {
                players.iter()
                    .filter(|(player, _)| *player != entity && rooms.of(*player) == live_room)
                    .map(|(_, player)| player.pos)
                    .min_by(|a, b| a.distance_squared(kinematics.pos).total_cmp(&b.distance_squared(kinematics.pos))
                        .then(a.x.total_cmp(&b.x)).then(a.y.total_cmp(&b.y)))
            }),
        };
        let down = frame.down();
        let size = kinematics.size();
        let physical_feet = kinematics.pos + down * ((size * down).length() * 0.5);
        let attended = attended.filter(|at| {
            let ApproachDemand::Nearby(radius) = request.approach else { return true; };
            // Allow for the projection to support and the space beside the target.
            let slack = TARGET_DEPTH + TARGET_ROOM + 3.0 * size.length();
            at.distance(physical_feet) <= radius + slack
        });
        let route_goal = request.next_leg.filter(|_| ground.on_ground);
        let task_kind = pending_errand.map(|_| NavigationTask::Fetch)
            .or_else(|| pending_visit.map(|_| NavigationTask::Visit));
        let method = if task_kind.is_some() { NavigationMethod::SimulationBacked } else { request.method };
        let preferred_margin = if task_kind.is_some() { 0.0 } else { request.preferred_landing_margin };
        let task_needs_place = ground.on_ground && task_kind.is_some();
        let failed_task_goal = request.failed_task_goal
            .filter(|(kind, _)| task_kind == Some(*kind))
            .map(|(_, place)| place);
        let following = journey
            .and_then(|journey| super::follow::followed(&journey.place))
            .and_then(|leader| leaders.iter().find(|(_, id, ..)| id.as_str() == leader))
            .filter(|(leader, ..)| rooms.of(*leader) == live_room);
        let catch_up_speed = following
            .filter(|(_, _, at, _)| at.pos.distance(kinematics.pos) > super::follow::FOLLOW_CATCH_UP)
            .map_or(0.0, |(_, _, at, model)| model.unboosted_top_speed() * at.material.scale());
        let waiting = |reason| NavAdvice {
            catch_up_speed,
            lead_pace: lead_pace.or_else(|| elbow.pace_of(entity)),
            walk_limit: pending_visit.filter(|_| task_kind == Some(NavigationTask::Visit))
                .and_then(|visit| visit.walk_limit),
            feet: physical_feet,
            goal: request.next_leg,
            next: request.next_leg.map_or(NavNext::NoRequest, |_| NavNext::Waiting(reason)),
            errand: if task_kind.is_some() { ErrandSight::Waiting(reason) } else { ErrandSight::NoRequest },
            task: task_kind,
            ..NavAdvice::default()
        };
        // The room map omits moving supports. On one continuous deck,
        // walk to the current place of the leader. The door still tests each body.
        if let Some((_, _, at, _)) = following.filter(|(leader, _, at, _)| {
            ground.on_ground
                && down == Vec2::Y
                && task_kind == Some(NavigationTask::Visit)
                && cabins.share_deck(entity, *leader)
                && (at.pos.y + at.size().y * 0.5 - physical_feet.y).abs() <= 4.0
        }) {
            let land = Vec2::new(at.pos.x, physical_feet.y);
            let mut direct = waiting(RouteWait::NotApplicable);
            direct.errand = ErrandSight::At(land);
            direct.goal = Some(land);
            direct.next = NavNext::Leg(ae::navigation::NavLeg {
                kind: ae::navigation::NavLegKind::Walk,
                start: land,
                takeoff: land,
                land,
                land_span: [physical_feet.x.min(land.x), physical_feet.x.max(land.x)],
                admitted_s: None,
            });
            advice.by_body.insert(entity, direct);
            continue;
        }
        if route_goal.is_none() && request.destination_seed.is_none() && attended.is_none() && !task_needs_place {
            if request.following_leg || request.next_leg.is_some() || task_kind.is_some() {
                advice.by_body.insert(entity, waiting(RouteWait::NotApplicable));
            }
            continue;
        }
        cache.questions += u64::from(route_goal.is_some())
            + u64::from(request.destination_seed.is_some())
            + u64::from(attended.is_some())
            + u64::from(task_needs_place);
        let stamp = rooms
            .stamped(entity)
            .map(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance);
        let Some(room) = collision.room(stamp.as_ref()) else {
            advice.by_body.insert(entity, waiting(RouteWait::Deferred));
            continue;
        };
        // The authored room and the platforms at rest in it.
        let exits = live_room.zip(specs.as_ref()).map_or(&[][..], |(room, specs)| {
            room_edges.entry(room).or_insert_with(|| specs.edge_barriers(room)).as_slice()
        });
        let (stamp, composed) = cache.stamps.of(room, exits);
        let world: &ae::World = composed.as_deref().unwrap_or(room.base());
        let task = if task_needs_place {
            pending_errand.map_or_else(
                || pending_visit.map_or(TaskPlace::default(), |visit| TaskPlace::InRoom(visit.place)),
                |errand| {
                    match super::errand::errand_item_at(errand, live_room, &rooms, &items) {
                        // Not in this room: in another live room, through the zone
                        // where the route there starts, when the body gets to it.
                        None => {
                            let crossing = specs.as_ref().zip(live_room).map(|(specs, body_room)| {
                                let may_leave = config.is_some_and(|config| {
                                    ambition_platformer2d_construction::whereabouts::keeps_durable_whereabouts(specs, config, origin)
                                });
                                super::errand::errand_crossing(
                                    errand,
                                    body_room,
                                    may_leave,
                                    specs,
                                    ledger.as_deref(),
                                    items.iter().map(|(entity, id, _, custody)| (entity, id, custody)),
                                )
                            });
                            // An item that lies somewhere no route reaches is not
                            // gone: the errand says there is no route.
                            let crossing = match crossing {
                                Some(Ok(crossing)) => crossing,
                                Some(Err(super::errand::ErrandRefusal::NoRoute)) => return TaskPlace::Result(ErrandSight::NoRoute),
                                Some(Err(_)) | None => return TaskPlace::Result(ErrandSight::Gone),
                            };
                            use ae::AabbExt as _;
                            TaskPlace::Door {
                                point: crossing.zone.center(),
                                depth: crossing.zone.half_size().length() + TARGET_DEPTH,
                            }
                        }
                        Some(point) => TaskPlace::InRoom(point),
                    }
                },
            )
        } else {
            TaskPlace::Result(waiting(RouteWait::NotApplicable).errand)
        };
        let key = NavGraphKey::from_stamp(stamp, model.spec(), abilities.abilities,
            kinematics.canonical_size, kinematics.material, *base_size, frame.get());
        let key = match method {
            NavigationMethod::Approximate | NavigationMethod::Hybrid => key.estimated(),
            NavigationMethod::ConnectedGround => key.connected_ground(),
            _ => key,
        };
        // In a wide room the map has links only near the body, unless the body
        // has somewhere to get to that is further away.
        let task_point = match task {
            TaskPlace::Result(_) => None,
            TaskPlace::InRoom(point) | TaskPlace::Door { point, .. } => Some(point),
        };
        let goals = [route_goal, request.next_leg, attended, task_point];
        let key = key.in_band(NavBand::of(world.size, frame.get().side(), physical_feet, goals.into_iter().flatten()));
        let Some(map) = cache.graphs.ground(&key, world) else {
            advice.by_body.insert(entity, waiting(RouteWait::Unsupported));
            continue;
        };
        // A place where somebody stands is taken: the visit ends beside them.
        let task = match (task, pending_visit) {
            (TaskPlace::InRoom(place), Some(visit)) if visit.shares && pending_errand.is_none() => {
                map.surface_under(place, TARGET_DEPTH).map_or(task, |surface| {
                    let wanted = map.frame.along(map.point_on(surface, map.frame.along(place)));
                    let spot = elbow.spot(entity, wanted, |at| (map.frame.along(map.point_on(surface, at)) - at).abs() < 1.0);
                    TaskPlace::InRoom(if spot == wanted { place } else { map.point_on(surface, spot) })
                })
            }
            _ => task,
        };
        // A body on a slope piece stands on no surface. It walks the piece to
        // the surface at its end toward where it is going, and routes from
        // there; a support under the piece (the floor under the cart's ramp)
        // is not where it stands.
        let toward = route_goal.or(pending_visit.map(|visit| visit.place)).unwrap_or(physical_feet);
        let on_slope = if ground.on_ground && map.surface_at(physical_feet).is_none() {
            match ae::walkable_lines::standing_material_line(world, kinematics, down) {
                Ok(Some(line)) => map.slope_exit(line, physical_feet, toward),
                // On no surface and no line: on something the map does not
                // hold, such as a beaten body. It steps off onto the surface
                // under it; waiting there would wait forever.
                Ok(None) => map.step_off(physical_feet, toward, TARGET_DEPTH),
                Err(_) => {
                    advice.by_body.insert(entity, waiting(RouteWait::Unsupported));
                    continue;
                }
            }
        } else { None };
        let feet = on_slope.map_or(physical_feet, |(_, exit)| exit);

        let mut next = route_goal.and_then(|goal| map.walk(physical_feet, goal));
        let mut waypoints = request.destination_seed.and_then(|seed| {
            if method == NavigationMethod::LocalGround {
                map.local_waypoints(physical_feet, seed)
            } else if request.local_trip_min_px.is_some() {
                map.local_trip(physical_feet, seed, request.local_trip_min_px)
            } else {
                map.only_support_waypoints(physical_feet, seed)
            }
        });
        let beside = size.x + TARGET_ROOM;
        let approach = attended.and_then(|at| map.approach(feet, at, beside, TARGET_DEPTH));
        let target_shares_surface = approach.is_some_and(|(from, to, _)| from == to);
        let mut target_place = approach.and_then(|(from, to, place)| {
            (from == to && map.walk(physical_feet, place).is_some()).then_some(place)
        });
        let mut task_needs_graph = false;
        let mut errand = task.sight(&map, feet, failed_task_goal, |_, _, place| {
            if map.walk(physical_feet, place).is_some() {
                Ok(())
            } else {
                task_needs_graph = true;
                Err(ErrandSight::Waiting(RouteWait::Unsupported))
            }
        });
        let route_needs_graph = next.is_none() && route_goal.is_some_and(|goal| map.surface_at(goal).is_some());
        let roaming_needs_graph = request.destination_seed.is_some() && waypoints.is_none();
        if method != NavigationMethod::LocalGround
            && ((map.surface_at(feet).is_some() && (route_needs_graph || roaming_needs_graph))
                || (approach.is_some() && target_place.is_none())
                || task_needs_graph)
        {
            // A graph of a wide or busy room takes long: it is due a fixed time
            // after the first question. A traveler can use clear ground first.
            let wide_room = NavBand::divides(world.size, frame.get().side());
            if key.is_simulated() && (wide_room || map.surfaces.len() > BUSY_SURFACES) {
                let due = match awaited.get_mut(entity) {
                    Ok(mut maps) => maps.is_due(key, wide_room, tick),
                    Err(_) => {
                        let mut maps = AwaitedMaps::default();
                        let due = maps.is_due(key, wide_room, tick);
                        commands.entity(entity).insert(maps);
                        due
                    }
                };
                if !due {
                    cache.order_ahead(world, exits, key);
                    if task_needs_graph {
                        errand = ErrandSight::Waiting(RouteWait::Deferred);
                        // A traveler can enter a room before the companion
                        // who follows. Start on clear ground while the route
                        // builds. Keep the destination and stop before the edge.
                        let traveling = task_kind == Some(NavigationTask::Visit)
                            && pending_visit.is_some_and(|visit| visit.owner == super::visit::VisitOwner::Journey);
                        if traveling || lead_pace.is_some() || catch_up_speed > 0.0 {
                            errand = task.sight(&map, feet, failed_task_goal, |from, _, place| {
                                // The support already excludes the space needed
                                // for the body. The walk brakes at that limit.
                                let end = map.point_on(from, map.frame.along(place));
                                let Some(walk @ NavNext::Leg(_)) = map.walk(physical_feet, end) else {
                                    return Err(ErrandSight::Waiting(RouteWait::Deferred));
                                };
                                if route_goal == Some(place) { next = Some(walk); }
                                Ok(())
                            });
                        }
                    }
                    let (waypoints, waypoint_count) = waypoints.unwrap_or_default();
                    advice.by_body.insert(entity, NavAdvice {
                        errand,
                        waypoints,
                        waypoint_count,
                        next: next.unwrap_or_else(|| waiting(RouteWait::Deferred).next),
                        target_place,
                        target_shares_surface,
                        ..waiting(RouteWait::Deferred)
                    });
                    continue;
                }
            }
            cache.by_body.insert(entity, key);
            let mut refine = None;
            if let Some(graph) = cache.graph_of(world, exits, key) {
                if let Some(goal) = route_goal.filter(|_| next.is_none()) {
                    if method == NavigationMethod::Hybrid {
                        refine = Some(goal);
                    } else {
                        next = Some(graph.next_with_landing_margin(feet, goal, preferred_margin));
                    }
                }
                if let Some(seed) = request.destination_seed.filter(|_| waypoints.is_none()) {
                    waypoints = Some(graph.waypoints(feet, seed));
                }
                if let Some((from, to, place)) = approach {
                    if target_place.is_none() && graph.reaches(from, to) {
                        target_place = Some(place);
                    }
                }
                if task_needs_graph {
                    errand = task.sight(&map, feet, failed_task_goal, |from, to, _| {
                        graph.reaches(from, to).then_some(()).ok_or(ErrandSight::NoRoute)
                    });
                }
            }
            if let Some(goal) = refine {
                let (answer, work) = cache.graphs.refined_next(
                    key, world, exits, feet, goal, preferred_margin, REFINEMENTS_PER_LEG,
                );
                next = Some(answer);
                cache.refinement.add(work);
            }
        }
        if let (Some((surface, exit)), Some(_)) = (on_slope, route_goal) {
            let span = &map.surfaces[surface];
            next = Some(NavNext::Leg(ae::navigation::NavLeg {
                kind: ae::navigation::NavLegKind::Slope,
                start: physical_feet,
                takeoff: physical_feet,
                land: exit,
                land_span: span.arrival_span(map.half.x),
                admitted_s: None,
            }));
        }
        let (waypoints, waypoint_count) = waypoints.unwrap_or_default();
        advice.by_body.insert(entity, NavAdvice {
            errand,
            waypoints,
            waypoint_count,
            next: next.unwrap_or_else(|| waiting(if ground.on_ground { RouteWait::Unsupported } else { RouteWait::NotApplicable }).next),
            target_place,
            target_shares_surface,
            ..waiting(RouteWait::Unsupported)
        });
    }
    cache.stamps.retire_unused();
}

#[cfg(test)]
mod tests {
    use super::*;
    use ae::movement::GRAVITY;
    use ae::{AbilitySet, AccelerationFrame, Block, MotionFrame, Vec2, World};

    fn room() -> World {
        World::new(
            "advisor fixture",
            Vec2::new(2000.0, 1200.0),
            Vec2::ZERO,
            vec![
                Block::solid("floor", Vec2::new(0.0, 1000.0), Vec2::new(2000.0, 64.0)),
                Block::one_way("perch", Vec2::new(400.0, 940.0), Vec2::new(300.0, 16.0)),
                Block::solid("wall", Vec2::new(1936.0, 0.0), Vec2::new(64.0, 1000.0)),
            ],
        )
    }

    /// What a test reads of a graph: which way is down in it, and its size.
    fn read(graph: Option<&NavGraph>) -> Option<(Vec2, usize, usize)> {
        graph.map(|graph| (graph.ground.frame.down, graph.ground.surfaces.len(), graph.links.len()))
    }

    fn ask(cache: &mut RoomNavigation, world: &World, frame: MotionFrame) -> Option<(Vec2, usize, usize)> {
        let abilities = AbilitySet { move_horizontal: true, jump: true, ..AbilitySet::NONE };
        let body = ae::BodyClusterScratch::new_with_abilities(Vec2::ZERO, abilities);
        let stamp = ambition_platformer2d_world::navigation::geometry_stamp(world, &[]);
        let key = NavGraphKey::from_stamp(stamp, body.model.spec(), abilities, body.kinematics.canonical_size,
            body.kinematics.material, body.base_size, frame);
        read(cache.graph_of(world, &[], key))
    }

    /// The key of a walker that jumps, `wider` than its canonical size.
    fn walker(world: &World, wider: f32) -> NavGraphKey {
        let abilities = AbilitySet { move_horizontal: true, jump: true, ..AbilitySet::NONE };
        let body = ae::BodyClusterScratch::new_with_abilities(Vec2::ZERO, abilities);
        NavGraphKey::new(world, &[], body.model.spec(), abilities, body.kinematics.canonical_size + Vec2::new(wider, 0.0),
            body.kinematics.material, body.base_size, MotionFrame::from_acceleration(Vec2::new(0.0, GRAVITY)).expect("a pull"))
    }

    /// A graph ordered ahead is the graph that the tick would build, and it is
    /// built once.
    #[test]
    fn an_ordered_graph_is_the_one_built_at_once() {
        let world = room();
        let key = walker(&world, 0.0);
        let mut at_once = RoomNavigation::default();
        let built = format!("{:?}", at_once.graph_of(&world, &[], key).map(|graph| &graph.links));
        let mut ahead = RoomNavigation::default();
        ahead.order_ahead(&world, &[], key);
        ahead.order_ahead(&world, &[], key);
        assert_eq!(format!("{:?}", ahead.graph_of(&world, &[], key).map(|graph| &graph.links)), built);
        assert_eq!(ahead.builds(), 1);
    }

    /// A body can use a graph a fixed time after its first question, whatever
    /// it asks between, and a new graph has its own time.
    #[test]
    fn a_map_is_due_a_fixed_time_after_the_first_question() {
        let world = room();
        let key = |wider| walker(&world, wider);
        let mut maps = AwaitedMaps::default();
        assert!(!maps.is_due(key(0.0), true, 10));
        assert!(!maps.is_due(key(1.0), true, 50));
        let due = 10 + map_ticks(&key(0.0), true);
        assert!(!maps.is_due(key(0.0), true, due - 1));
        assert!(maps.is_due(key(0.0), true, due));
        assert!(!maps.is_due(key(1.0), true, due));
        assert_eq!(maps.live(due + QUESTION_KEPT).count(), 2);
        assert_eq!(maps.live(due + QUESTION_KEPT + 1).count(), 0);
        assert!(!maps.is_due(key(0.0), true, due + QUESTION_KEPT + 1), "it was forgotten: the graph can be gone");
    }

    /// Two bodies whose frames have one net acceleration and are not one
    /// frame get two graphs, each its own, whichever asks first.
    ///
    /// `upright` and `sideways` pull the same way with the same strength; in
    /// `sideways` the feet point along +x (a basis that an acceleration does
    /// not turn). `split` is upright, with half of its pull an external
    /// acceleration, which a jump law does not scale.
    #[test]
    fn two_frames_with_one_net_acceleration_are_two_graphs_in_each_order() {
        let world = room();
        let pull = Vec2::new(0.0, GRAVITY);
        let upright = MotionFrame::from_acceleration(pull).expect("a pull");
        let sideways = MotionFrame::new(AccelerationFrame::new(Vec2::X), pull);
        let split = MotionFrame::with_accelerations(AccelerationFrame::new(Vec2::Y), pull * 0.5, pull * 0.5);
        // ⛔ THE PREMISE: one net acceleration, three frames.
        assert_eq!(upright.acceleration(), sideways.acceleration());
        assert_eq!(upright.acceleration(), split.acceleration());
        assert!(upright != sideways && upright != split);

        // What each frame's graph is with nothing kept.
        let alone = |frame| ask(&mut RoomNavigation::default(), &world, frame);
        let (of_upright, of_sideways) = (alone(upright), alone(sideways));
        assert!(of_upright.is_some(), "premise: an upright walker has a graph in the fixture");
        assert_ne!(of_upright, of_sideways, "premise: the two frames do not have one graph");

        for (first, second) in [(upright, sideways), (sideways, upright)] {
            let mut cache = RoomNavigation::default();
            assert_eq!(ask(&mut cache, &world, first), alone(first));
            assert_eq!(
                ask(&mut cache, &world, second),
                alone(second),
                "the second body was given the graph of the first"
            );
            assert_eq!(cache.len(), 2);
        }
        // The decomposition is in the key too.
        let mut cache = RoomNavigation::default();
        ask(&mut cache, &world, upright);
        ask(&mut cache, &world, split);
        assert_eq!(cache.len(), 2, "a frame with an external acceleration shared the upright graph");
    }
}

/// The navigation of a room, for observation (
/// `docs/systems/developer-tools.md`): `navigation.graph`
/// reads what the navigation overlay reads. Each graph a body was advised
/// from this tick in the asked room (its standing surfaces, `nav_surface`;
/// its hops, `nav_hop`, and drops, `nav_drop`, from take-off to landing), and
/// each advised body in the room: its route through its waypoints
/// (`nav_route`), the place it is going to (`nav_goal`) and the place beside
/// its target (`nav_target_place`). Kept apart from the collision observers,
/// as a navigation view is apart from a collision view.
pub fn install_geometry_observer(app: &mut bevy::app::App) {
    use ambition_geometry_observation::{GeometryObserverAppExt as _, ObserverInfo};
    app.add_geometry_observer(
        ObserverInfo {
            name: "navigation.graph",
            description: "the surface graphs bodies were advised from this tick (surfaces, hops, drops) and each body's route and goal",
            needs_subject: false,
        },
        observe_navigation,
    );
}

fn observe_navigation(
    query: bevy::prelude::In<ambition_geometry_observation::ObservationQuery>,
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    roots: Query<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    bodies: Query<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    names: Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    navigation: Option<bevy::prelude::Res<RoomNavigation>>,
    advice: Option<bevy::prelude::Res<NavigationAdvice>>,
) -> Vec<ambition_geometry_observation::GeometryObservation> {
    use ambition_geometry_observation::{GeometryObservation, ObservedShape, ObservedState};
    use std::borrow::Cow;
    let room = match (query.room, query.subject) {
        (Some(root), _) => roots.get(root).ok().map(|room| ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(*room)),
        (None, Some(subject)) => bodies.get(subject).ok().copied(),
        (None, None) => None,
    };
    let Some(walls) = collision.room(room.as_ref()) else {
        return Vec::new();
    };
    let piece = |key: String, role: &'static str, shape: ObservedShape| GeometryObservation {
        key,
        roles: vec![Cow::Borrowed(role)],
        shape,
        state: ObservedState::Active,
    };
    let mut out = Vec::new();
    let exits = room.zip(specs).map(|(room, specs)| specs.edge_barriers(room.0)).unwrap_or_default();
    let stamp = ambition_platformer2d_world::navigation::geometry_stamp(&walls.navigation_ground(), &exits);
    let graphs: Vec<_> = navigation.iter().flat_map(|navigation| {
        navigation.graphs.iter().filter(|(key, _)| key.room_stamp() == stamp && navigation.in_use.contains(key)
            && query.subject.is_none_or(|body| navigation.by_body.get(&body) == Some(key)))
            .filter_map(|(_, graph)| graph)
    }).collect();
    for (g, graph) in graphs.into_iter().enumerate() {
        for (k, surface) in graph.ground.surfaces.iter().enumerate() {
            let (a, b) = (graph.ground.frame.point(surface.left, surface.top), graph.ground.frame.point(surface.right, surface.top));
            out.push(piece(format!("graph{g}/surface{k}"), "nav_surface", ObservedShape::Segment { a: a.to_array(), b: b.to_array() }));
        }
        for (k, link) in graph.links.iter().enumerate() {
            let role = if link.leg.kind == ae::navigation::NavLegKind::Drop { "nav_drop" } else { "nav_hop" };
            out.push(piece(
                format!("graph{g}/link{k}"),
                role,
                ObservedShape::Segment { a: link.leg.takeoff.to_array(), b: link.leg.land.to_array() },
            ));
        }
    }
    for (body, advised) in advice.iter().flat_map(|advice| advice.iter()) {
        if query.subject.is_some_and(|subject| subject != body) || (room.is_some() && bodies.get(body).ok() != room.as_ref()) {
            continue;
        }
        let name = names.get(body).map_or_else(|_| format!("{body}"), |id| id.as_str().to_owned());
        let mut at = advised.feet;
        for (k, waypoint) in advised.waypoints.iter().take(advised.waypoint_count as usize).enumerate() {
            out.push(piece(format!("{name}/route{k}"), "nav_route", ObservedShape::Segment { a: at.to_array(), b: waypoint.to_array() }));
            at = *waypoint;
        }
        if let Some(goal) = advised.goal {
            out.push(piece(format!("{name}/goal"), "nav_goal", ObservedShape::Circle { center: goal.to_array(), radius: 10.0 }));
        }
        if let Some(place) = advised.target_place {
            out.push(piece(format!("{name}/target_place"), "nav_target_place", ObservedShape::Circle { center: place.to_array(), radius: 10.0 }));
        }
    }
    out
}
