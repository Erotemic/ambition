# Each dimension has its own space

**State:** PLANNED, not started.
**Direction:** Jon, 2026-12-24: "going into space should not let you travel between
western and science. They are different dimensions, there is no space connection.
Western can go to the other moons around the gas giant (maybe the gas giant
itself later)."
**Queue:** [Western, Sky and space](../queues/western.md#sky-and-space), item 17.
**Replaces:** the flight from the Western to Eureka in
[S3 of the space design](../engine/continuous-space-travel-spike.md#s3-space-and-a-second-planet).

## The rule

A flight through space stays in its dimension. **Only a gate goes from one
dimension to another.** This is also what makes two dimensions two
([D2](../../storylines/cannon_expansions.md): no path through space or time joins them).

| Dimension | In its space |
|---|---|
| **Western** | The Western, the little moon and later moons, all round the gas giant. The comet, unless Jon puts it in another place |
| **Science** | Eureka, alone for now |

## What is there now

All four places are in one room, `sky/space`:

- `PLANETS` and `SPACE` (`game/ambition_content/src/sky.rs`): one list, one address.
  `sky_over` gives each sky the same way out.
- `sky/chart.ron`: one chart, with the gas giant and both fields of rocks.
- `sky/warp.rs`, `sky/rocks.rs` and `presentation/sky.rs` compare a room with
  `SPACE` and then read all of `PLANETS`.

## Stage 1: two spaces

1. Give each `Planet` the address of its space. Keep `sky/space` for the Western,
   so that a saved place stays good, and add one for Science.
2. Make the chart a list of spaces. Each has its size, planets, fields and
   (Western only) the giant. `eureka_drift` goes to Science and `shepherd_belt`
   stays. Put Eureka near the middle of its own, smaller space.
3. Make each reader ask for the planets **of this space**: the wells, the ways
   down, the arrows to a planet, the clear lanes, the slowing of warp, and the
   down that a drifting body keeps. Look for each use of `PLANETS`.
4. A saved place or a checkpoint in the old room near Eureka must load in a good
   place. Check if a save can hold one at all.

**Tests** in `the_western_sky_leads_to_space_and_back.rs`:

- `a_flight_crosses_space_to_another_planet` flies to Eureka. Fly it to the little
  moon, with and without rewinds. The tests in `warp.rs` use
  `PLANETS[0]` and `PLANETS[1]`: use two places of one space.
- New: from each sky, follow each way out and down. Each place it reaches is in
  the same dimension.
- New: from Eureka, go up to space and come down on Eureka.

## Stage 2: the comet's dinner

`comet_dinner` needs a guest from "the orange one, the blue one, and the little green
one". The blue one is Eureka, which the comet can no longer see.

- **Default, with the least change:** the comet stays in the Western's space. The
  Patent Clerk and Carl come through a gate first and then by ship, off the
  screen as now. Change the lines that say Eureka is in the comet's sky: the
  hermit's list of three and his "blue one" line (`comet.yarn`), and Carl's "Every one of us can see home from this
  table".
- **The quest's first step breaks too.** In Eureka, Carl saw the comet in his
  telescope and says "Straight up from here, and keep going" (`eureka_stargan`,
  `eureka.yarn`). He can have seen it on a visit to the Western, and he must send
  the player there: through the gate, then up.
- **Jon can choose instead** a third guest from another moon, when there is one.

`the_man_who_lives_on_a_comet` plays the whole quest. Keep it green.

## Stage 3: more moons (content, not selected)

A moon is an entry in `PLANETS`, a place in the chart, and rooms that join at both
ends, as `alien_moon_flats` and `alien_moon_shelves` do. Which moons, and who lives there, is
Jon's choice. The gas giant is a picture with no pull. It can become a place later:
do not build for it now, and keep the moons' lanes clear of it.

## Then correct the pages

The space design (its state and S3), SM18 in [story mechanics](story-mechanics.md),
and the Western queue's item 13 say that a flight reaches Eureka. Each has a note that
points here. Replace the note with the new fact, and delete this page.

## Done when

- No flight, warp or fall goes from a Western room to a Science room or back.
- The Western still reaches the little moon and the comet, and Eureka still has a
  sky and a space.
- The comet's dinner can be finished, and no line says that two dimensions share a sky.
