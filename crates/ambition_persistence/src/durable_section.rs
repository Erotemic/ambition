//! A part of the durable save that one native domain owns.
//!
//! A domain declares a [`DurableSection`]: a key that names the domain, the
//! type of its value, and the version of that type's shape. The save keeps each
//! section as a [`SavedSection`] (the version and the RON text of the value)
//! under its key, so a domain adds a section without an edit to this crate and
//! without a save version bump. A build that does not know a key keeps its text
//! and writes it back unchanged.
//!
//! The contract:
//! - **One owner per key, and only the owner writes.** Declaring the section
//!   ([`DurableSections::declare`]) is the one way to get its
//!   [`SectionOwner`], and writing or discarding the section takes it, so a
//!   section that is written was declared. A second type that claims a declared
//!   key is refused. A platformer domain declares through
//!   `DurableSectionApp::durable_section` (the durable horizon), which also
//!   installs its mirror and restore; there is no declaration to forget.
//! - **Missing is not unreadable.** [`AmbitionGameSaveData::section`] answers
//!   [`SectionRead::Missing`], [`SectionRead::Read`] or
//!   [`SectionRead::Unreadable`]. A section written by a newer shape, or one
//!   that does not decode, is unreadable, not absent.
//! - **An unreadable section survives.** [`AmbitionGameSaveData::write_owned_section`]
//!   refuses to replace it, so a save cycle that started from defaults does not
//!   destroy what an older or newer build knew. Only
//!   [`AmbitionGameSaveData::discard_section`] removes it, on purpose.
//! - **The domain migrates its own shape.** A changed shape raises
//!   [`DurableSection::VERSION`] and teaches [`DurableSection::upgrade`] to read
//!   the older text. The save's version does not move.
//! - **The text is canonical: equal values write equal text, in every run.**
//!   The save's RON form is part of the rollback checksum. A round trip cannot
//!   show this (a `HashMap` written, read and written again can come back in
//!   the same order, and `-0.0 == 0.0` writes two texts), so the value's type
//!   carries it: [`DurableSection::Value`] is [`CanonicalEncoding`], which the
//!   ordered std types have and `f32`, `f64`, `HashMap` and `HashSet` do not,
//!   and a domain's struct claims it with [`canonical_encoding!`], which checks
//!   every field. The text is `ron::ser::to_string` with the default options.
//!   A write whose text does not read back to the same text (a field written
//!   and not read) is refused as well.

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
    /// The value goes on with time while nobody does anything (how far a
    /// traveler has walked). A change to such sections alone waits for the
    /// file as a moved object does
    /// ([`POSE_ONLY_OUTPUT_INTERVAL`](crate::save::POSE_ONLY_OUTPUT_INTERVAL)).
    const GOES_ON_WITH_TIME: bool = false;
    type Value: Serialize + serde::de::DeserializeOwned + CanonicalEncoding + Clone + PartialEq + Send + Sync + 'static;

    /// Read the text of a section written at an older `version` of this
    /// domain's shape. No upgrade is the default: the older section is
    /// unreadable, and the save keeps it.
    fn upgrade(version: u32, text: &str) -> Result<Self::Value, String> {
        let _ = text;
        Err(format!("no upgrade from version {version} of the section's shape"))
    }
}

/// A type whose RON text is a function of its value: two equal values write
/// the same text, in every run, so the save's checksum does not tell equal
/// states apart. The ordered std types have it. `f32` and `f64` do not (`-0.0`
/// equals `0.0` and writes otherwise, and a NaN equals nothing), nor do
/// `HashMap` and `HashSet` (their order differs between runs). A struct claims
/// it with [`canonical_encoding!`]; another type with a hand-written
/// `Serialize` implements it only when that encoding is canonical.
pub trait CanonicalEncoding {}

macro_rules! canonical {
    ($($ty:ty),* $(,)?) => { $(impl CanonicalEncoding for $ty {})* };
}
canonical!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, bool, char, String, ());
impl<T: CanonicalEncoding> CanonicalEncoding for Option<T> {}
impl<T: CanonicalEncoding> CanonicalEncoding for Vec<T> {}
impl<T: CanonicalEncoding> CanonicalEncoding for std::collections::VecDeque<T> {}
impl<T: CanonicalEncoding> CanonicalEncoding for Box<T> {}
impl<T: CanonicalEncoding, const N: usize> CanonicalEncoding for [T; N] {}
impl<K: CanonicalEncoding, V: CanonicalEncoding> CanonicalEncoding for BTreeMap<K, V> {}
impl<T: CanonicalEncoding> CanonicalEncoding for std::collections::BTreeSet<T> {}
impl<A: CanonicalEncoding, B: CanonicalEncoding> CanonicalEncoding for (A, B) {}
impl<A: CanonicalEncoding, B: CanonicalEncoding, C: CanonicalEncoding> CanonicalEncoding for (A, B, C) {}

/// Claim [`CanonicalEncoding`] for a struct with named fields, checked: every
/// field must be named, and every field's type must have it.
///
/// ```
/// #[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
/// struct Tally { count: u32, names: Vec<String> }
/// ambition_persistence::canonical_encoding!(Tally { count, names });
/// ```
///
/// A field left out, or one of type `f32`, does not compile:
///
/// ```compile_fail
/// struct Spot { x: f32 }
/// ambition_persistence::canonical_encoding!(Spot { x });
/// ```
#[macro_export]
macro_rules! canonical_encoding {
    ($ty:ident { $($field:ident),* $(,)? }) => {
        impl $crate::durable_section::CanonicalEncoding for $ty {}
        const _: () = {
            #[allow(dead_code, unused_variables)]
            fn every_field_encodes_canonically(value: &$ty) {
                fn canonical<T: $crate::durable_section::CanonicalEncoding>(_: &T) {}
                let $ty { $($field),* } = value;
                $(canonical($field);)*
            }
        };
    };
}

/// The proof that a composition declared section `S`: only
/// [`DurableSections::declare`] makes one, and writing or discarding the
/// section takes it.
pub struct SectionOwner<S: DurableSection>(std::marker::PhantomData<fn() -> S>);

impl<S: DurableSection> std::fmt::Debug for SectionOwner<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SectionOwner({})", S::KEY)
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

/// Why [`AmbitionGameSaveData::write_owned_section`] did not write.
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

/// The last text read for section `S`, and its value. A mirror asks for the
/// value each tick and the text almost never changes, so the text is compared
/// and not read again. It holds nothing that the save does not.
pub struct SectionReader<S: DurableSection>(Option<(SavedSection, SectionRead<S::Value>)>);

impl<S: DurableSection> Default for SectionReader<S> {
    fn default() -> Self {
        Self(None)
    }
}

impl<S: DurableSection> SectionReader<S> {
    /// [`AmbitionGameSaveData::section`] of `save`.
    pub fn read(&mut self, save: &AmbitionGameSaveData) -> &SectionRead<S::Value> {
        let Some(saved) = save.sections.get(S::KEY) else { return &SectionRead::Missing };
        if self.0.as_ref().is_none_or(|(text, _)| text != saved) {
            self.0 = Some((saved.clone(), save.section::<S>()));
        }
        self.0.as_ref().map_or(&SectionRead::Missing, |(_, read)| read)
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

    /// Keep `value` as section `S`, which `owner` says was declared, at this
    /// build's version of its shape. An unreadable section under the key is
    /// not written over.
    pub fn write_owned_section<S: DurableSection>(
        &mut self,
        owner: &SectionOwner<S>,
        value: &S::Value,
    ) -> Result<(), SectionRefusal> {
        let _ = owner;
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
    pub fn discard_section<S: DurableSection>(&mut self, owner: &SectionOwner<S>) {
        let _ = owner;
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
    /// The keys of [`DurableSection::GOES_ON_WITH_TIME`].
    going_on: std::collections::BTreeSet<&'static str>,
}

impl DurableSections {
    /// Declare `S` as its key's owner, and take the proof that lets it write.
    /// The same type declared twice is one declaration; another type claiming
    /// the key is refused.
    pub fn declare<S: DurableSection>(&mut self) -> Result<SectionOwner<S>, String> {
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
            _ => {
                if S::GOES_ON_WITH_TIME {
                    self.going_on.insert(S::KEY);
                }
                Ok(SectionOwner(std::marker::PhantomData))
            }
        }
    }

    /// The type that owns `key`, if a domain declared it.
    pub fn owner(&self, key: &str) -> Option<&'static str> {
        self.owners.get(key).copied()
    }

    /// Whether the section at `key` goes on with time
    /// ([`DurableSection::GOES_ON_WITH_TIME`]).
    pub fn goes_on_with_time(&self, key: &str) -> bool {
        self.going_on.contains(key)
    }
}

fn key_is_well_formed(key: &str) -> bool {
    let words: Vec<&str> = key.split('.').collect();
    words.len() >= 2
        && words.iter().all(|word| {
            !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}

/// Declare `S` as its key's one owner in this composition, while the app is
/// built, and take the proof that lets it write. Panics when another type
/// already claims the key, or the key or version is malformed.
pub fn declare_durable_section<S: DurableSection>(app: &mut App) -> SectionOwner<S> {
    let mut sections = app.world_mut().get_resource_or_insert_with(DurableSections::default);
    sections.declare::<S>().unwrap_or_else(|problem| panic!("{problem}"))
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
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Tally {
        count: u32,
    }
    crate::canonical_encoding!(Tally { count });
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

    /// The reader answers as the save does after each change, also a change back
    /// (a rewind) and a removal.
    #[test]
    fn a_reader_follows_the_save() {
        let count = SectionOwner::<Count>(std::marker::PhantomData);
        let (mut data, mut reader) = (AmbitionGameSaveData::new(), SectionReader::<Count>::default());
        assert_eq!(*reader.read(&data), SectionRead::Missing);
        data.write_owned_section(&count, &7).unwrap();
        let earlier = data.clone();
        assert_eq!(*reader.read(&data), SectionRead::Read(7));
        data.write_owned_section(&count, &8).unwrap();
        assert_eq!(*reader.read(&data), SectionRead::Read(8));
        assert_eq!(*reader.read(&earlier), SectionRead::Read(7));
        data.discard_section(&count);
        assert_eq!(*reader.read(&data), SectionRead::Missing);
    }

    /// A SECTION IS MISSING, READ OR UNREADABLE, AND AN UNREADABLE ONE SURVIVES.
    /// An older shape upgrades through the domain; a newer shape or text that
    /// does not read is kept against an ordinary write, and only a discard
    /// removes it.
    #[test]
    fn a_section_reads_missing_read_or_unreadable_and_an_unreadable_one_is_not_written_over() {
        let mut data = AmbitionGameSaveData::new();
        let count = SectionOwner::<Count>(std::marker::PhantomData);
        let count_v2 = SectionOwner::<CountV2>(std::marker::PhantomData);
        assert_eq!(data.section::<Count>(), SectionRead::Missing);
        data.write_owned_section(&count, &7).unwrap();
        assert_eq!(data.section::<Count>(), SectionRead::Read(7));
        assert_eq!(data.section::<CountV2>(), SectionRead::Read(Tally { count: 7 }), "an older shape upgrades");

        data.write_owned_section(&count_v2, &Tally { count: 8 }).unwrap();
        let future = data.section::<Count>();
        assert!(matches!(future, SectionRead::Unreadable(UnreadableSection::FromTheFuture { found: 2, known: 1, .. })));
        assert!(matches!(data.write_owned_section(&count, &0), Err(SectionRefusal::KeepsUnreadable(_))));
        assert_eq!(data.section::<CountV2>(), SectionRead::Read(Tally { count: 8 }), "the newer section is kept");

        data.sections.insert("test.count".into(), SavedSection { version: 2, text: "garbled".into() });
        assert!(matches!(data.section::<CountV2>(), SectionRead::Unreadable(UnreadableSection::DoesNotRead { .. })));
        assert!(data.write_owned_section(&count_v2, &Tally { count: 1 }).is_err());
        data.discard_section(&count_v2);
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
        #[derive(Clone, PartialEq, Serialize, Deserialize)]
        struct Lossy {
            #[serde(skip_deserializing)]
            seen: u32,
        }
        crate::canonical_encoding!(Lossy { seen });
        struct Kept;
        impl DurableSection for Kept {
            const KEY: &'static str = "test.lossy";
            type Value = Lossy;
        }
        let mut data = AmbitionGameSaveData::new();
        let kept = SectionOwner::<Kept>(std::marker::PhantomData);
        assert!(data.write_owned_section(&kept, &Lossy { seen: 0 }).is_ok());
        assert!(matches!(data.write_owned_section(&kept, &Lossy { seen: 3 }), Err(SectionRefusal::NotCanonical { .. })));
    }
}
