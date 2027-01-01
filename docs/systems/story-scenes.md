---
status: current
last_verified: 2027-01-01
---

# Story scenes

A scene is data. An author writes one with no build of the engine. Each domain that owns a kind of
sequence keeps its own cursor. They share one vocabulary of conditions and commands. There is no
universal sequencer.

| Piece | Where | What it does |
| --- | --- | --- |
| Dialogue | Yarn, `assets/dialogue/**.yarn` | Lines, choices and branches on conditions, and `<<command>>`. See [conversations](conversations.md) |
| Cutscene | `assets/data/cutscenes/*.ron` | A list of beats with roles |
| Trigger | LDtk `CutsceneTrigger`, `EncounterTrigger`, `Switch`, `LockWall` | A volume, a fight, a command line (`on_activate`) or a condition (`gated_by`) |
| Room line | LDtk level fields | `entry_cutscene`, and `while_live` with its condition `while_live_when` |
| Encounter | `assets/data/encounters/*.ron` | Waves of spawns |
| Milestone | `assets/data/milestones.ron` | A named point of the story |
| Room story | Rhai, `play_cutscene` with `scene: "<RON>"` | A scene that a script builds at run time |

The commands and conditions are in
[authored operations](../sdk/authored-operations.md), and the item verbs in
[item operations](../sdk/item-operations.md). Each line is checked when the library loads, and a wrong
verb names the scene and the beat. A wrong character or zone is found only when the line runs.

## Start a scene

- `starts_when` starts a scene on the tick that its condition holds. With no room it plays for the
  whole world and needs a `seen_flag`.
- `starts_in: ["<room>", ..]` makes the scene one of those rooms. Its roles are cast in that room, and
  the condition is asked about them. It may have no seen flag. It then starts again when the condition
  holds again and the room is free.
- A volume or `entry_cutscene` starts a scene too. One script can play in two live rooms at a time.

Use a condition for a scene that follows an event. A volume misses the event if the player is not in
it.

## Roles

`roles` binds a name to one body: `("brute", Character("npc_raid_brute"))`, or a placement. A line
names it as `@brute`. In Yarn, `@talker` and `@initiator` are bound.

- A role binds when the scene starts. With no body or with two, it stays unbound, and each call that
  names it is refused. A late role (`FirstOf`, `HeldBy`) can bind later.
- A bound body is found by its identity, also in another room. It is never replaced by another body of
  the same character. A reload does not bind a playing scene again.
- Counts (`actor.count_is`, `actor.fallen_is`) use the name of a character, not a role.
- `holds: Cast` holds only the roles, and the room plays on. Nobody can skip it, and it has no
  `Dialogue` beat.

## Beats

| Beat | Use |
| --- | --- |
| `Dialogue`, `Say`, `Banner`, `Sound` | A line to answer, a bubble over a role, a title, a cue |
| `Wait` | Time only |
| `Command { line }` | A required command. If it is refused, the run fails |
| `Attempt { line, seconds_at_most, then, otherwise, if_late }` | A command with a recovery. It decides on the real answer |
| `WaitFor { condition, seconds_at_most }` | A wait that can expire |
| `WaitUntil { condition }` | A required result, with no limit |
| `Branch { condition, then, otherwise }` | A decision when the scene reaches it |
| `BeforeFact { flag, beats }` | Beats to leave out when the save already has their result |
| `CameraPan`, `CameraTrack`, `CameraRelease` | A pan holds until a release. `zoom` is a multiple of the player's own |
| `Fade`, `DisplayPower` | The screen |
| `SetFlag`, `Fall` | A fact, and a death that stays in the save |
| `AllowDamage { role, minimum_health }` | The role can be hurt in the scene |
| `Fail { reason }` | End the run as failed |

`actor.walk_to` and the other direction verbs use the navigation of the body. A directed body is the
scene's until `actor.release`. A scene that does not release a body keeps its daily life stopped.

## Skip and failure

A skip ends the presentation. It does not complete the gameplay work.

- Commands still run, in order. `WaitFor` and `WaitUntil` still wait. The seen flag is written at the
  end.
- Work that started stays. A skip does not remove a bomb in flight, and does not throw it again.
- A refusal is not progress. A failed run has no later beat and no seen flag. It does not start again in
  the same live room. A new visit plays it again.
- Policy for a step that the story needs (Jon, Q191): bounded recovery, and then an explicit fallback.
  Never a teleport, and never a silent success.
- Wait for the result **or** the named failure: `actor.walk_ended`, or
  `actor.arrived @gnu or actor.walk_failed @gnu`. Then branch on the success. On a failure, end the work
  that the scene started, for example with `actor.release`.
- A mark with no floor under it gives no failure. Only a time limit ends that walk.
- `actor.gone` is absence. A body that left into another live room is departed and not gone. A death is
  gone and not departed. Use an `Attempt` on the departure.

## Who is in a room

- `present_when` on a placement says when the person is there. It joins flags with `not`, `and` and `or`
  (`and` binds first). It is asked when the room is built and again when a flag changes. It reads flags
  only. It can name `milestone.<id>`, but not `story.now`.
- `arrives_in: Behind` brings a person in behind the playable plane, until `actor.plane` moves them.
- `wakes_when` on a `BossSpawn` lets a boss sleep until a condition holds.
- A prop sheet's `over` says which bodies the prop covers: `Nothing`, `BackdropBodies`, `Actors` or
  `Cast`. The `set_piece` commands move, flash or hide a prop.

## Milestones

A milestone is a named point that scenes, doors and conversations share. It is not a sequencer.

- A row has an `id`, the milestones before it (`after`), its condition (`when`) and what ends it
  (`replaced_by`). Reaching it sets the flag `milestone.<id>` for good.
- `story.now <id>` holds until a replacement is reached. `story.reached <id>` holds from then on.
- **Bound each scene with `story.now`.** A scene that asks for a past point only can start much later and
  send its cast back. With `story.now` it needs no `not world.flag_set` terms for its neighbours.
- `lead` is what to do next, in the words of a character. The quest page shows it.
- `--start-milestone <id>` starts a run there, with the facts and the milestones before it. It does not
  write the player's file. `start_profile::milestone_save` gives a test the same save.
- `activity.ended <activity> <result>` asks how a song, a card table or a fight ended. A fight is
  `fight.<encounter or boss id>` with `won` or `lost`.

The content check (`ambition_content::story_links`) refuses a fact that is read and never written, a
milestone or a scene that nothing can reach, and two scenes of one milestone that can start on one tick
and hold the same cast or room. A fact for a later chapter has a row in `not_yet`.

Open work: [story sequences](../planning/engine/story-sequences.md).
