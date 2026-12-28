//! The conditions of an entry ([`AskSpec`](ambition_extension_sdk::AskSpec)):
//! prepared one time at admission, answered at the read cut of a phase.
//!
//! The host names no condition vocabulary. The composition installs the one
//! it has as [`ConditionLines`].

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

use ambition_extension_sdk::Name;
use bevy::prelude::*;

use crate::{Admitted, PortNames, Refusal};

/// A checked condition line, as its vocabulary keeps it.
#[derive(Clone)]
pub struct PreparedLine {
    pub question: Arc<dyn Any + Send + Sync>,
    /// The line names `@self`, so each body has its own answer.
    pub of_subject: bool,
}

/// The condition vocabulary of this composition.
#[derive(Resource, Clone, Copy)]
pub struct ConditionLines {
    /// Check a line. `Err` says which word is wrong.
    pub prepare: fn(&World, &str) -> Result<PreparedLine, String>,
    /// The live room that an entry of this subject asks in, as a number.
    pub room_of: fn(&World, Entity) -> Option<u32>,
    /// Yes, no, or no answer, for this subject and its live room. The last
    /// argument is the path of the entry that asks.
    pub answer: fn(&World, &PreparedLine, Entity, &str) -> Option<bool>,
}

/// One condition of an admitted entry.
#[derive(Clone)]
pub struct PreparedAsk {
    pub name: Name,
    pub line: Name,
    pub prepared: PreparedLine,
}

impl std::fmt::Debug for PreparedAsk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {:?}", self.name, self.line)
    }
}

/// Prepare every condition line of `admitted`, or refuse each line that is
/// wrong.
pub(crate) fn prepare(world: &World, admitted: &mut Admitted) -> Result<(), Vec<Refusal>> {
    let lines = world.get_resource::<ConditionLines>();
    let mut refusals = Vec::new();
    for entry in &mut admitted.entries {
        let mut asks: Vec<PreparedAsk> = Vec::new();
        for ask in &entry.descriptor.asks {
            let prepared = if entry.descriptor.phase == ambition_extension_sdk::phases::CAMERA_POLICY {
                Err("a camera entry asks no conditions".to_owned())
            } else if asks.iter().any(|earlier| earlier.name == ask.name) {
                Err("two conditions of this entry have this name".to_owned())
            } else {
                lines.ok_or_else(|| "this game answers no conditions".to_owned()).and_then(|lines| (lines.prepare)(world, &ask.line))
            };
            match prepared {
                Ok(prepared) => asks.push(PreparedAsk { name: ask.name.clone(), line: ask.line.clone(), prepared }),
                Err(reason) => refusals.push(Refusal::Ask { entry: entry.path.clone(), ask: ask.name.to_string(), reason }),
            }
        }
        entry.asks = asks;
    }
    if refusals.is_empty() { Ok(()) } else { Err(refusals) }
}

/// The refusals as the author reads them, with the names of this composition.
pub(crate) fn refusal_lines(world: &World, refusals: &[Refusal]) -> String {
    Refusal::lines(refusals, &world.get_resource::<PortNames>().cloned().unwrap_or_default())
}

/// The answers of one phase in one tick. Two entries that ask one line in one
/// room share its answer.
#[derive(Default)]
pub(crate) struct PhaseAnswers<'a>(HashMap<(&'a str, Option<u32>, Option<Entity>), Option<bool>>);

impl<'a> PhaseAnswers<'a> {
    pub(crate) fn of(&mut self, world: &World, asks: &'a [PreparedAsk], subject: Entity, entry: &str) -> Vec<(Name, Option<bool>)> {
        let Some(lines) = world.get_resource::<ConditionLines>().filter(|_| !asks.is_empty()) else {
            return Vec::new();
        };
        let room = (lines.room_of)(world, subject);
        asks.iter()
            .map(|ask| {
                let whose = ask.prepared.of_subject.then_some(subject);
                let answer = *self
                    .0
                    .entry((ask.line.as_ref(), room, whose))
                    .or_insert_with(|| (lines.answer)(world, &ask.prepared, subject, entry));
                (ask.name.clone(), answer)
            })
            .collect()
    }
}
