# Act Zero: human playtest revision

Use the [Act Zero production plan](act-zero.md) for priorities and
acceptance through Halfway Siding. Continue the work without waiting for
another maintainer session. This guide records the current build and
earlier observations. Use [content decisions](../../authoring/content-decisions.md)
to distinguish approved details from provisional content.

## Current playtest priorities

Start with the [next production pass](act-zero.md#next-production-pass).
Use the checks below for regression coverage. The old mail tram has
been removed. Follow Duckworth through the current workshop exit.

1. [Leave the Plough and cottage](../engine/room-transition-loading.md#t0--keep-a-valid-crossing-when-its-destination-changes)
   while residents move through town. Check the first press.
2. [Follow Duckworth from the workshop](../../systems/live-rooms.md#crossings).
   Compare his feet and body with the two travelers on the surface.
3. Listen to [overheard speech](act-zero.md#sound-for-nonblocking-dialogue)
   before and during a join. Check both cast pairs.
4. Go [right, down and left](act-zero.md#act0-mouth--enter-the-mountain-from-the-side)
   into the mine. Observe [the first rat](character-combat-quality.md#the-first-salt-mine-rat)
   without helping. Walk left past the lamps without pressing Interact.
5. Try the [early King victory](act-zero.md#4-let-the-first-day-change-bobs-fate)
   and the [joint bear fight](act-zero.md#7-fight-the-bear-together-and-break-the-dial-on-screen)
   at ordinary speed. Check the music and reactions at the bear impact.
6. Watch [Scout wake up](act-zero.md#act0-power--scouts-picture-and-sound).
   Jump on and off the cart. Return after leaving. Check that the cart
   stays together and the power-on effect does not repeat. Listen for
   the separate signal loss when Scout loses consciousness.
7. Visit town early. Note who uses Scout's name and when they could have
   learned it. Repeat after an introduction.
8. [Follow Mutton home](hobford-polish.md#act0-mutton--one-shepherd-and-a-usable-home).
   Compare him with the doorway. Check both sides during the same visit.
9. Jump across open room edges in both directions. Trace the river from
   the workshop to the gorge. Check where you can safely turn back.

## An hour in Act Zero (playtest guide)

Start a new game (`./run_game.sh`; a fresh save). The main route (the automated
playthroughs take it in 8 to 10 minutes of game time; a first-time player
will take longer): the workshop and Garrett, Alice's
map to Bob on the meadow, the night and the raid, the Barrows (Bob's survey,
the Barrow King, Bob's cell), and the report at the Drover's Rest. Around it,
things to find, in no order:

- Hobford by the clock. Residents keep days: Gherkin's stall and his
  cabbage, Purl at her stall, Tuppence and Temper arguing the order at
  eleven, Kit at Temper's counter at noon, Mutton's flock on the high meadow
  and his wool at Purl's in the morning. The inn in the evening: the band,
  the adventurers, Sir Cumference's laser sword, one of Mutton's cloud sheep.
- Temper sells a lantern and health plates; Tuppence health cells and bombs.
- The salt mine under the mountain: dark without a lantern (walk near
  Cricket for light on a scheduled or requested trip: the flashlight in her
  hand is a lamp), a
  hidden pogo climb to the gate authorization device, the cutters' strongbox
  that renews when Scout rests.
- The gorge: the clam divers' store behind a cracked seam only a bomb
  breaks, a river pearl, the otters.
- The King's bomb bag behind the grave goods grille once he falls.
- Small finds: the farm's hidden egg, the meadow oak's crow's nest, the
  woods' magpie hoard, the downtown crate cache, the watch house's oil.

What to watch for: where a player stops knowing what to do, a jump that
reads wrong, art that floats or covers a cue, a resident who stands still
when the hour says otherwise, a scene that plays twice or not at all.

## Revised opening

At the workshop, try practice before and after Alice arrives. Stand near
the desk to hear Garrett and Alice. In the lower meadow, listen to Bob
and Mayor Widdershins. In each place, check that Scout can move while
the dialogue box shows each speaker's portrait and words. Approach
either speaker. When the box shows “Interact to join”, press Interact
once. The first line must wait for Scout. Open Quest and move down to
read recent lines.

Alice sends the digital map to Scout at their first meeting. Bob adds his
survey. Return to Alice after delivery, or decline twice, to learn about
the charger. To end the day, press Interact once at the charger, or
confirm the rest choice with Garrett. The charger ends the day after Scout has
met Alice, unless Scout still carries her map for Bob. The screen shows "NEXT
MORNING" and the raid comes at first light, within about 15 seconds.

Bob's survey pass opens the freight lift and both outpost barriers. The
forest road over Pine Ridge is open to anyone from the start. Enter by the freight booth. Pass the ring and the gate
office on the way west. Check that the pass gives no authority to dial.
Without the pass, climb from the public road or cross the forest to
reach the office. Try the
route to the King before the raid with the starting kit.

### Workshop checks

- In the first lesson, land on the block while Garrett walks. Miss the
  bag, then strike it. Only a hit can finish practice. Stop and ask again.
- Approach the desk late. Check that the two speakers face each other
  during their greeting. Walk past, then join through Garrett.
  Check that he turns to Scout for the introduction. Alice and Garrett
  must stand until Scout accepts or declines the errand. Check that
  they sit after the conversation ends. Check that Scout has one map
  after a reload. Decline once and check that night is still locked.
  The visit and night use the same story facts on both routes
  (`f2b1b0739a`). The log keeps the last 64 entries for each listener
  in this session (`9afa0d68f9`). Check that leaving Quest resumes the
  same line (`c4aa9c3029`).
- Watch the brook frogs turn in water. Check that only damage produces
  a hit flash (`e3924cf299`). Follow a traveler across a short approach
  (`7dc7a2aaa2`). Walk two controlled bodies past each other in the
  meadow. Keep firm contact in matches that request it.
- In the medium profile, jump at the gate office and check both signs
  (`657788937a`). Look along a platform at an angle. Each post must
  stay attached to its deck as the view moves (`50176f9768`).
- Ask a party member at the Plough to visit the mine. Follow the party
  to the cave mouth below the workshop. Talk to one member on the road and
  again while the party waits. Check that all five stop before entry.
  Follow Cricket to the sample site. Use Interact at the ladder to reach
  the woods. Return through the hatch. Go west through the workings,
  climb the adit and turn east to reach the lane. Check the map separately. Door links can cross regions.

Run these checks from the repository root. Check which tests ran.

```sh
cargo test -p ambition_app --test app_it -- the_creator_answers_each_confirm intro_training a_journey_over_rooms alices_reading_reaches_bob a_conversation_waits_under_the_pause_menu the_errand_and_the_lifted_barrier_survive_a_reload
cargo test -p ambition_app --test app_it -- --ignored the_opening_is_played
```

### Before the raid

1. Give Scout time alone with Garrett. Keep practice optional. Let
   Scout hear Alice and Garrett and join their conversation. Keep the
   errand optional. Teach recharge after the visit or a clear repeated
   refusal. Reserve the private exchange for when Scout has left.
2. Alice gives Scout a digital map to keep. Bob adds the survey at
   the meadow meeting with Widdershins. Scout can hear about the
   Barrows, visit town or go home. Keep a later way to get the map
   if Scout misses the meeting.
3. Bob arranges access through the Gate Authority checkpoint. Make that
   access persist after a save and reload. Compare the public road with
   the freight lift and Pine Ridge using the opening movement kit. The
   lower public road stays open. The ring has its own operating rules.
   Show the river and canyon on the first trip. Leave the full lower
   route for later abilities.
4. Bob goes toward the Barrows after the meeting, including when Scout skips
   the errand. Let Scout follow, visit the outpost, explore town, or return
   to Garrett. Keep the Barrows entrance available for an early visit. A gap
   deeper in the dungeon is a candidate for teaching an early dash. First
   show how Bob crosses it with his own capabilities. Test the gap with the
   starting kit and the proposed upgrade. The dash and its source remain open.

### After the raid

1. Let Alice start her own search when Bob is overdue. Scout can report the
   raid before, during, or after that search. Prefer a meeting inside the
   Barrows at a place Alice can reach and share what she has learned.
   Scout can continue alone. If the current rooms cannot stage that scene,
   have her check the entrance and return to Hobford to ask for help. Account
   for Scout freeing Bob before Alice reaches the search site. Preserve the
   key, Bob's walk out, and the reunion after both cartographers arrive.
2. Once they have reunited and heard the news, Alice and Bob close the survey
   and prepare to report the raid. Have them offer Scout passage while they
   are still in town. In the planned revision they pack, travel to the
   gate office and wait indefinitely. Scout accepts at the gate. Check
   a delay, a return and a conversation with each cartographer.

### Build and playtest order

Use named places and native journeys. Let the cast continue when Scout
changes rooms. Track the map handoff, road
access, captive status, and accepted passage as separate facts. Play from a
fresh save with the errand accepted and skipped. Check an early Barrows visit,
both orders of rescue and news, and a reload during Alice's search or Bob's
return. Verify that deferring passage leaves Scout free to explore and that
accepting it leads through the bear encounter to Halfway Siding.

Run `the_survey_pass_opens_the_high_road` to walk both return routes
from the survey meeting with the opening movement kit.

The save checks cover the survey pass at the meadow checkpoint and Bob's
return after rescue. Bob has the same saved identity at the meadow, in the
gaol, and on the road home. Scout can reach the King on the first day. Test both
the early victory and the rescue after the raid.

The rescue-first playtest skipped the errand. Scout deferred passage,
left the inn, came back to accept, fought the bear, and found both
cartographers at the Lie-Down Inn after the gate trip.
Room crossings on that run used the short form of the playtest.

The full keyboard playtest delivered the map, reported the news to Alice
inside the Barrows, freed Bob, and reached the same inn in Western. With
the survey pass, both cartographers can reach the gate office before
Scout uses the lever. Check the bear and the damaged dial with the
manual release in both positions.

## Valley rebuild order

Use the opening handoff, valley plan, sketches, and household baseline in the
story repository. Use the current content decisions for properties the
maintainer approved. Finish at the first playable arrival at Halfway Siding.

1. Connect the western workshop, woodland, lower meadow, town, farm, bridge,
   and Barrows. Add an upper meadow approach to the GA gate. Give downtown a
   pedestrian route to the mill and surface. Keep one public Barrows entrance.
2. Play the opening, rescue, reunion, and gate departure on these routes. Check
   Bob's arrival before the invitation. Check both orders of rescue and news,
   and load a save during travel. Keep the optional errand and side paths usable.
3. Connect residents to homes, work, and public places. Keep the inn's arrival,
   table, and seat names. Add a pond visit, keep the repair job, and give the
   party a modest mine trip with a visible activity and a return.
4. Play from a fresh save with normal inputs. Check travel in both directions
   with the opening abilities. Review traversal, story scenes, and daily life
   at Medium quality. Fix failures on the main route first.

## P0: rescue and reunion (ACT0-REUNION)

**Verified in the shipped session.** Bob could stop outside the talk range
at the bars. The gaol now gives him a closer approach point
(`aa1ebbcf9e`). Bob walks to the Drover's Rest. The reunion uses the
arrival facts from both journeys (`7e2735e6f5`). Scout accepts passage
at the inn before the cartographers walk to the precinct.

The opening playthroughs cover both orders. Check that Scout gets the map
to keep, also when Scout does not agree to take word to Bob. The reload
check follows Bob from an unloaded leg of the journey to the inn and
checks his original placement identity (`4dc045a63f`). Keep the arrival
facts tied to completion of the corresponding journeys.

## P1: level geography and encounter presentation

| Item | Next action and acceptance |
|---|---|
| ACT0-GATE | Make the gate precinct an identifiable GA installation separate from Hobford. Build a geographic transition, perimeter and service infrastructure. Provide a flat open arena with room for the falling-bear fight. Preserve usable independent Barrows access; the gate and barrier must not block that route. Test approach, return, bear fight and actual gate use. |
| ACT0-WOODS | Repair the ground plane and reconsider traversability, landings and camera. Retain wild frogs in the brook, not necessarily at the same coordinates. Review play-scale captures and traverse in both directions with the intended kit. |
| ACT0-BARROW-ACCESS | Inspect all existing external entrances. Leave one ordinary first entrance; only open other exterior shortcuts after dungeon completion. Test both early and post-completion traversal from both sides; avoid softlocks on reload. |
| ACT0-CONFINEMENT | Replace the unsatisfactory cage. Prefer Bob in a room before the Barrow King. Provide a clear key/lock interaction and a physical exit for Bob. Preserve the approved cryptographer joke, not current geometry. Keep a coherent early encounter order and the optional route choices. Integrate with ACT0-REUNION. |
| ACT0-CHESTS | Audit all current chest contents and placements as placeholders, not canon. Delete, move, or replace based on play value and visual clarity. Preserve access to required abilities/keys by their function, not their current chest. Check return routes and reward persistence. |

Edit canonical map sources in `game/ambition_map_assets` rather than an
exported LDtk copy. The snapshot did not contain that submodule's room files.
Use its current worktree and the existing level connection/validation rules.
Make executive decisions about geometry; do not postpone improvements merely
because old automated paths work. Keep the scope of the current autonomous
navigation campaign in mind and coordinate edits to shared room content.

## P2: dialogue, creatures and character assets

| Item | Next action and acceptance |
|---|---|
| ACT0-FROG-INTERACT | Keep the wild frogs. On ordinary interact they produce one short nonblocking `Ribbit` bubble. No Yarn menu, no player lock. Source implementation: the catalog `barks.on_interact` pool enables a short reply through the normal Talk selection, including bodies without conversation payloads. Explicit dialogue nodes take precedence. Explicitly peaceful placements without a provoked policy start passive instead of acquiring hostile targets. Verify repeated interactions, player movement and room changes in the current build. |
| ACT0-FROG-HIT | Frogs currently do not visibly react when struck (maintainer report). The peaceful-hit stimulus now reads an explicit `barks.on_hit` pool even without a conversation payload; the wild frog authors `Ribbit!`. Verify contact, flash and physical reaction separately from water rendering, on dry ground and in water. No new damage or retaliation behavior. |
| ACT0-CAST | Gherkin: friendly goblin look, not pink-eyed hostile one. Eli: small Barrow Boy ghost, not merchant. Duckworth: distinct from Richard Duckling. Widdershins: keep badger, add top hat. Cricket: reused Wizard of Odds is unaudited, revisit. Inspect sprite renderer source and generated manifests. Author or select appropriate assets, verify at play scale and retain actor abilities/defensive behavior. Do not assign another arbitrary placeholder to close the issue. |

In progress (2026-12-14), each still waiting for a person's play:

- ACT0-CONFINEMENT: Bob is in a barred cell in the king's gaol
  (`intro_barrow_gaol`), a room off the tally vault. Map `c26f950` puts the
  door before both seals. Alice can reach Bob without either key. The key is still
  the king's (with his grave goods); with it, Bob's talk opens the cell, he
  thanks Scout, makes the joke and walks out by the door and home. The
  checkpoint of the rescue is the gaol. Bob waits by his cot and comes to
  the bars when Scout comes near (`bob_comes_to_the_bars`). Told about
  Garrett in the cell, he asks Scout to get him out, to go to Alice and HQ.
  The rescue holds Scout only for its talk: it held the room until Bob was
  out of the gaol (up to 15 s; all of it when he stopped to fight the
  gaol's vermin), and Scout could not move. A body on its way does not
  join a fight (rally).
- ACT0-BARROW-ACCESS: the King's Barrow on the moor is the one way in. The
  cairnfield's two mound doors (votive, watch) are barred from both sides
  (`door_locks.ron`) until the king falls; then they are shortcuts.
- ACT0-GATE: the office and the barrier are 320 west, so the Gate
  Authority's precinct (barrier to the freight track) is flat and about 990
  wide. A wire fence with the Authority's notice, a floodlight and the
  ring's power cabinet mark it. The bear now fights: it lands in the
  precinct just past the barrier, goes for Scout (heavy swipes, 3 damage,
  armored while it rears, poise 3 so a jab does not stagger it, 16 health) and runs off down the freight track
  at half health, over the dial (`intro_bear_runs`). Landed on the dial,
  530 from Scout at the talk, it did not come for Scout: it stood still. This recorded solo fight is superseded by the
  [joint boss plan](act-zero.md#7-fight-the-bear-together-and-break-the-dial-on-screen).
  The barrier still stands across the road, and its lever is on the road's
  side, so the way to the Barrows stays open.
- ACT0-WOODS (the canopy only): the canopy ledges were planks in the sky.
  They are now the rangers' high walk: decks on posts (Supports), like the
  goblins' lookout beside them. The posts in the gully stand in the brook.
  Collision did not change. The published art has no forest boughs yet
  (`fantasy_forest_*` is not in the art publication); when it is, branches
  can replace some decks. The ground plane, the landings and the camera
  are not yet reviewed.
- ACT0-CHESTS (first step): of the 18 chests the intro generator
  (`generators/intro/make_specs.py`) places, 17 hold coins and 1 holds a
  key (the crown key), and there was nothing in Hobford to buy with coins. Tuppence, the
  Hobford trader, now sells health cells (10 coins) and quarry bombs (6
  coins). Dev check: `tuppence_sells_a_health_cell_for_coins`. Each Act
  Zero chest was captured at play scale (the yard's locked case, the
  meadow's crow's nest, the woods' magpie's hoard, the votive bowl, the
  watch's lamp fund, the king's grave goods, the crown key casket, the
  bone choir's two, the cistern warden's box): each reads as a chest on a
  plinth, ledge or shrine with its label. The crow's nest's bough (and the
  lane oak's, with its coin) stopped short of the trunk; both now reach
  it. The coin amounts are unchanged.

ACT0-CAST (2026-12-14): the residents wear the looks the
renderer authored for them (renderer commit `e74265ee`), now published and
named in the catalog: Gherkin `hobford_gherkin` (a friendly goblin, no
blade), Eli `barrow_boy` (a small ghost boy), Duckworth
`hobford_duckworth`, Widdershins `hobford_widdershins` (the badger in a top
hat). Captured at play scale on the street and the moor; Gherkin and
Widdershins still strike back (`hobfords_residents_defend_themselves_when_struck`).
Cricket, who wore the reused Wizard of Odds, has her own chargen look
(renderer `f87dc079`, `data/townsfolk/hobford_cricket.chargen.yaml`): the
adventurers' young wizard in a short green robe, a pointed hat and boots.
All five were captured at play scale (Cricket and Duckworth in the inn).

Civilian defense (the handoff's "each resident can defend themselves",
2026-12-14): the Hobford and valley residents have a provoked mind
(`hobford_civilian_defender`: a short, reluctant fight near home). Struck
past their patience, they turn on the attacker and swing back. Residents
whose look's kit had no strike of its own (Caper, Purl, Kit, Jean-Claude,
Goose, Widdershins, Cricket) swing with `bare_hands` or `striker_swipe`,
existing kits, until they get their own (the handoff's pan, crook, hoe, cane
and so on). The dev check `hobfords_residents_defend_themselves_when_struck`
strikes each resident on the street: all seven turn and land a swing.
Alice and Bob were outside that check. Verify both in the joint boss fight.

ACT0-FROG-INTERACT and ACT0-FROG-HIT (2026-12-14): in the shipped woods
the brook frogs were built hostile, so Interact offered them nothing. The
spawn rule started a peaceful placement passive only when its character
had no provoked policy, and the content provider gives every Ambition
character a default one (`provoked_combatant`). Now an explicitly peaceful
placement starts peaceful: passive without a provoked policy, and with one
it is an NPC that turns when struck past its patience (a peaceful body in
the Enemy faction took the player as its target at once). A limb its host
gave a faction keeps its old build. The dev check
`the_brook_frogs_ribbit_when_spoken_to_and_when_struck` walks Scout into
the brook: two Interacts give two `Ribbit` bubbles, no talk and no hold,
Scout walks on, and a strike lands and gets `Ribbit!`.

Done (2026-12-14): ACT0-DIALOGUE (the dying direction, the faerie and Eli
lines, the claim about Bob, HQ; Eli now speaks as a small ghost, not a
seller) and ACT0-INN-NAME (the inn's sign reads The Drover's Rest; the
cartographers say "the inn"; the room ID `hobford_plough` is kept).

## Art publication in the shared checkout (2026-12-14)

Captures in this checkout showed the Act Zero rooms without their composed
scenery: of the 160 SceneryCard kinds in the `intro_*` and `hobford*`
rooms, 151 were not in the local art publication
(`game/ambition_content_library/generated/art_publication`, not tracked,
last written 2026-12-11), so the woods had no trees. They are now
published here (one `scripts/regen/sprites.sh --target ...` run of the 151
targets, from the renderer's `origin/main`, `81511442`). The woods, the
meadow and the cairnfield show their scenery in captures.

The superproject pinned the sprite renderer at `2975c676`, which was not on
the renderer's origin; it now pins `f87dc079` (the renderer's origin/main,
with Cricket). Another checkout must publish the same targets before a
playtest, or its rooms will look bare.

## Overnight pass (2026-12-19)

A photograph tour of every `intro_*` room at high quality
(`python3 scripts/dev/room_tour.py --launch --prefix intro_ --world fantasy`;
pictures under `.agent/room_tour/act0-intro/`) found these, and these were
changed:

- **Workshop.** Seven chalk slates in a row read as a menu over the first
  room; the LOAD TEST and KEEP CLEAR slates went (KEEP CLEAR covered the
  bench's). The two jokes (DO NOT SWITCH ON UNTIL FINISHED, SHUT THE DOOR)
  and the stations Garrett walks to stay.
- **Hens.** The farms placed the hall's game chicken, whose plate read
  "Game Chicken (Female)". They are `farm_hen` (Hen), peaceful.
- **Lane.** The SURVEY STATION board stood on the mail stop's; it went.
- **Hobford.** One stray Solid cell from an LDtk save floated over the
  village as a block of earth; erased.
- **The pogo (canon).** The handoff's starting kit has every aerial, the
  down-air pogo included; level 1 withheld the pogo. It no longer does.
- **The salt mine.** It was a flat corridor with a few vermin. Past the
  plague rat it now widens into the brine cavern: the Great Puppy Slug
  (`great_puppy_slug`, the story's minor boss of the mine) crawls its
  floor, walls and roof; two salt crystals (`BreakablePogoOrb`, which now
  takes a `look`) are a pogo climb to the salt-cutters' shelf (a health
  cell); the salt-cutters' strongbox holds 25 coins. Not yet played by a
  person: the crystal heights assume a pogo rises about 115 and a jump 88.

- **The lane, second pass.** Its recipe's left-front plants and seedheads
  read as growing under the hill; they are hidden in the lane alone (the
  row's `exclude_ids`, by the new `hide_card` dress op), and Slatewater keeps
  them.
- **Hobford's day.** Gherkin keeps a day (stall; vegetables to the inn at
  noon; his cabbage at the commons, where the mayor walks) and Purl keeps
  one (mending at her stall; Kit's at noon; supper at the inn).
- **The farm to the fell.** The playthrough stood at the farm's east exit
  for good while Alice's search walked the fell: a voided crossing kept
  its pinned preparation, so every later attempt was prepared from the
  first's world. Fixed in the rollback host; the crossing succeeds.

- **The gate authorization device (canon).** The surveyors' chimney over
  the salt run's dip: a dark opening in the roof, a chalk arrow, two salt
  crystals and a niche with the device (`gateauthorization`, a key item;
  what it opens is not settled). Measured by
  `the_surveyors_chimney_is_climbed_by_pogo_to_the_niche`. Cricket notices
  if Scout has it.

- **Hobford, more alive.** Tuppence, Rusk and Temper keep days too
  (`import_day`, `miller_day`, `smith_day`), and Scout overhears the
  meetings their days make (`overheard.ron`): Tuppence and Temper over the
  order, Rusk's flour, Gherkin's beans, the cabbage and the mayor, Purl and
  Kit, Goose and Anvil at the pond. Checked: the residents' test (10 hours)
  and Scout overhearing Tuppence and Temper in the sim.
- **The lantern (canon).** Temper sells it (15 coins); the spare in the salt
  mine is gone. Duckworth tells Scout when the party goes down the mine.

- **Things to find.** A count of chests, pickups and rewarding breakables
  per room found the fell, the east farm, the lower meadow and downtown
  with nothing. Now: a river pearl on the gorge's clam rock (and otters on
  the clam banks), an egg on the farm hut's turf roof, and a pasture oak on
  the lower meadow climbed to a magpie's coin (the lane oak's art and
  boughs), and a crate cache to break downtown.
- **Tools.** `move_exit` moves a side exit with its pair; validation warns
  when a pair no longer meets (fantasy: none; the sandbox hub and
  square_arena share 0 of 176). The in-game editor drags a side exit with
  its pair and places named marks for routines.

- **Renewable treasure (canon).** A chest can renew on a rest
  (`ChestSpawn.renews`): it is remembered opened until Scout rests, then
  its room builds it closed and full. The salt-cutters' strongbox renews,
  and a board says so. Checked by `a_renewing_chest_is_full_after_a_rest`.

- **Temper's health upgrade (canon).** Health plates (`healthplate`, three
  fit, 40 coins at Temper's): each in the bag raises Scout's pool by 10,
  derived every tick from the bag (`ambition_content::health_plates`).

- **Walls only a bomb breaks (canon).** A breakable can be `blast_only`
  (`BreakablePlatform` / `Prop` field): only a blast's hit breaks it, so a
  sword or a shot does nothing. The gorge's west bank hides the clam divers'
  store behind one, with their tin (20 coins) and a chalk note: USE POWDER.
  Checked by `a_bomb_opens_the_divers_store`.

- **Mutton keeps a day (canon).** He was placed twice (the meadow and his
  bothy). Now one Mutton keeps `shepherd_day`: his flock on the high meadow,
  his wool to Purl's stall in the morning (overheard: `hobford_the_grey_ones_fleece`),
  an hour by the inn door, home to his bothy at night. Checked in
  `hobford_residents_keep_their_days`.

- **The story's Hobford scene seeds, overheard (canon).** Kit and Temper on
  the radio's mounting plate at Temper's counter at noon
  (`hobford_the_mounting_plate`); in the inn's evening, Sir Cumference asks
  Temper across the common room for a laser sword (`hobford_a_sword_that_hums`)
  and Tallow points out one of Mutton's cloud sheep to him at the door
  (`hobford_one_of_yours`; the story sets that one with Goose at the pond, but
  Goose is on the stage in the evening). Mutton's hour at the door is three, so
  his scene is not crowded out by the others. Checked in
  `hobford_residents_keep_their_days`.

- **The King's bomb bag (canon).** His first defeat opens the grave goods
  grille in the royal tomb, and the bomb bag (`bombbag`, a key item) lies
  there with his grave goods. It is the story's reward; whether a new game
  still starts with bombs is ACT0-START-BAG. Checked by
  `the_king_leaves_his_bomb_bag`.

- **Placement fixes from a photographed tour of every Act 0 room.** The
  divers' wall is a cracked rock seam with the divers' slate on the bank (it
  drew as a thin post). The Eastern Pass rockfall in the freight yard is a crag
  of rock (it drew as a stretched blue castle-brick pillar). The trophy room's
  walls match its picture (Scout could walk 16 px into the brickwork and the
  gravity plate's edge drew on the wall). Four Hobford homes that shared one
  bare shell carry something of who lives there.

Seen and left for a decision or a later pass:

| Item | What |
|---|---|
| ACT0-START-BAG | Settled by Jon's 2026-10-30 ruling (everything unlocked by default): a new game keeps the development starter bag (`OwnedItems::starter`: five bombs, three health cells, held gadgets). The story's reward is still placed: the King's bomb bag and two bombs behind the grave goods grille. A story-only bag (the sword alone) is a later choice, not a gap. |
| ACT0-PARTY-MINE | Ask for a trip or join the scheduled trip every third morning. The party waits for its five members at the mine entrance. Check whether Scout can keep up with Cricket's light and hear each stage of the trip. Fall behind, leave the group, then join again. Check when the others wait, resume travel, or stop to help in a fight. |
| ACT0-WOODS | The canopy is still the rangers' decks on posts; `fantasy_forest_bough` is published but drawn over the cast and not a walkable branch. |

## Independent engine defects (not new Act Zero prerequisites)

- [LEDGE-REACH](../engine/unified-movement-kernel.md#ledge-reach--reported-excessive-acquisition): too much ledge acquisition leeway. Review physical reach, not just animation.
- [WATER-HIT-LOOK](../engine/render-animation-and-vfx.md#water-hit-look--reported-immersion-visual-defect): damage-like visual applied to submerged entities. Longstanding, nonblocking report; diagnose separately.

## Closure

The previous build was functional by automated routes but the human playtest
was underwhelming. Verify actual traversal, spatial coherence, dialogue and
pacing. Keep the confirmed successes while revising bad implementation details.
When a patch addresses an item, re-measure on the live build and retire the
queue entry only after its acceptance evidence exists. Report untested branches
and remaining defects. Do not infer human approval from automated checks.
