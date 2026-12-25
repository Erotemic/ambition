# From the ground to another planet with no cut

**State:** DESIGNED, not started. Each step below is one commit, and each one can be the last.
**Direction:** Jon, 2026-12-24: make the "no man's sky transition" seamless "from
Western surface to space to another planet". Then: "I want to do the thinking here", so that
an agent "can just follow the plan". Before, he accepted a room change at the boundary
"for now" (2026-12-23). This plan replaces that.
**Queue:** [Western, Sky and space](../queues/western.md#sky-and-space), item 18.
**Builds on:** the [space design](../engine/continuous-space-travel-spike.md), which is built:
a sky over each planet, one space, warp and Scout's ship.
**Rule:** another planet is one of **the same dimension** ([item 17](space-by-dimension.md)).
Steps 0 to 5 do not wait for item 17. The little moon is the second planet here.

**Method:** all of this was read in the code at `34bc1313ef`. Nobody built it, flew it or timed it.
Line numbers move: find the named function. A number marked **tune** is a first value to look at
in the frames. The other choices are made; change one only when a test or a frame shows that
it is wrong, and write why here.

## The answer in short

1. **The ship goes through cloud.** The ground and the sky do not agree: the
   sky is 7.93 times smaller, and starts five times higher. We do not make them
   agree. We hide the country in cloud for about one second, and keep the *ship* the same on
   the screen: same size, same place, same speed.
2. **The last picture is held** while the rooms change. It is not covered with black.
3. **Sky and space already agree.** There, the held picture alone is enough.
4. **The ship must stop stopping.** See the next table.

## What a player gets now

From the road to the little moon there are four room changes. At each one:

| | What occurs | Cause | Sure |
|---|---|---|---|
| A | **The ship is stopped dead, and warp falls back to 1.** The pilot keeps their speed, but what they ride "arrives at rest" | `arrive_attachments` in `ambition_mount` uses `TransitVelocity::Zero`. Then `warp()` returns 1.0 for a ship under 200 px/s | 95% |
| B | Black in 180 ms, and back in 260 ms | `RoomTransitionStyle::fade_to_black` is the default, and no game code gives another | 98% |
| C | The ship is held until the next room is ready | `hold_crossing_bodies` | 98% |
| D | The next room is not prepared for a fast ship | `door_is_approached` refuses a body over 450 px/s in a room over 7,680 px. The ship flies at 820 | 90% |
| E | Also when it is slow, the sky is last in the budget of four rooms, so a room with four doors never prepares it | `neighbour_prefetch_set` takes neighbours across a boundary last | 90% |
| F | A hit flash of 0.24 s, a burst of particles, and the sound of a portal | `apply_crossing` in `commit.rs`; `zone_sfx` in `rooms/systems.rs` | 98% |
| G | Ground to sky only: the country in the view grows 32 times, and the ship becomes 4 times smaller | the lowest view of a sky has a zoom of 4 | 98% |
| H | Sky to space only: flight round the planet becomes slower in the picture, by 3.45 times over the Western and 10.8 over the moon | the sky is flat, and its picture is round | 95% |

## Step 0: fly it and write down the numbers

New test file `game/ambition_app/tests/a_flight_to_the_moon_and_back_is_one_flight.rs`. Copy
the steering of `cross` in `the_western_sky_leads_to_space_and_back.rs`. Call and board the
ship with `the_ship_of_the_imagination::board_the_ship`. Start at `frontier_belt`, go to an
`alien_moon_` room, then turn and come back to a `frontier_` room.

On each tick keep `{ tick, room, ship_pos, ship_vel, warp }`. The ship is the mount
of the primary body. For each change of room, print one row: the ticks that the ship did not move
before it, the velocity on the last tick before and the first tick after, and the warp before
and after. Run it once with no change to the code, and put the rows in the commit message.

Then make each step add its own assertion to this file. Run the whole flight also with
`with_sync_test_rollback_settings(4, 10)`: the list of rooms must be the same.

For frames, record the same flight as an `InputStream` and run `capture_scene --input-stream`
with `--at-tick`, `--frames` and `--stride 1` over each boundary. Save a set before step 1.

## Step 1: the ship keeps its speed

Files: `ambition_platformer2d_core/src/movement/authority.rs`,
`ambition_platformer2d_publication/src/transaction.rs`, `ambition_mount/src/lib.rs`.

1. Give `ArrivalMomentum` one function, and use it in `arrive_body_in_room` in place of the `match`:

   ```rust
   /// The velocity that a body with `incoming` arrives with. `None`: at rest.
   pub fn carried(self, incoming: Vec2) -> Option<Vec2>
   ```
2. Give `arrive_attachments` a last parameter `momentum: ArrivalMomentum`. In its loop, replace
   `TransitVelocity::Zero` with the variant that takes an explicit velocity, from
   `momentum.carried(before.vel)`, or `Zero` for `None`. Do the same for the body that
   has kinematics only.
3. `apply_staged_arrival` gives it `arrival.momentum`.

**This is for all mounts, not only the ship.** A horse that is ridden through a side exit is
stopped now too (finding S71 of the
[static review](../static-code-review-2026-12-24.md)). A door still gives `Reset`, so a mount at a door
still arrives at rest. The home of a possessed body also stays at `Reset`.

**Tests:** in `ambition_mount`, a mount moves on with its rider for `Preserve`, turns for
`Turned`, and rests for `Reset`. In the flight: the speed of the ship on the first tick after
each boundary is at least 95% of the last tick before, and the warp does not become less by more
than the limit of the new room asks (`limit` in `warp.rs`: 10 in space, 3 in a sky, 1.6 in a room).

## Step 2: a boundary is not an arrival

1. `room_transition/commit.rs`: add `seamless: bool` to `StagedRoomTransition`. It is
   `continuous || boundary`. `boundary` is true when the intent's `source_zone`, found in the
   departing definition (the code beside `near` does this lookup), has the presentation `Boundary`.
2. In `apply_crossing`, use `seamless` in place of `continuous` for the hit flash and for the burst.
   **Keep `continuous` for the conversation.** A talk still ends at the sky.
3. `rooms/systems.rs`, `zone_sfx`: `None` when the zone's presentation is `Boundary`.

**Tests:** beside the present tests of `continuous`: a boundary gives no flash, no
`RoomArrival` cue and no sound. A plain side exit still gives all three.

## Step 3: the next room is ready

File: `ambition_platformer2d/src/world_flow/room_transition_assets.rs`.

1. Change `speed_through_the_room` to `velocity_through_the_room(body, step) -> Vec2`. It is the
   longer of `body.vel` and `(step.curr - step.prev) * SIM_TICK_HZ`. Its callers take `.length()`.
2. Keep for each player `{ at, velocity, flies }`. `flies` is `BodyFlightState::fly_enabled` of
   the body **or** of its mount (`ActiveRides::mount_of`). Without it, each jump from the
   road prepares a sky.
3. Add:

   ```rust
   /// How long before a boundary its far room is prepared.
   const BOUNDARY_LEAD_S: f32 = 3.0;

   /// A player goes at a boundary to `target`.
   fn goes_at_a_boundary(source, target, players) -> bool
   ```

   For each exit to `target` whose zone is a `Boundary`: `delta = velocity * BOUNDARY_LEAD_S`, and
   `ae::cast::aabb_path_contacts(at + delta, Vec2::splat(64.0), delta, zone.aabb)`. The first argument
   of that function is the **end** of the path. A way up (`zone.aabb.min.y <= 0`) also needs
   `flies`, which is the rule of the crossing itself. A way down does not: a body also falls out of a sky.
4. `door_is_approached` returns true at once when `goes_at_a_boundary` is true. The rest of it stays, so a
   train still prepares nothing.
5. `neighbour_prefetch_set` gets `first: &BTreeSet<(String, String)>`, the pairs `(source, target)`
   that are gone at. Take them before the two passes that are there, inside the same budget of four. Skip a target
   that the set already has.

Space has 64 rim zones for each planet, and all lead to one sky, so any contact is enough. In a sky the
path finds the piece of land that the ship will meet. If it turns, the next frame finds another one.

**In warp the lead is short.** A sky is 2,300 high, and warp in it is 2,460 px/s: 0.9 s from top to bottom.
If the room is not ready, the held picture of step 4 stays longer. That is correct. Do not add a brake.

**Tests**, in `neighbor_prefetch_prepares_rooms.rs`: a ship at 820 px/s straight up in the belt gets
`sky/western`; the same ship level gets none; a train and a jump on foot get none; a ship that dives
in the sky gets the room under it; a ship in warp toward a planet gets its sky.

## Step 4: hold the last picture

This is the largest step. It takes away the black at all four boundaries.

### The pass

New file `ambition_render/src/held_frame.rs`, made like `screen_pass.rs`:

```rust
/// On an output camera: over its picture, show the one that it had when `serial` was new.
#[derive(Component, ExtractComponent, Clone, Copy, PartialEq)]
pub struct HeldFrame { pub serial: u64, pub alpha: f32 }

/// The device can hold a frame. False until the pipeline is compiled.
#[derive(Resource, Clone)]
pub struct HeldFrameReady(Arc<AtomicBool>);
```

- Add `Hold` as the last stage of `ScreenPassStage`, after `Filter`, for 2D and for the card view.
- The render world keeps one texture for each camera: `(serial, Texture, view)`, with the size and
  format of `ViewTarget::main_texture()`.
- **New serial:** make or keep the texture, copy the main texture into it
  (`copy_texture_to_texture`), and draw nothing. Cameras have `COPY_SRC` by default. Where a camera
  sets its own `CameraMainTextureUsages` (`window_camera_stack.rs`, `card_view/gameplay.rs`), check that it keeps it.
- **Known serial:** draw `mix(source, held, alpha)`. Send `view_in_target` in the uniform, and leave
  pixels out of that rectangle as they are: split views share one target.
- No component: drop the texture.
- Queue the pipeline at startup for the format of the window, so the first flight has it.

The HUD has its own camera, so it stays live over the held picture.

### The style

In `room_transition_cover.rs`:

- `RoomTransitionStyle` gets `held: bool`, and a constructor `hold(fallback: Color, reveal_ms: u64)`:
  `cover: Cut`, `reveal: fade(reveal_ms)`, `held: true`. The other constructors set `false`.
- The flat fill of a held cover is clear. Its phases, its `coverage()` and `PresentationCover` do not change.
- If `HeldFrameReady` is false when the cover starts, start `fade(fallback, 90, 160)` in its place.

In `world_flow`, beside `place_transition_surfaces`, one new system `hold_the_frames` in `PostUpdate`: for
each held cover, put `HeldFrame { serial: cover.sequence, alpha: cover.coverage() }` on each output camera
of the cover's view (`TransitionSurface`, `PresentsView`, `GameplayOutputCamera`). Remove it when the cover is gone.
Another player's view gets nothing.

Order of frames, for a room that is ready: **N** the cover starts and the picture is copied. **N+1**
the held picture is shown; the driver sees a cover that was whole on an earlier frame. **N+2** the
commit. **N+3 and on** the new room settles under it. Then it fades. No change to
`drive_room_transition_presentation` is necessary for this, except one: a held cover waits 600 ms and not 250 ms before a
loading screen (`spec.reveal_after`). Resolve the style before `experience(&config)`.

### The choice

In `ambition_content`, set a resolver on `RoomTransitionStyles`: when one of the two rooms is a sky
(`Planet::with_sky`) return `hold(cloud colour of that planet, 120)`. Else return `None`. Chain an existing resolver if
there is one.

**Tests:** the resolver, by pairs of rooms; the pass, in `ambition_render/tests/screen_pass.rs` style (red
frame, hold, blue frame: red at alpha 1, a mix at 0.5, blue after removal, and the other half of a split target is not
touched); the fallback when the device is not ready.
**Frames:** no frame at a boundary is black.

**This is a good place to stop.** Sky and space now have no visible cut. The ground still jumps in size.

## Step 5: cloud between the ground and the sky

The ship must be the same on the two sides. A sky starts with a zoom of 4 and the view 500 px
under the ship (`COUNTRY`). So the *room* goes to those numbers before the ship leaves it.

### The climb, as numbers

`p` goes from 0 to 1 as a **flying** body nears the open top. `y` is the middle of the body the view follows:

```
reach = min(900, 0.6 * room height)                         tune
p     = 1 - clamp((y - 32 - half height - 60) / reach, 0, 1)
```

| | In the room, by `p` | In the sky, by height over the ground |
|---|---|---|
| Cloud | `smoothstep(0.15, 0.60, p)` | `1 - smoothstep(1150, 1400, h)` |
| Zoom that is asked for | 1 to 4 over `smoothstep(0, 0.60, p)` | the sky's own: 4 at `h` 1000, 5.1 at 1400 |
| Free of the room's bounds | `smoothstep(0.60, 0.95, p)` | always free |
| View under the ship | 500 px, times the line above | the sky's own: 500 to 656 |

- A body arrives in the sky at `h` of about 1,000, so there it is in full cloud first. It
  arrives in a room about 60 px under the opening, so there `p` is 1.
- At 820 px/s over the belt: 0.5 s of cloud that thickens, 0.4 s of full cloud, the change of room, 0.2 s of full cloud,
  0.3 s of cloud that thins. The ground is in the view again before the cloud is gone.
- **Why the bounds let go only in full cloud:** at a zoom of 4 the view is 2,560 by 1,440. A town is 768
  high, which fits only to 2.13; the moon's rooms fit to 2.67. Under full cloud nobody sees past the
  room. The belt is 1,536 high, and fits.
- Multiply `p` by a gate that goes to 1 while the body flies and to 0 while it does not, at 6 Hz. On a
  change of room, take the gate's value at once. A person who stands on a high mesa gets no cloud.

"Flies" is the test of step 3. Put it in one function in `ambition_mount`, and use it in both.

### Engine part 1: a view that is asked to pull back

In `ambition_sim_view`, a component on the view:

```rust
/// Asked of this view for now. It writes nothing in the simulation.
#[derive(Component, Clone, Copy, Default, PartialEq)]
pub struct ViewPullBack { pub zoom: f32, pub lean: Vec2, pub release: f32 }
```

In `resolve_follow_camera_snapshot`:

1. `target_scale = target_scale.max(pull.zoom)`, **before** the fit to `hold_bounds`. The fit then stops the
   zoom at the size of the room, as for all others.
2. After the fit: `target_scale = lerp(fitted, pull.zoom, release)`.
3. After `goal` is made: `goal = lerp(goal, desired_target_world + lean, release)`.
4. The last clamp (`clamp_to_world_bounds` into `presented_x`, `presented_y`):
   `lerp(clamped, not clamped, release)`.
5. While `pull.zoom > 1`, the zoom follows at 10 Hz and the target at 12 Hz, as the sky's zones state.

A view with no component must give the same result as before: assert it on the snapshot tests that are there.
Add a set `ViewRequestSet` between `resolve_view_subjects` and `resolve_camera_observation`.

### Engine part 2: haze behind the actors

In `ambition_render/src/rendering/`, new file `view_haze.rs`, kept for each view as `light_the_world` in
`daylight.rs` keeps its veil (`GameplayOutputs::view_bounds`, `PresentedForView`, `lighting_layers`):

```rust
#[derive(Component, Clone, Copy, Default, PartialEq)]
pub struct ViewHaze { pub colour: LinearRgba, pub amount: f32, pub drift: Vec2 }
```

- One flat sheet at z 9.0 with alpha `amount`, then two sheets of streaks at 9.1 and 9.2. That is over the
  world (0) and under the actors (`WORLD_Z_DUMMY` 10, `WORLD_Z_PLAYER` 20), so the ship stays in view.
- There is no cloud art. Make one 256 px tile in code at startup: value noise that tiles, of periods 4, 8 and 16
  cells, weights 0.5, 0.3 and 0.2; white, with alpha `0.35 * smoothstep(0.45, 0.80, noise)`. Draw it tiled, as
  `star_field` does, at 1 and at 0.5 of `drift`, and at two sizes. **Tune.**
- The daylight veil is over it, so cloud is dark at night with no more work.
- Outside effects (z 30) and the foreground layer (z 45) are over the haze. Look at the frames. If a
  foreground layer shows in full cloud, give its per-view copy the alpha `1 - amount`.

### Content: the climb

New file `game/ambition_content/src/presentation/climb.rs`, one system in `ViewRequestSet`:

1. For each view: its subject (`ResolvedViewSubject`), the room it is in, and the planet: `Planet::with_sky(room)`,
   or the planet whose `is_land(room)` is true **and** whose room has a `sky_` zone. Neither: remove both
   components.
2. Work out the table. Take `COUNTRY.zoom` and `COUNTRY.lean` from `sky.rs`, not their numbers.
3. `drift` is kept by the view, and is not reset at a change of room: add minus the step of the body's presented
   place. On the frame of a change, add minus its velocity times the frame's time. So the streaks go by at one speed all the way.
4. Put the formulas in plain functions (`room_climb(y, half, height) -> Climb`,
   `sky_climb(h) -> Climb`), so that a test needs no app.

Colours, new field `cloud` in `Look` (linear, **tune**): Western dust `[0.80, 0.52, 0.33]`,
Eureka cloud `[0.86, 0.91, 0.95]`, little moon `[0.20, 0.30, 0.22]`, comet `[0.72, 0.86, 0.92]`.
`hang_the_sky` and all heights stay as they are.

**Tests:** at the crossing height the two functions both give cloud 1, zoom 4, lean 500 and
release 1, for each room in `PLANETS` with an opening; cloud is 1 wherever release is over 0; a body on foot at the top of a mesa gets none.
In a no-window app: the ship's size and place on the screen differ by less than 2% across the change.
**Frames:** road to sky and back, at noon and at midnight, and one from `frontier_ore_corral` (640 high).

## Step 6: one speed round the planet

At the top of a sky the picture goes round `m` times faster than the body flies. Here `h` is the height
over the ground, `R` the radius, and `c` the curvature that `Bend::at` gives:

```
m(h) = 1 + h * c(h)      Western 1.0 at the bottom, 3.45 at the top; moon 10.8; comet 14.1
```

1. `sky.rs`: `pub fn round_factor(planet, h) -> f32`, from `Bend::at(..).curvature`.
2. `warp.rs`, in `fly_between_planets`: in a sky, a body that flies gets a new effect source
   `ambition.round_the_planet`, `Mul(s)` on `NumericAttribute::Flight`, for `HOLD`. With `u` the
   direction of its velocity (`s = 1` below 1 px/s):

   ```
   s = 1 / sqrt((u.x * m)^2 + u.y^2)
   ```

   Then the speed in the *picture* is the same in each direction. Straight up, `s` is 1, so the climb is not slower.
   It multiplies with warp. In another room, `end` it at once: do not wait for `HOLD`.
3. **Correct `warp()` at the same time.** It stops warp for a body under 200 px/s. Round the comet the ship
   would now fly at 58. Give it the speed in the picture: `Vec2::new(vel.x * m, vel.y).length()`.
4. The velocity at a boundary. Replace `ArrivalMomentum::Turned(f32)` with `Mapped(Mat2)`, and
   `RoomSource::turned` with `fn carried_motion(&self, from, to, arrival) -> Option<Mat2>`. With `turn` the
   angle that `turned` gives now and `r` the distance to the middle of the planet:

   ```
   sky to space:  Mat2::from_angle(turn) * Mat2::from_diagonal(vec2(r / R, 1.0))
   space to sky:  Mat2::from_diagonal(vec2(R / r, 1.0)) * Mat2::from_angle(turn)
   ```

   That is the derivative of `to_space` and `to_sky`, so the course does not bend at the boundary. Only
   `commit.rs`, `authority.rs`, `definition.rs` and `sky.rs` use the old names.

**Tests:** the two maps undo each other, and agree with a small step through `to_space`; the speed
in space coordinates is the same within 3% over each boundary, for a course at 45 degrees. The test
`a_flight_leaves_the_road_goes_round…` flies 0.4 of the ring high up, which now takes about three times longer: raise its
limit of ticks, or make it go round lower down.

## Step 7, only if step 0's numbers ask for it: the next room is live already

Do this only if, after step 5, the ship still stands still for **more than 6 frames** at a
boundary on 4 CPUs, or Jon sees the pause. In cloud a pause of 100 ms has nothing to show it but the streaks.

**This step is a shape and not a finished design.** It needs the same engine part as
[step 2 of the railway](seamless-railway.md#step-2-deferred-get-on-and-off-a-train-with-no-load), so design it with that.
What is known:

- A crossing into a live room (`LiveRoomSuccession::Join`) builds nothing, so it needs no cover.
- Today only a driven body in a room holds it (`claims_on`). Claims are worked out from bodies and never
  stored. Keep that: a second kind of claim is "a driven body here goes at a boundary to there"
  (`goes_at_a_boundary`, with 1.5 s). It must read only state that rewinds.
- A room opens only by a `LifecycleIntent`, and both kinds move a body or rebuild a room. This needs a third kind, which
  opens a room for nobody. The slot holds one intent, so a real crossing always goes first.
- The room must close again when the ship turns away. Wait 2 s, so that it does not open and close.
- **Do it for sky and space only.** They are nearly empty. The belt is
  [slow already](../engine/belt-frame-cost.md), and the cloud hides its start.

## Cases to hold to

| Case | What must occur |
|---|---|
| A second player stays on the ground | Their view, zoom and frame rate do not change. The cloud, the held picture and the pull-back belong to one view |
| Two views in one sky | Each has its own cloud. `followed` in `presentation/sky.rs` still draws the bent ground for the first view only: not part of this plan |
| Flight on foot, with no ship | The same, as steps 3 and 5 ask for flight and not for the ship |
| Flight is turned off in the cloud | The gate takes the cloud and the zoom away in about 0.3 s, and the body falls |
| The ship flies level in the cloud | It stays in cloud. This is correct |
| It goes up and comes back at once | `edge_transition_cooldown` (0.14 s) holds. The cloud and zoom are the same on both sides, so nothing flickers |
| A room under another room | It has no opening of its own (`under_another`), so no `sky_` zone and no cloud |
| Reduced effects, or a device with no pass | Step 4's fallback: a short fade in the colour of the cloud. Never black |
| A rewind over a boundary | Steps 1 and 6 are simulation, and use state that rewinds. Steps 3, 4 and 5 only read it |

## Decided, and why

| Choice | In place of | Why |
|---|---|---|
| Cloud hides the country | Making the two sides agree: arrive at your own height, a view that shows the same country, a slower and smaller ship low down | The room would have to pull back 7.93 times: 5,075 px wide, past the ends of most towns, with the ship at 4% of the view. The sky would need new land low down, and walls where mountains stand. This was the plan until 2026-12-25 |
| The room goes to the sky's zoom | The sky starts at the room's zoom | At a zoom of 1 and 900 up, the ground is far out of the view: the ship would come out of the cloud into plain blue |
| The view is asked to pull back | A camera zone at the top of each room | A zone also acts on a person who stands there. In a room 640 px high, the top six-tenths would be in it |
| The GPU keeps the picture | A screenshot, or a second camera | A screenshot comes back some frames later and goes through memory. A second camera draws the world twice |
| The held picture keeps the ship in it | A plain cloud-coloured cover | The ship would blink out for some frames, and it is the one thing that the player watches |
| The sky stays flat, and the speed is corrected | Real flight round a circle | All rules of flight, camera and rewind stay as they are |

## Limits

- The simulation stays flat rooms. Only the picture bends. Do not build walking on a curve.
- Keep the ring closed at its size, and write nothing in `frontier.ldtk` for the sky.
- Heat on the hull, wind, and trains seen from above are extras. None is selected.
- Another session can own the sky's files: see
  [sessions without a number](../queues/README.md#sessions-without-a-number).

## Done when

- The flight of step 0 goes from the road to the little moon and back. No frame is black or a loading
  screen.
- The speed of the ship on the two sides of each boundary is the same within 5%.
- The ship does not stand still for more than 6 frames at a boundary, at flight speed and in warp, on 4 CPUs.
- Its size and place on the screen differ by less than 2% over each boundary.
- The same flight under a session that rewinds goes through the same rooms.
- Jon has flown it. Then put the lasting facts in the space design, and delete this page.
