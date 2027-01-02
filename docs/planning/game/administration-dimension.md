# The Administration dimension: the Gate Authority's capital

**State:** LIVE. Nineteen rooms, their residents, the gate and the guards are in the
game. [Guards and jail](guards-and-jail.md) owns the law of the place.

The name is **Administration** (Jon, 2027-01-01). "Central Hub" is the name of the
hub room of the sandbox.

Jon (2026-11-24): "The Central Hub Dimension (Home of the Gate Authority)".
What the lore already says about the Authority
(the story repo's `good_llm_ideas/gate_frontier_war_and_world_tone.md` and <!-- cite-ok: private story page -->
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
| art | renderer `backgrounds/authority.py`, `targets/props/_authority_props_kit.py`, `data/townsfolk/authority_*.chargen.yaml` | <!-- cite-ok: in the sprite renderer -->
| music | `terms_and_conditions` (a compliance lounge in 5/4) |

## Home and the capital

A new game starts in the sandbox's central hub (`central_hub_complex`). `LEGAL`,
the address that every terminal posts, is the public ring on the Concourse. The
hub's address is `TESTING`, and the Concourse's terminal posts it
([Q185](../maintainer-decisions.md)). Home is two dials from anywhere.

## The shape of it

```
 [ the Concourse ] ==== [ Authority Plaza ] ---- door ---- [ the Military Tower ] -- door -- [ gate annex ]
   (the baggage              |                               (five floors; the
    hall below)            door                               General on top)
                      [ the Manifest Office ]
```

The holding room also opens off the plaza. The plaza's east side is open to
the old street of [Goodhart](#goodhart).

- **The Concourse** (`authority_concourse`): the arrival hall. The gate and
  its terminal; the information booth and Ottilie in it; a catwalk of
  freight overhead (a chest on it). A grate in the floor drops to the
  baggage hall below: a conveyor of bags from every dimension, the claw,
  and Bertram at Lost Baggage. The lift beside the conveyor returns to the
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
  Mallory at the map table and her sister Eve by the medal case. 
- **The holding room** (`authority_holding`), off the plaza: a cell with bars, a
  cot, a clerk's desk and a vent behind a breakable grate.

- **The travel office** (`authority_travel_office`), by a door under the catwalk of the
  Concourse: the departure board, and the desk that sells the public endorsement
  (`publicendorsement`, 250 coins; no gate asks for it until the
  [passport](gate-network.md#open-the-passport-and-the-routes) is made). The cabinets are a climb.
- **The medical store** (`authority_medical_store`), behind the travel office: a customs
  counter, and a case that waits for its stamp. The
  [errand](western-story-places.md#two-scenes-in-the-game-that-the-story-changed) uses it.
- **The transfer lounge** (`authority_transfer_lounge`), by the other door: beds, pails, a
  second board, and a trolley with dear toast. Two travelers there are ill, and lie down
  by turns (`lounge_day`).

### Goodhart

The capital's own city. The Gateport ate most of it, and what is left is crooked:
ochre plaster, green tiles, and the long snouts of the gators who laid the first
streets. The generator is `generators/goodhart/make_specs.py`, and the art is
`targets/props/goodhart_props.py`. <!-- cite-ok: in the sprite renderer -->

- **The old street** (`goodhart_old_street`), east of the plaza, at four heights: the
  lodging house, the house that the port cut in two, the port's wall; the market in
  the low place; the stone crocodile; the gatehouse on the hill. The roofs are a
  second way across it.
- **Ma Scutes' rooms** (`goodhart_rooms`), where the people of the street sleep.
- **The tank kitchen** (`goodhart_kitchen`): chairs in four sizes, and algae.
- **The old gatehouse** (`goodhart_gatehouse`): the first crossing, and its keeper.
- **The terraces** (`goodhart_terraces`), up the hill from the old street: two houses, the
  records facility and the prison. One house is open (`goodhart_terrace_home`).
- **The records facility** (`goodhart_records`): shelves, a sorter and a computer, and
  tubes that go through the wall.
- **The prison** (`goodhart_prison`): three cells and a visiting table.
- **Low Tail Street** (`goodhart_under_port`): the street that the port was put on. From
  the door under the port to the shore.
- **The western shore** (`goodhart_shore`): rocks, two huts and two deck chairs. No tide.

The capital is safe until a visitor strikes a guard or resists arrest.

## The people

| Id | Name | Where | Note |
| --- | --- | --- | --- |
| `npc_authority_information` | Ottilie | the Concourse, Information | Can tell you any address you like, so long as it is this one. |
| `npc_authority_baggage` | Bertram | the Concourse, Lost Baggage | Bags come back from other dimensions changed. |
| `npc_authority_gatekeeper` | Gatekeeper Imre | the Plaza | Explains what "Authority" means: they were there first, with a clipboard. |
| `npc_authority_registrar` | the Registrar | the Manifest Office | Never deletes a record. Corrects it. |
| `npc_authority_gate_specialist` | Gate Specialist | the Concourse, by the gate | Logs each crossing; has put in a form about Tuesdays. |
| `npc_authority_soldier_female` | Trooper | the Concourse | A whistle and a very serious face; the rifles stay in the Bastion. |
| `npc_authority_patrol` | Sentry | the Plaza, at the Bastion | Points civilians back to the Manifest Office. |
| `npc_general` | General Earl | the tower, war room | `military_general` (factions.yarn): clearance for the annex. |
| `npc_mallory` | Mallory | the tower, war room | His aide. Reads him the short version. |
| `npc_eve` | Eve | the tower, war room | Her sister, by the medal case. Isn't here. |
| `npc_goodhart_tess_tination` | Tess Tination | the travel office | Sells a way to everywhere, and has been to none of it. |
| `npc_goodhart_phil_script` | Phil Script | the medical store | Reads each label aloud. |
| `npc_goodhart_pepper_mint` | Pepper Mint | the transfer lounge | Hides the shoes of those who would travel too soon. |
| `npc_goodhart_wendy_stops`, `npc_goodhart_hugh_gurgle` | Wendy Stops, Hugh Gurgle | the transfer lounge | Ill. |
| `npc_goodhart_ma_scutes` | Ma Scutes | Goodhart, the lodging house | A gator. The port gave her a new house with the old number. |
| `npc_goodhart_norma_gauge` | Norma Gauge | Goodhart, the steps | Measures stairs for everybody who has to use them. |
| `npc_goodhart_mrs_tureen` | Mrs. Tureen | Goodhart, the market | Dumplings from eleven dimensions. |
| `npc_goodhart_vatt` | Vatt | the tank kitchen | Grows the city's food, and makes it taste of something. |
| `npc_goodhart_croke` | Deacon Croke | the old gatehouse | Keeps the room that the first travellers waited in. |
| `npc_goodhart_paige_turner`, `npc_goodhart_newt_matic` | Paige Turner, Newt Matic | the records facility | She files; he sends the tubes. |
| `npc_goodhart_gerry_mander` | Gerry Mander | the terraces | |
| `npc_goodhart_len_ient`, `npc_goodhart_robin_banks` | Len Ient, Robin Banks | the prison | The warden, and the prisoner. |
| `npc_goodhart_dora_jarr` | Dora Jarr | Low Tail Street | |
| `npc_goodhart_cliff_edge` | Cliff Edge | the shore | |
| GA cadet, heavy trooper, diagnostic operator | | the tower: barracks, armoury, signals | Garrison staff beside the tower's own soldiers. |

## Open

- **Tubes that carry a body.** Jon wants pneumatic tubes that Scout goes through as a ball. `goodhart_records` has tubes
  as a picture. Make a climb of it: clear stretches, junctions, canisters in the way, and a launch at the end. The office
  has a terminal at the top. Story source (private): `adventures/bob-job.md`. <!-- cite-ok: ambition_story path -->
- The Authority's own offices: the Gatekeepers' hall, the Bureau of Addresses, and
  Alice and Bob's desk at the Cartographers' Office.
- The look of the concept art: bridges of commuters, the monorail, the islands and
  the great ring in the sky.
