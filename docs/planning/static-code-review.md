# Static code review: open findings

**Status:** open. Delete a finding when it is settled, and delete the page when none is left.

**Method: static only,** except where a finding says that it was run. Nothing was built and
no game was run. **Confirm a finding before you fix it.** The confidence is that the fault is
real. S1 to S115 and S117 to S121 are settled.

**Read:** each code change from `7f810b7cdd` to `3dbfde9960` (2026-12-26), about 5,200 added lines, without
tests and most data. No fault was found in the engine half (the trains, the action locks, the parry answers, the route
maps, the day clock control, the session resets, the early build of the schedules), the load of the
world behind the load screen, the flat card material or the profiling scripts. **Not read:** the submodules, the art, and
the people, encounters and shops of the Business dimension.

| ID | Severity | Finding | Confidence |
| --- | --- | --- | --- |
| S116 | medium, author tool | The scenery tool stops on four rooms, and on every command without `--room` | 100%, run |

### S116. The scenery tool stops with an `AttributeError`

**Where:** `_excluded` and `resolve` (`tools/ambition_ldtk_tools/ambition_ldtk_tools/scenery.py`), since `83a976a8d7`.

`resolve` gives each of the `extra_recipes` `{"air": air, **source}`. In a world with no `air` the key is there with the value `None`, so
`row.get("air", {}).get("leave", ())` fails. The rooms are `intro_wake_room`, `hobford_western_falls`, `hobford_east_farm` and `math_takagi_saddle`.
`intro_wake_room` is the first row of the table, so `plan`, `check`, `audit`, `ledges` and `apply` without `--room` stop before the first room. `plan --room
intro_wake_room` was run and fails. No wrong file is written.

**Fix:** `(row.get("air") or {}).get("leave", ())`. **Test:** a row with `extra_recipes` and no `air`, in `test_scenery_air.py`.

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
- **55%, low:** the cursor of the pause menu can be out of sight after a resize or the first touch, and Confirm then acts on a row that
  is not shown (`PauseWindow`, `drive_shell_pause_menu`).
- **70% that it is so, perhaps intended:** in split screen, an outside (`PictureCover`) opens for each view when any player goes in.
- **45%:** health bars, speech bubbles and labels of an actor in a closed car do not ask for `BehindCover`, so they can show through its side.
- **25% that it is reached:** the flags of the Kitchen Arena belong to the world, so two live copies of the room can start and stop each other's contests.
- **20%:** `lower_parry_answers` writes to the attacker with a deferred command. If the attacker is despawned in the same tick, the command can panic.
- **Not a fault, but against the [menu rules](engine/flat-menu-polish.md):** the System list of the inventory still re-centres on each move
  (`system_window_start`).
