# The Wolfenstein fight and the shared aura

**State:** both are in the game for the Inugami. Open: the next customers of the aura. [Bosses](bosses.md) has the
identity of the fight. [Actor power presentation](../engine/actor-power-presentation.md) has the rules of the aura.

**What Jon wants:** a polished, high quality metroidvania boss fight from the slab to the last blow, and auras that
are expressive and made for their character.

## What Jon said (2026-12-22)

On the chase:

> "the camera is all off, he rubber bands too close to you, it's just not a
> fun experience gameplay wise. We even took off the collision on the head
> because we couldn't get the inugami to not get stuck on walls [...] it's
> just overall a sloppy fight. The beats aren't well defined."

On the man's phase:

> "while much better coreographed, still has issues with him jumping around
> too fast and not really producing a polished high quality metroidvania
> boss fight."

On auras:

> "an aura system that could like accept the boundaries of a body, which
> might not include every prop on the body [...] if we know where the body
> is, then we can author custom aura sprites. We can do custom aura shaders.
> The fire system probably works very similarly to it."

He rejected a soft gold glow behind the robot as "bland and blah". He named
Fia, Emmy Ethereal, Eternal Cosmic Mary-O and the Inugami's green chase aura
as good.

On his face in the chase (2026-12-26): "Wolfenstein doesn't get far enough on screen for you to actually see him at all."

## Part 1: the fight

### Where it is

| Thing | Place |
|---|---|
| The man's conductor | `game/ambition_content_modules/src/wolfenstein.rs` |
| The head's conductor, and its run | `game/ambition_content_modules/src/inugami.rs`, `inugami/chase.rs` |
| Morinu | `game/ambition_content_modules/src/morinu.rs` |
| Which move, when (tell, strike, rest) | `game/ambition_content/assets/data/boss_profiles.ron`, the `wolf_*` and `inu_*` patterns |
| The room | `castle_godwin_throne`, 10480 x 2688, in `evil.ldtk`; its course (collision, platforms, pits, boards, cameras, the head's route, what stands on the floor) is laid by `game/ambition_map_assets/ambition_content/generators/castle_godwin/throne_course.py`, in this room and in its copy `hall_wolfenstein_arena` of `hall_of_bosses.ldtk` |
| Camera zones | that room's `CameraZone`s; types in `crates/ambition_platformer2d_world/src/rooms/camera.rs` |
| A run of the whole fight | `cargo run -p ambition_app --example inugami_e2e -- --every 30` (headless), or `AMBITION_AUTOPLAY=wolfenstein` in the window |

The room's route: the arena is in the middle and one picture wide (x 6032 to
7248). He crashes the gate at x 7248, you run east, fall the shaft (x 9840 to 10480), run west
along the passage, and end in the final hall (x 0 to 1600).

### Rules of the chase

- Only the jaws and the lightning hurt. A bite throws the player on along the way, and the head rests after it.
- The head is a ghost in the run (`BossIntangible`), because it does not fit under each step of the vault. A box
  at its middle breaks the breakables.
- The view shows more ahead than behind, and the front of his face is in it. Do not frame the head with
  `frame_the_pursuit` in the run: that takes the way ahead away. Do not make `FAR` much smaller: he then sticks too
  close to the runner.
- Platforms float: nothing has to hold them up (Jon, 2026-12-22).
- A death from the hunt on starts the next try at the break-out. A practice room commits no checkpoint.
- The man has one move at a time in phase 1, and pairs after it with a breath inside and a window after. A leap
  lands on the same beat from any distance. The warnings are as long in each phase.
- A mark of an attack is light, with no outline and no meter (`attack_mark`). Jon, 2026-12-23: the orange boxes
  looked like debug views. A leap shows only where it lands, and the jaws have no mark.

### The beats of the chase

One idea each, taught before it is tested:

1. **The break-out.** The ward kindles, it howls, the gate goes down, and the
   player has a clear head start.
2. **The gallery, right.** A pit to jump, a wide pit with one floating stone,
   a block, a wall with a step before it, and a last wide pit.
3. **The shaft.** Two boards to drop from, the first to the right and the
   second to the left, which is the way on. The head breaks them.
4. **The passage, left.** Lightning marks ahead on a beat of 1.5 s, over a wide
   pit with one stone; the broken bridge, up and down over a long pit, with no
   lightning; boards that fall under a player who stops, with the marks where
   the runner will be (ease off, or dash through); a wall with a step, alone;
   then the far marks again over two pits.
5. **The last stretch.** The stair down. No lightning. It gains on the player,
   and its jaws close as it comes into the hall.
6. **Morinu's spell.** Quiet, as before.

Platforms float: nothing has to hold them up (Jon, 2026-12-22). A pit has a
live rail in it, so a fall costs a hit and the climb out, and not the chase.
`check()` in `throne_course.py` refuses a gap over 112 px or a rise over 80 px
(a running jump carries 150 and rises 88).

The tests are `dev_checks::the_inugami_chase` and `dev_checks::the_wolfs_leaps`. Run them after a change of speed.

## Part 2: the shared aura

### How it works

- **The body.** `TrackKind` and `TrackRoles` in
  `crates/ambition_sprite_sheet/src/character/rigged.rs` read from a track's
  name if it is of the body, worn, held, a wing or an effect. A sheet with no
  parts keeps its whole outline.
- **The boundary.** `rendering/actors/rigged/outline.rs` draws the body and
  its clothes, in the pose on screen, in a cell of their own while something
  reads it. Fire reads it. It is a view: it changes no hurtbox or physics.
- **The layers.** A drawn-row request names one of three layer slots, each on
  its own clock (`DrawnPart::Layer`).
- **The Inugami.** His flame and bolts (`ssj2_green`) are one layer and his
  ward's spirits (`ward_ring`) are the next. The flame rises off the measured
  edge of his drawn head (`_aura_roots` in the renderer's
  `wolfenstein_inugami.py`). The edge is measured when the sheet is built, so
  it does not read the live mask. `presentation/inugami_field.rs` adds the red
  ripple. With shaders off only the ripple goes.

There is no profile in data that names the layers of a form. His conductor
names them (`Worn` in `inugami.rs`). Add a profile when a second character
needs the same list.

**Part 2 is done when** he looks at least as good as before, on film beside
the old look, with shaders on and off. Met on 2026-12-24: the old flame was
thin spikes on an ellipse, and the new one is full and goes round his outline,
at Medium and at Potato (shaders off).

### Rules for any aura

- It is made for its character. The shared part is the boundary and the
  layers, never one look tinted for everyone.
- Authored art comes first; a shader or live layer adds to it and never
  replaces it (Jon, on Fia, 2026-12-17). It must look good with shaders off.
- No drop shadows, and no room-wide loss of colour.

## Working notes

- `capture_scene` films any room (`--help`). Films play animation about four
  times too fast, so judge what moves, not how fast. Measure speeds from the
  simulation.
- The room is generated and also edited by hand: read
  [LDtk authoring](../engine/ldtk-authoring-and-world-tools.md) before
  changing it.
- `wolf_*` moves are also used by `movesets/evil_spectral_wolf.ron`.
- Film the whole fight with `AMBITION_AUTOPLAY=wolfenstein` on `capture_scene
  castle_godwin_throne player`. `AMBITION_QUALITY_PROFILE=potato` turns the
  screen shaders off.

## Open

- **Wolfenstein the man.** His lightning crawls on a box round him (`aura_of` in `wolfenstein.rs`), and not on his
  outline.
- **Eternal Cosmic Mary-O.** Her wings must stay clear.
