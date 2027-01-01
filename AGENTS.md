# Agent guide for Ambition

This is the repository operating guide for coding agents. Keep it short, session-agnostic, and focused on routing. Put durable project knowledge in `docs/`, engineering memory in `dev/`, and generated navigation aids in `.agent/`.

> **LEVEL AUTHORS — USE EDGE EXITS AND PLATFORMS.** Join adjacent rooms
> with side loading zones (`EdgeExit`). Use jumpable platforms or steps
> for elevation changes. Reserve ladders for rare, deliberate uses and
> loading-zone `Door` for thresholds such as overworld entrances into
> dungeons or buildings. The Sandbox (`sandbox.ldtk`) may use doors
> between rooms. Read the
> [level connection rules](docs/concepts/level-connections.md) before you
> lay out rooms.

## Core Values

* Avoid player-centrism. Value the principle of relativity.
* Find the elegant solution. Jon will push back on hacks.
* Correctness is emergent from elegance.
* **Pre-release engine, zero external dependents.** Favor the elegant unified design over preserving provisional output. Remove duplicate paths and compatibility shims when a sound replacement exists. Preserve known-intentional gameplay, and let playtesting guide refinement.
* **Usage is not worth.** Never delete an engine concept only because it has no current customer, and never keep one only because it is heavily used. Keep, redesign or delete on semantics, elegance, plausible expressive value and maintenance cost (maintainer ruling Q74; `docs/reviewer-guide.md#keep-redesign-or-delete-usage-is-not-worth`).
* Unified actors. Player / Enemy / Boss / NPC are controller, capabilities, and authored data—not separate engine types.
* **ONE BODY, ONE PATH.** The controlled actor shares body and capability systems with NPCs and bosses. If behavior already exists for another controller kind, use the common seam instead of adding a second implementation. See `docs/concepts/one-body-one-path.md`.
* **A CHECK MUST PAY FOR ITS TIME.** Do not add validation, provenance or stale keys because you can. Multiply the time by all the assets it runs on, and name the real defect that it finds. Another machine, Python, package or font never makes an asset stale. See `docs/concepts/testing-and-validation.md#a-check-must-pay-for-its-time`.
* All new comments and documentation must be written in ASD-STE100 Simplified Technical English.

## Commit attribution

**Always commit your task changes before handoff.** Do not leave completed work
uncommitted. Put related changes in logical commits. Commit only your own
changes, and push them as required below. The user must not have to request a
commit for each task.

Every agent-authored commit must carry a `Co-authored-by:` trailer naming the exact model (and weights/config variant, when known) that produced it, per its own runtime identification — never copied from earlier commits; if undeterminable, say so. It must also contain the appropriate email identifier, see docs/standards/commit-co-author.md for the model-family → email map

## If the user says "you are agent N"

Read [`docs/planning/queues/README.md`](docs/planning/queues/README.md). It
gives the page for each agent (1 to 5) and the rules for work with the others.

## Cold start

For non-trivial work, localize in this order:

1. `README.md`, `AGENTS.md`, `.agent/README.md`, `docs/README.md`. `.agent/` is
   generated and git-ignored; if it is absent, run `python scripts/generate_agent_index.py`.
2. `python scripts/agent_query.py "<task words>"` before broad source search.
3. `docs/concepts/engine-mental-model.md`; skim `docs/concepts/invariants.md`.
4. `docs/planning/vision.md` plus the relevant `docs/planning/tracks.md` entry.
5. The likely crate's generated packet and `MODULES.md`.
6. ONE focused concept/system/recipe/tool doc or ADR.
7. `dev/journals` and `dev/benchmark-candidates` when engineering memory is relevant.
8. For review or architectural work, read `docs/reviewer-guide.md`.

Do not read all of `docs/`, `dev/`, or a multi-megabyte flat index by default.
See `docs/recipes/fresh-agent-navigation.md`.

## Authoring submodules are part of the architecture

**Submodule policy: [`docs/recipes/submodules.md`](docs/recipes/submodules.md).** In normal development (the superproject on `main`) every submodule is on its `main`; on a detached HEAD or a non-`main` branch setup is in REVIEW mode and moves no present submodule (`--follow-main` overrides); a pin that disagrees with a submodule's `main` is a stale pin, so update the pin (`scripts/setup/submodules.sh --bump-pins`, then commit). A checkout on the pre-split history ("unrelated histories") is expected and is realigned by `scripts/setup/submodules.sh`, which keeps the old position under `refs/backup/pre-split/*`. Setup judges a move by what it would overwrite or orphan, not by `git status`: local `main` with unpushed or divergent commits is never reset, tracked edits and untracked/ignored paths the update would write over are never overwritten, and unrelated untracked files block nothing. It reports the state and tells you to review, commit, integrate into `main` and push; it never commits or merges for you.

An empty authoring/content submodule directory does NOT mean the capability is absent. Check `.gitmodules`, the root README's authoring-toolchain table, and the canonical repositories:

* [sprite renderer](https://github.com/Erotemic/ambition_sprite2d_renderer)
* [music renderer](https://github.com/Erotemic/ambition_music_renderer)
* [SFX renderer](https://github.com/Erotemic/ambition_sfx_renderer)
* [development measurements](https://github.com/Erotemic/ambition_dev_measurements)
* [LDtk map assets](https://github.com/Erotemic/ambition_map_assets)

Read `docs/concepts/agent-native-authoring.md` before designing a new authoring surface.

## Generated navigation protocol

Use `scripts/agent_query.py` to query commit-matched navigation under `.agent/`
rather than dumping whole generated indexes into context. Generated data localizes
likely owners; source wins for implementation fact, and active planning/ADRs win
for intended direction.

## Source-of-truth and intent

For content revisions, consult [content decisions](docs/authoring/content-decisions.md) and run `python3 scripts/content_decisions.py show SCOPE`. Approval is property-specific; existing unreviewed geometry, rewards, sprite assignments and dialogue are revisable, not implicitly protected. Read the [Act Zero human playtest owner](docs/planning/game/act-zero-playtest.md) for this customer.

Fresh user instructions set the task and priorities. Current source defines the
implemented behavior. Plans under `docs/planning/` state intended direction;
ADRs and evergreen concept/system docs describe design contracts. When these
disagree, inspect the code and reconcile the documents instead of treating
older prose as proof of current behavior.

**Dependency versions:** Read the relevant `Cargo.toml` and the workspace
`Cargo.lock` before you make claims about installed versions or plugin
compatibility. Use upstream API documentation for the resolved version. Do
not use version numbers in brainstorms, journals, or dated plans as current
dependency facts.

`dev/` holds engineering history; generated `.agent/`
indexes help find code but do not override it.

`docs/current/` is retired. `docs/vision/` holds auxiliary notes only. Superseded docs are deleted rather than archived and can be read from Git history.

⛔ **A DONE ITEM IN A PLANNING DOC IS A RECEIPT, NOT A CASE FILE.** Keep what was wrong, what fixed it, the commit, the guard, and any standing prohibition. Investigation belongs in the commit message and Git history. See `docs/planning/README.md#queue-contract`.

Record historical system measurements as concise summaries in
`dev/ambition_dev_measurements/summaries/`. Link to them from planning
docs when the numbers inform a decision.

## Current architectural stance

* Ambition is Bevy-native. Do not resurrect backend-neutral constraints unless a new ADR says so.
* Prefer data-driven ECS flow: authored/generated data -> Bevy components/entities -> systems -> messages/effects.
* LDtk owns world/level authoring. RON remains appropriate for tuning, save/settings, and other structured data.
* Named content says it in data. Content packs compile through `ambition_content_pack::compile` against schemas that capability owners register, and a running game reloads most content families. A Rust table that duplicates authored content is migration scaffolding: move it to data, do not extend it.
* Preserve desktop, web, Android/mobile/touch, controller, and Steam Deck paths. iOS is deferred for hardware, not excluded.
* **Crate layering:** foundations and domain services feed the unified simulation heart; observation/presentation consume it; runtime/provider/host compose it; game providers own named content. Do not carve `ambition_platformer2d_actor` merely because it is large. See `docs/architecture/engine-architecture.md` and `docs/planning/tracks.md`.

### Other agents and cloned VMs

A hostname or VM name is not evidence that two agents share a checkout or filesystem: cloned VMs reuse names. Use repository/worktree/filesystem evidence before any same-machine precaution. See `docs/recipes/coordinator-and-worker-sessions.md`.

### Assets in worktrees

Binary asset payloads are git-ignored but may be PRESENT on disk. `ls` before concluding an asset is unavailable.

Assets and initialized submodules do not automatically travel to a fresh worktree:

```bash
python3 scripts/mirror_assets_for_worktree.py
```

This also initializes `game/ambition_map_assets`.
See `docs/recipes/adding-an-asset.md`.

**Work in the main checkout. Use a worktree, or any second checkout, only when
Jon tells you to** (Jon, 2026-12-29). Another agent in the same directory is not
a reason, and neither is a build that is in your way. A second checkout in
`/tmp`, in a scratchpad or in `/home/agent/wt` is a worktree too. Each one brings
a build tree of 25 to 50 GB: they filled the disk and wear the SSD. All agents use
the one build tree of the main checkout, and Cargo's lock makes the builds take
turns. A coordinator does not assign worktrees on its own. For the numbered ones
that Jon asks for, see `docs/tools/agent-worktrees.md`.

Before an authorized Cargo build, inspect the target storage:

```bash
scripts/setup/target_bindmount.sh --status
```

On `virtiofs`, configure the target bind with
`scripts/setup/target_bindmount.sh`; on an already local filesystem, a bind is
not needed. Coordinate expensive builds, and never write concurrently to the
same Cargo target. Do not change checkout topology or build infrastructure
without a reason tied to the assigned task.

Before destructive cleanup under `target/`, verify the backing store and
ownership. If the expected bind is absent, do not delete an apparent duplicate
local target; report it. If a bound target contains another agent's artifacts,
leave them untouched. Do not use `CARGO_TARGET_DIR` to bypass prescribed target
storage for shared work.

## Autonomous decision-making

When a task leaves an ordinary architecture or implementation choice open,
make a reasonable decision and act. Read `docs/planning/decision-principles.md`
and `docs/concepts/autonomous-decision-making.md` for the project's priorities.
**We can always fix things after.** An overnight run should not stop for a
nonessential question: make a reversible choice, document genuine uncertainty,
and continue useful work. Preserve gameplay behavior known to be intentional;
use playtesting to refine provisional behavior.

A playtest is never an acceptance item or a blocker. Jon plays when he can and
reports problems. Say "not playtested yet" at most, and continue.

If Jon explicitly asks in that turn to finish and wait:

```bash
python3 scripts/goal_guard.py --pause "Jon asked me to finish X and wait"
```

Extend an armed run with:

```bash
python3 scripts/goal_guard.py --extend 48h
python3 scripts/goal_guard.py --extend
```

Never hand-edit `.goal/active.json`.

## Programmatic Checks

A check that takes more than a minute is not cheap. Batch expensive gates rather than running them after every small edit.

A verification result should describe a stable tree. Coordinate long-running
checks with concurrent edits rather than assuming an agent must move to another
worktree.

## Verification

Use the narrowest command that actually covers the change. Full matrix:
`docs/recipes/cheapest-sufficient-check.md`.

* Drive the real headless simulation when behavior matters (`headless` / `trace_replay`). If important state cannot be exercised headlessly, improve the harness.
* Test invariants/properties, not tuned values or unfinished feel.
* Replay/bit-identical tests are canaries, not cages. Re-baseline deliberate changes when appropriate.
* `cargo check -p <one_crate>` is not the assembled-app compile gate:

  ```bash
  cargo check -p ambition_app
  ```

* App integration tests live in one target:

  ```bash
  cargo test -p ambition_app --test app_it -- <module>
  ```

  The trailing argument is a filter. A green filtered run proves only that population.

* `--exact` with a bare test name can match nothing. Use the full module path.
* When a sense-flip is involved, manually read the assertion against the claim.
* A diagnostic probe whose outcomes are both informative should pass; inspect it before encoding the intended invariant.
* Do not routinely run:

  ```bash
  cargo test --workspace --tests
  ```

* Before finalization, when required by the verification recipe:

  ```bash
  cargo test --workspace --lib
  ```

* For character, movement, or combat changes:

  ```bash
  cargo test -p ambition_demo_smash_app
  ```

* For dependency, ownership, motion-authority, or architecture-boundary changes:

  ```bash
  cargo test -p ambition_workspace_policy
  ```

  If policy intentionally changed, update its rationale rather than adding a waiver.

* `cargo nextest` does not run doctests. Do not claim doctest coverage from a nextest-only run.

* Publishing changed art requires:

  ```bash
  ./scripts/regen/quality_variants.sh
  python3 scripts/checks/check_quality_variants_are_fresh.py
  ```

### Visual diagnostics

Use 2.5D perspective for gameplay and visual checks by default. Keep plane
(2D) available by explicit selection. Check the renderer in the log. Give
the renderer and quality profile with each capture. A plane capture cannot
verify the default picture. Check a change to a visible feature in the
default renderer before handoff.

Use `AMBITION_QUALITY_PROFILE=medium` for visual diagnostics unless the
maintainer requests a different preset. Check the active preset in the log
and name it with the images. Use the same preset for each image in a
comparison. Never send Potato renders as visual diagnostics. Potato is an
explicit option for performance measurements.

### Generated assets

**Do not commit binary files to any repository or submodule.** This includes
WebP images, fonts and all other binary asset formats. Keep binary assets outside
Git tracking. Commit text sources, generation recipes, and metadata only.
`scripts/checks/check_no_tracked_binaries.py` enforces this (gate job "no
binary files tracked by Git").

**The build and the game must not depend on an untracked file.** A producer
makes the content, the content library publishes it, and the game loads it
through the asset system. That is the road that Steam Deck, Android, web and
the single executable read. Do not copy generated files into a crate or embed
them in a binary. Before you add the first asset of a new kind or a new game,
read [`docs/recipes/adding-an-asset.md`](docs/recipes/adding-an-asset.md). Then
make sure that a clean checkout can build after only the producers run.

Large runtime assets are generated from small authored sources and are intentionally git-ignored.

Build generated runtime content with:

```bash
scripts/setup/generated_content.sh
```

Narrower commands:

```bash
./scripts/regen/assets.sh
./scripts/regen/sprites.sh --list
./scripts/regen/sprites.sh --target <target>
python3 scripts/regen/grab_font_assets.py
```

Asset generation needs no Cargo build and can run beside one.

Details:

* `scripts/regen/README.md`
* `docs/tools/generated-visual-tools.md`
* `docs/tools/generated-audio-tools.md`

**A still prop has nothing alive or moving in it.** No creature, eyes, face,
fire, smoke, drip, running water, live screen or blinking lamp on a prop with
one frame, not even as a joke. Use a real character, a looping target or an
engine effect, or remove the idea. A prop that maps use many times also has no
one-off detail (a sock out of a suitcase). Put these rules in each brief for an
art agent, and examine the finished sheet against them. See the first rule in
`tools/ambition_sprite2d_renderer/AGENTS.md`.

**New sprite authoring:** default to reusable, independently transformed runtime
parts and the existing part-first publication pipeline. Merely painting a whole
frame procedurally is not part-based rendering. Authored flipbook sprites and
flipbook components within a rig are valid when their deformation, effects,
style, or measured cost justify that choice; document why a new actor uses
a baked-only path. For directional actors, author a turnaround with distinct
intermediate views (normally side, three-quarter, front, three-quarter, side),
where meaningful for their anatomy. Preserve physical chirality (e.g. a one-sided
attachment, scar, or occupied slot) across the turn and subsequent locomotion;
use the existing opposite-facing `mirror_of` rows where needed instead of
reflecting the same asymmetric art. Check gait direction as well: planted feet
sweep rearward relative to forward body travel. Reuse and improve existing rig, IK, pose,
layering, and publication utilities rather than writing parallel helpers. See
`tools/ambition_sprite2d_renderer/AGENTS.md` for the authoring contract.

**Haunted items must have an ordinary prop form.** Every new possessed
appliance or household object should also be publishable and placeable as the
unpossessed object in a citizen's home. Share the underlying object geometry,
materials and physical sockets between both forms; make ghost effects, damage,
animated limbs and other possession-specific features optional. Functional
hardware must make sense before possession (e.g. a vacuum hose connects to
its intake and docks in a storage clip, a toaster has normal feet). Preserve
physical chirality in the ordinary artwork too. Register ordinary scenery in
`game/ambition_content/assets/data/prop_sheets/`, not as a hostile or
peaceful copy of the enemy. A single baked idle frame is appropriate for
static scenery; it does not replace the runtime part rig of the haunted actor.
Review both forms together before publication. See the shared appliances in
`targets/props/household_appliances.py` in the sprite renderer for an example.

### Authored data

A changed Rust type does not typecheck authored RON embedded inside `&str` literals. Search every authored occurrence of changed fields and run tests for each affected crate.

### Repository checks

Repository check scripts may default to advisory mode. Before relying on a zero exit code, confirm whether enforcement requires `--check` or `--strict`, and confirm the checker reached its normal verdict rather than crashing.

When adding or removing a workspace crate, run:

```bash
cargo test -p ambition_workspace_policy --test policy
python3 scripts/checks/check_absence_contracts.py --check
```

Search for other crate-name allowlists, lockfiles, and repository tooling that may need updates.

### Long-running builds

Coordinate expensive builds. Continue independent, nonconflicting work while a
build runs if the assigned checkout permits it; do not create a worktree solely
to avoid waiting. Nested standalone workspaces have their own `target/` stores;
check available space before a substantial build.

Build one profile: the one your work needs. Do not build a second one, or keep a
binary fresh, in case Jon copies it. He usually does not run the game from a VM.
Build a release copy for him only when he asks for one in this session: build
`ambition_app` with `--release` on this VM. `scripts/run_vm_recent.sh` does not
build. Jon runs it on his host to copy and start the executable.

## Test placement

Tests live at the narrowest scope owning the invariant. Never widen a production API merely to move a test. See `docs/concepts/test-placement.md`.

## The Hall of Characters is NOT a special case

`hall_of_characters` is a generated engine stress test and exhibition.

⛔ **When it is slow, do not fix the Hall. Fix the engine.**

Do not hand-edit the level. Read `docs/concepts/hall-of-characters-is-not-special.md`.

To find a character, its art, its uses or its Hall seat, ask
`python3 scripts/asset_inspector.py characters inspect <name>` (five packs
declare characters; Ambition's catalog is one). See `docs/recipes/character-discovery.md`.

## Before a non-trivial patch

For LDtk, gates, hitboxes, and other spatial authoring, follow
`docs/concepts/llm-spatial-authoring-discipline.md`.

Search engineering memory with:

```bash
rg -n "<subsystem>|<symptom>" dev/journals dev/benchmark-candidates
```

Add durable lessons to `dev/benchmark-candidates/`; never transient project state.

## Patch discipline

* Do not hand-edit generated LDtk content.
* A large LDtk (or other editor-format) diff is not a large semantic change. Before you keep, discard or review one, compare it with `PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff semantic HEAD:PATH PATH` (or `diff range REV1..REV2 --repo game/ambition_map_assets`) and separate authored changes from generated or serializer churn; the verdict says `noise_only`, `changed` or `ambiguous`. Usage: `tools/ambition_ldtk_tools/README.md#semantic-diff` (Q62; `docs/planning/engine/authoring-and-tools.md`).
* Do not resolve a divergent submodule by recency or by `git submodule update`; list each line's unique commits and keep the semantic superset (Q78, same doc).
* Formatting is advisory, never an acceptance gate.
* `./run_tests.sh --local` is the edit loop: each changed path's owner check (a crate's unit tests, a test binary, a declared content check), seconds once warm. It is not a gate.
* `./run_tests.sh --changed` is the routine check of a change: the tests the change selects through the crate graph and what each app test names (`python3 scripts/select_tests.py` says why). `./run_tests.sh` is the broad backbone for a handoff or milestone. Prefer narrower checks when they cover the touched invariant.
* `cargo test -p <crate>` does not cover the `-D warnings` invariant. Use `scripts/checks/check_no_warnings.py` when that invariant matters.
* If you assemble a narrow verification lane, say what it omits.
* For long-running commands, use their status artifacts rather than polling process names.

## Comments

**Concise, substantive, and unlikely to go stale.**

| location | content |
| --- | --- |
| production source | current invariant, owner, non-obvious ordering reason, consequence of violation |
| test | concrete regression scenario |
| commit / planning / `dev/` | investigation history, measurements, failed theories, dates, review provenance |

* Do not narrate the past in source.
* Do not argue with the comment you replaced.
* Do not restate the code.
* Keep warnings that name non-obvious invariants.
* For real transitional architecture, use a short `TODO(compat-remove)` naming the replacement and deletion condition.

## Push what you commit

Always push to GitHub when credentials exist.

⛔ **Reconcile with `git merge`, not `git rebase`.** Repository evidence can be keyed to commit SHA.

Test reachability when needed:

```bash
git merge-base --is-ancestor <sha> origin/main
```

Push an ahead submodule before committing the superproject pointer:

```bash
git -C <submodule> rev-list --count origin/main..HEAD
```

Do not push another agent's uncommitted submodule work.

Asset layout says what an asset is: source/editor products, runtime products and every quality tier (the top one too) live under roots that name them. Do not add a packager exclusion where a directory could say it (Q82). Quality is a presentation policy; gameplay must not depend on the highest-fidelity presentation (Q84).

Append-only ledgers are shared state. Commit your own appended rows and let repository merge configuration combine independent appends.

## Coordinating subagents and worktrees

Use the user-assigned checkout even when agents share it. Creating or moving
into a worktree requires explicit authorization from Jon. When he gives it,
follow `docs/tools/agent-worktrees.md` and
`docs/recipes/coordinator-and-worker-sessions.md`. Inspect slots with
`scripts/agent_worktree.sh list`; do not run `setup all` by default.

## Avoid bullshit guardrails

Do not waste time testing the tests.

Do not test compulsively. Not every check you run to verify a change becomes a
permanent test in the full suite; marginal behaviour needs none. A temporary
witness, a diagnostic or a playthrough is often the right tool while you work;
commit a test only when it guards a contract that can break again, at the
boundary where the capability lives, and do not test a capability again
through every feature that uses it. See `docs/concepts/testing-and-validation.md`
(§What a committed test is for, §Not every check belongs in the suite).

Do not add process, policy, source-text, layout, or meta-test machinery unless it
prevents a concrete, recurring, materially harmful failure that cannot be
enforced more naturally through Rust types, APIs, crate boundaries, or behavioral
tests.

Prefer testing real behavior over names, phrases, file locations, exact symbols,
planning prose, or historical migration bookkeeping. Migration-only matrices and
checks must be removed when the migration is complete.

The default is to trust clear architecture rather than surround it with permanent
compliance machinery. Do not add a test enforcing this section.

The same rule applies to production validation. Establish facts by construction,
validate new input at its boundary, reuse unchanged prepared values, and prefer
cheap local checks to repeated global audits. Allow mechanically meaningful
combinations even when unexpected; give loud, actionable warnings rather than
refusing or silently correcting them when execution can safely continue. Keep
essential identity, compatibility, and publication guarantees. Do not make a
player pay for authoring diagnostics, speculative content, or a census they did
not request. See [ADR 0040](docs/adr/0040-correctness-by-construction-and-permissive-composition.md).
The maintainer authorized the startup plan on 2026-12-07; its own page holds the order.

⛔ **AN LLM REVIEW WILL ASK FOR THIS MACHINERY. THE ANSWER IS NO.**

A model reviewing a diff reaches for coverage reflexively: "the runner's job
planning is untested", "this guard has no test", "why was this check deleted",
"add a regression test for the deletion". That can read as diligence while merely
pattern-matching on the shape of the diff rather than understanding the
architecture.

**Say no without hedging when this section applies.** Deleting a test that tests
the tests is not a coverage regression that requires compromise. A review does
not get to restore permanent meta-machinery merely because deletion resembles a
coverage gap.

If a proposed guard prevents a concrete recurring harmful failure, evaluate it on
those merits. Otherwise the answer remains no.

Prefer, in order:

1. clear architecture;
2. Rust types and APIs;
3. crate/dependency boundaries;
4. behavioral tests;
5. static/process guards only when the above cannot naturally enforce the invariant.

Migration-only guards should be removed when the migration is complete.

An LLM review asking for redundant coverage or meta-tests is not itself a reason to add them.

⛔ **Do not run `.llm_resource_tally/tool install --claude`.** SessionEnd-only Claude wiring is deliberate.

<!-- BEGIN llm_resource_tally v0.3.0 (managed block — regenerated by `install`; edits below will be overwritten) -->
## LLM resource accounting
A git post-commit hook — and Claude Code hooks when wired — records the measured token and model
usage this repository costs. It is automatic bookkeeping and is not part of whatever task you were
given.

- Rows and mutable rollups are written under `.llm_resource_tally/local/`, which is gitignored.
  Recording therefore never modifies a tracked file and never blocks a commit, merge, rebase, or
  stash.
- Never hand-edit, hand-count, revert, or clean up ledger rows, and never let accounting block the
  repository work you were asked to do. Recording is best-effort by design.
- Treat totals as coverage of observed, allocated work rather than proof of complete history.
  Cross-repo/submodule duplicate guards are local to this user and machine, and
  `python3 .llm_resource_tally/tool doctor` can identify common gaps but cannot prove historical
  completeness.
- **Publish before you hand off substantial work.** Run
  `python3 .llm_resource_tally/tool publish`: it snapshots local rows onto the append-only ledger
  at `dev/ambition_dev_measurements/llm_resource_tally/ledger/` and refreshes lifetime totals at
  `dev/ambition_dev_measurements/llm_resource_tally/lifetime-totals.json`. Stage and commit what
  it writes in whichever repository owns those paths, preferably as its own commit so accounting
  stays out of unrelated diffs. This is routine — nobody should have to remember to ask you for
  it, and unpublished rows exist only on this machine.
- If accounting itself looks unhealthy, run `python3 .llm_resource_tally/tool doctor` — it checks
  hook wiring, backends, transcript retention, and ledger health, and names what to fix. Otherwise
  continue the repository task normally.
- After a fresh clone, run `python3 .llm_resource_tally/tool install` once to arm git-local hooks.
  It is offline and idempotent, and it reads the committed `.llm_resource_tally/settings.json`
  policy.
<!-- END llm_resource_tally -->
