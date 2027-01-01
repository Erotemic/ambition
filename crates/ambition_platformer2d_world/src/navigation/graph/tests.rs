use super::*;
use ae::movement::GRAVITY;
use ae::navigation::LegInput;
use ae::{AbilitySet, Block};
use crate::navigation::standing_surfaces;

const DT: f32 = 1.0 / 60.0;
const FLOOR: f32 = 2000.0;

fn normal_frame() -> MotionFrame {
    MotionFrame::from_acceleration(Vec2::new(0.0, GRAVITY)).expect("a non-zero gravity")
}

/// A body that walks and jumps: no air jump, no dash, no wall verb.
fn walker() -> BodyClusterScratch {
    let abilities = AbilitySet { move_horizontal: true, jump: true, ..AbilitySet::NONE };
    BodyClusterScratch::new_with_abilities(Vec2::ZERO, abilities)
}

#[test]
fn a_solid_abutment_does_not_block_passage_through_the_deck() {
    let body = walker();
    let world = World::new("bridge", Vec2::new(1200.0, 2500.0), Vec2::ZERO, vec![
        Block::solid("bank", Vec2::new(0.0, FLOOR - 72.0), Vec2::new(300.0, 160.0)),
        Block::one_way("deck", Vec2::new(300.0, FLOOR - 72.0), Vec2::new(900.0, 16.0)),
        Block::solid("floor", Vec2::new(300.0, FLOOR), Vec2::new(900.0, 64.0)),
    ]);
    let graph = NavGraph::build(&world, &body, normal_frame()).unwrap();
    let crossing = Fixture { world, body, graph };
    let high = Vec2::new(160.0, FLOOR - 72.0);
    let low = Vec2::new(760.0, FLOOR);
    crossing.travel(high, low).unwrap();
    crossing.travel(low, high).unwrap();
}

#[test]
fn a_paired_walker_jumps_via_a_perch_narrower_than_its_foot_span() {
    use ae::frame::{EnvironmentalProfile, PairedSupport};
    let mut body = walker();
    body.kinematics.canonical_size = Vec2::new(91.6, 64.0);
    let pair = PairedSupport::new(66, 25, 50).unwrap();
    body.kinematics.material = body.kinematics.material.with_profile(EnvironmentalProfile::Paired(pair));
    let rise = TraversalEnvelope::measure(&body, normal_frame(), EnvelopeProbe::default()).unwrap().apex_rise() * 0.7;
    let perch = Block::one_way("perch", Vec2::new(400.0, FLOOR - rise), Vec2::new(32.0, 16.0));
    let deck = Block::one_way("deck", Vec2::new(360.0, FLOOR - rise * 2.0), Vec2::new(280.0, 16.0));
    let world = World::new("paired steps", Vec2::new(1200.0, 2500.0), Vec2::ZERO, vec![
        Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1200.0, 64.0)), perch, deck,
    ]);
    let graph = NavGraph::build(&world, &body, normal_frame()).unwrap();
    let from = Vec2::new(600.0, FLOOR);
    let goal = Vec2::new(500.0, FLOOR - rise * 2.0);
    let floor = graph.surface_at(from).unwrap();
    let upper = graph.surface_at(goal).unwrap();
    let [left, right] = graph.ground.surfaces.iter().filter(|surface| (surface.top - (FLOOR - rise)).abs() < 0.01).collect::<Vec<_>>()[..]
        else { panic!("each foot needs one standing interval") };
    assert!(left.right < 416.0 && right.left > 416.0);
    assert!(graph.surface_at(Vec2::new(416.0, FLOOR - rise)).is_none());
    assert!(graph.reaches(floor, upper), "{:?}", graph.links);
    Fixture { world, body, graph }.travel(from, goal).unwrap();
}

/// A pool in a floor, too wide to jump and too deep to jump out of, with the
/// water a little under its banks.
fn pool(body: BodyClusterScratch) -> Fixture {
    let mut world = World::new("pool", Vec2::new(2400.0, 2600.0), Vec2::ZERO, vec![
        Block::solid("west", Vec2::new(0.0, FLOOR), Vec2::new(800.0, 400.0)),
        Block::solid("bed", Vec2::new(800.0, FLOOR + 300.0), Vec2::new(700.0, 100.0)),
        Block::solid("east", Vec2::new(1500.0, FLOOR), Vec2::new(900.0, 400.0)),
    ]);
    world.water_regions.push(ae::WaterRegion::new(
        ae::Aabb { min: Vec2::new(800.0, FLOOR + 16.0), max: Vec2::new(1500.0, FLOOR + 300.0) },
        ae::WaterKind::Clear,
        Default::default(),
    ));
    let graph = NavGraph::build(&world, &body, normal_frame()).expect("an upright walker has a graph");
    Fixture { world, body, graph }
}

fn swimmer() -> BodyClusterScratch {
    let mut body = walker();
    body.abilities.abilities.swim = true;
    body
}

/// A body that swims crosses a pool and gets out of it, in each method.
#[test]
fn a_swimmer_crosses_a_pool_and_leaves_it_at_a_bank() {
    let mut fixture = pool(swimmer());
    let (west, bed, east) = (fixture.middle("west"), fixture.middle("bed"), fixture.middle("east"));
    let native = fixture.graph.clone();
    let estimated = NavGraph::build_approximate(&fixture.world, &[], &fixture.body, normal_frame()).unwrap();
    for (method, graph) in [("native", native), ("estimated", estimated)] {
        fixture.graph = graph;
        for (from, goal) in [(west, east), (east, west), (bed, east), (bed, west)] {
            fixture.travel(from, goal).unwrap_or_else(|why| panic!("{method} {from:?} to {goal:?}: {why}"));
        }
    }
}

/// The control: the same body with no swim has no way through the water.
#[test]
fn a_body_that_cannot_swim_has_no_way_through_water() {
    let fixture = pool(walker());
    for (from, to) in [("west", "bed"), ("west", "east"), ("bed", "west")] {
        assert!(!fixture.graph.reaches(fixture.surface(from), fixture.surface(to)), "{from} to {to}");
    }
}

/// An idle body on land is offered no place in or over the water, and one on
/// the bed of the pool is offered land.
#[test]
fn an_idle_swimmer_stays_on_land() {
    let fixture = pool(swimmer());
    let surfaces = |from: &str, seed| {
        let (points, count) = fixture.graph.waypoints(fixture.middle(from), seed);
        points[..count as usize].iter().map(|at| fixture.graph.surface_at(*at).unwrap()).collect::<Vec<_>>()
    };
    let bed = fixture.surface("bed");
    for seed in 0..8 {
        assert_eq!(surfaces("west", seed), [fixture.surface("west")]);
        let out = surfaces("bed", seed);
        assert!(!out.is_empty() && !out.contains(&bed), "{out:?}");
    }
}

/// A room with one of each relation, sized from the body's own envelope:
///
/// - `floor`: where the body starts;
/// - `perch`: a one-way surface above the floor, in reach;
/// - `ledge`: across a gap from the floor, at its height;
/// - `cellar`: below the far end of the ledge, too deep to jump out of;
/// - `shelf`: above the floor, out of reach. The control.
fn room(apex: f32, level_gap: f32) -> World {
    let ledge = 1500.0 + level_gap * 0.5;
    World::new(
        "navigation fixture",
        Vec2::new(4000.0, 3000.0),
        Vec2::ZERO,
        vec![
            Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1500.0, 64.0)),
            Block::one_way("perch", Vec2::new(400.0, FLOOR - apex * 0.6), Vec2::new(300.0, 16.0)),
            Block::solid("ledge", Vec2::new(ledge, FLOOR), Vec2::new(600.0, 64.0)),
            Block::solid("cellar", Vec2::new(ledge + 600.0, FLOOR + apex * 2.0), Vec2::new(800.0, 64.0)),
            Block::one_way("shelf", Vec2::new(900.0, FLOOR - apex * 2.5), Vec2::new(300.0, 16.0)),
        ],
    )
}

struct Fixture {
    world: World,
    body: BodyClusterScratch,
    graph: NavGraph,
}

impl Fixture {
    fn new() -> Self {
        let body = walker();
        let envelope = TraversalEnvelope::measure(&body, normal_frame(), EnvelopeProbe::default()).expect("measured");
        let level_gap = envelope.landing_lead(0.0).expect("a level jump lands");
        let world = room(envelope.apex_rise(), level_gap);
        let graph = NavGraph::build(&world, &body, normal_frame()).expect("an upright walker has a graph");
        Self { world, body, graph }
    }

    fn surface(&self, name: &str) -> usize {
        let block = self.world.blocks.iter().find(|block| block.name == name).expect("a block of the fixture");
        let top = self.graph.ground.frame.point((block.aabb.min.x + block.aabb.max.x) * 0.5, block.aabb.min.y);
        self.graph.surface_at(top).unwrap_or_else(|| panic!("`{name}` is no standing surface"))
    }

    fn middle(&self, name: &str) -> Vec2 {
        let surface = &self.graph.ground.surfaces[self.surface(name)];
        self.graph.ground.frame.point((surface.left + surface.right) * 0.5, surface.top)
    }

    fn linked(&self, from: &str, to: &str) -> Option<NavLegKind> {
        let (from, to) = (self.surface(from), self.surface(to));
        self.graph.links.iter().find(|link| link.from == from && link.to == to).map(|link| link.leg.kind)
    }

    /// Put the body at `from` and let it follow the graph's advice to `goal`,
    /// as a brain does: ask for the next leg when it has none, follow it with
    /// `follow_leg`, at a walk when the leg does not ask for full speed.
    fn travel(&self, from: Vec2, goal: Vec2) -> Result<usize, String> {
        self.travel_by(from, goal, None)
    }

    /// [`Self::travel`] with an approach law: the body runs at its top speed
    /// and stops by its braking, as a player's seat does.
    fn travel_by(&self, from: Vec2, goal: Vec2, approach: Option<ae::navigation::ApproachLaw>) -> Result<usize, String> {
        let mut body = self.body.clone();
        let half = self.graph.ground.half;
        {
            let (model, mut clusters) = body.parts();
            ae::movement::transit_body(model, &mut clusters, from - Vec2::Y * half.y, ae::movement::TransitVelocity::Zero);
        }
        let mut leg: Option<(NavLeg, LegPhase)> = None;
        for index in 0..4000 {
            let feet = body.kinematics.pos + Vec2::Y * half.y;
            let mut input = LegInput::default();
            if leg.is_none() && body.ground.on_ground {
                match self.graph.next(feet, goal) {
                    NavNext::Arrived => return Ok(index),
                    NavNext::Leg(next) => leg = Some((next, LegPhase::Approach)),
                    NavNext::NoRoute => return Err(format!("unreachable from {feet:?}")),
                    NavNext::NoRequest | NavNext::Waiting(_) => {}
                }
            }
            if let Some((current, phase)) = leg {
                let facts = LegFacts {
                    feet,
                    vel: body.kinematics.vel,
                    on_ground: body.ground.on_ground,
                    side: Vec2::X,
                    down: Vec2::Y,
                    dt: DT,
                    wall: body.wall.on_wall.then_some(body.wall.wall_normal_x.signum()),
                    approach,
                };
                let (step_input, progress) = follow_leg(&current, phase, &facts);
                input = step_input;
                if !input.full_speed {
                    input.axis *= 0.45;
                }
                leg = match progress {
                    LegProgress::Going(next) => Some((current, next)),
                    LegProgress::Arrived | LegProgress::Failed => None,
                };
            }
            step(None, &mut body, &self.world, normal_frame(), DT, input);
        }
        Err(format!("still going at {:?}", body.kinematics.pos))
    }
}

#[test]
fn a_continuous_walk_skips_link_rollouts() {
    let fixture = Fixture::new();
    let frame = normal_frame();
    let motion = NavMotion::measure(&fixture.body, frame).unwrap();
    let feet = fixture.middle("floor");
    let walk = DirectWalk {
        center: feet - Vec2::Y * fixture.graph.ground.half.y,
        destination: feet + Vec2::new(120.0, -16.0),
    };
    let build = |request| {
        NavGraph::build_measured_for(&fixture.world, &[], &fixture.body, frame, &motion, None, Some(request)).unwrap()
    };
    let standing = build(walk);
    assert!(standing.local_only());
    assert_eq!(standing.cost.rollouts, 0);
    let goal = fixture.graph.standing_destination(walk.destination).unwrap();
    assert_eq!(standing.next(feet, goal), fixture.graph.next(feet, goal));
    assert_eq!(standing.ground.walk(feet, goal), Some(standing.next(feet, goal)));
    let (stops, count) = standing.ground.local_trip(feet, 0, Some(80.0)).unwrap();
    assert_eq!(count, 1);
    assert!(stops[0].distance(feet) > 80.0);
    assert!(standing.ground.walk(feet, stops[0]).is_some());

    let across = DirectWalk { destination: fixture.middle("ledge"), ..walk };
    assert!(!standing.can_answer_walk(across));
    assert_eq!(standing.ground.walk(feet, across.destination), None);
    assert_eq!(standing.next(feet, across.destination), NavNext::Waiting(RouteWait::Unsupported));
    let local = build(across);
    assert!(local.local_only());
    assert!(local.can_answer_walk(across));
    assert!(local.cost.rollouts > 0 && local.cost.rollouts < fixture.graph.cost.rollouts);
    assert!(local.links.iter().all(|link| fixture.graph.links.contains(link)));

    let high = DirectWalk { destination: fixture.middle("shelf"), ..walk };
    let verified = build(high);
    assert!(!verified.local_only());
    assert_eq!(verified.links, fixture.graph.links);
}

#[test]
fn a_measured_arc_estimates_clear_jumps_and_drops_without_room_rollouts() {
    let body = walker();
    let frame = normal_frame();
    let left = Block::solid("left", Vec2::new(80.0, 620.0), Vec2::new(520.0, 32.0));
    let right = Block::solid("right", Vec2::new(650.0, 620.0), Vec2::new(650.0, 32.0));
    let low = Block::solid("low", Vec2::new(1340.0, 840.0), Vec2::new(450.0, 32.0));
    let build = |blocks| World::new("estimated route", Vec2::new(1900.0, 1100.0), Vec2::ZERO, blocks);
    let world = build(vec![left.clone(), right.clone(), low.clone()]);
    let mut graph = NavGraph::build_approximate(&world, &[], &body, frame).unwrap();
    let from = graph.surface_at(Vec2::new(400.0, 620.0)).unwrap();
    let across = graph.surface_at(Vec2::new(800.0, 620.0)).unwrap();
    let below = graph.surface_at(Vec2::new(1550.0, 840.0)).unwrap();
    assert_eq!(graph.cost.rollouts, 0);
    assert!(graph.cost.candidate_pairs > 0 && graph.cost.clearance_sweeps > 0);
    let jumps: Vec<_> = graph.links.iter().filter(|link| link.from == from && link.to == across && link.leg.kind == NavLegKind::Hop).collect();
    assert!(jumps.len() >= 2, "{:?}", graph.links);
    let drop = graph.links.iter().find(|link| link.from == across && link.to == below && link.leg.kind == NavLegKind::Drop)
        .unwrap_or_else(|| panic!("no walk-off: {:?}", graph.links));
    for link in [jumps[0], drop] {
        let mut cost = BuildCost::default();
        assert_eq!(link.evidence, LinkEvidence::Envelope);
        assert!(graph.rollout(&world, &[], &body, frame, &link.leg, link.to, &mut SettledStarts::new(), &mut cost).is_some(),
            "the native follower did not arrive for {link:?}");
    }
    let feet = Vec2::new(400.0, 620.0);
    let goal = Vec2::new(800.0, 620.0);
    let too_short = NavLeg {
        kind: NavLegKind::Hop,
        start: feet,
        takeoff: feet,
        land: goal,
        land_span: [652.0, 1298.0],
        admitted_s: None,
    };
    graph.add_link(NavLink { from, to: across, leg: too_short, cost: 0.1, evidence: LinkEvidence::Envelope });
    assert_eq!(graph.next(feet, goal), NavNext::Leg(too_short));
    let (cold, work) = graph.refined_next(&world, &[], &body, frame, feet, goal, 0.0, 8);
    assert!(matches!(cold, NavNext::Leg(leg) if leg != too_short), "{cold:?}");
    assert!(work.attempted >= 2 && work.kernel.rollouts > 0);
    assert_eq!(work.retained, 0);
    let (warm, reused) = graph.refined_next(&world, &[], &body, frame, feet, goal, 0.0, 8);
    assert_eq!(cold, warm);
    assert_eq!((reused.attempted, reused.retained, reused.kernel.rollouts), (work.attempted, work.attempted, 0));
    let (limited, work) = graph.refined_next(&world, &[], &body, frame, feet, goal, 0.0, 1);
    assert_eq!(limited, NavNext::Waiting(RouteWait::Deferred));
    assert_eq!((work.attempted, work.retained, work.kernel.rollouts), (1, 1, 0));

    let wall = Block::solid("wall", Vec2::new(618.0, 120.0), Vec2::new(20.0, 640.0));
    let blocked = build(vec![left, right, low, wall]);
    let graph = NavGraph::build_approximate(&blocked, &[], &body, frame).unwrap();
    assert_eq!(graph.next(Vec2::new(400.0, 620.0), Vec2::new(800.0, 620.0)), NavNext::Waiting(RouteWait::Unsupported));
    assert_eq!(graph.cost.rollouts, 0);
}

#[test]
fn the_graph_links_what_the_body_can_do_and_nothing_else() {
    let fixture = Fixture::new();
    assert_eq!(fixture.linked("floor", "perch"), Some(NavLegKind::Hop));
    // Down through the one-way perch: a faster rollout than off its end.
    assert_eq!(fixture.linked("perch", "floor"), Some(NavLegKind::DropThrough));
    assert_eq!(fixture.linked("floor", "ledge"), Some(NavLegKind::Hop));
    assert_eq!(fixture.linked("ledge", "floor"), Some(NavLegKind::Hop));
    assert_eq!(fixture.linked("ledge", "cellar"), Some(NavLegKind::Drop));
    // Too deep to jump out of, and too high to jump to.
    assert_eq!(fixture.linked("cellar", "ledge"), None);
    assert_eq!(fixture.linked("floor", "shelf"), None);
    assert_eq!(fixture.linked("perch", "shelf"), None);
    let reachable = fixture.graph.reachable_from(fixture.surface("floor"));
    assert!(reachable.contains(&fixture.surface("cellar")) && !reachable.contains(&fixture.surface("shelf")));
    assert_eq!(fixture.graph.reachable_from(fixture.surface("cellar")), vec![fixture.surface("cellar")]);
}

/// ⭐ THE GUARD. A body that follows the advice arrives, in the real kernel,
/// at each surface the graph says it can reach; and the graph says so of no
/// surface the body cannot reach.
#[test]
fn a_body_that_follows_the_advice_arrives() {
    let fixture = Fixture::new();
    let start = fixture.middle("floor") - Vec2::X * 500.0;
    for goal in ["perch", "ledge", "cellar"] {
        fixture.travel(start, fixture.middle(goal)).unwrap_or_else(|why| panic!("floor to {goal}: {why}"));
    }
    // Two legs back: down from the perch, then over the gap.
    fixture.travel(fixture.middle("perch"), fixture.middle("ledge")).expect("perch to ledge");
    assert_eq!(fixture.graph.next(start, fixture.middle("shelf")), NavNext::NoRoute);
    assert_eq!(fixture.graph.next(fixture.middle("cellar"), fixture.middle("floor")), NavNext::NoRoute);
}

/// A body that runs at its top speed and lets go of the stick by its own
/// measured braking (a player's seat driven by navigation) comes to rest on
/// each leg's start and arrives, as a body at a walk does.
#[test]
fn a_body_that_runs_and_brakes_by_its_measured_law_arrives() {
    let fixture = Fixture::new();
    let law = fixture.graph.approach_law().expect("the walker slows with no stick: it has a braking");
    assert!(law.braking > 0.0 && law.creep_band > 0.0, "{law:?}");
    let start = fixture.middle("floor") - Vec2::X * 500.0;
    for goal in ["perch", "ledge", "cellar"] {
        fixture
            .travel_by(start, fixture.middle(goal), Some(law))
            .unwrap_or_else(|why| panic!("floor to {goal} at a run: {why}"));
    }
}

/// A body in the air with no leg comes down where a surface is: the one
/// under it, and a higher one only within the rise it is given.
#[test]
fn a_body_in_the_air_is_given_a_landing_in_reach() {
    let fixture = Fixture::new();
    let floor = fixture.middle("floor");
    let over_the_floor = floor - Vec2::Y * 40.0;
    let landing = fixture.graph.landing_in_reach(over_the_floor, 0.0, floor).expect("the floor is under it");
    assert_eq!(fixture.graph.surface_at(landing), Some(fixture.surface("floor")));
    // A surface above the feet is no landing with no rise to spend.
    let perch = fixture.middle("perch");
    let under_the_perch = perch + Vec2::Y * 30.0;
    let landing = fixture.graph.landing_in_reach(under_the_perch, 0.0, perch);
    assert_ne!(landing.and_then(|at| fixture.graph.surface_at(at)), Some(fixture.surface("perch")));
}

#[test]
fn a_wall_takes_its_stretch_out_of_a_surface() {
    let size = walker().kinematics.size();
    let frame = NavFrame { side: Vec2::X, down: Vec2::Y };
    let floor = Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(2000.0, 64.0));
    let open = World::new("open", Vec2::new(2000.0, 3000.0), Vec2::ZERO, vec![floor.clone()]);
    assert_eq!(standing_surfaces(&open, frame, size).len(), 1);
    let wall = Block::solid("wall", Vec2::new(900.0, FLOOR - 300.0), Vec2::new(100.0, 300.0));
    let walled = World::new("walled", Vec2::new(2000.0, 3000.0), Vec2::ZERO, vec![floor, wall]);
    let surfaces = standing_surfaces(&walled, frame, size);
    // The floor on each side of the wall, and the top of the wall.
    assert_eq!(surfaces.len(), 3, "{surfaces:#?}");
    let on_the_floor: Vec<_> = surfaces.iter().filter(|surface| surface.top == FLOOR).collect();
    assert!(on_the_floor[0].right < 900.0 - size.x * 0.5 + 0.01 && on_the_floor[1].left > 1000.0 + size.x * 0.5 - 0.01);
}

#[test]
fn the_waypoints_are_reachable_and_the_same_for_one_seed() {
    let fixture = Fixture::new();
    let feet = fixture.middle("floor");
    let (points, count) = fixture.graph.waypoints(feet, 7);
    assert_eq!((points, count), fixture.graph.waypoints(feet, 7));
    // Floor, perch, ledge and cellar; the shelf is not one of them.
    assert_eq!(count, 4);
    let shelf = fixture.surface("shelf");
    assert!(points[..count as usize].iter().all(|point| fixture.graph.surface_at(*point).is_some_and(|at| at != shelf)));
    assert_ne!(points, fixture.graph.waypoints(feet, 8).0);
    // Chosen once for each surface and seed (EXECUTION-COST): feet elsewhere
    // on the floor read the kept answer, which is the answer chosen fresh.
    let floor = fixture.surface("floor");
    let elsewhere = Vec2::new(fixture.graph.ground.surfaces[floor].left + 1.0, feet.y);
    assert_eq!(fixture.graph.surface_at(elsewhere), Some(floor), "premise: still on the floor");
    assert_eq!(fixture.graph.waypoints(elsewhere, 7), (points, count));
    assert_eq!(fixture.graph.choose_waypoints(floor, 7), (points, count));
    assert_eq!(fixture.graph.waypoint_sets.0.lock().unwrap().len(), 2, "one answer kept for each seed asked");
}

#[test]
fn a_place_beside_a_point_is_on_the_surface_under_it_when_that_is_in_reach() {
    let fixture = Fixture::new();
    let feet = fixture.middle("floor");
    // A body that stands on the perch: its centre is above the perch's top.
    let on_the_perch = fixture.middle("perch") - Vec2::Y * 40.0;
    let place = fixture.graph.place_beside(feet, on_the_perch, 60.0, 160.0).expect("the perch is in reach");
    assert_eq!(fixture.graph.surface_at(place), Some(fixture.surface("perch")));
    assert!((place.x - on_the_perch.x).abs() > 30.0, "beside the point, not on it: {place:?}");
    // Over the shelf, which is out of reach: no place.
    let on_the_shelf = fixture.middle("shelf") - Vec2::Y * 40.0;
    assert_eq!(fixture.graph.place_beside(feet, on_the_shelf, 60.0, 160.0), None);
}

/// Reach is a fact about the body's real abilities. The same room, the same
/// size and speed, and no jump: each place that needs a jump is out of reach,
/// and the drops are still there.
#[test]
fn a_body_with_no_jump_cannot_reach_what_needs_one() {
    let fixture = Fixture::new();
    let mut grounded = walker();
    grounded.abilities.abilities.jump = false;
    let graph = NavGraph::build(&fixture.world, &grounded, normal_frame()).expect("a walker has a graph");
    let floor = fixture.middle("floor");
    for needs_a_jump in ["perch", "ledge", "cellar"] {
        assert_eq!(graph.next(floor, fixture.middle(needs_a_jump)), NavNext::NoRoute, "{needs_a_jump}");
    }
    // Each leg it has goes down. (A leg can still be named a hop: the press
    // does nothing, the body walks off the end, and it arrives.)
    assert!(!graph.links.is_empty());
    assert!(graph.links.iter().all(|link| link.leg.land.y > link.leg.start.y + 1.0), "{:#?}", graph.links);
    // The control: down is still a route, and with the jump the perch is one.
    assert!(matches!(graph.next(fixture.middle("ledge"), fixture.middle("cellar")), NavNext::Leg(_)));
    assert!(matches!(fixture.graph.next(floor, fixture.middle("perch")), NavNext::Leg(_)));
}

/// ⭐ A LEG THAT RUNS INTO A WALL FAILS WHEN IT STOPS, NOT AT THE STEP LIMIT.
///
/// The floor ends at a wall the body cannot jump, and a lower floor lies past
/// it. The walk-off proposal off that end pushes into the wall. Measured on the
/// shipped rooms, rollouts like it were most of the build's failed steps,
/// because each ran to `MAX_LEG_STEPS`.
#[test]
fn a_leg_into_a_wall_fails_when_the_body_stops() {
    let world = World::new(
        "a wall at the end of the floor",
        Vec2::new(4000.0, 3000.0),
        Vec2::ZERO,
        vec![
            Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1500.0, 64.0)),
            // To the top of the room: its own top is too high for any leg.
            Block::solid("wall", Vec2::new(1500.0, 0.0), Vec2::new(32.0, FLOOR + 64.0)),
            Block::solid("below", Vec2::new(1532.0, FLOOR + 100.0), Vec2::new(1000.0, 64.0)),
        ],
    );
    let graph = NavGraph::build(&world, &walker(), normal_frame()).expect("a graph");
    assert!(graph.links.is_empty(), "a leg crossed a wall it cannot jump: {:?}", graph.links);
    assert!(graph.cost.rollouts > 0, "no leg was rolled out, so nothing below is measured");
    assert!(
        graph.cost.steps < MAX_LEG_STEPS,
        "{} kernel steps over {} rollouts: a rollout stood at the wall until the step limit",
        graph.cost.steps,
        graph.cost.rollouts
    );
}

/// ⭐ AN AIR JUMP REACHES WHAT ONE JUMP DOES NOT. A ledge across a short gap,
/// higher than the body's jump and lower than its double jump: the body with
/// an air jump has a double hop to it, and arrives in the kernel by the
/// follower's rule. A low step on the other side stays a hop: a double hop
/// is proposed only where one jump does not reach. The control is the same
/// body with no air jump: the ledge is out of reach.
#[test]
fn a_body_with_an_air_jump_reaches_what_one_jump_does_not() {
    let mut jumper = walker();
    jumper.abilities.abilities.double_jump = true;
    let envelope = TraversalEnvelope::measure(&jumper, normal_frame(), EnvelopeProbe::default()).expect("measured");
    let (apex, air_apex) = (envelope.apex_rise(), envelope.air_jump_apex_rise());
    assert!(air_apex > apex + 16.0, "premise: the air jump lifts the body higher: {apex} then {air_apex}");
    let high = (apex + air_apex) * 0.5;
    let world = World::new(
        "a ledge only an air jump reaches",
        Vec2::new(4000.0, 3000.0),
        Vec2::ZERO,
        vec![
            Block::solid("floor", Vec2::new(600.0, FLOOR), Vec2::new(1000.0, 64.0)),
            Block::solid("ledge", Vec2::new(1640.0, FLOOR - high), Vec2::new(600.0, 64.0 + high)),
            Block::solid("step", Vec2::new(0.0, FLOOR - apex * 0.5), Vec2::new(560.0, 64.0 + apex * 0.5)),
        ],
    );
    let fixture = Fixture {
        graph: NavGraph::build(&world, &jumper, normal_frame()).expect("an upright jumper has a graph"),
        world,
        body: jumper,
    };
    assert_eq!(fixture.linked("floor", "ledge"), Some(NavLegKind::DoubleHop));
    assert_eq!(fixture.linked("floor", "step"), Some(NavLegKind::Hop));
    fixture
        .travel(fixture.middle("floor"), fixture.middle("ledge"))
        .unwrap_or_else(|why| panic!("floor to ledge by a double hop: {why}"));

    let one_jump = NavGraph::build(&fixture.world, &walker(), normal_frame()).expect("a walker has a graph");
    assert_eq!(
        one_jump.next(fixture.middle("floor"), fixture.middle("ledge")),
        NavNext::NoRoute,
        "control: with no air jump the ledge is out of reach"
    );
}

/// ⭐ A BODY THAT CAN CLIMB GETS UP A WALL NO JUMP CLEARS. A pillar beside the
/// floor, three jumps tall: the body that clings, climbs and takes ledges has
/// a wall climb to its top, and arrives in the kernel by the follower's rule
/// (it jumps to the face, holds into it and up, takes the ledge and pulls
/// itself up). The control is the same body with no climb: the top is out of
/// reach.
#[test]
fn a_body_that_climbs_gets_up_a_wall_no_jump_clears() {
    let climber = || {
        let mut body = walker();
        let verbs = &mut body.abilities.abilities;
        verbs.wall_cling = true;
        verbs.wall_climb = true;
        verbs.ledge_grab = true;
        body
    };
    let apex = TraversalEnvelope::measure(&climber(), normal_frame(), EnvelopeProbe::default())
        .expect("measured")
        .apex_rise();
    let tall = apex * 3.0;
    let world = World::new(
        "a pillar no jump clears",
        Vec2::new(4000.0, 3000.0),
        Vec2::ZERO,
        vec![
            Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1600.0, 64.0)),
            Block::solid("pillar", Vec2::new(1200.0, FLOOR - tall), Vec2::new(160.0, tall)),
        ],
    );
    let fixture = Fixture {
        graph: NavGraph::build(&world, &climber(), normal_frame()).expect("an upright climber has a graph"),
        world,
        body: climber(),
    };
    assert_eq!(fixture.linked("floor", "pillar"), Some(NavLegKind::WallClimb));
    fixture
        .travel(fixture.middle("floor") - Vec2::X * 300.0, fixture.middle("pillar"))
        .unwrap_or_else(|why| panic!("floor to the pillar's top by a wall climb: {why}"));

    let mut no_climb = climber();
    no_climb.abilities.abilities.wall_climb = false;
    let graph = NavGraph::build(&fixture.world, &no_climb, normal_frame()).expect("a walker has a graph");
    assert_eq!(
        graph.next(fixture.middle("floor") - Vec2::X * 300.0, fixture.middle("pillar")),
        NavNext::NoRoute,
        "control: with no climb the pillar's top is out of reach"
    );
}

/// ⭐ A BODY THAT DASHES GETS ACROSS A GAP NO JUMP CLEARS. A gap over a
/// deep pit, wider than the running jump lands: the graph has a dash hop to
/// the far ledge, and it arrives in the kernel by the follower's rule (it
/// jumps, and at the top of the arc dashes toward the ledge). The control is
/// the same body with no dash: the far ledge is out of reach.
#[test]
fn a_body_that_dashes_gets_across_a_gap_no_jump_clears() {
    let dasher = || {
        let abilities = AbilitySet { move_horizontal: true, jump: true, dash: true, ..AbilitySet::NONE };
        BodyClusterScratch::new_with_abilities(Vec2::ZERO, abilities)
    };
    let envelope = TraversalEnvelope::measure(&dasher(), normal_frame(), EnvelopeProbe::default()).expect("measured");
    // Past where a level running jump lands, and in the reach of a dash at
    // the top of its arc (about 100 px more for this body, measured).
    let gap = envelope.landing_lead(0.0).expect("a level jump lands") + 50.0;
    let world = World::new(
        "a gap no jump clears",
        Vec2::new(5000.0, 4000.0),
        Vec2::ZERO,
        vec![
            Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1000.0, 64.0)),
            Block::solid("ledge", Vec2::new(1000.0 + gap, FLOOR), Vec2::new(1000.0, 64.0)),
            Block::solid("pit", Vec2::new(0.0, FLOOR + 900.0), Vec2::new(2000.0 + gap, 64.0)),
        ],
    );
    let fixture = Fixture {
        graph: NavGraph::build(&world, &dasher(), normal_frame()).expect("an upright dasher has a graph"),
        world,
        body: dasher(),
    };
    assert_eq!(fixture.linked("floor", "ledge"), Some(NavLegKind::DashHop), "a gap of {gap} px");
    fixture
        .travel(fixture.middle("floor"), fixture.middle("ledge"))
        .unwrap_or_else(|why| panic!("floor to the far ledge by a dash hop: {why}"));

    let graph = NavGraph::build(&fixture.world, &walker(), normal_frame()).expect("a walker has a graph");
    assert_eq!(
        graph.next(fixture.middle("floor"), fixture.middle("ledge")),
        NavNext::NoRoute,
        "control: with no dash the far ledge is out of reach"
    );
}

/// ⭐ A BODY THAT WALL JUMPS GETS UP A SHAFT NO JUMP CLEARS. Two walls three
/// jumps tall, with a shaft between them: the graph has a wall-jump link from
/// the floor of the shaft to the top of a wall, and it arrives in the kernel
/// by the follower's rule (it jumps to a face, kicks off each wall it
/// touches, and steers onto the top when it is above it). The control is the
/// same body with no wall jump: the top is out of reach.
#[test]
fn a_body_that_wall_jumps_gets_up_a_shaft_no_jump_clears() {
    let kicker = || {
        let abilities = AbilitySet { move_horizontal: true, jump: true, wall_jump: true, ..AbilitySet::NONE };
        BodyClusterScratch::new_with_abilities(Vec2::ZERO, abilities)
    };
    let apex = TraversalEnvelope::measure(&kicker(), normal_frame(), EnvelopeProbe::default())
        .expect("measured")
        .apex_rise();
    let tall = apex * 3.0;
    let world = World::new(
        "a shaft no jump clears",
        Vec2::new(4000.0, 3000.0),
        Vec2::ZERO,
        vec![
            Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1600.0, 64.0)),
            Block::solid("left wall", Vec2::new(600.0, FLOOR - tall), Vec2::new(100.0, tall)),
            Block::solid("right wall", Vec2::new(900.0, FLOOR - tall), Vec2::new(100.0, tall)),
        ],
    );
    let fixture = Fixture {
        graph: NavGraph::build(&world, &kicker(), normal_frame()).expect("an upright body has a graph"),
        world,
        body: kicker(),
    };
    let shaft = Vec2::new(800.0, FLOOR);
    let top = fixture.middle("right wall");
    let link = fixture
        .graph
        .surface_at(shaft)
        .zip(fixture.graph.surface_at(top))
        .and_then(|(from, to)| fixture.graph.links.iter().find(|link| link.from == from && link.to == to))
        .map(|link| link.leg.kind);
    assert_eq!(link, Some(NavLegKind::WallJump), "the shaft's floor to the right wall's top");
    fixture
        .travel(shaft, top)
        .unwrap_or_else(|why| panic!("up the shaft by wall jumps: {why}"));

    let graph = NavGraph::build(&fixture.world, &walker(), normal_frame()).expect("a walker has a graph");
    assert_eq!(graph.next(shaft, top), NavNext::NoRoute, "control: with no wall jump the top is out of reach");
}

/// ⭐ A LEG THROUGH A HAZARD IS NO LEG. A gap the body hops, with a hazard
/// hung in the air over it: the kernel resets a body that touches it, so the
/// rollout fails and there is no link. Found on the walked route: legs of
/// `intro_escape_shaft` flew through its hazards, and the room reset the
/// player. The control is the same room with no hazard: the hop is there.
#[test]
fn a_leg_through_a_hazard_is_no_leg() {
    let body = walker();
    let envelope = TraversalEnvelope::measure(&body, normal_frame(), EnvelopeProbe::default()).expect("measured");
    let gap = envelope.landing_lead(0.0).expect("a level jump lands") * 0.6;
    let blocks = |hazard: bool| {
        let mut blocks = vec![
            Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1000.0, 64.0)),
            Block::solid("ledge", Vec2::new(1000.0 + gap, FLOOR), Vec2::new(1000.0, 64.0)),
        ];
        if hazard {
            // Across the whole gap, at the height the arc crosses it.
            let height = envelope.apex_rise() * 0.5;
            blocks.push(Block::hazard("thorns", Vec2::new(1000.0, FLOOR - height - 8.0), Vec2::new(gap, 16.0)));
        }
        blocks
    };
    let linked = |hazard: bool| {
        let world = World::new("a gap", Vec2::new(4000.0, 3000.0), Vec2::ZERO, blocks(hazard));
        let graph = NavGraph::build(&world, &body, normal_frame()).expect("a walker has a graph");
        let fixture = Fixture { graph, world, body: body.clone() };
        fixture.linked("floor", "ledge")
    };
    assert_eq!(linked(false), Some(NavLegKind::Hop), "control: with no hazard the hop is there");
    assert_eq!(linked(true), None, "a hop through the hazard is a link");
}

/// A body that a zone takes to another room is not on the far side of that
/// zone: a leg whose body enters an exit is no leg. The same gap with no exit
/// in its air is the control.
#[test]
fn a_leg_through_an_exit_is_no_leg_for_a_body_the_exit_takes() {
    let body = walker();
    let envelope = TraversalEnvelope::measure(&body, normal_frame(), EnvelopeProbe::default()).expect("measured");
    let gap = envelope.landing_lead(0.0).expect("a level jump lands") * 0.6;
    let world = World::new(
        "a gap",
        Vec2::new(4000.0, 3000.0),
        Vec2::ZERO,
        vec![
            Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1000.0, 64.0)),
            Block::solid("ledge", Vec2::new(1000.0 + gap, FLOOR), Vec2::new(1000.0, 64.0)),
        ],
    );
    // Across the whole gap, from the arc's height down into the pit.
    let height = envelope.apex_rise() * 0.5;
    let exit = ae::Aabb { min: Vec2::new(1000.0, FLOOR - height), max: Vec2::new(1000.0 + gap, FLOOR + 400.0) };
    let linked = |exits: &[ae::Aabb]| {
        let graph = NavGraph::build_avoiding(&world, exits, &body, normal_frame()).expect("a walker has a graph");
        let fixture = Fixture { graph, world: world.clone(), body: body.clone() };
        fixture.linked("floor", "ledge")
    };
    assert_eq!(linked(&[]), Some(NavLegKind::Hop), "control: with no exit the hop is there");
    assert_eq!(linked(&[exit]), None, "a hop through the exit is a link");
}

/// ⭐ A BODY THAT FLIES GETS UP TO WHAT NO JUMP OR CLIMB REACHES. A one-way
/// loft four jumps above the floor, with no wall under it: a fly link that
/// arrives in the kernel, and a body that follows it gets there. The control
/// is the same body with no flight: the loft is out of reach.
#[test]
fn a_body_that_flies_gets_up_to_what_no_jump_reaches() {
    let flier = || {
        let mut body = walker();
        let verbs = &mut body.abilities.abilities;
        verbs.fly = true;
        verbs.fly_toggle = true;
        body
    };
    let apex = TraversalEnvelope::measure(&flier(), normal_frame(), EnvelopeProbe::default())
        .expect("measured")
        .apex_rise();
    let high = apex * 4.0;
    let world = World::new(
        "a loft no jump reaches",
        Vec2::new(4000.0, 3000.0),
        Vec2::ZERO,
        vec![
            Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1600.0, 64.0)),
            Block::one_way("loft", Vec2::new(900.0, FLOOR - high), Vec2::new(300.0, 16.0)),
        ],
    );
    let fixture = Fixture {
        graph: NavGraph::build(&world, &flier(), normal_frame()).expect("an upright flier has a graph"),
        world,
        body: flier(),
    };
    assert_eq!(fixture.linked("floor", "loft"), Some(NavLegKind::Fly));
    fixture
        .travel(fixture.middle("floor") - Vec2::X * 300.0, fixture.middle("loft"))
        .unwrap_or_else(|why| panic!("floor to the loft by flight: {why}"));

    let mut grounded = flier();
    grounded.abilities.abilities.fly = false;
    let graph = NavGraph::build(&fixture.world, &grounded, normal_frame()).expect("a walker has a graph");
    assert_eq!(
        graph.next(fixture.middle("floor") - Vec2::X * 300.0, fixture.middle("loft")),
        NavNext::NoRoute,
        "control: with no flight the loft is out of reach"
    );
}

/// ⭐ A FLIGHT GOES UP THROUGH A GRATE FROM UNDER IT. A solid deck four jumps
/// above the floor, with one gap in it two bodies wide: a fly link from the
/// floor to the deck, that a body which follows it gets up. Found on the
/// walked route: in `drain_alley` the way up from the pipes layer to the
/// street is a grate, and no flight from a hop's start stood under it. The
/// control is the same deck with no gap: the deck's top is out of reach.
#[test]
fn a_flight_goes_up_through_a_grate_from_under_it() {
    let flier = || {
        let mut body = walker();
        let verbs = &mut body.abilities.abilities;
        verbs.fly = true;
        verbs.fly_toggle = true;
        body
    };
    let apex = TraversalEnvelope::measure(&flier(), normal_frame(), EnvelopeProbe::default())
        .expect("measured")
        .apex_rise();
    let width = TraversalEnvelope::measure(&flier(), normal_frame(), EnvelopeProbe::default())
        .expect("measured")
        .body_width;
    let deck = FLOOR - apex * 4.0;
    let room = |gap: f32| {
        World::new(
            "a deck with a grate",
            Vec2::new(4000.0, 3000.0),
            Vec2::ZERO,
            vec![
                Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1600.0, 64.0)),
                Block::solid("deck", Vec2::new(0.0, deck), Vec2::new(700.0, 32.0)),
                Block::solid("deck_east", Vec2::new(700.0 + gap, deck), Vec2::new(900.0 - gap, 32.0)),
            ],
        )
    };
    let world = room(width * 2.0);
    let fixture = Fixture {
        graph: NavGraph::build(&world, &flier(), normal_frame()).expect("an upright flier has a graph"),
        world,
        body: flier(),
    };
    assert_eq!(fixture.linked("floor", "deck"), Some(NavLegKind::Fly), "no flight up through the grate");
    fixture
        .travel(fixture.middle("floor") + Vec2::X * 200.0, fixture.middle("deck"))
        .unwrap_or_else(|why| panic!("floor to the deck through the grate: {why}"));

    let sealed = room(0.0);
    let graph = NavGraph::build(&sealed, &flier(), normal_frame()).expect("an upright flier has a graph");
    assert_eq!(
        graph.next(fixture.middle("floor") + Vec2::X * 200.0, fixture.middle("deck")),
        NavNext::NoRoute,
        "control: with no grate the deck's top is out of reach"
    );
}


/// ⭐ A BODY DROPS THROUGH A ONE-WAY FLOOR TO THE FLOOR UNDER IT. A one-way
/// loft between two walls: neither of its ends can be walked off, so the
/// only road down is through it (down and jump). The control is the same
/// room with a solid loft: the floor under it is out of reach.
#[test]
fn a_body_drops_through_a_one_way_floor_to_the_floor_under_it() {
    let apex = TraversalEnvelope::measure(&walker(), normal_frame(), EnvelopeProbe::default())
        .expect("measured")
        .apex_rise();
    let tall = apex * 3.0;
    let height = apex * 2.0;
    let room_with = |loft: Block| {
        World::new(
            "a loft between two walls",
            Vec2::new(4000.0, 3000.0),
            Vec2::ZERO,
            vec![
                Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(1600.0, 64.0)),
                Block::solid("left wall", Vec2::new(400.0, FLOOR - tall), Vec2::new(100.0, tall)),
                Block::solid("right wall", Vec2::new(900.0, FLOOR - tall), Vec2::new(100.0, tall)),
                loft,
            ],
        )
    };
    let world = room_with(Block::one_way("loft", Vec2::new(500.0, FLOOR - height), Vec2::new(400.0, 16.0)));
    let fixture = Fixture {
        graph: NavGraph::build(&world, &walker(), normal_frame()).expect("an upright body has a graph"),
        world,
        body: walker(),
    };
    let loft = fixture.middle("loft");
    let under = Vec2::new(700.0, FLOOR);
    let link = fixture
        .graph
        .surface_at(loft)
        .zip(fixture.graph.surface_at(under))
        .and_then(|(from, to)| fixture.graph.links.iter().find(|link| link.from == from && link.to == to))
        .map(|link| link.leg.kind);
    assert_eq!(link, Some(NavLegKind::DropThrough), "the loft to the floor under it");
    fixture
        .travel(loft, under)
        .unwrap_or_else(|why| panic!("down through the loft: {why}"));

    let solid = room_with(Block::solid("loft", Vec2::new(500.0, FLOOR - height), Vec2::new(400.0, 16.0)));
    let graph = NavGraph::build(&solid, &walker(), normal_frame()).expect("a walker has a graph");
    assert_eq!(graph.next(loft, under), NavNext::NoRoute, "control: a solid loft has no road down");
}

/// A slope joins two floors no jump joins: a hill path. The body walks up it
/// and down it with no verb but the walk, and the graph routes over it. The
/// control: the same two floors with no slope have no road between them.
#[test]
fn a_body_walks_up_and_down_a_slope_between_two_floors() {
    let apex = TraversalEnvelope::measure(&walker(), normal_frame(), EnvelopeProbe::default())
        .expect("measured")
        .apex_rise();
    let rise = apex * 3.0;
    let floors = || {
        vec![
            Block::solid("low", Vec2::new(0.0, FLOOR), Vec2::new(1000.0, 64.0)),
            Block::solid("high", Vec2::new(1700.0, FLOOR - rise), Vec2::new(1000.0, rise + 64.0)),
        ]
    };
    let slope = ae::SurfaceChain::open("hill path", vec![Vec2::new(1000.0, FLOOR), Vec2::new(1700.0, FLOOR - rise)]);
    let world = World::new("a hill path", Vec2::new(4000.0, 3000.0), Vec2::ZERO, floors()).with_chains(vec![slope]);
    let fixture = Fixture {
        graph: NavGraph::build(&world, &walker(), normal_frame()).expect("an upright body has a graph"),
        world,
        body: walker(),
    };
    assert_eq!(fixture.linked("low", "high"), Some(NavLegKind::Slope), "up the slope");
    assert_eq!(fixture.linked("high", "low"), Some(NavLegKind::Slope), "down the slope");
    let (low, high) = (fixture.middle("low"), fixture.middle("high"));
    assert!(matches!(fixture.graph.next(low, high), NavNext::Leg(leg)
        if leg.kind == NavLegKind::Slope && leg.admitted_s.is_some_and(|time| time > 0.0)));
    fixture.travel(low, high).unwrap_or_else(|why| panic!("up the hill path: {why}"));
    fixture.travel(high, low).unwrap_or_else(|why| panic!("down the hill path: {why}"));

    let body = &fixture.body;
    let key = super::super::NavGraphKey::new(
        &fixture.world, &[], body.model.spec(), body.abilities.abilities,
        body.kinematics.canonical_size, body.kinematics.material, body.base_size, normal_frame(),
    ).connected_ground();
    let mut cache = super::super::NavGraphCache::with_capacity(1);
    let graph = cache.get_or_build_measured(key, &fixture.world, &[], None).unwrap().clone();
    assert_eq!(cache.motion_measures(), 0);
    assert!(graph.cost.rollouts > 0);
    assert_eq!(graph.cost.rollouts, graph.cost.slope_rollouts);
    let connected = Fixture { graph, ..fixture };
    connected.travel(low, high).unwrap_or_else(|why| panic!("connected ground, up: {why}"));
    connected.travel(high, low).unwrap_or_else(|why| panic!("connected ground, down: {why}"));

    let bare = World::new("no hill path", Vec2::new(4000.0, 3000.0), Vec2::ZERO, floors());
    let graph = NavGraph::build(&bare, &walker(), normal_frame()).expect("a walker has a graph");
    assert_eq!(graph.next(low, high), NavNext::NoRoute, "control: no slope, no road up");
}

/// A stair beside a street is boarded only with up held (`Boarding::Up`). A body
/// that wants to go up takes it, and a body that walks along the street does not.
#[test]
fn a_body_takes_the_stair_beside_a_street() {
    let world = {
        let mut stair = ae::SurfaceChain::open("stair", vec![Vec2::new(1000.0, FLOOR), Vec2::new(1700.0, FLOOR - 350.0)]);
        stair.boarding = ae::Boarding::Up;
        World::new("a stair", Vec2::new(4000.0, 3000.0), Vec2::ZERO, vec![
            Block::solid("street", Vec2::new(0.0, FLOOR), Vec2::new(4000.0, 64.0)),
            Block::solid("terrace", Vec2::new(1700.0, FLOOR - 350.0), Vec2::new(1000.0, 64.0)),
        ]).with_chains(vec![stair])
    };
    let fixture = Fixture {
        graph: NavGraph::build(&world, &walker(), normal_frame()).expect("an upright body has a graph"),
        world,
        body: walker(),
    };
    let (west, east, up) = (Vec2::new(600.0, FLOOR), Vec2::new(3000.0, FLOOR), Vec2::new(2200.0, FLOOR - 350.0));
    fixture.travel(west, up).unwrap_or_else(|why| panic!("up the stair: {why}"));
    fixture.travel(west, east).unwrap_or_else(|why| panic!("along the street: {why}"));
}

/// Two flights that turn back on a landing, as in the street of Math Town. A
/// body goes up both, and it comes down both: on the landing it does not turn
/// back up the flight it came down.
#[test]
fn a_body_goes_up_and_down_a_stair_with_two_flights() {
    let p = |x: f32, rise: f32| Vec2::new(x, FLOOR - rise);
    let flight = |name: &str, points: Vec<Vec2>| {
        let mut chain = ae::SurfaceChain::open(name, points);
        chain.boarding = ae::Boarding::Up;
        chain
    };
    let world = World::new("two flights", Vec2::new(4000.0, 3000.0), Vec2::ZERO, vec![
        Block::solid("street", Vec2::new(0.0, FLOOR), Vec2::new(4000.0, 64.0)),
        Block::solid("terrace", Vec2::new(1760.0, FLOOR - 256.0), Vec2::new(1000.0, 160.0)),
    ]).with_chains(vec![
        flight("lower", vec![p(1440.0, 128.0), p(1504.0, 128.0), p(1760.0, 0.0)]),
        flight("upper", vec![p(1472.0, 128.0), p(1760.0, 256.0)]),
    ]);
    let mut body = walker();
    body.kinematics.canonical_size = Vec2::new(22.0, 78.0);
    let fixture = Fixture {
        graph: NavGraph::build(&world, &body, normal_frame()).expect("an upright body has a graph"),
        world,
        body,
    };
    let (street, terrace) = (p(600.0, 0.0), p(2200.0, 256.0));
    fixture.travel(street, terrace).unwrap_or_else(|why| panic!("up: {why}"));
    fixture.travel(terrace, street).unwrap_or_else(|why| panic!("down: {why}"));
}

#[test]
fn a_compound_slope_exit_uses_the_native_support_of_each_footprint() {
    let high = FLOOR - 360.0;
    let world = World::new("compound hill", Vec2::new(4000.0, 3000.0), Vec2::ZERO, vec![
        Block::solid("lower stand", Vec2::new(0.0, FLOOR), Vec2::new(1750.0, 64.0)),
        Block::solid("upper stand", Vec2::new(1750.0, high), Vec2::new(800.0, 424.0)),
    ]).with_chains(vec![ae::SurfaceChain::open("hill", vec![
        Vec2::new(1000.0, FLOOR), Vec2::new(1280.0, FLOOR - 80.0),
        Vec2::new(1490.0, FLOOR - 270.0), Vec2::new(1750.0, high),
    ])]);
    let frame = normal_frame();
    let nav = NavFrame { side: Vec2::X, down: Vec2::Y };
    for (width, scale) in [(26.0, 1.0), (91.6, 1.0), (48.0, 2.0)] {
        let mut body = walker();
        body.kinematics.pos = Vec2::new(1410.0, high - 100.0);
        body.kinematics.canonical_size.x = width;
        body.kinematics.material = ae::frame::BodyMaterial::new(scale, Default::default()).unwrap();
        for _ in 0..120 {
            assert!(!step(None, &mut body, &world, frame, 1.0 / 60.0, LegInput::default()));
            if body.ground.on_ground { break; }
        }
        assert!(body.ground.on_ground);
        let native = ae::walkable_lines::standing_material_line(&world, &body.kinematics, nav.down).unwrap().unwrap();
        assert_eq!(native.segment, 1);
        let feet = Vec2::new(body.kinematics.pos.x, native.feet_coord);
        let map = GroundMap::build(&world, nav, body.kinematics.size(), body.kinematics.material.profile()).unwrap();
        assert!(map.surface_at(feet).is_none());
        assert_eq!(map.slope_exit(native, feet, Vec2::X * 2000.0).unwrap().1.y, high);
        assert_eq!(map.slope_exit(native, feet, Vec2::ZERO).unwrap().1.y, FLOOR);
    }
}

#[test]
fn a_wide_body_starts_a_slope_leg_before_its_footprint_enters_the_grade() {
    let world = World::new("meadow join", Vec2::new(3104.0, 1408.0), Vec2::ZERO, vec![
        Block::solid("shelf", Vec2::new(1152.0, 976.0), Vec2::new(608.0, 432.0)),
        Block::solid("upper", Vec2::new(2512.0, 672.0), Vec2::new(592.0, 736.0)),
    ]).with_chains(vec![ae::SurfaceChain::open("upper grade", vec![
        Vec2::new(1728.0, 976.0), Vec2::new(1760.0, 976.0),
        Vec2::new(2512.0, 672.0), Vec2::new(2544.0, 672.0),
    ])]);
    let mut body = walker();
    body.kinematics.canonical_size = Vec2::new(91.6, 64.0);
    let graph = NavGraph::build(&world, &body, normal_frame()).unwrap();
    let answer = graph.next(Vec2::new(1680.0, 976.0), Vec2::new(2660.0, 672.0));
    let NavNext::Leg(leg) = answer else { panic!("the rollout found {answer:?}") };
    assert_eq!(leg.kind, NavLegKind::Slope);
    assert!(leg.start.x + body.kinematics.size().x * 0.5 + ARRIVE_TOLERANCE <= 1760.0);
    assert!(leg.admitted_s.is_some_and(|seconds| seconds > 0.0));
}

/// Painted ground (TN1): a region painted in the `Terrain` layer lowers to an
/// outline chain round its earth, with no block. Its floors are standing
/// surfaces and the slope between them a slope leg, so a body routes over it.
/// The cave's roof is painted too, and its underside is no floor.
#[test]
fn a_body_routes_over_painted_ground() {
    let apex = TraversalEnvelope::measure(&walker(), normal_frame(), EnvelopeProbe::default())
        .expect("measured")
        .apex_rise();
    let rise = apex * 3.0;
    let (low_end, high_start, high_end, bottom) = (1000.0, 1700.0, 2700.0, FLOOR + 200.0);
    let p = Vec2::new;
    let mut ground = ae::SurfaceChain::closed_loop(
        "terrain:ground",
        vec![
            p(0.0, FLOOR),
            p(low_end, FLOOR),
            p(high_start, FLOOR - rise),
            p(high_end, FLOOR - rise),
            p(high_end, bottom),
            p(0.0, bottom),
        ],
    );
    ground.earth = vec![
        vec![p(0.0, FLOOR), p(low_end, FLOOR), p(low_end, bottom), p(0.0, bottom)],
        vec![p(low_end, FLOOR), p(high_start, FLOOR - rise), p(high_start, bottom), p(low_end, bottom)],
        vec![p(high_start, FLOOR - rise), p(high_end, FLOOR - rise), p(high_end, bottom), p(high_start, bottom)],
    ];
    // A roof over the low floor, high over a body's head.
    let roof_bottom = FLOOR - 400.0;
    let mut roof = ae::SurfaceChain::closed_loop(
        "terrain:roof",
        vec![p(100.0, roof_bottom - 100.0), p(800.0, roof_bottom - 100.0), p(800.0, roof_bottom), p(100.0, roof_bottom)],
    );
    roof.earth = vec![roof.points.clone()];
    let world = World::new("a painted hill", Vec2::new(4000.0, 3000.0), Vec2::ZERO, Vec::new()).with_chains(vec![ground, roof]);
    let graph = NavGraph::build(&world, &walker(), normal_frame()).expect("an upright body has a graph");
    let (low, high) = (p(500.0, FLOOR), p(2200.0, FLOOR - rise));
    let (from, to) = (graph.surface_at(low).expect("the low floor stands"), graph.surface_at(high).expect("the high floor stands"));
    let leg = |a: usize, b: usize| graph.links.iter().find(|link| link.from == a && link.to == b).map(|link| link.leg.kind);
    assert_eq!(leg(from, to), Some(NavLegKind::Slope), "up the painted slope");
    assert_eq!(leg(to, from), Some(NavLegKind::Slope), "down it");
    assert!(graph.surface_at(p(450.0, roof_bottom)).is_none(), "the roof's underside is no floor");
    let fixture = Fixture { graph, world, body: walker() };
    fixture.travel(low, high).unwrap_or_else(|why| panic!("up the painted hill: {why}"));
    fixture.travel(high, low).unwrap_or_else(|why| panic!("down it: {why}"));
}

/// A graph built on the compute pool is the graph one thread builds: the same
/// links, in the same order, at the same cost. Peers build on pools of other
/// sizes, and a rewind builds again.
#[test]
fn a_graph_built_on_a_pool_is_the_graph_one_thread_builds() {
    let fixture = Fixture::new();
    let alone = NavGraph::build_on(&fixture.world, &[], &fixture.body, normal_frame(), None).expect("a graph");
    let pool = bevy_tasks::TaskPoolBuilder::new().num_threads(4).build();
    assert!(pool.thread_num() > 1, "the premise: the pool has threads to share the work");
    let shared = NavGraph::build_on(&fixture.world, &[], &fixture.body, normal_frame(), Some(&pool)).expect("a graph");
    assert!(alone.links.len() > 2, "the control: the fixture has links to compare");
    assert_eq!(alone.links, shared.links);
    assert_eq!(alone.out, shared.out);
    assert_eq!(alone.cost, shared.cost);
}

/// A graph of stated surfaces and links, with no world: what `route`
/// searches. Run speed 1, so a walk costs its distance. `surfaces` are
/// `(left, right, top)`; `links` are `(from, to, start along, land along, cost)`.
fn stated_graph(surfaces: &[(f32, f32, f32)], links: &[(usize, usize, f32, f32, f32)]) -> NavGraph {
    let surfaces: Vec<StandSurface> = surfaces
        .iter()
        .map(|&(left, right, top)| StandSurface { id: ae::GeoId::anon(), left, right, top, one_way: false, foot_band: None })
        .collect();
    let mut out = vec![Vec::new(); surfaces.len()];
    let links: Vec<NavLink> = links
        .iter()
        .enumerate()
        .map(|(index, &(from, to, start, land, cost))| {
            out[from].push(index);
            let (start, land) = (Vec2::new(start, surfaces[from].top), Vec2::new(land, surfaces[to].top));
            let land_span = [surfaces[to].left, surfaces[to].right];
            NavLink { from, to, leg: NavLeg { kind: NavLegKind::Hop, start, takeoff: start, land, land_span, admitted_s: None }, cost, evidence: LinkEvidence::Native }
        })
        .collect();
    NavGraph {
        kernels: None,
        ground: Arc::new(GroundMap {
            frame: NavFrame { side: Vec2::X, down: Vec2::Y },
            half: Vec2::splat(1.0),
            surfaces,
            slope_pieces: Vec::new(),
            slope_sources: Vec::new(),
        }),
        run_speed: 1.0,
        braking: 0.0,
        start_speed: 0.0,
        apex_rise: 0.0,
        jump_reach: 0.0,
        links,
        wet: vec![false; out.len()],
        cost: BuildCost::default(),
        flight: None,
        coverage: Coverage::Native,
        reach: (0..out.len()).map(|_| std::sync::OnceLock::new()).collect(),
        destinations: Default::default(),
        waypoint_sets: Default::default(),
        refinement: Default::default(),
        out,
    }
}

#[test]
fn a_landing_margin_changes_the_route_without_removing_a_feasible_leg() {
    let graph = stated_graph(
        &[(0.0, 200.0, 0.0), (400.0, 800.0, 0.0)],
        &[(0, 1, 120.0, 402.0, 10.0), (0, 1, 120.0, 440.0, 10.0)],
    );
    let feet = Vec2::new(120.0, 0.0);
    let destination = Vec2::new(402.0, 0.0);
    let left = NavLeg { admitted_s: Some(10.0), ..graph.links[0].leg };
    let right = NavLeg { admitted_s: Some(10.0), ..graph.links[1].leg };
    assert_eq!(graph.next(feet, destination), NavNext::Leg(left));
    assert_eq!(graph.next_with_landing_margin(feet, destination, 60.0), NavNext::Leg(right));
    assert_eq!(graph.next_with_landing_margin(feet, destination, 0.0), NavNext::Leg(left));
}

/// What a route costs under the graph's model: each leg, the walk to each
/// takeoff, and the walk from the last landing to `goal`.
fn route_cost(graph: &NavGraph, feet: Vec2, goal: Vec2, route: &[usize]) -> f32 {
    let mut at = feet.x;
    let mut cost = 0.0;
    for link in route {
        let link = &graph.links[*link];
        cost += (link.leg.start.x - at).abs() + link.cost;
        at = link.leg.land.x;
    }
    cost + (goal.x - at).abs()
}

/// The cheapest route by trying every chain of links that starts on the
/// feet's surface and ends on the goal's (each link once): the reference
/// `route` must agree with on a small graph.
fn cheapest_by_enumeration(graph: &NavGraph, feet: Vec2, goal: Vec2) -> Option<f32> {
    fn walk(graph: &NavGraph, feet: Vec2, goal: Vec2, to: usize, chain: &mut Vec<usize>, best: &mut Option<f32>) {
        let surface = chain.last().map_or(graph.surface_at(feet).unwrap(), |link| graph.links[*link].to);
        if surface == to && !chain.is_empty() {
            let cost = route_cost(graph, feet, goal, chain);
            *best = Some(best.map_or(cost, |known: f32| known.min(cost)));
        }
        for link in graph.out[surface].clone() {
            if !chain.contains(&link) {
                chain.push(link);
                walk(graph, feet, goal, to, chain, best);
                chain.pop();
            }
        }
    }
    let mut best = None;
    walk(graph, feet, goal, graph.surface_at(goal)?, &mut Vec::new(), &mut best);
    best
}

/// ⭐ A CHEAPER ARRIVAL DOES NOT RULE OUT A DEARER ONE ELSEWHERE (E4). S to M
/// directly costs 1 and lands at 0; S to X to M costs 2 and lands at 100,
/// where the leg to G starts. One best arrival per surface keeps the first
/// and pays a 100 px walk (102); keeping both arrivals finds 3.
#[test]
fn a_route_keeps_a_dearer_arrival_that_lands_where_the_next_leg_starts() {
    let graph = stated_graph(
        &[(0.0, 0.0, 0.0), (0.0, 100.0, 50.0), (200.0, 200.0, 100.0), (500.0, 500.0, 150.0)],
        &[(0, 1, 0.0, 0.0, 1.0), (0, 2, 0.0, 200.0, 1.5), (2, 1, 200.0, 100.0, 0.5), (1, 3, 100.0, 500.0, 1.0)],
    );
    let (feet, goal) = (Vec2::new(0.0, 0.0), Vec2::new(500.0, 150.0));
    let route = graph.route(feet, goal).expect("a route");
    assert_eq!(route, vec![1, 2, 3], "by X");
    assert!((route_cost(&graph, feet, goal, &route) - 3.0).abs() < 1e-4);
    // The control: the direct way is the dear one.
    assert!((route_cost(&graph, feet, goal, &[0, 3]) - 102.0).abs() < 1e-4);
    assert_eq!(cheapest_by_enumeration(&graph, feet, goal), Some(3.0));
}

/// The walk from the last landing to the goal is part of the cost: of two
/// links onto the goal's surface, the dearer one that lands by the goal wins
/// over the cheaper one 900 px away.
#[test]
fn a_route_pays_the_walk_from_its_last_landing_to_the_goal() {
    let graph = stated_graph(&[(0.0, 0.0, 0.0), (0.0, 1000.0, 50.0)], &[(0, 1, 0.0, 0.0, 1.0), (0, 1, 0.0, 900.0, 2.0)]);
    let (feet, goal) = (Vec2::new(0.0, 0.0), Vec2::new(900.0, 50.0));
    assert_eq!(graph.route(feet, goal), Some(vec![1]));
    assert_eq!(cheapest_by_enumeration(&graph, feet, goal), Some(2.0));
}

/// On a small graph with several ways round, `route` costs what trying every
/// chain of links costs, from each surface to each other.
#[test]
fn a_route_costs_what_trying_every_chain_costs() {
    let graph = stated_graph(
        &[(0.0, 50.0, 0.0), (0.0, 300.0, 40.0), (100.0, 400.0, 80.0), (250.0, 600.0, 120.0), (500.0, 700.0, 160.0)],
        &[
            (0, 1, 50.0, 10.0, 1.0), (0, 2, 0.0, 380.0, 3.0), (1, 2, 290.0, 120.0, 1.0), (1, 3, 20.0, 590.0, 4.0),
            (2, 1, 110.0, 280.0, 0.5), (2, 3, 390.0, 260.0, 1.0), (3, 4, 600.0, 510.0, 1.0), (1, 4, 300.0, 690.0, 6.0),
            (4, 2, 500.0, 400.0, 1.0), (3, 1, 250.0, 0.0, 0.2),
        ],
    );
    let mut compared = 0;
    for from in 0..graph.ground.surfaces.len() {
        for to in 0..graph.ground.surfaces.len() {
            if from == to {
                continue;
            }
            let (a, b) = (&graph.ground.surfaces[from], &graph.ground.surfaces[to]);
            let (feet, goal) = (Vec2::new(a.left, a.top), Vec2::new(b.right, b.top));
            let found = graph.route(feet, goal).map(|route| route_cost(&graph, feet, goal, &route));
            let reference = cheapest_by_enumeration(&graph, feet, goal);
            match (found, reference) {
                (Some(found), Some(reference)) => assert!((found - reference).abs() < 1e-3, "{from} to {to}: {found} not {reference}"),
                (None, None) => {}
                other => panic!("{from} to {to}: {other:?}"),
            }
            compared += 1;
        }
    }
    assert_eq!(compared, 20);
}

/// EXECUTION-COST (lifted route state): one search from a goal gives each
/// link's cost on to it, and `next` reads it. On the graph with several ways
/// round, each link's kept cost is what trying every chain from its landing
/// costs, and the leg `next` gives from each surface to each other starts a
/// cheapest route. A second ask for the same goal reads the kept table.
#[test]
fn one_search_from_a_goal_answers_every_start() {
    let graph = stated_graph(
        &[(0.0, 50.0, 0.0), (0.0, 300.0, 40.0), (100.0, 400.0, 80.0), (250.0, 600.0, 120.0), (500.0, 700.0, 160.0)],
        &[
            (0, 1, 50.0, 10.0, 1.0), (0, 2, 0.0, 380.0, 3.0), (1, 2, 290.0, 120.0, 1.0), (1, 3, 20.0, 590.0, 4.0),
            (2, 1, 110.0, 280.0, 0.5), (2, 3, 390.0, 260.0, 1.0), (3, 4, 600.0, 510.0, 1.0), (1, 4, 300.0, 690.0, 6.0),
            (4, 2, 500.0, 400.0, 1.0), (3, 1, 250.0, 0.0, 0.2),
        ],
    );
    let mut compared = 0;
    for to in 0..graph.ground.surfaces.len() {
        let goal = Vec2::new(graph.ground.surfaces[to].right, graph.ground.surfaces[to].top);
        let table = graph.to_goal(to, goal.x);
        assert!(std::sync::Arc::ptr_eq(&table, &graph.to_goal(to, goal.x)), "the same goal searched again");
        for (index, link) in graph.links.iter().enumerate() {
            let land = link.leg.land;
            let onward = cheapest_by_enumeration(&graph, land, goal);
            let direct = (link.to == to).then(|| (goal.x - land.x).abs());
            let reference = [onward, direct].into_iter().flatten().reduce(f32::min).unwrap_or(f32::INFINITY);
            assert!((table[index] - reference).abs() < 1e-3 || (table[index].is_infinite() && reference.is_infinite()),
                "link {index} to surface {to}: {} not {reference}", table[index]);
        }
        for from in (0..graph.ground.surfaces.len()).filter(|from| *from != to) {
            let feet = Vec2::new(graph.ground.surfaces[from].left, graph.ground.surfaces[from].top);
            let reference = cheapest_by_enumeration(&graph, feet, goal);
            match (graph.next(feet, goal), reference) {
                (NavNext::Leg(leg), Some(reference)) => {
                    let first = graph.out[from].iter().copied()
                        .find(|link| graph.links[*link].leg.start == leg.start && graph.links[*link].leg.land == leg.land)
                        .expect("the leg is a link from the feet's surface");
                    let cost = (leg.start.x - feet.x).abs() + graph.links[first].cost + table[first];
                    assert!((cost - reference).abs() < 1e-3, "{from} to {to}: the first leg starts a {cost} route, not {reference}");
                }
                (NavNext::NoRoute, None) => {}
                other => panic!("{from} to {to}: {other:?}"),
            }
            compared += 1;
        }
    }
    assert_eq!(compared, 20);
}

/// ⭐ A BODY'S MOTION IS MEASURED ONCE, WHATEVER ROOM (E4 step 2). The cache
/// builds one walker's graph in two rooms and measures its envelope once;
/// each graph is the one a fresh `build` makes. A second body (another
/// size) is measured again: the motion is the body's, not the cache's.
#[test]
fn a_body_built_in_two_rooms_measures_its_motion_once() {
    let body = walker();
    let envelope = TraversalEnvelope::measure(&body, normal_frame(), EnvelopeProbe::default()).expect("measured");
    let level_gap = envelope.landing_lead(0.0).expect("a level jump lands");
    let rooms = [room(envelope.apex_rise(), level_gap), room(envelope.apex_rise(), level_gap * 0.5)];
    use crate::navigation::{NavGraphCache, NavGraphKey};
    let mut cache = NavGraphCache::with_capacity(4);
    let key_of = |world: &World, size: Vec2| {
        NavGraphKey::new(world, &[], body.model.spec(), body.abilities.abilities, size, ambition_platformer2d_core::frame::BodyMaterial::IDENTITY, body.base_size, normal_frame())
    };
    let size = body.kinematics.canonical_size;
    for world in &rooms {
        let key = key_of(world, size);
        let kept = cache
            .get_or_build_measured(key, world, &[], None)
            .expect("a graph")
            .clone();
        let fresh = NavGraph::build(world, &key.probe_body(), normal_frame()).expect("a graph");
        assert_eq!(kept.ground.surfaces, fresh.ground.surfaces);
        assert_eq!((kept.links, kept.out), (fresh.links, fresh.out));
    }
    assert_ne!(key_of(&rooms[0], size), key_of(&rooms[1], size), "premise: two rooms");
    assert_eq!(cache.motion_measures(), 1, "the walker's motion was measured again in the second room");
    let bigger = key_of(&rooms[0], size * 1.5);
    let _ = cache.get_or_build_measured(bigger, &rooms[0], &[], None);
    assert_eq!(cache.motion_measures(), 2, "control: another body is measured");
}

/// A surface's reach is searched once and kept: the second ask returns the
/// same slice, and every kept answer is the search's own (`from` first, in
/// search order). The control: a surface no link leaves reaches only itself.
#[test]
fn a_surfaces_reach_is_searched_once_and_kept() {
    let graph = stated_graph(
        &[(0.0, 0.0, 0.0), (0.0, 100.0, 50.0), (200.0, 200.0, 100.0), (500.0, 500.0, 150.0)],
        &[(0, 1, 0.0, 0.0, 1.0), (0, 2, 0.0, 200.0, 1.5), (2, 1, 200.0, 100.0, 0.5), (1, 3, 100.0, 500.0, 1.0)],
    );
    for from in 0..graph.ground.surfaces.len() {
        let first = graph.reach_from(from);
        assert_eq!(first, graph.search_reach(from, |_| true).as_slice());
        assert!(std::ptr::eq(first, graph.reach_from(from)), "{from}: searched again");
    }
    assert_eq!(graph.reach_from(0), &[0, 1, 2, 3]);
    assert_eq!(graph.reach_from(3), &[3], "control: G leads nowhere");
    assert!(graph.reaches(2, 3) && !graph.reaches(3, 0));
}

#[test]
fn a_kernel_that_always_walks_finds_the_same_jump_route() {
    use ae::movement::{KernelBody, KernelEntry, KernelTurn, MotionKernel, MotionKernels};
    struct Walker;
    impl MotionKernel for Walker {
        const ID: &'static str = "navigation.walker";
        type State = ();
        type Params = ();
        fn step(_: &(), _: &mut (), _: &mut KernelBody<'_, '_>) -> KernelTurn { KernelTurn::Walk }
    }
    let fixture = Fixture::new();
    let start = fixture.middle("floor");
    let goal = fixture.middle("ledge");
    let expected = fixture.graph.route(start, goal).expect("a jump across the gap");
    let mut body = fixture.body;
    let kernels = MotionKernels::new(vec![KernelEntry::of::<Walker>().unwrap()]).unwrap();
    let spec = KernelEntry::spec::<Walker>(&(), body.model.axis().unwrap().params).unwrap();
    body.model = ae::MotionModel::of_spec(spec);
    let frame = normal_frame();
    let motion = NavMotion::measure_with(&body, frame, Some(&kernels)).unwrap();
    let graph = NavGraph::build_measured(&fixture.world, &[], &body, frame, &motion, None).unwrap();
    assert_eq!(graph.route(start, goal).unwrap(), expected);
}
