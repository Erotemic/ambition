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
const CASTER: &str = "npc_oiler";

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

/// Every Smash press reaches a move of his own, in both postures. Side-B is a
/// grab on the floor and a flat charge in the air, so neither posture's side
/// press falls through to the neutral special.
#[test]
fn every_button_of_the_stage_reaches_a_max_power_move() {
    let set = crate::authored_movesets::shipped(BUFF);
    for verb in STANDARD_VERBS {
        let id = set
            .verbs
            .get(verb)
            .unwrap_or_else(|| panic!("`{verb}` is not bound at max power"));
        assert!(
            set.move_by_id(id).is_some(),
            "`{verb}` names `{id}`, which is not on the table"
        );
    }
    let side = |grounded| {
        set.move_for_directional_verb("special", AttackDir::Forward, grounded)
            .map(|m| m.id.as_str())
    };
    let neutral = set.verbs["special"].as_str();
    assert_ne!(
        side(true),
        Some(neutral),
        "a grounded side-B plays the neutral special"
    );
    assert_ne!(
        side(false),
        Some(neutral),
        "an airborne side-B plays the neutral special"
    );
    assert_ne!(
        side(true),
        side(false),
        "the clamp is a grab, and a grab needs the floor"
    );
    for grounded in [true, false] {
        assert_eq!(
            set.move_for_directional_verb("special", AttackDir::Down, grounded)
                .map(|m| m.id.as_str()),
            Some(set.verbs["special_down"].as_str()),
            "down-B changes his form from the floor and from the air (grounded: {grounded})"
        );
    }
}

/// His down-B takes him back to the caster, the caster's takes him here, and
/// leaving max power is a commitment: nothing protects him while the valves
/// shut, and the change comes at the end of the move.
#[test]
fn ease_off_returns_him_to_the_caster_and_leaves_him_open() {
    let into = |character: &str| -> Vec<(String, f32, f32)> {
        let set = crate::authored_movesets::shipped(character);
        let down_b = by_verb(&set, "special_down").expect("a down-B");
        down_b
            .events
            .iter()
            .filter_map(|e| match &e.kind {
                MoveEventKind::Effect(effect) if effect.key == CHANGE_FORM => Some((
                    effect
                        .params
                        .hydrate::<ChangeFormParams>()
                        .expect("params hydrate")
                        .into,
                    e.at_s,
                    down_b.duration_s,
                )),
                _ => None,
            })
            .collect()
    };
    let back = into(BUFF);
    assert_eq!(back.len(), 1, "one change of form: {back:?}");
    assert_eq!(back[0].0, CASTER);
    assert_eq!(
        into(CASTER).first().map(|c| c.0.as_str()),
        Some(BUFF),
        "and the caster's down-B comes here"
    );

    let set = crate::authored_movesets::shipped(BUFF);
    let ease_off = by_verb(&set, "special_down").unwrap();
    let guarded: Vec<&WindowTag> = ease_off
        .windows
        .iter()
        .map(|w| &w.tag)
        .filter(|tag| !matches!(tag, WindowTag::Startup | WindowTag::Recovery))
        .collect();
    assert!(
        guarded.is_empty(),
        "Ease Off must leave him open, and it has {guarded:?}"
    );
    let (_, at_s, duration) = &back[0];
    assert!(
        *at_s >= 0.8 * duration,
        "the change comes at {at_s}s of {duration}s: the shut-down is the price"
    );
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

/// The style, as the moves state it: his forward and down tilts and smashes,
/// dash attack and forward air reach no farther than the caster's on the same
/// button, and his grab reaches farther. A brawler gets in, then holds on. (The jabs are not
/// compared: each side's jab is its answer up close.)
#[test]
fn his_strikes_are_shorter_than_the_casters_and_his_grab_is_longer() {
    let buff = crate::authored_movesets::shipped(BUFF);
    let caster = crate::authored_movesets::shipped(CASTER);
    let reach =
        |set: &MovesetContract, verb: &str| by_verb(set, verb).map(|m| m.frame_data().reach);
    let mut compared = 0;
    for verb in [
        "attack_forward",
        "attack_down",
        "attack_dash",
        "smash_forward",
        "smash_down",
        "attack_air_forward",
    ] {
        let (Some(mine), Some(theirs)) = (reach(&buff, verb), reach(&caster, verb)) else {
            continue;
        };
        compared += 1;
        assert!(
            mine <= theirs + 1e-3,
            "`{verb}` reaches {mine} px at max power and {theirs} px at running speed"
        );
    }
    assert!(compared >= 5, "only {compared} buttons compared");
    let grab = |set: &MovesetContract| by_verb(set, "grab").expect("a grab").frame_data().reach;
    assert!(
        grab(&buff) > grab(&caster),
        "his grab ({}) must out-reach the caster's ({})",
        grab(&buff),
        grab(&caster)
    );
}

/// Each special pays a read in its own way.
///
/// - Pressure Punch armors its drive, not its charge, and does not store.
/// - The clamp is a grab (a shield does not stop it) that throws in the same
///   move, and its whiff costs more than its startup.
/// - The uppercut is his way home, a shorter climb than the caster's, and he
///   falls helpless after it. The air side-B adds no height.
/// - The jab confirms into a string on hit only.
#[test]
fn each_special_pays_a_read_in_its_own_way() {
    let set = crate::authored_movesets::shipped(BUFF);

    let punch = by_verb(&set, "special").unwrap();
    let charge = punch.move_charge.expect("the punch charges");
    assert!(
        !charge.stores,
        "a brawler commits in front of you: the charge does not store"
    );
    let frames = punch.frame_data();
    let live_end = frames.active_spans.iter().map(|s| s.1).fold(0.0, f32::max);
    let armor: Vec<(f32, f32)> = punch
        .windows
        .iter()
        .filter(|w| matches!(w.tag, WindowTag::ArmorUnder { .. }))
        .map(|w| (w.start_s, w.end_s))
        .collect();
    assert_eq!(armor.len(), 1, "one armored drive");
    assert!(
        armor[0].0 > charge.hold_at_s,
        "the armor starts after the charge: a held punch is not a wall"
    );
    assert!(armor[0].1 >= live_end, "and holds until the punch is out");

    let clamp = by_verb(&set, "special_forward").unwrap();
    let clamp_frames = clamp.frame_data();
    assert!(clamp_frames.ignores_guard, "the clamp is a grab");
    let catch_end = clamp_frames
        .active_spans
        .iter()
        .map(|s| s.1)
        .fold(0.0, f32::max);
    let slam = clamp
        .events
        .iter()
        .find(|e| matches!(&e.kind, MoveEventKind::Effect(effect) if effect.key == CAPTURE_THROW))
        .expect("the clamp throws what it catches");
    assert!(slam.at_s > catch_end && slam.at_s < clamp.duration_s);
    assert!(
        clamp_frames.recovery_s > clamp_frames.startup_s,
        "a whiffed clamp is punished"
    );

    let up_b = by_verb(&set, "special_up").unwrap();
    assert!(up_b.gates.recovery.arms_freefall());
    let caster = crate::authored_movesets::shipped(CASTER);
    let caster_lift = by_verb(&caster, "special_up")
        .unwrap()
        .frame_data()
        .lift_speed;
    let lift = up_b.frame_data().lift_speed;
    // The climb, not the launch: max power falls much harder, so a faster
    // launch can still climb less (v^2 / 2g under each form's own gravity).
    let gravity = |id: &str| {
        ambition_characters::smash_fighter::content_schema::facet(crate::pack::shipped(), id)
            .and_then(|facet| facet.body.as_ref().and_then(|body| body.gravity))
            .unwrap_or_else(|| panic!("`{id}`'s facet states its gravity"))
    };
    let climb = lift * lift / (2.0 * gravity(BUFF));
    let caster_climb = caster_lift * caster_lift / (2.0 * gravity(CASTER));
    assert!(
        climb > 0.0 && climb < caster_climb,
        "his climb ({climb:.0}) is a heavy's, under the caster's ({caster_climb:.0})"
    );
    let shoulder = by_verb(&set, "special_air_forward").expect("an air side-B");
    assert_eq!(shoulder.gates.stance, ambition_entity_catalog::MoveStance::Airborne);
    assert_eq!(
        shoulder.frame_data().lift_speed,
        0.0,
        "the shoulder charge is not a second climb"
    );

    let jab = by_verb(&set, "attack").unwrap();
    let string: Vec<_> = jab.frame_data().cancel_windows;
    assert!(!string.is_empty(), "the jab confirms into a string");
    assert!(
        jab.windows.iter().all(|w| match &w.tag {
            WindowTag::Cancelable { condition, .. } =>
                *condition == ambition_entity_catalog::CancelCondition::OnHit,
            _ => true,
        }),
        "the string continues on hit only, so a shielded jab pays its recovery"
    );
}

/// The table is authored at his Smash-stage clocks, which the facet restates:
/// the stage retime of every move it names is the identity, so the frames a
/// reader sees in the table are the frames he plays.
#[test]
fn the_table_is_authored_at_the_clocks_his_facet_states() {
    let facet =
        ambition_characters::smash_fighter::content_schema::facet(crate::pack::shipped(), BUFF)
            .expect("max power has a fighter facet");
    let set = crate::authored_movesets::shipped(BUFF);
    assert!(
        facet.move_timing.len() >= 15,
        "the facet times {} moves",
        facet.move_timing.len()
    );
    for (id, timing) in &facet.move_timing {
        let frames = find(&set, id).frame_data();
        let first = frames
            .active_spans
            .iter()
            .map(|s| s.0)
            .fold(f32::INFINITY, f32::min);
        let last = frames.active_spans.iter().map(|s| s.1).fold(0.0, f32::max);
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(
            close(first, timing.hit_s)
                && close(last, timing.last_s)
                && close(frames.total_s, timing.total_s),
            "`{id}` is authored {first}/{last}/{} and its facet says {}/{}/{}",
            frames.total_s,
            timing.hit_s,
            timing.last_s,
            timing.total_s
        );
    }
}
