//! A rhythm game's rules, with no engine.
//!
//! A [`Chart`] says which notes a song has. A [`Run`] is one performance of
//! it: which notes were hit, the streak, the score and the crowd. A
//! [`Performer`] plays the notes. A [`Platter`] is the song's position in
//! time, which stops and starts with a record scratch.

pub mod chart;
pub mod performer;
pub mod platter;
pub mod run;

pub use chart::{Beat, Chart, ChartError, Level, Note, NoteKind, Section, MAX_LANES};
pub use performer::Performer;
pub use platter::Platter;
pub use run::{NoteState, Run, RunEvent, HIT_WINDOW};
