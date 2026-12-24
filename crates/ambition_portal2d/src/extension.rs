//! The portal domain's extension request adapters: a module's HELD pair of
//! portals ([`HeldPortalPairPort`]), and its lines of light that are no
//! portal ([`LightLinePort`]).
//!
//! A module asks for a pair each tick it wants one. This adapter spawns the
//! two [`PlacedPortal`]s, moves them to the asked places, and despawns them
//! when the module stops asking or its body is gone. Each pair is one
//! [`PortalLink`] of its owner, so the portal core gives it a channel pair of
//! the owner's live room and keeps it while it is held. The module never
//! holds an entity. See the port card on `ambition_portal_port`.
//!
//! A line of light is a look: this adapter keeps this tick's lines of each
//! body as a view on the body ([`HeldLightLines`]), and the presentation
//! draws them. The simulation spawns nothing for a line.

use std::sync::Arc;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;

use ambition_extension_host::{ExtensionAppExt, ExtensionOutbox, InBossConduct, InTechniqueExecution, LowersIn};
use ambition_extension_sdk::phases::{BOSS_CONDUCT, TECHNIQUE_EXECUTION};
use ambition_extension_sdk::Phase;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, SessionCommands, SpawnSessionScopedExt};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_portal_port::{LightLinePort, PortalEnd};
/// The held pair's request and its read-back, for a composition's script aliases.
pub use ambition_portal_port::{HeldPortalPairPort, HeldPortalPairsPort};
use bevy::prelude::*;
use crate::rooms::PortalRooms;

use crate::{link_hash, PlacedPortal, PortalChannel, PortalChannelColor, PortalLink, PortalLook};

/// Install the held pair and the lines of light in `boss_conduct`.
pub fn install_for_boss_conduct(app: &mut App) {
    install_held_pair_crossings(app);
    app.install_extension_request::<HeldPortalPairPort, _>(
        BOSS_CONDUCT,
        "ambition_portal2d",
        lower_held_portal_pairs::<InBossConduct>,
    )
    .install_extension_request::<LightLinePort, _>(BOSS_CONDUCT, "ambition_portal2d", lower_light_lines)
    .install_extension_observation::<ambition_portal_port::HeldPortalPairsPort>(
        BOSS_CONDUCT, "ambition_portal2d", held_pairs_of);
}

/// Install the held pair in `technique_execution`: a move's special can hold
/// a pair of portals open (a recovery).
pub fn install_for_technique_execution(app: &mut App) {
    install_held_pair_crossings(app);
    app.install_extension_request::<HeldPortalPairPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_portal2d",
        lower_held_portal_pairs::<InTechniqueExecution>,
    );
    app.install_extension_observation::<ambition_portal_port::HeldPortalPairsPort>(
        TECHNIQUE_EXECUTION, "ambition_portal2d", held_pairs_of)
    .install_extension_observation::<ambition_portal_port::RecoverySpacePort>(
        TECHNIQUE_EXECUTION, "ambition_portal2d", recovery_space_of,
    );
}

/// What a transit does to a held pair: the record counts the crossing, and a
/// pair that closes on use closes. It comes with the held-pair port, in the
/// extension host's schedule, so any composition that offers the port keeps
/// its `closes_on_use` contract. Installed once for both phases.
fn install_held_pair_crossings(app: &mut App) {
    if !app.is_plugin_added::<HeldPairCrossings>() {
        app.add_plugins(HeldPairCrossings);
    }
}

struct HeldPairCrossings;

impl Plugin for HeldPairCrossings {
    fn build(&self, app: &mut App) {
        app.add_message::<crate::PortalBodyTransited>();
        // The extension host runs in the simulation schedule.
        let sim = ambition_extension_host::extension_schedule(app.world())
            .expect("add ExtensionHostPlugin before installing the held portal pair");
        // After link resolution: a transit names its exit by channel.
        app.add_systems(sim, count_held_pair_crossings
            .run_if(any_with_component::<HeldPortalPairs>)
            .after(crate::PortalLinkResolution)
            .in_set(crate::PortalSet::Transited));
    }
}

fn recovery_space_of(world: &World, body: Entity) -> Option<ambition_portal_port::RecoverySpace> {
    let kin = world.get::<ae::BodyKinematics>(body)?;
    let room = world.get::<InRoomInstance>(body);
    ambition_platformer2d_world::collision::with_room_in_world(world, room, |room| {
        let geometry = room.solids()?;
        let solids = geometry.blocks.iter().filter(|block| ae::collision_semantics::is_full_collision_surface(block.kind)
            || block.kind == ae::world::BlockKind::OneWay)
            .map(|block| block.aabb)
            .chain(geometry.carried_support_bounds(ae::Vec2::Y, Some(body.to_bits())))
            .map(|bounds| [bounds.min.x, bounds.min.y, bounds.max.x, bounds.max.y])
            .collect();
        let match_seat = world.get::<ambition_platformer2d_shared_tangle::markers::MatchSeat>(body)
            .map(|seat| seat.0 as u32);
        let gravity = world.get::<ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>(body)
            .map_or(0.0, |frame| frame.get().acceleration().y);
        let terminal_speed = match world.get::<ae::MotionModel>(body) {
            Some(ae::MotionModel::AxisSwept(axis)) => axis.params.locomotion.max_fall_speed * kin.material.scale(),
            _ => f32::INFINITY,
        };
        Some(ambition_portal_port::RecoverySpace {
            half: kin.half_extent().into(), size: geometry.size.into(),
            spawn: geometry.spawn.into(),
            fall_limit: geometry.size.y + geometry.edges.fall, gravity, terminal_speed, match_seat, solids,
        })
    }).flatten()
}

/// The slots `scope`'s modules hold (`ambition.portal.held_pairs`): what the
/// adapter's record says, as of the last lowering.
fn held_pairs_of(world: &World, scope: Entity) -> Option<ambition_portal_port::HeldPairs> {
    // ⛔ A record is not a connection: an admitted pair is open only while
    // both its ends exist and are joined (off the dead channel).
    let usable = |end: Entity| world.get::<PlacedPortal>(end).is_some_and(|portal| {
        portal.is_open() && portal.channel != crate::UNRESOLVED_LINK_CHANNEL
    });
    let mut pairs: Vec<_> = world.get::<HeldPortalPairs>(scope).map_or_else(Vec::new, |held| {
        held.0.iter().map(|record| ambition_portal_port::HeldPairState {
            module: record.module.to_string(), slot: record.slot,
            outcome: match record.outcome {
                HeldPairOutcome::Open if !record.ends.iter().all(|end| usable(*end)) => HeldPairOutcome::Pending,
                outcome => outcome,
            },
            request: record.request,
            crossings: record.crossings,
            out_end: record.out_end.map(u32::from),
            visits: record.visits,
        }).collect()
    });
    pairs.sort_by(|a, b| (&a.module, a.slot).cmp(&(&b.module, b.slot)));
    pairs.dedup();
    Some(ambition_portal_port::HeldPairs { pairs })
}

/// The limb a held line of light is on (the port's own type).
pub use ambition_portal_port::LineOnLimb;

/// The lines of light that a body's modules asked for this tick
/// ([`LightLinePort`]): a view, which the presentation draws.
///
/// Derived: written again each tick from the module's record, which is
/// rollback state, and no simulation system reads it.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct HeldLightLines(pub Vec<HeldLightLine>);

#[derive(Clone, Debug, PartialEq)]
pub struct HeldLightLine {
    /// `provider::module/entry`: slots are per entry.
    pub entry: Arc<str>,
    pub slot: u32,
    /// Its middle.
    pub at: ae::Vec2,
    /// The side of the line that the room is on.
    pub normal: ae::Vec2,
    pub length: f32,
    /// The authored channel index whose colour it has.
    pub look: u8,
    /// The limb whose cut the line is on, when it is on one.
    pub on_limb: Option<LineOnLimb>,
}

/// See the port card on `LightLinePort`: each body's lines are the lines its
/// entries asked for this tick, and a body that asked for none has none.
/// A second line in one slot of one entry takes the place of the first.
fn lower_light_lines(
    mut commands: Commands,
    mut outbox: ResMut<ExtensionOutbox>,
    mut holders: Query<(Entity, &mut HeldLightLines)>,
) {
    let mut wanted: Vec<(Entity, Vec<HeldLightLine>)> = Vec::new();
    for s in outbox.drain::<LightLinePort>(&BOSS_CONDUCT) {
        let line = HeldLightLine {
            entry: s.entry.clone(),
            slot: s.value.slot,
            at: ae::Vec2::from(s.value.at),
            normal: ae::Vec2::from(s.value.normal),
            length: s.value.length,
            look: s.value.look,
            on_limb: s.value.on_limb.clone(),
        };
        let lines = match wanted.iter().position(|(owner, _)| *owner == s.scope) {
            Some(index) => &mut wanted[index].1,
            None => {
                wanted.push((s.scope, Vec::new()));
                &mut wanted.last_mut().expect("just pushed").1
            }
        };
        match lines.iter_mut().find(|held| held.entry == line.entry && held.slot == line.slot) {
            Some(held) => *held = line,
            None => lines.push(line),
        }
    }
    for (owner, mut held) in &mut holders {
        match wanted.iter().position(|(o, _)| *o == owner) {
            Some(index) => {
                let (_, lines) = wanted.swap_remove(index);
                if held.0 != lines {
                    held.0 = lines;
                }
            }
            None => {
                commands.entity(owner).try_remove::<HeldLightLines>();
            }
        }
    }
    for (owner, lines) in wanted {
        commands.entity(owner).try_insert(HeldLightLines(lines));
    }
}

/// The pairs a body's modules hold: the two portal entities this adapter
/// spawned for each (entry, slot). The module never sees these entities.
///
/// Rollback state: a rewind must restore which pair each slot holds, or the
/// replay spawns a second pair. The entity references are mapped
/// (`map.portal.held_pairs`); the checksum reads the entries and slots, not
/// the allocator-local entities.
#[derive(Component, Clone, Debug, Default)]
pub struct HeldPortalPairs(pub Vec<HeldPortalPairRecord>);

#[derive(Clone, Debug)]
pub struct HeldPortalPairRecord {
    /// `provider::module`, the module that holds it: slots are per module,
    /// so a module's entries (the one that opens a pair and the one that
    /// keeps it) name one pair by its slot.
    pub module: Arc<str>,
    pub slot: u32,
    /// The phase it is held in: only that phase's adapter releases it.
    pub phase: Phase,
    /// The two ends, in the order the module gave them.
    pub ends: [Entity; 2],
    /// It closes the first time a body comes out of it.
    pub closes_on_use: bool,
    /// The live room its holder asked it in: the lease, kept apart from the
    /// ends, which a room's retirement can remove while the holder arrives
    /// somewhere else (portal R5). `None` for a refusal with no room.
    pub room: Option<LiveRoomInstance>,
    /// Whether the slot's latest ask was taken (portal R5).
    pub request: HeldPairRequest,
    /// What became of the slot's ask. Anything but `Open` has no ends.
    /// Closed on use or fizzled, it is held closed, not spawned again, until
    /// its module stops asking; refused, it lasts one lowering and the next
    /// ask is judged again.
    pub outcome: HeldPairOutcome,
    /// Times the holder came out of this pair ([`count_held_pair_crossings`]).
    pub crossings: u32,
    /// The end it last came out of.
    pub out_end: Option<u8>,
    /// Times any other body came out of it.
    pub visits: u32,
}

impl HeldPortalPairRecord {
    /// A slot that holds no ends: its pair closed, fizzled or was refused.
    fn spent(&self) -> bool {
        self.outcome != HeldPairOutcome::Open
    }
}

use ambition_portal_port::{HeldPairOutcome, HeldPairRequest};

/// Keep `record` as `owner`'s, among the records this lowering adds.
fn add_record(new: &mut Vec<(Entity, Vec<HeldPortalPairRecord>)>, owner: Entity, record: HeldPortalPairRecord) {
    match new.iter_mut().find(|(o, _)| *o == owner) {
        Some((_, records)) => records.push(record),
        None => new.push((owner, vec![record])),
    }
}

impl bevy::ecs::entity::MapEntities for HeldPortalPairs {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        for record in &mut self.0 {
            for end in &mut record.ends {
                *end = mapper.get_mapped(*end);
            }
        }
    }
}

impl ae::snapshot::SnapshotCursor for HeldPortalPairs {
    fn encode_cursor(&self, out: &mut Vec<u8>) {
        ae::snapshot::put_u32(out, self.0.len() as u32);
        for record in &self.0 {
            ae::snapshot::put_str(out, &record.module);
            ae::snapshot::put_u32(out, record.slot);
            ae::snapshot::put_str(out, &record.phase.0);
            ae::snapshot::put_bool(out, record.closes_on_use);
            ae::snapshot::put_u32(out, record.outcome as u32);
            ae::snapshot::put_u32(out, record.room.map_or(u32::MAX, LiveRoomInstance::ordinal));
            ae::snapshot::put_u32(out, record.request as u32);
            ae::snapshot::put_u32(out, record.crossings);
            ae::snapshot::put_u32(out, record.out_end.map_or(u32::MAX, u32::from));
            ae::snapshot::put_u32(out, record.visits);
        }
    }
}

/// On a portal this adapter spawned: the body that holds it. A portal whose
/// holder is gone, or no longer holds it, is despawned.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldPortalOf(pub Entity);

impl bevy::ecs::entity::MapEntities for HeldPortalOf {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        self.0 = mapper.get_mapped(self.0);
    }
}

/// The link of `owner`'s pair in `slot` of `module`: its identity, from
/// which the portal core gives it a channel pair of its room.
pub fn held_pair_link(owner: &SimId, module: &str, slot: u32) -> PortalLink {
    PortalLink(link_hash(&format!("held_pair/{owner}/{module}/{slot}")))
}

/// The module of an entry's name, `provider::module/entry`.
fn module_of(entry: &str) -> &str {
    entry.rsplit_once('/').map_or(entry, |(module, _)| module)
}

/// See the port card on `HeldPortalPairPort`: release what was held in this
/// phase and not asked for this tick, close a pair that closes on use and
/// was used, make what is held what was asked, spawn what is asked for and
/// not held, and despawn a portal whose holder is gone.
///
/// ⛔ Two portals never share a place ([`PlacedPortal::opening_overlaps`]):
/// a pair whose ends would overlap each other, or a portal of its room that
/// is already open, fizzles. A new pair is not spawned; a held pair asked
/// into such a place closes. Either is spent, and stays closed while its
/// slot is asked for.
///
/// Each request is the whole of its pair this tick: its places, normals,
/// openings and looks. A pair is held only while an entry of its module asks
/// for it, so the pairs of a module that is no longer admitted (a reload that
/// removed it) are released: nothing can ask for them again.
///
/// ⛔ A pair is not released while a body straddles one of its ends: it
/// closes the first tick it is empty. Closed on a straddler, the part of the
/// body through it would be inside the host, and the repair that takes it out
/// may push it the other way, through a floor and out of the room.
#[allow(clippy::type_complexity)]
fn lower_held_portal_pairs<L: LowersIn>(
    mut commands: SessionCommands,
    mut outbox: ResMut<ExtensionOutbox>,
    time: Option<Res<ambition_time::WorldTime>>,
    live: PortalRooms,
    body_sizes: Query<&ae::BodyKinematics>,
    interests: Query<&ambition_platformer2d_shared_tangle::markers::CastFramingInterest>,
    mut holders: Query<(Entity, &mut HeldPortalPairs)>,
    ids: Query<&SimId>,
    mut portals: Query<(Entity, &HeldPortalOf, &mut PlacedPortal, &mut PortalLook)>,
    rooms: Query<&InRoomInstance>,
    others: Query<(Entity, &PlacedPortal), Without<HeldPortalOf>>,
    straddlers: Query<(Entity, &crate::PortalTransit, &ae::BodyKinematics)>,
    cooling: Query<(Entity, &crate::PortalTransitCooldown)>,
) {
    let submitted = outbox.drain::<HeldPortalPairPort>(&L::PHASE);
    // Ends this system closes this tick. A despawn is a command, so the
    // queries still hold them; an asked pair is judged against what stays,
    // so a pair released this tick does not refuse its replacement.
    let mut retiring: Vec<Entity> = Vec::new();
    // ⛔ A pair's lease is of its holder's room. A holder that moved to
    // another live room no longer holds the pair it left behind: the pair is
    // released there, and its ask opens a new pair in the holder's room, so a
    // moved caster never edits another room's ends.
    // The record's own room says so, not a surviving end: a retired room
    // takes both ends with it, and the record must still read as left behind.
    let foreign = |owner: Entity, r: &HeldPortalPairRecord| r.room.is_some() && r.room != live.of(owner);
    let asked = |owner: Entity, r: &HeldPortalPairRecord| {
        live.allows(owner)
            && !foreign(owner, r)
            && submitted.iter().any(|s| s.scope == owner && module_of(&s.entry) == &*r.module && s.value.slot == r.slot)
    };
    // The approach latch can start before material reaches the aperture.
    let occupied_at = |portal: &PlacedPortal, room| {
        portal.is_open() && straddlers.iter().any(|(body, transit, kin)| {
            if transit.straddling != portal.channel || live.of(body) != room {
                return false;
            }
            let material = kin.canonical_material()
                .and_then(|volume| ae::frame::thread::map_volume(&volume, &kin.material_map()?));
            material.map_or(true, |volume| ae::frame::thread::reaches_through(&volume, &portal.aperture()))
        })
    };
    for (owner, mut held) in &mut holders {
        // A refusal is this phase's last answer, not a hold: its slot's next
        // ask is judged again.
        let refused = |r: &HeldPortalPairRecord| r.phase == L::PHASE
            && matches!(r.outcome, HeldPairOutcome::RefusedInvalid | HeldPairOutcome::RefusedNoRoom);
        if held.0.iter().any(refused) {
            held.0.retain(|r| !refused(r));
        }
        if held.0.iter().all(|r| r.phase != L::PHASE || asked(owner, r)) {
            continue;
        }
        let straddled = |r: &HeldPortalPairRecord| {
            r.ends.iter().any(|end| {
                portals.get(*end).is_ok_and(|(_, _, portal, _)| {
                    occupied_at(portal, rooms.get(*end).ok().map(|r| r.0))
                })
            })
        };
        held.0.retain(|r| {
            if r.phase != L::PHASE || asked(owner, r) {
                return true;
            }
            let keep = straddled(r);
            if !keep {
                for end in r.ends {
                    if let Ok(mut e) = commands.get_entity(end) {
                        e.try_despawn();
                    }
                }
                retiring.extend(r.ends);
            } else {
                for end in r.ends.into_iter().filter(|end| interests.contains(*end)) {
                    commands.entity(end).remove::<ambition_platformer2d_shared_tangle::markers::CastFramingInterest>();
                }
            }
            keep
        });
    }
    // ⛔ A portal whose holder is gone, or that its holder no longer holds:
    // a body that is despawned takes its record with it, and its portals
    // must not stay open. The same drain as a release (portal R5): a pair
    // with a body in it closes once the body is out, so losing the issuer
    // never cuts a straddler in two.
    for (portal, of, placed, _) in &portals {
        let held = holders
            .get(of.0)
            .is_ok_and(|(_, held)| held.0.iter().any(|r| r.ends.contains(&portal)));
        let room = rooms.get(portal).ok().map(|r| r.0);
        if held {
            continue;
        }
        let occupied = occupied_at(placed, room) || portals.iter().any(|(end, _, partner, _)| {
            partner.channel == placed.channel.partner() && rooms.get(end).ok().map(|r| r.0) == room
                && occupied_at(partner, room)
        });
        if !occupied {
            commands.entity(portal).try_despawn();
            retiring.push(portal);
        }
    }

    let Some(scope) = commands.spawn_scope() else {
        return;
    };
    // Every portal open now, with its room: what an asked end must not
    // overlap. Kept as pairs open and move this tick.
    let mut open: Vec<(Entity, Option<LiveRoomInstance>, PlacedPortal)> = others
        .iter()
        .chain(portals.iter().map(|(entity, _, portal, _)| (entity, &*portal)))
        .filter(|(entity, _)| !retiring.contains(entity))
        .map(|(entity, portal)| (entity, rooms.get(entity).ok().map(|r| r.0), portal.clone()))
        .collect();
    let mut fizzled: Vec<(Entity, Arc<str>, u32)> = Vec::new();
    // Held slots whose ask this tick was refused, and those whose ask was taken.
    let mut rejected: Vec<(Entity, Arc<str>, u32)> = Vec::new();
    let mut applied: Vec<(Entity, Arc<str>, u32)> = Vec::new();
    let mut waiting: Vec<(Entity, Arc<str>, u32)> = Vec::new();
    let mut new: Vec<(Entity, Vec<HeldPortalPairRecord>)> = Vec::new();
    for s in &submitted {
        if !live.allows(s.scope) { continue; }
        let pair = &s.value;
        let held = holders
            .get(s.scope)
            .ok()
            .and_then(|(_, h)| h.0.iter().find(|r| &*r.module == module_of(&s.entry) && r.slot == pair.slot).cloned());
        let refusal = |outcome| HeldPortalPairRecord {
            module: Arc::from(module_of(&s.entry)), slot: pair.slot, phase: L::PHASE,
            ends: [Entity::PLACEHOLDER; 2], closes_on_use: pair.closes_on_use, outcome, room: live.of(s.scope),
            request: HeldPairRequest::Applied, crossings: 0, out_end: None, visits: 0,
        };
        let mut prepared = match as_portals(&pair.ends) {
            Ok(prepared) => prepared,
            Err(fault) => {
                warn!("extension entry {} asked for an invalid portal pair: {fault:?}; refused", s.entry);
                // A held pair keeps its ends, and its receipt names this
                // ask as the one refused; a new ask is answered.
                match held {
                    Some(_) => rejected.push((s.scope, Arc::from(module_of(&s.entry)), pair.slot)),
                    None => add_record(&mut new, s.scope, refusal(HeldPairOutcome::RefusedInvalid)),
                }
                continue;
            }
        };
        let rim = if pair.guide_rims { ae::frame::thread::RimResponse::GuideInward }
            else { ae::frame::thread::RimResponse::Solid };
        let opening = (pair.opening_s > 0.0).then_some(0.0);
        for portal in &mut prepared {
            portal.opening = opening;
            portal.rim = rim;
        }
        let dt = time.as_deref().map_or(0.0, ambition_time::WorldTime::sim_dt);
        let interest = |portal: &PlacedPortal| {
            use ambition_platformer2d_shared_tangle::markers::CastFramingInterest;
            let approach = |end: &PortalEnd| {
                let at = ae::Vec2::from(end.at);
                let n = ae::Vec2::from(end.normal).normalize_or_zero();
                let along = n.perp().abs() * (end.half_length + 20.0);
                let front = at + n * 104.0;
                ae::Aabb { min: at.min(front) - along, max: at.max(front) + along }
            };
            pair.frame_cast.then(|| {
                let half = body_sizes.get(s.scope).map_or(ae::Vec2::ZERO, |kin| kin.size() * 0.5);
                let emergence = portal.pos + portal.normal * (half.dot(portal.normal.abs()) + 12.0);
                let along = portal.normal.perp().abs() * portal.half_length;
                CastFramingInterest {
                    owner: s.scope,
                    bounds: ae::Aabb {
                        min: (portal.pos - along).min(emergence - half),
                        max: (portal.pos + along).max(emergence + half),
                    },
                    approach: portal.is_open().then(|| pair.ends.each_ref().map(approach)),
                }
            })
        };
        if let Some(record) = held {
            // Kept only for a straddler in the room it was left in.
            if record.spent() || foreign(s.scope, &record) {
                continue;
            }
            let room = live.of(s.scope);
            if fizzles(&open, &prepared, &record.ends, room) {
                for end in record.ends {
                    if let Ok(mut e) = commands.get_entity(end) {
                        e.try_despawn();
                    }
                }
                open.retain(|(entity, ..)| !record.ends.contains(entity));
                retiring.extend(record.ends);
                fizzled.push((s.scope, record.module.clone(), record.slot));
                applied.push((s.scope, record.module.clone(), record.slot));
                continue;
            }
            // ⛔ An opening does not shrink onto a body in it: the part of
            // the body past the plane would be cut into the host beside the
            // smaller opening, and taken out of it the wrong way. It shrinks
            // once the pair is empty.
            let straddled = record.ends.iter().any(|end| {
                portals.get(*end).is_ok_and(|(_, _, portal, _)| {
                    let room = rooms.get(*end).ok().map(|r| r.0);
                    straddlers.iter().any(|(body, transit, _)| transit.straddling == portal.channel && live.of(body) == room)
                })
            });
            // Held: each end is what was asked this tick, in place, normal,
            // opening and look. Written only where it changed, so an
            // unchanged pair is not marked changed. Every edit is a cut at the
            // tick's start (the step samples the end it is given), and a
            // narrower opening asked over a body waits, which the receipt says.
            let mut held_open = false;
            for (index, (end, asked)) in record.ends.iter().zip(&pair.ends).enumerate() {
                if let Ok((_, _, mut portal, mut look)) = portals.get_mut(*end) {
                    let at = ae::Vec2::from(asked.at);
                    let normal = ae::Vec2::from(asked.normal);
                    // A place or turn that is asked is a jump, not a host's
                    // motion: the tick starts there, so eviction sees it.
                    if portal.pos != at || portal.normal != prepared[index].normal {
                        portal.place_at(at, normal).expect("the complete pair passed placement validation");
                    }
                    held_open |= straddled && asked.half_length < portal.half_length;
                    let half_length = if straddled { asked.half_length.max(portal.half_length) } else { asked.half_length };
                    if portal.half_length != half_length {
                        portal.half_length = half_length;
                    }
                    if let Some(half_thickness) = asked.half_thickness.filter(|t| *t != portal.half_thickness) {
                        portal.half_thickness = half_thickness;
                    }
                    if let Some(progress) = portal.opening.filter(|p| *p < 1.0) {
                        portal.opening = Some((progress + dt / pair.opening_s.max(f32::EPSILON)).min(1.0));
                    }
                    if portal.rim != rim {
                        portal.rim = rim;
                    }
                    let wanted_interest = interest(&portal);
                    if wanted_interest.as_ref() != interests.get(*end).ok() {
                        if let Some(region) = wanted_interest {
                            commands.entity(*end).insert(region);
                        } else {
                            commands.entity(*end).remove::<ambition_platformer2d_shared_tangle::markers::CastFramingInterest>();
                        }
                    }
                    let want = PortalLook(PortalChannel::Authored(PortalChannelColor::Indexed(pair.looks[index])));
                    if *look != want {
                        *look = want;
                    }
                    if let Some(seen) = open.iter_mut().find(|(entity, ..)| entity == end) {
                        seen.2 = portal.clone();
                    }
                }
            }
            if held_open {
                waiting.push((s.scope, record.module.clone(), record.slot));
            } else {
                applied.push((s.scope, record.module.clone(), record.slot));
            }
            continue;
        }
        if new
            .iter()
            .any(|(o, records)| *o == s.scope && records.iter().any(|r| &*r.module == module_of(&s.entry) && r.slot == pair.slot))
        {
            continue;
        }
        // ⛔ SUBMITTED IS NOT APPLIED: a body with no simulation identity has
        // no stable link, and a body in no live room has no room to open in.
        let (Ok(owner_id), Some(room)) = (ids.get(s.scope), live.of(s.scope)) else {
            warn!(
                "extension entry {} asked for a held portal pair for {:?}, which has no simulation identity or live room; refused",
                s.entry, s.scope
            );
            add_record(&mut new, s.scope, refusal(HeldPairOutcome::RefusedNoRoom));
            continue;
        };
        let module = module_of(&s.entry);
        if fizzles(&open, &prepared, &[], Some(room)) {
            let record = HeldPortalPairRecord {
                module: Arc::from(module),
                slot: pair.slot,
                phase: L::PHASE,
                ends: [Entity::PLACEHOLDER; 2],
                closes_on_use: pair.closes_on_use,
                outcome: HeldPairOutcome::Fizzled,
                room: Some(room),
                request: HeldPairRequest::Applied,
                crossings: 0,
                out_end: None,
                visits: 0,
            };
            add_record(&mut new, s.scope, record);
            continue;
        }
        let link = held_pair_link(owner_id, module, pair.slot);
        let ends = [0usize, 1].map(|index| {
            let mut spawned = commands
                .spawn_room_in_session(
                    scope.in_room(Some(room)),
                    (
                        prepared[index].clone(),
                        link,
                        PortalLook(PortalChannel::Authored(PortalChannelColor::Indexed(pair.looks[index]))),
                        HeldPortalOf(s.scope),
                        SimId::singleton("held_portal", &format!("{owner_id}/{module}/{}/{index}", pair.slot)),
                        Name::new(format!("held portal {index} of {module} slot {}", pair.slot)),
                    ),
                );
            if let Some(region) = interest(&prepared[index]) {
                spawned.insert(region);
            }
            spawned.id()
        });
        for (entity, end) in ends.iter().zip(prepared) {
            open.push((*entity, Some(room), end));
        }
        let record = HeldPortalPairRecord {
            module: Arc::from(module),
            slot: pair.slot,
            phase: L::PHASE,
            ends,
            closes_on_use: pair.closes_on_use,
            outcome: HeldPairOutcome::Open,
            room: Some(room),
            request: HeldPairRequest::Applied,
            crossings: 0,
            out_end: None,
            visits: 0,
        };
        add_record(&mut new, s.scope, record);
    }
    // ⛔ A closed pair's occurrence ends with it, by whichever road it closed
    // (used, released, orphaned or fizzled) — so this runs after them all. A body's cooldown names the
    // pair it crossed by channel, and a pair opened later in its room (its
    // slot asked again) can resolve to the same channel: the cooldown would
    // hold the body out of a pair it never crossed.
    let closed: Vec<(Option<LiveRoomInstance>, PortalChannel)> = retiring
        .iter()
        .filter_map(|end| portals.get(*end).ok().map(|(_, _, portal, _)| (live.of(*end), portal.channel)))
        .collect();
    if !closed.is_empty() {
        for (body, cooldown) in &cooling {
            let room = live.of(body);
            if closed.iter().any(|(r, channel)| *r == room && (cooldown.pair == *channel || cooldown.pair == channel.partner())) {
                commands.entity(body).remove::<crate::PortalTransitCooldown>();
            }
        }
    }
    for (receipt, slots) in [
        (HeldPairRequest::RejectedInvalid, rejected),
        (HeldPairRequest::HeldOccupied, waiting),
        (HeldPairRequest::Applied, applied),
    ] {
        for (owner, module, slot) in slots {
            // Written only where it changes: a held pair asked every tick is
            // not marked changed every tick.
            let Ok((_, mut held)) = holders.get_mut(owner) else { continue };
            let stale = |r: &HeldPortalPairRecord| r.module == module && r.slot == slot && r.request != receipt;
            if held.0.iter().any(stale) {
                if let Some(record) = held.0.iter_mut().find(|r| stale(r)) { record.request = receipt; }
            }
        }
    }
    for (owner, module, slot) in fizzled {
        if let Ok((_, mut held)) = holders.get_mut(owner) {
            if let Some(record) = held.0.iter_mut().find(|r| r.module == module && r.slot == slot) {
                record.outcome = HeldPairOutcome::Fizzled;
            }
        }
    }
    for (owner, records) in new {
        if let Ok((_, mut held)) = holders.get_mut(owner) {
            held.0.extend(records);
        } else {
            commands.entity(owner).insert(HeldPortalPairs(records));
        }
    }
}

/// The two ends a module asks for, as the portals they would be.
fn as_portals(ends: &[PortalEnd; 2]) -> Result<[PlacedPortal; 2], ae::frame::NumericFault> {
    let prepare = |end: &PortalEnd| {
        let mut portal = PlacedPortal::fixed(
            crate::UNRESOLVED_LINK_CHANNEL, ae::Vec2::from(end.at), ae::Vec2::from(end.normal), end.half_length,
        )?;
        if let Some(half_thickness) = end.half_thickness {
            if !half_thickness.is_finite() { return Err(ae::frame::NumericFault::NonFinite); }
            if half_thickness <= 0.0 { return Err(ae::frame::NumericFault::InvalidScale); }
            portal.half_thickness = half_thickness;
        }
        Ok(portal)
    };
    Ok([prepare(&ends[0])?, prepare(&ends[1])?])
}

/// Would the pair `asked` fizzle: do its ends overlap each other, or a portal
/// open in its `room` that is not one of its own (`own`)? A portal in no
/// room is in every room.
fn fizzles(
    open: &[(Entity, Option<LiveRoomInstance>, PlacedPortal)],
    asked: &[PlacedPortal; 2],
    own: &[Entity],
    room: Option<LiveRoomInstance>,
) -> bool {
    asked[0].opening_overlaps(&asked[1])
        || open.iter().any(|(entity, in_room, portal)| {
            !own.contains(entity)
                && (in_room.is_none() || *in_room == room)
                && asked.iter().any(|end| end.opening_overlaps(portal))
        })
}

#[cfg(test)]
mod tests;

/// Count each transit out of a held pair on the pair's record: the holder's
/// own (and the end it came out of) or another body's, and close a pair that
/// closes on use. In `PortalSet::Transited`, the tick of the transit, so the
/// holder's next invocation reads it (`ambition.portal.held_pairs`): the
/// transit message lives one tick, and the lowering runs before the transit.
///
/// A transit names the pair by the channel it came out of, which is unique
/// in its room; the record's room is its lease.
pub(crate) fn count_held_pair_crossings(
    mut commands: Commands,
    mut transits: ReplayMessageReader<crate::PortalBodyTransited>,
    live: PortalRooms,
    mut holders: Query<(Entity, &mut HeldPortalPairs)>,
    portals: Query<&PlacedPortal>,
) {
    for transit in transits.read() {
        let room = live.of(transit.body);
        for (holder, mut held) in &mut holders {
            let found = held.0.iter().enumerate().find_map(|(at, record)| {
                (record.outcome == HeldPairOutcome::Open && record.room == room).then_some(())?;
                let end = record.ends.iter().position(|end| {
                    portals.get(*end).is_ok_and(|portal| portal.channel == transit.transfer.exit_channel)
                })?;
                Some((at, end))
            });
            let Some((at, end)) = found else { continue };
            let record = &mut held.0[at];
            if holder == transit.body {
                record.crossings = record.crossings.wrapping_add(1);
                record.out_end = Some(end as u8);
            } else {
                record.visits = record.visits.wrapping_add(1);
            }
            if record.closes_on_use {
                for end in record.ends {
                    if let Ok(mut end) = commands.get_entity(end) {
                        end.try_despawn();
                    }
                }
                record.outcome = HeldPairOutcome::ClosedOnUse;
            }
            break;
        }
    }
}
