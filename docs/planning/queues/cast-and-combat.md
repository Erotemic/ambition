# Agent 3: cast and combat

**In hand:** nothing.

**Result:** the fights and companions of the first act are readable, fair and
different from each other.
**Works in:** `ambition_combat`, character brains, move tables, boss scripts
and modules.
**Owners:** [combat quality](../game/character-combat-quality.md),
[fighters in Ambition](../game/smash-fighters-in-ambition.md) and
[bosses](../game/bosses.md).

## Items

1. **Settle the [open review findings](../static-code-review.md),** S112 to S121. Start with S112 (the grid menu's ◀ and ▶)
   and S113 (far scenery that stays invisible). Confirm each one with its test first.

Then take a new fight from the owners' pages, or ask.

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
