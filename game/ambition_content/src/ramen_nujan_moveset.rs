//! Tests of the moves the game ships for `npc_ramen_nujan`: Ramen-nujan as a
//! fighter.
//!
//! The table is content: `assets/data/movesets/ramen_nujan.ron`. These tests
//! read it through [`crate::authored_movesets::shipped`], the table the pack
//! loads.

#[cfg(test)]
mod tests {
    use ambition_entity_catalog::{MoveSpec, WindowTag};

    const FIGHTER: &str = "npc_ramen_nujan";

    /// Every clip he names is a row his sheet carries: a move whose row is not
    /// there draws a fallback row, and nothing says so.
    #[test]
    fn every_clip_names_a_row_his_sheet_carries() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let table = crate::authored_movesets::shipped(FIGHTER);
        let record = ambition_platformer2d::sprite_sheet::character::sheets::record_for_sheet_key(&sprite_content, "ramen_nujan")
            .expect("his sheet is baked into the registry");
        let rows: std::collections::BTreeSet<&str> = record.rows.iter().map(|r| r.animation.as_str()).collect();
        for spec in &table.moves {
            assert!(rows.contains(spec.clip.clip.as_str()), "`{}` draws `{}`, which his sheet does not publish", spec.id, spec.clip.clip);
        }
    }

}
