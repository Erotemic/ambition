//! Advance live room platforms and retire their old collision compositions.

use crate::collision::{ComposedSolids, MovingPlatformSet, retire_stale_composed_solids};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{
    LiveRoomInstance, RoomInstanceRoot,
};
use ambition_platformer2d_shared_tangle::schedule::{MovingPlatformsAdvanced, WorldPrepSet};
use bevy_app::App;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::ScheduleLabel;

/// Platform motion and collision-cache retirement form one world step.
/// Bodies create rescue platforms before this set and sample contacts after it.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct MovingPlatformStep;

/// Install the world step without a body, controller, or view dependency.
pub fn install_moving_platform_simulation(app: &mut App, schedule: impl ScheduleLabel + Clone) {
    app.init_resource::<ComposedSolids>();
    use ambition_platformer2d_shared_tangle::schedule::{FeatureWorldOverlayContributions, GameplayGated};
    app.add_systems(schedule.clone(), crate::cabins::cabin_contacts.in_set(GameplayGated).in_set(FeatureWorldOverlayContributions));
    app.add_systems(
        schedule,
        (
            advance_moving_platforms
                .run_if(any_moving_platforms)
                .in_set(MovingPlatformsAdvanced),
            retire_stale_composed_solids,
        )
            .chain()
            .in_set(MovingPlatformStep)
            .in_set(WorldPrepSet::BeforeIntegrate),
    );
}

/// A body whose support of a lift this App does not sense. Another App
/// decides its motion, and this App holds only a proxy of it from an earlier
/// tick (HP4: a foreign rider on a predicting guest,
/// `docs/planning/engine/hosted-prediction-contract.md`). Sensing the proxy
/// against a lift at this App's own tick gave the lift a rider it did not
/// have. The lifts such bodies ride are the room's [`ExternalLiftRiders`].
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ExternalOccupant;

/// On a room root: the lifts, by platform id, that [`ExternalOccupant`]
/// bodies ride. A forecast: it holds from the cut it was sensed at
/// ([`sense_external_lift_riders`]) until the next.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct ExternalLiftRiders(pub Vec<String>);

/// Set the room `root`'s [`ExternalLiftRiders`] from where its
/// [`ExternalOccupant`] bodies stand. Call it at a cut where those bodies
/// and the room's lifts are of one tick, such as a correction that imports
/// another App's word for both. The proxy carries no ground contact, so a
/// body whose feet meet a lift's head is taken to stand on it.
pub fn sense_external_lift_riders(world: &mut World, root: Entity) {
    let Some(room) = world.get::<LiveRoomInstance>(root).copied() else { return };
    let occupants: Vec<(ae::Aabb, ae::Vec2)> = world
        .query_filtered::<(
            &ae::BodyKinematics,
            Option<&ae::SweepSample>,
            Option<&ae::DepthPlane>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        ), With<ExternalOccupant>>()
        .iter(world)
        .filter(|(_, _, depth, at)| depth.is_none_or(|depth| depth.is_playable()) && at.is_some_and(|at| at.0 == room))
        .map(|(kin, sample, ..)| (kin.aabb(), sample.map_or(ae::DEFAULT_GRAVITY_DIR, |sample| sample.down)))
        .collect();
    let ridden: Vec<String> = world
        .get::<MovingPlatformSet>(root)
        .map(|set| {
            set.0
                .iter()
                .filter(|platform| platform.is_lift())
                .filter(|platform| occupants.iter().any(|(aabb, down)| platform.is_supporting_body(*aabb, true, *down)))
                .map(|platform| platform.id.clone())
                .collect()
        })
        .unwrap_or_default();
    if world.get::<ExternalLiftRiders>(root).map(|kept| &kept.0) != Some(&ridden) {
        world.entity_mut(root).insert(ExternalLiftRiders(ridden));
    }
}

fn any_moving_platforms(rooms: Query<&MovingPlatformSet, With<RoomInstanceRoot>>) -> bool {
    rooms.iter().any(|platforms| !platforms.0.is_empty())
}

/// Each live room advances on the simulation clock, at its own pace (ISL-1b:
/// a held room's platforms hold with the bodies on them). A lift responds to
/// a grounded body in its room and collision plane, regardless of its
/// controller, and to the room's [`ExternalLiftRiders`]: a body marked
/// [`ExternalOccupant`] is not sensed.
///
/// Each advance is a proposal (crushing C3): a platform that may not push a
/// body past its clearance keeps the part of its move that does not
/// ([`super::obstruction`]); an unstoppable one, the default, keeps its
/// schedule.
#[allow(clippy::type_complexity)]
fn advance_moving_platforms(
    mut commands: Commands,
    time: Res<ambition_time::WorldTime>,
    mut rooms: Query<
        (
            &LiveRoomInstance, &mut MovingPlatformSet, Option<&ae::RoomGeometry>,
            Option<&ExternalLiftRiders>,
            Option<&mut ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay>,
        ),
        With<RoomInstanceRoot>,
    >,
    riders: Query<
        (
            Entity,
            &ae::BodyKinematics,
            &ae::BodyGroundState,
            Option<&ae::SweepSample>,
            Option<&ae::DepthPlane>,
        ),
        Without<ExternalOccupant>,
    >,
    bodies: Query<(Entity, &ae::BodyKinematics, Option<&ae::SweepSample>, Option<&ae::DepthPlane>), Without<ae::BodyInStorage>>,
    policy: Option<Res<ae::crush::CrushPolicy>>,
    carried: Option<Res<super::obstruction::CarriedObstructions>>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    let live = freeze.live();
    let dt = time.sim_dt();
    let default_policy = ae::crush::CrushPolicy::default();
    let policy = policy.as_deref().unwrap_or(&default_policy);
    for (instance, mut platforms, geometry, external, overlay) in &mut rooms {
        // Empty sets must not receive a change tick: composed walls use it.
        if platforms.0.is_empty() {
            continue;
        }
        let room = Some(*instance);
        // Only a platform that may stall reads the others; a room of
        // unstoppable ones (the default) advances as before, building nothing.
        let any_may_stall = platforms.0.iter().any(|platform| platform.stall_allowance(policy).is_some());
        let others: Vec<(ae::Aabb, bool)> = if !any_may_stall { Vec::new() } else {
            platforms.0.iter().map(|platform| (platform.aabb(), platform.one_way)).collect()
        };
        for (index, platform) in platforms.0.iter_mut().enumerate() {
            if platform.is_lift() {
                let ridden = riders.iter().any(|(body, kin, ground, sample, depth)| {
                    depth.is_none_or(|depth| depth.is_playable())
                        && live.of(body) == room
                        && platform.is_supporting_body(
                            kin.aabb(),
                            ground.on_ground,
                            sample.map_or(ae::DEFAULT_GRAVITY_DIR, |sample| sample.down),
                        )
                }) || external.is_some_and(|external| external.0.contains(&platform.id));
                platform.set_ridden(ridden);
            }
            let step = dt * freeze.scale_in(room);
            let Some(allowance) = platform.stall_allowance(policy) else {
                platform.update(step);
                platform.answer_if_arrived(&mut commands);
                continue;
            };
            let before = platform.clone();
            let delta = platform.update(step);
            if delta == ae::Vec2::ZERO {
                platform.answer_if_arrived(&mut commands);
                continue;
            }
            let own = before.as_collision_block().id;
            let carried_here = carried.as_deref().map_or_else(Vec::new, |carried| carried.of(&own));
            // A one-way support stops a body that is pushed onto it along that
            // body's own down, so each body has its own solids.
            let pushed_onto = |down: ae::Vec2| {
                let along_gravity = delta.normalize_or_zero().dot(down) > 0.5;
                let mut solids = geometry.map_or_else(Vec::new,
                    |geometry| super::obstruction::pushing_solids(&geometry.0, delta, down, &own));
                solids.extend(others.iter().enumerate()
                    .filter(|(other, (_, one_way))| *other != index && (!*one_way || along_gravity))
                    .map(|(_, (aabb, _))| *aabb));
                solids
            };
            let mut accepted = bodies.iter()
                .filter(|(body, _, _, depth)| depth.is_none_or(|depth| depth.is_playable()) && live.of(*body) == room
                    && !carried_here.iter().any(|through| through.body == *body))
                .map(|(_, kin, sample, _)| (super::obstruction::Obstacle { aabb: kin.aabb() },
                    ae::SweepSample::down_or(sample, ae::DEFAULT_GRAVITY_DIR)))
                .filter(|(obstacle, _)| super::obstruction::time_of_contact(before.aabb(), delta, obstacle.aabb).is_some_and(|at| at < 1.0))
                .map(|(obstacle, down)| super::obstruction::accepted_fraction(before.aabb(), delta, allowance, &[obstacle], &pushed_onto(down)))
                .fold(1.0_f32, f32::min);
            accepted = accepted.min(super::obstruction::accepted_through(delta, allowance, &carried_here));
            if accepted < 1.0 {
                *platform = before;
                platform.update(step * accepted);
            }
            platform.answer_if_arrived(&mut commands);
        }
        if let Some(mut overlay) = overlay.filter(|overlay| !overlay.body_barriers.is_empty()) {
            crate::cabins::move_barriers(&platforms, &mut overlay);
        }
    }
}

#[cfg(test)]
mod tests;
