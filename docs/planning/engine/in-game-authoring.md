# Author in the running game with Shift+F11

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
