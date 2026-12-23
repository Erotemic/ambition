# Level Zero: build and playtest report (2026-12-13)

The opening (Act 0, "Level Zero") from the workshop through Hobford to
Halfway Siding, against the brief "build and playtest the complete
opening". The story plan, the chronology of world facts and the decisions
D22-D37 are in [level-1.md](level-1.md); this report says what was built,
what was played, and what is still open.

## Play it with the small kit

The developer tools grant every verb by default ("Unlock all abilities",
`DeveloperTools::unlock_all_abilities`, on for playtests), and that grant
lifts each room's withheld verbs. With it on, Scout has double jump, wall
jump, flight and ledge grab in the opening, which was made for one jump.
To play the opening as made, turn it off: System menu, Developer,
"Unlock all abilities". The sim harness has the same grant, so the walked
checks were run again with it off (`common::walk::the_designed_kit`).

## The route

Scout wakes on the charging cart in Garrett's workshop (Dennis in older
notes: the Story repo renamed him, D13). Alice walks up from the Plough,
asks Scout to take a message to Bob in the lane (supper at the Plough, and
her pencil back), and walks home. Garrett offers practice and questions;
when Scout asks to rest, the night comes, the door is barred, and the
raiders blow it in. They take the case of Garrett's notes and the brute's
bomb kills Garrett. In the morning Alice, at the Plough, hears the news and
that Bob went to the Barrows. Out past the gate (the barrier lever), the
freight siding (the goblin camp: fight it, or cross the loading gantry
over it), up the fell, over the moor and into the Barrows: the warden's
key, the wheelworks, the reliquary's crown key, the Barrow King, his key
ring, and Bob in a cell in the king's gaol. Freed, Bob walks home to the
Plough by himself, ten rooms, while Scout plays on. He meets Alice there;
what one of them knows, the other learns. Together and informed, they walk
to the gate clearing to wait for Scout, on Scout's way back. There Alice
asks Scout to come home with them; as they set off, a bear falls into the
precinct and goes for Scout. Hurt to half its health, it runs off down the
freight track and smashes the dialer on its way. The dial keeps only the freight route's address (SIDING), so they
come out at Halfway Siding and walk, gate-sick, to the Lie-Down Inn.

Both orders work: the Barrows first (Bob hears the news from Scout and
tells Alice when he gets home) or the Plough first (Alice asks Scout to
find him, and tells Bob when he gets home). If Scout tells nobody, they
stay at the Plough after the reunion, and Scout tells them there.

## Rooms and changes

| room | change |
|---|---|
| workshop (`intro_wake_room`) | Alice visits; Dennis's evening; the rest starts the night; the door is barred; the raid |
| lane (in `intro_wake_room`) | Bob surveys the landing on the first day; an oak climbed from his survey crates, with a coin in its fork |
| millstream | Rusk the miller, Goose fishing, two frogs on the stepping stones |
| Hobford | residents about the street: Gherkin, Agnes Bramble, Mayor Widdershins, Purl, Kit; Tuppence the trader |
| the Plough (`hobford_plough`) | Mrs. Tallow; Alice from the evening until Bob fetches her; the adventurer party (Sir Cumference, Gordon, Duckworth, Cricket, Jean-Claude) |
| woods | canopy route over a brook gully, a spider in the crowns by the magpie's hoard; frogs in the brook; the goblins' lookout |
| high meadow | the oak's boughs (a crow's nest) and field terraces to the hilltop; a boar and a crow |
| gate clearing | a trilithon with a coin on its beam; the Gate Authority's precinct from the barrier to the freight track (wire fence and notice, floodlight, the ring's power cabinet; flat, about 990 wide, for the bear's fight); a signal gantry over the freight landing with a goblin scout; Alice and Bob wait by the gate office; the bear's fight; the smashed dial keeps SIDING |
| freight yard | the loading gantry over the camp (the camp is optional); the camp before the fight: two lookouts and the foreman, waiting for the freight window, heard from the gantry; the work order names the raid |
| fell | a boar, a crow and a goblin scout placed for the climb |
| moor | a tor with a scavenger lookout, the stone row up a knoll, the scavengers' crate stack with a raider (crossed both ways); Eli, a barrow boy, selling candles at the Barrows' door |
| salt run | toads in the mill race (two slugs stood in its water) |
| cairnfield | a cairn on each mound; a crow and a shambler |
| Barrows: wheelworks | a step east of the sluice: the way back from the reliquary |
| Barrows: royal tomb | the king's barks, the crypt key ring behind the grille |
| Barrows: the king's gaol | a door past the crown seal; Bob in a barred cell at the east end (ACT0-CONFINEMENT, 2026-12-14) |
| Halfway Siding station, street, the Lie-Down Inn | Alice and Bob come out behind Scout and walk to the inn; Pearl and the inn's lines know them |

## Overworld review (P3A)

Before and after captures are in the published report. With the level's
small kit (one jump, about 88 px; the generator's reach check uses 64):

- **Woods.** Before: a flat floor. After: two ways east. Below, a brook
  gully with frogs in it. Above, a canopy from a root and the fallen trunk
  through the crowns (a spider by a magpie's hoard) to the oak's crown and
  the goblins' lookout. (The spider and a slug first stood in the brook's
  water; Jon: "You put a spider in water, that doesn't make much sense.")
- **High meadow.** Before: a slope and a terrace. After: the oak climbs
  from the hut roof to a crow's nest; the path to the hilltop is four field
  terraces, each faced with a wall, with a crow and a boar on them.
- **Fell.** It stays a climb by the ground (Jon's note 8). Enemies are now
  placed for its ground: the boar on the narrow scree ledge, the crow on
  the high crag, the goblin scout on the upper road.
- **Freight yard.** Before: one floor, so the camp could not be avoided.
  After: a loading gantry over the platform; the foreman's words, the
  fight and the work order start only on the platform.
- **Moor.** Before: goblins on flat heather. After: the scavenger pair
  split between a two-shelf tor and the peat cut; the stone row goes up a
  knoll with an offering on the top stone; the raider keeps watch on a
  stack of stolen freight crates.
- **Cairnfield.** Before: two mounds and nothing on them. After: a cairn on
  each mound top (a stone left on one, a crow on the other), and a
  shambler at the empty survey shelter.
- **Millstream.** Ground unchanged (the stepping stones, the hollow and the
  mill climb were already there); two frogs on the stones.
- **Gate clearing.** Before: the barrier, the freight track and a flat
  ring. After: a trilithon in the stone ring (a coin left on its beam, up
  from a fallen stone), and a signal gantry over the freight landing with
  a goblin scout on it and the scout's tin; a scavenger works the lower
  slope. Both are walked both ways.
- **Lane.** Before: the ridge steps to the high road. After: Bob's survey
  crates at the foot of an oak, two boughs up to a coin in its fork. The
  lane is walked both ways, oak and all.
- **Hobford: unchanged ground (D34).** It is already vertical (the upper
  street, the guild hall's galleries, the watch tower); every street door
  is walked with the small kit.

## Test results

### Automated, and passing

- `dev_checks::the_opening_is_played_to_the_inn`, both orders: **pass**
  (2026-12-13, after the reunion at the gate, the camp, Eli and the
  brain fix; no deaths in either).
  - `the_opening_is_played_from_the_cart_to_the_inn`, the Plough first,
    with the camp fight: 20.0 min.
  - `the_opening_is_played_the_barrows_first_over_the_camp`: the gantry
    over the camp (the camp not fought, the foreman does not see Scout),
    Bob told in his cage, Bob tells Alice: 19.2 min.
  The whole opening in the shipped App, with the opening's kit, from the
  charging cart to the Lie-Down Inn. The runs before these stopped at the
  things listed under "What the play found".
- `the_cartographer_walks_out_and_hears_the_news_at_the_gate`,
  `the_cartographers_go_home_by_halfway_siding` (the bear, the dial, the
  arrival), the raid tests, `alices_reading_reaches_bob`.
- Walked dev checks: the woods canopy (past the spider), the gantry past
  the camp, the meadow oak and terraces, the moor and cairnfield tops
  (both ways), the clearing's stones and gantry (both ways), the lane's
  oak (both ways), the woods-to-siding fight, the Fantasy country's barrow
  routes, doors and fights, Hobford's doors with the small kit.
- `content_it` (46); `ambition_characters` lib (595); `ambition_combat`
  lib (937).

### Played, not by a person

The full-route dev check is the play: it walks every room, answers every
talk by its menu and fights every fight with the player's keys. What it
found is under "What the play found". No person has played the opening
through in a window.

### Not tested

- Death and reload in the middle of the route by a person (the checkpoint
  rollback is tested by the play's own deaths in earlier runs).
- Feel: how hard the fights are for a person (the moor's gunners now keep
  shooting: a probe took 2 damage about every 2.6 s standing still), and
  how the walk feels.
- The camp's idle barks and Eli's talk are in content checks only; no
  walked check talks to Eli.

## What the play found

1. Dennis's waking line ("Can you hear me all right?") came again after a
   trip to the lane. Fixed: the first talk sets `intro_creator_greeted`.
2. To rest, Scout first declines the lesson ("I don't need a lesson."),
   then rests. Kept: the rest is one menu deeper, and the lesson is offered
   first on purpose.
3. With the small kit (the developer's grant off) the Barrows had two
   one-way places. The wheelworks' sluice roof is 128 over the floor east
   of it, so a body that went on to the reliquary for the crown key could
   not come back; and Bob's cage had a step on its west side only, so the
   royal tomb could not be left west while Bob was in it. Fixed: a step
   east of the sluice, over the blade's sweep, and a step on the cage's
   east side. With the grant on, the walker had flown over both.
4. Coming back from the king with the key, Scout is on the cage's east
   side, and Bob in a 96-wide cage was out of a talk's reach (32 past each
   body's box) through the back bars. Fixed: the cage is 64 wide, Bob in
   its middle, so he can be talked to from either side.
5. A death took the story back. A death puts the save's flags back to the
   last checkpoint (Q164), and the opening had none after the session's
   start: Scout died on the moor on the way home with Bob, and the barrier
   (and with it Bob's rescue, Alice's news, every fact since) went back.
   Fixed: `<<checkpoint>>` at each beat (Alice told, her ask, "I'll come.",
   the cage unlocked, "Let's go home.", Alice at the inn). After a death
   past the cage the rescue scene plays again and Bob walks out again.
6. My moor redesign was one way. Going west, the stone row's knoll had
   16 px of standing room east of its stone (whose top is 96 over the
   heather), and the crate stack's top crate overhung the floor: a body
   going east dropped off both, and one coming back could not climb
   either. The generator's reach check measures heights, not footing.
   Fixed: a wider knoll, a crate on each side of the top one, and the
   moor's walked check now walks back west to the fell.
7. The test walker's fight stood still in the reliquary: between the two
   waves it set off back to its rally place, and it kept that goal when the
   keeper wight came. Not a defect of the game (a player sees the wight);
   fixed in `common::walk::fight`, which plans again when its target
   changes. And under a shaft with no ladder it held Up and never jumped;
   it jumps now.

8. The moor's scavengers stopped fighting. A probe stood Scout on the
   heather beside them: two shots, then the gunner stood 385 px away and
   did nothing. The gun-sword's recoil (tuned for a pirate on a shark)
   pushes a goblin on the ground about 100 px per shot, and the brain
   started each volley from where it landed, so two shots took it out of
   its aggro radius. Fixed in the brain (D36): a lane shooter walks back to
   its stand-off place before the next warning. Now it shoots, recoils,
   walks in and shoots again, a shot about every 2.6 s (2 damage each).
   A body on the tor's shelves is still out of their lane (they shoot
   level, within 12 px): the tor is a perch, and they cannot climb it.

9. The walk after the king was fourteen rooms: ten back to the Plough
   for the reunion, then four out again to the clearing to leave. Fixed
   by staging (D37): Bob fetches Alice and they wait at the gate, on
   Scout's way back; "I'll come." agrees and sets off at once. Now five
   rooms.
10. The camp was empty until the fight: a body on the gantry crossed over
    a bare platform. Now two lookouts and the foreman wait there (idle
    barks about the freight window and the bounty); when the foreman sees
    Scout they leave, and the fight's goblins come in at their places.
11. Placement by habitat (Jon's note on the spider): a check of every
    foe's feet against the water volumes found two slugs in the salt run's
    mill race. They are toads now. The frogs, the Reedwater's siren and its
    kappa belong in water.

12. D26, the conversation hold over a scene's line, does not reproduce:
    with a scene line before his walk, Bob stands in the open cage for it
    and then walks out. His thanks moved from the talk into the rescue
    scene, after the cage opens, as D26 planned.

13. Halfway Siding: Alice and Bob never left the station. Its exit edge
    starts where the east ramp touches down, so there was no level floor
    in front of the exit, and a walker cannot plan from a slope's foot:
    every leg was refused `NoRoute`. Before, a 40 s timeout set their
    arrival at the inn while they stood still. The platform now ends
    before the edge, and they walk to the inn.
14. The yard crew's first raider spawned inside a crate (x 688..784).
    Only the content check of a live edit saw it. Moved beside the crate.
15. A world scene (one with no room) could not run a command, and it
    waited for, and blocked, every room's scene. A scene of the whole
    world that holds no one now plays beside the others, and asks its
    commands from no room (a command about a named character finds it
    where it is). The off-screen reunion and the walk to the gate are two
    such scenes.
16. A traveler's walking brain was lost when a rally or provocation ended
    (the authored brain came back, and it does not walk journey legs).
    The journey now gives it back.
17. D37 kept: Scout's walk after the king stays five rooms. Bob walks home
    to the Plough by himself, meets Alice there, and together and informed
    they walk to the gate to wait for Scout (the Story repo's physical
    reunion and meeting point).

## Open

- A death on the way back from the Barrows comes back at the gaol (the
  last checkpoint), five rooms from the gate.
- After the king, Scout waits at the gate while Bob walks home and both
  walk out: about four minutes at a player's pace. Scout can explore (the
  camp, the Barrows) meanwhile; whether the wait is too long is a
  person's judgement. The dormant walk is 1.5 times the straight walk at
  the traveler's top speed.
- No person has played the opening through. Whether the fights are
  enjoyable, and how hard they are, is not measured: the play shows that
  each fight can be won by the walker's plain attack, with no deaths.
- The moor's tor is a perch out of the gunners' lane (they shoot level and
  do not climb). It may be a fair place to rest, or a safe spot that takes
  the threat out of the moor; it needs a person's judgement.
- Hobford's ground is unchanged (D34).
