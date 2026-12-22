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

    /// The three numbers one shop line writes, and where each was found.
    struct ShopLine {
        file: String,
        line: usize,
        label: u32,
        guard: u32,
        /// The item the guard asks about.
        guarded: String,
        item: String,
        charged: u32,
    }

    /// The item and price of a merchant guard `<verb>("item", N)`, if `raw`
    /// holds one: the text before it and the two arguments.
    fn guard_of<'a>(raw: &'a str, verb: &str) -> Option<(&'a str, String, u32)> {
        let (before, after) = raw.split_once(&format!("{verb}(\""))?;
        let (item, rest) = after.split_once('"')?;
        let price = rest.trim_start_matches(',').split(')').next()?.trim().parse().ok()?;
        Some((before, item.to_string(), price))
    }

    /// Pull `-> Buy Axe — 25g <<if can_buy("axe", 25)>>` and the
    /// `<<buy_item "axe" 25>>` that follows it.
    ///
    /// The `buy_item` is looked for on the next few lines, not the same one,
    /// because Yarn puts an option's body under it, indented.
    fn shop_lines(file: &str, text: &str) -> Vec<ShopLine> {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut out = Vec::new();
        for (index, raw) in lines.iter().enumerate() {
            let Some((before, guarded, guard)) = guard_of(raw, "can_buy") else {
                continue;
            };
            // The price the PLAYER reads, written as `25g` in the option text.
            let Some(label) = before
                .split_whitespace()
                .filter_map(|word| word.trim_end_matches('g').parse::<u32>().ok())
                .next_back()
            else {
                continue;
            };
            for follow in lines.iter().take(index + 4).skip(index + 1) {
                let Some(rest) = follow.split_once("<<buy_item ") else {
                    continue;
                };
                let mut args = rest.1.trim_end_matches(">>").trim().splitn(2, '"').nth(1);
                let Some(tail) = args.take() else { continue };
                let Some((item, price)) = tail.split_once('"') else {
                    continue;
                };
                let Some(charged) = price.trim().trim_end_matches(">>").trim().parse().ok() else {
                    continue;
                };
                out.push(ShopLine {
                    file: file.to_string(),
                    line: index + 1,
                    label,
                    guard,
                    guarded: guarded.clone(),
                    item: item.to_string(),
                    charged,
                });
                break;
            }
        }
        out
    }

    /// A shop line states its price three times; they must agree.
    ///
    /// `-> Buy Axe — 25g <<if can_buy("axe", 25)>>` / `<<buy_item "axe" 25>>` writes
    /// one fact in three places: the number the player reads, the number the menu
    /// greys out on, and the number the wallet is charged. Each mismatch fails
    /// differently:
    ///
    /// - label ≠ charged: the player is told one price and billed another;
    /// - guard > charged: an affordable item looks unaffordable and cannot be
    ///   bought;
    /// - guard < charged: the option is offered, and the shop's exchange refuses for lack
    ///   of funds. The menu entry does nothing and says nothing, which reads as a
    ///   broken game.
    ///
    /// `ambition_items::shop::authored_price` is the single reading for the two
    /// consumers (`can_buy` and `cmd_buy_item`), and the guard asks the deal's
    /// own exchange; this test checks the three statements and the item.
    ///
    /// Not a style rule: it checks only that the numbers a line already wrote
    /// agree.
    #[test]
    fn a_shop_lines_three_prices_agree() {
        let mut files = Vec::new();
        yarn_files(&dialogue_root(), &mut files);
        let mut found = Vec::new();
        for path in &files {
            let text = std::fs::read_to_string(path).expect("authored dialogue is readable");
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("<unnamed>");
            found.extend(shop_lines(name, &text));
        }

        // A floor: this walks a directory and parses by shape, so if the menu or
        // option grammar changes, an empty walk would pass every assertion below.
        assert!(
            found.len() >= 10,
            "only {} shop line(s) parsed across {} authored .yarn file(s) — the \
             option grammar this reads has changed, and an empty walk cannot fail",
            found.len(),
            files.len()
        );

        let disagreeing: Vec<String> = found
            .iter()
            .filter(|line| !(line.label == line.guard && line.guard == line.charged && line.guarded == line.item))
            .map(|line| {
                format!(
                    "{}:{} `{}` — the player reads {}g, the menu gates on `{}` at {}, the wallet is charged {}",
                    line.file, line.line, line.item, line.label, line.guarded, line.guard, line.charged
                )
            })
            .collect();
        assert!(
            disagreeing.is_empty(),
            "a shop line's three statements of one price disagree:\n  {}",
            disagreeing.join("\n  ")
        );
    }

    /// A sell line's guard and its sale must name the same item.
    ///
    /// `-> Sell Axe — 12g <<if can_sell("axe", 12)>>` /
    /// `<<sell_item "axe" 12>>` states the item twice and the price twice. If the
    /// items disagree, the option appears when the player holds one thing and
    /// sells another, or does nothing because the shop's exchange refuses an item not
    /// owned. Neither failure tells the player anything.
    ///
    /// The price check is conditional and the item check is not. A
    /// `<<sell_item "<item>" 0>>` is a hand-over, not a sale, and has no label
    /// price. So the price pair is checked only where the author wrote one.
    #[test]
    fn a_sell_lines_guard_and_its_sale_name_the_same_item() {
        let mut files = Vec::new();
        yarn_files(&dialogue_root(), &mut files);

        let mut checked = 0usize;
        let mut wrong: Vec<String> = Vec::new();
        for path in &files {
            let text = std::fs::read_to_string(path).expect("authored dialogue is readable");
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("<unnamed>")
                .to_string();
            let lines: Vec<&str> = text.split('\n').collect();
            for (index, raw) in lines.iter().enumerate() {
                let Some((before, guarded, guard)) = guard_of(raw, "can_sell") else {
                    continue;
                };
                let label = before
                    .split_whitespace()
                    .filter_map(|word| word.trim_end_matches('g').parse::<u32>().ok())
                    .next_back();
                for follow in lines.iter().take(index + 4).skip(index + 1) {
                    let Some(rest) = follow.split_once("<<sell_item ") else {
                        continue;
                    };
                    let Some(tail) = rest.1.splitn(2, '"').nth(1) else {
                        continue;
                    };
                    let Some((sold, price)) = tail.split_once('"') else {
                        continue;
                    };
                    checked += 1;
                    if sold != guarded {
                        wrong.push(format!(
                            "{name}:{}: the option appears when the player holds `{guarded}` \
                             and then sells `{sold}`",
                            index + 1
                        ));
                    }
                    if let Ok(paid) = price.trim().trim_end_matches(">>").trim().parse::<u32>() {
                        if guard != paid {
                            wrong.push(format!(
                                "{name}:{}: the option asks about selling `{guarded}` for {guard} and pays {paid}",
                                index + 1
                            ));
                        }
                        if let Some(shown) = label.filter(|shown| *shown != paid) {
                            wrong.push(format!(
                                "{name}:{}: the option offers {shown}g for `{sold}` and pays {paid}",
                                index + 1
                            ));
                        }
                    }
                    break;
                }
            }
        }

        // A floor: this parses by shape, so a rewritten option grammar would
        // leave it walking nothing and passing.
        assert!(
            checked >= 2,
            "only {checked} guarded sell line(s) parsed across {} authored .yarn \
             file(s) — the option grammar this reads has changed",
            files.len()
        );
        assert!(
            wrong.is_empty(),
            "a sell line's guard and its sale disagree:\n  {}",
            wrong.join("\n  ")
        );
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
