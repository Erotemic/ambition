# The Noodle dimension (started 2026-11-13)

Jon, 2026-11-13: "Expand the noodle dimension. It should be built around the
noodle temple, but we need to build a noodle dimension around it. There
needs to be a noodle village, and then paths out of the village with one
leading to the temple, and another leading to the volcano (with a fizzy
carbonated liquid instead of lava)."

## The map

The flat map is a valley. The temple is on the hill west of the village. The
volcano is on the east side. Brothlehem, the village, is in the floor of the
valley, and it is the hub of the dimension.

```
                     [temple stair]--door--> noodly_narthex (the Noodly Temple)
    [durum terraces]-'  (high)
           |  (low)
    [village square]==[village market]--[fizzy flats]--[Fizzuvius slopes]==[Fizzuvius caldera]
                         | door                          (the rim and the soda tube)
                     [curry house], [kitchen arena]
```

`==` is a join at two heights, so each of the two regions has a loop. The
temple, the curry house and the arena are buildings, so their ways in are doors. The
central hub's door to the narthex stays.

| Room | Where and what | Who |
| --- | --- | --- |
| `noodle_village_square` | Brothlehem's square: the gate ring (ALDENTE), its terminal, a shrine. The roofs of the houses step up east to the market. | Richard Duckling counts the pilgrims (a meme is a thing you catch). |
| `noodle_village_market` | The drying racks form the high road. A crate and bench give access from the springs road. A cloth awning marks the curry house entrance, and a red arch marks the Kitchen Arena. | |
| `noodle_village_curry_house` | Curry udon. | Marie Curry. She tells what the soda is. |
| `noodle_village_kitchen_arena` | The [Kitchen Arena](kitchen-arena.md): a dais, a gallery on a stage, a great stove, and the floor of the contest. | Chairman Quison (201 cm) and his four Metal Cooks. |
| `noodle_durum_terraces` | Durum wheat (the wheat of pasta) on terraces, with paddies of broth (clear water). The low field climbs west, and the high field climbs back east. | noodlings |
| `noodle_temple_stair` | The great stair and an overlook route to the temple door. | a parrot |
| `noodle_fizzy_flats` | Soda springs in a crust of sugar at the foot of the volcano. | The Weird Hermit watches the springs, and he has no mints. |
| `noodle_fizzuvius_slopes` | Shelves of rock candy, with channels of soda between them. | spaghetti events, a parrot |
| `noodle_fizzuvius_caldera` | A lake of soda in the crater. Corks drift on it. A bubble lift goes up to the east rim, and the crust goes back west over the lake. The Mint is on the east rim (a chest). | noodlings, a parrot |

The rooms are written by
`game/ambition_map_assets/ambition_content/generators/noodle_village/make_specs.py`.
Change the script and run it with `--apply`. The rooms are recorded in
`noodle.generated.json`, so a room that is edited in LDtk is not overwritten.
A second `--apply` with no change leaves the world byte-identical. The talk is
`dialogue/sandbox/noodle.yarn`. The area cards are "Brothlehem", "The
Pilgrims' Way" and "Mount Fizzuvius".

## The gate ring

ALDENTE now arrives in the village square (`noodle_village_gate`), not in the
narthex: the village is the hub, as a gate shrine or a plaza is in the other
dimensions. The narthex lost its ring and got a front door to the stair
(`noodly_narthex_to_stair`). The narthex is LDtk-owned, so this edit was made
in the map; the temple's `make_specs.py` writes the same door.

## Brothlehem gate square

The cart by the bakery gives access to the roofs from the square. At the
market end, the delivery crate, awning, and gallery give access to the
bell house roof. The route at street level also leads to the market.
The direction board is next to the gate court.

## Curry House

The hearth and menu mark the serving counter. The bowl of udon is on the
counter. Service steps at the east wall give access to the spice shelf and
the tip jar. Marie Curry stands to the left of the counter.

## Durum Terraces

The grain lift starts in the dry field between the paddies. Stand on the
lift to go up to the middle terraces. The low fields still lead west to
the start of the upper route. Stone banks and rows of wheat mark the
broth paddies. A shelter marks the threshing floor at the temple stair.

## Temple Stair

The overlook route starts at the foot of the stair and joins the stair
again above the shelter. The shelter has an offering chest. A temple front
marks the upper door, and an arrow at the foot points to the terraces.

## Narthex

The doors to the central hub and the Pilgrims' Way have different crests.
The east passage continues into the nave on the same floor. Ramen-nujan
stands in the alcove under the lamp. Two small ledges lead to the alms
balcony. The Pesto Key opens its seal.

## Nave

A bell, a wheel, a vessel, and a colander mark the four upper routes.
Stone alcoves mark the doors at the ends of those routes. Walk east
from the nave into the scullery on the same floor.

## Scullery

The west prep counter gives access to the upper route from the floor.
The east serving shelf gives access to the larder when its seal is open.
The Marinara Key is in a lit recess behind the pantry grille.

## Cistern controls

The temple cistern has three wheels. Pipes show the gates that each wheel
controls. Blue plates mark gates that open when the wheel is on. Amber
plates with a bar mark gates that close. The gates control the dry passages
between the pools.

## Belfry

A landing connects the two service ladders in the shaft. A short ledge
leads from the lower ladder to the middle bell. Players can also jump up
the shaft. Each bell has a number that matches its seal in front of the
Parmesan Key.

## Reliquary

Stall steps give access to the high offering platform from both sides of
the vigil. Players can also cross on the floor and jump the two sauce
trays. Contact with a tray costs two health. The Colander Key is in a lit
recess behind the grille. The last wave starts its west knot on the dry
floor between the trays.

## Sanctum

Stone supports and gold edges show the two side balconies. The dark stone
behind the fight makes the boss and its attacks easier to see.

## Fizzy Flats

A sampling walk crosses the two east springs. Its first step is on the
dry bank beyond the hermit's spring. Pilgrims can also jump the springs
from the ground and use the stone in the middle pool. Caps and bubbles
mark the soda. The hermitage and spring warning have signs with a dark
background.

## Fizzuvius Slopes

After the first soda channel, a ladder on the dry shelf leads to two
landings below the lost thermos. From the thermos, the outcrops lead to
the rim. The lower trail crosses a second channel on its way to the
soda tube. Pilgrims can also climb from the tube to the thermos by the
east outcrops. The parrot starts above the rim trail.

## Fizzuvius Caldera

Two small rock-candy stops let pilgrims wait for the corks and give
pilgrims a place to land below the rim trail. A bubble lift from the
east bank rises above the rim. Step east off the lift to reach the
Mint. The arch over the chest marks the vent it plugged.
The Noodlings start above the lake near the first stop and the east
bank. The west bank has room to jump onto the first cork.

## The soda

A pool of soda is two things in one box. Neither needs a Rust change:

- Murky water (IntGrid `Water`, value 2). A body sinks into it slowly, and
  the water is drawn over the body and over what is under its surface.
- A `DamageVolume` (one damage, a knockback out of the pool). The carbonic
  acid stings. Each name has "acid" in it, so a hit plays the acid splash
  sound (`hazard_sfx_id`). Smoking Mountain's lava is the same
  `DamageVolume`.

## Open

- The soda has no art of its own. It takes the murky water art of the
  `noodly` theme, and the spike sprite of each `DamageVolume` shows through
  it. A `look` on `DamageVolume` (as `LockWall` and `BreakablePlatform`
  have) or a soda water kind would fix this; both need Rust.
- The volcano uses the same distant backdrop as the village and temple.
  Give Mount Fizzuvius a crater backdrop to show the change in elevation.
- No app test walks the new rooms yet.
- The Mint is a chest. It opens nothing.
