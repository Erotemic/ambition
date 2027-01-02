//! A wall stops the ray even when the entry asks only for bodies or items.
use super::*;
use ambition_combat::place::WhereReads;
use ambition_combat_port::{RayHit, RaySpec, RayTarget, RaysPort, Toward};
use ambition_extension_host::ObservationContext;
use ambition_extension_sdk::phases::{ACTOR_THINK, BOSS_CONDUCT, TECHNIQUE_EXECUTION, WIELDED_USE};
use std::sync::Mutex;

#[derive(Resource)]
struct RayPlaces(Mutex<bevy::ecs::system::SystemState<WhereReads<'static, 'static>>>);

pub(super) fn install(app: &mut App) {
    let places = bevy::ecs::system::SystemState::new(app.world_mut());
    app.insert_resource(RayPlaces(Mutex::new(places)));
    ambition_extension_host::query::register::<RaysPort>(app);
    for phase in [ACTOR_THINK, BOSS_CONDUCT, TECHNIQUE_EXECUTION, WIELDED_USE] {
        app.install_extension_context_observation::<RaysPort>(phase, "ambition_abilities", rays_of);
    }
}

fn rays_of(world: &World, context: ObservationContext<'_>) -> Option<Vec<(String, Option<RayHit>)>> {
    let specs = context.settings::<RaysPort>()?;
    let mut state = world.resource::<RayPlaces>().0.lock().unwrap();
    let places = state.get(world).ok()?;
    Some(
        specs
            .iter()
            .map(|spec| (spec.name.clone(), cast(world, context.scope, &places, spec)))
            .collect(),
    )
}

fn direction(world: &World, scope: Entity, toward: &Toward) -> Option<Vec2> {
    use ambition_characters::perception::{ModuleObservation, PerceptionRequirement};
    use ambition_combat::components::ActorTarget;
    let kin = world.get::<BodyKinematics>(scope)?;
    let frame = world.get::<ResolvedMotionFrame>(scope);
    let dir = match toward {
        Toward::World(dir) => Vec2::from(*dir),
        Toward::Ahead([x, y]) => frame?.basis().to_world(Vec2::new(x * kin.facing, *y)),
        Toward::Aim => {
            ambition_held_items::ability_aim_world(&world.get::<ActorControl>(scope)?.0, kin.facing, frame?.down())
        }
        Toward::Target => {
            let seen = world
                .get::<ModuleObservation>(scope)
                .filter(|s| s.demand == PerceptionRequirement::TargetBelief);
            let at = match seen {
                Some(s) => s.decision?.believed?,
                None => {
                    world
                        .get::<BodyKinematics>(world.get::<ActorTarget>(scope)?.entity?)?
                        .pos
                }
            };
            at - kin.pos
        }
    };
    dir.try_normalize()
}

fn cast(world: &World, scope: Entity, places: &WhereReads, spec: &RaySpec) -> Option<RayHit> {
    let origin = places.point(scope, &spec.from, None).ok()?;
    let dir = direction(world, scope, &spec.toward)?;
    let room = world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(scope);
    let wall = ambition_platformer2d_world::collision::with_room_in_world(world, room, |room| {
        ambition_platformer2d_core::cast::raycast_solids_far(&*room.solids()?, origin, dir, spec.reach, false)
    })
    .flatten()
    .filter(|(distance, ..)| *distance < spec.reach);
    let before = wall.map_or(spec.reach, |(distance, ..)| distance);
    let wall = wall
        .filter(|_| spec.hits.contains(&RayTarget::Wall))
        .map(|(distance, at, normal)| RayHit {
            what: RayTarget::Wall,
            distance,
            at: at.into(),
            normal: normal.into(),
            toward: dir.into(),
            id: None,
        });
    let bodies = spec.hits.contains(&RayTarget::Body);
    let items = spec.hits.contains(&RayTarget::Item);
    if !bodies && !items {
        return wall;
    }
    // Which live room an entity is in, by the rule every pairing reads
    // (`LiveRooms::of`): its stamp, its root identity, or the sole live room.
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    let sole = world
        .try_query_filtered::<&LiveRoomInstance, With<RoomInstanceRoot>>()
        .and_then(|mut roots| roots.single(world).ok().copied());
    let room_of = |entity: Entity| {
        world
            .get::<InRoomInstance>(entity)
            .map(|stamp| stamp.0)
            .or_else(|| {
                world
                    .get::<RoomInstanceRoot>(entity)
                    .and(world.get::<LiveRoomInstance>(entity).copied())
            })
            .or(sole)
    };
    let here = room_of(scope);
    let in_room = |entity: Entity| room_of(entity) == here;

    let first = |crossings: &mut dyn Iterator<Item = (Entity, ambition_platformer2d_core::Aabb)>, what| {
        crossings
            .filter(|(entity, _)| *entity != scope && in_room(*entity))
            .filter_map(|(entity, aabb)| {
                let (distance, normal) = ambition_platformer2d_core::cast::ray_aabb(origin, dir, aabb)?;
                (distance < before).then(|| (distance, world.get::<SimId>(entity), entity.to_bits(), normal))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| (a.1, a.2).cmp(&(b.1, b.2))))
            .map(|(distance, id, _, normal)| RayHit {
                what,
                distance,
                normal: normal.into(),
                at: (origin + dir * distance).into(),
                toward: dir.into(),
                id: id.map(|s| s.as_str().to_owned()),
            })
    };
    let body = if bodies {
        world
            .try_query_filtered::<(Entity, &BodyKinematics), (
                With<ambition_characters::actor::BodyHealth>,
                Without<ambition_combat::death_rules::OutOfPlay>,
            )>()
            .and_then(|mut q| first(&mut q.iter(world).map(|(e, k)| (e, k.aabb())), RayTarget::Body))
    } else {
        None
    };
    let item = if items {
        world.try_query_filtered::<(Entity,&BodyKinematics,&ambition_held_items::ItemCustody),With<ambition_held_items::GroundItem>>()
        .and_then(|mut q|first(&mut q.iter(world).filter(|(_,_,c)|c.in_world()).map(|(e,k,_)|(e,k.aabb())),RayTarget::Item))
    } else {
        None
    };
    // A body shields a loose item at the same distance.
    body.into_iter()
        .chain(item)
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .or(wall)
}
