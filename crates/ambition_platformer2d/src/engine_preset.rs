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
//! names. So a domain's plugin states its rows (`DomainDeclaration`), and this
//! module, where both registrars are in scope, installs a domain only through
//! [`add_domain`]: the plugin and its rows, in one statement.
//!
//! A composition that leaves the facade out adds the core group and the
//! domain plugins it wants directly.

use bevy::app::{App, Plugin, PluginGroup, PluginGroupBuilder};

use ambition_platformer2d_core::snapshot::DomainDeclaration;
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
        // Breakable props, and the ports that create them alone or with actors.
        #[cfg(feature = "ambition_breakables")]
        let builder = add_domain(builder, ambition_breakables::BreakablesPlugin)
            .add(crate::object_creation::ObjectCreationPlugin);
        // Rest points: a body heals and saves at a placed shrine.
        #[cfg(feature = "ambition_shrine")]
        let builder = builder.add(ambition_shrine::ShrinePlugin);
        // The gameplay flight recorder.
        #[cfg(feature = "ambition_platformer2d_trace")]
        let builder = builder.add(ambition_platformer2d_trace::TraceSchedulePlugin);
        // Wave encounters: arena lockdowns with mob waves.
        #[cfg(feature = "ambition_encounter_features")]
        let builder = add_domain_group(builder, ambition_encounter_features::WaveEncounterPlugins);
        // Named boss fights, unless this composition has none.
        #[cfg(feature = "boss_encounters")]
        let builder = if offers(Capability::BossEncounters, &self.omitted) {
            add_domain_group(builder, ambition_boss_encounter::BossEncounterPlugins)
        } else {
            builder
        };
        // Cutscene playback, unless this composition plays none.
        #[cfg(feature = "ambition_cutscene_playback")]
        let builder = if offers(Capability::Cutscenes, &self.omitted) {
            add_domain(builder, ambition_cutscene_playback::CutsceneSchedulePlugin)
        } else {
            builder
        };
        builder
    }
}

/// Install a selected domain: its plugin and its rollback rows.
///
/// Unused in a build that selects no such domain.
#[allow(dead_code)]
fn add_domain<D: Plugin + DomainDeclaration>(builder: PluginGroupBuilder, domain: D) -> PluginGroupBuilder {
    builder.add(domain).add(DomainRollbackRows::<D>(std::marker::PhantomData))
}

/// Install a selected domain that is a plugin group: its plugins and its
/// rollback rows. Unused in a build that selects no such domain.
#[allow(dead_code)]
fn add_domain_group<D: PluginGroup + DomainDeclaration + 'static>(builder: PluginGroupBuilder, domain: D) -> PluginGroupBuilder {
    builder.add_group(domain).add(DomainRollbackRows::<D>(std::marker::PhantomData))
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
        Capability::BossEncounters => cfg!(feature = "boss_encounters"),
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
/// runs no wave, so its rooms demand nothing for one. Its readers are the
/// drawing host's room preparation (`world_flow`).
#[cfg(feature = "ambition_render")]
#[allow(unused_variables)]
pub(crate) fn room_wave_encounters(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    waves: Option<&ambition_encounter::EncounterWaveBook>,
) -> Vec<ambition_encounter::EncounterSpec> {
    #[cfg(feature = "ambition_encounter_features")]
    return ambition_encounter_features::loading::prepare_room_encounters(room, waves);
    #[cfg(not(feature = "ambition_encounter_features"))]
    Vec::new()
}

/// Declares domain `D`'s rollback rows with every registrar `app` has: the
/// schema recorder, and under a rollback host its backend.
///
/// A composition that installs a domain outside this group (a game's own
/// state, a capability one experience adds) calls this once beside the
/// plugin, so the domain's rows are spelled once for both registrars. The
/// host must already be chosen: a rollback backend that arrives later never
/// sees the rows.
pub fn declare_domain_rows<D: DomainDeclaration>(app: &mut App) {
    D::rollback_rows(&mut ambition_platformer2d_runtime::rollback::SchemaRollbackRegistrar::new(app));
    #[cfg(feature = "rollback")]
    if app.world().get_resource::<SimulationHost>().is_some_and(|host| host.is_rollback()) {
        D::rollback_rows(&mut ambition_platformer2d_rollback_ggrs::GgrsRollbackRegistrar::new(app));
    }
}

/// Declares domain `D`'s rows ([`declare_domain_rows`]) when the group is
/// built. The core group's own rows are declared the same two ways by the
/// core.
struct DomainRollbackRows<D>(std::marker::PhantomData<fn() -> D>);

impl<D: DomainDeclaration + 'static> Plugin for DomainRollbackRows<D> {
    fn build(&self, app: &mut App) {
        declare_domain_rows::<D>(app);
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
