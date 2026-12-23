# Quine, the house band of QED-TV

Quine plays at QED Studios in Eureka from 19:00 to 22:00, after Will Force's
six o'clock news. A quine is a program that prints its own source. The
chalkboard behind the drums has a Python program that does this.

| Member | Plays | Idea |
|---|---|---|
| Freddy | Vocals | A mercury elemental in a short yellow jacket. He does not say his last name. |
| Brian Maybe | Guitar | An astrophysicist who does not commit to an answer. The guitar was a brick fireplace. |
| Roger Tailor Series | Drums | A tailor. Each fill adds a term and fits a little closer. |
| John Beacon | Bass | A stage spotlight for a head, and relativity jokes. |

The drums are Maclaurins: the maker's name and a zero are on the bass drum. The
art has writing, so do not mirror the prop.

The parody is puns and physics. No melody, words or likeness comes from a
real band.

## Parts

- **Schedule.** `npc_lives.ron`: the place `qed_band_stage` and one schedule
  for each player. The [band test](../../../game/ambition_app/tests/eureka_quine_band.rs)
  checks that the four play together and put the instruments down.
- **Stage.** `quine_corner` in the Eureka room generator.
- **Song.** `prints_itself.music.yaml`: one playback layer for each player.
  The game plays the layers of the instruments in use. Freddy's layer is the
  stacked voices and the piano. `dev/compose_prints_itself.py` in the music
  renderer writes the score. The song is also in the rhythm game.
- **Dialogue.** `eureka.yarn`: one node for each member. Will Force
  introduces them.

## Mantelpiece, the EP

Jon, 2026-12-23: *"build a quine album - more inspired by qween than quine. I
don't want to restrict it to make a math joke. I want the songs to sound good.
A short EP maybe. They should also be fun rhythm songs to play."* Prints Itself
is good enough and stays as it is. The name: the guitar was a fireplace.

| Song | Idea |
|---|---|
| Velvet Thunder | Fast rock in A. A riff, a bass that goes down by half steps, a gallop in three parts. |
| Champagne Alibi | A swing in triplets. A sly verse, a bright chorus, a stagy middle with the voices. |
| Nobody Leaves the Floor | A bass groove in E minor, with claps and no voices. |
| Every Light in the House | A slow anthem in D. The last chorus is a step higher. |

`dev/quine_band.py` in the music renderer is the band: the instruments, the mix
and a short notation. Each song has its own `dev/compose_<song>.py`. The songs
are in the rhythm game. The stage at QED Studios plays only Prints Itself.
