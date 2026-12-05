use ae::navigation::{follow_flight, FlightFacts, FlightProgress, LegInput, FLIGHT_ARRIVE};
use ambition_characters::actor::control::ActorControlFrame;
use ambition_characters::brain::{
    fighter::data::{FighterState, SustainedRecovery},
    BrainSnapshot,
};
use ambition_characters::perception::{SolidKind, WorldView};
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
    if let (Some(Guiding(_)), RecoveryControl::Flight(flight)) = (state.sustained_recovery, control) {
        return Some(flight.recovery_input(
            snapshot.actor_facing,
            state.perception.perceive().as_deref(),
        ));
    }
    let instance = match state.sustained_recovery {
        Some(Guiding(instance) | Released(instance)) => {
            let landing = landing_input(state, snapshot);
            if landing.is_some() || accepted == Some(instance) {
                state.sustained_recovery = Some(Released(instance));
                return landing;
            }
            accepted
        }
        Some(Acquiring(instance)) if !matches!(control, RecoveryControl::Absent) => Some(instance),
        _ => accepted,
    };
    state.sustained_recovery = instance.map(Acquiring);
    let instance = instance?;
    if let RecoveryControl::Flight(flight) = control {
        state.sustained_recovery = Some(Guiding(instance));
        return Some(flight.recovery_input(
            snapshot.actor_facing,
            state.perception.perceive().as_deref(),
        ));
    }
    let mut input = ActorControlFrame::neutral();
    input.facing = snapshot.actor_facing;
    Some(input)
}

fn landing_input(state: &FighterState, snapshot: &BrainSnapshot) -> Option<ActorControlFrame> {
    if !snapshot.alive || snapshot.actor_on_ground || snapshot.captured || snapshot.holding_captive {
        return None;
    }
    let mut input = ActorControlFrame::neutral();
    input.facing = snapshot.actor_facing;
    if snapshot.execution_withheld {
        return Some(input);
    }
    let view = state.perception.perceive()?;
    if super::reeling::still_reeling(view) {
        return None;
    }
    // If the rider falls past the floor, use the shared recovery planner again.
    let ledge = view.recovery_ledge().filter(|ledge| !ledge.below_top)?;
    let toward = ledge.toward.signum_or(0.0);
    input.locomotion = ae::LocalAxes::new(toward, 0.0);
    input.facing = toward.signum_or(snapshot.actor_facing);
    Some(input)
}

impl ControlledFlight {
    fn recovery_input(self, facing: f32, view: Option<&WorldView>) -> ActorControlFrame {
        let mut input = ActorControlFrame::neutral();
        input.facing = facing;
        if let Some(view) = view.filter(|_| self.steering_enabled) {
            if let Some(route) = self.route_to_support(view, facing) {
                let axes = self.follow_route(&route.points[..route.len], view);
                input.velocity_target = ae::WorldVec2(
                    (self.flight.side * axes.axis + self.flight.down * axes.axis_down)
                        * self.command_speed,
                );
            }
        }
        // The lease releases the rider. A jump or burst can release it early.
        input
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

    fn route_to_support(self, view: &WorldView, facing: f32) -> Option<Route> {
        let FlightFacts {
            center, side, down, ..
        } = self.flight;
        let rider = self.rider_bounds;
        let clearance = 2.0 * FLIGHT_ARRIVE;
        let offset = rider.center() - center;

        view.terrain
            .iter()
            .filter(|solid| !solid.open_for_self && solid.kind != SolidKind::Hazard)
            .filter_map(|solid| {
                let floor = solid.aabb;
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
    use ambition_characters::perception::PerceivedSolid;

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
        let route = flight.route_to_support(&view, 1.0).expect("clear route around the stage");
        assert_eq!(route.len, 3);
        assert!(route.points[1].distance(center) < FLIGHT_PASS);
        assert!(flight.bounds.sweep_hit(route.points[2] - center, stage).is_some());

        let requested = flight.recovery_input(1.0, Some(&view)).velocity_target.vec();
        assert!(requested.y < 0.0 && requested.x.abs() < 0.01, "requested {requested}");
    }
}
