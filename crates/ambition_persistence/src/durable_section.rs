//! A part of the durable save that one native domain owns.
//!
//! A domain declares a [`DurableSection`] beside its own systems: a key that
//! names the domain, the type of its value, and the version of that type's
//! shape. The save keeps each section as a [`SavedSection`] (the version and
//! the RON text of the value) under its key, so a domain adds a section without
//! an edit to this crate and without a save version bump. A build that does not
//! know a key keeps its text and writes it back unchanged. The domain still
//! decides when it writes the section and when it restores from it (its
//! `DurableHorizonSet` and `DurableRestoreSet` systems).
//!
//! The contract:
//! - **One owner per key.** A composition declares each section once
//!   ([`DeclareDurableSection::declare_durable_section`]); a second type that
//!   claims a declared key panics while the app is built.
//! - **Missing is not unreadable.** [`AmbitionGameSaveData::section`] answers
//!   [`SectionRead::Missing`], [`SectionRead::Read`] or
//!   [`SectionRead::Unreadable`]. A section written by a newer shape, or one
//!   that does not decode, is unreadable, not absent.
//! - **An unreadable section survives.** [`AmbitionGameSaveData::write_section`]
//!   refuses to replace it, so a save cycle that started from defaults does not
//!   destroy what an older or newer build knew. Only
//!   [`AmbitionGameSaveData::discard_section`] removes it, on purpose.
//! - **The domain migrates its own shape.** A changed shape raises
//!   [`DurableSection::VERSION`] and teaches [`DurableSection::upgrade`] to read
//!   the older text. The save's version does not move.
//! - **The text is canonical.** It is `ron::ser::to_string` of the value with
//!   the default options, and a value's text must be a function of the value:
//!   no `HashMap` or `HashSet`, whose order differs between runs. The save's
//!   RON form is part of the rollback checksum. A write whose text does not
//!   read back to the same text is refused.

use std::collections::BTreeMap;

use bevy::prelude::{App, Resource};
use serde::{Deserialize, Serialize};

use crate::save_data::AmbitionGameSaveData;

/// A part of the durable save that one native domain owns: its key, the type of
/// its value and the version of that type's shape. See the module docs for the
/// contract.
pub trait DurableSection: 'static {
    /// `<domain>.<name>`: lowercase ASCII words of letters, digits and `_`,
    /// joined by dots, at least two of them (`time.day_clock`).
    const KEY: &'static str;
    /// The version of `Value`'s shape this build writes, from 1. Raise it when
    /// the shape changes, and teach [`Self::upgrade`] to read the older text.
    const VERSION: u32 = 1;
    type Value: Serialize + serde::de::DeserializeOwned;

    /// Read the text of a section written at an older `version` of this
    /// domain's shape. No upgrade is the default: the older section is
    /// unreadable, and the save keeps it.
    fn upgrade(version: u32, text: &str) -> Result<Self::Value, String> {
        let _ = text;
        Err(format!("no upgrade from version {version} of the section's shape"))
    }
}

/// One section as the save keeps it: the version of the shape that wrote it and
/// the RON text of its value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSection {
    pub(crate) version: u32,
    pub(crate) text: String,
}

/// What the save holds for a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SectionRead<T> {
    /// The save keeps no such section.
    Missing,
    /// The section's value, upgraded from an older shape if it was one.
    Read(T),
    /// The save keeps the section, and this build cannot read it. It is kept.
    Unreadable(UnreadableSection),
}

impl<T> SectionRead<T> {
    /// The value, if the section was read.
    pub fn value(self) -> Option<T> {
        match self {
            Self::Read(value) => Some(value),
            Self::Missing | Self::Unreadable(_) => None,
        }
    }
}

/// Why this build cannot read a section the save keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnreadableSection {
    /// Written by a newer shape of the domain than this build knows.
    FromTheFuture { key: &'static str, found: u32, known: u32 },
    /// The text does not read as the value of its version.
    DoesNotRead { key: &'static str, version: u32, error: String },
}

impl std::fmt::Display for UnreadableSection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FromTheFuture { key, found, known } => {
                write!(f, "the save's section `{key}` is version {found}; this build knows up to {known}")
            }
            Self::DoesNotRead { key, version, error } => {
                write!(f, "the save's section `{key}` (version {version}) does not read: {error}")
            }
        }
    }
}

/// Why [`AmbitionGameSaveData::write_section`] did not write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SectionRefusal {
    /// The save keeps an unreadable section under the key; writing would
    /// destroy it. [`AmbitionGameSaveData::discard_section`] removes it on purpose.
    KeepsUnreadable(UnreadableSection),
    /// The value does not encode.
    DoesNotEncode { key: &'static str, error: String },
    /// The value's text does not read back to the same text, so it is not a
    /// function of the value.
    NotCanonical { key: &'static str },
}

impl std::fmt::Display for SectionRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KeepsUnreadable(unreadable) => write!(f, "{unreadable}; it is kept, not written over"),
            Self::DoesNotEncode { key, error } => write!(f, "section `{key}` does not encode: {error}"),
            Self::NotCanonical { key } => {
                write!(f, "section `{key}`'s text does not read back to itself; its value must encode canonically")
            }
        }
    }
}

impl AmbitionGameSaveData {
    /// What the save holds for section `S`.
    pub fn section<S: DurableSection>(&self) -> SectionRead<S::Value> {
        let Some(saved) = self.sections.get(S::KEY) else { return SectionRead::Missing };
        let read = if saved.version > S::VERSION {
            return SectionRead::Unreadable(UnreadableSection::FromTheFuture {
                key: S::KEY,
                found: saved.version,
                known: S::VERSION,
            });
        } else if saved.version == S::VERSION {
            ron::from_str(&saved.text).map_err(|error| error.to_string())
        } else {
            S::upgrade(saved.version, &saved.text)
        };
        match read {
            Ok(value) => SectionRead::Read(value),
            Err(error) => {
                SectionRead::Unreadable(UnreadableSection::DoesNotRead { key: S::KEY, version: saved.version, error })
            }
        }
    }

    /// Keep `value` as section `S`, at this build's version of its shape. An
    /// unreadable section under the key is not written over.
    pub fn write_section<S: DurableSection>(&mut self, value: &S::Value) -> Result<(), SectionRefusal> {
        if let SectionRead::Unreadable(unreadable) = self.section::<S>() {
            return Err(SectionRefusal::KeepsUnreadable(unreadable));
        }
        let encode = |value: &S::Value| {
            ron::ser::to_string(value).map_err(|error| SectionRefusal::DoesNotEncode { key: S::KEY, error: error.to_string() })
        };
        let text = encode(value)?;
        let again = ron::from_str::<S::Value>(&text)
            .map_err(|_| SectionRefusal::NotCanonical { key: S::KEY })
            .and_then(|value| encode(&value))?;
        if again != text {
            return Err(SectionRefusal::NotCanonical { key: S::KEY });
        }
        self.sections.insert(S::KEY.to_owned(), SavedSection { version: S::VERSION, text });
        Ok(())
    }

    /// Remove section `S`, readable or not. The one way to drop an unreadable
    /// section: call it only when the domain means to lose what it held.
    pub fn discard_section<S: DurableSection>(&mut self) {
        self.sections.remove(S::KEY);
    }

    /// The keys of the sections the save keeps, in order.
    pub fn section_keys(&self) -> impl Iterator<Item = &str> {
        self.sections.keys().map(String::as_str)
    }
}

/// The sections a composition declared, by key, with the type that owns each.
#[derive(Resource, Debug, Default)]
pub struct DurableSections {
    owners: BTreeMap<&'static str, &'static str>,
}

impl DurableSections {
    /// Declare `S` as its key's owner. The same type declared twice is one
    /// declaration; another type claiming the key is refused.
    pub fn declare<S: DurableSection>(&mut self) -> Result<(), String> {
        let owner = std::any::type_name::<S>();
        if !key_is_well_formed(S::KEY) {
            return Err(format!(
                "durable section key `{}` ({owner}) is not `<domain>.<name>`: lowercase words of letters, \
                 digits and `_`, joined by dots",
                S::KEY
            ));
        }
        if S::VERSION == 0 {
            return Err(format!("durable section `{}` ({owner}) declares version 0; versions start at 1", S::KEY));
        }
        match self.owners.insert(S::KEY, owner) {
            Some(previous) if previous != owner => {
                self.owners.insert(S::KEY, previous);
                Err(format!("durable section key `{}` is claimed by both {previous} and {owner}", S::KEY))
            }
            _ => Ok(()),
        }
    }

    /// The type that owns `key`, if a domain declared it.
    pub fn owner(&self, key: &str) -> Option<&'static str> {
        self.owners.get(key).copied()
    }
}

fn key_is_well_formed(key: &str) -> bool {
    let words: Vec<&str> = key.split('.').collect();
    words.len() >= 2
        && words.iter().all(|word| {
            !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}

/// Declaring a domain's section while the app is built.
pub trait DeclareDurableSection {
    /// Declare `S` as its key's one owner in this composition. Panics when
    /// another type already claims the key, or the key or version is malformed.
    fn declare_durable_section<S: DurableSection>(&mut self) -> &mut Self;
}

impl DeclareDurableSection for App {
    fn declare_durable_section<S: DurableSection>(&mut self) -> &mut Self {
        let mut sections = self.world_mut().get_resource_or_insert_with(DurableSections::default);
        if let Err(problem) = sections.declare::<S>() {
            panic!("{problem}");
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Count;
    impl DurableSection for Count {
        const KEY: &'static str = "test.count";
        type Value = u32;
    }

    /// The count's second shape: a struct; it reads version 1's bare number.
    struct CountV2;
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Tally {
        count: u32,
    }
    impl DurableSection for CountV2 {
        const KEY: &'static str = "test.count";
        const VERSION: u32 = 2;
        type Value = Tally;
        fn upgrade(version: u32, text: &str) -> Result<Tally, String> {
            match version {
                1 => ron::from_str(text).map(|count| Tally { count }).map_err(|error| error.to_string()),
                _ => Err(format!("no shape {version}")),
            }
        }
    }

    /// A SECTION IS MISSING, READ OR UNREADABLE, AND AN UNREADABLE ONE SURVIVES.
    /// An older shape upgrades through the domain; a newer shape or text that
    /// does not read is kept against an ordinary write, and only a discard
    /// removes it.
    #[test]
    fn a_section_reads_missing_read_or_unreadable_and_an_unreadable_one_is_not_written_over() {
        let mut data = AmbitionGameSaveData::new();
        assert_eq!(data.section::<Count>(), SectionRead::Missing);
        data.write_section::<Count>(&7).unwrap();
        assert_eq!(data.section::<Count>(), SectionRead::Read(7));
        assert_eq!(data.section::<CountV2>(), SectionRead::Read(Tally { count: 7 }), "an older shape upgrades");

        data.write_section::<CountV2>(&Tally { count: 8 }).unwrap();
        let future = data.section::<Count>();
        assert!(matches!(future, SectionRead::Unreadable(UnreadableSection::FromTheFuture { found: 2, known: 1, .. })));
        assert!(matches!(data.write_section::<Count>(&0), Err(SectionRefusal::KeepsUnreadable(_))));
        assert_eq!(data.section::<CountV2>(), SectionRead::Read(Tally { count: 8 }), "the newer section is kept");

        data.sections.insert("test.count".into(), SavedSection { version: 2, text: "garbled".into() });
        assert!(matches!(data.section::<CountV2>(), SectionRead::Unreadable(UnreadableSection::DoesNotRead { .. })));
        assert!(data.write_section::<CountV2>(&Tally { count: 1 }).is_err());
        data.discard_section::<CountV2>();
        assert_eq!(data.section::<CountV2>(), SectionRead::Missing);
    }

    /// A KEY HAS ONE OWNER. The same type declared twice is one declaration;
    /// another type claiming the key, or a malformed key, is refused.
    #[test]
    fn a_key_has_one_owner_and_a_well_formed_name() {
        let mut sections = DurableSections::default();
        sections.declare::<Count>().unwrap();
        sections.declare::<Count>().unwrap();
        let clash = sections.declare::<CountV2>().unwrap_err();
        assert!(clash.contains("claimed by both"), "{clash}");
        assert_eq!(sections.owner("test.count"), Some(std::any::type_name::<Count>()));

        struct Bad;
        impl DurableSection for Bad {
            const KEY: &'static str = "Clock";
            type Value = u32;
        }
        assert!(sections.declare::<Bad>().is_err());
    }

    /// A VALUE WHOSE TEXT DOES NOT READ BACK TO ITSELF IS REFUSED. A field the
    /// value writes and does not read is the witness.
    #[test]
    fn a_value_that_does_not_read_back_to_its_text_is_refused() {
        #[derive(Serialize, Deserialize)]
        struct Lossy {
            #[serde(skip_deserializing)]
            seen: u32,
        }
        struct Kept;
        impl DurableSection for Kept {
            const KEY: &'static str = "test.lossy";
            type Value = Lossy;
        }
        let mut data = AmbitionGameSaveData::new();
        assert!(data.write_section::<Kept>(&Lossy { seen: 0 }).is_ok());
        assert!(matches!(data.write_section::<Kept>(&Lossy { seen: 3 }), Err(SectionRefusal::NotCanonical { .. })));
    }
}
