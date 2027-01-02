//! Tests of George Booul's moves.
//!
//! George is a heavy commitment fighter with three fast pokes and otherwise
//! slow, high-damage attacks; the startup gap between those groups is part of
//! his character contract. His table is content: `smash_moveset.ron` beside his
//! fighter facet in the character-authoring submodule, which the demo's pack
//! selects. These tests read it through `crate::smash_pack::PACK.moveset(id)`,
//! the table the demo plays.

use ambition_entity_catalog::MovesetContract;

/// The table the demo plays for George.
fn shipped() -> MovesetContract {
    crate::smash_pack::PACK.moveset(crate::SMASH_GEORGE_BOOUL)
}

mod tests {
    use super::*;

    use ambition_entity_catalog::MoveSpec;

    fn find(set: &MovesetContract, id: &str) -> MoveSpec {
        set.moves
            .iter()
            .find(|m| m.id == id)
            .unwrap_or_else(|| panic!("{id} exists"))
            .clone()
    }

    // `SmashRepertoire` owns the verb strings and has no `Default` or private
    // fields, so a missing or renamed slot is a compile error here. That every
    // press is answered in every posture is checked by
    // `ambition_entity_catalog::smash_repertoire` and the host ratchet
    // `smash_roster_movesets::report_the_smash_kit_every_selectable_fighter_has`.

    // ── the specials ─────────────────────────────────────────────────────────

    /// Every press a body can make reaches a move, in both postures.
    #[test]
    fn both_postures_reach_at_least_eight_distinct_moves() {
        use ambition_entity_catalog::AttackDir;
        let set = shipped();
        let reachable = |grounded: bool| -> std::collections::BTreeSet<String> {
            let mut ids = std::collections::BTreeSet::new();
            for base in ["attack", "smash", "special"] {
                for dir in [
                    AttackDir::Neutral,
                    AttackDir::Forward,
                    AttackDir::Back,
                    AttackDir::Up,
                    AttackDir::Down,
                ] {
                    if let Some(m) = set.move_for_directional_verb(base, dir, grounded) {
                        ids.insert(m.id.clone());
                    }
                }
            }
            ids
        };
        let on_ground = reachable(true);
        let airborne = reachable(false);
        assert!(
            on_ground.len() >= 8,
            "a grounded George reaches only {:?}",
            on_ground
        );
        assert!(
            airborne.len() >= 8,
            "an airborne George reaches only {:?}",
            airborne
        );
        // The recovery is reachable from both postures, so it can be practised
        // on stage.
        assert!(on_ground.contains("excluded_middle"));
        assert!(airborne.contains("excluded_middle"));
        // The forward press does not fall through to the jab.
        assert_eq!(
            set.move_for_directional_verb("attack", AttackDir::Forward, true)
                .map(|m| m.id.as_str()),
            Some("tilt_forward")
        );
    }

    /// The feedback is differentiated and resolvable. Two claims in one test
    /// because they fail together: identical sounds give no feedback, and an
    /// effect no shipped spritesheet carries never plays.
    #[test]
    fn important_moves_sound_and_look_like_themselves() {
        use ambition_entity_catalog::MoveEventKind;
        let set = shipped();
        let mut effects = std::collections::BTreeSet::new();
        let mut cues = std::collections::BTreeSet::new();
        // Accumulate problems across every move, then assert once, so one run
        // lists every move that references a renamed effect.
        let mut problems: Vec<String> = Vec::new();
        for m in &set.moves {
            problems.extend(m.presentation_problems(
                |name| ambition_platformer2d::sprite_sheet::fx::is_authored_effect(&ambition_platformer2d::sprite_sheet::test_support::shared_sprites(), name),
            ));
            for ev in &m.events {
                match &ev.kind {
                    MoveEventKind::Vfx { effect, .. } => {
                        effects.insert(effect.clone());
                    }
                    MoveEventKind::Sfx { cue } => {
                        cues.insert(cue.clone());
                    }
                    _ => {}
                }
            }
        }
        // Before the palette checks below, which also fail on a renamed
        // effect with a less useful message.
        //
        // The message names the other cause. `fx::is_authored_effect` reads a
        // table that `ambition_sprite_sheet`'s `build.rs` bakes at compile time
        // from the generated, gitignored `assets/sprites`. If they were never
        // rendered, the table is empty and every move is listed. The count is
        // the diagnosis.
        assert!(
            problems.is_empty(),
            "{} move(s) name an unknown cosmetic effect.\n{problems:?}\n\
             ⇒ IF NEARLY EVERY MOVE IS LISTED, the baked FX sheet table is EMPTY \
             and this is not a content bug: the sheets are generated and \
             gitignored. Rebuild them, then re-run:\n\
             \x20   ./scripts/regen/sprites.sh          # or one target: --target george_booul_vfx\n\
             \x20   scripts/setup/generated_content.sh  # everything, fonts included\n\
             \x20   find game/ambition_content_library/generated/runtime/sprites \\\n\
             \x20        -name '*_spritesheet.ron' | wc -l   # 0 means the bake is empty\n\
             ⇒ IF ONLY ONE OR TWO ARE LISTED, a sheet row really was renamed or \
             removed and this moveset still names the old row.",
            problems.len()
        );
        assert!(
            effects.len() >= 4,
            "a jab, a smash, a launcher, a special and a recovery cannot all \
             look the same: {effects:?}"
        );
        assert!(cues.len() >= 3, "{cues:?}");
        // The recovery activating has its own burst.
        let up_b = find(&set, "excluded_middle");
        assert!(up_b.events.iter().any(|e| matches!(
            &e.kind,
            MoveEventKind::Vfx { effect, .. } if effect == "classic_burst"
        )));
        // A heavy landing sounds different from a poke landing.
        let heavy_hit = |id: &str| -> Option<String> {
            find(&set, id)
                .windows
                .iter()
                .flat_map(|w| w.volumes.iter())
                .find_map(|v| v.hit_sfx.clone())
        };
        assert_ne!(heavy_hit("smash_forward"), heavy_hit("jab"));
        assert!(heavy_hit("smash_forward").is_some());
        assert!(heavy_hit("jab").is_none(), "a jab does not clang");
    }

    /// What George leaves unanswered is the genre's shape, not a gap.
    ///
    /// The sibling guard in `moveset.rs` pins the stand-in's silent presses.
    /// Both enumerate every `(base, direction, stance)` press, because
    /// `move_for_directional_verb` falls back to the base verb.
    ///
    /// George is silent on seven presses, all `smash`: no neutral smash, no back
    /// smash, and no aerial smashes. That matches the genre, which uses the
    /// `attack` family in the air. The stand-in's silent presses are specials,
    /// which the genre has. See `awaiting-maintainer-decision.md`.
    ///
    /// The two halves are different claims:
    ///
    /// - The `smash` set is structural: `SmashRepertoire` has only
    ///   `forward_smash` / `up_smash` / `down_smash`, and aerials answer `attack`
    ///   presses. This arm is a schema guard.
    /// - The special arm is authored. George authors four specials (neutral,
    ///   side, up, down); the back press falls through to the neutral one.
    #[test]
    fn the_presses_george_leaves_unanswered_are_the_ones_the_genre_lacks() {
        use ambition_entity_catalog::AttackDir;
        let set = shipped();
        let dirs = [
            ("neutral", AttackDir::Neutral),
            ("forward", AttackDir::Forward),
            ("up", AttackDir::Up),
            ("down", AttackDir::Down),
            ("back", AttackDir::Back),
        ];

        let mut silent: Vec<String> = Vec::new();
        for base in ["attack", "smash", "special"] {
            for (dir_name, dir) in dirs {
                for (stance, grounded) in [("ground", true), ("air", false)] {
                    if set.move_for_directional_verb(base, dir, grounded).is_none() {
                        silent.push(format!("{base}_{dir_name}_{stance}"));
                    }
                }
            }
        }

        // The load-bearing half: George answers all ten attack and all ten
        // special presses. If a special falls silent, the maintainer decision
        // changes shape.
        let non_smash: Vec<&String> = silent.iter().filter(|p| !p.starts_with("smash_")).collect();
        assert!(
            non_smash.is_empty(),
            "George stopped answering a non-`smash` press: {non_smash:?}. The roster question in `awaiting-maintainer-decision.md` rests on George answering all ten specials while the stand-ins answer two."
        );

        // The seven are exactly the genre's missing presses, asserted as a
        // set so a swap cannot pass by keeping the count.
        let mut got = silent.clone();
        got.sort();
        let mut want = vec![
            "smash_neutral_ground",
            "smash_neutral_air",
            "smash_back_ground",
            "smash_back_air",
            "smash_forward_air",
            "smash_up_air",
            "smash_down_air",
        ];
        want.sort();
        assert_eq!(
            got,
            want,
            "George's silent presses moved. Gaining one is likely good news (an authored move) and losing one is a regression; either way the claim in `smash-parity-inventory.md` wants re-deriving, not editing to match."
        );
    }

}

mod limit_payoff_tests {
    use super::shipped;

    fn spec(id: &str) -> ambition_entity_catalog::MoveSpec {
        shipped()
            .move_by_id(id)
            .unwrap_or_else(|| panic!("the contract carries `{id}`"))
            .clone()
    }

    /// An `id` with no move behind it is a dead button. `when_refused` resolves
    /// with `move_by_id` against the carried moves; a fallback never pushed into
    /// `moves` resolves to `None`, so neutral-B on an empty meter does nothing.
    /// The id is a `String`, so the compiler cannot check it.
    #[test]
    fn the_metered_special_falls_back_to_a_move_the_contract_actually_carries() {
        let payoff = spec("bivalence");
        let fallback_id = payoff
            .gates
            .when_refused
            .clone()
            .expect("the metered special names a fallback");
        assert!(
            shipped().move_by_id(&fallback_id).is_some(),
            "`bivalence` falls back to `{fallback_id}`, which the contract does \
             not carry — on an empty meter the press resolves to nothing and the \
             button is dead"
        );
    }

    /// The price is the cap: `afford_meter` refuses anything less. A lower
    /// price would be a different mechanic (a chargeable resource).
    #[test]
    fn the_price_is_the_whole_meter() {
        assert_eq!(
            spec("bivalence").gates.costs,
            vec![ambition_resource_spec::ResourceCost::new(
                ambition_entity_catalog::smash_limit::LIMIT,
                crate::limit::smash_limit(&crate::smash_pack::PACK.prepared()).cap,
            )],
            "the payoff must cost exactly the match's Limit cap, in Limit"
        );
    }

}
