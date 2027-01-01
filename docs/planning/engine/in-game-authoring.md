# Author in the running game with F11

Use the room editor to change what an author sees and hears. Keep the
camera, selection and room when the author changes tools. Return to play
at the point of the test. Start with [room layout and scenery](in-game-room-editing.md).
See the [editor recipe](../../recipes/editing-a-room-in-the-game.md) for the controls.

## Common operations

Use the same source operations from the panel, scripts and web editor.
Show the source file and the scope of each change. List other rooms that
use a shared definition before a save. Keep previews local until the author
accepts them. Show the saved revision and the result of the reload separately.
Keep Undo available after a restart. For a test that changes only the session,
show which state the test can restore. Keep the saved game and the authored
source separate.

## Requested tools

| Tool | Author action | Check in play |
| --- | --- | --- |
| Lighting | Place a light. Drag its radius. Set color, strength and shadow options that the renderer supports. | Move behind an obstruction. Compare the light at noon and at night. |
| Atmosphere | Adjust fog, weather, ambient particles, background color and the depth of scenery. Show the room and theme values separately. | Pan to both ends of the room. Check the transition to the next room and the result after a reload. |
| NPC routines | Select a resident. Place named stops, set times and draw the route between stops. Show each destination and any missing link. | Advance the day clock across a shift change. Follow the resident and compare the actual path with the proposed route. |
| Encounter | Place opponents and edit the conditions and groups that start each wave. | Start at the trigger. Restore the test point and repeat the encounter without duplicate actors or rewards. |
| Soundscape | Place an emitter. Show its range. Set the sound, gain and attenuation. Audition it from a chosen listening position. | Cross the range boundary and check the mix with the other sources in the room. Stop the audition on exit. |
| Dialogue | Select a speaker. Edit the lines, choices and branch destinations. Show the conditions for each choice. | Preview a branch with the game's text layout. Keep test choices out of the saved story. |
| Playtest | Set a temporary checkpoint, restore it, rewind, advance time or slow the simulation. Capture the input and trace for a failure. | Repeat an action from the same state. Invalidate checkpoints after an incompatible reload. Keep local time controls out of shared sessions. |

## Implementation and next checks

Use the [room work order](in-game-room-editing.md#resume-the-f11-work)
for the shared writer and the [recipe](../../recipes/editing-a-room-in-the-game.md)
for startup. The table above describes the target. Use this list to
continue the implementation.

- **Lighting and atmosphere** (`1784554ad`, `0ea0ad96d`). Use
  `room_editor/lighting.rs` and `RoomVisualPreview`. Lamp values, tint
  and darkness have a live preview. The room binding stores the haze
  scale. Weather and particle opacity are temporary. A new light, not saved, is
  checked at night and in rain at the High quality. Medium draws no placed
  light, and the panel says so. A lamp that was moved and not saved does not change the next
  room, and the panel names the room that has it (`intro_salt_cavern` to `intro_barrow`). Keep the renderer's beam support.
  It has no per-lamp shadow switch. The ring of a light is a handle, and
  each room value says whether the room or the theme gives it.
- **NPC routines** (`d25ab3792`). The panel edits named places, integer
  hours and shared schedule windows. Lines show local destinations.
  The panel names the room of each place and the stops that no room has
  (`life_places.py`). The steps of the day and the way that the resident
  walked are beside it (`followed.rs`): checked with
  `npc_hobford_bard_mara` at the start of the evening set.
- **Encounters** (`d25ab3792`). The panel places markers and edits
  waves: names, mobs, positions and delays, with copy, remove and drag.
  Conditions of entities have rows with live answers (`room_editor/conditions.rs`). An
  `EncounterTrigger` has no condition of its own. One with no ID opens the waves of the name of its room. A
  checkpoint holds every rollback resource (`resource_snapshot.rs`), so a wave
  that is retried has the same mobs, with no second set (checked in
  `goblin_encounter`).
- **Soundscape** (`24aa4137b`). LDtk SoundSource instances drive spatial
  loops. `room_sounds` stops each loop of a room that no view is in, and runs also when
  the game is left. No map has a SoundSource yet. Check by ear the gain and range of two
  sources, with the pointer listener and the normal one. Check
  the first placement in native LDtk. The writer adds the definition.
- **Dialogue** (`d25ab3792`). Edit Yarn text, choices and jumps. Follow
  a target from `creator_intro`. Conditions and commands are read-only.
  `preview.rs` reads each branch in the game's box with no story writes.
  For all three content tools, use `room_editor/content.rs` and
  `tools/ambition_editor/asset_index/room_content.py`. The source
  resolver currently uses the Ambition pack and sandbox Yarn files.
- **Playtest** (`0ea0ad96d`). Use `room_editor/playtest.rs`. A temporary
  checkpoint and 12 optional snapshots use the simulation rows. The
  fixed-step test moves the player and restores position and tick twice.
  A retry brings an opponent back once, and a reload or another room clears
  the points (`retry_brings_an_opponent_back_and_a_reload_ends_the_point`). A shared
  session has no points. It works under the rollback session that the game keeps for one
  player (`retry_works_under_the_rollback_session_of_the_game`). A trace has the whole input of each
  tick (`GameplayTraceFrame::input`), and `trace_replay` uses it. Disk saves and external effects stay outside Undo.

Run `cargo test -p ambition_app --lib room_editor::playtest` for the
checkpoint. Use the LDtk tool tests in the room plan. Native LDtk and
a graphical session were unavailable during implementation. Run the
visual checks with the medium profile and confirm the profile in the log.
The workspace policy check reported unrelated findings in the content
watcher, entity catalog, furniture and trains on the development branch.
Check the current tree before acting on those findings.

## Extensions for later

- **Connections.** Show the destination room beside the current room. Drag
  the seam, inspect each exit and test both directions. Keep deliberate
  one-way links. See [level connections](../../concepts/level-connections.md).
- **Animation.** Select a body, pause its motion and scrub a clip. Show
  joints, attachment sockets and contact points on the body in the scene.
  Check the opposite view and the transition into the next action.
- **Gameplay tuning.** Inspect a selected actor's movement, combat and physics
  values. Compare a draft with the saved values on the same test input.
  Show which other actors use a definition before changing it.
