# Note highway: a 3D rhythm track for Bevy

**State:** PLANNED (maintainer direction, 2026-12-22). No code exists.
**Execution:** [FINAL-BOSS](../queue.md#final-boss--the-bossofthegame-on-the-shoulders-of-a-giant).
**First customer:** the Boss's show in [the final boss](../game/final-boss.md#the-note-highway-planned-2026-12-22).
**Second customer:** [a tavern minigame](#the-tavern-minigame).

## Direction

- The scrolling track must look and feel like a track from the
  guitar-hero and rock-band type of game.
- The crate must be generic. Another project must be able to build a real
  rhythm game with it.
- Presentation is first. Notes are not attacks in this plan.
- The highway is 3D geometry in the 2.5D scene. The 2D renderer does not
  show it. Do not add a 2D path, or an abstraction for one, in this work.
- Do not add a camera to the fight. The camera of the host draws the highway.

## Crates

Use the same division as `bevy_poker_core` and `bevy_poker`. Neither crate
knows Ambition.

| Crate | Owns |
| --- | --- |
| `bevy_note_highway_core` (no Bevy) | Charts, the tempo map, hit windows, held notes, streaks, the multiplier and the rock meter. |
| `bevy_note_highway` | The track, gems, fret targets, effects and skins, as lit 3D meshes. |

The host supplies the song time, the chart, the skin and the lights.
A **performer** plays the notes. It is one of these:

- input from a player, judged against the hit windows;
- a script that plays each note, and that the host can tell to miss.

## Look

- The track fades in at the far end. Bar lines and beat lines move with it.
- Raised gems, chords, notes without a strum, and held notes with a tail
  that burns while it is held.
- Fret targets go down on a press. A hit makes a flame.
- A missed note becomes grey and continues past the targets.
- The multiplier, the rock meter and the star-power state are visible.

The textures and gem art are authored assets. Do not copy art or code from
another game.

## Time

In this plan the highway is presentation, so it follows the position of the
music. `MusicPlaybackGroup::position_seconds` supplies that position. The
highway never writes simulation state.

A pause plays a record scratch and stops all layers of the song together. The
end of the pause plays a second scratch and starts them together. The highway
stops and starts with the song.

If notes become attacks, this changes. The simulation must then own the beat
for rollback, and the music must follow it. At 150 BPM and 60 Hz, one beat is
24 ticks.

## Constraints of the 2.5D view

- The game camera is head-on with a 22 degree field of view. A track flat on
  the floor would look too thin. Tilt the track as a ramp, and make its far
  end narrower if the perspective is not sufficient.
- A search of the card view code found no lights (2026-12-22). The highway
  needs lights. Unlit art does not react to them.
- Cast shadows need one more render from the light. Make them a desktop
  quality option.

## Work

1. **NH1, the look.** A standalone demo. The script plays *Make No Mistakes*
   on the lit ramp through a head-on 22 degree camera. First, find a ramp shape
   that looks correct through that camera. Then add gems, held notes, hits,
   misses and the pause scratch. The maintainer judges the feel.
2. **NH2, a player.** The same demo with keyboard or gamepad input.
3. **NH3, the stage.** The highway in the Hall's practice stage. See the final
   boss page.
4. **NH4, the tavern.** The minigame below. It needs NH2, not NH3.
5. **NH5, a decision.** The maintainer decides if notes become attacks.

Get the chart from the score of the song. The score has too many notes for
some parts (the keytar solo has about 5 each second), so the chart is a
selection.

## The tavern minigame

Jon, 2026-12-22: *"You could play an instrument in a tavern and have it play
guitar hero. I would love that."*

A player uses an instrument in a tavern, and plays a song on the highway.
[Minigame activities](minigame-activities.md) owns the contract: the activity
is a claim on one seat, the world continues, the body can be hurt, and a hit
that interrupts it ends the song. Do not add a second contract.

- The songs are the game's own music. Each song needs a chart, and separate
  layers so that the player's instrument can stop on a miss.
- The song time for judged input must include the audio latency of the device.
  Supply a calibration setting.
- A result that changes the world (coins, a flag) is a world operation, as for
  poker.
- Other players can take the other instruments later. The chart has one part
  for each instrument.

Open questions:

- Which tavern and which song are first, and what does a good performance give?
- What does the minigame draw on a device that uses the 2D view? It can own the
  view while the player plays, so one 3D camera can replace the game's camera.
  Measure this on Android before a decision.

## References

Study behavior only. Read the license of a project before you use its code.

- [YARG](https://github.com/YARC-Official/YARG): Unity and C#, listed as
  LGPL-3.0.
- [FoFiX](https://github.com/fofix/fofix): Python, listed as GPL-2.0 or later.
- [Chart formats](https://thenathannator.github.io/GuitarGame_ChartFormats):
  the community description of `.chart` files. An importer is optional.
- [vsrg](https://docs.rs/crate/vsrg/0.3.0): Rust timing and scrolling
  primitives, at an early stage and not tested with Bevy.

A search on 2026-12-22 found no Bevy crate that supplies this highway.
