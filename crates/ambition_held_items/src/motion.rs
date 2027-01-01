//! Loose-item motion and contacts are one admitted transaction.

use bevy::prelude::*;
use bevy::math::DVec2;
use bevy::platform::collections::HashMap;
use ambition_combat::components::DamageableVolumes;
use ambition_platformer2d_core::{self as ae, AabbExt, BodyKinematics, Vec2};
use ae::frame::{NumericFault, Sim2, material_cast::MaterialCast,
    thread::{MaterialPrimitive, MotionAdmission, Refusal, RefusalReason}};
use ambition_platformer2d_shared_tangle::{body::geometry::BodyGeometry,
    lifecycle::{InRoomInstance, LiveRoomInstance}, sim_id::SimId};
#[cfg(test)]
use super::GroundItem;
use super::{ItemBody, ItemCustody, ItemStruckBody, ItemStruckSurface,
    SettledItem, GROUND_ITEM_GRAVITY};

fn numeric(reason: NumericFault) -> Refusal {
    Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(reason) }
}

fn speed(velocity: DVec2) -> Result<f32, Refusal> {
    Sim2::IDENTITY.vector_from_wide(DVec2::new(velocity.length(), 0.0))
        .map(|value| value.x).map_err(numeric)
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct ItemGeometry<'w, 's> {
    #[cfg(feature = "portal")]
    pub(crate) placed: Query<'w, 's, (Entity, &'static ambition_portal2d::PlacedPortal)>,
    #[cfg(feature = "portal")]
    pub(crate) rooms: ambition_portal2d::PortalRooms<'w, 's>,
    #[cfg(feature = "portal")]
    pub(crate) tuning: Option<Res<'w, ambition_portal2d::PortalTuning>>,
    #[cfg(feature = "portal")]
    pub(crate) backside: Query<'w, 's, &'static ambition_portal2d::PortalBackside>,
    pub(crate) geometry: Option<Res<'w, BodyGeometry>>,
    #[cfg(not(feature = "portal"))]
    pub(crate) marker: Local<'s, ()>,
}

#[cfg(feature = "portal")]
impl ItemGeometry<'_, '_> {
    /// The tuning of the portals of `room`.
    pub(crate) fn tuning_in(&self, room: ambition_portal2d::PortalRoom) -> Option<ambition_portal2d::PortalTuning> {
        self.tuning.as_deref().map(|tuning| self.rooms.tuning_in(room, tuning))
    }
}

type Items<'w, 's> = Query<'w, 's,
    (Entity, &'static mut BodyKinematics, &'static mut ae::SweepSample,
        Option<&'static ItemCustody>, Option<&'static ItemBody>, Has<SettledItem>,
        Option<&'static mut super::LooseProp>, Option<&'static mut ae::CenteredAabb>), super::MovingObjects>;
type Recipients<'w, 's> = Query<'w, 's,
    (Entity, &'static ae::CenteredAabb, &'static ambition_characters::actor::BodyHealth,
        Has<ambition_combat::death_rules::OutOfPlay>, Option<&'static ae::DepthPlane>,
        Option<&'static BodyKinematics>, Option<&'static DamageableVolumes>, Option<&'static SimId>, Option<&'static ae::SweepSample>,
        Option<&'static ae::BodyFrameOutput>)>;

struct Recipient {
    entity: Entity,
    body: Option<BodyKinematics>,
    motion: Option<ae::SweepSample>,
    /// Its legs up to each portal crossing in this step, before the later
    /// transit publishes them (portal R3).
    crossed: Option<ae::CrossedTravel>,
    hurt: DamageableVolumes,
    position: Vec2,
    id: Option<SimId>,
}

struct Leg {
    body: BodyKinematics,
    sample: ae::SweepSample,
    first: Option<u32>,
}

struct Flight {
    body: BodyKinematics,
    legs: Vec<Leg>,
    first: Option<u32>,
    turnable: bool,
    struck: f32,
    settles: bool,
    #[cfg(feature = "portal")]
    transfers: Vec<ambition_portal2d::PreparedPortalTransfer>,
}

/// Stage the complete flight before motion, portal events or impact facts change.
pub fn ground_item_physics(
    cabins: ambition_platformer2d_world::cabins::CabinAccess,
    time: Res<ambition_time::WorldTime>,
    world: ambition_platformer2d_world::collision::CollisionWorld,
    // Each item flies at its room's pace (ISL-1b): a held room's items wait.
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    gravity: ambition_platformer2d_shared_tangle::gravity::GravityCtx,
    portals: ItemGeometry,
    mut commands: Commands,
    mut populations: ParamSet<(Items, Recipients)>,
    tick: Option<Res<ambition_time::SimTick>>,
    struck: Query<Entity, bevy::prelude::Or<(bevy::prelude::With<ItemStruckBody>, bevy::prelude::With<ItemStruckSurface>)>>,
) {
    // An impact is a fact of the tick that made it. It goes before each early
    // return: in a frozen tick the item makes no step and strikes nothing.
    for item in &struck {
        commands.entity(item).remove::<(ItemStruckBody, ItemStruckSurface)>();
    }
    let live = freeze.live();
    let shared_dt = time.sim_dt();
    if shared_dt <= 0.0 { return; }
    let geometry = portals.geometry.as_deref();
    #[cfg(not(feature = "portal"))]
    let _ = &portals.marker;
    // A held item has no flight. Copy recipient state only for rooms with loose items.
    let mut solids = ambition_platformer2d_world::collision::ComposedRooms::default();
    let mut active_rooms = Vec::new();
    for (entity, _, _, custody, ..) in populations.p0().iter() {
        if custody.is_some_and(|item| !item.in_world()) { continue; }
        let room = live.of(entity);
        if !active_rooms.contains(&room) && solids.solids(&world, room.map(InRoomInstance).as_ref()).is_some() {
            active_rooms.push(room);
        }
    }
    #[cfg(feature = "portal")]
    let placed = if active_rooms.is_empty() {
        ambition_portal2d::PortalsByRoom::default()
    } else {
        ambition_portal2d::PortalsByRoom::collect(portals.placed.iter(), &portals.rooms)
    };
    let mut recipients = HashMap::<Option<LiveRoomInstance>, Vec<Recipient>>::new();
    if !active_rooms.is_empty() {
        let tick = tick.map(|tick| tick.get());
        for (entity, bounds, health, out, plane, body, hurt, id, motion, frame_out) in populations.p1().iter() {
            if ambition_combat::util::body_is_untouchable(Some(health), out, plane) {
                continue;
            }
            let room = live.of(entity);
            if !active_rooms.contains(&room) {
                continue;
            }
            // The kernel's crossings of the step this tick ran, read where it
            // left them: generic transit publishes `CrossedTravel` only after
            // item physics, and clears last tick's then. An older step's
            // output is not this tick's travel.
            let crossed = frame_out
                .filter(|out| tick.is_some() && out.stamp.map(|stamp| stamp.tick) == tick)
                .filter(|out| !out.events.chart_changes.is_empty())
                .map(|out| ae::CrossedTravel(out.events.chart_changes.iter().map(|change| change.before).collect()));
            recipients.entry(room).or_default().push(Recipient {
                entity, body: body.copied(), motion: motion.copied(), crossed, position: bounds.aabb().center(),
                hurt: hurt.filter(|hurt| hurt.published()).cloned().unwrap_or_else(||
                    body.map_or_else(|| DamageableVolumes::world_box(bounds.aabb()), |body|
                        DamageableVolumes::body_box(body.canonical_size * 0.5))), id: id.cloned(),
            });
        }
    }
    let mut items = populations.p0();
    for (entity, mut item, mut sweep, custody, response, settled, mut prop, bounds) in &mut items {
        let dt = shared_dt * freeze.scale_of(entity);
        let before = *item;
        if dt <= 0.0 {
            // A held room's item makes no step, and its record says so: the
            // last step it made is not this tick's path.
            *sweep = ae::SweepSample::at_tick_end(before, Vec2::ZERO);
            continue;
        }
        let prior = *sweep;
        *sweep = ae::SweepSample::at_tick_end(before, Vec2::ZERO);
        if custody.is_some_and(|item| !item.in_world()) { continue; }
        let room = live.of(entity);
        let Some(walls) = solids.physical_for(&world, room.map(InRoomInstance).as_ref(), entity) else { continue; };
        let world = walls.as_ref();
        let down = gravity.dir_for(room, ae::Aabb::new(before.pos, before.half_extent()));
        // Portal rates are published per shared second; the item spends its
        // room's pace of each one (portal R2).
        let admission = geometry.and_then(|geometry| geometry.motion_for(entity, room)).map(|policy|
            match ae::frame::thread::ClockRate::new(freeze.scale_of(entity)) {
                Ok(clock) => policy.on_clock(clock),
                Err(_) => policy,
            });
        if let Some(state) = prop.as_mut() {
            if state.hung { continue; }
            if let Some(velocity) = state.launch {
                state.launch = None;
                item.vel = velocity;
                *sweep = ae::SweepSample::at_tick_end(*item, down);
                continue;
            }
        }
        let response = prop.as_ref().map(|prop| prop.response).or(response.copied()).unwrap_or(ItemBody {
            gravity_scale: 1.0, bounce: 0.0, slide: 0.0, rest_speed: 60.0,
        });
        let prepared = (|| -> Result<_, Refusal> {
            let mut flight = if settled {
                let sample = prior.ending_at(before.pos).filter(|sample| sample.time[0] < sample.time[1])
                    .copied().unwrap_or_else(|| ae::SweepSample::at_rest(before, down));
                let first = admission.and_then(|policy| policy.first);
                let start = BodyKinematics { pos: sample.prev, vel: sample.vel, material: sample.material, ..before };
                Flight { body: before, first, turnable: matches!(sample.travel, ae::LinearTravel::Complete),
                    legs: vec![Leg { body: start, sample, first }], struck: 0.0, settles: false,
                    #[cfg(feature = "portal")] transfers: vec![] }
            } else {
                let moving = falling(before, response, down, dt)?;
                prepare_flight(world, moving, down, dt, response, admission,
                    #[cfg(feature = "portal")] placed.in_room(room),
                    #[cfg(feature = "portal")] portals.backside.get(entity).ok().copied(),
                    #[cfg(feature = "portal")] portals.tuning_in(room).as_ref(),
                )?
            };
            // Righting can use the last free leg. A contact or a root rebase
            // at tick end leaves no free leg for this turn proposal.
            if flight.turnable {
                if let Some(leg) = flight.legs.last_mut().filter(|leg|
                    leg.sample.curr == flight.body.pos && leg.sample.material == flight.body.material) {
                    let duration = f64::from(dt) * (leg.sample.time[1] - leg.sample.time[0]);
                    if duration > 0.0 {
                        let policy = admission.map(|policy| MotionAdmission { first: leg.first, ..policy });
                        ae::movement::admit_body_righting(&mut flight.body, &mut leg.sample, down,
                            duration * 8.0, None, duration, world, policy, &[], None)?;
                    }
                }
            }
            let policy = admission.map(|policy| MotionAdmission { first: flight.first, ..policy });
            let pose = ae::movement::prepare_body_pose(&flight.body, None, flight.body, policy, &[])?;
            pose.commit(&mut flight.body, None);
            let record = if settled { flight.legs.last().map(|leg| leg.sample)
                .unwrap_or_else(|| ae::SweepSample::at_tick_end(flight.body, down)) }
                else { ae::SweepSample::at_tick_end(flight.body, down) };
            let room_targets = recipients.get(&room).map_or(&[][..], Vec::as_slice);
            let targets = || room_targets.iter().filter(|recipient| recipient.entity != entity && cabins.together(entity, recipient.entity));
            let mut contacts: Vec<(f64, &Recipient, f32)> = Vec::new();
            for leg in &flight.legs {
                if targets().all(|target| contacts.iter().any(|(_, hit, _)| hit.entity == target.entity)) {
                    break;
                }
                let policy = admission.map(|policy| MotionAdmission { first: leg.first, ..policy });
                let domain = leg.body.canonical_material().map_err(numeric)?;
                let cells = leg.sample.material_cast(&domain)?.cells(policy)?;
                for recipient in targets() {
                    if contacts.iter().any(|(_, hit, _)| hit.entity == recipient.entity) { continue; }
                    let hit = recipient.hurt.swept_body_contact(recipient.entity, recipient.body.as_ref(), recipient.motion.as_ref(),
                        recipient.crossed.as_ref(), geometry, room, &cells)?;
                    let Some(hit) = hit else { continue; };
                    // A released item can start inside its holder. Only a new
                    // entry into each recipient produces an impact fact.
                    if hit.hit.toi == 0.0 { continue; }
                    let physical = cells.contact_velocity_frame(&hit.hit)?.to_physical(leg.sample.vel).map_err(numeric)?;
                    contacts.push((hit.hit.world_time, recipient, speed(physical.as_dvec2())?));
                }
            }
            contacts.sort_by(|(at, a, _), (bt, b, _)| at.total_cmp(bt)
                .then(a.position.x.total_cmp(&b.position.x)).then(a.position.y.total_cmp(&b.position.y))
                .then_with(|| ambition_combat::hitbox::victim_identity_key(a.id.as_ref().map(SimId::as_str))
                    .cmp(&ambition_combat::hitbox::victim_identity_key(b.id.as_ref().map(SimId::as_str)))));
            Ok((flight, record, contacts))
        })();
        let (flight, record, contacts) = match prepared {
            Ok(prepared) => prepared,
            Err(refusal) => {
                bevy::log::debug!(target: "ambition_portal::refusal", body=?entity, ?refusal,
                    "loose item motion refused before commit");
                continue;
            }
        };
        #[cfg(feature = "portal")]
        for transfer in flight.transfers {
            ambition_portal2d::commit_body_transfer(&mut commands, entity, &mut item, None, None,
                transfer, portals.tuning_in(room).expect("an admitted crossing has tuning").teleport_cooldown_s);
        }
        *item = flight.body;
        if let (Some(_), Some(mut bounds)) = (prop, bounds) {
            *bounds = ae::CenteredAabb::from_aabb(item.aabb());
        }
        // Free-flight legs already produced contacts and root transfers, as
        // a support carry did for its own.
        *sweep = record;
        if !contacts.is_empty() {
            commands.entity(entity).insert(ItemStruckBody {
                impact_speed: contacts.iter().map(|(_, _, speed)| *speed).fold(0.0, f32::max),
                bodies: contacts.iter().map(|(_, recipient, _)| recipient.entity).collect(),
            });
        }
        if flight.struck > 0.0 {
            commands.entity(entity).insert(ItemStruckSurface { impact_speed: flight.struck });
        }
        if flight.settles { commands.entity(entity).insert(SettledItem { impact_speed: flight.struck }); }
    }
}

/// Find a direct throw to a stationary point under downward gravity.
/// Try the preferred lob first. A lower arc can pass under a platform.
/// The forecast uses the item step against current solids. Other bodies,
/// moving obstacles and portal travel can still change the outcome.
pub fn clear_throw_velocity(
    world: &ae::World,
    from: Vec2,
    size: Vec2,
    gravity_scale: f32,
    target: Vec2,
    duration: f32,
    dt: f32,
) -> Option<Vec2> {
    if !(dt > 0.0 && dt.is_finite() && duration > 0.0 && duration.is_finite()) {
        return None;
    }
    let response = ItemBody { gravity_scale, bounce: 0.0, slide: 0.0, rest_speed: 0.0 };
    for ratio in [1.0, 0.8, 0.6, 0.4] {
        let steps = (duration * ratio / dt).round().max(1.0);
        if steps > 256.0 {
            continue;
        }
        let time = steps * dt;
        // Each item step applies gravity before moving.
        let velocity = (target - from) / time - Vec2::Y * (GROUND_ITEM_GRAVITY * gravity_scale * (time + dt) * 0.5);
        let mut body = BodyKinematics { pos: from, vel: velocity, canonical_size: size, ..Default::default() };
        for _ in 0..steps as u32 {
            let moving = falling(body, response, Vec2::Y, dt).ok()?;
            let flight = prepare_flight(world, moving, Vec2::Y, dt, response, None,
                #[cfg(feature = "portal")] &[],
                #[cfg(feature = "portal")] None,
                #[cfg(feature = "portal")] None,
            ).ok()?;
            body = flight.body;
            if flight.struck > 0.0 || flight.settles {
                break;
            }
        }
        if body.pos.distance_squared(target) < 1.0 {
            return Some(velocity);
        }
    }
    None
}

/// A free item's fall for one tick. Canonical item gravity falls in the
/// item's own units, as a body's does; the rest threshold in
/// [`prepare_flight`] is already scaled and bounce/slide are ratios.
fn falling(mut body: BodyKinematics, response: ItemBody, down: Vec2, dt: f32) -> Result<BodyKinematics, Refusal> {
    let gravity = body.material.body_rate(GROUND_ITEM_GRAVITY * response.gravity_scale).map_err(numeric)?;
    ambition_platformer2d_shared_tangle::gravity::apply_world_forces(&mut body.vel, gravity,
        &ambition_platformer2d_shared_tangle::gravity::GravityField { dir: down }, dt);
    Ok(body)
}

#[allow(clippy::too_many_arguments)]
fn prepare_flight(world: &ae::World, mut body: BodyKinematics, down: Vec2, dt: f32,
    response: ItemBody, admission: Option<MotionAdmission<'_>>,
    #[cfg(feature = "portal")] portals: &[ambition_portal2d::PlacedPortal],
    #[cfg(feature = "portal")] backside: Option<ambition_portal2d::PortalBackside>,
    #[cfg(feature = "portal")] tuning: Option<&ambition_portal2d::PortalTuning>,
) -> Result<Flight, Refusal> {
    if [dt, response.gravity_scale, response.bounce, response.slide, response.rest_speed]
        .iter().any(|value| !value.is_finite()) || !body.vel.is_finite() || !down.is_finite() {
        return Err(numeric(NumericFault::NonFinite));
    }
    if dt <= 0.0 || response.bounce < 0.0 || response.slide < 0.0 || response.rest_speed < 0.0 {
        return Err(numeric(NumericFault::InvalidScale));
    }
    let mut result = Flight { body, legs: vec![], first: admission.and_then(|policy| policy.first), turnable: false, struck: 0.0, settles: false,
        #[cfg(feature = "portal")] transfers: vec![] };
    let mut time = 0.0;
    for _ in 0..64 {
        let policy = admission.map(|policy| MotionAdmission { first: result.first, ..policy });
        let domain = body.canonical_material().map_err(numeric)?;
        let delta = Sim2::IDENTITY.vector_from_wide(body.vel.as_dvec2() * f64::from(dt) * (1.0 - time)).map_err(numeric)?;
        let cast = MaterialCast::new(MaterialPrimitive { domain: &domain,
            to_world: body.material_map().map_err(numeric)? }, body.pos, delta, time..1.0);
        #[cfg(feature = "portal")]
        let crossing = ambition_portal2d::first_portal_crossing_through(&cast, portals,
            if result.transfers.is_empty() { backside } else { None }, 1.0)
            .map_err(|refusal| Refusal { path: vec![], link: None, reason: refusal.reason })?;
        #[cfg(feature = "portal")]
        let until = crossing.map_or(1.0, |crossing| crossing.root.toi);
        #[cfg(not(feature = "portal"))]
        let until = 1.0;
        let polygon = domain.polygon().expect("a canonical box is a polygon");
        let contact = world.first_material_sweep_prefix(cast.clone(), until, policy, |collider, cell, hit| {
            if collider.clears_material_contact(cell, &polygon, hit, 1.0 - time).map_err(numeric)? { return Ok(false); }
            use ae::world::MaterialCollider;
            let one_way = match collider {
                MaterialCollider::Block(block) => {
                    if !ae::collision_semantics::is_support_surface(block.kind) { return Ok(false); }
                    if block.kind == ae::BlockKind::OneWay {
                        let band = ae::collision_semantics::ContactBands::of(body.material).crossing;
                        let crossing = hit.map.length(band).map_err(numeric)?;
                        if !block.started_above(cell, &polygon, hit.map.direction(hit.normal), time, crossing)? {
                            return Ok(false);
                        }
                        true
                    } else { false }
                }
                MaterialCollider::Chain { chain, segment, .. } => {
                    if chain.kind == ae::world::SurfaceKind::Ground {
                        if hit.map.direction(hit.normal).dot(chain.normal_at_time(segment, hit.world_time).map_err(numeric)?) < 0.5 {
                            return Ok(false);
                        }
                        true
                    } else { false }
                }
                // An end of the opening it goes through holds it as a
                // solid does: past the end the plane is the host (portal P3).
                MaterialCollider::Rim(_) => false,
            };
            let surface = collider.velocity_in_root(hit, dt, policy)?;
            let approaching = (body.vel.as_dvec2() - surface.as_dvec2()).dot(hit.normal.as_dvec2()) < 0.0;
            Ok(!one_way || approaching && hit.normal.dot(down) < -0.5)
        })?;
        result.turnable = contact.is_none() && until == 1.0;
        let end = contact.as_ref().map_or(until, |hit| hit.contact.toi);
        let cells = cast.prefix(end)?.cells(policy)?;
        cells.admit_payloads(body.vel, &[])?;
        let start = body;
        body = BodyKinematics { pos: Sim2::IDENTITY.point_from_wide(start.pos.as_dvec2() + delta.as_dvec2() * end).map_err(numeric)?, ..body };
        let sample = ae::SweepSample { curr: body.pos, vel: start.vel, time: [time, 1.0],
            travel: ae::LinearTravel::Prefix { delta, until: end }, ..ae::SweepSample::at_rest(start, down) };
        result.legs.push(Leg { body: start, sample, first: result.first });
        let next_time = time + (1.0 - time) * end;
        if let Some(hit) = contact {
            let surface = hit.collider.velocity_in_root(&hit.contact, dt, policy)?;
            let normal = hit.contact.normal.as_dvec2();
            let relative = body.vel.as_dvec2() - surface.as_dvec2();
            let into = relative.dot(normal);
            if into >= 0.0 { return Err(numeric(NumericFault::InvalidFrame)); }
            let impact = speed(hit.contact.map.vector_from_wide(normal * -into).map_err(numeric)?.as_dvec2())?;
            result.struck = result.struck.max(impact);
            body = BodyKinematics { vel: Sim2::IDENTITY.vector_from_wide((relative - normal * into) * f64::from(response.slide)
                - normal * into * f64::from(response.bounce) + surface.as_dvec2()).map_err(numeric)?, ..body };
            cells.admit_payloads_at(end, body.vel, &[])?;
            if hit.contact.normal.dot(down) < -0.5 && (body.vel.as_dvec2() - surface.as_dvec2()).length()
                < f64::from(body.material.at(Vec2::ZERO).map_err(numeric)?.length(response.rest_speed).map_err(numeric)?) {
                body = BodyKinematics { vel: surface, ..body };
                result.settles = true;
            }
        } else {
            #[cfg(feature = "portal")]
            if let Some(crossing) = crossing {
                let tuning = tuning.ok_or_else(|| numeric(NumericFault::InvalidFrame))?;
                // The tick's fall after the crossing happens in the exit's
                // chart (portal M2c), at the item's scale there, so a quarter
                // turn does not send it sideways. The item drifts at its
                // velocity at the middle of the tick: the map takes its
                // velocity at the crossing, and the exit side's fall brings it
                // back to the middle of the tick (the kernel's continuation).
                let rest = (1.0 - next_time) as f32;
                let fall = |body: BodyKinematics, share: f32| falling(BodyKinematics { vel: Vec2::ZERO, ..body }, response, down, dt)
                    .map(|fallen| fallen.vel * share);
                body.vel += fall(body, 0.5 - rest)?;
                let (transfer, reverse) = ambition_portal2d::prepare_body_crossing(body, None, crossing,
                    portals, policy, result.transfers.len() as u8, tuning)?;
                body = *transfer.body();
                body.vel += fall(body, rest - 0.5)?;
                result.transfers.push(transfer);
                result.first = Some(reverse);
            } else { result.body = body; return Ok(result); }
            #[cfg(not(feature = "portal"))]
            { result.body = body; return Ok(result); }
        }
        time = next_time;
        if time == 1.0 { result.body = body; return Ok(result); }
    }
    Err(Refusal { path: vec![], link: None, reason: RefusalReason::WorkLimit })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_low_throw_clears_a_beam_but_cannot_cross_a_wall() {
        let room = |height| ae::World::new("passage", Vec2::splat(500.0), Vec2::ZERO, vec![
            ae::Block::solid("beam", Vec2::new(140.0, 0.0), Vec2::new(20.0, height)),
        ]);
        let aim = |height| clear_throw_velocity(&room(height), Vec2::new(50.0, 220.0),
            Vec2::splat(12.0), 1.5, Vec2::new(250.0, 220.0), 0.6, 1.0 / 60.0);
        let lob = aim(60.0).unwrap();
        let low = aim(160.0).unwrap();
        assert!(low.x > lob.x && low.y > lob.y);
        assert!(aim(280.0).is_none());
    }

    /// Static review 2026-12-24, S36: an impact is a fact of its own tick. In a
    /// tick with no time the item strikes nothing, so no impact is left for the
    /// rules that read it.
    #[test]
    fn a_frozen_tick_leaves_no_impact_of_the_tick_before() {
        use bevy::prelude::{App, Update};
        let mut app = App::new();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(),
            ae::RoomGeometry(ae::World::new("frozen", Vec2::splat(500.0), Vec2::ZERO, vec![])));
        app.insert_resource(ambition_time::WorldTime::new(0.0, 1.0 / 60.0));
        app.add_systems(Update, ground_item_physics);
        let item = app.world_mut().spawn((
            ItemStruckBody { impact_speed: 600.0, bodies: vec![Entity::PLACEHOLDER] },
            ItemStruckSurface { impact_speed: 600.0 },
        )).id();
        app.update();
        let item = app.world().entity(item);
        assert!(!item.contains::<ItemStruckBody>() && !item.contains::<ItemStruckSurface>());
    }

    #[test]
    fn loose_props_fall_without_custody_and_keep_their_bounds_at_rest() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, insert_live_room_component};
        let mut app = App::new();
        let floor = ae::Block::solid("floor", Vec2::new(0.0, 300.0), Vec2::new(500.0, 20.0));
        insert_live_room_component(app.world_mut(), ae::RoomGeometry(ae::World::new(
            "floor", Vec2::splat(500.0), Vec2::ZERO, vec![floor])));
        app.insert_resource(ambition_time::WorldTime::new(0.025, 0.025));
        app.add_systems(Update, ground_item_physics);
        let body = BodyKinematics {
            pos: Vec2::new(80.0, 120.0), canonical_size: Vec2::splat(20.0), ..Default::default()
        };
        let prop = crate::LooseProp {
            mass: 1.0, hung: false, manual_release: false, launch: None, response: ItemBody { gravity_scale: 1.0, bounce: 0.0, slide: 0.0, rest_speed: 60.0 },
        };
        let id = app.world_mut().spawn((
            prop, body, ae::SweepSample::at_rest(body, Vec2::Y), InRoomInstance(LiveRoomInstance::ACTIVATION),
            ae::CenteredAabb::from_aabb(body.aabb()),
        )).id();
        let mut path = || {
            app.world_mut().entity_mut(id).remove::<SettledItem>()
                .insert((body, ae::SweepSample::at_rest(body, Vec2::Y)));
            let mut positions = Vec::new();
            for _ in 0..60 {
                app.update();
                let at = app.world().get::<BodyKinematics>(id).unwrap().pos;
                assert_eq!(app.world().get::<ae::CenteredAabb>(id).unwrap().center, at);
                positions.push(at);
            }
            assert!(app.world().get::<SettledItem>(id).is_some());
            assert!((positions.last().unwrap().y - 290.0).abs() < 0.1);
            positions
        };
        assert_eq!(path(), path());
    }

    fn response() -> ItemBody {
        ItemBody { gravity_scale: 0.0, bounce: 1.0, slide: 1.0, rest_speed: 0.0 }
    }

    fn flight(world: &ae::World, body: BodyKinematics, dt: f32) -> Flight {
        prepare_flight(world, body, Vec2::Y, dt, response(), None,
            #[cfg(feature = "portal")] &[],
            #[cfg(feature = "portal")] None,
            #[cfg(feature = "portal")] None,
        ).unwrap()
    }

    #[test]
    fn a_throw_must_reach_the_crossing_band_to_land_on_the_gallery() {
        let gallery = ae::Block::one_way("gallery", Vec2::new(0.0, 304.0), Vec2::new(600.0, 16.0));
        let world = ae::World::new("room", Vec2::splat(600.0), Vec2::ZERO, vec![gallery]);
        let body = BodyKinematics { pos: Vec2::new(80.0, 301.0), vel: Vec2::new(0.0, 140.0),
            canonical_size: Vec2::splat(42.0), ..Default::default() };
        let result = flight(&world, body, 0.1);
        assert!(result.body.pos.y > body.pos.y && result.body.vel.y > 0.0);
        let near = BodyKinematics { pos: Vec2::new(80.0, 289.0), ..body };
        assert!(flight(&world, near, 0.1).body.vel.y < 0.0);
    }

    /// A free item falls in its own units: a half-size apple gains half the
    /// speed per tick, so it crosses its own height in the same time.
    #[test]
    fn a_scaled_item_falls_in_its_own_units() {
        let fall = |scale: f32| {
            let body = BodyKinematics { material: ae::frame::BodyMaterial::new(scale, bevy::math::Mat2::IDENTITY).unwrap(),
                canonical_size: Vec2::splat(4.0), ..Default::default() };
            super::falling(body, ItemBody { gravity_scale: 1.0, ..response() }, Vec2::Y, 0.1).unwrap().vel
        };
        let one = fall(1.0);
        assert!(one.y > 0.0 && one.x == 0.0, "the control falls: {one:?}");
        for scale in [0.5_f32, 2.0] {
            assert!((fall(scale) - one * scale).length() < 1e-3, "scale {scale}: {:?} vs {one:?}", fall(scale));
        }
    }

    #[test]
    fn a_fast_item_uses_the_time_left_after_two_thin_wall_contacts() {
        let world = ae::World::new("corridor", Vec2::splat(1000.0), Vec2::ZERO, vec![
            ae::Block::solid("left", Vec2::new(0.0, 0.0), Vec2::new(1.0, 200.0)),
            ae::Block::solid("right", Vec2::new(100.0, 0.0), Vec2::new(1.0, 200.0)),
        ]);
        let body = BodyKinematics { pos: Vec2::new(50.0, 100.0), vel: Vec2::X * 3000.0,
            canonical_size: Vec2::splat(4.0), ..Default::default() };
        let result = flight(&world, body, 0.05);
        assert_eq!(result.legs.len(), 3);
        assert!((result.body.pos.x - 10.0).abs() < 0.001, "{:?}", result.body);
        assert_eq!(result.body.vel, body.vel);
        assert_eq!(result.struck, 3000.0);
        assert!(!result.settles);
    }

    #[cfg(feature = "portal")]
    #[test]
    fn a_scaled_reflected_item_bounces_in_the_exit_chart_and_crosses_back() {
        use ambition_portal2d::{PlacedPortal, PortalChannel, PortalChannelColor, PortalTuning};
        let portals = [
            PlacedPortal::fixed(PortalChannel::Authored(PortalChannelColor::Purple),
                Vec2::new(100.0, 100.0), -Vec2::X, 40.0).unwrap(),
            PlacedPortal::fixed(PortalChannel::Authored(PortalChannelColor::Yellow),
                Vec2::new(500.0, 100.0), Vec2::X, 20.0).unwrap(),
        ];
        // The pair's connection reflects, on both ends.
        let portals = portals.map(|p| PlacedPortal { convention: ae::frame::MapConvention::Reflection, ..p });
        let mut geometry = BodyGeometry::new();
        geometry.add_pair(None, (portals[0].aperture(), portals[1].aperture()), ambition_platformer2d_core::frame::MapConvention::Reflection);
        let owner = Entity::PLACEHOLDER;
        let policy = geometry.motion_for(owner, None);
        let tuning = PortalTuning { min_exit_speed: 0.0, ..Default::default() };
        let world = ae::World::new("exit wall", Vec2::splat(1000.0), Vec2::ZERO,
            vec![ae::Block::solid("wall", Vec2::new(530.0, 0.0), Vec2::new(1.0, 200.0))]);
        let body = BodyKinematics { pos: Vec2::new(80.0, 100.0), vel: Vec2::X * 2000.0,
            canonical_size: Vec2::new(4.0, 8.0), ..Default::default() };
        let run = || prepare_flight(&world, body, Vec2::Y, 0.05,
            ItemBody { bounce: 0.5, ..response() }, policy, &portals, None, Some(&tuning)).unwrap();
        let result = run();
        assert_eq!(result.transfers.len(), 1);
        assert_eq!(result.legs.len(), 3);
        assert_eq!(result.body.material.scale(), 0.5);
        assert!(result.body.material.reflected());
        assert_eq!(result.body.canonical_size, body.canonical_size);
        assert!((result.body.pos.x - 523.5).abs() < 0.001, "{:?}", result.body);
        assert_eq!(result.body.vel, -Vec2::X * 500.0);
        assert_eq!(run().body, result.body);
        let returning = BodyKinematics { vel: -Vec2::X * 2000.0, ..result.body };
        let reverse_policy = policy.map(|policy| MotionAdmission { first: Some(1), ..policy });
        let back = prepare_flight(&world, returning, Vec2::Y, 0.02, response(),
            reverse_policy, &portals, None, Some(&tuning)).unwrap();
        assert_eq!(back.transfers.len(), 1);
        assert_eq!(back.body.material, body.material);
        assert!((back.body.pos.x - 67.0).abs() < 0.001, "{:?}", back.body);
        assert_eq!(back.body.vel, -Vec2::X * 4000.0);
    }

    /// Portal M2c: a loose item that falls into a floor mouth and out of a
    /// wall exit a quarter turn away falls DOWN in the exit chart for the rest
    /// of the tick: its exit velocity is the fall it had at the crossing
    /// turned onto +x, plus the rest of the tick's fall along down. Before,
    /// the whole tick's fall was turned with the map and the item left level.
    #[cfg(feature = "portal")]
    #[test]
    fn an_item_through_a_turned_pair_falls_down_after_the_crossing() {
        use ambition_portal2d::{PlacedPortal, PortalChannel, PortalChannelColor, PortalTuning};
        let portals = [
            PlacedPortal::fixed(PortalChannel::Authored(PortalChannelColor::Purple),
                Vec2::new(100.0, 300.0), -Vec2::Y, 40.0).unwrap(),
            PlacedPortal::fixed(PortalChannel::Authored(PortalChannelColor::Yellow),
                Vec2::new(600.0, 100.0), Vec2::X, 40.0).unwrap(),
        ];
        // The pair's connection reflects, on both ends.
        let portals = portals.map(|p| PlacedPortal { convention: ae::frame::MapConvention::Reflection, ..p });
        let mut geometry = BodyGeometry::new();
        geometry.add_pair(None, (portals[0].aperture(), portals[1].aperture()), ambition_platformer2d_core::frame::MapConvention::Reflection);
        let policy = geometry.motion_for(Entity::PLACEHOLDER, None);
        let tuning = PortalTuning { min_exit_speed: 0.0, ..Default::default() };
        let world = ae::World::new("open air", Vec2::splat(1000.0), Vec2::ZERO, vec![]);
        let dt = 1.0 / 60.0;
        let falls = ItemBody { gravity_scale: 1.0, ..response() };
        let before = BodyKinematics { pos: Vec2::new(100.0, 298.5), vel: Vec2::Y * 300.0,
            canonical_size: Vec2::splat(4.0), ..Default::default() };
        let moving = falling(before, falls, Vec2::Y, dt).unwrap();
        let tick_fall = moving.vel - before.vel;
        let result = prepare_flight(&world, moving, Vec2::Y, dt, falls, policy, &portals, None, Some(&tuning)).unwrap();
        assert_eq!(result.transfers.len(), 1);
        let [first, ..] = result.legs.as_slice() else { panic!() };
        let crossed = first.sample.time[0] + (first.sample.time[1] - first.sample.time[0])
            * match first.sample.travel { ae::LinearTravel::Prefix { until, .. } => until, _ => 1.0 };
        let rest = (1.0 - crossed) as f32;
        // It drifts at the middle of the tick's velocity: at the crossing it
        // is that plus the fall from the middle of the tick to the crossing.
        let at_crossing = moving.vel + tick_fall * (0.5 - rest);
        let expected = Vec2::new(at_crossing.y, 0.0) + tick_fall * (rest - 0.5);
        assert!(rest > 0.5, "the item crosses early in the tick: {crossed}");
        assert!((result.body.vel - expected).length() < 1e-2,
            "out of the wall at its fall so far, and falling down for the rest: {:?} vs {expected:?}", result.body.vel);
    }

    #[cfg(feature = "portal")]
    #[test]
    fn a_refused_recipient_prevents_item_motion_and_portal_events_until_repaired() {
        use ambition_portal2d::{PlacedPortal, PortalChannel, PortalChannelColor, PortalTuning,
            PortalBodyTransited};
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, insert_live_room_component};
        use ae::frame::thread::PieceBudget;
        let mut app = App::new();
        let room = LiveRoomInstance::ACTIVATION;
        insert_live_room_component(app.world_mut(), ae::RoomGeometry(ae::World::new(
            "item admission", Vec2::splat(1000.0), Vec2::ZERO, vec![])));
        app.insert_resource(ambition_time::WorldTime::new(0.05, 0.05));
        app.insert_resource(PortalTuning { min_exit_speed: 0.0, ..Default::default() });
        app.add_message::<PortalBodyTransited>();
        app.add_systems(Update, ground_item_physics);
        let portals = [
            PlacedPortal::fixed(PortalChannel::Authored(PortalChannelColor::Purple),
                Vec2::new(100.0, 100.0), -Vec2::X, 40.0).unwrap(),
            PlacedPortal::fixed(PortalChannel::Authored(PortalChannelColor::Yellow),
                Vec2::new(500.0, 100.0), Vec2::X, 20.0).unwrap(),
        ];
        // The pair's connection reflects, on both ends.
        let portals = portals.map(|p| PlacedPortal { convention: ae::frame::MapConvention::Reflection, ..p });
        let mut geometry = BodyGeometry::new();
        geometry.add_pair(Some(room), (portals[0].aperture(), portals[1].aperture()), ambition_platformer2d_core::frame::MapConvention::Reflection);
        for portal in portals { app.world_mut().spawn((portal, InRoomInstance(room))); }
        let item = app.world_mut().spawn((GroundItem::released(ambition_characters::held_items::test_held_item("axe"),
            Vec2::new(80.0, 100.0), Vec2::X * 2000.0, Vec2::new(2.0, 4.0)),
            response(), InRoomInstance(room))).id();
        let victim_pose = BodyKinematics { pos: Vec2::new(515.0, 100.0),
            canonical_size: Vec2::splat(4.0), ..Default::default() };
        let victim = app.world_mut().spawn((victim_pose,
            ae::CenteredAabb::new(victim_pose.pos, Vec2::splat(2.0)),
            ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health::new(100)),
            DamageableVolumes::body_box(Vec2::splat(2.0)), InRoomInstance(room))).id();
        geometry.set_body_budget(victim, PieceBudget { max_pieces: 0, ..PieceBudget::COMPOSED });
        app.insert_resource(geometry);
        let before = *app.world().get::<BodyKinematics>(item).unwrap();
        app.update();
        assert_eq!(*app.world().get::<BodyKinematics>(item).unwrap(), before);
        assert!(app.world().get::<ItemStruckBody>(item).is_none());
        assert!(app.world().resource::<Messages<PortalBodyTransited>>().is_empty());
        app.world_mut().resource_mut::<BodyGeometry>().set_body_budget(victim, PieceBudget::COMPOSED);
        app.update();
        let after = app.world().get::<BodyKinematics>(item).unwrap();
        assert_eq!(after.material.scale(), 0.5);
        assert!(after.material.reflected());
        assert_eq!(after.pos, Vec2::new(540.0, 100.0));
        assert_eq!(after.vel, Vec2::X * 1000.0);
        let sample = app.world().get::<ae::SweepSample>(item).unwrap();
        assert_eq!(sample.time, [1.0, 1.0]);
        assert!(sample.turn.is_none(), "the admitted flight is already consumed");
        assert!(after.material.orthogonal().x_axis.y.abs() > 0.1,
            "righting uses the free leg in the new root chart");
        let impact = app.world().get::<ItemStruckBody>(item).unwrap();
        assert_eq!(impact.bodies, vec![victim]);
        let spin_speed = 8.0 * (before.canonical_size * 0.5).length() * after.material.scale();
        assert!((impact.impact_speed - 1000.0).abs() <= spin_speed,
            "the physical contact speed includes the bounded righting motor: {}", impact.impact_speed);
        assert_eq!(app.world().resource::<Messages<PortalBodyTransited>>().len(), 1);
    }
}
