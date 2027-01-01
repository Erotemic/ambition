# Rain and thunderstorms

**State:** steps 1 to 8 are built (2026-12-25). Step 9 is open. Nobody has played it or listened to it yet:
the sounds were checked by their levels and spectra, and the choice of each by a run of the game. Seen in frames: Hobford and Math Town by day, at night, in a storm, in a strike, and after rain, in 2D and 2.5D.
Not looked at: a split screen, the Low tier, a `Shelter` room, `Reduced` and `Off` flashes, and the weather of the
clock. The cost is not measured in a release build.
**Direction:** Jon, 2026-12-25: "a plan for implementing weather specifically rain". Then: "I'm talking
more about the visuals and how it lands on buildings and feels like you are in a rainstorm or
thunderstorm".
**Queue:** [Tables and bands](../queues/tables-and-bands.md), item 7 (that agent has room for it).
**What the frames changed** (the code has the last word):

- A thin ledge keeps the rain off for 100 px below it, and then the rain is seen again. Without this, the street
  below a high viaduct was dry. Ground 72 px thick or more is rock, and all below it is dry; so is all below a roof.
- The haze is a layer of its own, before the far hills.
- The drops on a roof are spread down the face of its tiles.
- A story holds the weather with `world.set_region weather_<climate> <clear|drizzle|rain|storm|after>`, and any other
  state lets it go. There is no `set_weather`. The condition is `world.weather <climate> <dry|rain|storm>`.
- The sound is in `rain/sound.rs`. What is above the ears is the ground and the ledges of the room, and a `Shelter`. A house
  behind the player is not above them.
- Rooflines are one table by kind. `scripts/regen/rooflines.py --add KIND` adds one.

**Method:** the code was read at `9685de8207`. Nothing was built and no frame was made. A number
marked **tune** is a first value to look at in the frames. The other choices are made: change one only
when a frame or a test shows that it is wrong, and write why here.

## The feel, in order of worth

1. **Rain is at three depths.** Thin rain falls behind the houses, rain strikes the roofs, and long
   drops fall in front of the player.
2. **Each drop ends on something**: a roof, the ground, water, a head. There is a splash there,
   and no rain under it. To stand below a ledge is to be out of the rain, and you hear it.
3. **The water goes on.** It runs from the eaves, lies in puddles that show the lamps, and still drips
   when the rain has stopped.
4. **The air is grey.** The sky closes, the far things fade, and the windows light up by day.
5. **Lightning shows the world for a moment.** The houses are black against a white sky, the drops
   seem to stop in the air, and the thunder comes later.

## What is there now

| Thing | Where | Use |
|---|---|---|
| The light of the hour, one veil for each view, with lamps | `rendering/daylight.rs`, `light_the_world` | storm light and the flash |
| Things in the air of each view | `rendering/ambient_motes.rs`, `mote_at` | the same field that wraps round the camera |
| What each camera shows | `ViewSights` in `rendering/per_view.rs` | the place of the rain |
| Meshes built on the CPU, with a colour at each corner | `Tris` and `mesh_of` in `folded_mesh.rs` | all of the rain |
| Lightning shapes | `lines/strands.rs`: `bolt`, `ribbon`, `glow` | the bolt in the sky |
| Looping sounds | `SfxLoopWriter::hold` and `stop` | the bed of rain |
| Shake, and the player's flash setting | `CameraShakeState::kick`; `FlashIntensity::multiplier` | thunder and flashes |
| `--hour H@TICK` | `capture_scene` | the way to look at each step |

**The gap:** in Hobford and Math Town the houses are `Prop` pictures. Most of them have no collision, so
nothing in the game knows where a roof is. Step 2 gives it that.

## Decided, and why

- **Meshes, not a shader.** Each depth of rain is one small mesh for each view, built again each
  frame, with the plain `ColorMaterial`. So Android draws the same rain (its 2D materials are off), and
  each drop can end exactly on a roof. About 300 drops are 1,200 corners.
- **Do not use the `FoldedMesh` component.** It cuts a mesh at each portal in its bounds, and the bounds of rain
  are the whole view. Make `mesh_of` `pub(crate)` and draw its result with
  `PreparedPlanarMesh<ColorMaterial>`.
- **No entity for each drop,** and nothing in the simulation. A drop is a function of its number and the time.
- **Rain does not change how the ground feels.** No slip, no damage.
- **Sizes are for a view 720 high.** `k = sight.size.y / 720`. Multiply each size and speed below by `k`,
  so rain looks the same when the camera pulls back.

## Step 1: rain that falls and lands

New `crates/ambition_render/src/rendering/rain/` with `cover.rs`, `sheets.rs` and `mod.rs`.

```rust
/// The weather over a room, each part from 0 to 1.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Sky { pub rain: f32, pub storm: f32, pub cloud: f32, pub wet: f32 }

/// The weather that a tool or a test asks for, over that of the clock (step 8).
#[derive(Resource, Default)]
pub struct AskedSky(pub Option<Sky>);
```

Add `capture_scene --weather drizzle|rain|storm`, which sets `AskedSky`: rain 0.3, 0.7 and 1.0, with
cloud 0.6, 0.9 and 1.0, wet 1, and storm 1 for the last. Until step 8 this is the only source.
Outdoors is a room whose theme is in `game_look.daylight.under_the_sky`.

### Where a drop lands: `Cover`

Build it each frame for each view, for what is in the view or over it. It is then right for a wall that broke
and for each wind, and there is no cache to clear.

```rust
pub enum Lands { Ground, Roof, Water, Body }
/// For each lane of falling rain, the first thing that it meets. World space, +y down.
pub struct Cover { first: f32, lane: f32, slant: f32, land: Vec<Option<(f32, Lands)>> }
impl Cover {
    pub fn add_line(&mut self, a: Vec2, b: Vec2, what: Lands); // keeps the least y in each lane
    pub fn add_box(&mut self, min: Vec2, max: Vec2, what: Lands); // the top edge and the windward side
    pub fn under(&self, p: Vec2) -> Option<(f32, Lands)>;
    pub fn open_at(&self, p: Vec2) -> bool; // nothing over p
}
```

- `slant` is how far rain goes to the side for each px down. The lane of a point is
  `u = p.x - slant * p.y`. A lane is `8 k` wide.
- `add_line`: go over the lanes from `u(a)` to `u(b)`, and mix `y` between the ends.
- From the live `RoomGeometry`: the boxes of `Solid`, `BlinkWall`, `Barrier` and `OneWay` blocks, each segment of a
  `Solid` or filled chain and of its `earth`, and the top of each water region. Skip what is
  below the view. **Do not skip what is over it:** it stops the rain.
- Do not use `SolidGrid`. It has `Solid` blocks only, and its 16 px cells lose a thin platform.

### The three sheets

| | Far | Roof | Street |
|---|---|---|---|
| Z | -14.0 | `SCENERY_Z_FRONT + 0.01` | `WORLD_Z_FX + 9.0` |
| It is | behind blocks and houses, over the sky | before the houses, behind the cast | before the cast, under the veil of the hour |
| Lands on | ground | ground **and roofs** (step 2) | ground **and heads** (step 3) |
| Fall, px/s | 700 | 1,150 | 1,500 |
| Length and width, px | 14, 0.8 | 24, 1.2 | 38, 1.7 |
| Alpha at rain 1 (tune) | 0.16 | 0.26 | 0.34 |
| Part of the drops | 0.45 | 0.30 | 0.25 |
| Splash | no | yes | yes |

The street sheet passes in front of a house wall and lands on the road. That is correct: the player
is in the street, and the house is behind them. The roof sheet makes the house look wet.

Drops for each view: `rain^0.7` times 0 at Potato, 90 at Low, 200 at Medium, 360 at High and 560 at Ultra (tune).
Potato still has the light, the sky and the sound. The colour is `(0.74, 0.82, 0.94)`.

For drop `i`, with `dice` as in `ambient_motes.rs`:

```text
field = sight.bounds(), 0.15 of its height larger on each side
fall  += v * dt            f64, kept for each view and sheet; dt from PresentationTime
drift += v * slant * dt
p     = field.min + rem_euclid(home(i) * size + (drift, fall) * pace(i) - field.min, size)     pace 0.85..1.15
land  = cover.under(p)
p.y <  land             -> draw from p back along (slant, 1) for the length; cut it at land
p.y >= land, by < 0.12 v -> draw a splash at the lane's place on land, of age (p.y - land) / v
else                    -> draw nothing
```

So a splash is where that drop came down, and nothing remembers it. Convert world to Bevy at the end
as `mesh_of` does: `(x, -y)`, with the entity at `world_to_bevy(room, ZERO, z)`.

- **Splash on ground, roof or head:** two thin triangles that open up and outward to 5 px in 0.12 s, and fade.
- **Splash on water:** a flat ring of 8 segments that opens to 14 by 4 px and fades.

### Wind

`slant = 0.12 + 0.10 * rain + gust`, and `gust` is `(0.05 + 0.16 * storm) * noise(t * 0.25)`, with smooth noise in
-1..1. The side it comes from is a constant of the climate. Keep `drift` as a sum, as above: a drop that takes
its place from the present slant alone jumps when the wind changes.

**Tests** (`cover.rs`, `sheets.rs`): a drop over a ledge ends on the ledge, and none is drawn under it; with a slant, the
dry part moves to the side away from the wind; a thin one-way platform stops rain; a roof over the
view stops rain in the view; a change of slant moves no drop more than its fall in one frame; two views of two
rooms each have their own rain.

**Look:** `intro_hobford` at hour 14, with 12 frames in a row, at Low and High. Look in the 2D
view and in the card view (`card_view.rs` has its own depths: a new mesh needs its band there).

## Step 2: rain on the roofs

**A roof is a line, measured from the art.** New `scripts/regen/rooflines.py` reads the first frame of each prop kind that
asks for one, with `PublishedFrames`. It cuts the frame in 64 columns, and writes how far
down the first pixel of alpha 128 or more is, as a part of the frame's height, or `-1` for an empty
column. The result is `game/ambition_content/assets/data/rooflines.ron`, which is checked in: a machine
with no art can then test it. The art must be there to run the script.

A prop row says what rain does to it, in `prop_sheets/*.ron`:

| `rain:` | Meaning | First kinds |
|---|---|---|
| (none) | rain passes it | all the others |
| `Roof` | the roof sheet lands on its line | `hill_village_cottage`, `_upper_cottage`, `_smithy`, `_inn`, `_guild_hall`, `_watch_tower`; each `math_house_*`; `workshop_slate_*` |
| `Shelter` | its box stops **all** sheets | cut-open rooms in an outdoor level (`fantasy_interior_bay_sage`), awnings |

A `Roof` kind with no row in `rooflines.ron` is a content error.

In `Cover` for the roof sheet, put the line on the **drawn quad** of the prop: `custom_size`, `Anchor`, both flips
and the `Transform`. Do not use the prop's box: `prop_sprite_geometry` draws at another size. Add a
line between two columns only when both have a roof.

Add two things that make a roof look struck:

- **Spray.** A soft band 7 px high on each roof and ground line in the view, colour of the rain, alpha
  `0.22 * smoothstep(0.35, 1.0, rain)` at the line and 0 at its top. It is the best thing here for its cost.
- **Water down the slope.** On a roof line steeper than 0.15, one bright dash of 6 px for each 48 px, that goes down
  the slope at 90 px/s, and only when `rain > 0.5`.

**Tests:** the line of a flipped prop is flipped; the roof sheet ends on the line and the street sheet does not;
a `Shelter` stops the street sheet. Test the script with a small drawn triangle.
**Look:** `intro_hobford` (the cottage at x 256, the inn at 1456) and `math_town_street`, close. Splashes must be **on**
the tiles, not over them.

## Step 3: water that goes on

- **Heads.** Add the top of each presented body in the view (at most 16) to the street sheet's cover, as
  `Lands::Body`. A wide hat then keeps the rain off who is beside it.
- **Eaves.** An eave is an end of a roof line, or a place where it falls more than 24 px, and each open end
  of a block or one-way at least 64 px wide. From each, draw drops of 5 px that fall with gravity (1,900 px/s²) to the cover
  below, with a splash. Each eave has `1 + 5 * wet` drops a second, and its own phase from `dice`. At rain over 0.75 it is
  a broken string of water. Eaves read `wet`, not `rain`, so they drip after the rain.
- **Wet ground.** On each open ground line: a dark band 9 px deep, black at alpha `0.20 * wet`, and on
  it a line of 1.5 px in the colour of the sky at alpha `0.35 * wet`.
- **Puddles.** On each flat run of 120 px or more, one place for each 220 px, from `dice` of the room and
  the place. A flat lens, 40 to 110 px wide and 6 deep, that grows with `wet`. Rain that lands
  in one makes the water ring.
- **Lamps in the puddles.** For each lamp of the room (`room_lamps`) less than 420 px above a puddle and less than 160
  to its side: a smear of the lamp's colour, 10 px wide, that shakes by 2 px. This is most of what a wet street
  at night is. There is no true reflection.

**Look:** `math_town_street` (37 lamps) at hour 22; and one frame with rain 0 and wet 0.6.

## Step 4: grey air

1. **The sky closes.** One quad for each view at z -14.6, over the parallax and under the blocks: colour
   `(0.46, 0.50, 0.57)`, alpha `0.70 * cloud`. The painted sky does not change.
2. **The far things fade.** On it, a haze from nothing at the top to alpha `0.35 * rain` at the bottom of the view.
3. **The light.** In `light_the_world`, multiply `light` by `mix(WHITE, (0.66, 0.72, 0.82), cloud)`. Light is
   then under `DAY_BRIGHT`, so the lamps come on by day with no more code.
4. **Android** has a clear sprite for the veil. Put the grey over the hour's colour there with alpha
   `0.30 * cloud`.

**Test:** `cloud` 0 gives the same material value as now. **Look:** hours 8, 14 and 22, dry and in
rain. A player must still read each enemy and each ledge at 22 in a storm. If not, make the light less dark,
not the rain less.

## Step 5: lightning

A strike is a function of the clock, so each view and each machine with that clock agrees:

```text
slot   = floor(seconds / 9)                    seconds = timetable_seconds(clock, cycle)
strike = dice(slot, 1) < 0.65 * storm
at     = slot * 9 + 1 + 4 * dice(slot, 2)       never less than 5 s from the next one
far    = dice(slot, 3)                          0 is over you, 1 is far away
side   = dice(slot, 4)                          where in the width of the view
```

Move `timetable_seconds` from `trains.rs` to `ambition_time`, and call it from both. `AskedSky` uses the same strikes.

**The flash** `f(t)`, times `1 - 0.55 * far` and `FlashIntensity::multiplier()`:

| t, s | 0 | 0.05 | 0.11 | 0.16 | 0.22 | 0.60 |
|---|---|---|---|---|---|---|
| On | 0 | 1.0 | 0.35 | 0.85 | 0.55 | 0 |
| Reduced | 0 | 0.4 | 0.7 | 0.9 | 1.0 | 0 |

`Reduced` is one slow swell with no flicker. `Off` changes no light: the thunder is there. A strike has at most two
peaks, so there are never three flashes in a second.

What it does, all in one frame:

- The light goes to `mix(light, (0.93, 0.96, 1.0), f)`. The night veil lifts, and the whole street shows.
- The sky quad goes to `mix(grey, (0.86, 0.90, 1.0), f)`. It is behind the houses, so they go dark
  against it. This is the picture to get right.
- The alpha of each drop is multiplied by `1 + 1.6 * f`.
- **A bolt**, when `far > 0.35`: `strands::bolt` from the top of the view to 0.55 of its height, with 3 forks, drawn with
  `ribbon` and `glow` at z -14.5, for 0.22 s. The seed is the slot. A near strike has no bolt: it is over
  the view, and the light is stronger.

**Tests:** the same clock gives the same strike; two strikes are 5 s apart or more over 10,000 slots; `Off` never
changes the light; the clock stops, and the flash stops with it.
**Look:** seven frames over one strike at hour 22, in Hobford and in Math Town.

## Step 6: the sound

Rain is half sound. New recipes in the `ambition_sfx_renderer` submodule, with ids in `ids.rs`:

| Id | Sound |
|---|---|
| `ambient.rain.street_loop` | light rain on stone and leaves |
| `ambient.rain.downpour_loop` | a full, low roar, with near drops |
| `ambient.rain.roof_loop` | the same rain from below a roof: dull, with taps |
| `ambient.rain.eaves_loop` | slow drips on stone |
| `ambient.thunder.crack` | a tear, a blow, then a roll of 4 s |
| `ambient.thunder.roll` | a far, low roll of 6 s, with no start that you can hear |

Loops are 8 s or more, with a clean join. `hold` has no gain, so use one loop for each strength, and let a new id
under the same key cross-fade (1.5 s). Two keys: rain and eaves.

- Choose for the **first** local view, at the place it follows. Not `open_at` there: `roof_loop`. Else `rain > 0.55`:
  `downpour_loop`. Else, over 0.02: `street_loop`. Go back from a downpour only under 0.45.
- `eaves_loop` when `wet > 0.15` and `rain < 0.2`.
- A room that is not outdoors, but whose theme its climate lists under `roofs`, has `roof_loop`. So it rains
  on the inn while you are in it.
- **Thunder** comes `0.15 + 4.5 * far` seconds after the flash: `crack` under 0.35, else `roll`. A near one also
  does `kick(6.0 * (1 - far))`. Keep the time of the last thunder, so a rewind does not play it twice.

T-71 in the Art dimension counts from the light to the sound. Now a player can.

**Tests** with written messages, as in `gate_portal_audio.rs`: a step below a ledge changes the loop; there is one hold
for one key in a split; one strike gives one thunder, after its time.

## Step 7: the first and the last minute

The order is what makes a storm arrive. Over one hour of the game (60 s):

| | Comes | Goes |
|---|---|---|
| `cloud` | 45 s before the rain | 40 s after it |
| Wind | 15 s before: motes and, later, plants | with the rain |
| `rain` | few drops for 12 s, then up in 15 s | down in 25 s |
| `wet` | full after 40 s of rain | dry 150 s after |
| `storm` | 30 s after the rain starts | 40 s before it ends |

A storm is heard before it comes: in the 45 s of cloud before one, `storm` is 0.4 and each strike has
`far = 0.9`.

## Step 8: when it rains

Keep this small. **Weather is computed from the day clock and is not stored.** The trains do the same. So a save, a
rewind and each live room agree, and there is no new state.

New `crates/ambition_time/src/weather.rs`, and a `weather` block beside `day` in `ambition_rules.ron`:

```ron
weather: {
    "hobford": (
        themes: ["hobford", "hobford_woods"], roofs: ["fantasy_timber_interior"],
        chance: 0.35, hours: (2, 5), strength: (0.35, 1.0), storms: 0.35, wind: -1.0, dry_days: 0,
    ),
    "math_town": (
        themes: ["math_town"], roofs: ["math_interior"],
        chance: 0.20, hours: (1, 3), strength: (0.25, 0.7), storms: 0.15, wind: 1.0, dry_days: 0,
    ),
},
```

- Each day has four parts of six hours. In each part, `dice(climate, day, part)` against `chance` says if it rains, and
  more dice give the whole hour it starts, its length (it ends in its part), its strength, and if it is a storm.
  With these values it rains about a fifth of the time in Hobford.
- `Climates::sky(theme, seconds) -> Sky` looks at the part before, this one and the next, and takes the greatest of each
  value under the times of step 7.
- **A story can hold the weather.** `world.set_weather(climate, state)`, with `clear`, `rain`, `storm` or `free`, writes a
  flag `weather.<climate>.<state>` as `world.set_region` does. The flag has priority over the clock. A held storm starts and
  ends at once: a scene hides that with a cut.
- `world.weather(climate, state)` is a condition, beside `world.day_phase`, for dialogue and scenes.
- `dry_days` is how many days from the start of a game have no rain.
- **Check the opening.** Each story room of the first day that needs a clear sky holds `clear`, or `dry_days` is 1.

**Tests:** the same day gives the same weather; rain ends in its part; over 2,000 days the share of rain is near the
authored one; a held state has priority; a wait to the next morning gives the weather of that morning.

## Step 9: later, each one alone

- **Residents go in: BUILT, 2026-12-25.** A schedule can say `in_rain` (a climate, hours and a place), which is
  before each window of the day (`Observation::Raining`). Gherkin goes to the inn: his stall has no roof. Give it to
  another resident who works in the open.
- **A guest has the host's hour: BUILT, 2026-12-25** (`HostDay`, beside `HostTick`), and so its light and the weather of
  the clock. Not looked at: a weather that a story holds is a world flag, and a guest may not have it.
- **Plants move in the wind: BUILT, 2026-12-25** (`rendering/wind.rs`). A prop sheet's `sways` says how far its picture
  leans. A scenery card bends in its shader in the 2.5D view, and a plant that is a prop turns about its foot in each
  view. Calm air moves them a little, and a storm moves them the full amount. Seen in frames of `intro_high_meadow`,
  calm and in a storm. A card does not bend in the 2D view. Hanging signs do not move yet: they turn about their top.
- **More climates:** the moor, the sea coves, `history_monsoon`, and dust in the West, which is not rain.
- **[Rain on the sprites](rain-on-sprites.md)** is in Ultra (`76248c60b9`).
  The limits are 24 characters, 24 props and 12 extra composed rigs.
  [CPU measurements](../../../dev/ambition_dev_measurements/summaries/rain-and-door-lookups-20261230.md)
  cover selection and tags. Measure composition on hardware.
- **Drops on the lens** in a storm. Only if the frames ask for it.

## Limits

- Far houses in the painted backdrop take no splash. The far sheet passes before them.
- A roof line is from the first frame, so a roof that moves (a mill's sails) is not a `Roof`.
- Rain falls toward the bottom of the room, whatever the gravity is there. No outdoor room has another gravity in the first two climates.
- Moving platforms are not in the cover. Add their boxes if a frame shows rain through one.

## Cost

Measure `hobford` and `math_town_street` at Medium, dry and in a storm, with the captures of
[the belt plan](belt-frame-cost.md). **The aim is under 0.5 ms on the CPU for each view** (tune). If it is more, first
make the lanes 16 px wide, then cut drops. By day, rain also turns on the lamps: measure that alone.

## Done when

- In a frame of Hobford in a storm there is rain behind the houses, on the roofs and before the player.
- No drop is drawn under a ledge or in an open room, in a split and in both views.
- A night strike shows the street, with the houses dark against the sky, and the thunder comes after.
- The three flash settings are correct in the captured frames.
- A dry room has the same picture as before, and costs nothing: no mesh and no system work past one check.
- The commit of each step has its frames, and says that nobody has played it yet.
