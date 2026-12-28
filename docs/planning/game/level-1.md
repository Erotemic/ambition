# Level 1: Hobford

This page describes the current build. Use the [Act Zero production plan](act-zero.md)
for changes to first-night capture, the mine, the gate meeting and the
joint bear fight. Use the [playtest guide](act-zero-playtest.md) for checks.

**State:** OPEN. The intro generator (`generators/intro/make_specs.py`) builds
Hobford and its routes. The workshop, Alice, the freight raid and Bob's camp
are part of the opening valley. The Barrows extend east of the fell. The
High Road starts above the workshop and crosses west to Brackenford. A new
game starts in the sandbox hub (D3). Queue row
LEVEL-1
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
`docs/systems/gates-and-body-abilities.md`), so the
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

Hobford is a farming settlement that joined the gate network last year.
Garrett rents a barn west of town. Scout wakes on his charging cart and
can try the workshop lessons. Alice visits. She gives Scout a digital map.
Scout can keep it and decline the delivery.

Bob and Mayor Widdershins meet on Hobford's west approach. Bob copies the
western survey and adds the eastern route to Scout's map. Bob gives
Scout a pass for the Gate Authority freight lift and Pine Ridge. Widdershins invites Scout into Hobford. Bob
heads east for the Barrows. Scout can go home by the shortcut or continue
across the valley. The map errand and overnight rest are independent.

If Scout defeats the King before night, Bob goes to the inn. Otherwise
the King takes him prisoner. At night the raiders blast the workshop
door and steal Garrett's case. The
brute's bomb wounds Garrett, who dies after asking Scout to stay with
him. Alice returns from her visit to the Drover's Rest. When Bob is
overdue she goes to the Barrows to look for him. Scout can tell her about
the raid or rescue Bob first. Scout uses the king's key ring to open the
cell. Bob walks out on his own. Both cartographers return to the inn.

After the reunion, both cartographers must hear the news. They go to
the gate to report the raid at HQ. Scout can defer the trip. After
Scout agrees to go, a bear falls onto the dial. Scout, Alice and Bob
drive the bear off together. The surviving
address leads to Halfway Siding. The cartographers walk to the Lie-Down
Inn. The eastern freight siding remains an optional branch.

## Opening facts

| Event | Saved fact or item | Owner |
|---|---|---|
| Scout accepts the map errand | `alice_errand_accepted` | `alice_workshop__map` |
| Alice gives Scout the map | `alice_met_scout`, `fieldsurvey` | `alice_workshop` |
| Bob receives a copy and adds his survey | `bob_map_delivered` | `bob_survey_meeting__map` |
| The GA service route opens | `hobford_ga_survey_pass` | `bob_survey_meeting__map` |
| Bob and Widdershins leave the meeting | `hobford_survey_meeting_done` | `intro_survey_meeting_ends` |
| Alice leaves the workshop | `alice_left_workshop` | `intro_close_the_workshop` or `creator_intro__rest` |
| Scout rests | `intro_rest_requested` | charger rest control or Garrett's dialogue |
| The King captures Bob unless Scout defeated him earlier | Bob's whereabouts, `bob_avoided_capture`, `intro_raid_ready` | `intro_nightfall` |
| Garrett dies | `intro_creator_dead` | `creator_final_fragment` |
| Alice reaches the Barrows | `alice_reached_barrow` | `intro_alice_searches_for_bob` journey |
| Bob is met or hears the news | `bob_met_in_crypt`, `knows.npc_bob.dennis` | `bob_crypt` |
| Scout opens the cell | `bob_cage_unlocked`, with `barrowcryptkey` | `bob_crypt__unlock` |
| Bob sets out | `bob_freed` | `intro_bob_freed` |
| The cartographers return to the inn | `alice_back_at_the_plough`, `bob_back_at_the_plough` | their separate journeys |
| They reunite and share what they know | `intro_reunited` | `intro_reunion` |
| Scout postpones or accepts passage | `intro_departure_deferred`, `intro_departure_begun` | passage offer at the gate |
| The dial breaks | `hobford_dial_smashed`, `gate.known.SIDING` | `intro_bear_runs` |
| They reach Halfway Siding and the inn | `intro_departed`, `intro_arrived_siding` | arrival scene and Alice's journey |

## Rules

- **The place gives the obstacle.** A stream, a hedge bank, a loft, a
  shut barrier, a goblin. No sign tells the player which button to press.
- **The small kit.** Run, one jump (rises about 88 px), drop through a
  one-way floor, the strike. Every room carries `withheld_verbs`
  (`SMALL_KIT_WITHHELD`). Swimming is not withheld: water slows, it does not
  kill.
- **The public road stays open.** A pass opens the GA freight lift and
  Pine Ridge. The public route to the Barrows is independent of the pass
  and the gate ring.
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

The public road goes east from Garrett's workshop through the lane and
woodland to the lower meadow, Hobford, the East Farm, the Gorge Bridge, and
the moor. The King's Barrow is the first entrance to the burial hills.
The cairnfield paths open after the king falls.

The Gate Administration (GA) outpost is on the upper meadow, over the lower
meadow. A climb joins the two at each end. The public road goes below the
outpost and needs no pass. The barriers close only the yard around the ring.
East of the outpost, the gate road goes down into Hobford. The village stairs connect the upper street
to downtown. A road west from downtown reaches the mill.

| Room | Purpose |
|---|---|
| `intro_wake_room` | The workshop, its yard, the ridge over them, the survey lane and the mine's gallery, in one room. The recharge station has a separate rest control. The mine opens at the foot of the cliff. |
| `intro_woods`, `hobford_lower_meadow` | Woodland brook, canopy route, and the public approach to town. |
| `intro_high_meadow`, `intro_gate_clearing` | The uphill path, Authority barrier, gate terminal, and bear arena. |
| `intro_hobford`, `hobford_plough` | Upper street, smithy, and the Drover's Rest. Alice and Bob use the inn as their meeting place. |
| `hobford_downtown`, `intro_millstream` | Purl's mending stall, town stairs, and riverside mill road. |
| `hobford_east_farm`, `intro_fell` | Farm and fishing pond, bridge, and river shelves. The farm has two roads: under the hay barn and over the pond bridge, or from the hay wagon through the loft and on the hay sling to the wind pump. |
| `intro_moor`, `intro_barrow` | Moor and the first entrance to the Barrows. |
| `intro_barrow_tally_vault`, `intro_barrow_gaol`, `intro_barrow_royal_tomb` | The seals, Bob's cell, and the king's arena and key. |
| `intro_freight_yard`, `hobford_eastern_pass` | The optional eastern raider camp (tents, fire and stakes under the gantry, a lookout with a stash on the crag over it) and the closed pass beyond it. |
| `intro_salt_adit`, `intro_salt_run` | The salt mine: a shaft down from the gallery, then the workings. The crew examines the seam above the brine cavern. |
| `hobford_iron_mine` | The old iron mine under the meadow's low road, by a grate: a rat's spur, and a flooded stope crossed to a pay box. Optional, one jump. |

## Scene by scene

What is built. Ids of dialogue nodes are in
`assets/dialogue/sandbox/intro.yarn`, cutscenes in
`assets/data/cutscenes/intro.ron`, fights in
`assets/data/encounters/goblin_encounter.ron`.

### The workshop and the lane (`intro_wake_room`)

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
2. Scout can go out or stay while Alice visits. The rest option and the
   charger control advance the night after Alice leaves. At night Garrett
   hears the raiders' cart. A raider takes a charge from his pouch and throws
   it at the barred door. The blast breaks the door.
3. All three raiders enter. One reads the job sheet and questions the
   address (`wrong_list_clue_1`). The scene releases the raiders to combat.
   Dennis joins when he sees the fight. Two sword raiders and two brutes
   enter after the first three fall.
4. When one brute falls, the survivor orders the retreat. He knocks the
   group back and draws a charge. Dennis moves to stop him. The bomb wounds
   Dennis. The brute takes the bench case. The remaining raiders run out
   down the lane as he carries it to the yard's far end. The case keeps its
   identity when the save places it at the outbound shipment anchor.
5. The camera returns to Garrett. He asks Scout to stay for a moment and
   dies. His death persists. The fade advances the clock to dawn.

The yard goes on into the lane with no exit between them. Alice walks up
the lane to see Garrett. The night falls once she is out of the yard. The
west end of Pine Ridge meets the upper landing. Stone ledges lead down the
cliff to the mine. Its gallery goes back west under the barn, to a shaft down
to the salt workings. The road continues east through the woods. The barn
has music of its own (`LookZone`, field `music_track`).

### The upper meadow and the gate precinct

From the woods, take the low path east or climb past Mutton's cottage
to the gate office. On the low path, cross the field wall and the ford.
The shallow bed lets Scout recover from a missed jump. Climb the turf
shelves on either side of the stone ridge. From the oak, try the higher
route to the coin. Bob and Widdershins meet east of the ridge.

The outpost follows the maintainer's sketch (D17). The ring is in the middle
of a fenced yard, between two watchtowers that Scout can climb. A checkpoint
arch is over each barrier. The west climb goes up from the field wall to the
old stones. The east climb is the freight hoist, up to the freight yard. From
the high shelves by the oak, the riggers' walk goes below the outpost to the
hoist. The freight yard has a rest for travelers with gate sickness. The gate
road leaves it to the east and goes down by terraces to Hobford's upper street.

A player without the pass can get to both sides of the outpost, but not
through it. Use the pass at the lift west of the survey tent. Its upper door
opens outside the freight barrier. Walk west past the ring and the office.
Cross Pine Ridge to reach the workshop. The
gate terminal checks authorization separately. After the bear damages
the dial, use the surviving Siding address.

### The eastern camp (`intro_freight_yard`)

The optional raider camp is beyond the Barrows. The route stops at the
rockfall. The brute sends the case to the outbound shipment anchor beyond
the camp.

### Riverside mill and downtown

The mill road follows the stream to downtown. Purl has a work table and
cloth stall by the town stairs.

### Hobford (`intro_hobford`)

The upper street has the smithy and the Drover's Rest. Stairs lead to
downtown. The road continues east to the farm pond, where Goose and Anvil
can meet for a morning's fishing.

### The salt mine (`intro_salt_run`)

Move right from the workshop, descend, then go left through the side
of the mountain. The adit has a side exit. The far end is a door
on a crag in the raised forest (`hobford_ga_viaduct`); use Interact.

Ask an adventurer at the Plough to go to the mine. The five adventurers
also leave on their own every third morning. They meet at the stone arch
below the workshop. The first arrival waits up to 30 game minutes for the
others. When all five are there, they pause for three game minutes. If
someone cannot get there in time, the group turns back.

The party fights the vermin it meets (`clears_the_road` in
`npc_lives.ron`), with Scout or without. A blow in such a fight leaves a
member at least one health. Members mend between fights; the party goes home
when one of them has a quarter of their health left.

Follow Cricket's light across the brine. The brine cavern is the lair of the
Great Puppy Slug, the mine's boss (`rhai/great_puppy_slug.rhai`). It wakes
when Scout or the party comes near, howls, and crawls to and fro. Jump its
rush; hit it while it is dazed. No wall shuts for the fight, because the
party comes through too. The slug is back when Scout rests, as the cutters'
strongbox is full again. Then climb the steps to the sample site. The party examines the salt and returns to the Plough
by the hollow oak on the forest's crag. With one jump Scout can leave that
way and cannot climb back to it. Scout can make the trip alone.

### Hobford woods (`intro_woods`)

The woodland road follows the brook. Frogs live below the fallen trunk.
The old walk in the canopy passes a spider and reaches the magpie's ledge.
On the road toward the meadow, Scout passes the hollow oak, a lost hen,
the ranger and an old lookout.

### The Barrows

From the fell, the road crosses the peat cut on a stone causeway. The king's
barrow opens off the moor. The road continues to the cairnfield and its two
burial mounds. The entrances open the same dungeon chart from the Fantasy
Dimension map. The chart shows the passages between known rooms.

Scout can reach the King before the raid with the starting kit. The family graves
lead east to the Votive Mound. A breakable stone coffer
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

Bob waits in the gaol off the Tally Vault. The king's key ring opens his
cell. Bob walks back to the Drover's Rest and meets Alice there.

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
| D22 | The raid starts after Scout rests. At nightfall, `intro_door_barred` puts the timber door in place. The scene waits for the blast to break `intro_barn_door` before the raiders enter. Supersedes D7 and D19. | a CutsceneTrigger at the door again |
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
| D37 | The reunion and passage offer take place at the Drover's Rest. The journey to the gate starts when Scout accepts. | Adjust the inn staging after playtest. |
