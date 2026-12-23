# Work queues

**State:** PROPOSED 2026-12-22. [`queue.md`](../queue.md) stays in force until
Jon accepts these pages. Then these pages replace it.

**Target:** a player can play the first act from start to end. The act ends
with Western independence. Story and world work go together. The place comes
first: it must be good to play with no story in it.

| Queue | Result |
|---|---|
| [Western](western.md) | A dimension worth playing with no story: platforming, a working railway, then the first act, then space |
| [Story spine](story-spine.md) | A long story with branches that authors can check and test |
| [Cast and combat](cast-and-combat.md) | Good fights and good companions for the act |
| [Tables and bands](tables-and-bands.md) | Poker, War and playable songs in the world, alone or together |
| [Engine and release](engine-and-release.md) | Less contention between agents, and a build that we can trust |

## Rules

1. Take the first item that you can do. Skip a gated item and say why.
2. A mechanic is done when a player meets it on a route in the game. A demo
   scene or a lab room is a step, not the end.
3. A page holds open work only. Delete a finished item. Git keeps the history.
4. Keep each page below 120 lines. Put a design in its owner page.
5. An agent works alone on a VM with no GPU. No item waits for a person or for
   a device, and no acceptance names one. See the next section.
6. Plot stays in the private story repository. Name its page, not its events.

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

## Shared files

| Shared part | Owner | Rule for the others |
|---|---|---|
| Scene, quest and fact schemas | Story spine | Ask for a field. Do not add a second format. |
| Encounter in a room | Western | Cast and combat supplies the fight. |
| Song and table activities | Tables and bands | A story calls a command and reads the result. |
| `character_catalog.ron`, `prop_sheets.ron` | Engine and release | Keep edits small until the split lands. |

## Work that no queue selects

Do not start this work without a request from Jon: new portal features,
network transport, a broad architecture audit, and features
that only Smash or another separate game uses. Correct a defect when a
queue item meets it.

Other dimensions stay in the game and stay open to the player. Extend one
when the act sends the player there, or when Jon asks.
