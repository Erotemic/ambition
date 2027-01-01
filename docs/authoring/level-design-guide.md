# Level design guide

Rules for laying out rooms and staging scenes in them. They apply to every
generator (`game/ambition_map_assets/ambition_content/generators/<dim>/`)
and to rooms edited in LDtk. The rulings are Jon's; the date says when.

## Moving between rooms

**Edges join connected rooms; doors lead into interiors** (Jon,
2026-11-14). When two rooms are parts of one connected place (a lane and a
meadow, a street and the next street, the floor of a cave and its next
chamber), the way between them is an edge loading zone: the player walks
off one side of a room and arrives at the matching side of the next. A door
(`activation: "Door"`, a pressed exit) is for going *into* something: a
house, a shop, the barn, a station hut, a cave mouth seen as an entrance.

- An edge keeps the world continuous. The rooms sit beside each other on
  the flat map as they are walked, and LDtk placement follows from that.
- A door is a change of space, and the player should see what it opens
  into from the outside (a building, a hatch, a stair head).
- A stair, a ladder or a path down a slope between two outdoor rooms is an
  edge on the room's top or bottom, or a side edge at the level where the
  path leaves, not a door.

## Calling things by their shape

The gates of the gate network are **triangles**: call each one a *gate*
(the Hobford gate, the gate clearing), never a "ring" (Jon, 2026-11-14).
This is about player-facing text: signs, dialogue, room titles and zone
names. Engine identifiers that say `ring` (`RingKind`, `GateRingPositions`)
are a separate rename.

## Staging a scene

Place things so that the camera and the dialogue show the scene without
being steered (Jon, 2026-11-14).

- **Nothing important appears from nowhere.** Enemies who arrive walk in
  through a door or off an edge the player can see. They are not spawned
  in the middle of the room.
- **Frame the scene by placement, not by panning.** Put the speakers, and
  the door the interruption comes through, close enough together that the
  camera already holds all of them when the moment comes. A camera that
  pans over to find the arrival is a sign that the room was laid out
  without the scene in mind.
- **Frame an interior with a camera zone.** A `CameraZone` with
  `clamp_mode: "zone_bounds"` over a building keeps the camera inside it, so
  whatever waits outside (raiders in the yard) is out of shot until it comes
  through the door. The workshop's barn is the example.
- **Arrivals start within notice distance.** An enemy notices from its own
  brain profile's `aggro_radius` (the lab raider's is 460 px), so an arrival
  that must walk in starts no farther than that from where the player
  stands, and out of the frame.
- **Give dialogue time.** A line that starts before the previous beat has
  landed, or a fight that starts under a line still being read, is a
  pacing defect. Each beat finishes before the next begins.
- **No soft locks.** A one-way device (a barrier, a gate, a lever-held
  door) must be operable from every side the player can reach, or stay
  open once opened. Check where a player who drops, falls or arrives from
  another door ends up.

## Scale

Metric is the source of truth. **A metre is 48.5 units** (`world_units_per_metre` in Ambition's `character_catalog.ron`), so a unit is
about 2 cm. Scout is 99 cm tall (48 units), and a grown person is 150 to 190 cm (73 to 92 units). Before you draw or place a thing
that people use, write down its real size in centimetres and multiply by 0.485. Do not make a thing larger to fill a wall: put more
things there, or leave the wall. The [rescaling page](../planning/game/rescaling-campaign.md)
has the steps for a new person or place.

| Thing | Centimetres | Units |
|---|---|---|
| Seat of a chair; top of its back | 45; 90 | 22; 44 |
| Armchair | 100 high | 48 |
| Table | 75 high; 60 wide for each person | 36; 29 |
| Workbench, stove, bar | 90 to 110 high | 44 to 53 |
| Bed | 200 long, 110 high at the head | 97, 53 |
| Nightstand | 60 high | 29 |
| Dresser, cupboard, wardrobe | 150 to 215 high | 73 to 104 |
| House door with its frame; shop or barn door | 110 to 150 by 215; 240 by 290 | 53 to 73 by 104; 116 by 140 |
| Hand tool | 25 to 45 long | 12 to 22 |
| Cup; plate; cooking pot | 10; 25; 35 | 5; 12; 17 |

- **It is a cartoon.** Up to 1.35 times the real size is good, and a throne can be as large as its owner wants.
  `scripts/measure/measure_prop_scale.py` lists what is further from its size.
- **A small thing can be up to twice its size** when the player must read it: a
  coin, a key, a keepsake on a shelf. Furniture and doors keep to the table.
- **What a player stands on is a platform first.** A shelf that is a step has
  the size of the step. Draw it as a thing that is that large.
- **Check with a person in the picture.** Take one capture with a grown person
  beside the thing. Scout is short and wide (48 by 36 units), so a room that
  looks correct beside Scout alone can be too large for the rest.

## Windows

"There should never be a window that's not an actual window" (Jon, 2026-12-26). A
window is an opening. It shows the scenery behind the building, with depth.

1. Leave the panes empty in the art of the wall. Draw the frame, the bars, a thin
   shine and the curtains. `interior_window_bay` (`fantasy_country_props.py`) is an
   example.
2. Give the room a `backdrop`: a recipe of `room_themes.json` that shows what is
   outside. The `window_*` recipes put the horizon in the window. Keep the
   `parallax_theme` of the room. It gives the floors, and an outdoor theme brings
   rain and daylight into the room.
3. Take the outer bays of the wall behind the ceiling and the side walls
   (`back_wall` in `country_houses.py`). If not, light shows around them.
4. If walls stand side by side, draw each one unit wider on each side and keep its
   `body`.

The view does not follow the hour.

## Backgrounds

**A landmark is in the background or the foreground, never both** (Jon,
2026-11-14). A parallax background that paints a distant landmark (the gate
on its hill above Hobford) is right for the rooms that see it from afar.
The room where the landmark stands in the play plane uses a background
without it, so the player never sees the gate twice at once. Give such a
room its own look (a variant of the region's background) rather than
reusing the region's.
