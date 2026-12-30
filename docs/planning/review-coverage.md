# Review coverage

Which code a reviewer has opened, so that the next review can start with the rest.

**How to read it:** "never opened" is a fact. "Opened" is weak: it can be one part of
a file. A review of a diff opens a file and reads only what changed. The counts leave
out tests, data, shaders in the submodules and generated files.

**How to keep it:** After a review, change the rows that you read and the commit
below. There is no check for this page, and it does not need one.

**State at `7242e2fb1f`, 2026-12-27:** 1,142,000 lines of code, of which about 139,000
in 487 files were never opened in the reviews of December 2026 (235,000 the day before).

| Area | Never opened | What is unread |
|---|---:|---|
| `scripts/measure` | 23,200 | one-time measuring tools |
| `tools/experimental` | 17,900 | all of it |
| `game/ambition_app_tools` | 15,600 | the combat measuring programs |
| `tools/ambition_editor` | 10,200 | `asset_index`, some web pages |
| `tools/ambition_ldtk_tools` | 7,500 | `specs`, `room_support`, pictures |
| `game/ambition_demo_smash_app` | 7,000 | the ladder and match tools |
| `game/ambition_content` | 5,600 | move tables |
| `scripts/checks` | 5,300 | |
| `crates/ambition_dev_tools` | 4,800 | the censuses and the profilers |
| `tools/ambition_moveset_inspector` | 4,300 | |

Smaller areas are not in the table. The four submodules under `tools/` and `game/` are
not counted.

**Where to look first:** nearly all code that ships was opened, so "never opened" is no longer a good
guide to where a player's fault is. The next pass can read again, in full, what was read one time or as a diff only: the
asset manager, the content schemas and the extension port types were read one time, with few of their
callers. What is left in the table is tools. A fault there costs an agent time, not a player.

**Measured, and not worth a change** (2026-12-26): the hash of the world at a session start
costs 65 ms, and a scan of the session roster at most 0.24 ms in a debug build.

## Leads for the next review

These items have no confirmed fault. Check them when you work on the component.

### Structure

Not faults now. Take one when you work in its file.

- **Room fields that a level can lose** (`crates/ambition_platformer2d_core/src/room_metadata.rs`). `RoomMetadata::is_empty`, `merge` and
  `conflicts` each list the fields by hand, and the lists differ: `merge` leaves out `camera_policy`, `conflicts` leaves out that and
  `view_frame`, and `is_empty` leaves out both and `map_origin`. The camera policy of the second level of an area is lost with no message. No map
  does this now. Take `self` apart with `let Self { .. }` and name every field, so that the compiler finds a field that is left out.
- **Code with no user:** `map_viewpoint_frame`, `visible_cone`, `copy_roll`, `between_for_convention`, `copy_transform_for_convention` and
  `view_point` (`ambition_portal2d/src/view.rs`; only its tests), `next_tab`, `previous_tab` and `set_tab` (`ambition_inventory_ui/src/model.rs`,
  behind an `allow(dead_code)`), `simulation_pass_is_authoritative`, and the shaders `hylbert_haunted_field`, `gram_reaper_fx` and
  `spectral_perturbation_fx` ("NOT YET WIRED").
- **One thing written more than one time:** `WorldItemArtManifest` and `HeldItemArtManifest`; the `MatchInstance` codec (4 times);
  `apply_deadzone` (2); the overlay quad of `deep_dream`, `fsm_sauce` and `optical_camouflage`.
- **Work done two times:** `AabbExt::strict_intersects` does a full separating-axis test and then asks parry the same question.

### Weak points

- **50%, low:** `PlayerLight` for the lantern is one resource. With two live rooms, a player near Cricket lights the other player's room.
- **45%, low:** `PortalDisorientIndicator` follows only the primary body when two players share a screen.
- **30%:** `SongLoad::advance` (`ambition_rhythm/src/loading.rs`) takes the `AudioSource` out of the shared `Assets`. If the music director holds the
  same file, one of them can lose it.
- **20%:** a power field with `beat_seconds` of 0 gives NaN in `lay_out`. It was not checked if the schema refuses 0.

- **55%, only a picture:** a wait at the first station can move the clock to less than 3.7 s before the train leaves (`rejoin_timetable`). A
  locomotive that stands then folds while it already travels, and is no footing for up to 3 s.
- **30%, no room does it yet:** `world.change_train` with `rest` makes a car solid again also when a body is in its box. The shipped
  cars that stand up are one-way, so they are safe. Breakables already have the rule for this
  (`SolidReturn`, `crates/ambition_breakables/src/returning.rs`).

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

From `7242e2fb1f..cdb3cfcced`:

- **85% wrong code, 30% reached:** the beam of a lit item (`ITEM_BEAM`, `item_visuals.rs`) is on the +x side. For a holder with no hand in its art who faces left, the picture is
  mirrored and not turned, so the beam goes behind them.
- **90% wrong code, 25% reached:** `holding_row` answers `item_talk` for each row that starts with `talk_`, also `talk_crouch`, so a crouched talker with an item is drawn standing.
- **90% wrong code, no data yet:** `Published::over` (`look.rs`) does not move the page of a part's mask and drops the look's `paints`. `Published::dressed` does it correctly.
- **55%, authors:** after a good Save the camera draft is the OLD zones until the reload arrives. A drag in that time is then a delta from the old place.
- **45%:** `Phase::Handing.since` of the mayor's hat is in parts of the clock, and the clock is saved once an hour. A load in the middle of it can leave the two face to face for up to a minute.
- **40%:** `Turn::step` hands the hat over when giver and taker are in one ROOM, also from far away.
- **40%:** a body that leads waits only if its brain is `Roam`. A `MeleeBrute` that is sent does not read `look_at` (`roam.rs` is its only reader).
- **35%:** `catch_up` does not ask if a resident is posed or possessed, and can move one to its place of the hour.
- **25%:** the mayor's handing over turns both bodies, also one that a player drives.
