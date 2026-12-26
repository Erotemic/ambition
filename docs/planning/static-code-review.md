# Static code review: open findings

**Status:** open. Delete a finding when it is settled, and delete the page when none is left.

**Method: static only,** except where a finding says that it was run. Nothing was built and
no game was run. **Confirm a finding before you fix it.** The confidence is that the fault is
real. S1 to S103 are settled.

**Read:** each code change from `f46c919b0c` to `7f810b7cdd` (2026-12-26), without tests and data.
Most of it was refactoring. The reviewers compared old and new code case by case and found no
behaviour that changed by accident in the abilities, the typed verbs, evade and blink, the
strikes, the shutter, the map load, the boss records or the flight. The faults of the flat
menus are settled ([the rules](engine/flat-menu-polish.md)).

Also read, for the first time and as whole files: the swept casts (`material_cast`), the rigged
actors, Mary-O with its modules, and most of `ambition_sprite_sheet`. The casts and the rigged
actors gave no finding.

| ID | Severity | Confidence | Finding |
|---|---|---:|---|
| S104 | medium | 88% | A stunned body can still use most held items |
| S107 | medium (artist) | 92% | Mary-O: a pipe moved in the editor keeps its old mouth until a restart |
| S108 | medium (other games) | 86% | A character sheet that a game registers itself does not size its body |
| S105 | low | 85% | A broken space rock leaves pieces in only one of two live spaces |
| S106 | low (tool) | 97% | `entity check` counts scenery as an obstacle |
| S109 | low | 88% | Mary-O: a player destroys a weaker power-up in another live room |
| S110 | low | 78% | Mary-O: one player's course clear refills the clock of the player who stays |
| S111 | low | 82% | Mary-O: fire and lava away from the first player are drawn as spikes |

S109, S110 and S111 need a second Mary-O player. No menu seats one today, but the code and its
tests support it.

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

## S107. Mary-O: a pipe moved in the editor keeps its old mouth until a restart

**Medium (artist), 92%.** `game/ambition_demo_mary_o/src/lib.rs` (`tubes_by_room`,
`warp_pipes_by_room`).

- **What goes wrong:** an artist moves a `MaryOPipe` and reloads the world. The pipe is drawn and
  is solid in the new place, but a press down on it does nothing. A press at the old place, on
  bare ground, still takes Mary-O to the old exit. A new `Warp` pipe does nothing.
- **Why:** both functions read the world one time for the process, in a `LazyLock`. The rooms are
  built from the new file. `warp_through_secret_pipe` has the live `RoomSpec` and uses only its id.
- **Fix:** make the tubes and warps from the live `RoomSpec` (`pipe_tubes` and `warp_pipes` exist),
  and keep them on the room root. This also removes two parses of the whole world.
- **Confirm:** two room specs that differ in the `px` of one pipe. The mouth of the second must be
  at its own block.

## S108. A character sheet that a game registers itself does not size its body

**Medium for a game outside this repo, none for the shipped games, 86%.**
`crates/ambition_sprite_sheet/src/character/catalog_join.rs` (`sprite_body_collision_for_sheet`).

- **What goes wrong:** a game registers a sheet with `register_character_sheet_ron`, and its
  character states a `standing_height`. The art is drawn from the sheet, but the body gets the
  default box. If the library has a sheet with the same key, the body gets the library's box.
- **Why:** the function reads the spec from `authored`, and then `record_for_sheet_key(&content, sheet)?`,
  which knows only the library. `posed_body_geometry`, `fitted_render_size` and
  `standing_world_per_pixel` do not take `authored` at all.
- **Fix:** put the registered sheets into the `SpriteContent` generation, so that there is one
  table. The `authored` argument then goes away from about 20 calls.
- **Confirm:** an `AuthoredSheets` with one record that has a 16x40 body, and a standing height of
  80. The function must answer a height of 80. By the code, it answers `None`.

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

## S109. Mary-O: a player destroys a weaker power-up in another live room

**Low, 88%.** `game/ambition_demo_mary_o/src/powerups.rs` (`refuse_a_weaker_form_pickup`).

- **What goes wrong:** two players are in two live rooms, which share the same coordinates. A tall
  player walks through the place where a wand lies in the *other* room. The wand is gone, and the
  tall player gets coins.
- **Why:** each player is compared with each item, with no room. The engine's own collector
  (`ambition_world_items/src/world_item.rs`) does compare the room, and also picks the winner in a
  fixed order, which this copy does not.
- **Fix:** give `collect_world_items` one question for the game: "does this row do anything for this
  body?" Then delete the copy.
- **Confirm:** a tall player in room A and a wand in room B, at one position. After one tick the
  wand is still there.

## S110. Mary-O: one player's course clear refills the clock of the player who stays

**Low, 78%.** `game/ambition_demo_mary_o/src/lib.rs` (`cycle_level_on_flag_tally`).

- **What goes wrong:** with 40 seconds left, the second player takes the flag and goes to 1-2. The
  first player, still in 1-1, gets a full clock and the "WORLD 1-1" card again.
- **Why:** the branch `else if !departure.is_leaving()` is for a trip that gave no new room, but
  `is_leaving` is also false after a trip that arrived.
- **Fix:** match on `departure.ended()`. After `Arrived`, set the sequence to idle and leave the
  clock. Start a lap only for a trip that stayed.
- **Confirm:** `a_castle_is_its_rooms.rs` seats a second body. Let it finish, and compare
  `time_remaining` before and after.

## S111. Mary-O: fire and lava away from the first player are drawn as spikes

**Low, 82%.** `game/ambition_demo_mary_o/src/scenery.rs` (`dress_fire`).

- **What goes wrong:** the second player is in the castle and the first is not. Each bar of fire is
  a row of spike balls, and each lava pit has spikes over it.
- **Why:** the system takes the room of `ControlledSubject`, one body, and gives up when that room
  has no fire. Its neighbours (`pipe_signs.rs`, `void_look.rs`) work for each live room.
- **Fix:** use the room of each `FeatureVisual`. Better: let the level or the pack state the picture
  of a hazard. Then this scan of all undressed visuals on each frame goes away too.
- **Confirm:** two live rooms with the subject in the one that has no hazard. The other room's
  hazard gets `EntityArt(FireOrb)`.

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
- **70%, small:** `publish_mary_o_readouts` takes the nearest live boss with no test of the room, so the
  gauge can show a boss of another room.
- **60%, small:** the death of a second Mary-O player has no sound (`voice_her_death`).
- **35%, needs two games in one session:** `sync_grown_form`, `the_sky_has_a_top` and the level clock of
  Mary-O select each player, also one in a room of another game.
- **30%:** `deforming_segment_cast` can end after 256 steps with no hit, on a fast slide along a bending
  chain. The next tick then finds the overlap.
