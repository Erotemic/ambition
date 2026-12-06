//! The engine group a game composes: the core simulation and the optional
//! domains this build selects.
//!
//! The simulation crates below this one name no optional domain. Each is an
//! optional dependency of the facade, selected by the Cargo feature named
//! after its crate, and contributes its own plugin here. A domain is a
//! customer of the core's public operations and phases, the same ones a
//! game's own plugins use.
//!
//! A composition that leaves the facade out adds the core group and the
//! domain plugins it wants directly.

use bevy::app::{PluginGroup, PluginGroupBuilder};

use ambition_platformer2d_runtime::profile::{Capability, EngineProfile};
use ambition_platformer2d_runtime::SimulationHost;

/// The content-free simulation: the core group with every selected optional
/// domain.
///
/// Choose the [`SimulationHost`] here; see the core group
/// ([`ambition_platformer2d_runtime::PlatformerEnginePlugins`]) for what each
/// host means and for the ordering rule.
#[derive(Default)]
pub struct PlatformerEnginePlugins {
    core: ambition_platformer2d_runtime::PlatformerEnginePlugins,
}

impl PlatformerEnginePlugins {
    pub fn new(host: SimulationHost) -> Self {
        Self { core: ambition_platformer2d_runtime::PlatformerEnginePlugins::new(host) }
    }

    /// Leave a core capability out of the group.
    pub fn without(self, capability: Capability) -> Self {
        Self { core: self.core.without(capability) }
    }

    /// The group a supported profile names.
    pub fn for_profile(host: SimulationHost, profile: &EngineProfile) -> Self {
        Self { core: ambition_platformer2d_runtime::PlatformerEnginePlugins::for_profile(host, profile) }
    }

    /// The group on the fixed 60 Hz tick.
    pub fn fixed_tick() -> Self {
        Self::new(SimulationHost::Fixed60Hz)
    }
}

impl PluginGroup for PlatformerEnginePlugins {
    fn build(self) -> PluginGroupBuilder {
        let builder = self.core.build();
        // Rest points: a body heals and saves at a placed shrine.
        #[cfg(feature = "ambition_shrine")]
        let builder = builder.add(ambition_shrine::ShrinePlugin);
        // The gameplay flight recorder.
        #[cfg(feature = "ambition_platformer2d_trace")]
        let builder = builder.add(ambition_platformer2d_trace::TraceSchedulePlugin);
        builder
    }
}
