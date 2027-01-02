//! Serial invocation: triggers in, staged state and requests out.
//!
//! For one phase, in one tick:
//!
//! 1. `ExtensionSet::Collect(phase)` — trigger adapters queue
//!    [`PendingInvocation`]s with a read-cut value for each scope.
//! 2. `ExtensionSet::Deliver(phase)` reserves addressed invocations from
//!    the collected domain journals.
//! 3. `ExtensionSet::Invoke(phase)` — [`run_phase`] calls each admitted entry,
//!    in admitted order, for each queued trigger it is bound to, in queue
//!    order. It checks the staged output and commits it, or discards all of
//!    it on a fault.
//! 4. `ExtensionSet::Settle(phase)` settles costs before requests apply.
//! 5. `ExtensionSet::Lower(phase)` — request adapters drain
//!    [`ExtensionOutbox`] and give each request to the owning domain.
//! 6. `ExtensionSet::Retire(phase)` removes sources after request lowering.
//!
//! The queue and the outbox are empty at the end of the phase. They hold no
//! state from one tick to the next, so they are not rollback state.

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ambition_extension_sdk::ask::AnswersPort;
use ambition_extension_sdk::abi::{self, InvocationInput, InvocationOutput};
use ambition_extension_sdk::invoke::{HostParts, Observation, OwnedPayload, Payload};
use ambition_extension_sdk::{
    encode_erased, DecodeFn, EncodeFn, Fault, IdlePolicy, Invocation, Name, Phase, Port, PortKey,
    Record, SchemaKey,
};
use ambition_time::SimTick;
use bevy::prelude::*;

use crate::admission::{Admitted, AdmittedEntry, EntryRunner};
use crate::store::{BodyRecords, RecordSet, SessionRecords, StoredRecord};
use ambition_extension_sdk::Attachment;
use crate::AdmittedExtensions;

pub use ambition_extension_sdk::action::DeliveryEvent as InvocationEvent;

/// A receipt stays inside one phase. It is not guest data or snapshot state.
#[derive(Clone, Copy)]
pub struct InvocationReceipt {
    pub sequence: u64,
    pub notify: fn(&mut World, Entity, u64, InvocationEvent),
}

/// The native subject and the private record owner of one invocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvocationScope {
    pub subject: Entity,
    pub state: Entity,
}

impl From<Entity> for InvocationScope {
    fn from(entity: Entity) -> Self { Self { subject: entity, state: entity } }
}

/// One queued trigger.
pub struct PendingInvocation {
    pub phase: Phase,
    /// A directed reply names one admitted entry. Ordinary triggers broadcast.
    pub entry: Option<Name>,
    pub port: PortKey,
    pub selector: Name,
    pub scope: InvocationScope,
    pub occurrence: Option<u32>,
    pub value: Box<dyn Any + Send + Sync>,
    /// Encodes `value` for a loaded module.
    pub encode: EncodeFn,
    /// The trigger's domain says nothing is happening for this scope this
    /// tick. An entry with `IdlePolicy::ResetState` is not called.
    pub idle: bool,
    /// The interval this invocation's entry spends, when the trigger's owner
    /// states one (a move's sustained effect spends its move's action
    /// interval). `None` runs the entry on the shared clock at its scope's
    /// pace ([`ScopePace`]).
    pub interval: Option<f32>,
    receipt: Option<InvocationReceipt>,
}

impl PendingInvocation {
    fn notify(&self, world: &mut World, event: InvocationEvent) {
        if let Some(receipt) = self.receipt {
            (receipt.notify)(world, self.scope.state, receipt.sequence, event);
        }
    }
}

/// The triggers queued in this phase.
#[derive(Resource, Default)]
pub struct ExtensionInvocations {
    pending: Vec<PendingInvocation>,
}

impl ExtensionInvocations {
    /// Queue a trigger of port `P` for one scope. Only the adapter that
    /// installed `P` calls this. `idle` is the port's own statement that
    /// nothing is happening for this scope this tick (its card defines it).
    pub fn trigger<P: Port>(
        &mut self,
        phase: &Phase,
        selector: impl Into<Name>,
        scope: impl Into<InvocationScope>,
        occurrence: Option<u32>,
        idle: bool,
        value: P::Value,
    ) {
        self.pending.push(PendingInvocation {
            phase: phase.clone(),
            entry: None,
            port: P::KEY,
            selector: selector.into(),
            scope: scope.into(),
            occurrence,
            value: Box::new(value),
            encode: encode_erased::<P>,
            idle,
            interval: None,
            receipt: None,
        });
    }

    /// [`Self::trigger`], with the interval the entry spends stated by the
    /// trigger's owner. `None` is the ordinary pace.
    #[allow(clippy::too_many_arguments)]
    pub fn trigger_over<P: Port>(
        &mut self,
        phase: &Phase,
        selector: impl Into<Name>,
        scope: impl Into<InvocationScope>,
        occurrence: Option<u32>,
        idle: bool,
        interval: Option<f32>,
        value: P::Value,
    ) {
        self.trigger::<P>(phase, selector, scope, occurrence, idle, value);
        self.pending.last_mut().expect("just queued").interval = interval;
    }

    /// Deliver a domain reply to one entry. Other entries with the same
    /// trigger selector do not receive it.
    pub fn trigger_entry<P: Port>(
        &mut self, phase: &Phase, entry: impl Into<Name>, selector: impl Into<Name>,
        scope: impl Into<InvocationScope>, value: P::Value,
    ) {
        self.trigger::<P>(phase, selector, scope, None, false, value);
        self.pending.last_mut().unwrap().entry = Some(entry.into());
    }

    /// Settle delivery after this directed entry commits or fails.
    pub fn trigger_entry_with_receipt<P: Port>(
        &mut self, phase: &Phase, entry: impl Into<Name>, selector: impl Into<Name>,
        scope: impl Into<InvocationScope>, value: P::Value, receipt: InvocationReceipt,
    ) {
        self.trigger_entry::<P>(phase, entry, selector, scope, value);
        self.pending.last_mut().unwrap().receipt = Some(receipt);
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

/// One invocation of one entry, as the host ran it. Every request the
/// invocation submitted carries it, so a domain that refuses one of them can
/// refuse the rest ([`ExtensionOutbox::refuse_invocation`]). Ids rise in the
/// order the host ran the invocations: entry order, then queue order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InvocationId(pub u64);

/// A request that passed the host's checks. It is SUBMITTED; the domain that
/// owns the port decides if it is APPLIED.
pub struct Submitted<T> {
    /// The native object that supplies facts and receives domain actions.
    pub scope: Entity,
    /// The private owner of records, correlated replies and delivery receipts.
    pub state_scope: Entity,
    /// The invocation that submitted it.
    pub invocation: InvocationId,
    /// The move use that asked for the invocation. The host sets it; the
    /// module cannot.
    pub occurrence: Option<u32>,
    /// `provider::module/entry`, for diagnostics.
    pub entry: Arc<str>,
    pub value: T,
}

struct OutboxItem {
    port: PortKey,
    /// The phase whose invocation submitted it: only that phase's adapter
    /// lowers it.
    phase: Phase,
    scope: Entity,
    state_scope: Entity,
    invocation: InvocationId,
    occurrence: Option<u32>,
    entry: Arc<str>,
    value: Box<dyn Any + Send + Sync>,
}

/// Submitted requests waiting for their domain adapters.
#[derive(Resource, Default)]
pub struct ExtensionOutbox {
    items: Vec<OutboxItem>,
    refused: Vec<OutboxItem>,
    /// The id the next invocation gets.
    next_invocation: u64,
}

impl ExtensionOutbox {
    /// Read submitted requests before their domain adapter consumes them.
    /// Order is submission order for this port and phase. This view does not
    /// accept, refuse, or remove a request.
    pub fn submitted<'a, P: Port>(&'a self, phase: &'a Phase) -> impl Iterator<Item = Submitted<&'a P::Value>> + 'a {
        self.items.iter().filter_map(move |item| {
            if item.port != P::KEY || item.phase != *phase { return None; }
            Some(Submitted {
                scope: item.scope, state_scope: item.state_scope, invocation: item.invocation, occurrence: item.occurrence,
                entry: item.entry.clone(),
                value: item.value.downcast_ref::<P::Value>().expect("the port's value type is unique"),
            })
        })
    }

    /// Whether an invocation of `phase` submitted a request still waiting
    /// here. It depends only on this tick's invocations, so a rollback that
    /// replays the tick answers it the same.
    pub fn holds_phase(&self, phase: &Phase) -> bool {
        self.items.iter().any(|item| item.phase == *phase)
    }

    /// Remove and return every request of port `P` that an invocation of
    /// `phase` submitted, in submit order.
    ///
    /// ⛔ THE PHASE IS PART OF THE ADDRESS. A port offered in two phases has an
    /// adapter in each. Nothing orders one phase's adapter against the other
    /// phase's invocations, so a drain by port alone could take the other
    /// phase's requests and lower them with this phase's rules, or drop them.
    /// Measured 2026-10-10 in a harness that left its phases unordered: the
    /// `technique_execution` held-box adapter took the `boss_conduct` shocks.
    pub fn drain<P: Port>(&mut self, phase: &Phase) -> Vec<Submitted<P::Value>> {
        let mut out = Vec::new();
        let mut keep = Vec::with_capacity(self.items.len());
        for item in self.items.drain(..) {
            if item.port != P::KEY || item.phase != *phase {
                keep.push(item);
                continue;
            }
            match item.value.downcast::<P::Value>() {
                Ok(value) => out.push(Submitted {
                    scope: item.scope,
                    state_scope: item.state_scope,
                    invocation: item.invocation,
                    occurrence: item.occurrence,
                    entry: item.entry,
                    value: *value,
                }),
                // The SDK boxes `P::Value` under `P::KEY`, so a key with
                // another type is two ports claiming one key.
                Err(_) => panic!("two port types use the key {}", P::KEY),
            }
        }
        self.items = keep;
        out
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.refused.is_empty()
    }

    /// Refuse every request of one invocation before native lowering.
    /// Correlated requests remain here until the host records their outcome.
    /// Returns the number of refused requests.
    pub fn refuse_invocation(&mut self, invocation: InvocationId) -> usize {
        let before = self.refused.len();
        let mut keep = Vec::with_capacity(self.items.len());
        for item in self.items.drain(..) {
            if item.invocation == invocation { self.refused.push(item); }
            else { keep.push(item); }
        }
        self.items = keep;
        self.refused.len() - before
    }
}

/// The phase a request adapter lowers for. A port offered in two phases has
/// one adapter system for each, generic over its phase marker: two named
/// systems, not one system registered twice, and each drains only its own
/// phase's requests ([`ExtensionOutbox::drain`]).
pub trait LowersIn: Send + Sync + 'static {
    const PHASE: Phase;
}

/// The marker of `technique_execution`. See [`LowersIn`].
pub struct InTechniqueExecution;
/// The marker of `wielded_use`. See [`LowersIn`].
pub struct InWieldedUse;
/// The marker of `module_entity_tick`. See [`LowersIn`].
pub struct InModuleEntityTick;
/// The marker of `boss_conduct`. See [`LowersIn`].
pub struct InBossConduct;
/// The marker of `actor_think`. See [`LowersIn`].
pub struct InActorThink;
/// The marker of `body_contact`. See [`LowersIn`].
pub struct InBodyContact;
/// The marker of `hit_reaction`. See [`LowersIn`].
pub struct InHitReaction;

impl LowersIn for InTechniqueExecution {
    const PHASE: Phase = ambition_extension_sdk::phases::TECHNIQUE_EXECUTION;
}
impl LowersIn for InWieldedUse {
    const PHASE: Phase = ambition_extension_sdk::phases::WIELDED_USE;
}
impl LowersIn for InModuleEntityTick {
    const PHASE: Phase = ambition_extension_sdk::phases::MODULE_ENTITY_TICK;
}
impl LowersIn for InBossConduct {
    const PHASE: Phase = ambition_extension_sdk::phases::BOSS_CONDUCT;
}
impl LowersIn for InActorThink {
    const PHASE: Phase = ambition_extension_sdk::phases::ACTOR_THINK;
}
impl LowersIn for InBodyContact {
    const PHASE: Phase = ambition_extension_sdk::phases::BODY_CONTACT;
}
impl LowersIn for InHitReaction {
    const PHASE: Phase = ambition_extension_sdk::phases::HIT_REACTION;
}

/// Install `$adapter::<L>` as the submitted-request adapter of `$port`,
/// owned by `$owner`, in the phase of each [`LowersIn`] marker `L`: one
/// generic adapter for every body phase, written once.
#[macro_export]
macro_rules! install_submitted_request_in_body_phases {
    ($app:expr, $port:ty, $owner:expr, $adapter:ident) => {
        $crate::install_submitted_request_in_body_phases!(@each $app, $port, $owner, $adapter;
            InActorThink, InTechniqueExecution, InWieldedUse, InBossConduct,
            InModuleEntityTick, InBodyContact, InHitReaction)
    };
    (@each $app:expr, $port:ty, $owner:expr, $adapter:ident; $($marker:ident),*) => {{
        use $crate::ExtensionAppExt as _;
        $($app.install_extension_submitted_request::<$port, _>(
            <$crate::$marker as $crate::LowersIn>::PHASE,
            $owner,
            $adapter::<$crate::$marker>,
        );)*
    }};
}

/// A recorded fault. Diagnostic only: it is not rollback state.
#[derive(Clone, Debug)]
pub struct FaultRecord {
    pub tick: u64,
    pub entry: Arc<str>,
    pub scope: Entity,
    pub receipt_sequence: Option<u64>,
    pub fault: Fault,
}

/// The faults of this App, each counted on the first execution of its tick:
/// a rollback that replays a tick does not count its faults again.
/// `recent` keeps the last [`ExtensionFaults::RECENT`] records.
///
/// A first execution can run on a predicted input. So under netplay `total`
/// counts the faults of what ran first, not of the confirmed timeline.
#[derive(Resource, Default, Debug)]
pub struct ExtensionFaults {
    pub total: u64,
    pub recent: Vec<FaultRecord>,
}

impl ExtensionFaults {
    pub const RECENT: usize = 32;

    fn record(&mut self, record: FaultRecord) {
        self.total += 1;
        if self.recent.len() == Self::RECENT {
            self.recent.remove(0);
        }
        self.recent.push(record);
    }
}

/// The current entry and its trigger at the host's read cut.
#[derive(Clone, Copy)]
pub struct ObservationContext<'a> {
    pub scope: Entity,
    pub state_scope: Entity,
    pub entry: &'a str,
    pub(crate) admitted: &'a crate::AdmittedEntry,
    invocation: &'a PendingInvocation,
}

impl ObservationContext<'_> {
    /// Read a trigger only when its port and native value type match.
    pub fn trigger<P: Port>(&self) -> Option<&P::Value> {
        (self.invocation.port == P::KEY)
            .then(|| self.invocation.value.downcast_ref())
            .flatten()
    }
}

/// A domain projects one observation for this invocation's read cut.
pub type Supplier =
    Arc<dyn Fn(&World, ObservationContext<'_>) -> Option<Box<dyn Any + Send + Sync>> + Send + Sync>;

pub type ViewSupplier =
    Arc<dyn Fn(&World, Entity) -> Option<Box<dyn Any + Send + Sync>> + Send + Sync>;

/// One frame's read cut. These projections retire with the view.
#[derive(Component, Default)]
pub struct ViewObservations(pub Vec<Observation>);

/// Collect native view observations before any view policy runs.
pub fn collect_view_observations(world: &mut World, views: &mut QueryState<Entity, With<ViewObservations>>) {
    let (Some(codecs), Some(admitted)) = (
        world.get_resource::<InstalledPortCodecs>(),
        world.get_resource::<crate::AdmittedExtensions>(),
    ) else {
        return;
    };
    let codecs = codecs.clone();
    let phase = ambition_extension_sdk::phases::CAMERA_POLICY;
    let required = admitted
        .0
        .entries_in(&phase)
        .flat_map(|entry| entry.descriptor.reads.iter().cloned())
        .collect::<std::collections::BTreeSet<_>>();
    let views = views.iter(world).collect::<Vec<_>>();
    let projections = views
        .into_iter()
        .map(|view| {
            let values = required
                .iter()
                .filter_map(|port| {
                    let (supplier, _) = codecs.view_suppliers.get(port)?;
                    supplier(world, view).map(|value| Observation {
                        port: port.clone(),
                        value: OwnedPayload::Native(value),
                    })
                })
                .collect();
            (view, values)
        })
        .collect::<Vec<_>>();
    for (view, values) in projections {
        world
            .get_mut::<ViewObservations>(view)
            .expect("live view")
            .0 = values;
    }
}

/// The native action owner records preparation and cost refusals.
pub type ActionRefusalHandler = fn(&mut World, Entity, &str,
    &ambition_extension_sdk::action::ActionSubmission<'_>, ambition_extension_sdk::action::ActionRefusal);

#[derive(Clone, Copy)]
pub(crate) struct RequestCodec {
    pub decode: DecodeFn,
    pub action: for<'a> fn(&'a (dyn Any + Send + Sync)) -> Option<ambition_extension_sdk::action::ActionSubmission<'a>>,
}
impl RequestCodec {
    pub fn of<P: Port>() -> Self {
        fn action<P: Port>(value: &(dyn Any + Send + Sync)) -> Option<ambition_extension_sdk::action::ActionSubmission<'_>> {
            P::action(value.downcast_ref::<P::Value>().expect("the port's value type is unique"))
        }
        Self {decode: ambition_extension_sdk::decode_erased::<P>, action: action::<P>}
    }
}

/// Port codecs and native refusal recording are fixed at admission.
#[derive(Resource, Default, Clone)]
pub struct InstalledPortCodecs {
    pub(crate) suppliers: Arc<HashMap<Phase, HashMap<PortKey, (Supplier, EncodeFn)>>>,
    pub(crate) view_suppliers: Arc<HashMap<PortKey, (ViewSupplier, EncodeFn)>>,
    pub(crate) request_codecs: Arc<HashMap<PortKey, RequestCodec>>,
    pub(crate) refuse_action: Option<ActionRefusalHandler>,
}

/// The pace of an invocation's scope: the factor its entry's `dt` is scaled
/// by. The host knows nothing of where a scope is; a composition whose
/// clocks run at different paces (one room held while another plays)
/// installs this, and without it every scope runs at the shared clock.
/// The callback is fixed at composition. Read mutable clock values from
/// canonical world state. Captured mutable data must be access caches.
#[derive(Resource)]
pub struct ScopePace(pub Box<dyn FnMut(&mut World, Entity) -> f32 + Send + Sync>);

/// What an invocation staged, after the host's checks.
type Staged = (Vec<(SchemaKey, Record)>, Vec<(PortKey, Box<dyn Any + Send + Sync>)>);

/// Optional diagnostic counters. Simulation code must not read these values.
/// Insert this resource to measure calls. Remove it to stop measurement.
/// Replay calls count again; these counters are not rollback state.
#[derive(Resource, Default)]
pub struct ExtensionProfile(pub std::collections::BTreeMap<String, EntryProfile>);

#[derive(Default, Debug)]
pub struct EntryProfile {
    pub calls: u64,
    pub faults: u64,
    /// State read, observations, invocation, validation, and commit.
    pub total: Duration,
    /// Native entry function or loaded backend call. A loaded call includes
    /// its ABI conversion and VM setup, including the fresh WASM instance.
    pub backend: Duration,
}

/// Publish native rejection after costs settle and before any effect lowers.
pub(crate) fn reject_unpaid(phase: Phase) -> impl FnMut(&mut World) {
    move |world: &mut World| {
        let refused: Vec<OutboxItem> = {
            let mut outbox = world.resource_mut::<ExtensionOutbox>();
            let (mine, rest) = std::mem::take(&mut outbox.refused).into_iter().partition(|item| item.phase == phase);
            outbox.refused = rest;
            mine
        };
        if refused.is_empty() { return; }
        let codecs = world.resource::<InstalledPortCodecs>().clone();
        for item in refused {
            let codec = codecs.request_codecs.get(&item.port).expect("a submitted port has its codec");
            if let Some(action) = (codec.action)(item.value.as_ref()) {
                let record = codecs.refuse_action.expect("correlated cost refusals require a native action outcome handler");
                record(world, item.state_scope, &item.entry, &action,
                    ambition_extension_sdk::action::ActionRefusal::InvocationCost);
            }
        }
    }
}

/// The exclusive system for one phase.
/// Each admitted entry's read ports bound to their installed suppliers, in
/// declaration order: resolved once per admitted set and installation, not
/// once per read per invocation. A port with no supplier is left out, as the
/// per-read lookup left it out. A new admission or installation rebinds, so an
/// old binding never serves a new entry.
struct BoundReads {
    admitted: Arc<crate::admission::Admitted>,
    suppliers: Arc<HashMap<Phase, HashMap<PortKey, (Supplier, EncodeFn)>>>,
    /// Indexed like `Admitted::entries`.
    reads: Vec<Vec<(PortKey, Supplier)>>,
}

impl BoundReads {
    fn bind(admitted: &Arc<crate::admission::Admitted>, codecs: &InstalledPortCodecs) -> Self {
        let reads = admitted
            .entries
            .iter()
            .map(|entry| {
                entry
                    .descriptor
                    .reads
                    .iter()
                    .filter_map(|port| codecs.suppliers.get(&entry.descriptor.phase)?.get(port).map(|(supply, _)| (port.clone(), supply.clone())))
                    .collect()
            })
            .collect();
        Self { admitted: admitted.clone(), suppliers: codecs.suppliers.clone(), reads }
    }

    fn is_for(&self, admitted: &Arc<crate::admission::Admitted>, codecs: &InstalledPortCodecs) -> bool {
        Arc::ptr_eq(&self.admitted, admitted) && Arc::ptr_eq(&self.suppliers, &codecs.suppliers)
    }
}

pub fn run_phase(phase: Phase) -> impl FnMut(&mut World) {
    // Kept from tick to tick: a new query state matches each archetype of the
    // world, and that cost was up to 1.9% of all CPU on Android (2026-10-13).
    let mut homes: Option<QueryState<Entity, With<SessionRecords>>> = None;
    let mut bound: Option<BoundReads> = None;
    move |world: &mut World| {
        let pending: Vec<PendingInvocation> = {
            let mut queue = world.resource_mut::<ExtensionInvocations>();
            let (mine, rest) = std::mem::take(&mut queue.pending)
                .into_iter()
                .partition(|p| p.phase == phase);
            queue.pending = rest;
            mine
        };
        if pending.is_empty() {
            return;
        }
        let admitted = world.resource::<AdmittedExtensions>().0.clone();
        let codecs = world.resource::<InstalledPortCodecs>().clone();
        // ⛔ A REQUIRED AUTHORITY, NOT AN OPTION. An entry reads the logical
        // tick; a composition with modules and no `SimTick` is broken, and a
        // default of zero would hide that.
        let tick = world.resource::<SimTick>().get();
        // The same authority: gameplay time is `WorldTime`, rollback-canonical.
        // Each invocation's scope runs at its own pace (`ScopePace`).
        let dt = world.resource::<ambition_time::WorldTime>().sim_dt();
        let paces: Vec<f32> = match world.remove_resource::<ScopePace>() {
            Some(mut pace) => {
                let paces = pending.iter().map(|invocation| (pace.0)(world, invocation.scope.subject)).collect();
                world.insert_resource(pace);
                paces
            }
            None => vec![1.0; pending.len()],
        };
        // The one session store, when there is exactly one. Read once: no
        // entry spawns or removes a session.
        let homes = homes.get_or_insert_with(|| world.query_filtered());
        let session = session_home(world, homes);
        // A replayed tick ran before, and its faults were counted then.
        let replaying = world
            .get_resource::<ambition_sim_schedule::SimulationReplayState>()
            .is_some_and(|replay| replay.replaying_history);

        let dispatch = admitted.dispatch();
        if !bound.as_ref().is_some_and(|bound| bound.is_for(&admitted, &codecs)) {
            bound = Some(BoundReads::bind(&admitted, &codecs));
        }
        let reads = &bound.as_ref().expect("bound above").reads;
        let mut answers = crate::ask::PhaseAnswers::default();

        let mut broadcasts: HashMap<(&PortKey, &str), Vec<usize>> = HashMap::new();
        let mut addressed: HashMap<usize, Vec<usize>> = HashMap::new();
        for (index, invocation) in pending.iter().enumerate() {
            if let Some(path) = &invocation.entry {
                let mut recipients = admitted.addressed_indexes(
                    path, &phase, &invocation.port, Some(&invocation.selector),
                ).peekable();
                if recipients.peek().is_none() {
                    invocation.notify(world, InvocationEvent::Unavailable);
                }
                for recipient in recipients {
                    addressed.entry(recipient).or_default().push(index);
                }
            } else {
                broadcasts.entry((&invocation.port, invocation.selector.as_ref())).or_default().push(index);
                invocation.notify(world, InvocationEvent::Unavailable);
            }
        }

        for &index in dispatch.entries_of(&phase) {
            let entry = &admitted.entries[index];
            let entry_reads = &reads[index];
            let descriptor = &entry.descriptor;
            let broadcast = broadcasts.get(&(&descriptor.trigger.port, descriptor.trigger.selector.as_ref()))
                .map_or(&[][..], Vec::as_slice);
            let directed = addressed.get(&index).map_or(&[][..], Vec::as_slice);
            if broadcast.is_empty() && directed.is_empty() { continue; }
            let path: Arc<str> = Arc::from(entry.path.as_str());
            // Both lists use queue order. Interleave them so that a directed
            // commit and a broadcast on the same entry read in queue order.
            let mut broadcast = broadcast.iter().peekable();
            let mut directed = directed.iter().peekable();
            let queue_order = std::iter::from_fn(|| match (broadcast.peek(), directed.peek()) {
                (Some(left), Some(right)) if left < right => broadcast.next(),
                (_, Some(_)) => directed.next(),
                _ => broadcast.next(),
            });
            for &queued in queue_order {
                let invocation = &pending[queued];
                let dt = invocation.interval.unwrap_or(dt * paces[queued]);
                if world.get_entity(invocation.scope.subject).is_err()
                    || world.get_entity(invocation.scope.state).is_err() {
                    invocation.notify(world, InvocationEvent::Retired);
                    continue;
                }
                if invocation.idle {
                    if let Some(resets) = descriptor.on_idle.resets(&descriptor.writes) {
                        let resets: Vec<SchemaKey> = resets.cloned().collect();
                        reset_idle(world, &admitted, invocation.scope.state, &resets);
                        invocation.notify(world, InvocationEvent::IdleReset);
                        continue;
                    }
                    if descriptor.on_idle == IdlePolicy::SkipIfInitial
                        && state_is_initial(world, &admitted, invocation.scope.state, session, &descriptor.writes)
                    {
                        invocation.notify(world, InvocationEvent::Unavailable);
                        continue;
                    }
                }
                let started = world.contains_resource::<ExtensionProfile>().then(Instant::now);
                let mut backend_time = started.map(|_| Duration::ZERO);
                invocation.notify(world, InvocationEvent::Started);
                let result = read_state(world, &admitted, invocation.scope.state, session, &descriptor.writes)
                    .and_then(|state| {
                        let mut observations = entry_reads.iter().filter_map(|(port, supply)| {
                            supply(world, ObservationContext { scope: invocation.scope.subject, state_scope: invocation.scope.state, entry: &entry.path, admitted: entry, invocation })
                                .map(|value| Observation { port: port.clone(), value: OwnedPayload::Native(value) })
                        }).collect::<Vec<_>>();
                        if !entry.asks.is_empty() {
                            let answered = answers.of(world, &entry.asks, invocation.scope.subject, &entry.path);
                            observations.push(Observation {
                                port: AnswersPort::KEY,
                                value: OwnedPayload::Native(Box::new(answered)),
                            });
                        }
                        let tables = crate::ScriptTables::of(world.get_resource(), entry);
                        execute_entry(entry, &tables, ambition_extension_sdk::InvocationClock::Simulation { tick, dt },
                            invocation.occurrence, &invocation.port, invocation.value.as_ref(), invocation.encode,
                            &observations, state, &admitted, &codecs, &mut backend_time)
                    })
                .and_then(|staged| {
                    staged.0.iter().try_for_each(|(key, record)| {
                        admitted.schemas[key]
                            .schema
                            .check(record)
                            .map_err(|error| Fault::Schema {
                                schema: key.clone(),
                                error,
                            })
                    })?;
                    let mut invalid = None;
                    for (port, value) in &staged.1 {
                        let codec = codecs.request_codecs.get(port)
                            .ok_or_else(|| Fault::UndeclaredRequest(port.clone()))?;
                        if let Some(action) = (codec.action)(value.as_ref()) {
                            if crate::reply_entry::<ambition_extension_sdk::action::ActionResultPort>(
                                &admitted, &entry.path, &action.reply.selector,
                                &ambition_extension_sdk::phases::ACTOR_THINK).is_none() {
                                if let Some(refuse) = codecs.refuse_action {
                                    refuse(world, invocation.scope.state, &entry.path, &action,
                                        ambition_extension_sdk::action::ActionRefusal::InvalidReply);
                                }
                                invalid.get_or_insert_with(|| Fault::InvalidReply {
                                    port: port.clone(), handler: action.reply.selector.clone().into() });
                            }
                        }
                    }
                    match invalid { Some(fault) => Err(fault), None => Ok(staged) }
                });

                let faulted = result.is_err();
                let settlement = invocation.receipt.map(|_| match &result {
                    Ok(_) => InvocationEvent::Committed,
                    Err(_) => InvocationEvent::Faulted,
                });
                match result {
                    Ok((state, requests)) => {
                        commit(world, &admitted, invocation.scope.state, session, state);
                        let mut outbox = world.resource_mut::<ExtensionOutbox>();
                        let id = InvocationId(outbox.next_invocation);
                        outbox.next_invocation += 1;
                        outbox.items.extend(requests.into_iter().map(|(port, value)| OutboxItem {
                            port,
                            phase: phase.clone(),
                            scope: invocation.scope.subject,
                            state_scope: invocation.scope.state,
                            invocation: id,
                            occurrence: invocation.occurrence,
                            entry: path.clone(),
                            value,
                        }));
                    }
                    Err(_) if replaying => {}
                    Err(fault) => {
                        warn!(
                            "extension entry {path} faulted for {:?} at tick {tick}: {fault}; \
                             its staged state and requests are discarded",
                            invocation.scope
                        );
                        world.resource_mut::<ExtensionFaults>().record(FaultRecord {
                            tick,
                            entry: path.clone(),
                            scope: invocation.scope.state,
                            receipt_sequence: invocation.receipt.map(|receipt| receipt.sequence),
                            fault,
                        });
                    }
                }
                if let Some(settlement) = settlement {
                    invocation.notify(world, settlement);
                }
                if let Some(started) = started {
                    let total = started.elapsed();
                    let mut profile = world.resource_mut::<ExtensionProfile>();
                    let row = profile.0.entry(path.to_string()).or_default();
                    row.calls += 1;
                    row.faults += u64::from(faulted);
                    row.total += total;
                    row.backend += backend_time.unwrap();
                }
            }
        }
    }
}

/// Run a prepared read cut through the selected backend. Both clock domains use this path.
#[allow(clippy::too_many_arguments)]
fn execute_entry(
    entry: &AdmittedEntry,
    tables: &ambition_extension_sdk::EntryTables,
    clock: ambition_extension_sdk::InvocationClock,
    occurrence: Option<u32>,
    trigger_port: &PortKey,
    trigger: &(dyn Any + Send + Sync),
    encode: EncodeFn,
    observations: &[Observation],
    mut state: Vec<(SchemaKey, Record)>,
    admitted: &Admitted,
    codecs: &InstalledPortCodecs,
    backend_time: &mut Option<Duration>,
) -> Result<Staged, Fault> {
    let descriptor = &entry.descriptor;
    let requests = match &entry.runner {
        EntryRunner::Native(run) => {
            let mut requests = Vec::new();
            let mut call = Invocation::from_host(HostParts {
                entry: descriptor,
                clock,
                occurrence,
                trigger_port,
                trigger: Payload::Native(trigger),
                observations,
                tables: ambition_extension_sdk::Tables::Here(tables),
                state: &mut state,
                requests: &mut requests,
            });
            let started = backend_time.is_some().then(Instant::now);
            run(&mut call)?;
            if let Some(started) = started {
                *backend_time = Some(started.elapsed());
            }
            requests
                .into_iter()
                .map(|request| (request.port, request.value))
                .collect()
        }
        EntryRunner::Loaded {
            backend,
            module,
            entry: index,
        } => {
            let mut bytes = Vec::new();
            encode(trigger, &mut bytes);
            let observations = observations
                .iter()
                .filter(|observation| descriptor.reads.contains(&observation.port) || observation.port == AnswersPort::KEY)
                .map(|observation| {
                    let bytes = match &observation.value {
                        OwnedPayload::Wire(bytes) => bytes.clone(),
                        OwnedPayload::Native(value) => {
                            let encode = codecs
                                .suppliers
                                .get(&descriptor.phase)
                                .and_then(|ports| ports.get(&observation.port))
                                .map(|(_, encode)| encode)
                                .or_else(|| {
                                    codecs
                                        .view_suppliers
                                        .get(&observation.port)
                                        .map(|(_, encode)| encode)
                                })
                                .copied()
                                .or_else(|| {
                                    (observation.port == AnswersPort::KEY)
                                        .then_some(ambition_extension_sdk::encode_erased::<AnswersPort> as EncodeFn)
                                })
                                .expect("installed observation codec");
                            let mut bytes = Vec::new();
                            encode(value.as_ref(), &mut bytes);
                            bytes
                        }
                    };
                    (observation.port.clone(), bytes)
                })
                .collect::<Vec<_>>();
            let input = InvocationInput {
                clock,
                occurrence,
                trigger_port,
                trigger: &bytes,
                observations: &observations,
                state: &state,
            }
            .encode();
            let started = backend_time.is_some().then(Instant::now);
            let output = backend
                .invoke(*module, *index, &input, tables)
                .map_err(|e| Fault::Module(e.into()))?;
            if let Some(started) = started {
                *backend_time = Some(started.elapsed());
            }
            let output = abi::read_output(&output, |key| {
                descriptor
                    .writes
                    .contains(key)
                    .then(|| admitted.schemas.get(key).map(|s| &s.schema))
                    .flatten()
            })
            .map_err(|e| Fault::Module(format!("module output does not decode: {e}").into()))?;
            let (out_state, out_requests) = match output {
                InvocationOutput::Ok { state, requests } => (state, requests),
                InvocationOutput::Fault(message) => return Err(Fault::Module(message.into())),
            };
            if out_requests.len() > descriptor.limits.max_requests as usize {
                return Err(Fault::RequestLimit {
                    limit: descriptor.limits.max_requests,
                });
            }
            for (key, record) in out_state {
                let slot = state
                    .iter_mut()
                    .find(|(found, _)| *found == key)
                    .ok_or_else(|| Fault::UndeclaredState(key.clone()))?;
                slot.1 = record;
            }
            let mut requests = Vec::new();
            for (port, bytes) in out_requests {
                if !descriptor.requests.contains(&port) {
                    return Err(Fault::UndeclaredRequest(port));
                }
                let codec = codecs
                    .request_codecs
                    .get(&port)
                    .ok_or_else(|| Fault::UndeclaredRequest(port.clone()))?;
                let value = (codec.decode)(&bytes)
                    .map_err(|e| Fault::Module(format!("request {port}: {e}").into()))?;
                requests.push((port, value));
            }
            requests
        }
    };
    for (key, record) in &state {
        admitted.schemas[key]
            .schema
            .check(record)
            .map_err(|error| Fault::Schema {
                schema: key.clone(),
                error,
            })?;
    }
    Ok((state, requests))
}

/// Invoke one view policy. A fault commits neither state nor the result.
pub fn invoke_view_policy<P: Port, R: Port>(
    admitted: &Admitted,
    codecs: &InstalledPortCodecs,
    path: &str,
    frame: u64,
    dt: f32,
    trigger: &P::Value,
    observations: &[Observation],
    records: &mut crate::ViewRecords,
    validate: impl FnOnce(&R::Value) -> Result<(), Fault>,
) -> Result<R::Value, Fault> {
    let phase = ambition_extension_sdk::phases::CAMERA_POLICY;
    let entry = admitted
        .entries_in(&phase)
        .find(|entry| entry.path == path && entry.descriptor.trigger.port == P::KEY)
        .ok_or_else(|| Fault::Module(format!("no presentation policy {path}").into()))?;
    let state = entry
        .descriptor
        .writes
        .iter()
        .map(|key| {
            let schema = &admitted.schemas[key];
            let record = (records.code_identity == entry.module_identity)
                .then(|| records.records.get_stored(key))
                .flatten()
                .filter(|stored| stored.shape == schema.shape)
                .map_or_else(
                    || schema.schema.initial_record(),
                    |stored| stored.record.clone(),
                );
            (key.clone(), record)
        })
        .collect();
    let (state, mut requests) = execute_entry(
        entry,
        &[],
        ambition_extension_sdk::InvocationClock::Presentation { frame, dt },
        None,
        &P::KEY,
        trigger,
        ambition_extension_sdk::encode_erased::<P>,
        observations,
        state,
        admitted,
        codecs,
        &mut None,
    )?;
    if requests.len() != 1 || requests[0].0 != R::KEY {
        return Err(Fault::Module(
            "a view policy must return one framing intent".into(),
        ));
    }
    let result = requests
        .remove(0)
        .1
        .downcast::<R::Value>()
        .map_err(|_| Fault::UndeclaredRequest(R::KEY))?;
    validate(&result)?;
    if records.code_identity != entry.module_identity {
        records.records = RecordSet::default();
    }
    records.code_identity = entry.module_identity;
    for (key, record) in state {
        records
            .records
            .put(key.clone(), admitted.schemas[&key].shape, record);
    }
    Ok(*result)
}

/// `IdlePolicy::ResetState`: put the entry's records back to their initial
/// values without calling it. A body that has no record yet, or whose record
/// is already initial, is left alone, so an idle tick writes nothing.
fn reset_idle(world: &mut World, admitted: &Admitted, scope: Entity, writes: &[SchemaKey]) {
    let Some(current) = world.get::<BodyRecords>(scope) else {
        return;
    };
    // A session-attached record is not the idle body's to end.
    let stale: Vec<SchemaKey> = writes
        .iter()
        .filter(|key| admitted.schemas[*key].schema.attachment == Attachment::Body)
        .filter(|key| {
            current
                .get(key)
                .is_some_and(|record| !is_exactly_initial(&admitted.schemas[*key].schema, record))
        })
        .cloned()
        .collect();
    if stale.is_empty() {
        return;
    }
    let mut records = world
        .get_mut::<BodyRecords>(scope)
        .expect("read on the lines above");
    for key in stale {
        let schema = &admitted.schemas[&key];
        records.put(key, schema.shape, schema.schema.initial_record());
    }
}

/// The entity that holds the session store: exactly one, or none usable.
fn session_home(world: &World, homes: &mut QueryState<Entity, With<SessionRecords>>) -> Option<Entity> {
    let mut found = homes.iter(world);
    let first = found.next();
    // Two session stores is two sessions in one App: no record can say which.
    match found.next() {
        None => first,
        Some(_) => None,
    }
}

fn stored_state<'a>(
    world: &'a World,
    scope: Entity,
    session: Option<Entity>,
    key: &SchemaKey,
    attachment: Attachment,
) -> Result<Option<&'a StoredRecord>, Fault> {
    let store = match attachment {
        Attachment::Body => world.get::<BodyRecords>(scope).map(|r| &r.0),
        Attachment::View => return Err(Fault::Module("view state requires a presentation invocation".into())),
        Attachment::Session => {
            let home = session.ok_or_else(|| Fault::NoSession(key.clone()))?;
            world.get::<SessionRecords>(home).map(|r| &r.0)
        }
    };
    Ok(store.and_then(|store| store.get_stored(key)))
}

/// Whether `record` is exactly `schema`'s initial record: equal values, and
/// equal wire bytes, so a `-0.0` is not the initial `+0.0`. Elision (an
/// initial record is not stored) and the idle policies use this one rule, so
/// a value reads back the same whether or not its row was stored before.
fn is_exactly_initial(schema: &ambition_extension_sdk::StateSchema, record: &Record) -> bool {
    let initial = schema.initial_record();
    // The ordinary comparison rejects almost every non-initial value.
    if *record != initial {
        return false;
    }
    let mut record_bytes = Vec::new();
    let mut initial_bytes = Vec::new();
    record.put_wire(&mut record_bytes);
    initial.put_wire(&mut initial_bytes);
    record_bytes == initial_bytes
}

fn state_is_initial(
    world: &World,
    admitted: &Admitted,
    scope: Entity,
    session: Option<Entity>,
    writes: &[SchemaKey],
) -> bool {
    writes.iter().all(|key| {
        let schema = &admitted.schemas[key];
        match stored_state(world, scope, session, key, schema.schema.attachment) {
            Ok(None) => true,
            Ok(Some(stored)) if stored.shape == schema.shape => is_exactly_initial(&schema.schema, &stored.record),
            _ => false,
        }
    })
}

/// The records an invocation starts from, one for each declared write: the
/// stored record from its store (the body's, or the session's), or the
/// initial record when none is stored.
fn read_state(
    world: &World,
    admitted: &Admitted,
    scope: Entity,
    session: Option<Entity>,
    writes: &[SchemaKey],
) -> Result<Vec<(SchemaKey, Record)>, Fault> {
    writes
        .iter()
        .map(|key| {
            let admitted_schema = &admitted.schemas[key];
            let schema = &admitted_schema.schema;
            let stored = stored_state(world, scope, session, key, schema.attachment)?;
            // ⛔ The shape is checked, not dropped: a record written under
            // another shape of the schema is refused, never read as this one.
            let record = match stored {
                Some(stored) if stored.shape != admitted_schema.shape => {
                    return Err(Fault::StaleRecord {
                        schema: key.clone(),
                        stored: stored.shape,
                        admitted: admitted_schema.shape,
                    })
                }
                Some(stored) => stored.record.clone(),
                None => schema.initial_record(),
            };
            Ok((key.clone(), record))
        })
        .collect()
}

fn commit(
    world: &mut World,
    admitted: &Admitted,
    scope: Entity,
    session: Option<Entity>,
    state: Vec<(SchemaKey, Record)>,
) {
    let (body, shared): (Vec<_>, Vec<_>) = state
        .into_iter()
        .partition(|(key, _)| admitted.schemas[key].schema.attachment == Attachment::Body);
    commit_to::<BodyRecords>(world, admitted, scope, body);
    // `read_state` faulted the call when a session record had no home.
    if let Some(home) = session {
        commit_to::<SessionRecords>(world, admitted, home, shared);
    }
}

/// Store an invocation's records in the store on `home`.
///
/// An absent record IS its initial value (a call reads the initial record
/// when none is stored). So a record that is still initial and was never
/// stored is not stored now: a module that is called on every tick of every
/// boss (`IdlePolicy::Invoke`) adds no state to the bodies it has nothing to
/// remember about.
fn commit_to<S>(world: &mut World, admitted: &Admitted, home: Entity, state: Vec<(SchemaKey, Record)>)
where
    S: Component<Mutability = bevy::ecs::component::Mutable>
        + Default
        + std::ops::Deref<Target = RecordSet>
        + std::ops::DerefMut,
{
    let current = world.get::<S>(home);
    let state: Vec<(SchemaKey, Record)> = state
        .into_iter()
        .filter(|(key, record)| {
            current.is_some_and(|r| r.get(key).is_some())
                || !is_exactly_initial(&admitted.schemas[key].schema, record)
        })
        .collect();
    if state.is_empty() {
        return;
    }
    let mut entity = world.entity_mut(home);
    if !entity.contains::<S>() {
        entity.insert(S::default());
    }
    let mut records = entity.get_mut::<S>().expect("inserted on the line above");
    for (key, record) in state {
        let shape = admitted.schemas[&key].shape;
        records.put(key, shape, record);
    }
}
