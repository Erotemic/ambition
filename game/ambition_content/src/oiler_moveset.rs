//! Tests of the moves the game ships for `npc_oiler`, Oiler at running speed.
//!
//! The table is content: `assets/data/movesets/oiler.ron`, where the design is
//! stated. These tests read it through [`crate::authored_movesets::shipped`],
//! the table the pack loads, and hold the design's intent, not its numbers: a
//! caster who out-ranges the roster, whose heavy hits land away from his body,
//! who is at power parity with the roster, and whose down-B becomes his
//! max-power form. The roster is this crate's other fighters, measured each run.

/// When the geyser's column arrives, after a windup you can see and hear (the
/// ground swells first: `oil_geyser_emerge`).
#[cfg(test)]

/// When the geyser lets go. `the_geyser_is_a_save_and_not_a_flight` checks the
/// arithmetic.
#[cfg(test)]

/// The rise the geyser commands, engine units per second against gravity.
/// Applied with `ImpulseMode::Set`, so a falling Oiler gets the same climb as a
/// standing one.
#[cfg(test)]

#[cfg(test)]
mod tests {
    use ambition_entity_catalog::{MoveEventKind, MovesetContract};

    fn oiler() -> MovesetContract {
        crate::authored_movesets::shipped("npc_oiler")
    }

    /// Oiler's art is his own, and it all exists: every effect a move draws (an
    /// event, the cog's trail, a plate's cue) is a row of his own sheet. An
    /// effect no shipped sheet carries never plays. `is_authored_effect` reads
    /// the baked manifests, so this asks what the renderer asks.
    #[test]
    fn the_kit_looks_like_oiler_and_the_art_all_ships() {
        let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let set = oiler();
        let mut problems: Vec<String> = Vec::new();
        let mut effects = std::collections::BTreeSet::new();
        for m in &set.moves {
            problems.extend(
                m.presentation_problems(|name| {
                    ambition_platformer2d::sprite_sheet::fx::is_authored_effect(&sprite_content, name)
                }),
            );
            for ev in &m.events {
                match &ev.kind {
                    MoveEventKind::Vfx { effect, .. } => {
                        effects.insert(effect.clone());
                    }
                    // The cog's trail and a plate's cue are drawn rows too.
                    MoveEventKind::Effect(effect) => {
                        for (path, leaf) in effect.params.leaves() {
                            if let (true, ambition_entity_catalog::ParamLeaf::Text(row)) =
                                (path == "trail_vfx" || path == "vfx", leaf)
                            {
                                effects.insert(row);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(problems.is_empty(), "{problems:?}");
        assert!(effects.len() >= 12, "a caster's kit drawn with too few rows: {effects:?}");
        for effect in &effects {
            let authored = ambition_platformer2d::sprite_sheet::fx::authored_effect(&sprite_content, effect)
                .unwrap_or_else(|| panic!("`{effect}` ships"));
            // The geyser and the oil on the ground have sheets of their own.
            assert!(
                authored.sheet.contains("sprites/full/oiler_"),
                "`{effect}` is drawn from `{}`; Oiler has his own sheet",
                authored.sheet
            );
        }
    }

    /// Every move names a clip the sheet draws. Without the fight rows, every
    /// swing would fall down the chain to `idle`. The oracle is the baked sheet
    /// record, so this fails if the sheet is republished without them.
    #[test]
    fn every_move_names_a_row_the_published_sheet_carries() {
        let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let record =
            ambition_platformer2d::sprite_sheet::character::sheets::record_for_sheet_key(&sprite_content, "oiler")
                .expect("Oiler's sheet is baked into the binary");
        let rows: std::collections::BTreeSet<&str> = record.rows.iter().map(|row| row.animation.as_str()).collect();
        assert!(rows.contains("idle") && rows.contains("walk"), "this is not Oiler's sheet: {rows:?}");
        for m in &oiler().moves {
            let chain: Vec<&str> = std::iter::once(m.clip.clip.as_str())
                .chain(m.clip.fallbacks.iter().map(String::as_str))
                .collect();
            let drawn = chain.iter().find(|row| rows.contains(*row));
            assert!(
                drawn.is_some_and(|row| *row != "idle"),
                "`{}` draws {chain:?}, and the published sheet answers none of it before `idle`. Rows: {rows:?}",
                m.id,
            );
        }
    }
}
