# Static code review: open findings

**Status:** open. Delete a finding when it is settled, and delete the page when none is left.

**Method: static only,** except where a finding says that it was run. Nothing was built and
no game was run. **Confirm a finding before you fix it.** The confidence is that the fault is
real. S1 to S103 are settled.

**Read:** each code change from `f46c919b0c` to `7f810b7cdd` (2026-12-26), without tests and data.
Most of it was refactoring. The reviewers compared old and new code case by case and found no
behaviour that changed by accident in the abilities, the typed verbs, evade and blink, the
strikes, the shutter, the map load, the boss records or the flight. The faults of the flat
menus have [their own plan](engine/flat-menu-polish.md).

| ID | Severity | Confidence | Finding |
|---|---|---:|---|
| S104 | medium | 88% | A stunned body can still use most held items |
| S105 | low | 85% | A broken space rock leaves pieces in only one of two live spaces |
| S106 | low (tool) | 97% | `entity check` counts scenery as an obstacle |

## S104. A stunned body can still use most held items

**Medium, 88%.** `crates/ambition_abilities/src/extension.rs` (`wielders_bound_to`) and
`crates/ambition_abilities/src/thrown/puppy_slug_gun.rs` (`fire_puppy_slug_gun_system`).

- **What goes wrong:** a player is hit while they hold the grapple, mark and recall, the beam,
  the dive item or the puppy slug gun. In the stun they press Attack, or Blink for the recall.
  The item acts, so the player recalls out of a stun that refuses their moves.
- **Why:** a lock strips only the movement input, so a system that reads a press must ask
  `ActionLocks`. Four systems ask: pickup, throw, the plain ranged item and the portal gun.
  These two read `melee_pressed()` directly. `Wielder` has no field for a lock, so a module
  can not refuse either. S95 was the same fault, and its fix (`9842e6e665`) covered those four.
- **Fix:** ask `ActionLocks` in both. In `wielders_bound_to`, a locked body has
  `pressed: false` and an idle alternate, and stays in the list so that `on_idle` runs. Look at
  `queue_technique_uses` too: a release must still reach a held technique.
- **Confirm:** a driven body with `mark_recall`, a mark set and `recoil_lock_timer: 0.2`. Press
  Blink for one tick. The body must not move to the mark.

## S105. A broken space rock leaves pieces in only one of two live spaces

**Low, 85%.** `game/ambition_content/src/sky/rocks.rs` (`leave_the_pieces`).

- **What goes wrong:** in a hosted world one player flies in `sky/space` and another in
  `sky/space_science`. Each breaks a large rock. One rock comes apart, and the other is just gone.
  Its pieces come later, all at once, if the first space closes.
- **Why:** `rooms.iter().find(..)` takes the first live space and skips the rocks of the others.
  There was one space until `38c6efd09e`.
- **Fix:** go over each live space, with `names` kept for each room.
- **Confirm:** two live rooms, one for each space, and one large broken rock in each. Both have
  two pieces after a tick.

## S106. `entity check` counts scenery as an obstacle

**Low (tool), 97%.** `tools/ambition_ldtk_tools/ambition_ldtk_tools/edit/check.py`. The answers
were computed with the tool's own functions.

- **What goes wrong:** the shared `load_project` attaches the `SceneryCard` rows since
  `5a202d94fc`, and the check has no filter for them. Of 431 doors and start points in the fantasy,
  math and museum worlds, 172 are now "blocked" by scenery alone. `entity query` lists the cards too.
- **Fix:** skip `SceneryCard` unless `--against` or `--identifier` asks for it.
- **Also:** a `Prop` blocks 219 of the same 431 places, and did so before. A prop is a picture for
  most purposes, so the default answer of this tool is "blocked" nearly everywhere. Consider the
  same rule for a prop with no collision.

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
