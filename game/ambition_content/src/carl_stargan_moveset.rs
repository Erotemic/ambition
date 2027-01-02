//! Tests of the moves the game ships for `npc_carl_stargan`.
//!
//! The table is content: `assets/data/movesets/carl_stargan.ron`. These tests read it
//! through [`crate::authored_movesets::shipped`], the table the pack loads.

use ambition_entity_catalog::{MoveSpec, MovesetContract, WindowTag};

/// The far end of his reach, in world units from his centre — the leading
/// edge of `billions_and_billions`.

/// The near end — the jab, which barely leaves his sleeve.

/// The rise `starstuff` commands. Authored as a speed and applied with
/// [`ImpulseMode::Set`], like every recovery here.

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_entity_catalog::MoveEventKind;

    // The verbs are checked when the cast is prepared: each one must be in
    // the runtime verb vocabulary and name a move of this table, and
    // `registered_character_art_resolves.rs` refuses a shipped character
    // with an unresolved one. Coverage in every posture is checked by
    // `smash_roster_movesets::report_the_smash_kit_every_selectable_fighter_has`.

    /// His art is his own, and it all ships.
    #[test]
    fn the_kit_looks_like_carl_and_the_art_all_ships() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let set = crate::authored_movesets::shipped("npc_carl_stargan");
        let mut effects = std::collections::BTreeSet::new();
        // Collect problems across every move, then assert once, so one run reports
        // every move that references a renamed effect.
        let mut problems: Vec<String> = Vec::new();
        for m in &set.moves {
            problems.extend(m.presentation_problems(
                |name| ambition_platformer2d::sprite_sheet::fx::is_authored_effect(&ambition_platformer2d::sprite_sheet::test_support::shared_sprites(), name),
            ));
            for ev in &m.events {
                if let MoveEventKind::Vfx { effect, .. } = &ev.kind {
                    effects.insert(effect.clone());
                }
            }
        }
        // Before the palette checks below: a renamed effect fails those too, with a
        // less helpful message.
        assert!(problems.is_empty(), "{problems:?}");
        assert!(effects.len() >= 10, "a thin palette: {effects:?}");
        for effect in &effects {
            let authored = ambition_platformer2d::sprite_sheet::fx::authored_effect(&sprite_content, effect)
                .unwrap_or_else(|| panic!("`{effect}` ships"));
            assert!(
                // His planets have sheets of their own.
                authored.sheet.contains("carl_"),
                "`{effect}` is drawn off `{}`, which is not his sheet",
                authored.sheet
            );
        }
    }

    /// Every clip he names is a row his sheet carries.
    #[test]
    fn every_clip_names_a_row_his_sheet_carries() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let set = crate::authored_movesets::shipped("npc_carl_stargan");
        let record = ambition_platformer2d::sprite_sheet::character::sheets::record_for_sheet_key(&sprite_content,
            "carl_stargan",
        )
        .expect("his sheet is baked into the registry");
        let rows: std::collections::BTreeSet<&str> =
            record.rows.iter().map(|r| r.animation.as_str()).collect();
        for m in &set.moves {
            assert!(
                rows.contains(m.clip.clip.as_str()),
                "`{}` draws `{}`, which his sheet does not publish",
                m.id,
                m.clip.clip
            );
        }
    }

}
