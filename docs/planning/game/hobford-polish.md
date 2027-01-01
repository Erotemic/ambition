# Hobford

**State:** in the game. This page owns the town: its tone, its residents and its notes. The
map and the facts are in [Level 1](level-1.md), and the checks in [Act Zero](act-zero.md).
The rules for rooms are in the [level design guide](../../authoring/level-design-guide.md).

Jon, 2026-11-14: "Getting the intro right should be considered the top task in the queue."

## Resident routines

Hobford is the first settlement for
[Radiant routines and activities](../engine/radiant-npc-planning.md#settlement-routines-and-activities).
Keep the residents' lives when the village changes. The level author places
and connects homes, shops, workplaces, and public spaces, then marks where
people can use seats, beds, and workstations. Use the separate story
repository's `docs/storylines/characters/hobford-residents.md` and the <!-- cite-ok: ambition_story path -->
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

### What the routines must show

At normal speed a player can see that a person went somewhere for a reason. A person at a
workplace does work that the player can recognize. Two people who meet look at each other and
answer. Some places are quiet between activities, and the same scene does not start on each visit.
A resident goes on while nobody looks, and comes back with a place and a result that fit the
elapsed time. A room that opens never makes a second body or a second claim on a seat.

### Periodic adventures

Sir Cumference, Caper, Duckworth, Cricket and Jean-Claude leave the Plough on every
third morning, or when a player asks. They go to [the salt mine](salt-mine-trip.md) and come
back to supper. The player can join, leave and join again through any member. A group
with no player travels alone, and turns back when a member could not survive the way home.

A traveler can ask for one guard at the Plough. Duckworth or Sir Cumference walks to the
arch, keeps watch there and returns. He can refuse if the group leaves soon.

Adventurers can die. Later talk and offers work with fewer than five people. Keep these
trips apart from the opening rescue and from unique rewards. The party does not want to
go back to the Barrows. The check is
[`hobford_expedition`](../../../game/ambition_app/tests/hobford_expedition.rs).

## Jon's notes (2026-11-14, after playing level 1)

1. **Gate, not ring.** The gate is a triangle: call it a gate.
2. **Arrivals.** Goblins must not spawn in: they enter through the door, and
   the camera shows it without panning to them. Things are placed so that
   the camera and the dialogue show the scene.
3. **Doors.** The world uses doors too much. A door goes into an interior;
   connected rooms join by edge zones, which also makes LDtk placement
   simple and the world feel connected.
4. **Background.** The gate is drawn in the region's background; in the room
   where the gate stands, the background must not show it too.
5. **The first view outside.** Leaving the workshop, the gate is in the
   background, and that is right: the first scene outside exhibits the
   world, gives a taste of the choices the player will have, and makes them
   want to explore. (Only the room where the gate itself stands drops it
   from its background.)
6. **Rich and believable.** Use the hills: vertical movement up paths and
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

The village is built up a slope: a lower street, an upper street along the coping of the
terrace wall, and the old watch tower over both. The way up is the porch, roof and loft of
the smithy. The guild has three storeys with galleries. Its top gallery has a door to the
trophy room, where somebody fitted an imported gravity plate upside down: there, down is up
(`GravityZone`). No required route goes through that room.

The place for the top of a board is on the 16 px grid, in the art and in the generator.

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
- A `CutsceneTrigger` can wait for a fight with `after_encounter`.
- Dialogue cannot start an encounter: a reference argument (`encounter:<id>`) is refused
  there by design. A `while_live` line of the room takes a condition (`while_live_when`), and
  the talk sets its flag.
- A character's own `named_autonomous_profile` decides how far it notices
  (460 px for the lab raider); an encounter mob's `kind` does not override
  it. Staging has to put arrivals inside that distance.
- A `CameraZone` with `clamp_mode: zone_bounds` frames an interior: the
  barn's zone ends at its front wall, so the yard is out of shot until
  Scout goes out. Once a fight is on, the camera widens to frame its
  combatants.
- A threat can break into a conversation: the talk goes to `<opening node>__interrupted`. A
  `<<wait>>` that runs delays that node until it ends, so keep waits short where a threat can come.
- An edge has a flat stretch of block ground at least 92 px wide, because an arrival stands
  that far inside. A slope joins block tops and ends on the 16 px grid (`slope()` refuses others).
- A prop kind needs a row in a prop sheet file, or it draws as a placeholder box.

## Open

- No item is open here. A text conflict on the age of the gate is in [Level 1](level-1.md#open).
