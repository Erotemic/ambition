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

    /// It plants itself and takes the hit, but only while it is planting.
    ///
    /// The end of the armour is the test. Armour over the active frames would
    /// remove the whiff risk. A guard that only found a `WindowTag::Armor` window
    /// would pass against that move.
    #[test]
    fn the_stabilizer_slam_is_armoured_only_while_it_plants() {
        use ambition_entity_catalog::WindowTag;
        let slam = shipped("player_robot_v3")
            .move_by_id("stabilizer_slam")
            .expect("stabilizer_slam exists")
            .clone();
        let armor = slam
            .windows
            .iter()
            .find(|w| w.tag == WindowTag::Armor)
            .expect("a machine that plants itself has armour");
        let active = slam
            .windows
            .iter()
            .find(|w| w.tag == WindowTag::Active && !w.volumes.is_empty())
            .expect("the floor still answers");
        assert!(
            armor.end_s <= active.start_s,
            "armour must close as the floor answers: armour ends {}, hit opens {}",
            armor.end_s,
            active.start_s,
        );
        assert!(armor.start_s > 0.0, "anything faster must still beat it");
    }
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

    /// A move can be a combo, as data. The second hit must hurt more, or the pair
    /// is a stutter, not a chain.
    #[test]
    fn the_theorem_chain_is_two_hits_on_one_timeline() {
        use ambition_entity_catalog::WindowTag;
        let set = shipped("player_robot_v2");
        let mv = set
            .move_for_verb("special")
            .expect("the chain is bound to the special verb");
        assert_eq!(mv.id, "theorem_chain");
        let hits: Vec<i32> = mv
            .windows
            .iter()
            .filter(|w| matches!(w.tag, WindowTag::Active) && !w.volumes.is_empty())
            .map(|w| w.volumes[0].damage)
            .collect();
        assert_eq!(
            hits.len(),
            2,
            "a chain with one Active window is a swing: {hits:?}"
        );
        assert!(
            hits[1] > hits[0],
            "the follow-up does not hit harder than the poke, so the pair is a \
             stutter rather than a chain: {hits:?}"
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

    /// The repertoire is a smash table, and its d-air shows it.
    ///
    /// Same press, same geometry, two readings; only the mode chooses. If someone
    /// retunes the spike so it no longer points down, this test tells them that
    /// another game reads that direction.
    #[test]
    fn the_down_air_is_a_spike_which_is_what_a_pogo_mode_has_to_reinterpret() {
        let set = shipped("player_robot_v3");
        let d_air = set
            .move_for_verb("attack_air_down")
            .expect("the repertoire binds a down-air");
        let launch = d_air
            .windows
            .iter()
            .flat_map(|window| window.volumes.iter())
            .find_map(|volume| volume.launch_dir)
            .expect("the spike states its direction rather than deriving it");
        assert!(
            launch.1 > 0.0,
            "the d-air stopped pointing down, so it is no longer the spike the \
             pogo mode has to reinterpret: {launch:?}"
        );
    }

    /// The robot's blade sound is authored in its own table, not given to it
    /// because it charges its shots.
    ///
    /// The swing, the slash contact and the pogo rebound each name the robot's
    /// cue, and the runtime readers turn each into the engine id. A table that
    /// fell back to the builder's `player.slash` would sound like every other
    /// body, and nothing else puts the robot's family back.
    #[test]
    fn the_robot_authors_its_own_blade_sounds() {
        use ambition_entity_catalog::MoveEventKind;
        use ambition_sfx::{ids, SfxId};
        let set = shipped("player_robot_v3");
        let jab = set.move_for_verb("attack").expect("the repertoire binds a jab");
        let swing = jab
            .events
            .iter()
            .find_map(|event| match &event.kind {
                MoveEventKind::Sfx { cue } => Some(SfxId::new(cue)),
                _ => None,
            })
            .expect("the jab sounds its swing");
        // At home the jab is the up swing of the blade, with its own cue.
        assert_eq!(swing, ids::PLAYER_ROBOT_BLADE_RISE, "the jab's swing cue");
        let jab_contact = jab
            .windows
            .iter()
            .flat_map(|window| &window.volumes)
            .find_map(|volume| volume.hit_sfx.as_deref())
            .expect("the jab's blade names its contact cue");
        assert_eq!(
            SfxId::new(jab_contact),
            ids::PLAYER_ROBOT_SLASH_IMPACT,
            "the jab's contact cue selects the robot's material family"
        );

        let d_air = set
            .move_for_verb("attack_air_down")
            .expect("the repertoire binds a down-air");
        let rebound = d_air
            .windows
            .iter()
            .flat_map(|window| &window.volumes)
            .find_map(|volume| volume.on_hit.as_ref())
            .expect("the down-air carries its pogo effect");
        assert_eq!(
            ambition_combat::on_hit::pogo_sfx_from(rebound),
            Some(ids::PLAYER_ROBOT_SLASH_IMPACT_POGO),
            "the down-air's rebound cue"
        );
    }
}

#[cfg(test)]
mod clip_binding_tests {
    /// Every canonical robot move asks for its own row, not a shared `"attack"`.
    ///
    /// This asserts the request, not the drawing. Whether a row exists depends on
    /// the sheet (`SheetRecord::first_bound_row`); what a character asks for is a
    /// fact about the character.
    #[test]
    fn every_canonical_move_names_its_own_clip() {
        let moveset = super::shipped("player_robot_v3");
        for (id, clip) in [
            ("jab", "jab"),
            ("tilt_up", "attack_up"),
            ("tilt_down", "attack_down"),
            ("smash_forward", "smash_forward"),
            ("smash_up", "smash_up"),
            ("smash_down", "smash_down"),
            ("air_neutral", "air_neutral"),
            ("air_forward", "air_forward"),
            ("air_back", "air_back"),
            ("air_up", "air_up"),
            ("air_down", "air_down"),
        ] {
            let spec = moveset
                .moves
                .iter()
                .find(|m| m.id == id)
                .unwrap_or_else(|| panic!("the robot authors no move `{id}`"));
            assert_eq!(
                spec.clip.clip, clip,
                "`{id}` asks for `{}` — a sheet that draws eleven distinct moves \
                 will draw one",
                spec.clip.clip
            );
            // and the chain must still reach a sheet that has none of them.
            assert!(
                spec.clip.fallbacks.iter().any(|f| f == "idle"),
                "`{id}` can fall all the way through to nothing"
            );
        }
    }
}
