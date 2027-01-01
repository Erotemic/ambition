# The Administration dimension: the Gate Authority's capital (started 2026-11-25)

**State:** BEGUN. Three rooms, two biomes, four residents and the gate are
in the game. What is under "Next" is not built.

The name is **Administration** (Jon, 2027-01-01). Before that it was the
Central Hub, which is also the name of the hub room of the sandbox.

Jon (2026-11-24): "The Central Hub Dimension (Home of the Gate Authority)".
What the lore already says about the Authority
(the story repo's `good_llm_ideas/gate_frontier_war_and_world_tone.md` and
`2026-11-20-hobford-gates-and-frontier.md`,
`docs/storylines/cannon_expansions.md` F10):

- The official public network routes through a central hub. The Authority
  restricts what addresses people know; it can control terminals and
  information, not make public routes unknowable.
- Gates are unlocked by nature; the Authority maps them and installs
  restrictions. Bootleg, stolen and unregistered routes still exist.
- The war with the Nazi regime ended in a stalemate, the Authority (or what
  became it) a little the stronger.
- Bureaucracy operates as denial: a Manifest Office that erases by filing,
  classifying and "correcting" records rather than by force.
- Gate staff are **Gatekeepers** (one word). Alice and Bob's usual base is
  in a major Authority city.

The concept art (2026-11-22) is in the assets submodule,
`assets/concept_art/misc/`: `Central Hub Gate Authority.png` (a station
concourse: the ring on a raised floor, an information booth under a blue
dome, signal posts, a catwalk of crates overhead, a baggage hall below with
a conveyor, a claw and carts, monorails beyond tall arched windows) and
`Central Gate Plaza and Portal Ring-2 (1).png` (a plaza: a blossom tree on
a planter with benches, lamp posts with the Authority's banners, a notice
board, a great clock under an arcade with stairs up to it, arched bridges
full of commuters, floating islands, a giant ring in the sky). They are a
reference for the look, not a layout.

| | |
| --- | --- |
| world file | `authority.ldtk` (`data/worlds.ron`: `world.authority_ldtk`) |
| biomes | `authority` (the plaza, outdoors), `authority_hall` (the concourse and the offices) |
| gate address | `LEGAL`, on the Concourse (`data/gate_network.ron`; its terminal posts `TESTING`, the sandbox hub) |
| generator | `game/ambition_map_assets/ambition_content/generators/authority/make_specs.py` |
| dialogue | `dialogue/sandbox/authority.yarn`; the Hall's nodes in `hall.yarn` |
| art | renderer `backgrounds/authority.py`, `targets/props/authority_props.py`, `data/townsfolk/authority_*.chargen.yaml` |
| music | `terms_and_conditions` (a compliance lounge in 5/4) |

## Home and the capital

The game's home is the sandbox's central hub (`central_hub_complex`), and a
new game starts there. Ruled 2026-11-26 ([Q185](../maintainer-decisions.md))
and built the same day (queue GATE-LEGAL): `LEGAL`, the one address every
terminal posts, is the capital's public ring on the Concourse, and the
sandbox hub has its own address, `TESTING`, posted on the Concourse's
terminal. Home is two dials from anywhere: `LEGAL`, then `TESTING`. The
capital was first built at `LICENSED`; that address is retired.

## The shape of it

```
 [ the Concourse ] ==== [ Authority Plaza ] ---- door ---- [ the Military Tower ] -- door -- [ gate annex ]
   (the baggage              |                               (five floors; the
    hall below)            door                               General on top)
                      [ the Manifest Office ]
```

- **The Concourse** (`authority_concourse`): the arrival hall. The gate and
  its terminal; the information booth and Marguerite in it; a catwalk of
  freight overhead (a chest on it). A grate in the floor drops to the
  baggage hall below: a conveyor of bags from every dimension, the claw,
  and Lou at Lost Baggage. The lift beside the conveyor returns to the
  main floor under the freight catwalk.
- **Authority Plaza** (`authority_plaza`), east: the street from the
  Concourse passes under the clock stairs. The stairs lead to Gatekeeper
  Imre and the raised walk. At the end of the walk, visitors can jump to
  the blossom bough or drop to the street. A perch connects the planter
  to the bough. The street leads past the notice board to the Manifest
  Office, and on to the Iron Bastion, the foot of the Military Tower, whose
  arched door opens into the tower.
- **The Manifest Office** (`authority_manifest_office`), by a door: the
  take-a-number machine, NOW SERVING, and the Registrar at the counter.
  The floor leads to the Registrar. Visitors can also go from the
  waiting seats across the sorting counter to the filing cabinets.
  An open file tray gives them a step to the chest.

- **The Military Tower** (`military_tower`), by the Bastion's door: the
  General's garrison, five floors up ladders. The parade deck (its door to
  the gate annex, `military_gate_annex`), the barracks, the armoury, the
  signals floor, and the war room: General Earl, Major Brandt, his aide
  Mallory at the map table and her sister Eve by the medal case. Moved
  from the sandbox on 2026-12-14; drawn in the Authority's colours.

The capital is safe until a visitor strikes a guard or resists arrest.

## The people

| Id | Name | Where | Note |
| --- | --- | --- | --- |
| `npc_authority_information` | Marguerite | the Concourse, Information | Can tell you any address you like, so long as it is this one. |
| `npc_authority_baggage` | Lou | the Concourse, Lost Baggage | Bags come back from other dimensions changed. |
| `npc_authority_gatekeeper` | Gatekeeper Imre | the Plaza | Explains what "Authority" means: they were there first, with a clipboard. |
| `npc_authority_registrar` | the Registrar | the Manifest Office | Never deletes a record. Corrects it. |
| `npc_authority_gate_specialist` | Gate Specialist | the Concourse, by the gate | Logs each crossing; has put in a form about Tuesdays. |
| `npc_authority_soldier_female` | Trooper | the Concourse | A whistle and a very serious face; the rifles stay in the Bastion. |
| `npc_authority_patrol` | Sentry | the Plaza, at the Bastion | Points civilians back to the Manifest Office. |
| `npc_general` | General Earl | the tower, war room | `military_general` (factions.yarn): clearance for the annex. |
| `npc_mallory` | Mallory | the tower, war room | His aide. Reads him the short version. |
| `npc_eve` | Eve | the tower, war room | Her sister, by the medal case. Isn't here. |
| GA cadet, heavy trooper, diagnostic operator | | the tower: barracks, armoury, signals | Garrison staff beside the tower's own soldiers. |

## Next

- The rest of the capital: the bridges of commuters, the monorail, the
  islands, the great ring in the sky.
- The Authority's own offices: the Gatekeepers' hall, the Bureau of
  Addresses (where addresses are kept, and the bootleg ones hunted).
- Alice and Bob's desk at the Cartographers' Office, for when they get home.
- Its own music.
