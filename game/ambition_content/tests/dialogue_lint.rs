//! Static arity lint for Yarn dialogue commands.
//!
//! Yarn compiles and runs only under the `ui` feature, so a `<<command>>` call
//! with the wrong argument count crashes the running game, not a test (for
//! example "Passed too few arguments to YarnFn" from a short `<<give_item>>`).

/// Must match the `In<...>` tuple arities of the generic commands in `ambition_dialog` and the
/// game commands in `yarn_vocabulary.rs`. Both are `ui`-gated, so the table is duplicated here to
/// stay runtime-independent: no `In` → 0, `In<T>` → 1, `In<(A, B)>` → 2.
const FIXED_ARITY_COMMANDS: &[(&str, usize)] = &[
    ("present_speaker", 1),
    ("portrait_clip", 1),
    ("give_item", 2),
    ("buy_item", 2),
    ("sell_item", 2),
    ("sell_valuables", 0),
    ("set_flag", 1),
    ("clear_flag", 1),
    ("spawn_chest", 1),
    ("play_sfx", 1),
    ("camera_zoom", 1),
    ("spawn_fireworks", 0),
    ("checkpoint", 0),
    ("watch_cut_rope_video", 0),
    ("reset_cut_rope_room", 0),
    ("challenge", 0),
    ("pet", 0),
    ("transform", 1),
    ("shifting_wing", 1),
];

fn expected_arity(name: &str) -> Option<usize> {
    FIXED_ARITY_COMMANDS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, a)| *a)
}

/// Count the arguments in a Yarn command body (everything after the command
/// name), treating a double-quoted span as a single argument so
/// `give_item "a b" 1` counts as 2.
fn count_args(args: &str) -> usize {
    let mut count = 0;
    let mut chars = args.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        match chars.peek() {
            None => break,
            Some('"') => {
                chars.next(); // opening quote
                while let Some(c) = chars.next() {
                    if c == '"' {
                        break;
                    }
                }
                count += 1;
            }
            Some(_) => {
                while chars.peek().is_some_and(|c| !c.is_whitespace()) {
                    chars.next();
                }
                count += 1;
            }
        }
    }
    count
}

/// A single `<<...>>` command call found in a dialogue file.
struct CommandCall {
    file: String,
    line: usize,
    name: String,
    arg_count: usize,
}

/// Yarn built-ins (`if`/`set`/`jump`/…) and inline functions (`can_afford(…)`, called inside
/// `<<if …>>`) are naturally skipped — they aren't in the table.
fn extract_command_calls(file: &str, text: &str) -> Vec<CommandCall> {
    // The library owns the one definition of an executable region, so the
    // scanners cannot drift.
    ambition_content::dialogue::yarn::executable_regions(text)
        .into_iter()
        .filter_map(|(line, inner)| {
            let mut parts = inner.splitn(2, char::is_whitespace);
            let name = parts.next().unwrap_or("").trim();
            let args = parts.next().unwrap_or("");
            expected_arity(name).map(|_| CommandCall {
                file: file.to_string(),
                line,
                name: name.to_string(),
                arg_count: count_args(args),
            })
        })
        .collect()
}

mod tests {
    use super::*;
    use std::path::PathBuf;

    fn dialogue_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/dialogue")
    }

    fn yarn_files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                yarn_files(&path, out);
            } else if path.extension().is_some_and(|e| e == "yarn") {
                out.push(path);
            }
        }
    }

    /// A merchant must offer and exchange the same item at the same price.
    /// A handover can omit the price on the label.
    #[test]
    fn merchant_options_agree_with_the_exchange() {
        for (file, text) in ambition_content::dialogue::yarn::yarn_sources() {
            let mut lines = text.lines().enumerate().peekable();
            while let Some((index, raw)) = lines.next() {
                let Some(option) = raw.trim_start().strip_prefix("->") else { continue };
                let Some((label, guard)) = option.split_once("<<if ") else { continue };
                let (args, command) = if let Some(rest) = guard.strip_prefix("can_buy(") {
                    (rest, "<<buy_item ")
                } else if let Some(rest) = guard.strip_prefix("can_sell(") {
                    (rest, "<<sell_item ")
                } else {
                    continue;
                };
                let at = format!("{file}:{}", index + 1);
                let (item, price) = args.split_once(')').and_then(|(args, _)| args.split_once(','))
                    .unwrap_or_else(|| panic!("{at} invalid merchant guard"));
                let amount = price.trim().parse::<u32>().unwrap_or_else(|_| panic!("{at} invalid price"));
                if let Some(shown) = label.split_whitespace().filter_map(|word| word.trim_end_matches('g').parse::<u32>().ok()).next_back() {
                    assert_eq!(shown, amount, "{at} price on the label");
                }
                let indent = raw.len() - raw.trim_start().len();
                let mut found = false;
                while let Some((_, line)) = lines.next_if(|(_, line)| {
                    line.trim().is_empty() || line.len() - line.trim_start().len() > indent
                }) {
                    let Some(exchange) = line.trim_start().strip_prefix(command) else { continue };
                    let mut args = exchange.split(">>").next().unwrap().split_whitespace();
                    assert_eq!(args.next(), Some(item.trim()), "{at} item");
                    assert_eq!(args.next().and_then(|v| v.parse().ok()), Some(amount), "{at} price");
                    found = true;
                    break;
                }
                assert!(found, "{at} no {command} in the option");
            }
        }
    }

    /// Every authored item id must resolve, and the resolver is asked, not
    /// re-implemented.
    ///
    /// `<<give_item "sparebattery" 1>>`, `<<buy_item "bomb" 25>>` and
    /// `condition("inventory.holds", "gunsword")` all pass an author-typed string.
    /// `ItemCatalog::item_by_dialog_id` owns loose spelling (it accepts `HealthPotion`,
    /// `health_potion` and `healthcell`), so a misspelling is neither a compile
    /// error nor a Yarn error. The command `warn!`s and returns; the condition
    /// answers `Unanswerable`, which collapses to false. Either way the line
    /// silently does nothing.
    ///
    /// This asks the shipped catalog (`item_by_dialog_id`) instead of listing the items: a
    /// hand-kept table of spellings would be a second authority on normalisation
    /// and would drift when an alias is added.
    #[test]
    fn every_authored_item_id_resolves_to_a_real_item() {
        // The catalog the shipped pack plays, not the built-in table: authored
        // dialogue runs against that one.
        let catalog = ambition_items::content_schema::lowered_item_catalog(
            ambition_content::pack::shipped(),
        )
        .expect("the shipped pack carries an item catalog");

        let mut files = Vec::new();
        yarn_files(&dialogue_root(), &mut files);
        let mut asked: Vec<(String, usize, String)> = Vec::new();
        for path in &files {
            let text = std::fs::read_to_string(path).expect("authored dialogue is readable");
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("<unnamed>")
                .to_string();
            for (index, line) in text.split('\n').enumerate() {
                for verb in ["give_item ", "buy_item ", "sell_item "] {
                    if let Some(rest) = line.split_once(verb) {
                        if let Some(id) = rest.1.split('"').nth(1) {
                            asked.push((name.clone(), index + 1, id.to_string()));
                        }
                    }
                }
                if let Some(rest) = line.split_once("inventory.holds\"") {
                    if let Some(id) = rest.1.split('"').nth(1) {
                        asked.push((name.clone(), index + 1, id.to_string()));
                    }
                }
            }
        }

        // A floor above the largest single file: `kernel.yarn` alone supplies
        // most of these, so a floor of 1 would survive losing every other file.
        assert!(
            asked.len() >= 15,
            "only {} authored item id(s) parsed across {} .yarn file(s) — the \
             command grammar this reads has changed, and an empty walk cannot fail",
            asked.len(),
            files.len()
        );

        let unresolved: Vec<String> = asked
            .iter()
            .filter(|(_, _, id)| catalog.item_by_dialog_id(id).is_none())
            .map(|(file, line, id)| format!("{file}:{line}: `{id}`"))
            .collect();
        assert!(
            unresolved.is_empty(),
            "authored dialogue names items no catalog spelling resolves, so those \
             lines silently do nothing — a command `warn!`s and returns, a \
             condition answers unanswerable and the branch stays shut:\n  {}",
            unresolved.join("\n  ")
        );
    }

    #[test]
    fn count_args_is_quote_aware() {
        assert_eq!(count_args(""), 0);
        assert_eq!(count_args("\"sparebattery\" 1"), 2);
        assert_eq!(count_args("\"sparebattery\""), 1);
        assert_eq!(
            count_args("\"a b c\" 1"),
            2,
            "a quoted span with spaces is one arg"
        );
        assert_eq!(count_args("HealthPotion 3"), 2);
        assert_eq!(count_args("   42   "), 1);
    }

    #[test]
    fn every_fixed_arity_command_call_has_the_right_arg_count() {
        let mut files = Vec::new();
        yarn_files(&dialogue_root(), &mut files);
        assert!(
            !files.is_empty(),
            "found no .yarn files under {} — did the dialogue assets move?",
            dialogue_root().display()
        );

        let mut violations = Vec::new();
        let mut checked = 0usize;
        for file in &files {
            let text = std::fs::read_to_string(file).expect("read yarn file");
            let label = file
                .strip_prefix(env!("CARGO_MANIFEST_DIR"))
                .unwrap_or(file)
                .to_string_lossy()
                .into_owned();
            for call in extract_command_calls(&label, &text) {
                checked += 1;
                let expected = expected_arity(&call.name).unwrap();
                if call.arg_count != expected {
                    violations.push(format!(
                        "{}:{}: <<{}>> takes {} arg(s) but was called with {} — this would \
                         panic the running game ('Passed too {} arguments to YarnFn')",
                        call.file,
                        call.line,
                        call.name,
                        expected,
                        call.arg_count,
                        if call.arg_count < expected {
                            "few"
                        } else {
                            "many"
                        },
                    ));
                }
            }
        }

        assert!(
            violations.is_empty(),
            "Yarn command arity violations (each crashes at runtime):\n{}",
            violations.join("\n")
        );
        // Guard the lint itself: if this drops to ~0 the parser silently stopped
        // finding commands (e.g. a `<<>>` syntax change), defeating the check.
        assert!(
            checked >= 5,
            "only {checked} fixed-arity command calls found across {} files — the lint may have \
             stopped matching; verify the <<...>> scanner",
            files.len()
        );
    }

    /// One scanned `[...]` span and whether it is a well-formed Yarn markup tag.
    struct MarkupSpan {
        text: String,
        well_formed: bool,
    }

    /// Scan a line for `[...]` markup spans and classify each. Mirrors the
    /// open/self-close grammar in `yarnspinner_runtime::markup::line_parser`:
    /// inside `[name ...]`, after the tag name every whitespace-separated token
    /// must be a `key=value` property (or the span ends in `]` / `/]`). A bare
    /// word — the `[MULTIPLE VOICES]` stage-direction mistake — makes the
    /// runtime parser panic with "Expected a = inside markup" the moment that
    /// line is *delivered* (which the compile guard cannot see, since markup is
    /// parsed lazily, not at compile time).
    fn scan_markup_spans(line: &str) -> Vec<MarkupSpan> {
        let bytes = line.as_bytes();
        let mut spans = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'[' && (i == 0 || bytes[i - 1] != b'\\') {
                // Find the closing `]` (markup tags do not nest a literal `]`).
                if let Some(rel) = line[i + 1..].find(']') {
                    let inner = &line[i + 1..i + 1 + rel];
                    spans.push(MarkupSpan {
                        text: line[i..i + 1 + rel + 1].to_string(),
                        well_formed: markup_inner_well_formed(inner),
                    });
                    i += 1 + rel + 1;
                    continue;
                }
            }
            // Advance by one full char to stay UTF-8 safe.
            i += line[i..].chars().next().map_or(1, char::len_utf8);
        }
        spans
    }

    /// True if the content between `[` and `]` is a well-formed marker.
    fn markup_inner_well_formed(inner: &str) -> bool {
        // `[/]` close-all, or `[/name]` close tag (no properties allowed).
        if inner == "/" {
            return true;
        }
        if let Some(name) = inner.strip_prefix('/') {
            return !name.is_empty() && !name.contains(char::is_whitespace);
        }
        // Open / self-closing tag: strip a trailing self-close slash.
        let body = inner.strip_suffix('/').unwrap_or(inner).trim_end();
        let mut tokens = body.split_whitespace();
        // First token is the tag name (optionally `name=value`); subsequent
        // tokens must each be a `key=value` property.
        if tokens.next().is_none() {
            return false; // `[]` is not a valid marker
        }
        tokens.all(|t| t.contains('='))
    }

    #[test]
    fn markup_well_formed_classifier_matches_yarn_grammar() {
        // Real markup the codebase uses — must pass.
        for ok in [
            "shout",
            "/shout",
            "b",
            "/b",
            "/",
            "wave speed=10",
            "select 1=a 2=b",
            "x/",
        ] {
            assert!(
                markup_inner_well_formed(ok),
                "`[{ok}]` should be well-formed"
            );
        }
        // The reported crash + relatives — bare words without `=`.
        for bad in ["MULTIPLE VOICES", "STAGE DIRECTION", "a b c", ""] {
            assert!(
                !markup_inner_well_formed(bad),
                "`[{bad}]` should be flagged (would panic at line delivery)"
            );
        }
        // End-to-end: the scanner pulls the bad span out of a speaker line.
        let spans = scan_markup_spans("Agent Swarm: [MULTIPLE VOICES] hello [shout]hi[/shout]");
        assert_eq!(spans.len(), 3);
        assert!(!spans[0].well_formed, "[MULTIPLE VOICES] is malformed");
        assert!(
            spans[1].well_formed && spans[2].well_formed,
            "[shout]/[/shout] ok"
        );
        // Escaped brackets are literal text, not markup.
        assert!(scan_markup_spans(r"a \[literal] b").is_empty());
    }

    #[test]
    fn no_malformed_yarn_markup_tags() {
        let mut files = Vec::new();
        yarn_files(&dialogue_root(), &mut files);
        assert!(!files.is_empty(), "found no .yarn files");

        let mut violations = Vec::new();
        let mut well_formed_seen = 0usize;
        for file in &files {
            let text = std::fs::read_to_string(file).expect("read yarn file");
            let label = file
                .strip_prefix(env!("CARGO_MANIFEST_DIR"))
                .unwrap_or(file)
                .to_string_lossy()
                .into_owned();
            for (n, line) in text.lines().enumerate() {
                // Skip structural lines (no displayed markup): headers, the
                // node delimiters, and `//` comments.
                let trimmed = line.trim_start();
                if trimmed.starts_with("title:")
                    || trimmed == "---"
                    || trimmed == "==="
                    || trimmed.starts_with("//")
                {
                    continue;
                }
                for span in scan_markup_spans(line) {
                    if span.well_formed {
                        well_formed_seen += 1;
                    } else {
                        violations.push(format!(
                            "{label}:{}: malformed Yarn markup tag `{}` — a bracketed token \
                             without `=` makes the runtime panic (\"Expected a = inside markup\") \
                             when this line is shown. Use `(parens)` for stage directions, escape \
                             as `\\[...\\]`, or write a real `[tag]...[/tag]`.",
                            n + 1,
                            span.text,
                        ));
                    }
                }
            }
        }

        assert!(
            violations.is_empty(),
            "Yarn markup violations (each crashes the running game at line delivery):\n{}",
            violations.join("\n")
        );
        // Guard the lint itself: we author real `[shout]`/`[whisper]`/`[b]`
        // markup, so the scanner must keep finding well-formed spans.
        assert!(
            well_formed_seen >= 2,
            "only {well_formed_seen} well-formed markup spans found — the scanner may have \
             stopped matching `[...]`; verify scan_markup_spans"
        );
    }
}


/// The id the Yarn alias fixtures seed a boss under. It is synthetic and is
/// not a name any shipped `.yarn` file uses.
///
/// It lives in this ungated module with its guard. The fixtures that use it
/// are `#![cfg(feature = "ui")]` because they drive a real Yarn interpreter;
/// this constant and the check below need only `YARN_SOURCES`. Those fixtures
/// compile in a workspace run only because another crate enables
/// `ambition_content/ui`, and
/// `cargo test -p ambition_content --test content_it yarn_condition_aliases`
/// reports 0 tests instead of failing. A guard that depends on another crate's
/// feature edge can vanish silently.
pub const SYNTHETIC_BOSS: &str = "yarn_alias_test_boss";

/// The fixture id must never appear in shipped content, so the alias fixtures
/// cannot be cited as coverage of a line an author wrote.
#[test]
fn the_boss_fixture_id_is_not_a_name_any_shipped_dialogue_uses() {
    let spoken: Vec<&str> = ambition_content::dialogue::yarn::yarn_sources()
        .iter()
        .filter(|(_, text)| text.contains(SYNTHETIC_BOSS))
        .map(|(name, _)| *name)
        .collect();
    assert!(
        spoken.is_empty(),
        "{SYNTHETIC_BOSS:?} is now authored in {spoken:?} — the alias fixtures seed \
         the save by hand and would read as proof that authored line works. Rename \
         the fixture, not the content."
    );
    assert!(
        ambition_content::dialogue::yarn::yarn_sources()
            .iter()
            .any(|(_, text)| text.contains("boss_cleared(")),
        "no shipped .yarn calls `boss_cleared` at all, so the assertion above is \
         trivially true and this guard is vacuous"
    );
}

/// The Boolean asks: each collapses an unanswerable question to `false`.
const BOOLEAN_ASKS: [&str; 4] = ["condition(", "can_afford(", "boss_cleared(", "quest_active("];

/// Whether `region` calls one of the [`BOOLEAN_ASKS`] (not its `_verdict` form).
fn asks_a_boolean(region: &str) -> bool {
    BOOLEAN_ASKS.iter().any(|ask| {
        region
            .match_indices(ask)
            .any(|(at, _)| !region[..at].ends_with(|c: char| c == '_' || c.is_alphanumeric()))
    })
}

/// O6b: a gameplay gate keeps the unanswered verdict.
///
/// A Boolean ask reads an unanswerable question as `false`. That is safe in a
/// positive-only gate (the gate stays closed) and wrong anywhere a `false`
/// opens something: `not condition(…)`, and an `<<elseif>>`/`<<else>>` arm,
/// which runs when the question had no answer at all. Those gates ask a
/// verdict function (`verdict`, `*_verdict`) and compare its word.
#[test]
fn no_shipped_gate_reads_an_unanswered_question_as_no() {
    let mut negated = Vec::new();
    let mut boolean_arms = Vec::new();
    let mut verdict_asks = 0usize;
    for (name, text) in ambition_content::dialogue::yarn::yarn_sources() {
        // Each open `<<if>>`: where it starts and whether it asked a Boolean.
        let mut open: Vec<(usize, bool, bool)> = Vec::new();
        for (line, region) in ambition_content::dialogue::yarn::executable_regions(text) {
            verdict_asks += region.matches("verdict(").count();
            let boolean = asks_a_boolean(region);
            let squeezed: String = region.split_whitespace().collect::<Vec<_>>().join(" ");
            if BOOLEAN_ASKS.iter().any(|ask| squeezed.contains(&format!("not {ask}")) || squeezed.contains(&format!("!{ask}"))) {
                negated.push(format!("{name}:{line}: <<{region}>>"));
            }
            let keyword = region.split_whitespace().next().unwrap_or_default();
            match keyword {
                // An option's inline `<<if>>` has no arms; it opens nothing.
                "if" if !text.lines().nth(line.saturating_sub(1)).is_some_and(|l| l.trim_start().starts_with("->")) => {
                    open.push((line, boolean, false));
                }
                "elseif" | "else" => {
                    if let Some(top) = open.last_mut() {
                        top.1 |= boolean;
                        top.2 = true;
                    }
                }
                "endif" => {
                    if let Some((start, true, true)) = open.pop() {
                        boolean_arms.push(format!("{name}:{start}"));
                    }
                }
                _ => {}
            }
        }
    }
    assert!(verdict_asks >= 40, "only {verdict_asks} verdict asks in the shipped corpus: the corpus or the spelling changed");
    assert!(
        negated.is_empty() && boolean_arms.is_empty(),
        "these gates read an unanswerable question as an answered no; ask `verdict(…)` \
         (or the alias's `_verdict` form) and compare \"satisfied\" / \"not_satisfied\", \
         with a refusal arm for \"unanswerable\":\n  negated: {negated:#?}\n  \
         <<if>> with another arm: {boolean_arms:#?}"
    );
}
