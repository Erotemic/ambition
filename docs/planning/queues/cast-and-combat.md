# Queue: cast and combat

**Result:** the fights and companions of the first act are readable, fair and
different from each other.
**Works in:** `ambition_combat`, character brains, move tables, boss scripts
and modules.
**Owners:** [combat quality](../game/character-combat-quality.md),
[fighters in Ambition](../game/smash-fighters-in-ambition.md) and
[bosses](../game/bosses.md).

## Items

1. **Finish the Wolfenstein work in progress.** Do not start a new boss while
   it is open.
2. **One body for NPC fighters.** They still move on the old baseline body: a
   roll has no recovery, and a body never tumbles. Give them one shared body at
   the scale of Ambition.
3. **The fight on the moving train.** The place moves, the edge is a danger,
   and a loss continues the story.
4. **Companions who help.** An ally follows, picks a useful target, stays out
   of the player's way, and recovers. Use the bear fight of Act Zero and the
   Western outings.
5. **The warrant fight and the gate guards.** Guards work as a group. The
   player can avoid some of them.
6. **Local defenders.** Residents fight with their own moves when their town
   is attacked.
7. **Training readouts:** a combo counter and frame advantage, when a tuning
   task needs them.

Write a new fight in Rhai first. Use a native module only for a cost or a
capability that a script cannot meet, and say which.

Roster-wide polish waits until items 1 to 5 are done.

## Acceptance

- Each fight has a headless trace with the starting kit of that story part.
- Each strike shows where it will land before it lands.
- A character without a player at the controls uses the same body and moves.
