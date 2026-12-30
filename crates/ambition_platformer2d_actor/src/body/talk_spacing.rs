//! Spacing for a conversation: the body that starts a conversation steps to a
//! talking distance from the body it talks to, when the step is safe.
//!
//! Interact opens a conversation from anywhere in talk reach, which includes
//! a body that stands on the other one. Two bodies drawn one over the other
//! do not read as two characters that talk. So, as a pet does
//! ([`super::pet`]), the conversation walks its initiator to a mark: here,
//! [`TALK_GAP`] from the other body's side: on the initiator's own side, or
//! on the other side when only that one is safe. The other body waits, held by the
//! conversation. The two attend to each other ([`claim_the_talkers`]), and
//! [`super::attention`] turns them.
//!
//! ⭐ THE STEP IS OPTIONAL, THE CONVERSATION IS NOT. The box opens on the
//! press whatever this decides. The initiator does not move when the mark is
//! not a safe place to stand on either side: a solid, a hazard or a rebound
//! block at the mark or on the way, or no floor under the way.
//!
//! ⭐ ONE DECISION PER CONVERSATION. [`TalkSpacing`] is put on the initiator
//! when the conversation opens and stays until it closes, so a walk that ends
//! early (blocked, or pushed) is not started again. A pet during the
//! conversation owns the initiator's walk ([`super::PetBeat`]); the spacing
//! then stops and does not touch the pet's [`CommandedMove`].
//!
//! The mark is inside talk reach ([`ambition_interaction::TALK_REACH`]), so
//! the step does not break the conversation it is for.

use ambition_characters::control::CommandedMove;
use ambition_combat::components::CenteredAabb;
use ambition_conversation::ActiveConversation;
use ambition_platformer2d_core::{BodyKinematics, Vec2};
use bevy::prelude::*;

/// The gap between two bodies that talk, in world units, on the side axis of
/// the initiator's frame.
pub const TALK_GAP: f32 = 16.0;

/// How fast the initiator steps to its mark, in px/s: the pet's walk.
const TALK_WALK_SPEED: f32 = super::PET_WALK_SPEED;

/// How near the mark the initiator must stand to have arrived.
const TALK_ARRIVE_TOLERANCE: f32 = 2.0;

/// The time a step may take past its distance at [`TALK_WALK_SPEED`]. A step
/// that has not arrived by then stops where it is.
const TALK_WALK_SLACK_SECONDS: f32 = 0.5;

/// The initiator's part in a conversation's spacing, from the tick the
/// conversation opens until it closes. On the initiator.
///
/// Rollback state, so a rewind into the step resumes the step, and one before
/// the conversation does not keep a record the resimulation has not made.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct TalkSpacing {
    /// Where the initiator stands to talk, as a coordinate on the side axis
    /// of its own frame (world x in normal gravity).
    pub mark: f32,
    /// The side of the other body the initiator is on, as a sign on that
    /// axis.
    pub side: f32,
    /// The time the step may still take. Zero when the initiator does not
    /// step, or the step has ended.
    pub walking: f32,
}

/// Space the two bodies of a conversation: start the initiator's step when
/// the conversation opens, end it on arrival, and forget it when the
/// conversation closes. (sim)
///
/// It reads only rollback state ([`ActiveConversation`], [`TalkSpacing`] and
/// the bodies), so a rewind needs no message to start the step again.
#[allow(clippy::too_many_arguments)]
pub fn space_the_talkers(
    poses: ambition_platformer2d_shared_tangle::body::pose::BodyPoseAdmission,
    mut commands: Commands,
    // `Option`: no conversation authority (`Capability::Dialogue` omitted) means
    // nobody is talking; the step only forgets records it already holds.
    conversation: Option<Res<ActiveConversation>>,
    world_time: Res<ambition_time::WorldTime>,
    rooms: Query<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    frames: Query<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    boxes: Query<&CenteredAabb>,
    grounds: Query<&ambition_platformer2d_core::BodyGroundState>,
    pets: Query<(), With<super::PetBeat>>,
    mut spacings: Query<(Entity, &mut TalkSpacing)>,
    mut bodies: Query<&mut BodyKinematics>,
    mut walks: Query<&mut CommandedMove>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    // Each live conversation's pair: every seat talks in its own.
    let pairs: Vec<(Entity, Entity)> = conversation
        .as_deref()
        .map(|conversation| {
            conversation.conversations().filter_map(|live| live.initiator.zip(live.talker)).collect()
        })
        .unwrap_or_default();
    // A record whose conversation has closed goes, with its step. A pet owns
    // the walk it put on the body, so that walk stays.
    for (body, spacing) in &spacings {
        if pairs.iter().any(|(initiator, _)| *initiator == body) {
            continue;
        }
        commands.entity(body).remove::<TalkSpacing>();
        if spacing.walking > 0.0 && !pets.contains(body) {
            commands.entity(body).remove::<CommandedMove>();
        }
    }
    for (initiator, other) in pairs.iter().copied() {
        let frame = super::pet::pet_frame(&frames, initiator);
        if let Ok((_, mut spacing)) = spacings.get_mut(initiator) {
            if spacing.walking <= 0.0 {
                continue;
            }
            // The pet put its own walk on the body: it is the pet's from now.
            if pets.contains(initiator) {
                spacing.walking = 0.0;
                continue;
            }
            let Ok(mut initiator_kin) = bodies.get_mut(initiator) else {
                continue;
            };
            // The mark is beside the other body, which a train can carry on
            // with the initiator: it goes where that body goes.
            if let (Ok(other_box), Ok(mut walk)) = (boxes.get(other), walks.get_mut(initiator)) {
                let mark = mark_beside(other_box, &initiator_kin, frame.side, spacing.side);
                if mark != spacing.mark {
                    walk.target += frame.side * (mark - spacing.mark);
                    spacing.mark = mark;
                }
            }
            // The walk says when it is on its mark; a walk taken off the body
            // has ended.
            let arrived = walks.get(initiator).ok().is_none_or(|walk| walk.arrived_on(initiator_kin.pos, frame.side));
            let remaining = spacing.walking - world_time.sim_dt() * freeze.scale_of(initiator);
            if !arrived && remaining > 0.0 {
                spacing.walking = remaining;
                continue;
            }
            // The step is over.
            if super::pet::stop_where_it_stands(&poses, initiator, &mut initiator_kin, frame.down).is_err() { continue; }
            spacing.walking = 0.0;
            commands.entity(initiator).remove::<CommandedMove>();
            continue;
        }
        // The conversation has just opened.
        let (Ok(other_box), Ok([initiator_kin, mut other_kin])) =
            (boxes.get(other), bodies.get_many_mut([initiator, other]))
        else {
            continue;
        };
        let on_side = |pos: Vec2| pos.dot(frame.side);
        let here = on_side(initiator_kin.pos);
        let mark_for = |side: f32| mark_beside(other_box, &initiator_kin, frame.side, side);
        let level = initiator_kin.pos.dot(frame.down);
        let place = |mark: f32| frame.side * mark + frame.down * level;
        let half = initiator_kin.half_extent();
        let grounded = grounds.get(initiator).is_ok_and(|ground| ground.on_ground);
        let solids = collision
            .room(rooms.get(initiator).ok())
            .and_then(|room| room.solids());
        let safe = |mark: f32| {
            grounded
                && solids.as_deref().is_some_and(|world| {
                    step_is_safe(world, initiator_kin.pos, place(mark), half, frame.down,
                        ambition_platformer2d_core::collision_semantics::ContactBands::of(initiator_kin.material))
                })
        };
        // The initiator's own side first. A body beside a wall is talked to from
        // its open side, as a pet is.
        let near = if here >= on_side(other_box.center) { 1.0 } else { -1.0 };
        let step = if (mark_for(near) - here).abs() <= TALK_ARRIVE_TOLERANCE {
            None
        } else {
            [near, -near].into_iter().find(|side| safe(mark_for(*side)))
        };
        let side = step.unwrap_or(near);
        // With no step, the initiator stands where it is.
        let mark = if step.is_some() { mark_for(side) } else { here };
        let walking = if step.is_some() {
            // The other body waits where it is, as a petted body does.
            if super::pet::stop_where_it_stands(&poses, other, &mut other_kin, frame.down).is_err() { continue; }
            commands.entity(initiator).insert(CommandedMove {
                target: place(mark),
                speed: TALK_WALK_SPEED,
                arrive_tolerance: TALK_ARRIVE_TOLERANCE,
            });
            (mark - here).abs() / TALK_WALK_SPEED + TALK_WALK_SLACK_SECONDS
        } else {
            0.0
        };
        commands.entity(initiator).insert(TalkSpacing {
            mark,
            side,
            walking,
        });
    }
}

/// The two bodies of each conversation attend to each other, and a body that joined
/// attends to the one that is talked to. (sim)
///
/// While the initiator steps, each looks at where it will stand: a step through
/// the other body turns neither twice. A pet places its two bodies itself.
pub fn claim_the_talkers(
    identities: Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    conversation: Res<ActiveConversation>,
    mut claims: ResMut<super::attention::AttentionClaims>,
    bodies: Query<(&BodyKinematics, Option<&TalkSpacing>)>,
    frames: Query<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    pets: Query<(), With<super::PetBeat>>,
) {
    let source = super::attention::AttentionSource::Conversation;
    for live in conversation.conversations() {
        if let Some((voice, (speaker, _))) = live.voice.as_ref().and_then(|id|
            live.bodies().find(|body| identities.get(*body).ok() == Some(id)))
            .and_then(|voice| bodies.get(voice).ok().map(|body| (voice, body)))
        {
            for member in live.bodies().filter(|body| *body != voice) {
                claims.claim(member, voice, speaker.pos, source);
            }
            let listener = live.initiator.filter(|body| *body != voice).or(live.talker);
            if let Some(listener) = listener.filter(|body| *body != voice) {
                if let Ok((other, _)) = bodies.get(listener) {
                    claims.claim(voice, listener, other.pos, source);
                }
            }
            continue;
        }
        let Some(talker) = live.talker else { continue };
        let Ok((talker_kin, _)) = bodies.get(talker) else { continue };
        for joined in &live.joined {
            claims.claim(*joined, talker, talker_kin.pos, source);
        }
        let Some(initiator) = live.initiator.filter(|initiator| !pets.contains(*initiator)) else { continue };
        let Ok((initiator_kin, Some(spacing))) = bodies.get(initiator) else { continue };
        let along = super::pet::pet_frame(&frames, initiator).side;
        // A pet can have put the initiator on the other side since.
        let apart = (initiator_kin.pos - talker_kin.pos).dot(along);
        let side = if spacing.walking > 0.0 || apart.abs() < TALK_GAP { spacing.side } else { apart.signum() };
        let across = along * side * TALK_GAP;
        claims.claim(talker, initiator, talker_kin.pos + across, source);
        claims.claim(initiator, talker, initiator_kin.pos - across, source);
    }
}

/// Where `initiator` stands to talk to the body in `other`, on its `side` along
/// the axis `along`.
fn mark_beside(other: &CenteredAabb, initiator: &BodyKinematics, along: Vec2, side: f32) -> f32 {
    other.center.dot(along) + side * (super::pet::half_on(other.half_size, along) + initiator.size().x * 0.5 + TALK_GAP)
}

/// Whether a body with half extents `half` can walk on the floor from `from`
/// to `to`: nothing solid, hazardous or springy on the way or at the end, and
/// a floor under it at each half body width of the way.
fn step_is_safe(
    world: &ambition_platformer2d_core::World,
    from: Vec2,
    to: Vec2,
    half: Vec2,
    down: Vec2,
    bands: ambition_platformer2d_core::collision_semantics::ContactBands,
) -> bool {
    use ambition_platformer2d_core::{collision_semantics, Aabb, BlockKind};
    let swept = Aabb::new((from + to) * 0.5, half + ((to - from) * 0.5).abs());
    let blocked = world.body_overlaps_any(swept, |block| {
        collision_semantics::is_full_collision_surface(block.kind)
            || matches!(block.kind, BlockKind::Hazard | BlockKind::Rebound { .. })
    });
    if blocked {
        return false;
    }
    // Half a body width along the way, so no gap the body can fall into is
    // between two samples.
    let width = super::pet::half_on(half, (to - from).normalize_or_zero());
    let steps = ((to - from).length() / width.max(1.0)).ceil().max(1.0) as usize;
    (0..=steps).all(|step| {
        let at = from.lerp(to, step as f32 / steps as f32);
        collision_semantics::supporting_block(world, Aabb::new(at, half), down, false, bands).is_some()
    })
}

#[cfg(test)]
mod tests;
