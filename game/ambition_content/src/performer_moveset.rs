//! Tests of the moves the game ships for `performer`.
//!
//! The table is content: `assets/data/movesets/performer.ron`. These tests read it
//! through [`crate::authored_movesets::shipped`], the table the pack loads.

/// The trap. Jon:
///
/// > *"When down-b is resolved to the trapdoor move, a trapdoor opens and the
/// > character descends underground. In this subterranean state they can move
/// > for up to the timelimit of the move (3 seconds) where they move is shown
/// > by a unopened trap door sprite on the ground. When the move ends or the
/// > character ends the move by pressing a non-move action, the final stage of
/// > the move happens, where the trapdoor opens and then they leap out with an
/// > explosion and hurtbox in the area."*
///
/// Five stages, one constant each:
///
/// 1. `DOOR_OPENS_S`: the boards give. She is still in the world.
/// 2. `SINK_AT_S`: she descends. `BodyMode::Submerged`: not drawn, not
///    hittable, no gravity, no geometry, and the door closes over her.
/// 3. `HOLD_UNDER_AT_S`..`MAX_UNDER_S`: the subterranean state. She steers,
///    surface-locked to the boards she went through, shown as an unopened
///    trapdoor sliding along the floor. The clock freezes on this beat.
/// 4. `EXIT_DOOR_OPENS_S`: a press ends the freeze (or the time limit does)
///    and the exit trapdoor opens. She is still under it.
/// 5. `SURFACE_AT_S`: she leaps out: the surfacing launch, the firework, and
///    a hitbox over the door. The launch is part of the placement
///    (`TrapdoorParams::leap_speed`), not a separate event.
///
/// The subterranean beat is a duration, not a hold: she gets the full three
/// seconds without holding B, and an action press ends it early. See
/// [`ChargeSustain::UntilPressedAgain`].
///
/// `blink_out` runs at 52ms a frame. The boards give on frame 2 and she is
/// through them by frame 3, when she leaves the world.

/// How long the lift takes.
///
/// Long enough to see: at 60Hz this is 33 ticks, and the largest single tick
/// moves her about 13px. She is lifted, not teleported.
const LIFT_S: f32 = 0.55;

/// The move's time limit under the stage. Jon: *"they can move for up to the
/// timelimit of the move (3 seconds)."*
///
/// At 1.2× her 204 run speed this is about 735 world px, several stage widths.
/// The design biases toward strong moves; this is the first knob to turn if it
/// is too good.

/// The puff of smoke that hides the trick, like a stage trap door.
///
/// It fires on both forms and on the first frame, before anyone knows if the
/// boards will give. It is the misdirection: an effect that appeared only on
/// success would tell the opponent which form they are watching.
///
/// `smoke_puff` (a `generic_exotic_fx` row whose frames grow), not
/// `smoke_burst`, which is a row of `generic_explosions` despite its name.

/// The flyline catches her later than the trap drops her: the wire goes taut
/// before it pulls, which is the beat `fly`'s first two frames draw.
const WIRE_AT_S: f32 = 0.12;

/// When the winch stops and the rope lets go.
///
/// The move must outlast the lift. The kernel owns the wire's clock
/// (`WireState::lift_remaining_s`), so a timeline that ended first would leave
/// a maneuver with no animation. Guarded by
/// `the_lift_fits_inside_the_move_that_authors_it`.

#[cfg(test)]
mod tests {
    use super::*;

    /// Every effect she names is a shipped row. `is_authored_effect` reads the
    /// rows from the baked manifests, so this asks what the renderer asks.
    ///
    /// This only checks that the art exists, not that it is the right art. A real
    /// explosion row used as smoke would pass. See
    /// [`the_wire_names_nothing_belonging_to_the_trapdoor`] for one such case.
    #[test]
    fn every_effect_she_names_is_a_row_that_ships() {
        let set = crate::authored_movesets::shipped("performer");
        // Collect problems across every move, then assert once, so one run reports
        // every move that references a renamed effect.
        let mut problems: Vec<String> = Vec::new();
        for m in &set.moves {
            problems.extend(m.presentation_problems(
                |name| ambition_platformer2d::sprite_sheet::fx::is_authored_effect(&ambition_platformer2d::sprite_sheet::test_support::shared_sprites(), name),
            ));
        }
        // Before the palette checks below: a renamed effect fails those too, with a
        // less helpful message.
        assert!(problems.is_empty(), "{problems:?}");
    }

    /// One writer of exit velocity.
    ///
    /// An `Impulse` event at `SURFACE_AT_S` is applied inline in
    /// `advance_move_playback`, and the `smash.trapdoor` surfacing beat is a
    /// message handled later whose `TransitVelocity::Zero` overwrites it. So the
    /// timeline must not carry both. `TrapdoorParams::leap_speed` is the
    /// authority.
    #[test]
    fn the_leap_has_one_authority_and_it_is_the_surfacing_beat() {
        use ambition_entity_catalog::smash_trapdoor::{TrapdoorParams, TRAPDOOR};
        use ambition_entity_catalog::MoveEventKind;
        let set = crate::authored_movesets::shipped("performer");
        let trap = set
            .moves
            .iter()
            .find(|m| m.id == "performer_trapdoor")
            .expect("the trap is in her table");

        assert!(
            !trap
                .events
                .iter()
                .any(|e| matches!(e.kind, MoveEventKind::Impulse { .. })),
            "the trap authors an Impulse again. It lands on the same frame as \
             the surfacing beat, which writes velocity from a LATER system, so \
             the impulse is silently deleted — put the launch on \
             `TrapdoorParams::leap_speed` instead"
        );

        let surfacing: Vec<TrapdoorParams> = trap
            .events
            .iter()
            .filter_map(|e| match &e.kind {
                MoveEventKind::Effect(effect) if effect.key == TRAPDOOR => {
                    effect.params.clone().hydrate().ok()
                }
                _ => None,
            })
            .filter(|p: &TrapdoorParams| !p.submerge)
            .collect();
        assert_eq!(
            surfacing.len(),
            1,
            "she comes back up exactly once; {} beats claim to",
            surfacing.len()
        );
        assert!(
            surfacing[0].leap_speed > 0.0,
            "she surfaces at {} px/s, so she steps up out of the hole instead of \
             leaping — the move's whole payoff is the space the leap buys",
            surfacing[0].leap_speed
        );
    }

    /// She goes under and comes back: two beats of `smash.trapdoor`. Without the
    /// second she stays in `BodyMode::Submerged` for the rest of the match.
    /// `author_trapdoor` cannot see the rest of the timeline, so the guard is
    /// here.
    #[test]
    fn the_trap_puts_her_under_the_stage_and_brings_her_back() {
        use ambition_entity_catalog::smash_trapdoor::{TrapdoorParams, TRAPDOOR};
        use ambition_entity_catalog::MoveEventKind;

        let set = crate::authored_movesets::shipped("performer");
        // Grounded form only: the airborne one goes nowhere.
        for id in ["performer_trapdoor"] {
            let mv = set
                .moves
                .iter()
                .find(|m| m.id == id)
                .unwrap_or_else(|| panic!("`{id}` is in her table"));
            let beats: Vec<(f32, TrapdoorParams)> = mv
                .events
                .iter()
                .filter_map(|ev| match &ev.kind {
                    MoveEventKind::Effect(effect) if effect.key == TRAPDOOR => Some((
                        ev.at_s,
                        effect.params.hydrate().expect("trapdoor params hydrate"),
                    )),
                    _ => None,
                })
                .collect();
            assert_eq!(beats.len(), 2, "`{id}` is a round trip, not a one-way door");
            assert!(beats[0].1.submerge, "the first beat drops her through");
            assert!(!beats[1].1.submerge, "the second beat brings her back");
            assert!(
                beats[0].0 < beats[1].0,
                "`{id}` surfaces at {}s before it submerges at {}s",
                beats[1].0,
                beats[0].0
            );
            assert!(
                beats[1].0 < mv.duration_s,
                "`{id}` surfaces after the move ends, so it never surfaces"
            );
            assert!(
                beats[1].1.surface_reach > 0.0,
                "`{id}` comes up through a FLOOR; a zero reach disables the \
                 search and drops her wherever she happened to be"
            );
        }
    }

    /// The recovery still costs an airtime. `UpSpecial::Standard` stamps
    /// `gates.recovery` on the move it lowers; a replacement inserted after that
    /// must carry the cost, or she gets unlimited flight.
    #[test]
    fn the_flyline_spends_the_airtimes_recovery() {
        let set = crate::authored_movesets::shipped("performer");
        let up = set
            .moves
            .iter()
            .find(|m| m.id == "performer_curtain_call")
            .expect("her up-B is in the table");
        assert_ne!(
            up.gates.recovery,
            ambition_entity_catalog::RecoveryUse::None,
            "an up-B that costs nothing is flight"
        );
    }
}
