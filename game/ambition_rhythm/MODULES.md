# `ambition_rhythm` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_rhythm** — Ambition's rhythm game: a band's song on a [`bevy_note_highway`] track.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`controls`](src/controls.rs) | The verbs of the rhythm game: a lane for each finger, the quasar power, and the fumble. |
| [`deck`](src/deck.rs) | The deck: the song as a record that a hand can stop, turn back and let go. |
| [`final_boss`](src/final_boss.rs) | The note highway over the final boss's stage (`docs/planning/game/final-boss.md`). |
| [`hud`](src/hud.rs) | What the run is worth, beside the track: the multiplier and the score at the left, the crowd at the right, and the song above it. |
| [`loading`](src/loading.rs) | Reading a song's rendered layers onto a tape. |
| [`menu`](src/menu.rs) | The show's menus: the songs, before the song, in its pause, and after it. |
| [`riff`](src/riff.rs) | A riff in a fight: the note track of a move that a player can play along with (`MoveSpec::beats`), in front of the fighter. |
| [`songs`](src/songs.rs) | The songs: `assets/data/songs.ron`, and a chart for each. |
| [`stage`](src/stage.rs) | The stage: the camera, the lights and the stadium behind the track. |
| [`tavern`](src/tavern.rs) | A band's song on a stage in the world, as the players of this machine see and hear it. |

_10 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
