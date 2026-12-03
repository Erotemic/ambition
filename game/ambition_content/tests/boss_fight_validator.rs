//! BD5 run over the shipped roster — `boss-design.md` §3's rules, measured.
//!
//! §3's original aspiration was an install-time gate (*"missing telegraph, empty fair_counters,
//! unpunishable heavy, simultaneity budget exceeded = ERRORS"*). By maintainer decision the
//! validator is DIAGNOSTIC today and non-blocking; it does not gate installation.
//!
//! So this test does what CC3's oracle does: it MEASURES, it prints a stable
//! report, and it pins the current findings so a change in a fight shows up as a
//! change in the report. Whether these pins ever become an install/shipping gate
//! is a separate maintainer decision, made after the engine can express and
//! calibrate boss feel — not an automatic consequence of BD7.

use std::collections::BTreeMap;

use ambition_boss_encounter::pattern::validator::{
    fight_beats, validate_fight, FightFinding, Severity,
};
use ambition_content::bosses::{boss_profiles_ron, seed_library_of, validator_bands_of};
use ambition_boss_encounter::pattern::profile::BossBehaviorProfile;

fn profiles() -> BTreeMap<String, BossBehaviorProfile> {
    ron::from_str(&boss_profiles_ron()).expect("boss_profiles.ron parses")
}

fn findings_for(id: &str, profile: &BossBehaviorProfile) -> Vec<FightFinding> {
    let beats = fight_beats(
        &profile.attack_pattern,
        &profile.attacks,
        profile.attack_windup,
        profile.attack_active,
        profile.attack_cooldown,
    );
    validate_fight(id, &beats, seed_library_of(ambition_content::pack::shipped()), validator_bands_of(ambition_content::pack::shipped()))
}

/// The bands parse, and they say what §3 pinned. A calibration file that drifted
/// from its own doc is worse than none.
#[test]
fn the_shipped_bands_are_section_threes_calibration_v0() {
    let b = validator_bands_of(ambition_content::pack::shipped());
    assert_eq!(b.tick_hz, 60.0);
    assert_eq!(b.telegraph_ticks.light, 12.0);
    assert_eq!(b.telegraph_ticks.medium, 20.0);
    assert_eq!(b.telegraph_ticks.heavy, 30.0);
    assert_eq!(b.recovery_ticks.heavy, 24.0);
    assert_eq!(b.recovery_ticks.medium, 12.0);
    assert_eq!(b.warn_deviation_frac, 0.2);
}

#[test]
fn the_validator_can_judge_every_move_the_roster_plays() {
    use ambition_boss_encounter::pattern::validator::Rule;
    let mut uncatalogued = Vec::new();
    for (id, profile) in profiles() {
        for f in findings_for(&id, &profile) {
            if f.rule == Rule::UncataloguedMove {
                uncatalogued.push(format!("{id}: {}", f.subject));
            }
        }
    }
    assert!(
        uncatalogued.is_empty(),
        "the validator cannot judge these moves — no seed catalogues them: {uncatalogued:?}"
    );
}

/// THE MEASUREMENT. Prints the full report and pins the error count.
///
/// Run it alone to read the report:
/// ```text
/// cargo test -p ambition_content --test boss_fight_validator -- --nocapture
/// ```
#[test]
fn the_shipped_roster_against_section_threes_rules() {
    let mut errors = 0usize;
    let mut warnings = 0usize;
    let mut report = String::new();

    for (id, profile) in profiles() {
        let findings = findings_for(&id, &profile);
        if findings.is_empty() {
            continue;
        }
        report.push_str(&format!("\n{id}:\n"));
        for f in &findings {
            match f.severity {
                Severity::Error => errors += 1,
                Severity::Warning => warnings += 1,
            }
            report.push_str(&format!(
                "  {:7?} {:24?} {:22} {}\n",
                f.severity, f.rule, f.subject, f.detail
            ));
        }
    }
    eprintln!(
        "\n=== BD5: the shipped roster vs boss-design.md §3 ===\n{report}\n\
               {errors} error(s), {warnings} warning(s)\n"
    );

    // The pin. Not zero — see this file's header. A change in either number means
    // a fight changed, and the report above says which and how.
    assert_eq!(
        (errors, warnings),
        (EXPECTED_ERRORS, EXPECTED_WARNINGS),
        "the roster's fairness profile changed. Read the report above. If a fight \
         got FAIRER, lower these numbers in the same commit; if it got less fair, \
         that is the finding."
    );
}

/// All 6 errors are rule 3, all in Enrage, all the same shape: the tightened enrage combos
/// chain a `Strike` straight into the next `Telegraph`, leaving the player no punish window at all.
/// §3 calls that an unpunishable attack; the authors called it escalation.
///
/// Of the 8 warnings, seven are rule 5: every shipped boss but two authors no
/// telegraph identity, so those attacks telegraph by duration alone. Today it is a
/// measurement; promotion to a hard error requires calibration and a separate
/// maintainer decision (not automatically after BD7). It is the single largest
/// readability gap the pipeline has found.
///
/// ⭐ The first was GNU-ton. His 2026-09-25 rework authors a pose and a cue for every
/// attack and a Rest after every one, which took his rule-5 warning AND his enrage
/// rule-3 error off this list (8/10 → 7/9) — the first fight made fairer by the
/// validator's own measure rather than recalibrated around it. The Flying
/// Spaghetti Monster's 2026-09-27 rework did the same (7/9 → 6/8): its six
/// moves each author a pose, the summon its own `summon` row so it no longer
/// shares the pulse's tell, and every Strike is followed by a Rest.
/// The T-rex's 2026-10-05 rework made it three (6/8 → 5/7): a tell identity for
/// every move, distinct from every other (the charge's tell carries the roar,
/// so it cannot be mistaken for the upward snap's), and a Rest after every
/// Strike.
/// The Mockingbird's 2026-10-06 air chase made it four (5/7 → 5/6): its
/// cycle of untelegraphed strikes became a scripted pattern whose every move
/// has its own pose and cue (the salvo's lock-on climbs where the missile's
/// beeps three times; the wide fan whistles; the double dive rears and
/// screams where the dive tips over), and a Rest after every Strike.
/// The Exploding Gradient's deletion (2026-10-14, the Hunny Horror took its
/// door) took two errors and its rule-5 warning with it (5/6 → 3/5). The Hunny Horror authors a pose and a cue for every move, each
/// its own, and a Rest after every Strike: it adds nothing.
/// Wolfenstein (2026-10-15, the Evil dimension) adds one error and one
/// warning (3/5 → 4/6): its `side_sweep` gives an Enrage punish window of 0
/// ticks against a floor of 12, and three of its attacks author no
/// telegraph. That is a finding for the fight, recorded in the queue.
/// His conducted fight (2026-10-17, "the leash") took them back (4/6 → 3/5):
/// a pose and a cue for every move, each its own, and a Rest after every
/// Strike.
/// The bossofthegame's stage jets (2026-11-17, `boss_stage_pyro`) add one error
/// (3/5 → 4/5): their tell is `mic_encore`, the pose of the encore that calls
/// Clause and Wren, so the two read the same. That is a finding for the fight,
/// recorded in the queue. (The jets went uncatalogued until 2026-11-29, and
/// two GNU2 strikes read as unpunishable until the validator credited a
/// `Select` arm's last strike with the Rest after the `Select`.)
/// The jets' own cue (2026-12-03, the rising hiss of `ability.fire.charge`)
/// took it back (4/5 → 3/5): the pose is still the encore's, and the sound
/// tells them apart.
///
/// The eighth warning: the smirking behemoth never demands a `WalkOut`. Its kit is a beam,
/// a sweep, a slam and a nova — every one answered by jumping or dashing. A player
/// never has to simply *step out of the way*.
///
/// Rule 1 (telegraph proportionality) fires nowhere, which corrects BD4 §7's
/// (`sweep`, `dash_through`), whose floor is 20 ticks, not a heavy's 30.
const EXPECTED_ERRORS: usize = 3;
const EXPECTED_WARNINGS: usize = 5;
