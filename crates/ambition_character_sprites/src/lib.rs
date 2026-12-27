//! Gameplay-derived facts from character sheets.
//!
//! This crate owns animation selection, pose-derived body geometry, and authored
//! attack-volume mapping. Sheet vocabulary itself remains in
//! `ambition_sprite_sheet`. [`SpritePosedBodyPlugin`] owns registration of the
//! geometry synchronization pass so the system is installed with its owner.

mod anim;
mod attack_hitbox;
mod posed_body;

pub use anim::{
    ActorAnimState, FighterClipFacts, GuardBreakBeat, MotionSpeeds, Recoil, body_state_clip, ledge_getup_clip, extent_along, recovery_clip,
    pick_actor_anim, pick_player_anim, reaction_beat_for_clip,
};
pub use attack_hitbox::{
    actor_attack_hitbox_local, actor_attack_hitbox_world, actor_attack_sample_local, authored_attack_volume_resolver,
    manifest_attack_hitbox_local, manifest_attack_hitbox_world, manifest_attack_sample_local, refused_file_roots, resolves_by_file_root,
};
pub use posed_body::{
    PosedBodyGeometry, authored_body_pixel_size, posed_body_geometry, posed_body_inset_hurtboxes,
    place_sprite_posed_bodies, posed_body_world_per_pixel, published_body_rig,
    sync_sprite_posed_bodies,
};

use bevy::prelude::{App, IntoScheduleConfigs, Plugin};

use ambition_platformer2d_shared_tangle::schedule::{Platformer2dSimulationPhase, PlayerInputSet, SimScheduleExt};

/// Installs [`sync_sprite_posed_bodies`] in [`PlayerInputSet::PosedGeometry`],
/// after the character projection that decides which `SpritePosedBody` a body
/// has. Bodies opt in
/// through `SpritePosedBody`; pose-pinning rules run after movement, so geometry
/// follows the pose on the next tick by design.
///
/// The phase is load-bearing, not tidiness. `update_body_mode` decides crouch or
/// stand by testing the body's own `BodyKinematics`/`BodyBaseSize` for clearance,
/// so a sheet-authored body must already be wearing its sheet's box when that
/// decision runs. Published later, the decision reads the spawn placeholder
/// instead, and a proposed box equal to the current one takes
/// `try_change_body_mode_clusters`'s spatial-subset fast path, which skips the
/// overlap test: a body stands up through a ceiling it does not fit under, and
/// the solver spends every tick ejecting it.
pub struct SpritePosedBodyPlugin;

impl Plugin for SpritePosedBodyPlugin {
    fn build(&self, app: &mut App) {
    app.init_resource::<ambition_sprite_sheet::SpriteContent>();

        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            sync_sprite_posed_bodies.in_set(PlayerInputSet::PosedGeometry),
        );
        // The quad's place on the box is the stance the body ends the tick in,
        // so it is published after the stance transition and the movement that
        // follows it (`place_sprite_posed_bodies`).
        app.add_systems(
            sim,
            place_sprite_posed_bodies.in_set(Platformer2dSimulationPhase::PresentationSync),
        );
        // Pay the file-root index at Startup instead of on the first punch. See
        // `attack_hitbox::warm_file_root_registry` for the 189ms frame this cost.
        app.add_systems(bevy::app::Startup, |sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>| {
            crate::attack_hitbox::warm_file_root_registry(&sprite_content);
        });
    }
}
