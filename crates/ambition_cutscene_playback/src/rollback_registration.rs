//! The rollback rows of cutscene playback.

const OWNER: &str = env!("CARGO_PKG_NAME");

/// Playback state (it gates participant input), the script port's unanswered
/// asks, and the two values playback derives.
pub(crate) fn register_rollback_state(registrar: &mut impl ambition_platformer2d_core::snapshot::RollbackRegistrar) {
    ambition_cutscene::register_rollback_state(registrar);
    crate::script_port::register_rollback_state(registrar);
    registrar.rollback_component_clone::<crate::SceneReserved>(OWNER, "item.scene_reserved");
    // Whether a scene holds a live room, on its root: the story tick reads it
    // before this phase runs, so it rewinds with the room.
    registrar.rollback_component_clone_probed::<ambition_platformer2d_shared_tangle::lifecycle::SceneHold>(
        OWNER,
        "room.scene_hold",
        ambition_platformer2d_shared_tangle::lifecycle::scene_hold_probe,
    );
    // A cutscene's `WaitFor` answer is asked fresh each tick before the
    // playback reads it, and the refusals are the library's load-time check.
    registrar.declare_rollback_derived_resource::<crate::CutsceneWaitAnswer>(
        OWNER,
        "derived.cutscene_wait_answer",
        "the waiting beat's condition, asked again each tick before the playback ticks",
    );
    registrar.declare_rollback_derived_resource::<crate::CutsceneLineRefusals>(
        OWNER,
        "derived.cutscene_line_refusals",
        "the cutscene library's lines checked against the catalogs when the library changes; read by no tick",
    );
}
