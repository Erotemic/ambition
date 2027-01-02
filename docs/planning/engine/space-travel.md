# Flight from the ground to space and to another planet

**State:** built for the Western: fly up in any outdoor room, cross space, and come down on the
Western, the little moon or the comet, with no scripted crossing. Eureka has a sky and its own
space. Later voyages are content. Small items are [open](#open).

## Design (Jon)

> "I think space should be fairly large and open, and the different worlds should be their own LDTK
> files [...] anywhere where there's like a ceiling opening could be somewhere where you could
> potentially land. It's basically a transition from the sky of one world into space, and then from
> space into the sky of another world. [...] the camera can rotate pretty much freely when you're in
> space, and then it aligns to whatever gravity field of the world that you're in." (2026-12-22)

- The flight is continuous. Set pieces with scripted crossings are rejected: they are loading
  zones.
- **Each world keeps its own level file and its flat ground.** Its surface is a ring of rooms: walk
  far enough one way, and you come back. No room wraps on itself, no room has tilted gravity, and
  nobody walks on a curve. The curve is only in the picture.
- **Only some dimensions are planets.** Science and the Western are. Math is not. Do not assume an
  answer for the others.
- **Each dimension has its own space** (2026-12-24). Only a gate goes from one dimension to another.
- **You land where you come down.** There are no landing spots.
- **The camera** turns freely in space and turns to the planet's down in its pull.

## S2, the sky over the ring

Code: `game/ambition_content/src/sky.rs` (the room source) and `presentation/sky.rs` (the picture).

- The openings are derived (`RoomSource::openings`, `RoomMetadata::map_origin`). New land needs no
  edit for the sky. A room under another room has no opening there, and an interior has none.
- Only flight goes up. A jump from a high ledge does not leave the room.
- The sky is about 8 times smaller than the country. The body keeps its share of the width of the
  opening (`LoadingZonePresentation::Boundary`).
- The picture is the real country: the largest cards and props of each room stand on the rim. Each is
  drawn straight on its place, and only the ground and the air bend.

### The country goes round the planet

Strips of the picture follow the bend of the planet. The ground follows the floors of the rooms.
Small objects stay upright. The cloud covers the exit to the ground.

## S3, space

- Space is one room for each dimension (`Planet::space`, `planets_in`). To add a moon, add an entry to
  `PLANETS`, a place in the chart, and rooms that join at both ends.
- A place at the top of a sky is one place in space (`Planet::to_space`, `to_sky`). A room source
  states where a body arrives and how its speed turns (`carried`, `carried_motion`). The planet, the
  stars and the body are at the same place on the screen on the two sides.
- A planet pulls toward its middle. Its pull ends above the sky. Between planets a body keeps its last
  down (`KeptDown`), and the next planet turns it only when the stick is let go.
- A room can state the frame of its views (`RoomMetadata::view_frame`), and the stick is read in the
  same frame.
- Scout is small in space. A ring marks the body, and an arrow points to each planet out of view.

### One flight across rooms

- A mount takes the arrival momentum of its rider at an open boundary. A door resets momentum. Warp
  slows the ship before descent.
- `FlightSideDistance` gives the distance for each unit of sky width. The flight steers and brakes
  in distance units, so the angle of a diagonal flight stays.
- Prepare the next room before the crossing. Keep the last picture until the next one is ready. If
  the device cannot hold a picture, fade through the cloud colour. Do not give a hit flash, a burst or
  a sound at the boundary.
- `ViewPullBack` and `ViewHaze` hide the change of scale between the land and the sky.
- If a boundary stops the ship for more than six frames on four CPUs, review early room activation
  with the [railway](../game/seamless-railway.md).

## S4, space from a chart

`sky/chart.ron` places the planets and names the fields of rocks. `sky/chart.rs` makes the rocks.

- A field states a middle, a reach, how thick it is, a seed and the shapes of its rocks. Each cell
  comes from the seed and its place, so each peer has the same rocks.
- All the rocks are in one room, with a limit of 512 breakables at one time. Cells become rooms
  ([addressed rooms](../../architecture/spatial-model.md#addressed-and-generated-rooms)) when space
  outgrows that.
- The way between two planets is clear: no rock is within 5,200 units of the line.
- Jon, 2026-12-23: "it would be kind of fun if space was basically a little asteroids minigame". One
  blow breaks a rock, and a wide one comes apart three times. A field is whole again at the next visit.

**The little moon** has the aliens, and "it can have effectively no consequences for the game" (Jon,
2026-12-23). Only the sky goes there. No gate has it.

## S5, the ship, warp and voyages

- Every run starts with Scout's ship (Jon, 2026-12-24). The menu brings it out and sends it away. It
  is a mount that encloses its rider. Inside, Scout has the controls of the ship only
  (`EnclosesRider::controls`), and nothing in the world reaches Scout (`DepthPlane::INSIDE`).
- Projectile selects the next planet. Hold Attack with the stick at rest to follow the course, and
  move the stick to steer by hand. Dash switches warp, if the ship has the drive. Guidance works
  without the drive. The nose points along the velocity.
- Warp is a timed effect on the ship (`NumericAttribute::Flight`), so it rewinds. It has a button and
  a name on the screen: speed with no button could not be understood.
- **A voyage is content:** a planet of the chart, its rooms, a dialogue file and a quest. The comet is
  the first one. Which voyage comes next is a story choice of Jon. A guest of a voyage is in one
  place at a time (`present_when` on each home placement).

### The air holds the ship back (Jon, 2026-12-29)

> "I feel like the NMS system has you go too fast through the atmosphere without boost."

The flight effect limits the ship most at the surface and less with altitude. It ends in space, and
warp removes it. Wind and the optional camera shake decrease in the same way. It applies only to the
ship.

## Checks

`the_western_sky_leads_to_space_and_back`, `a_flight_crosses_space_to_another_planet`,
`no_way_through_the_sky_leaves_a_dimension`, `a_flight_to_the_moon_and_back_is_one_flight.rs`,
`the_air_slows_the_ship_and_the_same_climb_rewinds` and
`three_guests_come_to_dinner_on_a_comet`. They fly with the player's controls, and most fly again
under rewinds.

## Open

- **The flight does not feel like one flight** (P0, in hand: agent 3). Jon, 2027-01-02: "the
  seamlessness doesn't feel good. Approaching a planet doesn't have the camera gradually rotate you
  such that you're aligned with gravity. You just kind of snap into the position. [...] The
  transitions are kind of like too short. It feels very discontinuous." The result: Jon can show the
  flight to a person as *No Man's Sky* in 2D.
- **Eureka's ring does not close on the ground.** The mine yard and the elevator station are its two
  ends. It needs one new stretch of land.
- The sky holds five turns side by side, with a wall at each far end. A lap that never ends needs its
  ends joined.
- The trains and the people are not seen from the sky.
