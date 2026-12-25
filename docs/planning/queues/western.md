# Agent 1: Western

**In hand:** the requests below (arrivals in a wall, the boxes of the Halfway
Trestle, the red room checks), then item 18 (2026-12-25, session
yardrat-agent-1, which has queues 1 to 4). Writes `frontier.ldtk`. Item 15,
stage 1 is on `origin/main`.

**Result:** the Frontier is a good place to run, jump and ride with no story
at all. Its trains take you somewhere. The first act then plays through it,
and its sky leads to space.
**Works in:** `frontier.ldtk`, its generator, Western dialogue, scenes and
resident lives, `KinematicPath` and the train code.
**Read first:** [level design guide](../../authoring/level-design-guide.md),
[level connections](../../concepts/level-connections.md),
[world composition](../game/world-composition.md#western-capital), and
`docs/storylines/worlds/western.md` in the private story repository.

## Now (2026-12-23)

- **Three train lines go round the belt** on one timetable, and stop at seven
  stations (`rail_line.py`): Halfway Siding to Dry Dock, Dry Dock to the
  Capital, and the Capital to the dunes behind Halfway Siding. A rider can go
  the whole way. The parked Number 9 closes the ring between the two ends.
- **The ride is a level.** A trunk on the flat car goes up to the roofs. Low
  bridges sweep a standing rider off; ropes warn of each one, and a crouch or a
  drop between the cars passes it. Mail cranes hold a bag that a jump from a
  roof takes (`rail_line.TRACKSIDE`). Two passengers sit in the first coach of
  each train, talk to each other and answer a traveler, and the talk goes on for as long as the ride.
- **Nine stretches have their own land:** Cinder Reach (a burnt cut, a hill
  with a crater, a lava tube), Red Mesa (a mine through a mountain, a halt in
  the rail tunnel, a climb to its top), the Capital Rail Cut (the wreckers'
  yard: a stack of carriages that the road goes up through, a sorting pit with
  a magnet crane, a drain below), Sage Basin (thorns that a traveler crosses
  on the backs of three walking tortoises, or goes under by a burrow; a tower
  up to the viaduct; an outlaws' camp behind brush in the cliff), Glass Flats
  (panes of glass over two pits, which hold a traveler who keeps going; a cave
  between the pits; the glass cutters' hoist up to the rails) and the East Dunes
  (a hotel buried to its eaves, whose roof is its front door: three floors with
  a lift, a fire escape, a cellar with a coal chute, a tank up to the rails; a
  sand yacht over a second dune to the bones of a sea beast), the Outer Salt
  Plain (a salt works: brine pans to cross on blocks, a quarry that a traveler
  leaves to the west by a chain of buckets or through a mine with a chapel in
  it, and a flooded way for a swimmer) and the West Salt Plain (a rocket sled
  on a trestle under two arches; a crack in the road down to a cavern of great
  crystals) and the Capital Freight Line (a parcel works in the viaduct's
  arches: a way over a bank of bins, trays on an overhead rail, a press, a sign
  that is a stair to the rails; under the bins the Dead Letter Office, with a
  pneumatic tube up). The base kit goes each way through all nine
  (`the_western_line.rs`).
- **The capital is a climb** (`capital_wards.py`). Its four wards are one city
  with no cut between them: great stairs join the streets, and the city railway
  crosses all of them on a trestle that a traveler can walk. The ways up are
  the roof ladders, the public lift, and a service way beside the lift; past
  the engine house is a door to the Civic Heights, and a ladder goes down from
  the arcade to the desert road. The base kit goes up and down
  (`the_capital_is_a_climb.rs`). The South Ward has a house lot for sale.
- **A stair of a ward meets its floors.** The end of the drawn stair can stop
  up to 40 px off the street; the generator moves the walked line onto it
  (`capital_wards.meet`). The route finder joins a stair and a floor only
  where they meet.
- **The high country joins Dry Dock to the capital on foot** (2026-12-24,
  `generators/frontier/high_country.py`). It is one room from the lookout over
  the Leaden Saddle to the terminus. The rock over a cave breathes out through
  holes, and each breath throws a traveler from one stack of a canyon to the
  next. The cave goes under the table; jets of the same air blow along its
  floor. A chimney goes from the table, through the cave, down to the top of
  Red Mesa, so the mesa's scaffolds join the road and the rails to it. East of
  the table a flume with a trolley over a gap goes to the capital, over the bed
  of a stream. At the still end of the cave is an outcrop, the field site. The
  base kit passes all of it (`the_high_country.rs`). A walker with no swimming
  can go from the capital to the field site.
- **The brine mills join the capital to Halfway Siding on foot** (2026-12-24,
  `generators/frontier/brine_mills.py`), so a traveler can walk the whole ring.
  A great wheel lifts a traveler to the first mill's gallery, and a ropeway goes
  over the lagoon to the second mill. Below, casks and a raft go the same way.
  The third mill has one pair of arms left, which rocks with who rides it. A
  salt cellar behind a cracked wall comes out on the plateau. The base kit
  passes it both ways (`the_brine_mills.rs`).
- **A swimmer jumps out of water** (2026-12-24): with the head out, a stroke is
  a jump. The route finder still has no way out of water, so a pool on a
  companion's way needs stones or planks.
- **The salt plains have scenery of their own** (`frontier_salt_plain_study`),
  and the capital stands on arched walls that go down to the road.
- **The bridge, the freight and the repair play** (`cutscenes/west.ron`,
  milestones `west.at_the_inn` to `west.repaired`). Bob waits at the trestle and
  walks across with Scout; the crew of a seized engine stops them, and Scout
  goes through the loose planks onto Rocq's robbery. The story ends that fight,
  whoever has the better of it. Scout wakes in Fia's workshop two days later,
  with the yard, the crew's empty bay and the inn to go back to.
- **The line has a state** (`world.set_region rail_<line> closed`, `degraded`,
  or `open`), which a save keeps. Each station has a signal for each of its
  lines. The robbery leaves a coal wagon on the rails at Cinder Reach and closes
  the Siding line, so Scout comes home from the capital by the road. The coal is
  in three heaps; when they are broken, Abel wires the Siding and the train
  comes, on time.
- **The belt is one room,** `frontier_belt`, from Halfway Siding to the dunes
  behind it, and a ride has no loading zone
  ([the railway](../game/seamless-railway.md)). The Number 9 is three more.
- **Five stretches are quiet on purpose:** those of Halfway Siding, Dry Dock,
  the capital, Copper Ward and the dunes west of the siding have a station over
  a flat road. A stretch gets its land from a module in `generators/frontier/`
  that `rail_belt.LANDS` lists.
- **The sheriff's case plays** (`cutscenes/west.ron`, milestones
  `west.witnesses_wanted` to `west.bear_over_the_horizon`). Sheriff Crook asks Scout
  for two witnesses in the workshop; they are in Sage Basin; the warrant is
  served in the salvage yard and Papa Bear fights it. The salt line is closed
  from her visit until he is in custody. The judge lets him go, and Oiler comes
  out to the yard. A scene that opens a talk ends there: the talk takes its
  presses only when no scene plays (`conversation.has` starts the next scene).
- **The outing has its fork** (2026-12-24). At the window of the shop, Scout goes
  to the Wet Whistle with Fia and Galwah (`west.at_the_whistle`,
  `west.after_the_whistle`), or out on the salt line with Oiler
  (`west.on_the_line`, `west.after_the_ride`; `generators/frontier/mary_ride.py`).
  On the ride one end of the box car shakes at half speed
  (`platform_looks.ron`: `hum`), two bandits stop the train at Copper Flats, and
  Scout knocks the rust off its damper. Both ways come back to the shop the
  next morning.
- **Scout has a home** (2026-12-24, milestone `west.at_home`). Oiler's building
  is the shop, a stair and the family's rooms on a loft
  (`generators/frontier/capital_home.py`), in pieces that can be moved or
  repeated. After an outing and a visit to the market or the yard, Oiler asks
  Scout up to supper, and Fia shows a cot that she built. The shelf over the
  cot holds a thing from each part of the act. Oiler and Fia then keep hours,
  and so do three neighbors: Rima, Nell and Merritt (`npc_lives.ron`).
- **The research plays** (2026-12-24, milestones `west.at_the_site` and
  `west.the_part_is_clean`). After a day in town Fia asks Scout to a site at
  the still end of the cave (`generators/frontier/field_site.py`). Scout throws
  samples into the outcrop, in any order and as often as they like. The rule is
  [`item_wells.ron`](../../systems/items-and-custody.md#wells): a thing of one
  stuff goes whole, and a joined thing loses one part. Then Fia brings out a
  part of a gate's controller. They tell Oiler at the table, and he starts on a
  replacement. The site stays, and the outcrop works for anybody who finds it.
- **A scene puts the trains where it needs them.** `world.wait_for_train` passes
  the time until a train is about to leave its first station, and puts all the
  lines on time; `actor.ride` puts a person on a car. A scene that slows a train
  puts it off its timetable, and at a shared station it can then stand in the
  same place as the train of the other line.
- **A role of a playing scene stands still,** unless a player drives it. A scene
  names a body that must fight or walk by its character, or by
  `placement:<id>` when the room has more of its character.
- **A scene can go on through the side of a room:** a body that crosses a
  `Continuous` side exit keeps its place, so a car carries its rider over the
  edge with no jump.

## Railway

15. **[Trains that feel right](../game/trains-that-feel-right.md)** (Jon,
    2026-12-24). A rider who jumps keeps the train's motion; an engine leads in both
    directions; wheels, smoke and sound follow the motion. Do stage 1 first: it is
    engine work in the movement core.
16. **The room is slow.** Agent 5 has it:
    [the frame cost of the belt](../engine/belt-frame-cost.md).

## The place

Give each stretch its own land and its own problem. The land makes the
obstacle: no floating platforms without a reason. The base kit (run, one jump,
sword) passes the main way. Better abilities find more.

9. **Reasons to look:** enemies that belong here, hidden places, finds, a
   parkour course, and a shortcut that opens from the far side.
14. **[People see what you break](../game/property-and-witnesses.md).** **The Wet
    Whistle has it (2026-12-24):** Mae keeps a bill for what a player breaks.
    Next are her angry step and the next rooms.

18. **Furniture at the size of the people** (Jon, 2026-12-24: "the scale of
    things is becoming more and more inconsistent"). The rule is
    [scale](../../authoring/level-design-guide.md#scale): a grown person is 70
    units. Oiler's shop and the home over it are done. Measure the others and
    fix what is wrong: the Wet Whistle, the livery, the Lie-Down Inn, the
    lobbies of the capital, the station houses.

## Story, on top of the place

The order is in `arcs/first-act-closure.md` in the story repository. Each part
waits only for the items named here.

| Part | Needs | Leaves behind |
|---|---|---|
| The trip for help | nothing: the field site and its research are there | Math Town as a real visit |
| The gate operation and its result | the parts above | Two gate towns that stay changed |

Rocq robs the freight, and Peyote Lean rides with him. Marshal Gallus of Dry
Dock is another character: do not give one the other's lines or art.

## Sky and space

Another session has items 11 to 13 now
([sessions without a number](README.md#sessions-without-a-number)); the
[space design](../engine/continuous-space-travel-spike.md) is the owner. The
land must not block it: keep the ring closed at its present size, and give each
outdoor place an open sky. The sky finds its openings from the rooms'
positions and open tops, so it needs no change to `frontier.ldtk`.

11. **Up from one stretch.** Fly up from the road until the sky becomes space,
    turn, and come down on another part of the same stretch, with no cut.
    **Built 2026-12-23** as a trial of two stretches; item 12 replaces it.
12. **A band of sky** over the whole ring, so that where you fall decides where
    you land. **Built 2026-12-23:** turn on flight in any outdoor room and go
    up. The room changes at the boundary. Of rooms one over the other, the
    highest is the one you land in: over the capital, its wards.
13. **The seam to a second world.** **Built 2026-12-23:** over the sky is
    space, with Eureka and the aliens' little moon in it. Scout's ship can be called and flown there. The first voyage is dinner on a comet.
    **Jon, 2026-12-24: the flight to Eureka must go.** See item 17.
17. **[Each dimension has its own space](../game/space-by-dimension.md).** A flight
    from the Western reaches the moons of its gas giant, and never Science. Only a
    gate goes between dimensions.
18. **[From the ground to another planet with no cut](../game/unbroken-space-flight.md).**
    Each boundary now fades to black and stops the ship dead. The plan is designed step by
    step, one commit for each. Steps 0 to 5 do not wait for item 17. Steps 1 to 3 are small: do them first.

## Order

Alternate: one railway or place item, one story part.

## Acceptance

- A headless run boards at Halfway Siding, rides, gets off at Dry Dock and
  walks back by the road, with the player's own inputs.
- A run with the base kit passes each stretch both ways, and each stretch has
  something that this run did not reach.
- Frames of each stretch from its entry, its middle and its high point look
  different from the other stretches.

## Requests

- **Move the arrivals that are inside a painted wall** (static review S56). The map
  validator now warns of 10 in `frontier.ldtk`. The worst is
  `frontier_freight_tail_rail_west`, 16 px in.
- **Put the gate guards at a gate** (agent 3's fight; the story's gate
  operation). Copy the three `EnemySpawn` rows and the drain from the practice
  room (`generators/gate_guard_practice/make_specs.py`). Keep the distances: a
  guard notices a body up to 360 px away, through walls, and the one at the
  post up to 480 px. The post guard stands at the lip of the post, or its shots
  end in the post.
- **Put the fight on the moving train in the story** (agent 3's fight). Copy
  the cars, the outlaws and the strip under the train from
  `generators/train_fight_practice/make_specs.py`, and the two `train_fight_*`
  scenes from `cutscenes/sandbox.ron`. The scenes set one flag for each ending:
  `train_fight_won`, `train_fight_held_out`, `train_fight_fell`. Keep the train
  at 140 px/s: a body in the air does not keep the speed of its car, and Scout
  has 270 px/s there. Keep the gaps at 72 px.
- **Give an outing a companion.** `actor.follow <who> player goes_on_its_way`
  is enough: the companion fights for Scout, leaves when it is hurt badly, and
  mends ([a companion](../../systems/character-journeys.md#a-companion)). Bob
  does this on the freight in `scout_and_a_companion_on_the_freight.rs`.
  A companion does not climb ladders: the route finder has no leg for one
  (`navigation/graph.rs`). In the capital it needs the stairs or the lift.
- **Two hard-edged boxes in the gulch of the Halfway Trestle.** (2026-12-25, seen in a
  screenshot) `frontier_siding_trestle`: behind the trestle, a flat rectangle of rock about
  550 by 130 px hangs in the air at x 1016 to 1570, y 1207 to 1337, and a second one is at the
  west side, at the floor. They come from its scenery (`frontier_high_rail_belt_study`), not
  from the map. See them with `capture_scene frontier_siding_trestle 1200,768 OUT.png 1280x820
  --renderer perspective --fit-room`.
- **Three checks of rooms are red.** (2026-12-25) `no_room_has_out_of_bounds_entities_or_spawn_in_solid` names
  breakables inside solid blocks in seven rooms, for example `metal_detector_lab` and `noodly_belfry`.
  `the_high_meadow_dog_can_stop_reverse_and_replan_on_the_grade` sends the dog to a place that is not on a
  surface for its body. In `dive_drill_lunges_through_the_targets` the dive stops 42 px before the slug.
