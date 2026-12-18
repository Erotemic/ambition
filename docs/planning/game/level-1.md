# Level 1: Hobford

Use the [Act Zero revision](act-zero-playtest.md#valley-rebuild-order) for
the new valley routes. The room descriptions below record the earlier
layout and identify the original gameplay and assets.

**State:** OPEN. The intro generator (`generators/intro/make_specs.py`) builds
Hobford and its routes. The workshop, Alice, the freight raid and Bob's camp
are part of the opening valley. The Barrows extend east of the fell. The
High Road starts above the workshop and crosses west to Brackenford. A new
game starts in the sandbox hub (D3). Queue row
[LEVEL-1](../queue.md#level-1--the-lab-raid-and-the-first-level-after-it)
holds what remains. The workshop raid's simulation and staging plan is
[workshop raid](workshop-raid-simulation-and-staging.md).

Jon, 2026-11-14, first: "redesign the entire thing so it feels like a real
game", "really making the lab raid work is included", and "we are basically
looking to build level 1 tutorial level, meet some of the cast, learn some
mechanics, and start meeting some challenges"; it is not a tutorial, only
situations that make the player learn the basic mechanics, with one jump,
no projectiles and no ranged items. Then the brief that this page follows:
a rural region newly joined to the gate network, the robot named Scout, the
raid as an interruption, an escape into open country, Alice as the first
friendly character, and three directions the player chooses between. On
decisions: "For any decisions you need input on, make a reversible decision
with your best judgement." Each one is under **Provisional decisions**.
None of it is canon (`docs/storylines/cannon.md` is not touched).

This page replaces the basement lab, the service stair and the drain level
(the Drain Market and the culvert stay, as town rooms past the ring).

## Canon this level stands on

- "Alice and Bob are cartographers. They gate the map system. They provide
  quests."
- "The military and other factions control various larger
  'dimension-gates'. There happens to be one nearby the creator's lab."
- "Oiler is the lead mechanic in the largest town." The largest town is not
  in this level, so Oiler is not either (D4).

### The kit

Every room of the level withholds a player's kit past run, one jump, drop
through and the strike: the level field `withheld_verbs`
(`RoomMetadata::withheld_verbs`), which the generator writes into each room
of the level (`SMALL_KIT_WITHHELD`). The engine writes it into the player's
body as a ceiling each tick (`room.withheld_verbs`,
`docs/planning/engine/capability-progression-and-world-gating.md`), so the
robot has its whole kit again past the level. Withheld: the air jump, the
wall verbs and the ledge grab, the dash and the dodge, flight and the
glide, blink, the pogo, the special verb, the shield, the grab and the
morph. Witness: `level_one_withholds_the_large_kit`, with the hub as its
control. The town rooms (the gate stack, the Drain Market, the culvert) are
past the level and keep the whole kit.

The shot is withheld too (2026-11-14): `ranged` is a permission every kit
has (`AbilitySet::ranged`, true in `NONE` and every preset, since a shot is
already gated by being authored) and exists to be withheld. Without it the
action scheme has no projectile slot, so the prompt shows no Shot, and the
control gate clears a charging body's charge stream, so the Hadouken does
not fire. Level 1's `SMALL_KIT_WITHHELD` names it. Witnesses:
`level_one_withholds_the_large_kit` (with the hub as control) and
`an_authored_charging_character_keeps_its_projectile_press`'s withheld
gunner.

## The level in one paragraph

Hobford is a farming settlement in hill country that was connected to the
gate network last year. The Creator, Dennis, rents a barn outside the
village as a robotics workshop. Scout wakes on the charging cart. Alice, a
cartographer from the map office, is visiting about a commission; she asks
Scout to take a message to Bob, who surveys the bank in the lane (Scout may
refuse), and goes back to the Plough. Dennis offers practice, answers
questions, and in the evening writes his fan fiction. When Scout asks to
rest, night comes, the door is barred, and raiders blow it in: they take
the case of Dennis's notes ("My notes!"), and the brute's bomb kills
Dennis. His last words send Scout to Alice at the Plough. In the morning
Alice hears the news ("Dennis? Oh, God... I was only just there.") and that
Bob went to map the Barrows and is not back. The Barrow King has Bob in a
cage in his tomb, as a "cryptographer"; Scout takes the king's key ring and
Bob walks out by himself to fetch Alice from the Plough. They wait for
Scout at the gate clearing, on Scout's way back; reunited and told, they
ask Scout to come home with them, and Scout's yes sets them off. A bear falls out of the sky onto the
dialer; the dial keeps only the freight route's address, so they go by
Halfway Siding, where they lie down gate-sick at the Lie-Down Inn. The
goblin camp at the freight siding is an optional revenge branch.

## The opening's chronology (2026-12-13)

Each step is a world fact, written by a talk or a scene and read by the
places (`present_when`, `gated_by`, scene `starts_when`):

| step | fact | written by |
|---|---|---|
| Alice's errand taken | `alice_errand_accepted` | `alice_workshop__ask` |
| the message given, the pencil back | `bob_message_delivered` | `bob_lane__message` |
| Alice back to the Plough | `alice_left_workshop` | `alice_workshop__leaving`, or the nightfall |
| Scout rests | `intro_rest_requested` | `creator_intro__rest` |
| night, the door barred | `intro_door_barred`, `intro_raid_ready` | `intro_nightfall` |
| Dennis dead | `intro_creator_dead` | the raid's last scene |
| Bob caged (the Royal Tomb) | `intro_raid_ready and not bob_freed` | presence condition |
| Bob met, told | `bob_met_in_crypt`, `bob_knows_dennis` | `bob_crypt` |
| the cage opens | `bob_cage_unlocked` (needs `barrowcryptkey`) | `bob_crypt__unlock` |
| Bob home | `bob_freed` | `intro_bob_freed` (after he walks out) |
| Alice told | `alice_knows_dennis` | `alice_plough__told` (by Scout), or `alice_clearing` (by Scout, or from Bob) |
| Scout will go with them | `intro_departure_agreed` | `alice_clearing__home` ("I'll come.") |
| they set off | `intro_departure_begun` | `alice_clearing__home` (the same answer) |
| the dial smashed | `hobford_dial_smashed`, `gate.known.SIDING` | `intro_bear_on_the_dial` |
| out at Halfway Siding | `intro_departed` | `intro_siding_arrival` |
| at the inn | `intro_arrived_siding` | `intro_siding_to_the_inn` |

Both orders work: the Plough first (Alice asks Scout to find Bob) or the
Barrows first (Bob may hear the news from Scout and tell Alice himself).
Whoever knows tells the other on the way to the gate; if nobody knows,
Alice asks Scout there.

## Rules

- **The place gives the obstacle.** A stream, a hedge bank, a loft, a
  shut barrier, a goblin. No sign tells the player which button to press.
- **The small kit.** Run, one jump (rises about 88 px), drop through a
  one-way floor, the strike. Every room carries `withheld_verbs`
  (`SMALL_KIT_WITHHELD`). Swimming is not withheld: water slows, it does not
  kill.
- **No route is gated on a story fact.** A door changes because a lock, a
  lever or an obstruction changes. One shortcut is the exception (D21). Knowing a route (Alice's map, Bob's marks)
  helps find it; every passage is walkable without it.
- **Any order.** The three directions (Alice's request, the goblins, the
  country) are reachable from the first exterior room, and each can be done
  first, last or never. Later lines read what happened (world facts and
  items), so returning anywhere never contradicts.
- **Every required route is walked by the census** with the level's own
  kit (`walked_route_census`, the robot's abilities intersected with
  `AbilitySet::all_but_listed(SMALL_KIT_WITHHELD)`), not only checked by
  `check_reach`, which compares heights and nothing else.
- **Writing** follows `docs/authoring/anti-llmism-style-guide.md`. The
  Creator is a practical engineer: no destiny speech. Gem, Dil and Harper
  are not in the opening and are not named in it.

## Map

```
                                                                                                                          [THE FELL's top]--[THE MOOR]
                                                                                                                                             intro_moor
                                                                                                                                              | door
                                                                                                                                             [THE BARROW]
                                                                                                                                              intro_barrow
[THE WORKSHOP]--[HOBFORD LANE]                                          [THE HIGH MEADOW]--[THE GATE CLEARING]
 intro_wake_room  intro_hobford_lane                                     intro_high_meadow   intro_gate_clearing
                        \ the bank path down             the hill path up /                   \ the freight track down
                         [THE MILLSTREAM]--[HOBFORD]--[HOBFORD WOODS]                             [THE FREIGHT SIDING]--[THE FELL]
                          intro_millstream  intro_hobford intro_woods (Bob's camp)                 intro_freight_yard    intro_fell
```

One line of rooms, west to east: the barn on the west hill, the valley, the
gate on the east hill, and past the siding the fell, the mountain beside
the gate's hill. Each join is an edge at one height; the lane, the
meadow and the clearing are hill rooms that climb between the hilltops'
height and the valley's on slopes. The design and its reasons are in
[Hobford polish](hobford-polish.md) ("The land").

Ids: `intro_wake_room` and `intro_freight_yard` are kept (tests, the gate
network and saves name them). The rest are new. Removed from the intro
world: `intro_escape_shaft`, `alice_relay`, `bob_relay`. The Drain Market
(`drain_alley`) and the culvert (`under_town_pipes`) stay as town rooms
under the gate stack, outside level 1 (D5).

| room | title | what the place asks | who is there |
|---|---|---|---|
| `intro_wake_room` | THE WORKSHOP | walk, the first jump (the test plinth), up to the parts loft and back down (drop through) | the Creator |
| `intro_hobford_lane` | HOBFORD LANE | the first open air, high on the west hill; the bank path down to the mill | Alice, hens |
| `intro_high_meadow` | THE HIGH MEADOW | the hill path up from the woods, the shepherd's terrace, a dry-stone wall | a farm dog, two cloud sheep |
| `intro_gate_clearing` | THE GATE CLEARING | the gate on the hilltop, the guard post, the barrier and its lever, the freight track down | the gatekeeper (`npc_valley_gatekeeper`, D20) |
| `intro_freight_yard` | THE FREIGHT SIDING | the goblins' camp: a fight in tiers of stacked freight | goblin raiders, their foreman |
| `intro_fell` | THE FELL | the climb: the drove road up slopes, the sheepfold's wall, the scree, two crags, the top and its cairn; east from the top, the moor | the shepherd (`npc_valley_shepherd`), cloud sheep |
| `intro_moor` | THE MOOR | the outskirts at the fell's height: heather, a peat cut with water in it, a stone row, the barrow's mound and its door | goblin scavengers in pairs (`npc_goblin_scavenger`, a gun-sword off the freight) |
| `intro_barrow` | THE KING'S BARROW | the steps, the family graves, and the passage to the tally vault | Barrow Shambler and Barrow Crawler |
| `intro_barrow_cairnfield` | THE CAIRNFIELD | two smaller mounds and a place to set up survey equipment | the votive mound and the watch mound |
| `intro_barrow_tally_vault`, `intro_barrow_royal_tomb` | THE TALLY VAULT, THE ROYAL TOMB | the salvage store, the king's arena, and the grave goods | Barrow Wight, Haunted Toaster, Barrow King |
| `intro_millstream` | THE MILLSTREAM | stepping stones, the mill wheel, the pond (swim), a cracked wall behind the wheel | the miller (`npc_valley_miller`) |
| `intro_hobford` | HOBFORD | the street, roofs and lofts, the notice board, the well | the trader and the innkeeper (`npc_valley_trader`, `npc_valley_innkeeper`); the knight-errant and the hedge wizard (`npc_valley_knight`, `npc_valley_wizard`) |
| `intro_woods` | HOBFORD WOODS | roots and fallen trunks, the goblins' trail, a hollow tree | Bob; the ranger (`npc_valley_ranger`) |
| `intro_salt_run` | THE SALT RUN | under the valley, dark (75%): the old mill race's steps and channel, the foot of the well, boards up the oak's roots | puppy slugs |

## Scene by scene

What is built. Ids of dialogue nodes are in
`assets/dialogue/sandbox/intro.yarn`, cutscenes in
`assets/data/cutscenes/intro.ron`, fights in
`assets/data/encounters/goblin_encounter.ron`.

### The workshop (`intro_wake_room`)

A converted barn, one floor, and its yard: the loft at the west end (a
crate up to its one-way boards, the torque gauge at the far end), the test
plinth (a step of 48), the charging cart and its ramp, the Creator at his
bench, the barred barn door, and the yard outside it to the lane. The cart
stands beside the Creator, so the first view holds Scout waking and him at
his bench; the door is in the same view when they talk, and the yard is out
of it (staging rules: [level design guide](../../authoring/level-design-guide.md)).

1. Scout wakes on the charging cart. Dennis is at his bench. His case
   is on the bench. Scout can explore, ask Dennis questions, and do the
   practice lesson with the torque gauge, the plinth, and the sandbag.
2. Dennis hears a cart during the conversation. Scout can also start the
   raid by approaching the barn door. A raider takes a charge from the yard
   and throws it at the barred door. The blast breaks the door.
3. All three raiders enter. One reads the job sheet and questions the
   address (`wrong_list_clue_1`). The scene releases the raiders to combat.
   Dennis joins when he sees the fight. The brute enters after the three
   raiders fall.
4. Scout beats the brute. The brute knocks the group back and takes a
   second charge from the yard. Dennis moves to stop him. The bomb wounds
   Dennis. The brute takes the bench case and carries it to the far end of
   the yard. The case keeps its identity when the save places it at the
   siding.
5. The camera returns to Dennis. He tells Scout what is in the case and
   dies. His death persists. The yard gate opens after his final words.

### Hobford Lane (`intro_hobford_lane`)

The first open air: the lane outside the barn, high on the west hill, hens,
and the valley below with the gate far off on the east hill. Alice's survey
line is pegged across the lane west of her station (`alice_survey_line`, a
24 px `LockWall` on `bob_field_survey_received`): a step over, until Bob's
survey is in. Past her the bank path goes down to the mill in two pitches
with a landing between; the lane's east edge is at the stream's height.

**Alice** (`meets_the_player`), `alice_lane`:

- First meeting (`alice_met_scout`): "Hello? I heard shouting from the barn.
  Is he...?" Scout answers "He's dead. Goblins came in." or "Who are you?".
- `alice_lane__topics` (optional, any order): what she saw (five goblins,
  a handcart with a crate, up the track toward the ring; they will sit at the
  siding until the freight window; "One of them had a hammer as long as I
  am. I'd leave them alone.", `alice_told_goblins`); what she is measuring;
  her request; or go.
- `alice_lane__ask`: Bob is camped in the woods past the village, on the
  trail from the siding, and does not know the goblins are here. "I'll tell
  him." sets `alice_route_note_carried` (the flag chain adds
  `map_basic_unlocked`); "Not now." sets nothing.
- Later lines read what happened: Bob told (`alice_lane__bob_told` sets
  `alice_heard_bob_moved`, and thanks Scout differently if she never asked),
  the case recovered (`intro_creator_notes_recovered`), the siding fight won
  (`encounter.cleared intro_freight_yard_fight`).

### The high meadow (`intro_high_meadow`)

The hill path climbs out of the woods in two pitches. Halfway up is the
shepherd's terrace, with his hut (a step of 64), the oak and the farm dog
(`companion_dog_roam`). At the top a dry-stone wall to hop and the road on
to the clearing.

### The gate clearing (`intro_gate_clearing`)

Standing stones, the guard post, the barrier (`hobford_barrier`, a
`LockWall` on `world.flag_set hobford_barrier_lifted`) and its lever beside
it on the road's side. The lever sets the flag and nothing clears it, so
the barrier stays up once lifted. Behind it the gate of the new facility
`hobford_ring` (address TILLAGE, D18), its dialer and terminal. Past the
gate the freight track goes down the hill to the siding.

### The freight siding (`intro_freight_yard`)

The Goblin Bruiser confronts Scout at the foot of the freight track. Two
raiders fight first. Then the foreman and another raider join. The foreman
fights with a stone club. The platform bell can reset this fight. The work
order on the goblins' crate names the workshop at the old mill
(`wrong_list_clue_2`, D17). Scout recovers Dennis' notes when they take the
case beside the crate. The quest
`intro_creator_case` reads `intro_creator_notes_recovered`. The track back
up the hill is the way out.

### The millstream (`intro_millstream`)

A west bank with a hollow under it behind a cracked wall (breaks to the
strike; coins inside, and a hatch in its floor down to the salt run), the
stream with stepping stones flush with the bank
(a miss drops Scout in the water, which slows and costs a climb out), the
mill's porch, upper floor and loft window (coins). East is Hobford.

### Hobford (`intro_hobford`)

Cottage, smithy and inn with porches and roofs to climb (coins in the
smithy loft), the well, signs for the gate goods shed and the inn, the
notice board (the freight window, a lost hen, strangers at the ring). West
the millstream, east the woods.

### The salt run (`intro_salt_run`)

The smugglers' passage under the valley (2026-11-16, [TN2](../engine/dark-rooms-and-tunnels.md)):
salt came this way and not through the gate's toll (the smithy sells it as
gate goods). From the hatch in the millstream's hollow the old mill race
steps down to its channel (ankle-deep water, two puppy slugs), climbs out
under the village past the smugglers' chalk tally ("112 SACKS. 0 TOLLS."),
reaches the foot of the well under the village's well (its shaft open
above, a bucket of coins: "SOMEBODY UP THERE THREW A WISH DOWN HERE"), and
runs on to a note ("IF YOU CAN READ THIS, YOU ARE NOT WORTH YOUR SALT. TURN
BACK.") and the boards the smugglers wedged between the oak's roots, up to
the shelf under the oak and the way up into the woods. It is a way, not a
gate: the street above is always open. Dark at 75% (DR1); the
smugglers' lanterns light it from the hatch to the well, and daylight falls
faintly down the well's shaft (at High, DR2's light map); past the well it
is dark, and the light is the one you carry: a spare lantern hangs by the
hatch (the Lantern, a key item that widens your light). Its ways out are
ladders up to a trapdoor at each end.

### Hobford woods (`intro_woods`)

Roots, a fallen trunk, a hollow oak split open with three shelves inside
(a health pickup at the top) and a gap between its roots down to the salt
run,
the lost hen, a goblin lookout at the far end. **Bob**, `bob_woods`:

- Without Alice's message: "Just walking through." (the noise on the
  trail), "What are you doing out here?", "There are goblins at the
  siding." (he moves anyway), or leave.
- With it: "Alice says move your camp off the trail. There are goblins at
  the siding."
- `bob_woods__warned`: he moves up by the hollow oak, gives his survey sheet
  (`fieldsurvey`) and sets `bob_field_survey_received` (the flag chain adds
  `map_private_marks_unlocked`). That takes up Alice's line across the lane.

East, the goblins' trail out of the trees and up the hill path.

### The Barrows

From the fell, the road crosses the peat cut on a stone causeway. The king's
barrow opens off the moor. The road continues to the cairnfield and its two
burial mounds. The entrances open the same dungeon chart from the Fantasy
Dimension map. The chart shows the passages between known rooms.

The family graves lead east to the Votive Mound. A breakable stone coffer
sits below the slab in the first pit. The Bronze Ward Key rests on a shelf
above the Votive offerings. Break the fallen masonry to reach the Bone
Choir. The upper gallery leads past the bronze bells. The lower aisle
passes the burial niches. Both routes reach the offerings.
A shaft with stone ledges leads from the family graves to the Tally Vault.
The Watch Mound connects to the west end of the vault by a service passage.
Ledges on both sides of the Watch Mound's fallen lintel lead to its cache.
A pile of skulls on an east ledge holds a health pickup.

Two seals protect the way through the Tally Vault. The Bronze Ward Key
opens the first. A second shaft leads down to the Wheelworks. One wheel
moves the counterweight between the high and low passages. The other
opens the sluice grille. The Wheelworks leads east to the Reliquary.
A service can at the Reliquary entrance restores health before the wardens.
The wardens guard the grille. A haunted refrigerator patrols the chamber
beyond it with the Crown Key, which opens the second seal on the way from
the Tally Vault to the Royal Tomb.

The family graves and the guards predate the gate. A breakable box sits
on the tally shelf above the sorting dais. Discarded appliances and cables
appear below it. One toaster moves on its own.

The Barrow King closes the distance on foot. His claw strikes one side.
The sceptre sends tremors along the ground. Jump onto either plinth to
stay above a tremor. At lower health, the king marks tall areas with his
lamp. Step out of a marked area before it flares. In the last phase, one
sceptre strike sends two tremors in sequence, one on each side. Strike
while the king recovers. When he falls, the grille opens to a chest with
30 coins. His defeat also opens the dry passage from the Bell Cistern back
to the treasury. A shaft with corbels connects the cistern to the Reliquary.
Stone piers across the pool lead to a separate warden's box. The Hall of
Bosses has a practice copy with its own defeat record.

The watch mound has a sheltered alcove for a possible encounter with Bob.
Bob's existing survey encounter remains in Hobford Woods. His rescue,
possible outcomes, and effects on later scenes are open decisions.

### The High Road

Stone steps lead up the west side of Hobford Lane. The last step is 144
units below the road above the workshop. Scout can use the air jump in the
lane. The road continues across the room boundary at the same height.

Beyond the stair, stone terraces climb from the Workshop Ridge to the High
Pass. Scout jumps across the upper shelves to the storm shelter. A ledge
below the east shelves gives Scout a way back up after a fall. The winch
near the shelter opens both shutters of the lower service gallery. On
return visits the gallery gives Scout a route around the upper gaps and
the greater imp. The Alder Descent's terraces lead to Brackenford. The
outfitter, cooperage, and Alder Arms have working doors.
The inn stair leads to a loft door onto the roofwalk. The old watch
road leads to Bellback's pen and an optional toll box. The roads and shelter
have return routes. The Workshop Ridge has a small imp. A gargoyle and
manticore hold separate terraces on the descent.
At the Old Watch, Scout can stop on a low ledge near the entrance before
approaching the Treant on the flat road. Beyond the fallen wall, Bellback
guards the old toll box on a separate shelf. The royal tomb reward is
independent of the High Road.

Scout can meet faeries at the millstream, in the woods, and in the storm
shelter. A gnome lives in Hobford. A tinker and a forager live in Brackenford.
Centaur archers watch the millstream and the Workshop Ridge. Minotaurs live
in Hobford and Brackenford. These residents talk to Scout and defend
themselves when provoked. The Trail Centaur, shelter faerie, and Brackenford
residents warn Scout about the enemies and point out the toll box.
Scout can find oil on the pass lookout, in the storm shelter, and at the
Brackenford trail.

### Town interiors

Hobford's lower street opens into the cottage, Gate Goods, and the Plough.
The upper street opens into the weather house, guild office, and watch
house. The guild's top gallery has its own entrance to the trophy room.
The road also passes the mill, shepherd's bothy, and gate office, each
with its own interior. The mill and watch house have upper floors that
Scout can reach by jumping. A door opens at the physical threshold in
each building.

Town interiors use the `fantasy_timber_interior` skin. It shares the
workshop timber tiles for solids and one-way decks. The tile renderer
draws each deck from its collision bounds. Wall
panels draw behind the tiles. Place deck edges on the 16-unit collision
grid. Posts reach the floor. Set the feet of each prop on the deck or on
the top of its furniture.

### Choices

From the lane the player can, in any order or not at all: talk to Alice and
take her message (`intro_cartography_route`, "A Message for Bob": Alice,
Bob, Alice again); go after the goblins at the siding (the fight, the work
order, the Creator's case); walk the country (the meadow, the clearing and
its barrier, the millstream's hollow, the village roofs, the woods' hollow
oak). Bob can be warned without Alice's message. One way changes on a
story fact: Alice's line across the lane comes up when Bob's survey is
closed (D21). It is a step over, so no way waits on it.

## Systems used

- `withheld_verbs` on every level-1 room (`SMALL_KIT_WITHHELD`).
- Encounters with waves. The siding bell resets its fight. The workshop
  raid occurs once.
- A room's `while_live` line held back by `while_live_when` (a condition
  line): the raid starts when the conversation sets its flag. Dialogue
  cannot start an encounter itself (it cannot name an occurrence).
- Cutscene roles identify Dennis, Scout, and the brute. The arrival waits
  for the raiders in Dennis' room. The theft waits for bomb damage, case
  custody, and departure.
- Gated `LockWall`s on `encounter.cleared`, `world.switch_on` and
  `world.flag_set`.
- Story-flag pickups and chest rewards (`flag:` kinds); content validation
  counts a chest's story-flag reward as a writer of its flag.
- The gate network: a facility and ring row in `gate_network.ron`, the zone
  in `gate_portals.ron`.

## Art

Drawn in `tools/ambition_sprite2d_renderer` and registered in `SCENES`
(`backgrounds/hobford.py`):

- `hobford`: hill country on a clear morning. Cumulus, far hills, fields
  and hedgerows, the village roofs, the mill and its wheel, the ring on its
  hill with scaffold and a crane, cable poles, a fence, an oak and hedge in
  front.
- `hobford_gateside`: the same country without the ring and its steel, behind
  the gate clearing and the siding (level field `backdrop`).
- `hobford_woods`: trunks, canopy and light shafts.
- `creator_workshop`: the barn's plank wall, trusses, windows, shelves and
  a tool board.

Each look has a terrain skin (turf over soil; the woods' darker soil; barn
floorboards), motes, a door and six decor pieces (`terrain/skins.py`,
`motes.py`, `doors.py`, `decor.py`), and its rows in
`game/ambition_content_library/authored/catalog.json`
(`background.parallax.<look>.*`, `room.dressing.<look>.*`; without them a
room draws the default grid). Published with
`scripts/regen/backgrounds.sh --theme <look> --skin <look>`; the generator's
`WORKSHOP_LOOK`, `COUNTRY_LOOK` and `WOODS_LOOK` name them.

The props are `targets/props/hill_village_props.py` (nine pieces with
name-neutral `hill_*` ids), published, placed and captured
([Hobford polish](hobford-polish.md) row 8). The villagers are the valley's
residents (row 9 there).

## Provisional decisions

| # | decision | how to undo it |
|---|---|---|
| D1 | The settlement is **Hobford** (a hob is a household sprite in English folklore; the village had no goblins until the gate opened). The region has no name of its own yet. | rename titles and lines; ids carry `hobford`, so rename the rooms too if the name goes |
| D2 | **Scout** is the robot's name in the dialogue only. The protagonist row keeps `display_name` "Player Robot v3", which engine crates' tests pin (`ambition_platformer2d_actor`). | set the row's `display_name` and update those tests |
| D3 | A new game starts in the sandbox hub (`worlds.ron` `entry_room: "central_hub_complex"`). Jon confirmed this on 2026-11-17. The hub's door leads to the workshop. Tests of the hub and the robot's full kit name the hub explicitly. | Change `entry_room` when the maintainer requests a different start. |
| D4 | Oiler is not in level 1. He stays at the Drain Market under the gate stack (canon: the largest town's mechanic). His lines name Hobford. | put his `NpcSpawn` back in a level-1 room |
| D5 | `drain_alley` and `under_town_pipes` stay as town rooms outside level 1; their ways to the removed rooms are walled. The culvert's raft walk (`across_the_raft`) is deleted with its crossing. | regenerate the old rooms from the previous generator in git history |
| D6 | The Creator always dies; his death is not preventable (Q173, ruled 2026-11-26). | a branch in `creator_final_fragment` on a world fact |
| D7 | The conversation or the barn door approach starts the same raid sequence. | Change its request in `intro_training.rhai` or its door trigger in the map. |
| D8 | The brute carries the case from Dennis' bench. Scout recovers that case at the siding. | Keep its placement identity through pickup, departure, and recovery. |
| D9 | Alice's message: move the camp off the goblins' trail. Bob returns her chain himself. | rewrite her node |
| D10 | The clearing's ring is a ring of a new facility (`hobford_ring`, dimension `hobford`); its barrier and lever stand in front of it. | delete the facility and ring rows; wall the clearing |
| D11 | Music: `something_worth_building` (the workshop), `first_goblin_tune_v2_radio` (the siding), `doves_of_the_commons` (Hobford). Since 2026-11-17 the country is Hobford Goblins (`hobford_goblins`, Jon: goblin-motif variants in place of `a_possible_morning`), bound in `music_cues.ron`: `lurking` in the lane, the meadow and the millstream, `shadowed` in the woods, the gate clearing and the fell; the workshop raid plays `break_in` at the knock, `raid`, `brute` for the brute's wave and `aftermath` when it is won. The rooms' own `music` fields still name `a_possible_morning`, which a room binding takes the place of. | change the room fields or the bindings |
| D12 | Wildlife from the existing cast: hens and the farm dog. No puppy slugs in the country. | add rows to the rooms |
| D13 | `intro_wake_room` and `intro_freight_yard` keep their ids with new contents; the other level-1 rooms get new ids. | none needed: ids are internal |
| D14 | The town rooms (the gate stack, the Drain Market, the culvert) do not withhold the kit: they are past the level. The gate stack's old checkpoint (barrier, release switch, the door from the yard) is removed: it shut the combat lab's edge. | write `withheld_verbs` into those rooms |
| D15 | The torque gauge is a story-flag pickup (`intro_torque_gauge_found`) and the Creator reads the flag; no take verb. | an item and a take verb |
| D16 | Eve's cameo in the Drain Market is cut (her room went with the drains). | place `npc_eve` in a town room |
| D17 | The goblins' work order names "THE WORKSHOP AT THE OLD MILL, HOBFORD": they hit the barn because it had a robot in it. The mill in the millstream room is the address they meant. | change the work order's text |
| D18 | The Hobford ring's address is TILLAGE (inscription letters only). Its posted list is LEGAL; the note: "Freight window daily at noon. Persons by appointment." | change the ring row |
| D19 | The raid also starts when Scout walks to the barn door without talking to the Creator (its trigger is between him and the door), so the barn cannot be a dead end. The sim's agent action has no menu select, so the walked route takes this start and the playthrough the conversation. | put the trigger out of reach again (the raid then needs the talk) |
| D20 | Built 2026-11-14 ([Hobford polish](hobford-polish.md) row 9): the gatekeeper, the miller, the innkeeper and the trader, new chargen residents with their own Yarn nodes. | more villagers as the village grows |
| D21 | Alice's survey line across the lane is a low `LockWall` (a step over) on `bob_field_survey_received`, against the brief's "no story-fact gates": the Alice/Bob acceptance tests (`the_note_reaches_bob_and_opens_alices_return`, `the_hand_over_opens_the_wall_in_the_other_participants_room`) pin a wall that opens on Bob's survey. It shuts nothing. | a lever or a cut for the line, and port the two tests to another fact |
| D22 | The raid comes after Scout rests (Dennis's "I'd like to rest."), not at a door trigger: the nightfall bars the door (`intro_barn_door`, `gated_by: not world.flag_set intro_door_barred`) and the breach opens it. A Scout that never rests sees no raid. Supersedes D7 and D19. | a CutsceneTrigger at the door again |
| D23 | Bob is in the lane on the first day, not camped in the woods; Alice's message is supper at the Plough and her pencil (`alicepencil`). Supersedes D9 and D21: the survey line and its LockWall are gone. | regenerate the lane and woods from git history |
| D24 | A placement's `present_when` joins `world.flag_set` terms with `and`/`or` (`and` binds first), so a two-fact story state is written where the placement is. | single terms and helper flags |
| D25 | Bob's cage is on the Royal Tomb's vestibule floor (96 high: lower is no standing room for a walker), out of the king's wake radius; the key ring (`barrowcryptkey`) lies with the grave goods behind the grille that the king's defeat opens. | another room for the cage |
| D26 | Bob's rescue lines are in the rescue scene (`intro_bob_freed`: four `Dialogue` beats, then his walk out); the talk ends at the unlock. First they were in the talk, for a conversation hold that kept the talker held while a scene's line showed. Re-measured 2026-12-13: with a scene line before the walk, Bob stands in the open cage for the line and then walks out (`the_cartographer_walks_out_and_hears_the_news_at_the_gate`); the hold does not reproduce, so the lines moved as planned. | the lines in the talk again |
| D27 | The dial: a ring status `DialsOnlyWhile { flag, zone, reason }`; Hobford's keeps only `frontier_siding_gate` while `hobford_dial_smashed`. The flag is never cleared in Act 0. Hobford's terminal posts SIDING beside LEGAL. Supersedes the posted list of D18. | clear the flag (a repair) or delete the status |
| D28 | The departure is Scout's word to Alice in the clearing ("Let's go home."), not a volume: a CutsceneTrigger cannot wait on a fact, and no condition asks about distance. | a proximity condition, then a volume |
| D29 | Alice and Bob do not walk through the ring: they are placed at Halfway Siding's ring when Scout comes out, then walk into town. | a group crossing |
| D30 | The goblin camp is optional: a loading gantry crosses the freight yard over the platform, and the foreman's words, the fight and the work order start only on the platform (`YARD_REACH`). | full-height triggers again |
| D31 | The kit is the level's small kit (see Rules). The outdoor redesign (P3A) works with one jump and drop-through only: the woods have a canopy route and a brook gully, the meadow an oak climb and field terraces, the fell enemies placed for its ground (it stays a climb by the ground, Jon's note 8). | the generators in git history |
| D32 | Hobford's residents and the adventurers use the looks of existing characters with their own catalog rows (`npc_hobford_*`) so nameplates carry their names. Agnes is Agnes Bramble (the port has an Agnes). | new art per resident |
| D33 | The work order (D17) now names "ONE AUTHORITY ROBOT. ANY PAPERS UNDER LOCK", paid by the pound: the raiders' bounty. | change the text |
| D34 | The outdoor redesign (P3A) leaves Hobford's ground as it is: it is already vertical (upper street, guild hall galleries, watch tower), and its doors are walked with the small kit. The moor (tor, stone row, crate stack), the cairnfield (a cairn on each mound), the gate clearing (a trilithon with a coin on its beam; a signal gantry over the freight landing with a goblin scout on it) and the lane (an oak climbed from Bob's survey crates, a coin in its fork) are redone, each walked both ways; the millstream gets frogs only. See `level-zero-report.md`. Superseded in part: the lane and the clearing were first left as they were. | redo Hobford with the same generator patterns |
| D35 | The opening banks its story at checkpoints written in the talks (`<<checkpoint>>`): Alice told, her ask to come home, "I'll come.", the cage unlocked, "Let's go home.", Alice at the inn. A death puts the flags back to the last checkpoint (Q164); without these, one death on the way home undid the rescue. | one checkpoint, at the inn |
| D36 | A lane shooter (a Skirmisher whose volley has `aim: Level`) starts a volley only from its stand-off place, so it walks back in after its recoil. The gun-sword's recoil (380, tuned for a pirate on a shark) pushed a grounded goblin about 100 px per shot; it fired from where it landed and was out of its aggro radius after two shots, so the moor's scavengers stopped fighting. The recoil stays: it reads on a rider. | a grounded gun-sword with less recoil |
| D37 | The reunion is at the gate clearing, not the Plough: Bob, let out, fetches Alice from the Plough, and they wait by the gate office (`present_when: bob_freed and not intro_departed`). "I'll come." both agrees and sets off (`intro_departure_agreed`, `intro_departure_begun`). The walk after the king was ten rooms to the Plough and four back out to the clearing; it is now five, the way Scout came. Supersedes the Plough reunion of D28 (the departure is still Scout's word to Alice in the clearing). | Bob and Alice at the Plough again, and the two talks |
