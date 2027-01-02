# Agent 5: engine, simulation, scripts and release

**In hand:** item 12. No map submodule file.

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

## Release

12. **A game with no Rust code** (P2, L; Jon 2026-12-27): the player, the package command
    and the starter, in that order. Steps 9 to 11 of
    [public entry point](../engine/public-entry-point.md).

## Travel and scenes for the story

15. **The passport and the routes** (P1, L). Permissions for a place and for a direct route, five states at the
    terminal, the transfer through Goodhart, and a switch that leaves out the later transfers. See
    [gate network](../game/gate-network.md#open-the-passport-and-the-routes).
16. **Carte Blanche** (P1, S to M). The device of the salt mine opens only a barrier. Let its holder call each known
    address from each gate of the Administration. Done when a run with the starting kit goes from the chimney to
    the lobby of the Boss. Same section.
17. **A local controller: closed, messages only, open** (P2, M), with a record of the last calls at each ring. First use:
    the way home from Castle Godwin. Same section.
18. **A country that is closed and opened again** (P2, M). One state for each country, no travel or talk through its
    gates while it is closed, and its content back after. Same section.
19. **One command that turns each visible person to the camera and back** (P3, S). It keeps each pose and facing. The scene
    and its condition are in the private page `arcs/art-colonization.md`. <!-- cite-ok: ambition_story path -->
20. **A run clock with a best time** (P3, S), from a new game to one named event. First use: the early visit to
    the [Boss dimension](../game/final-boss.md#open-who-meets-the-player-at-the-gate).

## Gated

- A command that moves one member of a party: when a scene needs it.

## Requests

None.
