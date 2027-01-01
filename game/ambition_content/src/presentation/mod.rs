//! Content-owned presentation plugins — named Ambition looks layered onto the
//! reusable renderer's PUBLIC seams.
//!
//! The reusable `ambition_render` crate names no Ambition content: it exposes
//! [`ambition_render::rendering::ActorOverlaySet`] (a positioned, session-gated
//! set inside the presentation visual-sync chain) and the generic visual marker
//! components and dialogue-presenter lifecycle seams; this module supplies the
//! named passes that decorate specific Ambition actors and the game's concrete
//! opaque portrait dialogue box. Adding another surreal look or changing product
//! UI means editing THIS crate, never the reusable renderer.
//!
//! Visible builds only: the app adds [`AmbitionPresentationPlugin`] beside the
//! renderer's presentation plugins. Headless builds never mount it, exactly as
//! they never mount the renderer.

mod body_trail;
mod climb;
pub mod cell_fields;
mod control_hints;
pub mod deep_dream;
mod fia_aura;
mod void_quads;
mod void_tear;
pub mod fsm_sauce;
mod gate_sickness;
mod sentence;
pub mod gate_terminal;
pub mod hotel_express;
pub mod hotel_lift;
pub mod inugami_field;
mod optical_camouflage;
mod performance_props;
pub mod mockingbird_sky;
pub mod room_look;
mod lantern;
pub mod metal_detector;
mod portal_sword_glow;
mod portal_gun;
mod power_field;
mod warp_signs;
mod passing_moon;
mod sky;
mod shock;
pub mod dialog;
pub mod vanity_card_made_this_meme;

use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, SessionScopedEntity, SessionSpawnScope};
use bevy::prelude::{App, Plugin};

/// The scope an overlay of a visual is spawned under: the session and the live
/// room of the visual it decorates.
///
/// An overlay is a different entity from its visual, so it gets no stamp from
/// it. Without the room stamp the camera of each live room draws the overlay,
/// and room retirement does not remove it with its room.
pub(crate) fn overlay_scope_of(owner: Option<&SessionScopedEntity>, room: Option<&InRoomInstance>) -> SessionSpawnScope {
    SessionSpawnScope::new(owner.map(|owner| owner.0)).in_room(room.map(|room| room.0))
}

/// Installs every named Ambition presentation pass: the one concrete dialogue
/// presenter plus actor overlays. Add AFTER (or beside)
/// `ambition_render::rendering::PresentationVisualAnimationPlugin` — the actor
/// systems live in the renderer's public [`ActorOverlaySet`] seam, while the
/// dialogue presenter claims `DialogPresentationSet` independently.
///
/// [`ActorOverlaySet`]: ambition_render::rendering::ActorOverlaySet
pub struct AmbitionPresentationPlugin;

impl Plugin for AmbitionPresentationPlugin {
    fn build(&self, app: &mut App) {
        ambition_sprite_fx::install_mesh_fragment_shader(app);
        app.add_plugins(dialog::AmbitionDialogUiPlugin);
        // Ambition places its props by hand: a floor is a floor, and a room
        // that wants the dice asks for them (level field `scatter_decor`).
        app.insert_resource(ambition_render::rendering::terrain_skin::TerrainDecorDensity {
            rooms: ambition_render::rendering::terrain_skin::DecorRooms::Asking,
            ..Default::default()
        });
        app.add_plugins(vanity_card_made_this_meme::MadeThisMemeCardPlugin);
        body_trail::install(app);
        cell_fields::install(app);
        control_hints::install(app);
        deep_dream::install(app);
        fia_aura::install(app);
        gate_terminal::install(app);
        gate_sickness::install(app);
        app.add_systems(bevy::prelude::Update, sentence::show);
        hotel_express::install(app);
        hotel_lift::install(app);
        fsm_sauce::install(app);
        inugami_field::install(app);
        optical_camouflage::install(app);
        performance_props::install(app);
        mockingbird_sky::install(app);
        room_look::install(app);
        lantern::install(app);
        metal_detector::install(app);
        portal_sword_glow::install(app);
        portal_gun::install(app);
        power_field::install(app);
        shock::install(app);
        passing_moon::install(app);
        climb::install(app);
        sky::install(app);
        void_tear::install(app);
        warp_signs::install(app);
        // Idle barks fire on the pack's cadence (`boss_idle_bark`) while a
        // boss is in an attacking phase, so the scholar feels alive between
        // strikes. Ambition's bosses, so only in Ambition's rooms.
        {
            use ambition_platformer2d::runtime::ScopedSystemsAppExt as _;
            use bevy::prelude::IntoScheduleConfigs as _;
            app.add_scoped_systems(
                bevy::prelude::Update,
                crate::AMBITION_RULES,
                crate::bosses::tick_boss_idle_barks
                    .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
            );
        }
    }
}

/// Whether a live room is one that `is_it` names: what keeps a look of some
/// rooms awake (`bevy_system_sleep::sleep_until`).
fn in_a_room(
    is_it: impl Fn(&ambition_platformer2d_world::rooms::RoomSpec) -> bool + Send + Sync + 'static,
) -> impl FnMut(&bevy::prelude::World) -> bool + Send + Sync + 'static {
    bevy_system_sleep::any_where::<&ambition_platformer2d_world::rooms::LiveRoomDefinition>(move |room| is_it(room.spec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, SpawnSessionScopedExt};
    use bevy::prelude::*;

    /// An overlay is in the room of the visual it decorates, and in no room
    /// when that visual is in none.
    #[test]
    fn an_overlay_is_stamped_with_the_room_of_its_visual() {
        let mut world = World::new();
        let room = InRoomInstance(LiveRoomInstance::ACTIVATION);
        let (in_room, in_none) = {
            let mut commands = world.commands();
            (
                commands.spawn_session_scoped(overlay_scope_of(None, Some(&room)), Name::new("overlay")).id(),
                commands.spawn_session_scoped(overlay_scope_of(None, None), Name::new("overlay")).id(),
            )
        };
        world.flush();
        assert_eq!(world.get::<InRoomInstance>(in_room).map(|stamp| stamp.0), Some(room.0));
        assert!(world.get::<InRoomInstance>(in_none).is_none());
    }

    /// Each shader in `src/presentation/shaders` is served as the file is
    /// saved, at the path its material names, so a shader edit costs a
    /// restart and no build of this crate.
    #[test]
    fn each_shader_is_served_as_its_file_is_saved() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<bevy::shader::Shader>();
        body_trail::install(&mut app);
        deep_dream::install(&mut app);
        fia_aura::install(&mut app);
        fsm_sauce::install(&mut app);
        mockingbird_sky::install(&mut app);
        optical_camouflage::install(&mut app);
        room_look::install(&mut app);
        void_tear::install(&mut app);
        let source = app.world().resource::<AssetServer>().get_source("embedded").unwrap().reader();
        let shaders = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/presentation/shaders");
        let mut files: Vec<_> = std::fs::read_dir(&shaders).unwrap().map(|entry| entry.unwrap().path()).collect();
        files.sort();
        assert!(!files.is_empty(), "premise: the shaders are on disk at {}", shaders.display());
        for file in files {
            let name = file.file_name().unwrap().to_str().unwrap();
            let served = std::path::PathBuf::from("ambition_content/presentation/shaders").join(name);
            let bytes = bevy::tasks::block_on(async {
                let mut reader = source.read(&served).await.unwrap_or_else(|error| panic!("{name} is not served: {error}"));
                let mut bytes = Vec::new();
                reader.read_to_end(&mut bytes).await.unwrap();
                bytes
            });
            assert!(bytes == std::fs::read(&file).unwrap(), "{name} is served, but not as its file is saved");
        }
    }
}
