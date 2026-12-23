//! Story milestones: the named points of a story, as data.
//!
//! A milestone says what must come before it, what makes it true and what
//! replaces it. The save records it as one flag ([`milestone_flag`]), so it
//! goes through the ordinary flag path. A scene, a door or a conversation then
//! asks for one milestone, and does not list the facts of its neighbours.
//!
//! The runtime reaches a milestone and answers the conditions about it
//! (`ambition_platformer2d_runtime::milestones`).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

/// One point of the story.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Milestone {
    pub id: String,
    /// The milestones that must be reached first. `when` is not asked before.
    #[serde(default)]
    pub after: Vec<String>,
    /// The condition line that makes it true. It is reached once and kept.
    pub when: String,
    /// The milestones that end it. It is the story's present point until one
    /// of them is reached.
    #[serde(default)]
    pub replaced_by: Vec<String>,
}

/// A fact that the story reads and that nothing writes yet.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactNotYet {
    pub fact: String,
    /// Why, for the next author.
    pub why: String,
}

/// The file: the milestones of the story, and what is not written yet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Story {
    pub milestones: Vec<Milestone>,
    #[serde(default)]
    pub not_yet: Vec<FactNotYet>,
}

/// The save flag that records the milestone `id`.
pub fn milestone_flag(id: &str) -> String {
    format!("milestone.{id}")
}

/// Each row that a story cannot use, named by its milestone.
pub fn story_problems(story: &Story) -> Vec<String> {
    let rows = &story.milestones;
    let mut problems = Vec::new();
    for row in &story.not_yet {
        if row.fact.trim().is_empty() || row.why.trim().is_empty() {
            problems.push(format!("the `not_yet` row of `{}` needs a fact and a reason", row.fact));
        }
    }
    let mut ids = BTreeSet::new();
    for (index, row) in rows.iter().enumerate() {
        if row.id.is_empty() || row.id.contains(char::is_whitespace) {
            problems.push(format!("`[{index}].id` ({:?}) is empty or has a space; a condition cannot name it", row.id));
        } else if !ids.insert(row.id.as_str()) {
            problems.push(format!("two milestones have the id `{}`", row.id));
        }
        if row.when.trim().is_empty() {
            problems.push(format!("milestone `{}` has an empty `when`; nothing makes it true", row.id));
        }
    }
    for row in rows {
        for (field, named) in [("after", &row.after), ("replaced_by", &row.replaced_by)] {
            for id in named {
                if *id == row.id {
                    problems.push(format!("milestone `{}` names itself in `{field}`", row.id));
                } else if !ids.contains(id.as_str()) {
                    problems.push(format!("milestone `{}` names an unknown milestone `{id}` in `{field}`", row.id));
                }
            }
        }
    }
    // Take away each row whose `after` is all taken. What stays waits for itself.
    let mut left: BTreeMap<&str, &Milestone> = rows.iter().map(|row| (row.id.as_str(), row)).collect();
    loop {
        let ready: Vec<&str> = left.iter()
            .filter(|(_, row)| row.after.iter().all(|id| !left.contains_key(id.as_str())))
            .map(|(id, _)| *id)
            .collect();
        if ready.is_empty() {
            break;
        }
        for id in ready {
            left.remove(id);
        }
    }
    problems.extend(left.keys().map(|id| format!("milestone `{id}` can come only after itself (`after` makes a circle)")));
    problems
}

#[cfg(feature = "content_pack")]
mod content_schema {
    use ambition_content_pack::{lowered_rules, rules_schema, PreparedContentPack, SchemaRegistration};

    use super::{story_problems, Story};

    /// The authored FILE kind.
    pub const MILESTONES_SCHEMA: &str = "milestones";

    /// The schema, for a composition to install.
    pub fn milestones_schema() -> SchemaRegistration {
        rules_schema::<Story>(
            MILESTONES_SCHEMA,
            1,
            crate::quest::content_schema::QUEST_CAPABILITY,
            "The points of a story: for each one, what must come before it, the condition \
             that makes it true and the milestones that replace it.",
            story_problems,
        )
    }

    /// The story that `pack` states.
    pub fn lowered_story(pack: &PreparedContentPack) -> Option<&Story> {
        lowered_rules::<Story>(pack, MILESTONES_SCHEMA)
    }
}
#[cfg(feature = "content_pack")]
pub use content_schema::{lowered_story, milestones_schema, MILESTONES_SCHEMA};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_story_that_cannot_be_reached_or_named_is_refused() {
        let row = |id: &str, after: &[&str], replaced_by: &[&str]| Milestone {
            id: id.into(),
            after: after.iter().map(|id| (*id).to_owned()).collect(),
            when: "world.flag_set seen".into(),
            replaced_by: replaced_by.iter().map(|id| (*id).to_owned()).collect(),
        };
        let problems_of = |milestones| story_problems(&Story { milestones, not_yet: Vec::new() });
        assert_eq!(problems_of(vec![row("a", &[], &["b"]), row("b", &["a"], &[]), row("c", &["a", "b"], &[])]), Vec::<String>::new());
        for (rows, says) in [
            (vec![row("a b", &[], &[])], "has a space"),
            (vec![row("a", &[], &[]), row("a", &[], &[])], "two milestones"),
            (vec![row("a", &["b"], &[])], "unknown milestone `b` in `after`"),
            (vec![row("a", &[], &["b"])], "unknown milestone `b` in `replaced_by`"),
            (vec![row("a", &[], &["a"])], "names itself"),
            (vec![row("a", &["b"], &[]), row("b", &["a"], &[])], "makes a circle"),
            (vec![Milestone { when: " ".into(), ..row("a", &[], &[]) }], "empty `when`"),
        ] {
            let problems = problems_of(rows);
            assert!(problems.iter().any(|problem| problem.contains(says)), "{says}: {problems:?}");
        }
    }
}
