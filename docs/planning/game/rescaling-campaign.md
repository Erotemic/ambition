# The rescaling campaign

**State:** OPEN. Jon, 2026-12-25: "I think we need to make this a rescaling campaign." The first place is in work.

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
   `height_cm`. A person has one size in all the game, so a person who is in two places moves in both.
2. **Ceilings.** `python scripts/measure/measure_placed_bodies_headroom.py`. At 25% only 7 more of 1,318 people touch something.
3. **Props.** `python scripts/measure/measure_prop_scale.py --rooms <start of the rooms' names>` lists what is far from its real size.
   Change the size in the room's generator, in centimetres. A thing that stands on another thing moves with it.
4. **What a body touches:** seats, beds, vehicles, held items, counters. Look at each.
5. **Art.** Publish the people again. The publication reads `height_cm`, so a larger person gets a sharper sheet.
6. **Look** at the room with a person, Scout, a door and a chair in one picture.

The Hall of Characters is laid out from the heights. Generate it again after a group of people moves.

## Order

| Place | People | Props |
|---|---|---|
| Springtime | done, six residents | correct already |
| Math hotel | done, 33 people | TO DO: furniture is 1.6 to 2 times its real size, and some of it more |
| All other people who do not fight | to do | to do |
| People who fight | to do, last | |

**People who fight are a second pass.** The strikes of a move table are in world units and do not grow with the body, so a larger
fighter reaches less far than the picture shows. Until then a guard is shorter than a resident beside him. The enemies of Springtime
(`npc_fascist_*`) are the nearest example.

## Measured at the start (2026-12-25, at the new scale)

The median height of placed props against the real thing: washstand 3.4 times, stove 2.8, wardrobe 1.9, chair 1.8, desk 1.9,
armchair 1.6, bookcase 1.5, door 1.2, table 1.2, bench 1.1, crate 1.0, stool 0.7. Doors and tables are near enough. Chairs and
bedroom furniture are not.
