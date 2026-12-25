# Fantasy dimension expansion

The Fantasy dimension extends past the High Road and the Old Watch.
Build connected districts that Scout can leave and return to. Each
district needs a place to rest, an outdoor route with a local hazard,
and a reason to explore away from that route. The opening in Hobford
keeps its current progression.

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
The encounter contracts are in [Enemy patterns](enemy-patterns.md)
and [Character combat quality](character-combat-quality.md).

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

## Review the routes

The map changes are in `eb7d0fb`, `05d4b83`, and `2f8d168` in the
map repository.
The flat-map check found no overlaps or misaligned side exits. The
headless room checks crossed each new connection in both directions.
The western route has two loops. Enter the adit from the quarry and
leave the reservoir at the spillway. Enter the chapel at the east end
of the ferry landing and return from the undercroft at its west end.
Scout completed both loops in one run from the Old Watch with full
health at each crossing.
[Route measurements](../../../dev/ambition_dev_measurements/summaries/fantasy-western-road-2026-12-12.md).

```bash
python3 tools/ambition_ldtk_tools/specs/check_flat_map.py fantasy.ldtk
AMBITION_QUALITY_PROFILE=medium LP_NUM_THREADS=2 target/debug/capture_scene \
  fantasy_reed_chapel player target/reed-chapel.png 960x540 --renderer plane \
  --player-at 793,488@40 --at-tick 57
```

## Continue the region

- Add an upland route from Slatepine to an exposed roost. Connect it
  back to Reedwater from the west. Give the Wyvern room to
  turn without leaving Scout's view. A grounded Drake can defend a
  lower passage where its bite and ledge behavior matter.
- Extend the ferry beyond the lower valley to a new destination.
  Use a separate region and settlement whose inhabitants have a
  reason to travel back through Reedwater. Add a deeper dungeon
  with a climax, its own arena, and a reward that matters on the
  return route.
- Revisit each open district in order from the High Road. Check the
  route in both directions with the abilities available on arrival.
  Check room entry and return after defeat. Keep residents peaceful
  when their role is work or refuge. Verify danger, avoidance and
  recovery with actual Scout inputs. Review Medium captures at play
  scale as well as the flat map.

For placement rules see [Level connections](../../concepts/level-connections.md).
