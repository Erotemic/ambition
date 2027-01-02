# Work queues

These five pages select the work. Each row is open work. Git keeps what is done.

**Target (Jon, 2027-01-01):** build out the base map as the stage for the
stories. The places come first: each one must be good to walk through, look at
and play in with no story in it. The story itself is still in change, so build
places, people and connections, and do not build plot.

| Agent | Queue | Result |
|---|---|---|
| 1 | [Cities and the West](cities-and-west.md) | The towns and cities have people, homes and streets worth a walk |
| 2 | [Countries and story places](countries-and-story.md) | The opening plays from start to end, and the countries round it have goals |
| 3 | [Cast and combat](cast-and-combat.md) | Each character can fight, sit, walk and sound like itself |
| 4 | [Engine: pictures, sound and speed](engine-pictures-and-speed.md) | The game never stops drawing, and each place has its own sky and sound |
| 5 | [Engine: simulation, scripts and release](engine-simulation-and-scripts.md) | A save opens where it was made, a script can direct a scene, and a friend can get a build |

The in-game map editor has its own agent and no queue. Do not change
`room_editor` or `dressing.py` from a queue.

**Staffed:** agents 1 to 5. If a queue has no agent, the others do the
blocking work on its page.

## You are agent N

1. Read `AGENTS.md`, this page and your page. Read an owner page when you start
   an item that needs it.
2. Run `git fetch`, `git status` and `git log -20 origin/main`. Changed files
   that are not yours show that another agent works in your directory.
3. Do the requests at the end of your page that block another agent. Then take
   the first item that you can do. If an item is gated, go to the next one.
4. Write the item in the **In hand** line of your page, with the map file that
   you will write. Commit and push that line before you start.
5. Look at the real state first. A row says what was true when it was written.
   If the work is done, delete the row.
6. Do the item in small commits. Merge `origin/main` and push after each one.
7. When the item meets its result, delete its row, clear **In hand**, and take
   the next one. Do not ask between items. For an open choice, use
   [decision principles](../decision-principles.md) and record the choice.
8. Stop when each item left is gated. Report what is done, and what is gated by
   what. Do not start the queue of a staffed agent.

If **In hand** names an item that you did not start, and it has commits from
the last day, another session has it. Take a different item.

## Who writes what

| Part | Writer |
|---|---|
| `frontier`, `alien_moon`, `comet`, `art`, `museum`, `authority`, `business`, `dinosaur`, `automaton`, `unfinished`, `science` maps | Agent 1 |
| `fantasy`, `evil`, `noodle`, `math`, `magical`, `pirates_and_ninjas`, `voyage`, `boss` maps; cutscenes | Agent 2 |
| `data/characters`, movesets, boss scripts, combat crates, character art | Agent 3 |
| Render, assets, audio, weather, map drawing, test suite | Agent 4 |
| Session, runtime, rollback, navigation, ports and script commands, input, packaging | Agent 5 |
| The in-game map editor | Its own agent |
| Sandbox, halls, legacy and History maps | No one: see the rules |

- An owner is not a lock. For a small change in the area of another queue, look
  at its **In hand** line. If that line does not touch the area, make the
  change. If it does, add one line to **Requests** on that page, push it, and
  continue with other work.
- One agent at a time writes an `.ldtk` file. Push the map submodule first, then
  commit the pin. Do the same for the sprite renderer.
- `npc_lives.ron`, `overheard.ron`, `area_cards.ron`, `quests.ron`,
  `ambition_rules.ron` and `pack.ron` are shared. Add your rows beside the rows
  of the same place, and push soon.
- An agent that puts a new person in a town also makes that person's character
  file and generated art. Agent 3 does hand-made characters and fights.

## Work with the other agents

**Commits.** Commit with explicit paths (`git commit -- <paths>`). Never use
`git add -A`, `git stash`, `git reset --hard` or `git checkout` on a file that
is not yours. Merge; do not rebase. If a merge stops because of another agent's
uncommitted file, leave it, continue, and try again later.

**Generated files.** After a merge that touches rollback rows, run
`python3 scripts/regen/rollback_schema.py`. Do not merge a generated file by hand.

**Tests.** Name the risk of your change and run only the tests that cover it. Do
not run the full `./run_tests.sh` unless Jon asks. Put a failure that you did
not cause in the requests of agent 5, with the command and the commit.

**In one directory,** all agents share the files and one Cargo target. Keep the
tree in a state that compiles. If the file of another agent stops the build, do
not repair it: work on data, maps or text, then build again. Cargo lets one
build run at a time. Run one heavy job at a time, and look at `df -h target`
before a build. Make no worktree unless Jon gives you one.

**On different machines,** the others see only pushed commits.

## Rules

1. A mechanic is done when a player meets it on a route in the game.
2. A page holds open work only, and a queue page stays below 120 lines. A design goes in its
   owner page.
3. No item waits for a person, a playtest, a GPU or a device. Do not write such
   an item.
4. Plot stays in the private story repository. Name its page, not its events.
5. Before you change a room, read the notes that Jon left there:
   `python3 scripts/notes.py list --room <room>`.
6. The sandbox, the halls, the legacy rooms and History are Development. They can
   be removed from the released game. Put no story content there, and do not
   polish them.
7. Jon's rulings are in [maintainer decisions](../maintainer-decisions.md). Read
   the ones for your area before you draw or build.
8. Abilities: a story start has fewer abilities than a development start. Do not
   add other ability gates, and do not search for places that a player can fly
   past.

## How an agent checks its own work

| Question | What the VM can answer |
|---|---|
| Can a player do it? | A headless run with the player's own inputs and the kit of that story part |
| Does it look right? | `capture_scene` stills and frame sequences at Medium. Look at them. |
| Does it move well? | Traces: speed, airtime, contact, frame-to-frame steps |
| Does it sound right? | The recorded game mix: levels, silence, clipping, cue times |
| Is it fast enough? | Simulation time for a tick, draw counts, loaded bytes. Compare before and after on this VM. |

The VM cannot measure frame rate on a GPU, touch on a real screen, heat or
input delay. Do not claim them. When Jon reports a problem, it is a new item.

## Work that no queue selects

Do not start this work without a request from Jon: new portal features, network
transport, a broad architecture audit, and features that only Smash or another
separate game uses. Correct a defect when a queue item meets it. Ideas that wait
for a trigger are in [tracks](../tracks.md).
