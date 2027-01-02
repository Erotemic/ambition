//! Extensible authored condition and command contracts.
//!
//! Domains register condition ids that evaluate from `&World` and command ids
//! that mutate through the command runner; adding a domain does not require a
//! central operation enum. Both sides share scalar [`AuthoredArg`] vocabulary
//! and `<domain>.<leaf>` id spelling. Conditions remain domain-owned questions,
//! not expressions over ECS component layout, and commands remain separately
//! scheduled/authorized mutations.

use std::collections::BTreeMap;

use bevy::prelude::{App, Resource, World};

use ambition_platformer2d_shared_tangle::sim_id::SimId;

pub mod commands;
pub mod prepared;
pub mod rollback_registration;

/// A host asks to run a command in the primary participant's room on the stamped tick.
#[derive(bevy::prelude::Message, Clone)]
pub struct AskedLine(pub String);

pub use commands::{
    AuthoredCommandPlugin, AuthoredCommandSet, CommandAnswers, CommandCatalog, CommandDescriptor, CommandId,
    CommandContext, CommandOutcome, CommandRunner, Deferred, DeferredCancel, PublishCommand, RunAuthoredCommand,
};
pub use prepared::{prepare_authored_arg, PreparationError, PreparedCommand, PreparedCondition};

/// The one spelling rule both halves obey: `<domain>.<leaf>`, exactly one
/// dot, neither side empty.
///
///  it lives here once because a condition id and a command id are the same
/// SHAPE with different meanings. Two copies would be two chances to disagree
/// about whether `a.b.c` is legal — and the day they disagreed, an id that
/// parsed on one side and not the other would look like a missing registration.
fn split_namespaced(raw: &str) -> Option<(&str, &str)> {
    let (domain, leaf) = raw.split_once('.')?;
    if domain.is_empty() || leaf.is_empty() || leaf.contains('.') {
        return None;
    }
    Some((domain, leaf))
}

/// Build a namespaced id, asserting the spelling rule.
///
///  panics, and the two nouns exist so the panic names the caller's world:
/// a provider that spelled its own id wrongly is a bug in the engine, and the
/// message should say `condition`/`question` or `command`/`verb` rather than a
/// generic complaint about segments.
fn join_namespaced(noun: &str, leaf_noun: &str, domain: &str, leaf: &str) -> String {
    assert!(
        !domain.is_empty() && !leaf.is_empty(),
        "a {noun} id needs both a domain and a {leaf_noun}, got `{domain}.{leaf}`"
    );
    assert!(
        !domain.contains('.') && !leaf.contains('.'),
        "`.` separates a {noun} id's segments and may not appear inside one: \
         `{domain}.{leaf}`"
    );
    format!("{domain}.{leaf}")
}

/// A namespaced identifier for one condition a domain can answer.
///
/// The namespace is the owning domain (`custody.is_held`, `world.flag_set`), and
/// it is a convention this type enforces rather than merely documents: two
/// domains that both wanted `is_held` would otherwise collide silently at
/// registration, and the loser would be whichever plugin happened to build last.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConditionId(String);

impl ConditionId {
    /// Build an id from its domain and its question.
    ///
    ///  panics on a segment containing `.`, because an id that can be
    /// spelled two ways is an id that can be registered twice.
    pub fn new(domain: &str, question: &str) -> Self {
        Self(join_namespaced("condition", "question", domain, question))
    }

    /// Read an id back out of one authored string (`"world.flag_set"`).
    ///
    ///  this exists because [`ConditionId::new`] PANICS, and authored
    /// content is exactly the caller that must never be able to do that. A
    /// `.yarn` line asking `condition("worldflag_set", …)` is a typo in content,
    /// not a broken invariant in the engine — the right answer is a diagnostic
    /// and an unsatisfied gate, not a crashed game. So the fallible road in and
    /// the asserting road in are two functions rather than one function with a
    /// mode.
    ///
    ///  it never repairs. No trimming, no case folding, no "did you mean".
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

impl std::fmt::Display for ConditionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// What kind of value one condition argument carries.
///
/// Deliberately tiny.  this is the *scalar* vocabulary, not the operation
/// vocabulary — see this module's header on why extending it is not the thing
/// the no-central-enum rule forbids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    /// A prepared reference to a runtime occurrence.
    ///
    ///  a [`SimId`], never a raw string and never an `Entity`. A string
    /// makes the rule un-renameable and un-validatable; an `Entity` is a slot in
    /// an allocator that does not survive the thing it names.
    Reference,
    /// An authored string, such as a flag or mechanism id.
    ///
    /// Preparation cannot validate it against a world-owned roster.
    /// An evaluator with a roster must report an unknown name as
    /// `Unanswerable`, not as an ordinary false condition. Where the
    /// roster is not available at evaluation, authored-content validation
    /// must check it. Free-form flags need no such roster.
    Name,
    Number,
    Truth,
    /// One body or a population of them. A character id (`npc_creator`)
    /// asks the domain to select that character's population; `@role`
    /// names an occurrence the invocation binds before the call runs
    /// ([`PreparedCondition::bound`]). After binding the argument is a
    /// [`AuthoredArg::Reference`] and the domain acts on that one body, or
    /// refuses when it is gone. It never falls back to another body of the
    /// same character.
    Individual,
}

impl ParamKind {
    /// Why `arg` cannot be this parameter at evaluation, if it cannot.
    fn refuses(self, arg: &AuthoredArg) -> Option<String> {
        let fits = match (self, arg) {
            (_, AuthoredArg::Role(role)) => {
                return Some(format!("the role `@{role}` was never bound by its invocation"));
            }
            (Self::Individual, AuthoredArg::Name(_) | AuthoredArg::Reference(_) | AuthoredArg::Occupant(..)) => true,
            (kind, arg) => kind == arg.kind(),
        };
        (!fits).then(|| format!("is a {self:?}, got a {:?}", arg.kind()))
    }
}

/// One argument a condition takes.
#[derive(Clone, Copy, Debug)]
pub struct ParamSpec<N = &'static str> {
    pub name: N,
    pub kind: ParamKind,
    /// One line, written for an agent reading the catalog rather than for a
    /// compiler. This is the text that makes discovery useful.
    pub summary: &'static str,
}

/// A prepared argument value. Prepared, so nothing here is parsed on a tick.
#[derive(Clone, Debug, PartialEq)]
pub enum AuthoredArg {
    Reference(SimId),
    Name(String),
    Number(f64),
    Truth(bool),
    /// An `@role` an [`ParamKind::Individual`] parameter was written with,
    /// waiting for its invocation to bind it to a [`SimId`].
    Role(String),
    /// A role an invocation bound in its live room: the body carrying the id
    /// there. Two live instances of one room hold the same authored
    /// placement, so the id alone can name two bodies.
    Occupant(SimId, ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance),
}

/// The occurrences one invocation bound to its roles: a conversation's
/// `talker`, a scene's `brute`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoleBindings {
    rows: Vec<(String, SimId)>,
    /// The live room the invocation runs in, when it runs in one.
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
}

impl RoleBindings {
    /// These bindings for an invocation running in `room`: each role names
    /// the body carrying its id there ([`AuthoredArg::Occupant`]).
    pub fn in_room(mut self, room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>) -> Self {
        self.room = room;
        self
    }

    pub fn bind(mut self, role: impl Into<String>, id: SimId) -> Self {
        let role = role.into();
        self.rows.retain(|(at, _)| *at != role);
        self.rows.push((role, id));
        self
    }

    pub fn get(&self, role: &str) -> Option<&SimId> {
        self.rows.iter().find(|(at, _)| at == role).map(|(_, id)| id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &SimId)> {
        self.rows.iter().map(|(role, id)| (role.as_str(), id))
    }

    /// Replace every role in `args` with its bound occurrence.
    pub fn bind_args(&self, args: &[AuthoredArg]) -> Result<Vec<AuthoredArg>, String> {
        args.iter()
            .map(|arg| match arg {
                AuthoredArg::Role(role) => self.get(role).cloned().map(|id| match self.room {
                    Some(room) => AuthoredArg::Occupant(id, room),
                    None => AuthoredArg::Reference(id),
                }).ok_or_else(|| {
                    let bound: Vec<_> = self.rows.iter().map(|(at, _)| format!("@{at}")).collect();
                    if bound.is_empty() {
                        format!("`@{role}` is not bound: this invocation binds no roles")
                    } else {
                        format!("`@{role}` is not bound: this invocation binds {}", bound.join(", "))
                    }
                }),
                other => Ok(other.clone()),
            })
            .collect()
    }
}

impl AuthoredArg {
    pub fn kind(&self) -> ParamKind {
        match self {
            Self::Reference(_) | Self::Occupant(..) => ParamKind::Reference,
            Self::Name(_) => ParamKind::Name,
            Self::Number(_) => ParamKind::Number,
            Self::Truth(_) => ParamKind::Truth,
            Self::Role(_) => ParamKind::Individual,
        }
    }

    pub fn as_reference(&self) -> Option<&SimId> {
        match self {
            Self::Reference(id) | Self::Occupant(id, _) => Some(id),
            _ => None,
        }
    }

    /// The live room an [`Self::Occupant`] names its body in.
    pub fn occupant_room(&self) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
        match self {
            Self::Occupant(_, room) => Some(*room),
            _ => None,
        }
    }

    pub fn as_name(&self) -> Option<&str> {
        match self {
            Self::Name(name) => Some(name),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }
}

/// What a domain publishes about one question it can answer.
#[derive(Clone, Debug)]
pub struct ConditionDescriptor {
    pub id: ConditionId,
    /// One line, for an agent choosing between conditions.
    pub summary: &'static str,
    pub params: &'static [ParamSpec],
}

/// The answer, and there are THREE of them.
///
///  `Unanswerable` is not a failure mode; it is the reason this is an enum and not a
/// `bool`. *"Is the key held?"* asked about an occurrence that does not exist is not false —
/// false would mean "it exists and nobody has it", and a gate that opens on the negation would
/// swing open for a world that never authored the key at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConditionOutcome {
    Satisfied,
    /// Answered, and the answer is no — WITH the structure that says why (M5).
    NotSatisfied(WhyNot),
    /// The domain could not answer, with a reason written for a human or an
    /// agent reading a diagnostic.
    Unanswerable(String),
}

/// WHY a condition was not satisfied, as structure rather than a log line: the
/// term that blocked it, the object that term names, and that object's state
/// as the domain saw it. A standing lock wall, a dialogue branch that did not
/// open, an agent asking "why not" — all read this instead of re-deriving it.
///
/// Every production evaluator states one; [`ConditionOutcome::from_bool_unexplained`]
/// exists for test fixtures and is grep-able for exactly that reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WhyNot {
    /// The condition (or the sub-question inside it) that answered no, e.g.
    /// `world.flag_set`, `inventory.holds/bag`, `inventory.holds/hand`.
    pub term: String,
    /// The object the term named: a flag id, an item kind, an occurrence.
    pub subject: String,
    /// The subject's current state, in the domain's own words: `unset`,
    /// `bag holds 0 and no player hand wields it`, `in the world at (x, y)`.
    pub observed: String,
}

impl WhyNot {
    pub fn new(
        term: impl Into<String>,
        subject: impl Into<String>,
        observed: impl Into<String>,
    ) -> Self {
        Self {
            term: term.into(),
            subject: subject.into(),
            observed: observed.into(),
        }
    }

    /// The fixture arm: a `no` whose structure nobody stated.
    pub fn unexplained() -> Self {
        Self::new("<unstated>", "<unstated>", "<unstated>")
    }
}

impl std::fmt::Display for WhyNot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} on `{}`: {}", self.term, self.subject, self.observed)
    }
}

impl ConditionOutcome {
    ///  an unanswerable condition is NOT satisfied, and callers that want
    /// the opposite must say so. Folding the third answer into `false` silently
    /// is exactly what the enum exists to prevent.
    pub fn is_satisfied(&self) -> bool {
        matches!(self, Self::Satisfied)
    }

    pub fn unanswerable(reason: impl Into<String>) -> Self {
        Self::Unanswerable(reason.into())
    }

    /// `Satisfied`, or `NotSatisfied` carrying the structure `why` builds —
    /// built lazily, because the satisfied arm never needs it.
    pub fn from_bool(value: bool, why: impl FnOnce() -> WhyNot) -> Self {
        if value {
            Self::Satisfied
        } else {
            Self::NotSatisfied(why())
        }
    }

    /// A `no` with no structure. FIXTURES ONLY: a production evaluator that
    /// reaches for this has a why-not it is not stating, and the grep for this
    /// name is the list of them.
    pub fn from_bool_unexplained(value: bool) -> Self {
        Self::from_bool(value, WhyNot::unexplained)
    }

    /// The structure, when the answer was no.
    pub fn why_not(&self) -> Option<&WhyNot> {
        match self {
            Self::NotSatisfied(why) => Some(why),
            _ => None,
        }
    }
}

/// How a domain answers its own question.
///
///  a plain `fn`, not a boxed closure, and that is deliberate: it keeps the
/// catalog `Clone` and captures nothing, so a registration cannot smuggle state
/// into a value that is supposed to be immutable for the whole run.
///
/// Answer a question about identities, not about a sequence.
///
/// `&World` is sufficient: `World::try_query` (cite-ok: bevy's World, not ours) permits evaluation without
/// exclusive world access. Its `None` arm is
/// meaningful rather than a nuisance: a domain asking about a component no
/// installed plugin registered is genuinely *unanswerable*, not false — which is
/// the same distinction [`ConditionOutcome`] exists to keep.
pub type ConditionEvaluator = fn(&World, &[AuthoredArg]) -> ConditionOutcome;

/// The same question, asked of ONE subject (a body) instead of the population
/// the plain evaluator asks. A route gate whose condition has this form is
/// solid or open per actor (Q54): a wall gated on climbing is open for the body
/// that climbs and solid for the one beside it.
pub type SubjectConditionEvaluator = fn(&World, bevy::prelude::Entity, &[AuthoredArg]) -> ConditionOutcome;

/// The same question as one live room reads it: a room that holds writes of
/// its own until they settle (a boss it saw fall, rewound with it) answers
/// from them, where the plain evaluator answers from what the world has
/// committed. A question whose answer is the same in every room publishes no
/// such form.
pub type RoomConditionEvaluator =
    fn(&World, ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, &[AuthoredArg]) -> ConditionOutcome;

#[derive(Clone)]
struct Registered {
    descriptor: ConditionDescriptor,
    evaluate: ConditionEvaluator,
    /// `None` for a question that is not about one subject (a world flag).
    evaluate_for: Option<SubjectConditionEvaluator>,
    /// `None` for a question every room answers alike.
    evaluate_in: Option<RoomConditionEvaluator>,
    /// The source file of the call that published it.
    published_at: &'static str,
}

/// The composed, read-only catalog of every condition the installed engine can
/// answer.
///
///  derived and read-only is the whole point, and this project has confused
/// this axis before. A central *authoritative* census that every new domain
/// must edit is the thing to avoid; a central *derived index* that domains
/// contribute to is required — it is how an agent finds out what it can ask
/// without reading the engine's source.
///
///  not rollback state, and the reason is structural rather than a promise.
/// Every row is written during plugin build and nothing mutates it afterwards;
/// there is no `&mut` accessor to mutate one with. A rewind that restored it
/// would restore an identical value.
#[derive(Resource, Clone, Default)]
pub struct ConditionCatalog {
    rows: BTreeMap<ConditionId, Registered>,
}

impl ConditionCatalog {
    /// Publish one condition.  panics on a duplicate id, at startup, by
    /// design: the alternative is that the winner is whichever plugin happened
    /// to build last, which is a bug that only appears when a host changes its
    /// plugin order.
    ///
    ///  PRIVATE ON PURPOSE, and that privacy is what earns this value its
    /// rollback waiver. The only way in is [`PublishCondition`] on `App`, and
    /// a simulation tick holds a `World`, never an `App` — so "immutable once
    /// the simulation starts" is a property of the type rather than a promise in
    /// a comment.  making this `pub` for convenience would silently convert the
    /// waiver into a lie.
    fn publish(
        &mut self,
        descriptor: ConditionDescriptor,
        evaluate: ConditionEvaluator,
        evaluate_for: Option<SubjectConditionEvaluator>,
        evaluate_in: Option<RoomConditionEvaluator>,
        published_at: &'static str,
    ) {
        let id = descriptor.id.clone();
        if let Some(existing) = self.rows.get(&id) {
            panic!(
                "condition `{id}` is already published (`{}`); two domains cannot own one id",
                existing.descriptor.summary
            );
        }
        self.rows.insert(
            id,
            Registered {
                descriptor,
                evaluate,
                evaluate_for,
                evaluate_in,
                published_at,
            },
        );
    }

    /// The source file of the call that published `id` (the generated
    /// operation reference names it, so a reader can tell which files a
    /// reference was made from).
    pub fn published_at(&self, id: &ConditionId) -> Option<&'static str> {
        self.rows.get(id).map(|row| row.published_at)
    }

    /// Every published condition, in id order.
    ///
    ///  ordered because this is what a diagnostic prints and what a test
    /// compares; an unordered listing would be a flaky snapshot.
    pub fn describe_all(&self) -> impl Iterator<Item = &ConditionDescriptor> {
        self.rows.values().map(|row| &row.descriptor)
    }

    pub fn describe(&self, id: &ConditionId) -> Option<&ConditionDescriptor> {
        self.rows.get(id).map(|row| &row.descriptor)
    }

    /// Every condition owned by one domain.
    pub fn describe_domain<'a>(
        &'a self,
        domain: &'a str,
    ) -> impl Iterator<Item = &'a ConditionDescriptor> + 'a {
        self.describe_all()
            .filter(move |descriptor| descriptor.id.domain() == domain)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Ask the owning domain.
    ///
    ///  arity and kinds are checked HERE rather than in each evaluator. An
    /// evaluator that had to validate its own arguments would be fifty domains
    /// each writing the same four lines, and the day one of them wrote them
    /// differently the catalog's schema would stop meaning anything.
    pub fn evaluate(
        &self,
        world: &World,
        id: &ConditionId,
        args: &[AuthoredArg],
        asked_by: &AuthoredAsk,
    ) -> ConditionOutcome {
        let outcome = self.answer(world, id, args, None);
        self.record(world, id, args, asked_by, &outcome);
        outcome
    }

    /// [`Self::evaluate`] asked of one subject: the same checks and the same
    /// recorded verdict, answered by the domain's subject form. A condition
    /// with no subject form is unanswerable here; it does not fall back to the
    /// population answer, which would be a claim about a different body.
    pub fn evaluate_of(
        &self,
        world: &World,
        id: &ConditionId,
        subject: bevy::prelude::Entity,
        args: &[AuthoredArg],
        asked_by: &AuthoredAsk,
    ) -> ConditionOutcome {
        let outcome = self.answer(world, id, args, Some(subject));
        self.record(world, id, args, asked_by, &outcome);
        outcome
    }

    fn record(&self, world: &World, id: &ConditionId, args: &[AuthoredArg], asked_by: &AuthoredAsk, outcome: &ConditionOutcome) {
        // ⛔⛤ **ONE DOOR, ONE RECORDER — AND THAT INCLUDES THE REFUSALS THIS
        // FUNCTION ISSUES ITSELF.** A misspelled id and a wrong argument kind
        // never reach a domain, so an evaluator-side recorder would miss
        // exactly the answers whose caller is least able to explain them. See
        // [`AuthoredVerdictLog`] for why this is not at the twelve call
        // sites.
        if let Some(log) = world.get_resource::<AuthoredVerdictLog>() {
            log.record(AuthoredVerdict::Asked(ConditionVerdict {
                id: id.clone(),
                args: args.to_vec(),
                asked_by: asked_by.clone(),
                outcome: outcome.clone(),
                stamp: verdict_stamp(world),
            }));
        }
    }

    /// Whether `id` can be asked of one subject.
    pub fn answers_for_a_subject(&self, id: &ConditionId) -> bool {
        self.rows.get(id).is_some_and(|row| row.evaluate_for.is_some())
    }

    /// Whether `id` is answered as each room reads it
    /// ([`RoomConditionEvaluator`]).
    pub fn answers_in_a_room(&self, id: &ConditionId) -> bool {
        self.rows.get(id).is_some_and(|row| row.evaluate_in.is_some())
    }

    /// [`Self::evaluate`] asked in the live room `room`: the domain's room
    /// form when it publishes one, else its plain answer. The same checks and
    /// the same recorded verdict.
    pub fn evaluate_in(
        &self,
        world: &World,
        id: &ConditionId,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        args: &[AuthoredArg],
        asked_by: &AuthoredAsk,
    ) -> ConditionOutcome {
        let outcome = self.answer_in(world, id, args, None, room);
        self.record(world, id, args, asked_by, &outcome);
        outcome
    }

    /// Ask a prepared question of one subject. `None` when the condition has
    /// no subject form, so the caller keeps the population answer. Private:
    /// the only way in is [`Self::ask_for`], whose arguments were checked when
    /// the question was prepared.
    fn evaluate_for(
        &self,
        world: &World,
        id: &ConditionId,
        subject: bevy::prelude::Entity,
        args: &[AuthoredArg],
    ) -> Option<ConditionOutcome> {
        let evaluate_for = self.rows.get(id)?.evaluate_for?;
        Some(evaluate_for(world, subject, args))
    }

    /// The answer itself, with no diagnostic on the path: arity, kinds, then
    /// the owning domain.
    fn answer(
        &self,
        world: &World,
        id: &ConditionId,
        args: &[AuthoredArg],
        subject: Option<bevy::prelude::Entity>,
    ) -> ConditionOutcome {
        self.answer_in(world, id, args, subject, None)
    }

    /// [`Self::answer`], in the live room `room` when there is one: a
    /// question with a room form answers as that room reads it.
    fn answer_in(
        &self,
        world: &World,
        id: &ConditionId,
        args: &[AuthoredArg],
        subject: Option<bevy::prelude::Entity>,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> ConditionOutcome {
        let Some(row) = self.rows.get(id) else {
            return ConditionOutcome::unanswerable(format!(
                "no condition `{id}` is published; the installed engine knows {} others",
                self.rows.len()
            ));
        };
        let expected = row.descriptor.params;
        if args.len() != expected.len() {
            return ConditionOutcome::unanswerable(format!(
                "`{id}` takes {} argument(s) ({}), got {}",
                expected.len(),
                expected
                    .iter()
                    .map(|p| p.name)
                    .collect::<Vec<_>>()
                    .join(", "),
                args.len()
            ));
        }
        for (spec, arg) in expected.iter().zip(args) {
            if let Some(why) = spec.kind.refuses(arg) {
                return ConditionOutcome::unanswerable(format!("`{id}` argument `{}` {why}", spec.name));
            }
        }
        match (subject, row.evaluate_for) {
            (None, _) => match room.zip(row.evaluate_in) {
                Some((room, evaluate_in)) => evaluate_in(world, room, args),
                None => (row.evaluate)(world, args),
            },
            (Some(subject), Some(evaluate_for)) => evaluate_for(world, subject, args),
            (Some(_), None) => ConditionOutcome::unanswerable(format!("`{id}` cannot be asked of one subject")),
        }
    }
}

/// Optional diagnostic stream for authored conditions and commands.
///
/// The condition catalog records verdicts at the evaluation boundary,
/// including unknown arguments. Callers need not duplicate this logic.
///
/// This log is not simulation state. Simulation must not read it, and
/// the order of evaluations from independent systems is not stable.
/// Install the resource only where diagnostics are requested.
#[derive(Resource)]
pub struct AuthoredVerdictLog {
    entries: std::sync::Mutex<std::collections::VecDeque<AuthoredVerdict>>,
    capacity: usize,
}

/// One entry: a question that was answered, or a verb that was attempted.
#[derive(Clone, Debug, PartialEq)]
pub enum AuthoredVerdict {
    Asked(ConditionVerdict),
    Ran(CommandVerdict),
}

impl AuthoredVerdict {
    /// The arguments this invocation carried — the half of its identity that
    /// the id does not supply.
    pub fn args(&self) -> &[AuthoredArg] {
        match self {
            Self::Asked(v) => &v.args,
            Self::Ran(v) => &v.args,
        }
    }

    pub fn stamp(&self) -> VerdictStamp {
        match self {
            Self::Asked(v) => v.stamp,
            Self::Ran(v) => v.stamp,
        }
    }

    /// Which authored thing asked — the half of the identity that the id and
    /// the arguments do not carry. See [`AuthoredAsk`].
    pub fn asked_by(&self) -> &AuthoredAsk {
        match self {
            Self::Asked(v) => &v.asked_by,
            Self::Ran(v) => &v.asked_by,
        }
    }

    fn stamp_mut(&mut self) -> &mut VerdictStamp {
        match self {
            Self::Asked(v) => &mut v.stamp,
            Self::Ran(v) => &mut v.stamp,
        }
    }

    /// Was this recorded on `(session, frame)`?
    ///
    /// The key a rollback pass CLEARS. See [`AuthoredVerdictLog::begin_pass`]
    /// for why it is the frame and not the call.
    fn recorded_on(&self, session: u64, frame: i32) -> bool {
        self.stamp().simulation == Some((session, frame))
    }
}

/// Rollback identity and confirmation status for a diagnostic verdict.
///
/// Re-simulation replaces the whole batch for `(session, frame)` in
/// `AuthoredVerdictLog::begin_pass`, since a corrected frame may evaluate
/// a different set of conditions. `None` marks a non-rollback host; its
/// verdicts are not cleared by a rollback pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VerdictStamp {
    /// `(rollback session generation, simulation frame)`, or `None` when no
    /// rollback host is installed.
    pub simulation: Option<(u64, i32)>,
    /// Was the frame this answer was produced on already settled?
    ///
    /// ⚠ **A SPECULATIVE `true` IS IMPOSSIBLE AND A SPECULATIVE `false` IS
    /// NOT A VERDICT ABOUT THE RULE.** A reader treating an unconfirmed entry
    /// as history is reading a guess; the replacement rule above means the
    /// entry it eventually reads is the corrected one, and this says whether
    /// that has happened yet.
    pub confirmed: bool,
}

/// **WHO ASKED, WHICH NEITHER THE ID NOR THE ARGUMENTS SAY.**
///
/// ⛔⛤ **A STREAM OF AUTHORED ACTIONS THAT CANNOT NAME THEIR AUTHOR IS A
/// STREAM OF ANONYMOUS ONES — THE OPEN HALF OF M5, CLOSED 2026-09-21.** The
/// ring recorded `world.flag_set("cellar_key") -> no` and nothing else. Two
/// neighbouring entries could belong to one dialogue node working through its
/// conditions, or to a lock wall and a shop line that happen to ask about the
/// same flag in the same tick, and an agent reading the stream had no way to
/// tell — so *"why is this door shut"* could only be answered by grepping for
/// everything in the game that mentions that flag.
///
/// ⚠ **THE KIND IS AN OPEN `&'static str`, LIKE [`ConditionId`]'S DOMAIN.** A
/// closed enum would be the central registry this whole contract exists to
/// avoid: a domain publishes its own questions and nothing central learns they
/// exist, so a domain that starts ASKING them must not have to register that
/// either. `lock_wall`, `dialogue`, `shop_line`, `switch`.
///
/// ⚠ **IT DOES NOT MAKE AN INVOCATION UNIQUE, AND MUST NOT BE READ AS IF IT
/// DID.** One lock wall asking one question twice in one frame is two entries
/// with one `AuthoredAsk`, which is honest: they were two askings by one
/// source. What it adds is that a DIFFERENT source's identical question is no
/// longer indistinguishable from a repeat.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AuthoredAsk {
    kind: &'static str,
    /// Shared: one that asks every tick keeps its ask, and a clone copies no text.
    subject: std::sync::Arc<str>,
}

impl AuthoredAsk {
    /// `kind` names the sort of authored thing (`lock_wall`, `dialogue`);
    /// `subject` names WHICH one, spelled as the author would recognise it.
    pub fn new(kind: &'static str, subject: impl Into<std::sync::Arc<str>>) -> Self {
        Self {
            kind,
            subject: subject.into(),
        }
    }

    pub fn kind(&self) -> &'static str {
        self.kind
    }

    pub fn subject(&self) -> &str {
        &self.subject
    }
}

impl std::fmt::Display for AuthoredAsk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.kind, self.subject)
    }
}

/// ⛔⛤ **HAND-WRITTEN, BECAUSE THE DERIVE BUILT A STATE THIS TYPE SAYS IS
/// IMPOSSIBLE — REVIEWED 2026-09-20.** `#[derive(Default)]` produced
/// `{ simulation: None, confirmed: false }`, and `None` means NO ROLLBACK
/// HOST, which the boundary's own module defines as *"confirm everything"*.
/// The public default therefore contradicted the field docs two lines above
/// it. Not a shipped defect — [`verdict_stamp`] never used it — but a
/// fixture reaching for `default()` was being handed a world that cannot
/// exist.
impl Default for VerdictStamp {
    fn default() -> Self {
        Self {
            simulation: None,
            confirmed: true,
        }
    }
}

impl std::fmt::Display for AuthoredVerdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Asked(v) => write!(f, "{v}"),
            Self::Ran(v) => write!(f, "{v}"),
        }
    }
}

/// One attempted verb: the id, the arguments, and what the owning domain did.
///
/// ⚠ `PartialEq` without `Eq`, because [`AuthoredArg::Number`] is an `f64`.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandVerdict {
    pub id: CommandId,
    pub args: Vec<AuthoredArg>,
    /// Which authored thing asked for it. See [`AuthoredAsk`].
    pub asked_by: AuthoredAsk,
    pub outcome: CommandOutcome,
    pub stamp: VerdictStamp,
}

impl CommandVerdict {
    /// The reason nothing happened, when nothing did.
    pub fn refusal(&self) -> Option<&str> {
        match &self.outcome {
            CommandOutcome::Done | CommandOutcome::Queued => None,
            CommandOutcome::Refused(reason) => Some(reason),
        }
    }
}

impl std::fmt::Display for CommandVerdict {
    /// The source leads, for the reason [`ConditionVerdict`]'s does.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}(", self.asked_by, self.id)?;
        for (i, arg) in self.args.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            render_arg(f, arg)?;
        }
        write!(f, ") => ")?;
        match &self.outcome {
            CommandOutcome::Done => write!(f, "done"),
            CommandOutcome::Queued => write!(f, "queued"),
            CommandOutcome::Refused(reason) => write!(f, "refused: {reason}"),
        }
    }
}

fn render_arg(f: &mut std::fmt::Formatter<'_>, arg: &AuthoredArg) -> std::fmt::Result {
    match arg {
        AuthoredArg::Reference(id) => write!(f, "{id}"),
        AuthoredArg::Name(name) => write!(f, "{name:?}"),
        AuthoredArg::Number(n) => write!(f, "{n}"),
        AuthoredArg::Truth(t) => write!(f, "{t}"),
        AuthoredArg::Role(role) => write!(f, "@{role}"),
        AuthoredArg::Occupant(id, room) => write!(f, "{id} in live room {}", room.ordinal()),
    }
}

/// One answered question: the id, the arguments it was asked with, and the
/// outcome the owning domain returned.
#[derive(Clone, Debug, PartialEq)]
pub struct ConditionVerdict {
    pub id: ConditionId,
    pub args: Vec<AuthoredArg>,
    /// Which authored thing asked. See [`AuthoredAsk`].
    pub asked_by: AuthoredAsk,
    pub outcome: ConditionOutcome,
    pub stamp: VerdictStamp,
}

impl ConditionVerdict {
    /// The structure behind a `no`, when the answer was one.
    pub fn why_not(&self) -> Option<&WhyNot> {
        self.outcome.why_not()
    }
}

impl std::fmt::Display for ConditionVerdict {
    /// ⚠ **THE SOURCE LEADS.** A reader scanning the stream is looking for
    /// one authored interaction's entries among everybody else's, and a
    /// prefix is what makes that scannable — `lock_wall:cellar_gate
    /// world.flag_set("cellar_key") => no, …`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}(", self.asked_by, self.id)?;
        for (i, arg) in self.args.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            render_arg(f, arg)?;
        }
        write!(f, ") => ")?;
        match &self.outcome {
            ConditionOutcome::Satisfied => write!(f, "yes"),
            ConditionOutcome::NotSatisfied(why) => write!(f, "no, {why}"),
            ConditionOutcome::Unanswerable(reason) => write!(f, "unanswerable: {reason}"),
        }
    }
}

impl Default for AuthoredVerdictLog {
    fn default() -> Self {
        Self::with_capacity(Self::DEFAULT_CAPACITY)
    }
}

impl AuthoredVerdictLog {
    /// ⚠ A BOUND, NOT A BUDGET. A gated wall asks its condition every sync, so
    /// an unbounded log is a leak measured in ticks. This is large enough that
    /// a question asked once during a transition survives the walls asking
    /// theirs for a few frames afterwards, and small enough to be free.
    pub const DEFAULT_CAPACITY: usize = 256;

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: std::sync::Mutex::new(std::collections::VecDeque::new()),
            capacity: capacity.max(1),
        }
    }

    /// ⚠ **A POISONED LOCK IS DROPPED, NOT PROPAGATED.** Another thread
    /// panicking while holding a diagnostic's lock must not turn every
    /// subsequent condition evaluation into a panic — the engine would die of
    /// its own instrument. The record is lost and the simulation continues,
    /// which is the correct ordering of those two costs.
    pub fn record(&self, verdict: AuthoredVerdict) {
        let Ok(mut entries) = self.entries.lock() else {
            return;
        };
        // ⛔⛤ **APPEND, ALWAYS — AND THIS MATCHED `(id, args, frame)` AND
        // OVERWROTE UNTIL A REVIEW SHOWED THAT IS NOT AN OCCURRENCE KEY
        // (2026-09-20).** The engine accepts a command buffer holding
        // `world.set_flag("x")` twice in ONE frame and runs both; two
        // authored sources can ask one condition with one argument list in
        // one frame. The old rule read the second as a rollback correction of
        // the first, so the log claimed one thing happened where two did — a
        // stream describing itself as the interleaved order of authored
        // actions cannot represent multiplicity and be wrong about it.
        //
        // ⭐ THE REPLACEMENT IS PER FRAME, NOT PER CALL: see
        // [`Self::begin_pass`]. `GameplayTraceBuffer`'s analogy runs out
        // here — that buffer holds ONE observation per `(session, frame)` and
        // this one holds arbitrarily many, so matching individual entries was
        // borrowing a key from a stream of a different shape.
        if entries.len() == self.capacity {
            entries.pop_front();
        }
        entries.push_back(verdict);
    }

    /// A new simulation pass over `frame` is about to run: drop what the last
    /// pass over it recorded.
    ///
    /// ⛔⛤ **THE UNIT OF ROLLBACK REPLACEMENT IS THE FRAME'S WHOLE BATCH.** A
    /// re-simulated frame may ask different questions in a different order and
    /// may ask one question a different NUMBER of times, so there is no
    /// entry-to-entry correspondence between the abandoned pass and the
    /// corrected one to match on. An execution-order ordinal would invent
    /// one, and conditions evaluate from `&World` — two systems may ask in
    /// parallel, so that ordinal would not be stable. Clearing the frame and
    /// letting it refill is the only replacement this stream's shape
    /// supports.
    ///
    /// ⚠ A frame the corrected pass asks NOTHING on ends up empty rather than
    /// holding the abandoned pass's entries, which is the point: those
    /// questions were never asked in the history that survived.
    ///
    /// Returns how many entries it dropped, so a caller can witness that a
    /// rollback actually cleared something.
    pub fn begin_pass(&self, session: u64, frame: i32) -> usize {
        let Ok(mut entries) = self.entries.lock() else {
            return 0;
        };
        let before = entries.len();
        entries.retain(|entry| !entry.recorded_on(session, frame));
        before - entries.len()
    }

    /// Re-stamp every entry whose frame the host has since confirmed.
    ///
    /// ⚠ **CONFIRMATION ARRIVES AFTER THE ANSWER DOES**, so an entry recorded
    /// on a speculative frame stays marked speculative until something tells
    /// the ring otherwise. A reader that only ever saw `confirmed: false`
    /// would conclude the engine never settles.
    pub fn confirm_through(&self, session: u64, confirmed_frame: i32) {
        let Ok(mut entries) = self.entries.lock() else {
            return;
        };
        for entry in entries.iter_mut() {
            let stamp = entry.stamp();
            if stamp.confirmed {
                continue;
            }
            if matches!(stamp.simulation, Some((s, f)) if s == session && f <= confirmed_frame) {
                entry.stamp_mut().confirmed = true;
            }
        }
    }

    /// Every verdict still in the ring, oldest first — questions and verbs
    /// interleaved in the order they were recorded.
    pub fn recent(&self) -> Vec<AuthoredVerdict> {
        self.entries
            .lock()
            .map(|entries| entries.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// The last answer to this question ASKED WITH THESE ARGUMENTS.
    ///
    /// ⛔⛤ **THE ID ALONE IS NOT THE QUESTION — REVIEWED 2026-09-20.**
    /// `world.flag_set` is one id with as many subjects as the game has
    /// flags, and `inventory.holds` one with as many as it has items, so
    ///
    /// ```text
    /// world.flag_set("door_A") -> no
    /// world.flag_set("door_B") -> no
    /// ```
    ///
    /// is an ordinary tick, after which an id-keyed lookup hands somebody
    /// investigating door A the reason door B is shut. In the same units, in
    /// the same words, with nothing marking it. [`Self::latest_for_id`] is
    /// the browsing helper and is named so nobody reaches for it by accident.
    pub fn latest_for(&self, id: &ConditionId, args: &[AuthoredArg]) -> Option<ConditionVerdict> {
        let entries = self.entries.lock().ok()?;
        entries.iter().rev().find_map(|entry| match entry {
            AuthoredVerdict::Asked(v) if &v.id == id && v.args == args => Some(v.clone()),
            _ => None,
        })
    }

    /// The last answer to this question, whatever it was asked with.
    ///
    /// ⚠ A BROWSING HELPER. With more than one subject in flight this is
    /// *"the most recent time anybody asked"*, which is a different question
    /// from *"why is this one shut"*. Use [`Self::latest_for`] for that.
    pub fn latest_for_id(&self, id: &ConditionId) -> Option<ConditionVerdict> {
        let entries = self.entries.lock().ok()?;
        entries.iter().rev().find_map(|entry| match entry {
            AuthoredVerdict::Asked(v) if &v.id == id => Some(v.clone()),
            _ => None,
        })
    }

    /// The last attempt at this verb WITH THESE ARGUMENTS — see
    /// [`Self::latest_for`] for why the id alone is not the invocation.
    pub fn latest_run(&self, id: &CommandId, args: &[AuthoredArg]) -> Option<CommandVerdict> {
        let entries = self.entries.lock().ok()?;
        entries.iter().rev().find_map(|entry| match entry {
            AuthoredVerdict::Ran(v) if &v.id == id && v.args == args => Some(v.clone()),
            _ => None,
        })
    }

    /// The last attempt at this verb, whatever it was called with. A browsing
    /// helper, as [`Self::latest_for_id`] is.
    pub fn latest_run_of_id(&self, id: &CommandId) -> Option<CommandVerdict> {
        let entries = self.entries.lock().ok()?;
        entries.iter().rev().find_map(|entry| match entry {
            AuthoredVerdict::Ran(v) if &v.id == id => Some(v.clone()),
            _ => None,
        })
    }

    /// The reason this verb last did nothing — the M5 answer for the mutation
    /// half.
    ///
    /// ⚠ `None` has three causes, as with [`Self::why_not_for`]: never run,
    /// last run succeeded, or evicted from the ring.
    pub fn refusal_of(&self, id: &CommandId, args: &[AuthoredArg]) -> Option<String> {
        self.latest_run(id, args)
            .and_then(|verdict| verdict.refusal().map(str::to_string))
    }

    /// The last STRUCTURED NO for this question — the M5 answer, without a
    /// debugger.
    ///
    /// ⚠ `None` has three causes and they are different: never asked, last
    /// answered yes, or answered `Unanswerable`. Use [`Self::latest_for`] to
    /// tell them apart; a consumer that reads `None` as *"it passed"* has
    /// made the same collapse [`ConditionOutcome`] is an enum to prevent.
    pub fn why_not_for(&self, id: &ConditionId, args: &[AuthoredArg]) -> Option<WhyNot> {
        self.latest_for(id, args)
            .and_then(|verdict| verdict.why_not().cloned())
    }

    pub fn clear(&self) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.clear();
        }
    }

    pub fn len(&self) -> usize {
        self.entries.lock().map(|e| e.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Stamp an answer with the simulation frame it was produced on.
///
/// ⚠ **THE ABSENT RESOURCE IS THE NO-ROLLBACK CASE AND IT IS THE COMMON ONE.**
/// `ConfirmedFrameBoundary`'s own module says so: *"When the resource is
/// absent, there is no rollback host and frames are treated as confirmed."*
/// A headless fixture, a demo shell and a single-player sandbox all land here,
/// and an answer they produce happened exactly once.
pub(crate) fn verdict_stamp(world: &World) -> VerdictStamp {
    match world.get_resource::<ambition_platformer2d_core::ConfirmedFrameBoundary>() {
        None => VerdictStamp {
            simulation: None,
            confirmed: true,
        },
        Some(boundary) => VerdictStamp {
            simulation: Some((boundary.session, boundary.current)),
            confirmed: boundary.is_confirmed(boundary.current),
        },
    }
}

/// Publish a condition from a domain's own plugin.
///
///  this trait is the entire contract surface a provider needs, which is
/// what makes the no-central-enum claim testable: a crate that can call this can
/// publish a condition, and it never names another domain to do so.
pub trait PublishCondition {
    fn publish_condition(
        &mut self,
        descriptor: ConditionDescriptor,
        evaluate: ConditionEvaluator,
    ) -> &mut Self;

    /// Publish a condition that can also be asked of one subject
    /// ([`SubjectConditionEvaluator`]).
    fn publish_subject_condition(
        &mut self,
        descriptor: ConditionDescriptor,
        evaluate: ConditionEvaluator,
        evaluate_for: SubjectConditionEvaluator,
    ) -> &mut Self;

    /// Publish a condition that a live room answers as it reads it
    /// ([`RoomConditionEvaluator`]); `evaluate` is the committed answer.
    fn publish_room_condition(
        &mut self,
        descriptor: ConditionDescriptor,
        evaluate: ConditionEvaluator,
        evaluate_in: RoomConditionEvaluator,
    ) -> &mut Self;
}

impl PublishCondition for App {
    #[track_caller]
    fn publish_condition(
        &mut self,
        descriptor: ConditionDescriptor,
        evaluate: ConditionEvaluator,
    ) -> &mut Self {
        self.init_resource::<ConditionCatalog>();
        self.world_mut()
            .resource_mut::<ConditionCatalog>()
            .publish(descriptor, evaluate, None, None, std::panic::Location::caller().file());
        self
    }

    #[track_caller]
    fn publish_subject_condition(
        &mut self,
        descriptor: ConditionDescriptor,
        evaluate: ConditionEvaluator,
        evaluate_for: SubjectConditionEvaluator,
    ) -> &mut Self {
        self.init_resource::<ConditionCatalog>();
        self.world_mut()
            .resource_mut::<ConditionCatalog>()
            .publish(descriptor, evaluate, Some(evaluate_for), None, std::panic::Location::caller().file());
        self
    }

    #[track_caller]
    fn publish_room_condition(
        &mut self,
        descriptor: ConditionDescriptor,
        evaluate: ConditionEvaluator,
        evaluate_in: RoomConditionEvaluator,
    ) -> &mut Self {
        self.init_resource::<ConditionCatalog>();
        self.world_mut()
            .resource_mut::<ConditionCatalog>()
            .publish(descriptor, evaluate, None, Some(evaluate_in), std::panic::Location::caller().file());
        self
    }
}

#[cfg(test)]
mod tests;
