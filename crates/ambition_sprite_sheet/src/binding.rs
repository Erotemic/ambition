//! Typed animation-row binding for one sprite sheet.
//!
//! Resolve names through the sheet's [`Resolver`], then index with the resulting
//! [`Bound`].

use ambition_platformer2d_shared_tangle::binding::{Bound, Namespace, Ref, Resolver};

use crate::{SheetRecord, SheetRow};

/// The animation rows of one sprite sheet.
///
/// Scoped to one sheet: two sheets have different rows, so "row `death`
/// exists" is a question about one sheet. Build the resolver from the sheet
/// you will draw.
pub struct AnimRow;

impl Namespace for AnimRow {
    const NAME: &'static str = "anim row";
}

/// An authored animation-row reference, before it has met a sheet.
pub type AnimRowRef = Ref<AnimRow>;

/// A row reference that has met its sheet and survived.
pub type BoundAnimRow = Bound<AnimRow>;

impl SheetRecord {
    /// The rows this sheet has. Only this resolves a row name against the
    /// sheet.
    ///
    /// `Bound::slot()` is the row's index in [`SheetRecord::rows`], so a
    /// resolved reference indexes the authored data directly (see
    /// [`Self::row`]).
    pub fn anim_rows(&self) -> Resolver<AnimRow> {
        Resolver::new(self.rows.iter().map(|row| row.animation.as_str()))
    }

    /// Return the first row in `chain` that this sheet contains.
    ///
    /// Chain order is authored fallback priority. Each name binds its own row,
    /// or else a row this sheet spells differently for the same pose
    /// ([`CharacterAnim::from_name`]: a townsperson's `hurt` is the `hit` a
    /// struck body asks for, a boss's `rest` its `idle`). Without that, a
    /// chain stepped past the pose to the next name: a struck townsperson was
    /// drawn `idle`. Missing every row returns `None`; it never substitutes
    /// row 0.
    ///
    /// [`CharacterAnim::from_name`]: crate::character::CharacterAnim::from_name
    ///
    /// This builds the sheet's resolver and scans its rows for each call: for
    /// a one-off reader. A drawing asked every frame binds through
    /// [`Self::first_bound_row_in`] with what its spec prepared once.
    pub fn first_bound_row<'a>(
        &self,
        chain: impl IntoIterator<Item = &'a str>,
    ) -> Option<BoundAnimRow> {
        use crate::character::CharacterAnim;
        let pose_row = |pose| self.rows.iter().position(|row| CharacterAnim::from_name(&row.animation) == Some(pose));
        self.first_bound_row_in(&self.anim_rows(), pose_row, chain)
    }

    /// [`Self::first_bound_row`] against this sheet's resolver and pose index,
    /// prepared once (`pose_row`: the index of the first row that draws a pose).
    pub fn first_bound_row_in<'a>(
        &self,
        rows: &Resolver<AnimRow>,
        pose_row: impl Fn(crate::character::CharacterAnim) -> Option<usize>,
        chain: impl IntoIterator<Item = &'a str>,
    ) -> Option<BoundAnimRow> {
        chain.into_iter().find_map(|name| {
            rows.bind(name).or_else(|| {
                // The first row of this sheet that draws the pose `name`
                // names, under another spelling.
                let row = pose_row(crate::character::CharacterAnim::from_name(name)?)?;
                rows.bind(&self.rows.get(row)?.animation)
            })
        })
    }

    /// Return the row named by `bound`.
    ///
    /// `Bound<AnimRow>` identifies the namespace, not the resolver instance, so
    /// the slot/id pair is checked against this sheet to reject cross-sheet binds.
    pub fn row(&self, bound: &BoundAnimRow) -> &SheetRow {
        let found = self.rows.get(bound.slot());
        assert_eq!(
            found.map(|row| row.animation.as_str()),
            Some(bound.id()),
            "sheet `{}` was indexed with a Bound<AnimRow> resolved against a different sheet \
             (slot {} holds {:?}, the binding names `{}`)",
            self.target,
            bound.slot(),
            found.map(|row| row.animation.as_str()),
            bound.id(),
        );
        &self.rows[bound.slot()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::binding::BindingLedger;

    fn sheet_with_rows(names: &[&str]) -> SheetRecord {
        let rows = names
            .iter()
            .enumerate()
            .map(|(index, name)| SheetRow {
                animation: (*name).to_owned(),
                row_index: index as u32,
                frame_count: 4,
                duration_ms: 400,
                duration_secs: 0.4,
                looping: None,
                page: 0,
                mirror_of: None,
                rects: Vec::new(),
            })
            .collect();
        SheetRecord {
            key: "mary_o".to_owned(),
            target: "mary_o".to_owned(),
            image: "mary_o_spritesheet.png".to_owned(),
            images: Vec::new(),
            label_width: 0,
            frame_width: 32,
            frame_height: 32,
            y_offset: 0,
            body_metrics: None,
            tuning: None,
            authored_faces_left: false,
            column_tile: None,
            drawn_from_parts: false,
            sits_on_ground: false,
            fx: None,
            rows,
        }
    }

    /// The sheet names the row `death` and the policy asks for `dead`. The
    /// result is a report that names the sheet's real rows: not row 0, not
    /// `None`, and not a substituted idle.
    #[test]
    fn a_misnamed_anim_row_is_reported_not_degraded() {
        let sheet = sheet_with_rows(&["idle", "walk", "run", "jump", "death"]);
        let rows = sheet.anim_rows();
        let mut ledger = BindingLedger::new();

        let bound = ledger.resolve(&rows, &AnimRowRef::new("dead"), "mary_o/death_policy");
        assert!(
            bound.is_none(),
            "a row the sheet does not have must not bind"
        );

        let report = ledger.finish();
        let unresolved = &report.unresolved()[0];
        assert_eq!(unresolved.namespace, "anim row");
        assert_eq!(unresolved.declared_by, "mary_o/death_policy");
        assert_eq!(unresolved.did_you_mean.as_deref(), Some("death"));
        assert!(
            unresolved.available.contains(&"death".to_owned()),
            "the report shows the row that DOES exist: {unresolved}"
        );
    }

    /// A `Bound` from another sheet is caught, not used to return the row at
    /// the same index. The namespace marker cannot tell two sheets apart, so
    /// this check keeps `row` correct in release builds.
    #[test]
    #[should_panic(expected = "resolved against a different sheet")]
    fn a_binding_from_another_sheet_is_refused() {
        let a = sheet_with_rows(&["idle", "walk", "death"]);
        let b = sheet_with_rows(&["idle", "hurt", "run"]);
        let bound = a
            .anim_rows()
            .resolve(&AnimRowRef::new("death"), "sheet a")
            .expect("sheet a has it");
        // The same slot exists in b with an unrelated row.
        let _ = b.row(&bound);
    }

    /// A resolved row indexes the authored rows directly, in sheet order, so
    /// consumers need no name lookup.
    #[test]
    fn a_resolved_row_indexes_the_sheet_in_authored_order() {
        let sheet = sheet_with_rows(&["idle", "walk", "death"]);
        let rows = sheet.anim_rows();

        let bound = rows
            .resolve(&AnimRowRef::new("death"), "mary_o")
            .expect("the sheet has it");
        assert_eq!(bound.slot(), 2);
        assert_eq!(sheet.row(&bound).animation, "death");
        assert_eq!(sheet.row(&bound).row_index, 2);
    }
    /// A clip resolves to its exact row when the sheet has it.
    #[test]
    fn an_authored_clip_prefers_its_exact_row() {
        let sheet = sheet_with_rows(&["idle", "attack_side", "slash", "smash_forward"]);
        let bound = sheet
            .first_bound_row(["smash_forward", "attack_side", "slash"])
            .expect("the sheet has the exact row");
        assert_eq!(bound.id(), "smash_forward");
    }

    /// A lean sheet falls through the authored chain, in order.
    ///
    /// The chain is tried left to right (`attack_side` wins over `slash` when
    /// both exist). A sheet with none of them gives `None`, not index 0, which
    /// would draw idle for a missing attack row.
    #[test]
    fn a_lean_sheet_falls_through_the_authored_chain() {
        let lean = sheet_with_rows(&["idle", "walk", "attack_side", "slash"]);
        assert_eq!(
            lean.first_bound_row(["smash_forward", "attack_side", "slash"])
                .map(|b| b.id().to_string()),
            Some("attack_side".to_string()),
            "the chain is a PREFERENCE order, not a set"
        );

        let minimal = sheet_with_rows(&["idle", "walk", "slash", "hit"]);
        assert_eq!(
            minimal
                .first_bound_row(["smash_forward", "attack_side", "slash"])
                .map(|b| b.id().to_string()),
            Some("slash".to_string()),
            "the last resort in the chain still resolves"
        );

        assert!(
            sheet_with_rows(&["idle", "walk"])
                .first_bound_row(["smash_forward", "attack_side", "slash"])
                .is_none(),
            "a sheet with none of the chain must say so, not draw row 0"
        );
    }
}
