//! Cache derived sprite metadata. Selected source files define each key.
//! The cache is temporary. A failed read or write costs a derivation.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Bump when the layout of the cache itself changes.
const FORMAT: u32 = 1;

/// The shared temporary cache. No path depends on the engine checkout.
pub(crate) fn dir() -> PathBuf {
    std::env::temp_dir().join("ambition/published-metadata")
}

/// FNV-1a. The key is a file name; a clash gives bytes that the reader
/// checks, and the inputs are a few paths, sizes and times.
fn fold(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    // A boundary, so `("ab", "c")` is not `("a", "bc")`.
    *hash ^= 0xff;
    *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
}

/// The key of `kind` derived from `sources` as they are on disk now. `None`
/// when a source cannot be read: there is nothing to derive from.
fn key(kind: &str, schema: &[&str], sources: &[&Path]) -> Option<u64> {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    fold(&mut hash, kind.as_bytes());
    fold(&mut hash, &FORMAT.to_le_bytes());
    for part in schema {
        fold(&mut hash, part.as_bytes());
    }
    for source in sources {
        let meta = std::fs::metadata(source).ok()?;
        let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
        fold(&mut hash, source.as_os_str().as_encoded_bytes());
        fold(&mut hash, &meta.len().to_le_bytes());
        fold(&mut hash, &modified.to_le_bytes());
    }
    Some(hash)
}

/// What `kind` derives from `sources`: `decode` of the bytes a run before
/// this one derived from the same files, or of the bytes `derive` gives now
/// (which are kept for the next run).
///
/// `schema` is the SOURCE TEXT of what gives the bytes their meaning (the
/// modules of the structures that are written). bincode does not describe
/// itself, so bytes that an earlier build wrote with another structure must
/// not be read: a change of that source is a change of the key.
///
/// A file that `decode` refuses (cut short, or of a key that clashed) is
/// derived again.
pub(crate) fn derived_in<T>(
    dir: &Path,
    kind: &str,
    schema: &[&str],
    sources: &[&Path],
    decode: impl Fn(&[u8]) -> Option<T>,
    derive: impl FnOnce() -> Option<Vec<u8>>,
) -> Option<T> {
    if sources.is_empty() {
        return decode(&derive()?);
    }
    let Some(key) = key(kind, schema, sources) else {
        return decode(&derive()?);
    };
    let file = dir.join(format!("{kind}-{key:016x}.bin"));
    if let Some(value) = std::fs::read(&file).ok().and_then(|bytes| decode(&bytes)) {
        return Some(value);
    }
    let bytes = derive()?;
    // Written beside the file and renamed: a second game that starts now
    // reads a whole file or none.
    let partial = dir.join(format!("{kind}-{key:016x}.{}.partial", std::process::id()));
    if std::fs::create_dir_all(dir).is_ok() && std::fs::write(&partial, &bytes).is_ok() {
        if std::fs::rename(&partial, &file).is_err() {
            let _ = std::fs::remove_file(&partial);
        }
    }
    decode(&bytes)
}

/// The prefix of a pack of published texts.
const TEXTS: &str = "published-texts";
/// The packs of published texts that stay: the newest, by when they were written.
const TEXT_PACKS: usize = 4;
const TEXTS_MAGIC: &[u8; 8] = b"AMBTXT1\0";

fn texts_file(dir: &Path, digests: &[&str]) -> PathBuf {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    fold(&mut hash, TEXTS.as_bytes());
    fold(&mut hash, &FORMAT.to_le_bytes());
    for digest in digests {
        fold(&mut hash, digest.as_bytes());
    }
    dir.join(format!("{TEXTS}-{hash:016x}.bin"))
}

fn decode_texts(bytes: &[u8]) -> Option<Vec<(&str, &str)>> {
    fn take<'a>(bytes: &mut &'a [u8], len: usize) -> Option<&'a [u8]> {
        let (head, rest) = (bytes.len() >= len).then(|| bytes.split_at(len))?;
        *bytes = rest;
        Some(head)
    }
    fn length(bytes: &mut &[u8]) -> Option<usize> {
        usize::try_from(u64::from_le_bytes(take(bytes, 8)?.try_into().ok()?)).ok()
    }
    let mut bytes = bytes.strip_prefix(TEXTS_MAGIC.as_slice())?;
    let count = length(&mut bytes)?;
    let mut entries = Vec::with_capacity(count.min(1 << 20));
    for _ in 0..count {
        let digest = length(&mut bytes).and_then(|len| take(&mut bytes, len))?;
        let text = length(&mut bytes).and_then(|len| take(&mut bytes, len))?;
        entries.push((std::str::from_utf8(digest).ok()?, std::str::from_utf8(text).ok()?));
    }
    bytes.is_empty().then_some(entries)
}

/// The texts that a pack holds for `digests` (sorted, without repeats), and
/// whether that pack was this set's own.
///
/// A published file's text is identified by the sha256 its publication
/// records, so a text read by an earlier process is the text of that digest.
/// One pack is one read on the temporary directory's disk, where the files
/// themselves are thousands of opens on the checkout's file system, which can
/// be virtual (about 9 s for the shipped sheets on a virtiofs checkout). A set
/// without its own pack takes what the newest pack holds: a republish changes
/// a few files, and only those are read again.
pub(crate) fn packed_texts(dir: &Path, digests: &[&str]) -> (bevy::platform::collections::HashMap<String, std::sync::Arc<str>>, bool) {
    let read = |path: &Path| -> Option<bevy::platform::collections::HashMap<String, std::sync::Arc<str>>> {
        let bytes = std::fs::read(path).ok()?;
        Some(decode_texts(&bytes)?.into_iter()
            .filter(|(digest, _)| digests.binary_search(digest).is_ok())
            .map(|(digest, text)| (digest.to_owned(), std::sync::Arc::from(text)))
            .collect())
    };
    let own = texts_file(dir, digests);
    if let Some(found) = read(&own).filter(|found| found.len() == digests.len()) {
        return (found, true);
    }
    let newest = text_packs(dir).into_iter().map(|(_, path)| path).find(|path| *path != own);
    (newest.and_then(|path| read(&path)).unwrap_or_default(), false)
}

/// The packs of published texts in `dir`, newest first.
fn text_packs(dir: &Path) -> Vec<(std::time::SystemTime, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut packs: Vec<_> = entries.filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(TEXTS)
            && entry.path().extension().is_some_and(|extension| extension == "bin"))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    packs.sort_by(|a, b| b.0.cmp(&a.0));
    packs
}

/// Keep `texts` (sorted by digest, without repeats) as their set's pack, and
/// remove all but the newest [`TEXT_PACKS`] packs.
pub(crate) fn keep_texts(dir: &Path, texts: &[(&str, &str)]) {
    let digests: Vec<&str> = texts.iter().map(|(digest, _)| *digest).collect();
    let file = texts_file(dir, &digests);
    let mut bytes = Vec::with_capacity(16 + texts.iter().map(|(digest, text)| 16 + digest.len() + text.len()).sum::<usize>());
    bytes.extend_from_slice(TEXTS_MAGIC);
    bytes.extend_from_slice(&(texts.len() as u64).to_le_bytes());
    for (digest, text) in texts {
        for part in [digest.as_bytes(), text.as_bytes()] {
            bytes.extend_from_slice(&(part.len() as u64).to_le_bytes());
            bytes.extend_from_slice(part);
        }
    }
    // Written beside the pack and renamed: a process that starts now reads a whole pack or none.
    let partial = dir.join(format!("{TEXTS}-{}.partial", std::process::id()));
    if std::fs::create_dir_all(dir).is_err() || std::fs::write(&partial, &bytes).is_err() || std::fs::rename(&partial, &file).is_err() {
        let _ = std::fs::remove_file(&partial);
        return;
    }
    for (_, path) in text_packs(dir).into_iter().skip(TEXT_PACKS) {
        let _ = std::fs::remove_file(path);
    }
}

/// Read or derive metadata in the temporary cache.
pub(crate) fn derived<T>(
    kind: &str,
    schema: &[&str],
    sources: &[&Path],
    decode: impl Fn(&[u8]) -> Option<T>,
    derive: impl FnOnce() -> Option<Vec<u8>>,
) -> Option<T> {
    // Embedded metadata has no file cache key and needs no filesystem path.
    if sources.is_empty() {
        return decode(&derive()?);
    }
    derived_in(&dir(), kind, schema, sources, decode, derive)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ambition_published_cache_test_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        dir
    }

    #[test]
    fn a_second_read_of_one_file_does_not_derive_and_a_changed_file_does() {
        let dir = scratch("reread");
        let source = dir.join("table.ron");
        std::fs::write(&source, "one").expect("the source");
        let derivations = Cell::new(0);
        let read = || {
            derived_in(&dir.join("cache"), "table", &["schema"], &[&source], |bytes| Some(bytes.to_vec()), || {
                derivations.set(derivations.get() + 1);
                std::fs::read(&source).ok()
            })
        };
        assert_eq!(read().as_deref(), Some(&b"one"[..]));
        assert_eq!(read().as_deref(), Some(&b"one"[..]));
        assert_eq!(derivations.get(), 1, "the second read derived the bytes again");

        // Another size: the key is of the file as it is now.
        std::fs::write(&source, "three").expect("the source");
        assert_eq!(read().as_deref(), Some(&b"three"[..]));
        assert_eq!(derivations.get(), 2, "a changed file was read from the cache of the old one");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_set_reads_its_own_pack_and_takes_what_the_newest_pack_holds_otherwise() {
        let dir = scratch("texts");
        keep_texts(&dir, &[("a1", "first"), ("b2", "second")]);
        let (found, whole) = packed_texts(&dir, &["a1", "b2"]);
        assert!(whole, "the set's own pack was not read");
        assert_eq!(found.get("b2").map(|text| &**text), Some("second"));

        // A republish changed one file: the rest comes from the newest pack.
        let (found, whole) = packed_texts(&dir, &["a1", "c3"]);
        assert!(!whole);
        assert_eq!(found.len(), 1);
        assert_eq!(found.get("a1").map(|text| &**text), Some("first"));

        // A pack cut short is refused, not half read.
        let own = texts_file(&dir, &["a1", "b2"]);
        let bytes = std::fs::read(&own).expect("the pack");
        std::fs::write(&own, &bytes[..bytes.len() - 1]).expect("cut the pack");
        let (found, whole) = packed_texts(&dir, &["a1", "b2"]);
        assert!(!whole && found.is_empty(), "a cut pack gave {found:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bytes_that_do_not_decode_are_derived_again_and_another_schema_is_another_key() {
        let dir = scratch("refused");
        let source = dir.join("table.ron");
        std::fs::write(&source, "good").expect("the source");
        let cache = dir.join("cache");
        let whole = |bytes: &[u8]| Some(bytes.to_vec());
        let first = derived_in(&cache, "table", &["schema"], &[&source], whole, || Some(b"cut".to_vec()));
        assert_eq!(first.as_deref(), Some(&b"cut"[..]));
        let only_good = |bytes: &[u8]| (bytes == b"good").then(|| bytes.to_vec());
        let second = derived_in(&cache, "table", &["schema"], &[&source], only_good, || Some(b"good".to_vec()));
        assert_eq!(second.as_deref(), Some(&b"good"[..]));

        // The bytes of one schema are not read by a build with another.
        let other = derived_in(&cache, "table", &["schema 2"], &[&source], whole, || Some(b"new".to_vec()));
        assert_eq!(other.as_deref(), Some(&b"new"[..]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
