//! Tests of the moves the game ships for `npc_pirate_admiral`.
//!
//! The table is content: `assets/data/movesets/pirate_admiral.ron`. These tests read it
//! through [`crate::authored_movesets::shipped`], the table the pack loads.

use ambition_entity_catalog::{
    ImpulseMode, MovesetContract,
};

/// The weapon the side-B draws. His own row, not the shared `gun_sword`
/// (an adventure pickup and a raider's sidearm), so the side-special can be
/// balanced separately.

/// How long the admiral may stay aboard. A first-pass design value (Jon);
/// expect it to be tuned down.
const SHARK_RIDE_SECONDS: f32 = 5.0;

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_entity_catalog::{MoveSpec, VolumeShape, WindowTag};

    fn find(set: &MovesetContract, id: &str) -> MoveSpec {
        set.moves
            .iter()
            .find(|m| m.id == id)
            .unwrap_or_else(|| panic!("{id} exists"))
            .clone()
    }

    fn reach(m: &MoveSpec) -> f32 {
        m.windows
            .iter()
            .flat_map(|w| w.volumes.iter())
            .map(|v| match v.shape {
                VolumeShape::Rect {
                    offset,
                    half_extents,
                } => offset.0.abs() + half_extents.0,
                _ => 0.0,
            })
            .fold(0.0f32, f32::max)
    }

    // The verbs are checked when the cast is prepared: each one must be in
    // the runtime verb vocabulary and name a move of this table, and
    // `registered_character_art_resolves.rs` refuses a shipped character
    // with an unresolved one. Coverage in every posture is checked by
    // `smash_roster_movesets::report_the_smash_kit_every_selectable_fighter_has`.

    // -----------------------------------------------------------------------
    // No `RecoveryLens` fixture for this fighter: the shark up-B commands no
    // velocity, so the lens's commanded-velocity routes cannot see it (D207).
    // The planner reads it through its carry instead (D250, tested below). The
    // engine-level guard stays in `RecoveryLens`
    // (`a_tiny_lifting_move_does_not_suppress_a_viable_recovery`).

    /// Every important move is heard and seen. VFX ids are checked against the
    /// shipped FX spritesheet rows, which the renderer resolves against.
    #[test]
    fn the_specials_and_the_juggle_carry_their_own_feedback() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        use ambition_entity_catalog::MoveEventKind;
        let set = crate::authored_movesets::shipped("npc_pirate_admiral");
        for id in [
            "grapeshot",
            "run_out_the_guns",
            "call_the_shark",
            "heave_to",
            "air_up",
        ] {
            let m = find(&set, id);
            assert!(
                m.events
                    .iter()
                    .any(|e| matches!(&e.kind, MoveEventKind::Sfx { .. })),
                "`{id}` makes no sound"
            );
            assert!(
                m.events.iter().any(|e| match &e.kind {
                    MoveEventKind::Vfx { effect, .. } => {
                        assert!(
                            ambition_platformer2d::sprite_sheet::fx::is_authored_effect(&sprite_content, effect),
                            "`{id}` names vfx `{effect}`, which the engine's \
                             vocabulary does not contain — this is a refused load"
                        );
                        true
                    }
                    _ => false,
                }),
                "`{id}` shows nothing"
            );
            // A move with no volumes cannot land. `call_the_shark` has no hitbox by
            // design, so it needs no contact cue.
            let lands = m.windows.iter().any(|w| !w.volumes.is_empty());
            assert!(
                !lands
                    || m.windows
                        .iter()
                        .flat_map(|w| w.volumes.iter())
                        .any(|v| v.hit_sfx.is_some()),
                "`{id}` lands silently"
            );
        }

        // Control: ordinary swings are not dressed up.
        let jab = find(&set, "jab");
        assert!(
            !jab.events
                .iter()
                .any(|e| matches!(&e.kind, MoveEventKind::Vfx { .. })),
            "a jab that bursts makes the specials look like nothing"
        );
    }

    /// The up-B is a way home the planner can see (D250).
    ///
    /// `call_the_shark` commands no impulse, so `lift_speed` stays `0.0`. Do not
    /// add a fake lift: the search would then certify a rise that does not
    /// exist.
    #[test]
    fn the_sharks_summon_advertises_seconds_of_authority_and_no_lift() {
        use ambition_entity_catalog::RecoveryRoute;
        let set = crate::authored_movesets::shipped("npc_pirate_admiral");
        let frames = find(&set, "call_the_shark").frame_data();
        assert_eq!(
            frames.lift_speed, 0.0,
            "the summon must still command no rise; a fabricated one would have \
             the recovery search certify height the move never throws"
        );
        let RecoveryRoute::SustainedAuthority { seconds, reach } = frames.recovery_route else {
            panic!(
                "the summon offers {:?}, so a recovery planner reads it as no way \
                 home — which is exactly D250",
                frames.recovery_route
            );
        };
        assert_eq!(seconds, SHARK_RIDE_SECONDS, "the ride's own length");
        assert!(
            reach > 0.0 && reach < SHARK_RIDE_SECONDS * 260.0,
            "the claimed reach is {reach}, which is either nothing or the whole \
             straight-line ride — a recovery turns back toward the stage, and a \
             search that over-claims kills the fighter it meant to save"
        );

        // The 650px is travel, not threat. The move has no hitbox, the shark is
        // `Neutral` with no contact damage, and `reach` is half the ride's distance:
        // where he can go. So `frame_data` must not fold it into hazard. The brain
        // reads it on the motion road (`brain::fighter::options::travel_of` →
        // `RecoveryRoute::carry`); the attack menu gets nothing.
        assert_eq!(
            frames.hazard, None,
            "the mobility special is advertised as {:?} of OFFENSIVE reach, so \
             the CPU admiral will summon a shark at an opponent it cannot \
             touch and stand in the resulting move while they walk up",
            frames.hazard
        );
        assert_eq!(
            frames.threat_live_at_s, None,
            "a move that threatens nobody named a time at which it does"
        );
        assert!(
            frames.coverage.is_none() && frames.push_coverage.is_none(),
            "the up-b grew a volume: coverage={:?} push={:?}",
            frames.coverage,
            frames.push_coverage
        );
        // The carry is still readable, so it is not off every menu.
        assert_eq!(
            frames.recovery_route.carry(),
            reach,
            "the travel a motion planner reads is not the ride's own reach"
        );
    }
}
