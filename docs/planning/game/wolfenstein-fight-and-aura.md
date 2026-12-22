# The Wolfenstein fight and the shared aura: handoff

**State:** OPEN. Written 2026-12-22 for the agent that owns the ignition
(fire) work, who takes over both parts. Nothing here is started in code.
The agent that wrote this page is not working on it.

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

## Order of work

1. **F1 + F2 + F5:** the chase on a route, its camera, and the test that
   plays it. Jon can then play a chase that works.
2. **F3:** the chase's beats.
3. **F4:** the man's phase.
4. **A1 to A3:** the aura, when the ignition work it extends has landed.

Speeds and distances on this page are first values, for tuning in play.

## Part 1: the fight

### Where it is

| Thing | Place |
|---|---|
| The man's conductor | `game/ambition_content_modules/src/wolfenstein.rs` |
| The head's conductor, and its run | `game/ambition_content_modules/src/inugami.rs`, `inugami/chase.rs` |
| Morinu | `game/ambition_content_modules/src/morinu.rs` |
| Which move, when (tell, strike, rest) | `game/ambition_content/assets/data/boss_profiles.ron`, the `wolf_*` and `inu_*` patterns |
| The room | `castle_godwin_throne`, 10480 x 2688, in `evil.ldtk`; its source is `game/ambition_map_assets/ambition_content/generators/castle_godwin/make_specs.py`. A copy, `hall_wolfenstein_arena`, is in `hall_of_bosses.ldtk`: change both |
| Camera zones | that room's `CameraZone`s; types in `crates/ambition_platformer2d_world/src/rooms/camera.rs` |
| A run of the whole fight | `cargo run -p ambition_app --example inugami_e2e -- --every 30` (headless), or `AMBITION_AUTOPLAY=wolfenstein` in the window |

The room's route: the arena is in the middle (x 6000 to 7920). He crashes
the gate at x 7904, you run east, fall the shaft (x 9840 to 10480), run west
along the passage, and end in the final hall (x 0 to 1600).

### Causes

Read from the code. The [baseline](#baseline) run confirms the first two.

| Report | Cause |
|---|---|
| Rubber band | `chase::Pursuit::advance` sets the head's speed to the player's pace plus a correction toward `RUN_GAP` (220 px). Run well or badly and the distance is the same, so nothing the player does matters. After a bite it can also come to rest ON a player who stands still |
| No danger, then an unfair one | It stops at its gap and body contact does nothing, so a player who stands still is not caught. The one bite, every second beat of 2.4 s, hits with the whole head box, about 465 x 560 px in a passage that it fills |
| Camera | Nothing frames the head: no module asks for `FrameAlongside` here. Each zone has a fixed offset of 220 px toward the head. At the 800 x 450 view and zoom 1.6 the runner sees about 420 px ahead and 860 px behind, under a second of warning |
| Stuck, then no collision | It was a free body steered at the player through a built level, and any such steering fails at a sill or a shaft. `BossIntangible` made it a ghost in the run, which took its weight |
| Too fast (the man) | The bound crosses up to 560 px to the wall in 0.40 s, starting near 2800 px/s. The lunge peaks near 1240 px/s, and 1480 enraged. Both are eased curves with no gravity, so they read as slides |
| No check | The fight's app tests were removed in `77fecbe6fd` (2026-12-04). `inugami_e2e` is run by hand, and it checks sequence and stalls, not feel, distance or camera |

### F1. The chase runs on a route, at its own pace

- The head follows a path authored in the room (points through the gate, the
  shaft and the passage), never the player.
- Each stretch has its own speed, a little under a clean run. A mistake
  costs distance and a good line wins it back. The distance is the danger,
  and the player can see it.
- If it falls out of view behind, it comes up to the edge of the picture and
  no nearer.
- On a path it can not stick, so it needs no ghost. What stands on its route
  breaks as it goes through.
- The jaws hurt and throw the player forward. The rest of the head does not
  hurt. A player who stops is caught.
- Keep: it never teleports into the final hall, and it arrives there by
  flight (Jon, 2026-10-22).

### F2. A camera made for the run

- The runner stands a third from the trailing edge. The way ahead has the
  other two thirds, and the head's muzzle holds at the edge behind.
- It turns with the route (right, down, left) in one blend at each corner. It
  does not change with where the player steps.
- Look first at what a zone can already state (`CameraComposition`:
  `target_x`, `target_y`, `tracking`, `selection`, `blend_width`) and at
  `FrameAlongside`, before any new camera code.
- The camera never drives the head's motion.

### F3. The chase's beats

One idea each, taught before it is tested:

1. **The break-out.** The ward kindles, it howls, the gate goes down. It
   draws back, the camera shows the way, and the player has a clear head
   start.
2. **The gallery, right.** Only running and one jump. The player learns its
   speed.
3. **The shaft.** A fall between ledges, with the jaws above.
4. **The passage, left.** Lightning marks land ahead in a steady rhythm; then
   floor that falls after a step; then both together, once.
5. **The last stretch.** It gains on the player whatever they do. The hall
   opens as the jaws close behind.
6. **Morinu's spell.** Quiet. The ward breaks, it shrinks, and the fight goes
   on.

A death in the run starts the run again at the break-out, not the fight.
How a retry can start there was not checked.

### F4. The man's phase: weight

- A leap has a crouch, an arc under gravity with a readable top, and a
  landing that holds him.
- No strike crosses the floor faster than about 900 px/s. The bound shows its
  wall before he goes.
- Each move keeps one clear answer (step back, jump, dash through) and a
  window after it.
- Write the phase as beats: teach each move alone, pair two, then vary the
  pairs after the transition. Enrage changes the pairs, not the warning time.
- Keep what he says works: the slab intro, the poses, the galvanize and its
  long punish window. See [enemy patterns](enemy-patterns.md) for the cycle
  each move should read in.

### F5. A test that plays it

One app test runs the route with a clean runner, who arrives; a runner who
makes two mistakes, who arrives hurt; and one who stops, who is caught. It
asserts on each tick that the head is on its path and that the camera shows
the way ahead. The removed tests are a start:
`git show 77fecbe6fd^:game/ambition_app/tests/dev_checks/inugami_fight.rs`
has the chase route and a camera check without a whip.

**Part 1 is done when** the test passes, each beat is filmed at the player's
camera, and Jon has played it.

## Part 2: the shared aura

### The look to match

The Inugami's chase draws the row `ward_ring_green` (sprite renderer,
`targets/characters/wolfenstein_inugami.py`): a green flame with rising
tongues behind the head, bolts that crackle over and behind it, and the
ward's spirits turning round it. `presentation/inugami_field.rs` adds a red
ripple (`SpiritAura`). It is authored as layers on their own clock, over
whatever row the head is in, and that part is right.

Its two limits are the work:

- The flame is fitted to an ellipse about the head at rest, not to the drawn
  outline.
- The game draws one layer over a row at a time
  (`RiggedSpriteAsset::layer_over`), so the ward and the lightning were baked
  into one combined row.

### A1. Which parts are the body

An aura follows the body. A sword, a wing, a prop or an effect in the art
does not carry it.

- Published part tables name their tracks: 821 of 939 catalog sheets have
  named tracks (measured 2026-12-22). `mary_o_v2_cosmic` has `body`, `crown`
  and `far_wing`; `player_robot_v3` has `blade` beside its limbs.
- `TrackRoles` in `crates/ambition_sprite_sheet/src/character/rigged.rs`
  already reads some roles from track names (head, hip, lower body,
  expression, layer anchor, behind). Add the ones that are missing: body,
  worn, held, wing, effect.
- Where a name does not tell, the character's own authoring states the role.
- The 112 sheets with no parts keep their whole outline.

### A2. The boundary

- One mask for each drawn frame, of the body tracks alone, in the pose on
  screen.
- Ignition already samples a composed frame or one named track
  (`IgnitionRegions`, `rendering/ignition.rs`). Extend that road to "the body
  tracks"; do not make a second one. Fire should then leave a held sword
  alone too.
- It is a view of the drawn art. It changes no collision, hurtbox or physics.
  Portals, mirroring and low tiers read the same mask.

### A3. The layers, and the Inugami on them

- A profile names layers that read the boundary: authored sprites behind and
  before the body, fire, lightning, a content shader, the screen ripple. Any
  number draw together, each on its own clock. A form or a boss state names
  its profile.
- A layer that hugs the outline takes the mask. One that rises or orbits
  takes points on it.
- Rebuild the Inugami's chase on it: the flame on his drawn outline, with the
  bolts and the spirits as layers of their own, and no combined row.

**Part 2 is done when** he looks at least as good as today, on film beside
the old look, with shaders on and off. No other character starts before
that. Next after him: Wolfenstein the man, whose lightning crawls on a box
round him today (`aura_of` in `wolfenstein.rs`), and Eternal Cosmic Mary-O,
whose wings must stay clear.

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
- Ask Jon to play the chase after step 1. Feel is his call.

## Baseline

`inugami_e2e -- --every 30`, 2026-12-22, debug build. It passed: all 19
steps in 79.8 s. The robot FLIES this route at a steady 760 px/s with endless
health, so this measures the head, not how a player on foot does.

| Step | Time |
|---|---|
| Wolfenstein wakes, falls | 11.8 s, 27.3 s |
| The head fights in its first form | 38.8 s to 39.7 s (the assist hurries it) |
| Ward kindles, crash, hunt begins | 39.7 s, 41.4 s, 42.1 s |
| It comes into the final hall | 69.8 s: 27.7 s of chase |
| Morinu comes, ward breaks, last blow | 70.9 s, 72.2 s, 76.2 s |

What the samples show, every half second:

- **The rubber band is exact.** From 56 s to 68.5 s the head's face is 220 px
  behind the robot in 22 of 26 samples, at the robot's own speed. The other
  four are 224, 235, 302 and 349 px.
- **It sits on a player who stands still.** The robot waited in the arena
  from 42.5 s to 52.5 s. After its first bite the 469 x 560 head stopped with
  its middle 65 px from the robot's, over it, and stayed until the next bite
  moved it: about 7 s in all. `advance` closes a gap and never opens one, so
  a bite that lands past the gap leaves it there.
- It never stalled in the chase.
