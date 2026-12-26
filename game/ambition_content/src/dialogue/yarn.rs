//! The game's authored Yarn dialogue set — CONTENT data, evicted from the
//! engine core (R3.2: the engine ships no dialogue).
//!
//! One `.yarn` file per zone under `assets/dialogue/sandbox/`, each a
//! `yarn_dialogue` source of the pack (`assets/pack.ron` is the one list).
//! The sources are handed to `bevy_yarnspinner` IN MEMORY, so no asset-root
//! coupling remains and desktop / web / Android all load the same bytes (a
//! build without a source tree embeds them as it embeds every source).
//!
//! Single source of truth: [`yarn_spinner_plugin`] registers exactly
//! [`yarn_files`] of the App's pack; the `yarn_compile` integration test compiles exactly the
//! same set as one project (matching startup); [`known_dialogue_ids`] derives
//! the validator's accepted ids from the same texts. A new `.yarn` added to
//! the manifest is covered by all three.

use ambition_content_pack::PreparedContentPack;
use ambition_content_schemas::yarn_dialogue::{YarnFile, YarnFiles, YARN_DIALOGUE_SCHEMA};

/// Every EXECUTABLE region of a `.yarn` file, as `(1-based line, body)`.
///
/// The one Rust definition of what the interpreter evaluates, so a guard over
/// authored dialogue checks the same text the game runs. A `.yarn` file is
/// mostly spoken lines; only `<<…>>` is evaluated. A character may say
/// anything, including the exact spelling of a call.
///
/// For example, `kernel.yarn` has the Kernel Guide explain a call in prose:
/// `boss_cleared("mockingbird") returned TRUE.` A scanner that reads whole
/// files over-reports authored demand, and a misspelling in dialogue could fail
/// CI over text nothing evaluates. Find regions first, then calls. A consumer
/// that filters prose by recognising it has the rule backwards.
///
/// Regions do not span lines, so a stray `<<` in prose cannot swallow the lines
/// beneath it, and every hit carries a line an author can be pointed at.
pub fn executable_regions(text: &str) -> Vec<(usize, &str)> {
    let mut regions = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let mut rest = line;
        while let Some(open) = rest.find("<<") {
            let after = &rest[open + 2..];
            let Some(close) = after.find(">>") else {
                break;
            };
            regions.push((i + 1, after[..close].trim()));
            rest = &after[close + 2..];
        }
    }
    regions
}

/// `(logical name, source text)` for every Yarn file of the shipped game, in
/// manifest order. The name is the path the manifest declares. For a tool or a
/// test about the shipped game: an App's dialogue is [`yarn_files`] of its pack.
pub fn yarn_sources() -> &'static [(&'static str, &'static str)] {
    static SOURCES: std::sync::OnceLock<Vec<(&'static str, &'static str)>> = std::sync::OnceLock::new();
    SOURCES.get_or_init(|| own_yarn_files().iter().map(|file| (file.path.as_str(), file.text.as_str())).collect())
}

fn own_yarn_files() -> &'static [YarnFile] {
    yarn_files_in(crate::pack::shipped()).unwrap_or_default()
}

/// The Yarn files that `pack` states, as admission lowered them: each file's
/// path, text and node titles.
fn yarn_files_in(pack: &PreparedContentPack) -> Option<&[YarnFile]> {
    ambition_content_pack::lowered_rules::<YarnFiles>(pack, YARN_DIALOGUE_SCHEMA).map(Vec::as_slice)
}

/// Whether `pack` states dialogue of its own.
pub fn states_dialogue(pack: &PreparedContentPack) -> bool {
    yarn_files_in(pack).is_some_and(|files| !files.is_empty())
}

/// The Yarn files that an App with `pack` plays. A project that states none
/// borrows the shipped game's.
pub fn yarn_files(pack: &PreparedContentPack) -> &[YarnFile] {
    yarn_files_in(pack).filter(|files| !files.is_empty()).unwrap_or_else(|| own_yarn_files())
}

/// Registers Yarn Spinner with the dialogue of `pack` as IN-MEMORY sources
/// (no folder scan, no asset-root dependency: identical on desktop, web,
/// and Android).
///
/// `YarnFile::new` parses its text to build the string table. The shipped
/// files are fixed for the process, so each is parsed once and each App gets a
/// copy: a parse for each App cost about one second in a debug build.
#[cfg(feature = "ui")]
pub fn yarn_spinner_plugin(pack: &PreparedContentPack) -> bevy_yarnspinner::prelude::YarnSpinnerPlugin {
    use bevy_yarnspinner::prelude::{YarnFile as ParsedFile, YarnFileSource, YarnSpinnerPlugin};
    static SHIPPED: std::sync::OnceLock<Vec<ParsedFile>> = std::sync::OnceLock::new();
    let parse = |sources: &[(&str, &str)]| {
        let files = parse_yarn_files(sources);
        // The project compiles these files on its first frames, which was most
        // of the first long frame of play (2026-12-08). Compiled now, beside the
        // rest of the launch, those frames find it done. A target without
        // threads compiles it on those frames, as before.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let precompiled = files.clone();
            let _ = std::thread::Builder::new()
                .name("yarn-precompile".into())
                .spawn(move || bevy_yarnspinner::precompile(&precompiled));
        }
        files
    };
    let sources: Vec<(&str, &str)> = yarn_files(pack).iter().map(|file| (file.path.as_str(), file.text.as_str())).collect();
    let files = if sources == yarn_sources() {
        SHIPPED.get_or_init(|| parse(&sources)).clone()
    } else {
        parse(&sources)
    };
    YarnSpinnerPlugin::with_yarn_sources(files.into_iter().map(YarnFileSource::InMemory))
}

/// `YarnFile::new` of each source, in order. Each file is parsed alone, so
/// some threads share them, the longest file first.
#[cfg(feature = "ui")]
fn parse_yarn_files(sources: &[(&str, &str)]) -> Vec<bevy_yarnspinner::prelude::YarnFile> {
    use bevy_yarnspinner::prelude::YarnFile;
    use std::sync::atomic::{AtomicUsize, Ordering};
    if cfg!(target_arch = "wasm32") {
        return sources.iter().map(|(name, text)| YarnFile::new(*name, *text)).collect();
    }
    const WORKERS: usize = 6;
    let mut order: Vec<usize> = (0..sources.len()).collect();
    order.sort_by_key(|index| std::cmp::Reverse(sources[*index].1.len()));
    let next = AtomicUsize::new(0);
    let parse = || {
        let mut parsed = Vec::new();
        while let Some(&index) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
            let (name, text) = sources[index];
            parsed.push((index, YarnFile::new(name, text)));
        }
        parsed
    };
    let mut parsed: Vec<(usize, YarnFile)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS.min(sources.len())).map(|_| scope.spawn(parse)).collect();
        workers.into_iter().flat_map(|worker| worker.join().expect("a Yarn file parses")).collect()
    });
    parsed.sort_by_key(|(index, _)| *index);
    parsed.into_iter().map(|(_, file)| file).collect()
}

/// The flags a `<<command "world.set_flag" "<id>" true>>` in the dialogue of
/// `pack` sets, read from the executable regions only. The content validator counts
/// them as authored flags, as it counts a story-flag pickup.
pub fn dialogue_set_flags(pack: &PreparedContentPack) -> Vec<String> {
    let mut flags: Vec<String> = yarn_files(pack)
        .iter()
        .flat_map(|file| executable_regions(&file.text))
        .filter_map(|(_, body)| {
            let rest = body.strip_prefix("command")?.trim_start();
            let rest = rest.strip_prefix("\"world.set_flag\"")?.trim_start();
            let rest = rest.strip_prefix('"')?;
            Some(rest[..rest.find('"')?].to_string())
        })
        .collect();
    flags.sort_unstable();
    flags.dedup();
    flags
}

/// Validator surface (the LDtk content validator reads this): every Yarn node
/// id `NpcSpawn.dialogue_id` may reference. The Yarn titles are the one
/// authority. A catalog `hall_dialogue_id` is a reference to a title, not a
/// second source of titles: an id with no node starts nothing.
///
/// Exact titles only. The runtime starts a dialogue id exactly as named
/// (`DialogueNodeIndex::entry_node`), so the root of a `root__1` title is not
/// an id that can start unless a node is titled `root` too.
pub fn known_dialogue_ids() -> Vec<String> {
    // The titles admission read (`yarn_dialogue`), not a second scan of the
    // text: a scan that disagreed with admission on one line would accept an
    // id that no node has, or refuse one that a node has.
    let mut ids: Vec<String> = own_yarn_files().iter().flat_map(|file| file.titles.iter().cloned()).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod executable_region_tests {
    use super::executable_regions;

    /// The pair that names the whole point: the SAME spelling is invisible in
    /// prose and visible in a region. A guard reading whole files cannot tell
    /// these two lines apart, and one of them is a character talking.
    #[test]
    fn the_same_call_is_prose_in_one_line_and_a_call_in_the_next() {
        let spoken = "Kernel Guide: boss_cleared(\"not_a_boss\") returned TRUE.";
        let evaluated = "<<if boss_cleared(\"not_a_boss\")>>";

        assert!(
            executable_regions(spoken).is_empty(),
            "a character SAYING a call is not a call; scanning this line is how a \
             misspelling in DIALOGUE reddens CI over text nothing evaluates"
        );
        assert_eq!(
            executable_regions(evaluated),
            vec![(1, "if boss_cleared(\"not_a_boss\")")],
            "the identical spelling inside `<<…>>` IS evaluated and must be checked"
        );
    }

    /// Same pair for the generic verb — the one `kernel.yarn` actually explains
    /// in prose, and the sentence that made the app guard's first run report a
    /// defect that was not there.
    #[test]
    fn the_generic_verb_is_prose_when_a_guide_explains_it() {
        let spoken = "Guide: condition() reads the world-fact domain directly.";
        let evaluated = "<<if condition(\"world.flag_set\", \"lamp\")>>";

        assert!(executable_regions(spoken).is_empty());
        assert_eq!(
            executable_regions(evaluated).len(),
            1,
            "an evaluated `condition(...)` must survive the region filter however spaced"
        );
    }

    /// A region must not swallow the lines beneath it. An unmatched `<<` in prose
    /// is a possible typo; if it ran to the next `>>` two lines down, this filter
    /// would give a guard more prose than a whole-file scan.
    #[test]
    fn an_unclosed_marker_in_prose_does_not_swallow_the_lines_below() {
        let text = "Guide: I said <<loudly, and then\nhe left.\n<<if quest_active(\"a\")>>";
        assert_eq!(
            executable_regions(text),
            vec![(3, "if quest_active(\"a\")")],
            "only the well-formed region on line 3 is executable"
        );
    }

    /// Two regions on one line, and the line number is the author's.
    #[test]
    fn every_region_on_a_line_is_found_and_carries_that_line() {
        let text = "prose\n<<set $a to 1>> spoken between <<set $b to 2>>";
        assert_eq!(
            executable_regions(text),
            vec![(2, "set $a to 1"), (2, "set $b to 2")]
        );
    }
}
