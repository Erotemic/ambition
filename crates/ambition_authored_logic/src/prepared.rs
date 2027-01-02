//! Validated authored calls used by the simulation.
//!
//! [`ConditionCatalog::prepare`] and [`CommandCatalog::prepare`] validate the id,
//! arity, and argument kinds before constructing a [`PreparedCondition`] or
//! [`PreparedCommand`]. Their fields are private, so unchecked calls cannot be
//! constructed. Prepared values contain only ids and typed [`AuthoredArg`] values;
//! runtime code does not retain or parse the authored source text. References are
//! explicit namespaced [`SimId`] values.
//!
//! Preparation handles one whitespace-delimited call at a time. A condition
//! line may join questions with `and` or `or` (one of the two per line) and
//! put `not` before a question; that is the whole of its composition. It is
//! not an expression language (no parentheses, no precedence), rule
//! sequencer, or condition/command pairing.

use bevy::prelude::World;

use ambition_platformer2d_shared_tangle::sim_id::SimId;

use super::{
    AuthoredArg, CommandCatalog, CommandId, ConditionCatalog, ConditionId, ConditionOutcome,
    ParamKind, ParamSpec, RoleBindings, RunAuthoredCommand,
};

/// Why one authored line did not become a prepared call.
///
/// it carries the source, because the caller that reports this is usually
/// a loader iterating many authored rows and *"takes 2 arguments, got 1"* with
/// no line in it is a diagnostic an author cannot act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparationError {
    source: String,
    reason: String,
}

impl PreparationError {
    fn new(source: &str, reason: impl Into<String>) -> Self {
        Self {
            source: source.to_string(),
            reason: reason.into(),
        }
    }

    /// The authored text that failed. this is the ERROR's copy — a diagnostic —
    /// and is deliberately the only place the source survives preparation.
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl std::fmt::Display for PreparationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.source, self.reason)
    }
}

/// One validated question, ready to be asked: a domain's question, or
/// questions joined by `and`/`or`, or one denied by `not`.
///
/// private fields and no public constructor — see this module's header on why
/// that is what makes *"validation happens before runtime"* structural.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedCondition {
    shape: Shape,
}

#[derive(Clone, Debug, PartialEq)]
enum Shape {
    Ask { id: ConditionId, args: Vec<AuthoredArg> },
    All(Vec<PreparedCondition>),
    Any(Vec<PreparedCondition>),
    Not(Box<PreparedCondition>),
}

impl PreparedCondition {
    /// The one domain question it asks, or `None` for questions joined or
    /// denied.
    pub fn asked(&self) -> Option<(&ConditionId, &[AuthoredArg])> {
        match &self.shape {
            Shape::Ask { id, args } => Some((id, args)),
            _ => None,
        }
    }

    /// Every domain question it asks, in the order of its line: what a
    /// content check reads to validate a question's arguments.
    pub fn questions(&self) -> Vec<(&ConditionId, &[AuthoredArg])> {
        match &self.shape {
            Shape::Ask { id, args } => vec![(id, args.as_slice())],
            Shape::All(parts) | Shape::Any(parts) => parts.iter().flat_map(Self::questions).collect(),
            Shape::Not(part) => part.questions(),
        }
    }

    /// This question with its invocation's roles bound. Refuses a role the
    /// invocation did not bind, naming the roles it did.
    pub fn bound(&self, roles: &RoleBindings) -> Result<Self, String> {
        let each = |parts: &[PreparedCondition]| parts.iter().map(|part| part.bound(roles)).collect::<Result<Vec<_>, _>>();
        let shape = match &self.shape {
            Shape::Ask { id, args } => Shape::Ask {
                id: id.clone(),
                args: roles.bind_args(args).map_err(|why| format!("`{id}`: {why}"))?,
            },
            Shape::All(parts) => Shape::All(each(parts)?),
            Shape::Any(parts) => Shape::Any(each(parts)?),
            Shape::Not(part) => Shape::Not(Box::new(part.bound(roles)?)),
        };
        Ok(Self { shape })
    }

    /// The questions the line opens with that name no role, joined: when
    /// they do not hold, the line does not, whoever its roles are. `None`
    /// for a line that opens with a role, or that is not joined by `and`.
    pub fn opening(&self) -> Option<Self> {
        let names_no_role = |part: &&PreparedCondition| {
            part.questions().iter().all(|(_, args)| !args.iter().any(|arg| matches!(arg, AuthoredArg::Role(_))))
        };
        let Shape::All(parts) = &self.shape else {
            return Some(self.clone()).filter(|line| names_no_role(&line));
        };
        let opening: Vec<_> = parts.iter().take_while(names_no_role).cloned().collect();
        (!opening.is_empty()).then_some(Self { shape: Shape::All(opening) })
    }

    /// Whether some question in it can be asked of one subject
    /// ([`ConditionCatalog::ask_for`]).
    pub fn answers_for_a_subject(&self, catalog: &ConditionCatalog) -> bool {
        match &self.shape {
            Shape::Ask { id, .. } => catalog.answers_for_a_subject(id),
            Shape::All(parts) | Shape::Any(parts) => parts.iter().any(|part| part.answers_for_a_subject(catalog)),
            Shape::Not(part) => part.answers_for_a_subject(catalog),
        }
    }

    /// The one answer of its parts, each asked in the same context, so a
    /// line's questions answer about the same room, roles and subject.
    /// Every part is asked (each answer is recorded); none is skipped.
    ///
    /// * `and`: one part that cannot be answered makes the line unanswerable
    ///   (it does not pass, and says why); else the first `no` is its why.
    /// * `or`: one `yes` is enough; else a part that cannot be answered makes
    ///   the line unanswerable; else no, naming each part's why.
    /// * `not`: yes and no change places; unanswerable stays unanswerable.
    fn answer(&self, ask: &mut impl FnMut(&ConditionId, &[AuthoredArg]) -> ConditionOutcome) -> ConditionOutcome {
        match &self.shape {
            Shape::Ask { id, args } => ask(id, args),
            Shape::All(parts) => {
                let answers: Vec<_> = parts.iter().map(|part| part.answer(ask)).collect();
                if let Some(unanswerable) = answers.iter().find(|a| matches!(a, ConditionOutcome::Unanswerable(_))) {
                    return unanswerable.clone();
                }
                answers.into_iter().find(|a| !matches!(a, ConditionOutcome::Satisfied)).unwrap_or(ConditionOutcome::Satisfied)
            }
            Shape::Any(parts) => {
                let answers: Vec<_> = parts.iter().map(|part| part.answer(ask)).collect();
                if answers.iter().any(|a| matches!(a, ConditionOutcome::Satisfied)) {
                    return ConditionOutcome::Satisfied;
                }
                if let Some(unanswerable) = answers.iter().find(|a| matches!(a, ConditionOutcome::Unanswerable(_))) {
                    return unanswerable.clone();
                }
                let whys: Vec<_> = answers.into_iter().filter_map(|a| match a {
                    ConditionOutcome::NotSatisfied(why) => Some(why),
                    _ => None,
                }).collect();
                ConditionOutcome::NotSatisfied(super::WhyNot::new(
                    "or",
                    self.describe(),
                    whys.iter().map(|why| format!("{} {}: {}", why.term, why.subject, why.observed)).collect::<Vec<_>>().join("; "),
                ))
            }
            Shape::Not(part) => match part.answer(ask) {
                ConditionOutcome::Satisfied => ConditionOutcome::NotSatisfied(super::WhyNot::new(
                    "not",
                    part.describe(),
                    "it holds",
                )),
                ConditionOutcome::NotSatisfied(_) => ConditionOutcome::Satisfied,
                unanswerable => unanswerable,
            },
        }
    }

    /// [`Self::answer`] as a yes or no, with no part asked after the line is
    /// decided. The yes is the same: `and` needs each part, `or` needs one,
    /// and a question that cannot be answered is no yes, denied or not.
    pub(super) fn holds(&self, ask: &mut impl FnMut(&ConditionId, &[AuthoredArg]) -> ConditionOutcome) -> bool {
        match &self.shape {
            Shape::Ask { id, args } => ask(id, args).is_satisfied(),
            Shape::All(parts) => parts.iter().all(|part| part.holds(ask)),
            Shape::Any(parts) => parts.iter().any(|part| part.holds(ask)),
            Shape::Not(_) => self.answer(ask).is_satisfied(),
        }
    }

    /// The line it was prepared from, as ids (no argument values).
    fn describe(&self) -> String {
        let join = |parts: &[PreparedCondition], word: &str| parts.iter().map(Self::describe).collect::<Vec<_>>().join(word);
        match &self.shape {
            Shape::Ask { id, .. } => id.to_string(),
            Shape::All(parts) => join(parts, " and "),
            Shape::Any(parts) => join(parts, " or "),
            Shape::Not(part) => format!("not {}", part.describe()),
        }
    }
}

/// One validated verb, ready to be requested.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedCommand {
    id: CommandId,
    args: Vec<AuthoredArg>,
}

impl PreparedCommand {
    pub fn id(&self) -> &CommandId {
        &self.id
    }

    pub fn args(&self) -> &[AuthoredArg] {
        &self.args
    }

    /// This verb with its invocation's roles bound; see
    /// [`PreparedCondition::bound`].
    pub fn bound(&self, roles: &RoleBindings) -> Result<Self, String> {
        Ok(Self { id: self.id.clone(), args: roles.bind_args(&self.args).map_err(|why| format!("`{}`: {why}", self.id))? })
    }
}

impl RunAuthoredCommand {
    /// Ask for a prepared verb. The only bridge from preparation to the
    /// request channel, so a requester never assembles arguments by hand.
    pub fn prepared(call: &PreparedCommand, asked_by: super::AuthoredAsk) -> Self {
        Self::new(call.id.clone(), call.args.clone(), asked_by)
    }
}

impl ConditionCatalog {
    /// Prepare one question from authored source.
    ///
    /// The id is already parsed because a caller that spells its own question in
    /// Rust (a lock wall asking `world.flag_set`) should not have to round-trip
    /// through a string to reach validation. Authored source that names the id
    /// too goes through [`ConditionCatalog::prepare_line`].
    pub fn prepare(
        &self,
        id: ConditionId,
        args: &[&str],
    ) -> Result<PreparedCondition, PreparationError> {
        let source = describe_source(id.as_str(), args);
        let Some(descriptor) = self.describe(&id) else {
            return Err(PreparationError::new(
                &source,
                format!(
                    "no condition `{id}` is published; the installed engine knows {} others",
                    self.len()
                ),
            ));
        };
        let args = prepare_args(&source, id.as_str(), descriptor.params, args)?;
        Ok(PreparedCondition { shape: Shape::Ask { id, args } })
    }

    /// Prepare one question from a whole authored line — `"world.flag_set
    /// bob_field_survey_received"` — or questions joined by `and` or `or`
    /// (`"boss.cleared a and not world.flag_set b"`). A line joins with one
    /// of the two words; `not` denies the one question after it. The words
    /// are not arguments.
    pub fn prepare_line(&self, source: &str) -> Result<PreparedCondition, PreparationError> {
        let words: Vec<&str> = source.split_whitespace().collect();
        let joins: Vec<&str> = words.iter().copied().filter(|word| matches!(*word, "and" | "or")).collect();
        let Some(&join) = joins.first() else {
            return self.prepare_term(source, &words);
        };
        if joins.iter().any(|other| *other != join) {
            return Err(PreparationError::new(
                source,
                "a line joins its questions with `and` or with `or`, not both: \
                 a line has no parentheses to say which comes first",
            ));
        }
        let parts = words
            .split(|word| *word == join)
            .map(|term| self.prepare_term(source, term))
            .collect::<Result<Vec<_>, _>>()?;
        let shape = if join == "and" { Shape::All(parts) } else { Shape::Any(parts) };
        Ok(PreparedCondition { shape })
    }

    /// One question of a line, maybe denied: `[not] <id> <arg>…`.
    fn prepare_term(&self, source: &str, words: &[&str]) -> Result<PreparedCondition, PreparationError> {
        let (denied, words) = match words.split_first() {
            Some((&"not", rest)) => (true, rest),
            _ => (false, words),
        };
        let Some((raw_id, args)) = words.split_first() else {
            return Err(PreparationError::new(source, "a question is missing: `and`, `or` or `not` with nothing to ask"));
        };
        if words.contains(&"not") {
            return Err(PreparationError::new(source, "`not` comes once, before the question it denies"));
        }
        let Some(id) = ConditionId::parse(raw_id) else {
            return Err(PreparationError::new(source, format!("{raw_id:?} is not a `domain.question` id")));
        };
        let asked = self.prepare(id, args)?;
        Ok(if denied { PreparedCondition { shape: Shape::Not(Box::new(asked)) } } else { asked })
    }

    /// Ask a prepared question in the live room `room`: each part that a room
    /// answers as it reads it is answered so, the others as the world answers
    /// them ([`Self::evaluate_in`]). Each caller says its room: `None` only for
    /// one that is in no room, because with two live copies of a room a
    /// question of the world answers for the first copy it meets.
    ///
    /// the point of the prepared form: the tick evaluates, and everything that
    /// could have been wrong about the call was already wrong at prepare time.
    pub fn ask(
        &self,
        world: &World,
        prepared: &PreparedCondition,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        asked_by: &super::AuthoredAsk,
    ) -> ConditionOutcome {
        prepared.answer(&mut |id, args| self.evaluate_in(world, id, room, args, asked_by))
    }

    /// Whether a prepared question holds, for a caller that asks on each tick
    /// and reads no why. A part is asked, and recorded, only until the line is
    /// decided; [`Self::ask`] asks each part.
    pub fn holds(
        &self,
        world: &World,
        prepared: &PreparedCondition,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        asked_by: &super::AuthoredAsk,
    ) -> bool {
        prepared.holds(&mut |id, args| self.evaluate_in(world, id, room, args, asked_by))
    }

    /// Ask a prepared question of one subject; see [`Self::evaluate_for`].
    /// `None` when no question in it has a subject form; else each question
    /// that has one is asked of the subject, and the others of the world.
    pub fn ask_for(
        &self,
        world: &World,
        prepared: &PreparedCondition,
        subject: bevy::prelude::Entity,
    ) -> Option<ConditionOutcome> {
        if !prepared.answers_for_a_subject(self) {
            return None;
        }
        Some(prepared.answer(&mut |id, args| {
            self.evaluate_for(world, id, subject, args).unwrap_or_else(|| self.answer(world, id, args, None))
        }))
    }
}

impl CommandCatalog {
    /// Prepare one verb from authored source.
    pub fn prepare(
        &self,
        id: CommandId,
        args: &[&str],
    ) -> Result<PreparedCommand, PreparationError> {
        let source = describe_source(id.as_str(), args);
        let Some(descriptor) = self.describe(&id) else {
            return Err(PreparationError::new(
                &source,
                format!(
                    "no command `{id}` is published; the installed engine knows {} others",
                    self.len()
                ),
            ));
        };
        let args = prepare_args(&source, id.as_str(), &descriptor.params, args)?;
        Ok(PreparedCommand { id, args })
    }

    /// Prepare one verb from a whole authored line — `"encounter.signal
    /// encounter:symmetry_attunement gravity_down"`.
    ///
    /// this is the form an authored FIELD carries, because a level author
    /// writes one string and the number of arguments is the verb's business
    /// rather than the field's.
    pub fn prepare_line(&self, source: &str) -> Result<PreparedCommand, PreparationError> {
        let (raw_id, args) = split_line(source)?;
        let Some(id) = CommandId::parse(raw_id) else {
            return Err(PreparationError::new(
                source,
                format!("{raw_id:?} is not a `domain.verb` id"),
            ));
        };
        self.prepare(id, &args)
    }
}

/// Split `"<id> <arg>…"` on whitespace.
///
/// it never repairs and never quotes. An argument containing a space is
/// not expressible; adding quoting would be the first inch of the expression
/// language this module's header refuses.
fn split_line(source: &str) -> Result<(&str, Vec<&str>), PreparationError> {
    let mut parts = source.split_whitespace();
    let Some(raw_id) = parts.next() else {
        return Err(PreparationError::new(
            source,
            "an authored call needs an id; this line is blank",
        ));
    };
    Ok((raw_id, parts.collect()))
}

/// What the diagnostic calls the line, whether or not there was one.
fn describe_source(id: &str, args: &[&str]) -> String {
    let mut source = id.to_string();
    for arg in args {
        source.push(' ');
        source.push_str(arg);
    }
    source
}

/// Turn authored text into the arguments the published descriptor declares.
///
/// the descriptor decides the kind; the authored text only has to fit.
/// The alternative — guess the kind from the text — is the lossy conversion that
/// silently turns a flag named `"1"` into a number, and it is the reason this
/// lives beside the descriptors rather than in each consumer.
fn prepare_args(
    source: &str,
    id: &str,
    params: &[ParamSpec<impl AsRef<str> + std::fmt::Display>],
    texts: &[&str],
) -> Result<Vec<AuthoredArg>, PreparationError> {
    if texts.len() != params.len() {
        return Err(PreparationError::new(
            source,
            format!(
                "`{id}` takes {} argument(s) ({}), got {}",
                params.len(),
                params
                    .iter()
                    .map(|param| param.name.as_ref())
                    .collect::<Vec<_>>()
                    .join(", "),
                texts.len()
            ),
        ));
    }
    params
        .iter()
        .zip(texts)
        .map(|(param, text)| {
            prepare_one(id, param, text).map_err(|reason| PreparationError::new(source, reason))
        })
        .collect()
}

/// Convert ONE authored argument text into the [`AuthoredArg`] its declared
/// [`ParamSpec`] asks for.
///
/// ⭐⭐ THE ONE AUTHORITY ON WHAT AN AUTHORED VALUE MEANS — what spellings of
/// truth are accepted, what a Number will parse, how a reference is minted. It is
/// public because a SECOND surface needs it: authored dialogue hands a command
/// its parameters as untyped text and had grown a byte-identical copy of the
/// Name/Number/Truth arms, comment included. Two authorities on "what `true`
/// means" is exactly the defect the Truth arm's own comment warns about — a
/// fifth spelling accepted by accident on one road and not the other.
///
/// ⛔ A CALLER THAT CANNOT EXPRESS AN IDENTITY REFUSES `ParamKind::Reference`
/// ITSELF, before delegating, so its refusal can say WHY in its own terms. This
/// function mints the reference for callers that can.
pub fn prepare_authored_arg(
    id: &str,
    param: &ParamSpec<impl std::fmt::Display>,
    text: &str,
) -> Result<AuthoredArg, String> {
    prepare_one(id, param, text)
}

fn prepare_one(id: &str, param: &ParamSpec<impl std::fmt::Display>, text: &str) -> Result<AuthoredArg, String> {
    match param.kind {
        ParamKind::Name => Ok(AuthoredArg::Name(text.to_string())),
        ParamKind::Number => text.parse::<f64>().map(AuthoredArg::Number).map_err(|_| {
            format!(
                "`{id}` argument `{}` is a Number, and the authored value {text:?} is not one",
                param.name
            )
        }),
        // exactly `true` / `false`, with no `1`, `yes` or `on`. A verb that
        // accepted four spellings of truth would accept a fifth by accident, and a
        // mistyped one would read as `false` — which is a flag being CLEARED when
        // the author meant to set it.
        ParamKind::Truth => match text {
            "true" => Ok(AuthoredArg::Truth(true)),
            "false" => Ok(AuthoredArg::Truth(false)),
            other => Err(format!(
                "`{id}` argument `{}` is a Truth, and the authored value {other:?} is \
                 neither `true` nor `false`",
                param.name
            )),
        },
        ParamKind::Reference => prepare_reference(id, param, text),
        // `@role` is an occurrence the invocation binds, `placement:<id>` is
        // that one body, and anything else is a character id the domain
        // selects by. A scene holds the bodies of its roles still, so it
        // names a body that must fight by its placement.
        ParamKind::Individual => match text.strip_prefix('@') {
            Some("") => Err(format!("`{id}` argument `{}`: `@` names no role", param.name)),
            Some(role) => Ok(AuthoredArg::Role(role.to_string())),
            None if text.starts_with("placement:") => prepare_reference(id, param, text),
            None => Ok(AuthoredArg::Name(text.to_string())),
        },
    }
}

/// `<namespace>:<id>` → the matching [`SimId`] constructor.
///
/// never [`SimId::from_snapshot`], which is reserved for rebuilding an id
/// from a snapshot blob. Going through the real constructor is what applies the
/// escaping that keeps the id encoding injective — so an authored
/// `encounter:a:b` prepares to `SimId::encounter("a:b")` and cannot collide with
/// anything else the vocabulary can mint.
///
/// only the two namespaces an AUTHOR can name. `slot:`, a spawned id and a
/// strike volume are minted by the running simulation from facts no level
/// knows — a placement and an encounter are the two an authored world actually
/// contains.
fn prepare_reference(id: &str, param: &ParamSpec<impl std::fmt::Display>, text: &str) -> Result<AuthoredArg, String> {
    let Some((namespace, body)) = text.split_once(':') else {
        return Err(format!(
            "`{id}` argument `{}` is a prepared reference, and the authored value \
             {text:?} names no namespace — write `placement:<id>` or `encounter:<id>`",
            param.name
        ));
    };
    if body.is_empty() {
        return Err(format!(
            "`{id}` argument `{}`: the authored reference {text:?} names a namespace \
             and nothing else",
            param.name
        ));
    }
    match namespace {
        "placement" => Ok(AuthoredArg::Reference(SimId::placement(body))),
        "encounter" => Ok(AuthoredArg::Reference(SimId::encounter(body))),
        other => Err(format!(
            "`{id}` argument `{}`: {other:?} is not an authorable identity namespace; \
             an authored world names `placement:<id>` or `encounter:<id>`",
            param.name
        )),
    }
}

#[cfg(test)]
mod tests;
