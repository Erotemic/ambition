//! The rollback state of residents' daily lives.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;

const OWNER: &str = env!("CARGO_PKG_NAME");

/// Register what a rewind restores of a life. The stable names stay
/// `actor.*`: they are identities on the wire, not addresses.
pub fn register_rollback_state<R: RollbackRegistrar>(registrar: &mut R) {
    // What a body is doing with its authored life: its facts, its plan and
    // how far it is. A replay plans from the restored facts.
    registrar.rollback_component_clone_probed::<crate::life::Life>(
        OWNER,
        "actor.life",
        |life| life.probe(),
    );
    registrar.rollback_component_clone_probed::<crate::performance::PlayingItem>(
        OWNER,
        "actor.playing_item",
        |play| ambition_platformer2d_core::snapshot::checksum_bytes(format!("{play:?}").as_bytes()),
    );
    registrar.rollback_component_clone_probed::<crate::performance::SittingIn>(
        OWNER,
        "actor.sitting_in",
        |part| part.probe(),
    );
    registrar.rollback_component_clone_probed::<crate::performance::BorrowedInstrument>(
        OWNER,
        "actor.borrowed_instrument",
        |item| ambition_platformer2d_core::snapshot::checksum_bytes(format!("{item:?}").as_bytes()),
    );
    // Each character's life as its body last lived it: what a body built
    // again in a room that comes back catches up from.
    registrar.rollback_resource_clone_checksum::<crate::law::LawLedger>(
        OWNER,
        "actor.law_offences",
        "witnessed offences, fines and guard assignments",
        crate::law::LawLedger::probe,
    );
    registrar.rollback_resource_clone_checksum::<crate::life::LifeLedger>(
        OWNER,
        "actor.life_ledger",
        "each character's facts and planned hour, and the hours booked",
        crate::life::LifeLedger::probe,
    );
}
