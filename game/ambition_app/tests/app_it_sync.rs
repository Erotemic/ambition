//! Guard that keeps the aggregated `app_it` binary in sync with the `tests/`
//! directory.
//!
//! `ambition_app` sets `autotests = false` and declares a single `[[test]]`
//! (`app_it`) that `mod`-includes every integration source. That collapses ~46
//! Bevy-linking test binaries into one — a big compile win — but it means a new
//! `tests/foo.rs` compiles and runs ONLY if someone also adds `mod foo;` here. <!-- cite-ok: an illustrative path, never a real one -->
//! With autotests off, a forgotten `mod` line does not warn or fail: the file is
//! simply never built, so its tests silently vanish. This test makes that a hard
//! failure instead.
//!
//! It also fails on the reverse mistakes: a `mod` with no source file, or a
//! duplicate `mod` line.
//!
//! `tests/dev_checks/` is one module of the aggregate, and its `mod.rs` includes
//! its files in the same way, so the same check applies to it. Each test in it
//! must also be ignored as a dev check (`#[ignore = "dev check: ..."]`): a dev
//! check that is not ignored runs in every suite, which is the cost that the
//! directory exists to remove.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The directory of dev checks, and the prefix of each reason to ignore one.
const DEV_CHECKS: &str = "dev_checks";
const DEV_CHECK_REASON: &str = "#[ignore = \"dev check: ";

/// Parse the module declarations `mod <name>;` and `pub(crate) mod <name>;` of
/// an aggregate source. Inline modules (`mod x { .. }`) and commented lines are
/// not includes.
fn declared_modules(aggregate_src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in aggregate_src.lines() {
        let line = raw.trim();
        let line = line.strip_prefix("pub(crate) ").unwrap_or(line);
        if let Some(rest) = line.strip_prefix("mod ") {
            if let Some(name) = rest.strip_suffix(';') {
                let name = name.trim();
                if !name.is_empty() {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

/// Every module source in `dir`: each `<name>.rs` (except `skip`, the aggregate
/// itself) and each directory module `<name>/mod.rs` (e.g. `common`).
/// Data-only subdirectories with no `mod.rs` (e.g. `fixtures`) are not modules.
fn source_modules(dir: &Path, skip: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
        let path = entry.expect("directory entry").path();
        if path.is_file() {
            if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap();
                if stem != skip {
                    out.insert(stem.to_string());
                }
            }
        } else if path.is_dir() && path.join("mod.rs").is_file() {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap();
            out.insert(name.to_string());
        }
    }
    out
}

/// The aggregate `dir/entry.rs` declares each module source of `dir` once,
/// and nothing else.
fn assert_aggregate_matches(dir: &Path, entry: &str) {
    let src_path = dir.join(format!("{entry}.rs"));
    let src = fs::read_to_string(&src_path).unwrap_or_else(|e| panic!("read {}: {e}", src_path.display()));
    let shown = src_path.display();

    let declared = declared_modules(&src);
    let declared_set: BTreeSet<String> = declared.iter().cloned().collect();
    assert_eq!(declared.len(), declared_set.len(), "{shown} declares a duplicate `mod`: {declared:?}");

    let sources = source_modules(dir, entry);

    let missing_include: Vec<&String> = sources.difference(&declared_set).collect();
    assert!(
        missing_include.is_empty(),
        "source(s) not `mod`-included in {shown} (autotests=false ⇒ their \
         tests are SILENTLY skipped): {missing_include:?}. Add a `mod <name>;` line."
    );

    let dangling_mod: Vec<&String> = declared_set.difference(&sources).collect();
    assert!(dangling_mod.is_empty(), "{shown} declares `mod`(s) with no matching source: {dangling_mod:?}");
}

#[test]
fn app_it_aggregate_matches_tests_directory() {
    let tests_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    assert_aggregate_matches(&tests_dir, "app_it");
    assert_aggregate_matches(&tests_dir.join(DEV_CHECKS), "mod");
}

/// Each `#[test]` under `tests/dev_checks/` is ignored with a dev-check reason.
/// The attributes between `#[test]` and its `fn` are read; a test whose
/// attributes do not include the reason is named.
#[test]
fn every_dev_check_is_ignored_as_a_dev_check() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(DEV_CHECKS);
    let mut not_ignored = Vec::new();
    let mut tests = 0;
    for entry in fs::read_dir(&dir).expect("read tests/dev_checks") {
        let path = entry.expect("directory entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let src = fs::read_to_string(&path).expect("read a dev check");
        let lines: Vec<&str> = src.lines().map(str::trim).collect();
        for (at, line) in lines.iter().enumerate() {
            if *line != "#[test]" {
                continue;
            }
            tests += 1;
            let attributes = lines[at + 1..].iter().take_while(|l| l.starts_with("#[") || l.starts_with("//"));
            if !attributes.clone().any(|l| l.starts_with(DEV_CHECK_REASON)) {
                not_ignored.push(format!("{}:{}", path.file_name().unwrap().to_string_lossy(), at + 1));
            }
        }
    }
    assert!(
        not_ignored.is_empty(),
        "these dev checks are not ignored, so every suite runs them; give each \
         `{DEV_CHECK_REASON}<when to run it>\")]`: {not_ignored:?}"
    );
    // The control: the scan reads the directory that holds the dev checks.
    assert!(tests > 0, "no `#[test]` found under {}: the scan reads nothing", dir.display());
}
