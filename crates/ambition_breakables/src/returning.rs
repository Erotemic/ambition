//! A solid that returns to an occupied place: it waits, or it moves what is
//! there to the nearest free place (`ae::crush::SolidReturn`).

use super::*;
use ae::AabbExt;
use ae::crush::{CrushPolicy, SolidReturn};
use ambition_held_items::{GroundItem, HangingItem, ItemCustody, SettledItem};
use ambition_platformer2d_shared_tangle::{
    gravity::GravityCtx,
    lifecycle::{InRoomInstance, LiveRoomInstance, LiveRooms},
    sim_id::SimId,
};
use ambition_platformer2d_world::{
    collision::CollisionWorld,
    platforms::obstruction::{full_solids, place_beside, without_skin},
};
use bevy::ecs::system::SystemParam;

/// The bodies that can be in the place of a returning solid, and the walls
/// and the rule that say where they can go.
#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub struct ReturningPlace<'w, 's> {
    bodies: Query<
        'w,
        's,
        (
            Entity,
            &'static mut ae::BodyKinematics,
            Option<&'static mut ae::SweepSample>,
            Option<&'static SimId>,
            Option<&'static ItemCustody>,
            Has<GroundItem>,
            Has<HangingItem>,
            Option<&'static ambition_characters::actor::BodyHealth>,
            Has<ambition_projectiles::entity::LiveProjectile>,
            Has<ae::PoseOwnedExternally>,
        ),
    >,
    collision: CollisionWorld<'w, 's>,
    policy: Option<Res<'w, CrushPolicy>>,
}

/// A solid whose time to return has come.
pub struct Returning {
    pub entity: Entity,
    pub bounds: ae::Aabb,
    pub room: Option<LiveRoomInstance>,
    /// Its own rule, over the game's.
    pub own: Option<SolidReturn>,
}

impl ReturningPlace<'_, '_> {
    pub fn bodies(&self) -> impl Iterator<Item = (Entity, &ae::BodyKinematics)> {
        self.bodies.iter().map(|(entity, kin, ..)| (entity, kin))
    }

    /// Whether `solid` can return now. What is in its place and may be moved
    /// is moved: all of it, or nothing when one has no place to go.
    ///
    /// `returned` are the solids that came back this tick, which the room's
    /// walls do not have yet.
    pub fn make_way(
        &mut self,
        commands: &mut Commands,
        solid: &Returning,
        rooms: &LiveRooms,
        gravity: &GravityCtx,
        returned: &[(Option<LiveRoomInstance>, ae::Aabb)],
    ) -> bool {
        let rule = self.policy.as_deref().map(|policy| policy.returning).unwrap_or_default();
        let mut moving = Vec::new();
        for (entity, kin, _, id, custody, item, hanging, health, shot, held_pose) in &self.bodies {
            if entity == solid.entity || !kin.aabb().strict_intersects(solid.bounds) || rooms.of(entity) != solid.room {
                continue;
            }
            // A held item is where its holder is; a shot goes on; a dead body
            // stops nothing.
            if shot || health.is_some_and(|health| !health.alive()) || (item && !custody.is_none_or(ItemCustody::in_world)) {
                continue;
            }
            // An item on the floor beside the solid can be a rounding error
            // inside it.
            if item && !without_skin(kin.aabb()).strict_intersects(solid.bounds) {
                continue;
            }
            let may_move = if item { !hanging } else { health.is_some() && !held_pose };
            let rule = solid.own.unwrap_or(if item { rule.items } else { rule.bodies });
            if !may_move || rule == SolidReturn::Wait {
                return false;
            }
            moving.push((id.cloned(), entity, item, kin.aabb(), gravity.dir_at(solid.room, kin.pos)));
        }
        if moving.is_empty() {
            return true;
        }
        let in_room = solid.room.map(InRoomInstance);
        let Some(world) = self.collision.room(in_room.as_ref()).and_then(|room| room.solids()) else {
            return false;
        };
        let mut walls = full_solids(&world, None);
        walls.extend(returned.iter().filter(|(room, _)| *room == solid.room).map(|(_, wall)| *wall));
        let bounds = ae::aabb_from_min_size(ae::Vec2::ZERO, world.size);
        moving.sort_by(|a, b| a.0.cmp(&b.0));
        let Some(offsets) = moving.iter()
            .map(|(_, _, _, body, down)| place_beside(*body, solid.bounds, *down, &walls, bounds))
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        for ((_, entity, item, _, down), offset) in moving.into_iter().zip(offsets) {
            let Ok((_, mut kin, sweep, ..)) = self.bodies.get_mut(entity) else { continue };
            if item {
                kin.pos += offset;
                // At rest in the new place, so the move is no flight that
                // strikes a body; awake, so it falls if nothing is under it.
                kin.vel = ae::Vec2::ZERO;
                if let Some(mut sweep) = sweep {
                    *sweep = ae::SweepSample::at_rest(*kin, down);
                }
                commands.entity(entity).remove::<SettledItem>();
            } else {
                ae::movement::carry_body(&mut kin, sweep.map(Mut::into_inner), offset);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
