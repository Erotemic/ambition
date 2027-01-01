---
status: current
last_verified: 2026-10-02
---

# Recipes

Recipes are copy-pasteable procedures for the current repository. They should
name a supported front door, state what is mutated, and finish with validation.
When a command changes, update or delete the recipe in the same patch.

## Start here

- [`fresh-agent-navigation.md`](fresh-agent-navigation.md) — localize a task with
  `.agent` without loading the repository into context.
- [`coordinator-and-worker-sessions.md`](coordinator-and-worker-sessions.md) —
  spawning and integrating subagents when authorized; mirror ignored assets
  into a new worktree before interpreting asset-related failures.
- [`repository-history.md`](repository-history.md) — find a commit that the
  checkout does not have: the Git epochs and the history store.
- [`headless-room-verification.md`](headless-room-verification.md) — prove a
  gameplay/world change through the real headless composition.
- [`editing-a-room-in-the-game.md`](editing-a-room-in-the-game.md) — move, add,
  remove and repaint a room's objects in the running game (F11).
- [`ldtk-authoring.md`](ldtk-authoring.md) — safe world edits and tool-assisted
  spatial authoring.

## Content authoring

- [`adding-an-asset.md`](adding-an-asset.md) — which asset root, what path
  string loads it, and why git-ignored does not mean missing.
- [`composable-backdrops.md`](composable-backdrops.md) — reuse scenery sources and place individual background props.
- [`adding-a-room.md`](adding-a-room.md) — add a room to a world through its generator: look fields, connections, characters, and verification.
- [`character-discovery.md`](character-discovery.md) — which pack declares a
  character, what art it selects, designs no character selects, known uses and
  Hall seats (`asset_inspector.py characters`).
- [`adding-a-character.md`](adding-a-character.md)
- [`adding-a-capability.md`](adding-a-capability.md) — a custom mechanic that
  contributes behaviour, an authored schema, a semantic action, rollback state
  and causal facts without editing a central enum. `examples/capability_demo` is
  the worked example.
- [`iterating-without-a-rebuild.md`](iterating-without-a-rebuild.md) — what a
  running game does when you save a move table, a boss profile, a Yarn file or
  a module, and what an edit costs when it is not running.
- [`writing-a-procedural-module.md`](writing-a-procedural-module.md) — a
  authored gameplay algorithm built as `.wasm` and hot-reloaded without
  rebuilding the engine.
- [`validating-a-content-pack.md`](validating-a-content-pack.md) — the edit/validate loop, refusal diagnostics, and capability-owned
  authored schemas.
- [`awarding-an-item.md`](awarding-an-item.md) — every way to award an item:
  chests, enemies, encounters, bosses, quests, dialogue, or a Rhai script.
- [`dialogue-authoring.md`](dialogue-authoring.md)
- [`extending-brains-and-action-sets.md`](extending-brains-and-action-sets.md)
- [`add-showcase-room.md`](add-showcase-room.md)
- [`proving-a-move-in-play.md`](proving-a-move-in-play.md) — prove a new move in
  a real match, and tune it.
- [`goblin-encounter.md`](goblin-encounter.md)
- [`gram-reaper-review.md`](gram-reaper-review.md) — review the Gram Reaper
  fight: what to watch for, and how to record and capture it.
- [`room-music.md`](room-music.md) — what plays in a room and during a fight
  there, and which one field to edit for each.
- [`generated-music-workflow.md`](generated-music-workflow.md)

## Platform and diagnostics

- [`android-build.md`](android-build.md)
- [`steam-deck-deploy.md`](steam-deck-deploy.md) — deploy the selected library
  and check installed asset paths without a global freshness requirement.
- [`web-build.md`](web-build.md)
- [`single-executable.md`](single-executable.md) — the game as one file to
  give a player, for Linux and for Windows, with its assets inside.
- [`web-audio-manual-test.md`](web-audio-manual-test.md)
- [`profiling.md`](profiling.md)
- [`rollback-proof-mode.md`](rollback-proof-mode.md)
- [`explaining-a-tick.md`](explaining-a-tick.md) — "why did this actor change on
  this tick": turning causal recording on, what can be asked today, and how a
  capability publishes its own facts.
- [`cheapest-sufficient-check.md`](cheapest-sufficient-check.md) — the narrow
  command that settles a change, per row of what you touched, and what each row
  does NOT cover.
- [`re-measuring-a-planning-claim.md`](re-measuring-a-planning-claim.md) — rules
  for re-measuring a planning claim. Most wrong re-measurements are instrument
  errors: a filter that cannot match, a scan at the wrong granularity, or two
  instruments that use one word.
- [`running-the-heavy-app-it-lane.md`](running-the-heavy-app-it-lane.md) — the
  only lane that sees a schedule cycle, a composition that does not step, or a
  rollback defect in a real host. It is heavy. Its only P2P session is two Apps
  in one process, so a green lane says nothing about a network transport. It
  does not run the demo host apps; the page gives their lane and when it is
  required.
- [`carving-a-crate.md`](carving-a-crate.md) — move systems and types into another
  crate, and make a domain optional: schedule ownership, guards, policy rows.
- [`unused-dependencies.md`](unused-dependencies.md) — find a dependency that a crate declares and does not use.
- [`checks-that-did-not-run.md`](checks-that-did-not-run.md) — how to find a
  check that is correct but never executes, and a check that runs but cannot
  fail (instances in
  [`../../dev/journals/blind-checks-2026-09-03.md`](../../dev/journals/blind-checks-2026-09-03.md)).
  Its members are numbered in the page; do not copy the count here.
- **Testing headlessly** lives in
  [`../systems/headless-simulation.md`](../systems/headless-simulation.md):
  `Platformer2dSimHarness::step`, the headless binaries, and what to assert.

## Recipe quality rule

Before following an old exact path, localize the current owner:

```bash
python scripts/agent_query.py "<task words>"
python scripts/agent_query.py tests "<expected behavior>"
```

Use `./run_tests.sh` as the test front door. Use source/CLI `--help` as the
command authority when prose and code disagree.
