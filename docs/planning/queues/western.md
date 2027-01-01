# Agent 1: Western

**In hand:** nothing.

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
- **The locomotives are people** (`frontier_line_locomotives.py`; who they are is
  in `_locomotive_liveries.py`). Tomas Thomas pulls the Siding line, Jack Nimble
  the Mesa line, and the Contrary Mary the salt line. Each stands up at a stop of
  9.5 s or more, and is folded again before the timetable takes it away
  (`stands_up` on its platforms). It waits until nobody is on it. `LOCO_RIDERS` in
  `rail_line.py` changes that to `drop` or `crush`. A scene can do the same to any
  train with `world.change_train`. Humpty Dumper
  pulls the salt train west (`rail_line.LOCO_WEST`): the same drawing, with
  `mirrored` in its look. Tomas Thomas has nobody at the other end: at each end of
  his line he stands up, walks along the far side of the coaches, and folds at the
  other end of the train (`rail_line.turning`; the walk is the last two words of
  `stands_up`). Those who will not get off him fall off when he must go.
  Jack Nimble has nobody at the other end either, and flies there over his train on
  the jets in his shoes (`rail_line.FLIES`, `flies` in `platform_looks.ron`). Miss
  Muffler and Georgie Porter have no train now, and are only in the Hall. Wee Willie Clinker pulls
  Anthony Thracite's freight west on the High Belt.
  You can talk to each one while it stands (`rail_line.voice`; the lines are in
  `dialogue/sandbox/frontier.yarn`).
- **The High Belt goes round the planet, over all of it** (`high_belt.py`, room
  `frontier_high_belt`, art `frontier_high_belt.py`). A lift goes up to it from
  the mesa top (Saddle High) and from Civic Heights (Capital High). Anthony
  Thracite's freight has it for itself, with a stop under the coaling stage, where coal
  falls into his hopper while he is `here` (`rendering/train_times.rs`). The coal
  is from a small moon that is moored over the track (`high_belt.coal_works`,
  art `frontier_coal_moon.py`): a tower, a chain of buckets, a belt that runs
  against the traveler, and a mine to climb through to its flag. Its music is
  `one_click_missing`: the rail click is the beat, and each bar leaves out one click. The
  belt is a line in the sky of each room that shows `frontier_planet_sky`.
- **No train waits beside a track, and no two tracks run side by side** (Jon,
  2026-12-27: "I don't want parallel railways with a lot of overlap"). More
  traffic gets a line at another height. `rail_timetable.check` refuses a timetable that puts two
  trains on one track. `python3 rail_line.py` prints the timetable. Each large
  station has a board that counts down to its trains. A signal is at stop, and
  clears for a train that is about to leave. Both read the live train
  (`rendering/train_times.rs`): `{train <platform> <east|west>}` in a sign, and
  `world.flag_set train.<platform>.<east|west>.clear` in a prop's `present_when`.
- **Each train has a conductor** (`rail_line.CONDUCTORS`): Gorge Carline with
  Tomas Thomas, Alec Boltwin with Jack Nimble, Pierce Brassman with the Contrary
  Mary, and Ringold Starr on the High Belt. The names are puns on narrators of
  stories about engines (Jon, 2026-12-27). Do not use those people's faces,
  voices or lines.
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
- **Each street door of the capital has a place behind it** (2026-12-25,
  `capital_lobbies.py`): a grocer, a clothier, a metal shop, the masons' house, a
  corner store, a paper shop, a potter, a washing court, and halls of flats with a
  stair. Seven have a keeper, who sees what you break. The inn and the livery are in pieces of the
  same set (`frontier_furniture_props.py`), at the size of the people.
- **The capital is a climb** (`capital_wards.py`). Its four wards are one city
  with no cut between them: great stairs join the streets, and the city railway
  crosses all of them on a trestle that a traveler can walk. The ways up are
  the roof ladders, the public lift, and a service way beside the lift; past
  the engine house is a door to the Civic Heights, and a ladder goes down from
  the arcade to the desert road. The base kit goes up and down
  (`dev_checks/the_capital_is_a_climb.rs`). The South Ward has a house lot for sale.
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
  of a stream. At the still end of the cave is **the Void Cave**, the field
  site: a tear of black quads goes up its wall from the outcrop, in the quads of
  Fia's aura (prop kinds `void.tear` and `void.motes`, `presentation/void_tear.rs`).
  They are not there from `west_fia_touched` on. The
  base kit passes all of it (`dev_checks/the_high_country.rs`). A walker with no swimming
  can go from the capital to the field site.
- **The brine mills join the capital to Halfway Siding on foot** (2026-12-24,
  `generators/frontier/brine_mills.py`), so a traveler can walk the whole ring.
  A great wheel lifts a traveler to the first mill's gallery, and a ropeway goes
  over the lagoon to the second mill. Below, casks and a raft go the same way.
  The third mill has one pair of arms left, which rocks with who rides it. A
  salt cellar behind a cracked wall comes out on the plateau. The base kit
  passes it both ways (`dev_checks/the_brine_mills.rs`).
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
- **The dunes west of the siding have the brakemen's yard** (2026-12-25,
  `generators/frontier/brake_yard.py`): a course over two box cars, a signal's
  arms, poles and a crane's load. A bell starts three clocks, and a strongroom
  is open while their hands go round (`brakemen_run` in `cutscenes/west.ron`).
  The first run in time opens it for good.
- **Red Mesa's road opens from the far side** (2026-12-25): a blasting box east
  of the rock fall clears it, and the save keeps it clear.
- **Four stretches are quiet on purpose:** those of Halfway Siding, Dry Dock,
  the capital and Copper Ward have a station over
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
- **The night mail is a job** (2026-12-25, `generators/frontier/night_mail.py`, scenes
  `west_mail_*`). Nell at the terminus sends Scout to clear three bandits off a
  moving train, alone, or with Galwah once there has been supper at home
  (`actor.follow`). A win pays 60 coins (`wallet.pay`). A fall ends at Copper
  Flats, and she sends Scout again. A companion does not climb ladders: the route
  finder has no leg for one (`navigation/graph.rs`).
- **The trip for help plays** (2026-12-25, milestones `west.galwah_is_gone`,
  `west.fetch_emmy` and `west.fia_is_home`; the test is `the_trip_for_help.rs`).
  It starts a day after the research is told, at the gate's declaration board,
  and goes by the doctor's errand and the field site to the café in Math Town
  and back to supper. No part of it has a clock. The errand ends two ways: wait
  for the officer, or take the case. From here on `npc_fia_touched` stands in
  the place of `npc_fia`, and the field site's outcrop is a prop with no well.
  Dr. Willow Barker has a place in the market.
- **The gate operation ends the act** (2026-12-25, milestone `west.keeps_its_gates`,
  `generators/frontier/gate_night.py`, the test is `the_west_keeps_its_own_gates`).
  It starts when Scout goes out of the shop after the trip for help. At night
  Scout puts out four floodlights behind the backs of three guards with eyes;
  to leave by the pump house is to try another night. The same is then done at
  Halfway Siding. Both towns stay changed: their own banners, a declaration on the
  board, Sheriff Crook at the checkpoint, and no guards (`west_independent`).
- **The West has a night** (2026-12-25, `day_cycle.rs`): all its outdoor rooms follow
  the hour, and the shop windows light the street. A prop can be a lamp
  (`light` in `prop_sheets/*.ron`): it lights the night until it breaks.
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

16. **The room is slow.** Agent 5 has it:
    [the frame cost of the belt](../engine/belt-frame-cost.md).
19. **The trains look wrong in two ways** (Jon, 2026-12-26): smoke and light that
    stay behind, and a train that runs backwards. [The reports](../game/trains-that-feel-right.md#open-seen-in-play).
22. **[The engine flies over its train to change ends](../game/trains-that-feel-right.md).** The Siding engine clears the roofs on jet shoes. See `9f94abcb00`.
23. **[The air holds the ship back](../engine/continuous-space-travel-spike.md#the-air-holds-the-ship-back-jon-2026-12-29).** Done in `3613423c27`. The climb test checks each position under rollback.
20. **[You are in a car only if you came in by its door](../game/railway-car-insides.md).** (Jon, 2026-12-26.) A drop from the
    roof falls in front of the train. Moving coaches and the freight loading cars have cabins in `2bd9b94677`. Maps `2ed262a` add the parked cars. In `7dc4476a0e` the dog can follow a leader through the doors. A portal clears the passenger state.

## The place

Give each stretch its own land and its own problem. The land makes the
obstacle: no floating platforms without a reason. The base kit (run, one jump,
sword) passes the main way. Better abilities find more.

## Story, on top of the place

The first act plays to its end. `arcs/first-act-closure.md` in the story
repository has the order of its parts.

Rocq robs the freight, and Coyote Lean rides with him. Marshal Gallus of Dry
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
    space, with the aliens' little moon and a comet in it. Scout's ship can be called and flown there. The first voyage is dinner on the comet.
17. **Each dimension has its own space.** **Built 2026-12-26:** a flight from the
    Western never reaches Science. More moons round the gas giant are content, and
    which ones is Jon's choice.
21. [The country goes round the planet](../engine/continuous-space-travel-spike.md#the-country-goes-round-the-planet). Done in `03c08b66dd`, `855d40406e` and `c3ad9a9051`.
18. **[From the ground to another planet with no cut](../engine/continuous-space-travel-spike.md#one-flight-across-rooms).**
    The pilot could lose the course after launch. The ship now keeps its
    destination, turns with its velocity and can follow a course through
    descent (`6bd8a32e0f`, `3f20fa7552`). See
    `a_manual_climb_keeps_the_destination_in_space` and the
    [four-CPU runs](../../../dev/ambition_dev_measurements/summaries/western-ship-flight-20261229.md).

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

