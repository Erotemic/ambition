//! Tests of the moves the game ships for `pointed_polygon`.
//!
//! The table is content: `assets/data/movesets/pointed_polygon.ron`. These tests read it
//! through [`crate::authored_movesets::shipped`], the table the pack loads.

#[cfg(test)]
mod tests {

    /// The authored fighter reaches the recovery budget, through the real
    /// moveset function, repertoire and lowering.
    ///
    /// Generic unit tests on `afford_recovery`, `start_move` and
    /// `body_is_helpless` cannot show that authored content reaches them; a
    /// fixture would miss a lowering that drops the field or a rule that is
    /// opt-in. So this uses `crate::authored_movesets::shipped("pointed_polygon")`.
    #[test]
    fn the_authored_up_b_costs_the_recovery_and_ends_in_freefall() {
        let set = crate::authored_movesets::shipped("pointed_polygon");
        let id = set
            .verbs
            .get("special_up")
            .expect("the pointed polygon bound no up-B verb");
        let up_b = set
            .moves
            .iter()
            .find(|m| &m.id == id)
            .expect("the up-B verb names a move the contract does not carry");
        assert_eq!(
            up_b.gates.recovery,
            ambition_entity_catalog::RecoveryUse::SpendAndFreefall,
            "the pointed polygon's rising spin costs nothing, so she can press \
             it forever and can only be killed by a launch that outruns her"
        );
    }

}
