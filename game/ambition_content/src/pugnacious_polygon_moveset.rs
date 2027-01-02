//! Tests of the moves the game ships for `pugnacious_polygon`.
//!
//! The table is content: `assets/data/movesets/pugnacious_polygon.ron`. These tests read it
//! through [`crate::authored_movesets::shipped`], the table the pack loads.

use ambition_entity_catalog::smash_capture::CaptureAttemptParams;

use ambition_entity_catalog::MovesetContract;

#[cfg(test)]
mod tests {
    /// Every capture attempt a move authors, by move id.
    fn capture_of(set: &MovesetContract, id: &str) -> CaptureAttemptParams {
        set.moves
            .iter()
            .find(|m| m.id == id)
            .unwrap_or_else(|| panic!("`{id}` is not in this table"))
            .windows
            .iter()
            .filter_map(|window| window.sustain_effect.as_ref())
            .find(|effect| effect.key == ambition_entity_catalog::smash_capture::CAPTURE_ATTEMPT)
            .and_then(|effect| effect.params.hydrate().ok())
            .unwrap_or_else(|| panic!("`{id}` carries no capture attempt"))
    }

    /// The brain can see how far the command grab reaches. A capture rides an
    /// Active window's `sustain_effect`, not its volume list, so `frame_data`
    /// folded over `volumes` alone gave every grab no region. Only the neutral
    /// grab (through `GRAB_VERB`) was patched; this one is bound to `attack_side`,
    /// so it was offered at every gap and priced at zero.
    ///
    /// The standing grab is the control: a derivation that fixes only the broken
    /// move is another special case.
    #[test]
    fn both_of_his_grabs_tell_the_brain_the_distance_they_close() {
        let set = crate::authored_movesets::shipped("pugnacious_polygon");
        for id in ["polygon_brawler_collar", "polygon_brawler_grab"] {
            let spec = set
                .moves
                .iter()
                .find(|m| m.id == id)
                .unwrap_or_else(|| panic!("`{id}` is on his table"));
            let frames = spec.frame_data();
            let authored = capture_of(&set, id).reach_x();
            assert_eq!(
                frames.reach, authored,
                "`{id}` reaches {authored}px and its frame data says {}",
                frames.reach,
            );
            let coverage = frames
                .coverage
                .unwrap_or_else(|| panic!("`{id}` has no region, so no gap can miss it"));
            assert_eq!(coverage.max.0, authored, "`{id}`'s region stops short of its reach");
            assert!(
                frames.ignores_guard,
                "`{id}` is a capture, and a raised shield is not the answer to one",
            );
        }
    }
    use super::*;

}
