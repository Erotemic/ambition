# Continuous surface-to-space travel: the design spike

**State:** ACTIVE, **selected for Western (Jon, 2026-12-23),** and in the hands
of the space travel session; see the
[Western queue](../queues/western.md#sky-and-space).
S2 and S3 are built: turn on flight in any outdoor room of
the Western, go up into space, and come down on the Western, on the little moon,
where the aliens live, or on the comet. S4
(space from a chart, with rocks to break) and the warp of S5 are built too.
The first voyage of S5 is built; the others are content. An agent judges each step
from traces and captured frames; no step waits for a person to fly it.
**Each dimension has its own space (Jon, 2026-12-24; built 2026-12-26).** Only a gate
goes from one dimension to another. Eureka is alone in `sky/space_science`.
See [one flight across rooms](#one-flight-across-rooms) for the crossing
from the Western to the Little Moon and back. See also story mechanic SM18 in
[story mechanics](../game/story-mechanics.md).

**Customer:** the story's Ship of the Imagination voyages: a learned
technique that manifests a small vessel and flies it from a planet's
surface, through the sky, to another planet in the same dimension, with
no loading zone in between. The story asks for a smooth, consistent
crossing, not a literal astronomical simulation.

## What exists

- Per-body gravity and directional gravity zones
  (`ambition_platformer2d_shared_tangle::gravity`). A zone is a box with
  one fixed direction.
- One static circular world is planned as CV4 in
  [curved surfaces and local gravity](curved-surfaces-and-local-gravity.md);
  that page says not to build CV5 (a named surface field) or moving
  planets yet.
- Free flight (`AbilitySet::fly`) and the TwinTrack spacecraft, which is
  permanent free flight with no gravity.
- Rooms and edges: open-world residency keeps more than one room live,
  and a "Continuous" room exit changes only how a crossing looks.
- A space layer that the space elevator reaches through a room crossing
  ([world layers](../game/world-layers-and-travel.md)).

## The question

Can one long, continuous region carry a body from standing on a planet,
through a gravity transition, into free flight, and down onto a second
body, while rooms stream in and out under it, without a visible crossing
and without breaking rollback, portals or the camera?

## The spike

Build it in a throwaway branch, in one development room set. Measure,
then delete the branch and keep the findings.

1. **One planet.** A circular body (CV4) whose gravity points to its
   centre while the body is within its well, as a gravity source rather
   than a box zone.
2. **One moon.** A second, smaller circular body at a fixed position,
   with its own well. Where the wells meet, the stronger pull wins; a body
   between them falls toward one of them.
3. **One vessel.** A mount (ADR 0020) with free flight and thrust. A body
   that boards it in a well rises out of the well under thrust and flies
   free outside both wells.
4. **Streaming.** The region is several rooms joined by continuous edges.
   The vessel crosses at least two of them on the way.

## What to measure

| Question | Pass |
|---|---|
| The walker on a curved surface | A body walks once round the planet with its feet on the surface and its pose upright to the local down, at 60 Hz, with no stall or tunnel. |
| The handover between wells | A body that leaves one well and enters the other changes down smoothly; no frame has two downs. |
| Rollback | A sync-test session with a rewind across the handover and across a room edge stays bit-identical. |
| Streaming | The vessel crosses two room edges at full speed with no hitch the player sees, and no body is left behind in an unloaded room. |
| Camera | The camera turns with the local down without a snap. |
| Cost | The region's sim time per tick at 144 Hz on the VM, with Tracy off. |

## The decision it informs

- **All pass:** select CV5 as a gravity-source field, a pilotable vessel
  form for the Ship of the Imagination, and a continuous-region room
  layout. Write the work as numbered cards on this page.
- **Walking or rollback fails:** keep planets as authored set pieces
  (a room per orbit, crossings dressed as a continuous flight), and say so
  to the maintainer before any voyage content is authored.
- **Only streaming or cost fails:** keep the planets and the vessel, and
  put a short dressed transition where the space leg crosses rooms.

The maintainer decides between these with the measurements in hand.

## Findings, 2026-12-22

The spike ran against the engine as it is: no circular world exists (CV4
in [curved surfaces](curved-surfaces-and-local-gravity.md) is unbuilt, and
it needs CV3, the continuous-down walker). Each question was measured with
a throwaway app test in the sandbox (debug build, 60 Hz fixed step); the
test was deleted after the run, as this page asks.

| Question | Measured | Result |
|---|---|---|
| The walker on a curved surface | A room's ambient down turned 20 degrees off vertical, the player walking on a flat floor for 120 ticks: on the ground 0 of 120 ticks; it slid 595 px. At 45 degrees: 0 of 120, 684 px. Control, vertical down: 117 of 120, 403 px | **Fails.** The walker grounds only on a cardinal down, as the curved-surfaces page predicts (CV3) |
| The handover between wells | The room's down flipped from +y to -y mid-air: the body's height stayed continuous and turned smoothly (229.99 at the apex, no jump), and each tick had one down | **Passes** for a turn of the whole room's down; a per-body field between two wells is not built |
| Rollback | Not run across a gravity handover. The rewinding schedule restores a room's ambient down (`BaseGravity` logs each turn for a rewind) | **Not measured** |
| Streaming | The train lab ([story mechanics SM1 T2](../game/story-mechanics.md)): a rider carried across a room edge at 200 px/s arrives on the same car | **Passes** at train speed; a vessel's speed is not measured |
| Camera | Not measured | — |
| Cost | 12.2 ms a step in the debug build (opt-level 0, the lab room); not comparable to the 144 Hz release budget | **Not measured** in release |

**Outcome:** the walking question fails, so the decision table's second
row applies: keep planets as authored set pieces (a room per orbit, the
crossings dressed as a continuous flight) unless the maintainer chooses to
build CV3 and CV4 first. A later pass repeats the table after CV4, with a
release build and a sync-test session across the handover.

**Decision (2026-12-22, Jon):** the flight is continuous. Authored set
pieces with scripted crossings, this table's second row, are rejected: they
are the loading zones the story asks to avoid.

## The design (Jon, 2026-12-22)

> "I think space should be fairly large and open, and the different worlds
> should be their own LDTK files [...] anywhere where there's like a ceiling
> opening could be somewhere where you could potentially land. It's basically
> a transition from the sky of one world into space, and then from space into
> the sky of another world. [...] the camera can rotate pretty much freely
> when you're in space, and then it aligns to whatever gravity field of the
> world that you're in. So we would just really need to build the seamless
> transition between the sky and the space, and then the other sky."

- **Space is large and mostly procedural.** It has its own authoring format:
  not drawn level geometry, but a chart. The chart states the planets, the
  stations and other placed things by position, and names fields (debris,
  asteroids, dust, stars) with a density and a seed. The rest is generated in
  cells as the ship nears them. A cell is a room with an address, resolved
  through the `RoomSource` that Hylbert's Hotel uses
  ([addressed rooms](../../architecture/spatial-model.md#addressed-and-generated-rooms)), so
  the same address always gives the same cell, on every peer and after a
  rewind.
- **Each world keeps its own level file and its flat ground,** and its
  surface is a **ring**: walk far enough one way and you come back to where
  you began. That is the side view of a round planet, whose rim is a circle.
  The ring is made of rooms: the last one joins the first by an ordinary edge
  exit, so no room has to wrap round on itself.
- **Only some dimensions are planets.** Science and Western are (Jon,
  2026-12-22). Math is not. The others are open: do not build for them, and
  do not assume either answer.
- **You land where you come down.** The angle of approach round the planet
  maps to a place along the ring, and leaving maps back the same way. There
  are no landing spots: anywhere with a sky will do.
- **A band of sky** lies over the whole ring, as a level file of its own, so
  that every angle has a way in. A place along its bottom edge is the place
  on the ground under it, so where you fall decides where you arrive. Rooms
  with an open top join it from below. A roof, a mountain or a closed room is
  something you come down ON or beside, never a dead angle. Underground rooms
  and interiors are not on the ring. The story settled this shape for Western
  before (D13, `worlds/western.md`); it asks that only sky travel break the
  flat map, never travel on the ground.
- **The camera** turns freely in space and turns to the planet's down as the
  ship enters its pull. By the time the sky begins, down is the room's down,
  so no room has tilted gravity and nobody walks on a curve. CV3 and CV4 do
  not block this. `CameraReferenceFrame::SubjectFrame` already turns a view
  to its subject's down; start there.
- **Warp** shortens the long legs. The screen can not show where a fast ship
  is going, so (proposed) the player picks a destination first, the ship
  stands at the trailing side of a wide view, and warp ends by itself at the
  planet's pull.

## Is it worth it?

Not decided. Jon, 2026-12-22: "I'm not even sure if this makes it into the
game. It might be too complicated, but we can certainly plan it out." So the
work is in steps that each give the game something and can each be the last:

| Step | Gives | Risk |
|---|---|---|
| **S1. A ring world** | A planet you can walk all the way round. Good without any ship | **Built for Western:** the Iron Road and the desert road wrap at the Outer and West Salt Plains, 64,944 units round ([world composition](../game/world-composition.md#western-capital)). Science is open at both ends |
| **S2. The band of sky** | Flight over a whole world, and dropping in anywhere | **[Built](#s2-the-sky-over-the-whole-ring)** |
| **S3. Space and a second planet** | Sky to space to another sky | **[Built](#s3-space-and-a-second-planet)** |
| **S4. Space from a chart** | A large place to fly in | **[Built](#s4-space-from-a-chart)** |
| **S5. Warp and voyages** | The Society's expeditions | **[Warp](#s5-warp-and-voyages) and [the first voyage](#the-first-voyage) are built** |

### The first slice

Jon: "seeing the seamless transition, going up and then sort of just seeing
what it feels like is the first right step." It needs no ship: Scout flies
with God Mode's All Abilities, which also lifts the Mana cost of flight.

1. One stretch of the Western road, and a sky over that stretch alone.
2. Fly up: the view pulls back, the sky thins to stars, the ground's far ends
   bend down, and Scout is in space over a round planet. No cut.
3. Turn, fly part of the way round, and come down on another part of the same
   stretch.

One planet is enough. It is a trial to look at, so placeholder art will do,
and it may be thrown away.

**Built 2026-12-23, and replaced the same day by [S2](#s2-the-sky-over-the-whole-ring),**
which keeps its geometry and its picture. The room is in the history at
`ce2600539f`. It showed the climb from the road to space with no room change,
which is the pattern for a seamless S2.

- **There is no seam to match.** The simulation stays one flat room: across is
  a place on the ring, up is height. Only the picture bends. One set of meshes
  draws the road and the planet, flat below 800 px and a full circle above
  2,600 px, so no picture takes the place of another. Gravity does not tilt.
- **The place under the body is the place it lands on,** at every height. This
  is the design's "you land where you come down" with no mapping to do.
- **The planet is at true size.** The ring is two stretches of the road (Sage
  Basin and Red Mesa), 8,192 px round, a radius of 1,304 px.
- **It writes no map.** It reads `frontier_belt_sage_basin` and
  `frontier_belt_red_mesa` from `frontier.ldtk` when the room is made: their
  blocks, props, scenery and coach roofs. New land in them shows in the trial.
  It needs each of them 4,096 px wide with the road at y 1408, and it does not
  draw a platform that moves.
- **The far country** keeps its parallax over the road and comes to stand on
  the rim as the ground bends.
- **The stars** stay fixed while the body goes round, so the turn shows.
- **The camera** needed one engine part: a camera zone can state how fast its
  zoom follows (`zoom_hz`). The view's own fixed rate fell behind a body that
  climbs at flight speed.
- **Checked:** `the_sky_trial_flies_to_space_and_back` flies the trip with the
  player's controls, and flies it again under a session that rewinds 4 ticks
  each tick: the two paths are the same.

What it does not answer:

| Question | Now |
|---|---|
| Scout is very small in space (about 14 px on a 1080p screen, less farther out) | A ship three times as long helps. A marker or a smaller planet are the other ways |
| A real world's size | Western's ring is 64,944 px, a radius of 10,336 px. At true size Scout is not visible beside it, so a real planet must shrink as the ground bends |
| Another planet | Not built. Near a planet, down is always the planet. The free turn of the camera begins where a second one pulls |
| Things that live on the road (the beests) | Left out: a body is drawn flat, so it would float when the ground bends |
| The ends of the room | The ring repeats five times side by side and the sky stops at 5,000 px. A real ring joins its ends |
| Cost | Not measured in a release build |

### The ship

**Scout's ship is built** (`imagination_ship.rs`, item `imaginationship`).

- The menu's Use brings the ship out beside Scout with its `summon` row. Use
  sends it away again with `dismiss`, but not while a rider is in it.
- Interact boards it and gets out, with the hatch rows. It is a mount
  (ADR 0020) that states `encloses`, so its rider is not drawn.
- Inside, Scout has the ship's controls and none of Scout's own: no attack, no
  item, and Interact only gets out (`EnclosesRider::controls`). The control gate
  and the on-screen prompt read the same scheme.
- Inside, Scout is out of the world's reach (`DepthPlane::INSIDE`): nothing
  hits, grabs, targets or talks to Scout, and Scout does none of these. The ship
  is neutral, so nobody attacks it.
- The rider's stick flies it. It goes up through a sky and across space as
  Scout's own flight does.
- In an outdoor room with a sky, in the sky or in space, press Projectile
  (default V) to select the next planet. The ship keeps the destination
  when you fly by hand. The Western starts with the Little Moon selected.
- Hold Attack (default X) with the stick at rest to follow the course.
  Move the stick to steer by hand. Release Attack to stop guidance.
  Dash (default C) switches warp on or off if the ship has the Warp Drive.
  Guidance works without the drive.
- The small chart keeps north at the top. Cyan shows the ship. Gold shows
  its destination. The gold arrow beside the ship turns with the view.
  It shows the next direction of flight. The text gives the distance to
  the surface. The nose points along the velocity of the ship.
- The course climbs above the cloud, goes around the planet to the launch
  point and crosses space. It continues down through the cloud until the
  pilot can see the ground. The normal collision rules apply. If you leave
  the clear route between planets, steer around rocks by hand.
- A ship that is left in a room is gone. Scout can call it again.
- Every run starts with the item (Jon, 2026-12-24). No event in the world has
  to give it.

Not built: the interior (a concept only, a separate room behind the hatch),
and the Society's own ship, which has art but no catalog row.

**Start with Western.** Its ring exists, its road is outdoors, and its sky is
already the point of the view: the gas giant. S2 there is one sky file over
the belt (`frontier_belt` and the three rooms of the Number 9, x -7200 to 57744). The towns stand
over the road, at y -1536 to 0, so for much of the ring the first ground
under the sky is a town and not the road. Science comes second: mine yard,
test range, gate court, quad and elevator station run west to east (x -4672
to 6272), and its ring needs one new stretch to close. S3 then has its two
real worlds, with no test planet.

Open: the scale from ring to rim (Western is 64,944 units round, a rim of
about 10,300 radius at full size, so the planet in space must be drawn
smaller), whether Western is a moon, a belt or a cloud world (the story keeps
all three), and what stands in the sky over a place whose rooms
are tall.

## S2, the sky over the whole ring

**Built 2026-12-23.** `game/ambition_content/src/sky.rs` (the room source) and
`presentation/sky.rs` (the picture). In the game: any outdoor room of the
Western, flight on, go up. Directly: `--start-room sky/western`.

- **The openings are derived, not authored.** A room source can open ways into
  its rooms from the authored ones (`RoomSource::openings`). The sky opens the
  clear part of the top of each outdoor `frontier_*` room, from where the map
  puts it (`RoomMetadata::map_origin`). New land needs no edit for the sky. A
  room with another right over it has no opening there: the way up is through
  the upper one. An interior has none.
- **Only flight goes up.** A jump from a high ledge does not leave the sky.
- **You land where you are over.** The way down at each place leads to the
  highest open room there. From a lower room you can go up, and you come down
  on the higher one.
- **The sky is about 8 times smaller than the country.** The ring is 64,944
  units on the ground and 8,192 in the sky, so a turn takes about 11 seconds
  at flight speed, and Scout stays visible beside the planet.
- **The join is a new kind of opening,** `LoadingZonePresentation::Boundary`:
  the world goes on at another scale. The room changes under its cover, and
  the body keeps its share of the opening's width.
- **The picture is the real country.** The largest cards and props of each
  room under the open sky stand on the rim at the sky's scale. They are the
  room's own art, not a baked strip. Each is drawn straight on its place; only
  the ground and the air bend.
- **Checked:** `the_western_sky_leads_to_space_and_back` flies with the
  player's controls from a road room and from a town, goes part of the way
  round, and lands in another room, the one that was under the body. The road
  trip goes through the same rooms under a session that rewinds 4 ticks each
  tick.

| Not done | Now |
|---|---|
| No cut at the boundary | The room changes. To remove it, the sky must draw the room below at true size near the opening, or keep both rooms live. The bend already runs from flat to round, and the place maps one to one |
| The ends of the sky | It holds five turns side by side, with a wall at each far end. A lap that never ends needs its ends joined |
| Things that move | The trains and the people are not seen from the sky |
| Cost in a release build | Not measured |

## S3, space and a second planet

**Built 2026-12-23,** in the same two files. Directly: `--start-room
sky/space` or `sky/space_science`.

- **Space is one room for each dimension,** in true two dimensions: `Planet::space` is
  its address, and `planets_in` is what each reader asks. To add a moon, add an entry to
  `PLANETS`, a place in the chart, and rooms that join at both ends. Each planet is a
  round body at the size that its sky draws it, where
  [the chart](#s4-space-from-a-chart) puts it.
- **Eureka is alone in the science dimension's space:** the mine yard, the
  test range, the gate court, the quad, the observatory and the elevator
  station. Its land does not close yet, so the sky's ring joins its two ends.
- **The crossing is exact.** A place at the top of a sky is one place in space
  (`Planet::to_space`, `to_sky`). A room source states where a body arrives
  and how far its speed turns (`RoomSource::carried`, `carried_motion`). Pictures from
  the two sides agree: the planet, the stars and the body are in the same
  places on the screen.
- **A planet pulls toward its middle.** A gravity zone with no direction is a
  round well. Its pull ends 1,800 units above the sky; past that, down is the
  room's down.
- **The view turns with down.** A room can state the frame of its views
  (`RoomMetadata::view_frame`), over the player's setting, and the stick is
  read in the same frame. The camera eases from one down to the next.
- **Marks.** Scout is about 12 px high here on a 1080p screen, so a ring marks
  the body, and an arrow points to each planet that is out of view.
- **Checked:** `a_flight_crosses_space_to_another_planet` flies from the
  Western to the little moon and lands, with and without rewinds, and checks that no
  crossing moves the body in space. `no_way_through_the_sky_leaves_a_dimension`
  follows each way out of each sky.

| Not done | Now |
|---|---|
| Lands that close | Eureka's two ends still need a road between them on the ground |
| Cost in a release build | Not measured |

### The country goes round the planet (open; Jon, 2026-12-29)

> The presentation of the map you are flying into needs to be wrapped on the circle of the planet.

**Cause** (read from source, 97%; 80% that it is what Jon means). Only the ground and the air bend (`Bent` in `presentation/sky.rs`). Each picture of the country is one flat sprite, moved to its place on the rim and
turned with it (`Standing`, and the comment "it stands straight on its place"). That is right for a house. It is wrong for a wide card. The planet's radius is about 1,300 units and the sky is 8 times smaller than the land, so a
ridge 4,096 px wide is 512 units: 22 degrees of the circle. Its ends hang about 24 units off the ground, and two such cards meet in a corner. The land looks like a polygon of flat boards.
The ground itself is a perfect circle: the hills and canyons of the rooms are not in it.

Each step is one commit.

**1. Bend the wide pictures.** In `take_the_things`, a piece whose width is more than 0.03 of the planet's radius (about 40 units) becomes a strip and not a sprite:

- A `PreparedPlanarMesh` with `ColorMaterial { texture, color, alpha_mode: Blend }`. It draws in 2D and in 2.5D, as the ground does. Share one material for each picture and tint.
- `columns = ceil(width / 40) + 1`, at most 33, and 2 rows. UVs from the sprite's rectangle, turned for a flip. A repeated picture (`Tiled`) becomes one strip for each repeat.
- Vertices **in the frame of the piece**: with `c` the middle of the piece on the ring and `b = Bend { anchor: c, curvature }`, the vertex at `(x, up)` is `b.place(x, up) - b.place(c, stands.up)`.
  Turning round the planet moves a bent strip as one body, so the present translation and `tilt` of `Standing` still place it, with no new vertices.
- **So the vertices change only with the curvature.** Write them again when it differs by more than 1% from the drawn one, as `Bent.drawn` does. In space the curvature is constant and they are written one time.
- `stands.turned` (a card that is turned in the room) is applied to the piece before the bend.
- Keep the sprite's `z`. Two strips at one depth would fight, and the cards have depths of their own already.
- A thing that is less wide stays a sprite: houses, trees and people's things must stay straight.

**2. The real shape of the land.** The top row of the ground mesh follows the rooms:

- A function on `Ring` in `sky.rs`: `profile(columns) -> Vec<f32>`: at each column, the height of the highest solid ground of the room that is seen there, over that room's `floor()`, divided by `scale()`, in the range -60 to 160.
  Where no room is, 0. Smooth it over 3 columns. Leave out ceilings and platforms that nothing holds up: take the first solid that reaches the bottom of the room.
- `picture` gives the feet of its things from the same floor, so they stay on the ground. Check a thing on a mesa: its feet must be on the profile.
- `RING_PIECES` goes from 240 to 1,024 for the ground (8 units a piece, 64 px of land). The air keeps 240 and the smooth circle.
- The second row follows at half the height, so that the crust does not get thin.
- The picture reads the profile one time for each content generation. The presentation makes it from the live room set, with the same `Ring` that the room source makes. Do not put it in the simulation.

**3. No holes.** After steps 1 and 2, look for parts of the ring with no cards. The limits in `picture` (18 cards and 12 props for each 4,096 px) take the largest first, so a part of the ring can lose its far ridge. Take at least one
card of each depth band before the largest ones. A ring that has a gap between rooms gets a plain ground there, not a hole.

**Cost:** about 300 strips of at most 66 vertices on a climb, and none in level flight at one height. Measure the climb. If it is over 0.5 ms, write the vertices for the strips within the view only.

**Tests:** for a strip of 512 units at the round curvature, each lower vertex is on the circle within 0.5 units; at zero curvature the strip is the flat sprite; the strip made at its own anchor and turned is the strip made at the body's anchor, within
0.1 units; the profile of a flat room is 0; a thing on a mesa stands on the profile.
**Frames,** in both renderers: the Western at the bottom of the sky, at half height, at the top, and from space; the comet, which is small, so its curve is the strongest; Eureka, whose ring joins at two ends. The join must have no corner.

### One flight across rooms

Keep the ground in flat rooms. Apply the curve only to the picture.
Keep the ring closed. Derive sky openings from the rooms.

- A mount takes the arrival momentum of its rider at an open boundary.
  A door still resets momentum. `RoomSource::carried_motion` maps the
  velocity into the next room. Warp slows the ship before descent.
- `FlightSideDistance` gives the distance per unit of sky width. The flight
  system steers and brakes in distance units. It converts only the side
  velocity back to room units. This keeps the angle of diagonal flight.
- Prepare the next room before the crossing. Keep the last picture until
  the next one is ready. If the device cannot hold a picture, fade through
  the cloud colour. Do not give a hit flash, burst or sound at the boundary.
- `ViewPullBack` and `ViewHaze` hide the change of scale between the land
  and the sky. Use the clear height above platforms for the descent.
  Turn the camera offset with the view. Keep the ship large enough to
  see its heading in space.
- The app tests in `a_flight_to_the_moon_and_back_is_one_flight.rs` check
  manual flight, guidance and return. Check room order under rewinds with
  `a_flight_crosses_space_to_another_planet`.
- See the [four-CPU flight measurements](../../../dev/ambition_dev_measurements/summaries/western-ship-flight-20261229.md).
  If a boundary stops the ship for more than six frames on four CPUs,
  review early room activation with the [railway](../game/seamless-railway.md).
  Split screen and small devices still need visual checks.

## S4, space from a chart

**Built 2026-12-23.** `game/ambition_content/src/sky/chart.ron` places the
planets and the gas giant, and names the fields of rocks. `sky/chart.rs` makes
the rocks from it.

- **A field states a middle, a reach, how thick it is, a seed and the shapes
  of its rocks.** The rocks are made cell by cell, each cell from the seed and
  its own place, so the same chart gives the same rocks on every peer.
- **All the rocks are in one room.** The design asked for cells that load as
  the ship nears them. At this size one room holds them all (its limit is 512
  breakables at once, pieces included). Cells become rooms when space outgrows
  that.
- **The way between two planets is clear.** No rock is within 5,200 units of
  the line between any two, so a traveler who flies at a planet meets none.
- **The rocks are a small asteroids game** (Jon, 2026-12-23: "it would be kind
  of fun if space was basically a little asteroids minigame"). One blow or shot
  breaks a rock, and a wide one comes apart into two smaller ones, three sizes
  deep. The view comes near among them. A field is whole again at the next
  visit. They are ordinary breakables (`sky/rocks.rs`).
- **The art** is `space_asteroid_*` in the sprite renderer.

Not built: rocks that drift, a score or a reward, and things that shoot back.

### The little moon

Jon, 2026-12-23: "a second moon around the gas giant, and that second moon used
our little green men and grays aliens, and maybe even our custom aliens. [...]
it can have effectively no consequences for the game."

- **Two rooms,** `alien_moon_flats` and `alien_moon_shelves`, in their own
  `alien_moon.ldtk`, from `generators/alien_moon/make_specs.py`. They join at
  both ends, so a walk goes all the way round.
- **All fourteen aliens of the catalog live there** and say their Hall lines.
  Nothing in the story reads the place. It may change when the canon of the
  aliens is settled.
- **The way there is the sky only.** No gate has it.
- **The Western sees it.** Every two and a half minutes a small green-grey moon
  goes by in the sky of each outdoor room (`presentation/passing_moon.rs`).

## S5, warp and voyages

**Warp is built (2026-12-23),** `sky/warp.rs`. It is an upgrade of Scout's
ship: the item `warpdrive` puts a Warp button on Dash, inside the ship only.
One press starts warp and the next one ends it. In warp the ship goes faster
the way it is steered: up to 1.6 times its speed in a room, 3 in a sky and 10
in space, where it slows before the pull of a planet ahead. The screen names
the button while the ship can warp, and streaks go by in warp. God mode's
Every Item always fits the drive. The first version had no button: a body
that flew toward a planet went faster by itself, and nobody could tell how to
travel fast. Warp is a timed effect on the ship (`NumericAttribute::Flight`),
so it rewinds. Between the planets nothing pulls, so a body whose flight is
off drifts. It keeps its last down there (`KeptDown`), and the next planet turns it
only when the stick is let go: a held stick goes one way all the way across.
The story gives the drive at the end of [the first voyage](#the-first-voyage).

### The air holds the ship back (Jon, 2026-12-29)

> "I feel like the NMS system has you go too fast through the atmosphere without boost."

**Status:** Plan. Read from the source on 2026-12-29. Nothing was built or run.

**The cause (97%).** The ship has one speed of its own everywhere: 820 px/s (`scout_ship_of_the_imagination.ron`). The sky is only 2,300 px high (`BOTTOM` 900 to `TOP` 3,200). So with no warp it takes about 1.1 s to leave a room and 2.8 s to cross the whole sky: under 4 s from the ground to space.
In a room of 3,000 px it crosses the town in under 4 s too.

**The change.** Thick air holds the ship back, and less so the higher it flies. The model is `ROUND_THE_PLANET` in `sky/warp.rs`: one more timed effect on the body, so it rewinds and ends with the others.

- New source `THICK_AIR = EffectSource::named("ambition.thick_air")`, with `NumericAttribute::Flight, NumericOp::Mul(air)`, for a body whose form is `SHIP`.
- `air(id, at)`: in a surface room 0.55 (about 450 px/s). In a sky, from 0.55 at `BOTTOM` to 1.0 at `TOP` by `smoothstep` of the height. In space 1.0, and then the effect ends. All tune.
- **Warp cuts through.** `air` goes to 1.0 as warp takes hold: `air + (1 - air) * clamp((times - 1) / 0.6, 0, 1)`. So warp's top speeds do not change, and the button gives a clear push in a room: from 450 to 1,300 px/s.
- Apply it in `fly_between_planets`, after the warp term is known. That function runs for all bodies: give the effect to the ship only.
- **Coming down:** the same rule slows the ship from space to the ground by itself. The change is spread over the height, so there is no jerk at a border. If the ship arrives with more speed than it may have, let the flight's own braking take it: do not cut the velocity.

| With no warp | Now | Then |
|---|---|---|
| Out of a room (about 900 px) | 1.1 s | 2.0 s |
| Through the sky | 2.8 s | 3.8 s |
| Ground to space | 3.9 s | 5.8 s |

If 5.8 s is still too fast, make `air` smaller, and do not make the sky higher: the picture of the planet depends on `TOP`.

**It should feel like air:** below 40% of the sky a light shake of the picture and a wind sound that fall away with height, and short streaks only in warp. This makes the same speed feel heavier. Respect the setting for camera shake.

**Check:** a course that flies by itself (`sky/course.rs`) and the test `a_flight_to_the_moon_and_back_is_one_flight` have times. The crossing between two rooms must keep the speed. Other flying bodies and mounts do not change.

**Tests:** at three heights the ship's top speed is 450, about 600 and 820 px/s; in warp the tops are as before; a rewind in the sky gives the same place.

### The first voyage

**The Man Who Lives on a Comet** is the first of the Society's voyages, from the
story repo's `arcs/stargan-voyages.md`. That page lists it as a pitch that is
not selected. An agent picked it on 2026-12-24 as the smallest one that uses the
flight between planets, and the maintainer can put another in its place.

- **The comet** is a fourth planet of the chart, with a tail. Its two rooms are
  in `comet.ldtk`, from `generators/comet/make_specs.py`.
- **The story** is in `dialogue/sandbox/comet.yarn` and the quest is
  `comet_dinner`. Carl tells of a house on a comet. Its owner wants three
  guests: one from the Western, one from Capital (the Patent Clerk) and one from the
  little moon.
  They come when all three have said yes.
- **The thanks for it is the Warp Drive,** so the first voyage is flown without
  one.
- **A guest is in one place.** From the time that all three are asked until
  dinner is over, Elias, the Patent Clerk, the mechanic and Carl are not at home
  (`present_when` on each home placement).
- **Checked:** `three_guests_come_to_dinner_on_a_comet` plays each conversation
  and looks for each guest at home, at dinner and at home again.

**The engine part of this plan ends here.** The story page states no number of
voyages and selects none, so each later one is a story choice of the maintainer,
and then content of the same parts: a planet of the chart, its rooms, a
dialogue file and a quest.
