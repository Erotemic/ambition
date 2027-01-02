//! Tests of the moves the game ships for `director`.
//!
//! The table is content: `assets/data/movesets/director.ron`. These tests read it
//! through [`crate::authored_movesets::shipped`], the table the pack loads.

#[cfg(test)]
mod tests {

    /// It is still a recovery. `UpSpecial::Standard` sets `gates.recovery` on
    /// the move it lowers; a replacement inserted after that must carry the cost,
    /// or he gets an unlimited teleport.
    #[test]
    fn the_replacement_still_spends_the_airtimes_recovery() {
        let set = crate::authored_movesets::shipped("director");
        let up = set
            .moves
            .iter()
            .find(|m| m.id == "director_revision")
            .expect("his up-B is in the table");
        assert_ne!(
            up.gates.recovery,
            ambition_entity_catalog::RecoveryUse::None,
            "an up-B that costs nothing is flight"
        );
    }
}
