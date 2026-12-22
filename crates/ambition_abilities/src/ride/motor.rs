//! A motor keeps its driver's attack credit when the driver jumps off.
use ambition_characters::actor::{ActorFaction, BodyHealth, CharacterForm};
use ambition_characters::control::DrivingParticipant;
use ambition_combat::damage_box::DamageBoxSpawner;
use ambition_combat::strike::{DamageBox, HitboxExclusions, HitboxKnockback};
use ambition_combat::targeting::{Combatant, FactionRelations, MatchTeam, combat_relation};
use ambition_mount::{MotorRun, MountSlot, Mountable};
use ambition_platformer2d_core::{Aabb, AabbExt, BodyKinematics, BodyWallState, RoomGeometry};
use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomOf, LiveRooms, RoomFreeze};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_vfx::vfx::{BreakMotion, Fracture, FractureSource, VfxMessage, VfxWriter};
use bevy::prelude::*;

type Bodies<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static SimId,
        &'static BodyKinematics,
        &'static ActorFaction,
        Option<&'static DrivingParticipant>,
        Option<&'static MatchTeam>,
    ),
>;

pub(super) fn resolve_impacts(
    mut commands: Commands,
    time: Res<ambition_time::WorldTime>,
    freeze: RoomFreeze,
    live: LiveRooms,
    rooms: LiveRoomOf<RoomGeometry>,
    relations: Option<Res<FactionRelations>>,
    mut motors: Query<(
        Entity,
        &mut MotorRun,
        &Mountable,
        &MountSlot,
        &BodyKinematics,
        &BodyWallState,
        &SpawnOrigin,
        &SimId,
        &CharacterForm,
    )>,
    bodies: Bodies,
    mut health: Query<&mut BodyHealth>,
    mut strikes: DamageBoxSpawner,
    mut vfx: VfxWriter,
    mut sfx: ambition_sfx::BodySfxWriter,
) {
    for (entity, mut run, role, slot, kin, wall, origin, id, form) in &mut motors {
        if run.broken {
            // The mount system must release the rider before the body goes away.
            if slot.rider.is_none() {
                commands.entity(entity).despawn();
            }
            continue;
        }
        let dt = time.sim_dt() * freeze.scale_of(entity);
        if dt <= 0.0 {
            continue;
        }
        let Some(drive) = &role.drive else { continue };
        let room = live.of(entity);
        let bounds = kin.aabb();
        let speed = kin.vel.x * run.heading;
        let before = run.approach;
        run.approach = speed;
        let outside = rooms.of(entity).is_some_and(|world| {
            let margin = world.0.edges.side.unwrap_or(0.0);
            bounds.max.x < -margin
                || bounds.min.x > world.0.size.x + margin
                || bounds.min.y > world.0.size.y + world.0.edges.fall
        });
        let dead = health.get(entity).is_ok_and(|h| !h.alive());
        // Only the velocity into the front of a wall counts. Landing on the
        // wheels or changing the throttle does not break the vehicle.
        let hit_wall =
            wall.on_wall && wall.wall_normal_x * run.heading < 0.0 && before >= drive.impact_speed;
        let half = bounds.half_size();
        let front = Vec2::X * run.heading;
        let bumper = Aabb::new(
            kin.pos + front * half.x,
            Vec2::new(half.x * 0.22, half.y * 0.68),
        );
        let driver = match origin {
            SpawnOrigin::Dynamic { parent, .. } => {
                bodies.iter().find(|(_, key, ..)| *key == parent)
            }
            _ => None,
        };
        let hit_body = !dead
            && !outside
            && speed >= drive.impact_speed
            && driver.is_some_and(|(owner, _, _, faction, driver, team)| {
                bodies.iter().any(
                    |(other, _, target, other_faction, other_driver, other_team)| {
                        other != owner
                            && other != entity
                            && Some(other) != slot.rider
                            && live.of(other) == room
                            && bumper.strict_intersects(target.aabb())
                            && (target.pos - kin.pos).dot(front) > 0.0
                            && (kin.vel - target.vel).dot(front) >= drive.impact_speed
                            && health.get(other).is_ok_and(|h| h.alive())
                            && combat_relation(
                                relations.as_deref(),
                                Combatant {
                                    faction: *faction,
                                    driver,
                                    team,
                                },
                                None,
                                other,
                                Combatant {
                                    faction: *other_faction,
                                    driver: other_driver,
                                    team: other_team,
                                },
                            )
                            .is_target()
                    },
                )
            });
        if !outside && !dead && !hit_wall && !hit_body {
            continue;
        }
        if !dead {
            if let Ok(mut hp) = health.get_mut(entity) {
                let amount = hp.current();
                hp.take_lethal(amount);
            }
        }
        run.broken = true;
        if outside {
            continue;
        }
        if let Some((owner, _, _, faction, ..)) = driver.filter(|_| !dead && (hit_body || hit_wall))
        {
            if let Some(mut strike) = strikes.spawn(
                entity,
                owner,
                ambition_combat::hit_side_from_actor_faction(*faction),
                bumper.center(),
                DamageBox {
                    cause: ambition_combat::HitSource::Contact,
                    move_instance: None,
                    half_extent: bumper.half_size(),
                    shape: None,
                    damage: drive.damage,
                    knockback: HitboxKnockback::LaunchSpeed {
                        base: drive.knockback,
                        growth: Some(2.2),
                    },
                    lifetime_s: dt,
                    name: Some("Vehicle impact"),
                },
            ) {
                strike.insert(HitboxExclusions {
                    bodies: [entity, owner].into_iter().collect(),
                });
            }
        }
        let tick = vfx.tick();
        let seed = ambition_vfx::fracture_pattern::source_seed(id, Some(form.id()));
        let motion = BreakMotion::Strike {
            contact: bumper.center(),
            inward: -front,
        };
        let mut fracture =
            Fracture::synthetic(Some(form.id().to_owned()), bounds, motion, seed, tick);
        fracture.source = FractureSource::Actor {
            facing_left: run.heading < 0.0,
        };
        vfx.write_in(room, VfxMessage::Fracture(fracture));
        sfx.in_space(ambition_vfx::sfx_space(room)).write_for(
            entity,
            ambition_sfx::SfxMessage::Play {
                id: ambition_sfx::SfxId::new(&drive.break_sfx),
                emitter: kin.pos.into(),
            },
        );
    }
}
