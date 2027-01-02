//! The combat domain's extension request adapters.
//!
//! The damage box spawner gives each strike the effective faction of its owner.
//! A slot keeps one hit history until the request stops or changes generation.

use std::sync::Arc;

use ambition_combat_port::{
    BodyAttachment, BodyAttachments, BodyAttachmentsPort, BodyHold, BodyHoldPort,
    HeldRay, HeldRayPort, StrikePort,
};
use ambition_extension_host::{
    AdmittedExtensions, ExtensionAppExt, ExtensionOutbox, InBossConduct, InTechniqueExecution, InWieldedUse, LowersIn,
};
use ambition_extension_sdk::phases::{BOSS_CONDUCT, TECHNIQUE_EXECUTION, WIELDED_USE};
use ambition_platformer2d_core as ae;
use ae::AabbExt as _;
use bevy::prelude::*;

use ambition_characters::actor::ActorFaction;

/// Install the request port in `technique_execution`, before the effect
/// executor.
pub fn install(app: &mut App) {
    app.add_message::<crate::damage_box::DamageBoxRequest>();
    app.install_extension_request::<StrikePort, _>(
        ambition_extension_sdk::phases::ACTOR_THINK, "ambition_combat",
        lower_strikes::<ambition_extension_host::InActorThink>,
    );
    app.install_extension_request::<StrikePort, _>(
        ambition_extension_sdk::phases::BODY_CONTACT, "ambition_combat",
        lower_strikes::<ambition_extension_host::InBodyContact>,
    );
    // A ray is lowered with the held damage boxes (one record set): its own
    // install only offers the port.
    app.install_extension_submitted_request::<HeldRayPort, _>(TECHNIQUE_EXECUTION, "ambition_combat", || {});
    app.install_extension_request::<StrikePort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_combat",
        lower_strikes::<InTechniqueExecution>,
    );
}

/// Install the held damage box, the riding hitbox and the body hold in
/// `boss_conduct`.
pub fn install_for_boss_conduct(app: &mut App) {
    app.install_extension_submitted_request::<ambition_combat_port::ContactThreatPort, _>(
        BOSS_CONDUCT, "ambition_combat", contact::lower_contact_threats::<InBossConduct>,
    );
    app.init_resource::<ProjectedArtStrikes>();
    app.install_extension_submitted_request::<HeldRayPort, _>(BOSS_CONDUCT, "ambition_combat", || {});
    app.install_extension_request::<StrikePort, _>(
        BOSS_CONDUCT,
        "ambition_combat",
        lower_strikes::<InBossConduct>,
    );
    // The hold adapter writes the capture road's requests: a composition with
    // the port has them, whether or not it ever grabs.
    app.add_message::<crate::capture::CaptureCarryRequested>();
    app.add_message::<crate::capture::CapturePummelRequested>();
    app.add_message::<crate::capture::CaptureThrowRequested>();
    app.install_extension_submitted_request::<BodyHoldPort, _>(BOSS_CONDUCT, "ambition_combat", lower_body_holds);
    app.install_extension_submitted_request::<ambition_combat_port::SlowBodiesPort, _>(
        BOSS_CONDUCT,
        "ambition_combat",
        lower_slows,
    );
    app.install_extension_observation::<BodyAttachmentsPort>(BOSS_CONDUCT, "ambition_combat", body_attachments_of);
}

/// See the port card on `SlowBodiesPort`: each body in the box, in the
/// requester's live room, of any side, slowed from the next body step on.
#[allow(clippy::type_complexity)]
fn lower_slows(
    mut outbox: ResMut<ExtensionOutbox>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    // The footprint, not the level box: a body in turned gravity is turned
    // (LEVEL-BOX-READERS). Every body publishes one.
    mut bodies: Query<(
        Entity,
        &ae::CenteredAabb,
        &mut ambition_characters::actor::BodyCombat,
        Option<&ambition_characters::actor::BodyHealth>,
        Has<crate::death_rules::OutOfPlay>,
        Option<&ae::DepthPlane>,
    )>,
) {
    for submitted in outbox.drain::<ambition_combat_port::SlowBodiesPort>(&BOSS_CONDUCT) {
        let slow = submitted.value;
        let (centre, half) = (ae::Vec2::from(slow.center), ae::Vec2::from(slow.half_extent));
        let room = rooms.of(submitted.scope);
        for (body, footprint, mut combat, health, out_of_play, plane) in &mut bodies {
            if body == submitted.scope
                || rooms.of(body) != room
                || crate::util::body_is_untouchable(health, out_of_play, plane)
            {
                continue;
            }
            let gap = (footprint.center - centre).abs() - (half + footprint.half_size);
            if gap.x < 0.0 && gap.y < 0.0 {
                combat.slow(slow.speed_scale, slow.seconds);
            }
        }
    }
}

/// The named points of `scope`'s body rig, from the pose its hurt parts have:
/// a jaw, a saddle, a grip. See `ambition_combat_port::BodyAttachmentsPort`.
///
/// The art package states each point on a joint and the rig's pose places it
/// (`resolve_body_rig_poses`). This gives each one from the body's position,
/// in the body's local frame, which is the frame a module writes a hold
/// offset in. No value for a body with no rig, or one not posed yet.
fn body_attachments_of(world: &World, scope: Entity) -> Option<BodyAttachments> {
    let rig = world.get::<crate::body_rig::BodyRig>(scope)?;
    let pose = world.get::<crate::body_rig::BodyRigPose>(scope)?;
    let feet = crate::body_rig::rig_feet_from_centre(
        world.get::<crate::body_rig::RigFeetOffset>(scope),
        world.get::<ae::BodyKinematics>(scope),
    );
    let points = pose
        .attachments_from_centre(&rig.0, feet)?
        .map(|(name, at)| BodyAttachment {
            name: name.to_owned(),
            offset: at.into(),
        })
        .collect();
    Some(BodyAttachments { points })
}

pub fn install_for_wielded_use(app: &mut App) {
    app.install_extension_request::<StrikePort, _>(WIELDED_USE, "ambition_combat", lower_strikes::<InWieldedUse>);
}

/// The held damage boxes of one body: the box entities the held-box adapter
/// spawned for it, by entry and slot. The module never sees these entities.
///
/// Rollback state: a rewind must restore which box each slot holds, or the
/// replay spawns a second box. The entity references are mapped
/// (`map.combat.held_damage_boxes`); the checksum reads the slots and
/// generations, not the allocator-local entities.
#[derive(Component, Clone, Debug, Default)]
pub struct HeldDamageBoxes(pub Vec<HeldDamageBoxRecord>);

#[derive(Clone, Debug)]
pub struct HeldDamageBoxRecord {
    /// `provider::module/entry`: slots are per entry.
    pub entry: Arc<str>,
    pub slot: u32,
    pub generation: u32,
    /// The box. It can be gone already: a box that ran out of lifetime is not
    /// spawned again for the same generation.
    pub entity: Entity,
}

impl bevy::ecs::entity::MapEntities for HeldDamageBoxes {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        for record in &mut self.0 {
            record.entity = mapper.get_mapped(record.entity);
        }
    }
}

impl ae::snapshot::SnapshotCursor for HeldDamageBoxes {
    fn encode_cursor(&self, out: &mut Vec<u8>) {
        ae::snapshot::put_u32(out, self.0.len() as u32);
        for record in &self.0 {
            ae::snapshot::put_str(out, &record.entry);
            ae::snapshot::put_u32(out, record.slot);
            ae::snapshot::put_u32(out, record.generation);
        }
    }
}

fn port_launch_direction(direction: ambition_combat_port::Launch) -> Option<crate::strike::HitboxLaunch> {
    use ambition_combat_port::Launch;
    use crate::strike::HitboxLaunch;
    Some(match direction {
        Launch::World(dir) => HitboxLaunch::World(dir.into()),
        Launch::AwayFrom(dir) => HitboxLaunch::AwayFromSource(dir.into()),
        Launch::Ahead(dir) => HitboxLaunch::OwnerLocal(dir.into()),
        Launch::Away | Launch::Side(_) => return None,
    })
}

fn feel(scale: f32, launch: Option<ambition_combat_port::Launch>) -> crate::strike::HitboxKnockback {
    use crate::strike::HitboxKnockback;
    match launch {
        Some(ambition_combat_port::Launch::Side(dir)) => HitboxKnockback::DirectedFeelScale { scale, dir },
        _ => HitboxKnockback::FeelScale(scale),
    }
}

fn prepare_strike(
    submitted: ambition_extension_host::Submitted<ambition_combat_port::Strike>,
    places: &crate::place::WhereReads,
    kin: Option<&ae::BodyKinematics>,
    playback: Option<&crate::moveset::MovePlayback>,
) -> Result<PreparedStrike, &'static str> {
    use ambition_combat_port::{Knockback, Shape, Where};
    use crate::strike::{HitboxAnchor, HitboxKnockback, StrikeOrigin};

    let h = submitted.value;
    let own = playback.filter(|p| Some(p.instance) == submitted.occurrence);
    let facing = own.map(|p| p.facing).or_else(|| kin.map(|k| k.facing)).unwrap_or(1.0).signum();
    let point = |at| places.point(submitted.scope, at, Some(facing));
    let start = point(&h.at)?;
    let (center, half, radius) = match &h.shape {
        Shape::Box(size) => (start, ae::Vec2::from(*size) * 0.5, None),
        Shape::Circle(radius) => (start, ae::Vec2::splat(*radius), Some(*radius)),
        Shape::Span { to, width } => {
            let end = point(to)?;
            ((start + end) * 0.5, ((end - start).abs() + ae::Vec2::splat(*width)) * 0.5, None)
        }
    };
    if !half.is_finite() || half.min_element() <= 0.0 || !h.seconds.is_finite() || h.seconds < 0.0 {
        return Err("a strike needs positive dimensions and a nonnegative duration");
    }
    let (anchor, half_extent, shape) = if matches!(h.at, Where::World(_)) {
        (HitboxAnchor::World { center }, half, radius.map(|radius| ae::VolumeShape::Circle { radius }))
    } else {
        let kin = kin.ok_or("a relative strike needs a body")?;
        let (offset, size, shape) = canonical_strike_shape(kin, center, half, radius)
            .map_err(|_| "invalid body material")?;
        (HitboxAnchor::FollowOwner { local_offset: offset }, size, shape)
    };
    let knockback = match h.knockback {
        Knockback::Feel(scale) => {
            if !crate::strike::plausible_feel_scale(scale) {
                return Err("this is a multiple of a normal hit, not a speed");
            }
            feel(scale, Some(h.launch))
        }
        Knockback::Speed { speed, growth } => HitboxKnockback::LaunchSpeed { base: speed, growth },
    };
    Ok(PreparedStrike {
        scope: submitted.scope, entry: submitted.entry, slot: h.slot,
        generation: h.generation, center, half_extent, shape, anchor,
        damage: h.damage, knockback, launch_dir: Some(h.launch),
        lifetime_s: h.seconds, name: h.name, sound: h.sound, facing,
        depicted: h.shown_by_body || own.is_some_and(|p| p.spec.beats.is_some()),
        origin: StrikeOrigin::of_occurrence(submitted.occurrence),
        ray: None, jump: None, damage_types: Default::default(),
    })
}

/// All requests use the same hit history and publication path.
struct PreparedStrike {
    scope: Entity,
    entry: Arc<str>,
    slot: Option<u32>,
    generation: u32,
    anchor: crate::strike::HitboxAnchor,
    depicted: bool,
    name: Option<String>,
    sound: Option<String>,
    facing: f32,
    origin: crate::strike::StrikeOrigin,
    center: ae::Vec2,
    half_extent: ae::Vec2,
    shape: Option<ae::VolumeShape>,
    ray: Option<crate::strike::RayStrike>,
    jump: Option<ambition_combat_port::ray::RayJump>,
    damage: i32,
    damage_types: crate::damage_types::DamageTypes,
    knockback: crate::strike::HitboxKnockback,
    launch_dir: Option<ambition_combat_port::Launch>,
    lifetime_s: f32,
}

/// World shapes prepared by the frame owner during the conductor's lowering.
/// The held-strike adapter takes them in the same phase, hitstop or not, so
/// the buffer is empty at every tick's end.
#[derive(Resource, Default)]
pub struct ProjectedArtStrikes(Vec<PreparedStrike>);

impl ProjectedArtStrikes {
    pub fn push(
        &mut self,
        request: ambition_extension_host::Submitted<ambition_combat_port::HeldArtStrike>,
        volume: ae::CombatVolume,
    ) {
        let bounds = volume.bounds();
        let center = bounds.center();
        let half_extent = bounds.half_size();
        let shape = match volume {
            ae::CombatVolume::Aabb(_) => ae::VolumeShape::box_half(half_extent),
            ae::CombatVolume::Convex { points, .. } => ae::VolumeShape::Convex {
                points: points.into_iter().map(|p| p - center).collect(),
            },
            _ => return,
        };
        self.0.push(PreparedStrike {
            scope: request.scope, entry: request.entry, slot: Some(request.value.slot),
            facing: 1.0, name: None, sound: None, depicted: true, origin: crate::strike::StrikeOrigin::Independent,
            anchor: crate::strike::HitboxAnchor::World { center },
            generation: request.value.generation, center, half_extent, shape: Some(shape),
            damage: request.value.damage, knockback: feel(request.value.knockback, None), lifetime_s: 0.08,
            ray: None, jump: None, damage_types: Default::default(), launch_dir: None,
        });
    }
}

/// Where `ray`, asked for by `owner`, goes: from `origin` along its direction
/// to the first wall, `width` wide, through the pairs it enters as far as the
/// body's portal policy lets a volume go, as a volume from its start (so the
/// pairs cut it where it goes through them). `None`: no direction.
#[allow(clippy::too_many_arguments)]
fn cast_ray(
    ray: &HeldRay,
    origin: ae::Vec2,
    width: f32,
    walls: Option<&ae::World>,
    passages: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
    owner: Entity,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
) -> Option<(ae::Vec2, crate::strike::RayStrike, ae::VolumeShape)> {
    let toward = ae::Vec2::from(ray.toward);
    if !origin.is_finite() || !toward.is_finite() || !ray.reach.is_finite()
        || !width.is_finite() || ray.reach <= 0.0 || width <= 0.0 { return None; }
    let dir = toward.as_dvec2().normalize_or_zero().as_vec2();
    if dir == ae::Vec2::ZERO { return None; }
    let reach = ray.reach;
    let length = match walls {
        Some(walls) => {
            let (links, budget) = match passages {
                Some(p) => (p.links_in(room), p.budget_for(Some(owner), room).into()),
                None => (&[][..], ae::frame::thread::PieceBudget::SINGLE_HOP.into()),
            };
            match ae::cast::trace_through_apertures(
                walls, links, ae::cast::PortalRay { origin, direction: dir, reach, width }, false, budget,
            ) {
                Ok(trace) => trace.distance,
                Err(refusal) => {
                    trace!(?owner, ?refusal, "ray refused before publication");
                    return None;
                }
            }
        }
        None => reach,
    };
    if length <= 0.0 { return None; }
    let strike = crate::strike::RayStrike { dir, length, width, look: Arc::from(ray.look.as_str()) };
    let shape = strike.shape();
    if let Some(passages) = passages {
        let volume = shape.place_at(origin, 1.0, ae::Vec2::Y);
        if let Err(refusal) = passages.world_pieces(
            &volume, Some(owner), origin, room,
        ) {
            trace!(?owner, ?refusal, "ray material refused before publication");
            return None;
        }
    }
    Some((origin, strike, shape))
}

/// See the port cards on `StrikePort` and `HeldRayPort`: release what
/// was not asked for this tick, move what is held and asked again, then spawn
/// what is asked for and not held. A ray is a held volume like a box, cast
/// again each tick it is asked for.
#[allow(clippy::too_many_arguments)]
fn lower_strikes<P: LowersIn>(
    mut commands: Commands,
    mut damage_boxes: crate::damage_box::DamageBoxSpawner,
    mut outbox: ResMut<ExtensionOutbox>,
    admitted: Res<AdmittedExtensions>,
    time: Option<Res<ambition_time::WorldTime>>,
    playback: Query<&crate::moveset::MovePlayback>,
    mut holders: Query<(Entity, &mut HeldDamageBoxes)>,
    mut hitboxes: Query<(&mut crate::strike::Hitbox, &mut crate::strike::HitboxLifetime, Option<&mut crate::strike::RayStrike>)>,
    factions: Query<(
        &ActorFaction,
        Option<&ambition_characters::control::DrivingParticipant>,
    )>,
    bodies: Query<(&ae::BodyKinematics, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    passages: Option<Res<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
    places: crate::place::WhereReads,
    projected_art: Option<ResMut<ProjectedArtStrikes>>,
) {
    let boxes = outbox.drain::<StrikePort>(&P::PHASE);
    let rays = outbox.drain::<HeldRayPort>(&P::PHASE);
    // Taken with the outbox's asks, so a hitstop drops them as it drops those:
    // the buffer holds nothing between ticks, which a rewind relies on.
    let projected = match projected_art {
        Some(mut projected) if P::PHASE == BOSS_CONDUCT => std::mem::take(&mut projected.0),
        _ => Vec::new(),
    };
    // Keep the hit history through hitstop. The next gameplay step renews or releases the box.
    if time.as_ref().is_some_and(|time| time.sim_dt() <= 0.0) {
        return;
    }
    if boxes.is_empty() && projected.is_empty() && rays.is_empty() && holders.is_empty() {
        return;
    }
    let mut asked = Vec::with_capacity(boxes.len() + projected.len() + rays.len());
    for submitted in boxes {
        let scope = submitted.scope;
        let entry = submitted.entry.clone();
        match prepare_strike(submitted, &places, bodies.get(scope).ok().map(|pair| pair.0), playback.get(scope).ok()) {
            Ok(strike) => asked.push(strike),
            Err(reason) => warn!("extension entry {entry} refused strike: {reason}"),
        }
    }
    asked.extend(projected);
    for mut s in rays {
        if s.value.jump.is_some_and(|jump| !jump.is_valid()) {
            warn!("extension entry {} requested invalid ray jump settings", s.entry);
            continue;
        }
        let room = bodies.get(s.scope).ok().and_then(|(_, room)| room);
        let walls = collision.room(room).and_then(|room| room.solids());
        let Some((origin, ray, shape)) = places.position_and_width(s.scope, &s.value.from, None).ok().and_then(|(origin, width)| {
            let width = width.unwrap_or(s.value.width);
            cast_ray(&s.value, origin, width, walls.as_deref(), passages.as_deref(), s.scope, room.map(|r| r.0))
        }) else {
            trace!("extension entry {} ray from {:?} refused before publication", s.entry, s.scope);
            continue;
        };
        let damage_types = match crate::damage_types::DamageTypes::from_names(std::mem::take(&mut s.value.damage_types)) {
            Ok(types) => types,
            Err(name) => {
                warn!("extension entry {} named an invalid damage type {:?}", s.entry, name);
                continue;
            }
        };
        asked.push(PreparedStrike {
            scope: s.scope,
            entry: s.entry.clone(),
            slot: Some(s.value.slot),
            facing: 1.0, name: None, sound: None, depicted: false, origin: crate::strike::StrikeOrigin::Independent,
            anchor: crate::strike::HitboxAnchor::World { center: origin },
            generation: s.value.generation,
            center: origin,
            half_extent: shape_half(&shape),
            shape: Some(shape),
            ray: Some(ray),
            jump: s.value.jump.filter(|jump| jump.chance > 0.0),
            damage: s.value.damage,
            damage_types,
            knockback: feel(s.value.knockback, s.value.launch_dir),
            launch_dir: s.value.launch_dir,
            lifetime_s: s.value.lifetime_s,
        });
    }
    // Only this phase's entries' boxes: the other phase's adapter releases
    // its own.
    let is_asked = |owner: Entity, r: &HeldDamageBoxRecord| {
        admitted.0.entry_named(&r.entry).is_some_and(|entry| entry.descriptor.phase != P::PHASE)
            || asked.iter().any(|s| {
                s.scope == owner && *s.entry == *r.entry && s.slot == Some(r.slot) && s.generation == r.generation
            })
    };
    for (owner, mut held) in &mut holders {
        if held.0.iter().all(|r| is_asked(owner, r)) {
            continue;
        }
        held.0.retain(|r| {
            let keep = is_asked(owner, r);
            if !keep {
                if let Ok(mut e) = commands.get_entity(r.entity) {
                    e.try_despawn();
                }
            }
            keep
        });
    }

    // New boxes, per owner, in submit order. An owner that holds nothing yet
    // gets the component with them.
    let mut new: Vec<(Entity, Vec<HeldDamageBoxRecord>)> = Vec::new();
    for s in &asked {
        let duration = if s.slot.is_some() && s.lifetime_s == 0.0 {
            // A renewed slot must survive this tick's lifetime pass. If its owner
            // leaves play, the lease still expires on the next gameplay step.
            time.as_ref().map_or(1.0 / 60.0, |clock| clock.sim_dt()) * 2.0
        } else {
            s.lifetime_s
        };
        let held = holders.get(s.scope).ok().map(|(_, h)| h);
        let pending = new.iter().find(|(o, _)| *o == s.scope).map(|(_, r)| r);
        let is_held = held
            .into_iter()
            .flat_map(|h| h.0.iter())
            .chain(pending.into_iter().flatten())
            .any(|r| *r.entry == *s.entry && Some(r.slot) == s.slot && r.generation == s.generation);
        if is_held {
            // Held: it follows its submitted centre (version 2), and a ray
            // its new cast.
            let entity = held
                .into_iter()
                .flat_map(|h| h.0.iter())
                .find(|r| *r.entry == *s.entry && Some(r.slot) == s.slot && r.generation == s.generation)
                .map(|r| r.entity);
            if let Some((mut hitbox, mut lifetime, ray)) = entity.and_then(|e| hitboxes.get_mut(e).ok()) {
                // Renew the lease without replacing the strike's hit memory.
                lifetime.remaining_s = duration;
                hitbox.anchor = s.anchor;
                hitbox.facing = s.facing;
                hitbox.launch_dir = s.launch_dir.and_then(port_launch_direction);
                hitbox.knockback = s.knockback;
                hitbox.damage = s.damage;
                hitbox.shape = s.shape.clone();
                hitbox.half_extent = s.half_extent;
                if let (Some(mut held_ray), Some(cast)) = (ray, &s.ray) {
                    *held_ray = cast.clone();
                }
            }
            continue;
        }
        // ⛔ SUBMITTED IS NOT APPLIED: a body with no faction cannot say whom
        // its box hurts.
        let Ok((authored, driver)) = factions.get(s.scope) else {
            warn!(
                "extension entry {} asked for a strike for {:?}, which has no faction; refused",
                s.entry, s.scope
            );
            continue;
        };
        let faction = crate::targeting::effective_faction(*authored, driver);
        let Some(mut born) = damage_boxes.spawn(
            s.scope,
            s.scope,
            crate::hit_side_from_actor_faction(faction),
            s.center,
            crate::strike::DamageBox {
                cause: crate::events::HitSource::Melee,
                move_instance: match s.origin {
                    crate::strike::StrikeOrigin::Move(instance) => Some(instance),
                    crate::strike::StrikeOrigin::Independent => None,
                },
                half_extent: s.half_extent,
                shape: s.shape.clone(),
                damage: s.damage,
                knockback: s.knockback,
                lifetime_s: duration,
                name: None,
            },
        ) else { continue; };
        let anchor = s.anchor;
        let facing = s.facing;
        let launch = s.launch_dir.and_then(port_launch_direction);
        let sound = s.sound.as_deref().map(ambition_sfx::SfxId::new);
        let note = playback.get(s.scope).ok()
            .filter(|p| s.origin == crate::strike::StrikeOrigin::Move(p.instance) && p.spec.beats.is_some())
            .and_then(|p| p.nearest_strike()).cloned();
        born.entry::<crate::strike::Hitbox>().and_modify(move |mut hit| {
            hit.anchor = anchor;
            hit.facing = facing;
            hit.launch_dir = launch;
            hit.strike_sfx = sound;
            if let Some(note) = note {
                hit.reaction = note.reaction;
                hit.knockback = crate::moveset::strike_volume::volume_knockback(&note, 1.0);
                hit.launch_dir = crate::moveset::strike_volume::volume_launch(&note);
            }
        });
        if let Some(name) = &s.name {
            born.insert(Name::new(name.clone()));
        }
        if s.depicted {
            born.insert(crate::strike::DepictedByOwner);
        }
        if let Some(ray) = &s.ray {
            born.insert(ray.clone());
            let follow_up = s.jump.map(|jump| crate::hit_origin::RayJumpOnDamage {
                jump, width: ray.width, look: ray.look.clone(),
            });
            let damage_types = s.damage_types.clone();
            born.entry::<crate::HitOrigin>().and_modify(move |mut origin| {
                origin.damage_types = damage_types;
                origin.ray_jump = follow_up;
            });
        }
        let entity = born.id();
        let Some(slot) = s.slot else { continue };
        let record = HeldDamageBoxRecord {
            entry: s.entry.clone(),
            slot,
            generation: s.generation,
            entity,
        };
        match new.iter_mut().find(|(o, _)| *o == s.scope) {
            Some((_, records)) => records.push(record),
            None => new.push((s.scope, vec![record])),
        }
    }
    for (owner, records) in new {
        // A same-slot box of another generation was released above.
        if let Ok((_, mut held)) = holders.get_mut(owner) {
            held.0.extend(records);
        } else {
            commands.entity(owner).insert(HeldDamageBoxes(records));
        }
    }
}

/// The half extent of a shape's bounds about its origin: what a box of the
/// shape reports where a reader wants a box.
fn shape_half(shape: &ae::VolumeShape) -> ae::Vec2 {
    let bounds = shape.place_at(ae::Vec2::ZERO, 1.0, ae::Vec2::new(0.0, 1.0)).bounds();
    bounds.max.abs().max(bounds.min.abs())
}

/// Convert a world-space request into material that follows its source body.
fn canonical_strike_shape(
    kin: &ae::BodyKinematics,
    center: ae::Vec2, half: ae::Vec2, radius: Option<f32>,
) -> Result<(ae::Vec2, ae::Vec2, Option<ae::VolumeShape>), ae::frame::NumericFault> {
    let world = match radius {
        Some(radius) => ae::CombatVolume::Circle { center, radius },
        None => ae::CombatVolume::aabb(ae::Aabb::new(center, half)),
    };
    let canonical = ae::frame::thread::map_volume(&world, &kin.material_map()?.inverse()?)?;
    Ok(match canonical {
        ae::CombatVolume::Aabb(bounds) => (bounds.center(), bounds.half_size(), None),
        ae::CombatVolume::Circle { center, radius } => (center, ae::Vec2::splat(radius), Some(ae::VolumeShape::Circle { radius })),
        ae::CombatVolume::Convex { points, bounds } => (ae::Vec2::ZERO, bounds.half_size(), Some(ae::VolumeShape::Convex { points })),
        ae::CombatVolume::Obb { center, half, rotation } => (center, half, Some(ae::VolumeShape::Obb { half, angle: rotation })),
    })
}

/// The reach volume of a seize in world space: its centre and its half.
///
/// `reach_offset` and `reach_half` are on the captor's own axes (`+x` the way
/// it faces, `+y` toward its feet), the frame the port card states for every
/// geometry of a hold. They are lowered as a body-local volume of a move is:
/// mirror by the facing, then turn into the frame whose DOWN is `down`.
fn seize_reach(
    captor: &ae::BodyKinematics,
    down: ae::Vec2,
    reach_offset: ae::Vec2,
    reach_half: ae::Vec2,
) -> (ae::Vec2, ae::Vec2) {
    let frame = ae::AccelerationFrame::new(down);
    let facing = if captor.facing < 0.0 { -1.0 } else { 1.0 };
    let centre = captor.pos + frame.to_world(ae::Vec2::new(reach_offset.x * facing, reach_offset.y));
    (centre, frame.to_world_half(reach_half))
}

/// A module's hold on another body: the engine's capture relation
/// (`crate::capture`), the same grant, carry, pummel, throw and release a
/// fighter's grab uses. See `ambition_combat_port::BodyHoldPort`.
///
/// A seize reaches like a grab (one victim, the nearest to the reach's
/// centre, ties by `SimId`; never a body already held or holding, a corpse,
/// an intangible body, a body in another live room, or one its damage does
/// not land on) without a grab's two FIGHTER requirements: the captor need
/// not stand on the floor (a boss's pose is its module's), and the victim
/// need not carry a fighter's surface state (the Ambition player does not).
/// A victim in hitstun is not seized: the capture road releases a captive
/// that reacts to a hit (`release_interrupted_captures`), so it would be let
/// go on the tick it was caught.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
/// The attachment of `captor`'s body rig that a hold names, as the capture
/// relation keeps it (`CapturedBy::hold_point`). `Ok(None)`: the hold
/// names no point. `Err`: it names a point this body's rig does not state (or
/// the body has no rig), and the hold is refused: a held body at the wrong
/// point is worse than no hold.
fn hold_point(
    rigs: &Query<&crate::body_rig::BodyRig>,
    captor: Entity,
    hold_at: Option<&str>,
) -> Result<Option<crate::capture::HoldPoint>, ()> {
    let Some(name) = hold_at else {
        return Ok(None);
    };
    rigs.get(captor).ok().and_then(|rig| crate::capture::HoldPoint::of(&rig.0, name)).map(Some).ok_or(())
}

fn lower_body_holds(
    mut commands: Commands,
    mut outbox: ResMut<ExtensionOutbox>,
    captors: Query<(
        &ae::BodyKinematics,
        &ActorFaction,
        Option<&ambition_characters::control::DrivingParticipant>,
        Option<&crate::targeting::MatchTeam>,
        Option<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    )>,
    rigs: Query<&crate::body_rig::BodyRig>,
    mut target_state: ParamSet<(
        Query<crate::hitbox::StrikeVictim, Without<ambition_characters::control::ControlHolds>>,
        Query<&mut ae::BodyGroundState>,
    )>,
    captives: Query<(Entity, &crate::capture::CapturedBy)>,
    combat: Query<&ambition_characters::actor::BodyCombat>,
    identities: Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    mut playbacks: Query<&mut crate::moveset::MovePlayback>,

    mut holds: Query<&mut ambition_characters::control::ControlHolds>,
    mut carries: MessageWriter<crate::capture::CaptureCarryRequested>,
    mut pummels: MessageWriter<crate::capture::CapturePummelRequested>,
    mut throws: MessageWriter<crate::capture::CaptureThrowRequested>,
    tuning: crate::rules::CombatTuningOf,
) {
    // The structural law every capture ingress shares: committed holds at both
    // ends, then each seize this drain admits. A captured body seizes nobody
    // and a captor is seized by nobody.
    let mut occupancy = crate::capture::CaptureOccupancy::committed(&captives);
    let submitted = outbox.drain::<BodyHoldPort>(&BOSS_CONDUCT);

    // Each seize is resolved against the settled state, then admitted in the
    // declared priority, so delivery order cannot select a winner and a
    // refused seize does nothing to its victim.
    struct Seize {
        captor: Entity,
        victim: Entity,
        hold_offset: ae::Vec2,
        hold_point: Option<crate::capture::HoldPoint>,
        hold_s: f32,
    }
    let mut proposals: Vec<Seize> = Vec::new();
    for s in &submitted {
        let BodyHold::Seize { reach_offset, reach_half, ref hold_at, hold_offset, hold_s } = s.value else {
            continue;
        };
        let captor = s.scope;
        if !occupancy.is_free(captor) {
            continue;
        }
        let Ok(hold_point) = hold_point(&rigs, captor, hold_at.as_deref()) else {
            warn!(
                "extension entry {} asked to seize at `{}`, a point the body rig of {captor:?} does not state; refused",
                s.entry,
                hold_at.as_deref().unwrap_or_default()
            );
            continue;
        };
        let Ok((kin, faction, driver, team, captor_frame)) = captors.get(captor) else {
            warn!("extension entry {} asked {:?}, which is no body, to seize; refused", s.entry, captor);
            continue;
        };
        let room = tuning.room_of(captor);
        let friendly_fire = tuning.in_room(room).unwrap_or_default().damage_policy();
        // The reach is a box on the captor's own axes, as the hold point is
        // (`constrain_captives`): mirror by its facing, then turn into its
        // frame. A captor under sideways gravity reaches along its own floor,
        // and its box lies along it.
        let (centre, half) = seize_reach(
            kin,
            captor_frame.map_or(ae::DEFAULT_GRAVITY_DIR, |frame| frame.down()),
            ae::Vec2::from(reach_offset),
            ae::Vec2::from(reach_half),
        );
        let reach = ae::CenteredAabb::new(centre, half).aabb();
        let mut candidates: Vec<(f32, &ambition_platformer2d_shared_tangle::sim_id::SimId, Entity)> = Vec::new();
        for victim in &target_state.p0() {
            if victim.entity == captor || !occupancy.is_free(victim.entity) || tuning.room_of(victim.entity) != room {
                continue;
            }
            if victim.is_corpse() || victim.is_intangible() {
                continue;
            }
            if combat.get(victim.entity).is_ok_and(|c| c.is_knocked()) {
                continue;
            }
            if !crate::targeting::damage_lands_between(
                tuning.relations(),
                crate::targeting::Combatant { faction: *faction, driver, team },
                crate::targeting::Combatant {
                    faction: *victim.faction,
                    driver: victim.driver,
                    team: victim.team,
                },
                friendly_fire,
                None,
                victim.entity,
            ) {
                continue;
            }
            let body = victim.aabb.aabb();
            if !bevy::math::bounding::IntersectsVolume::intersects(&reach, &body) {
                continue;
            }
            let Ok(id) = identities.get(victim.entity) else {
                continue;
            };
            candidates.push((ae::AabbExt::center(body).distance_squared(centre), id, victim.entity));
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1)));
        let Some(&(_, _, victim)) = candidates.first() else {
            continue;
        };
        proposals.push(Seize { captor, victim, hold_offset: ae::Vec2::from(hold_offset), hold_point, hold_s });
    }
    crate::capture::sort_by_capture_priority(&mut proposals, |seize| (seize.captor, seize.victim), &identities);
    // Each hold this drain granted, captor to victim.
    let mut admitted: std::collections::BTreeMap<Entity, Entity> = std::collections::BTreeMap::new();
    for seize in proposals {
        if !occupancy.admit(seize.captor, seize.victim) {
            continue;
        }
        admitted.insert(seize.captor, seize.victim);
        crate::capture::systems::begin_capture(
            &mut commands,
            seize.captor,
            seize.victim,
            seize.hold_offset,
            seize.hold_point,
            seize.hold_s,
            crate::capture::systems::CaptiveMoveEnd::AtGrant(playbacks.get_mut(seize.victim).ok()),
            false,
        );
    }

    // The holds a release or a throw in this drain ended (REL5): a later verb
    // for one is a no-op, though its relation is still committed.
    let mut ended: std::collections::BTreeSet<Entity> = std::collections::BTreeSet::new();
    for s in submitted {
        let captor = s.scope;
        // A hold this drain admitted is held for the verbs after it, though
        // its relation is not inserted yet.
        let held = crate::capture::captive_of(captor, &captives)
            .or_else(|| admitted.get(&captor).copied())
            .filter(|_| !ended.contains(&captor));
        match s.value {
            BodyHold::Seize { .. } => {}
            BodyHold::Carry { hold_at, hold_offset } => {
                if held.is_none() {
                    continue;
                }
                let Ok(hold_point) = hold_point(&rigs, captor, hold_at.as_deref()) else {
                    warn!(
                        "extension entry {} asked to carry at `{}`, a point the body rig of {captor:?} does not state; refused",
                        s.entry,
                        hold_at.as_deref().unwrap_or_default()
                    );
                    continue;
                };
                carries.write(crate::capture::CaptureCarryRequested {
                    roll_degrees: 0.0,
                    captor,
                    hold_offset: ae::Vec2::from(hold_offset),
                    hold_point,
                });
            }
            BodyHold::Pummel { damage } => {
                if held.is_some() {
                    pummels.write(crate::capture::CapturePummelRequested {
                        captor,
                        damage,
                        move_instance: None,
                    });
                }
            }
            BodyHold::Throw { damage, knockback, growth, launch_dir } => {
                if held.is_some() {
                    ended.insert(captor);
                    throws.write(crate::capture::CaptureThrowRequested {
                        captor,
                        damage,
                        knockback,
                        knockback_growth: growth,
                        launch_dir: ae::Vec2::from(launch_dir),
                        move_instance: None,
                    });
                }
            }
            BodyHold::Release => {
                let Some(victim) = held else { continue };
                ended.insert(captor);
                if crate::capture::captive_of(captor, &captives) == Some(victim) {
                    crate::capture::systems::release_capture(
                        &mut commands,
                        victim,
                        target_state.p1().get_mut(victim).ok().as_deref_mut(),
                        holds.get_mut(victim).ok().as_deref_mut(),
                    );
                } else {
                    // Granted by this drain: its relation and control claim
                    // are queued, so the release waits for them.
                    crate::capture::systems::release_capture_when_applied(&mut commands, captor, victim);
                }
            }
        }
    }
}

pub mod blast;
pub mod contact;
pub mod intent;
pub mod reaction;
pub mod special;
pub mod status;
pub mod surroundings;
pub mod targets;
pub mod body_query;
pub mod think;
pub use contact::install_for_body_contact;
pub use reaction::install_for_hit_reaction;
pub use special::{install_for_specials, ChangeForm, ChangeFormPort};
pub use think::install_for_actor_think;

#[cfg(test)]
mod tests;
