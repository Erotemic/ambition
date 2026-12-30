//! A request reserves time for a set. Each musician still has to reach a free instrument.
use crate::life::{LifeBook, LifeLedger};
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor,
    ConditionId, ConditionOutcome, ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot,
};
use ambition_persistence::save_data::{DurableSection, SectionRead};
use ambition_time::{DayClock, DayCycle};
use bevy::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Call {
    pub from: i64,
    pub until: i64,
}

impl ambition_persistence::durable_section::CanonicalEncoding for Call {}

impl Call {
    pub fn active(&self, now: i64) -> bool {
        (self.from..self.until).contains(&now)
    }
}

pub type Calls = BTreeMap<String, Call>;

struct Requests;

impl DurableSection for Requests {
    const KEY: &'static str = "life.calls";
    type Value = Calls;
}

fn mirror(In(saved): In<Option<Calls>>, ledger: Res<LifeLedger>) -> Option<Calls> {
    (ledger.is_changed()
        && saved
            .as_ref()
            .map_or(!ledger.calls.is_empty(), |rows| rows != &ledger.calls))
    .then(|| ledger.calls.clone())
}

fn restore(In(saved): In<SectionRead<Calls>>, mut ledger: ResMut<LifeLedger>) {
    ledger.calls = match saved {
        SectionRead::Read(rows) => rows,
        _ => Calls::new(),
    };
}

pub(crate) fn minute(clock: &DayClock, cycle: &DayCycle) -> i64 {
    i64::from(clock.day) * 1440 + (clock.hour(cycle) * 60.0).floor() as i64
}

struct Set {
    now: i64,
    hours: u32,
    called: bool,
    playing: bool,
    ready: bool,
}

impl Set {
    fn at(world: &World, stage: &str) -> Result<Self, String> {
        let Some((members, hours)) = world
            .get_resource::<LifeBook>()
            .and_then(|book| book.calls.get(stage))
        else {
            return Err(format!("There is no band at {stage}."));
        };
        let (Some(clock), Some(cycle), Some(ledger)) = (
            world.get_resource::<DayClock>(),
            world.get_resource::<DayCycle>(),
            world.get_resource::<LifeLedger>(),
        ) else {
            return Err("The stage is closed.".into());
        };
        let now = minute(clock, cycle);
        Ok(Self {
            now,
            hours: *hours,
            called: ledger.calls.get(stage).is_some_and(|call| call.active(now)),
            playing: !ledger.on_stage.is_disjoint(members),
            ready: members
                .iter()
                .any(|name| !ledger.expeditions.commits(name) && ledger.musicians.contains(name)),
        })
    }

    fn refusal(&self) -> Option<&'static str> {
        if self.called || self.playing {
            Some("One song at a time.")
        } else if !self.ready {
            Some("Nobody can come to the stage.")
        } else {
            None
        }
    }
}

const STAGE: ParamSpec = ParamSpec {
    name: "stage",
    kind: ParamKind::Name,
    summary: "the stage of the band",
};

pub(crate) fn publish(app: &mut App) {
    ambition_durable_sections::DurableSectionApp::durable_section::<Requests, _, _>(
        app, mirror, restore,
    );
    for (verb, summary, check) in [
        (
            "can_play",
            "at least one musician can start a set",
            can_play as fn(&World, &[AuthoredArg]) -> ConditionOutcome,
        ),
        ("playing", "a musician is at an instrument", playing),
        ("called", "the band has a request", called),
    ] {
        app.publish_condition(
            ConditionDescriptor {
                id: ConditionId::new("band", verb),
                params: &[STAGE],
                summary,
            },
            check,
        );
    }
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("band", "play"),
            params: &[STAGE],
            summary: "ask the band for a set",
        },
        change::<true>,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("band", "stop"),
            params: &[STAGE],
            summary: "end a request for music",
        },
        change::<false>,
    );
}

fn can_play(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    check(world, args, "can_play")
}
fn playing(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    check(world, args, "playing")
}
fn called(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    check(world, args, "called")
}

fn check(world: &World, args: &[AuthoredArg], verb: &str) -> ConditionOutcome {
    let Some(stage) = args.first().and_then(AuthoredArg::as_name) else {
        return ConditionOutcome::unanswerable("Give the name of a stage.");
    };
    let set = match Set::at(world, stage) {
        Ok(set) => set,
        Err(reason) => return ConditionOutcome::unanswerable(reason),
    };
    let reason = match verb {
        "called" => (!set.called).then_some("Nobody has called the band."),
        "playing" => (!set.playing).then_some("The band is quiet."),
        _ => set.refusal(),
    };
    ConditionOutcome::from_bool(reason.is_none(), || {
        WhyNot::new(
            format!("band.{verb}"),
            stage.to_owned(),
            reason.unwrap_or_default(),
        )
    })
}
fn change<const PLAY: bool>(
    world: &mut World,
    args: &[AuthoredArg],
    _: &CommandContext,
) -> CommandOutcome {
    let Some(stage) = args.first().and_then(AuthoredArg::as_name) else {
        return CommandOutcome::refused("Give the name of a stage.");
    };
    let set = match Set::at(world, stage) {
        Ok(set) => set,
        Err(reason) => return CommandOutcome::refused(reason),
    };
    let mut ledger = world.resource_mut::<LifeLedger>();
    if PLAY {
        if let Some(reason) = set.refusal() {
            return CommandOutcome::refused(reason);
        }
        ledger.calls.insert(
            stage.into(),
            Call {
                from: set.now,
                until: set.now + 60 * i64::from(set.hours),
            },
        );
    } else if set.called {
        ledger.calls.remove(stage);
    } else {
        return CommandOutcome::refused("Nobody has called the band.");
    }
    ledger.dormant_hour = None;
    CommandOutcome::Done
}
