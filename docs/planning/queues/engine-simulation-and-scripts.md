# Agent 5: engine, simulation, scripts and release

**In hand:** items 8, 12 and 13. No map submodule file.

**Result:** a save opens where it was made, an author can direct a scene from
scripts, and a friend can get a build.
**Writes:** session, runtime, rollback, navigation and port crates, script commands,
input, and packaging.
**Owners:** [script ports](../engine/script-ports.md),
[game rules in scripts](../engine/game-rules-in-scripts.md),
[story sequences](../engine/story-sequences.md),
[room loading](../engine/room-transition-loading.md) and
[public entry point](../engine/public-entry-point.md).

Sizes: S is hours, M is a day, L is more than a day.

## Scripts and scenes

8. **Events of the whole game** (P2, L): a room is entered, a body is defeated, all
   players are down. Agent 4 measures the cost of a script call first.

## Release

12. **A game with no Rust code** (P2, L; Jon 2026-12-27): the player, the package command
    and the starter, in that order. Steps 9 to 11 of
    [public entry point](../engine/public-entry-point.md).
13. **A developer view of controllers** (P2, M; Jon 2026-11-03): devices, seats, claims and
    bodies, and why Start joins or pauses. See
    [participant actions](../engine/participant-action-system.md).

## Gated

- A command that moves one member of a party: when a scene needs it.

## Requests

None.
