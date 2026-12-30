//! The rollback state of authored commands.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;

const OWNER: &str = env!("CARGO_PKG_NAME");

/// Register what a rewind must do with authored commands.
pub fn register_rollback_state<R: RollbackRegistrar>(registrar: &mut R) {
    // Authored-command delivery is an in-tick channel: a rewind clears the
    // abandoned branch and the narrative ledger republishes the request.
    registrar.clear_message_on_rollback::<crate::AskedLine>(OWNER, "message.asked_line");
    registrar.clear_message_on_rollback::<crate::RunAuthoredCommand>(
        OWNER,
        "message.run_authored_command",
    );
}
