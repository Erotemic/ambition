# The Wolfenstein fight and the shared aura: handoff

**State:** BUILT, both parts, for the Inugami. Each beat was filmed at the
player's camera on 2026-12-24. Open: [his face is off the picture in the
chase](#f8-his-face-is-off-the-picture-in-the-chase-open), and the next customers of the aura ([below](#next-customers)).

**What Jon wants:** a polished, high quality metroidvania boss fight from
the slab to the last blow, and auras that are expressive and made for their
character. Inugami Wolfenstein is the first customer of both, because he is
in the game now.

This page owns the work. [Bosses](bosses.md) holds the fight's identity,
history and art rows; [actor power presentation](../engine/actor-power-presentation.md)
holds the aura's rules for later characters.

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

Speeds and distances on this page are first values, for tuning in play.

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

### F1 and F2: built

- The route is the room's `KinematicPath` with the id `wolfenstein_inugami`
  (`BossConduct::route`). `ROUTE` of `throne_course.py` states its points.
  `make_specs.py` skips the rooms, because LDtk owns them: the course script
  writes only what it names, and an edit in LDtk of anything else stays.
- The paces, the head start and the bite's rest are the constants of
  `inugami/chase.rs`, against a run of 270 px/s on foot. The head comes up to
  370 px behind and no nearer, and past that only by its own pace.
- Only the jaws and the lightning hurt. A bite throws the player on along the
  way, and the head rests after it.
- The head is still a ghost in the run (`BossIntangible`): at 560 px tall it
  does not fit under each step of the vault. A box at its middle breaks the
  breakables it goes through.
- The camera zones of the chase show 909 x 512 (zoom 1.6 of the default view,
  568 x 320): about 670 px ahead and 240 behind.
  `frame_the_pursuit` also held the head in the view on the run, which took
  the way ahead away. It stops at the run now.
- The arena is one picture, wall to wall (`ARENA_ZOOM`), which holds still
  until you run through the gate. The final hall has the same zoom.
- The hall behind it all is three repeated `SceneryCard`s (`HALL` in
  `throne_course.py`). While he sleeps, `boss_stage.rs` dims the room.

### F3. The chase's beats: built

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
(a running jump carries 150 and rises 88). In `dev_checks::the_inugami_chase` a clean run
on foot takes 47 s with no bite; a run with two stops of 3 s takes 56 s and
five bites.

Which stretch has lightning is `chase::lightning`, by the distance to the end
of the route. The boards are `BreakablePlatform`s with the look
`unstable_ledge_timber`, in both rooms.

A death from the hunt on starts the next try at the break-out. The encounter
states it (`retry_from_transition`): its first transition commits a checkpoint
with the man's defeat, and a head built after that wakes in its transition. A
death in the final hall also goes back to the break-out. A practice room
commits no checkpoint, so the Hall's copy starts from the slab.

### F4. The man's phase: weight: built

- Each leap is a `Leap` (`wolfenstein.rs`): level across at 800 px/s and down
  under one gravity. The crouch before the lunge, and the hold on the wall in
  the bound, are what is left of the strike, so he lands on the same beat from
  any distance. The stab's step has the same top speed.
- He holds the lunge's landing for 0.7 s. The bound throws dust off the place
  he goes to while he tells it.
- Phase 1 has one move at a time. From the transition on the moves come in
  pairs, with a breath inside a pair and a window after it. Enrage has other
  pairs. The warnings are as long in each phase.
- The slab intro, the poses and the galvanize with its window did not change.
- A hit that froze the clock in a tell started the tell again, for every
  scripted boss (`trigger_boss_attack_moves` read a frozen tick as a windup
  given up). It does not now.

`dev_checks::the_wolfs_leaps` in `app_it` fights him for 30 s in each phase: his top speed
is 800 px/s, he leaps, and each tell ends in its strike.

### F5. The test that plays it: built

`dev_checks::the_inugami_chase` in `app_it` runs the castle's route on foot three times:
a clean runner (42.5 s, no bite), one who stands still for 3 s two times
(48.9 s, hurt three times), and one who stops (caught each 1.7 s). Each tick it asserts
that the head is on its route and that the view shows more ahead than behind.
A fourth test dies in the hunt and hunts again from the break-out.

### F6. What each attack is about to hit: built

`game/ambition_content_modules/src/danger.rs` asks for it for the man and the
head, from the volumes the moves hit with. It is the engine's `attack_mark`,
which every boss shares: light, with no outline and no meter (Jon, 2026-12-23:
the orange boxes looked like debug views). It wells up from the floor where a
blow lands, lies along a sweep or a beam, and stands as a halo round a circle.
Each boss has its own color; theirs is ember.

- An aim that follows you (the lunge, the stab, the lash, the head's bite)
  moves its light with you until the strike holds it. The lash draws in to a
  line as its aim holds.
- A leap shows only where it lands, and the chase shows no mark for the jaws:
  the body is its own warning.
- The bolts that hurt are drawn with `true_strike`, which stays in the band
  they hit.
- The man's current goes out in each window, and his bolts sputter: hit him
  now.

### F7. Morinu's words at the finish: built

You are close on the head at its finish, so she comes clear of it and of you
(`sealer_x` in `inugami.rs`). She stood on you both before, and a label over
your body is dimmed: her "Strike now!" could not be read.

### F8. His face is off the picture in the chase: open

Jon (2026-12-26): "Wolfenstein doesn't get far enough on screen for you to actually see him at all. Maybe the blue ghosts around him are too much
there."

He is right on both. From the source; not run. Confidence 90%.

- **The camera shows 240 px behind the runner, and the face can be 370 px behind** (`FAR`). It sets off only when the runner is 260 px away
  (`HEAD_START`), and a clean run (270 px/s) opens the distance to its pace (250). So in a clean run his face is about 130 px outside the picture. In the shaft
  it is worse: the view shows about 100 px above the runner.
- **The spirits' ring is much wider than his head.** The ring is 104 frame pixels each way (`SPIRIT_RING`), and the half width of his head is 46. At his chase height
  (560 px) his face is about 235 px from his middle, and the spirits go to about 585, which is 350 px past his face. Each is about 100 px across. So
  the picture has blue spirits and no wolf, and in the final hall the near ones cross his face.

**Step 1: show him.** In `throne_course.py`, for the castle and the copy in the Hall of Bosses (all tune):

| | Now | Change to |
|---|---|---|
| Zoom of the east, run and drop zones | 1.6 (909 x 512) | `ARENA_ZOOM`, 2.15 (1221 x 688), as the arena and the final hall have |
| `target_offset_x`, east and run | 213 and -213 | 130 and -130: 740 px ahead, 480 behind |
| `target_offset_y`, drop | 160 | 0: 344 px above |
| `FAR` (`chase.rs`) | 370 | 340 across, and a new `FAR_DOWN` of 240 for the shaft |
| `HEAD_START` | 260 | 240 |

At least 100 px of his face is then always in the picture. The way ahead is longer than now, so the lightning marks (340 and 250 px ahead) stay in view. Do not make
`FAR` much smaller: Jon said on 2026-12-22 that he "rubber bands too close", and a runner who stops has only `FAR` / 250 seconds. Do not frame the head
with `frame_the_pursuit` in the run: that took the way ahead away.

**Step 2: a smaller ring.** In `wolfenstein_inugami.py` (sprite renderer) set `SPIRIT_RING` to (60, 30). Move the centre 14 frame pixels toward the neck and
14 down, so that the near half passes under his jaw and not over his eyes. Make each spirit about 6 frame pixels, not 9 to 11, with a weaker outer
glow. Keep four, and keep `SPIRIT_TURN_S`: the fight's clock uses it. The three ring rows read the same constants, so no row jumps to the next. The spirits must still
read as the reason that he cannot be hurt. Publish the sheet.

**Done when** `dev_checks::the_inugami_chase` also asserts, on the clean run and after the first 2 s of each stretch, that the front 100 px of his head is inside the view;
its other assertions still pass (more ahead than behind, no bite on a clean run); and the chase is filmed at the player's camera, east, down and west. His eyes and
jaws must be readable in each film.

**Part 1 is done when** the test passes and each beat is filmed at the player's
camera. Met on 2026-12-24.

## Part 2: the shared aura

### What is built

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

### Next customers

- Wolfenstein the man: his lightning crawls on a box round him (`aura_of` in
  `wolfenstein.rs`), and not on his outline.
- Eternal Cosmic Mary-O: her wings must stay clear.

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
