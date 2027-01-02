# Fantasy dimension expansion

**State:** the slate country and Reedwater are in the game. The road ends at Sedgemoot, past the ferry.

Build connected districts that Scout can leave and return to. Each district needs a place to rest, an outdoor
route with a local hazard, and a reason to explore away from that route. The opening in Hobford keeps its
progression. For placement rules see [level connections](../../concepts/level-connections.md).

## Western slate country

```text
Old Watch — Slatepine Traverse — Slatewater Quarry — Spillway
                                    |                  |
                                  Adit ————————— Reservoir
```

The west road leaves the Old Watch at the height of the toll shelf.
Slatepine drops into a bowl where a wyvern can climb and dive. The
east approach gives the cockatrice room for its snap. An outcrop
leads to a surveyor's satchel on the basin wall.

Slatewater is a working quarry. A miner, a merchant and a toolmaker
give different accounts of the road and the waterworks. The quarry
bench is a rest point. The old adit leads under the spillway. In the
adit, Scout can take a lantern and see the spider's warning below the
low roof. In the reservoir, Scout can take the high sluice walk for
the keeper's chest or cross through the water. The far door leads to
the outdoor spillway. Both doors permit return.

The level source is `game/ambition_map_assets/ambition_content/generators/intro/make_specs.py`.

## Reedwater

West of the spillway, the road follows the water down to Reed Ferry.
Scout crosses the floodplain on a line of low stone piers.
The Siren and a Kappa hold different parts of the crossing. The
ferry stop has a rest bench, a boatwright, and a ferryman. The
quarry sends slate for ballast and the ferry sends lumber uphill.

The ferry landing has a door into the Reed Chapel. The chapel
descends to the choir, where a living statue guards the gallery.
Scout can climb the gallery for the bell ringer's purse or cross
the floor to the undercroft. A Naga holds the crypt approach.
Short ledges reach the ferry charter chest, and the west stairs
return to the landing.

## Kobolds

Civilians, guards and adventurers have one draconic ancestry. Color and wings are individual. They are not a
caste, and they say nothing about work or character. Use hostility for one actor and never for the species.
Ordinary people live in a settlement beside the specialists. The winged ones have work too, and are not only
flying enemies. Not each encounter needs a joke, a quest or a fight. Names, politics, religion and the relation
to dragons are open.

The looks are `kobold`, `kobold_spearman`, `kobold_miner`, `kobold_merchant`, `kobold_shaman`,
`kobold_inventor` and `kobold_winged`. The miner, the merchant and the inventor live at Slatewater: Chert, Mica and Gneiss.
They work there by day, and sleep in the bunkhouse (`slatewater_bunkhouse`).

## Sedgemoot and the weir

```text
Slatepine --rope-- High Heath — Roost --rope-- Reed Ferry — Sedgemoot
                                                  |             | steps
                                        Reed Undercroft —grate— Weir Hold — Drowned Weir
```

The generator is `generators/intro/far_west.py`. The high road goes over the quarry, past a
wyvern and a drake, and comes down beside the ferry. Sedgemoot is a village of reed cutters on
the water: Marsha Fenn, Pete Bogge, Sedge and Skerry. All four eat in the longhouse. Skerry has
a stall at Reed Ferry by day, and goes home by the road.

Under the village is the weir. Its hold shuts while the drake fights (encounter
`fantasy_weir_drake`), and then a lever opens the grate to the Reed Undercroft: the short way home.

## Open

- West of Sedgemoot: no road goes on.
