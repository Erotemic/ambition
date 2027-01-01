//! A move that teleports its owner, with the ledge assist a recovery needs.
//!
//! ⭐⭐ THE OTHER HALF OF `ambition_entity_catalog::smash_teleport`. The key and its
//! params are what a MOVESET authors; resolving a destination against the
//! collision world is engine work, and it belongs HERE rather than in a game
//! crate because [`blink_target`](ambition_platformer2d_core::movement::blink_target) is already the one
//! teleport rule every controller shares. A second implementation of "how far
//! does a teleport actually go" is exactly the shape this repository keeps
//! paying for.
//!
//! ⭐⭐ AND THE LEDGE ASSIST IS THE POINT. Jon, 2026-08-27: *"We need to be sure
//! we have some sort of aim assist when the blinks are aimed at a ledge."* A
//! teleport recovery aimed at a platform edge either lands on it or dies a few
//! pixels under it, and that margin is a stick angle no player can hold. Within
//! the authored radius the arrival is placed STANDING on the ledge instead.

use bevy::prelude::*;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;

use ambition_characters::brain::{ActionRequest, ActorActionMessage, SpecialActionSpec};
use ambition_entity_catalog::smash_teleport::{TeleportParams, TELEPORT};
use ambition_platformer2d_core::{self as ae, AabbExt};

/// Snap an arrival onto a nearby ledge.
///
/// A "ledge" is the TOP FACE of a solid the fighter could stand on. The
/// candidate is that face directly under the destination, and the arrival is
/// placed standing on it.
///
/// ⛔⛔ IT ONLY EVER LIFTS, and getting that sign right is the whole feature.
/// `+y` is gravity-DOWN, so the ledge this catches is the one whose top face is
/// ABOVE the FEET of the arrival — the fighter fell SHORT, by a few pixels or by
/// the whole body, which is the miss a recovery actually makes. The first version of this function had
/// the comparison the other way round and would have snapped a fighter who
/// CLEARED the platform back down onto it: the assist taking the stage away from
/// you, and every "it refuses" test still passing.
///
/// It refuses in three cases that all look like success from inside a naive
/// version:
///
/// - a destination that is ALREADY supported needs no help, and moving it would
///   be the assist choosing a different platform than the player did;
/// - a ledge BELOW the feet is one the fighter cleared, and pulling them
///   down onto it would end a recovery that had already succeeded;
/// - a placement that would EMBED the body in something is worse than the miss
///   it was trying to fix.
///
/// Deterministic by construction: blocks are scanned in world order and ties are
/// broken by the first index, never by "whichever was closer than the last".
pub fn ledge_assisted_arrival(
    world: &ae::World,
    destination: ae::Vec2,
    half: ae::Vec2,
    radius: f32,
    gravity_dir: ae::Vec2,
) -> ae::Vec2 {
    if radius <= 0.0 {
        return destination;
    }
    // The two axes of the frame this arrival is happening in. `along` is the
    // support axis (gravity), `across` the face it lands on.
    let down = gravity_dir.normalize_or_zero();
    let down = if down == ae::Vec2::ZERO {
        ae::Vec2::new(0.0, 1.0)
    } else {
        down
    };
    let across = ae::Vec2::new(-down.y, down.x);

    if stands(world, destination, half, down) {
        return destination;
    }

    let mut best: Option<(f32, ae::Vec2)> = None;
    for block in &world.blocks {
        if !matches!(block.kind, ae::BlockKind::Solid | ae::BlockKind::OneWay) {
            continue;
        }
        // The point on this block's SUPPORT face nearest the destination: its
        // head face (the anti-gravity one a falling body lands on), clamped to
        // the block's own extent across that face.
        let (b_lo, b_hi) = span_across(block.aabb, across);
        let want = destination.dot(across).clamp(b_lo, b_hi);
        let surface = across * want + down * block.aabb.head_coord(down);
        // ⛔ TOWARD THE ANTI-GRAVITY SIDE ONLY, AND BY THE FEET. A surface
        // further along gravity than the feet is one the fighter CLEARED, and dragging them onto it
        // would end a recovery that had already worked. Written against the
        // gravity axis rather than `y`: the teleport itself has always aimed in
        // the resolved frame, and this half searched the world's `+y` faces —
        // so under flipped or sideways gravity the ability aimed one way and
        // its assist looked the other.
        let (middle, face) = (destination.dot(down), surface.dot(down));
        let feet = middle + half.dot(down.abs()).abs();
        if face > feet {
            continue;
        }
        // A lip between the middle and the feet is as near as it can be.
        let short = (middle - face).max(0.0);
        let distance = ae::Vec2::new(destination.dot(across) - want, short).length();
        if distance > radius {
            continue;
        }
        // Feet exactly on that face, body centred across it.
        let landing =
            across * want + down * (block.aabb.head_coord(down) - half.dot(down.abs()).abs());
        let box_at = ae::Aabb::new(landing, half);
        let embeds = world.blocks.iter().any(|b| {
            ae::collision_semantics::is_full_collision_surface(b.kind) && box_at.strict_intersects(b.aabb)
        });
        if embeds {
            continue;
        }
        if best.is_none_or(|(best_distance, _)| distance < best_distance) {
            best = Some((distance, landing));
        }
    }
    best.map_or(destination, |(_, landing)| landing)
}

/// A box's extent projected onto the ACROSS axis, low first.
///
/// ⛔ BOTH CORNERS, because `across` may point either way along a world axis
/// and a min/max read off `.left()`/`.right()` is only correct for one of them.
fn span_across(b: ae::Aabb, across: ae::Vec2) -> (f32, f32) {
    let c = b.center().dot(across);
    let half = (b.half_size().x * across.x).abs() + (b.half_size().y * across.y).abs();
    (c - half, c + half)
}

/// One body the ambush can see: everything [`ambush_arrival`] needs to decide
/// whether it may be targeted and where behind it lands.
///
/// ⭐ THE TELEPORTER IS IN THIS LIST TOO, and that is why the chooser below
/// takes two of these rather than eight loose arguments. Its faction, team and
/// driver are read from its own row instead of by widening the MUTABLE body
/// query to carry three components a teleport does not otherwise touch, and
/// "who may I ambush" then reads as one call between two peers.
struct FoeCandidate {
    entity: Entity,
    pos: ae::Vec2,
    /// The half of the body on its OWN axes: x on its side axis, y toward its
    /// DOWN. [`ambush_arrival`] lays it on the frame of the teleporter.
    half: ae::Vec2,
    faction: ambition_characters::actor::ActorFaction,
    team: Option<ambition_combat::targeting::MatchTeam>,
    driving: Option<ambition_characters::control::DrivingParticipant>,
    sim: Option<ambition_platformer2d_shared_tangle::sim_id::SimId>,
}

impl FoeCandidate {
    /// May this body ambush `other`?
    ///
    /// ⛔ THE ONE RELATIONSHIP POLICY — the same `combat_relation` call the
    /// damage side makes, so a teammate cannot become a target here after
    /// ceasing to be one there. `Neutral` is not a foe: a body that is merely
    /// *hittable* is not someone this move was aimed at.
    fn may_ambush(&self, other: &FoeCandidate) -> bool {
        other.entity != self.entity
            && ambition_combat::targeting::combat_relation(
                None,
                ambition_combat::targeting::Combatant {
                    faction: self.faction,
                    driver: self.driving.as_ref(),
                    team: self.team.as_ref(),
                },
                None,
                other.entity,
                ambition_combat::targeting::Combatant {
                    faction: other.faction,
                    driver: other.driving.as_ref(),
                    team: other.team.as_ref(),
                },
            ) == ambition_combat::targeting::CombatRelation::Foe
    }

    /// The FEET of this body on the DOWN axis `down`.
    fn feet_on(&self, down: ae::Vec2) -> f32 {
        self.pos.dot(down) + self.half.y
    }
}

/// Where an ambush arrives, and which way it looks once there.
struct Ambush {
    arrival: ae::Vec2,
    /// ⭐ TURNED TO FACE HIM. Arriving behind someone still looking the way you
    /// were thrown is an ambush that lands with its back to the fight, and every
    /// follow-up the move exists to set up would come out backwards.
    facing: f32,
}

/// Get behind the nearest foe within `reach`, or `None` when there is nobody to
/// get behind.
///
/// ⛔⛔ `reach` IS A RANGE, NOT A LEASH. It used to be a cap on how far the
/// teleport travelled, which sounds like the same rule and is not: a foe 900px
/// away with a 320px reach put the fighter 320px along the line to him —
/// *in front of* him, or inside him, having spent the move to walk into the
/// worst position on the stage. A foe past the reach is not a target, and the
/// move refuses exactly as it refuses when the stage is empty.
///
/// ⛔ EDGES, NOT CENTRES, ON BOTH AXES. `gap` is measured between the two
/// bodies' near faces, so the same authored number reads the same behind a
/// small body and a large one; and the arrival's FEET are placed at the foe's
/// feet rather than its centre, so ambushing someone twice her height does not
/// leave her buried to the waist or standing on his shoulders.
///
/// ⛔⛔ THE SCAN IS ORDERED BY `SimId`, NOT BY QUERY ORDER. Bevy's iteration
/// order is not stable and under rollback the raw `Entity` ids are not stable
/// either, so an exact-distance tie decided by either would resolve differently
/// on a rewind and desync the match. This is the same discipline
/// `select_actor_targets` states for the same reason.
///
/// ⛔ AND "BEHIND" IS THE FAR SIDE FROM THE TELEPORTER, not the far side from
/// the foe's facing. A fighter who turns to meet you does not thereby drag you
/// around to their front; the ambush is decided by where the attacker came
/// from, which is the thing the attacker controls.
///
/// THE FRAME IS THE TELEPORTER'S. `down` is her DOWN: "behind" is on her side
/// axis and the feet are on her DOWN axis, so in a room whose gravity is
/// turned she arrives past him along the floor they share. The foe is
/// measured in her frame: the chooser has no DOWN of a foe.
fn ambush_arrival(
    me: &FoeCandidate,
    candidates: &[FoeCandidate],
    reach: f32,
    gap: f32,
    facing: f32,
    down: ae::Vec2,
    in_front: bool,
) -> Option<Ambush> {
    let mut ordered: Vec<&FoeCandidate> = candidates.iter().filter(|c| me.may_ambush(c)).collect();
    ordered.sort_by(|a, b| match (&a.sim, &b.sim) {
        (Some(x), Some(y)) => x.cmp(y),
        // A body with no `SimId` is not in the rollback sweep at all, so it
        // cannot be the source of a desync — but it still has to sort somewhere,
        // and last is the choice that leaves the tracked bodies' order untouched.
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.entity.cmp(&b.entity),
    });
    let mut best: Option<(f32, &FoeCandidate)> = None;
    for foe in ordered {
        let distance = me.pos.distance_squared(foe.pos);
        if distance > reach * reach {
            continue;
        }
        // Strictly nearer wins, so the `SimId` order above breaks an exact tie.
        if best.is_none_or(|(nearest, _)| distance < nearest) {
            best = Some((distance, foe));
        }
    }
    let (_, foe) = best?;
    // Behind = further along the line the attacker was already on. Directly
    // above or below him there is no such line, and the tiebreak is where she is
    // LOOKING: an ambush carries past him the way she was already facing.
    let frame = ae::AccelerationFrame::new(down);
    let (my_side, foe_side) = (me.pos.dot(frame.side), foe.pos.dot(frame.side));
    let side = if foe_side > my_side {
        1.0
    } else if foe_side < my_side {
        -1.0
    } else if facing != 0.0 {
        facing.signum()
    } else {
        1.0
    };
    // "In front" is the side she came from.
    let side = if in_front { -side } else { side };
    Some(Ambush {
        arrival: frame.side * (foe_side + side * (foe.half.x + me.half.x + gap))
            + frame.down * (foe.feet_on(frame.down) - me.half.y),
        facing: -side,
    })
}

/// Recognise an authored teleport and move the body.
///
/// ⛔ IT RUNS WHERE EVERY OTHER `ActorActionMessage` CONSUMER RUNS, so a
/// teleport authored on a move's timeline fires on the frame the move says and
/// not a phase later.
/// Whether `message` asks for the teleport special.
fn is_teleport(message: &ActorActionMessage) -> bool {
    let ActionRequest::Special { spec, .. } = &message.request else {
        return false;
    };
    let SpecialActionSpec::Special(key) = spec;
    key.as_str() == TELEPORT
}

/// An aim this near to straight, level or a diagonal is made exact.
const EXACT_AIM_DEGREES: f32 = 8.0;

/// The direction of a tapped teleport: the aim of the window, or up.
fn teleport_aim(aim: Option<ae::Vec2>, down: ae::Vec2) -> ae::Vec2 {
    aim.map(|local| ae::AccelerationFrame::new(down).to_world(exact_aim(local)).normalize_or_zero())
        .filter(|direction| *direction != ae::Vec2::ZERO)
        .unwrap_or(-down)
}

/// `aim` on the nearest of the eight exact directions, if it is close to one.
fn exact_aim(aim: ae::Vec2) -> ae::Vec2 {
    use std::f32::consts::FRAC_PI_4;
    let angle = aim.y.atan2(aim.x);
    let exact = (angle / FRAC_PI_4).round() * FRAC_PI_4;
    if (angle - exact).abs() > EXACT_AIM_DEGREES.to_radians() {
        return aim;
    }
    // Components that are exactly 0 or equal, not the sine of a rounded angle.
    let unit = |v: f32| if v.abs() < 0.5 { 0.0 } else { v.signum() };
    ae::Vec2::new(unit(exact.cos()), unit(exact.sin()))
}

/// Is there something to stand on under `at`, at any depth?
fn ground_below(world: &ae::World, at: ae::Vec2, half: ae::Vec2, down: ae::Vec2) -> bool {
    let across = ae::Vec2::new(-down.y, down.x);
    let (lo, hi) = span_across(ae::Aabb::new(at, half), across);
    let feet = at.dot(down) + half.dot(down.abs()).abs();
    world.blocks.iter().any(|block| {
        let (b_lo, b_hi) = span_across(block.aabb, across);
        matches!(block.kind, ae::BlockKind::Solid | ae::BlockKind::OneWay)
            && b_hi > lo
            && b_lo < hi
            && block.aabb.head_coord(down) >= feet - 2.0
    })
}

/// The arrival of a tap: along the aim, or turned by at most
/// `params.aim_assist_degrees` if only the turned way comes to stand.
fn tapped_arrival(
    world: &ae::World,
    from: ae::Vec2,
    half: ae::Vec2,
    direction: ae::Vec2,
    params: &TeleportParams,
    down: ae::Vec2,
) -> ae::Vec2 {
    let arrive = |direction: ae::Vec2| {
        let to = from + direction * params.distance;
        let swept = ae::movement::swept_blink_arrival(world, from, half, &ae::AbilitySet::default(), to);
        ledge_assisted_arrival(world, swept, half, params.ledge_assist, down)
    };
    let straight = arrive(direction);
    if params.aim_assist_degrees <= 0.0 || ground_below(world, straight, half, down) {
        return straight;
    }
    // The smallest turn first. A turn that only comes over the ground from
    // above is not a rescue: the arrival must be ON the lip.
    let steps = (params.aim_assist_degrees / 2.0).ceil() as i32;
    (1..=steps)
        .flat_map(|step| [step, -step])
        .map(|step| (step as f32 * 2.0).clamp(-params.aim_assist_degrees, params.aim_assist_degrees))
        .map(|degrees| arrive(ae::Vec2::from_angle(degrees.to_radians()).rotate(direction)))
        .find(|at| stands(world, *at, half, down))
        .unwrap_or(straight)
}

/// Do the feet of a body at `at` touch a support face?
fn stands(world: &ae::World, at: ae::Vec2, half: ae::Vec2, down: ae::Vec2) -> bool {
    let across = ae::Vec2::new(-down.y, down.x);
    let body = ae::Aabb::new(at, half);
    let (lo, hi) = span_across(body, across);
    world.blocks.iter().any(|block| {
        let (b_lo, b_hi) = span_across(block.aabb, across);
        matches!(block.kind, ae::BlockKind::Solid | ae::BlockKind::OneWay)
            && ae::collision_semantics::support_face_separation(body, block.aabb, down).abs() <= 2.0
            && b_hi > lo
            && b_lo < hi
    })
}

/// How fast the stick moves the mark of a held aim, in pixels each second.
const HELD_AIM_SPEED: f32 = 700.0;

/// The arrival of a held aim: the point of the player, with no turn. The
/// ledge assist stays, and the mark shows it.
fn held_arrival(
    world: Option<&ae::World>, from: ae::Vec2, half: ae::Vec2, point: ae::Vec2, params: &TeleportParams, down: ae::Vec2,
) -> ae::Vec2 {
    let to = from + point;
    world.map_or(to, |world| {
        let swept = ae::movement::swept_blink_arrival(world, from, half, &ae::AbilitySet::default(), to);
        ledge_assisted_arrival(world, swept, half, params.ledge_assist, down)
    })
}

/// Hold a body in the air while its aimed teleport is held, and move the mark.
///
/// A move that authors a `move_charge` before its teleport waits there while
/// the button is down. The mark starts where a tap would go, and the stick
/// moves it inside the circle of the full distance.
#[allow(clippy::type_complexity)]
pub fn aim_held_teleports(
    world_time: Res<ambition_time::WorldTime>,
    world: ambition_platformer2d_world::collision::CollisionWorld,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    mut bodies: Query<(
        Entity,
        &mut ambition_combat::moveset::MovePlayback,
        ae::BodyClusterQueryData,
        &ae::movement::MotionModel,
        &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
        Option<&ambition_characters::control::ActorControl>,
        Option<&ambition_characters::actor::attack_gesture::AttackGestureTuning>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>,
) {
    let mut collision = ambition_platformer2d_world::collision::ComposedRooms::default();
    let default_tuning = ambition_characters::actor::attack_gesture::AttackGestureTuning::default();
    for (entity, mut playback, mut cluster, model, frame, control, tuning, room) in &mut bodies {
        if !playback.rooted_by_charge() {
            continue;
        }
        let Some(params) = pending_teleport(&playback) else { continue };
        let down = frame.down();
        let clusters = cluster.as_clusters_mut();
        let (from, half) = (clusters.kinematics.pos, clusters.kinematics.half_extent());
        let dt = world_time.sim_dt() * freeze.scale_of(entity);
        // He hangs: no speed, and no gravity until the next look.
        ae::movement::pin_body_in_place(clusters.kinematics);
        model.set_gravity_modifier(clusters.effects, 0.0, dt * 2.0);
        if params.behind_nearest_foe {
            // An ambush is held to choose its side, and it has no mark.
            continue;
        }
        let point = match playback.held_aim {
            None => teleport_aim(playback.aimed_stick, down) * params.distance,
            Some(aim) => {
                let stick = control
                    .and_then(|control| {
                        ambition_characters::actor::attack_gesture::aimed_stick_direction(
                            control, tuning.unwrap_or(&default_tuning),
                        )
                    })
                    .map_or(ae::Vec2::ZERO, |local| ae::AccelerationFrame::new(down).to_world(local));
                (aim.point + stick * HELD_AIM_SPEED * dt).clamp_length_max(params.distance)
            }
        };
        let arrival = held_arrival(collision.solids(&world, room), from, half, point, &params, down) - from;
        playback.held_aim = Some(ambition_combat::moveset::HeldAim { point, arrival });
    }
}

fn resolve_teleport_destination(
    world: Option<&ae::World>,
    from: ae::Vec2,
    half: ae::Vec2,
    direction: ae::Vec2,
    distance: f32,
    params: &TeleportParams,
    down: ae::Vec2,
) -> ae::Vec2 {
    world.map_or_else(
        || from + direction * distance,
        |world| {
            // An aimed way is swept with the whole body: a ray from its middle
            // misses a corner that the body touches, and the safety net then
            // put the fighter back at the start with the move spent.
            if !params.behind_nearest_foe {
                return tapped_arrival(world, from, half, direction, params, down);
            }
            let clamped = ae::movement::blink_target(world, from, direction, distance, half);
            ledge_assisted_arrival(world, clamped, half, params.ledge_assist, down)
        },
    )
}

/// Only a future directional transit can still use the fighter's stick.
pub(crate) fn pending_directional_teleport(
    playback: &ambition_combat::moveset::MovePlayback,
) -> Option<TeleportParams> {
    pending_teleport(playback).filter(|params| !params.behind_nearest_foe)
}

/// The teleport that the move still has before it.
fn pending_teleport(playback: &ambition_combat::moveset::MovePlayback) -> Option<TeleportParams> {
    use ambition_entity_catalog::MoveEventKind;

    let event = playback.spec.events.iter().find_map(|event| {
        if event.at_s <= playback.t {
            return None;
        }
        match &event.kind {
            MoveEventKind::Effect(effect) if effect.key == TELEPORT => Some(effect),
            _ => None,
        }
    })?;
    event.params.hydrate::<TeleportParams>().ok()
}

/// Estimate an upcoming aimed teleport with the current aim and room geometry.
/// The move can still accept a new aim or end before the effect occurs.
pub fn forecast_directional_teleport<'a>(
    playback: &ambition_combat::moveset::MovePlayback,
    body: &ae::BodyKinematics,
    down: ae::Vec2,
    world: impl FnOnce() -> Option<std::borrow::Cow<'a, ae::World>>,
) -> Option<ae::Vec2> {
    let params = pending_directional_teleport(playback)?;
    if let Some(aim) = playback.held_aim {
        return Some(held_arrival(world().as_deref(), body.pos, body.half_extent(), aim.point, &params, down));
    }
    Some(resolve_teleport_destination(
        world().as_deref(),
        body.pos,
        body.half_extent(),
        teleport_aim(playback.aimed_stick, down),
        params.distance,
        &params,
        down,
    ))
}

pub fn apply_authored_teleports(
    mut commands: Commands,
    world: ambition_platformer2d_world::collision::CollisionWorld,
    mut actions: ReplayMessageReader<ActorActionMessage>,
    // ⛔ A PARAM SET BECAUSE THE TWO QUERIES ALIAS. `BodyClusterQueryData` takes
    // `BodyKinematics` mutably and the foe scan reads it, so Bevy refuses them
    // as two plain queries. Candidates are gathered ONCE up front, which is also
    // the behaviour a teleport wants: every message in a frame sees the same
    // stage rather than one that shifts as bodies move.
    mut set: bevy::ecs::system::ParamSet<(
        Query<(
            ae::BodyClusterQueryData,
            &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
            &mut ae::movement::MotionModel,
            // The live room the body is in: it arrives against that room's
            // walls.
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        )>,
        Query<(
            Entity,
            &ae::BodyKinematics,
            Option<&ambition_characters::actor::ActorFaction>,
            Option<&ambition_combat::targeting::MatchTeam>,
            Option<&ambition_characters::control::DrivingParticipant>,
            Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
        )>,
    )>,
    // WHERE THE AIM CAME FROM. An aimed teleport fires ten-odd frames after the
    // press that bought it, and the stick that aimed it is long gone by then —
    // so the direction is read off the MOVE, which latched every direction the
    // player asked for on the way here. See `MovePlayback::aimed_stick`.
    //
    // ⛔ NOT `ActorControl` AT THIS INSTANT, which is what this system used to
    // read through `ability_aim_world`. That helper reads `locomotion`, which
    // is republished DAMPED — zero for the whole of a rooted move, and every
    // teleport special is rooted — and then falls back to FACING, which is
    // never zero. So the documented "no aim goes UP" branch below was
    // unreachable and every teleport left sideways.
    mut playbacks: Query<&mut ambition_combat::moveset::MovePlayback>,
    mut blink_camera: Query<&mut ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    mut sfx: ambition_sfx::BodySfxWriter,
    // THE CLASS-B LEDGER. `Option` for the same reason blink's is: a bare
    // fixture installs no log, and a teleport is still a teleport without one.
    mut class_b: Option<ResMut<ambition_platformer2d_shared_tangle::class_b::ClassBRemapLog>>,
) {
    let mut collision = ambition_platformer2d_world::collision::ComposedRooms::default();
    // Drained first: the mutable body pass below cannot borrow the reader and
    // the candidate query at the same time. Only the teleports are kept, and a
    // tick with none gathers no candidates: each brain sends its actions on
    // each tick.
    let requests: Vec<ActorActionMessage> = actions.read().filter(|message| is_teleport(message)).cloned().collect();
    if requests.is_empty() {
        return;
    }
    let candidates: Vec<FoeCandidate> = set
        .p1()
        .iter()
        .map(|(entity, kin, faction, team, driving, sim)| FoeCandidate {
            entity,
            pos: kin.pos,
            half: kin.size() * 0.5,
            faction: faction.copied().unwrap_or_default(),
            team: team.cloned(),
            driving: driving.cloned(),
            sim: sim.cloned(),
        })
        .collect();
    let mut bodies = set.p0();
    for message in requests.iter() {
        let ActionRequest::Special { spec, params } = &message.request else {
            continue;
        };
        let SpecialActionSpec::Special(key) = spec;
        if key.as_str() != TELEPORT {
            continue;
        }
        let params = match params.hydrate::<TeleportParams>() {
            Ok(params) => params,
            Err(err) => {
                warn!("teleport params did not hydrate: {err}");
                continue;
            }
        };
        let Ok((mut cluster_item, resolved_frame, mut motion_model, room)) =
            bodies.get_mut(message.actor)
        else {
            continue;
        };
        let gravity_dir = resolved_frame.down();
        let facing = cluster_item.kinematics.facing;
        // ⭐⭐ AIMED BY THE WINDOW, DEFAULTING TO UP — the genre's teleport, and
        // what Jon asked for: *"a small window to input any direction and the
        // user can aim the teleport like that but it defaults to up."* The
        // window is the move's own startup, and the latch is what any direction
        // given inside it left behind, so a flick that was released before the
        // transit still aims this.
        //
        // ⛔⛔ AND A NEUTRAL STICK GOES UP, NEVER FORWARD. This is a RECOVERY: a
        // fighter who asked for nothing has not asked to be fired horizontally
        // off the side of the stage, which is what a facing fallback does — and
        // did, for every unaimed teleport in the game.
        let aim = playbacks.get(message.actor).ok().and_then(|playback| playback.aimed_stick);
        let dir = teleport_aim(aim, gravity_dir);

        let mut clusters = cluster_item.as_clusters_mut();
        let from = clusters.kinematics.pos;
        // The box the body has: turned to the DOWN of its resolved frame.
        let half = clusters.kinematics.half_extent();
        // WHERE, and how far. An ambush aims at a BODY rather than along the
        // stick, and it travels the whole way to the far side of him — but it is
        // clamped by exactly the same wall rule, because a teleport that could
        // pass through a stage to reach someone is a different move.
        let (dir, distance, turn_to) = if !params.behind_nearest_foe {
            (dir, params.distance, None)
        } else {
            // ⭐ HER OWN ROW IN THE CANDIDATE LIST carries the allegiance the
            // relation check needs; see [`FoeCandidate`].
            let Some(me) = candidates.iter().find(|c| c.entity == message.actor) else {
                continue;
            };
            // ⚠ NOBODY IN REACH, so the fighter stays put. See
            // `TeleportParams::behind_nearest_foe` — firing into empty space
            // spends the move to arrive somewhere nobody asked for.
            // The stick held back chooses the near side of him.
            let in_front = params.side_by_stick && aim.is_some_and(|stick| stick.x * facing < -0.4);
            let (arrival, turn) =
                match ambush_arrival(me, &candidates, params.distance, params.behind_gap, facing, gravity_dir, in_front) {
                    Some(ambush) => (ambush.arrival, ambush.facing),
                    None if params.else_forward > 0.0 => {
                        let side = ae::AccelerationFrame::new(gravity_dir).side;
                        let way = if in_front { -facing } else { facing };
                        (from + side * way.signum() * params.else_forward, way.signum())
                    }
                    None => continue,
                };
            let offset = arrival - from;
            let length = offset.length();
            if length <= f32::EPSILON {
                continue;
            }
            (offset / length, length, Some(turn))
        };
        let held = playbacks.get(message.actor).ok().and_then(|playback| playback.held_aim);
        let target = match held.filter(|_| !params.behind_nearest_foe) {
            Some(aim) => held_arrival(collision.solids(&world, room), from, half, aim.point, &params, gravity_dir),
            None => resolve_teleport_destination(
                collision.solids(&world, room), from, half, dir, distance, &params, gravity_dir,
            ),
        };

        // The mark is spent: he is there.
        if held.is_some() {
            if let Ok(mut playback) = playbacks.get_mut(message.actor) {
                playback.held_aim = None;
            }
        }

        // Arrive at rest so the fall before the move cannot carry the body
        // past the selected ledge. Clear the departure contacts and attachment.
        ae::movement::transit_body(
            &mut motion_model,
            &mut clusters,
            target,
            ae::movement::TransitVelocity::Zero,
        );
        // ⭐ AND SHE TURNS. An ambush is a setup for the move that follows it;
        // landing behind him still facing the way she left would point every one
        // of those the wrong way. Only an ambush turns — an aimed recovery keeps
        // the facing the player was holding.
        if let Some(facing) = turn_to {
            clusters.kinematics.facing = facing;
            // The move that carried her here strikes on this side too: it
            // committed to a side when she left.
            if let Ok(mut playback) = playbacks.get_mut(message.actor) {
                playback.facing = facing;
            }
        }
        // ⛔⛔ AND THE LEDGER HEARS ABOUT IT, at the write rather than near it.
        // A body that moves discontinuously without an entry reads to the
        // collision oracle as unexplained clipping, and a SECOND Class-B
        // authority remapping this body on the same frame becomes invisible to
        // the contention check — the two things that ledger exists for. Blink
        // has always recorded here; this road was added without it
        //.
        if let Some(log) = class_b.as_mut() {
            log.record(
                message.actor,
                ambition_platformer2d_shared_tangle::class_b::ClassBRemap::ScriptedTeleport,
            );
        }

        // The look is the MOVE's, not this system's — see `TeleportParams`.
        // The two ends are drawn in the live room of the body that moves.
        let mut vfx = vfx.for_room(room.map(|stamp| stamp.0));
        if params.native_blink {
            use ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState;

            if let Ok(mut camera) = blink_camera.get_mut(message.actor) {
                camera.start_blink(from);
            } else {
                let mut camera = PlayerBlinkCameraState::default();
                camera.start_blink(from);
                commands.entity(message.actor).insert(camera);
            }
            vfx.write(ambition_vfx::vfx::VfxMessage::BlinkEffects { from, to: target, precision: false });
            sfx.in_space(vfx.sfx_space()).write_for(
                message.actor, ambition_sfx::SfxMessage::Blink { pos: from, precision: false },
            );
            continue;
        }
        let vfx_scale = if params.vfx_scale > 0.0 { params.vfx_scale } else { 1.0 };
        vfx.write(ambition_vfx::vfx::VfxMessage::Effect {
            pos: from,
            fx: ambition_vfx::fx::FxId::new(&params.depart_vfx),
            scale: vfx_scale,
            pose: ambition_vfx::FxPose::UPRIGHT,
        });
        vfx.write(ambition_vfx::vfx::VfxMessage::Effect {
            pos: target,
            fx: ambition_vfx::fx::FxId::new(&params.arrive_vfx),
            scale: vfx_scale,
            pose: ambition_vfx::FxPose::UPRIGHT,
        });
        sfx.in_space(vfx.sfx_space()).write_for(
            message.actor,
            ambition_sfx::SfxMessage::Play {
                id: ambition_sfx::ids::PLAYER_BLINK,
                emitter: (target).into(),
            },
        );
    }
}

#[cfg(test)]
mod tests;
