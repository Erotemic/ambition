//! Cancellation follows the native domain's declared suppression policy.

use super::*;

#[derive(Clone, Copy)]
pub enum ActionCancellationPolicy {
    Unsupported,
    /// Each consumer checks the pending ticket immediately before mutation.
    PendingTicket,
    /// The native owner settles the work before it answers `Ok`: nothing the
    /// work held stays held, and no later mutation can come from it. It
    /// refuses with the reason it could not ([`ActionCancellationRefusal`]):
    /// the irreversible part already happened (`ApplicationStarted`), the work
    /// goes on by itself (`OwnerRefused`), or it holds no such work
    /// (`WorkNotHeld`).
    Handler(fn(&mut World, &ActionReply) -> Result<(), ActionCancellationRefusal>),
}

/// One result a domain's operation can publish, declared by its native
/// owner: the code, its stage, whether it ends the action, the roles of the
/// subjects it names, and what it means. The owner publishes the case
/// itself ([`publish_outcome`]), so what the registry describes is what the
/// operation sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionOutcome {
    pub code: &'static str,
    pub stage: ActionStage,
    pub terminal: bool,
    /// The `key` of each subject the result names (`recipient`).
    pub subjects: &'static [&'static str],
    pub meaning: &'static str,
}

impl ActionOutcome {
    /// A terminal refusal, naming nothing.
    pub const fn refusal(code: &'static str, meaning: &'static str) -> Self {
        Self { code, stage: ActionStage::Rejected, terminal: true, subjects: &[], meaning }
    }

    /// A terminal result at `stage`, naming nothing.
    pub const fn ends(code: &'static str, stage: ActionStage, meaning: &'static str) -> Self {
        Self { code, stage, terminal: true, subjects: &[], meaning }
    }
}

/// What an action domain declares: its cancellation policy and, where its
/// owner declares them, the outcomes it publishes.
#[derive(Clone, Copy)]
pub struct ActionDomain {
    pub cancellation: ActionCancellationPolicy,
    pub outcomes: &'static [ActionOutcome],
}

/// Immutable installation data. Domain queues and mailboxes own rollback state.
#[derive(Resource, Default)]
pub struct ActionDomains(
    std::collections::BTreeMap<String, ActionDomain>,
);

impl ActionDomains {
    /// The outcomes `domain` declares; empty for a domain that declares none.
    pub fn outcomes(&self, domain: &str) -> &'static [ActionOutcome] {
        self.0.get(domain).map_or(&[], |domain| domain.outcomes)
    }
}

pub fn register_action_domain(app: &mut App, domain: &str, policy: ActionCancellationPolicy) {
    declare_action_domain(app, domain, policy, &[]);
}

/// Register `domain` with its cancellation policy and the outcomes its owner
/// publishes.
pub fn declare_action_domain(app: &mut App, domain: &str, policy: ActionCancellationPolicy,
    outcomes: &'static [ActionOutcome]) {
    app.init_resource::<ActionDomains>();
    let mut domains = app.world_mut().resource_mut::<ActionDomains>();
    let declared = ActionDomain { cancellation: policy, outcomes };
    if let Some(old) = domains.0.insert(domain.into(), declared) {
        let same = match (old.cancellation, policy) {
            (ActionCancellationPolicy::Unsupported, ActionCancellationPolicy::Unsupported)
            | (ActionCancellationPolicy::PendingTicket, ActionCancellationPolicy::PendingTicket) => true,
            (ActionCancellationPolicy::Handler(a), ActionCancellationPolicy::Handler(b)) => std::ptr::fn_addr_eq(a, b),
            _ => false,
        };
        assert!(same, "an action domain has two cancellation policies: {domain}");
        assert!(old.outcomes == outcomes, "an action domain declares two outcome sets: {domain}");
    }
}

/// Codes the action road itself publishes for a request of any domain: a
/// caller with no live scope, an invocation that did not pay its costs, and
/// a caller's cancellation of pending work.
pub const SHARED_OUTCOME_CODES: &[&str] = &["no_live_scope", "invocation_cost_refused", "caller_canceled"];

/// Is `result` one its domain declared (its code, stage and terminal flag), or
/// one the action road publishes for every domain? A domain that declares no
/// outcomes publishes what it likes. An undeclared result from a declaring
/// domain is its owner's defect: a debug build stops on it, and a release
/// build says so and delivers it.
pub fn check_declared_outcome(domains: Option<&ActionDomains>, result: &ActionResult) {
    let Some(domains) = domains else { return };
    let declared = domains.outcomes(&result.ticket.domain);
    if declared.is_empty() || SHARED_OUTCOME_CODES.contains(&result.code.as_str()) {
        return;
    }
    let known = declared.iter().any(|outcome| {
        outcome.code == result.code && outcome.stage == result.stage && outcome.terminal == result.terminal
    });
    if !known {
        bevy::log::error!(
            "action domain `{}` published `{}` ({:?}, terminal {}), which it does not declare",
            result.ticket.domain, result.code, result.stage, result.terminal,
        );
        debug_assert!(known, "action domain `{}` published undeclared outcome `{}` ({:?}, terminal {})",
            result.ticket.domain, result.code, result.stage, result.terminal);
    }
}

/// Publish a declared outcome to `reply`: the stage, terminal flag and code
/// come from the case, and `subjects` must carry its roles.
pub fn publish_outcome(world: &mut World, reply: Option<&ActionReply>, outcome: &ActionOutcome,
    subjects: Vec<ActionSubject>) -> bool {
    debug_assert!(subjects.iter().all(|subject| outcome.subjects.contains(&subject.key.as_str())),
        "{} names a subject its declaration does not", outcome.code);
    publish_action_result(world, reply, outcome.stage, outcome.terminal, outcome.code, "", subjects)
}

/// Every registered action domain, its cancellation policy and its declared
/// outcomes, as text.
pub fn describe_action_domains(world: &World) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let Some(domains) = world.get_resource::<ActionDomains>() else { return out; };
    for (name, domain) in &domains.0 {
        let cancellation = match domain.cancellation {
            ActionCancellationPolicy::Unsupported => "cannot be cancelled",
            ActionCancellationPolicy::PendingTicket => "cancellable while pending",
            ActionCancellationPolicy::Handler(_) => "cancelled by its owner",
        };
        let _ = writeln!(out, "{name} ({cancellation})");
        for outcome in domain.outcomes {
            let end = if outcome.terminal { "terminal" } else { "not terminal" };
            let names = if outcome.subjects.is_empty() { String::new() } else {
                format!(", names {}", outcome.subjects.join(", "))
            };
            let _ = writeln!(out, "  {} — {:?}, {end}{names}: {}", outcome.code, outcome.stage, outcome.meaning);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionCancellationRefusal {
    UnknownTicket,
    AlreadyTerminal,
    UnknownDomain,
    Unsupported,
    ApplicationStarted,
    OwnerRefused,
    /// The operation that admitted the ticket holds no work for it: the
    /// owner lost it, and a cancellation cannot vouch that nothing follows.
    WorkNotHeld,
}
impl ActionCancellationRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::UnknownTicket => "cancel_unknown_ticket",
            Self::AlreadyTerminal => "cancel_already_terminal",
            Self::UnknownDomain => "cancel_unknown_domain",
            Self::Unsupported => "cancel_unsupported",
            Self::ApplicationStarted => "cancel_application_started",
            Self::OwnerRefused => "cancel_owner_refused",
            Self::WorkNotHeld => "cancel_work_not_held",
        }
    }
}

/// Success means that this action cannot cause a later native mutation.
pub fn cancel_action(world: &mut World, scope: Entity, ticket: &ActionTicket)
    -> Result<(), ActionCancellationRefusal> {
    use ActionCancellationPolicy as Policy;
    use ActionCancellationRefusal as Refusal;
    let mailbox = world.get::<ActionMailbox>(scope).ok_or(Refusal::UnknownTicket)?;
    let pending = mailbox.producers.iter().flat_map(|producer| &producer.pending)
        .find(|pending| &pending.ticket == ticket);
    let Some(pending) = pending else {
        return Err(if mailbox.journal.iter().any(|row| &row.result.ticket == ticket && row.result.terminal) {
            Refusal::AlreadyTerminal
        } else { Refusal::UnknownTicket });
    };
    let stage = pending.stage;
    let policy = world.get_resource::<ActionDomains>()
        .and_then(|domains| domains.0.get(&ticket.domain)).map(|domain| domain.cancellation).ok_or(Refusal::UnknownDomain)?;
    let recipient = ActionRecipient::of(world, scope).ok_or(Refusal::UnknownTicket)?;
    let reply = ActionReply { recipient, ticket: ticket.clone() };
    match policy {
        Policy::Unsupported => return Err(Refusal::Unsupported),
        Policy::PendingTicket => {
            if !matches!(stage, ActionStage::Submitted | ActionStage::Admitted) {
                return Err(Refusal::ApplicationStarted);
            }
        }
        Policy::Handler(handler) => handler(world, &reply)?,
    }
    let published = publish_action_result(world, Some(&reply), ActionStage::Canceled, true,
        "caller_canceled", "", Vec::new());
    assert!(published, "a cancellation owner changed its recipient or ticket");
    Ok(())
}
