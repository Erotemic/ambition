# Agent 3: cast and combat

**In hand:** item 1, the static review (S70 and four leads; the rest is settled).

**Result:** the fights and companions of the first act are readable, fair and
different from each other.
**Works in:** `ambition_combat`, character brains, move tables, boss scripts
and modules.
**Owners:** [combat quality](../game/character-combat-quality.md),
[fighters in Ambition](../game/smash-fighters-in-ambition.md) and
[bosses](../game/bosses.md).

## Items

1. **Settle each finding of the [static review](../static-code-review-2026-12-24.md)**
   (Jon, 2026-12-24). Reproduce it, then fix it, or disprove it and say how.
   Delete it from that page. The leads come after the findings.
2. **Make enemies and NPCs swim.** (Jon, 2026-12-24) Today one that touches water stops
   for ever, and five animals start that way. Do stages 1 to 3 of the
   [plan](../engine/swimming-and-drowning.md). Do not choose who drowns: Jon does.

Write a new fight in Rhai first. Use a native module only for a cost or a
capability that a script cannot meet, and say which.

Roster-wide polish can start now. It is not an item here yet: its open work is
in [combat quality](../game/character-combat-quality.md).

## Acceptance

- Each fight has a headless trace with the starting kit of that story part.
- Each strike shows where it will land before it lands.
- A character without a player at the controls uses the same body and moves.

## Requests

None.
