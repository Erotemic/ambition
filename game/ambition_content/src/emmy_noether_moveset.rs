//! Tests of the moves the game ships for `npc_emmy_noether`.
//!
//! The table is content: `assets/data/movesets/emmy_noether.ron`. These tests read it
//! through [`crate::authored_movesets::shipped`], the table the pack loads.

use ambition_entity_catalog::{
    MoveSpec, MovesetContract,
    WindowTag,
};

/// The launcher's growth. The blueprint calls `symmetry_break` *"the moment
/// the invariant stops holding"*, and it is the one move that grows like it.

/// How far a move may sit off the invariant. Damage is an integer and time is
/// authored in hundredths, so exact products are not always possible; this is
/// the rounding, not a licence.

/// Not a feel number. Under the engine baseline the lift climbs
/// `LIFT_SPEED^2 / 2g` in `LIFT_SPEED / g`; a tail shorter than twice that
/// returns her higher on every press, which is flight.
/// `the_lift_is_a_save_and_not_a_flight` checks the arithmetic.

/// The rise her ethereal lift commands, in px/s.
///
/// A speed applied with [`ImpulseMode::Set`], so a falling Emmy climbs as far
/// as a standing one. An additive impulse is weakest exactly when it is all
/// that stands between her and the blast zone.

/// The conserved quantity: `damage x active_seconds`, in damage-seconds.
///
/// This is the character, not a fitted tuning constant. Retune Emmy by moving
/// a move along the curve (trade damage for window time, or the reverse),
/// never off it.

/// What every other move of hers grows at, at most.

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_entity_catalog::MoveEventKind;

    // The verbs are checked when the cast is prepared: each one must be in
    // the runtime verb vocabulary and name a move of this table, and
    // `registered_character_art_resolves.rs` refuses a shipped character
    // with an unresolved one. Coverage in every posture is checked by
    // `smash_roster_movesets::report_the_smash_kit_every_selectable_fighter_has`.

    // Burst sound is guarded by `a_paired_burst_is_heard_exactly_once`
    // (`src/moveset_sound.rs`). It drives these tables through the real
    // dispatcher and fan-out and counts what reaches the SFX channel, so it
    // catches both silence and double-play.

    /// The art is hers, and it all ships.
    ///
    /// The oracle is the art: `is_authored_effect` reads the rows out of the
    /// baked manifests, so this asks what the renderer will ask.
    #[test]
    fn the_kit_looks_like_emmy_and_the_art_all_ships() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let set = crate::authored_movesets::shipped("npc_emmy_noether");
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
        // Before the palette checks below: a renamed effect makes those fail too,
        // with a message about breadth, not the rename.
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            effects.len(),
            12,
            "all twelve of her rendered rows are bound, and nothing else is: \
             {effects:?}"
        );
        for effect in &effects {
            let authored = ambition_platformer2d::sprite_sheet::fx::authored_effect(&sprite_content, effect)
                .unwrap_or_else(|| panic!("`{effect}` ships"));
            assert!(
                authored.sheet.contains("noether"),
                "`{effect}` is drawn off `{}`, which is not Emmy's sheet",
                authored.sheet
            );
        }
    }

    /// Every clip she names is a row her rig actually publishes.
    ///
    /// The fallback chain makes a missing clip silent: the move still runs,
    /// drawn as `idle`. Right at runtime, wrong for authoring, so the table is
    /// checked against the sheet here.
    #[test]
    fn every_clip_names_a_row_her_sheet_carries() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let set = crate::authored_movesets::shipped("npc_emmy_noether");
        let record =
            ambition_platformer2d::sprite_sheet::character::sheets::record_for_sheet_key(&sprite_content, "noether")
                .expect("Emmy's sheet is baked into the registry");
        let rows: std::collections::BTreeSet<&str> =
            record.rows.iter().map(|r| r.animation.as_str()).collect();
        for m in &set.moves {
            assert!(
                rows.contains(m.clip.clip.as_str()),
                "`{}` draws `{}`, which her sheet does not publish — it would \
                 fall down the chain to `idle`",
                m.id,
                m.clip.clip
            );
        }
    }

}
