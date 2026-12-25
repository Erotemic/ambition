//! Conducted bosses (fast-iteration I7): the adapters of
//! `ambition.boss.conduct`, `ambition.boss.conducted_pose`,
//! `ambition.presentation.drawn_row` and `ambition.feedback.burst`. See the
//! port cards in `ambition_boss_special_port::conduct` and
//! `ambition_combat_port::riding`.
//!
//! A conducted boss's pattern decides which move and when; its module decides
//! the rest: where the body goes, what it swings, what it is drawn as. The
//! flying spaghetti monster is the first (`ambition_content_modules::fsm`).

use ambition_boss_special_port::{
    BodyBox, BodySwing, BossConduct, BossConductPort, ConductedPosePort, DrawnPart, DrawnRow, DrawnRowPort, LiveMove, Predecessor,
    RoomHall,
};
use ambition_characters::actor::BodyHealth;
use ambition_characters::brain::{BossAttackProfile, BossAttackState};
use ambition_characters::control::DrivingParticipant;
use ambition_combat::components::ActorTarget;
use ambition_combat_port::BurstPort;
use ambition_extension_host::{AdmittedExtensions, ExtensionInvocations, ExtensionOutbox};
use ambition_extension_sdk::phases::BOSS_CONDUCT;
use ambition_extension_sdk::Port;
use ambition_platformer2d_core as ae;
use bevy::prelude::*;

use crate::{BossConfig, BossEncounter, BossEncounterPhase};

/// The adapter of `ambition.boss.wear`.
mod wear;
pub use wear::{drain_wears, gear_row, wear_gear};

/// The side a conducted boss faces while its module holds its pose: written
/// by `ambition.boss.conducted_pose`, read by the next tick's trigger and by
/// [`face_conducted_bosses`]. A body fact, not module state: the boss's birth
/// sets it from the side the body was built facing.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ConductedFacing(pub f32);

impl ConductedFacing {
    /// The side a body built facing `facing` starts on.
    pub fn of_facing(facing: f32) -> Self {
        Self(if facing < 0.0 { -1.0 } else { 1.0 })
    }
}

fn live(profile: &Option<BossAttackProfile>, remaining: f32) -> Option<LiveMove> {
    match profile {
        Some(BossAttackProfile::Special(key)) => Some(LiveMove {
            key: key.clone(),
            remaining,
        }),
        _ => None,
    }
}

/// One invocation for each boss whose id is bound, each tick with a gameplay
/// step, in boss query order.
#[allow(clippy::type_complexity)]
pub fn queue_boss_conducts(
    admitted: Res<AdmittedExtensions>,
    time: Res<ambition_time::WorldTime>,
    mut invocations: ResMut<ExtensionInvocations>,
    bosses: Query<(
        Entity,
        &BossConfig,
        &BossAttackState,
        &ae::BodyKinematics,
        &BodyHealth,
        &BossEncounter,
        Option<&ActorTarget>,
        Option<&ConductedFacing>,
        Has<DrivingParticipant>,
        Option<&ambition_combat::components::ActorAggression>,
    )>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<ae::RoomGeometry>,
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    captives: Query<&ambition_combat::capture::CapturedBy>,
    mobs: Query<
        (Entity, &ambition_combat::components::EncounterMob, &BodyHealth),
        Without<BossConfig>,
    >,
    live_rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    // The authored placements of each live room: a predecessor whose body is
    // gone (its placement cleared, so not built again) is seen where it was
    // authored. Optional: it reads the session's rooms, and a composition
    // with no session (a bare boss under test) still conducts.
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    // The tracked body, read now: `ActorTarget` holds where the boss last saw it.
    bodies: Query<(&ae::BodyKinematics, Option<&ambition_combat::moveset::MovePlayback>)>,
    // Where the frame it drew last tick put its sheet's named points.
    drawn: Query<&DrawnPoints>,
) {
    if time.sim_dt() <= 0.0 {
        return;
    }
    let bound: Vec<&str> = admitted
        .0
        .entries
        .iter()
        .filter(|e| e.descriptor.trigger.port == BossConductPort::KEY)
        .map(|e| e.descriptor.trigger.selector.as_ref())
        .collect();
    if bound.is_empty() {
        return;
    }
    let mut composed = ambition_platformer2d_world::collision::ComposedRooms::default();
    for (boss, config, attack, kin, health, encounter, target, side, driven, aggression) in &bosses {
        // A yielded boss is out of its fight: nothing conducts it.
        if !bound.contains(&config.behavior.id.as_str()) || crate::has_yielded(aggression) {
            continue;
        }
        // The boss it wakes after, by placement id, in its own live room: its
        // body, or where it was authored when its body is not built.
        let geometry = rooms.of(boss);
        let key = live_rooms.of(boss).map(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance);
        let walls = composed.solids(&collision, key.as_ref()).or_else(|| geometry.map(|room| &room.0));
        let hall_at = |at| {
            walls.and_then(|world| crate::hall::measure_hall(world, at)).map(|h| RoomHall {
                floor: h.floor, left: h.left, right: h.right,
            })
        };
        let authored = |after: &str| {
            let spawn = specs.as_ref()?.spec_of(boss)?.boss_spawns.iter().find(|spawn| spawn.id == after)?;
            use ae::AabbExt as _;
            let (at, size) = (spawn.aabb.center(), spawn.aabb.half_size() * 2.0);
            Some(Predecessor { position: [at.x, at.y], size: [size.x, size.y], side: 1.0, alive: false, hall: hall_at(at) })
        };
        let predecessor = config.wakes_after.as_deref().and_then(|after| {
            bosses.iter().find_map(|(other, other_config, _, other_kin, other_health, _, _, other_side, ..)| {
                (other_config.id == after && live_rooms.of(other) == live_rooms.of(boss)).then(|| Predecessor {
                    position: [other_kin.pos.x, other_kin.pos.y],
                    size: [other_kin.size().x, other_kin.size().y],
                    side: other_side.copied().unwrap_or(ConductedFacing::of_facing(other_kin.facing)).0,
                    alive: other_health.alive(),
                    hall: hall_at(other_kin.pos),
                })
            }).or_else(|| authored(after))
        });
        let room = geometry.map(|geometry| [geometry.0.size.x, geometry.0.size.y]);
        invocations.trigger::<BossConductPort>(
            &BOSS_CONDUCT,
            config.behavior.id.clone(),
            boss,
            None,
            false,
            BossConduct {
                position: [kin.pos.x, kin.pos.y],
                velocity: [kin.vel.x, kin.vel.y],
                facing: kin.facing,
                side: side.copied().unwrap_or(ConductedFacing::of_facing(kin.facing)).0,
                alive: health.alive(),
                telegraph: live(&attack.telegraph_profile, attack.telegraph_remaining),
                active: live(&attack.active_profile, attack.active_remaining),
                target: target.and_then(|t| t.entity.map(|_| [t.pos.x, t.pos.y])),
                hall: hall_at(kin.pos),
                driven,
                enraged: encounter.encounter_phase() == BossEncounterPhase::Enrage,
                holding: captives.iter().any(|held| held.captor == boss),
                minions: mobs
                    .iter()
                    .filter(|(mob, of, health)| {
                        of.encounter_id == config.behavior.id
                            && health.alive()
                            && live_rooms.of(*mob) == live_rooms.of(boss)
                    })
                    .count() as u32,
                between_phases: encounter.between_phases(),
                room,
                health: health.current(),
                invulnerable: encounter.encounter.as_ref().is_some_and(|state| state.boss_invulnerable()),
                target_body: target.and_then(|t| t.entity).and_then(|tracked| bodies.get(tracked).ok()).map(|(body, playback)| {
                    BodyBox { position: [body.pos.x, body.pos.y], size: [body.size().x, body.size().y], swing: playback.map(swing_of) }
                }),
                size: [kin.size().x, kin.size().y],
                awake: encounter.encounter_phase() != BossEncounterPhase::Dormant,
                predecessor,
                reach: geometry.map(|geometry| {
                    crate::hall::measure_reach(&geometry.0, kin.pos, kin.size() * 0.5, ambition_boss_special_port::REACH_CAP)
                }),
                points: drawn.get(boss).map(|points| points.0.clone()).unwrap_or_default(),
                route: specs
                    .as_ref()
                    .and_then(|specs| specs.spec_of(boss))
                    .and_then(|room| room.kinematic_paths.iter().find(|path| path.matches_id(&config.behavior.id)))
                    .map(|path| path.path.points.iter().map(|p| [p.x, p.y]).collect())
                    .unwrap_or_default(),
            },
        );
    }
}

/// Did `boss` call the body that has this `origin`? Two live rooms of one
/// definition have a boss with the same id, so the room is part of the answer.
pub(crate) fn called_by(
    (boss, boss_room): (&ambition_platformer2d_shared_tangle::sim_id::SimId, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>),
    (origin, room): (&ambition_platformer2d_shared_tangle::construction::SpawnOrigin, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>),
) -> bool {
    matches!(origin, ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Dynamic { parent, .. } if parent == boss)
        && room == boss_room
}

/// Read the actual summoned bodies of this boss, in its live room.
/// Use spawn provenance, not the shared boss behavior ID, for ownership.
pub fn roster_of(world: &World, scope: Entity) -> Option<ambition_boss_special_port::BossRoster> {
    use ambition_boss_special_port::{BossRoster, BossSummonView};
    use ambition_combat::components::{EncounterMob, FeatureId};
    use ambition_platformer2d_shared_tangle::{construction::SpawnOrigin, lifecycle::InRoomInstance, sim_id::SimId};
    let config = world.get::<BossConfig>(scope)?;
    let encounter = world.get::<BossEncounter>(scope)?;
    let owner = world.get::<SimId>(scope)?;
    let room = world.get::<InRoomInstance>(scope);
    let mut summons: Vec<BossSummonView> = world.iter_entities().filter_map(|body| {
        if !called_by((owner, room), (body.get::<SpawnOrigin>()?, body.get::<InRoomInstance>()))
            || body.get::<EncounterMob>()?.encounter_id != config.behavior.id
        { return None; }
        let id = &body.get::<FeatureId>()?.0;
        let (label, serial) = summon_identity(id, &config.id)?;
        let kin = body.get::<ae::BodyKinematics>()?;
        let health = body.get::<BodyHealth>()?;
        Some(BossSummonView {
            label, serial, position: kin.pos.to_array(), health: health.current(), alive: health.alive(),
        })
    }).collect();
    summons.sort_by(|a, b| (&a.label, &a.serial).cmp(&(&b.label, &b.serial)));
    Some(BossRoster { phase: encounter.encounter_phase().label().into(), summons })
}

fn summon_identity(id: &str, boss_id: &str) -> Option<(String, Vec<u32>)> {
    let (label, tail) = id.split_once(':')?;
    if label.is_empty() { return None; }
    let tail = tail.strip_prefix(boss_id)?;
    let serial = if tail.is_empty() { Vec::new() } else {
        tail.strip_prefix(':')?.split(':').map(str::parse::<u32>).collect::<Result<Vec<_>, _>>().ok()?
    };
    Some((label.into(), serial))
}

#[cfg(test)]
mod summon_identity_tests {
    use super::summon_identity;
    #[test]
    fn a_summon_identity_is_scoped_to_the_complete_boss_id() {
        assert_eq!(summon_identity("basis:hall:reaper:12:2", "hall:reaper"), Some(("basis".into(), vec![12, 2])));
        assert_eq!(summon_identity("basis:hall:reaper_other:12:2", "hall:reaper"), None);
        assert_eq!(summon_identity("basis:hall:reaper:bad", "hall:reaper"), None);
        assert_eq!(summon_identity("basis:hall:reaper", "hall:reaper"), Some(("basis".into(), vec![])));
    }
}

/// The move a body plays, as the boss that tracks it sees it.
fn swing_of(playback: &ambition_combat::moveset::MovePlayback) -> BodySwing {
    use ambition_entity_catalog::WindowTag;
    let t = playback.t;
    let mut hurts = playback.spec.windows.iter().filter(|w| matches!(w.tag, WindowTag::Active) && !w.volumes.is_empty());
    let live = hurts.clone().any(|w| (w.start_s..w.end_s).contains(&t));
    // The next part that hurts, when it is not live now.
    let next = hurts.find(|w| w.start_s > t).map(|w| w.start_s - t);
    BodySwing {
        since: t,
        hurts_in: if live { 0.0 } else { next.unwrap_or(0.0) },
        live,
        ends_in: (playback.spec.duration_s - t).max(0.0),
    }
}

/// The solid surface that stopped the limb on its last imposed pose.
#[derive(Component, Clone, Copy)]
pub(crate) struct LimbSurfaceContact(pub ae::Vec2);

pub fn mount_of(world: &World, scope: Entity) -> Option<ambition_boss_special_port::MountView> {
    use ambition_boss_special_port::{MountLimb, MountView};
    let mount = match conducted_host(world, scope) {
        Some((host, _)) => host,
        None => { world.get::<ambition_characters::actor::LimbRig>(scope)?; scope }
    };
    let conducts = mount != scope;
    let kin = world.get::<ae::BodyKinematics>(mount)?;
    let unmirrored = world.get::<ae::Unmirrored>(mount).is_some();
    // Its seat (the place on it a body of the boss's size stands, as the
    // character authors it), whether the boss rides it or stands there.
    let saddle = world.get::<ambition_mount::Mountable>(mount).and_then(|mountable| {
        conducts.then_some(())?;
        let mut rider = *world.get::<ae::BodyKinematics>(scope)?;
        if let Some(size) = world.get::<ambition_mount::MountedSize>(scope) {
            rider.canonical_size = size.0;
        }
        ambition_mount::rider_position_in_saddle(mountable, kin, unmirrored, &rider)
            .ok()
            .map(|point| point.to_array())
    });
    let back_ledge = world.get::<ambition_mount::BackLedge>(mount);
    let back = back_ledge.map(|back| {
        let b = back.aabb(kin, unmirrored);
        [b.min.x, b.min.y, b.max.x, b.max.y]
    });
    // Each ledge of one-way ground where it is now (a drawn ledge where the
    // drawing put it): its top.
    let ledges = back_ledge
        .map(|back| {
            back.ground(kin, unmirrored)
                .map(|b| [b.min.x, b.min.y, b.max.x, b.min.y])
                .chain(back.drawn_lines(kin, unmirrored).map(|([a, b], ..)| [a.x, a.y, b.x, b.y]))
                .collect()
        })
        .unwrap_or_default();
    // The floor and walls under the mount, in its own live room.
    let room = world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(mount);
    let hall = ambition_platformer2d_world::collision::with_room_in_world(world, room, |room| {
        crate::hall::measure_hall(room.base(), kin.pos)
    })
    .flatten()
    .map(|h| RoomHall { floor: h.floor, left: h.left, right: h.right });
    let limbs = world
        .get::<ambition_characters::actor::LimbRig>(mount)
        .map(|rig| {
            rig.limbs
                .iter()
                .filter_map(|(slot, &limb)| {
                    let limb_kin = world.get::<ae::BodyKinematics>(limb)?;
                    let home = world.get::<ambition_characters::actor::Limb>(limb).map_or(ae::Vec2::ZERO, |l| l.home_offset);
                    let lost = world.get::<BodyHealth>(limb).map_or(0, |h| h.max() - h.current());
                    Some(MountLimb {
                        slot: slot.as_str().to_owned(),
                        position: [limb_kin.pos.x, limb_kin.pos.y],
                        size: [limb_kin.size().x, limb_kin.size().y],
                        home_offset: [home.x, home.y],
                        lost_health: lost,
                        held: world
                            .get::<ae::PoseOwnedExternally>(limb)
                            .is_some_and(|holds| holds.holds(ae::PoseHold::Conductor)),
                        contact: world.get::<LimbSurfaceContact>(limb).map(|contact| contact.0.to_array()),
                        struck: world
                            .get::<LimbStrikeBox>(limb)
                            .and_then(|carried| world.get::<ambition_combat::strike::HitboxHits>(carried.hitbox))
                            .map_or(0, |hits| hits.hit.len() as u32),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(MountView {
        position: [kin.pos.x, kin.pos.y],
        velocity: [kin.vel.x, kin.vel.y],
        size: [kin.size().x, kin.size().y],
        facing: kin.facing,
        unmirrored,
        saddle,
        back,
        ledges,
        hall,
        limbs,
        slope: back_ledge.and_then(|back| back.slope_line(kin, unmirrored))
            .unwrap_or_default().into_iter().map(|point| point.to_array()).collect(),
    })
}

/// The body a boss conducts besides its own: the one it fights beside (its
/// room's `fights_beside`, `RoomSpec::boss_partners`: a member of its fight,
/// which nothing carries or steers), else the mount it rides. GNU-ton
/// conducts the giant he fights beside; a rider-boss conducts its mount.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ConductedHosts<'w, 's> {
    riders: Query<'w, 's, &'static ambition_mount::RidingOn>,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs<'w, 's>>,
    bosses: Query<'w, 's, (Entity, &'static BossConfig, Option<&'static ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
    bodies: Query<'w, 's, (
        Entity,
        &'static ambition_platformer2d_shared_tangle::sim_id::SimId,
        Option<&'static ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>,
}

impl ConductedHosts<'_, '_> {
    /// The body `boss` conducts, if any.
    pub fn of(&self, boss: Entity) -> Option<Entity> {
        self.partner_of(boss).or_else(|| self.riders.get(boss).ok().map(|riding| riding.mount))
    }

    /// The body `boss` fights beside, in its live room.
    pub fn partner_of(&self, boss: Entity) -> Option<Entity> {
        let (_, config, room) = self.bosses.get(boss).ok()?;
        let partner = self.specs.as_ref()?.spec_of(boss)?.boss_partner_of(&config.id)?;
        let wanted = ambition_platformer2d_shared_tangle::sim_id::SimId::placement(partner);
        self.bodies.iter().find(|(_, id, at)| **id == wanted && *at == room).map(|(body, ..)| body)
    }

    /// Whether some boss conducts `body` now.
    pub fn is_conducted(&self, body: Entity) -> bool {
        self.riders.iter().any(|riding| riding.mount == body)
            || self.bosses.iter().any(|(boss, ..)| self.partner_of(boss) == Some(body))
    }
}

/// [`ConductedHosts::of`] at an exclusive-world boundary, and whether the
/// boss rides it (`false`: it fights beside it).
pub fn conducted_host(world: &World, boss: Entity) -> Option<(Entity, bool)> {
    let partner = (|| {
        let config = world.get::<BossConfig>(boss)?;
        let partner = ambition_platformer2d_world::rooms::live_room_spec_of(world, boss)?.boss_partner_of(&config.id)?;
        let wanted = ambition_platformer2d_shared_tangle::sim_id::SimId::placement(partner);
        let room = world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(boss).copied();
        let mut bodies = world.try_query::<(
            Entity,
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        )>()?;
        bodies.iter(world).find(|(_, id, at)| **id == wanted && at.copied() == room).map(|(body, ..)| body)
    })();
    partner
        .map(|partner| (partner, false))
        .or_else(|| world.get::<ambition_mount::RidingOn>(boss).map(|riding| (riding.mount, true)))
}

/// Find the named limb on the conducted rig or the boss's own rig.
fn conducted_limb(
    rider: Entity,
    slot: &str,
    hosts: &ConductedHosts,
    rigs: &Query<&ambition_characters::actor::LimbRig>,
) -> Option<Entity> {
    let host = hosts.of(rider).unwrap_or(rider);
    let rig = rigs.get(host).ok()?;
    rig.limbs.iter().find(|(name, _)| name.as_str() == slot).map(|(_, &limb)| limb)
}

/// The `ambition.boss.limb_pose` requests of this tick, for `pose_limbs`.
pub fn drain_limb_poses(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::LimbPose>> {
    outbox.drain::<ambition_boss_special_port::LimbPosePort>(&BOSS_CONDUCT)
}

/// Lower `ambition.boss.limb_pose`: hold a limb of the ridden mount at a
/// pose, or let it go. The adapter is `drain_limb_poses.pipe(pose_limbs)`,
/// so a test can give requests without a module.
#[allow(clippy::type_complexity)]
pub(crate) fn pose_limbs(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::LimbPose>>>,
    poses: ambition_platformer2d_shared_tangle::body::pose::BodyPoseAdmission,
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    hosts: ConductedHosts,
    rigs: Query<&ambition_characters::actor::LimbRig>,
    mut limbs: Query<(
        &mut ae::BodyKinematics,
        &mut ae::CenteredAabb,
        &mut ae::BodyGroundState,
        Option<&mut ae::SweepSample>,
        Option<&ae::PoseOwnedExternally>,
        Has<LimbSurfaceContact>,
    )>,
    mut commands: Commands,
) {
    let mut composed = ambition_platformer2d_world::collision::ComposedRooms::default();
    for submitted in requests {
        let pose = submitted.value;
        let Some(limb) = conducted_limb(submitted.scope, &pose.slot, &hosts, &rigs) else {
            warn!(
                "extension entry {} asked to pose limb {:?} of the rig for {:?}, which it does not have; refused",
                submitted.entry, pose.slot, submitted.scope
            );
            continue;
        };
        let Ok((mut kin, mut aabb, mut ground, mut sweep, holds, had_contact)) = limbs.get_mut(limb) else {
            continue;
        };
        let held = holds.is_some_and(|holds| holds.holds(ae::PoseHold::Conductor));
        if had_contact {
            commands.entity(limb).try_remove::<LimbSurfaceContact>();
        }
        match pose.hold {
            Some(hold) => {
                let desired = ae::BodyKinematics { pos: ae::Vec2::from(hold.position),
                    vel: ae::Vec2::from(hold.velocity), facing: hold.facing, ..*kin };
                if hold.stowed {
                    // The host took the limb with it. There is no travel between those positions.
                    let Ok(pose) = poses.prepare(limb, &kin, None, desired) else { continue; };
                    pose.commit(&mut kin, sweep.as_deref_mut());
                } else {
                    let stamp = rooms.of(limb).map(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance);
                    let Some(world) = composed.physical_for(&collision, stamp.as_ref(), limb) else { continue; };
                    let Ok(contact) = poses.constrain_translation(&world, limb, &mut kin, sweep.as_deref_mut(), desired) else { continue; };
                    if let Some(contact) = contact {
                        commands.entity(limb).try_insert(LimbSurfaceContact(contact));
                    }
                }
                if !held {
                    ae::claim_pose_hold(&mut commands, limb, ae::PoseHold::Conductor);
                }

                // The accepted pose has no retained ground contact.
                ground.invalidate();
            }
            None => {
                // It falls straight down from where it is.
                let (pos, fall) = (kin.pos, kin.vel.y);
                let desired = ae::BodyKinematics { pos, vel: ae::Vec2::new(0.0, fall), ..*kin };
                if poses.constrain(limb, &mut kin, sweep.as_deref_mut(), desired).is_err() { continue; }
                if held {
                    ae::release_pose_hold(&mut commands, limb, ae::PoseHold::Conductor);
                }

            }
        }
        // The centre only: body integration publishes the size of the
        // footprint, turned to the limb's down.
        aabb.center = kin.pos;
    }
}

/// The `ambition.boss.limb_bond` requests of this tick, for [`bond_limbs`].
pub fn drain_limb_bonds(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::LimbBond>> {
    outbox.drain::<ambition_boss_special_port::LimbBondPort>(&BOSS_CONDUCT)
}

/// Lower `ambition.boss.limb_bond`: each limb asked for this tick has its
/// bond start (`LimbBondStart`), and each other limb has none, so its bond
/// is from its host's body. This adapter is the one writer of the start.
pub fn bond_limbs(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::LimbBond>>>,
    hosts: ConductedHosts,
    rigs: Query<&ambition_characters::actor::LimbRig>,
    starts: Query<(Entity, &ambition_characters::actor::LimbBondStart)>,
    time: Option<Res<ambition_time::WorldTime>>,
    mut commands: Commands,
) {
    // The conductor asks for nothing through a hitstop, so nothing is let go.
    if time.is_some_and(|time| time.sim_dt() <= 0.0) {
        return;
    }
    use ambition_characters::actor::LimbBondStart;
    let mut asked: Vec<Entity> = Vec::new();
    for submitted in requests {
        let bond = submitted.value;
        let Some(limb) = conducted_limb(submitted.scope, &bond.slot, &hosts, &rigs) else {
            warn!(
                "extension entry {} asked for the bond of limb {:?} of the rig for {:?}, which it does not have; refused",
                submitted.entry, bond.slot, submitted.scope
            );
            continue;
        };
        asked.push(limb);
        let start = bond.start.map(ae::Vec2::from);
        if starts.get(limb).ok().map(|(_, now)| now.0) != Some(start) {
            commands.entity(limb).try_insert(LimbBondStart(start));
        }
    }
    for (limb, _) in &starts {
        if !asked.contains(&limb) {
            commands.entity(limb).try_remove::<LimbBondStart>();
        }
    }
}

/// The `ambition.boss.limb_opening` requests of this tick, for [`open_limbs`].
pub fn drain_limb_openings(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::LimbOpening>> {
    outbox.drain::<ambition_boss_special_port::LimbOpeningPort>(&BOSS_CONDUCT)
}

/// Lower `ambition.boss.limb_opening`: a closed limb of the ridden mount
/// refuses damage (its scripted invulnerability).
pub fn open_limbs(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::LimbOpening>>>,
    hosts: ConductedHosts,
    rigs: Query<&ambition_characters::actor::LimbRig>,
    mut limbs: Query<&mut BodyHealth, Without<BossConfig>>,
) {
    for submitted in requests {
        let opening = submitted.value;
        let Some(Ok(mut health)) = conducted_limb(submitted.scope, &opening.slot, &hosts, &rigs).map(|limb| limbs.get_mut(limb))
        else {
            warn!(
                "extension entry {} asked to open limb {:?} of the rig for {:?}, which it does not have; refused",
                submitted.entry, opening.slot, submitted.scope
            );
            continue;
        };
        health.health.invulnerable.set(ambition_characters::actor::Invulnerability::SCRIPTED, !opening.open);
    }
}

/// The damage box a limb carries for its conductor (`ambition.boss.limb_strike`):
/// the generation asked for, and the box. Rollback state: a rewind restores
/// which box the limb holds, or the replay spawns a second.
#[derive(Component, Clone, Copy, Debug)]
pub struct LimbStrikeBox {
    pub generation: u32,
    pub hitbox: Entity,
}

impl bevy::ecs::entity::MapEntities for LimbStrikeBox {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        self.hitbox = mapper.get_mapped(self.hitbox);
    }
}

impl ae::snapshot::SnapshotCursor for LimbStrikeBox {
    fn encode_cursor(&self, out: &mut Vec<u8>) {
        ae::snapshot::put_u32(out, self.generation);
    }
}

/// How long a limb's box lives if it is never let go: it is let go the first
/// tick it is not asked for, so this only bounds a box whose conductor stopped.
const LIMB_STRIKE_LIFETIME_S: f32 = 10.0;

/// The `ambition.boss.limb_strike` requests of this tick, for [`strike_with_limbs`].
pub fn drain_limb_strikes(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::LimbStrike>> {
    outbox.drain::<ambition_boss_special_port::LimbStrikePort>(&BOSS_CONDUCT)
}

/// Lower `ambition.boss.limb_strike`: each limb asked for carries its box,
/// which follows it (`HitboxAnchor::FollowOwner`), so the portal pair the
/// limb is in cuts it; each limb not asked for lets its box go.
pub fn strike_with_limbs(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::LimbStrike>>>,
    hosts: ConductedHosts,
    rigs: Query<&ambition_characters::actor::LimbRig>,
    held: Query<(Entity, &LimbStrikeBox)>,
    time: Option<Res<ambition_time::WorldTime>>,
    mut commands: Commands,
) {
    // The conductor asks for nothing through a hitstop. The box keeps its hit
    // memory: the next running tick renews it or lets it go
    // (`lower_held_damage_boxes` keeps a held box the same way).
    if time.is_some_and(|time| time.sim_dt() <= 0.0) {
        return;
    }
    use ambition_combat::strike::{Hitbox, HitboxAnchor, HitboxHits, HitboxKnockback, HitboxLifetime};
    let mut asked: Vec<Entity> = Vec::new();
    for submitted in requests {
        let strike = submitted.value;
        let Some(limb) = conducted_limb(submitted.scope, &strike.slot, &hosts, &rigs) else {
            warn!(
                "extension entry {} asked for a strike of limb {:?} of the rig for {:?}, which it does not have; refused",
                submitted.entry, strike.slot, submitted.scope
            );
            continue;
        };
        asked.push(limb);
        match held.get(limb) {
            Ok((_, carried)) if carried.generation == strike.generation => continue,
            Ok((_, carried)) => {
                if let Ok(mut box_) = commands.get_entity(carried.hitbox) {
                    box_.try_despawn();
                }
            }
            Err(_) => {}
        }
        let hitbox = commands
            .spawn((
                Hitbox { status: None,
                    properties: Default::default(),
                    strike_sfx: strike.hit_sfx.as_deref().map(ambition_sfx::SfxId::new),
                    owner: limb,
                    source: ambition_combat::strike::HitSide::Boss,
                    anchor: HitboxAnchor::FollowOwner { local_offset: ae::Vec2::ZERO },
                    half_extent: ae::Vec2::from(strike.half_extent),
                    shape: None,
                    facing: 1.0,
                    damage: strike.damage,
                    knockback: HitboxKnockback::FeelScale(strike.knockback),
                    launch_dir: None,
                    frame_down: ae::Vec2::new(0.0, 1.0),
                    reaction: None,
                    guard: Default::default(),
                },
                HitboxLifetime { remaining_s: LIMB_STRIKE_LIFETIME_S },
                HitboxHits::default(),
                // The limb's own picture is the strike: no stand-in for an
                // unauthored attack is drawn over the fist.
                ambition_combat::strike::DepictedByOwner,
                Name::new("Limb strike"),
            ))
            .id();
        commands.entity(limb).try_insert(LimbStrikeBox { generation: strike.generation, hitbox });
    }
    for (limb, carried) in &held {
        if asked.contains(&limb) {
            continue;
        }
        if let Ok(mut box_) = commands.get_entity(carried.hitbox) {
            box_.try_despawn();
        }
        commands.entity(limb).try_remove::<LimbStrikeBox>();
    }
}

/// The `ambition.boss.limb_blow` requests of this tick, for [`pass_limb_blows`].
pub fn drain_limb_blows(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::LimbBlow>> {
    outbox.drain::<ambition_boss_special_port::LimbBlowPort>(&BOSS_CONDUCT)
}

/// The flash of a boss that a blow passed on to hurt: the native
/// conductor's.
const PASSED_BLOW_FLASH_S: f32 = 0.18;

/// Lower `ambition.boss.limb_blow`: heal what the limb lost, and with `pass`
/// give it to the boss, unless the encounter refuses damage now.
#[allow(clippy::type_complexity)]
pub fn pass_limb_blows(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::LimbBlow>>>,
    hosts: ConductedHosts,
    rigs: Query<&ambition_characters::actor::LimbRig>,
    mut limbs: Query<&mut BodyHealth, Without<BossConfig>>,
    mut bosses: Query<(&mut BodyHealth, &mut ambition_characters::actor::BodyCombat, &BossEncounter), With<BossConfig>>,
) {
    for submitted in requests {
        let blow = submitted.value;
        let Some(Ok(mut limb)) = conducted_limb(submitted.scope, &blow.slot, &hosts, &rigs).map(|limb| limbs.get_mut(limb))
        else {
            warn!(
                "extension entry {} asked to pass a blow of limb {:?} of the rig for {:?}, which it does not have; refused",
                submitted.entry, blow.slot, submitted.scope
            );
            continue;
        };
        let lost = limb.max() - limb.current();
        if lost <= 0 {
            continue;
        }
        limb.heal(lost);
        if !blow.pass {
            continue;
        }
        let Ok((mut health, mut combat, encounter)) = bosses.get_mut(submitted.scope) else {
            continue;
        };
        if encounter.encounter.as_ref().is_some_and(|state| state.boss_invulnerable()) {
            continue;
        }
        combat.hit_flash = PASSED_BLOW_FLASH_S;
        // The death edge is the encounter's (`update_boss_encounters`), as for
        // any blow that empties the body.
        health.damage(lost);
    }
}

/// The `ambition.boss.mount_launch` requests of this tick, for [`launch_mounts`].
pub fn drain_mount_launches(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::MountLaunch>> {
    outbox.drain::<ambition_boss_special_port::MountLaunchPort>(&BOSS_CONDUCT)
}

/// Lower `ambition.boss.mount_launch`: stage a launch of the mount the boss
/// rides; the body step spends it.
pub fn launch_mounts(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::MountLaunch>>>,
    hosts: ConductedHosts,
    mut flights: Query<&mut ae::BodyFlightState>,
) {
    for submitted in requests {
        let launch = submitted.value;
        let Some(Ok(mut flight)) = hosts.of(submitted.scope).map(|host| flights.get_mut(host)) else {
            warn!(
                "extension entry {} asked to launch the mount of {:?}, which conducts no body that can fly; refused",
                submitted.entry, submitted.scope
            );
            continue;
        };
        flight.stage_launch(ae::Vec2::from(launch.velocity), launch.flinchless, Default::default());
    }
}

/// The `ambition.boss.mount_walk` requests of this tick, for [`walk_mounts`].
pub fn drain_mount_walks(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::MountWalk>> {
    outbox.drain::<ambition_boss_special_port::MountWalkPort>(&BOSS_CONDUCT)
}

/// How near its mark a walked mount stops (world units).
const MOUNT_WALK_ARRIVED: f32 = 6.0;

/// The mount's walk was asked for by its rider's script
/// (`ambition.boss.mount_walk`): it lasts while some body rides that mount.
/// The authority is the ride ASSOCIATION (`RidingOn`), not an active saddle:
/// a defeated rider keeps `RidingOn` for its finale and still conducts the
/// walk, while a true dismount removes it (TR1).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptedMountWalk;

/// End each scripted mount walk whose ride association ended: no body's
/// `RidingOn` names the mount any more. Before the control gate, so a walk
/// whose rider got off moves the mount no further, and a later rider steers
/// it. Bodies a room replay hides are not visited, so another room's walk is
/// left alone.
pub fn retire_mount_walks_without_a_rider(
    walked: Query<Entity, With<ScriptedMountWalk>>,
    hosts: ConductedHosts,
    mut commands: Commands,
) {
    for mount in &walked {
        if hosts.is_conducted(mount) {
            continue;
        }
        commands
            .entity(mount)
            .remove::<(ambition_characters::control::CommandedMove, ScriptedMountWalk)>();
    }
}

/// Lower `ambition.boss.mount_walk`: walk the mount the boss rides to its mark
/// (`CommandedMove`), or stop it. Its rider does not steer it while it walks
/// (`ambition_mount::steer_mount_from_rider`).
pub fn walk_mounts(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::MountWalk>>>,
    hosts: ConductedHosts,
    mounts: Query<(&ae::BodyKinematics, Option<&ambition_characters::control::CommandedMove>)>,
    mut commands: Commands,
) {
    for submitted in requests {
        let walk = submitted.value;
        let Some((mount, (kin, walking))) =
            hosts.of(submitted.scope).and_then(|host| mounts.get(host).ok().map(|m| (host, m)))
        else {
            warn!(
                "extension entry {} asked to walk the mount of {:?}, which conducts no body; refused",
                submitted.entry, submitted.scope
            );
            continue;
        };
        if walk.speed <= 0.0 {
            if walking.is_some() {
                commands.entity(mount).remove::<(ambition_characters::control::CommandedMove, ScriptedMountWalk)>();
            }
            continue;
        }
        let wanted = ambition_characters::control::CommandedMove {
            target: ae::Vec2::new(walk.to_x, kin.pos.y),
            speed: walk.speed,
            arrive_tolerance: MOUNT_WALK_ARRIVED,
        };
        // The mark is on the floor under it: a walk to the same x is the same
        // walk, and is not written again.
        if walking.is_none_or(|w| w.target.x != wanted.target.x || w.speed != wanted.speed) {
            commands.entity(mount).insert((wanted, ScriptedMountWalk));
        }
    }
}

/// The `ambition.boss.walk` requests of this tick, for [`walk_bosses`].
pub fn drain_boss_walks(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::MountWalk>> {
    outbox.drain::<ambition_boss_special_port::BossWalkPort>(&BOSS_CONDUCT)
}

/// Lower `ambition.boss.walk`: walk the boss to its mark (`CommandedMove`),
/// or stop it. Its body step moves it, so it goes through a portal it walks
/// into.
pub fn walk_bosses(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::MountWalk>>>,
    bosses: Query<(&ae::BodyKinematics, Option<&ambition_characters::control::CommandedMove>), With<BossConfig>>,
    mut commands: Commands,
) {
    for submitted in requests {
        let walk = submitted.value;
        let Ok((kin, walking)) = bosses.get(submitted.scope) else {
            warn!("extension entry {} asked to walk {:?}, which is not a boss; refused", submitted.entry, submitted.scope);
            continue;
        };
        if walk.speed <= 0.0 {
            if walking.is_some() {
                commands.entity(submitted.scope).remove::<ambition_characters::control::CommandedMove>();
            }
            continue;
        }
        let wanted = ambition_characters::control::CommandedMove {
            target: ae::Vec2::new(walk.to_x, kin.pos.y),
            speed: walk.speed,
            arrive_tolerance: MOUNT_WALK_ARRIVED,
        };
        if walking.is_none_or(|w| w.target.x != wanted.target.x || w.speed != wanted.speed) {
            commands.entity(submitted.scope).insert(wanted);
        }
    }
}

/// The `ambition.boss.drive` requests of this tick, for [`drive_bosses`].
pub fn drain_boss_drives(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::BossDrive>> {
    outbox.drain::<ambition_boss_special_port::BossDrivePort>(&BOSS_CONDUCT)
}

/// Lower `ambition.boss.drive`: hold the boss's velocity
/// (`CommandedVelocity`), or give the body back to its pattern. Its body step
/// moves it, so it goes through a portal it drives into. A drive the boss
/// already holds is changed in place.
pub fn drive_bosses(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::BossDrive>>>,
    mut bosses: Query<(
        Option<&mut ambition_characters::control::CommandedVelocity>,
        Has<ambition_mount::Mounted>,
    ), With<BossConfig>>,
    mut commands: Commands,
) {
    for submitted in requests {
        let Ok((held, mounted)) = bosses.get_mut(submitted.scope) else {
            warn!("extension entry {} asked to drive {:?}, which is not a boss; refused", submitted.entry, submitted.scope);
            continue;
        };
        match (submitted.value.velocity, held) {
            (Some(v), Some(mut held)) => {
                let velocity = ae::Vec2::from(v);
                if held.velocity != velocity {
                    held.velocity = velocity;
                }
            }
            (Some(v), None) => {
                if mounted {
                    ae::release_pose_hold(&mut commands, submitted.scope, ae::PoseHold::Ride);
                }
                commands
                    .entity(submitted.scope)
                    .try_insert(ambition_characters::control::CommandedVelocity { velocity: ae::Vec2::from(v) });
            }
            (None, Some(_)) => end_drive(&mut commands, submitted.scope, mounted),
            (None, None) => {}
        }
    }
}

/// End the drive of each boss that no admitted entry conducts any more (its
/// module was reloaded without the entry, or unloaded): nobody is left to
/// change the velocity, so the body goes back to its pattern.
pub fn retire_drives_without_a_conductor(
    admitted: Option<Res<AdmittedExtensions>>,
    driven: Query<
        (Entity, &BossConfig, Has<ambition_mount::Mounted>),
        With<ambition_characters::control::CommandedVelocity>,
    >,
    mut commands: Commands,
) {
    for (boss, config, mounted) in &driven {
        if admitted.as_ref().is_some_and(|admitted| admitted.0.wants(&BossConductPort::KEY, &config.behavior.id)) {
            continue;
        }
        end_drive(&mut commands, boss, mounted);
    }
}

fn end_drive(commands: &mut Commands, boss: Entity, mounted: bool) {
    commands.entity(boss).try_remove::<ambition_characters::control::CommandedVelocity>();
    if mounted {
        ae::claim_pose_hold(commands, boss, ae::PoseHold::Ride);
    }
}

/// The `ambition.boss.foe_launch` requests of this tick, for [`launch_foes`].
pub fn drain_foe_launches(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::FoeLaunch>> {
    outbox.drain::<ambition_boss_special_port::FoeLaunchPort>(&BOSS_CONDUCT)
}

/// Lower `ambition.boss.foe_launch`: stage a launch of the body the boss
/// targets; the body step spends it.
pub fn launch_foes(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::FoeLaunch>>>,
    targets: Query<&ambition_combat::components::ActorTarget>,
    mut flights: Query<&mut ae::BodyFlightState>,
) {
    for submitted in requests {
        let launch = submitted.value;
        let Some(Ok(mut flight)) =
            targets.get(submitted.scope).ok().and_then(|target| target.entity).map(|body| flights.get_mut(body))
        else {
            warn!(
                "extension entry {} asked to launch the target of {:?}, which has no target that can be launched; refused",
                submitted.entry, submitted.scope
            );
            continue;
        };
        flight.stage_launch(ae::Vec2::from(launch.velocity), launch.flinchless, Default::default());
    }
}

/// The `ambition.feedback.speech_bubble` requests of this tick in the phase
/// `L`, for [`show_speech_bubbles`].
pub fn drain_speech_bubbles<L: ambition_extension_host::LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_combat_port::SpeechBubble>> {
    outbox.drain::<ambition_combat_port::SpeechBubblePort>(&L::PHASE)
}

/// Lower `ambition.feedback.speech_bubble` into `VfxMessage::SpeechBubble`,
/// in the live room of the body the entry ran for.
pub fn show_speech_bubbles(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_combat_port::SpeechBubble>>>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    bodies: Query<&ae::BodyKinematics>,
) {
    // How far over the top of a body its own line can start.
    const OVER_HEAD: f32 = 160.0;
    for submitted in requests {
        let bubble = submitted.value;
        let pos = ae::Vec2::from(bubble.at);
        // A line over the head of the body the entry ran for is that body's: it
        // goes with the body, and takes the place of the last thing it said. A
        // line at another point (a mount's growl, a word on the floor) is not.
        let speaker = bodies.get(submitted.scope).is_ok_and(|body| {
            let over = body.pos.y - body.size().y * 0.5 - pos.y;
            (pos.x - body.pos.x).abs() <= body.size().x * 0.5 && (0.0..OVER_HEAD).contains(&over)
        });
        vfx.for_room(rooms.of(submitted.scope)).write(ambition_vfx::vfx::VfxMessage::SpeechBubble {
            speaker: speaker.then_some(submitted.scope), pos, text: bubble.text,
        });
    }
}

/// Drain this tick's `ambition.feedback.caption` requests, for [`show_captions`].
pub fn drain_captions(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_combat_port::Caption>> {
    outbox.drain::<ambition_combat_port::CaptionPort>(&<ambition_extension_host::InBossConduct as ambition_extension_host::LowersIn>::PHASE)
}

/// Lower `ambition.feedback.caption` into `VfxMessage::Caption`, in the live
/// room of the body the entry ran for.
pub fn show_captions(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_combat_port::Caption>>>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    for submitted in requests {
        let caption = submitted.value;
        vfx.for_room(rooms.of(submitted.scope)).write(ambition_vfx::vfx::VfxMessage::Caption {
            text: caption.text,
            seconds: caption.duration_s.max(0.0),
        });
    }
}

use ambition_platformer2d_shared_tangle::body::PassesSolids;

/// Lower `ambition.boss.conducted_pose`: hold the boss's pose, or release it;
/// keep the side it faces.
#[allow(clippy::type_complexity)]
pub fn lower_conducted_poses(
    poses: ambition_platformer2d_shared_tangle::body::pose::BodyPoseAdmission,
    mut outbox: ResMut<ExtensionOutbox>,
    mut bosses: Query<
        (
            &mut ae::BodyKinematics,
            &mut ae::CenteredAabb,
            Option<&mut ae::SweepSample>,
            Option<&ae::PoseOwnedExternally>,
            Option<&mut ConductedFacing>,
            Has<PassesSolids>,
        ),
        With<BossConfig>,
    >,
    mut commands: Commands,
) {
    for submitted in outbox.drain::<ConductedPosePort>(&ambition_extension_sdk::phases::BOSS_CONDUCT) {
        let Ok((mut kin, mut aabb, mut sweep, holds, facing, intangible)) = bosses.get_mut(submitted.scope) else {
            warn!(
                "extension entry {} asked to conduct {:?}, which is not a boss; refused",
                submitted.entry, submitted.scope
            );
            continue;
        };
        let owned = holds.is_some_and(|holds| holds.holds(ae::PoseHold::Conductor));
        let pose = submitted.value;
        match pose.pose {
            Some(p) => {
                let pos = ae::Vec2::from(p.position);
                let desired = ae::BodyKinematics { pos, vel: ae::Vec2::from(p.velocity), ..*kin };
                if intangible {
                    // Stone does not hold it: the pose is prepared with no
                    // motion admission (no solids), and its sweep follows it.
                    let Ok(prepared) = ae::movement::prepare_body_pose(&kin, sweep.as_deref(), desired, None, &[]) else { continue };
                    prepared.commit(&mut kin, sweep.as_deref_mut());
                } else if poses.constrain(submitted.scope, &mut kin, sweep.as_deref_mut(), desired).is_err() { continue; }
                if !owned {
                    ae::claim_pose_hold(&mut commands, submitted.scope, ae::PoseHold::Conductor);
                }

                aabb.center = kin.pos;
            }
            None => {
                if owned {
                    ae::release_pose_hold(&mut commands, submitted.scope, ae::PoseHold::Conductor);
                }
            }
        }
        match (facing, pose.side) {
            (Some(mut facing), Some(side)) => facing.0 = side,
            (None, Some(side)) => {
                commands.entity(submitted.scope).try_insert(ConductedFacing(side));
            }
            // No side: the boss's facing stays whoever drives it.
            (_, None) => {}
        }
    }
}

/// Lower `ambition.boss.intangible` into the body fact the movement kernel
/// and the pose admission read: a spirit in a chase passes through stone.
pub fn lower_boss_intangibles(
    mut outbox: ResMut<ExtensionOutbox>,
    bosses: Query<Has<PassesSolids>, With<BossConfig>>,
    mut commands: Commands,
) {
    for submitted in outbox.drain::<ambition_boss_special_port::BossIntangiblePort>(&ambition_extension_sdk::phases::BOSS_CONDUCT) {
        let Ok(has) = bosses.get(submitted.scope) else { continue };
        match (submitted.value.on, has) {
            (true, false) => { commands.entity(submitted.scope).try_insert(PassesSolids); }
            (false, true) => { commands.entity(submitted.scope).try_remove::<PassesSolids>(); }
            _ => {}
        }
    }
}

/// Lower `ambition.boss.guard` into the boss's `BossEncounter::guarded`.
pub fn lower_boss_guards(mut outbox: ResMut<ExtensionOutbox>, mut bosses: Query<&mut BossEncounter>) {
    for submitted in outbox.drain::<ambition_boss_special_port::BossGuardPort>(&ambition_extension_sdk::phases::BOSS_CONDUCT) {
        if let Ok(mut status) = bosses.get_mut(submitted.scope) {
            if status.guarded != submitted.value.guarded {
                status.guarded = submitted.value.guarded;
            }
        }
    }
}

/// Lower `ambition.boss.health_floor` into the boss's `BossEncounter::health_floor`.
pub fn lower_boss_health_floors(mut outbox: ResMut<ExtensionOutbox>, mut bosses: Query<&mut BossEncounter>) {
    for submitted in outbox.drain::<ambition_boss_special_port::BossHealthFloorPort>(&ambition_extension_sdk::phases::BOSS_CONDUCT) {
        if let Ok(mut status) = bosses.get_mut(submitted.scope) {
            let floor = submitted.value.floor.max(0);
            if status.health_floor != floor {
                status.health_floor = floor;
            }
        }
    }
}

/// Lower `ambition.boss.scale`: build each boss at the scale its conductor
/// states ([`crate::BossMut::rescale`]). A scope that is not a boss is refused.
pub fn lower_boss_scales(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    mut outbox: ResMut<ExtensionOutbox>,
    // The running session's catalog (`SessionBosses`). A composition that runs
    // conductors may hold no boss catalog; then a boss is scaled by its box
    // alone.
    boss_catalog: crate::SessionBosses,
    mut bosses: Query<crate::BossClusterQueryData>,
) {
    let empty = crate::BossCatalog::default();
    let boss_catalog = boss_catalog.get().unwrap_or(&empty);
    for submitted in outbox.drain::<ambition_boss_special_port::BossScalePort>(&BOSS_CONDUCT) {
        match bosses.get_mut(submitted.scope) {
            Ok(mut boss) => boss.as_boss_mut().rescale(&sprite_content, submitted.value.scale, boss_catalog),
            Err(_) => warn!(
                "extension entry {} asked to scale {:?}, which is not a boss; refused",
                submitted.entry, submitted.scope
            ),
        }
    }
}

/// Lower `ambition.boss.stage` into the boss's `BossEncounter::stage`. A
/// scope that is not a boss is refused.
pub fn lower_boss_stages(mut outbox: ResMut<ExtensionOutbox>, mut bosses: Query<&mut BossEncounter>) {
    for submitted in outbox.drain::<ambition_boss_special_port::BossStagePort>(&BOSS_CONDUCT) {
        match bosses.get_mut(submitted.scope) {
            Ok(mut status) => {
                if status.stage != submitted.value {
                    status.stage = submitted.value;
                }
            }
            Err(_) => warn!(
                "extension entry {} asked to stage {:?}, which is not a boss; refused",
                submitted.entry, submitted.scope
            ),
        }
    }
}

/// The `ambition.presentation.drawn_row` requests of this tick in the phase
/// `L`, for [`draw_rows`].
pub fn drain_drawn_rows<L: ambition_extension_host::LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<DrawnRow>> {
    outbox.drain::<DrawnRowPort>(&L::PHASE)
}

/// Lower `ambition.presentation.drawn_row` into the part's `PinnedRow`. The
/// adapter is `drain_drawn_rows.pipe(draw_rows)`.
pub fn draw_rows(
    In(requests): In<Vec<ambition_extension_host::Submitted<DrawnRow>>>,
    hosts: ConductedHosts,
    rigs: Query<&ambition_characters::actor::LimbRig>,
    mut rows: Query<Option<&mut ambition_sprite_sheet::character::PinnedRow>>,
    mut commands: Commands,
) {
    for submitted in requests {
        let drawn = submitted.value;
        let part = match &drawn.on {
            DrawnPart::Body => Some(submitted.scope),
            DrawnPart::Mount => hosts.of(submitted.scope),
            DrawnPart::Limb(slot) => conducted_limb(submitted.scope, slot, &hosts, &rigs),
            DrawnPart::Layer(_) | DrawnPart::UpperBody => Some(submitted.scope),
        };
        let Some((part, Ok(row))) = part.map(|part| (part, rows.get_mut(part))) else {
            warn!(
                "extension entry {} asked to draw {:?} of {:?}, which is not there; refused",
                submitted.entry, drawn.on, submitted.scope
            );
            continue;
        };
        let names: Vec<&str> = drawn.names.iter().map(String::as_str).collect();
        // A layer is drawn over the body's row and leaves its pin as it is.
        if let DrawnPart::Layer(slot) = drawn.on {
            let slot = usize::from(slot);
            // Written in place when the body has a pin already. A new pin
            // is a deferred insert, so two layers of a body's first tick
            // are put on the one the command finds.
            let there = match row {
                Some(mut row) => row.pin_layer(slot, &names, drawn.elapsed, drawn.looping),
                None if !names.is_empty() && slot < ambition_sprite_sheet::character::LAYER_SLOTS => {
                    let (names, elapsed, looping) = (drawn.names.clone(), drawn.elapsed, drawn.looping);
                    commands.entity(part).queue_silenced(move |mut body: bevy::prelude::EntityWorldMut| {
                        let mut row = body.take::<ambition_sprite_sheet::character::PinnedRow>().unwrap_or_default();
                        let names: Vec<&str> = names.iter().map(String::as_str).collect();
                        row.pin_layer(slot, &names, elapsed, looping);
                        body.insert(row);
                    });
                    true
                }
                None => slot < ambition_sprite_sheet::character::LAYER_SLOTS,
            };
            if !there {
                warn!("extension entry {} asked to draw layer {slot}, and a body wears {}; refused",
                    submitted.entry, ambition_sprite_sheet::character::LAYER_SLOTS);
            }
            continue;
        }
        let pin = |row: &mut ambition_sprite_sheet::character::PinnedRow| match drawn.on {
            DrawnPart::UpperBody => row.pin_over_legs(&names, drawn.elapsed, drawn.looping),
            _ => row.pin(&names, drawn.elapsed, drawn.looping),
        };
        match (row, names.is_empty()) {
            (Some(mut row), false) => pin(&mut row),
            (Some(mut row), true) => row.clear(),
            (None, false) => {
                let mut row = ambition_sprite_sheet::character::PinnedRow::default();
                pin(&mut row);
                commands.entity(part).try_insert(row);
            }
            (None, true) => {}
        }
    }
}

/// Where a boss's drawn frame sits: its centre, the side it is drawn facing,
/// and its size in world units. The pinned strike's hit shape and the drawn
/// body's named points both place through this, so they agree with the art
/// and with each other.
fn drawn_frame(
    boss: crate::BossRef,
    metrics: &ambition_sprite_sheet::ActorSpriteMetrics,
    facing: Option<&ConductedFacing>,
) -> (ae::Vec2, f32, ae::Vec2) {
    let side = if boss.unmirrored { 1.0 } else { facing.map_or(boss.drawn_side(), |side| side.0) };
    let offset = metrics.combat_offset;
    let center = boss.kin.pos - ae::Vec2::new(offset.x * side, offset.y);
    (center, side, ambition_combat::body_geometry::sprite_world_size(metrics, boss.render_size()))
}

/// What a conducted boss draws, enough to place its sheet's named points
/// ([`BossConduct::points`](ambition_boss_special_port::BossConduct::points)).
#[derive(bevy::ecs::system::SystemParam)]
pub struct DrawnBodies<'w, 's> {
    bosses: Query<'w, 's, (
        crate::BossClusterRef,
        &'static BossAttackState,
        Option<&'static ambition_sprite_sheet::character::PinnedRow>,
        Option<&'static ConductedFacing>,
    )>,
    catalog: Option<Res<'w, crate::ActiveSessionBosses>>,
}

impl DrawnBodies<'_, '_> {
    /// The named points of the frame `boss` draws now, in world units: the
    /// conductor's pinned row when it pins one, else the row its attack state
    /// draws (as its hurtbox reads it), at the frame its elapsed time names.
    /// Empty when its sheet publishes none. Simulation facts only: the
    /// renderer's live frame sample is not read, so a conductor sees the same
    /// points headless, windowed and on every peer.
    pub fn points(&self, boss: Entity) -> Vec<ambition_boss_special_port::DrawnPoint> {
        use ambition_combat::body_geometry::{world_space_animation_point, CombatGeometry as _};
        let Ok((cluster, attack, pin, facing)) = self.bosses.get(boss) else { return Vec::new(); };
        let boss = cluster.as_boss_ref();
        let Some(metrics) = boss.status.sprite_metrics.as_ref() else { return Vec::new(); };
        // The row drawn, and how to find its frame from a point's frame count.
        let pinned = pin.and_then(|pin| {
            pin.rows.iter().find_map(|name| metrics.animations.get(name))
                .filter(|entry| !entry.points.is_empty())
                .map(|entry| (entry, Frame::Pinned(pin)))
        });
        let chosen = pinned.or_else(|| {
            let catalog = self.catalog.as_deref()?;
            let ctx = crate::attack_geometry::BossVolumeContext::from_ref(&catalog.0, cluster.as_boss_ref(), attack);
            let selection = ctx.hurtbox_selection();
            selection.keys.iter().find_map(|key| metrics.animations.get(key))
                .filter(|entry| !entry.points.is_empty())
                .map(|entry| (entry, Frame::Selected { elapsed: selection.elapsed_s }))
        });
        let Some((entry, frame)) = chosen else { return Vec::new(); };
        let (center, side, size) = drawn_frame(boss, metrics, facing);
        entry.points.iter().filter_map(|(name, point)| {
            let count = point.frames.len();
            if count == 0 { return None; }
            let index = match frame {
                Frame::Pinned(pin) => entry.frame_duration_secs.map_or(0, |seconds| pin.frame_in(count, seconds)),
                Frame::Selected { elapsed } => ambition_sprite_sheet::frame_at(entry, elapsed).unwrap_or(0),
            };
            let mut at = world_space_animation_point(point.frames[index.min(count - 1)],
                metrics.frame_width, metrics.frame_height, center, size);
            if side < 0.0 {
                at.x = 2.0 * center.x - at.x;
            }
            Some(ambition_boss_special_port::DrawnPoint { name: name.clone(), at: [at.x, at.y] })
        }).collect()
    }
}

/// The named points of the frame a conducted boss drew this tick, recorded
/// once its conductor's row is applied ([`record_drawn_points`]) and read by
/// its next tick's trigger ([`BossConduct::points`](ambition_boss_special_port::BossConduct::points)).
/// The pin itself is derived again every tick and is not snapshot state, so
/// this is: a rewind restores the points its own past drew, and a
/// resimulated tick reads them, not a pin from the abandoned future.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct DrawnPoints(pub Vec<ambition_boss_special_port::DrawnPoint>);

impl DrawnPoints {
    pub fn checksum(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut mix = |value: u64| {
            hash ^= value;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for point in &self.0 {
            for byte in point.name.bytes() {
                mix(u64::from(byte));
            }
            mix(u64::from(point.at[0].to_bits()));
            mix(u64::from(point.at[1].to_bits()));
        }
        hash
    }
}

/// Record each boss's drawn points after its conductor's requests are
/// lowered, on each tick its conductor runs (one with a gameplay step: not in
/// hitlag). On another tick its pin was not derived again, and after a
/// rewind it would be a pin from the abandoned future, so the points kept
/// are the last ones recorded. Every boss carries the component from birth
/// (`BossConfig` requires it). A conductor that reads its points pins a row
/// on every tick it runs, so the pin is a function of its state.
pub fn record_drawn_points(
    time: Res<ambition_time::WorldTime>,
    drawn: DrawnBodies,
    mut recorded: Query<(Entity, &mut DrawnPoints)>,
) {
    if time.sim_dt() <= 0.0 {
        return;
    }
    for (boss, mut held) in &mut recorded {
        let points = drawn.points(boss);
        if held.0 != points {
            held.0 = points;
        }
    }
}

/// How [`DrawnBodies::points`] finds the frame shown.
#[derive(Clone, Copy)]
enum Frame<'a> {
    Pinned(&'a ambition_sprite_sheet::character::PinnedRow),
    Selected { elapsed: f32 },
}

/// Project the pinned frame's strike into the world after the pose is set.
pub fn project_art_strikes(
    mut outbox: ResMut<ExtensionOutbox>,
    mut strikes: ResMut<ambition_combat::extension::ProjectedArtStrikes>,
    bosses: Query<(crate::BossClusterRef, &ambition_sprite_sheet::character::PinnedRow, Option<&ConductedFacing>)>,
) {
    use ambition_combat::body_geometry::world_space_animation_box_volumes;
    for request in outbox.drain::<ambition_combat_port::HeldArtStrikePort>(&BOSS_CONDUCT) {
        let Ok((cluster, pin, facing)) = bosses.get(request.scope) else { continue; };
        let boss = cluster.as_boss_ref();
        let Some(metrics) = boss.status.sprite_metrics.as_ref() else { continue; };
        let Some(row) = pin.rows.iter().find_map(|name| metrics.animations.get(name)) else { continue; };
        let Some(hit) = row.hitbox.as_ref() else { continue; };
        let frame = row.frame_duration_secs.map(|seconds| pin.frame_in(hit.frames.len(), seconds));
        let (center, side, size) = drawn_frame(boss, metrics, facing);
        let shapes = world_space_animation_box_volumes(hit, frame, metrics.frame_width, metrics.frame_height,
            center, size);
        if let [shape] = shapes.as_slice() {
            let volume = if side < 0.0 { shape.mirrored_x(center.x) } else { shape.clone() };
            strikes.push(request, volume);
        }
    }
}

/// Lower `ambition.feedback.burst` into `VfxMessage::Burst`.
pub fn lower_bursts(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    // A burst is drawn in the live room of the body its entry runs for.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    for submitted in outbox.drain::<BurstPort>(&ambition_extension_sdk::phases::BOSS_CONDUCT) {
        let burst = submitted.value;
        let Some(kind) = ambition_vfx::vfx::ParticleKind::named(&burst.kind) else {
            warn!("extension entry {} asked for a burst of {:?}; refused", submitted.entry, burst.kind);
            continue;
        };
        vfx.for_room(rooms.of(submitted.scope)).write(ambition_vfx::vfx::VfxMessage::Burst {
            pos: ae::Vec2::from(burst.at),
            count: burst.count,
            speed: burst.speed,
            color: burst.color,
            kind,
        });
    }
}

/// Lower `ambition.feedback.lightning` (a bolt that shows, not one that
/// hurts: that is a ray) into `VfxMessage::Lightning`: a body end follows the
/// asking body, and the lease key is scoped to it. A room script has no body:
/// its bolts have world ends, and the key is scoped to the room.
pub fn lower_lightning<P: ambition_extension_host::LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    use ambition_combat_port::{LightningPort, Spot};
    use ambition_vfx::{LightningEnd, LightningKey, LightningLook};
    for submitted in outbox.drain::<LightningPort>(&P::PHASE) {
        let bolt = submitted.value;
        let Some(mut look) = LightningLook::named(&bolt.look) else {
            warn!("extension entry {} asked for lightning that looks {:?}; refused", submitted.entry, bolt.look);
            continue;
        };
        if let Some(glow) = bolt.glow {
            look = look.tinted(glow);
        }
        let owner = submitted.scope;
        let end = |end: Spot| match end {
            Spot::World(at) => Some(LightningEnd::World(ae::Vec2::from(at))),
            Spot::Body(offset) => Some(LightningEnd::Body { owner, offset: ae::Vec2::from(offset) }),
            Spot::Part(_) => None,
        };
        let (Some(from), Some(to)) = (end(bolt.from), end(bolt.to)) else {
            warn!("extension lightning needs world or body endpoints");
            continue;
        };
        vfx.for_room(rooms.of(owner)).write(ambition_vfx::vfx::VfxMessage::Lightning {
            key: LightningKey::scoped(Some(owner), &bolt.key),
            from,
            to,
            look,
            hold: bolt.hold_s,
        });
    }
}

/// Lower `ambition.feedback.lightning_aura` into `VfxMessage::LightningAura`
/// on the asking body.
pub fn lower_lightning_auras(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    use ambition_vfx::{LightningKey, LightningLook};
    for submitted in outbox.drain::<ambition_combat_port::LightningAuraPort>(&ambition_extension_sdk::phases::BOSS_CONDUCT) {
        let aura = submitted.value;
        let Some(mut look) = LightningLook::named(&aura.look) else {
            warn!("extension entry {} asked for an aura that looks {:?}; refused", submitted.entry, aura.look);
            continue;
        };
        if let Some(glow) = aura.glow {
            look = look.tinted(glow);
        }
        let owner = submitted.scope;
        vfx.for_room(rooms.of(owner)).write(ambition_vfx::vfx::VfxMessage::LightningAura {
            key: LightningKey::scoped(Some(owner), &aura.key),
            owner,
            center: ae::Vec2::from(aura.center),
            half: ae::Vec2::from(aura.half),
            look,
            hold: aura.hold_s,
        });
    }
}

/// The marks of one phase, `P`: a conductor's, or a technique's.
/// [`expire_attack_marks`] takes away what is not asked for again.
pub fn lower_attack_marks<P: ambition_extension_host::LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut marks: ResMut<ambition_vfx::vfx::AttackMarks>,
    time: Res<ambition_time::WorldTime>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    use ambition_combat_port::AttackMarkPort;
    use ambition_vfx::vfx::{AttackMark, AttackMarkKey, MarkShape};

    let conducted = P::PHASE == ambition_extension_sdk::phases::BOSS_CONDUCT;
    let requests = outbox.drain::<AttackMarkPort>(&P::PHASE);
    let dt = time.sim_dt();
    if dt <= 0.0 || requests.is_empty() {
        return;
    }
    marks.0.retain(|mark| {
        mark.conducted != conducted
            || !requests.iter().any(|next| next.scope == mark.key.owner && next.entry == mark.key.entry && next.value.slot == mark.key.slot)
    });
    for submitted in requests {
        let mark = submitted.value;
        let center = ae::Vec2::from(mark.center);
        let half = ae::Vec2::from(mark.half_extent);
        let Some(room) = rooms.of(submitted.scope) else {
            continue;
        };
        if !center.is_finite() || !half.is_finite() || half.min_element() <= 0.0
            || !mark.progress.is_finite() || !mark.angle.is_finite()
        {
            continue;
        }
        let Some(shape) = MarkShape::named(&mark.shape) else {
            bevy::log::warn_once!("an attack mark has no shape `{}`", mark.shape);
            continue;
        };
        marks.0.push(AttackMark {
            key: AttackMarkKey { owner: submitted.scope, entry: submitted.entry, slot: mark.slot },
            room,
            center,
            half,
            progress: mark.progress.clamp(0.0, 1.0),
            active: mark.active,
            shape,
            angle: mark.angle,
            color: mark.color,
            // This tick's `expire_attack_marks` takes its step back off.
            hold_s: mark.hold_s.max(0.0) + dt,
            conducted,
        });
    }
}

/// Take away each mark of the phase `P` that was not asked for again and has no
/// time left to stay. It runs on every tick: the lowering of a request is
/// skipped on a tick with no request, and a move that ends asks for nothing.
pub fn expire_attack_marks<P: ambition_extension_host::LowersIn>(
    mut marks: ResMut<ambition_vfx::vfx::AttackMarks>,
    time: Res<ambition_time::WorldTime>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    let conducted = P::PHASE == ambition_extension_sdk::phases::BOSS_CONDUCT;
    let dt = time.sim_dt();
    if dt <= 0.0 || !marks.0.iter().any(|mark| mark.conducted == conducted) {
        return;
    }
    marks.0.retain_mut(|mark| {
        if mark.conducted != conducted {
            return true;
        }
        mark.hold_s -= dt;
        mark.hold_s >= 0.0 && rooms.of(mark.key.owner) == Some(mark.room)
    });
}

/// A conducted boss's camera shakes, as the boss phase change asks for its
/// own: an intent the presentation applies on the confirmed frame.
pub fn lower_camera_shakes(
    mut outbox: ResMut<ExtensionOutbox>,
    mut shake: MessageWriter<ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    for submitted in outbox.drain::<ambition_combat_port::CameraShakePort>(&ambition_extension_sdk::phases::BOSS_CONDUCT) {
        // The views of the boss's room shake (ISL-1b).
        shake.write(ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest {
            amplitude_px: submitted.value.amplitude_px,
            room: rooms.of(submitted.scope),
        });
    }
}

/// Turn a conducted boss to the side its module chose, through the control
/// the body integrator applies. Only while the module holds the pose: a
/// driven boss faces where its participant steers it. Runs in
/// `BossSteerSlot`, in the control gate after the brain and before the
/// integration.
pub fn face_conducted_bosses(
    mut bosses: Query<(&ConductedFacing, &ae::BodyKinematics,
        Option<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
        &mut ambition_characters::control::ActorControl), With<ae::PoseOwnedExternally>>,
) {
    for (facing, body, frame, mut control) in &mut bosses {
        let side = frame.map_or(ae::Vec2::X, |frame| frame.basis().side);
        control.0.facing = body.material.project_facing(facing.0, side);
    }
}

#[cfg(test)]
mod mount_view_tests {
    use super::*;
    use ambition_characters::actor::{Health, Limb, LimbRig, LimbSlot};
    use ambition_platformer2d_shared_tangle::lifecycle::{insert_live_room_component, InRoomInstance, LiveRoomInstance};

    fn body(pos: ae::Vec2, size: ae::Vec2) -> ae::BodyKinematics {
        let mut kin = ae::BodyKinematics::default();
        kin.pos = pos;
        kin.canonical_size = size;
        kin
    }

    /// ⭐ The view is the mount's components as they are: its body, its back
    /// where it is drawn, the hall under it, and each limb with its rest, its
    /// lost health and whether it is held. The control: a boss that rides
    /// nothing has no view.
    #[test]
    fn the_mount_view_is_the_mount_as_it_is() {
        let mut world = World::new();
        let floor = ae::Block::solid("floor", ae::Vec2::new(0.0, 1250.0), ae::Vec2::new(2000.0, 50.0));
        let wall_l = ae::Block::solid("wall_l", ae::Vec2::new(0.0, 0.0), ae::Vec2::new(48.0, 1300.0));
        let wall_r = ae::Block::solid("wall_r", ae::Vec2::new(1800.0, 0.0), ae::Vec2::new(48.0, 1300.0));
        insert_live_room_component(
            &mut world,
            ae::RoomGeometry(ae::World::new("hall", ae::Vec2::new(2000.0, 1300.0), ae::Vec2::new(100.0, 100.0), vec![floor, wall_l, wall_r])),
        );
        let room = InRoomInstance(LiveRoomInstance::ACTIVATION);
        let mut left_health = Health::new(10);
        left_health.current = 7;
        let left = world
            .spawn((body(ae::Vec2::new(630.0, 970.0), ae::Vec2::new(130.0, 100.0)), ambition_characters::actor::BodyHealth::new(left_health), ae::PoseOwnedExternally::only(ae::PoseHold::Conductor)))
            .id();
        let right = world
            .spawn((body(ae::Vec2::new(1170.0, 970.0), ae::Vec2::new(130.0, 100.0)), ambition_characters::actor::BodyHealth::new(Health::new(10))))
            .id();
        let mut gnu_kin = body(ae::Vec2::new(900.0, 1040.0), ae::Vec2::new(439.0, 414.0));
        gnu_kin.vel = ae::Vec2::new(0.0, -520.0);
        gnu_kin.facing = -1.0;
        let back = ambition_mount::BackLedge::new(ambition_characters::actor::MountBack { left: -208.0, right: 169.0, top: -9.75, thickness: 14.0 });
        let gnu = world
            .spawn((gnu_kin, ae::Unmirrored, back.clone(), room, LimbRig::from_pairs([(LimbSlot::HAND_LEFT, left), (LimbSlot::HAND_RIGHT, right)])))
            .id();
        world.entity_mut(left).insert(Limb { of: gnu, slot: LimbSlot::HAND_LEFT, home_offset: ae::Vec2::new(-270.0, -70.0) });
        world.entity_mut(right).insert(Limb { of: gnu, slot: LimbSlot::HAND_RIGHT, home_offset: ae::Vec2::new(270.0, -70.0) });
        let scholar = world.spawn((body(ae::Vec2::new(950.0, 1000.0), ae::Vec2::new(40.0, 60.0)), ambition_mount::RidingOn { mount: gnu })).id();

        let view = mount_of(&world, scholar).expect("the scholar rides the gnu");
        let drawn = back.aabb(&gnu_kin, true);
        assert_eq!(
            view,
            ambition_boss_special_port::MountView {
                position: [900.0, 1040.0],
                velocity: [0.0, -520.0],
                size: [439.0, 414.0],
                facing: -1.0,
                unmirrored: true,
                saddle: None,
                back: Some([drawn.min.x, drawn.min.y, drawn.max.x, drawn.max.y]),
                ledges: Vec::new(),
                slope: Vec::new(),
                hall: Some(RoomHall { floor: 1250.0, left: 48.0, right: 1800.0 }),
                limbs: vec![
                    ambition_boss_special_port::MountLimb {
                        slot: "hand_left".into(),
                        position: [630.0, 970.0],
                        size: [130.0, 100.0],
                        home_offset: [-270.0, -70.0],
                        lost_health: 3,
                        held: true,
                        contact: None,
                        struck: 0,
                    },
                    ambition_boss_special_port::MountLimb {
                        slot: "hand_right".into(),
                        position: [1170.0, 970.0],
                        size: [130.0, 100.0],
                        home_offset: [270.0, -70.0],
                        lost_health: 0,
                        held: false,
                        contact: None,
                        struck: 0,
                    },
                ],
            }
        );
        let walker = world.spawn(body(ae::Vec2::ZERO, ae::Vec2::ONE)).id();
        assert_eq!(mount_of(&world, walker), None, "a boss that rides nothing has no mount");
    }
}

#[cfg(test)]
mod limb_pose_tests {
    use super::*;
    use ambition_boss_special_port::{LimbHold, LimbPose};
    use ambition_characters::actor::{LimbRig, LimbSlot};
    use ambition_extension_host::Submitted;
    use bevy::ecs::system::RunSystemOnce as _;

    fn submit(world: &mut World, boss: Entity, pose: LimbPose) {
        if world.query::<&ae::RoomGeometry>().iter(world).next().is_none() {
            ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(world,
                ae::RoomGeometry(ae::World::new("pose room", ae::Vec2::splat(2000.0), ae::Vec2::ZERO, vec![])));
        }
        let request = Submitted { scope: boss, state_scope: boss, invocation: Default::default(), occurrence: None, entry: "test::gnu/conduct".into(), value: pose };
        world.run_system_once_with(pose_limbs, vec![request]).unwrap();
    }

    /// ⭐ A hold poses the limb, holds it and clears its ground; a release
    /// lets it fall straight down from where it is. The control: a slot the
    /// rig does not have changes nothing.
    #[test]
    fn a_held_limb_is_where_it_was_put_and_a_released_one_falls() {
        let mut world = World::new();
        let mut fist = ae::BodyKinematics::default();
        fist.pos = ae::Vec2::new(600.0, 1000.0);
        fist.vel = ae::Vec2::new(40.0, 90.0);
        let mut ground = ae::BodyGroundState::default();
        ground.on_ground = true;
        let limb = world.spawn((fist, ae::CenteredAabb::new(fist.pos, ae::Vec2::new(65.0, 50.0)), ground)).id();
        let mount = world.spawn(LimbRig::from_pairs([(LimbSlot::HAND_LEFT, limb)])).id();
        let boss = world.spawn(ambition_mount::RidingOn { mount }).id();

        submit(&mut world, boss, LimbPose { slot: "hand_right".into(), hold: Some(LimbHold { position: [1.0, 1.0], velocity: [0.0; 2], facing: -1.0, stowed: false }) });
        let kin = *world.get::<ae::BodyKinematics>(limb).unwrap();
        assert_eq!((kin.pos, kin.vel), (ae::Vec2::new(600.0, 1000.0), ae::Vec2::new(40.0, 90.0)), "another slot moved the limb");
        assert!(world.get::<ae::PoseOwnedExternally>(limb).is_none(), "another slot held the limb");

        submit(&mut world, boss, LimbPose { slot: "hand_left".into(), hold: Some(LimbHold { position: [630.0, 970.0], velocity: [12.0, -3.0], facing: -1.0, stowed: false }) });
        let kin = *world.get::<ae::BodyKinematics>(limb).unwrap();
        assert_eq!((kin.pos, kin.vel, kin.facing), (ae::Vec2::new(630.0, 970.0), ae::Vec2::new(12.0, -3.0), -1.0));
        assert_eq!(world.get::<ae::CenteredAabb>(limb).unwrap().center, ae::Vec2::new(630.0, 970.0));
        assert!(!world.get::<ae::BodyGroundState>(limb).unwrap().on_ground, "a posed limb's ground is cleared");
        assert!(world.get::<ae::PoseOwnedExternally>(limb).is_some(), "a posed limb is held");

        submit(&mut world, boss, LimbPose { slot: "hand_left".into(), hold: None });
        let kin = *world.get::<ae::BodyKinematics>(limb).unwrap();
        assert_eq!((kin.pos, kin.vel), (ae::Vec2::new(630.0, 970.0), ae::Vec2::new(0.0, -3.0)), "a released limb falls straight down");
        assert!(world.get::<ae::PoseOwnedExternally>(limb).is_none(), "a released limb is not held");
    }

    #[test]
    fn one_refused_hand_does_not_move_or_stop_the_other_hand() {
        use ambition_platformer2d_core::frame::{PortalAperture,PortalFrame};
        use ambition_platformer2d_core::frame::thread::PieceBudget;
        use ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry;
        let mut world = World::new();
        let before = ae::BodyKinematics { pos:ae::Vec2::new(-30.0,0.0),vel:ae::Vec2::X*3.0,
            canonical_size:ae::Vec2::splat(16.0),..Default::default() };
        let sample = ae::SweepSample::at_tick_end(before, ae::Vec2::Y);
        let ground = ae::BodyGroundState { on_ground:true,..Default::default() };
        let left = world.spawn((before,sample,ground,ae::CenteredAabb::new(before.pos,before.size()*0.5))).id();
        let right = world.spawn((before,sample,ground,ae::CenteredAabb::new(before.pos,before.size()*0.5))).id();
        let mount = world.spawn(LimbRig::from_pairs([(LimbSlot::HAND_LEFT,left),(LimbSlot::HAND_RIGHT,right)])).id();
        let boss = world.spawn(ambition_mount::RidingOn { mount }).id();
        let mut passages = BodyGeometry::default();
        passages.add_pair(Some(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION),(
            PortalAperture { frame:PortalFrame::fixed(ae::Vec2::ZERO,-ae::Vec2::X),half_length:80.0 },
            PortalAperture { frame:PortalFrame::fixed(ae::Vec2::new(500.0,0.0),ae::Vec2::X),half_length:80.0 }), ambition_platformer2d_core::frame::MapConvention::Reflection);
        passages.set_body_budget(left,PieceBudget { max_hops:0,..PieceBudget::COMPOSED });
        world.insert_resource(passages);
        let hold = LimbHold { position:[30.0,0.0],velocity:[100.0,0.0],facing:-1.0,stowed:false };
        submit(&mut world,boss,LimbPose { slot:"hand_left".into(),hold:Some(hold.clone()) });
        submit(&mut world,boss,LimbPose { slot:"hand_right".into(),hold:Some(hold.clone()) });
        assert_eq!(*world.get::<ae::BodyKinematics>(left).unwrap(),before);
        assert_eq!(*world.get::<ae::SweepSample>(left).unwrap(),sample);
        assert_eq!(*world.get::<ae::BodyGroundState>(left).unwrap(),ground);
        assert_eq!(world.get::<ae::CenteredAabb>(left).unwrap().center,before.pos);
        assert!(world.get::<ae::PoseOwnedExternally>(left).is_none());
        let moved = world.get::<ae::BodyKinematics>(right).unwrap();
        assert_eq!(moved.pos,ae::Vec2::new(30.0,0.0));
        assert_eq!(moved.vel,ae::Vec2::X*100.0);
        assert_eq!(moved.facing,-1.0);
        assert_eq!(world.get::<ae::CenteredAabb>(right).unwrap().center,moved.pos);
        assert!(!world.get::<ae::BodyGroundState>(right).unwrap().contact_initialized);
        world.resource_mut::<BodyGeometry>().set_body_budget(left,PieceBudget::COMPOSED);
        submit(&mut world,boss,LimbPose { slot:"hand_left".into(),hold:Some(hold) });
        assert_eq!(world.get::<ae::BodyKinematics>(left).unwrap().pos,ae::Vec2::new(30.0,0.0));
        let retained = *world.get::<ae::BodyKinematics>(left).unwrap();
        world.entity_mut(left).insert(ambition_platformer2d_shared_tangle::frame_env::CarriedAcceleration(ae::Vec2::splat(f32::NAN)));
        submit(&mut world,boss,LimbPose { slot:"hand_left".into(),hold:None });
        assert_eq!(*world.get::<ae::BodyKinematics>(left).unwrap(),retained);
        assert!(world.get::<ae::PoseOwnedExternally>(left).unwrap().holds(ae::PoseHold::Conductor));
        world.entity_mut(left).remove::<ambition_platformer2d_shared_tangle::frame_env::CarriedAcceleration>();
        submit(&mut world,boss,LimbPose { slot:"hand_left".into(),hold:None });
        assert!(world.get::<ae::PoseOwnedExternally>(left).is_none());
    }
}

#[cfg(test)]
mod limb_strike_tests {
    use super::*;
    use ambition_boss_special_port::LimbStrike;
    use ambition_characters::actor::{LimbRig, LimbSlot};
    use ambition_combat::strike::{Hitbox, HitboxAnchor};
    use ambition_extension_host::Submitted;
    use bevy::ecs::system::RunSystemOnce as _;

    fn strike(world: &mut World, boss: Entity, asks: &[(&str, u32)]) {
        let requests = asks
            .iter()
            .map(|(slot, generation)| Submitted {
                scope: boss,
                state_scope: boss,
                invocation: Default::default(),
                occurrence: None,
                entry: "test::gnu/conduct".into(),
                value: LimbStrike { slot: (*slot).into(), generation: *generation, half_extent: [40.0, 30.0], damage: 2, knockback: 1.2, hit_sfx: None },
            })
            .collect();
        world.run_system_once_with(strike_with_limbs, requests).unwrap();
    }

    /// Each box: its owner, and whether it follows the owner's middle.
    fn boxes(world: &mut World) -> Vec<(Entity, bool)> {
        world
            .query::<&Hitbox>()
            .iter(world)
            .map(|h| (h.owner, matches!(h.anchor, HitboxAnchor::FollowOwner { local_offset } if local_offset == ae::Vec2::ZERO)))
            .collect()
    }

    /// ⭐ A LIMB CARRIES THE BOX ASKED FOR IT: it is the limb's and follows
    /// it, so a pair the limb is in cuts it. The same generation keeps it, a
    /// new one replaces it, and a tick that does not ask lets it go.
    #[test]
    fn a_limb_carries_the_box_asked_for_it_while_it_is_asked() {
        let mut world = World::new();
        let fist = world.spawn_empty().id();
        let mount = world.spawn(LimbRig::from_pairs([(LimbSlot::HAND_RIGHT, fist)])).id();
        let boss = world.spawn(ambition_mount::RidingOn { mount }).id();

        strike(&mut world, boss, &[("hand_right", 1)]);
        assert_eq!(boxes(&mut world), vec![(fist, true)]);
        let first = world.get::<LimbStrikeBox>(fist).unwrap().hitbox;
        strike(&mut world, boss, &[("hand_right", 1)]);
        assert_eq!(world.get::<LimbStrikeBox>(fist).unwrap().hitbox, first, "the same generation is the same box");
        strike(&mut world, boss, &[("hand_right", 2)]);
        assert_ne!(world.get::<LimbStrikeBox>(fist).unwrap().hitbox, first, "a new generation is a new box");
        assert_eq!(boxes(&mut world).len(), 1);
        strike(&mut world, boss, &[]);
        assert!(boxes(&mut world).is_empty() && world.get::<LimbStrikeBox>(fist).is_none(), "not asked, let go");
    }

    /// A hitstop stops the conductor, so nothing asks. The box stays, with
    /// the bodies it has hit: a new box would hit them again.
    #[test]
    fn a_strike_keeps_its_box_and_its_hits_through_hitstop() {
        let mut world = World::new();
        let fist = world.spawn_empty().id();
        let mount = world.spawn(LimbRig::from_pairs([(LimbSlot::HAND_RIGHT, fist)])).id();
        let boss = world.spawn(ambition_mount::RidingOn { mount }).id();
        strike(&mut world, boss, &[("hand_right", 1)]);
        let first = world.get::<LimbStrikeBox>(fist).unwrap().hitbox;

        world.insert_resource(ambition_time::WorldTime::new(1.0, 0.0));
        strike(&mut world, boss, &[]);
        assert_eq!(world.get::<LimbStrikeBox>(fist).map(|held| held.hitbox), Some(first), "the frozen tick let the box go");

        world.insert_resource(ambition_time::WorldTime::new(1.0, 1.0 / 60.0));
        strike(&mut world, boss, &[("hand_right", 1)]);
        assert_eq!(world.get::<LimbStrikeBox>(fist).unwrap().hitbox, first, "the same strike is the same box after the freeze");
        strike(&mut world, boss, &[]);
        assert!(world.get::<LimbStrikeBox>(fist).is_none(), "a running clock lets go of what is not asked");
    }
}

#[cfg(test)]
mod limb_bond_tests {
    use super::*;
    use ambition_boss_special_port::LimbBond;
    use ambition_characters::actor::{LimbBondStart, LimbRig, LimbSlot};
    use ambition_extension_host::Submitted;
    use bevy::ecs::system::RunSystemOnce as _;

    fn bond(world: &mut World, boss: Entity, bonds: &[(&str, [f32; 2])]) {
        let requests = bonds
            .iter()
            .map(|(slot, start)| Submitted {
                scope: boss,
                state_scope: boss,
                invocation: Default::default(),
                occurrence: None,
                entry: "test::gnu/conduct".into(),
                value: LimbBond { slot: (*slot).into(), start: Some(*start) },
            })
            .collect();
        world.run_system_once_with(bond_limbs, requests).unwrap();
    }

    fn start(world: &World, limb: Entity) -> Option<ae::Vec2> {
        world.get::<LimbBondStart>(limb).and_then(|start| start.0)
    }

    /// ⭐ A LIMB'S BOND START IS THE ONE ASKED FOR THIS TICK. Each fist has the
    /// start asked for it, a fist not asked for has none (its bond is from
    /// the giant again), and a slot the rig does not have puts a start on no
    /// limb.
    #[test]
    fn a_limb_has_the_bond_start_asked_for_it_this_tick() {
        let mut world = World::new();
        let left = world.spawn_empty().id();
        let right = world.spawn_empty().id();
        let gnu = world.spawn(LimbRig::from_pairs([(LimbSlot::HAND_LEFT, left), (LimbSlot::HAND_RIGHT, right)])).id();
        let scholar = world.spawn(ambition_mount::RidingOn { mount: gnu }).id();

        bond(&mut world, scholar, &[("hand_left", [100.0, 800.0]), ("hand_right", [900.0, 820.0])]);
        assert_eq!((start(&world, left), start(&world, right)), (Some(ae::Vec2::new(100.0, 800.0)), Some(ae::Vec2::new(900.0, 820.0))));

        bond(&mut world, scholar, &[("hand_right", [880.0, 500.0]), ("tail", [0.0, 0.0])]);
        assert_eq!(
            (start(&world, left), start(&world, right)),
            (None, Some(ae::Vec2::new(880.0, 500.0))),
            "a fist not asked for has its bond from the giant again, and the other follows"
        );
        assert_eq!(start(&world, gnu), None, "a slot the rig does not have puts a start on no limb");

        bond(&mut world, scholar, &[]);
        assert_eq!((start(&world, left), start(&world, right)), (None, None), "nothing asked for, no start");
    }

    /// A bond start stays through hitstop: the conductor asks nothing then.
    #[test]
    fn a_bond_start_stays_through_hitstop() {
        let mut world = World::new();
        let left = world.spawn_empty().id();
        let gnu = world.spawn(LimbRig::from_pairs([(LimbSlot::HAND_LEFT, left)])).id();
        let scholar = world.spawn(ambition_mount::RidingOn { mount: gnu }).id();
        bond(&mut world, scholar, &[("hand_left", [100.0, 800.0])]);
        world.insert_resource(ambition_time::WorldTime::new(1.0, 0.0));
        bond(&mut world, scholar, &[]);
        assert_eq!(start(&world, left), Some(ae::Vec2::new(100.0, 800.0)));
    }
}

#[cfg(test)]
mod drawn_row_tests {
    use super::*;
    use ambition_characters::actor::{LimbRig, LimbSlot};
    use ambition_extension_host::Submitted;
    use ambition_sprite_sheet::character::PinnedRow;
    use bevy::ecs::system::RunSystemOnce as _;

    fn draw(world: &mut World, boss: Entity, row: DrawnRow) {
        let request = Submitted { scope: boss, state_scope: boss, invocation: Default::default(), occurrence: None, entry: "test::gnu/conduct".into(), value: row };
        world.run_system_once_with(draw_rows, vec![request]).unwrap();
    }

    fn rows(world: &World, part: Entity) -> Option<Vec<String>> {
        world.get::<PinnedRow>(part).map(|row| row.rows.clone())
    }

    /// ⭐ A row is pinned on the part it names: the boss, the mount it rides,
    /// or a limb of that mount, with every fallback name kept in order; no
    /// names clears it. The control: a slot the rig does not have draws
    /// nothing anywhere.
    #[test]
    fn a_row_is_drawn_on_the_part_it_names() {
        let mut world = World::new();
        let fist = world.spawn_empty().id();
        let gnu = world.spawn((LimbRig::from_pairs([(LimbSlot::HAND_LEFT, fist)]), PinnedRow::default())).id();
        let scholar = world.spawn(ambition_mount::RidingOn { mount: gnu }).id();

        let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        draw(&mut world, scholar, DrawnRow { on: DrawnPart::Limb("hand_right".into()), names: names(&["hit"]), elapsed: 0.0, looping: false });
        assert_eq!((rows(&world, scholar), rows(&world, gnu), rows(&world, fist)), (None, Some(Vec::new()), None), "a missing slot drew a row");

        draw(&mut world, scholar, DrawnRow { on: DrawnPart::Limb("hand_left".into()), names: names(&["hit", "rest"]), elapsed: 0.0, looping: false });
        draw(&mut world, scholar, DrawnRow { on: DrawnPart::Mount, names: names(&["buck"]), elapsed: 0.3, looping: false });
        draw(&mut world, scholar, DrawnRow::body("tumble", 0.1, true));
        assert_eq!(rows(&world, fist), Some(names(&["hit", "rest"])), "the limb keeps its fallback");
        assert_eq!(rows(&world, gnu), Some(names(&["buck"])));
        assert_eq!(rows(&world, scholar), Some(names(&["tumble"])));
        let pinned = world.get::<PinnedRow>(gnu).unwrap();
        assert_eq!((pinned.elapsed, pinned.looping), (0.3, false));

        draw(&mut world, scholar, DrawnRow { on: DrawnPart::Mount, names: Vec::new(), elapsed: 0.0, looping: false });
        assert_eq!(rows(&world, gnu), Some(Vec::new()), "no names draws the mount as the engine would");
        assert_eq!(rows(&world, scholar), Some(names(&["tumble"])), "the mount's clear left the rider alone");
    }
}

#[cfg(test)]
mod launch_and_bubble_tests {
    use super::*;
    use ambition_extension_host::Submitted;
    use bevy::ecs::system::RunSystemOnce as _;

    fn submitted<T>(scope: Entity, value: T) -> Vec<Submitted<T>> {
        vec![Submitted { scope, state_scope: scope, invocation: Default::default(), occurrence: None, entry: "test::gnu/conduct".into(), value }]
    }

    /// ⭐ The launch is staged on the mount, not on its rider. The control: a
    /// boss that rides nothing stages nothing anywhere.
    #[test]
    fn a_mount_launch_is_staged_on_the_ridden_body() {
        use ambition_boss_special_port::MountLaunch;
        let mut world = World::new();
        let gnu = world.spawn(ae::BodyFlightState::default()).id();
        let scholar = world.spawn((ae::BodyFlightState::default(), ambition_mount::RidingOn { mount: gnu })).id();
        let walker = world.spawn(ae::BodyFlightState::default()).id();
        let hop = MountLaunch { velocity: [0.0, -520.0], flinchless: true };

        world.run_system_once_with(launch_mounts, submitted(walker, hop)).unwrap();
        let staged = |world: &World, body: Entity| world.get::<ae::BodyFlightState>(body).unwrap().pending_launch_state();
        assert_eq!(staged(&world, walker).velocity, ae::Vec2::ZERO, "a boss that rides nothing launched itself");

        world.run_system_once_with(launch_mounts, submitted(scholar, hop)).unwrap();
        let launch = staged(&world, gnu);
        assert_eq!((launch.velocity, launch.flinchless), (ae::Vec2::new(0.0, -520.0), true));
        assert_eq!(staged(&world, scholar).velocity, ae::Vec2::ZERO, "the rider is not launched");
    }

    /// ⭐ The bubble is written once, with its text, in the room of the body.
    #[test]
    fn a_speech_bubble_is_written_in_the_room_of_the_body() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
        let mut world = World::new();
        world.init_resource::<bevy::ecs::message::Messages<ambition_vfx::vfx::VfxInRoom>>();
        let scholar = world.spawn(InRoomInstance(LiveRoomInstance::ACTIVATION)).id();
        let bubble = ambition_combat_port::SpeechBubble { at: [900.0, 700.0], text: "Eureka!".into() };
        world.run_system_once_with(show_speech_bubbles, submitted(scholar, bubble)).unwrap();
        let messages = world.resource::<bevy::ecs::message::Messages<ambition_vfx::vfx::VfxInRoom>>();
        let written: Vec<_> = messages.iter_current_update_messages().collect();
        assert_eq!(written.len(), 1);
        assert_eq!(written[0].room, Some(LiveRoomInstance::ACTIVATION));
        match &written[0].vfx {
            ambition_vfx::vfx::VfxMessage::SpeechBubble { pos, text, .. } => {
                assert_eq!((*pos, text.as_str()), (ae::Vec2::new(900.0, 700.0), "Eureka!"));
            }
            other => panic!("not a speech bubble: {other:?}"),
        }
    }
}

#[cfg(test)]
mod drawn_point_tests {
    use super::*;
    use crate::clusters::test_support::{test_boss_config, test_boss_status};
    use bevy::ecs::system::RunSystemOnce;

    fn points_of(world: &mut World, boss: Entity) -> Vec<ambition_boss_special_port::DrawnPoint> {
        world.run_system_once(move |drawn: DrawnBodies| drawn.points(boss)).expect("the system runs")
    }

    /// ⭐ A pinned frame's named point is where that frame draws it, placed by
    /// the frame map the pinned strike uses, and mirrored with the art. The
    /// control: a sheet that publishes no points gives none.
    #[test]
    fn a_pinned_frames_core_is_where_that_frame_draws_it() {
        let core = ambition_sprite_sheet::AnimationPoint { frames: vec![(60.0, 80.0), (70.0, 90.0)] };
        let exposed = ambition_sprite_sheet::AnimationMetrics {
            frame_duration_secs: Some(0.1),
            points: [("core".to_string(), core)].into_iter().collect(),
            ..Default::default()
        };
        // A 100x200 frame drawn 50x100 world units: half a unit a pixel.
        let metrics = ambition_sprite_sheet::ActorSpriteMetrics {
            frame_width: 100,
            frame_height: 200,
            sprite_render_size: ae::Vec2::new(50.0, 100.0),
            animations: [("exposed".to_string(), exposed)].into_iter().collect(),
            ..Default::default()
        };
        let mut world = World::new();
        let (mut status, health) = test_boss_status(10, BossEncounterPhase::Phase1);
        status.sprite_metrics = Some(metrics);
        let mut kin = ae::BodyKinematics::default();
        kin.pos = ae::Vec2::new(500.0, 300.0);
        let mut pin = ambition_sprite_sheet::character::PinnedRow::default();
        pin.pin(&["exposed"], 0.15, false);
        let config = test_boss_config("reaper", "Reaper", "clockwork_warden");
        let boss = world.spawn((kin, config.clone(), status.clone(), health.clone(), BossAttackState::default(), pin.clone(), ConductedFacing(1.0))).id();
        // Frame 1 draws it at (70, 90): 20 px right of the frame's middle and
        // 10 px above it.
        assert_eq!(points_of(&mut world, boss), vec![ambition_boss_special_port::DrawnPoint { name: "core".into(), at: [510.0, 295.0] }]);
        world.entity_mut(boss).insert(ConductedFacing(-1.0));
        assert_eq!(points_of(&mut world, boss)[0].at, [490.0, 295.0], "a boss drawn facing left draws its core mirrored");

        status.sprite_metrics = Some(ambition_sprite_sheet::ActorSpriteMetrics { frame_width: 100, frame_height: 200, ..Default::default() });
        let bare = world.spawn((kin, config, status, health, BossAttackState::default(), pin, ConductedFacing(1.0))).id();
        assert!(points_of(&mut world, bare).is_empty(), "a sheet with no points publishes none");
    }
}

#[cfg(test)]
mod drive_retirement_tests {
    use super::*;
    use crate::clusters::test_support::test_boss_config;
    use ambition_characters::control::CommandedVelocity;
    use ambition_extension_host::{admit, Admitted, DeclaredModule, PortOffer};
    use ambition_extension_sdk::{
        CodeIdentity, EntryCode, EntryDescriptor, IdlePolicy, Limits, ModuleDescriptor, ModuleKey, PortRole, TriggerBinding, API_VERSION,
    };

    /// An admission with one entry that conducts the boss `id`.
    fn conducting(id: &str) -> Admitted {
        let offers = [PortOffer { key: BossConductPort::KEY, role: PortRole::Trigger, phase: BOSS_CONDUCT, owner: "test" }];
        let entry = EntryDescriptor {
            replies: Vec::new(),
            key: "conduct".into(),
            phase: BOSS_CONDUCT,
            trigger: TriggerBinding { port: BossConductPort::KEY, selector: id.to_owned().into() },
            reads: Vec::new(),
            writes: Vec::new(),
            requests: Vec::new(),
            after: Vec::new(),
            limits: Limits { max_requests: 1 },
            on_idle: IdlePolicy::Invoke,
            run: EntryCode::Native(|_| Ok(())),
        };
        let module = ModuleDescriptor {
            key: ModuleKey::new("test", "conductor"),
            api: API_VERSION,
            code: CodeIdentity::StaticNative { build: None, crate_name: "test".into(), version: "0".into() },
            schemas: Vec::new(),
            entries: vec![entry],
        };
        admit(API_VERSION, &offers, &[DeclaredModule::from(module)]).expect("the conductor is admitted")
    }

    /// A drive holds while an entry conducts its boss, and ends when a reload
    /// drops that entry.
    #[test]
    fn a_drive_ends_with_the_entry_that_conducts_the_boss() {
        let mut app = App::new();
        app.add_systems(Update, retire_drives_without_a_conductor);
        let config = test_boss_config("boss_1", "Boss", "gnu_ton");
        app.insert_resource(AdmittedExtensions(std::sync::Arc::new(conducting(&config.behavior.id))));
        let boss = app.world_mut().spawn((config, CommandedVelocity { velocity: ae::Vec2::new(295.0, 0.0) })).id();
        app.update();
        assert!(app.world().get::<CommandedVelocity>(boss).is_some(), "a conducted boss keeps its drive");
        app.insert_resource(AdmittedExtensions(std::sync::Arc::new(Admitted::default())));
        app.update();
        assert!(app.world().get::<CommandedVelocity>(boss).is_none(), "nobody conducts the boss, and it still drives");
    }
}
