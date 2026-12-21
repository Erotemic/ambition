use ae::navigation::{follow_flight, FlightFacts, FlightProgress, LegInput, FLIGHT_ARRIVE};
use ambition_characters::actor::control::ActorControlFrame;
use ambition_characters::brain::{
    fighter::data::{FighterState, SustainedRecovery},
    BrainSnapshot,
};
use ambition_characters::perception::{Perceived, SolidKind, WorldView};
use ambition_entity_catalog::AuthoredRecoveryRoute;
use ambition_platformer2d_core::{self as ae, Aabb, AabbExt, Vec2};

use crate::util::SignumOr;

/// Current movement authority for a fighter's sustained recovery.
#[derive(Clone, Copy, Debug, Default)]
pub enum RecoveryControl {
    #[default]
    Absent,
    Reserved,
    Flight(ControlledFlight),
}

/// Live facts for the body that a fighter controls in flight.
#[derive(Clone, Copy, Debug)]
pub struct ControlledFlight {
    pub flight: FlightFacts,
    pub bounds: Aabb,
    pub rider_bounds: Aabb,
    pub command_speed: f32,
    pub steering_enabled: bool,
}

pub(super) fn recovery_input(
    state: &mut FighterState,
    snapshot: &BrainSnapshot,
    control: RecoveryControl,
) -> Option<ActorControlFrame> {
    use SustainedRecovery::{Acquiring, Guiding, Released};

    if !snapshot.alive || snapshot.captured || snapshot.captive.is_some() {
        state.sustained_recovery = None;
        return None;
    }
    let accepted = snapshot
        .own_move
        .as_ref()
        .filter(|own| {
            matches!(
                own.spec.gates.recovery_route,
                Some(AuthoredRecoveryRoute::SustainedAuthority { .. })
            )
        })
        .map(|own| own.instance);
    let view = state.perception.perceive();
    let steering_view = view.as_deref().filter(|_| !snapshot.execution_withheld);
    if let (Some(Guiding { instance, floor }), RecoveryControl::Flight(flight)) =
        (state.sustained_recovery, control)
    {
        let (frame, floor) = flight.recovery_input(snapshot.actor_facing, steering_view, floor);
        state.sustained_recovery = Some(Guiding { instance, floor });
        return Some(frame);
    }
    let instance = match state.sustained_recovery {
        Some(Guiding { instance, floor } | Released { instance, floor })
            if accepted.is_none_or(|current| current == instance) =>
        {
            if let Some((frame, floor)) = landing_input(snapshot, view, floor) {
                state.sustained_recovery = Some(Released { instance, floor });
                return Some(frame);
            }
            if accepted == Some(instance) {
                state.sustained_recovery = Some(Released { instance, floor });
                return None;
            }
            None
        }
        Some(Acquiring(instance)) if !matches!(control, RecoveryControl::Absent) => {
            accepted.or(Some(instance))
        }
        _ => accepted,
    };
    state.sustained_recovery = instance.map(Acquiring);
    let instance = instance?;
    if let RecoveryControl::Flight(flight) = control {
        let (frame, floor) = flight.recovery_input(snapshot.actor_facing, steering_view, None);
        state.sustained_recovery = Some(Guiding { instance, floor });
        return Some(frame);
    }
    let mut input = ActorControlFrame::neutral();
    input.facing = snapshot.actor_facing;
    Some(input)
}

fn landing_input(
    snapshot: &BrainSnapshot,
    view: Option<Perceived<'_>>,
    floor: Option<Aabb>,
) -> Option<(ActorControlFrame, Option<Aabb>)> {
    if snapshot.actor_on_ground {
        return None;
    }
    let mut input = ActorControlFrame::neutral();
    input.facing = snapshot.actor_facing;
    if snapshot.execution_withheld {
        return Some((input, floor));
    }
    let Some(view) = view else {
        return Some((input, floor));
    };
    if super::reeling::still_reeling(view) {
        return None;
    }
    // If the rider falls past the floor, use the shared recovery planner again.
    let ledge = view.recovery_landing(floor)?;
    let toward = ledge.toward.signum_or(0.0);
    input.locomotion = ae::LocalAxes::new(toward, 0.0);
    input.facing = toward.signum_or(snapshot.actor_facing);
    Some((input, Some(ledge.floor)))
}

impl ControlledFlight {
    fn recovery_input(
        self,
        facing: f32,
        view: Option<&WorldView>,
        preferred: Option<Aabb>,
    ) -> (ActorControlFrame, Option<Aabb>) {
        let mut input = ActorControlFrame::neutral();
        input.facing = facing;
        let Some(view) = view.filter(|_| self.steering_enabled) else {
            return (input, preferred);
        };
        let Some((floor, route)) = self.route_to_support(view, facing, preferred) else {
            return (input, None);
        };
        let axes = self.follow_route(&route.points[..route.len], view);
        input.velocity_target = ae::WorldVec2(
            (self.flight.side * axes.axis + self.flight.down * axes.axis_down) * self.command_speed,
        );
        // The lease releases the rider. A jump or burst can release it early.
        (input, Some(floor))
    }

    fn follow_route(self, points: &[Vec2], view: &WorldView) -> LegInput {
        let (axes, progress) = follow_flight(points, 1, &self.flight);
        let FlightProgress::Going(next) = progress else {
            return axes;
        };
        if next == 1 || self.clears_leg(view, self.flight.center, points[next]) {
            return axes;
        }

        // The follower can pass a nearby waypoint. Check the direct leg from
        // the current pose before skipping the waypoint.
        let corner = (2..next)
            .rev()
            .find(|&index| self.clears_leg(view, self.flight.center, points[index]))
            .unwrap_or(1);
        follow_flight(&points[..=corner], corner, &self.flight).0
    }

    fn clears_leg(self, view: &WorldView, from: Vec2, to: Vec2) -> bool {
        let shift = from - self.flight.center;
        let delta = to - from;
        let rider = self.rider_bounds;
        let offset = rider.center() - self.flight.center;
        let death_line = view.death_line();
        let inside = |point: Vec2| {
            point.cmpgt(death_line.min).all() && point.cmplt(death_line.max).all()
        };
        inside(to)
            && inside(to + offset)
            && view.terrain.iter().all(|solid| {
                solid.kind == SolidKind::OneWay
                    || (self.bounds.translated(shift).sweep_hit(delta, solid.aabb).is_none()
                        && rider.translated(shift).sweep_hit(delta, solid.aabb).is_none())
            })
    }

    fn route_to_support(
        self,
        view: &WorldView,
        facing: f32,
        preferred: Option<Aabb>,
    ) -> Option<(Aabb, Route)> {
        let floors = view.terrain.iter().filter(|solid| WorldView::stands_on(solid));
        if let Some(floor) = preferred.filter(|floor| floors.clone().any(|solid| solid.aabb == *floor)) {
            if let Some(route) = self.route_to_floor(view, facing, floor) {
                return Some((floor, route));
            }
        }

        floors
            .filter(|solid| Some(solid.aabb) != preferred)
            .filter_map(|solid| self.route_to_floor(view, facing, solid.aabb).map(|route| (solid.aabb, route)))
            .min_by(|(_, a), (_, b)| a.compare(b, self.flight.side * facing))
    }

    fn route_to_floor(self, view: &WorldView, facing: f32, floor: Aabb) -> Option<Route> {
        let FlightFacts {
            center, side, down, ..
        } = self.flight;
        let rider = self.rider_bounds;
        let clearance = 2.0 * FLIGHT_ARRIVE;
        let offset = rider.center() - center;

        let inset = rider.gravity_half(side) + clearance;
        let left = floor.head_coord(side) + inset;
        let right = floor.feet_coord(side) - inset;
        if left > right {
            return None;
        }
        let across = rider.center().dot(side).clamp(left, right) - offset.dot(side);
        let pair_feet = rider.feet_coord(down).max(self.bounds.feet_coord(down));
        let height = floor.head_coord(down) - (pair_feet - center.dot(down)) - clearance;
        let goal = side * across + down * height;
        let rise = side * center.dot(side) + down * height;

        // Check the full path from the live pose of each body.
        let pair_low = rider.head_coord(side).min(self.bounds.head_coord(side));
        let pair_high = rider.feet_coord(side).max(self.bounds.feet_coord(side));
        let detour = |across: f32| {
            Route::around(
                center,
                side * across + down * center.dot(down),
                side * across + down * height,
                goal,
            )
        };
        let outside_left =
            floor.head_coord(side) - (pair_high - center.dot(side)) - clearance;
        let outside_right =
            floor.feet_coord(side) - (pair_low - center.dot(side)) + clearance;

        // A rider released at this point can fall onto the support.
        let released = rider.translated(goal - center);
        let fall = down * (floor.head_coord(down) - released.feet_coord(down));
        if view.terrain.iter().any(|solid| {
            solid.kind == SolidKind::Hazard
                && released.sweep_hit(fall, solid.aabb).is_some()
        }) {
            return None;
        }

        [
            Route::direct(center, goal),
            Route::via(center, rise, goal),
            detour(outside_left),
            detour(outside_right),
        ]
        .into_iter()
        .filter(|route| {
            route.points[..route.len]
                .windows(2)
                .all(|leg| self.clears_leg(view, leg[0], leg[1]))
        })
        .min_by(|a, b| a.compare(b, side * facing))
    }
}

struct Route {
    points: [Vec2; 4],
    len: usize,
    distance: f32,
}

impl Route {
    fn direct(start: Vec2, goal: Vec2) -> Self {
        Self {
            points: [start, goal, goal, goal],
            len: 2,
            distance: start.distance(goal),
        }
    }

    fn via(start: Vec2, rise: Vec2, goal: Vec2) -> Self {
        Self {
            points: [start, rise, goal, goal],
            len: 3,
            distance: start.distance(rise) + rise.distance(goal),
        }
    }

    fn around(start: Vec2, side: Vec2, rise: Vec2, goal: Vec2) -> Self {
        Self {
            points: [start, side, rise, goal],
            len: 4,
            distance: start.distance(side) + side.distance(rise) + rise.distance(goal),
        }
    }

    fn compare(&self, other: &Self, forward: Vec2) -> std::cmp::Ordering {
        self.distance.total_cmp(&other.distance).then_with(|| {
            other.points[1]
                .dot(forward)
                .total_cmp(&self.points[1].dot(forward))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ae::navigation::{FlightLaw, FLIGHT_PASS};
    use ambition_characters::brain::fighter::{data::FighterCfg, profile::FighterBrainProfile};
    use ambition_characters::brain::OwnMoveFact;
    use ambition_characters::perception::PerceivedSolid;
    use ambition_entity_catalog::{ClipBinding, MoveSpec};

    #[test]
    fn a_ride_keeps_its_landing_side_until_its_route_is_lost() {
        let mut state = FighterState::new(&FighterCfg::new(FighterBrainProfile {
            reaction_ms: 0.0,
            ..FighterBrainProfile::engine_default(5)
        }), 7);
        state.sustained_recovery = Some(SustainedRecovery::Guiding { instance: 7, floor: None });
        let mut snapshot = BrainSnapshot::idle();
        snapshot.actor_on_ground = false;
        let mut view = WorldView {
            blast: Some(Aabb::new(Vec2::ZERO, Vec2::splat(500.0))),
            terrain: [-80.0, 80.0].map(|x| PerceivedSolid {
                aabb: Aabb::new(Vec2::new(x, 20.0), Vec2::splat(40.0)),
                kind: SolidKind::Solid,
                open_for_self: false,
            }).into(),
            ..Default::default()
        };
        view.self_view.gravity_down = Vec2::Y;
        view.self_view.half_extent = Vec2::new(10.0, 9.0);
        view.self_view.on_ground = false;
        let update = |state: &mut FighterState, snapshot: &mut BrainSnapshot,
                      view: &mut WorldView, x: f32, mounted: bool| {
            let center = Vec2::new(x, -55.0);
            let rider = center - Vec2::Y * 14.0;
            snapshot.actor_pos = rider;
            view.self_view.pos = rider;
            state.perception.observe(view.clone());
            let control = if mounted {
                RecoveryControl::Flight(ControlledFlight {
                    flight: FlightFacts {
                        center,
                        vel: Vec2::ZERO,
                        side: Vec2::X,
                        down: Vec2::Y,
                        law: FlightLaw { top_speed: 200.0, braking: 600.0 },
                        arrival_region: None,
                        in_one_way: false,
                    },
                    bounds: Aabb::new(center, Vec2::new(14.0, 10.0)),
                    rider_bounds: Aabb::new(rider, view.self_view.half_extent),
                    command_speed: 200.0,
                    steering_enabled: true,
                })
            } else {
                RecoveryControl::Absent
            };
            recovery_input(state, snapshot, control).expect("the ride still owns recovery")
        };
        let left = view.terrain[0].aabb;
        let right = view.terrain[1].aabb;
        let first = update(&mut state, &mut snapshot, &mut view, -60.0, true);
        assert!(first.velocity_target.vec().x < 0.0);
        assert_eq!(state.sustained_recovery, Some(SustainedRecovery::Guiding {
            instance: 7, floor: Some(left),
        }));

        let mut released = state.clone();
        let landing = update(&mut released, &mut snapshot, &mut view, 10.0, false);
        assert!(landing.locomotion.x < 0.0, "the rider changed landing sides at release");
        assert_eq!(released.sustained_recovery, Some(SustainedRecovery::Released {
            instance: 7, floor: Some(left),
        }));

        let aboard = update(&mut state, &mut snapshot, &mut view, 10.0, true);
        assert!(aboard.velocity_target.vec().x < 0.0, "the carrier left a clear route");

        snapshot.own_move = Some(OwnMoveFact {
            instance: 8,
            spec: std::sync::Arc::new(MoveSpec {
                id: "call_a_ride".into(),
                display_name: None,
                clip: ClipBinding { clip: "call".into(), fallbacks: Vec::new() },
                duration_s: 0.35,
                windows: Vec::new(),
                events: Vec::new(),
                gates: ambition_entity_catalog::MoveGates {
                    recovery_route: Some(AuthoredRecoveryRoute::SustainedAuthority {
                        seconds: 5.0, reach: 650.0,
                    }),
                    ..Default::default()
                },
                start_impulse: None,
                charge_mult: 1.0,
                move_charge: None,
                charge_gesture: Default::default(),
                repeat: None,
                landing_lag_s: None,
                autocancel_after_s: None,
                sprite_spin_hz: None,
                equips: None,
                shot_damage: None,
                flow: None,
                source_motion: None,
            }),
            contact: Default::default(),
        });
        let still_aboard = update(&mut state, &mut snapshot, &mut view, 10.0, true);
        assert!(still_aboard.velocity_target.vec().x < 0.0);
        assert_eq!(state.sustained_recovery, Some(SustainedRecovery::Guiding {
            instance: 7, floor: Some(left),
        }));
        let mut same_tick = released.clone();
        let new_ride = update(&mut same_tick, &mut snapshot, &mut view, 10.0, true);
        assert!(new_ride.velocity_target.vec().x > 0.0);
        assert_eq!(same_tick.sustained_recovery, Some(SustainedRecovery::Guiding {
            instance: 8, floor: Some(right),
        }));

        let waiting = recovery_input(&mut released, &snapshot, RecoveryControl::Reserved)
            .expect("the new ride waits for its carrier");
        assert_eq!(waiting.locomotion, ae::LocalAxes::ZERO);
        assert_eq!(released.sustained_recovery, Some(SustainedRecovery::Acquiring(8)));
        snapshot.own_move.as_mut().unwrap().instance = 9;
        recovery_input(&mut released, &snapshot, RecoveryControl::Reserved);
        assert_eq!(released.sustained_recovery, Some(SustainedRecovery::Acquiring(9)));
        snapshot.own_move = None;
        let new_ride = update(&mut released, &mut snapshot, &mut view, 10.0, true);
        assert!(new_ride.velocity_target.vec().x > 0.0);
        assert_eq!(released.sustained_recovery, Some(SustainedRecovery::Guiding {
            instance: 9, floor: Some(right),
        }));

        view.terrain.remove(0);
        let replanned = update(&mut state, &mut snapshot, &mut view, 10.0, true);
        assert!(replanned.velocity_target.vec().x > 0.0, "the selected platform is gone");
        assert_eq!(state.sustained_recovery, Some(SustainedRecovery::Guiding {
            instance: 7, floor: Some(right),
        }));
    }

    #[test]
    fn a_turn_near_the_stage_corner_requires_a_clear_shortcut() {
        let center = Vec2::new(-130.0, -3.0);
        let flight = ControlledFlight {
            flight: FlightFacts {
                center,
                vel: Vec2::ZERO,
                side: Vec2::X,
                down: Vec2::Y,
                law: FlightLaw { top_speed: 200.0, braking: 600.0 },
                arrival_region: None,
                in_one_way: false,
            },
            bounds: Aabb::new(center, Vec2::new(14.0, 10.0)),
            rider_bounds: Aabb::new(center - Vec2::Y * 14.0, Vec2::new(10.0, 9.0)),
            command_speed: 200.0,
            steering_enabled: true,
        };
        let stage = Aabb::new(Vec2::new(0.0, 20.0), Vec2::new(100.0, 20.0));
        let view = WorldView {
            blast: Some(Aabb::new(Vec2::ZERO, Vec2::splat(500.0))),
            terrain: vec![PerceivedSolid { aabb: stage, kind: SolidKind::Solid, open_for_self: false }],
            ..Default::default()
        };
        let (_, route) = flight.route_to_support(&view, 1.0, None).expect("clear route around the stage");
        assert_eq!(route.len, 3);
        assert!(route.points[1].distance(center) < FLIGHT_PASS);
        assert!(flight.bounds.sweep_hit(route.points[2] - center, stage).is_some());

        let (frame, _) = flight.recovery_input(1.0, Some(&view), None);
        let requested = frame.velocity_target.vec();
        assert!(requested.y < 0.0 && requested.x.abs() < 0.01, "requested {requested}");
    }
}
