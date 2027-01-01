# Note highway: a 3D rhythm track for Bevy

**State:** the standalone game, the track over the final boss's stage, the tavern and the riff
in a fight are built. Run the game with `./run_game.sh rhythm`.
**Crates:** `bevy_note_highway_core` (no Bevy: charts, tempo, hit windows, held notes, streaks,
the meter), `bevy_note_highway` (the track, as lit 3D meshes), and `game/ambition_rhythm`.
**Customers:** the standalone game, [the final boss](../game/final-boss.md#the-note-highway-2026-12-23),
the tavern, and a move with notes.

## Direction

- Jon, 2026-12-22: *"a new small standalone game we add to the selection screen that does the
  rhythm guitar-hero-style game with some of the music tracks we've been building."*
- Jon, 2026-12-22: *"You could play an instrument in a tavern and have it play guitar hero. I
  would love that."*
- The track must look and feel like a track of that type of game.
- The two engine crates know nothing of Ambition. Another project can build a rhythm game with
  them. They own no camera.
- The highway is 3D geometry in the 2.5D scene. The 2D renderer does not show it. Do not add a
  2D path.
- Do not copy art or code from another game. YARG (LGPL) and FoFiX (GPL) are for the study of
  behavior only.

## Rules

- The drawing does not read the rules of the game. It reads a `HighwayTrack`. A `Highway` has a
  `Run`, which writes its track. A host that owns its notes spawns the track alone. Do not make a
  second drawing.
- The highway is presentation, so it follows the position of the music
  (`MusicPlaybackGroup::position_seconds`) and writes no simulation state.
- When notes are attacks, the simulation owns the beat for rollback, and the music follows it. At
  150 BPM and 60 Hz, one beat is 24 ticks.
- A pause stops all layers of a song together, with a record scratch.
- `HighwayLook` has two note styles. `Prism` is the default and our own. `Classic` is the round
  buttons and flames of the genre.
- Get a chart from the score of the song, and then select notes: a score has too many for some
  parts. Charts and songs are content data.
- On the boss's stage the game camera is head-on, so the track is a ramp. It has its own light.

### In a tavern

`ambition_tables::band` decides, and `ambition_rhythm::tavern` draws and plays. The activity is a
claim on one seat ([minigame activities](minigame-activities.md)). Each song needs a chart and
separate layers, so that the instrument can stop on a miss. A build with no 2.5D view offers no
instrument. A talk reads the result with
`activity.ended song.<band>` and `great`, `good`, `rough` or `left`.

### In a move

A move can have notes that its player can press (`MoveSpec::beats`). The simulation judges them,
and each note names what a press does. Any press plays any lane, and the move does its usual
damage without them. `ambition_riff_track` draws the notes of any such move. A CPU presses them as
well as its execution noise lets it. The sounds follow the music (`ambition_audio::tuned`) when the
track states its tempo and chords.

## Open

- **Touch lanes.** `controls.rs` has keys and pad buttons only.
- **A failed song.** The rock meter has no end state.
- **More songs with guitars.** `argand_overdrive`, `phrygian_furnace`, `shatter_the_iron_sky`,
  `still_life_with_gliders`, `the_halting_problem` and `tritone_decree` have distorted guitars and
  a lead. Before you use one, check that its layers are published from the current score.
- **A song of a guest** with a band in a hosted world does not cross the link.
- An adaptive cue cannot state a score, so the riff on the boss's stage is as authored.
