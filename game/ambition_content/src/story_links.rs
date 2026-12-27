//! Check the links of the story: each fact that content reads has something
//! that writes it, each milestone and each scene can be reached, and no two
//! scenes of one milestone can start on one tick.
//!
//! The check reads condition lines as text (`[not] <id> <args>`, joined with
//! `and` and `or`). It knows the facts of `world.flag_set` and the story
//! milestones. Every other question counts as one that play can answer yes.

use std::collections::{BTreeMap, BTreeSet};

use ambition_persistence::story::{milestone_flag, Milestone};
use ambition_platformer2d_ldtk::{field_text, LdtkProject};

use crate::content_validation::ContentValidationReport;

/// The commands whose argument names a fact that they write, and its place.
const FACT_COMMANDS: &[(&str, usize)] = &[("world.set_flag", 0), ("actor.travel_to", 4), ("actor.travel_via", 4)];

/// Facts that Rust writes for an id from another table, by their first word.
const FACT_FAMILIES: &[&str] = &[
    "erased_",         // `save_data::erased_flag`: a placement taken out of the world
    "gate.known.",     // `gate_network::gate_address_known_flag`: an address that a gate records
    "knows.",          // `body::knowledge::learned_flag`: what a resident has learned
    "poker.",          // `ambition_tables::poker`: how a card table ended
    "war.",            // `ambition_tables::war`: how a game of War ended
    "rummy.",          // `ambition_tables::rummy`: how a game of rummy ended
    "fifty_two.",      // `ambition_tables::fifty_two`: how a game of 52 Pickup ended
    "song.",           // `ambition_tables::band`: how a band's song ended
    "calendar.",       // `day_cycle::weekday_flag`: the day of the week
    "train.",          // `rendering/train_times.rs`: where a live train is, for a signal or a chute
    "region.",         // `world_facts::region_state_flag`: the state a region is in
];

/// The scripts that write facts. A script makes some names from parts, so a
/// text of the script that is the start of a fact's name, up to a number at
/// its end, counts as its writer.
const SCRIPTS: &[&str] = &[
    include_str!("../rhai/barrow_king.rhai"),
    include_str!("../rhai/overflow.rhai"),
    include_str!("../rhai/barrow_wheelworks.rhai"),
    include_str!("../rhai/basis_lens.rhai"),
    include_str!("../rhai/bossofthegame.rhai"),
    include_str!("../rhai/cloud_sheep.rhai"),
    include_str!("../rhai/intro_training.rhai"),
    include_str!("../rhai/kitchen_arena.rhai"),
    include_str!("../rhai/monty_show.rhai"),
    include_str!("../rhai/new_car.rhai"),
];

/// A script without the names that it only asks for (`"name" in room.flags`).
fn without_reads(text: &str) -> String {
    let mut parts: Vec<&str> = text.split("\" in ").collect();
    let last = parts.pop().unwrap_or_default();
    parts.iter().map(|part| part.rsplit_once('"').map_or(*part, |(before, _)| before)).chain([last]).collect::<Vec<_>>().join(" ")
}

/// One question of a condition line.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Term {
    denied: bool,
    id: String,
    subject: String,
}

/// The `or` of the `and`s of a line.
type Condition = Vec<Vec<Term>>;

fn condition(line: &str) -> Condition {
    let words: Vec<&str> = line.split_whitespace().collect();
    words.split(|word| *word == "or")
        .map(|clause| {
            clause.split(|word| *word == "and")
                .filter_map(|term| {
                    let (denied, term) = match term.split_first()? {
                        (&"not", rest) => (true, rest),
                        _ => (false, term),
                    };
                    // How a song or a table ended is a fact. A fight keeps its own record.
                    if let ["activity.ended", activity, result] = term[..] {
                        if !activity.starts_with(ambition_platformer2d_runtime::activities::FIGHT) {
                            let subject = ambition_persistence::story::activity_fact(activity, result);
                            return Some(Term { denied, id: "world.flag_set".to_owned(), subject });
                        }
                    }
                    Some(Term { denied, id: (*term.first()?).to_owned(), subject: term.get(1).map_or_else(String::new, |word| (*word).to_owned()) })
                })
                .collect()
        })
        .collect()
}

/// The fact that a command line writes.
fn written_by(line: &str) -> Option<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    if let ["activity.end", activity, result] = words[..] {
        return Some(ambition_persistence::story::activity_fact(activity, result));
    }
    let (_, place) = FACT_COMMANDS.iter().find(|(id, _)| words.first() == Some(id))?;
    if words[0] == "world.set_flag" && words.get(2) != Some(&"true") {
        return None;
    }
    words.get(place + 1).filter(|fact| **fact != "-").map(|fact| (*fact).to_owned())
}

/// The fact that a command line takes back.
fn taken_back_by(line: &str) -> Option<String> {
    match line.split_whitespace().collect::<Vec<_>>()[..] {
        ["world.set_flag", fact, "false"] => Some(fact.to_owned()),
        _ => None,
    }
}

/// What the check needs of one scene.
#[derive(Clone, Debug, Default)]
struct Scene {
    id: String,
    /// `None`: a place, a room or a script starts it.
    starts_when: Option<Condition>,
    starts_in: Vec<String>,
    seen: Option<String>,
    writes: BTreeSet<String>,
    /// It holds only its cast, and the room plays on.
    holds_cast: bool,
    /// The characters that its roles and its commands name.
    cast: BTreeSet<String>,
    /// The facts that each playing of it sets, in no branch.
    always_sets: BTreeSet<String>,
}

#[derive(Clone, Debug, Default)]
struct Story {
    /// Where each condition is, and its line.
    reads: Vec<(String, Condition)>,
    /// The facts with a writer that is not a scene or a milestone.
    written: BTreeSet<String>,
    /// The start of a name that a script can finish.
    script_texts: BTreeSet<String>,
    /// The facts that something takes back.
    cleared: BTreeSet<String>,
    scenes: Vec<Scene>,
    milestones: Vec<Milestone>,
    not_yet: BTreeSet<String>,
}

/// Report each broken link of the shipped story.
pub(crate) fn validate(
    pack: &ambition_content_pack::PreparedContentPack,
    project: &LdtkProject,
    rooms: &[ambition_platformer2d::world::rooms::RoomSpec],
    written: BTreeSet<String>,
    report: &mut ContentValidationReport,
) {
    let story = Story::of(pack, project, written);
    // A project that borrows the game's dialogue for its own world states no
    // milestones. It does not tell this story, so its links are not its own to
    // keep: judged by them, no edit of the project would reload.
    if story.milestones.is_empty() {
        return;
    }
    report.extend_errors(story.broken_links());
    report.extend_errors(story.scenes_that_start_together().into_iter().filter(|(_, at)| *at).map(|(text, _)| text));
    // A run can begin at each milestone. Rooms that do not compose are told by
    // their own check.
    let characters = crate::character_catalog::catalog_of(pack);
    report.extend_errors(story.milestones.iter().filter_map(|row| {
        let from = &row.lead.as_ref()?.from;
        characters.display_name(from).is_none().then(|| format!("the lead of milestone `{}` names an unknown character `{from}`", row.id))
    }));
    if !rooms.is_empty() {
        report.extend_errors(story.milestones.iter().filter_map(|row| crate::start_profile::milestone_save(pack, rooms, &row.id).err()));
    }
}

impl Story {
    fn of(pack: &ambition_content_pack::PreparedContentPack, project: &LdtkProject, mut written: BTreeSet<String>) -> Self {
        use ambition_cutscene::CutsceneBeat as Beat;
        let mut reads = Vec::new();
        let mut scenes = Vec::new();
        let mut cleared = BTreeSet::new();
        let characters = crate::character_catalog::catalog_of(pack);
        let is_character = |word: &str| characters.get(word).is_some();
        for script in crate::dialogue::cutscene_defaults::cutscene_scripts_of(pack) {
            let mut scene = Scene {
                id: script.id.clone(),
                starts_when: script.starts_when.as_deref().map(condition),
                starts_in: script.starts_in.clone(),
                seen: script.seen_flag.clone(),
                writes: script.seen_flag.iter().cloned().collect(),
                holds_cast: script.holds == ambition_cutscene::SceneHold::Cast,
                cast: script.roles.iter().filter_map(|(_, cast)| match cast {
                    ambition_cutscene::RoleCast::Character(id) | ambition_cutscene::RoleCast::FirstOf(id) => Some(id.clone()),
                    _ => None,
                }).collect(),
                always_sets: script.beats.iter().filter_map(|beat| match beat {
                    Beat::SetFlag { id, on: true } => Some(id.clone()),
                    _ => None,
                }).collect(),
            };
            reads.extend(scene.starts_when.iter().map(|line| (format!("scene `{}` starts_when", scene.id), line.clone())));
            for beat in ambition_cutscene::authored_beats(&script.beats) {
                if let Some((line, _)) = beat.condition() {
                    reads.push((format!("a beat of scene `{}`", scene.id), condition(line)));
                }
                match beat {
                    Beat::SetFlag { id, on: true } => drop(scene.writes.insert(id.clone())),
                    Beat::SetFlag { id, on: false } => drop(cleared.insert(id.clone())),
                    Beat::Command { line } | Beat::Attempt { line, .. } => {
                        scene.writes.extend(written_by(line));
                        scene.cast.extend(line.split_whitespace().filter(|word| is_character(word)).map(str::to_owned));
                        cleared.extend(taken_back_by(line));
                    }
                    _ => {}
                }
            }
            scenes.push(scene);
        }
        // A scene is the writer of its facts, so that a scene nothing can
        // start does not count as one.
        for scene in &scenes {
            for fact in &scene.writes {
                written.remove(fact);
            }
        }
        for file in crate::dialogue::yarn::yarn_files(pack) {
            for (line, body) in crate::dialogue::yarn::executable_regions(&file.text) {
                cleared.extend(taken_back_by(&body.replace(['"', '<', '>'], " ").replacen("command", "", 1)));
                for id in ["world.flag_set", "story.now", "story.reached"] {
                    for rest in body.split(&format!("\"{id}\"")).skip(1) {
                        if let Some(subject) = rest.trim_start_matches([',', ' ']).strip_prefix('"').and_then(|rest| rest.split('"').next()) {
                            let term = Term { denied: false, id: id.to_owned(), subject: subject.to_owned() };
                            reads.push((format!("{}:{line}", file.path), vec![vec![term]]));
                        }
                    }
                }
            }
        }
        written.extend(crate::dialogue::dialogue_set_flags(pack));
        for level in &project.levels {
            let metadata = level.level_metadata();
            written.extend(metadata.while_live.as_deref().and_then(written_by));
            reads.extend(metadata.while_live_when.iter().map(|line| (format!("while_live_when of level `{}`", level.identifier), condition(line))));
            for entity in level.all_entity_instances() {
                for field in ["gated_by", "present_when", "wakes_when"] {
                    if let Some(line) = field_text(entity, field) {
                        reads.push((format!("{field} of {} `{}` in level `{}`", entity.identifier, entity.iid, level.identifier), condition(&line)));
                    }
                }
                written.extend(field_text(entity, "on_activate").as_deref().and_then(written_by));
            }
        }
        for chain in ambition_content_schemas::flag_chains::lowered_flag_chains(pack).into_iter().flatten() {
            written.insert(chain.set.clone());
        }
        for well in crate::items::wells::lowered(pack).values() {
            written.extend(well.takes.keys().flat_map(|item| well.facts(item)));
        }
        let ambition_persistence::story::Story { milestones, not_yet } = ambition_persistence::story::lowered_story(pack).cloned().unwrap_or_default();
        let not_yet = not_yet.into_iter().map(|row| row.fact).collect();
        reads.extend(milestones.iter().map(|row| (format!("milestone `{}`", row.id), condition(&row.when))));
        let script_texts = SCRIPTS.iter()
            .flat_map(|text| without_reads(text).split(['"', '`', '$', '{', '}', ' ', '\n']).map(str::to_owned).collect::<Vec<_>>())
            .filter(|text| text.len() > 3 && text.contains('_'))
            .collect();
        Self { reads, written, script_texts, cleared, scenes, milestones, not_yet }
    }

    fn written_outside_scenes(&self, fact: &str) -> bool {
        self.written.contains(fact)
            || FACT_FAMILIES.iter().any(|family| fact.starts_with(family))
            || self.script_texts.contains(fact)
            || self.script_texts.contains(fact.trim_end_matches(|c: char| c.is_ascii_digit()))
    }

    /// The milestones that are reached for certain when `id` is: itself and
    /// all that come before it.
    fn reached_with<'a>(&'a self, id: &'a str, reached: &mut BTreeSet<&'a str>) {
        if reached.insert(id) {
            for before in self.milestones.iter().filter(|row| row.id == id).flat_map(|row| &row.after) {
                self.reached_with(before, reached);
            }
        }
    }

    /// Whether these questions, asked together, can never all hold.
    fn contradicts(&self, terms: &[Term]) -> bool {
        let mut reached = BTreeSet::new();
        for term in terms.iter().filter(|term| !term.denied) {
            match term.id.as_str() {
                "story.now" | "story.reached" => self.reached_with(&term.subject, &mut reached),
                "world.flag_set" => {
                    if let Some(id) = term.subject.strip_prefix("milestone.") {
                        self.reached_with(id, &mut reached);
                    }
                }
                _ => {}
            }
        }
        let over = |id: &str| self.milestones.iter().any(|row| row.id == id && row.replaced_by.iter().any(|next| reached.contains(next.as_str())));
        terms.iter().any(|term| {
            let subject = term.subject.as_str();
            let denies_a_reached_one = term.denied && match term.id.as_str() {
                "story.reached" => reached.contains(subject),
                "world.flag_set" => subject.strip_prefix("milestone.").is_some_and(|id| reached.contains(id)),
                _ => false,
            };
            denies_a_reached_one
                || (!term.denied && term.id == "story.now" && over(subject))
                || (!term.denied && terms.iter().any(|other| other.denied && other.id == term.id && other.subject == term.subject && !subject.is_empty()))
        })
    }

    /// Each fact, milestone or scene that play cannot reach, and why.
    fn broken_links(&self) -> Vec<String> {
        let mut broken = Vec::new();
        let ids: BTreeSet<&str> = self.milestones.iter().map(|row| row.id.as_str()).collect();
        let by_scene: BTreeSet<&str> = self.scenes.iter().flat_map(|scene| &scene.writes).map(String::as_str).collect();
        let milestone_flags: BTreeSet<String> = self.milestones.iter().map(|row| milestone_flag(&row.id)).collect();
        // One message for each fact, with every reader.
        let mut unwritten: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (place, line) in &self.reads {
            for term in line.iter().flatten() {
                match term.id.as_str() {
                    "story.now" | "story.reached" if !ids.contains(term.subject.as_str()) => {
                        broken.push(format!("{place} asks for the milestone `{}`, and `milestones.ron` has no such row", term.subject));
                    }
                    "world.flag_set" if !self.written_outside_scenes(&term.subject)
                        && !by_scene.contains(term.subject.as_str())
                        && !milestone_flags.contains(&term.subject) =>
                    {
                        unwritten.entry(term.subject.as_str()).or_default().insert(place);
                    }
                    _ => {}
                }
            }
        }
        broken.extend(self.not_yet.iter().filter(|fact| !unwritten.contains_key(fact.as_str()))
            .map(|fact| format!("`milestones.ron` says that nothing writes `{fact}` yet; it has a writer now, or no reader, so remove the row")));
        broken.extend(unwritten.iter().filter(|(fact, _)| !self.not_yet.contains(**fact)).map(|(fact, places)| {
            format!("nothing writes the fact `{fact}`, which is read by {}", places.iter().copied().collect::<Vec<_>>().join("; "))
        }));

        // What play can come to: a scene or a milestone adds its facts when a
        // clause of its condition can hold.
        let mut facts: BTreeSet<String> = BTreeSet::new();
        let (mut played, mut reached) = (BTreeSet::new(), BTreeSet::new());
        let holds = |term: &Term, facts: &BTreeSet<String>| {
            term.denied || match term.id.as_str() {
                // A fact that nothing writes is told above, not once more for
                // each thing that waits for it.
                "world.flag_set" => facts.contains(&term.subject) || self.written_outside_scenes(&term.subject) || unwritten.contains_key(term.subject.as_str()),
                "story.now" | "story.reached" => facts.contains(&milestone_flag(&term.subject)) || !ids.contains(term.subject.as_str()),
                _ => true,
            }
        };
        loop {
            let before = (played.len(), reached.len());
            for scene in &self.scenes {
                let can = scene.starts_when.as_ref().is_none_or(|line| {
                    line.iter().any(|clause| !self.contradicts(clause) && clause.iter().all(|term| holds(term, &facts)))
                });
                if can && played.insert(scene.id.as_str()) {
                    facts.extend(scene.writes.iter().cloned());
                }
            }
            for row in &self.milestones {
                let after = row.after.iter().map(|id| Term { denied: false, id: "story.reached".to_owned(), subject: id.clone() });
                let after: Vec<Term> = after.collect();
                let can = condition(&row.when).iter().any(|clause| {
                    let all: Vec<Term> = clause.iter().chain(&after).cloned().collect();
                    !self.contradicts(&all) && all.iter().all(|term| holds(term, &facts))
                });
                if can && reached.insert(row.id.as_str()) {
                    facts.insert(milestone_flag(&row.id));
                }
            }
            if before == (played.len(), reached.len()) {
                break;
            }
        }
        let waits_for = |line: &Condition| {
            let missing: BTreeSet<&str> = line.iter().flatten().filter(|term| !holds(term, &facts)).map(|term| term.subject.as_str()).collect();
            if missing.is_empty() {
                "its questions cannot hold together".to_owned()
            } else {
                format!("it waits for {}", missing.into_iter().map(|fact| format!("`{fact}`")).collect::<Vec<_>>().join(", "))
            }
        };
        for scene in self.scenes.iter().filter(|scene| !played.contains(scene.id.as_str())) {
            broken.push(format!("nothing can start the scene `{}`: {}", scene.id, scene.starts_when.as_ref().map_or_else(String::new, waits_for)));
        }
        for row in self.milestones.iter().filter(|row| !reached.contains(row.id.as_str())) {
            let mut line = condition(&row.when);
            for clause in &mut line {
                clause.extend(row.after.iter().map(|id| Term { denied: false, id: "story.reached".to_owned(), subject: id.clone() }));
            }
            broken.push(format!("nothing can reach the milestone `{}`: {}", row.id, waits_for(&line)));
        }
        broken
    }

    /// The one scene that writes a fact, when nothing else does.
    fn only_writer(&self, fact: &str) -> Option<&Scene> {
        let mut writers = self.scenes.iter().filter(|scene| scene.writes.contains(fact));
        writers.next().filter(|scene| scene.seen.is_some() && writers.next().is_none() && !self.written_outside_scenes(fact))
    }

    /// The questions of a clause, and what play did before they could hold: a
    /// fact with one writer says that the writer has played, so what the
    /// writer always sets and what it waited for were true. A fact that
    /// something takes back is not followed.
    fn with_the_past(&self, clause: &[Term]) -> Vec<Term> {
        let fact = |subject: &str| Term { denied: false, id: "world.flag_set".to_owned(), subject: subject.to_owned() };
        let mut all = clause.to_vec();
        let mut next = 0;
        while let Some(term) = all.get(next).cloned() {
            next += 1;
            if term.denied || term.id != "world.flag_set" {
                continue;
            }
            let Some(scene) = self.only_writer(&term.subject) else { continue };
            let mut past: Vec<Term> = scene.always_sets.iter().chain(&scene.seen).map(|subject| fact(subject)).collect();
            if let Some([line]) = scene.starts_when.as_deref() {
                past.extend(line.iter().filter(|term| !term.denied).filter_map(|term| match term.id.as_str() {
                    "world.flag_set" => Some(term.clone()),
                    "story.now" | "story.reached" => Some(Term { id: "story.reached".to_owned(), ..term.clone() }),
                    _ => None,
                }));
            }
            for term in past {
                if !all.contains(&term) && !(term.id == "world.flag_set" && self.cleared.contains(&term.subject)) {
                    all.push(term);
                }
            }
        }
        all
    }

    /// Each two scenes that start on a condition and can start on one tick,
    /// and whether both ask for the present milestone. Two such scenes have no
    /// stated order, so the content check refuses them. Two scenes that share
    /// no character play side by side, unless both hold the room. The older
    /// scenes keep out of each other's way with facts that this check cannot
    /// follow.
    fn scenes_that_start_together(&self) -> Vec<(String, bool)> {
        let started: Vec<(&Scene, &Condition)> = self.scenes.iter().filter_map(|scene| Some((scene, scene.starts_when.as_ref()?))).collect();
        let asks_now = |line: &Condition| line.iter().all(|clause| clause.iter().any(|term| term.id == "story.now" && !term.denied));
        let unseen = |scene: &Scene| scene.seen.clone().map(|subject| Term { denied: true, id: "world.flag_set".to_owned(), subject });
        let mut pairs = Vec::new();
        for (index, (a, when_a)) in started.iter().enumerate() {
            for (b, when_b) in &started[index + 1..] {
                let apart = !a.starts_in.is_empty() && !b.starts_in.is_empty() && !a.starts_in.iter().any(|room| b.starts_in.contains(room));
                let side_by_side = (a.holds_cast || b.holds_cast) && a.cast.is_disjoint(&b.cast);
                let together = !apart && !side_by_side && when_a.iter().any(|left| when_b.iter().any(|right| {
                    let mut all = self.with_the_past(&[&left[..], &right[..]].concat());
                    all.extend(unseen(a).into_iter().chain(unseen(b)));
                    !self.contradicts(&all)
                }));
                if together {
                    pairs.push((format!("the scenes `{}` and `{}` can start on one tick; give each its own milestone, or a fact that only one of them asks for", a.id, b.id), asks_now(when_a) && asks_now(when_b)));
                }
            }
        }
        pairs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn milestone(id: &str, after: &[&str], when: &str, replaced_by: &[&str]) -> Milestone {
        let own = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect();
        let start = ambition_persistence::story::MilestoneStart { room: "room".into(), facts: vec![], over: vec![], cast: vec![], items: vec![] };
        Milestone { id: id.into(), after: own(after), when: when.into(), replaced_by: own(replaced_by), lead: None, start }
    }

    fn scene(id: &str, starts_when: &str, writes: &[&str]) -> Scene {
        let seen = format!("{id}_seen");
        Scene {
            id: id.into(),
            starts_when: Some(condition(starts_when)),
            starts_in: Vec::new(),
            writes: writes.iter().map(|fact| (*fact).to_owned()).chain([seen.clone()]).collect(),
            seen: Some(seen),
            ..Scene::default()
        }
    }

    /// `arrive` is set by a room; the story is arrival, then the inn.
    fn story() -> Story {
        let milestones = vec![
            milestone("arrival", &[], "world.flag_set arrive", &["inn"]),
            milestone("inn", &["arrival"], "world.flag_set hello_seen", &[]),
        ];
        let scenes = vec![scene("hello", "story.now arrival", &[]), scene("rest", "story.now inn", &[])];
        let mut story = Story { milestones, scenes, written: BTreeSet::from(["arrive".to_owned()]), ..Story::default() };
        story.reads = story.milestones.iter().map(|row| (format!("milestone `{}`", row.id), condition(&row.when)))
            .chain(story.scenes.iter().map(|scene| (scene.id.clone(), scene.starts_when.clone().unwrap())))
            .collect();
        story
    }

    #[test]
    fn a_whole_story_has_no_broken_link() {
        assert_eq!(story().broken_links(), Vec::<String>::new());
        assert_eq!(story().scenes_that_start_together(), Vec::new());
    }

    #[test]
    fn a_script_that_asks_for_a_fact_is_not_its_writer() {
        let text = without_reads(r#"if "asked_one" in room.flags && !("asked_two" in room.flags) { set("told_one") }"#);
        assert!(!text.contains("asked") && text.contains("\"told_one\""), "{text}");
    }

    /// The first missing link is named, and so is each thing it holds back.
    #[test]
    fn a_broken_link_names_its_row() {
        let mut lost = story();
        lost.scenes.remove(0);
        lost.reads.retain(|(place, _)| place != "hello");
        let told = lost.broken_links();
        assert!(told.iter().any(|line| line.contains("nothing writes the fact `hello_seen`") && line.contains("milestone `inn`")), "{told:?}");

        let mut unreachable = story();
        unreachable.milestones[1].when = "story.now nowhere and world.flag_set hello_seen".into();
        unreachable.reads.push(("milestone `inn`".into(), condition("story.now nowhere")));
        assert!(unreachable.broken_links().iter().any(|line| line.contains("asks for the milestone `nowhere`")));

        // The scene that makes `inn` true waits for `inn`.
        let mut circle = story();
        circle.scenes[0].starts_when = Some(condition("story.now inn"));
        let told = circle.broken_links();
        assert!(told.iter().any(|line| line.contains("reach the milestone `inn`") && line.contains("`hello_seen`")), "{told:?}");
        assert!(told.iter().any(|line| line.contains("start the scene `rest`")), "{told:?}");

        // `arrival` is over when `inn` is reached.
        let mut never = story();
        never.scenes[1].starts_when = Some(condition("story.now arrival and story.reached inn"));
        assert!(never.broken_links().iter().any(|line| line.contains("scene `rest`") && line.contains("cannot hold together")));
    }

    #[test]
    fn a_result_that_no_activity_gives_is_a_broken_link() {
        let mut played = story();
        played.reads.push(("a door".into(), condition("activity.ended dance.waltz passed and activity.ended fight.yard lost")));
        assert!(played.broken_links()[0].contains("`dance.waltz.passed`"));
        played.written.extend(written_by("activity.end dance.waltz passed"));
        assert_eq!(played.broken_links(), Vec::<String>::new());
    }

    #[test]
    fn a_fact_can_wait_for_its_writer_until_it_has_one() {
        let mut later = story();
        later.reads.push(("a door".into(), condition("world.flag_set pass_open")));
        assert_eq!(later.broken_links().len(), 1);
        later.not_yet.insert("pass_open".into());
        assert_eq!(later.broken_links(), Vec::<String>::new());
        later.written.insert("pass_open".into());
        assert!(later.broken_links()[0].contains("remove the row"));
    }

    #[test]
    fn two_scenes_of_one_milestone_need_a_fact_between_them() {
        let mut two = story();
        two.scenes.push(scene("wave", "story.now arrival", &[]));
        let pairs = two.scenes_that_start_together();
        assert!(pairs.len() == 1 && pairs[0].1 && pairs[0].0.contains("`hello` and `wave`"), "{pairs:?}");
        for apart in ["story.now arrival and world.flag_set hello_seen", "story.now inn and world.flag_set rest_seen"] {
            two.scenes[2].starts_when = Some(condition(apart));
            assert_eq!(two.scenes_that_start_together(), Vec::new(), "{apart}");
        }
        two.scenes[2].starts_when = Some(condition("story.now arrival"));
        two.scenes[0].starts_in = vec!["station".into()];
        two.scenes[2].starts_in = vec!["street".into()];
        assert_eq!(two.scenes_that_start_together(), Vec::new(), "two rooms");

        // In one room, a scene that holds only its cast plays beside another
        // cast, and not beside its own.
        two.scenes[2].starts_in = vec!["station".into()];
        two.scenes[2].holds_cast = true;
        two.scenes[2].cast = ["alice".to_owned()].into();
        two.scenes[0].cast = ["bob".to_owned()].into();
        assert_eq!(two.scenes_that_start_together(), Vec::new(), "two casts");
        two.scenes[0].cast.insert("alice".into());
        assert_eq!(two.scenes_that_start_together().len(), 1);

        // `wave` waits for `rest`, and `rest` waited for `inn`, so `arrival` was over.
        two.scenes[2].starts_when = Some(condition("world.flag_set rest_seen"));
        assert_eq!(two.scenes_that_start_together(), Vec::new(), "the past of a fact");
    }

    /// The shipped story: what the content check says of it, and the older
    /// scenes that it does not judge yet.
    #[test]
    fn the_shipped_story_has_no_broken_link() {
        let project = LdtkProject::load_default_for_dev(&crate::worlds::world_manifest()).expect("the authored worlds load");
        let story = Story::of(crate::pack::shipped(), &project, crate::content_validation::shipped_written_facts(&project));
        let pairs = story.scenes_that_start_together();
        println!("{} pairs of scenes can start together:\n{}", pairs.len(), pairs.iter().map(|(text, _)| text.as_str()).collect::<Vec<_>>().join("\n"));
        assert_eq!(story.broken_links(), Vec::<String>::new());
        assert!(pairs.iter().all(|(_, at_a_milestone)| !at_a_milestone));
    }
}
