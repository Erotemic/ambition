//! The adapter of `ambition.combat.foes`: who a body may aim at. See the port
//! card in `ambition_combat_port::targets`.
//!
//! This answers the relation a module must not restate (who is a foe) and
//! nothing about aiming: a cone, a nearest or a lock-on is the module's rule.

use ambition_combat_port::{Foe, FoesPort};
use ambition_extension_host::ExtensionAppExt;
use ambition_extension_sdk::phases::{ACTOR_THINK, BOSS_CONDUCT, TECHNIQUE_EXECUTION, WIELDED_USE};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;

pub fn install(app: &mut App) {
    super::body_query::install(app);
    for phase in [TECHNIQUE_EXECUTION, WIELDED_USE, ACTOR_THINK, BOSS_CONDUCT] {
        app.install_extension_observation::<FoesPort>(phase, "ambition_combat", foes_of);
    }
}

/// The live room of `entity`, as `LiveRooms::of` answers it: its stamp, or
/// the sole live room.
fn room_of(world: &World, entity: Entity, sole: Option<LiveRoomInstance>) -> Option<LiveRoomInstance> {
    world.get::<InRoomInstance>(entity).map(|stamp| stamp.0).or(sole)
}

pub fn foes_of(world: &World, scope: Entity) -> Option<Vec<Foe>> {
    Some(
        world
            .get::<ae::BodyKinematics>(scope)
            .map(|kin| foes_from(world, scope, scope, kin.pos))
            .unwrap_or_default(),
    )
}

/// A shot uses its own position and its spawner's combat relations.
pub fn foes_from(world: &World, scope: Entity, observer: Entity, origin: ae::Vec2) -> Vec<Foe> {
    eligible(world, scope, observer, Some(origin))
        .unwrap_or_default()
        .into_iter()
        .map(|foe| Foe {
            id: foe.id.map(|id| id.as_str().to_owned()),
            position: foe.at.into(),
            size: foe.size.into(),
            velocity: world.get::<ae::BodyKinematics>(foe.entity).unwrap().vel.into(),
            driven: world
                .get::<ambition_characters::control::DrivingParticipant>(foe.entity)
                .is_some(),
        })
        .collect()
}

/// One foe of a body, as [`foe_bodies_of`] finds it.
#[derive(Clone, Copy, Debug)]
pub struct FoeBody<'w> {
    pub entity: Entity,
    pub id: Option<&'w SimId>,
    pub at: ae::Vec2,
    pub size: ae::Vec2,
}

/// The eligible bodies in identity order for ray jumps. `None` for a scope that is not a body.
///
/// A grudge counts at both ends: a body that the scope opposes, and a body
/// that opposes the scope. A provoked NPC keeps its faction and says that it
/// fights by its grudge alone.
pub fn foe_bodies_of(world: &World, scope: Entity) -> Option<Vec<FoeBody<'_>>> {
    eligible(world, scope, scope, None)
}

fn eligible(world: &World, scope: Entity, observer: Entity, origin: Option<ae::Vec2>) -> Option<Vec<FoeBody<'_>>> {
    world.get::<ae::BodyKinematics>(scope)?;
    let mut roots = world
        .iter_entities()
        .filter(|entity| entity.contains::<RoomInstanceRoot>())
        .filter_map(|entity| entity.get::<LiveRoomInstance>().copied());
    let sole = match (roots.next(), roots.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    };
    let room = room_of(world, observer, sole);
    let faction = world
        .get::<ambition_characters::actor::ActorFaction>(scope)
        .copied()
        .unwrap_or_default();
    let team = world.get::<crate::targeting::MatchTeam>(scope);
    let driver = world.get::<ambition_characters::control::DrivingParticipant>(scope);
    let grudge_of = |body: Entity| {
        world
            .get::<crate::components::ActorAggression>(body)
            .and_then(|a| a.grudge)
    };
    let grudge = grudge_of(scope);
    let standing = crate::targeting::effective_faction(faction, driver);
    let relations = world.get_resource::<crate::targeting::FactionRelations>();
    let mut foes: Vec<(Option<&SimId>, Entity, ae::Vec2, ae::Vec2)> = world
        .iter_entities()
        .filter(|other| other.id() != scope)
        .filter_map(|other| Some((other, other.get::<ae::BodyKinematics>()?)))
        .filter(|(other, _)| {
            !crate::util::body_is_untouchable(
                other.get::<ambition_characters::actor::BodyHealth>(),
                other.contains::<crate::death_rules::OutOfPlay>(),
                other.get::<ae::DepthPlane>(),
            )
        })
        .filter(|(other, _)| room_of(world, other.id(), sole) == room)
        .filter(|(other, _)| {
            grudge_of(other.id()).is_some_and(|theirs| theirs.names(scope, standing))
                || crate::targeting::combat_relation(
                    relations,
                    crate::targeting::Combatant { faction, driver, team },
                    grudge,
                    other.id(),
                    crate::targeting::Combatant {
                        faction: other
                            .get::<ambition_characters::actor::ActorFaction>()
                            .copied()
                            .unwrap_or_default(),
                        driver: other.get::<ambition_characters::control::DrivingParticipant>(),
                        team: other.get::<crate::targeting::MatchTeam>(),
                    },
                )
                .is_target()
        })
        .map(|(other, kin)| (other.get::<SimId>(), other.id(), kin.pos, kin.half_extent() * 2.0))
        .collect();
    foes.sort_by(|a, b| {
        origin
            .map_or(std::cmp::Ordering::Equal, |point| {
                a.2.distance_squared(point).total_cmp(&b.2.distance_squared(point))
            })
            .then_with(|| match (a.0, b.0) {
                (Some(x), Some(y)) => x.cmp(y).then(a.1.cmp(&b.1)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.1.cmp(&b.1),
            })
    });
    Some(
        foes.into_iter()
            .map(|(id, entity, at, size)| FoeBody { entity, id, at, size })
            .collect(),
    )
}

#[cfg(test)]
mod tests;
