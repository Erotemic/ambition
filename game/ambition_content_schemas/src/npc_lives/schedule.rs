use super::{LifeRow, Observation};
use ambition_htn::{Action, Condition, Domain, Effect, Method, Operand, Primitive, Value};
use serde::Deserialize;

/// An ordered set of activity windows.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    pub windows: Vec<Window>,
    pub otherwise: Option<String>,
    /// Where the resident goes while it rains, before each window.
    #[serde(default)]
    pub in_rain: Option<InRain>,
}

/// A resident who works under the sky goes in when it rains.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InRain {
    /// The climate the work is under (`day.weather` in the game's rules).
    pub climate: String,
    /// The hours that this is for: the night has its own window.
    pub hours: (i64, i64),
    pub go_to: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub when_called: Option<String>,
    pub id: String,
    pub hours: (i64, i64),
    /// The days of the week it is open, 0 to 6. Empty: every day.
    #[serde(default)]
    pub weekdays: Vec<i64>,
    /// The named anchor of the room where the activity takes place.
    pub at: Option<String>,
    pub activity: Activity,
    /// The resident works or sits until the window ends, not for the length
    /// that `holds` gives the verb.
    #[serde(default)]
    pub lasts: bool,
    /// The resident who must be present when the activity starts.
    pub requires: Option<String>,
    /// The line to say when a visit reaches its destination.
    pub greeting: Option<String>,
    /// A timed task to do after arrival.
    pub linger: Option<String>,
    /// The next destination after the activity ends.
    pub then: Option<String>,
    /// Where the resident stays after the activity until the window ends.
    pub remain: Option<String>,
    /// The destination to use if the activity is unavailable.
    pub fallback: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Activity {
    Visit(String),
    Work(Vec<String>),
    Sit(Vec<String>),
    Sleep(Vec<String>),
    Play(Vec<String>),
    /// Places in one room and the row to play at each, again and again: a
    /// person at work in a shop. The window has no end but its hours, so the
    /// round sets no fact and starts again with each hour.
    Round(Vec<(String, String)>),
}

/// The verb of one stop in a round.
pub(super) const TEND: &str = "tend";
/// How often one plan goes round. The plan of the next hour starts again.
const PASSES: usize = 4;

const DAY: &str = "day";
const RAINING: &str = "schedule:raining";

impl Schedule {
    pub(super) fn bind_places(&mut self, mut resolve: impl FnMut(&mut String)) {
        if let Some(destination) = &mut self.otherwise {
            resolve(destination);
        }
        if let Some(rain) = &mut self.in_rain {
            resolve(&mut rain.go_to);
        }
        for window in &mut self.windows {
            for destination in window
                .at
                .iter_mut()
                .chain(&mut window.then)
                .chain(&mut window.remain)
                .chain(&mut window.fallback)
            {
                resolve(destination);
            }
            match &mut window.activity {
                Activity::Visit(destination) => resolve(destination),
                Activity::Round(stops) => stops.iter_mut().for_each(|(place, _)| resolve(place)),
                _ => {}
            }
        }
    }

    pub(super) fn bind_slots(&mut self, mut resolve: impl FnMut(&str, &str) -> Vec<String>) {
        for window in &mut self.windows {
            let (verb, slots) = match &mut window.activity {
                Activity::Visit(_) | Activity::Round(_) => continue,
                Activity::Work(slots) => ("work", slots),
                Activity::Sit(slots) => ("sit", slots),
                Activity::Sleep(slots) => ("sleep", slots),
                Activity::Play(slots) => ("play", slots),
            };
            *slots = std::mem::take(slots).into_iter().flat_map(|slot| {
                if let Some(role) = slot.strip_prefix('$') {
                    resolve(role, verb)
                } else {
                    vec![slot]
                }
            }).collect();
        }
    }

    pub(super) fn lower(&self) -> Domain {
        let mut domain = Domain {
            root: DAY.into(),
            compound: Default::default(),
            primitive: Default::default(),
        };
        let mut choices = Vec::new();
        for (stage, called) in self.windows.iter().filter_map(Window::called) {
            called.lower(&mut domain, self.otherwise.as_deref());
            choices.push(method(
                &called.id,
                vec![Condition::Eq(format!("called:{stage}"), bool_value(true))],
                vec![format!("{}.activity", called.id)],
            ));
        }
        if let Some(rain) = &self.in_rain {
            let (start, end) = rain.hours;
            let mut when = available(&rain.go_to);
            when.push(Condition::Eq(RAINING.into(), bool_value(true)));
            when.push(Condition::Ge("hour".into(), Operand::Is(Value::Int(start))));
            when.push(Condition::Lt("hour".into(), Operand::Is(Value::Int(end))));
            let go_in = walk(&mut domain, "in_rain".into(), &rain.go_to);
            choices.push(method("go in from the rain", when, vec![go_in]));
        }
        for window in &self.windows {
            window.lower(&mut domain, self.otherwise.as_deref());
            let (start, end) = window.hours;
            let open = Condition::Ge("hour".into(), Operand::Is(Value::Int(start)));
            let close = Condition::Lt("hour".into(), Operand::Is(Value::Int(end)));
            let ranges = if start < end {
                vec![vec![open, close]]
            } else {
                vec![vec![open], vec![close]]
            };
            let ranges: Vec<Vec<Condition>> = if window.weekdays.is_empty() {
                ranges
            } else {
                window.weekdays.iter().flat_map(|day| {
                    let on = Condition::Eq("weekday".into(), Operand::Is(Value::Int(*day)));
                    ranges.iter().map(move |hours| [vec![on.clone()], hours.clone()].concat())
                }).collect()
            };
            for mut when in ranges {
                if let Some(place) = &window.remain {
                    let mut complete = when.clone();
                    complete.push(Condition::Eq(window.id.clone(), bool_value(true)));
                    let stay = walk(&mut domain, format!("{}.remain", window.id), place);
                    choices.push(method("stay for the rest of the window", complete, vec![stay]));
                }
                // A night is not over because one began after midnight: the
                // sleep of the morning sets its fact in the day it ends in,
                // and the bed is open again that evening. Its end hour
                // limits it (`activity_ends`).
                if !matches!(window.activity, Activity::Sleep(_)) {
                    when.push(Condition::Ne(window.id.clone(), bool_value(true)));
                }
                choices.push(method(
                    &window.id,
                    when,
                    vec![format!("{}.activity", window.id)],
                ));
            }
        }
        let otherwise = self
            .otherwise
            .iter()
            .map(|dest| walk(&mut domain, "otherwise".into(), dest))
            .collect();
        choices.push(method("outside the activity windows", vec![], otherwise));
        domain.compound.insert(DAY.into(), choices);
        domain
    }

    pub(super) fn prepare_life(&self, life: &mut LifeRow) {
        if let Some(rain) = &self.in_rain {
            life.observes.insert(RAINING.into(), Observation::Raining(rain.climate.clone()));
        }
        for window in &self.windows {
            if let Some((stage, called)) = window.called() {
                life.observes.insert(format!("called:{stage}"), Observation::Called(stage.into()));
                if let Some(anchor) = &called.at {
                    life.observes.insert(called.here_fact(), Observation::AtPlace(anchor.trim_start_matches('@').into()));
                }
                for (index, (_, verb)) in called.slots().into_iter().enumerate() {
                    life.activity_calls.insert(called.slot_task(index, verb), stage.into());
                }
            }
            life.daily.insert(window.id.clone(), Value::Bool(false));
            if let Some(anchor) = &window.at {
                life.observes.insert(
                    window.here_fact(),
                    Observation::AtPlace(anchor.trim_start_matches('@').into()),
                );
            }
            if let Some(resident) = &window.requires {
                life.observes.insert(
                    window.company_fact(),
                    Observation::Present(resident.clone()),
                );
            }
            for (index, (slot, verb)) in window.slots().into_iter().enumerate() {
                life.observes
                    .insert(free_fact(slot), Observation::Free(slot.into()));
                if window.lasts || matches!(verb, "sleep" | "play") {
                    life.activity_ends.insert(window.slot_task(index, verb), window.hours.1);
                }
            }
            if let Activity::Round(stops) = &window.activity {
                for (index, (_, row)) in stops.iter().enumerate() {
                    life.activity_rows.insert(window.slot_task(index, TEND), row.clone());
                }
            }
        }
    }
}

impl Window {
    fn called(&self) -> Option<(&str, Self)> {
        let stage = self.when_called.as_deref()?;
        let mut window = self.clone();
        window.id.push_str(".called");
        window.when_called = None;
        Some((stage, window))
    }

    fn slot_task(&self, index: usize, verb: &str) -> String {
        format!("{}.{index}.{verb}", self.id)
    }

    fn here_fact(&self) -> String {
        format!("schedule:{}:here", self.id)
    }

    fn company_fact(&self) -> String {
        format!("schedule:{}:company", self.id)
    }

    pub(super) fn slots(&self) -> Vec<(&str, &str)> {
        match &self.activity {
            Activity::Visit(_) | Activity::Round(_) => vec![],
            Activity::Work(slots) => slots.iter().map(|slot| (slot.as_str(), "work")).collect(),
            Activity::Sit(slots) => slots.iter().map(|slot| (slot.as_str(), "sit")).collect(),
            Activity::Sleep(slots) => slots.iter().map(|slot| (slot.as_str(), "sleep")).collect(),
            Activity::Play(slots) => slots.iter().map(|slot| (slot.as_str(), "play")).collect(),
        }
    }

    fn lower(&self, domain: &mut Domain, otherwise: Option<&str>) {
        let after: Vec<_> = self
            .then
            .iter()
            .map(|dest| walk(domain, format!("{}.after", self.id), dest))
            .collect();
        let mut options = Vec::new();
        if let Activity::Visit(place) = &self.activity {
            let task = walk(domain, format!("{}.visit", self.id), place);
            let mut visit = vec![task];
            if let Some(greeting) = &self.greeting {
                visit.push(primitive(
                    domain,
                    format!("{}.greeting", self.id),
                    "say",
                    greeting,
                    vec![],
                ));
            }
            if let Some(linger) = &self.linger {
                visit.push(primitive(
                    domain,
                    format!("{}.linger", self.id),
                    linger,
                    place,
                    vec![],
                ));
            }
            domain
                .primitive
                .get_mut(visit.last().expect("visit task"))
                .expect("visit task")
                .effects = self.done();
            options.push(method(
                "visit",
                available(place),
                followed_by(visit, &after),
            ));
        }
        if let Activity::Round(stops) = &self.activity {
            let pass: Vec<_> = stops.iter().enumerate().map(|(i, (place, _))| {
                let stop = self.slot_task(i, "stop");
                let go = walk(domain, self.slot_task(i, "approach"), place);
                let tend = primitive(domain, self.slot_task(i, TEND), TEND, place, vec![]);
                // A place that is gone is passed by.
                domain.compound.insert(stop.clone(), vec![
                    method("tend", available(place), vec![go, tend]),
                    method("pass by", vec![], vec![]),
                ]);
                stop
            }).collect();
            options.push(method("go round", vec![], vec![pass; PASSES].concat()));
        }
        for (i, (place, verb)) in self.slots().into_iter().enumerate() {
            let task = |name| self.slot_task(i, name);
            let approach = walk(domain, task("approach"), place);
            let claim = primitive(domain, task("claim"), "claim", place, vec![]);
            let use_slot = primitive(domain, task(verb), verb, place, self.done());
            let release = primitive(domain, task("release"), "release", place, vec![]);
            let mut when = available(place);
            when.push(Condition::Eq(free_fact(place), bool_value(true)));
            options.push(method(
                place,
                when,
                followed_by(vec![approach, claim, use_slot, release], &after),
            ));
        }
        let slot_choice = format!("{}.options", self.id);
        let mut methods = Vec::new();
        if let Some(anchor) = &self.at {
            let here = self.here_fact();
            let mut when = available(anchor);
            when.push(Condition::Eq(here.clone(), bool_value(false)));
            let trip = walk(domain, format!("{}.trip", self.id), anchor);
            methods.push(method("travel to the place", when, vec![trip]));
            methods.push(method(
                "use the place",
                vec![Condition::Eq(here, bool_value(true))],
                vec![slot_choice.clone()],
            ));
        } else {
            methods.push(method(
                "choose an activity slot",
                vec![],
                vec![slot_choice.clone()],
            ));
        }
        let fallback: Vec<_> = self
            .fallback
            .iter()
            .map(|dest| walk(domain, format!("{}.fallback", self.id), dest))
            .collect();
        if self.requires.is_some() {
            let present = Condition::Eq(self.company_fact(), bool_value(true));
            for option in &mut options {
                option.when.push(present.clone());
            }
        }
        options.push(method("wait for an activity", vec![], fallback));
        let unavailable = otherwise
            .into_iter()
            .map(|dest| walk(domain, format!("{}.unavailable", self.id), dest))
            .collect();
        methods.push(method("wait for the destination", vec![], unavailable));
        domain.compound.insert(slot_choice, options);
        domain
            .compound
            .insert(format!("{}.activity", self.id), methods);
    }

    fn done(&self) -> Vec<Effect> {
        vec![Effect::Set(self.id.clone(), Value::Bool(true))]
    }
}

fn free_fact(place: &str) -> String {
    format!("schedule:free:{place}")
}

fn bool_value(value: bool) -> Operand {
    Operand::Is(Value::Bool(value))
}

fn available(place: &str) -> Vec<Condition> {
    ["absent", "unreachable"]
        .into_iter()
        .map(|reason| Condition::Ne(format!("{reason}:{place}"), bool_value(true)))
        .collect()
}

fn followed_by(mut tasks: Vec<String>, after: &[String]) -> Vec<String> {
    tasks.extend_from_slice(after);
    tasks
}

fn method(name: &str, when: Vec<Condition>, subtasks: Vec<String>) -> Method {
    Method {
        name: name.into(),
        when,
        subtasks,
    }
}

fn walk(domain: &mut Domain, name: String, target: &str) -> String {
    primitive(domain, name, "go_to", target, vec![])
}

fn primitive(
    domain: &mut Domain,
    name: String,
    verb: &str,
    target: &str,
    effects: Vec<Effect>,
) -> String {
    domain.primitive.insert(
        name.clone(),
        Primitive {
            when: vec![],
            effects,
            action: Action {
                verb: verb.into(),
                target: Some(target.into()),
            },
        },
    );
    name
}
