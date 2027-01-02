//! The combat domain's extension request adapters.
//!
//! The damage box spawner gives each strike the effective faction of its owner.
//! A slot keeps one hit history until the request stops or changes generation.

use std::sync::Arc;

use ambition_combat_port::{
    BodyHold, BodyHoldPort,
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
    install_holds::<InTechniqueExecution>(app);
    install_holds::<ambition_extension_host::InActorThink>(app);
    afflict::install::<ambition_extension_host::InBodyContact>(app);
    afflict::install::<ambition_extension_host::InActorThink>(app);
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
    afflict::install::<ambition_extension_host::InBossConduct>(app);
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
    install_holds::<InBossConduct>(app);
}

pub fn install_for_wielded_use(app: &mut App) {
    afflict::install::<ambition_extension_host::InWieldedUse>(app);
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
    } else if let (Where::Ahead([x, y]), Shape::Box(_) | Shape::Circle(_)) = (&h.at, &h.shape) {
        // An attack in body axes turns with the material, even in unchanged gravity.
        let local_offset = ae::Vec2::new(x * facing, *y);
        (HitboxAnchor::FollowOwner { local_offset }, half, radius.map(|radius| ae::VolumeShape::Circle { radius }))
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

mod holds;
use holds::install_holds;
#[cfg(test)]
use holds::lower_body_holds;

mod afflict;
pub mod blast;
mod body_now;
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
