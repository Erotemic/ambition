//! GNU-ton: the scholar who stands on the shoulders of a giant.
//!
//! * His conductor — it performs his live move with the gnu's fists — is the
//!   procedural module `ambition_content_modules::gnu_ton::conductor`, a
//!   conducted boss on the extension host (`ambition.boss.conduct`).
//! * [`conductor`] — what the game keeps here: his id, his birth, and a view
//!   of the module's record for tests and inspectors.
//! * [`duel`] — he fights on the giant's back with the moves of the fighter
//!   `npc_gnu_ton`: it plays the move his conductor chose on his body.
//! * [`portals`] — the portals of the fight, opened where his conductor's
//!   record says each line is.
//! * Beaten in a room before his hall, he runs for his giant: an authored
//!   scene (`assets/data/cutscenes/gnu_ton.ron`), with no code here.
//! * Beaten, he yields at the end of his finale and the player can talk to
//!   him: his conductor asks the boss domain (`ambition.boss.yield`).
//! * The arena's way out is authored, not here: two `LockWall` gates in
//!   `gnu_ton_arena` (its floor gate, and `locks: Climbing` over its ladder)
//!   wait on `boss.encounter_won hall.gnu_ton`, the fight that starts at him
//!   (GNU2 wakes after him), as the arena reads it.

pub mod conductor;
pub mod duel;
#[cfg(feature = "portal_render")]
pub mod fist_lines;

pub use conductor::{birth, conductor_of, Arm, Blow, Exit, GnuTonView, Move, GNU_TON_ID};
/// The Yarn node his talk after the fight enters (his conductor asks for it).
pub use ambition_content_modules::gnu_ton::conductor::AT_REST_DIALOGUE;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod at_rest {
    /// Interact after his defeat enters a node that exists: an unknown node
    /// opens no talk.
    #[test]
    fn his_talk_after_the_fight_has_a_yarn_node() {
        let node = super::AT_REST_DIALOGUE;
        let known = crate::dialogue::yarn::known_dialogue_ids();
        assert!(known.iter().any(|id| id == node), "no `title: {node}` in the game's Yarn");
    }
}
