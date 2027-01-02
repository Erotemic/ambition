//! Authored command registry and execution boundary.
//!
//! Domains publish immutable command descriptors during app construction. Runtime
//! callers can only request execution through [`RunAuthoredCommand`];
//! [`run_requested_authored_commands`] is the sole runner. [`AuthoredCommandSet`]
//! runs after core simulation and before `GameplayEffects`, so commands enter the
//! owning domain through its existing typed request bus on the same tick.
//!
//! Commands are namespaced verbs, not an expression language, sequencer, general
//! effect enum, or ECS-component scripting surface.

use std::collections::BTreeMap;

use bevy::prelude::{App, IntoScheduleConfigs, Message, Plugin, Resource, SystemSet, World};

use super::{join_namespaced, split_namespaced, AuthoredArg, ParamSpec};

/// A namespaced identifier for one verb a domain can perform.
///
/// The namespace is the owning domain (`world.set_flag`), and the shape is the
/// one [`ConditionId`](super::ConditionId) uses — see
/// [`super::split_namespaced`] on why that rule lives in one place.
///
/// a separate TYPE from `ConditionId` even though the spelling rule is
/// shared, and that is the point. `world.flag_set` and `world.set_flag` are a
/// question and a verb that differ by a word order; a single id type would make
/// asking the catalog to perform a question, or to answer a verb, a runtime
/// miss instead of a compile error.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommandId(String);

impl CommandId {
    /// Build an id from its domain and its verb.
    ///
    /// panics on a segment containing `.` — an id that can be spelled two
    /// ways is an id that can be published twice.
    pub fn new(domain: &str, verb: &str) -> Self {
        Self(join_namespaced("command", "verb", domain, verb))
    }

    /// Read an id back out of one authored string (`"world.set_flag"`).
    ///
    /// fallible where [`CommandId::new`] panics, and for the same reason
    /// its condition twin is: authored content is exactly the caller that must
    /// never be able to take the process down. A `.yarn` line naming
    /// `worldset_flag` is a typo in content — the right answer is a diagnostic
    /// and nothing happening, not a crash.
    ///
    /// it never repairs. No trimming, no case folding. An id accepted in
    /// two spellings is an id that can be published twice.
    pub fn parse(raw: &str) -> Option<Self> {
        split_namespaced(raw)?;
        Some(Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The owning domain — everything before the first `.`.
    pub fn domain(&self) -> &str {
        self.0.split_once('.').map_or(self.0.as_str(), |(d, _)| d)
    }
}

impl std::fmt::Display for CommandId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a domain publishes about one verb it can perform.
#[derive(Clone, Debug)]
pub struct CommandDescriptor {
    pub id: CommandId,
    /// One line, for an agent choosing between commands.
    pub summary: &'static str,
    pub params: &'static [ParamSpec],
}

/// The command owner distinguishes a queue write from an applied change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandOutcome {
    /// The owning domain performed it.
    Done,
    /// Work entered a native queue, and its owner publishes the result when
    /// the work ends. Only a command published with
    /// [`PublishCommand::publish_deferred_command`] queues: its [`Deferred`]
    /// says what it answers and what a cancellation does to it.
    Queued,
    /// Nothing happened, with a reason written for a human or an agent reading a
    /// diagnostic.
    Refused(String),
}

impl CommandOutcome {
    pub fn refused(reason: impl Into<String>) -> Self {
        Self::Refused(reason.into())
    }

    pub fn is_done(&self) -> bool {
        matches!(self, Self::Done)
    }
}

/// The caller's room and optional action receipt travel with native work.
#[derive(Clone, Debug, Default)]
pub struct CommandContext {
    /// The body and seat at the time of the request. A world command can have neither.
    pub caller: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId>,
    pub seat: Option<u8>,
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    pub reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
}

/// A domain applies a change or writes its existing typed request channel.
pub type CommandRunner = fn(&mut World, &[AuthoredArg], &CommandContext) -> CommandOutcome;

/// When a command asked for its result answers it.
#[derive(Clone, Copy, Debug)]
pub enum CommandAnswers {
    /// When it runs: `applied` when it did, `rejected` when it refused.
    AtOnce,
    /// Later, when its native owner's work ends ([`Deferred`]).
    Later(Deferred),
}

/// A command whose work goes on after it runs, as its native owner declares
/// it: the results that end it, and what a cancellation does.
///
/// A caller that stops waiting (a scene's `Attempt` that runs out) does not
/// cancel the work and does not settle it: the work goes on and still answers
/// its ticket. Only a cancellation stops it ([`DeferredCancel`]).
#[derive(Clone, Copy, Debug)]
pub struct Deferred {
    /// The results the owner publishes, terminal and not.
    pub outcomes: &'static [ambition_platformer2d_shared_tangle::action_results::ActionOutcome],
    pub cancel: DeferredCancel,
}

/// What a cancellation of a deferred command's ticket does. The ticket
/// remembers the command that admitted it, and the cancellation goes to that
/// command's declaration, never to whichever owner recognizes the ticket.
#[derive(Clone, Copy)]
pub enum DeferredCancel {
    /// The work waits in a queue whose consumer checks the pending ticket
    /// before it changes anything, and the queued request holds nothing: a
    /// cancellation before the consumer runs stops it, and nothing is left to
    /// give back. Work that takes or reserves anything when it is admitted
    /// declares an [`Owner`](Self::Owner) instead.
    PendingTicket,
    /// The native owner of the work settles it, as a cancellation policy
    /// handler does ([`ActionCancellationPolicy::Handler`]): `Ok` once it
    /// stopped the work and gave back everything it held (the caller's ticket
    /// is then answered `canceled`); `ApplicationStarted` when the
    /// irreversible part happened; `OwnerRefused` when the work goes on by
    /// itself; `WorkNotHeld` when it holds no work for the ticket.
    ///
    /// [`ActionCancellationPolicy::Handler`]: ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Handler
    Owner(
        fn(
            &mut World,
            &ambition_platformer2d_shared_tangle::action_results::ActionReply,
        ) -> Result<(), ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal>,
    ),
}

impl std::fmt::Debug for DeferredCancel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::PendingTicket => "PendingTicket",
            Self::Owner(_) => "Owner",
        })
    }
}

/// The catalog owns the names and help of the admitted generation.
#[derive(Clone,Debug)]
pub struct PublishedCommand {
    pub id: CommandId,
    pub summary: String,
    pub params: Vec<ParamSpec<String>>,
}

pub type ModuleRunner = fn(&mut World, &PublishedCommand, &[AuthoredArg], &CommandContext) -> CommandOutcome;

#[derive(Clone,Copy)]
enum Runner {
    Native(CommandRunner),
    Module(ModuleRunner),
}

#[derive(Clone)]
struct Registered {
    descriptor: PublishedCommand,
    run: Runner,
    answers: CommandAnswers,
    /// The source file of the call that published it.
    published_at: &'static str,
}

/// The composed, read-only catalog of every verb the installed engine can be
/// told to perform.
///
/// derived and read-only, the same axis the condition catalog sits on: a
/// central *authoritative* census every new domain must edit is the thing to
/// avoid; a central *derived index* domains contribute to is how an agent finds
/// out what it can ask for without reading the engine's source.
///
/// not rollback state, and structurally rather than by promise. Every row
/// is written during plugin build; there is no `&mut` accessor to mutate one
/// with, and no public way to perform one either. A rewind that restored it
/// would restore an identical value.
#[derive(Resource, Clone, Default)]
pub struct CommandCatalog {
    rows: BTreeMap<CommandId, Registered>,
}

impl CommandCatalog {
    /// Publish one command. panics on a duplicate id, at startup, by
    /// design: the alternative is that the winner is whichever plugin happened
    /// to build last.
    ///
    /// PRIVATE ON PURPOSE, and that privacy is what earns this value its
    /// rollback waiver. The only way in is [`PublishCommand`] on `App`, and a
    /// simulation tick holds a `World`, never an `App`. making this `pub` for
    /// convenience would silently convert the waiver into a lie — and this half
    /// is the one where the lie would be expensive, because a mutable registry
    /// of verbs is a registry the simulation could rewrite mid-tick.
    fn publish(&mut self, descriptor: CommandDescriptor, run: CommandRunner, answers: CommandAnswers,
        published_at: &'static str) {
        let id = descriptor.id.clone();
        if let Some(existing) = self.rows.get(&id) {
            panic!(
                "command `{id}` is already published (`{}`); two domains cannot own one id",
                existing.descriptor.summary
            );
        }
        let descriptor = PublishedCommand {
            id: descriptor.id,
            summary: descriptor.summary.into(),
            params: descriptor.params.iter().map(|p| ParamSpec {
                name: p.name.into(), kind: p.kind, summary: p.summary,
            }).collect(),
        };
        self.rows.insert(id, Registered { descriptor, run: Runner::Native(run), answers, published_at });
    }

    pub fn is_native(&self, id: &CommandId) -> bool {
        self.rows.get(id).is_some_and(|row| matches!(row.run, Runner::Native(_)))
    }

    /// Replace the module vocabulary at publication. A refused generation keeps the old rows.
    pub fn replace_modules(&mut self, commands: Vec<PublishedCommand>, run: ModuleRunner, deferred: Deferred) {
        self.rows.retain(|_, row| matches!(row.run, Runner::Native(_)));
        for descriptor in commands {
            let id = descriptor.id.clone();
            let row = Registered {
                descriptor, run: Runner::Module(run), answers: CommandAnswers::Later(deferred), published_at: "module",
            };
            assert!(self.rows.insert(id, row).is_none(), "a module command must have one owner");
        }
    }

    /// The source file of the call that published `id`.
    pub fn published_at(&self, id: &CommandId) -> Option<&'static str> {
        self.rows.get(id).map(|row| row.published_at)
    }

    /// When `id` answers a caller that asked for its result.
    pub fn answers(&self, id: &CommandId) -> Option<CommandAnswers> {
        self.rows.get(id).map(|row| row.answers)
    }

    /// Perform one command.
    ///
    /// PRIVATE, and this is the authority answer. A caller holding the
    /// catalog can read the whole vocabulary and cannot speak a word of it. The
    /// only caller is [`run_requested_authored_commands`], twenty lines below —
    /// so *"when in the frame does an authored verb happen"* has exactly one
    /// answer, and it is a schedule position rather than a convention.
    ///
    /// arity and kinds are checked HERE rather than in each runner, the
    /// same way and for the same reason the condition catalog checks them: fifty
    /// domains each writing the same four lines is fifty chances for one of them
    /// to write them differently.
    fn run(
        &self,
        world: &mut World,
        id: &CommandId,
        args: &[AuthoredArg],
        asked_by: &super::AuthoredAsk,
        context: &CommandContext,
    ) -> CommandOutcome {
        let outcome = self.perform(world, id, args, context);
        // ⛔⛤ **THE SAME ONE DOOR THE CONDITION SIDE RECORDS AT, AND FOR THE
        // SAME REASON — see [`super::AuthoredVerdictLog`].** The verbs land in
        // the SAME ring as the questions, because *"the door did not open when
        // I pressed it"* is a condition's structured `no` followed by a
        // command that never ran, or a satisfied condition followed by a
        // command that refused for its own reason, and which of those it is is
        // the diagnosis. Two rings would make the reader do that join by hand.
        if let Some(log) = world.get_resource::<super::AuthoredVerdictLog>() {
            log.record(super::AuthoredVerdict::Ran(super::CommandVerdict {
                id: id.clone(),
                args: args.to_vec(),
                asked_by: asked_by.clone(),
                outcome: outcome.clone(),
                stamp: super::verdict_stamp(world),
            }));
        }
        outcome
    }

    /// The verb itself, with no diagnostic on the path: arity, kinds, then the
    /// owning domain.
    fn perform(&self, world: &mut World, id: &CommandId, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
        let Some(row) = self.rows.get(id) else {
            return CommandOutcome::refused(format!(
                "no command `{id}` is published; the installed engine knows {} others",
                self.rows.len()
            ));
        };
        let expected = &row.descriptor.params;
        if args.len() != expected.len() {
            return CommandOutcome::refused(format!(
                "`{id}` takes {} argument(s) ({}), got {}",
                expected.len(),
                expected
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                args.len()
            ));
        }
        for (spec, arg) in expected.iter().zip(args) {
            if let Some(why) = spec.kind.refuses(arg) {
                return CommandOutcome::refused(format!("`{id}` argument `{}` {why}", spec.name));
            }
        }
        let outcome = match row.run {
            Runner::Native(run) => run(world, args, context),
            Runner::Module(run) => run(world, &row.descriptor, args, context),
        };
        if outcome == CommandOutcome::Queued && matches!(row.answers, CommandAnswers::AtOnce) {
            // Nothing declares how this work ends or is canceled.
            tracing::error!(
                target: "ambition_authored_logic",
                "command `{id}` queued work but is published to answer at once; publish it with \
                 `publish_deferred_command`"
            );
            debug_assert!(false, "command `{id}` queued work but is published to answer at once");
        }
        outcome
    }

    /// Every published command, in id order.
    ///
    /// ordered because this is what a diagnostic prints and what a test
    /// compares.
    pub fn describe_all(&self) -> impl Iterator<Item = &PublishedCommand> {
        self.rows.values().map(|row| &row.descriptor)
    }

    pub fn describe(&self, id: &CommandId) -> Option<&PublishedCommand> {
        self.rows.get(id).map(|row| &row.descriptor)
    }

    /// Every command owned by one domain.
    pub fn describe_domain<'a>(
        &'a self,
        domain: &'a str,
    ) -> impl Iterator<Item = &'a PublishedCommand> + 'a {
        self.describe_all()
            .filter(move |descriptor| descriptor.id.domain() == domain)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// Publish a command from a domain's own plugin.
///
/// this trait is the entire contract surface a provider needs, which is
/// what makes the no-central-enum claim testable: a crate that can call this can
/// publish a command, and it never names another domain to do so.
pub trait PublishCommand {
    /// Publish a command that answers when it runs.
    fn publish_command(&mut self, descriptor: CommandDescriptor, run: CommandRunner) -> &mut Self;

    /// Publish a command whose work goes on after it runs (it returns
    /// [`CommandOutcome::Queued`] when asked for a result), with what it
    /// answers and what a cancellation does to it.
    fn publish_deferred_command(&mut self, descriptor: CommandDescriptor, run: CommandRunner, deferred: Deferred) -> &mut Self;
}

impl PublishCommand for App {
    #[track_caller]
    fn publish_command(&mut self, descriptor: CommandDescriptor, run: CommandRunner) -> &mut Self {
        self.init_resource::<CommandCatalog>();
        self.world_mut()
            .resource_mut::<CommandCatalog>()
            .publish(descriptor, run, CommandAnswers::AtOnce, std::panic::Location::caller().file());
        self
    }

    #[track_caller]
    fn publish_deferred_command(&mut self, descriptor: CommandDescriptor, run: CommandRunner, deferred: Deferred) -> &mut Self {
        self.init_resource::<CommandCatalog>();
        self.world_mut()
            .resource_mut::<CommandCatalog>()
            .publish(descriptor, run, CommandAnswers::Later(deferred), std::panic::Location::caller().file());
        self
    }
}

/// The cancellation of an `authored.command` ticket, by the work's state.
///
/// Not run yet: the runner skips a request whose ticket is no longer pending,
/// so it is stopped. Run and answered at once: the ticket is terminal, and
/// nothing reaches here. Queued: the ticket names the command that admitted
/// it ([`admit_action_into`](ambition_platformer2d_shared_tangle::action_results::admit_action_into)), and
/// that command's declaration answers ([`DeferredCancel`]). A ticket admitted
/// without a deferred command to answer for it is refused: nothing can vouch
/// that its work is stopped.
fn cancel_authored_command(
    world: &mut World,
    reply: &ambition_platformer2d_shared_tangle::action_results::ActionReply,
) -> Result<(), ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal> {
    use ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal as Refusal;
    use ambition_extension_sdk::action::ActionStage;
    let stage = ambition_platformer2d_shared_tangle::action_results::pending_stage(world, reply).ok_or(Refusal::AlreadyTerminal)?;
    if stage == ActionStage::Submitted {
        return Ok(());
    }
    let operation = ambition_platformer2d_shared_tangle::action_results::pending_operation(world, reply);
    let answers = operation
        .as_deref()
        .and_then(CommandId::parse)
        .and_then(|id| world.get_resource::<CommandCatalog>()?.answers(&id));
    match answers {
        Some(CommandAnswers::Later(Deferred { cancel: DeferredCancel::PendingTicket, .. })) => {
            if stage == ActionStage::Admitted { Ok(()) } else { Err(Refusal::ApplicationStarted) }
        }
        Some(CommandAnswers::Later(Deferred { cancel: DeferredCancel::Owner(owner), .. })) => owner(world, reply),
        Some(CommandAnswers::AtOnce) | None => {
            tracing::error!(
                target: "ambition_authored_logic",
                "an authored command ticket stands {stage:?} under {operation:?}, which declares no deferred work"
            );
            Err(Refusal::WorkNotHeld)
        }
    }
}

/// Ask for an authored command to be performed.
///
/// a requester outside the simulation must NOT write this channel
/// directly. The Yarn runner executes in `Update`, outside rollback; a write
/// from there is wiped by the next rewind and never re-derived. It goes through
/// `ambition_conversation`'s narrative-input ledger like every other narrative
/// fact, which stamps the tick it applies from.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct RunAuthoredCommand {
    /// The body and seat at the time of the request. A world command can have neither.
    pub caller: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId>,
    pub seat: Option<u8>,
    pub id: CommandId,
    pub args: Vec<AuthoredArg>,
    /// Which authored thing asked for it. Carried on the REQUEST rather than
    /// derived at the pump, because the pump is one system draining a channel
    /// and by then every requester looks the same. See
    /// [`super::AuthoredAsk`].
    pub asked_by: super::AuthoredAsk,
    /// The live room it was asked in; `None` for a request that is no room's.
    /// See [`CommandRunner`].
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    pub reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
}

impl RunAuthoredCommand {
    pub fn new(id: CommandId, args: Vec<AuthoredArg>, asked_by: super::AuthoredAsk) -> Self {
        Self {
            id,
            args,
            asked_by,
            caller: None,
            seat: None,
            room: None,
            reply: None,
        }
    }

    pub fn with_reply(mut self, reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>) -> Self {
        self.reply = reply;
        self
    }

    /// This request, asked in live room `room`.
    pub fn in_room(mut self, room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>) -> Self {
        self.room = room;
        self
    }
}

/// When in the frame an authored verb happens.
///
/// one set, so the answer to *"when does authored content's effect land"* is
/// a schedule position anyone can read, rather than a property of whichever
/// system happened to request it. See this module's header on why the window is
/// after the core simulation and before the domain effect buses are routed.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AuthoredCommandSet;

/// Perform every command asked for this tick. (sim)
///
/// EXCLUSIVE, and it has to be. A runner takes `&mut World` because the
/// catalog cannot know which domain's state a verb touches. That is one schedule
/// sync point per frame for the whole authored-command vocabulary — the shape
/// to refuse is one exclusive system per command, which is the version of this
/// that gets slow without anybody noticing which change did it.
///
/// it DRAINS rather than reading with a cursor, and that is a determinism
/// choice. A `MessageReader`'s cursor is `Local` state GGRS never rewinds, so
/// after a load it resumes wherever an abandoned future left it. This system
/// holds no `Local` at all: what is in the buffer when it runs is what it
/// performs, and the buffer is empty afterwards. A request written inside an
/// earlier tick is dropped, as a rewind would drop it (the in-tick contract,
/// [`ambition_platformer2d_shared_tangle::in_tick_messages`]).
pub fn run_requested_authored_commands(world: &mut World) {
    let Some(messages) = world.get_resource::<bevy::ecs::message::Messages<RunAuthoredCommand>>() else {
        return;
    };
    let ids = ambition_platformer2d_shared_tangle::in_tick_messages::held_message_ids(messages);
    // Every tick, empty or not: the contract tells a skipped tick from a late writer.
    let stale = ambition_platformer2d_shared_tangle::in_tick_messages::admit_drained::<RunAuthoredCommand>(
        world,
        "run_requested_authored_commands",
        ids.clone(),
    );
    if ids.is_empty() {
        return;
    }
    let mut messages = world.resource_mut::<bevy::ecs::message::Messages<RunAuthoredCommand>>();
    let requests: Vec<RunAuthoredCommand> = messages.drain().skip(stale).collect();
    if requests.is_empty() {
        return;
    }
    if !world.contains_resource::<CommandCatalog>() {
        tracing::warn!(
            target: "ambition_authored_logic",
            "{} authored command(s) were requested but no domain in this composition \
             has published any command",
            requests.len(),
        );
        for request in requests {
            ambition_platformer2d_shared_tangle::action_results::publish_action_result(world, request.reply.as_ref(),
                ambition_extension_sdk::action::ActionStage::Rejected, true,
                "no_command_catalog", "No command catalog is installed.", Vec::new());
        }
        return;
    }
    world.resource_scope::<CommandCatalog, _>(|world, catalog| {
        for request in requests {
            use ambition_platformer2d_shared_tangle::action_results::{action_is_pending, publish_action_result};
            use ambition_extension_sdk::action::ActionStage;
            if !action_is_pending(world, request.reply.as_ref()) { continue; }
            let context = CommandContext {
                room: request.room, reply: request.reply, caller: request.caller, seat: request.seat,
            };
            let outcome = catalog.run(world, &request.id, &request.args, &request.asked_by, &context);
            match outcome {
                CommandOutcome::Refused(reason) => {
                    publish_action_result(world, context.reply.as_ref(), ActionStage::Rejected, true,
                        "command_refused", reason.clone(), Vec::new());
                    tracing::warn!(target: "ambition_authored_logic", "authored command `{}` was refused: {reason}", request.id);
                }
                CommandOutcome::Done | CommandOutcome::Queued => {
                    if let Some(reply) = context.reply.as_ref() {
                        ambition_platformer2d_shared_tangle::action_results::admit_action_into(world, reply, request.id.as_str(), "command_admitted");
                    }
                    if outcome == CommandOutcome::Done {
                        publish_action_result(world, context.reply.as_ref(), ActionStage::Applied, true,
                            "command_applied", "", Vec::new());
                    }
                }
            }
        }
    });
}

/// Installs the channel, the set and the one runner.
///
/// it publishes NO command, which is the same separation the condition
/// half keeps: this is the machinery, and a domain adds its verbs from its own
/// plugin with [`PublishCommand`] and no edit here.
pub struct AuthoredCommandPlugin;

impl Plugin for AuthoredCommandPlugin {
    fn build(&self, app: &mut App) {
        // Undeclared on purpose: a queued command ends with the code its
        // verb's own plugin chooses, and verbs are added without an edit here.
        ambition_platformer2d_shared_tangle::action_results::register_action_domain(app, "authored.command",
            ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Handler(cancel_authored_command));
        use ambition_platformer2d_shared_tangle::schedule::{
            GameplaySimulationRoot, Platformer2dSimulationPhase, SimScheduleExt as _,
        };

        let sim = app.sim_schedule();
        // An in-tick channel: every writer runs before the runner in the tick.
        ambition_platformer2d_shared_tangle::in_tick_messages::watch_in_tick_message::<RunAuthoredCommand>(app);
        app.init_resource::<CommandCatalog>()
            .add_message::<RunAuthoredCommand>()
            .configure_sets(
                sim,
                // Run after the cutscene writes its commands and before
                // gameplay effects use them. A rewind clears the queue.
                AuthoredCommandSet
                    .in_set(GameplaySimulationRoot)
                    .after(Platformer2dSimulationPhase::Cutscene)
                    .before(Platformer2dSimulationPhase::GameplayEffects),
            )
            .add_systems(
                sim,
                run_requested_authored_commands
                    .run_if(ambition_platformer2d_core::a_message_waits::<RunAuthoredCommand>)
                    .in_set(AuthoredCommandSet),
            );
    }
}

#[cfg(test)]
mod tests;
