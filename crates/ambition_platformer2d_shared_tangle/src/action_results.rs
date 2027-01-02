//! Scoped action replies. Domain owners publish the stages they apply.

pub use ambition_extension_sdk::action::ActionStage;
use ambition_extension_sdk::action::{
    ActionDelivery, ActionJournalEntry, ActionResult, ActionResults, ActionTicket, ReplyTo,
    ActionSubmission, ActionSubmissionRefusal, ActionSubject, DeliveryEvent, DeliveryProgress,
};
use std::collections::{BTreeMap, BTreeSet};

use bevy::{
    ecs::{entity_disabling::Disabled, lifecycle::HookContext, query::Allow, system::SystemParam,
        world::DeferredWorld},
    prelude::*,
};

use crate::construction::InactiveCandidate;
use crate::lifecycle::{ObjectOccurrence, ensure_object_occurrence,
    LiveObjects, SessionScopeId, object_reference, resolve_object};
#[cfg(test)]
use crate::lifecycle::{InRoomInstance, LiveRoomInstance, SessionScopedEntity};
use crate::sim_id::SimId;

const HISTORY_LIMIT: usize = 64;
const PENDING_LIMIT: usize = 32;

/// Room rules for handler attempts and addressed work at each read cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ActionDeliveryPolicy {
    pub max_attempts: std::num::NonZeroU32,
    pub max_per_tick: std::num::NonZeroU32,
}

impl Default for ActionDeliveryPolicy {
    fn default() -> Self {
        Self { max_attempts: std::num::NonZeroU32::new(3).unwrap(),
            max_per_tick: std::num::NonZeroU32::new(64).unwrap() }
    }
}
pub const ACTION_DELIVERY_RULES_SCHEMA: &str = "action_delivery_rules";

mod cancellation;
pub use cancellation::*;

#[derive(Clone, Debug, PartialEq, Eq)]
struct PendingAction {
    ticket: ActionTicket,
    signature: u64,
    selector: String,
    stage: ActionStage,
    /// The domain operation its admission named ([`admit_action_into`]): a
    /// cancellation goes to that operation's declared owner.
    operation: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Producer {
    entry: String,
    domain: String,
    high_watermark: Option<u32>,
    pending: Vec<PendingAction>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct JournalRow {
    sequence: u64,
    result: ActionResult,
    selector: String,
    signature: u64,
    progress: DeliveryProgress,
}

/// A scope retains bounded history and pending actions. A request number
/// cannot apply again after its retained reply expires.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
#[component(on_insert = insert_outcome_work, on_remove = remove_outcome_work)]
pub struct ActionMailbox {
    next_occurrence: u64,
    next_sequence: u64,
    dropped: u64,
    producers: Vec<Producer>,
    journal: Vec<JournalRow>,
    refusals: Vec<ActionSubmissionRefusal>,
}

/// Receivers with results to deliver or action sources to review.
#[derive(Resource, Default)]
pub struct ActionOutcomeWork {
    ready: BTreeSet<Entity>,
    source_review: BTreeMap<Entity, SourceReview>,
}

#[derive(Clone, Copy)]
enum SourceReview {
    Unchecked,
    Absent,
}

impl ActionOutcomeWork {
    pub fn receivers(&self) -> impl Iterator<Item = Entity> + '_ {
        self.ready.iter().copied()
    }

    fn refresh(&mut self, entity: Entity, pending: bool) {
        if pending {
            self.ready.insert(entity);
        } else {
            self.ready.remove(&entity);
        }
    }

    fn refresh_inserted(&mut self, entity: Entity, pending: bool, has_sources: bool) {
        self.refresh(entity, pending);
        if has_sources {
            self.source_review.insert(entity, SourceReview::Unchecked);
        } else {
            self.source_review.remove(&entity);
        }
    }
}

type AllActionMailboxes = (Allow<Disabled>, Allow<InactiveCandidate>);

/// The entry prefix of a native caller (a cutscene's `Attempt` beat). No
/// module declares it, so source retirement leaves it alone, and no handler
/// takes its results: the caller reads them from the mailbox's history, and
/// delivery retires each row as unbound.
pub const NATIVE_ENTRY_PREFIX: &str = "native::";

/// Whether `entry` is a native caller's ([`NATIVE_ENTRY_PREFIX`]).
pub fn is_native_entry(entry: &str) -> bool {
    entry.starts_with(NATIVE_ENTRY_PREFIX)
}

/// Action sources lose reply authority at the next visible simulation cut.
#[derive(SystemParam)]
pub struct ActionSourceRetirement<'w, 's> {
    work: ResMut<'w, ActionOutcomeWork>,
    mailboxes: ParamSet<'w, 's, (
        Query<'w, 's, (Entity, &'static ActionMailbox), AllActionMailboxes>,
        Query<'w, 's, &'static mut ActionMailbox>,
    )>,
}

impl ActionSourceRetirement<'_, '_> {
    pub fn check(&mut self, admission_changed: bool, present: impl Fn(&str) -> bool) {
        if admission_changed {
            self.work.source_review = self.mailboxes.p0().iter()
                .filter(|(_, mailbox)| mailbox.has_absent_source(&present))
                .map(|(entity, _)| (entity, SourceReview::Absent))
                .collect();
        }
        if self.work.source_review.is_empty() { return; }

        let reviews = std::mem::take(&mut self.work.source_review);
        for (entity, review) in reviews {
            if let Ok(mut mailbox) = self.mailboxes.p1().get_mut(entity) {
                if ActionMailbox::retire_absent_sources(&mut mailbox, &present) {
                    self.work.refresh(entity, mailbox.has_outcomes());
                }
                continue;
            }
            // Keep a known absent source until the first visible cut. Check it
            // again if admission changes or if a restore replaces the mailbox.
            let absent = match review {
                SourceReview::Absent => true,
                SourceReview::Unchecked => self.mailboxes.p0().get(entity)
                    .is_ok_and(|(_, mailbox)| mailbox.has_absent_source(&present)),
            };
            if absent {
                self.work.source_review.insert(entity, SourceReview::Absent);
            }
        }
    }
}

fn insert_outcome_work(mut world: DeferredWorld, context: HookContext) {
    let mailbox = world.get::<ActionMailbox>(context.entity).unwrap();
    let (pending, has_sources) = (mailbox.has_outcomes(), !mailbox.producers.is_empty());
    if let Some(mut work) = world.get_resource_mut::<ActionOutcomeWork>() {
        work.refresh_inserted(context.entity, pending, has_sources);
    }
}

fn remove_outcome_work(mut world: DeferredWorld, context: HookContext) {
    if let Some(mut work) = world.get_resource_mut::<ActionOutcomeWork>() {
        work.refresh_inserted(context.entity, false, false);
    }
}

/// The peer backend writes existing mailboxes in place. Rebuild before delivery.
pub fn rebuild_outcome_work_after_peer_restore(world: &mut World) {
    if !world.contains_resource::<ActionOutcomeWork>() { return; }
    let mut rebuilt = ActionOutcomeWork::default();
    for (entity, mailbox) in world.query_filtered::<(Entity, &ActionMailbox), AllActionMailboxes>().iter(world) {
        rebuilt.refresh_inserted(entity, mailbox.has_outcomes(), !mailbox.producers.is_empty());
    }
    *world.resource_mut::<ActionOutcomeWork>() = rebuilt;
}

fn update_outcomes<R>(
    world: &mut World,
    entity: Entity,
    update: impl FnOnce(&mut ActionMailbox) -> R,
) -> Option<R> {
    let mut mailbox = world.get_mut::<ActionMailbox>(entity)?;
    let result = update(&mut mailbox);
    let pending = mailbox.has_outcomes();
    if let Some(mut work) = world.get_resource_mut::<ActionOutcomeWork>() {
        work.refresh(entity, pending);
    }
    Some(result)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionStart {
    New(ActionTicket),
    Existing(ActionTicket),
    Rejected,
}

/// Deferred work keeps semantic identities, not native entity handles.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct ActionRecipient {
    pub session: u64,
    pub occurrence: ObjectOccurrence,
    pub subject: Option<String>,
}

impl ActionRecipient {
    pub fn of(world: &World, scope: Entity) -> Option<Self> {
        let reference = object_reference(world, scope)?;
        Some(Self {
            session: reference.session,
            occurrence: *world.get::<ObjectOccurrence>(scope)?,
            subject: world.get::<SimId>(scope).map(|id| id.as_str().to_owned()),
        })
    }

    pub fn reference(&self) -> ambition_extension_sdk::ObjectRef {
        self.occurrence.reference(SessionScopeId(self.session))
    }

    pub fn resolve(&self, world: &World) -> Option<Entity> {
        resolve_object(world, SessionScopeId(self.session), self.reference()).ok()
            .filter(|entity| world.get::<ActionMailbox>(*entity).is_some())
    }

}

/// A domain can complete only the occurrence that its adapter admitted.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ActionReply {
    pub recipient: ActionRecipient,
    #[serde(with = "ticket_codec")]
    pub ticket: ActionTicket,
}

mod ticket_codec {
    use super::*;
    use serde::{Deserialize, Serialize};
    pub fn serialize<S: serde::Serializer>(
        ticket: &ActionTicket,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut bytes = Vec::new();
        ambition_extension_sdk::structure::put(ticket, &mut bytes);
        bytes.serialize(serializer)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<ActionTicket, D::Error> {
        let bytes = Vec::<u8>::deserialize(deserializer)?;
        ambition_extension_sdk::wire::decode_all(
            &bytes,
            ambition_extension_sdk::structure::read::<ActionTicket>,
        )
        .map_err(serde::de::Error::custom)
    }
}

pub struct ActionDispatch {
    pub execute: bool,
    pub reply: Option<ActionReply>,
}

/// Start tracking before work enters its native queue. Untracked requests
/// keep their normal path and allocate no mailbox.
pub fn begin_action(
    world: &mut World,
    scope: Entity,
    entry: &str,
    domain: &str,
    reply: Option<&ReplyTo>,
    signature: u64,
) -> ActionDispatch {
    begin_action_as(world, scope, entry, domain, reply, signature, Admission::Work)
}

/// Start a request that controls work already admitted (a cancellation).
/// It has its own identity, retry and result, but takes no pending slot:
/// the pending bound limits outstanding native work, not the ability to
/// control it, so a caller whose mailbox is full can still cancel. It
/// finishes inside the step that starts it, by [`settle_action_control`].
pub fn begin_action_control(
    world: &mut World,
    scope: Entity,
    entry: &str,
    action: &ActionSubmission<'_>,
) -> ActionDispatch {
    begin_action_as(world, scope, entry, action.domain, Some(action.reply), action.signature(), Admission::Control)
}

/// Record the terminal result of a request started by [`begin_action_control`].
pub fn settle_action_control(
    world: &mut World,
    reply: Option<&ActionReply>,
    action: &ActionSubmission<'_>,
    stage: ActionStage,
    code: impl Into<String>,
) {
    let Some(reply) = reply else { return };
    let Some(entity) = reply.recipient.resolve(world) else { return };
    let now = world.get_resource::<ambition_time::SimTick>().map_or(0, |tick| tick.0);
    let result = ActionResult {
        ticket: reply.ticket.clone(),
        stage,
        terminal: true,
        tick: now,
        code: code.into(),
        message: String::new(),
        subjects: Vec::new(),
    };
    check_declared_outcome(world.get_resource::<ActionDomains>(), &result);
    update_outcomes(world, entity, |mailbox| {
        mailbox.record(
            result,
            action.reply.selector.clone(),
            action.signature(),
        );
    });
}

/// Whether a request is native work that waits in a pending slot, or the
/// control of work already admitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Admission {
    Work,
    Control,
}

fn begin_action_as(
    world: &mut World,
    scope: Entity,
    entry: &str,
    domain: &str,
    reply: Option<&ReplyTo>,
    signature: u64,
    admission: Admission,
) -> ActionDispatch {
    let Some(reply) = reply else {
        return ActionDispatch {
            execute: true,
            reply: None,
        };
    };
    let now = world
        .get_resource::<ambition_time::SimTick>()
        .map_or(0, |tick| tick.0);
    if world.get_entity(scope).is_err() {
        return ActionDispatch {
            execute: false,
            reply: None,
        };
    }
    let Some(occurrence) = ensure_object_occurrence(world, scope) else {
        return ActionDispatch { execute: false, reply: None };
    };
    world.entity_mut(scope).entry::<ActionMailbox>().or_default();
    let recipient = ActionRecipient::of(world, scope);
    let (started, source_added) = update_outcomes(world, scope, |mailbox| {
        let producers = mailbox.producers.len();
        let started = mailbox.begin_as(occurrence, entry, domain, reply, signature, now, admission);
        (started, mailbox.producers.len() != producers)
    }).unwrap();
    if source_added {
        if let Some(mut work) = world.get_resource_mut::<ActionOutcomeWork>() {
            work.source_review.insert(scope, SourceReview::Unchecked);
        }
    }
    let ActionStart::New(ticket) = started else {
        return ActionDispatch {
            execute: false,
            reply: None,
        };
    };
    let Some(recipient) = recipient else {
        publish_action_result_on_entity(world, scope, ActionResult {
                ticket,
                stage: ActionStage::Rejected,
                terminal: true,
                tick: now,
                code: "no_live_scope".into(),
                message: "The caller has no live session and room identity.".into(),
                subjects: Vec::new(),
        });
        return ActionDispatch {
            execute: false,
            reply: None,
        };
    };
    ActionDispatch {
        execute: true,
        reply: Some(ActionReply { recipient, ticket }),
    }
}

/// Extension requests reach this adapter only after host preparation succeeds.
pub fn begin_action_request<P: ambition_extension_sdk::Port>(world: &mut World, scope: Entity,
    entry: &str, value: &P::Value) -> ActionDispatch {
    match P::action(value) {
        Some(action) => begin_action(world, scope, entry, action.domain, Some(action.reply), action.signature()),
        None => ActionDispatch {execute: true, reply: None},
    }
}

/// Preparation failures retain diagnostics. Settled cost failures return a native result.
pub fn refuse_action_submission(world: &mut World, scope: Entity, entry: &str,
    action: &ActionSubmission<'_>, why: ambition_extension_sdk::action::ActionRefusal) {
    if why == ambition_extension_sdk::action::ActionRefusal::InvocationCost {
        let dispatch = begin_action(world, scope, entry, action.domain, Some(action.reply), action.signature());
        if dispatch.execute {
            publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Rejected, true,
                "invocation_cost_refused", "The invocation did not pay its native costs.", Vec::new());
        }
        return;
    }
    if ensure_object_occurrence(world, scope).is_none() { return; }
    let now = world.get_resource::<ambition_time::SimTick>().map_or(0, |tick| tick.0);
    let mut scope = world.entity_mut(scope);
    let mut mailbox = scope.entry::<ActionMailbox>().or_default().into_mut();
    let signature = action.signature();
    if mailbox.refusals.iter().any(|row| row.entry == entry && row.domain == action.domain
        && row.request == action.reply.request && row.handler == action.reply.selector
        && row.signature == signature && row.code == "invalid_reply_entry") { return; }
    if mailbox.refusals.len() == PENDING_LIMIT {
        mailbox.refusals.remove(0);
        mailbox.dropped = mailbox.dropped.saturating_add(1);
    }
    let sequence = mailbox.next_sequence;
    mailbox.next_sequence = mailbox.next_sequence.saturating_add(1);
    mailbox.refusals.push(ActionSubmissionRefusal {sequence, entry: entry.into(), domain: action.domain.into(),
        request: action.reply.request, handler: action.reply.selector.clone(), signature,
        tick: now, code: "invalid_reply_entry".into()});
}

pub fn action_is_pending(world: &World, reply: Option<&ActionReply>) -> bool {
    reply.is_none_or(|reply| {
        reply
            .recipient
            .resolve(world)
            .and_then(|entity| world.get::<ActionMailbox>(entity))
            .is_some_and(|mailbox| mailbox.is_pending(&reply.ticket))
    })
}

/// The stage `reply`'s ticket stands at while it is pending; `None` once it
/// is terminal, or when its mailbox is gone.
pub fn pending_stage(world: &World, reply: &ActionReply) -> Option<ActionStage> {
    let mailbox = reply.recipient.resolve(world).and_then(|entity| world.get::<ActionMailbox>(entity))?;
    mailbox.producers.iter().flat_map(|producer| &producer.pending)
        .find(|pending| pending.ticket == reply.ticket).map(|pending| pending.stage)
}

/// Admit `reply`'s work into the domain operation that now holds it: the
/// ticket stands `Admitted` with `code`, and remembers `operation`, so a
/// cancellation is dispatched to that operation's declared owner rather than
/// guessed ([`pending_operation`]). `false` when the ticket is not pending.
pub fn admit_action_into(world: &mut World, reply: &ActionReply, operation: &str, code: &str) -> bool {
    if !publish_action_result(world, Some(reply), ActionStage::Admitted, false, code, "", Vec::new()) {
        return false;
    }
    let Some(entity) = reply.recipient.resolve(world) else { return false };
    let Some(mut mailbox) = world.get_mut::<ActionMailbox>(entity) else { return false };
    let Some(pending) = mailbox.producers.iter_mut().flat_map(|producer| &mut producer.pending)
        .find(|pending| pending.ticket == reply.ticket) else { return false };
    pending.operation = Some(operation.to_owned());
    true
}

/// The operation `reply`'s pending ticket was admitted into
/// ([`admit_action_into`]); `None` once it is terminal, or when its admission
/// named none.
pub fn pending_operation(world: &World, reply: &ActionReply) -> Option<String> {
    let mailbox = reply.recipient.resolve(world).and_then(|entity| world.get::<ActionMailbox>(entity))?;
    mailbox.producers.iter().flat_map(|producer| &producer.pending)
        .find(|pending| pending.ticket == reply.ticket).and_then(|pending| pending.operation.clone())
}

/// Capture a domain's live subject before publishing its result.
pub fn object_action_subject(world: &mut World, entity: Entity) -> Option<ActionSubject> {
    ensure_object_occurrence(world, entity)?;
    Some(ActionSubject {key: world.get::<SimId>(entity)?.as_str().to_owned(),
        object: Some(object_reference(world, entity)?)})
}

pub fn publish_action_result(
    world: &mut World,
    reply: Option<&ActionReply>,
    stage: ActionStage,
    terminal: bool,
    code: impl Into<String>,
    message: impl Into<String>,
    subjects: Vec<ActionSubject>,
) -> bool {
    let Some(reply) = reply else {
        return true;
    };
    let Some(entity) = reply.recipient.resolve(world) else {
        return false;
    };
    let now = world
        .get_resource::<ambition_time::SimTick>()
        .map_or(0, |tick| tick.0);
    publish_action_result_on_entity(world, entity, ActionResult {
        ticket: reply.ticket.clone(),
        stage,
        terminal,
        tick: now,
        code: code.into(),
        message: message.into(),
        subjects,
    })
}

/// [`publish_action_result`] for a reply carried as plain SDK data across a
/// crate that cannot name [`ActionReply`] (a summon request is built in
/// `ambition_characters`). `false` when the recipient's occurrence is gone or
/// keeps no mailbox: ordinary retirement decides delivery.
#[allow(clippy::too_many_arguments)]
pub fn publish_action_result_to(
    world: &mut World,
    recipient: ambition_extension_sdk::ObjectRef,
    ticket: ActionTicket,
    stage: ActionStage,
    terminal: bool,
    code: impl Into<String>,
    message: impl Into<String>,
    subjects: Vec<ActionSubject>,
) -> bool {
    let Some(entity) = resolve_object(world, SessionScopeId(recipient.session), recipient).ok() else {
        return false;
    };
    let tick = world.get_resource::<ambition_time::SimTick>().map_or(0, |tick| tick.0);
    publish_action_result_on_entity(world, entity, ActionResult {
        ticket,
        stage,
        terminal,
        tick,
        code: code.into(),
        message: message.into(),
        subjects,
    })
}

/// Publish to a receiver whose native entity was resolved for this cut.
pub fn publish_action_result_on_entity(world: &mut World, entity: Entity, result: ActionResult) -> bool {
    check_declared_outcome(world.get_resource::<ActionDomains>(), &result);
    update_outcomes(world, entity, |mailbox| mailbox.publish(result)).unwrap_or(false)
}

pub fn settle_action_delivery(
    world: &mut World,
    entity: Entity,
    sequence: u64,
    now: u64,
    event: DeliveryEvent,
    max_attempts: u32,
) {
    update_outcomes(world, entity, |mailbox| mailbox.settle_delivery(sequence, now, event, max_attempts));
}

/// Typed consumers can publish without taking exclusive access to the world.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ActionReplies<'w, 's> {
    objects: LiveObjects<'w, 's>,
    mailboxes: Query<'w, 's, &'static mut ActionMailbox>,
    work: Option<ResMut<'w, ActionOutcomeWork>>,
    tick: Option<Res<'w, ambition_time::SimTick>>,
    domains: Option<Res<'w, ActionDomains>>,
}

impl ActionReplies<'_, '_> {
    fn receiver(&self, reply: &ActionReply) -> Option<Entity> {
        self.objects.resolve(SessionScopeId(reply.recipient.session), reply.recipient.reference()).ok()
            .filter(|entity| self.mailboxes.get(*entity).is_ok())
    }
    pub fn is_pending(&self, reply: Option<&ActionReply>) -> bool {
        reply.is_none_or(|reply| {
            self.receiver(reply)
                .and_then(|entity| self.mailboxes.get(entity).ok())
                .is_some_and(|mailbox| mailbox.is_pending(&reply.ticket))
        })
    }
    pub fn publish(
        &mut self,
        reply: Option<&ActionReply>,
        stage: ActionStage,
        terminal: bool,
        code: impl Into<String>,
        message: impl Into<String>,
        subjects: Vec<ActionSubject>,
    ) -> bool {
        let Some(reply) = reply else {
            return true;
        };
        let Some(entity) = self.receiver(reply) else {
            return false;
        };
        let now = self.tick.as_deref().map_or(0, |tick| tick.0);
        let result = ActionResult {
            ticket: reply.ticket.clone(),
            stage,
            terminal,
            tick: now,
            code: code.into(),
            message: message.into(),
            subjects,
        };
        check_declared_outcome(self.domains.as_deref(), &result);
        self.mailboxes.get_mut(entity).is_ok_and(|mut mailbox| {
            let published = mailbox.publish(result);
            if let Some(work) = self.work.as_deref_mut() {
                work.refresh(entity, mailbox.has_outcomes());
            }
            published
        })
    }
}

impl ActionMailbox {
    pub const HISTORY_CAPACITY: usize = HISTORY_LIMIT;
    fn producer(&mut self, entry: &str, domain: &str) -> usize {
        match self
            .producers
            .binary_search_by(|p| (p.entry.as_str(), p.domain.as_str()).cmp(&(entry, domain)))
        {
            Ok(index) => index,
            Err(index) => {
                self.producers.insert(
                    index,
                    Producer {
                        entry: entry.into(),
                        domain: domain.into(),
                        high_watermark: None,
                        pending: Vec::new(),
                    },
                );
                index
            }
        }
    }

    fn ticket(&mut self, scope: ObjectOccurrence, entry: &str, domain: &str, request: u32) -> ActionTicket {
        let ticket = ActionTicket {
            entry: entry.into(),
            domain: domain.into(),
            request,
            occurrence: self.next_occurrence,
            room: scope.allocation_room(),
            generation: scope.sequence(),
        };
        self.next_occurrence = self.next_occurrence.saturating_add(1);
        ticket
    }

    fn record(&mut self, result: ActionResult, selector: String, signature: u64) {
        if self.journal.len() == HISTORY_LIMIT {
            let remove = self.journal.iter().position(|row| matches!(row.progress.status,
                ActionDelivery::Acknowledged | ActionDelivery::Retired)).unwrap_or(0);
            self.journal.remove(remove);
            self.dropped = self.dropped.saturating_add(1);
        }
        self.journal.push(JournalRow {
            sequence: self.next_sequence,
            result,
            selector,
            signature,
            progress: DeliveryProgress::default(),
        });
        self.next_sequence = self.next_sequence.saturating_add(1);
    }

    fn reject(
        &mut self,
        scope: ObjectOccurrence,
        entry: &str,
        domain: &str,
        reply: &ReplyTo,
        signature: u64,
        now: u64,
        code: &str,
    ) {
        let ticket = self.ticket(scope, entry, domain, reply.request);
        self.record(
            ActionResult {
                ticket,
                stage: ActionStage::Rejected,
                terminal: true,
                tick: now,
                code: code.into(),
                message: String::new(),
                subjects: Vec::new(),
            },
            reply.selector.clone(),
            signature,
        );
    }

    /// Reserve one action before the domain dispatches work. Retries retain
    /// the original occurrence and cannot repeat a mutation.
    #[cfg(test)]
    fn begin(
        &mut self,
        scope: ObjectOccurrence,
        entry: &str,
        domain: &str,
        reply: &ReplyTo,
        signature: u64,
        now: u64,
    ) -> ActionStart {
        self.begin_as(scope, entry, domain, reply, signature, now, Admission::Work)
    }

    /// [`Self::begin`], or the control of admitted work, which shares the
    /// request's identity checks (reuse, retry, stale watermark) and takes
    /// no pending slot.
    #[allow(clippy::too_many_arguments)]
    fn begin_as(
        &mut self,
        scope: ObjectOccurrence,
        entry: &str,
        domain: &str,
        reply: &ReplyTo,
        signature: u64,
        now: u64,
        admission: Admission,
    ) -> ActionStart {
        let producer = self.producer(entry, domain);
        if let Some(pending) = self.producers[producer]
            .pending
            .iter()
            .find(|p| p.ticket.request == reply.request)
        {
            if pending.signature == signature && pending.selector == reply.selector {
                return ActionStart::Existing(pending.ticket.clone());
            }
            self.reject(scope, entry, domain, reply, signature, now, "request_id_reused");
            return ActionStart::Rejected;
        }
        if self.producers[producer]
            .high_watermark
            .is_some_and(|high| reply.request <= high)
        {
            if let Some(row) = self.journal.iter_mut().rev().find(|row| {
                row.result.terminal
                    && row.result.ticket.entry == entry
                    && row.result.ticket.domain == domain
                    && row.result.ticket.request == reply.request
                    && row.signature == signature
                    && row.selector == reply.selector
            }) {
                if row.progress.status == ActionDelivery::Quarantined {
                    row.progress.status = ActionDelivery::Waiting;
                    row.progress.attempts = 0;
                    row.progress.last_attempt = None;
                    row.progress.last_error = None;
                }
                return ActionStart::Existing(row.result.ticket.clone());
            }
            self.reject(scope, entry, domain, reply, signature, now, "stale_request");
            return ActionStart::Rejected;
        }
        self.producers[producer].high_watermark = Some(reply.request);
        // ⛔ A control request takes no pending slot and is not bounded by
        // them; it keeps the submitted row its readers see.
        let control = admission == Admission::Control;
        if !control && self
            .producers
            .iter()
            .map(|p| p.pending.len())
            .sum::<usize>()
            >= PENDING_LIMIT
        {
            self.reject(
                scope,
                entry,
                domain,
                reply,
                signature,
                now,
                "too_many_pending_actions",
            );
            return ActionStart::Rejected;
        }
        let ticket = self.ticket(scope, entry, domain, reply.request);
        if !control {
            self.producers[producer].pending.push(PendingAction {
                ticket: ticket.clone(),
                signature,
                selector: reply.selector.clone(),
                stage: ActionStage::Submitted,
                operation: None,
            });
        }
        self.record(
            ActionResult {
                ticket: ticket.clone(),
                stage: ActionStage::Submitted,
                terminal: false,
                tick: now,
                code: String::new(),
                message: String::new(),
                subjects: Vec::new(),
            },
            reply.selector.clone(),
            signature,
        );
        ActionStart::New(ticket)
    }

    /// The pending ticket `entry` asked under `request`, if it is pending.
    pub fn pending_ticket(&self, entry: &str, request: u32) -> Option<&ActionTicket> {
        self.producers.iter().flat_map(|producer| &producer.pending)
            .map(|pending| &pending.ticket).find(|ticket| ticket.entry == entry && ticket.request == request)
    }

    pub fn is_pending(&self, ticket: &ActionTicket) -> bool {
        self.producers
            .iter()
            .any(|p| p.pending.iter().any(|pending| &pending.ticket == ticket))
    }

    /// Only a pending occurrence can change stage. A canceled or retired
    /// request cannot regain authority when a later callback arrives.
    fn publish(&mut self, result: ActionResult) -> bool {
        let Some(producer) = self
            .producers
            .iter_mut()
            .find(|p| p.entry == result.ticket.entry && p.domain == result.ticket.domain)
        else {
            return false;
        };
        let Some(index) = producer
            .pending
            .iter()
            .position(|p| p.ticket == result.ticket)
        else {
            return false;
        };
        let pending = if result.terminal {
            producer.pending.remove(index)
        } else {
            if producer.pending[index].stage == result.stage {
                return true;
            }
            producer.pending[index].stage = result.stage;
            producer.pending[index].clone()
        };
        self.record(result, pending.selector, pending.signature);
        true
    }

    fn has_outcomes(&self) -> bool {
        self.journal.iter().any(|row| row.progress.pending())
    }

    /// The common inbox orders these candidates before it reserves an invocation.
    pub fn deliveries(&self) -> impl Iterator<Item = (u64, u64, &str, &ActionTicket)> {
        self.journal.iter().filter(|row| row.progress.pending())
            .map(|row| (row.sequence, row.result.tick, row.selector.as_str(), &row.result.ticket))
    }

    pub fn queue_delivery(&mut self, sequence: u64, now: u64, bound: bool) -> Option<ActionResult> {
        let row = self.journal.iter_mut().find(|row| row.sequence == sequence)?;
        row.progress.queue(now, row.result.tick, bound, "reply_entry_unbound").then(|| row.result.clone())
    }

    /// The host acknowledges delivery only after handler state and requests commit.
    fn settle_delivery(&mut self, sequence: u64, now: u64, event: DeliveryEvent, max_attempts: u32) {
        if let Some(row) = self.journal.iter_mut().find(|row| row.sequence == sequence) {
            row.progress.settle(now, event, max_attempts);
        }
    }

    #[cfg(test)]
    fn queue_ready(&mut self, now: u64, policy: ActionDeliveryPolicy,
        mut bound: impl FnMut(&ActionTicket, &str) -> bool) -> Vec<(u64, String, ActionResult)> {
        let candidates = self.deliveries().map(|(sequence, _, path, ticket)|
            (sequence, path.to_owned(), bound(ticket, path))).collect::<Vec<_>>();
        candidates.into_iter().filter_map(|(sequence, path, bound)|
            self.queue_delivery(sequence, now, bound).map(|result| (sequence, path, result)))
            .take(policy.max_per_tick.get() as usize).collect()
    }

    /// Keep domain payloads while their callback can still run or recover.
    pub fn payload_tickets(&self) -> impl Iterator<Item = &ActionTicket> {
        self.journal.iter().filter(|row| !matches!(row.progress.status,
            ActionDelivery::Acknowledged | ActionDelivery::Retired)).map(|row| &row.result.ticket)
    }

    /// The results published for `entry`'s request `request`, oldest first,
    /// read in place: the answer to one ask, without a copy of the journal.
    pub fn results_for<'a>(&'a self, entry: &'a str, request: u32) -> impl Iterator<Item = &'a ActionResult> + 'a {
        self.journal
            .iter()
            .map(|row| &row.result)
            .filter(move |result| result.ticket.request == request && result.ticket.entry == entry)
    }

    pub fn history(&self) -> ActionResults {
        ActionResults {
            next_sequence: self.next_sequence,
            dropped: self.dropped,
            refusals: self.refusals.clone(),
            entries: self
                .journal
                .iter()
                .map(|row| ActionJournalEntry {
                    sequence: row.sequence,
                    result: row.result.clone(),
                    handler: row.selector.clone(),
                    delivery: row.progress.status,
                    attempts: row.progress.attempts,
                    last_attempt: row.progress.last_attempt,
                    last_error: row.progress.last_error.clone(),
                })
                .collect(),
        }
    }

    fn has_absent_source(&self, present: impl Fn(&str) -> bool) -> bool {
        self.producers.iter().any(|producer| !present(&producer.entry))
    }

    fn retire_absent_sources(mailbox: &mut Mut<Self>, present: impl Fn(&str) -> bool) -> bool {
        let retired: BTreeSet<_> = mailbox.producers.iter()
            .filter(|producer| !present(&producer.entry))
            .map(|producer| producer.entry.clone())
            .collect();
        if retired.is_empty() { return false; }
        for entry in retired {
            mailbox.retire_entry(&entry);
        }
        true
    }

    /// Entry removal ends reply ownership, not an owning domain's applied work.
    fn retire_entry(&mut self, entry: &str) {
        self.producers.retain(|p| p.entry != entry);
        for row in &mut self.journal {
            if row.result.ticket.entry == entry && row.progress.status != ActionDelivery::Acknowledged {
                row.progress.retire("source_entry_retired");
            }
        }
    }
}

ambition_extension_sdk::port_record! {
    PendingAction { ticket: ActionTicket, signature: u64, selector: String, stage: ActionStage,
        operation: Option<String> }
}
ambition_extension_sdk::port_record! {
    Producer { entry: String, domain: String, high_watermark: Option<u32>, pending: Vec<PendingAction> }
}
ambition_extension_sdk::port_record! {
    JournalRow { sequence: u64, result: ActionResult, selector: String, signature: u64,
        progress: DeliveryProgress }
}
ambition_extension_sdk::port_record! {
    ActionMailbox { next_occurrence: u64, next_sequence: u64, dropped: u64, producers: Vec<Producer>, journal: Vec<JournalRow>, refusals: Vec<ActionSubmissionRefusal> }
}

impl ambition_platformer2d_core::snapshot::SnapshotState for ActionMailbox {
    fn encode(&self, out: &mut Vec<u8>) {
        let mut bytes = Vec::new();
        ambition_extension_sdk::structure::put(self, &mut bytes);
        ambition_platformer2d_core::snapshot::put_bytes(out, &bytes);
    }
    fn decode(reader: &mut ambition_platformer2d_core::snapshot::Reader<'_>) -> Option<Self> {
        ambition_extension_sdk::wire::decode_all(
            reader.bytes()?,
            ambition_extension_sdk::structure::read::<Self>,
        )
        .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core::snapshot::{decode_state, encode_state};
    use bevy::ecs::system::SystemState;

    fn reply(request: u32) -> ReplyTo {
        ReplyTo {
            request,
            selector: "test::actions/result".into(),
        }
    }
    fn start(mailbox: &mut ActionMailbox, request: u32) -> ActionTicket {
        match mailbox.begin(
            ObjectOccurrence { room: Some(0), generation: 0 },
            "test::actions/ask",
            "test.domain",
            &reply(request),
            u64::from(request),
            10,
        ) {
            ActionStart::New(ticket) => ticket,
            other => panic!("{other:?}"),
        }
    }
    fn applied(ticket: ActionTicket) -> ActionResult {
        ActionResult {
            ticket,
            stage: ActionStage::Applied,
            terminal: true,
            tick: 10,
            code: "applied".into(),
            message: String::new(),
            subjects: vec![ActionSubject::named("body:recipient")],
        }
    }

    #[test]
    fn source_retirement_checks_new_producers_and_skips_settled_mailboxes_on_idle_cuts() {
        use std::cell::Cell;
        let mut world = World::new();
        world.init_resource::<ActionOutcomeWork>();
        let session = SessionScopedEntity(SessionScopeId(1));
        let room = LiveRoomInstance::ACTIVATION;
        world.spawn((crate::lifecycle::RoomInstanceRoot, room, session));
        let entity = world.spawn((session, InRoomInstance(room), SimId::placement("caller"), ActionMailbox::default())).id();
        let ticket = begin_action(&mut world, entity, "test::actions/ask", "test.domain", Some(&reply(0)), 0)
            .reply.unwrap().ticket;
        assert!(publish_action_result_on_entity(&mut world, entity, applied(ticket)));
        for sequence in 0..2 {
            assert!(world.get_mut::<ActionMailbox>(entity).unwrap().queue_delivery(sequence, 11, true).is_some());
            settle_action_delivery(&mut world, entity, sequence, 11, DeliveryEvent::Started, 1);
            settle_action_delivery(&mut world, entity, sequence, 11, DeliveryEvent::Committed, 1);
        }
        assert_eq!(world.resource::<ActionOutcomeWork>().receivers().count(), 0);

        let mut retirement = SystemState::<ActionSourceRetirement>::new(&mut world);
        let lookups = Cell::new(0);
        let present = |entry: &str| {
            lookups.set(lookups.get() + 1);
            entry == "test::actions/ask"
        };
        retirement.get_mut(&mut world).unwrap().check(false, present);
        assert_eq!(lookups.replace(0), 1);
        retirement.get_mut(&mut world).unwrap().check(false, present);
        assert_eq!(lookups.get(), 0);

        let new = begin_action(&mut world, entity, "test::actions/unavailable", "test.domain", Some(&reply(0)), 0)
            .reply.unwrap().ticket;
        retirement.get_mut(&mut world).unwrap().check(false, present);
        assert!(!world.get::<ActionMailbox>(entity).unwrap().is_pending(&new));

        retirement.get_mut(&mut world).unwrap().check(true, |_| false);
        assert!(world.get::<ActionMailbox>(entity).unwrap().producers.is_empty(),
            "source removal clears settled watermarks");
        assert!(begin_action(&mut world, entity, "test::actions/ask", "test.domain", Some(&reply(0)), 0).execute);
    }

    #[test]
    fn source_retirement_waits_for_visibility_and_rechecks_both_restore_paths() {
        let mut world = World::new();
        world.init_resource::<ActionOutcomeWork>();
        let mut mailbox = ActionMailbox::default();
        let ticket = start(&mut mailbox, 0);
        let entity = world.spawn(mailbox.clone()).id();
        let mut retirement = SystemState::<ActionSourceRetirement>::new(&mut world);
        retirement.get_mut(&mut world).unwrap().check(true, |_| true);
        world.entity_mut(entity).insert(Disabled);
        retirement.get_mut(&mut world).unwrap().check(true, |_| false);
        retirement.get_mut(&mut world).unwrap().check(false, |_| panic!("the hidden source was checked at admission"));
        assert!(world.get::<ActionMailbox>(entity).unwrap().is_pending(&ticket));

        world.entity_mut(entity).remove::<Disabled>();
        retirement.get_mut(&mut world).unwrap().check(false, |_| false);
        assert!(!world.get::<ActionMailbox>(entity).unwrap().is_pending(&ticket));

        world.entity_mut(entity).insert(mailbox.clone());
        retirement.get_mut(&mut world).unwrap().check(false, |_| false);
        assert!(!world.get::<ActionMailbox>(entity).unwrap().is_pending(&ticket));

        *world.get_mut::<ActionMailbox>(entity).unwrap() = mailbox;
        rebuild_outcome_work_after_peer_restore(&mut world);
        retirement.get_mut(&mut world).unwrap().check(false, |_| false);
        assert!(!world.get::<ActionMailbox>(entity).unwrap().is_pending(&ticket));
        assert_eq!(world.resource::<ActionOutcomeWork>().receivers().count(), 0);
    }

    #[test]
    fn a_quarantined_result_can_rejoin_outcome_work_after_acknowledgment_stops_collection() {
        let mut world = World::new();
        world.init_resource::<ActionOutcomeWork>();
        world.insert_resource(ambition_time::SimTick(10));
        let session = SessionScopedEntity(SessionScopeId(1));
        let room = LiveRoomInstance::ACTIVATION;
        world.spawn((crate::lifecycle::RoomInstanceRoot, room, session));
        let entity = world.spawn((session, InRoomInstance(room), SimId::placement("caller"))).id();
        let request = reply(0);
        let submit = |world: &mut World| {
            begin_action(world, entity, "test::actions/ask", "test.domain", Some(&request), 0)
        };
        let dispatch = submit(&mut world);
        let ticket = dispatch.reply.unwrap().ticket;
        assert!(publish_action_result_on_entity(&mut world, entity, applied(ticket)));
        let work = |world: &World| world.resource::<ActionOutcomeWork>().receivers().collect::<Vec<_>>();
        assert_eq!(work(&world), vec![entity]);
        let pending = world.get::<ActionMailbox>(entity).unwrap().clone();
        for (sequence, event) in [(0, DeliveryEvent::Committed), (1, DeliveryEvent::Faulted)] {
            assert!(world.get_mut::<ActionMailbox>(entity).unwrap().queue_delivery(sequence, 11, true).is_some());
            settle_action_delivery(&mut world, entity, sequence, 11, DeliveryEvent::Started, 1);
            settle_action_delivery(&mut world, entity, sequence, 11, event, 1);
        }
        assert!(work(&world).is_empty());
        let parked = world.get::<ActionMailbox>(entity).unwrap().clone();
        assert!(!submit(&mut world).execute);
        assert_eq!(work(&world), vec![entity]);
        assert_eq!(world.get::<ActionMailbox>(entity).unwrap().deliveries().count(), 1);

        world.entity_mut(entity).insert(parked);
        assert!(work(&world).is_empty());
        world.entity_mut(entity).insert(Disabled);
        *world.get_mut::<ActionMailbox>(entity).unwrap() = pending;
        rebuild_outcome_work_after_peer_restore(&mut world);
        assert_eq!(work(&world), vec![entity]);
        world.despawn(entity);
        assert!(work(&world).is_empty());
    }

    #[test]
    fn replies_are_correlated_delivered_later_and_restored_on_rewind() {
        let mut mailbox = ActionMailbox::default();
        let ticket = start(&mut mailbox, 0);
        assert_eq!(
            mailbox.begin(ObjectOccurrence { room: Some(0), generation: 0 }, "test::actions/ask", "test.domain", &reply(0), 0, 10),
            ActionStart::Existing(ticket.clone())
        );
        assert!(mailbox.publish(applied(ticket.clone())));
        assert!(
            !mailbox.publish(applied(ticket.clone())),
            "a completed occurrence cannot apply again"
        );
        assert!(mailbox.queue_ready(10, ActionDeliveryPolicy::default(), |_, _| true).is_empty());
        let snapshot = encode_state(&mailbox);
        let expected = mailbox.queue_ready(11, ActionDeliveryPolicy::default(), |_, _| true);
        assert_eq!(expected.len(), 2);
        assert!(mailbox.queue_ready(12, ActionDeliveryPolicy::default(), |_, _| true).is_empty());
        let mut restored: ActionMailbox = decode_state(&snapshot).unwrap();
        assert_eq!(restored.queue_ready(11, ActionDeliveryPolicy::default(), |_, _| true), expected);
        assert_eq!(encode_state(&restored), encode_state(&mailbox));
        assert_eq!(
            mailbox.begin(ObjectOccurrence { room: Some(0), generation: 0 }, "test::actions/ask", "test.domain", &reply(0), 0, 12),
            ActionStart::Existing(ticket)
        );
    }

    #[test]
    fn an_expired_reply_does_not_let_an_old_request_apply_again() {
        let mut mailbox = ActionMailbox::default();
        for request in 0..HISTORY_LIMIT as u32 {
            let ticket = start(&mut mailbox, request);
            assert!(mailbox.publish(applied(ticket)));
        }
        let history = mailbox.history();
        assert!(history.dropped > 0 && history.entries.len() <= HISTORY_LIMIT);
        assert_eq!(
            mailbox.begin(ObjectOccurrence { room: Some(0), generation: 0 }, "test::actions/ask", "test.domain", &reply(0), 0, 20),
            ActionStart::Rejected
        );
        assert_eq!(
            mailbox.history().entries.last().unwrap().result.code,
            "stale_request"
        );
    }

    #[test]
    fn a_retired_producer_cannot_finish_work_in_its_replacement() {
        let mut mailbox = ActionMailbox::default();
        let old = start(&mut mailbox, 0);
        mailbox.retire_entry("test::actions/ask");
        assert!(
            mailbox
                .history()
                .entries
                .iter()
                .all(|entry| entry.result.stage != ActionStage::Canceled)
        );
        let new = start(&mut mailbox, 0);
        assert_ne!(old.occurrence, new.occurrence);
        assert!(!mailbox.publish(applied(old)));
        assert!(mailbox.is_pending(&new));
        assert!(mailbox.publish(applied(new)));
    }

    #[test]
    fn pending_work_has_a_bound_and_refusal_preserves_existing_work() {
        let mut mailbox = ActionMailbox::default();
        let tickets: Vec<_> = (0..PENDING_LIMIT as u32)
            .map(|request| start(&mut mailbox, request))
            .collect();
        assert_eq!(
            mailbox.begin(
            ObjectOccurrence { room: Some(0), generation: 0 },
                "test::actions/ask",
                "test.domain",
                &reply(PENDING_LIMIT as u32),
                100,
                10
            ),
            ActionStart::Rejected
        );
        assert!(tickets.iter().all(|ticket| mailbox.is_pending(ticket)));
        assert_eq!(
            mailbox.history().entries.last().unwrap().result.code,
            "too_many_pending_actions"
        );
    }
    /// AC2: a full mailbox can still control its work. With every pending
    /// slot taken, a control request (a cancellation) gets an occurrence, its
    /// identical retry finds its retained result instead of running again,
    /// and ordinary work is still refused.
    #[test]
    fn a_full_mailbox_still_admits_a_control_request() {
        let mut mailbox = ActionMailbox::default();
        let tickets: Vec<_> = (0..PENDING_LIMIT as u32).map(|request| start(&mut mailbox, request)).collect();
        let scope = ObjectOccurrence { room: Some(0), generation: 0 };
        let cancel = ReplyTo { request: 0, selector: "test::actions/canceled".into() };
        let ActionStart::New(control) = mailbox.begin_as(scope, "test::actions/cancel", "actions.cancel", &cancel, 7, 10, Admission::Control) else {
            panic!("a control request is admitted with every slot taken");
        };
        assert!(!mailbox.is_pending(&control), "it takes no pending slot");
        mailbox.record(ActionResult { ticket: control.clone(), stage: ActionStage::Applied, terminal: true, tick: 10,
            code: "action_canceled".into(), message: String::new(), subjects: Vec::new() }, cancel.selector.clone(), 7);
        assert_eq!(mailbox.begin_as(scope, "test::actions/cancel", "actions.cancel", &cancel, 7, 11, Admission::Control),
            ActionStart::Existing(control), "an identical retry finds the retained result");
        assert_eq!(mailbox.begin(scope, "test::actions/ask", "test.domain", &reply(PENDING_LIMIT as u32), 100, 11),
            ActionStart::Rejected, "ordinary work is still bounded");
        assert!(tickets.iter().all(|ticket| mailbox.is_pending(ticket)));
    }

    #[test]
    fn deferred_work_cannot_complete_in_a_recreated_body_with_the_same_identity() {
        use crate::lifecycle::{RoomInstanceRoot, SessionScopeId};
        let mut world = World::new();
        let session = SessionScopedEntity(SessionScopeId(1));
        let room = LiveRoomInstance::ACTIVATION;
        world.spawn((RoomInstanceRoot, session, room));
        let identity = SimId::placement("recreated");
        let body = world
            .spawn((session, InRoomInstance(room), identity.clone()))
            .id();
        let old = begin_action(
            &mut world,
            body,
            "test::actions/ask",
            "test.domain",
            Some(&reply(0)),
            0,
        )
        .reply
        .unwrap();
        world.despawn(body);
        let body = world.spawn((session, InRoomInstance(room), identity)).id();
        let new = begin_action(
            &mut world,
            body,
            "test::actions/ask",
            "test.domain",
            Some(&reply(0)),
            0,
        )
        .reply
        .unwrap();
        assert_ne!(old.ticket.generation, new.ticket.generation);
        assert!(!publish_action_result(
            &mut world,
            Some(&old),
            ActionStage::Applied,
            true,
            "",
            "",
            Vec::new()
        ));
        assert!(action_is_pending(&world, Some(&new)));
    }

    #[test]
    fn equal_authored_ids_keep_distinct_recipients_through_travel_and_reconstruction() {
        use crate::lifecycle::{live_room_root, SessionScopeId};
        use bevy::ecs::system::SystemState;
        let mut world = World::new();
        let session = SessionScopedEntity(SessionScopeId(1));
        let rooms = (0..4).map(LiveRoomInstance::from_ordinal).collect::<Vec<_>>();
        for room in &rooms { world.spawn(live_room_root(session.0, *room)); }
        let id = SimId::placement("shared");
        let a = world.spawn((session, InRoomInstance(rooms[0]), id.clone())).id();
        let b = world.spawn((session, InRoomInstance(rooms[1]), id.clone())).id();
        let untracked = world.spawn((session, InRoomInstance(rooms[2]), id.clone())).id();
        let ask = |world: &mut World, entity| begin_action(world, entity,
            "test::actions/ask", "test.domain", Some(&reply(0)), 0).reply.unwrap();
        let first = ask(&mut world, a);
        let second = ask(&mut world, b);
        assert!(world.get::<ActionMailbox>(untracked).is_none());
        assert_ne!(first.recipient.occurrence, second.recipient.occurrence);
        let saved_identity = encode_state(world.get::<ObjectOccurrence>(a).unwrap());
        let saved_mailbox = encode_state(world.get::<ActionMailbox>(a).unwrap());
        world.entity_mut(a).insert(InRoomInstance(rooms[3]));
        assert_eq!(first.recipient.resolve(&world), Some(a));
        assert_eq!(second.recipient.resolve(&world), Some(b));
        let mut state = SystemState::<ActionReplies>::new(&mut world);
        {
            let mut replies = state.get_mut(&mut world).unwrap();
            assert!(replies.is_pending(Some(&first)));
            assert!(replies.is_pending(Some(&second)));
            assert!(replies.publish(Some(&first), ActionStage::Applied, true, "first", "", Vec::new()));
            assert!(replies.publish(Some(&second), ActionStage::Applied, true, "second", "", Vec::new()));
        }
        for (entity, code) in [(a, "first"), (b, "second")] {
            assert_eq!(world.get::<ActionMailbox>(entity).unwrap().history().entries.last().unwrap().result.code, code);
        }
        world.despawn(a);
        let replacement = world.spawn((session, InRoomInstance(rooms[3]), id.clone())).id();
        let replacement_reply = ask(&mut world, replacement);
        assert_ne!(first.recipient.occurrence, replacement_reply.recipient.occurrence);
        assert_eq!(first.recipient.resolve(&world), None);
        assert!(!publish_action_result(&mut world, Some(&first), ActionStage::Applied, true, "stale", "", Vec::new()));
        let restored = world.spawn((session, InRoomInstance(rooms[0]), id,
            decode_state::<ObjectOccurrence>(&saved_identity).unwrap(),
            decode_state::<ActionMailbox>(&saved_mailbox).unwrap())).id();
        assert_eq!(first.recipient.resolve(&world), Some(restored));
        let mut replies = state.get_mut(&mut world).unwrap();
        assert!(replies.publish(Some(&first), ActionStage::Applied, true, "restored", "", Vec::new()));
        assert!(replies.is_pending(Some(&replacement_reply)));
    }

    #[test]
    fn delivery_requires_commit_and_fault_recovery_does_not_repeat_the_action() {
        let mut mailbox = ActionMailbox::default();
        let ticket = start(&mut mailbox, 0);
        assert!(mailbox.publish(applied(ticket.clone())));
        let policy = ActionDeliveryPolicy { max_attempts: std::num::NonZeroU32::new(2).unwrap(), ..Default::default() };
        let ready = mailbox.queue_ready(11, policy, |_, _| true);
        assert!(mailbox.history().entries.iter().all(|row| row.delivery == ActionDelivery::Queued));
        let mut terminal = None;
        for (sequence, _, result) in ready {
            mailbox.settle_delivery(sequence, 11, DeliveryEvent::Started, 1);
            if result.terminal {
                terminal = Some(sequence);
                mailbox.settle_delivery(sequence, 0, DeliveryEvent::Faulted, policy.max_attempts.get());
            } else { mailbox.settle_delivery(sequence, 0, DeliveryEvent::Committed, 1); }
        }
        let terminal = terminal.unwrap();
        assert!(mailbox.queue_ready(11, policy, |_, _| true).is_empty());
        let retry = mailbox.queue_ready(12, policy, |_, _| true);
        assert_eq!(retry.len(), 1);
        assert_eq!(retry[0].0, terminal);
        mailbox.settle_delivery(terminal, 12, DeliveryEvent::Started, 1);
        mailbox.settle_delivery(terminal, 0, DeliveryEvent::Faulted, policy.max_attempts.get());
        let row = mailbox.history().entries.into_iter().find(|row| row.sequence == terminal).unwrap();
        assert_eq!(row.delivery, ActionDelivery::Quarantined);
        assert_eq!(row.attempts, policy.max_attempts.get());
        assert_eq!(row.last_error.as_deref(), Some("handler_fault"));
        assert!(mailbox.queue_ready(13, policy, |_, _| true).is_empty());
        let saved = encode_state(&mailbox);
        let mut mailbox: ActionMailbox = decode_state(&saved).unwrap();
        assert_eq!(encode_state(&mailbox), saved);
        assert_eq!(mailbox.begin(ObjectOccurrence {room: Some(0), generation: 0},
            "test::actions/ask", "test.domain", &reply(0), 0, 20), ActionStart::Existing(ticket.clone()));
        assert_eq!(mailbox.queue_ready(21, policy, |_, _| true).len(), 1);
        mailbox.settle_delivery(terminal, 21, DeliveryEvent::Started, 1);
        mailbox.settle_delivery(terminal, 0, DeliveryEvent::Committed, 1);
        assert_eq!(mailbox.begin(ObjectOccurrence {room: Some(0), generation: 0},
            "test::actions/ask", "test.domain", &reply(0), 0, 22), ActionStart::Existing(ticket));
        assert!(mailbox.queue_ready(23, policy, |_, _| true).is_empty());
        assert_eq!(mailbox.history().entries.iter().filter(|row| row.result.stage == ActionStage::Applied).count(), 1);
        let next = start(&mut mailbox, 1);
        assert!(mailbox.publish(applied(next)));
        assert!(mailbox.queue_ready(24, policy, |_, _| false).is_empty());
        assert!(mailbox.history().entries.iter().filter(|row| row.result.ticket.request == 1)
            .all(|row| row.delivery == ActionDelivery::Unbound && row.attempts == 0));
        for (sequence, _, _) in mailbox.queue_ready(25, policy, |_, _| true) {
            mailbox.settle_delivery(sequence, 25, DeliveryEvent::Started, 1);
            mailbox.settle_delivery(sequence, 0, DeliveryEvent::Committed, 1);
        }
        mailbox.retire_entry("test::actions/ask");
        assert!(mailbox.history().entries.iter().all(|row| row.delivery == ActionDelivery::Acknowledged));
    }
}

#[cfg(test)]
mod payload_retention_tests {
    use super::*;

    #[test]
    fn a_quarantined_payload_stays_pinned_while_later_callbacks_rotate_history() {
        let mut mailbox = ActionMailbox::default();
        let scope = ObjectOccurrence {room: Some(0), generation: 1};
        let mut first = None;
        for request in 0..(HISTORY_LIMIT as u32 * 2) {
            let ActionStart::New(ticket) = mailbox.begin(scope, "test::payload/ask", "test",
                &ReplyTo {request, selector: "test::payload/result".into()}, request.into(), request.into()) else { panic!("new action"); };
            if request == 0 { first = Some(ticket.clone()); }
            mailbox.publish(ActionResult {ticket: ticket.clone(), stage: ActionStage::Applied,
                terminal: true, tick: request.into(), code: "applied".into(), message: String::new(), subjects: Vec::new()});
            for (sequence, _, result) in mailbox.queue_ready(u64::from(request) + 1, ActionDeliveryPolicy::default(), |_, _| true) {
                mailbox.settle_delivery(sequence, u64::from(request) + 1, DeliveryEvent::Started, 1);
                if request == 0 && result.terminal {
                    mailbox.settle_delivery(sequence, 0, DeliveryEvent::Faulted, 1);
                } else { mailbox.settle_delivery(sequence, 0, DeliveryEvent::Committed, 1); }
            }
        }
        assert_eq!(mailbox.payload_tickets().collect::<Vec<_>>(), vec![first.as_ref().unwrap()]);
        assert!(mailbox.history().entries.iter().any(|row| row.result.ticket == *first.as_ref().unwrap()
            && row.delivery == ActionDelivery::Quarantined));
    }
}
