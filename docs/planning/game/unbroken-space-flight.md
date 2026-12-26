# From the ground to another planet with no cut

**State:** steps 1 to 5 are BUILT (2026-12-26); the next one is step 6. Each step below is one commit, and each one can be the last.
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

**BUILT, 2026-12-25.** `arrive_attachments` takes the momentum of the arrival
(`ArrivalMomentum::carried`). Tests: `a_ridden_mount_keeps_its_speed_as_its_rider_does`
(`ambition_mount`) and `a_ridden_mount_keeps_its_speed_through_the_side_of_a_room` (a
real ride on a shark). **Not tested:** the ship itself, its warp, and a boundary that turns.

**This is for all mounts, not only the ship.** A door still gives `Reset`, so a mount at a
door arrives at rest. A direct crossing of a body that no player drives (`settle_crossing`)
also gives `Reset`.

**Still to test in the flight:** the speed of the ship on the first tick after each boundary
is at least 95% of the last tick before, and the warp does not become less by more than the limit
of the new room asks (`limit` in `warp.rs`: 10 in space, 3 in a sky, 1.6 in a room).

## Steps 2 to 4: no flash, a room that is ready, and no black

**BUILT, 2026-12-26.** What is there, for the steps that follow:

- A boundary gives no hit flash, no burst and no sound (`StagedRoomTransition::seamless`,
  `rooms/systems.rs`). A talk still ends at it.
- The room that a flight goes at is prepared first (`doors_in_reach.rs`:
  `goes_at_a_boundary`, three seconds ahead). `Goer::flies` is the test for a body
  that flies, or whose mount does. Do not add a brake for warp: the picture is held longer.
- `RoomTransitionStyle::hold` keeps the last picture of a view until the new room is
  drawn, and goes over into it in 120 ms (`ambition_render/src/held_frame.rs`). Where the
  device cannot hold one, it is a short fade in the planet's cloud colour (`Look::cloud` in
  `presentation/sky.rs`).

Tests: `a_flight_at_an_open_boundary_prepares_the_room_past_it_first` and
`a_view_holds_its_last_picture` (this one needs `-- --ignored`). A film of a climb on
foot from the Leaden Saddle to space has no black frame. **Not seen:** the ship in warp, and a split screen.

## Step 5: cloud between the ground and the sky

**BUILT, 2026-12-26.** The formulas and the reasons are in
`game/ambition_content/src/presentation/climb.rs`; its test checks that the room and the
sky ask for one picture where they meet. What is there:

- `ViewPullBack` (`ambition_sim_view`): a view is asked to show more, and to let go of its room.
  Write it in `ViewRequestSet`.
- `ViewHaze` (`ambition_render/src/rendering/view_haze.rs`): cloud over the room of one view.
  The near scenery and the names go behind it. For a body on foot the other actors do too.
- `Fliers` (`ambition_mount`): whether a body flies, or what it rides does.
- `Look::cloud` in `presentation/sky.rs` is the colour. It has the light of the hour.

Three things are not as the plan was: the cloud is over the front pieces of the room, not only over its
walls; the moon's cloud is much darker, and Eureka's has more blue; and a body that falls out of a sky comes out of cloud.

Seen in films of flight on foot: a yard, the ore corral at midnight, the little moon and Eureka.
**Not seen:** the ship, the way down, and a split screen. When a player
rides, the other actors of the room are over the cloud: they are at the depth of the ship.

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
| Reduced effects, or a device with no pass | The fallback of the hold: a short fade in the colour of the cloud. Never black |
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

Then put the lasting facts in the space design, and delete this page.
