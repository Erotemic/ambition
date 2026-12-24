# Lessons: build, Cargo, refactors and tooling

Each entry starts with the symptom. Search for the symptom words first. The
cost ledgers and their fields are in
[`../compile_telemetry_schema.md`](../compile_telemetry_schema.md).

## `unexpected argument` from `cargo test`

**Root cause:** `cargo test` takes ONE positional filter. Run one command for
each filter, or run the full target.

## A crate compiles in the workspace and fails alone

**Symptom:** `cannot find type KeyCode`, or `The platform you're compiling for
is not supported by winit`.

**Root cause:** Cargo unifies features. Another crate supplied a Bevy feature
that this crate uses but does not declare. `bevy/ui_api` enables `default_app`,
which brings the window crates back.

**Fix:** declare the feature in the crate that uses it. Do not restore the
accidental superset. Use `cargo tree -i winit` to find the edge.

**Takeaway:** `cargo test -p <crate>` finds this. The workspace build hides it.

## A removed `mut` or import breaks another build

**Root cause:** the warning was true for one feature set only. A `#[cfg(feature)]`
block uses the item.

**Fix:** check `--workspace --all-targets`, or use `cfg_attr(..., allow(...))`.

## A feature-gated test does not compile for weeks

**Root cause:** no gate builds that feature. A gate that searches only for
success (`grep "^test result"`) prints nothing when the target fails to compile.

**Takeaway:** a filter must match the failure words too. Silence is not success.

## A module split fails: private import, lost method, or `expected item after doc comment`

**Root cause:** the text moved, but not the complete item. The usual losses are
a doc comment or `#[cfg(test)]` at the end of the old file, a sibling import
that came through `super::*`, an extension trait that is not in scope, and
`pub(super)` on a helper that the facade exports to its own parent (`E0364`).

**Takeaway:** examine two borders for each move: complete items with their
attributes, and visibility as wide as the re-export. Keep a facade to docs,
`mod` lines and re-exports. In `src/bin/*.rs`, `crate::` is the binary, not the
library. A derive macro needs `bevy` in the consumer's own manifest.

## A port of deterministic code to a new data shape feels too risky

**Fix:** run the old and the new code with the same inputs, and assert
bit-identical output on each tick, for each branch. Then delete the old code.

**Takeaway:** build the parity test first, then port boldly. Delete an obsolete
system AND its tests in the same change: tests of dead code keep it alive.

## `add_systems` or `.chain()` is not implemented for the tuple

**Root cause:** the tuple is longer than the Bevy limit of 20. Add a separate
`add_systems` with an explicit `.after(...)`. Two chained tuples have no order
between them.

## A minimal test app panics on a missing resource before the early return

**Root cause:** Bevy validates each `Res<T>` before the system body runs. Make
the parameter `Option<Res<T>>`, or install the plugin that supplies it. A query
that requires a component skips the entities without it and says nothing.

## `Too many open files` (code 24) from the file watcher

**Root cause:** the limit is `fs.inotify.max_user_instances`, not
`max_user_watches` and not `ulimit -n`.

## Compiles are slow, and a "warm" build takes about 100 seconds

**Root cause:** the incremental flag is part of the fingerprint. The edit loop
and the suite use different values, so a switch rebuilds.

**Takeaway:** warm with the identical command before you measure. Never run two
cargo builds with different flags in one target directory: a warm no-op then
takes minutes and looks like a slow machine. An implausible number is a broken
instrument until you prove otherwise.

## You are about to optimise the linker, or carve a crate, for compile time

**Root cause:** the first suspects were wrong. The link was seconds. The largest
crate was the CHEAPEST for each line. The cost is code generation in small crates
that register many generic types.

**Takeaway:** `cargo check` cannot see monomorphization, so it is not a proxy for
build cost. A rebuild is limited by the dependency chain, and a cold build is
limited by cores. The time of one unit is not a saving in wall time. Relocate
one item and measure both ways before you recommend a carve. A `cdylib` target
prevents pipelining.

## `mold: error: undefined symbol: anon.<hash>.llvm.<hash>`, or a segfault after a clean link

**Root cause:** `build.incremental` applies to the optimized profiles too, and
it overrides `profile.<name>.incremental`.

**Fix:** export `CARGO_INCREMENTAL=0` for release-level builds. `run_game.sh` does this.

## The build names a symbol that exists, or `can't find crate for proc_macro2`

**Root cause:** the tree changed during the build (a pull, an edit, or new
generated art), or a killed build left an `.rmeta` with no `.rlib`.

**Takeaway:** do not pull, commit or regenerate assets during a build. Let `rustc`
finish; do not use `kill -9`. Check `git reflog` times against the build start.

## The disk fills: ENOSPC, `failed to write to an output file. Disk full?`

**Root cause:** each combination of flags leaves a complete artifact set. In a
long run, the captured task logs can fill `/tmp` while Cargo still works.

**Fix:** keep output small. Use `scripts/setup/target_bindmount.sh --status` and
the scripts in `scripts/maintenance/`. Do not delete below `target/` by hand:
`AGENTS.md` forbids it.

## Two fixes from today are gone, and the commit says "Sprite work"

**Root cause:** the commit came from an old checkout and included old copies of
other files. An overlay ZIP that replaces a complete file does the same: it
removed module declarations, features and `android_main`.

**Takeaway:** compare your files with `HEAD` before you commit old work. A red
workspace test immediately after a commit suggests a revert.

## The commit message describes changes that are not in the commit

**Root cause:** the edit script asserted, stopped before it wrote, and the shell
continued to `git add`.

**Fix:** join the commands with `&&`, and search for the new text before you stage.

## An unattended run stops early

**Root cause:** the judge of the goal read the conversation, and the agent wrote
the conversation.

**Fix:** `scripts/` holds a goal guard that reads the repository only.

**Takeaway:** the thing that is judged must not write the evidence. "We could not
tell" must never mean "done".
