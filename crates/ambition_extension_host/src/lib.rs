//! The Bevy host for procedural extension modules (fast-iteration I4).
//!
//! The host names no game algorithm. Domains install ports; games declare
//! modules; the host admits the modules against the installed ports, runs
//! their entries in one serial order, stores their body-attached state as
//! rollback state, and gives their requests to the domains that own the
//! facts. See `docs/planning/engine/extension-model.md` and
//! `docs/planning/engine/extension-domain-contracts.md`.
//!
//! ⭐ AN OFFER EXISTS ONLY WITH ITS ADAPTER. [`ExtensionAppExt`] installs a
//! port's offer and the system that answers it in ONE call. So a port key in
//! the admitted offers means that something answers it, and a module that
//! needs a port this composition did not install is refused at admission —
//! not given a silent no-op.
//!
//! Order of use in an App:
//!
//! 1. add [`ExtensionHostPlugin`] (before any port install — it fails closed);
//! 2. domains call `install_extension_*`;
//! 3. games call [`ExtensionAppExt::add_extension_module`], before or after 1;
//! 4. `Plugin::finish` admits. A refusal stops the composition.

mod admission;
mod ask;
mod native_build;
mod exec;
pub mod inspect;
pub mod reload;
pub mod save;
mod store;
pub mod tables;
pub mod query;

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use ambition_extension_sdk::{ModuleDescriptor, Phase, Port, PortRole, API_VERSION};
use bevy::ecs::intern::Interned;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;

pub use admission::{
    reply_entry,
    admit, admit_with_roads, admit_selected, Admitted, AdmittedEntry, AdmittedSchema, DeclaredModule, EntryRunner,
    ModuleBackend, ModuleCode, ModuleImplementation, ModuleSelections, PortNames, PortOffer, Refusal, SaveRoad,
};
pub use tables::ScriptTables;
pub use ask::{ConditionLines, PreparedAsk, PreparedLine};
pub use exec::{
    collect_view_observations, ViewObservations, ViewSupplier, invoke_view_policy, run_phase, ExtensionFaults, ExtensionInvocations, ExtensionOutbox, FaultRecord, InActorThink,
    InBodyContact, InBossConduct, InHitReaction, InModuleEntityTick, InTechniqueExecution,
    InWieldedUse, InstalledPortCodecs, InvocationId, LowersIn, PendingInvocation, ScopePace,
    Submitted, Supplier, ObservationContext, ExtensionProfile, EntryProfile,
    InvocationScope, InvocationReceipt, InvocationEvent, ActionRefusalHandler,
};
pub use store::{register_rollback_state, BodyRecords, RecordSet, SessionRecords, StoredRecord, ViewRecords};

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct ExtensionHostDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for ExtensionHostDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}


/// The host-owned steps of one phase. The composition places them in
/// its schedule; the host chains them.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ExtensionSet {
    /// The admission backstop. It runs before every phase and does nothing
    /// once the App is admitted.
    Admit,
    /// All steps of one phase share its schedule and run conditions.
    Phase(Phase),
    /// Trigger adapters queue invocations.
    Collect(Phase),
    /// Addressed inboxes reserve invocations after all sources collect.
    Deliver(Phase),
    /// The host runs the admitted entries.
    Invoke(Phase),
    /// The domains settle each invocation's costs (its cost ports, see
    /// [`ExtensionAppExt::install_extension_cost`]) before any request of the
    /// phase is lowered. An invocation whose cost is refused is refused whole.
    Settle(Phase),
    /// Cost-refused correlated requests receive native rejection.
    Reject(Phase),
    /// Request adapters give submitted requests to their domains.
    Lower(Phase),
    /// Retirement adapters remove sources after all requests capture their facts.
    Retire(Phase),
    /// The request adapters of a phase that act only on what was submitted
    /// ([`ExtensionAppExt::install_extension_submitted_request`]), inside
    /// `Lower(phase)`. They sleep on a tick whose invocations submitted no
    /// request in the phase. A held port's adapter, which releases what was
    /// not asked again, is not in it.
    LowerSubmitted(Phase),
    /// One request adapter, inside its lowering or retirement stage.
    /// Adapters run in installation order within each stage.
    LowerPort(Phase, ambition_extension_sdk::PortKey),
}

/// The sealed admission of this App.
#[derive(Resource, Clone)]
pub struct AdmittedExtensions(pub Arc<Admitted>);

/// Run condition of a trigger adapter that queues only for the admitted
/// entries bound to port `P`: such an entry exists, or the admission changed
/// this tick. With no entry bound the adapter has nothing to queue; on the
/// tick a reload changes the admission it runs once more, so an adapter that
/// keeps a per-tick table clears it.
///
/// ⚠ Not for a port that runtime entities bind (`ModuleEntityTickPort`: a
/// placed module entity names its entry), which no admitted entry declares.
pub fn trigger_is_bound<P: Port>(admitted: Option<Res<AdmittedExtensions>>) -> bool {
    admitted.is_some_and(|admitted| {
        admitted.is_changed()
            || !admitted.0.bound_on(&P::KEY).is_empty()
    })
}

/// What the admission was made from, kept so a reload can re-admit the whole
/// composition (see [`reload`]).
#[derive(Resource, Clone)]
pub struct ExtensionComposition {
    pub(crate) offers: Vec<PortOffer>,
    pub(crate) save_roads: BTreeSet<SaveRoad>,
    pub(crate) declared: Vec<DeclaredModule>,
    pub(crate) selections: ModuleSelections,
}

/// The extension generation (D6, `docs/planning/engine/extension-model.md`):
/// the declared modules, in declaration order (it decides the serial order),
/// as canonical text. Each line names the module, its code identity (a loaded
/// module's identity is the digest of its exact bytes) and its descriptor
/// digest. The prepared content identity takes it as a section, so two Apps
/// that would run different module code cannot share one identity.
///
/// Present from `ExtensionHostPlugin::build`; changed by each declaration and
/// by a published reload (a local session only: a session whose timeline
/// another owner holds refuses a reload, so a remote session keeps its
/// generation).
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtensionGeneration(pub String);

impl ExtensionGeneration {
    fn with_selections(declared: &[DeclaredModule], selections: &ModuleSelections) -> Self {
        let mut generation = Self::of(declared);
        let (active, _) = admission::resolve_replacements(declared, selections, &mut Vec::new());
        for key in selections.0.keys() {
            if let Some(module) = active.iter().find(|module| module.descriptor.key == *key && !module.descriptor.is_presentation()) {
                generation.0.push_str(&format!("selection\t{key}\t{:016x}\n", module.descriptor.identity_digest()));
            }
        }
        generation
    }

    pub fn of(declared: &[DeclaredModule]) -> Self {
        use ambition_extension_sdk::CodeIdentity;
        let mut out = String::new();
        for module in declared {
            let d = &module.descriptor;
            if d.is_presentation() { continue; }
            let code = match &d.code {
                CodeIdentity::StaticNative {
                    crate_name,
                    version,
                    build,
                } => {
                    let build = build.map_or_else(|| "unavailable".to_owned(), |digest| {
                        let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
                        format!("blake3:{hex}")
                    });
                    format!("native {crate_name} {version} build={build}")
                }
                CodeIdentity::Loaded { abi, digest } => format!("loaded {abi} {digest:016x}"),
            };
            out.push_str(&format!(
                "module\t{}\t{code}\t{:016x}\treplaces={}\n",
                d.key,
                d.identity_digest(),
                module.replaces
            ));
        }
        Self(out)
    }
}

/// The schedule the host and its adapters run in.
#[derive(Resource, Clone, Copy)]
struct ExtensionSchedule(Interned<dyn ScheduleLabel>);

/// Offers, suppliers and modules gathered during `Plugin::build`.
#[derive(Resource, Default)]
struct ExtensionInstallation {
    offers: Vec<PortOffer>,
    /// The save roads whose adapters the composition installed.
    save_roads: BTreeSet<SaveRoad>,
    suppliers:
        HashMap<Phase, HashMap<ambition_extension_sdk::PortKey, (Supplier, ambition_extension_sdk::EncodeFn)>>,
    view_suppliers: HashMap<ambition_extension_sdk::PortKey, (ViewSupplier, ambition_extension_sdk::EncodeFn)>,
    request_codecs: HashMap<ambition_extension_sdk::PortKey, exec::RequestCodec>,
    refuse_action: Option<ActionRefusalHandler>,
    modules: Vec<DeclaredModule>,
    /// Loaded files that bind to the linked modules at admission.
    bound: Vec<(Arc<str>, BindArtifact)>,
    /// Phases whose systems are already in the schedule.
    phases: BTreeSet<Phase>,
    /// The request port installed last in each phase and stage.
    last_request: HashMap<(Phase, RequestStage), ambition_extension_sdk::PortKey>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum RequestStage {
    Lower,
    Retire,
}

/// Adds the extension host to the simulation schedule given here.
pub struct ExtensionHostPlugin {
    pub schedule: Interned<dyn ScheduleLabel>,
}

impl ExtensionHostPlugin {
    pub fn new(schedule: impl ScheduleLabel) -> Self {
        Self {
            schedule: schedule.intern(),
        }
    }
}

impl Plugin for ExtensionHostPlugin {
    fn build(&self, app: &mut App) {
        // `init`, not `insert`: a game plugin may declare its modules before
        // the composition adds the host.
        app.insert_resource(ExtensionSchedule(self.schedule))
            .init_resource::<ExtensionInstallation>()
            .init_resource::<ExtensionGeneration>()
            .init_resource::<ExtensionInvocations>()
            .init_resource::<ExtensionOutbox>()
            .init_resource::<ExtensionFaults>()
            // The backstop runs until the world is admitted, not each tick after.
            .add_systems(
                self.schedule,
                admit_world
                    .run_if(bevy::prelude::not(
                        bevy::prelude::resource_exists::<AdmittedExtensions>,
                    ))
                    .in_set(ExtensionSet::Admit),
            );
    }

    /// ⛔ `finish` is the FIRST admission point, not the only one. A runner
    /// calls it, but much of this repository drives `App::update` by hand and
    /// never does (`shared_tangle::app_finalization`), and a hand-finalized App
    /// can call it twice. So admission is idempotent, and the
    /// [`ExtensionSet::Admit`] system is the backstop on the first tick.
    fn finish(&self, app: &mut App) {
        admit_world(app.world_mut());
    }
}

/// Admit the gathered modules against the installed offers, once. A refusal
/// stops the composition.
pub fn admit_world(world: &mut World) {
    if world.contains_resource::<AdmittedExtensions>() {
        return;
    }
    let mut installation = world
        .remove_resource::<ExtensionInstallation>()
        .expect("ExtensionHostPlugin::build inserted the installation");
    // ⛔ A file that does not bind stops the run, as one that does not load:
    // the developer asked for this code, and the linked module would show
    // them behaviour they did not write.
    for (artifact, bind) in std::mem::take(&mut installation.bound) {
        let linked: Vec<DeclaredModule> = installation
            .modules
            .iter()
            .filter(|m| matches!(m.code, ModuleCode::Native))
            .cloned()
            .collect();
        let (backend, modules) =
            bind(&linked).unwrap_or_else(|e| panic!("{artifact} does not bind: {e}"));
        installation.modules.extend(loaded_declarations(&artifact, &backend, modules, true));
    }
    let selections = world.get_resource::<ModuleSelections>().cloned().unwrap_or_default();
    if world.contains_resource::<ExtensionGeneration>() {
        world.insert_resource(ExtensionGeneration::with_selections(&installation.modules, &selections));
    }
    let admitted = match admit_selected(
        API_VERSION,
        &installation.offers,
        &installation.save_roads,
        &installation.modules,
        &selections,
    )
    .and_then(|mut admitted| {
        ask::prepare(world, &mut admitted)?;
        query::prepare(world, &mut admitted)?;
        tables::check(world, &admitted)?;
        Ok(admitted)
    })
    {
        Ok(admitted) => admitted,
        Err(refusals) => {
            panic!("extension admission refused this composition:\n{}", ask::refusal_lines(world, &refusals));
        }
    };
    if !admitted.replaced.is_empty() {
        info!("extension modules replaced: {:?}", admitted.replaced);
    }
    world.insert_resource(ExtensionComposition {
        offers: installation.offers.clone(),
        save_roads: installation.save_roads.clone(),
        declared: installation.modules.clone(),
        selections,
    });
    world.init_resource::<reload::StagedModuleReplacement>();
    world.insert_resource(InstalledPortCodecs {
        suppliers: Arc::new(installation.suppliers),
        view_suppliers: Arc::new(installation.view_suppliers),
        request_codecs: Arc::new(installation.request_codecs),
        refuse_action: installation.refuse_action,
    });
    reload::publish_vocabulary(world,&admitted);
    world.insert_resource(AdmittedExtensions(Arc::new(admitted)));
}

/// Install ports and declare modules.
pub trait ExtensionAppExt {
    /// The composition adds the host ([`ExtensionHostPlugin`]): a port can be
    /// installed. A game plugin that also runs in a composition with no host
    /// installs its ports only where this holds; its modules are then not
    /// admitted either.
    fn has_extension_host(&self) -> bool;

    /// Install the native owner of preparation and cost refusal outcomes.
    fn install_action_refusal_handler(&mut self, handler: ActionRefusalHandler) -> &mut Self;

    /// Install the typed ports of an inline, per-view presentation adapter.
    fn install_view_policy_ports<P: Port, R: Port>(&mut self, owner: &'static str) -> &mut Self;

    /// Install a native read projection for a view. It cannot mutate gameplay.
    fn install_view_policy_observation<P: Port>(&mut self, owner: &'static str, supplier: fn(&World, Entity)->Option<P::Value>) -> &mut Self;

    /// Install trigger port `P` in `phase`, with the adapter system that
    /// queues its invocations. The system runs in `ExtensionSet::Collect`.
    fn install_extension_trigger<P: Port, M>(
        &mut self,
        phase: Phase,
        owner: &'static str,
        adapter: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self;

    /// Offer trigger port `P` in `phase` without an adapter of its own: a
    /// collector already installed for the phase queues its invocations.
    /// Several ports read from one journal install that collector once, not
    /// one identical scan per port.
    fn offer_extension_trigger<P: Port>(&mut self, phase: Phase, owner: &'static str) -> &mut Self;

    /// Install observation port `P` in `phase`, with the domain projection
    /// that answers it.
    fn install_extension_observation<P: Port>(
        &mut self,
        phase: Phase,
        owner: &'static str,
        supplier: fn(&World, Entity) -> Option<P::Value>,
    ) -> &mut Self;

    /// Install facts that depend on this invocation's trigger, such as the
    /// typed value of one correlated action result.
    fn install_extension_context_observation<P: Port>(
        &mut self, phase: Phase, owner: &'static str,
        supplier: fn(&World, ObservationContext<'_>) -> Option<P::Value>,
    ) -> &mut Self;

    /// Install request port `P` in `phase` as a COST: what an invocation pays
    /// for its action (mana, a cooldown). It has no adapter of its own. The
    /// domain's settle system ([`Self::settle_extension_costs`]) drains it in
    /// `ExtensionSet::Settle`, pays each invocation's costs together or not
    /// at all, and refuses the whole of an invocation it cannot pay for, so no
    /// request of that invocation is lowered.
    ///
    /// ⛔ A SNAPSHOT IS NOT A RESERVATION. Two invocations in one phase see the
    /// same trigger value (one mana level, one cooldown), and both can ask to
    /// pay. Only the settle, which pays them in invocation order, knows which
    /// one the body can afford.
    fn install_extension_cost<P: Port>(&mut self, phase: Phase, owner: &'static str) -> &mut Self;

    /// Offer save road `road`. Call it from the plugin that installs the
    /// road's adapter (the systems that keep the records in the save and give
    /// them back on a load), and only there: an offer without its adapter
    /// admits a saved schema whose records nothing keeps.
    fn offer_extension_save_road(&mut self, road: SaveRoad) -> &mut Self;

    /// Add the domain system that settles the cost ports of `phase`. It runs
    /// in `ExtensionSet::Settle(phase)`.
    fn settle_extension_costs<M>(
        &mut self,
        phase: Phase,
        settle: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self;

    /// Install request port `P` in `phase`, with the adapter system that
    /// gives its submitted requests to the domain. The system runs in
    /// `ExtensionSet::Lower`.
    fn install_extension_request<P: Port, M>(
        &mut self,
        phase: Phase,
        owner: &'static str,
        adapter: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self;

    /// [`Self::install_extension_request`] for an adapter that does nothing
    /// when nothing of `P` was submitted: it runs in
    /// `ExtensionSet::LowerSubmitted(phase)`, which sleeps on a tick whose
    /// invocations submitted nothing in `phase`. ⛔ Not for a held port (a
    /// request re-submitted each tick, whose adapter releases what was not
    /// asked again): its empty tick is the release.
    fn install_extension_submitted_request<P: Port, M>(
        &mut self,
        phase: Phase,
        owner: &'static str,
        adapter: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self;

    /// Install a destructive request adapter after all ordinary requests in
    /// the phase. Sources stay live until those requests capture their facts.
    fn install_extension_retirement_request<P: Port, M>(
        &mut self,
        phase: Phase,
        owner: &'static str,
        adapter: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self;

    /// Add a domain system at `phase`'s lowering boundary, after the
    /// submitted requests, that runs on EVERY tick of the phase, whether or
    /// not anything was submitted: the place a domain withdraws what an
    /// attachment that is no longer bound had applied. It offers no port.
    fn install_extension_lowering_maintenance<M>(
        &mut self,
        phase: Phase,
        systems: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self;

    /// Declare a module. Admission runs in `Plugin::finish`.
    fn add_extension_module(&mut self, module: ModuleDescriptor) -> &mut Self {
        self.add_declared_extension_module(module.into())
    }

    /// Declare the modules of the loaded file `artifact`. With `replaces`,
    /// each one explicitly replaces a module of the same key that the game
    /// links (a developer's rebuilt module); admission records the
    /// replacement.
    fn add_loaded_extension_modules(
        &mut self,
        artifact: &str,
        backend: Arc<dyn ModuleBackend>,
        modules: Vec<ModuleDescriptor>,
        replaces: bool,
    ) -> &mut Self {
        let artifact: Arc<str> = Arc::from(artifact);
        for module in loaded_declarations(&artifact, &backend, modules, replaces) {
            self.add_declared_extension_module(module);
        }
        self
    }

    /// Declare the modules of the loaded file `artifact`, made at admission
    /// from the modules the game links (`bind` sees each linked module once
    /// every plugin has declared). A script supplies the code of a module the
    /// game declares, so it needs that declaration, and the plugin that loads
    /// it may run before the plugin that declares it. Each module `bind`
    /// gives explicitly replaces the linked module of its key. A `bind` that
    /// fails stops admission.
    fn add_bound_extension_artifact(&mut self, artifact: &str, bind: BindArtifact) -> &mut Self;

    /// Declare one module with its code.
    fn add_declared_extension_module(&mut self, module: DeclaredModule) -> &mut Self;
}

/// See [`ExtensionAppExt::add_bound_extension_artifact`].
pub type BindArtifact = Box<
    dyn FnOnce(&[DeclaredModule]) -> Result<(Arc<dyn ModuleBackend>, Vec<ModuleDescriptor>), String>
        + Send
        + Sync,
>;

fn loaded_declarations(
    artifact: &Arc<str>,
    backend: &Arc<dyn ModuleBackend>,
    modules: Vec<ModuleDescriptor>,
    replaces: bool,
) -> Vec<DeclaredModule> {
    modules
        .into_iter()
        .map(|descriptor| DeclaredModule {
            code: ModuleCode::Loaded {
                backend: backend.clone(),
                module: admission::loaded_module_index(backend.as_ref(), artifact, &descriptor.key),
                artifact: artifact.clone(),
            },
            descriptor,
            replaces,
        })
        .collect()
}

/// The modules the game links (native code), as admitted: what a reloaded
/// script binds to. Empty before admission.
pub fn linked_modules(world: &World) -> Vec<DeclaredModule> {
    world
        .get_resource::<ExtensionComposition>()
        .map(|c| c.declared.iter().filter(|m| matches!(m.code, ModuleCode::Native)).cloned().collect())
        .unwrap_or_default()
}

/// The schedule the extension host runs in, once `ExtensionHostPlugin` is
/// added: where a port's owner puts a consequence that must run beside its
/// adapters.
pub fn extension_schedule(world: &World) -> Option<Interned<dyn ScheduleLabel>> {
    world.get_resource::<ExtensionSchedule>().map(|s| s.0)
}

fn installation(app: &mut App) -> (Interned<dyn ScheduleLabel>, Mut<'_, ExtensionInstallation>) {
    let schedule = app
        .world()
        .get_resource::<ExtensionSchedule>()
        .map(|s| s.0)
        .expect("add ExtensionHostPlugin before installing an extension port or module");
    let installation = app
        .world_mut()
        .get_resource_mut::<ExtensionInstallation>()
        .expect("extension ports and modules are installed during Plugin::build, before admission");
    (schedule, installation)
}

/// The first offer in a phase adds the phase's chain and its executor.
fn ensure_phase(app: &mut App, schedule: Interned<dyn ScheduleLabel>, phase: &Phase) {
    let new = app
        .world_mut()
        .resource_mut::<ExtensionInstallation>()
        .phases
        .insert(phase.clone());
    if !new {
        return;
    }
    app.configure_sets(
        schedule,
        (
            ExtensionSet::Collect(phase.clone()),
            ExtensionSet::Deliver(phase.clone()),
            ExtensionSet::Invoke(phase.clone()),
            ExtensionSet::Settle(phase.clone()),
            ExtensionSet::Reject(phase.clone()),
            ExtensionSet::Lower(phase.clone()),
            ExtensionSet::Retire(phase.clone()),
        )
            .chain()
            .in_set(ExtensionSet::Phase(phase.clone())),
    );
    app.configure_sets(
        schedule,
        ExtensionSet::Phase(phase.clone()).after(ExtensionSet::Admit),
    );
    let submitted = phase.clone();
    app.configure_sets(
        schedule,
        ExtensionSet::LowerSubmitted(phase.clone())
            .in_set(ExtensionSet::Lower(phase.clone()))
            .run_if(move |outbox: Res<ExtensionOutbox>| outbox.holds_phase(&submitted)),
    );
    app.add_systems(
        schedule,
        (
            run_phase(phase.clone()).in_set(ExtensionSet::Invoke(phase.clone())),
            exec::reject_unpaid(phase.clone()).in_set(ExtensionSet::Reject(phase.clone())),
        ),
    );
}

fn offer<P: Port>(role: PortRole, phase: Phase, owner: &'static str) -> PortOffer {
    assert_eq!(
        P::ROLE,
        role,
        "port {} is a {:?} port, not a {role:?} port",
        P::KEY,
        P::ROLE
    );
    PortOffer {
        key: P::KEY,
        role,
        phase,
        owner,
    }
}

/// The typed half of request installation: check the port, choose its codec
/// and convert the adapter, then hand plain values to
/// [`install_request_values`], which owns the schedule topology once for
/// every port.
fn install_request<'a, P: Port, M>(
    app: &'a mut App,
    phase: Phase,
    owner: &'static str,
    adapter: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    stage: RequestStage,
) -> &'a mut App {
    let offer = offer::<P>(PortRole::Request, phase.clone(), owner);
    install_request_values(app, phase, offer, exec::RequestCodec::of::<P>(), adapter.into_configs(), stage)
}

fn install_request_values(
    app: &mut App,
    phase: Phase,
    offer: PortOffer,
    codec: exec::RequestCodec,
    adapter: bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem>,
    stage: RequestStage,
) -> &mut App {
    let key = offer.key.clone();
    let (schedule, mut installation) = installation(app);
    installation.offers.push(offer);
    installation.request_codecs.insert(key.clone(), codec);
    let previous = installation
        .last_request
        .insert((phase.clone(), stage), key.clone());
    ensure_phase(app, schedule, &phase);
    let parent = match stage {
        RequestStage::Lower => ExtensionSet::Lower(phase.clone()),
        RequestStage::Retire => ExtensionSet::Retire(phase.clone()),
    };
    if stage == RequestStage::Retire && previous.is_none() {
        let submitted = phase.clone();
        app.configure_sets(
            schedule,
            parent
                .clone()
                .run_if(move |outbox: Res<ExtensionOutbox>| outbox.holds_phase(&submitted)),
        );
    }
    let set = ExtensionSet::LowerPort(phase.clone(), key);
    app.configure_sets(schedule, set.clone().in_set(parent));
    if let Some(previous) = previous {
        app.configure_sets(
            schedule,
            set.clone().after(ExtensionSet::LowerPort(phase, previous)),
        );
    }
    app.add_systems(schedule, adapter.in_set(set))
}

impl ExtensionAppExt for App {
    fn install_action_refusal_handler(&mut self, handler: ActionRefusalHandler) -> &mut Self {
        let (_, mut installation) = installation(self);
        assert!(installation.refuse_action.is_none(), "action refusals have one native owner");
        installation.refuse_action = Some(handler);
        self
    }

    fn has_extension_host(&self) -> bool {
        self.world().contains_resource::<ExtensionSchedule>()
    }

    fn install_view_policy_ports<P: Port, R: Port>(&mut self, owner: &'static str) -> &mut Self {
        let (_, mut installation) = installation(self);
        let phase = ambition_extension_sdk::phases::CAMERA_POLICY;
        installation.offers.push(offer::<P>(PortRole::Trigger, phase.clone(), owner));
        installation.offers.push(offer::<R>(PortRole::Request, phase, owner));
        installation.request_codecs.insert(R::KEY, exec::RequestCodec::of::<R>());
        self
    }

    fn install_view_policy_observation<P: Port>(&mut self, owner: &'static str, supplier: fn(&World, Entity)->Option<P::Value>) -> &mut Self {
        let (_,mut installation)=installation(self);
        installation.offers.push(offer::<P>(PortRole::Observation, ambition_extension_sdk::phases::CAMERA_POLICY, owner));
        installation.view_suppliers.insert(P::KEY,(Arc::new(move |world,view|supplier(world,view).map(|value|Box::new(value) as Box<dyn std::any::Any+Send+Sync>)),ambition_extension_sdk::encode_erased::<P>));
        self
    }

    fn install_extension_trigger<P: Port, M>(
        &mut self,
        phase: Phase,
        owner: &'static str,
        adapter: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self {
        let offer = offer::<P>(PortRole::Trigger, phase.clone(), owner);
        install_trigger_values(self, phase, offer, Some(adapter.into_configs()))
    }

    fn offer_extension_trigger<P: Port>(&mut self, phase: Phase, owner: &'static str) -> &mut Self {
        let offer = offer::<P>(PortRole::Trigger, phase.clone(), owner);
        install_trigger_values(self, phase, offer, None)
    }

    fn install_extension_observation<P: Port>(
        &mut self,
        phase: Phase,
        owner: &'static str,
        supplier: fn(&World, Entity) -> Option<P::Value>,
    ) -> &mut Self {
        install_observation::<P>(self, phase, owner, Arc::new(move |world, context| {
            supplier(world, context.scope).map(|value| Box::new(value) as Box<dyn std::any::Any + Send + Sync>)
        }))
    }

    fn install_extension_context_observation<P: Port>(
        &mut self, phase: Phase, owner: &'static str,
        supplier: fn(&World, ObservationContext<'_>) -> Option<P::Value>,
    ) -> &mut Self {
        install_observation::<P>(self, phase, owner, Arc::new(move |world, context| {
            supplier(world, context).map(|value| Box::new(value) as Box<dyn std::any::Any + Send + Sync>)
        }))
    }

    fn install_extension_cost<P: Port>(&mut self, phase: Phase, owner: &'static str) -> &mut Self {
        let (schedule, mut installation) = installation(self);
        installation
            .offers
            .push(offer::<P>(PortRole::Request, phase.clone(), owner));
        installation
            .request_codecs
            .insert(P::KEY, exec::RequestCodec::of::<P>());
        ensure_phase(self, schedule, &phase);
        self
    }

    fn offer_extension_save_road(&mut self, road: SaveRoad) -> &mut Self {
        let (_, mut installation) = installation(self);
        installation.save_roads.insert(road);
        self
    }

    fn settle_extension_costs<M>(
        &mut self,
        phase: Phase,
        settle: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self {
        let (schedule, _) = installation(self);
        ensure_phase(self, schedule, &phase);
        self.add_systems(schedule, settle.in_set(ExtensionSet::Settle(phase)))
    }

    fn install_extension_request<P: Port, M>(
        &mut self,
        phase: Phase,
        owner: &'static str,
        adapter: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self {
        install_request::<P, M>(self, phase, owner, adapter, RequestStage::Lower)
    }

    fn install_extension_retirement_request<P: Port, M>(
        &mut self,
        phase: Phase,
        owner: &'static str,
        adapter: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self {
        install_request::<P, M>(self, phase, owner, adapter, RequestStage::Retire)
    }

    fn install_extension_submitted_request<P: Port, M>(
        &mut self,
        phase: Phase,
        owner: &'static str,
        adapter: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self {
        self.install_extension_request::<P, _>(
            phase.clone(),
            owner,
            adapter.in_set(ExtensionSet::LowerSubmitted(phase)),
        )
    }

    fn install_extension_lowering_maintenance<M>(
        &mut self,
        phase: Phase,
        systems: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self {
        let (schedule, _) = installation(self);
        ensure_phase(self, schedule, &phase);
        self.add_systems(
            schedule,
            systems.in_set(ExtensionSet::Lower(phase.clone())).after(ExtensionSet::LowerSubmitted(phase)),
        )
    }

    /// A game plugin may run before or after the composition adds the host,
    /// so this needs no schedule. ⚠ An App that declares a module and never
    /// adds the host admits nothing; the module never runs.
    fn add_declared_extension_module(&mut self, mut module: DeclaredModule) -> &mut Self {
        if matches!(module.code, ModuleCode::Native) {
            if let ambition_extension_sdk::CodeIdentity::StaticNative { build, .. } = &mut module.descriptor.code {
                *build = native_build::running_build();
            }
        }
        assert!(
            !self.world().contains_resource::<AdmittedExtensions>(),
            "module {} declared after admission; declare it during Plugin::build",
            module.descriptor.key
        );
        let generation = {
            let mut installation = self
                .world_mut()
                .get_resource_or_init::<ExtensionInstallation>();
            installation.modules.push(module);
            ExtensionGeneration::of(&installation.modules)
        };
        self.world_mut().insert_resource(generation);
        self
    }

    fn add_bound_extension_artifact(&mut self, artifact: &str, bind: BindArtifact) -> &mut Self {
        assert!(
            !self.world().contains_resource::<AdmittedExtensions>(),
            "{artifact} declared after admission; declare it during Plugin::build"
        );
        self.world_mut()
            .get_resource_or_init::<ExtensionInstallation>()
            .bound
            .push((Arc::from(artifact), bind));
        self
    }
}

#[cfg(test)]
mod tests;

fn install_observation<'a, P: Port>(app: &'a mut App, phase: Phase, owner: &'static str, supplier: Supplier) -> &'a mut App {
    let offer = offer::<P>(PortRole::Observation, phase.clone(), owner);
    install_observation_values(app, phase, offer, supplier, ambition_extension_sdk::encode_erased::<P>)
}

/// The untyped half of observation installation: the boxed supplier and the
/// port's encoder are already plain values.
fn install_observation_values(
    app: &mut App,
    phase: Phase,
    offer: PortOffer,
    supplier: Supplier,
    encode: ambition_extension_sdk::EncodeFn,
) -> &mut App {
    let key = offer.key.clone();
    let (schedule, mut installed) = installation(app);
    installed.offers.push(offer);
    ensure_phase(app, schedule, &phase);
    app.world_mut().resource_mut::<ExtensionInstallation>().suppliers.entry(phase).or_default().insert(key, (supplier, encode));
    app
}

/// The untyped half of trigger installation: record the offer, make sure
/// the phase's sets exist, and add the converted collector, if this port
/// has one of its own.
fn install_trigger_values(
    app: &mut App,
    phase: Phase,
    offer: PortOffer,
    adapter: Option<bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem>>,
) -> &mut App {
    let (schedule, mut installation) = installation(app);
    installation.offers.push(offer);
    ensure_phase(app, schedule, &phase);
    match adapter {
        Some(adapter) => app.add_systems(schedule, adapter.in_set(ExtensionSet::Collect(phase))),
        None => app,
    }
}

pub mod observer_delivery;
