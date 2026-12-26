//! The rows an enemy reads by (Jon, 2026-10-30: enemies that "notice, space,
//! telegraph, attack similar to hollow knight enemies"): its `notice` row
//! while it stands and looks at a foe it has just seen, and its `windup` row
//! held over the startup of its swing, the windup of its volley or the tell
//! before its dive: the telegraph, before its attack plays. A flyer that waits
//! on its perch has its `perch` row.
//!
//! Derived from rollback state every tick (the brain's notice beat, the
//! swing's phase), as the fade rows are. A sheet without the row draws as
//! though nothing were pinned ([`PinnedRow`]), so a body with no such art is
//! drawn as before.

use ambition_characters::brain::Brain;
use crate::actor_tuning::ActorPolicy;
use crate::moveset::MeleeSwingQuery;
use crate::AttackPhase;
use ambition_sprite_sheet::character::PinnedRow;
use ambition_time::SimTick;
use bevy::prelude::*;

/// The length of a tick, for the clock of a held row (s).
const TICK_S: f32 = 1.0 / 60.0;

/// The name [`pin_telegraph_rows`] writes its pins under ([`PinnedRow::pin_as`]).
pub const TELEGRAPH_ROW_WRITER: &str = "telegraph";
/// The row of a body that has just seen its foe.
pub const NOTICE_ROW: &str = "notice";
/// The row of a flyer that keeps still on its perch (`Brain::is_perched`).
pub const PERCH_ROW: &str = "perch";
/// The row held over a swing's startup.
pub const WINDUP_ROW: &str = "windup";
/// Optional row for a tell that precedes the attack's own startup.
const BRAIN_WINDUP_ROW: &str = "brain_windup";

/// The warning row, its elapsed time, and whether it loops.
pub fn telegraph_row(brain: Option<&Brain>, swing: Option<&crate::MeleeSwing>, clock: f32) -> Option<(&'static str, f32, bool)> {
    if brain.is_some_and(Brain::is_noticing) {
        return Some((NOTICE_ROW, brain.and_then(Brain::notice_elapsed).unwrap_or(clock), true));
    }
    if brain.is_some_and(Brain::is_perched) {
        return Some((PERCH_ROW, clock, true));
    }
    if let Some(elapsed) = brain.and_then(Brain::ranged_windup_elapsed) {
        return Some((BRAIN_WINDUP_ROW, elapsed, false));
    }
    if brain.is_some_and(Brain::is_winding_up) {
        return Some((BRAIN_WINDUP_ROW, clock, true));
    }
    let swing = swing.filter(|swing| !swing.done())?;
    matches!(swing.phase()?, AttackPhase::Startup).then_some((WINDUP_ROW, swing.elapsed, true))
}

/// Pin each enemy's notice and windup rows. A pin another system wrote (a
/// fade, a rest) is left alone. (sim)
pub fn pin_telegraph_rows(
    tick: Res<SimTick>,
    mut bodies: Query<(Entity, Option<&Brain>, MeleeSwingQuery, Option<&mut PinnedRow>), With<ActorPolicy>>,
    mut commands: Commands,
) {
    let clock = tick.get() as f32 * TICK_S;
    for (entity, brain, swing, pinned) in &mut bodies {
        let row = telegraph_row(brain, swing.swing().as_ref(), clock)
            .map(|(row, elapsed, looping)| {
                let rows = match row {
                    BRAIN_WINDUP_ROW => &[BRAIN_WINDUP_ROW, WINDUP_ROW][..],
                    WINDUP_ROW => &[WINDUP_ROW],
                    PERCH_ROW => &[PERCH_ROW],
                    _ => &[NOTICE_ROW],
                };
                (rows, elapsed, looping)
            });
        match (row, pinned) {
            (Some((rows, elapsed, looping)), None) => {
                let mut pin = PinnedRow::default();
                pin.pin_as(TELEGRAPH_ROW_WRITER, rows, elapsed, looping);
                commands.entity(entity).try_insert(pin);
            }
            (Some((rows, elapsed, looping)), Some(mut pinned)) if pinned.written_by(TELEGRAPH_ROW_WRITER) || !pinned.is_pinned() => {
                pinned.pin_as(TELEGRAPH_ROW_WRITER, rows, elapsed, looping);
            }
            (None, Some(mut pinned)) if pinned.written_by(TELEGRAPH_ROW_WRITER) => pinned.clear(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AttackIntent, AttackSpec, MeleeSwing};
    use bevy::math::Vec2;

    /// A raptor's swipe: 0.28 s windup, 0.08 s strike, 0.32 s recovery.
    fn swipe(elapsed: f32) -> MeleeSwing {
        let mut swing = MeleeSwing::new(AttackSpec {
            intent: AttackIntent::Forward,
            startup_seconds: 0.28,
            active_seconds: 0.08,
            recovery_seconds: 0.32,
            hitbox_offset: Vec2::ZERO,
            hitbox_half_size: Vec2::ZERO,
            self_impulse: Vec2::ZERO,
            knockback: Vec2::ZERO,
        });
        swing.elapsed = elapsed;
        swing
    }

    /// The windup row is held over the swing's startup only: its strike and
    /// its recovery are its attack row's, and between swings nothing is
    /// pinned.
    #[test]
    fn the_windup_row_is_held_over_the_startup_only() {
        assert_eq!(telegraph_row(None, Some(&swipe(0.1)), 5.0), Some((WINDUP_ROW, 0.1, true)));
        assert_eq!(telegraph_row(None, Some(&swipe(0.3)), 5.0), None, "the strike");
        assert_eq!(telegraph_row(None, Some(&swipe(0.5)), 5.0), None, "the recovery");
        assert_eq!(telegraph_row(None, None, 5.0), None, "between swings");
    }

    #[test]
    fn a_volley_tell_starts_when_aim_locks_and_does_not_loop() {
        use ambition_characters::brain::state_machine::{RangedVolleyPhase, SkirmisherCfg, SkirmisherState};
        use ambition_characters::brain::{RangedVolley, StateMachineCfg};

        let brain = Brain::StateMachine(StateMachineCfg::Skirmisher {
            cfg: SkirmisherCfg {
                ranged_volley: Some(RangedVolley { windup_s: 0.5, firing_s: 0.0, recovery_s: 1.0, aim: ambition_characters::brain::VolleyAim::Target }),
                ..SkirmisherCfg::RANGER_DEFAULT
            },
            state: SkirmisherState {
                volley_phase: RangedVolleyPhase::Windup { remaining: 0.375, aim: Vec2::X },
                ..Default::default()
            },
        });
        assert_eq!(telegraph_row(Some(&brain), None, 5.0), Some((BRAIN_WINDUP_ROW, 0.125, false)));
    }
}
