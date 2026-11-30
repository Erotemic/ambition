//! The versus stage's two duelists, as content.
//!
//! Who they are, how hard they hit and what they are hittable through is the
//! stage's content pack (`assets/pack.ron`): two catalog rows and two move
//! files, one grammar with two sets of numbers. This module registers that cast
//! and states the stage's ability ceiling, which is a ruleset fact, not a
//! character's.

/// The versus pack: `assets/pack.ron` and every source it declares. The
/// manifest is the one list, so a source line added there is played with no
/// Rust build.
pub static PACK: ambition_platformer2d::content::EmbeddedPack =
    ambition_platformer2d::content_pack! {
        root: "assets",
        // The rules of its rounds and its room are the stage's own.
        schemas: [
            super::versus_rules::versus_rounds_schema,
            super::versus_rules::versus_arena_schema,
            super::versus_rules::versus_seats_schema,
            super::versus_rules::versus_text_schema,
        ],
    };

/// Register the duelists: the catalog fragment and every row as a character,
/// with its move table. `default_character` is this experience's catalog
/// default.
pub fn register_versus_cast(app: &mut bevy::prelude::App, default_character: &str) {
    use ambition_platformer2d::content::live_reload::EmbeddedPackReloadPlugin;

    PACK.cast(VERSUS_PROVIDER, Some(default_character)).register(app);
    // A build that reads the pack off disk plays an edit to these from the
    // next match: the stage reads its room, its rounds and its match rules
    // where it uses them, and states its room rules again at the
    // publication. `register` above gives the cast its own restater.
    app.add_plugins(EmbeddedPackReloadPlugin {
        pack: &PACK,
        live: &[
            super::versus_rules::VERSUS_ARENA_SCHEMA,
            super::versus_rules::VERSUS_ROUNDS_SCHEMA,
            super::versus_rules::VERSUS_SEATS_SCHEMA,
            ambition_platformer2d::versus_match::match_rules::MATCH_RULES_SCHEMA,
            // Each line is read where it is shown.
            super::versus_rules::VERSUS_TEXT_SCHEMA,
        ],
        // The launcher row and the preparation's name were built once from
        // the text; they are stated again from the edited lines, so the
        // launcher shows them without a restart.
        restated: vec![ambition_platformer2d::content::live_reload::Restater::new(
            super::versus_rules::VERSUS_TEXT_SCHEMA,
            restate_versus_launcher_words,
        )],
    });
    app.add_plugins(EmbeddedPackReloadPlugin::room_rules(
        &PACK,
        ambition_platformer2d::world::scoped_rules::RulesScope::Mode(super::versus::VERSUS_EXPERIENCE),
    ));
}

/// The versus launcher row and preparation label, from the selected text.
fn restate_versus_launcher_words(world: &mut bevy::prelude::World, pack: &ambition_platformer2d::content::PreparedContentPack) {
    let line = |key| super::versus_rules::text::line(pack, key);
    ambition_platformer2d::game_shell::restate_launcher_words(
        world,
        &ambition_platformer2d::game_shell::ShellExperienceId::new(super::versus::VERSUS_EXPERIENCE),
        &line("launcher.label"),
        &line("launcher.description"),
        &line("launcher.preparing"),
    );
}

/// THE STAGE'S CEILING: the verbs a duelist may use here, as the pack's
/// `match_rules.ron` states it (`abilities.permitted`). The duel declares a
/// ceiling and no floor: a character keeps what it authored, minus what this
/// duel forbids, and an unauthored character gets nothing (permission is not
/// a grant). Each duelist's row grants itself exactly this kit, so the
/// ceiling narrows nothing a fighter authored.
pub fn versus_fighter_kit(versus_pack: &ambition_platformer2d::content::PreparedContentPack) -> ambition_platformer2d::engine_core::AbilitySet {
    super::versus::versus_match_rules(versus_pack)
        .abilities
        .expect("the versus pack's `match_rules.ron` states the duel's verb ceiling")
        .permitted
}

/// The provider these fighters are attributed to.
///
/// The versus experience, not the host and not either demo: a cue or a swing
/// these fighters make is the ARENA's, which is what keeps presentation source
/// attribution honest for a crossover stage.
pub const VERSUS_PROVIDER: &str = super::versus::VERSUS_EXPERIENCE;

#[cfg(test)]
mod tests {
    use super::*;

    /// Every schema of the versus pack takes part in its live reload: each
    /// is read where it is used or stated again at the publication. A schema
    /// added to the pack with neither is named here, before its edit is
    /// refused at run time.
    #[test]
    fn every_schema_of_the_versus_pack_reloads_between_matches() {
        let mut app = bevy::prelude::App::new();
        app.add_plugins(ambition_platformer2d::game_shell::MinimalShellPlugins);
        app.add_plugins(ambition_platformer2d::load::AmbitionLoadPlugin);
        crate::app::versus::compose_versus_experience(&mut app);
        let unwatched = app
            .world()
            .resource::<ambition_platformer2d::content::live_reload::EmbeddedPackWatches>()
            .unwatched(&PACK);
        assert!(unwatched.is_empty(), "these schemas cost a restart: {unwatched:?}");
    }
    use ambition_platformer2d::entity_catalog::{AttackDir, MovesetContract};

    #[test]
    fn a_duelist_answers_every_direction_and_the_smash_is_the_heavy_one() {
        let moveset = PACK.moveset("arena_duelist_long");
        for dir in [
            AttackDir::Neutral,
            AttackDir::Forward,
            AttackDir::Up,
            AttackDir::Down,
            AttackDir::Back,
        ] {
            assert!(
                moveset
                    .move_for_directional_verb("attack", dir, true)
                    .is_some(),
                "a grounded duelist pressed attack while holding {dir:?} and got \
                 nothing — a direction with no answer is a dead button"
            );
            assert!(
                moveset
                    .move_for_directional_verb("attack", dir, false)
                    .is_some(),
                "an AIRBORNE duelist got nothing for {dir:?}: the grounded-only \
                 moves must fall through to the plain jab, not refuse"
            );
        }

        // The airborne fighter falls through to the jab rather than getting the
        // grounded smash. This is the property the gates exist for, and asserting
        // only "something came back" above would pass while they did nothing.
        assert_eq!(
            moveset
                .move_for_directional_verb("attack", AttackDir::Forward, false)
                .map(|mv| mv.id.as_str()),
            Some("jab")
        );
        assert_eq!(
            moveset
                .move_for_directional_verb("attack", AttackDir::Forward, true)
                .map(|mv| mv.id.as_str()),
            Some("smash_forward")
        );
    }

    #[test]
    fn the_two_fighters_differ_in_numbers_and_not_in_grammar() {
        let (a, b) = (
            PACK.moveset("arena_duelist_long"),
            PACK.moveset("arena_duelist_close"),
        );
        assert_eq!(
            a.verbs, b.verbs,
            "the two fighters must answer the same buttons: a fighting game where \
             one character has a button the other does not is two games"
        );
        let heavy = |m: &MovesetContract| {
            m.move_by_id("smash_forward")
                .and_then(|mv| mv.windows.iter().find_map(|w| w.volumes.first()))
                .map(|v| v.damage)
                .expect("the smash lands a volume")
        };
        assert_ne!(
            heavy(&a),
            heavy(&b),
            "the two fighters are numerically identical, so the roster is one \
             character wearing two names"
        );
    }

    /// What each duelist's row grants is exactly the stage's ceiling, so the
    /// ceiling narrows nothing and an unauthored fighter would get nothing.
    ///
    /// `MatchAbilities::apply`'s old `authored.unwrap_or(self.permitted)` arm
    /// handed an unauthored character the whole CEILING, so PERMISSION became a
    /// GRANT. Retiring it was safe only because what the duelists author is
    /// what that arm handed them.
    #[test]
    fn what_the_duelists_author_is_exactly_the_stages_ceiling() {
        use ambition_platformer2d::engine_core::{AbilitySet, MatchAbilities};

        let rules = super::super::versus::versus_match_rules(&crate::app::versus_fighters::PACK.prepared())
            .abilities
            .expect("the versus pack states the duel's verb ceiling");
        let kit = versus_fighter_kit(&crate::app::versus_fighters::PACK.prepared());
        assert_eq!(rules, MatchAbilities::at_most(kit), "the duel states a ceiling and no floor");
        assert_eq!(
            rules.apply(None),
            AbilitySet::NONE,
            "an unauthored fighter took the ceiling again — the migration bridge \
             D151 retired is back, and permission is a grant once more"
        );
        // non-vacuity: a kit of nothing would satisfy the equalities for the
        // wrong reason. These two fighters throw punches.
        assert!(
            kit.attack && kit.move_horizontal && kit.jump,
            "the versus kit cannot fight, so the equalities compare empty sets"
        );
        let pack = PACK.prepared();
        let catalog = ambition_platformer2d::characters::actor::character_catalog::lowered_catalog(&pack)
        .expect("the versus pack states its cast");
        for (id, row) in &catalog.characters {
            let grants = row.abilities.as_deref().expect("a duelist states its verbs");
            assert_eq!(
                rules.apply(Some(AbilitySet::compose(grants))),
                kit,
                "`{id}` does not author exactly the stage's kit, so the ceiling \
                 narrows it or it lacks a verb the duel expects"
            );
        }
        assert_eq!(catalog.characters.len(), 2, "the versus pack states two duelists");
    }

    /// A duelist on a pedestal says its own lines in every situation: the bark
    /// resolver reads the row's fallback pool before any other floor.
    #[test]
    fn a_duelist_speaks_in_its_own_voice() {
        use ambition_platformer2d::characters::actor::character_catalog::{lowered_catalog, BarkSituation, CharacterCatalog};
        let catalog = CharacterCatalog::from_data(
            lowered_catalog(&PACK.prepared()).expect("the versus pack states its cast").clone(),
        );
        for situation in [BarkSituation::Hall, BarkSituation::OnHit, BarkSituation::Provoked] {
            assert_eq!(
                catalog.bark_line("arena_duelist_long", situation, 0),
                Some("Reach is patience with a longer arm."),
                "the long guard at {situation:?}"
            );
            assert_eq!(
                catalog.bark_line("arena_duelist_close", situation, 1),
                Some("Your reach is a commitment. I am counting on it."),
                "the close guard at {situation:?}"
            );
        }
    }
}
