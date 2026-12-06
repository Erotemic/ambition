//! The engine group a game composes: the core simulation and the optional
//! domains this build selects.
//!
//! The simulation crates below this one name no optional domain. Each is an
//! optional dependency of the facade, selected by the Cargo feature named
//! after its crate, and contributes its own plugin here. A domain is a
//! customer of the core's public operations and phases, the same ones a
//! game's own plugins use.
//!
//! A domain's rollback rows are the one thing its own plugin cannot install:
//! a row is declared once per registrar (the schema recorder, and the backend
//! a rollback host selected), and the backend's registrar is a type no domain
//! names. This module is where both are in scope, so
//! [`SelectedDomainRollbackRows`] declares the selected domains' rows with
//! each, from one list.
//!
//! A composition that leaves the facade out adds the core group and the
//! domain plugins it wants directly.

use bevy::app::{App, Plugin, PluginGroup, PluginGroupBuilder};

use ambition_platformer2d_core::snapshot::RollbackRegistrar;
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
    /// The capabilities this composition leaves out. The core group drops its
    /// own; a selected domain whose capability is here is not added.
    omitted: Vec<Capability>,
}

impl PlatformerEnginePlugins {
    pub fn new(host: SimulationHost) -> Self {
        Self { core: ambition_platformer2d_runtime::PlatformerEnginePlugins::new(host), omitted: Vec::new() }
    }

    /// Leave a capability out of the group.
    pub fn without(mut self, capability: Capability) -> Self {
        self.omitted.push(capability);
        Self { core: self.core.without(capability), omitted: self.omitted }
    }

    /// The group a supported profile names.
    pub fn for_profile(host: SimulationHost, profile: &EngineProfile) -> Self {
        Self {
            core: ambition_platformer2d_runtime::PlatformerEnginePlugins::for_profile(host, profile),
            omitted: profile.omits.to_vec(),
        }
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
        // Wave encounters: arena lockdowns with mob waves.
        #[cfg(feature = "ambition_encounter_features")]
        let builder = builder.add_group(ambition_encounter_features::WaveEncounterPlugins);
        // Cutscene playback, unless this composition plays none.
        let plays_cutscenes = offers(Capability::Cutscenes, &self.omitted);
        #[cfg(feature = "ambition_cutscene_playback")]
        let builder = if plays_cutscenes {
            builder.add(ambition_cutscene_playback::CutsceneSchedulePlugin)
        } else {
            builder
        };
        builder.add(SelectedDomainRollbackRows { plays_cutscenes })
    }
}

/// Whether the group this build composes installs `capability`, for a
/// composition that leaves out `omitted`: it is not omitted, and when a
/// selected domain installs it, this build selects that domain.
///
/// The one answer the group ([`PlatformerEnginePlugins::build`]) and content
/// admission ([`unoffered_content_capabilities`]) both read, so a pack is
/// admitted against what will be installed.
fn offers(capability: Capability, omitted: &[Capability]) -> bool {
    let selected = match capability {
        Capability::Cutscenes => cfg!(feature = "ambition_cutscene_playback"),
        _ => true,
    };
    selected && !omitted.contains(&capability)
}

/// The content-pack capabilities the group will not interpret, for a
/// composition that leaves out `omitted`. Admission compiles a pack against
/// the engine schemas without these
/// (`ambition_engine_schemas::engine_schemas_without`), so a pack that
/// requires one is refused with `MissingCapability`.
///
/// ⛔ The engine schemas say what content can be written, in every build that
/// compiles packs. They do not say what this build runs: a schema is
/// registered whether or not its native service is selected. This list is
/// what the group installs.
pub fn unoffered_content_capabilities(omitted: &[Capability]) -> Vec<&'static str> {
    Capability::ALL
        .into_iter()
        .filter(|capability| !offers(*capability, omitted))
        .filter_map(Capability::content_capability)
        .collect()
}

/// The wave encounter `room` will construct, where this build selects the
/// domain: what room preparation asks so the wave cast's sheets and the
/// fight's music are ready before the room is. A build without the domain
/// runs no wave, so its rooms demand nothing for one.
#[allow(unused_variables)]
pub(crate) fn room_wave_encounter(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    waves: Option<&ambition_encounter::EncounterWaveBook>,
) -> Option<ambition_encounter::EncounterSpec> {
    #[cfg(feature = "ambition_encounter_features")]
    return ambition_encounter_features::loading::prepare_room_encounter(room, waves);
    #[cfg(not(feature = "ambition_encounter_features"))]
    None
}

/// The rollback rows of the selected domains, with any registrar.
#[allow(unused_variables)]
fn register_selected_domain_rollback_state(registrar: &mut impl RollbackRegistrar, plays_cutscenes: bool) {
    #[cfg(feature = "ambition_encounter_features")]
    ambition_encounter_features::register_rollback_state(registrar);
    #[cfg(feature = "ambition_cutscene_playback")]
    if plays_cutscenes {
        ambition_cutscene_playback::register_rollback_state(registrar);
    }
}

/// Declares the selected domains' rollback rows with the schema recorder,
/// and under a rollback host with its backend. The core group's own rows are
/// declared the same two ways by the core.
struct SelectedDomainRollbackRows {
    /// Whether the composition kept cutscene playback: a row is declared for
    /// a domain that is installed.
    plays_cutscenes: bool,
}

impl Plugin for SelectedDomainRollbackRows {
    fn build(&self, app: &mut App) {
        register_selected_domain_rollback_state(
            &mut ambition_platformer2d_runtime::rollback::SchemaRollbackRegistrar::new(app),
            self.plays_cutscenes,
        );
        #[cfg(feature = "rollback")]
        if app.world().get_resource::<SimulationHost>().is_some_and(|host| host.is_rollback()) {
            register_selected_domain_rollback_state(
                &mut ambition_platformer2d_rollback_ggrs::GgrsRollbackRegistrar::new(app),
                self.plays_cutscenes,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Content admission offers exactly the content capabilities the group
    /// installs. For the full group, and with each capability a pack can
    /// require left out, every such capability is installed if and only if
    /// admission does not list it as unoffered. A schema that is registered
    /// while its native service is absent would admit a pack nothing runs.
    #[test]
    fn admission_offers_the_content_capabilities_the_group_installs() {
        use ambition_platformer2d_runtime::profile::CapabilityComposition as _;
        let with_content: Vec<Capability> =
            Capability::ALL.into_iter().filter(|capability| capability.content_capability().is_some()).collect();
        let mut compositions = vec![Vec::new()];
        compositions.extend(with_content.iter().map(|capability| vec![*capability]));
        for omitted in compositions {
            let mut app = App::new();
            crate::engine::add_headless_foundation(&mut app);
            let group = omitted
                .iter()
                .fold(PlatformerEnginePlugins::fixed_tick(), |group, capability| group.without(*capability));
            app.add_plugins(group);
            let unoffered = unoffered_content_capabilities(&omitted);
            for capability in &with_content {
                let id = capability.content_capability().expect("filtered above");
                assert_eq!(
                    capability.is_installed(&app),
                    !unoffered.contains(&id),
                    "omitting {omitted:?}: `{}` is installed, and admission offers `{id}`, must agree",
                    capability.name()
                );
            }
        }
    }
}
