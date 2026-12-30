//! Authored mortality and death styles: two trees over the facts of a hit.
//!
//! The `mortality` tree decides whether a hit kills a body. The `death` tree
//! decides which death the body plays. Both are data, so a new condition, a
//! new death or a new variant is a content change. The plan and the rules are
//! in `docs/systems/mortality-and-death-styles.md`; the node reference
//! is `docs/systems/mortality-and-death-styles.md`.
//!
//! # Evaluation
//!
//! A node gives an answer or gives nothing:
//!
//! - A rule `(when: c, then: n)` gives the answer of `n` when `c` holds, and
//!   nothing when it does not. A rule with no `when` always holds.
//! - `First([...])` gives the answer of its first rule that gives one.
//! - `Pick([...])` draws among its branches that can give an answer, by their
//!   relative `weight`. A branch whose `when` fails, or whose subtree can give
//!   nothing, is out of the draw. The eligibility test does not draw.
//! - A leaf gives itself. A death `Style` the body cannot draw gives nothing.
//!
//! A tree that gives nothing leaves the engine default in place: any lethal
//! hit kills, and the body plays its plain `death` row.
//!
//! `Use("name")` names a fragment of the provider's catalog. Assembly copies
//! the fragment in its place, so an evaluated tree never holds a `Use`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The engine's hit tags. A hit also carries the damage types its source
/// declares (`ambition.electric`), which the catalog lists in `hit_tags`.
pub mod tags {
    /// A melee strike (`HitSource::Melee`).
    pub const SOURCE_MELEE: &str = "source.melee";
    /// A projectile.
    pub const SOURCE_PROJECTILE: &str = "source.projectile";
    /// A body's contact damage.
    pub const SOURCE_CONTACT: &str = "source.contact";
    /// A stage hazard.
    pub const SOURCE_HAZARD: &str = "source.hazard";
    /// The body left the world (the blast zone).
    pub const SOURCE_LEFT_WORLD: &str = "source.left_world";
    /// The body was in water and cannot swim.
    pub const SOURCE_DROWNED: &str = "source.drowned";
    /// A pogo from above.
    pub const SOURCE_POGO: &str = "source.pogo";
    /// Every source tag.
    pub const SOURCES: &[&str] = &[
        SOURCE_MELEE,
        SOURCE_PROJECTILE,
        SOURCE_CONTACT,
        SOURCE_HAZARD,
        SOURCE_LEFT_WORLD,
        SOURCE_DROWNED,
        SOURCE_POGO,
    ];
    /// A body that a player drives struck the blow, or fired the shot.
    pub const BY_PLAYER: &str = "by.player";
    /// The prefix of a verb-family tag: `verb.smash` is a hit from a move that
    /// a `smash` verb binds.
    pub const VERB_PREFIX: &str = "verb.";

    /// The tag of a verb family.
    pub fn verb(family: &str) -> String {
        format!("{VERB_PREFIX}{family}")
    }

    /// Whether `tag` is one the engine puts on hits.
    pub fn is_engine_tag(tag: &str) -> bool {
        SOURCES.contains(&tag)
            || tag == BY_PLAYER
            || tag
                .strip_prefix(VERB_PREFIX)
                .is_some_and(|family| ambition_entity_catalog::VERB_FAMILIES.contains(&family))
    }
}

/// A fact about a hit or about the body that a rule can ask.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Condition {
    /// The hit carries this tag.
    Tag(String),
    /// Every condition holds.
    All(Vec<Condition>),
    /// At least one condition holds.
    Any(Vec<Condition>),
    /// The condition does not hold.
    Not(Box<Condition>),
    /// The body is the last live body of its character in its encounter.
    LastSurvivor,
}

/// A `when:` is written as the condition itself (`when: Tag("fire")`), not
/// wrapped in `Some`: an absent `when` is the only way to say "always".
mod bare_condition {
    use super::Condition;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Condition>, D::Error> {
        Condition::deserialize(d).map(Some)
    }

    pub fn serialize<S: Serializer>(when: &Option<Condition>, s: S) -> Result<S::Ok, S::Error> {
        match when {
            Some(condition) => condition.serialize(s),
            None => s.serialize_none(),
        }
    }
}

/// One rule of a `First`: `then` when `when` holds. No `when` always holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule<N> {
    #[serde(default, with = "bare_condition", skip_serializing_if = "Option::is_none")]
    pub when: Option<Condition>,
    pub then: N,
}

/// One branch of a `Pick`, drawn by its relative `weight`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch<N> {
    pub weight: u32,
    #[serde(default, with = "bare_condition", skip_serializing_if = "Option::is_none")]
    pub when: Option<Condition>,
    pub then: N,
}

/// What a hit does to a body's life. The `mortality` tree answers with one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MortalityOutcome {
    /// The hit kills the body whatever its health.
    Kill,
    /// The hit kills the body when it takes its health to zero (the default).
    Dies,
    /// The hit takes no health.
    Survive,
    /// Health stops at `at`, and the body fights on.
    Floor { at: i32 },
    /// Health stops at `at`, and the body is beaten: a scene decides what a
    /// beaten body does next (`actor.beaten`).
    Beaten { at: i32 },
}

/// A node of the `mortality` tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MortalityNode {
    First(Vec<Rule<MortalityNode>>),
    Pick(Vec<Branch<MortalityNode>>),
    /// A fragment of the provider's `mortality_fragments`.
    Use(String),
    Kill,
    Dies,
    Survive,
    Floor { at: i32 },
    Beaten { at: i32 },
}

/// A node of the `death` tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeathNode {
    First(Vec<Rule<DeathNode>>),
    Pick(Vec<Branch<DeathNode>>),
    /// A fragment of the provider's `death_fragments`.
    Use(String),
    /// A death style of the character's `deaths`.
    Style(String),
}

/// A named death: the row the body plays, and what differs from the
/// character's own death traits. A field left out keeps the character's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DeathStyle {
    /// The rows to play, in preference order: the first one the body's sheet
    /// draws is played. A style with none of them on the sheet is not
    /// eligible.
    pub clip: Vec<String>,
    /// What the body leaves after the row.
    pub corpse: Option<crate::actor::Corpse>,
    /// The SFX bank id the body plays when it dies this way.
    pub sound: Option<String>,
}

/// What a tree can know when it is evaluated.
pub trait HitFacts {
    /// The hit carries `tag`.
    fn has_tag(&self, tag: &str) -> bool;
    /// The body is the last live body of its character in its encounter.
    fn last_survivor(&self) -> bool;
}

/// No hit at all: the facts of a death that no hit caused, and of a reader
/// that asks how a body stands when nothing about a hit matters.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoHit;

impl HitFacts for NoHit {
    fn has_tag(&self, _: &str) -> bool {
        false
    }
    fn last_survivor(&self) -> bool {
        false
    }
}

/// The facts of one hit: its tags, and the body's place in its encounter.
#[derive(Clone, Debug, Default)]
pub struct TaggedHit {
    pub tags: Vec<String>,
    pub last_survivor: bool,
}

impl HitFacts for TaggedHit {
    fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|held| held == tag)
    }
    fn last_survivor(&self) -> bool {
        self.last_survivor
    }
}

impl Condition {
    pub fn holds(&self, facts: &dyn HitFacts) -> bool {
        match self {
            Self::Tag(tag) => facts.has_tag(tag),
            Self::All(all) => all.iter().all(|c| c.holds(facts)),
            Self::Any(any) => any.iter().any(|c| c.holds(facts)),
            Self::Not(inner) => !inner.holds(facts),
            Self::LastSurvivor => facts.last_survivor(),
        }
    }

    fn reads_the_hit(&self) -> bool {
        match self {
            Self::Tag(_) => true,
            Self::All(all) | Self::Any(all) => all.iter().any(Self::reads_the_hit),
            Self::Not(inner) => inner.reads_the_hit(),
            Self::LastSurvivor => false,
        }
    }

    fn reads_last_survivor(&self) -> bool {
        match self {
            Self::Tag(_) => false,
            Self::All(all) | Self::Any(all) => all.iter().any(Self::reads_last_survivor),
            Self::Not(inner) => inner.reads_last_survivor(),
            Self::LastSurvivor => true,
        }
    }

    fn tags_into<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Self::Tag(tag) => out.push(tag),
            Self::All(all) | Self::Any(all) => all.iter().for_each(|c| c.tags_into(out)),
            Self::Not(inner) => inner.tags_into(out),
            Self::LastSurvivor => {}
        }
    }
}

fn holds(when: &Option<Condition>, facts: &dyn HitFacts) -> bool {
    when.as_ref().is_none_or(|c| c.holds(facts))
}

/// The view of a node the evaluator needs: its combinator, or its leaf.
pub enum NodeView<'a, N, L> {
    First(&'a [Rule<N>]),
    Pick(&'a [Branch<N>]),
    Use(&'a str),
    Leaf(L),
}

/// A tree node: the shared combinators over one kind of leaf.
pub trait TreeNode: Sized {
    type Leaf<'a>
    where
        Self: 'a;
    fn view(&self) -> NodeView<'_, Self, Self::Leaf<'_>>;
}

impl TreeNode for MortalityNode {
    type Leaf<'a> = MortalityOutcome;
    fn view(&self) -> NodeView<'_, Self, MortalityOutcome> {
        match self {
            Self::First(rules) => NodeView::First(rules),
            Self::Pick(branches) => NodeView::Pick(branches),
            Self::Use(name) => NodeView::Use(name),
            Self::Kill => NodeView::Leaf(MortalityOutcome::Kill),
            Self::Dies => NodeView::Leaf(MortalityOutcome::Dies),
            Self::Survive => NodeView::Leaf(MortalityOutcome::Survive),
            Self::Floor { at } => NodeView::Leaf(MortalityOutcome::Floor { at: *at }),
            Self::Beaten { at } => NodeView::Leaf(MortalityOutcome::Beaten { at: *at }),
        }
    }
}

impl TreeNode for DeathNode {
    type Leaf<'a> = &'a str;
    fn view(&self) -> NodeView<'_, Self, &str> {
        match self {
            Self::First(rules) => NodeView::First(rules),
            Self::Pick(branches) => NodeView::Pick(branches),
            Self::Use(name) => NodeView::Use(name),
            Self::Style(name) => NodeView::Leaf(name),
        }
    }
}

/// A weighted draw: `(weights, salt)` to the chosen index. The simulation
/// passes `sim_random_weighted` with the victim's domain, tick and context.
pub type Draw<'d> = dyn FnMut(&[u32], u64) -> Option<usize> + 'd;

/// Whether `node` can give an answer for `facts`, without drawing.
pub fn can_answer<'a, N: TreeNode>(
    node: &'a N,
    facts: &dyn HitFacts,
    admits: &dyn Fn(&N::Leaf<'a>) -> bool,
) -> bool {
    match node.view() {
        NodeView::First(rules) => rules.iter().any(|r| holds(&r.when, facts) && can_answer(&r.then, facts, admits)),
        NodeView::Pick(branches) => branches
            .iter()
            .any(|b| b.weight > 0 && holds(&b.when, facts) && can_answer(&b.then, facts, admits)),
        // Assembly inlines every fragment; one left is a tree nobody assembled.
        NodeView::Use(_) => false,
        NodeView::Leaf(leaf) => admits(&leaf),
    }
}

/// Evaluate `node` for `facts`. `path` salts each `Pick` by its place in the
/// tree, so two draws of one evaluation are independent.
pub fn evaluate<'a, N: TreeNode>(
    node: &'a N,
    facts: &dyn HitFacts,
    admits: &dyn Fn(&N::Leaf<'a>) -> bool,
    draw: &mut Draw<'_>,
    path: u64,
) -> Option<N::Leaf<'a>> {
    match node.view() {
        NodeView::First(rules) => rules.iter().enumerate().find_map(|(i, r)| {
            if !holds(&r.when, facts) {
                return None;
            }
            evaluate(&r.then, facts, admits, draw, child_path(path, i))
        }),
        NodeView::Pick(branches) => {
            let eligible: Vec<usize> = (0..branches.len())
                .filter(|&i| {
                    let b = &branches[i];
                    b.weight > 0 && holds(&b.when, facts) && can_answer(&b.then, facts, admits)
                })
                .collect();
            let weights: Vec<u32> = eligible.iter().map(|&i| branches[i].weight).collect();
            let chosen = eligible.get(draw(&weights, path)?)?;
            evaluate(&branches[*chosen].then, facts, admits, draw, child_path(path, *chosen))
        }
        NodeView::Use(_) => None,
        NodeView::Leaf(leaf) => admits(&leaf).then_some(leaf),
    }
}

/// The draw a reader uses when it must not roll: the heaviest eligible branch,
/// the first among equals.
pub fn heaviest(weights: &[u32], _salt: u64) -> Option<usize> {
    let max = *weights.iter().max()?;
    (max > 0).then(|| weights.iter().position(|w| *w == max)).flatten()
}

fn child_path(path: u64, index: usize) -> u64 {
    path.wrapping_mul(0x100_0000_01B3).wrapping_add(index as u64 + 1)
}

/// Every answer `node` can give for `facts`, with its probability. Exact: each
/// `Pick` splits by its eligible weights. The probabilities sum to the chance
/// that the tree answers at all; the rest is the engine default.
pub fn odds<'a, N: TreeNode>(
    node: &'a N,
    facts: &dyn HitFacts,
    admits: &dyn Fn(&N::Leaf<'a>) -> bool,
) -> Vec<(N::Leaf<'a>, f64)>
where
    N::Leaf<'a>: PartialEq,
{
    let mut out: Vec<(N::Leaf<'a>, f64)> = Vec::new();
    odds_into(node, facts, admits, 1.0, &mut out);
    out
}

fn odds_into<'a, N: TreeNode>(
    node: &'a N,
    facts: &dyn HitFacts,
    admits: &dyn Fn(&N::Leaf<'a>) -> bool,
    share: f64,
    out: &mut Vec<(N::Leaf<'a>, f64)>,
) where
    N::Leaf<'a>: PartialEq,
{
    match node.view() {
        NodeView::First(rules) => {
            if let Some(rule) = rules
                .iter()
                .find(|r| holds(&r.when, facts) && can_answer(&r.then, facts, admits))
            {
                odds_into(&rule.then, facts, admits, share, out);
            }
        }
        NodeView::Pick(branches) => {
            let eligible: Vec<&Branch<N>> = branches
                .iter()
                .filter(|b| b.weight > 0 && holds(&b.when, facts) && can_answer(&b.then, facts, admits))
                .collect();
            let total: f64 = eligible.iter().map(|b| f64::from(b.weight)).sum();
            for branch in eligible {
                odds_into(&branch.then, facts, admits, share * f64::from(branch.weight) / total, out);
            }
        }
        NodeView::Use(_) => {}
        NodeView::Leaf(leaf) => {
            if admits(&leaf) {
                match out.iter_mut().find(|(held, _)| *held == leaf) {
                    Some((_, p)) => *p += share,
                    None => out.push((leaf, share)),
                }
            }
        }
    }
}

/// Every tag the tree's conditions name, each once, sorted.
pub fn tags_named<N: TreeNode>(node: &N) -> Vec<&str> {
    let mut out = Vec::new();
    walk_conditions(node, &mut |c| c.tags_into(&mut out));
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether any condition of the tree asks [`Condition::LastSurvivor`].
pub fn reads_last_survivor<N: TreeNode>(node: &N) -> bool {
    let mut found = false;
    walk_conditions(node, &mut |c| found |= c.reads_last_survivor());
    found
}

fn walk_conditions<'a, N: TreeNode>(node: &'a N, visit: &mut dyn FnMut(&'a Condition)) {
    match node.view() {
        NodeView::First(rules) => {
            for rule in rules {
                if let Some(c) = &rule.when {
                    visit(c);
                }
                walk_conditions(&rule.then, visit);
            }
        }
        NodeView::Pick(branches) => {
            for branch in branches {
                if let Some(c) = &branch.when {
                    visit(c);
                }
                walk_conditions(&branch.then, visit);
            }
        }
        NodeView::Use(_) | NodeView::Leaf(_) => {}
    }
}

/// Copy fragments in place of every `Use`, and refuse a name the provider does
/// not author or a fragment that uses itself.
pub trait Inline: Sized + Clone {
    fn inline(&self, fragments: &BTreeMap<String, Self>) -> Result<Self, String> {
        self.inline_from(fragments, &mut Vec::new())
    }
    fn inline_from(&self, fragments: &BTreeMap<String, Self>, stack: &mut Vec<String>) -> Result<Self, String>;
}

fn inline_use<N: Inline>(name: &str, fragments: &BTreeMap<String, N>, stack: &mut Vec<String>) -> Result<N, String> {
    if stack.iter().any(|held| held == name) {
        return Err(format!("fragment `{name}` uses itself ({} -> {name})", stack.join(" -> ")));
    }
    let fragment = fragments.get(name).ok_or_else(|| format!("no fragment named `{name}`"))?;
    stack.push(name.to_owned());
    let inlined = fragment.inline_from(fragments, stack);
    stack.pop();
    inlined
}

macro_rules! impl_inline {
    ($node:ident, $($leaf:pat),+) => {
        impl Inline for $node {
            fn inline_from(&self, fragments: &BTreeMap<String, Self>, stack: &mut Vec<String>) -> Result<Self, String> {
                Ok(match self {
                    Self::First(rules) => Self::First(
                        rules
                            .iter()
                            .map(|r| Ok(Rule { when: r.when.clone(), then: r.then.inline_from(fragments, stack)? }))
                            .collect::<Result<_, String>>()?,
                    ),
                    Self::Pick(branches) => Self::Pick(
                        branches
                            .iter()
                            .map(|b| {
                                Ok(Branch { weight: b.weight, when: b.when.clone(), then: b.then.inline_from(fragments, stack)? })
                            })
                            .collect::<Result<_, String>>()?,
                    ),
                    Self::Use(name) => inline_use(name, fragments, stack)?,
                    $($leaf)|+ => self.clone(),
                })
            }
        }
    };
}

impl_inline!(MortalityNode, Self::Kill, Self::Dies, Self::Survive, Self::Floor { .. }, Self::Beaten { .. });
impl_inline!(DeathNode, Self::Style(_));

/// The problems of one character's trees, as sentences. `known_tags` are the
/// catalog's declared hit tags; engine tags are always known.
pub fn problems(
    mortality: Option<&MortalityNode>,
    death: Option<&DeathNode>,
    deaths: &BTreeMap<String, DeathStyle>,
    known_tags: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut check_tags = |tags: Vec<&str>, tree: &str| {
        for tag in tags {
            if !tags::is_engine_tag(tag) && !known_tags(tag) {
                out.push(format!(
                    "the {tree} tree asks for tag `{tag}`, which is neither an engine tag \
                     (`source.*`, `verb.<family>`) nor declared in the catalog's `hit_tags`"
                ));
            }
        }
    };
    if let Some(tree) = mortality {
        check_tags(tags_named(tree), "mortality");
    }
    if let Some(tree) = death {
        check_tags(tags_named(tree), "death");
    }
    if let Some(tree) = mortality {
        shape_problems(tree, "mortality", &mut out);
        beaten_problems(tree, false, &mut out);
    }
    if let Some(tree) = death {
        shape_problems(tree, "death", &mut out);
        styles_named(tree, &mut |style| {
            if !deaths.contains_key(style) {
                out.push(format!("the death tree names style `{style}`, which `deaths` does not author"));
            }
        });
    }
    for (name, style) in deaths {
        if style.clip.is_empty() {
            out.push(format!("death style `{name}` names no row to play (`clip`)"));
        }
    }
    out
}

fn shape_problems<N: TreeNode>(node: &N, tree: &str, out: &mut Vec<String>) {
    match node.view() {
        NodeView::First(rules) => {
            if rules.is_empty() {
                out.push(format!("the {tree} tree has an empty `First`"));
            }
            rules.iter().for_each(|r| shape_problems(&r.then, tree, out));
        }
        NodeView::Pick(branches) => {
            if branches.is_empty() {
                out.push(format!("the {tree} tree has an empty `Pick`"));
            }
            for branch in branches {
                if branch.weight == 0 {
                    out.push(format!("the {tree} tree has a `Pick` branch of weight 0, which is never drawn"));
                }
                shape_problems(&branch.then, tree, out);
            }
        }
        NodeView::Use(name) => out.push(format!("the {tree} tree uses fragment `{name}`, which was not inlined")),
        NodeView::Leaf(_) => {}
    }
}

/// A beaten body is a standing state: readers ask "is this body beaten" with
/// no hit in hand. So `Beaten` must not depend on the hit or on a draw.
fn beaten_problems(node: &MortalityNode, conditional: bool, out: &mut Vec<String>) {
    match node {
        MortalityNode::First(rules) => {
            for rule in rules {
                let reads = rule.when.as_ref().is_some_and(Condition::reads_the_hit);
                beaten_problems(&rule.then, conditional || reads, out);
            }
        }
        MortalityNode::Pick(branches) => branches.iter().for_each(|b| beaten_problems(&b.then, true, out)),
        MortalityNode::Beaten { .. } if conditional => out.push(
            "`Beaten` depends on the hit or on a draw; a body is beaten as a standing state, \
             so put `Beaten` where only `LastSurvivor` or nothing guards it"
                .to_owned(),
        ),
        _ => {}
    }
}

fn styles_named<'a>(node: &'a DeathNode, visit: &mut dyn FnMut(&'a str)) {
    match node {
        DeathNode::First(rules) => rules.iter().for_each(|r| styles_named(&r.then, visit)),
        DeathNode::Pick(branches) => branches.iter().for_each(|b| styles_named(&b.then, visit)),
        DeathNode::Use(_) => {}
        DeathNode::Style(name) => visit(name),
    }
}

/// Whether any hit can kill a body with this tree: it holds a `Kill` or a
/// `Dies`, or some hit leaves it without an answer (the default kills).
pub fn can_die(mortality: Option<&MortalityNode>) -> bool {
    fn kills(node: &MortalityNode) -> bool {
        match node {
            MortalityNode::First(rules) => rules.iter().any(|r| kills(&r.then)),
            MortalityNode::Pick(branches) => branches.iter().any(|b| kills(&b.then)),
            MortalityNode::Kill | MortalityNode::Dies | MortalityNode::Use(_) => true,
            MortalityNode::Survive | MortalityNode::Floor { .. } | MortalityNode::Beaten { .. } => false,
        }
    }
    fn always_answers(node: &MortalityNode) -> bool {
        match node {
            MortalityNode::First(rules) => rules.iter().any(|r| r.when.is_none() && always_answers(&r.then)),
            MortalityNode::Pick(branches) => {
                branches.iter().any(|b| b.weight > 0 && b.when.is_none() && always_answers(&b.then))
            }
            MortalityNode::Use(_) => false,
            _ => true,
        }
    }
    mortality.is_none_or(|tree| kills(tree) || !always_answers(tree))
}

/// How a body stands when nothing about a hit matters: the answer of its
/// mortality tree to no hit, with no draw. `Dies` for a body with no tree.
pub fn standing(mortality: Option<&MortalityNode>) -> MortalityOutcome {
    mortality
        .and_then(|tree| evaluate(tree, &NoHit, &|_| true, &mut heaviest, 0))
        .unwrap_or(MortalityOutcome::Dies)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse<T: serde::de::DeserializeOwned>(ron: &str) -> T {
        ron::from_str(ron).unwrap_or_else(|e| panic!("{e}: {ron}"))
    }

    #[test]
    fn the_sandbag_trees_read_as_authored() {
        let mortality: MortalityNode = parse("First([(when: Tag(\"verb.smash\"), then: Kill), (then: Survive)])");
        let death: DeathNode = parse(
            "Pick([(weight: 3, then: Style(\"shred\")), (weight: 1, then: Style(\"rupture\"))])",
        );
        let smash = TaggedHit { tags: vec!["verb.smash".into()], last_survivor: false };
        let jab = TaggedHit { tags: vec!["verb.attack".into()], last_survivor: false };
        let mut first = |_: &[u32], _: u64| Some(0);
        assert_eq!(evaluate(&mortality, &smash, &|_| true, &mut first, 0), Some(MortalityOutcome::Kill));
        assert_eq!(evaluate(&mortality, &jab, &|_| true, &mut first, 0), Some(MortalityOutcome::Survive));
        let odds = odds(&death, &NoHit, &|_| true);
        assert_eq!(odds, vec![("shred", 0.75), ("rupture", 0.25)]);
        // A style the sheet cannot draw leaves the draw.
        let odds = super::odds(&death, &NoHit, &|style: &&str| *style != "shred");
        assert_eq!(odds, vec![("rupture", 1.0)]);
    }

    #[test]
    fn a_tree_with_no_answer_leaves_the_default() {
        // A friend of the player: a foe beats her down, and only a player's blow kills.
        let friend: MortalityNode = parse("First([(when: Not(Tag(\"by.player\")), then: Floor(at: 1))])");
        let struck = |tag: &str| TaggedHit { tags: vec!["source.melee".into(), tag.into()], last_survivor: false };
        assert!(tags::is_engine_tag(tags::BY_PLAYER));
        assert_eq!(evaluate(&friend, &struck("verb.attack"), &|_| true, &mut |_, _| None, 0), Some(MortalityOutcome::Floor { at: 1 }));
        assert_eq!(evaluate(&friend, &struck(tags::BY_PLAYER), &|_| true, &mut |_, _| None, 0), None);
        let mortality: MortalityNode = parse("First([(when: LastSurvivor, then: Floor(at: 1))])");
        assert_eq!(standing(Some(&mortality)), MortalityOutcome::Dies);
        let last = TaggedHit { tags: vec![], last_survivor: true };
        assert_eq!(
            evaluate(&mortality, &last, &|_| true, &mut heaviest, 0),
            Some(MortalityOutcome::Floor { at: 1 })
        );
    }

    #[test]
    fn fragments_inline_and_problems_name_the_mistake() {
        let fragments: BTreeMap<String, DeathNode> =
            BTreeMap::from([("elemental".into(), parse("First([(when: Tag(\"ambition.fire\"), then: Style(\"scorch\"))])"))]);
        let tree: DeathNode = parse("First([(then: Use(\"elemental\")), (then: Style(\"shred\"))])");
        let inlined = tree.inline(&fragments).expect("the fragment exists");
        assert!(!format!("{inlined:?}").contains("Use"));
        assert!(DeathNode::Use("missing".into()).inline(&fragments).is_err());
        let deaths = BTreeMap::from([("shred".to_owned(), DeathStyle { clip: vec!["death".into()], ..Default::default() })]);
        let found = problems(None, Some(&inlined), &deaths, &|_| false);
        assert!(found.iter().any(|p| p.contains("ambition.fire")), "{found:?}");
        assert!(found.iter().any(|p| p.contains("`scorch`")), "{found:?}");
        let beaten: MortalityNode = parse("First([(when: Tag(\"verb.smash\"), then: Beaten(at: 1))])");
        assert!(problems(Some(&beaten), None, &BTreeMap::new(), &|_| true).iter().any(|p| p.contains("Beaten")));
    }
}
