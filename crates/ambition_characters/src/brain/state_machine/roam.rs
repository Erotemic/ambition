//! Roam: go to places in the room, one after the other, and rest at each.
//!
//! The brain owns the POLICY: which place, when, and how long to rest. It
//! does not know the room. Each tick the navigation advisor gives it
//! ([`ae::navigation::NavAdvice`], in the snapshot) some places it can reach
//! from where it stands, and a place beside its target when a route goes
//! there. The brain chooses one and hands it to its [`NavFollower`], which
//! gets the body there. Any body with this brain and the advisor navigates:
//! nothing here is about one character.
//!
//! ALL of [`RoamState`] gates what the body does next, so all of it is
//! rewound (`SnapshotCursor for Brain`).

use ambition_platformer2d_core as ae;
use ae::navigation::{mix, ErrandSight, NavNext, NavigationMethod, NavigationTask, RouteWait};

use super::nav_follower::{DriveFollower, Followed, NavFollower};
use super::BrainSnapshot;
use crate::actor::control::ActorControlFrame;

/// The pause at a place when the body is at play (s).
const PLAY_PAUSE_S: f32 = 0.25;
/// The pause after a place the body could not get to (s).
const GAVE_UP_PAUSE_S: f32 = 0.5;
/// A place this near is not a new place to go to (px).
const SAME_PLACE: f32 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoamCfg {
    pub navigation: NavigationMethod,
    pub look_interval_s: f32,
    /// The space the actor prefers between a landing and the support edge (px).
    pub preferred_landing_margin: f32,
    /// Prefer a walk on this support when it has this much space (px).
    pub local_trip_min_px: Option<f32>,
    /// The walk speed between take-offs (px/s). A run-up and a jump are at
    /// the body's top speed.
    pub speed: f32,
    /// The speed to a point that is far (px/s).
    pub trot_speed: f32,
    /// The shortest and the longest rest at a place (s).
    pub rest_min_s: f32,
    pub rest_max_s: f32,
    /// How often the next place is beside the body it attends to (the
    /// nearest player, for a friendly body) and not a place by chance, 0 to 1.
    pub company: f32,
    /// A body farther than this from the one it attends to goes to it next,
    /// when a route goes there (px). Zero: the body does not keep near.
    pub stay_within: f32,
    /// How often the body is in a playful mood, 0 to 1. A mood lasts four
    /// places: the body runs to each and does not rest between them.
    pub playful: f32,
    /// A resting body faces a target this near (px).
    pub notice_radius: f32,
    /// A body whose company comes nearer than this goes to it at once, out
    /// of any rest: it comes to meet a player who walks up (px). Zero: it
    /// does not.
    pub greet_within: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoamState {
    /// The place the body is going to, and how far it is on the way.
    pub nav: NavFollower,
    /// The task owns the current goal.
    pub task: Option<NavigationTask>,
    /// The time this body has spent executing its roaming policy (s).
    pub clock: f32,
    /// The time on this body's clock when the rest ends (s).
    pub until: f32,
    /// The next time the actor can look for company (s).
    pub look_again_at: f32,
    /// How many goals this brain has chosen: the seed of the next choice.
    pub picks: u32,
}

/// Is the body in a playful mood for its choice number `picks`? A mood is a
/// function of the count of choices, so it is no more state to rewind.
fn playful(cfg: &RoamCfg, picks: u32) -> bool {
    cfg.playful > 0.0 && chance(picks / 4, 0x9A) < cfg.playful
}

/// A number from 0 to 1 for choice `salt` of pick `picks`.
fn chance(picks: u32, salt: u64) -> f32 {
    (mix(((picks as u64) << 8) ^ salt) % 10_000) as f32 / 9_999.0
}

pub(super) fn tick_roam(cfg: &RoamCfg, state: &mut RoamState, snapshot: &BrainSnapshot, out: &mut ActorControlFrame) {
    *out = ActorControlFrame::neutral();
    out.facing = snapshot.actor_facing;
    if snapshot.dt <= 0.0 {
        return;
    }
    state.clock += snapshot.dt;
    let now = state.clock;
    let advice = &snapshot.navigation;
    let rest = |picks: u32| {
        if playful(cfg, picks) {
            return PLAY_PAUSE_S;
        }
        cfg.rest_min_s + (cfg.rest_max_s - cfg.rest_min_s).max(0.0) * chance(picks, 0x51)
    };

    let at_play = playful(cfg, state.picks);
    let catch_up = advice.catch_up_speed.min(snapshot.max_run_speed);
    let pace = |far: bool| match (at_play, far) {
        _ if advice.lead_pace.is_some() => advice.lead_pace.unwrap_or_default(),
        // At play the body runs, and the follower slows it at the point.
        (true, _) => snapshot.max_run_speed,
        (false, true) => cfg.trot_speed.max(catch_up),
        (false, false) => cfg.speed.max(catch_up),
    };
    match advice.errand {
        ErrandSight::At(place) | ErrandSight::Door(place) => {
            if !state.nav.committed() && (state.task != advice.task || state.nav.goal != Some(place)) {
                state.nav.go_to(place);
                state.task = advice.task;
            }
            state.nav.drive(snapshot, pace, out);
            return;
        }
        ErrandSight::Waiting(_) => {
            if state.task.is_none() && !state.nav.committed() {
                state.nav.stop();
            }
            // Keep the failure until the advisor can compare it with the task's place.
            if state.nav.failed_goal().is_none() {
                state.nav.drive(snapshot, pace, out);
            }
            return;
        }
        _ => {
            if state.task.take().is_some() {
                state.nav.stop();
            }
        }
    }
    if let Some(at) = advice.look_at {
        out.facing = snapshot.face_toward(snapshot.acceleration_frame().to_local(at - advice.feet).x);
        return;
    }
    if state.nav.leg.is_none() && advice.goal == state.nav.goal
        && matches!(advice.next, NavNext::Waiting(RouteWait::Unsupported | RouteWait::Deferred))
    {
        state.nav.stop();
        state.until = now + GAVE_UP_PAUSE_S;
        return;
    }
    match state.nav.drive(snapshot, pace, out) {
        Followed::Going => return,
        Followed::Arrived => {
            state.until = now + rest(state.picks);
            return;
        }
        Followed::NoRoute | Followed::ExecutionFailed => {
            state.until = now + GAVE_UP_PAUSE_S;
            return;
        }
        Followed::Idle => {}
    }

    // At rest. Look at the attended body when it is near. The advice's place
    // is beside it, and a friendly body has no combat target to read.
    let frame = snapshot.acceleration_frame();
    let look_due = now >= state.look_again_at;
    if look_due && cfg.look_interval_s > 0.0 {
        state.look_again_at = now + cfg.look_interval_s;
    }
    let to_company = advice.target_place.map(|place| frame.to_local(place - advice.feet));
    if let Some(offset) = to_company.filter(|offset| offset.length() <= cfg.notice_radius) {
        out.facing = snapshot.face_toward(offset.x);
    }
    // A player who walks up is met: the rest ends for it. Beside the body
    // already, there is nowhere to go.
    let greeting = cfg.greet_within > 0.0 && to_company.is_some_and(|offset| offset.length() <= cfg.greet_within);
    if greeting && snapshot.actor_on_ground {
        if let Some(place) = advice.target_place.filter(|place| place.distance(advice.feet) > SAME_PLACE) {
            state.nav.go_to(place);
            state.picks = state.picks.wrapping_add(1);
            return;
        }
    }
    // A body starts with a rest, not with a journey.
    if state.picks == 0 && state.until == 0.0 {
        state.until = now + rest(0);
    }
    if now < state.until || !snapshot.actor_on_ground {
        return;
    }
    let far = |place: &&ae::Vec2| place.distance(advice.feet) > SAME_PLACE;
    let pool: Vec<&ae::Vec2> = advice.waypoints().iter().filter(far).collect();
    if pool.is_empty() {
        // Nowhere to go from here (or no advisor): rest again.
        state.until = now + rest(state.picks).max(0.5);
        state.picks = state.picks.wrapping_add(1);
        return;
    }
    // Beside the target, when the body wants company or is too far from it,
    // and a route goes there. If not, a place by chance.
    let lonely = cfg.stay_within > 0.0 && to_company.is_some_and(|offset| offset.length() > cfg.stay_within);
    let beside_target = advice
        .target_place
        .filter(|place| place.distance(advice.feet) > SAME_PLACE)
        .filter(|_| lonely || chance(state.picks, 0xC0) < cfg.company);
    let place = beside_target.unwrap_or_else(|| *pool[(mix(state.picks as u64 ^ 0xA7) % pool.len() as u64) as usize]);
    state.nav.go_to(place);
    state.picks = state.picks.wrapping_add(1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ae::navigation::{LegPhase, NavAdvice, NavLeg, NavLegKind};
    use ae::Vec2;

    const CFG: RoamCfg = RoamCfg {
        navigation: NavigationMethod::SimulationBacked,
        look_interval_s: 0.0,
        preferred_landing_margin: 0.0,
        local_trip_min_px: None,
        speed: 50.0,
        trot_speed: 100.0,
        rest_min_s: 1.0,
        rest_max_s: 2.0,
        company: 0.0,
        stay_within: 0.0,
        playful: 0.0,
        notice_radius: 0.0,
        greet_within: 0.0,
    };
    const HERE: Vec2 = Vec2::new(100.0, 500.0);
    const THERE: Vec2 = Vec2::new(400.0, 440.0);

    /// A body on the ground at `HERE` that can reach `THERE`.
    fn standing(sim_time: f32) -> BrainSnapshot {
        let mut advice = NavAdvice { feet: HERE, waypoint_count: 2, ..Default::default() };
        advice.waypoints[0] = HERE;
        advice.waypoints[1] = THERE;
        BrainSnapshot {
            actor_pos: HERE - Vec2::Y * 32.0,
            actor_on_ground: true,
            sim_time,
            dt: 1.0 / 60.0,
            max_run_speed: 120.0,
            navigation: advice,
            ..BrainSnapshot::idle()
        }
    }

    fn tick(cfg: &RoamCfg, state: &mut RoamState, snapshot: &BrainSnapshot) -> ActorControlFrame {
        let mut snapshot = snapshot.clone();
        snapshot.dt = (snapshot.sim_time - state.clock).max(snapshot.dt);
        let mut out = ActorControlFrame::neutral();
        tick_roam(cfg, state, &snapshot, &mut out);
        out
    }

    /// A companion walks at its own pace, and runs when its leader is ahead.
    #[test]
    fn a_follower_that_is_behind_goes_at_its_leaders_speed() {
        let speed = |catch_up_speed: f32| {
            let mut snapshot = standing(1.0);
            let place = HERE + Vec2::X * 600.0;
            snapshot.navigation.errand = ErrandSight::At(place);
            snapshot.navigation.goal = Some(place);
            snapshot.navigation.next = NavNext::Leg(NavLeg {
                kind: NavLegKind::Walk, start: HERE, takeoff: HERE, land: place,
                land_span: [place.x - 20.0, place.x + 20.0], admitted_s: None,
            });
            snapshot.navigation.catch_up_speed = catch_up_speed;
            let mut state = RoamState::default();
            tick(&CFG, &mut state, &snapshot);
            tick(&CFG, &mut state, &snapshot).locomotion.x * snapshot.max_run_speed
        };
        assert!((speed(0.0) - 100.0).abs() < 1.0, "its trot: {}", speed(0.0));
        assert!((speed(110.0) - 110.0).abs() < 1.0, "its leader's speed: {}", speed(110.0));
        assert!((speed(200.0) - 120.0).abs() < 1.0, "never past its own top speed: {}", speed(200.0));
    }

    #[test]
    fn a_roamer_requests_destination_or_route_only_when_needed() {
        use crate::brain::{Brain, NavigationRequest, StateMachineCfg};

        let request = |state, now, grounded| {
            Brain::StateMachine(StateMachineCfg::Roam { cfg: CFG, state })
                .navigation_request(now, grounded).unwrap()
        };
        let mut state = RoamState { until: 5.0, ..Default::default() };
        assert_eq!(request(state, 4.0, true), NavigationRequest::default());
        assert_eq!(request(state, 6.0, false), NavigationRequest::default());
        assert_eq!(request(state, 6.0, true).destination_seed, Some(0));
        state.nav.go_to(THERE);
        assert_eq!(request(state, 6.0, true).next_leg, Some(THERE));
        state.nav.leg = Some(NavLeg { kind: NavLegKind::Hop, start: HERE, land: THERE, ..Default::default() });
        state.nav.phase = LegPhase::Air;
        assert_eq!(request(state, 7.0, false), NavigationRequest { following_leg: true, ..Default::default() });
        state.nav.leg = None;
        assert_eq!(request(state, 8.0, true).next_leg, Some(THERE));
    }

    /// A hop that comes down at the landing's height on ANOTHER surface is a
    /// miss: the follower plans again, and gives the goal up after three in a
    /// row. With the height alone as the test it was an arrival each time, the
    /// misses went back to zero, and the follower never gave up.
    #[test]
    fn a_follower_that_lands_on_another_surface_counts_a_miss_and_gives_up_after_three() {
        use super::super::nav_follower::{DriveFollower, Followed, NavFollower};
        // `THERE` is on a surface from x 360 to 440. The other surface of
        // that height is under x 100.
        let leg = NavLeg {
            kind: NavLegKind::Hop,
            start: HERE,
            takeoff: HERE,
            land: THERE,
            land_span: [360.0, 440.0],
            admitted_s: None,
        };
        let landed_at = |x: f32| {
            let mut snapshot = standing(5.0);
            snapshot.navigation.feet = Vec2::new(x, THERE.y);
            snapshot
        };
        let in_the_air = |misses: u8| NavFollower {
            goal: Some(THERE),
            leg: Some(leg),
            phase: LegPhase::Air,
            time_left: 100.0,
            approach_pace: 0.0,
            misses,
        };
        let mut out = ActorControlFrame::neutral();
        // The control: on the landing's surface, short of the point. The leg
        // is done and the misses are forgotten.
        let mut nav = in_the_air(2);
        assert_eq!(nav.drive(&landed_at(380.0), |_| 50.0, &mut out), Followed::Going);
        assert_eq!((nav.leg, nav.misses), (None, 0));

        let mut nav = in_the_air(0);
        for miss in 1..=3 {
            nav.leg = Some(leg);
            nav.phase = LegPhase::Air;
            assert_eq!(nav.drive(&landed_at(100.0), |_| 50.0, &mut out), Followed::Going);
            assert_eq!((nav.leg, nav.misses), (None, miss), "landing {miss} on the other surface");
        }
        assert_eq!(nav.drive(&landed_at(100.0), |_| 50.0, &mut out), Followed::ExecutionFailed);
    }

    #[test]
    fn a_roamer_rests_chooses_a_place_takes_its_leg_and_rests_again() {
        let mut state = RoamState::default();
        // It starts with a rest.
        tick(&CFG, &mut state, &standing(0.1));
        assert!(state.nav.goal.is_none() && state.until >= 1.1 && state.until <= 2.1, "{state:?}");
        tick(&CFG, &mut state, &standing(0.5));
        assert!(state.nav.goal.is_none());
        // The rest ends: the one place that is not here.
        tick(&CFG, &mut state, &standing(3.0));
        assert_eq!((state.nav.goal, state.picks), (Some(THERE), 1));

        // The advisor answers the goal with a hop from the edge.
        let leg = NavLeg {
            kind: NavLegKind::Hop,
            start: HERE,
            takeoff: HERE,
            land: THERE,
            land_span: [THERE.x - 40.0, THERE.x + 40.0],
            admitted_s: None,
        };
        let mut answered = standing(3.1);
        answered.navigation.goal = Some(THERE);
        answered.navigation.next = NavNext::Leg(leg);
        tick(&CFG, &mut state, &answered);
        assert_eq!((state.nav.leg, state.nav.phase), (Some(leg), LegPhase::Approach));
        // At rest at the start: it commits, then it jumps toward the place.
        tick(&CFG, &mut state, &answered);
        assert_eq!(state.nav.phase, LegPhase::Commit);
        let before_pause = state;
        let mut paused = answered.clone();
        paused.dt = 0.0;
        paused.sim_time = 100.0;
        let mut out = ActorControlFrame::neutral();
        tick_roam(&CFG, &mut state, &paused, &mut out);
        assert_eq!(state, before_pause);
        assert!(!out.jump_pressed());
        let jump = tick(&CFG, &mut state, &answered);
        assert!(jump.jump_pressed() && jump.jump_held() && jump.locomotion.x > 0.0, "{jump:?}");

        // On the landing surface: the leg is done, and the advisor says so.
        state.nav.phase = LegPhase::Air;
        let mut landed = standing(4.0);
        landed.navigation.feet = THERE;
        landed.navigation.goal = Some(THERE);
        landed.navigation.next = NavNext::Arrived;
        tick(&CFG, &mut state, &landed);
        assert!(state.nav.leg.is_none() && state.nav.goal == Some(THERE));
        tick(&CFG, &mut state, &landed);
        assert!(state.nav.goal.is_none() && state.until > 4.0, "{state:?}");
    }

    #[test]
    fn an_answer_to_another_goal_is_not_followed() {
        let mut state = RoamState { picks: 1, ..Default::default() };
        state.nav.go_to(THERE);
        let mut stale = standing(1.0);
        stale.navigation.goal = Some(HERE);
        stale.navigation.next = NavNext::Leg(NavLeg::default());
        tick(&CFG, &mut state, &stale);
        assert!(state.nav.leg.is_none() && state.nav.goal == Some(THERE));
        // The control: the same answer for the goal it holds is followed.
        stale.navigation.goal = Some(THERE);
        tick(&CFG, &mut state, &stale);
        assert!(state.nav.leg.is_some());
    }

    /// An errand is before rest: a resting body goes to the errand's place,
    /// and is not sent again while it goes there. The control: with no
    /// errand, the same resting body stays.
    #[test]
    fn a_resting_roamer_goes_on_its_errand() {
        let errand = |sight| {
            let mut snapshot = standing(1.0);
            snapshot.navigation.errand = sight;
            snapshot.navigation.task = (sight != ErrandSight::NoRequest).then_some(NavigationTask::Fetch);
            snapshot
        };
        let mut resting = RoamState { until: 100.0, picks: 1, ..Default::default() };
        tick(&CFG, &mut resting, &errand(ErrandSight::NoRequest));
        assert_eq!(resting.nav.goal, None, "control: a resting body with no errand stays");
        tick(&CFG, &mut resting, &errand(ae::navigation::ErrandSight::At(THERE)));
        assert_eq!(resting.nav.goal, Some(THERE));
        let mut going = errand(ae::navigation::ErrandSight::At(THERE));
        going.navigation.goal = Some(THERE);
        going.navigation.next = NavNext::Leg(NavLeg::default());
        tick(&CFG, &mut resting, &going);
        let leg = resting.nav.leg;
        assert!(leg.is_some(), "the body follows the leg to its errand");
        tick(&CFG, &mut resting, &going);
        assert_eq!(resting.nav.goal, Some(THERE), "the errand did not send the follower again");
        let waiting = errand(ErrandSight::Waiting(ae::navigation::RouteWait::Deferred));
        tick(&CFG, &mut resting, &waiting);
        assert_eq!(resting.nav.goal, Some(THERE));
        tick(&CFG, &mut resting, &errand(ErrandSight::NoRequest));
        assert_eq!((resting.task, resting.nav.goal, resting.nav.leg), (None, None, None));
        // A place the errand cannot reach is not a place to go to.
        let mut idle = RoamState { until: 100.0, picks: 1, ..Default::default() };
        tick(&CFG, &mut idle, &errand(ae::navigation::ErrandSight::NoRoute));
        assert_eq!(idle.nav.goal, None);
        // The zone that leads to the item is a place to go to.
        let mut idle = RoamState { until: 100.0, picks: 1, ..Default::default() };
        tick(&CFG, &mut idle, &errand(ae::navigation::ErrandSight::Door(THERE)));
        assert_eq!(idle.nav.goal, Some(THERE), "a body goes to the zone that leads to its errand");
    }

    /// A body that greets comes out of its rest to meet a player who walks
    /// up, and stays at rest while the player is farther off.
    #[test]
    fn a_greeter_at_rest_goes_to_meet_a_player_who_comes_near() {
        let greets = RoamCfg { greet_within: 250.0, ..CFG };
        let place = |at: Vec2| {
            let mut snapshot = standing(5.0);
            snapshot.navigation.target_place = Some(at);
            snapshot
        };
        let near = HERE + Vec2::new(200.0, 0.0);
        let far = HERE + Vec2::new(400.0, 0.0);
        let mut state = RoamState { until: 1000.0, picks: 1, ..Default::default() };
        tick(&greets, &mut state, &place(far));
        assert_eq!(state.nav.goal, None, "a player beyond the greeting stays unmet");
        tick(&greets, &mut state, &place(near));
        assert_eq!(state.nav.goal, Some(near), "the rest ends for a player who walks up");
        // The control: a body that does not greet rests on.
        let mut state = RoamState { until: 1000.0, picks: 1, ..Default::default() };
        tick(&CFG, &mut state, &place(near));
        assert_eq!(state.nav.goal, None);
    }

    #[test]
    fn a_roamer_too_far_from_its_target_goes_beside_it_when_a_route_goes_there() {
        let keeps_near = RoamCfg { stay_within: 200.0, ..CFG };
        let beside = Vec2::new(700.0, 500.0);
        // A friendly body: no combat target. What it attends to is in the advice.
        let far_target = |place: Option<Vec2>| {
            let mut snapshot = standing(5.0);
            snapshot.navigation.target_place = place;
            snapshot
        };
        let mut state = RoamState { until: 1.0, picks: 1, ..Default::default() };
        tick(&keeps_near, &mut state, &far_target(Some(beside)));
        assert_eq!(state.nav.goal, Some(beside));
        // No route to the target: a place by chance.
        let mut state = RoamState { until: 1.0, picks: 1, ..Default::default() };
        tick(&keeps_near, &mut state, &far_target(None));
        assert_eq!(state.nav.goal, Some(THERE));
        // The control: a body that does not keep near goes by chance too.
        let mut state = RoamState { until: 1.0, picks: 1, ..Default::default() };
        tick(&CFG, &mut state, &far_target(Some(beside)));
        assert_eq!(state.nav.goal, Some(THERE));
    }
}
