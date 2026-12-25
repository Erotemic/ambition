# Note highway: a 3D rhythm track for Bevy

**State:** NH1 is playable (2026-12-22) and in review: `crates/bevy_note_highway_core`,
`crates/bevy_note_highway` and `game/ambition_rhythm`. Run it with `./run_game.sh rhythm`.
The board and flame pictures are plain ones that the crate makes. Authored art is open.
**Execution:** [FINAL-BOSS](../game/final-boss.md).
**First customer:** [a standalone game](#the-standalone-game) on the selection screen.
**Second customer:** the Boss's show in [the final boss](../game/final-boss.md#the-note-highway-2026-12-23).
**Third customer:** [a tavern minigame](#the-tavern-minigame).
**Fourth customer:** [a riff in a fight](#a-riff-in-a-fight).

## Direction

- The scrolling track must look and feel like a track from the
  guitar-hero and rock-band type of game.
- The crate must be generic. Another project must be able to build a real
  rhythm game with it.
- Presentation is first. Notes are not attacks in this plan.
- The highway is 3D geometry in the 2.5D scene. The 2D renderer does not
  show it. Do not add a 2D path, or an abstraction for one, in this work.
- The crate does not own a camera. The standalone game supplies the classic
  tilted camera. The fight uses the game camera, and does not add one.

## Crates

Use the same division as `bevy_poker_core` and `bevy_cards`. Neither crate
knows Ambition.

| Crate | Owns |
| --- | --- |
| `bevy_note_highway_core` (no Bevy) | Charts, the tempo map, hit windows, held notes, streaks, the multiplier and the rock meter. |
| `bevy_note_highway` | The track, gems, fret targets, effects and skins, as lit 3D meshes. |

The host supplies the song time, the chart, the skin and the lights.
A **performer** plays the notes. It is one of these:

- input from a player, judged against the hit windows;
- a script that plays each note, and that the host can tell to miss.

The drawing does not read the rules. It reads a `HighwayTrack`: the chart, the
state of each note, the buttons that are down, the colour of the rails and the
quasar power. A `Highway` has a `Run`, and the run writes its track. A host
that owns its notes spawns the track alone. Do not make a second drawing.

## Look

- The track fades in at the far end. Bar lines and beat lines move with it.
- Raised gems, chords, notes without a strum, and held notes with a tail
  that burns while it is held.
- Fret targets go down on a press. A hit makes a flame.
- A missed note becomes grey and continues past the targets.
- The multiplier, the rock meter and the quasar-power state are visible.
- `HighwayLook` has two note styles. `Prism` is the default and our own: cut
  triangular crystals, which fit their targets and break when they are hit. `Classic` is the round buttons and flames of the genre.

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

## The standalone game

Jon, 2026-12-22: *"a new small standalone game we add to the selection screen
that does the rhythm guitar-hero-style game with some of the music tracks
we've been building."*

`game/ambition_cards` is the template: a launcher row and route, with its own
scene and declared songs. The new glue crate is `game/ambition_rhythm`
(a working name). It draws one 3D scene through one camera, with no
platformer scene behind it. This also applies to a device whose platformer
uses the 2D view. Measure it on Android.

The first song is *Make No Mistakes*. These scores also have distorted guitars
and a lead layer apart from the band, so the lead can stop on a miss:

| Song | BPM | Bars |
| --- | --- | --- |
| `argand_overdrive` | 168 | 72 |
| `glider_gun` | 160 | 68 |
| `iron_toccata` | 152 | 76 |
| `phrygian_furnace` | 168 | 84 |
| `shatter_the_iron_sky` | 168 | 52 |
| `still_life_with_gliders` | 144 | 68 |
| `the_halting_problem` | 152 | 72 |
| `tritone_decree` | 140 | 72 |

Two songs need a new render before use (publication read 2026-12-22):
`argand_overdrive` has no separate layers, and the layers of
`shatter_the_iron_sky` are from an older version of its score.

A tool makes a first chart from the note data of the score. A person or an
agent then edits the selection. Keep charts as content data.

## Constraints of the fight's 2.5D view

These apply to NH3, not to the standalone game.

- The game camera is head-on with a 22 degree field of view. A track flat on
  the floor would look too thin. Tilt the track as a ramp, and make its far
  end narrower if the perspective is not sufficient.
- A search of the card view code found no lights (2026-12-22). The highway
  needs lights. Unlit art does not react to them.
- Cast shadows need one more render from the light. Make them a desktop
  quality option.

## Work

1. **NH1, the look.** The standalone game with a launcher row and one song,
   *Make No Mistakes*. The script plays it: track, gems, held notes, hits,
   misses that stop the instrument, and the pause scratch. The maintainer
   judges the feel.
2. **NH2, the game.** PLAYABLE, 2026-12-22: keyboard and gamepad input with no
   strum, four levels made from one chart, a timing setting, a pause and a
   results screen. A song menu with five songs and the best scores. Left:
   touch input, and a failed song.
3. **NH3, the stage.** BUILT 2026-12-23: a ramp over the final
   boss's stage and his practice stage (`ambition_rhythm::final_boss`), on a
   light of its own, in the paint order of the 2.5D scene (`SceneGuest`).
   Left: the maintainer judges it, and the lock of the music to the fight's
   beat.
4. **NH4, the tavern.** BUILT 2026-12-23 at the Hobford inn
   (`ambition_tables::band` decides, `ambition_rhythm::tavern` draws and
   plays). A player takes an instrument while the band plays, and a second
   player can double it. Left: the maintainer judges the feel, and the Western
   saloon's stage.
5. **NH5, a decision.** The notes of the final boss's solo are attacks on the
   stage (see the final boss page). The track over the stage stays
   presentation.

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

- What does a good performance give? Today it is recorded as
  `song.<stage>.great`, `.good` or `.rough`, and nobody speaks about it.
- What does the minigame draw on a device that uses the 2D view? It can own the
  view while the player plays, so one 3D camera can replace the game's camera.
  Measure this on Android before a decision.

## A riff in a fight

BUILT 2026-12-24. A move can have notes that its player can press
(`MoveSpec::beats`). The simulation judges the presses, and each note names
what a press on it does. Any press plays any lane. The move does its usual
damage without them.

`ambition_riff_track` shows the notes of any such move on a `HighwayTrack`.
The track goes into the background, and its near end is the ground that the
move hits. The host app adds `RiffPlugin`. Ambition does; the standalone
Smash game has no fighter with a riff. A CPU presses the notes as well as its execution noise lets it.

The sounds follow the music (`ambition_audio::tuned`). A track can state its
tempo and the chord of each bar (`score` in `music_registry.ron`), and a
provider names the cues that are notes (`tuned` in `sfx_registry.ron`). A note
moves to the nearest pitch in the chord, and a phrase waits for the next
sixteenth. The hits do not wait. The Smash theme has a score. An adaptive cue
cannot state one yet, so the riff on the Boss's stage is as authored.

- The Director's grounded down special, *Guitar Solo*
  (`movesets/director.ron`).
- The held item `toy_guitar`, with the same notes, for any body
  (`MeleeActionSpec::Riff`). It is in the Boss's lobby and on his practice
  stage.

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
