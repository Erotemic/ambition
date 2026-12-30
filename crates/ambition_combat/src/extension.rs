//! The combat domain's extension request adapters.
//!
//! A module's damage box enters the effect executor's one road
//! (`DamageBoxRequest` → combat materialization). A module's HELD damage box is an
//! entity this adapter spawns, keeps while the module asks for it, and
//! despawns ([`HeldDamageBoxes`]). Each box is owned by the body the
//! invocation ran for and is on that body's EFFECTIVE faction
//! (`targeting::effective_faction`: a driven body fights as the player). See
//! the port cards on `ambition_combat_port`.

use std::sync::Arc;

use ambition_combat_port::{
    BodyAttachment, BodyAttachments, BodyAttachmentsPort, BodyHold, BodyHoldPort, DamageBoxPort, HeldDamageBoxPort,
    HeldRay, HeldRayPort, RidingHitboxPort, RidingKnockback, StrikePort,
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
    app.install_extension_submitted_request::<DamageBoxPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_combat",
        lower_damage_boxes::<InTechniqueExecution>,
    );
    // A ray is lowered with the held damage boxes (one record set): its own
    // install only offers the port.
    app.install_extension_submitted_request::<HeldRayPort, _>(TECHNIQUE_EXECUTION, "ambition_combat", || {});
    app.install_extension_request::<HeldDamageBoxPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_combat",
        lower_held_damage_boxes::<InTechniqueExecution>,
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
    app.install_extension_request::<HeldDamageBoxPort, _>(
        BOSS_CONDUCT,
        "ambition_combat",
        lower_held_damage_boxes::<InBossConduct>,
    );
    app.install_extension_submitted_request::<RidingHitboxPort, _>(BOSS_CONDUCT, "ambition_combat", lower_riding_hitboxes);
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

/// Install the damage box port and the strike port in `wielded_use` (a held
/// item's use), before the effect executor and the hit resolution, as in
/// `technique_execution`.
pub fn install_for_wielded_use(app: &mut App) {
    app.add_message::<crate::damage_box::DamageBoxRequest>();
    app.install_extension_submitted_request::<DamageBoxPort, _>(
        WIELDED_USE,
        "ambition_combat",
        lower_damage_boxes::<InWieldedUse>,
    );
    app.install_extension_submitted_request::<StrikePort, _>(WIELDED_USE, "ambition_combat", lower_strikes);
}

/// One hit, this tick, by the body, on what is in the volume. The body is the
/// attacker, so the hit resolution reads its side.
fn lower_strikes(
    mut outbox: ResMut<ExtensionOutbox>,
    mut effects: crate::damage_box::DamageBoxWriter,
    bodies: Query<(&ae::BodyKinematics, &ActorFaction, Option<&ambition_characters::control::DrivingParticipant>)>,
) {
    use ambition_combat_port::{Place, StrikeVolume};
    for submitted in outbox.drain::<StrikePort>(&WIELDED_USE) {
        let strike = submitted.value;
        let Ok((kin, faction, driver)) = bodies.get(submitted.scope) else {
            warn!("extension entry {} asked for a strike from a body without position or faction; refused", submitted.entry);
            continue;
        };
        let at = |place: Place| ae::Vec2::from(place.resolve([kin.pos.x, kin.pos.y]));
        let (center, half_extent, shape) = match strike.volume {
            StrikeVolume::Circle { at: place, radius } => (
                at(place), ae::Vec2::splat(radius), Some(ae::VolumeShape::Circle { radius }),
            ),
            StrikeVolume::Span { from, to, pad } => {
                let (from, to) = (at(from), at(to));
                let half = (to - from).abs() * 0.5 + ae::Vec2::splat(pad * 0.5);
                ((from + to) * 0.5, half, None)
            }
        };
        let faction = crate::targeting::effective_faction(*faction, driver);
        effects.write(
            submitted.scope,
            submitted.scope,
            crate::hit_side_from_actor_faction(faction),
            center,
            crate::strike::DamageBox {
                cause: crate::events::HitSource::Melee,
                move_instance: None,
                half_extent,
                shape,
                damage: strike.damage,
                knockback: strike.knockback.map_or(crate::strike::HitboxKnockback::FeelScale(1.0), |k| {
                    crate::strike::HitboxKnockback::DirectedFeelScale { scale: k.feel_scale, dir: k.dir }
                }),
                lifetime_s: 0.0,
                name: None,
            },
        );
    }
}

fn lower_damage_boxes<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut effects: crate::damage_box::DamageBoxWriter,
    factions: Query<(
        &ActorFaction,
        Option<&ambition_characters::control::DrivingParticipant>,
    )>,
) {
    for submitted in outbox.drain::<DamageBoxPort>(&L::PHASE) {
        // ⛔ SUBMITTED IS NOT APPLIED. A body with no faction cannot say whom
        // its box hurts, and the module may not say it either.
        let Ok((authored, driver)) = factions.get(submitted.scope) else {
            warn!(
                "extension entry {} asked for a damage box for {:?}, which has no faction; refused",
                submitted.entry, submitted.scope
            );
            continue;
        };
        let faction = crate::targeting::effective_faction(*authored, driver);
        let b = submitted.value;
        effects.write(submitted.scope, submitted.scope, crate::hit_side_from_actor_faction(faction), ae::Vec2::from(b.center), crate::strike::DamageBox {
                cause: crate::events::HitSource::Melee,
                move_instance: None,
                half_extent: ae::Vec2::from(b.half_extent),
                damage: b.damage,
                knockback: crate::strike::HitboxKnockback::FeelScale(b.knockback),
                lifetime_s: b.lifetime_s,
                name: None,
                shape: None,
            });
    }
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

fn port_launch_direction(direction: ambition_combat_port::LaunchDirection) -> crate::strike::HitboxLaunch {
    match direction {
        ambition_combat_port::LaunchDirection::World(dir) => crate::strike::HitboxLaunch::World(ae::Vec2::from(dir)),
        ambition_combat_port::LaunchDirection::AwayFromSource(dir) => crate::strike::HitboxLaunch::AwayFromSource(ae::Vec2::from(dir)),
    }
}

/// One held volume a module asked for this tick: a box, or a ray cast now.
struct AskedHeld {
    scope: Entity,
    entry: Arc<str>,
    slot: u32,
    generation: u32,
    center: ae::Vec2,
    half_extent: ae::Vec2,
    shape: Option<ae::VolumeShape>,
    ray: Option<crate::strike::RayStrike>,
    jump: Option<ambition_combat_port::ray::RayJump>,
    damage: i32,
    damage_types: crate::damage_types::DamageTypes,
    knockback: f32,
    launch_dir: Option<ambition_combat_port::LaunchDirection>,
    lifetime_s: f32,
}

/// World shapes prepared by the frame owner during the conductor's lowering.
/// The held-strike adapter takes them in the same phase, hitstop or not, so
/// the buffer is empty at every tick's end.
#[derive(Resource, Default)]
pub struct ProjectedArtStrikes(Vec<AskedHeld>);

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
        self.0.push(AskedHeld {
            scope: request.scope, entry: request.entry, slot: request.value.slot,
            generation: request.value.generation, center, half_extent, shape: Some(shape),
            damage: request.value.damage, knockback: request.value.knockback, lifetime_s: 0.08,
            ray: None, jump: None, damage_types: Default::default(), launch_dir: None,
        });
    }
}

/// Where `ray`, asked for by `owner` (with kinematics `body`), starts and how
/// wide it is. A ray from a part its art draws leaves the whole part, at the
/// named landmark ([`ambition_combat_port::PartSpot`]). Its part box gives
/// the width, or the request gives it when no box is published. A missing
/// point or a point that cannot map refuses the ray.
fn ray_start(
    ray: &HeldRay,
    owner: Entity,
    body: Option<&ae::BodyKinematics>,
    landmarks: &crate::body_landmarks::BodyLandmarks,
) -> Option<(ae::Vec2, f32)> {
    use ambition_combat_port::{ArtPart, Spot};
    match &ray.from {
        Spot::World(at) => Some((ae::Vec2::from(*at), ray.width)),
        Spot::Body(offset) => Some((body?.pos + ae::Vec2::from(*offset), ray.width)),
        Spot::Part(spot) => {
            let kin = body?;
            let part = match spot.part {
                ArtPart::Visor => Some(ambition_characters::actor::PartBox::Visor),
                ArtPart::Hand => None,
            };
            let requested: Vec<&str> = spot.rows.iter().map(String::as_str).collect();
            let rows = landmarks.rows_for_stance(owner, &requested);
            let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
            let landmark = ambition_characters::actor::Landmark::ALL.into_iter()
                .find(|landmark| landmark.attachment() == spot.landmark)?;
            let point = landmarks.in_rig_space(owner, landmark,
                crate::body_landmarks::LandmarkPose::Row { chain: &rows, elapsed_s: spot.elapsed, looping: spot.looping })?;
            let width = part
                .and_then(|part| landmarks.part_box_in_row(owner, part, &rows, spot.elapsed, spot.looping, spot.inset_px))
                .map_or(ray.width, |bounds| bounds.height());
            match landmarks.place_rig_point(owner, point, kin) {
                Ok(at) => Some((at, width)),
                Err(fault) => {
                    trace!(?owner, ?fault, "ray landmark did not map");
                    None
                }
            }
        }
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

/// See the port cards on `HeldDamageBoxPort` and `HeldRayPort`: release what
/// was not asked for this tick, move what is held and asked again, then spawn
/// what is asked for and not held. A ray is a held volume like a box, cast
/// again each tick it is asked for.
#[allow(clippy::too_many_arguments)]
fn lower_held_damage_boxes<P: LowersIn>(
    mut commands: Commands,
    mut damage_boxes: crate::damage_box::DamageBoxSpawner,
    mut outbox: ResMut<ExtensionOutbox>,
    admitted: Res<AdmittedExtensions>,
    time: Option<Res<ambition_time::WorldTime>>,
    mut holders: Query<(Entity, &mut HeldDamageBoxes)>,
    mut hitboxes: Query<(&mut crate::strike::Hitbox, &mut crate::strike::HitboxLifetime, Option<&mut crate::strike::RayStrike>)>,
    factions: Query<(
        &ActorFaction,
        Option<&ambition_characters::control::DrivingParticipant>,
    )>,
    bodies: Query<(&ae::BodyKinematics, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    passages: Option<Res<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
    landmarks: crate::body_landmarks::BodyLandmarks,
    projected_art: Option<ResMut<ProjectedArtStrikes>>,
) {
    let boxes = outbox.drain::<HeldDamageBoxPort>(&P::PHASE);
    let rays = outbox.drain::<HeldRayPort>(&P::PHASE);
    // Taken with the outbox's asks, so a hitstop drops them as it drops those:
    // the buffer holds nothing between ticks, which a rewind relies on.
    let projected = match projected_art {
        Some(mut projected) if P::PHASE == BOSS_CONDUCT => std::mem::take(&mut projected.0),
        _ => Vec::new(),
    };
    // Keep the hit history through hitstop. The next gameplay step renews or releases the box.
    if time.is_some_and(|time| time.sim_dt() <= 0.0) {
        return;
    }
    let mut asked: Vec<AskedHeld> = boxes
        .into_iter()
        .map(|s| AskedHeld {
            scope: s.scope,
            entry: s.entry.clone(),
            slot: s.value.slot,
            generation: s.value.generation,
            center: ae::Vec2::from(s.value.center),
            half_extent: ae::Vec2::from(s.value.half_extent),
            shape: None,
            ray: None,
            jump: None,
            damage: s.value.damage,
            damage_types: Default::default(),
            knockback: s.value.knockback,
            launch_dir: None,
            lifetime_s: s.value.lifetime_s,
        })
        .collect();
    asked.extend(projected);
    for mut s in rays {
        if s.value.jump.is_some_and(|jump| !jump.is_valid()) {
            warn!("extension entry {} requested invalid ray jump settings", s.entry);
            continue;
        }
        let (body, room) = bodies.get(s.scope).map_or((None, None), |(kin, room)| (Some(kin), room));
        let walls = collision.room(room).and_then(|room| room.solids());
        let Some((origin, ray, shape)) = ray_start(&s.value, s.scope, body, &landmarks).and_then(|(origin, width)| {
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
        asked.push(AskedHeld {
            scope: s.scope,
            entry: s.entry.clone(),
            slot: s.value.slot,
            generation: s.value.generation,
            center: origin,
            half_extent: shape_half(&shape),
            shape: Some(shape),
            ray: Some(ray),
            jump: s.value.jump.filter(|jump| jump.chance > 0.0),
            damage: s.value.damage,
            damage_types,
            knockback: s.value.knockback,
            launch_dir: s.value.launch_dir,
            lifetime_s: s.value.lifetime_s,
        });
    }
    // Only this phase's entries' boxes: the other phase's adapter releases
    // its own.
    let mine: Vec<&str> = admitted
        .0
        .entries
        .iter()
        .filter(|e| e.descriptor.phase == P::PHASE)
        .map(|e| e.path.as_str())
        .collect();
    let is_asked = |owner: Entity, r: &HeldDamageBoxRecord| {
        !mine.contains(&&*r.entry)
            || asked.iter().any(|s| {
                s.scope == owner && *s.entry == *r.entry && s.slot == r.slot && s.generation == r.generation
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
        let held = holders.get(s.scope).ok().map(|(_, h)| h);
        let pending = new.iter().find(|(o, _)| *o == s.scope).map(|(_, r)| r);
        let is_held = held
            .into_iter()
            .flat_map(|h| h.0.iter())
            .chain(pending.into_iter().flatten())
            .any(|r| *r.entry == *s.entry && r.slot == s.slot && r.generation == s.generation);
        if is_held {
            // Held: it follows its submitted centre (version 2), and a ray
            // its new cast.
            let entity = held
                .into_iter()
                .flat_map(|h| h.0.iter())
                .find(|r| *r.entry == *s.entry && r.slot == s.slot && r.generation == s.generation)
                .map(|r| r.entity);
            if let Some((mut hitbox, mut lifetime, ray)) = entity.and_then(|e| hitboxes.get_mut(e).ok()) {
                // Renew the lease without replacing the strike's hit memory.
                lifetime.remaining_s = s.lifetime_s;
                hitbox.anchor = crate::strike::HitboxAnchor::World { center: s.center };
                hitbox.launch_dir = s.launch_dir.map(port_launch_direction);
                if s.shape.is_some() {
                    hitbox.shape = s.shape.clone();
                    hitbox.half_extent = s.half_extent;
                }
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
                "extension entry {} asked for a held damage box for {:?}, which has no faction; refused",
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
                move_instance: None,
                half_extent: s.half_extent,
                shape: s.shape.clone(),
                damage: s.damage,
                knockback: crate::strike::HitboxKnockback::FeelScale(s.knockback),
                lifetime_s: s.lifetime_s,
                name: None,
            },
        ) else { continue; };
        if let Some(direction) = s.launch_dir {
            born.entry::<crate::strike::Hitbox>().and_modify(move |mut hitbox| {
                hitbox.launch_dir = Some(port_launch_direction(direction));
            });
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
        let record = HeldDamageBoxRecord {
            entry: s.entry.clone(),
            slot: s.slot,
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
fn canonical_riding_shape(
    kin: &ae::BodyKinematics,
    request: &ambition_combat_port::RidingHitbox,
) -> Result<(ae::Vec2, ae::Vec2, Option<ae::VolumeShape>), ae::frame::NumericFault> {
    let center = kin.pos + ae::Vec2::from(request.offset);
    let world = match request.circle_radius {
        Some(radius) => ae::CombatVolume::Circle { center, radius },
        None => ae::CombatVolume::aabb(ae::Aabb::new(center, ae::Vec2::from(request.half_extent))),
    };
    let canonical = ae::frame::thread::map_volume(&world, &kin.material_map()?.inverse()?)?;
    Ok(match canonical {
        ae::CombatVolume::Aabb(bounds) => (bounds.center(), bounds.half_size(), None),
        ae::CombatVolume::Circle { center, radius } => (center, ae::Vec2::splat(radius), Some(ae::VolumeShape::Circle { radius })),
        ae::CombatVolume::Convex { points, bounds } => (ae::Vec2::ZERO, bounds.half_size(), Some(ae::VolumeShape::Convex { points })),
        ae::CombatVolume::Obb { center, half, rotation } => (center, half, Some(ae::VolumeShape::Obb { half, angle: rotation })),
    })
}

/// Lower `ambition.combat.riding_hitbox`: a hitbox that follows its owner, on
/// the owner's effective side, shown by the owner's own art.
fn lower_riding_hitboxes(
    mut commands: Commands,
    mut outbox: ResMut<ExtensionOutbox>,
    factions: Query<(
        &ActorFaction,
        &ae::BodyKinematics,
        Option<&ambition_characters::control::DrivingParticipant>,
    )>,
) {
    for s in outbox.drain::<RidingHitboxPort>(&BOSS_CONDUCT) {
        // ⛔ SUBMITTED IS NOT APPLIED: a body with no faction cannot say whom
        // its hitbox hurts.
        let Ok((authored, kin, driver)) = factions.get(s.scope) else {
            warn!(
                "extension entry {} asked for a riding hitbox for {:?}, which has no faction or body material; refused",
                s.entry, s.scope
            );
            continue;
        };
        let h = s.value;
        let Ok((offset, half, shape)) = canonical_riding_shape(kin, &h) else {
            trace!(owner = ?s.scope, "riding strike material refused before publication");
            continue;
        };
        let side = crate::hit_side_from_actor_faction(crate::targeting::effective_faction(*authored, driver));
        let mut strike = crate::strike::Hitbox { status: None,
                properties: Default::default(),
                strike_sfx: None,
                owner: s.scope,
                source: side,
                anchor: crate::strike::HitboxAnchor::FollowOwner {
                    local_offset: offset,
                },
                half_extent: half,
                shape,
                facing: 1.0,
                damage: h.damage,
                knockback: match h.knockback {
                    RidingKnockback::FeelScale(f) => crate::strike::HitboxKnockback::FeelScale(f),
                    RidingKnockback::LaunchSpeed { base, growth } => {
                        crate::strike::HitboxKnockback::LaunchSpeed { base, growth }
                    }
                },
                launch_dir: h.launch_dir.map(port_launch_direction),
                frame_down: ae::Vec2::new(0.0, 1.0),
                reaction: None,
                guard: Default::default(),
            };
        // A hitbox that does not follow its owner stays where the owner put it.
        if !h.follows_owner {
            let Ok(volume) = strike.world_volume(Some(kin)) else { continue };
            strike.anchor = crate::strike::HitboxAnchor::World { center: volume.center() };
        }
        commands.spawn((
            strike,
            crate::strike::HitboxLifetime { remaining_s: h.lifetime_s },
            crate::strike::HitboxHits::default(),
            crate::strike::DepictedByOwner,
            Name::new(h.name),
        ));
    }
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
