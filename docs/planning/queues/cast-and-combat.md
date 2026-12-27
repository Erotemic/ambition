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

1. **Settle the [open review findings](../static-code-review.md),** S112 to S121. Start with S112 (the grid menu's ◀ and ▶).
   Confirm each one with its test first.
2. **Only a feathered animal sheds feathers.** (Jon, 2026-12-26.) The feathers are not a game effect. The art tool paints them into
   the `hurt` and `death` rows. `BirdFx` (`targets/characters/_bird_fx.py` in the sprite renderer) was made for birds, and four dinosaurs with
   no feathers use it: `triceratops`, `pachycephalosaurus`, `dilophosaurus` and `compsognathus`. Read from source; 99%.
   - Pass `feathers=()` in the `BirdFx(...)` call (triceratops) and the `ratite_fx(...)` calls (the other three). In `BirdFx._front`, draw `fx.feathers` and `fx.drift` only when
     `feather_names` is not empty. Without that check an empty list divides by zero.
   - Keep `fx.hit` and `fx.dust`: the blow still shows. Do not change the birds. The raptor has feathers but no burst; leave it.
   - Test: `hurt` and `death` of the four draw no feather glyph, and the chicken still does. Publish the four sheets.
3. **A dead person lies still.** (Jon, 2026-12-26: "their head bobbing up and down".) The game plays `death_idle` in a loop after the death row
   (`crates/ambition_sprite_sheet/src/character/animator.rs`). For each generated person that row turns the head by 2 degrees and back every
   0.8 s: `chargen/motion.py`, `_seq("death_idle", 4, 200, True, ...)` in the sprite renderer. Read from source; 95%.
   - Make it one pose: `_seq("death_idle", 1, 200, True, _cycle([k.lying(face_up=True, blink=1.0)]), cat="reaction")`. It is the last pose of
     `death`, so nothing jumps. Leave `prone_*`, `sleep` and `trip_idle`: those people are alive.
   - Do not change the game's loop. A wreck that smokes needs it.
   - About 35 hand-made characters also have a `death_idle` of 4 to 8 frames. Compare their frames: a head, a chest or an eye must not move. Smoke,
     sparks and slime can. Those of the Barrow machines return one dead pose already.
   - Publish each generated person again. This is many sheets, so do it with the next large publish.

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
