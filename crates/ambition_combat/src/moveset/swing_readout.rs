//! The melee swing a body is performing, read from its live move. It is
//! derived at each read and is not stored state.

use super::*;

/// The melee swing a body is performing now, derived from its live move.
///
/// ⭐ DERIVED AT THE READ, NOT PROJECTED INTO STATE. This was
/// `project_moveset_melee_to_body_melee`, which rewrote `BodyMelee::swing` every
/// tick from this same playback. That copy was also a rollback row, so it had
/// two writers (the projection and the codec), and readers that ran before the
/// projector saw last tick's value. Every reader now asks here.
///
/// Only a MELEE swing move is a swing. A body's ranged shot or a special that
/// the moveset also routes is not, and treating one as a swing would publish a
/// phantom "mid-attack" to the anim picker and the brain.
pub fn melee_swing_of(
    playback: Option<&MovePlayback>,
    moveset: Option<&ActorMoveset>,
) -> Option<MeleeSwing> {
    // A body plays no move on most ticks; ask that before walking its verbs.
    let playback = playback?;
    let moveset = moveset.filter(|moveset| routes_melee(moveset))?;
    is_melee_swing_move(Some(&moveset.0), &playback.spec.id)
        .then(|| synth_swing_from_move(playback))
}

/// The two components [`melee_swing_of`] reads, for a reader's query.
#[derive(bevy::ecs::query::QueryData)]
pub struct MeleeSwingQuery {
    pub playback: Option<&'static MovePlayback>,
    pub moveset: Option<&'static ActorMoveset>,
}

impl MeleeSwingQueryItem<'_, '_> {
    /// The body's current melee swing, if it is performing one.
    pub fn swing(&self) -> Option<MeleeSwing> {
        melee_swing_of(self.playback, self.moveset)
    }

    /// A grab or a special with a strike has a visible attack phase.
    /// A projectile cast alone has no melee phase.
    pub fn observed_swing(&self) -> Option<MeleeSwing> {
        let playback = self.playback?;
        if playback.spec.windows.iter().any(is_strike_window) || playback.spec.attempts_capture() {
            Some(synth_swing_from_move(playback))
        } else {
            self.swing()
        }
    }
}

/// Which input verb a move answers in this moveset, if any.
///
/// The moveset binds verb → move id, so this is just the inverse. Deterministic:
/// `verbs` is a `BTreeMap`, and a move bound to two verbs answers to the first
/// in sort order — a case no authored moveset has, and one that must not depend
/// on hash order if it ever appears.
fn verb_for_move<'a>(moveset: &'a MovesetContract, id: &str) -> Option<&'a str> {
    moveset
        .verbs
        .iter()
        .find(|(_, bound)| bound.as_str() == id)
        .map(|(verb, _)| verb.as_str())
}

/// Whether a move is a melee swing versus a ranged shot or a content special.
///
/// They stop being the same question the moment a moveset is hand-authored, and
/// a fighting game's move list is named after its MOVES (`jab`, `smash_forward`,
/// `tilt_up`), not after the buttons. Misclassifying one no longer suppresses
/// gameplay — live strike volumes are authoritative — but it still publishes the
/// wrong animation/HUD/telegraph state and can change movement policy that reads
/// "mid-attack" from the projection. Both attack and smash verb families are
/// therefore classified here by their bindings, not by move-id spelling.
fn is_melee_swing_move(moveset: Option<&MovesetContract>, id: &str) -> bool {
    if let Some(verb) = moveset.and_then(|m| verb_for_move(m, id)) {
        return is_melee_verb(verb);
    }
    // the id fallback is deliberately NARROW, and "is there a playback" is the wrong question —
    // a patch that widened `BodyCombat:attacking` to `playback.is_some` was proposed and
    // reverted: it reported a body as attacking while it fired a bolt.
    id == ATTACK_VERB || id.starts_with("attack_") || id == SMASH_VERB || id.starts_with("smash_")
}

/// The read-model direction a resolved gesture asked for.
///
/// ⭐ ONE TABLE, and it is the whole of what the string parser was trying to
/// recover. Posture chooses the aerial family; `running` names the dash attack,
/// which no move id ever spelled.
pub fn attack_intent_of(
    dir: AttackDir,
    posture: ambition_characters::actor::attack_gesture::AttackPosture,
    running: bool,
) -> AttackIntent {
    use ambition_characters::actor::attack_gesture::AttackPosture;
    let airborne = matches!(posture, AttackPosture::Airborne);
    match (dir, airborne) {
        (AttackDir::Up, false) => AttackIntent::Up,
        (AttackDir::Up, true) => AttackIntent::AirUp,
        (AttackDir::Down, false) => AttackIntent::Down,
        (AttackDir::Down, true) => AttackIntent::AirDown,
        (AttackDir::Back, false) => AttackIntent::Back,
        (AttackDir::Back, true) => AttackIntent::AirBack,
        (AttackDir::Neutral, true) | (AttackDir::Forward, true) => AttackIntent::AirForward,
        (AttackDir::Forward, false) if running => AttackIntent::DashForward,
        (AttackDir::Forward, false) => AttackIntent::Forward,
        (AttackDir::Neutral, false) if running => AttackIntent::DashForward,
        (AttackDir::Neutral, false) => AttackIntent::Neutral,
    }
}

/// Build the read-model `MeleeSwing` for a live move: startup = first Active
/// window start, active = span from first Active start to last Active end
/// (covers multi-hit combos), recovery = remainder. Only the timing is
/// meaningful — every geometry/impulse field is inert (the real strike is the
/// moveset's own hitbox), so the derived phase answers is_active/is_winding_up
/// exactly as the flat swing did.
fn synth_swing_from_move(pb: &MovePlayback) -> MeleeSwing {
    let spec = &pb.spec;
    let actives: Vec<&MoveWindow> = spec
        .windows
        .iter()
        .filter(|w| matches!(w.tag, WindowTag::Active))
        .collect();
    let (startup, active) = match (actives.first(), actives.last()) {
        (Some(first), Some(last)) => (first.start_s, (last.end_s - first.start_s).max(0.0)),
        // A move with no Active window (a pure sustain/telegraph) reads as all
        // windup until it ends — still "swinging" for the anim tint.
        _ => (spec.duration_s, 0.0),
    };
    let recovery = (spec.duration_s - startup - active).max(0.0);
    let attack_spec = AttackSpec {
        // ⭐⭐ THE DIRECTION THE GESTURE ASKED FOR, carried on the playback since
        // the move started. This used to MATCH THE MOVE ID against a seven-entry
        // canonical vocabulary, and the comment here claimed *"the move's
        // directional variant id carries the swing direction"* — which is simply
        // untrue for shipped content: Pointed authors `polygon_tilt_up`,
        // Pugnacious `polygon_brawler_air_back`, and every borrowed fighter adds
        // another prefix, so all of them fell through to `Forward`. Animation,
        // the HUD and the gizmos read this.
        intent: pb.attack_intent,
        startup_seconds: startup,
        active_seconds: active,
        recovery_seconds: recovery,
        hitbox_offset: ae::Vec2::ZERO,
        hitbox_half_size: ae::Vec2::ZERO,
        self_impulse: ae::Vec2::ZERO,
        knockback: ae::Vec2::ZERO,
    };
    let mut swing = MeleeSwing::new(attack_spec);
    swing.elapsed = pb.t;
    swing.hit_targets = pb.hit_targets.clone();
    swing
}
