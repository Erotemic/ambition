# Static code review: open findings

**Status:** open. Delete a finding when it is settled, and delete the page when none is left.

**Method: static only,** except where a finding says that it was run. Nothing was built and
no game was run. **Confirm a finding before you fix it.** The confidence is that the fault is
real. S1 to S111 are settled.

**Read:** each code change from `f46c919b0c` to `7f810b7cdd` (2026-12-26), without tests and data.
Most of it was refactoring. The reviewers compared old and new code case by case and found no
behaviour that changed by accident in the abilities, the typed verbs, evade and blink, the
strikes, the shutter, the map load, the boss records or the flight. The faults of the flat
menus are settled ([the rules](engine/flat-menu-polish.md)).

Also read, for the first time and as whole files: the swept casts (`material_cast`), the rigged
actors, Mary-O with its modules, and most of `ambition_sprite_sheet`. The casts and the rigged
actors gave no finding.

No finding is open.

## Weak points, not findings

- **35%:** `boss.at_rest`, `boss.past_first_phase` and `boss.engaged`
  (`ambition_boss_encounter/src/conditions.rs`) have no per-room form, so a wall in one live copy of an
  arena follows the fight in another copy.
- **30%:** `ask_door_lock_conditions` (`rooms/door_lock.rs`) asks with `room: None` and keeps one
  answer for all live copies of a room.
- **25%:** a body that skids off a fast train and steps on the next car before it slows can move at
  up to twice the train's speed for a moment (`support_frame::settle`).
- **25%:** a revived boss counts its summons from zero again. If a minion of the ended fight is still
  there, two minions have one name, and the picture is kept by name.
- **35%, needs two games in one session:** `sync_grown_form`, `the_sky_has_a_top` and the level clock of
  Mary-O select each player, also one in a room of another game.
- **30%:** `deforming_segment_cast` can end after 256 steps with no hit, on a fast slide along a bending
  chain. The next tick then finds the overlap.
