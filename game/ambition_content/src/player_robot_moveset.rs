//! The player robot's actions, and the tests that pin its two move tables.
//!
//! The move tables are content. `assets/data/movesets/player_robot.ron`
//! carries v3's platform-fighter table and v2's theorem chain, and the lineage
//! takes them through the pack seam (`pack_facets::fold_character_facets`) like every other
//! fighter. The tests here read the table the pack ships, so they guard the
//! file the game plays.
//!
//! A move states what it is, never what a mode does with it. Startup, active
//! frames, recovery, hitbox geometry, damage, base launch, growth, landing lag
//! and auto-cancel belong to the swing. Percent, stocks, blast zones, DI and
//! knockback-growth strength belong to the ruleset, declared per stage
//! (`CombatRules`). So Ambition reads this table as Hollow-Knight
//! combat and Smash reads it as a platform fighter.

#[cfg(test)]
use crate::authored_movesets::shipped;

#[cfg(test)]
mod stabilizer_tests {
    use super::*;

}

#[cfg(test)]
mod tests {
    use super::*;

    // The verbs are checked when the cast is prepared: each one must be in
    // the runtime verb vocabulary and name a move of this table, and
    // `registered_character_art_resolves.rs` refuses a shipped character
    // with an unresolved one. Coverage in every posture is checked by
    // `smash_roster_movesets::report_the_smash_kit_every_selectable_fighter_has`.

    /// The protagonist states its own verbs, so a match stops guessing.
    ///
    /// A character that authors no verbs takes the migration bridge in
    /// `seat_abilities`: the mode's declared set, stamped on verbatim. The robot
    /// authors its own because it is the body both games share.
    ///
    /// `reset` must be absent: it is a debug affordance, and a character that
    /// authored it would give every game that seats the robot a way to teleport
    /// home.
    ///
    /// `fly` is present. The robot is a grounded-base hybrid that takes to the
    /// air for vertical space, and the duel arena's exhibition robot uses it.
    #[test]
    fn the_robot_authors_its_verbs_rather_than_taking_a_match_s_word_for_them() {
        let app = prepared_cast();
        let prepared = |id: &str| {
            app.world()
                .resource::<ambition_characters::prepared::PreparedCharacterRegistry>()
                .get(id)
                .cloned()
                .unwrap_or_else(|| panic!("`{id}` is not prepared"))
        };
        let v3 = prepared("player_robot_v3");
        let home = shipped("player_robot_v3");
        let fighter = v3.moveset_in(ambition_characters::smash_fighter::FIGHTER_DAMAGE).unwrap();
        for verb in ["special", "special_up", "special_down", "special_forward", "special_air_down"] {
            assert!(home.move_for_verb(verb).is_none(), "Scout has {verb} in Ambition");
            assert!(fighter.move_for_verb(verb).is_some(), "Scout lost {verb} in Smash");
        }
        let verbs = v3.abilities.expect("v3 states what its body can do");
        // The whole kit, not a sample: every verb there is, except reset (above),
        // grab, and Morph Ball, which the Ambition experience grants its home
        // body so the robot seated anywhere else does not curl.
        assert_eq!(
            verbs,
            ambition_platformer2d_core::AbilitySet {
                reset: false,
                grab: false,
                morph: false,
                // The burst is the robot's dash on the ground too, not the
                // dodge's roll (Jon, 2026-12-04).
                burst_dash: true,
                ..ambition_platformer2d_core::AbilitySet::sandbox_all()
            },
            "the robot's row grants a different kit from the one the lineage authored"
        );
        assert!(verbs.jump && verbs.dash && verbs.attack && verbs.shield && verbs.dodge);
        assert!(verbs.blink, "blinking is what the robot IS");
        assert!(verbs.fly, "the grounded-base hybrid lost its fly toggle");
        assert!(
            !verbs.reset,
            "a debug affordance became part of the character, so every game that \
             seats the robot now receives a way to teleport home"
        );

        // A retired incarnation shares the verbs, not the moves. v0, v2 and v3 are
        // one robot at three ages, so its body's abilities belong to the lineage:
        // the duel arena fields v2, which must blink and dash. The current frame
        // data is v3's alone; giving a retired incarnation today's timings would
        // invent content.
        let v2 = prepared("player_robot_v2");
        assert!(
            v2.abilities.is_some_and(|verbs| verbs.blink && verbs.dash),
            "the exhibition robot lost the verbs its archetype row granted it"
        );
        let v2_moves = shipped("player_robot_v2");
        assert!(
            v2_moves.move_for_verb("special").is_some(),
            "v2 lost the theorem chain, which is the only proof in the repo that \
             a moveset expresses a multi-hit combo as data"
        );
        assert!(
            v2_moves.move_for_verb("smash_forward").is_none(),
            "v2 was handed v3's platform-fighter table"
        );
    }

    /// The robot's projectile has its own look, stated by the character.
    ///
    /// The character-first constructor once wrote an empty string here, so the
    /// robot fired a plain rock instead of the Hadouken.
    #[test]
    fn the_robot_states_what_its_projectile_looks_like() {
        let app = prepared_cast();
        let registry = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        for id in crate::player_robot_lineage::lineage() {
            let prepared = registry.get(&id).expect("every incarnation is prepared");
            assert_eq!(
                prepared.ranged_vfx.as_deref(),
                Some("hadouken"),
                "`{id}` fires an unadorned projectile",
            );
            // Hold to charge, release to fire.
            assert_eq!(
                prepared.ranged_execution,
                ambition_characters::brain::RangedExecution::ChargedProjectile,
                "`{id}`'s Hadouken fires at once instead of charging",
            );
        }
    }

    /// The shipped cast, prepared.
    fn prepared_cast() -> bevy::prelude::App {
        let mut app = bevy::prelude::App::new();
        crate::character_catalog::register_cast(&mut app);
        ambition_characters::prepared::close_preparation_barrier_without_admission(app.world_mut());
        app
    }

}

#[cfg(test)]
mod clip_binding_tests {
}
