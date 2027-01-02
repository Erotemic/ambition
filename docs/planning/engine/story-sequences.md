# Story sequences

**State:** built. An author writes a scene with no build of the engine, and
[story scenes](../../systems/story-scenes.md) says how. One item is [open](#open): each run of a
scene needs an identity of its own.

## Design

Jon asked on 2026-11-14: "do we have an expressive enough way to codify these authored sequences
that doesn't require recompile of the engine? Because now that we are starting to author story
sequences, it likely will start to become more important."

- There is no universal sequencer. Each domain that owns a kind of sequence keeps its cursor. They
  share the prepared conditions and commands of
  [authored gameplay logic](authored-gameplay-logic-and-orchestration.md).
- A static call is checked against the installed catalogs when the content loads. A live reference
  binds when the run starts.
- A bound role is rollback state. It names one body by its `SimId` and its live room. Binding never
  freezes health, position, form or friendship. Population counts and crowd commands stay queries.
- A skip removes presentation and keeps the script cursor. It settles no gameplay work.
- A retreat of an encounter is a scene that starts on a count (`actor.fallen_is`), not a field of the
  encounter.
- These stay apart: a command that was applied, a launch, an arrival, an impact, a departure and the
  end of the presentation.
- A projectile in flight is committed work. A save in the middle of a scene returns to the last fact
  that the save holds.
- Do not hold a room only to wait for work, do not make a second script for a skip, and do not add a
  global story transaction.

### Travel results for required scene work

[TR4](scripted-travel-and-navigation-execution.md#tr4--finish-story-work-from-native-results)
gives a scene the real result of a walk or a departure. A required wait ends on any result of the walk
(`actor.walk_ended`). A departure answers at the accepted crossing. The scene chooses to abort, to try
again within a limit, or to use an authored fallback (Q191). Do not delete a traveler to satisfy a
scene.

Three waits of the workshop scene have no authored failure: the brute holds the case, the case is
shipped, and the brute is gone. The story needs all three, so a fallback there is a story decision.

## Playback identity

In `73eeb9a0db`, each room numbers the runs it admits. Only equal requests
that still wait can join. The run owns its roles and waits. Playback answers
each ticket at the start and end, or reports a skipped entry. The room log
restores the queue positions and serial on a rewind. See
`scripted_cutscene_outcomes` for overlap, an empty scene and two live rooms.
