# Hobford polish: getting the intro right (started 2026-11-14)

**State:** OPEN, not selected as a whole. The [work queues](../queues/README.md)
select the current work.

Jon, 2026-11-14: "Getting the intro right should be considered the top task in
the queue." He expects to give feedback on each pass. Each pass does the best
it can and reports with screenshots.

The level itself is described in [level 1](level-1.md); the rules this page
applies are in the [level design guide](../../authoring/level-design-guide.md).

## Latest human playtest (2026-12-13)

Follow the [Act Zero production plan](act-zero.md) and [content decisions](../../authoring/content-decisions.md).
The [playtest guide](act-zero-playtest.md) records the reunion fix.
Start the next pass with travel out of town buildings and across Pine Ridge.
Reassess the old layout, chest rewards and provisional sprites in play.

## Valley geography review

The upper road and the lower river meet at two climbs. Check the
following routes in both directions (`aaf7e750ea`, `6c9c59bf6b`).

```text
Workshop → landing → Pine Ridge → high road → office | ring | freight yard
              ↓                       ↕                            ↕ lift
Mine ← adit ← cliff → woods → cottage slope → ford → ridge → survey tent → Hobford → farm → bridge → moor
                                                                            ↕                 ↕
                                                                        downtown            gorge
                                                                            ↕                 ↕
Western Falls → Narrows ───────────────────────────────────────────────→ mill race ──────→ clam banks
```

The two bars show the outpost barriers. The service incline took longer
than the public road. The freight lift now connects the two booths
directly (`8446059` in the map repository). Check both landings with
and without a pass. Start at Bob and compare both trips to Garrett with
`the_survey_pass_opens_the_high_road`.

Jump from the upper landing to Pine Ridge. Walk off the landing to
reach the steps. The mine lets out on the crag in Pine Ridge. Keep
the short wooden bridge across the brook. Use the grass edge of each
slate shelf to show where a body lands. Check the stone against the
hillside as the camera moves. The hill behind the shelf has no collision.
Miss a jump at the ford and climb out on each side. Check the foreground
in the gorge when the camera follows a fall.

The street check entered and left ten upper rooms, three downtown
rooms and two millstream rooms. The route includes the school,
the jeweler and the repair shop (`5623d502f8`). Check the same doors
when the workers go home.

The High Pass approach left too little space for the jump under
the summit. The wider shaft (`63efb68c56`) permits a round trip to
the winch with one jump per landing. Check
`the_high_pass_winch_opens_the_lower_route_on_return_visits`
after a change to the pass. Landing could put a grounded head
one rounding step inside a low ceiling. The side sweep now accepts
that contact. Taller bodies still stop (`5f8d2bd6ba`, `9478a08ec9`).

Use the story repository's `docs/storylines/worlds/hobford-valley.md`
(D17) and `docs/storylines/characters/hobford-community.md`. Walk from
the workshop to the eastern pass. Draw the roads and the
[river canyon](act-zero.md#act0-river--restore-the-river-canyon)
in section before moving buildings. Mark what Scout can see, reach now
and reach later. Check the view back on the return trip.

| Area | What to establish in play |
|---|---|
| Workshop, ridge and woods | Show the source of the river and the mine mouth from the descent. Distinguish the high forest path from the road below. Check the sight line from the high road. |
| High meadow | Show how the shepherd and dog reach the flock. Keep the public road clear below the checkpoint. Check the route home after dark. |
| Hobford and downtown | Match each street door to its interior and return. Find the school, Prudence's trade, the repair shop and the practice yard. Show where the people who work there live. Check the homes of Agnes and Kit, and Rusk and Pip. |
| Mill and gorge | Locate Goose's cottage, the mill race, the clam workers' path and the dry dump. Check where the King can scavenge. A junk pile among the graves does not establish that route. |
| East farm, moor and Barrows | Trace farm traffic across the bridge. Distinguish the farm pond from the river. Show where cultivated ground ends, where burials start and how freight reaches the pass. |

Check shared buildings and outdoor workplaces before declaring a place
missing. A room name alone cannot answer that question. Compare each
location with the work, dialogue and travel it supports. Fix missing
landmarks, impossible routes and inconsistent use of space in this pass.
Keep later destinations visible where the story calls for a view.

### ACT0-MUTTON — one shepherd and a usable home

The shepherd and the hens shared a small hut. The meadow now has a
separate home with a taller entrance and space for wool work
(`98aaf6ff34`, `2510895887`). Simultaneous evening views of both rooms
showed one shepherd in the meadow.

The headless check found one shepherd. With an observer in each room,
the same actor crossed into the bothy after dark. A save during the
visit restored one body inside and none outside. When Scout arrived
first and the meadow was dormant, Mutton still reached the hearth.
After a reload and a change to the morning hour, he returned to the
flock. Talk selected the same actor at the hearth and in the meadow.

Use `mutton_keeps_his_flock_brings_purl_the_wool_and_goes_home_to_his_bothy`
to check the schedule. For a report of two visible shepherds, compare
both views on the same tick. Match each sprite and speech prompt to
its live body before changing the schedule.

### Review every room in play

The examples above set the starting point. Use judgment to improve
other weak scenes as you find them. Include every accessible interior,
side path and return view. Start with the rooms that share art or
traffic. Fix the cause in a common asset or generator when appropriate.
Check all its uses before accepting the change.

1. Enter without overlays. Can you tell what happens here, which way
   to go and what you can use? Move clutter out of sight lines. Give
   important objects a distinct shape and leave quiet space around them.
2. Use a resident as a scale reference. Check doors, ceiling clearance,
   steps, seat height, hand contact, tools and storage. Follow two
   people past each other. Keep the work area and exit clear when a
   chair is occupied or a customer stops at the counter.
3. Pan and jump past the scene. Check feet, post joints, wall mounts,
   shadows, sign lettering, foreground cover and distant layers. Check
   light sources at night. Remove floating and repeated filler props.
   Use materials and wear that reflect the work people do here.
4. Compare short Medium captures before and after from the same entry,
   at the same hour and speed. Include the busiest use of the space.
   Walk back out and check the neighboring view. Fix defects the
   comparison reveals, even if no one reported them.

Give Qwen4 one building pair, its generator and a specific walk at a
time. Have the lead review the street as a whole and handle changes
to shared scale, geography, resident identity and travel.

## Resident routines

Hobford is the proposed first settlement for
[Radiant routines and activities](../engine/radiant-npc-planning.md#settlement-routines-and-activities).
Keep the residents' lives when the village changes. The level author places
and connects homes, shops, workplaces, and public spaces, then marks where
people can use seats, beds, and workstations. Use the separate story
repository's `docs/storylines/characters/hobford-residents.md` and the
shipped dialogue for jobs and relationships. Discuss new permanent
relationships and household assignments before they become game data.

Mrs. Tallow has the first routine at the Drover's Rest. She walks from
the counter to the common-room table, tidies it, and returns to the
counter. She makes one round after opening and another before supper.
The schedule names the two work points. The room sets their positions.

The five adventurers meet at the Drover's Rest during the day and in the
evening. Each member walks to a preferred stool, sits facing the table,
then stands and leaves. Scout can join them with Interact at a free stool.
If Scout takes a preferred stool, the resident can use the spare stool.
Each seat has one claim for the duration of its use. This gathering is
the first preparation scene for periodic adventures.

- **First trip and seat.** Goose starts his inn visit between 10:00 and
  14:00 while Mrs. Tallow works. He walks from the Millstream bank through
  Hobford to the common room, uses a free stool, and walks back. CharGen
  supplies his goose head, travel coat, walk, and chair poses. The
  [trip test](../../../game/ambition_app/tests/hobford_goose_visit.rs)
  starts an unloaded trip, moves its destination to another room, and
  checks seat choice, contact, and recovery from a conversation.
- **Evening set.** Goose plays the bass with the Gate Road Trio from 18:00
  to 22:00, then walks home. His full name is Mike Goose. His friends call
  him Goose. The [band test](../../../game/ambition_app/tests/hobford_band.rs)
  checks that the four play together and that he puts the bass down.
- **Repair work.** Kit walks to the upper-street bench during the morning
  and afternoon, adjusts a receiver, and returns to the pickup point.
  The bench supplies the floor position and receiver dial. The
  [repair test](../../../game/ambition_app/tests/hobford_kit_repairs.rs)
  moves the bench and checks hand contact, release, and return.
- **Kit's rented room.** Kit goes home for supper at 18:00 and uses the
  cot after 21:00. The cot publishes approach, pillow, and foot landmarks.
  Scout can use the same cot while it is free. Agnes helps at the inn
  and returns to the same home in the evening.
- **Visit to Temper.** Kit goes to Gate Goods near midday, asks Temper
  about a receiver spring, and returns to the repair shop.
- **Shared supper.** The evening group waits for company. It uses different
  lines when a member is missing. Cricket and Duckworth eat in their seats.
  The [supper test](../../../game/ambition_app/tests/hobford_table_gathering.rs)
  holds one member back and checks the opening, seat contact, and late arrival.
- **Forge household.** Anvil fishes with Goose before he visits Temper's
  forge. He goes to the family table in the evening. Goose sometimes
  calls at the forge home after fishing.
- **Town office.** After the survey meeting, Widdershins leaves home for
  office hours from 09:00 to noon. He visits the commons, returns to the
  office, stops at the Drover's Rest, and goes home.

### Inhabited-world playtest

Run a visit in which Scout can do other things and return later. At normal
game speed, it should be possible to notice that a person went somewhere
for a reason. A resident at a workplace should be doing work the player
can recognize. A regular should have a reason to stop at the inn. Two
people meeting there should look and respond to each other. Let some
places be quiet between activities. Use repeat visits to see that a
resident is findable at a likely place and that the same scene does not
start on every visit.

| Playtest | What to look for |
| --- | --- |
| Pass the Millstream, then walk to the inn | See Goose on the road or arriving through the door. A change in his whereabouts is consistent with the time and distance travelled. Scout can pass him or stop to speak. After the interruption he can continue or choose an activity that still fits the time. |
| Spend time at the inn and return at another part of the day | Tallow has work of her own. A resident can sit, share a short conversation, finish, and leave. If a seat is occupied, the new arrival waits or chooses another place. Dialogue and gestures vary with the activity and company. |
| Watch work and rest up close | Kit's hands and tools meet the work at the bench. A seated body meets the chair or bench, and a sleeping body rests on the bed. Approach, facing, entry, and exit read at game scale. A blocked approach or an interruption leads to a clear response. |
| Leave the area and return by a different route | Residents can continue while away from Scout. Their positions, conversations, and activity outcomes agree with the elapsed time. A room opening cannot duplicate a resident or make a second claim on the same seat. |
| Cause an injury while a friend of the injured resident can see it | The witness can stop what they are doing and react. A later conversation or invitation can change. Compare with a friend who was elsewhere. See [witnessed harm](reactive-characters-and-dialogue.md#hobford-residents-who-witness-harm-to-a-friend). |
| Move a door and replace the inn interior | The same routine data resolves the new entrance and available seats. A save made before the change can resolve the place again. The new route works for the resident's body. |

Use the native headless simulation to check whereabouts, arrivals, claims,
and interruption or recovery results. Use short play captures to review
walking pace, turns, spacing, and furniture contact. Watch the whole action
at game scale. Feet should stay planted during a pause, hands should meet
the tools, and bodies should clear doorways and furniture when they turn or
get up. Check that nearby residents can pass each other and start their
actions at different times. Use the Medium quality preset for comparison.
Keep the inspector out of the playtest view. A successful trace explains
the result. The scene itself must show enough for a player to understand it
without the trace.

### Periodic adventures

**Next: [the salt mine trip](salt-mine-trip.md)** (Jon, 2026-12-28): the party keeps the player's pace, comes through doors with them, and
does not wait for its own stragglers.

Sir Cumference, Gordon, Duckworth, Cricket, and Jean-Claude can leave
the Plough every third morning or on request. They meet at the cave
mouth, inspect the salt seam, and return through the woods. Scout can
join the party, leave, and join again through any member. Each traveler
can wait for others in the same room. The group can also travel alone.
A member needs enough health to survive the same damage on the return
trip. If a member loses that reserve, the group turns back.
The [trip test](../../../game/ambition_app/tests/hobford_expedition.rs)
covers the invitation, the wait, travel, and a save during the trip.

A traveler can ask for one guard at the Plough. Duckworth or Sir
Cumference can walk with the traveler to the arch, keep watch there,
then return to the inn. The traveler can continue into the mine alone.
A guard can refuse if the group needs to leave soon.

Follow Duckworth from the [workshop exit](../../systems/live-rooms.md#crossings).
Give the party clear waiting places outside the new
[side entrance](act-zero.md#act0-mouth--enter-the-mountain-from-the-side).
Review [Sir Cumference against the first rat](character-combat-quality.md#the-first-salt-mine-rat).
Adventurers can die. Check survivor behavior, speech and later offers
with fewer than five people.

Use the [shared activity and journey
contract](../engine/radiant-npc-planning.md#shared-activities-and-expeditions)
for the next steps.

- Show preparations at the inn. Duckworth can check supplies and Gordon
  can pack bandages. Let residents report the destination if they know it.
- Give each member a useful task at the site. For example, Duckworth can
  guard the approach while Cricket checks the seam. Use the moves that
  each character has. Check how often the group has to turn back.
- Show the outcome at the inn even if Scout missed the trip. Keep these
  trips independent of the opening rescue and unique rewards. The party
  is still reluctant to return to the Barrows.

## Jon's notes (2026-11-14, after playing level 1)

1. **Gate, not ring.** The gate is a triangle: call it a gate.
2. **Pacing.** The sequence and timing of the dialogue are wrong.
3. **Soft lock.** It is easy to get stuck behind the clearing's barrier.
4. **Arrivals.** Goblins must not spawn in: they enter through the door, and
   the camera shows it without panning to them. Things are placed so that
   the camera and the dialogue show the scene.
5. **Doors.** The world uses doors too much. A door goes into an interior;
   connected rooms join by edge zones, which also makes LDtk placement
   simple and the world feel connected.
6. **Background.** The gate is drawn in the region's background; in the room
   where the gate stands, the background must not show it too.
7. **The first view outside.** Leaving the workshop, the gate is in the
   background, and that is right: the first scene outside exhibits the
   world, gives a taste of the choices the player will have, and makes them
   want to explore. (Only the room where the gate itself stands drops it
   from its background.)
8. **Rich and believable.** Use the hills: vertical movement up paths and
   slopes, not platforms put in the air. A mountainous region beside the
   town gives more natural height.

## Jon's direction (2026-11-20): ridiculous, rural, imported

Jon, 2026-11-20: "I think the sheep in hobford should be cloud sheep. If
you kill them they raise into the air as clouds. I think hobford should
have a level of ridiculousness to it like this. It needs adventurers and
dungeons where imports from other dimensions are giving people things like
laser swords to go with their more fantasy-style armor and other equipment.
They were a low-magic fantasy dimension before the gate connected, but they
are also rural. The town and path to it and the creator mount is reasonably
safe, but it gets more dangerous on the outskirts. ... There is a town, and
note, towns should be vertical as well as horizontal. We can play with what
screen up and down mean."

### The tone

Hobford was a low-magic fantasy place before the gate: a farming valley
with a smith, an inn, a hedge-wise woman who knows three charms, and
adventurers who mostly cleared rats out of cellars and walked the barrow on
the moor for a dare. It is still rural. The gate came about six years ago, and now
the gate goods shop sells batteries next to horseshoes. The joke is the
mix, told straight: the people of the valley use the imports as if they
were always there, and use them wrong with confidence. Plate armour with a
torch taped to the helm. A laser sword in a leather scabbard it has cut
through three times. A wizard who takes a flashlight for a wand of light.
Nobody in Hobford thinks this is strange; the robot is the stranger.

Rules for the ridiculous:

- **Straight faces.** The world never winks. A villager states an absurd
  fact as a fact, and the next line goes on with the day.
- **The valley's own nature is odd too, and older than the gate.** Cloud
  sheep were here before the gate. The imports are new; the strangeness of
  the place is not.
- **Imports are goods, not magic.** They came through the freight window
  and they were bought. They run out of charge, they need parts, the
  gatekeeper stamps them. That is where most of the jokes are.
- **Puns when they are good** (the guide's rule): a silver lining, a
  forecast that is a head count.
- **No contrived mechanics.** A cloud sheep is a death beat and scenery,
  not a puzzle that needs one.

### Cloud sheep

The fell sheep (`npc_fell_sheep`) are cloud sheep. A fell sheep's fleece is
so light that it takes the sheep up with it when the sheep dies. Struck
down, a sheep's legs go slack, its fleece swells into a small cumulus and
lifts it off the grass, and as it fades the cloud it became
(`npc_sheep_cloud`, a look of the sheep: the cloud with the sheep's black
face, eyes shut, and its legs hanging under it) rises from that place. It
climbs about 200 px over eight seconds, slowing, then hangs in the sky and drifts east on
the wind, bobbing. It cannot be killed again: struck, it blows apart and
gathers. The shepherd knows: "That was forty-three." The cloud on the
fell's top most mornings is the old flock.

How it is built (no engine change):

- The sheep's death row is the swelling (`targets/characters/fell_sheep.py`
  in the sprite renderer), and its corpse is `Gone`.
- `game/ambition_content/rhai/cloud_sheep.rhai` (shipped by `IntroPlugin`)
  has a `group_think` entry on the `cloud_sheep` tag: when a member has
  died, it waits 0.6 s (the death row fades from then), makes the cloud
  where the sheep is (`create_actors`). Its reply entry sets
  `hobford_sheep_clouded` once creation reports `actors_created`, so a
  refused cloud never tells the intro a sheep is in the sky.
  A second entry on the `sheep_cloud` tag steers each cloud: up, then the
  wind. Any character with the tag is a cloud sheep, in any room.
- The clouds are dynamic actors with room lifetime: a room entered again
  has its sky empty and its sheep as authored.

### Adventurers and the imports

New residents (chargen, ids without proper names; shown names are what
they are):

| id | shown name | where | the joke |
|---|---|---|---|
| `npc_valley_knight` | Knight-Errant | the village, by the notice board | chain mail and a tabard, and a laser sword she bought at the gate goods shop; it hums, it cuts its own scabbard, and she is saving for the barrow |
| `npc_valley_wizard` | Hedge Wizard | the village, on the inn's porch | a robe and a pointed hat, and a flashlight that he takes for a wand of light (Jon, 2026-12-27; "I shook it and it got brighter. That is how you know it is alive") |
| `npc_valley_ranger` | Ranger | the woods' edge, hunting squirrels | leather and a hood, a longbow and a head torch; after the raid the ranger tells which way the goblins went |

Their talk is in `intro.yarn`. They read the world: the Creator's death,
the siding fight, cloud sheep.

### Danger rises with distance

The workshop's hill (the Creator's mount), the lane, the millstream and
the village are safe: no hostile body in them. The gate clearing has a
barrier; the siding is the goblins' camp, and the only place in the valley
with goblins after the raid (Jon, 2026-12-22; the generator refuses others).
Past the fell is the moor, the outskirts proper, and the barrow under it:
the most dangerous place in the valley, and where the adventurers want to
go.

| Room | Danger |
|---|---|
| workshop (after the raid), lane, millstream, village | none |
| meadow, clearing, fell | animals only |
| woods | none |
| raised forest | a spider in the treetops |
| siding | the goblins' fight (two waves) |
| the moor (new, east of the fell's top) | what the barrow lets out: a rat, a crawler, two shamblers, a haunted toaster |
| the barrow (new, a door off the moor) | dark; its old dead wear imports too; the hardest fight in level 1 |

### A vertical village

`intro_hobford` is one flat street with porches and roofs as ledges. A
village in hill country is built up a slope: a lower street and an upper
street, houses whose ground floor is on the lower street and whose top
floor opens on the upper one, steps between, and a tower over all. The
village room becomes a hill room (the upper and lower bands, as the lane):

- The lower street keeps its floor, the well where it is (the salt run's
  well foot is under it) and its edges to the millstream and the woods.
- A slope and a stair path go up behind the smithy to the upper street:
  the cottages and the adventurers' guild hall, which is three storeys
  stacked into the bank.
- Over the upper street the old watch tower, with a lookout camera zone.
- "What screen up and down mean": the guild's top room has an imported
  gravity plate in its floor that someone fitted upside down. Inside it,
  down is up (`GravityZone`), and the guild's trophies hang on the floor.
  The room is a side room off the climb: nothing required goes through it.

The edges stay at the valley floor on both sides, so the line of rooms
does not change; the room grows upward into the upper band.

### Rooms changed or added

| Room | Change | Purpose |
|---|---|---|
| `intro_fell` | its sheep are cloud sheep; the east wall at the top is an edge to the moor (done) | the flock, and the way to the outskirts |
| `intro_high_meadow` | two sheep on the shepherd's terrace | the cloud sheep seen near the village too |
| `intro_hobford` | a hill room: lower street, upper street, the guild hall, the tower; the knight and the wizard (done) | the vertical village; the adventurers |
| `intro_guild_trophy_room` (new) | THE TROPHY ROOM: the guild's top floor, through the door on its top gallery; the gravity plate fitted upside down (done) | "what screen up and down mean" |
| `intro_woods` | the ranger at the east end, hunting squirrels | an adventurer on the road out |
| `intro_moor` (new) | THE MOOR: east of the fell's top, open heather at summit height, a barrow mound with its door | the outskirts: more dangerous than anything before it |
| `intro_barrow` (new) | THE BARROW: an interior through the mound's door, dark, two chambers and a stair down | the first dungeon |

All of them are written by `generators/intro/make_specs.py` (one owner per
room); the specs are not committed, and an unchanged re-apply leaves the
world byte-identical.

### State (2026-11-21)

| Work | State |
|---|---|
| Direction written | done (this section) |
| Cloud sheep: death row, cloud look, script, shepherd's lines, Hall look | done |
| Sheep on the meadow's terrace | done |
| Adventurers: art, catalog rows, talk, placement | done: three chargen residents whose gear the generator had no slot for (`game.gear` in a resident's spec, drawn by `targets/characters/_townsfolk_gear.py`: the wizard's hat, the head torch); the laser sword and the flashlight are held items (`held_item` in the catalog); Yarn nodes `valley_knight`, `valley_wizard`, `valley_ranger` and Hall nodes; a wing in the Hall of Characters |
| The moor and the barrow | done (first pass): built, placed, captured. Walked by `walked_route_census` since 2026-11-21: fell to moor, moor to barrow and back, moor to fell, all routed with the room kit. That census found a soft lock: the peat cut (320 wide, 64 deep, its lower 40 water) could not be jumped and could not be left. In water a press is a swim stroke, and strokes stop when the feet clear the water, 24 short of the bank. It is crossed now on a causeway of laid stones with 16 px gaps, narrower than a body. The millstream's stepping-stone pits are 96 deep in water and can be left by mashing strokes (probe, 2026-11-21). The barrow's fight (2026-11-21): its king was a Math Town hotel specter, with hotel lines and 5 health. He is `barrow_king` now: the specter's art, his own lines, 16 health, and his own slash (damage 6, armored once committed). Measured with the walked-route `fight` helper under level 1's kit, all six foes fall in about 16 s, for 4 of the player's 60 health. The helper swings every 0.3 s, and each hit's hitstun and knockback keep a melee brute from starting a swing: the king was knocked back to the wall and never committed one. Armor existed only inside a move's window, so a mashing player stun-locked any melee brute. Fixed with POISE (2026-11-21): a catalog row may state `poise: Some(n)`, and while no move window is open, a hit dealing less than `n` does not stagger the body (`ArmorPolicy::Damage` at rest; the damage is paid). The king has `poise: Some(3)`; the player's chain deals 1 and 2. Same probe, same helper: unarmored, the six foes fell in 956 frames for 3 of the player's 60 health, and the king never swung; with poise, 1081 frames for 24 health, the king's slashes landing. No other row states poise, so every other body staggers as before |
| Goblin scavengers (`npc_goblin_scavenger`) | done: the raider's look, a held gun-sword off the freight (it fires its bolt), eight health |
| Vertical village | done (2026-11-21, below) |

**The vertical village (done 2026-11-21).** What blocked the simple
versions, measured on the generator on 2026-11-20:

- The village could not grow wider without moving every room east of it and
  the salt run's east end. `SALT_RUN_W` assumes each valley room is
  `COUNTRY_W`, and the run's well foot is under the village's well at x 1248.
- A filled slope fills the earth to the room's floor, so the street could
  not pass under one.

What was built:

- `intro_hobford` is a hill room now: both bands, 1408 high. Its street
  stays at the valley floor with both edges, so the line of rooms and every
  walked route are unchanged. It was moved with `--relayout=intro_hobford`,
  a new option that relays out the named rooms only.
- Behind the lower street stands the terrace wall: dressed stone,
  buttressed, ivy, a spout. Behind the upper street is the grass of the
  bank the town is built into.
- The upper street runs along the wall's coping, 304 over the street, as a
  board. The lower street runs on under it, and a drop comes back down.
- The way up is the smithy's porch, roof and loft, then a stone landing on a
  corbel out of the wall's west end, then the coping: five steps of 64.
- The upper street holds:
  - a whitewashed cottage with a satellite dish off the freight strapped to
    its thatch;
  - the adventurers' guild, three storeys, with galleries and an outside
    stair (steps of 48 to 64);
  - the old watch tower, with landings on alternate sides up to the lookout
    448 over the street. The lookout's camera zone draws back (`zoom` 1.4).
  The imports: a rack of laser swords by the guild's door, one of them lit;
  a drinks machine; a laser-sword weathervane; a floodlight clamped to the
  tower's rail.
- The upside-down room is an interior, so it sits behind a door:
  `intro_guild_trophy_room`, through the door on the guild's top gallery. By
  the door all is as it should be. Over the plate an up `GravityZone` turns
  down into up:
  - the guild furnished the ceiling: a rug, a table and chairs, a tankard;
  - it hung its trophies on the floor: the chandelier stands up off the
    boards, the banners rise, the shields are the wrong way up.
  Walk onto the plate and fall to the ceiling, where the coins are; walk off
  it and drop back by the door. No required route goes through it.
- The art is in `hill_village_props.py`. The terrace wall is four pieces,
  with their seams under buttresses: drawn as one piece it took 400 s, and
  as four it takes about 60.

Checked:

- A headless probe took every step of the climb under level 1's kit with
  real jumps:
  - street to upper street;
  - the guild's four boards;
  - the tower's seven boards.
- The same probe went through the door both ways, onto the ceiling over the
  plate, and back down by the door.
- `walked_route_census` routes the village's four crossings with the room
  kit.
- `a_walked_route_of_the_persistent_world`: 2 passed.
- An unchanged re-apply leaves `intro.ldtk` byte-identical.
- A whole-room `capture_scene` shows each piece on its boards.

A board's top lands on the 16 px grid: guild landings authored at 56 and 168
stood at 64 and 176, so both the art and the generator say 64 and 176.

## Plan and state

### Optional workshop lesson (2026-11-17)

The Creator offers a movement and combat lesson before his questions. The
player can decline, stop, ask for a reminder, or repeat it. The lesson has
no time limit. It waits for a landing on the low block, then for a real
strike on the sandbag. The Creator stays by the cart during practice.

The progression is in `game/ambition_content/rhai/intro_training.rhai`.
The engine's room story ports report the landing and hit facts and route
requests through the existing command and cutscene owners. Yarn owns the
offer and questions. The questions now end before the raid is requested.
The Creator returns to the bench, and the raiders wait in the doorway
until the final line is dismissed. `actor.form_up` spaces their marks so
they do not arrive as one stack. The escape warning keeps the Creator
in view. His final scene returns the camera to the bench.
Idle NPC speech respects control holds, so it does not cover these lines.

Three raiders breach the door. Two sword raiders and two brutes follow.
When one brute falls, the survivor takes the case and orders a retreat.

| # | Work | State |
|---|---|---|
| 1 | Player-facing "ring" to "gate" in Hobford's signs, zone names and dialogue | done: signs, zone names, room titles, `intro.yarn`, the gate network's names (the work order cutscene still says HOBFORD in capitals: cutscene text has no variables) |
| 2 | The Creator's talk: the raid starts after the last answer has landed, not under the question; each beat finishes first | done: the questions end before the ready choice; the Creator returns to the bench before the arrival scene; each line waits for confirmation |
| 3 | The barrier stays up once lifted | done: Bob, or a credential at the gate reader, sets `hobford_barrier_lifted` (2026-12-23: the lever is gone). The survey pass also opens both barriers for travel from the freight booth |
| 4 | The raiders approach from outside the shot | Three raiders run into the yard. The first throws the charge that breaks the door. Check the fragments before the group enters. |
| 5 | Edges between Hobford's outdoor rooms; the barn and other interiors by doors; then a census of every world's doors with a queue row for the rest | done: level 1's outdoor joins are all edges (the four doors are gone); the census of the other worlds is below, and its candidates are the queue row [DOOR-EDGES](../../authoring/level-design-guide.md) |
| 6 | A Hobford background without the gate (`hobford_gateside`) for the gate clearing and the siding | done: `hobford_gateside` is the country drawn from the same seed without the ring, scaffold and cable poles; the two rooms name it in the new level field `backdrop` (the background's theme alone; the skin stays the country's) |
| 7 | The land: hills instead of two rows of rooms joined by doors | done: one line of rooms west to east (below); the lane, the meadow and the clearing are hill rooms that climb between the hilltops' height and the valley's on filled `SurfaceChain` slopes, which the navigation graph walks (`NavLegKind::Slope`). The mountain: THE FELL (`intro_fell`, 2026-11-15), east of the siding, the line's east end. The drove road climbs 832 px from the siding's floor to a summit far above the gate's hill: slopes, the sheepfold terrace with its wall to hop and the shepherd, a scree ledge, two 64 px crags, the top with its cairn and a lookout camera zone. The census walks it with level 1's kit (slope, hop, slope, hop, hop, slope, hop). Dressed (2026-11-16): rocks and flowering gorse along the drove road and on the scree, sheep in the fold and on the top (`hill_fell_*` in `hill_village_props.py`, placed by `fell()`'s `DRESSING` table; a `_slope` piece's foot follows the road's rise, so none floats over it); the fold's wall is dry stone and the cairn a heap of stones, each a prop over its solid block (scenery draws in front of blocks). Seen in `capture_scene` captures of the fold, the road and the top |
| 8 | Props (`hill_village_props.py`, nine pieces, name-neutral ids `hill_*`): publish, place, capture | done (2026-11-16): captured in place with `capture_scene` (offscreen, works on this VM). What the captures showed, fixed: the notice board stood over the inn's east end (moved east, its notices with it); the oak's limbs were still drawn as walk boards after the meadow stopped using them as ledges (redrawn as tapering boughs); and every solid block that is an object, not ground, was a cube of earth with grass on it: the well's curb, the stream's stepping stones and rock, the woods' roots, the clearing's standing stones, the meadow's wall and the shepherd's hut (each now a prop over its block: dry stone, a pier, a boulder, bark, a carved stone, a turf-roofed bothy; the blocks' numbers are their real 16 px cells). A prop kind needs a row in `prop_sheets.ron` or it draws as a placeholder box with no warning; a census of all 14 worlds found no other kind without one. The clearing's barrier drew as a dark slab (a lock wall with no look); it is now `hill_gate_barrier`, a prefab steel leaf the lever slides away (`intro.ldtk`'s `LockWall` gained the optional `look` field) |
| 10 | The lane as the first view: from the barn door the land falls away east; the valley, the village roofs and the gate on the far hill are in view, and the bank path is visibly the way down | done: the lane is high on the west hill and the bank path goes down to the mill in two pitches. On the hilltops (the lane, the meadow's top, the clearing's road) a lookout `CameraZone` lifts the frame 180 px (`LOOKOUT_LIFT`): framed on Scout, the hill's earth filled the lower half and hid the background; lifted, the village roofs, the valley and the gate on the far hill are in view from the barn door |
| 9 | People: villagers, the miller, the gatekeeper, from the existing cast or new chargen residents | done: four new chargen residents (`valley_miller`, `valley_innkeeper`, `valley_trader`, `valley_gatekeeper`; ids carry no proper names, the shown names are their trades, the lore's "Gatekeeper" as in Nagisa the Gatekeeper). The miller is at the millstream, the trader and the innkeeper in the village, the gatekeeper in the gate clearing. Each has a Yarn node that reads the world (the miller and the others know when the Creator is dead). The lost hen is now a small errand: asked, found, brought back, and the innkeeper gives a potion for it. In the Hall of Characters they have their own wing. Checked on screen 2026-11-17 (`capture_scene <room> player OUT 1280x720 --player-beside npc_valley_<trade>`): each stands at their door; the gate office's sign hung in the sky over its roof and the smithy's ran across its thatch, and both are now two short lines on their walls |
| 11 | The Creator dies after the raid (Jon: "he just kinda stands there", and talking to him after the fight he "seems fine") | done: the final fragment's trigger was a 96 px strip outside the door, and a fight carried Scout past it into the yard, so the last words never played and he never fell. The trigger is now the whole workshop: the moment the raid is won he speaks and falls (probe: health 0, `intro_creator_dead`). His post-raid talk line is hurt, not "I'm all right". Since SS3 he lies where he fell on every later visit (a cutscene `Fall` keeps its death record) |
| 12 | The raid's survivors run off with the case (Jon: if every goblin is killed the story does not make sense) | done with [story sequences](../engine/story-sequences.md) SS1 to SS5: since 2026-11-17 the raid's second wave is a brute who cannot be killed there (`beaten_at`); beaten, he throws everyone back (`actor.shove`), goes to the bench, throws a bomb that wounds the Creator (`actor.fight`, `actor.throw`), and runs out through the yard gate with the case in his hand (`intro_brute_takes_the_case`, `actor.hold`, the `creator_case` held item). His going wins the raid, and the Creator dies of the wound in his last words; the siding's crate still holds it as a story flag (level 1's D8); radiant objectives later |
| 14 | The freight siding at play scale (2026-11-17): grass-topped earth cubes for freight, planks in the sky for pallets, words floating in the air | done: `hill_freight_crates` over the freight blocks (moved onto whole 16 px cells), posts and railings of the room's Structure layer under the one-way boards the fight goes under (2026-11-30; they were the `hill_loading_stage` prop), the platform's words on `hill_siding_notice`, the way up the fell on `hill_fingerpost`. The goblins' crate was the engine's treasure chest: a `ChestSpawn` names a `look` now (presentation only, as a breakable's), and the siding's is `hill_goblins_crate`, a roped freight crate with a goblin's red grin daubed on it, whose name tag is its consignment label ("1 LAB OF RESEARCH. PAID."). The woods' fallen trunk was a plank in the air too: it is `hill_woods_fallen_trunk`, a log on its root plate and a broken stump. The surveyors' words (the lane's line and station, the woods' camp) hung in the air: each is two lines on `hill_stake_board`, a dark oak board on two stakes, and the bank landing's "MILL" is on a fingerpost; Bob's camp board stands east of him so its words miss his name. The workshop's words were white on the bright window as the backdrop slid: each is chalk on a `workshop_slate_<width>` (a slate in an oak frame); the Creator's three stations are slates over his marks ("TEST NOTES" became the bench's "LOGS. DO NOT TIDY."). The rest of level 1's loose words, checked room by room in whole-room and play-scale captures: the fell's foot and top, the clearing's gate and freight landing are stake boards; the meadow's way to the gate and the landing's way down to the siding are fingerposts; the mill's prices are a slate on its timber floor (they crossed the roof). The village's words were already on its shop, inn and notice board, and the salt run's are chalk on its rock |
| 13 | The first tunnel: under the valley from the mill wheel's hollow to the woods' hollow oak ([TN2](../../systems/camera-and-visual-profiles.md#room-level-visual-fields)) | done (2026-11-16): THE SALT RUN (`intro_salt_run`), the smugglers' way under the gate's toll, dark (75%); see [level 1](level-1.md#the-salt-mine-intro_salt_run). The woods' hollow oak is drawn now (`hill_woods_hollow_oak`): its climb was three boards in the air, and is three shelves inside a split trunk, with the way down between its roots |

## The land (rows 5, 7 and 10): the design

Level 1 was two rows of rooms, one above the other, joined by doors that
stood for paths down a bank. It is now one line of rooms west to east, and
the land's height is the land's: the barn on the west hill, the valley with
the mill, the village and the woods, the gate on the east hill, and past
the siding the fell, the mountain beside it.

    [workshop]--[lane]                              [meadow]--[clearing]
                     \ bank path       hill path /              \ freight track
                      [millstream]--[village]--[woods]             [siding]--[fell]

| Room | Its heights | Joins |
|---|---|---|
| workshop | the barn floor (hilltop height) | lane |
| lane | hilltop height west, the valley's east: the bank path down in two pitches with a landing | workshop (west, high); millstream (east, low) |
| millstream, village, woods | the valley floor | each to the next |
| meadow | the valley's west, hilltop height east: the hill path up, the shepherd's terrace halfway | woods (west, low); clearing (east, high) |
| clearing | the road and the gate at hilltop height; the freight track down to the valley's height | meadow (west, high); siding (east, low) |
| siding | the valley floor below the gate | clearing; the fell (east) |
| fell | the valley floor west, the summit (832 over it) east: the drove road up | siding |

Why one line and not a web. In a side view a room can join two rooms on
one side at two heights only if one way passes over the other, and a
filled slope's earth runs down to the room's floor: a road under a hill
path would be drawn inside the hill. A line with one height per side needs
neither a tunnel nor a bridge. (The painted `Terrain` layer draws overhangs
and caves exactly, and since 2026-11-16 the navigation graph plans over it
(TN1); the first crossing in level 1 can be painted.)

Rules the rooms follow:

- **Edges sit on flat ground.** An edge's arrival puts the body 92 px in
  from the edge at the zone's middle height (`edge_arrival`), not where it
  crossed, so each edge has a flat stretch of block ground at least that
  wide, and the slopes are inside the rooms.
- **Slopes join block tops.** A slope is a filled `SurfaceChain` from the
  top corner of one block to the top corner of the next (the generator's
  `slope()`, no steeper than 0.42, a walk rather than a scramble); things
  stand on the blocks, and the navigation graph links them by the slope.
- **Slope ends are on the 16 px grid.** The blocks are IntGrid cells. A
  slope that ended at 3418 against a block that ends at 3424 left the
  block's corner 2.4 px proud of the path, and a climber walked into it
  (the census found the freight track impassable uphill). `slope()` refuses
  an end off the grid.
- **Alice's survey line** is pegged across the lane, low enough to step
  over (a 24 px `LockWall`); it comes up when Bob's survey is in, as before.

## Door census of the other worlds (row 5, 2026-11-14)

Every `LoadingZone` with `activation: "Door"` in the 14 shipped worlds
(`game/ambition_content/assets/worlds/*.ldtk`, read through the symlinks),
each two-way pair counted once: 227 door joins. The rule is the
[level design guide's](../../authoring/level-design-guide.md): an edge
between two parts of one connected place, a door into something.

Not candidates, by kind:

- **Gate arrivals** (`the gate`, `the public gate`, `ring 1`, the survey
  rings, the arches): a zone with no target room is where the gate network
  puts a traveller, not a way between rooms.
- **The sandbox's hubs and labs** (117 joins): the developer hub's doors to
  test rooms and the halls of biomes and bosses are a menu of rooms, not a
  place. The halls of characters and bosses and their arenas are the same.
- **Crossings out of a dimension** (`to central hub`, `home to the hub`).
- **Doors into and out of interiors**, which is what a door is for: the
  shops, taverns, houses, the hotel and its Monty Hall doors, the temple's
  rooms off the nave, the castle's halls, the station's decks (stairs and
  lifts between decks inside one station), the drain cover, the Door of No
  Return (a door in the place itself).

Candidates (both rooms read as outdoors, or one place cut in two); each
wants a look at the two rooms before it changes:

| World | Join | Why it is a candidate |
|---|---|---|
| history | `history_borobudur` and `history_srivijaya` ("back to Srivijaya") | two outdoor places on one route |
| history | `history_classical_shore` and `history_colosseum` ("into the colosseum") | an open-air arena: a door if the colosseum is drawn as a building entered, an edge if it is the next stretch of ground |
| pvn | `pirate_cove` and `pirate_port_docks`; `pirate_cove` and `pirate_sky_lookout` | the shore and the docks, the shore and a lookout above it |
| pvn | `ninja_dojo` and `ninja_village_forest`; `mockingbird_arena` and `pirate_cove`, `ninja_dojo` | the older pvn rooms joined by doors from before the two towns were built |
| science | GNU-ton's chain: `gnu_ton_orchard`, `gnu_ton_vector_well`, `gnu_ton_conservation_hall`, `gnu_ton_inversion_gallery`, `gnu_ton_works_approach`, `gnu_ton_shoulders` ("on to the ...", "back to the ...") | a walked sequence along the truss joined by doors; "hall" and "gallery" may be interiors, the orchard and the well are not |
| dinosaur | `primeval_canopy` and `primeval_tyrant_hall` | a door if the hall is a building or a cave mouth, an edge otherwise |

The census script was a scratch read of the LDtk JSON (it is not kept); to
run it again, group the `LoadingZone` entities by `activation` and pair
each door with its `target_room`/`target_zone`.

**Verdicts (2026-11-16, [DOOR-EDGES](../../authoring/level-design-guide.md)).**
Each pair's two rooms were read (their zones, their generators, and
captures with `capture_scene`); none became an edge:

| Join | Verdict |
|---|---|
| Srivijaya and Borobudur | a door: Borobudur is on Java, across the strait, and the door is "TO JAVA", a passage by sea from mid-room; every side of Srivijaya is already an era neighbour's edge in the history grid |
| the classical shore and the colosseum | a door into a building: the colosseum is entered. The building was not visible from outside; the shore now has its facade round the door (`history_colosseum_facade`: three tiers of arches, the broken top of the outer ring) |
| the pvn cove, arena, dojo and sky lookout | doors: these are the old developer-hub rooms (each has a door to `central_hub_complex`), the census's "hubs and labs" class; the dojo is also an interior ("the hall of the Shadow Clan"). The docks' and the forest's doors are those rooms' entrances from the towns |
| GNU-ton's chain | doors: the gravity works are enclosed puzzle chambers (each has a vault or ceiling that is walked on, and a mistake starts the chamber again at its door), the same class as the station's decks |
| the canopy and the tyrant's hall | a door into a lair: the hall is the T. rex's, one way in, beside the canopy's edge on up the mountain |


## Names are placeholders

Jon (2026-11-14): "I'm 90% sure I'm not going to keep Hobford." Every
person and place name must be easy to change. Rules:

- Dialogue says a place name through a Yarn variable declared once
  (`dialogue/sandbox/names.yarn`, `{$village}`), not in the line. Done for
  `intro.yarn`.
- The generator writes signs and room titles from one names table at the
  top of `generators/intro/make_specs.py` (`VILLAGE_NAME`). Done.
- Text with no variables still says the name: the cutscene RON (the work
  order's "HOBFORD"), and the gate network's display names
  (`gate_network.ron`: "Hobford Gate"). A rename edits those two by hand.
- New ids (rooms, props, flags, art) do not contain a proper name, so a
  rename touches only text. Older ids that do (`intro_hobford`,
  `hobford_ring`, the `hobford` backgrounds) are listed here as they are
  renamed.

## Notes as they are learned

- A `LockWall` with no `gated_by` is the encounter's own wall: it stands
  while the encounter is active and is down before and after it
  (`EncounterLockWallSpec`, one per area).
- Gate conditions have no negation, so a wall cannot be "shut until X,
  open during X, shut again".
- A `CutsceneTrigger` had no condition: a volume past the barn door played
  the Creator's last words whenever a body stood in it. It now has
  `after_encounter`.
- Dialogue cannot start an encounter: a reference argument
  (`encounter:<id>`) is refused on the dialogue surface by design, so
  `encounter.start` in `intro.yarn` had never run (the raid used to start
  because the trigger stood where Scout talked). A room's `while_live` line
  now takes a condition (`while_live_when`), and the talk sets the flag.
- A character's own `named_autonomous_profile` decides how far it notices
  (460 px for the lab raider); an encounter mob's `kind` does not override
  it. Staging has to put arrivals inside that distance.
- A `CameraZone` with `clamp_mode: zone_bounds` frames an interior: the
  barn's zone ends at its front wall, so the yard is out of shot until
  Scout goes out. Once a fight is on, the camera widens to frame its
  combatants.
- A threat that breaks into a conversation redirected it to
  `<opening node>__interrupted`, and the dialogue bridge then failed to
  start that node on the running Yarn runner, which closed the conversation
  silently. The bridge now stops the runner first. A `<<wait>>` in progress
  still delays the new node until it ends, so waits stay short where a
  threat can arrive.
