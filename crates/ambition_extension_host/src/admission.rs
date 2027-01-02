//! Admission: match each module's requirements against the ports this
//! composition installed, and fix one serial entry order.
//!
//! Admission is App-local and pure. It reads descriptors and offers; it never
//! calls an entry. Every refusal names the module and the reason. A
//! composition with any refusal does not start (see
//! [`crate::ExtensionHostPlugin`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use ambition_extension_sdk::digest::Digest;
use ambition_extension_sdk::{
    ApiVersion, Attachment, EntryCode, EntryDescriptor, EntryFn, ModuleDescriptor, ModuleKey,
    Phase, PortKey, PortRole, SaveEligibility, SchemaKey, StateSchema,
};

/// A save road the composition installs: the adapter that keeps the records
/// of one attachment in one save, and gives them back on a load. Like a port
/// offer, a road exists only with its adapter, so a schema that needs a road
/// this composition did not install is refused, never kept transient.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SaveRoad {
    /// Session-attached records in the durable world save.
    SessionDurable,
    /// Body-attached records in the durable world save, kept under the body's
    /// durable identity (an authored or provider-staged occurrence): they
    /// outlive the live body, and a body built again with that identity (its
    /// room entered again, a loaded save) takes them back. A body the
    /// simulation minted has no durable identity; its records retire with it.
    BodyDurable,
}

impl SaveRoad {
    /// The road that keeps records of `attachment` under `save`. `None` for
    /// `Transient`, which needs no road, and for a pair no road exists for.
    pub fn of(attachment: Attachment, save: SaveEligibility) -> Option<Self> {
        match (attachment, save) {
            (Attachment::Session, SaveEligibility::Durable) => Some(Self::SessionDurable),
            (Attachment::Body, SaveEligibility::Durable) => Some(Self::BodyDurable),
            _ => None,
        }
    }
}

/// The code of a loaded module file: something that runs entry `entry` of
/// module `module` from `ambition-ext-5` input bytes and returns output bytes.
/// An `Err` is a deterministic fault of that invocation (a trap, fuel run
/// out), never a reason to skip it on one peer.
pub trait ModuleBackend: Send + Sync + 'static {
    /// `tables` are the rows the entry named: read them, never copy them all.
    fn invoke(
        &self,
        module: u32,
        entry: u32,
        input: &[u8],
        tables: &ambition_extension_sdk::EntryTables,
    ) -> Result<Vec<u8>, String>;

    /// The number of the module `key` in this file's own list. A caller that
    /// declares some of the file's modules, or declares them in another
    /// order, still runs each module's own code: the number comes from the
    /// file, by key, and not from the caller's list.
    fn module_index(&self, key: &ModuleKey) -> Option<u32>;
}

/// The number of `key` in `backend`'s file. A descriptor that the file does
/// not provide is a composition error.
pub(crate) fn loaded_module_index(backend: &dyn ModuleBackend, artifact: &str, key: &ModuleKey) -> u32 {
    backend
        .module_index(key)
        .unwrap_or_else(|| panic!("the loaded file {artifact} does not provide the module {key:?} declared from it"))
}

/// Where a declared module's code is.
#[derive(Clone)]
pub enum ModuleCode {
    /// Rust functions in this process (`EntryCode::Native`).
    Native,
    /// Module number `module` of a loaded file.
    Loaded {
        backend: Arc<dyn ModuleBackend>,
        module: u32,
        /// The file it came from (a path, as the composition names it). A
        /// reload of that file replaces every module that came from it, as
        /// one set: a module the new build no longer exports leaves.
        artifact: Arc<str>,
    },
}

/// The implementation selected for one module key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModuleImplementation {
    Linked,
    Artifact(Arc<str>),
}

/// Project choices fixed at admission. Changing a choice requires a restart;
/// a reload can replace the bytes of the selected artifact.
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct ModuleSelections(pub BTreeMap<ModuleKey, ModuleImplementation>);

/// One module as a composition declares it.
#[derive(Clone)]
pub struct DeclaredModule {
    pub descriptor: ModuleDescriptor,
    pub code: ModuleCode,
    /// True when this module explicitly REPLACES a module with the same key
    /// (a developer's loaded build of a module the game also links). Without
    /// it, two modules with one key refuse.
    pub replaces: bool,
}

impl From<ModuleDescriptor> for DeclaredModule {
    fn from(descriptor: ModuleDescriptor) -> Self {
        Self {
            descriptor,
            code: ModuleCode::Native,
            replaces: false,
        }
    }
}

/// How the host runs one admitted entry.
#[derive(Clone)]
pub enum EntryRunner {
    Native(EntryFn),
    Loaded {
        backend: Arc<dyn ModuleBackend>,
        module: u32,
        entry: u32,
    },
}

impl std::fmt::Debug for EntryRunner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Native(_) => f.write_str("Native"),
            Self::Loaded { module, entry, .. } => write!(f, "Loaded({module}, {entry})"),
        }
    }
}

/// One installed port. The only way to make an offer is the install function
/// that also adds the adapter that answers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortOffer {
    pub key: PortKey,
    pub role: PortRole,
    pub phase: Phase,
    /// The domain that owns the port, for diagnostics.
    pub owner: &'static str,
}

/// Why admission refused a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    SelectedImplementation {
        module: ModuleKey,
        implementation: ModuleImplementation,
        found: usize,
    },
    ApiVersion {
        module: ModuleKey,
        built: ApiVersion,
        host: ApiVersion,
    },
    DuplicateModule(ModuleKey),
    DuplicateEntry {
        module: ModuleKey,
        entry: String,
    },
    InvalidSchema {
        schema: SchemaKey,
        reason: String,
    },
    DuplicateSchema(SchemaKey),
    /// A module declared a schema in another provider's namespace.
    ForeignSchema {
        module: ModuleKey,
        schema: SchemaKey,
    },
    /// The host has no support for this attachment or save policy yet. It
    /// refuses instead of treating the state as something it is not.
    UnsupportedPolicy {
        schema: SchemaKey,
        policy: String,
    },
    /// The entry needs a port this composition did not install, or installed
    /// with another role or in another phase. `offered` is where it is
    /// installed.
    MissingPort {
        entry: String,
        port: PortKey,
        role: PortRole,
        phase: Phase,
        offered: Vec<(PortRole, Phase)>,
    },
    /// The entry writes a schema its module did not declare.
    UndeclaredState {
        entry: String,
        schema: SchemaKey,
    },
    /// `IdlePolicy::ResetStateExcept` keeps a schema the entry does not write.
    IdleKeepsUnwrittenState {
        entry: String,
        schema: SchemaKey,
    },
    InvalidReplyEntry { entry: String, handler: String },
    /// A condition of the entry's `asks` cannot be asked.
    Ask { entry: String, ask: String, reason: String },
    Query { entry: String, port: PortKey, reason: String },
    /// A table of the entry's `tables` cannot be read.
    Table { entry: String, table: String, reason: String },
    /// A parameter of the entry cannot be stated by a move.
    Param { entry: String, reason: String },
    UnknownOrderTarget {
        entry: String,
        after: String,
    },
    /// `after` names an entry in another phase.
    CrossPhaseOrder {
        entry: String,
        after: String,
    },
    OrderCycle {
        entries: Vec<String>,
    },
    /// Two adapters answer one port in one phase.
    DuplicateOffer(PortKey),
    /// The entry's code is not where its module's code is (a loaded entry in
    /// a native module, or the reverse).
    NoCode { entry: String },
    MixedExecutionDomains(ModuleKey),
}

/// The name an author writes for each port. A port with no name here is shown
/// by its key.
#[derive(bevy::prelude::Resource, Clone, Debug, Default)]
pub struct PortNames(pub BTreeMap<PortKey, String>);

impl PortNames {
    fn name(&self, port: &PortKey) -> String {
        self.0.get(port).cloned().unwrap_or_else(|| port.to_string())
    }
}

/// The list of a module entry that names ports of `role`.
fn list_of(role: PortRole) -> &'static str {
    match role {
        PortRole::Trigger => "trigger",
        PortRole::Observation => "reads",
        PortRole::Request => "requests",
    }
}

fn a_role(role: PortRole) -> &'static str {
    match role {
        PortRole::Trigger => "a trigger",
        PortRole::Observation => "an observation",
        PortRole::Request => "a request",
    }
}

impl Refusal {
    /// What is wrong and what to do, for the author of the module.
    pub fn text(&self, names: &PortNames) -> String {
        match self {
            Self::SelectedImplementation { module, implementation, found } => format!(
                "module {module}: selected {implementation:?} provides {found} implementations; \
                 select exactly one file that exports this key, or link the module and select Linked"
            ),
            Self::ApiVersion { module, built, host } => format!(
                "{module}: it was built for version {}.{} of the SDK, and this game has {}.{}. Build it again.",
                built.major, built.minor, host.major, host.minor
            ),
            Self::DuplicateModule(module) => format!("{module}: two modules have this name. Rename one."),
            Self::DuplicateEntry { module, entry } => format!("{module}: two entries are `{entry}`. Rename one."),
            Self::InvalidSchema { schema, reason } => format!("the state `{schema}` is not valid: {reason}"),
            Self::DuplicateSchema(schema) => format!("the state `{schema}` is declared two times. Rename one."),
            Self::ForeignSchema { module, schema } => format!(
                "{module}: the state `{schema}` belongs to another provider. A module declares state of its own provider, `{}`.",
                module.provider
            ),
            Self::UnsupportedPolicy { schema, policy } => format!("the state `{schema}` cannot be used so: {policy}"),
            Self::MissingPort { entry, port, role, phase, offered } => {
                let name = names.name(port);
                let phases: Vec<String> =
                    offered.iter().filter(|(own, _)| own == role).map(|(_, phase)| format!("`{}`", phase.0)).collect();
                if !phases.is_empty() {
                    return format!(
                        "{entry}: `{name}` is not offered in `{}`. It is offered in {}.",
                        phase.0,
                        phases.join(", ")
                    );
                }
                match offered.first() {
                    Some((own, _)) => format!(
                        "{entry}: `{name}` is {}. Put it in `{}`, not in `{}`.",
                        a_role(*own), list_of(*own), list_of(*role)
                    ),
                    None => format!(
                        "{entry}: no part of this game offers `{name}`. Its owner is a feature or a plugin that is off."
                    ),
                }
            }
            Self::UndeclaredState { entry, schema } => {
                format!("{entry}: it writes the state `{schema}`, which its module does not declare. Add it to `schemas`.")
            }
            Self::IdleKeepsUnwrittenState { entry, schema } => {
                format!("{entry}: it keeps the state `{schema}` when idle, and does not write it. Add it to `writes`.")
            }
            Self::Table { entry, table, reason } => format!("{entry}: the table `{table}` cannot be read: {reason}"),
            Self::Param { entry, reason } => format!("{entry}: {reason}"),
            Self::Query { entry, port, reason } => format!("{entry}: cannot prepare {port}: {reason}"),
            Self::Ask { entry, ask, reason } => format!("{entry}: the condition `{ask}` cannot be asked: {reason}"),
            Self::InvalidReplyEntry { entry, handler } => format!(
                "{entry}: the reply `{handler}` is not an entry of this module on the trigger `{}` in `{}`.",
                names.name(&<ambition_extension_sdk::action::ActionResultPort as ambition_extension_sdk::Port>::KEY),
                ambition_extension_sdk::phases::ACTOR_THINK.0
            ),
            Self::UnknownOrderTarget { entry, after } => {
                format!("{entry}: it runs after `{after}`, and there is no such entry. Write `provider::module/entry`.")
            }
            Self::CrossPhaseOrder { entry, after } => {
                format!("{entry}: it runs after `{after}`, which is in another phase. `after` orders one phase only.")
            }
            Self::OrderCycle { entries } => format!("these entries wait for each other: {}", entries.join(", ")),
            Self::DuplicateOffer(port) => {
                format!("two parts of this game answer `{}` in one phase. Install it one time.", names.name(port))
            }
            Self::NoCode { entry } => format!("{entry}: its code is not where the code of its module is."),
            Self::MixedExecutionDomains(module) => {
                format!("{module}: a module has camera entries or simulation entries, not both. Make two modules.")
            }
        }
    }

    /// `refusals`, one on each line.
    pub(crate) fn lines(refusals: &[Self], names: &PortNames) -> String {
        refusals.iter().map(|refusal| format!("  - {}", refusal.text(names))).collect::<Vec<_>>().join("\n")
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text(&PortNames::default()))
    }
}

/// One admitted entry.
#[derive(Clone, Debug)]
pub struct AdmittedEntry {
    pub module_identity: u64,
    pub module: ModuleKey,
    /// `provider::module/entry`.
    pub path: String,
    pub descriptor: EntryDescriptor,
    /// The entry's conditions, prepared by the App that runs it.
    pub asks: Vec<crate::PreparedAsk>,
    pub(crate) queries: Vec<(PortKey, std::sync::Arc<dyn std::any::Any + Send + Sync>)>,
    pub runner: EntryRunner,
}

/// Resolve a reply entry owned by the submitting module, in its declared phase.
pub fn reply_entry<'a, P: ambition_extension_sdk::Port>(
    admitted: &'a Admitted,
    source: &str,
    path: &str,
    phase: &Phase,
) -> Option<&'a AdmittedEntry> {
    let source = admitted.entry_named(source)?;
    admitted.entries_named(path).find(|entry| reply_matches::<P>(entry, source, phase))
}

fn reply_entry_in<'a, P: ambition_extension_sdk::Port>(entries: &'a [AdmittedEntry],
    source: &str, path: &str, phase: &Phase) -> Option<&'a AdmittedEntry> {
    let source = entries.iter().find(|entry| entry.path == source)?;
    entries.iter().find(|entry| entry.path == path && reply_matches::<P>(entry, source, phase))
}

fn reply_matches<P: ambition_extension_sdk::Port>(
    entry: &AdmittedEntry,
    source: &AdmittedEntry,
    phase: &Phase,
) -> bool {
    entry.module == source.module
        && entry.descriptor.phase == *phase
        && entry.descriptor.trigger.port == P::KEY
}

/// One admitted schema with its shape digest.
#[derive(Clone, Debug)]
pub struct AdmittedSchema {
    pub schema: StateSchema,
    pub shape: u64,
}

/// The sealed result of admission.
#[derive(Debug, Default)]
pub struct Admitted {
    /// Entries in serial execution order: dependency order, and declaration
    /// order where no dependency decides.
    pub entries: Vec<AdmittedEntry>,
    pub schemas: BTreeMap<SchemaKey, AdmittedSchema>,
    /// The offers this admission was sealed against.
    pub offers: Vec<PortOffer>,
    /// The identity of the admitted set: every module's descriptor digest and
    /// every offer. A changed composition gives a different digest.
    pub digest: u64,
    /// Modules replaced by an explicit replacement, as `replaced -> by`.
    pub replaced: Vec<String>,
    /// The dispatch relations of `entries`, prepared on first use and
    /// shared by every clone of the admitted `Arc`.
    dispatch: std::sync::OnceLock<PreparedDispatch>,
}

/// The dispatch relations of an admitted set, prepared once (E3): each
/// phase's entries in serial order, the entries bound to each trigger, and
/// the entries for each addressed path. Each admission prepares its own.
#[derive(Clone, Debug, Default)]
pub struct PreparedDispatch {
    phases: HashMap<Phase, PhaseDispatch>,
    by_path: HashMap<String, PathEntries>,
    /// The selectors bound on each port in any phase, each one time, in serial
    /// order.
    by_port: HashMap<PortKey, Vec<ambition_extension_sdk::Name>>,
}

/// The selectors that admitted entries bind on one port, in serial order.
#[derive(Clone, Copy, Debug, Default)]
pub struct BoundSelectors<'a>(&'a [ambition_extension_sdk::Name]);

impl<'a> BoundSelectors<'a> {
    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }

    pub fn contains(self, selector: &str) -> bool {
        self.0.iter().any(|bound| bound == selector)
    }

    pub fn iter(self) -> impl Iterator<Item = &'a str> {
        self.0.iter().map(|bound| bound.as_ref())
    }
}

#[derive(Clone, Debug)]
struct PathEntries {
    first: usize,
    others: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
struct PhaseDispatch {
    /// Indexes into `Admitted::entries`, in serial order.
    entries: Vec<usize>,
    /// The phase's entries bound to each trigger port and selector.
    by_trigger: HashMap<PortKey, HashMap<ambition_extension_sdk::Name, Vec<usize>>>,
}

impl PreparedDispatch {
    fn prepare(entries: &[AdmittedEntry]) -> Self {
        let mut phases: HashMap<Phase, PhaseDispatch> = HashMap::new();
        let mut by_path: HashMap<String, PathEntries> = HashMap::with_capacity(entries.len());
        let mut by_port: HashMap<PortKey, Vec<ambition_extension_sdk::Name>> = HashMap::new();
        for (index, entry) in entries.iter().enumerate() {
            let phase = phases.entry(entry.descriptor.phase.clone()).or_default();
            phase.entries.push(index);
            let trigger = &entry.descriptor.trigger;
            phase.by_trigger.entry(trigger.port.clone()).or_default().entry(trigger.selector.clone()).or_default().push(index);
            let bound = by_port.entry(trigger.port.clone()).or_default();
            if !bound.contains(&trigger.selector) {
                bound.push(trigger.selector.clone());
            }
            by_path.entry(entry.path.clone())
                .and_modify(|indexes| indexes.others.push(index))
                .or_insert(PathEntries { first: index, others: Vec::new() });
        }
        Self { phases, by_path, by_port }
    }

    fn indexes_at(&self, path: &str) -> impl Iterator<Item = usize> + '_ {
        self.by_path.get(path).into_iter().flat_map(|entries| {
            std::iter::once(entries.first).chain(entries.others.iter().copied())
        })
    }

    /// The entries of `phase`, as indexes into `Admitted::entries` in serial
    /// order.
    pub fn entries_of(&self, phase: &Phase) -> &[usize] {
        self.phases.get(phase).map_or(&[], |phase| &phase.entries)
    }

    /// The entries of `phase` bound to `port` and `selector`.
    pub fn bound_to(&self, phase: &Phase, port: &PortKey, selector: &str) -> &[usize] {
        self.phases
            .get(phase)
            .and_then(|phase| phase.by_trigger.get(port))
            .and_then(|selectors| selectors.get(selector))
            .map_or(&[], Vec::as_slice)
    }

    /// The selectors some entry of `phase` binds on `port`: what that
    /// trigger can execute in this admission.
    pub fn selectors_of<'a>(&'a self, phase: &Phase, port: &PortKey) -> impl Iterator<Item = &'a str> + 'a {
        self.phases
            .get(phase)
            .and_then(|phase| phase.by_trigger.get(port))
            .into_iter()
            .flat_map(|selectors| selectors.keys().map(|selector| selector.as_ref()))
    }
}

/// A deep copy re-prepares its dispatch: its `entries` are public and may be
/// edited, which would leave a copied dispatch indexing the old list. Sharing
/// goes through the `Arc`, which this does not touch.
impl Clone for Admitted {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
            schemas: self.schemas.clone(),
            offers: self.offers.clone(),
            digest: self.digest,
            replaced: self.replaced.clone(),
            dispatch: Default::default(),
        }
    }
}

impl Admitted {
    /// The prepared dispatch relations of [`Self::entries`].
    pub fn dispatch(&self) -> &PreparedDispatch {
        self.dispatch.get_or_init(|| PreparedDispatch::prepare(&self.entries))
    }

    fn entries_named(&self, path: &str) -> impl Iterator<Item = &AdmittedEntry> + '_ {
        self.dispatch().indexes_at(path).map(|index| &self.entries[index])
    }

    /// The first entry at this path in admitted order.
    pub fn entry_named(&self, path: &str) -> Option<&AdmittedEntry> {
        self.entries_named(path).next()
    }

    pub(crate) fn addressed_indexes<'a>(
        &'a self,
        path: &str,
        phase: &'a Phase,
        port: &'a PortKey,
        selector: Option<&'a str>,
    ) -> impl Iterator<Item = usize> + 'a {
        self.dispatch().indexes_at(path).filter(move |&index| {
            let descriptor = &self.entries[index].descriptor;
            descriptor.phase == *phase && descriptor.trigger.port == *port
                && selector.is_none_or(|selector| descriptor.trigger.selector == selector)
        })
    }

    /// The first entry at this path that can receive this trigger.
    /// Pass no selector when the entry supplies it.
    pub fn addressed_entry(
        &self,
        path: &str,
        phase: &Phase,
        port: &PortKey,
        selector: Option<&str>,
    ) -> Option<&AdmittedEntry> {
        self.addressed_indexes(path, phase, port, selector).next().map(|index| &self.entries[index])
    }

    /// True when some admitted entry is bound to this trigger and selector.
    /// A trigger adapter asks this so it does not build values nobody reads.
    pub fn wants(&self, port: &PortKey, selector: &str) -> bool {
        self.bound_on(port).contains(selector)
    }

    /// The selectors that some entry binds on `port`, in any phase: whose
    /// triggers an adapter must queue.
    pub fn bound_on(&self, port: &PortKey) -> BoundSelectors<'_> {
        BoundSelectors(self.dispatch().by_port.get(port).map_or(&[], Vec::as_slice))
    }

    pub fn entries_in<'a>(&'a self, phase: &'a Phase) -> impl Iterator<Item = &'a AdmittedEntry> + 'a {
        self.entries
            .iter()
            .filter(move |e| e.descriptor.phase == *phase)
    }
}

/// Admit `modules` against `offers`, in a composition with no save road. All
/// refusals are reported, not only the first.
pub fn admit(
    host_api: ApiVersion,
    offers: &[PortOffer],
    declared: &[DeclaredModule],
) -> Result<Admitted, Vec<Refusal>> {
    admit_with_roads(host_api, offers, &BTreeSet::new(), declared)
}

/// [`admit`] in a composition that installs the save roads `roads`.
pub fn admit_with_roads(
    host_api: ApiVersion,
    offers: &[PortOffer],
    roads: &BTreeSet<SaveRoad>,
    declared: &[DeclaredModule],
) -> Result<Admitted, Vec<Refusal>> {
    admit_selected(host_api, offers, roads, declared, &ModuleSelections::default())
}

/// Admit with explicit implementation choices. Unselected keys use the
/// declarations' replacement rules. Each selected implementation must exist.
pub fn admit_selected(
    host_api: ApiVersion,
    offers: &[PortOffer],
    roads: &BTreeSet<SaveRoad>,
    declared: &[DeclaredModule],
    selections: &ModuleSelections,
) -> Result<Admitted, Vec<Refusal>> {
    let mut refusals = Vec::new();
    let (declared, replaced) = resolve_replacements(declared, selections, &mut refusals);
    let mut schemas: BTreeMap<SchemaKey, AdmittedSchema> = BTreeMap::new();
    let mut entries: Vec<AdmittedEntry> = Vec::new();
    let mut seen_modules: Vec<&ModuleKey> = Vec::new();

    for (i, offer) in offers.iter().enumerate() {
        if offers[..i]
            .iter()
            .any(|o| o.key == offer.key && o.phase == offer.phase)
        {
            refusals.push(Refusal::DuplicateOffer(offer.key.clone()));
        }
    }

    for declared_module in &declared {
        let module = &declared_module.descriptor;
        if seen_modules.contains(&&module.key) {
            refusals.push(Refusal::DuplicateModule(module.key.clone()));
            continue;
        }
        seen_modules.push(&module.key);

        if module.api.major != host_api.major || module.api.minor > host_api.minor {
            refusals.push(Refusal::ApiVersion {
                module: module.key.clone(),
                built: module.api,
                host: host_api,
            });
            continue;
        }

        if module.entries.iter().any(|entry| entry.phase == ambition_extension_sdk::phases::CAMERA_POLICY)
            && module.entries.iter().any(|entry| entry.phase != ambition_extension_sdk::phases::CAMERA_POLICY) {
            refusals.push(Refusal::MixedExecutionDomains(module.key.clone()));
            continue;
        }
        for schema in &module.schemas {
            if let Some(refusal) = schema_refusal(module, schema, roads) {
                refusals.push(refusal);
                continue;
            }
            if schemas.contains_key(&schema.key) {
                refusals.push(Refusal::DuplicateSchema(schema.key.clone()));
                continue;
            }
            schemas.insert(
                schema.key.clone(),
                AdmittedSchema {
                    schema: schema.clone(),
                    shape: schema.shape_digest(),
                },
            );
        }

        let mut entry_keys: Vec<&str> = Vec::new();
        for entry in &module.entries {
            let path = module.entry_path(entry);
            if entry_keys.contains(&entry.key.as_ref()) {
                refusals.push(Refusal::DuplicateEntry {
                    module: module.key.clone(),
                    entry: path,
                });
                continue;
            }
            entry_keys.push(&entry.key);
            let mut descriptor = entry.clone();
            if descriptor.requests == [EntryDescriptor::PHASE_REQUESTS] {
                descriptor.requests = offers.iter()
                    .filter(|offer| offer.role == PortRole::Request && offer.phase == entry.phase)
                    .map(|offer| offer.key.clone()).collect();
            }
            refusals.extend(entry_port_refusals(&path, &descriptor, offers));
            for (n, param) in entry.params.iter().enumerate() {
                let twice = entry.params[..n].iter().any(|earlier| earlier.name == param.name);
                let wrong = param.validate().err().or_else(|| twice.then(|| format!("two parameters are `{}`", param.name)));
                refusals.extend(wrong.map(|reason| Refusal::Param { entry: path.clone(), reason }));
            }
            for key in &entry.writes {
                if let Some(schema) = module.schemas.iter().find(|s| s.key == *key) {
                    let view = entry.phase == ambition_extension_sdk::phases::CAMERA_POLICY;
                    if view != (schema.attachment == Attachment::View) {
                        refusals.push(Refusal::UnsupportedPolicy { schema: key.clone(), policy: "state clock domain differs from entry clock domain".into() });
                    }
                }
                if !module.schemas.iter().any(|s| s.key == *key) {
                    refusals.push(Refusal::UndeclaredState {
                        entry: path.clone(),
                        schema: key.clone(),
                    });
                }
            }
            if let ambition_extension_sdk::IdlePolicy::ResetStateExcept(keep) = &entry.on_idle {
                for key in keep.iter().filter(|key| !entry.writes.contains(key)) {
                    refusals.push(Refusal::IdleKeepsUnwrittenState {
                        entry: path.clone(),
                        schema: key.clone(),
                    });
                }
            }
            let runner = match (&declared_module.code, entry.run) {
                (ModuleCode::Native, EntryCode::Native(run)) => EntryRunner::Native(run),
                (ModuleCode::Loaded { backend, module, .. }, EntryCode::Loaded { index }) => {
                    EntryRunner::Loaded {
                        backend: backend.clone(),
                        module: *module,
                        entry: index,
                    }
                }
                _ => {
                    refusals.push(Refusal::NoCode { entry: path });
                    continue;
                }
            };
            entries.push(AdmittedEntry {
                module_identity: module.identity_digest(),
                module: module.key.clone(),
                path,
                descriptor,
                asks: Vec::new(),
                queries: Vec::new(),
                runner,
            });
        }
    }

    for entry in &entries {
        for handler in &entry.descriptor.replies {
            if reply_entry_in::<ambition_extension_sdk::action::ActionResultPort>(
                &entries, &entry.path, handler, &ambition_extension_sdk::phases::ACTOR_THINK).is_none() {
                refusals.push(Refusal::InvalidReplyEntry {entry: entry.path.clone(), handler: handler.to_string()});
            }
        }
    }

    let ordered = match order_entries(&entries) {
        Ok(order) => order,
        Err(mut order_refusals) => {
            refusals.append(&mut order_refusals);
            Vec::new()
        }
    };

    if !refusals.is_empty() {
        return Err(refusals);
    }

    let mut d = Digest::new();
    d.u16(host_api.major).u16(host_api.minor);
    let simulation: Vec<_> = declared.iter().filter(|module| !module.descriptor.is_presentation()).collect();
    d.u32(simulation.len() as u32);
    for module in simulation { d.u64(module.descriptor.identity_digest()); }
    let simulation: Vec<_> = offers.iter().filter(|offer| offer.phase != ambition_extension_sdk::phases::CAMERA_POLICY).collect();
    d.u32(simulation.len() as u32);
    for offer in simulation {
        d.str(&offer.key.name)
            .u16(offer.key.version)
            .u8(role_code(offer.role))
            .str(&offer.phase.0);
    }

    Ok(Admitted {
        entries: ordered.into_iter().map(|i| entries[i].clone()).collect(),
        schemas,
        offers: offers.to_vec(),
        digest: d.finish(),
        replaced,
        dispatch: Default::default(),
    })
}

/// Apply explicit replacements: where several modules share a key and
/// exactly one says `replaces`, that one stays. Every other shared key stays
/// a duplicate for the main loop to refuse.
pub(crate) fn resolve_replacements(
    declared: &[DeclaredModule],
    selections: &ModuleSelections,
    refusals: &mut Vec<Refusal>,
) -> (Vec<DeclaredModule>, Vec<String>) {
    let mut kept: Vec<DeclaredModule> = Vec::new();
    let mut replaced = Vec::new();
    let mut selected = BTreeSet::new();
    for module in declared {
        let key = &module.descriptor.key;
        let same: Vec<&DeclaredModule> = declared.iter().filter(|m| m.descriptor.key == *key).collect();
        if let Some(choice) = selections.0.get(key) {
            if !selected.insert(key.clone()) {
                continue;
            }
            let chosen: Vec<_> = same.iter().filter(|module| match (&module.code, choice) {
                (ModuleCode::Native, ModuleImplementation::Linked) => true,
                (ModuleCode::Loaded { artifact, .. }, ModuleImplementation::Artifact(path)) => artifact == path,
                _ => false,
            }).collect();
            if chosen.len() != 1 {
                refusals.push(Refusal::SelectedImplementation {
                    module: key.clone(), implementation: choice.clone(), found: chosen.len(),
                });
            } else {
                if same.len() > 1 {
                    replaced.push(format!("{key}: project selected {choice:?}"));
                }
                // Keep the key's first place when its implementation changes.
                kept.push((**chosen[0]).clone());
            }
            continue;
        }
        let replacers = same.iter().filter(|m| m.replaces).count();
        if same.len() == 1 || replacers == 0 {
            kept.push(module.clone());
        } else if replacers > 1 {
            if !refusals.contains(&Refusal::DuplicateModule(key.clone())) {
                refusals.push(Refusal::DuplicateModule(key.clone()));
            }
        } else if module.replaces {
            replaced.push(format!(
                "{key}: {:?} -> {:?}",
                same.iter().find(|m| !m.replaces).map(|m| &m.descriptor.code),
                module.descriptor.code
            ));
            kept.push(module.clone());
        }
    }
    for (key, choice) in &selections.0 {
        if !selected.contains(key) {
            refusals.push(Refusal::SelectedImplementation {
                module: key.clone(), implementation: choice.clone(), found: 0,
            });
        }
    }
    (kept, replaced)
}

fn role_code(role: PortRole) -> u8 {
    match role {
        PortRole::Trigger => 1,
        PortRole::Observation => 2,
        PortRole::Request => 3,
    }
}

fn schema_refusal(module: &ModuleDescriptor, schema: &StateSchema, roads: &BTreeSet<SaveRoad>) -> Option<Refusal> {
    if let Err(reason) = schema.validate() {
        return Some(Refusal::InvalidSchema {
            schema: schema.key.clone(),
            reason: format!("{reason:?}"),
        });
    }
    if schema.key.provider != module.key.provider {
        return Some(Refusal::ForeignSchema {
            module: module.key.clone(),
            schema: schema.key.clone(),
        });
    }
    // Body- and session-attached transient state have a host store and a
    // retirement road (`store`). A saved record needs the road that keeps it,
    // installed by this composition; without it the module is refused, never
    // silently downgraded to transient.
    let road = SaveRoad::of(schema.attachment, schema.save);
    if schema.save != SaveEligibility::Transient && !road.is_some_and(|road| roads.contains(&road)) {
        return Some(Refusal::UnsupportedPolicy {
            schema: schema.key.clone(),
            policy: format!(
                "save {:?} of a {:?} record: this composition installs no save road for it",
                schema.save, schema.attachment
            ),
        });
    }
    None
}

fn entry_port_refusals(path: &str, entry: &EntryDescriptor, offers: &[PortOffer]) -> Vec<Refusal> {
    let mut needs: Vec<(&PortKey, PortRole)> = vec![(&entry.trigger.port, PortRole::Trigger)];
    needs.extend(entry.reads.iter().map(|p| (p, PortRole::Observation)));
    needs.extend(entry.requests.iter().map(|p| (p, PortRole::Request)));
    needs
        .into_iter()
        .filter(|(port, role)| {
            !offers
                .iter()
                .any(|o| o.key == **port && o.role == *role && o.phase == entry.phase)
        })
        .map(|(port, role)| Refusal::MissingPort {
            entry: path.to_owned(),
            port: port.clone(),
            role,
            phase: entry.phase.clone(),
            offered: offers.iter().filter(|o| o.key == *port).map(|o| (o.role, o.phase.clone())).collect(),
        })
        .collect()
}

/// Kahn's algorithm. Among ready entries, the earliest declared runs first, so
/// the order depends only on the descriptors.
fn order_entries(entries: &[AdmittedEntry]) -> Result<Vec<usize>, Vec<Refusal>> {
    let index: HashMap<&str, usize> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| (e.path.as_str(), i))
        .collect();
    let mut refusals = Vec::new();
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); entries.len()];
    for (i, entry) in entries.iter().enumerate() {
        for after in &entry.descriptor.after {
            match index.get(after.as_ref()) {
                None => refusals.push(Refusal::UnknownOrderTarget {
                    entry: entry.path.clone(),
                    after: after.to_string(),
                }),
                Some(&j) if entries[j].descriptor.phase != entry.descriptor.phase => {
                    refusals.push(Refusal::CrossPhaseOrder {
                        entry: entry.path.clone(),
                        after: after.to_string(),
                    })
                }
                Some(&j) => preds[i].push(j),
            }
        }
    }
    if !refusals.is_empty() {
        return Err(refusals);
    }
    let mut done = vec![false; entries.len()];
    let mut order = Vec::with_capacity(entries.len());
    while order.len() < entries.len() {
        let next = (0..entries.len()).find(|&i| !done[i] && preds[i].iter().all(|&p| done[p]));
        match next {
            Some(i) => {
                done[i] = true;
                order.push(i);
            }
            None => {
                let entries = (0..entries.len())
                    .filter(|&i| !done[i])
                    .map(|i| entries[i].path.clone())
                    .collect();
                return Err(vec![Refusal::OrderCycle { entries }]);
            }
        }
    }
    Ok(order)
}
