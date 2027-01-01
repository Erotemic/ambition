//! Centralized workspace inspection: repository-root discovery, workspace-member
//! parsing, manifest dependency parsing, Rust source walking, and the shared
//! scanning primitives every rule reuses. One home for these means a rule file
//! is just its policy logic, never a re-implemented directory walk.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::model::{Policy, Scope};

/// A discovered workspace. Carries the repository root and (lazily-read) member
/// data so a rule resolves repo-relative paths against one place.
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    /// Discover the workspace by walking up from this package's manifest dir
    /// until a `Cargo.toml` declaring `[workspace]` is found. Centralizes
    /// root discovery so nothing reconstructs paths by prepending `crates/`.
    pub fn discover() -> Self {
        let start = Path::new(env!("CARGO_MANIFEST_DIR"));
        // ⛔⛔ A MANIFEST WE COULD NOT READ IS NOT A MANIFEST WITHOUT
        // `[workspace]`, and swallowing the difference makes this panic tell the
        // reader something false about their repository.
        //
        // Measured 2026-09-04: under file-descriptor pressure every read here
        // returned `Err(os error 24)`, the walk ran past the real root, and
        // THIRTY policy tests failed claiming *"no ancestor Cargo.toml declares
        // [workspace]"* — of a workspace whose root manifest declares it on line
        // one. The reader's next move is to go looking for a manifest problem
        // that does not exist.
        //
        // ⭐ THE RULE, and it is the reason this is worth ten lines: a scanner
        // that treats "unreadable" as "absent" reports the ABSENCE OF WHAT IT
        // WAS LOOKING FOR whenever the machine, not the code, is what went
        // wrong — and absence is exactly the finding it exists to report. So
        // every read failure here is surfaced with its own cause.
        let mut unreadable: Vec<String> = Vec::new();
        for dir in start.ancestors() {
            let manifest = dir.join("Cargo.toml");
            if !manifest.is_file() {
                continue;
            }
            match std::fs::read_to_string(&manifest) {
                Ok(text) if text.contains("[workspace]") => {
                    return Workspace {
                        root: dir.to_path_buf(),
                    };
                }
                Ok(_) => {}
                Err(error) => unreadable.push(format!("{}: {error}", manifest.display())),
            }
        }
        assert!(
            unreadable.is_empty(),
            "could not READ {} manifest(s) while looking for the workspace root above {}, \
             so this says nothing about whether one declares [workspace]: {}",
            unreadable.len(),
            start.display(),
            unreadable.join("; "),
        );
        panic!(
            "could not find the workspace root above {} — no ancestor Cargo.toml declares [workspace]",
            start.display()
        );
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Absolute path for a repo-relative path.
    pub fn abs(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    /// The registered workspace members, exactly as listed in the root
    /// `[workspace] members` array (repo-relative dir paths).
    pub fn member_dirs(&self) -> Vec<String> {
        parse_workspace_members(&self.read_root_manifest())
    }

    /// The set of workspace crate NAMES (each member's `package.name`). Owners
    /// and `workspace-member` rules are stated as crate names, so this is the
    /// authority a name is checked against.
    pub fn member_names(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for dir in self.member_dirs() {
            let manifest = self.abs(&dir).join("Cargo.toml");
            // ⛔ NOT a tolerant read: this set is the AUTHORITY an owner name is
            // checked against, so a manifest silently dropped here makes a real
            // crate report as "not a workspace package".
            if let Some(name) = package_name(&read_selected_source(&manifest)) {
                names.insert(name);
            }
        }
        names
    }

    fn read_root_manifest(&self) -> String {
        std::fs::read_to_string(self.root.join("Cargo.toml")).expect("read root Cargo.toml")
    }

    /// The `ambition*` dependency names of a manifest, unioned across the
    /// standard dependency tables (`dependencies`, `dev-dependencies`,
    /// `build-dependencies`, and their `target.<cfg>.*` forms). Parsed TOML, not
    /// a line grep — an optional/renamed/table dep is just a key.
    pub fn ambition_deps(&self, manifest_rel: &str) -> BTreeSet<String> {
        ambition_deps_of(&self.read_manifest(manifest_rel), &["dependencies", "dev-dependencies", "build-dependencies"])
    }

    /// The `ambition*` dependencies the crate or its tests link:
    /// `[dependencies]` and `[dev-dependencies]` (and their `target.<cfg>.*`
    /// forms).
    pub fn ambition_linked_deps(&self, manifest_rel: &str) -> BTreeSet<String> {
        ambition_deps_of(&self.read_manifest(manifest_rel), &["dependencies", "dev-dependencies"])
    }

    /// The `ambition*` dependencies of the crate's build script:
    /// `[build-dependencies]` (and its `target.<cfg>.*` form).
    pub fn ambition_build_deps(&self, manifest_rel: &str) -> BTreeSet<String> {
        ambition_deps_of(&self.read_manifest(manifest_rel), &["build-dependencies"])
    }

    fn read_manifest(&self, manifest_rel: &str) -> String {
        std::fs::read_to_string(self.abs(manifest_rel)).unwrap_or_else(|e| {
            panic!("read manifest `{manifest_rel}`: {e}");
        })
    }

    /// Every non-`target/` `.rs` file under a repo-relative root, sorted.
    pub fn rust_sources(&self, root_rel: &str) -> Vec<PathBuf> {
        rust_sources_under(&self.abs(root_rel))
    }
}

/// Parse the `[workspace] members = [...]` array. Robust to comments and
/// trailing commas by reading string literals between the brackets.
fn parse_workspace_members(root_manifest: &str) -> Vec<String> {
    let Some(ws_start) = root_manifest.find("[workspace]") else {
        return Vec::new();
    };
    let after = &root_manifest[ws_start..];
    let Some(m_start) = after.find("members") else {
        return Vec::new();
    };
    let after_members = &after[m_start..];
    let Some(open) = after_members.find('[') else {
        return Vec::new();
    };
    let Some(close) = after_members[open..].find(']') else {
        return Vec::new();
    };
    let list = &after_members[open + 1..open + close];
    list.split(',')
        .filter_map(|tok| {
            let tok = tok.trim();
            let tok = tok.strip_prefix('#').map_or(tok, |_| "");
            let tok = tok.trim_matches('"').trim();
            if tok.is_empty() {
                None
            } else {
                Some(tok.to_string())
            }
        })
        .collect()
}

/// The `package.name` of a manifest, via parsed TOML.
fn package_name(manifest: &str) -> Option<String> {
    let table: toml::Table = manifest.parse().ok()?;
    table
        .get("package")?
        .as_table()?
        .get("name")?
        .as_str()
        .map(str::to_string)
}

/// Collect `ambition_*` dependency names from the dependency tables `keys` of
/// a parsed manifest, and from the same tables of each `[target.*]`.
fn ambition_deps_of(manifest: &str, keys: &[&str]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Ok(table) = manifest.parse::<toml::Table>() else {
        return out;
    };
    // A crate's dependency on itself (`demo = { path = ".", features = [..] }`
    // in `[dev-dependencies]`) only turns on the crate's own features for its
    // tests. It is not an edge to another crate.
    let own = table
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(|name| name.as_str())
        .map(str::to_owned);
    let is_ambition = |name: &str| name.starts_with("ambition_") && own.as_deref() != Some(name);

    let mut collect = |t: Option<&toml::Value>| {
        if let Some(deps) = t.and_then(|v| v.as_table()) {
            for name in deps.keys() {
                if is_ambition(name) {
                    out.insert(name.clone());
                }
            }
        }
    };

    for key in keys {
        collect(table.get(*key));
    }
    // `target.<cfg>.<key>`.
    if let Some(targets) = table.get("target").and_then(|v| v.as_table()) {
        for cfg in targets.values() {
            if let Some(cfg_t) = cfg.as_table() {
                for key in keys {
                    collect(cfg_t.get(*key));
                }
            }
        }
    }
    out
}

/// Recursively collect `.rs` files under `dir`, skipping any `target` dir.
/// Read a file this crate's own walk selected, refusing to confuse "unreadable"
/// with "absent".
///
/// ⛔⛔ EVERY RULE IN THIS CRATE REPORTS AN ABSENCE — a missing owner, an
/// unscanned root, a legacy function that is gone. So a scanner that treats a
/// read error as an empty file reports exactly its own finding whenever the
/// MACHINE went wrong instead of the code, and the message it prints is a
/// confident statement about the repository that is not true.
///
/// Measured 2026-09-04 under file-descriptor pressure: thirty policy tests
/// failed at once, each naming a repository fact that was false. Nothing in the
/// output said "I could not read a file".
///
/// ⭐ There is no legitimate tolerant case here: the path came from this
/// crate's own directory walk or from a policy that names it, so it exists and
/// we are entitled to read it. A `deleted` file is `Err(NotFound)` and callers
/// that genuinely allow deletion check for that themselves rather than dropping
/// every error.
pub fn read_selected_source(path: &Path) -> String {
    match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => panic!(
            "could not read {} while scanning: {error}. This is an IO failure, \
             NOT a finding about the repository — do not read any policy verdict \
             from this run.",
            path.display(),
        ),
    }
}

/// Every `.rs` file under `dir`, sorted, skipping `target` directories.
///
/// Memoized for the process: the policies walk the same roots many times, and
/// `game` alone holds hundreds of thousands of asset files (a walk took 6 s,
/// and the policy binary spent minutes walking).
pub fn rust_sources_under(dir: &Path) -> Vec<PathBuf> {
    static WALKS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<PathBuf, Vec<PathBuf>>>> =
        std::sync::OnceLock::new();
    let walks = WALKS.get_or_init(Default::default);
    if let Some(files) = walks.lock().unwrap_or_else(|poison| poison.into_inner()).get(dir) {
        return files.clone();
    }
    let files = walk_rust_sources(dir);
    walks.lock().unwrap_or_else(|poison| poison.into_inner()).insert(dir.to_path_buf(), files.clone());
    files
}

fn walk_rust_sources(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = WalkDir::new(dir)
        .into_iter()
        .filter_entry(|e| {
            // The asset producer writes images, audio and metadata here.
            e.file_name() != "target" && !e.path().ends_with("game/ambition_content_library/generated")
        })
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    files.sort();
    files
}

// ── central production/test path classification ──────────────────────────────

/// Whether a workspace-relative `.rs` path is a TEST module rather than a
/// production module. THE single classifier — the module-size gate uses it to
/// keep test LOC out of the production count, so extracting a large inline test
/// into an adjacent `src/foo/tests.rs` (Task 11) is reclassified automatically, <!-- cite-ok: an illustrative path, never a real one -->
/// by explicit path shape, not a filename-substring guess:
///   * a standalone integration test lives under a `tests/` directory;
///   * an adjacent unit-test module is `…/tests.rs` (or `…/tests/*.rs`).
/// Inline `#[cfg(test)]` modules are intentionally NOT excluded here — they count
/// toward their file's size (a 3.7k-line file is hard to navigate no matter how
/// much of it is tests, and this matches how audit H6 counted).
///
/// Explicit path rules, anchored on the basename, not a loose `contains("test")`
/// heuristic — so a production `attests.rs` is NOT misread as a test:
///   * an adjacent unit-test module: basename exactly `tests.rs`;
///   * a sibling test file: basename ends with `_tests.rs` (legacy convention);
///   * anything under a `tests/` directory.
pub fn is_test_path(rel: &str) -> bool {
    let rel = rel.replace('\\', "/");
    let base = rel.rsplit('/').next().unwrap_or(&rel);
    base == "tests.rs"
        || base.ends_with("_tests.rs")
        || rel.contains("/tests/")
        || rel.starts_with("tests/")
}

// ── shared scanning primitives ───────────────────────────────────────────────

/// A whole-line comment (`//`, `/*`, `*`, doc lines). Prose that names a
/// forbidden identifier must never trip a source scan.
pub fn is_comment_line(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("//") || t.starts_with("/*") || t.starts_with('*')
}

/// Strip a trailing line comment so a name mentioned in a `//` comment on a code
/// line is not matched. String-literal-aware parsing is unnecessary here: the
/// forbidden names are type/crate identifiers, and the reviewed string-data
/// exceptions are handled by `allow_lines`.
pub fn code_only(line: &str) -> &str {
    match line.find("//") {
        Some(idx) => &line[..idx],
        None => line,
    }
}

/// The production lines of a file: everything OUTSIDE a `#[cfg(test)]` item.
///
/// ⛔⛤ **THIS USED TO BE `text.split("#[cfg(test)]").next()` — IT TRUNCATED AT
/// THE FIRST TEST MODULE AND NEVER RESUMED.** A file that interleaves production
/// → tests → MORE production had everything after its first `#[cfg(test)]`
/// invisible to every `production_only` policy, and to the S3 ownership guard in
/// `tests/policy.rs`. MEASURED 2026-09-12: 106 of 1850 files under `crates/` and
/// `game/` declare a column-0 item after their first `#[cfg(test)]`.
///
/// ⭐ POISON-DEMONSTRATED BEFORE IT WAS FIXED (NamekAmbition, 2026-09-12): the
/// same forbidden string, in the same file, under the same policy — caught at
/// line 211 and NOT caught at line 777. Only the position changed, and the
/// caught arm is what proved the instrument was capable of seeing it.
///
/// ⛔ **LINE NUMBERS ARE PRESERVED, AND THAT IS NOT A DETAIL.** Both callers
/// report `lines().enumerate()` as a source line. Removing test lines would
/// renumber every violation after the first test module, so test lines are
/// BLANKED rather than dropped and the returned text has the same line count as
/// the input.
///
/// ⚠ **A LINE SCANNER, NOT A PARSER, AND IT SAYS SO.** A `#[cfg(test)]` item
/// ends at the first later line whose indentation is no deeper and which closes a
/// brace, or at the `;` of a brace-less item. That is exact for every shape this
/// workspace writes — `#[cfg(test)] mod tests { .. }` at column 0, and nested
/// ones — and it can be fooled by a closing brace inside a raw string at lower
/// indentation than its own item. The failure direction is SAFE: a mis-ended
/// span reopens scanning early, so the scanner reports MORE, never less.
pub fn production_slice(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut keep = vec![true; lines.len()];
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        if !line.trim_start().starts_with("#[cfg(test)]") {
            i += 1;
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        keep[i] = false;
        let mut j = i + 1;
        let mut opened = false;
        while j < lines.len() {
            keep[j] = false;
            let body = lines[j].trim_start();
            let body_indent = lines[j].len() - body.len();
            if body.contains('{') {
                opened = true;
            }
            if opened {
                if body_indent <= indent && body.starts_with('}') {
                    break;
                }
            } else if body.ends_with(';') {
                // A brace-less item: `#[cfg(test)] use ..;`
                break;
            }
            j += 1;
        }
        i = j + 1;
    }
    lines
        .iter()
        .zip(keep)
        .map(|(line, keep)| if keep { *line } else { "" })
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_ident_char(c: u8) -> bool {
    c == b'_' || c.is_ascii_alphanumeric()
}

/// Whole-identifier containment: `needle` appears in `hay` bounded by non-ident
/// characters (or string edges) on both sides.
pub fn contains_ident(hay: &str, needle: &str) -> bool {
    let bytes = hay.as_bytes();
    let mut start = 0;
    while let Some(pos) = hay[start..].find(needle) {
        let at = start + pos;
        let end = at + needle.len();
        let left_ok = at == 0 || !is_ident_char(bytes[at - 1]);
        let right_ok = end == bytes.len() || !is_ident_char(bytes[end]);
        if left_ok && right_ok {
            return true;
        }
        start = at + 1;
    }
    false
}

// ── policy loading ───────────────────────────────────────────────────────────

/// The `policies/` directory of this package (compile-time constant).
pub fn policies_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("policies")
}

#[derive(serde::Deserialize)]
struct PolicyFile {
    #[serde(default)]
    policy: Vec<Policy>,
}

/// Load the declarative policies for one scope from its `policies/*.toml` file.
pub fn load_scope_policies(scope: Scope) -> Vec<Policy> {
    let path = policies_dir().join(scope.policy_file());
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("read policy file {}: {e}", path.display()));
    let parsed: PolicyFile = toml::from_str(&text)
        .unwrap_or_else(|e| panic!("parse policy file {}: {e}", path.display()));
    for p in &parsed.policy {
        assert_eq!(
            p.scope,
            scope,
            "policy `{}` is in {} but declares scope `{}`",
            p.id,
            scope.policy_file(),
            p.scope.label()
        );
    }
    parsed.policy
}

/// Load every declarative policy across all three scope files (used by the
/// self-tests that validate owners/watch-paths/roots for the whole set).
pub fn load_all_policies() -> Vec<Policy> {
    [Scope::Repository, Scope::Engine, Scope::Game]
        .into_iter()
        .flat_map(load_scope_policies)
        .collect()
}
