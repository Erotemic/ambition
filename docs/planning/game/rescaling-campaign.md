# The rescaling campaign

**State:** done. Use this page for each new person, door and piece of furniture.

**Result:** people, doors and furniture have one scale. A person looks like a person beside Scout, a door and a chair.

## The rulings (Jon, 2026-12-25)

- **Scout does not change.** "We don't touch Scout. Scout is already sized fairly carefully." He can be a wide robot. His body is
  48 units, and that is 99 cm.
- **People are 25% larger than before.** "I do like the way 25% looks."
- **Metric is the source of truth.** A person states `height_cm`. No file has feet or inches. Give Jon the numbers in feet when you
  talk to him: he has no feeling for metric.
- "Ultimately this is a cartoon, so we can take some liberties. But I want to make things reasonably consistent."

## The scale

`world_units_per_metre: Some(48.5)` in `game/ambition_content/assets/data/character_catalog.ron` is the one number. A row's
`height_cm` and this scale give the size of the body (`CharacterCatalogData::resolve_heights`). A row that states two heights, or a
height with no scale, is an error. The real sizes of doors and furniture are in the
[level design guide](../../authoring/level-design-guide.md#scale).

Each game has its own scale. Mary-O, Sanic and the others do not change.

## To move a place

1. **People.** `python scripts/maintenance/state_heights_in_cm.py <character ids>` changes `standing_height` (the old scale) to
   `height_cm`. A person has one size in all the game, so a person who is in two places moves in both. The moves of a person who
   fights grow in the same run.
2. **Ceilings.** `python scripts/measure/measure_placed_bodies_headroom.py`.
3. **Props.** `python scripts/measure/measure_prop_scale.py --rooms <start of the rooms' names>` lists what is far from its real size.
   Change the size in the room's generator, in centimetres (`HEIGHT_CM` in `specs/district_scenery.py` for the hotel's
   furniture). A thing that stands on another thing moves with it.
4. **What a body touches:** seats, beds, vehicles, held items, counters. Look at each.
5. **Art.** Publish the people again. The publication reads `height_cm`, so a larger person gets a sharper sheet.
6. **Look** at the room with a person, Scout, a door and a chair in one picture.

The Hall of Characters is laid out from the heights. Generate it again after a group of people moves.

## What keeps its size

Creatures, robots, goblins, gnomes and kobolds keep their size. Dwarves are people. The
bunk beds of Castle Godwin keep theirs, because their mattresses are the climbing route.

For a prop with equipment on it, the scale tool measures the full frame. Read the contact
surface in the drawing.

## The size of an attack

Jon asked, 2026-12-26, which is easier to author: a scale lever, or all attacks in one consistent space ("this attack has this size").
He left the choice open. The choice made is the consistent space:

- **A move table states the real size of an attack in world units.** There is no scale between the file and the game. When a fighter
  changes size, the tool changes the numbers one time.
- **A tall fighter can swing over Scout.** Scout is 48 units, and the top of what can be hurt is 38: the middle of his face, and not
  the crown (Jon, 2026-12-26: "give some of Scout's head a hurt box, at least like in the center part"). The conversion tool brings the
  lower edge of each forward attack and each grab on the ground down to 20. Check with
  `python scripts/measure/measure_strikes_over_scout.py --all` after each change of size. What is left on that list is for what is
  overhead or in the air, and the fists of the Max Power Oiler, who is 107 units.
- **A `geometry: Sprite` attack takes its box from the drawing**, and the drawing grows with the body. Its own `shape` is used only by
  the AI. If the drawn box goes over Scout, take `geometry: Sprite` away and the stated shape is the box.
- **A shared swing states its reach and its height** (`reach_px`, `half_height_px`). `person_swipe` and `person_lunge` are for people;
  `striker_swipe` and `brute_lunge` are for bodies of about 48 units.
  A swing is centred on the body, so a taller body lifts its lower edge. With a half height of 22, people of 180 cm swung over a
  crouched raptor and never hit it. A grown person's swing has a reach of 40 (50 for a lunge) and a half height of 30; a companion with
  that swing hit the raptor at each tested height from 155 to 200 cm. `measure_strikes_over_scout.py` reads the move tables
  and the drawn boxes, not the shared swings.
- The AI reads its distance from the moves (`melee_reach`), so it needs no change.
