//! What a hit did, credited to the move use that threw it.

use super::*;

/// CM4: mark the attacker's playing move as CONNECTED from the same resolved
/// body-hit fact on-hit techniques consume.
///
/// Move cancels do not infer it from `HitTarget`, and on-hit effects do not perform their own
/// overlap pass; both consume [`crate::hitbox::LandedBodyHit`]. World/broadcast effects that do not
/// resolve a body victim continue to mark their own outcome at their own resolution seam.
pub fn mark_move_playback_landed_hits(
    mut landed_hits: ReplayMessageReader<crate::hitbox::LandedBodyHit>,
    mut playbacks: Query<(&mut MovePlayback, Option<&mut crate::stale::BodyStaleMoves>)>,
) {
    for landed in landed_hits.read() {
        let Ok((mut pb, queue)) = playbacks.get_mut(landed.attacker) else {
            continue;
        };
        // Only the use the strike credits. An independent strike, or one an
        // earlier use left behind, still hurts; it does not mark or stale
        // the move playing now.
        if !verdict_belongs_to(landed.attacker_move_instance, &pb) {
            continue;
        }
        // THE FALSE→TRUE EDGE IS ONE MOVE USE CONNECTING, and staling is
        // counted on it rather than on the message.
        //
        // A move that connects with three opponents has been used once.
        //
        // one authority for "this use connected" and one consumer of it: the
        // playback already had to carry the fact for OnHit/OnWhiff cancels, and
        // `MovePlayback` is rollback state, so the edge survives a rewind.
        if !pb.landed_hit {
            pb.landed_hit = true;
            if let Some(mut queue) = queue {
                queue.record(crate::stale::stale_move_hash(&pb.spec.id));
            }
        }
    }
}

/// Record what the damage road DECIDED about this move's strikes.
///
/// ⭐⭐ THE SECOND HALF OF THE CONTACT FACT, and the reason it is a separate
/// system: `mark_move_playback_landed_hits` runs immediately after
/// `apply_hitbox_damage` so an overlap marks the frame it happens — the slot
/// that buys the connect-frame cancel window. The block is not known yet at that
/// point; it is decided later, when the damage road drains those `HitEvent`s. So
/// the overlap keeps its early slot and its staling, and the DECISION lands here,
/// after `apply_feature_hit_events`.
///
/// ⛔ NOTHING IS WRITTEN AND TAKEN BACK. The alternative shapes both cost
/// something real — delaying the overlap marker loses the connect-frame window
/// for every hit, and retracting `landed_hit` on a block would have to unwind the
/// stale entry it already recorded. Two facts on two channels cost neither.
///
/// ⚠ THE TIMING IS NOT THE SAME ON BOTH ROADS. An actor victim resolves on the
/// overlap frame, so a fighter's `OnHit` cancel opens exactly when it always
/// did; a player victim resolves on the NEXT frame, so against a player the
/// window opens one frame later than it used to. That is the whole cost of
/// asking a true question instead of a cheap one.
pub fn mark_move_playback_resolved_hits(
    mut commands: Commands,
    mut connects: ReplayMessageReader<crate::hitbox::ResolvedBodyHit>,
    mut blocks: ReplayMessageReader<crate::hitbox::BlockedBodyHit>,
    mut playbacks: Query<&mut MovePlayback>,
) {
    for connect in connects.read() {
        // ACT1: the VICTIM's move ends when the reaction interrupted it. The
        // receiver named the use it interrupted, so a verdict read after the
        // victim started another move leaves that one alone. Contacts the old
        // move already settled stay settled; its future windows go.
        if let Some(interrupted) = connect.interrupted_move {
            if let Ok(mut pb) = playbacks.get_mut(connect.victim) {
                if pb.instance == interrupted {
                    cancel_move_playback(&mut commands, connect.victim, &mut pb, MoveEnd::Interrupted);
                }
            }
        }
        // ⛔ `HitSource` is not filtered here on purpose. A move's playback is
        // only ever the attacker of its own strike, so a hazard or a blast zone
        // — which name no attacker — cannot reach a playback at all.
        let Some(attacker) = connect.attacker else {
            continue;
        };
        if let Ok(mut pb) = playbacks.get_mut(attacker) {
            if !verdict_belongs_to(connect.attacker_move_instance, &pb) {
                continue;
            }
            pb.connected_hit = true;
        }
    }
    for block in blocks.read() {
        let Some(attacker) = block.attacker else {
            continue;
        };
        if let Ok(mut pb) = playbacks.get_mut(attacker) {
            if !verdict_belongs_to(block.attacker_move_instance, &pb) {
                continue;
            }
            pb.blocked_hit = true;
        }
    }
}

/// Accept a hit verdict only for the move occurrence that caused it.
///
/// A body can start another move before an earlier hit is resolved.
/// Attacker identity alone is not sufficient: an unclaimed (`None`)
/// verdict must not credit the currently playing move. Abilities and
/// projectiles must propagate the move instance when contact belongs to
/// that occurrence; independent effects carry no move credit.
fn verdict_belongs_to(instance: Option<u32>, pb: &MovePlayback) -> bool {
    instance == Some(pb.instance)
}
