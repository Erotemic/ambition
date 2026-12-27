# The inside of a railway car

**Status:** not started. Read from the source and the maps on 2026-12-26; nothing was run. Numbers with "tune" are first guesses.
**Related:** [trains that feel right](trains-that-feel-right.md) (motion, engines), [the railway](seamless-railway.md) (lines, timetable).

Jon (2026-12-26): "for the train cars, [...] we don't treat them like one-way platforms. We keep track of how you entered the interior of the car.
Otherwise, like just dropping down from the top platform, you should fall in front of it. So it like makes it a real 2.5D sort of thing. Oh, in the interior of the
car has painted windows. We can just use real windows for that. [...] you only get to the interior of the car if you go in through one of the side doors is the trick."

## The rule

A body is **in** a car or it is not. It goes in only through a door at an end of the car, and out only through a door.

| Where the body is | Floor of the car | Roof | What is drawn |
|---|---|---|---|
| Not in the car | Not there: it falls past, in front of the car | A one-way platform, as now | The near wall is closed and the body is in front of it |
| In the car | A floor | A ceiling: no jump out through it | The near wall fades |

So down and jump on the roof drops you in front of the train, onto the station platform (`PLATFORM`, 620) or the track (`RAIL`, 720), and the train goes on behind you.

## What happens now

- A coach is two one-way platforms that move (`SURFACES` in `generators/frontier/rail_line.py`): the floor (`coach_1`, y 608, 608 wide: 560 of coach and 48 of gangway) and the roof
  (`coach_1_roof`, y 480). A drop through the roof lands on the floor, and a jump from the floor goes out through the roof.
- The near wall is a cover (`rendering/covers.rs`, `cover` in `prop_sheets/frontier.ron`). It fades while a player's feet are in its box. It does not know how the
  player got there. A body that is not in the box is already drawn in front of it.
- The windows are paint. `coach` in `frontier_line_train.py` (sprite renderer) paints a grey-green pane with a fixed tan hill, so the land does not move past. `coach_outside` paints dark
  panes with the backs of seats.

## Step 1: real windows (art only; do it first)

In `coach`: make each pane a hole. Set its alpha to about 0.15 of the glass colour and remove the painted hill. Keep the frame, the middle bar, the blind and one
weak streak of reflection. The backdrop and the land then show and move past.

In `coach_outside`: make each pane a warm tint with an alpha of about 0.35 (tune). Remove the painted seats. The passengers and the lamps of the
cutaway show through it, because actors in a closed car are drawn just behind the cover.

Look at both in the 2D and the perspective view, by day and by night. If the perspective view cuts a pale pixel out or draws it opaque, use a full hole and draw only the
streak. In `coach_outside` also remove the door at each end ("A door at each end"), and carry the wall, the belt rail and a panel on in its place: a door that is only paint
looks like a way in. Look at the box cars' outsides (`loading_car_outside`) for the same.

Publish `frontier_line_coach_1`, `_2` and their two `_outside` sheets. The Night Mail uses the same coach. Look also at `frontier_belt_passenger` (the parked coach) for the same fault.

## Step 2: the cabin

Add a map entity `Cabin`: a box with `id`, `rides` (the platform that it moves with, or empty) and `doors` (`Left`, `Right` or `Both`). It is simulation data. Do not read the box from the
prop sheet: the simulation must not read a picture.

`rail_line.py` makes one for each coach: x 0 to 560, y 496 to 608, `rides` the coach. Split the floor surface in two: `coach_1` (0 to 560) and
`coach_1_gangway` (560 to 608). The gangway is an ordinary one-way platform for everybody. Coach 1 has only its east door: west of it is the engine. Coach 2 has both.

A platform that is a cabin's floor or roof names it: field `cabin`, and `cabin_part` of `Floor` or `Roof`. `Block` gets the same two facts, set in `as_collision_block`.

## Step 3: who is in

Add a component `InCabin { cabin: Option<String>, porch: Option<String> }` on each body, beside `BodyGroundState`. It is rollback state with a checksum.

- **Porch.** A body that stands on a gangway beside a door has that car as its `porch`. It keeps it in the air. Any other support clears it.
- **In.** A body with the car as its porch goes in when its middle crosses the door's line inward, with its feet not more than 4 px under the floor. Take the motion relative to the
  car. The porch is necessary: without it a jump on the station platform, in front of the train, would go in.
- **Out.** A body that is in goes out when its middle crosses the door's line outward. It is then over the gangway.
- A room change, a death, a respawn, a portal, a recall and a swap clear it. A blink and a dash do not: the door's line decides.
- A person who `rides` a coach is born in it. A body that the map places in the box of a `Cabin` is born in it.

**Collision.** One question, `Block::meets(in_cabin)`: a `Floor` meets only a body in that cabin; a `Roof` is `OneWay` for a body outside and solid for a body inside; any other block meets all. Ask it at
each place that now asks `matches!(kind, OneWay) && drop_through` (`collision_semantics.rs`, `movement/collision.rs`, `ledge_grab/runtime.rs`), and give those the body's `InCabin` with
the values that they have already. Do not make a world for each body: the belt has many bodies and one wide room.

## Step 4: what else asks

- **The near wall.** `open_covers_for_players` opens a cover that has a cabin when a driven body is in that cabin, and not by the box. The actors behind a closed wall are those in the
  cabin. A cover with no cabin (the huts and the longhouse of History) keeps the box.
- **Hits.** Two bodies touch only if they are in the same cabin, or both in none. `body_is_untouchable` asks about one body, so this is a new question about a pair, at the same callers. A shot and a
  thrown item take the `InCabin` of the body that let them go, and lose it at a door.
- **Talk and pick up.** The same rule: you cannot talk to a passenger through the wall.
- **A follower** goes in and out by the same door lines. Test the dog. If it stays outside, let it take its leader's cabin when both are within 60 px of the door (tune).

## Step 5: boarding still has to be easy

Now a player boards by a hop onto the coach's floor anywhere along it. After this change they hop onto a gangway (48 px wide) or the flat car, which stays open to all. Look at each
station: a gangway must stand over the platform when the train waits. If the target is too small, make the gangways 64 wide in `SURFACES` and in the art.

The way to the roof is the flat car's trunk and crates, as now. From the gangway the roof is 128 up and a jump rises 88: add a one-way step for the brake wheel (24 wide, y 544) on each
gangway.

Correct what boards in the old way: the `railway` autoplay, and the tests that put a rider in a coach (`grep -rn coach_1 game/ambition_app`).

## Step 6: the other cars

| Room | Cars | What to do |
|---|---|---|
| `frontier_night_mail` | a coach and two box cars, moving | As the belt |
| `frontier_belt_siding_west` | two brake cars and the parked coach, with one-way roofs | A `Cabin` with no `rides` |
| `frontier_freight_tail`, `frontier_freight_cars`, `frontier_rustler_head` | box cars in a still room | Look first at what the floor and the roof are made of. If the floor is the room's own, a body that falls in front lands on it also, and only the near wall needs the cabin |
| `train_lab`, `train_fight_practice` | copies | As their originals |

`frontier_line_box` has no inside. Leave it.

## Tests

In a small room with one moving coach (420 px/s) over a track:

- Down and jump on the roof: the body lands on the track, never on the floor, and the wall stays closed.
- From the gangway through the door: the body is in, stands on the floor, and the wall opens. A jump hits the ceiling.
- Out by the door: the wall closes and the body stands on the gangway.
- A jump on a platform in front of the door line, 12 px under the floor, does not go in.
- A swing outside does not hit a passenger inside, and a swing inside does.
- A rewind over a door line gives the same side. The train brakes with a body in the air inside, and it is still in.

**Done when** they pass, and a ride from Frontier Siding is filmed: board, walk through both coaches with the land moving in the windows, climb to the roof, drop in
front of the train at a station.

## Decided

The near wall has a door drawn at each end, facing the player. Those doors do not work, and a car does not get one (Jon, 2026-12-26: "there could be cases where those
doors work. I don't think the train cars are one of them."). Step 1 takes them out of the picture. Another building can have a door that faces the player.
