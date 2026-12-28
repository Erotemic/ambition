//! Bevy's gizmos, asleep while nothing draws with them.
//!
//! Bevy's gizmo plugins run some thirty systems each frame, and several of them
//! in each fixed step, whether a line is drawn or not. Here gizmos are for the
//! developer overlays and a few trails.

use bevy::app::PluginGroupBuilder;
use bevy::gizmos::{GizmoAsset, GizmoPlugin};
use bevy::gizmos_render::GizmoRenderPlugin;
use bevy::prelude::*;
use bevy::render::RenderApp;

/// `plugins` with the gizmo plugins on demand. A drawing in a [`GizmoAsset`]
/// wakes them. An immediate `Gizmos` drawer must be named in [`gizmos_are_drawn`]:
/// what it draws while they sleep is not seen.
pub fn with_gizmos_on_demand(plugins: PluginGroupBuilder) -> PluginGroupBuilder {
    if !plugins.contains::<GizmoPlugin>() || !plugins.contains::<GizmoRenderPlugin>() {
        return plugins;
    }
    plugins
        .disable::<GizmoPlugin>()
        .disable::<GizmoRenderPlugin>()
        .add_after::<bevy::camera::CameraPlugin>(Drawing)
        .add_after::<GizmoRenderPlugin>(Rendering)
}

fn gizmos_are_drawn(world: &World) -> bool {
    #[cfg(feature = "portal_render")]
    if world.get_resource::<ambition_portal2d_presentation::PortalDebugOverlay>().is_some_and(|overlay| overlay.enabled) {
        return true;
    }
    world.get_resource::<Assets<GizmoAsset>>().is_some_and(|drawings| !drawings.is_empty())
}

struct Drawing;

impl Plugin for Drawing {
    fn build(&self, app: &mut App) {
        bevy_system_sleep::sleep_until(app, &[], gizmos_are_drawn, |app| {
            app.add_plugins(GizmoPlugin);
            // `LightPlugin` adds the systems of this group if nothing did.
            #[cfg(feature = "card_view")]
            app.init_gizmo_group::<bevy::light::gizmos::LightGizmoConfigGroup>();
        });
    }
}

struct Rendering;

impl Plugin for Rendering {
    fn build(&self, app: &mut App) {
        use bevy::app::AppLabel as _;
        bevy_system_sleep::sleep_until(app, &[RenderApp.intern()], gizmos_are_drawn, |app| {
            app.add_plugins(GizmoRenderPlugin);
        });
    }
}
