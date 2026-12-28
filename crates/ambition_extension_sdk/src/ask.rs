//! Conditions that an entry asks before it runs.
//!
//! An entry states each condition by a name and a line
//! (`world.switch_on a and world.day_phase night`). The host prepares the line
//! at admission and answers it at the phase's read cut, so the entry reads a
//! fact: [`crate::Invocation::ask`], or `this.asks.<name>` in a script.

use crate::port::{Port, PortKey, PortRole};
use crate::wire::{self, WireError, WireReader};
use crate::Name;

/// The names of one entry's conditions are distinct, and each is a word a
/// script can write as a field.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AskSpec {
    pub name: Name,
    /// `domain.question arguments`, joined by `and` or `or`, with `not` before a
    /// question. `@self` names the body that the entry runs for.
    pub line: Name,
}

impl AskSpec {
    pub fn new(name: impl Into<Name>, line: impl Into<Name>) -> Self {
        Self { name: name.into(), line: line.into() }
    }

    pub(crate) fn put_list(list: &[Self], out: &mut Vec<u8>) {
        wire::put_u32(out, list.len() as u32);
        for ask in list {
            wire::put_str(out, &ask.name);
            wire::put_str(out, &ask.line);
        }
    }

    pub(crate) fn read_list(r: &mut WireReader<'_>) -> Result<Vec<Self>, WireError> {
        let n = r.read_len()?;
        (0..n).map(|_| Ok(Self::new(r.str()?.to_owned(), r.str()?.to_owned()))).collect()
    }
}

/// How the host gives the answers: an observation that each entry with
/// conditions has and no composition offers, so an entry cannot list it.
pub struct AnswersPort;

impl Port for AnswersPort {
    const KEY: PortKey = PortKey::new("ambition.extension.answers", 1);
    const ROLE: PortRole = PortRole::Observation;
    /// Each condition's name with yes, no, or no answer.
    type Value = Vec<(Name, Option<bool>)>;

    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        wire::put_u32(out, value.len() as u32);
        for (name, answer) in value {
            wire::put_str(out, name);
            wire::put_opt(out, *answer, wire::put_bool);
        }
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        let n = r.read_len()?;
        (0..n).map(|_| Ok((r.str()?.to_owned().into(), r.opt(WireReader::bool)?))).collect()
    }
}
