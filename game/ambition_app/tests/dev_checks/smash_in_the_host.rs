//! Dev checks of `crate::smash_in_the_host`: run when you change Smash's
//! knockback rules or its percent curve.

use crate::smash_in_the_host::open_the_lobby;
use crate::smash_in_the_host::ring_out::{george_cell, measure_cell, JAB};

/// THE SWEEP, AND THE PIN ON ITS RESULT.
///
/// ⭐⭐ THE SMALLEST PASSING VALUE, NOT A VALUE THAT PASSES. Jon's
/// instruction was explicit that `2x` is "the right region to investigate"
/// and NOT an acceptance criterion, so this walks the range upward and
/// takes the FIRST value that clears both ends of the curve at once. Any
/// larger value would also clear the kill bar, which is precisely why
/// "it passes" is not evidence that it is the right number.
///
/// ⭐ `1.0` IS A LIVE CANDIDATE, NOT A BEFORE-WITNESS THAT MUST FAIL. It
/// used to be asserted as the unrepaired law, on the premise that the
/// percent curve was independently too shallow. That premise is not
/// established: `stale_knockback_influence` alone lifts this exact cell
/// from ~327px/s to ~521px/s, past the 500px/s tumble threshold, and the
/// simulation produced a knockout at `1.00` which the old side-line gate
/// discarded. If 1.0 converts, 1.0 is the answer and the second repair was
/// never needed.
#[test]
#[ignore = "dev check: change Smash's knockback rules or its percent curve"]
fn the_declared_percent_scale_is_the_smallest_value_that_clears_the_bar() {
    let candidates = [1.0f32, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5];
    let mut rows: Vec<String> = Vec::new();
    let mut smallest_passing: Option<f32> = None;
    let mut rage_leaks: Vec<(f32, i32, i32)> = Vec::new();
    let mut unrepaired: Option<(bool, bool)> = None;
    for scale in candidates {
        let mut kill_cell = george_cell(JAB, 0, 700, true);
        kill_cell.scale = Some(scale);
        let kill = {
            let mut app = open_the_lobby();
            measure_cell(&mut app, &kill_cell)
        };
        let mut poke_cell = george_cell(JAB, 0, 0, false);
        poke_cell.scale = Some(scale);
        let poke = {
            let mut app = open_the_lobby();
            measure_cell(&mut app, &poke_cell)
        };
        rows.push(format!(
            "  scale {scale:>4.2} | 700% stale: {:<5} launch {:>7.1}px/s \
             (body peak {:>7.1}, lateral {:>6.1} of {:.0}, side {}) \
             | 0% fresh: {:<4} launch {:>6.1}px/s",
            if kill.left_the_world { "KO" } else { "ALIVE" },
            kill.resolved_launch.unwrap_or(f32::NAN),
            kill.peak_body_speed,
            kill.peak_lateral,
            kill.lateral_needed,
            kill.crossed_the_side_line,
            if poke.left_the_world { "KO" } else { "poke" },
            poke.resolved_launch.unwrap_or(f32::NAN),
        ));
        if (kill.attacker_damage_taken, poke.attacker_damage_taken) != (0, 0) {
            rage_leaks.push((scale, kill.attacker_damage_taken, poke.attacker_damage_taken));
        }
        if scale == 1.0 {
            unrepaired = Some((kill.left_the_world, poke.left_the_world));
        }
        // ⭐ THE STAGE'S OWN VERDICT. A knockout is a knockout, through
        // whichever of the four blast boundaries the launch reaches: this
        // gate used to demand a SIDE exit and so rejected real kills from a
        // move that launches ~36° upward, which is what drove the constant
        // to 1.5. The 0% cell must stay survivable, so the repair is a
        // percent term and not a flat knockback buff.
        if kill.left_the_world && !poke.left_the_world && smallest_passing.is_none() {
            smallest_passing = Some(scale);
        }
    }
    let table = rows.join("\n");
    println!("PERCENT-SCALE SWEEP (fresh attacker, stage centre, neutral input)\n{table}");
    assert!(
        rage_leaks.is_empty(),
        "rage leaked into these readings (scale, 700% attacker meter, 0% \
         attacker meter), so they are not about the percent curve: \
         {rage_leaks:?}\n{table}"
    );
    // ⭐⭐ THE PREMISE THE SHIPPED MULTIPLIER RESTS ON: at `1.0`, the percent
    // term exactly as first written, a fully stale 700% jab leaves the
    // stock standing (under `launch_decay` it travels about 247 px), and a
    // 0% jab is a poke, so the 1.0 row can witness anything at all. The
    // 1.0 row goes RED exactly when `1.0` starts ending the stock, the one
    // moment anybody needs telling: the multiplier is then unearned.
    let (kill_at_one, poke_at_one) =
        unrepaired.expect("the sweep measures the unrepaired scale 1.0");
    assert!(
        !poke_at_one,
        "a 0% jab killed at scale 1.0, so the 1.0 row cannot witness \
         anything.\n{table}"
    );
    assert!(
        !kill_at_one,
        "at scale 1.00 a fully stale 700% jab ENDED THE STOCK. The base \
         scale carries the percent curve to a knockout again, so Smash's \
         `victim_percent_knockback_scale` is unearned and should return to \
         1.0.\n{table}"
    );
    assert_eq!(
        smallest_passing,
        ambition_demo_smash::smash_combat_rules().victim_percent_knockback_scale,
        "the DECLARED percent scale is not the smallest swept value that both \
         converts at 700% and stays a poke at 0%.\n{table}\n\
         ⇒ Set `victim_percent_knockback_scale` in Smash's `room_rules.ron` to the smallest passing \
         value above. If nothing passed, the percent curve is not the whole \
         defect and raising this knob further is the wrong repair."
    );
}
