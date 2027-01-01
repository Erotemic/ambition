# Work queues

**State:** LIVE since 2026-12-23. These five pages select the work.
[`queue.md`](../queue.md) is empty; its old rows are in Git.

**Target:** a player can play the first act from start to end. The act ends
with Western independence. Story and world work go together. The place comes
first: it must be good to play with no story in it.

**What comes first now (Jon, 2026-12-24):** build the end-game world. Scout has
every ability and the Ship of the Imagination. Work on worlds, platforms and
levels that look very good and feel good, on enemies that feel good, and on the
general layout. It is correct that a player can fly past a challenge with the
jet shoes. Do not look for places where a missing ability blocks the way.

**What looks or feels weak** is in [the look-and-feel list](../game/look-and-feel-list.md). Each agent takes
rows of it that touch its own area, before new engine work.

A **story** start has fewer abilities: flight, the shot, the shield, the roll
and the grab are locked until Scout has their items (Jon, 2026-12-24; see
[ability loadout](../game/ability-loadout.md#the-locks-of-a-story-start)). The
development start and god mode have them all. Do not add other ability gates.

| Agent | Queue | Result |
|---|---|---|
| 1 | [Western](western.md) | A dimension worth playing with no story: platforming, a working railway, then the first act, then space |
| 2 | [Story spine](story-spine.md) | A long story with branches that authors can check and test |
| 3 | [Cast and combat](cast-and-combat.md) | Good fights and good companions for the act |
| 4 | [Tables and bands](tables-and-bands.md) | Poker, War and playable songs in the world, alone or together |
| 5 | [Engine and release](engine-and-release.md) | Less contention between agents, and a build that we can trust |

**Staffed now:** agents 1 to 5 (Jon, 2026-12-24).

## You are agent N

1. Read `AGENTS.md`, this page and your page. Read an owner page when you start
   an item that needs it.
2. Run `git fetch`, `git status` and `git log -20 origin/main`. Changed files
   that are not yours show that another agent works in your directory.
3. Do the requests at the end of your page that block another agent. Then take
   the first item that you can do. If an item is gated, or another session has
   it, go to the next one and say why on your page.
4. Write the item in the **In hand** line of your page. Commit and push that
   line before you start.
5. Do the item in small commits. Merge `origin/main` and push after each one.
6. When the item meets its result, delete it from the page, clear **In hand**,
   and take the next one. Do not ask between items. For an open choice, use
   [decision principles](../decision-principles.md) and record the choice.
7. Stop when each item left is gated. Report what is done, what is gated and
   by what. Do not start the queue of a staffed agent.

If **In hand** on your page names an item that you did not start, and it has
commits from the last day, another session has it. Take a different item.

## Work with the other agents

**Ask, or do it yourself.** An owner decides the shape of a shared part. It is
not a lock. If you need a small change in another queue's area and its **In
hand** line does not touch that area, make the change. If not, add one line to
**Requests** on that page: what you need, and for which item. Push it, and
continue with other work. Do not wait.

**Commits.** Commit with explicit paths (`git commit -- <paths>`). Never use
`git add -A`, `git stash`, `git reset --hard` or `git checkout` on a file that
is not yours. Merge; do not rebase. If a merge stops because of another
agent's uncommitted file, leave it, continue, and try again later.

**Generated files.** After a merge that touches rollback rows, run
`python3 scripts/regen/rollback_schema.py`. Do not merge a generated file by
hand: take one side and generate it again.

**Maps.** One agent at a time writes an `.ldtk` file. Name the file in your
**In hand** line. Agent 1 has `frontier.ldtk`: send it requests. Commit and
push in the map submodule first, then commit the pin.

**Tests.** Run the focused tests for your change. Do not run the full
`./run_tests.sh` unless Jon asks. Put a failure that you did not cause in
agent 5's requests, with the command and the commit.

### In the same directory

All the agents there share one set of files and one Cargo target.

- Keep the tree in a state that compiles. Make a change that breaks the build
  in one pass, and check it before you do anything else.
- If another agent's file stops the build, do not repair it. Work on data,
  maps or text for some minutes, then build again.
- Cargo lets one build run at a time. Wait for it. Do not set a different
  `CARGO_TARGET_DIR`. Build a test with `--no-run`, copy its binary to your
  scratch directory and run the copy, so that the next build can start.
- Look at `df -h target` before a build. The disk had 12 GB free on
  2026-12-23, so there is no room for a second target on it.
- Do not make a worktree unless Jon gives you one.

### On different machines

Only pushed commits are visible to the others. Push often, and merge before
you start an item and before you look into a failure.

## Sessions without a number

They have the work that this table names until it lands. Delete a line when its
work is on `origin/main` and the files are quiet.

| Work | Files |
|---|---|
| The shared danger marks and fighter training tools (this checkout, 2026-12-23) | `attack_mark*`, fighter brains, `game/ambition_demo_smash` |
| The towns and roads of the Art dimension (this checkout, 2027-01-01) | `art.ldtk`, `generators/art_country/`, `art_town_*` props and the [Art country](../game/art-country.md) |
| Outer space travel: agent 1's items 11 to 13 (session "Ambition_story missing engine mechanics") | the files of the [space design](../engine/continuous-space-travel-spike.md) |

## Rules

1. A mechanic is done when a player meets it on a route in the game. A demo
   scene or a lab room is a step, not the end.
2. A page holds open work only. Git keeps the history.
3. Keep each queue page below 120 lines. Put a design in its owner page.
4. An agent works alone on a VM with no GPU. No item waits for a person or for
   a device, and no acceptance names one. See the next section.
5. Plot stays in the private story repository. Name its page, not its events.

## How an agent checks its own work

| Question | What the VM can answer |
|---|---|
| Can a player do it? | A headless run with the player's own inputs and the kit of that story part |
| Does it look right? | `capture_scene` stills and frame sequences at Medium, made by the software renderer. Look at them. |
| Does it move well? | Traces: speed, airtime, contact, frame-to-frame steps |
| Does it sound right? | The recorded game mix: levels, silence, clipping, cue times |
| Is it fast enough? | Simulation time for a tick, draw counts, loaded bytes, package size. Compare before and after on this VM. |

The VM cannot measure frame rate on a GPU, touch on a real screen, heat or
input delay. Do not claim them, and do not leave a row open for them. Write
"not measured" once in the owner page and close the row. When Jon reports a
problem, it is a new item.

## Shared parts

| Shared part | Owner | Rule for the others |
|---|---|---|
| Scene, quest and fact schemas | Agent 2 | Ask for a field. Do not add a second format. |
| Encounter in a room | Agent 1 | Agent 3 supplies the fight. |
| Song and table activities | Agent 4 | A story calls a command and reads the result. |
| `data/characters/`, `data/prop_sheets/` | The agent whose character or prop it is | Use one file for each character, and one for each prop family. `pack.ron` lists each file. The shared presets stay in `character_catalog.ron`. |

## Work that no queue selects

Do not start this work without a request from Jon: new portal features,
network transport, a broad architecture audit, and features
that only Smash or another separate game uses. Correct a defect when a
queue item meets it.

Other dimensions stay in the game and stay open to the player. Extend one
when the act sends the player there, or when Jon asks.
