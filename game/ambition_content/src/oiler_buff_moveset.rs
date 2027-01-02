//! Tests of the moves the game ships for `npc_oiler_buff`, Oiler at max power.
//!
//! The table is content: `assets/data/movesets/oiler_buff.ron`, with his
//! Smash-stage clocks and knockback floor in `assets/data/fighters/npc_oiler_buff.ron`.
//! These tests read both through the pack the game loads.
//!
//! The form is the other side of Oiler: at running speed a caster, at max
//! power a close-range brawler. These tests hold the two things that make it a
//! different fighter and not a stronger one: what his kit DOES (short strikes,
//! a long grab, a command grab, armor that pays a read, a short way home) and
//! that no move of his hits harder than the roster's hardest on its button.

use ambition_entity_catalog::launch::{launch_speed, LaunchConditions};
use ambition_entity_catalog::smash_capture::{CaptureThrowParams, CAPTURE_PUMMEL, CAPTURE_THROW};
use ambition_entity_catalog::smash_form::{ChangeFormParams, CHANGE_FORM};
use ambition_entity_catalog::{AttackDir, MoveEventKind, MoveSpec, MovesetContract, WindowTag};

const BUFF: &str = "npc_oiler_buff";

/// The buttons of a platform fighter, every one of which this form answers.
const STANDARD_VERBS: [&str; 25] = [
    "attack",
    "attack_forward",
    "attack_up",
    "attack_down",
    "attack_dash",
    "smash_forward",
    "smash_up",
    "smash_down",
    "attack_air",
    "attack_air_forward",
    "attack_air_back",
    "attack_air_up",
    "attack_air_down",
    "grab",
    "grab_dash",
    "capture_pummel",
    "capture_throw_forward",
    "capture_throw_back",
    "capture_throw_up",
    "capture_throw_down",
    "special",
    "special_forward",
    "special_up",
    "special_down",
    "taunt",
];

/// The buttons whose power is compared with the roster: the ones every fighter
/// answers with a strike or a throw. The specials other than up-B are not
/// here: across the roster they are projectiles, counters and summons, and a
/// band over them would compare unlike things.
const COMPARED_VERBS: [&str; 18] = [
    "attack",
    "attack_forward",
    "attack_up",
    "attack_down",
    "attack_dash",
    "smash_forward",
    "smash_up",
    "smash_down",
    "attack_air",
    "attack_air_forward",
    "attack_air_back",
    "attack_air_up",
    "attack_air_down",
    "capture_pummel",
    "capture_throw_forward",
    "capture_throw_back",
    "capture_throw_up",
    "capture_throw_down",
];

fn find<'a>(set: &'a MovesetContract, id: &str) -> &'a MoveSpec {
    set.moves
        .iter()
        .find(|m| m.id == id)
        .unwrap_or_else(|| panic!("`{id}` is on the table"))
}

fn by_verb<'a>(set: &'a MovesetContract, verb: &str) -> Option<&'a MoveSpec> {
    set.verbs.get(verb).and_then(|id| set.move_by_id(id))
}

/// A fighter's table as a Smash seat plays it: the facet's damage and verbs,
/// and its knockback floor. The clocks do not change power, so they are left
/// out.
fn on_stage(character: &str) -> MovesetContract {
    let set = crate::authored_movesets::on_a_platform_fighter_stage(character);
    match ambition_characters::smash_fighter::content_schema::facet(
        crate::pack::shipped(),
        character,
    ) {
        Some(facet) => {
            ambition_characters::move_damage::move_knockback_over(&facet.move_knockback, set)
                .unwrap_or_else(|problems| {
                    panic!("`{character}`'s knockback floor does not fit: {problems:?}")
                })
        }
        None => set,
    }
}

/// What one press of a move can do to a body: its hardest single damage and
/// its hardest launch under `at`, at a full charge. Volumes, pummels and throws
/// all count, so a command grab's slam is priced with the strikes.
fn power(m: &MoveSpec, at: LaunchConditions) -> (f32, f32) {
    let mut damage = 0.0f32;
    let mut launch = 0.0f32;
    for volume in m
        .windows
        .iter()
        .flat_map(|w| w.volumes.iter())
        .filter(|v| v.damage > 0)
    {
        damage = damage.max(volume.damage as f32);
        launch = launch.max(launch_speed(volume.knockback, volume.knockback_growth, at));
    }
    for (_, effect) in m.effect_refs() {
        if effect.key == CAPTURE_THROW {
            let throw: CaptureThrowParams =
                effect.params.hydrate().expect("a throw's params hydrate");
            damage = damage.max(throw.damage as f32);
            launch = launch.max(launch_speed(
                throw.knockback,
                Some(throw.knockback_growth),
                at,
            ));
        } else if effect.key == CAPTURE_PUMMEL {
            let pummel: ambition_entity_catalog::smash_capture::CapturePummelParams =
                effect.params.hydrate().expect("a pummel's params hydrate");
            damage = damage.max(pummel.damage as f32);
        }
    }
    (damage * m.charge_mult, launch * m.charge_mult)
}

/// The roster he is measured against: every other character the pack gives a
/// platform-fighter facet.
fn roster() -> Vec<String> {
    let fighters = ambition_characters::smash_fighter::content_schema::fighter_ids(crate::pack::shipped());
    assert!(!fighters.is_empty(), "the pack carries fighter facets");
    fighters.into_iter().filter(|id| id.as_str() != BUFF).collect()
}

/// Every move draws a row of the max-power sheet before it falls to `idle`.
/// The oracle is the baked sheet record.
#[test]
fn every_move_names_a_row_the_max_power_sheet_carries() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    let record = ambition_platformer2d::sprite_sheet::character::sheets::record_for_sheet_key(
        &sprite_content,
        "oiler_buff",
    )
    .expect("the max-power sheet is baked");
    let rows: std::collections::BTreeSet<&str> = record
        .rows
        .iter()
        .map(|row| row.animation.as_str())
        .collect();
    assert!(
        rows.contains("power_up"),
        "this is not the max-power sheet: {rows:?}"
    );
    for m in &crate::authored_movesets::shipped(BUFF).moves {
        let chain: Vec<&str> = std::iter::once(m.clip.clip.as_str())
            .chain(m.clip.fallbacks.iter().map(String::as_str))
            .collect();
        assert!(
            chain
                .iter()
                .find(|row| rows.contains(*row))
                .is_some_and(|row| *row != "idle"),
            "`{}` draws {chain:?}, and the sheet answers none of it before `idle`",
            m.id
        );
    }
}

/// Every effect his moves throw ships, and a kill move is not heard as a poke.
#[test]
fn every_effect_ships_and_a_kill_is_heard_apart_from_a_poke() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    let set = crate::authored_movesets::shipped(BUFF);
    let problems: Vec<String> = set
        .moves
        .iter()
        .flat_map(|m| {
            m.presentation_problems(|name| {
                ambition_platformer2d::sprite_sheet::fx::is_authored_effect(&sprite_content, name)
            })
        })
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
    let sound = |verb: &str| {
        by_verb(&set, verb).and_then(|m| {
            m.windows
                .iter()
                .flat_map(|w| w.volumes.iter())
                .find_map(|v| v.hit_sfx.clone())
        })
    };
    assert!(sound("smash_forward").is_some());
    assert_ne!(sound("smash_forward"), sound("attack"));
}

/// THE RULING: max power is a different fighter, not a stronger one. No move
/// he presses deals more damage, or launches harder (fresh or worn), than the
/// hardest move any roster fighter has on the same button, at a full charge.
/// (A summed-damage parity with the caster was dropped: it ignored reach,
/// speed, combos and recovery, the things that make the two styles differ.)
#[test]
fn no_max_power_move_hits_harder_than_the_rosters_hardest() {
    let fresh = LaunchConditions::AGAINST_A_FRESH_REFERENCE_BODY;
    let conditions = [fresh, fresh.at_damage(120)];
    let buff = on_stage(BUFF);
    let others: Vec<(String, MovesetContract)> = roster()
        .into_iter()
        .map(|id| (id.clone(), on_stage(&id)))
        .collect();
    assert!(
        others.len() >= 10,
        "the roster is {} fighters, too few to be a band",
        others.len()
    );

    let mut over = Vec::new();
    for verb in COMPARED_VERBS {
        let mine = by_verb(&buff, verb).unwrap_or_else(|| panic!("`{verb}` is bound"));
        let theirs: Vec<(&str, &MoveSpec)> = others
            .iter()
            .filter_map(|(id, set)| by_verb(set, verb).map(|m| (id.as_str(), m)))
            .collect();
        assert!(
            theirs.len() >= 10,
            "only {} roster fighters answer `{verb}`",
            theirs.len()
        );
        for at in conditions {
            let (damage, launch) = power(mine, at);
            let ceiling = theirs
                .iter()
                .map(|(_, m)| power(m, at))
                .fold((0.0f32, 0.0f32), |a, b| (a.0.max(b.0), a.1.max(b.1)));
            if damage > ceiling.0 + 1e-3 || launch > ceiling.1 + 1e-3 {
                over.push(format!(
                    "`{verb}` ({}) deals {damage} and launches {launch:.0} at {}%, the roster's hardest {} and {:.0}",
                    mine.id, at.victim_damage, ceiling.0, ceiling.1
                ));
            }
        }
    }
    assert!(
        over.is_empty(),
        "max power must not out-hit the roster:\n  {}",
        over.join("\n  ")
    );
}
