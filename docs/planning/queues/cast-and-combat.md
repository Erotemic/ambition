# Agent 3: cast and combat

**In hand:** Fia's rotational techniques.

**Result:** the fights and companions of the first act are readable, fair and
different from each other.
**Works in:** `ambition_combat`, character brains, move tables, boss scripts
and modules.
**Owners:** [combat quality](../game/character-combat-quality.md),
[fighters in Ambition](../game/smash-fighters-in-ambition.md) and
[bosses](../game/bosses.md).

## Items

1. **Fia's rotational techniques**
   ([combat quality](../game/character-combat-quality.md#fias-rotational-techniques)):
   a throw that releases behind her, and a timed redirect.
2. **Settle the open findings of the static review**
   ([static code review](../static-code-review.md)). Confirm each before you fix it. Start with S104:
   a stunned body can still use most held items.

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
