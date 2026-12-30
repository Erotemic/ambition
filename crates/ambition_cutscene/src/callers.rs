//! Callers: people who come one at a time to the same place, each with a
//! quarrel. A talk calls one, and the scenes of the visit play by themselves.
//!
//! One `callers` row in a cutscene file says who can come, what they say and
//! which encounter their fight is. [`Callers::scenes`] writes the scenes of each
//! visit from it, so a new caller is one entry and its encounter, and no new
//! code. The rival captains of Roo Badely are the first customer.
//!
//! A visit has these steps. Each is a scene that starts on its own condition, so
//! a death, a load or a walk through a door takes the visit up where it was:
//!
//! 1. **Called.** The series' `called_by` fact is on: the first caller who has
//!    not been comes. `<series>.<caller>.comes` brings one caller by name.
//! 2. **Hail.** The `hail` beats play.
//! 3. **Boards.** The caller's encounter starts, and the caller is there.
//! 4. **Talk.** The room waits while they talk.
//! 5. **Fight.** Those named in `beside` fight the caller with the player.
//! 6. **Gives in** (optional). At a share of health the fight stops with a talk,
//!    and the caller leaves.
//! 7. **Farewell.** The `after` lines. `<series>.<caller>.been` stays on, and the
//!    encounter is reset, so that the caller can come again.

use serde::Deserialize;

use crate::{AttemptLate, CutsceneBeat, CutsceneScript, RoleCast, SceneHold};

/// The callers of one place. See the module.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Callers {
    /// The fact that a talk or a script sets to bring the next caller.
    pub called_by: String,
    /// What plays before each arrival.
    #[serde(default)]
    pub hail: Vec<CutsceneBeat>,
    /// The characters who fight the caller at the side of the player.
    #[serde(default)]
    pub beside: Vec<Friend>,
    /// Those who live here. A stray blow in the fight can turn one of them against
    /// the player: the farewell makes peace.
    #[serde(default)]
    pub crew: Vec<String>,
    /// Those who come, in the order they come in.
    pub list: Vec<Caller>,
}

/// One who fights at the player's side.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Friend {
    /// A character id.
    pub who: String,
    /// The place in the room where this one meets the caller. The talk waits for it.
    #[serde(default)]
    pub meets_at: Option<String>,
    /// The place this one goes back to after the farewell.
    #[serde(default)]
    pub home: Option<String>,
}

impl Friend {
    /// Walk to `place`, and wait for the arrival for no more than `seconds`.
    fn walks(&self, place: &Option<String>, seconds: f32) -> Option<CutsceneBeat> {
        Some(attempt_for(seconds, format!("actor.walk_to {} {} {WALKS}", self.who, place.as_ref()?)))
    }
}

/// One who comes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Caller {
    pub id: String,
    /// The caller's character id. The encounter's first wave brings one.
    pub who: String,
    pub encounter: String,
    pub talk: Vec<Line>,
    #[serde(default)]
    pub gives_in: Option<GivesIn>,
    #[serde(default)]
    pub after: Vec<Line>,
}

/// The character who speaks, and the words.
#[derive(Clone, Debug, Deserialize)]
pub struct Line(pub String, pub String);

/// The caller stops the fight and goes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GivesIn {
    /// The share of the most health, 0 to 1.
    pub at: f32,
    pub talk: Vec<Line>,
}

/// How a friend goes to the caller (a mind of the character catalog).
const WALKS: &str = "goes_on_its_way";
/// The longest that a talk waits for a friend to come.
const COMES_WITHIN: f32 = 8.0;
/// The seconds that the camera takes to go to the caller.
const TURN_TO_CALLER: f32 = 0.6;
/// The seconds between the last blow and the farewell.
const A_BREATH: f32 = 1.0;

fn lines(talk: &[Line]) -> impl Iterator<Item = CutsceneBeat> + '_ {
    talk.iter().map(|Line(who, text)| CutsceneBeat::Dialogue {
        to: None,
        speaker: String::new(),
        text: text.clone(),
        speaker_character_id: who.clone(),
    })
}

fn flag(id: &str, on: bool) -> CutsceneBeat {
    CutsceneBeat::SetFlag { id: id.to_string(), on }
}

/// Ask for `line`, and go on also when it is refused. Work that takes longer than
/// `seconds` goes on beside the scene.
fn attempt_for(seconds: f32, line: String) -> CutsceneBeat {
    CutsceneBeat::Attempt { line, seconds_at_most: seconds, then: Vec::new(), otherwise: Vec::new(), if_late: AttemptLate::Abandon }
}

fn attempt(line: String) -> CutsceneBeat {
    attempt_for(1.0, line)
}

impl Callers {
    /// What is wrong with the row that its type allows.
    fn problem(&self) -> Option<String> {
        if self.called_by.trim().is_empty() || self.list.is_empty() {
            return Some("the callers need a `called_by` fact and a list".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        self.list.iter().find_map(|caller| {
            let blank = [&caller.id, &caller.who, &caller.encounter].iter().any(|word| word.trim().is_empty() || word.contains(char::is_whitespace));
            if blank || caller.talk.is_empty() {
                return Some(format!("the caller {:?} needs an id, a character, an encounter and a talk", caller.id));
            }
            if caller.gives_in.as_ref().is_some_and(|end| !(end.at > 0.0 && end.at < 1.0) || end.talk.is_empty()) {
                return Some(format!("the caller {:?} gives in at a share of health between 0 and 1, with a talk", caller.id));
            }
            (!seen.insert(&caller.id)).then(|| format!("two callers have the id {:?}", caller.id))
        })
    }

    /// The scenes of each visit, for the series `series` in the rooms `rooms`.
    pub fn scenes(&self, series: &str, rooms: &[String]) -> Result<Vec<CutsceneScript>, String> {
        if let Some(problem) = self.problem() {
            return Err(format!("{series}: {problem}"));
        }
        if rooms.is_empty() {
            return Err(format!("{series}: callers need the rooms they come to (`starts_in`)"));
        }
        let scene = |id: String, when: String, beats: Vec<CutsceneBeat>| CutsceneScript {
            starts_when: Some(when),
            starts_in: rooms.to_vec(),
            ..CutsceneScript::new(id, beats)
        };
        let fact = |caller: &Caller, step: &str| format!("{series}.{}.{step}", caller.id);
        // One visit at a time: a caller who is asked for during a visit waits for its end.
        let here = format!("{series}.here");
        let mut scenes = Vec::new();
        for (index, caller) in self.list.iter().enumerate() {
            let [comes, hailed, met, gave_in, been] = ["comes", "hailed", "met", "gave_in", "been"].map(|step| fact(caller, step));
            let Caller { who, encounter, .. } = caller;
            let cast = vec![("caller".to_string(), RoleCast::Character(who.clone()))];
            let earlier: String = self.list[..index].iter().map(|earlier| format!(" and world.flag_set {}", fact(earlier, "been"))).collect();
            let fighting = format!("world.flag_set {met} and not encounter.cleared {encounter} and actor.count_is {who} 1");

            scenes.push(scene(
                fact(caller, "called"),
                format!("world.flag_set {} and not world.flag_set {here}{earlier} and not world.flag_set {been}", self.called_by),
                vec![flag(&self.called_by, false), flag(&comes, true)],
            ));
            let mut hail = self.hail.clone();
            hail.extend(self.beside.iter().filter_map(|friend| friend.walks(&friend.meets_at, 0.1)));
            hail.extend([flag(&here, true), flag(&hailed, true)]);
            scenes.push(scene(fact(caller, "hail"), format!("world.flag_set {comes} and not world.flag_set {here}"), hail));
            // The start is asked for until the caller is there. An encounter that
            // is in progress takes it as done.
            scenes.push(CutsceneScript {
                holds: SceneHold::Cast,
                ..scene(
                    fact(caller, "boards"),
                    format!("world.flag_set {comes} and world.flag_set {hailed} and not encounter.cleared {encounter} and actor.count_is {who} 0"),
                    vec![attempt(format!("encounter.start encounter:{encounter}")), CutsceneBeat::Wait { seconds: 0.1 }],
                )
            });
            let mut talk = vec![CutsceneBeat::CameraTrack { roles: vec!["caller".into()], seconds: TURN_TO_CALLER }];
            talk.extend(self.beside.iter().filter_map(|friend| friend.walks(&friend.meets_at, COMES_WITHIN)));
            talk.extend(lines(&caller.talk));
            talk.extend([CutsceneBeat::CameraRelease { seconds: 0.3 }, flag(&met, true)]);
            scenes.push(CutsceneScript {
                roles: cast.clone(),
                ..scene(
                    fact(caller, "talk"),
                    format!("world.flag_set {comes} and world.flag_set {hailed} and not world.flag_set {met} and actor.count_is {who} 1"),
                    talk,
                )
            });
            for Friend { who: friend, .. } in &self.beside {
                scenes.push(CutsceneScript {
                    holds: SceneHold::Cast,
                    ..scene(
                        format!("{}.{friend}", fact(caller, "beside")),
                        format!("{fighting} and actor.count_is {friend} 1 and not actor.in_directed_fight {friend}"),
                        vec![attempt_for(0.2, format!("actor.fight_to_yield {friend} {who}")), CutsceneBeat::Wait { seconds: 0.5 }],
                    )
                });
            }
            let stand_down = || self.beside.iter().map(|friend| attempt(format!("actor.stand_down {}", friend.who)));
            if let Some(end) = &caller.gives_in {
                let mut beats: Vec<_> = stand_down().collect();
                beats.push(CutsceneBeat::CameraTrack { roles: vec!["caller".into()], seconds: TURN_TO_CALLER });
                beats.extend(lines(&end.talk));
                beats.extend([
                    CutsceneBeat::CameraRelease { seconds: 0.3 },
                    flag(&gave_in, true),
                    attempt(format!("encounter.complete encounter:{encounter}")),
                    attempt("actor.retire @caller".into()),
                ]);
                scenes.push(CutsceneScript {
                    roles: cast,
                    ..scene(
                        fact(caller, "gives_in"),
                        format!("{fighting} and not world.flag_set {gave_in} and actor.health_at_most {who} {}", end.at),
                        beats,
                    )
                });
            }
            let mut farewell = vec![CutsceneBeat::Wait { seconds: A_BREATH }];
            farewell.extend(stand_down());
            farewell.extend(self.crew.iter().map(|mate| attempt(format!("actor.stand_down {mate}"))));
            farewell.extend(lines(&caller.after));
            farewell.extend(self.beside.iter().filter_map(|friend| friend.walks(&friend.home, 0.1)));
            farewell.push(attempt(format!("encounter.reset encounter:{encounter}")));
            farewell.extend([flag(&been, true), flag(&comes, false), flag(&hailed, false), flag(&met, false), flag(&gave_in, false), flag(&here, false)]);
            scenes.push(scene(fact(caller, "farewell"), format!("world.flag_set {met} and encounter.cleared {encounter}"), farewell));
        }
        Ok(scenes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(list: &str) -> Result<Vec<CutsceneScript>, String> {
        let text = format!("(called_by: \"called\", beside: [(who: \"npc_friend\", meets_at: Some(\"rail\"), home: Some(\"wheel\"))], crew: [\"npc_cook\"], hail: [Sound(cue: \"horn\")], list: [{list}])");
        let callers: Callers = ron::from_str(&text).map_err(|error| error.to_string())?;
        callers.scenes("rivals", &["deck".to_string()])
    }

    const FIRST: &str = r#"(id: "one", who: "npc_one", encounter: "rivals.one", talk: [("npc_one", "You!")])"#;
    const SECOND: &str = r#"(id: "two", who: "npc_two", encounter: "rivals.two", talk: [("npc_two", "You!")],
        gives_in: Some((at: 0.4, talk: [("npc_two", "Oh.")])), after: [("npc_friend", "Bye.")])"#;

    fn of<'a>(scenes: &'a [CutsceneScript], id: &str) -> &'a CutsceneScript {
        scenes.iter().find(|scene| scene.id == id).unwrap_or_else(|| panic!("no scene {id}"))
    }

    #[test]
    fn a_caller_is_written_out_as_the_scenes_of_a_visit() {
        let scenes = series(&format!("{FIRST}, {SECOND}")).unwrap();
        assert!(scenes.iter().all(|scene| scene.starts_in == ["deck"] && scene.starts_when.is_some()));
        // The second one waits for the first, and for the end of any visit.
        let called = of(&scenes, "rivals.two.called").starts_when.clone().unwrap();
        assert!(called.contains("world.flag_set rivals.one.been") && called.contains("not world.flag_set rivals.here"), "{called}");
        assert!(!of(&scenes, "rivals.one.called").starts_when.as_ref().unwrap().contains("rivals.two.been"));
        // Only the one who gives in has the scene for it.
        assert!(of(&scenes, "rivals.two.gives_in").starts_when.as_ref().unwrap().ends_with("actor.health_at_most npc_two 0.4"));
        assert!(!scenes.iter().any(|scene| scene.id == "rivals.one.gives_in"));
        // A scene that leaves the player free has no line that waits for a press.
        for scene in scenes.iter().filter(|scene| scene.holds == SceneHold::Cast) {
            assert!(!scene.beats.iter().any(|beat| matches!(beat, CutsceneBeat::Dialogue { .. })), "{}", scene.id);
        }
    }

    /// The farewell leaves only `been`, so the same caller can come again.
    #[test]
    fn a_visit_puts_back_each_fact_it_set() {
        let scenes = series(SECOND).unwrap();
        let mut on = std::collections::BTreeSet::new();
        for beat in scenes.iter().flat_map(|scene| &scene.beats) {
            if let CutsceneBeat::SetFlag { id, on: true } = beat {
                on.insert(id.clone());
            }
        }
        for beat in scenes.iter().flat_map(|scene| &scene.beats) {
            if let CutsceneBeat::SetFlag { id, on: false } = beat {
                on.remove(id);
            }
        }
        assert_eq!(on.into_iter().collect::<Vec<_>>(), ["rivals.two.been"]);
        for asked in ["encounter.reset encounter:rivals.two", "actor.stand_down npc_friend", "actor.walk_to npc_friend wheel goes_on_its_way", "actor.stand_down npc_cook"] {
            assert!(of(&scenes, "rivals.two.farewell").beats.iter().any(|beat| matches!(beat, CutsceneBeat::Attempt { line, .. } if line == asked)), "{asked}");
        }
    }

    #[test]
    fn a_row_that_cannot_play_is_refused() {
        assert!(series("").is_err(), "nobody comes");
        assert!(series(&format!("{FIRST}, {FIRST}")).is_err(), "one id twice");
        assert!(series(&SECOND.replace("0.4", "1.4")).is_err(), "a share over the whole");
        assert!(series(&FIRST.replace("[(\"npc_one\", \"You!\")]", "[]")).is_err(), "nothing to say");
    }
}
