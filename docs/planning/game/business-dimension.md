# The Business dimension: Capital (started 2026-11-24)

**State:** BEGUN. Seven rooms, two biomes, the gate and the dimension's art are in the game. What is under "Next" is not built.

Jon's direction (the story repo's `story_and_world_directions_2026-11-18.md`,
"Business Dimension: everyone is doing business"): a maximalist world of
businessmen doing business: Business College, business trips, deadlines,
TPS reports, ledgers, corporate ladders, and the real costs too, worker
exploitation, unions, cruelty justified as "only business". Satirize the
institutions, not every worker. Intellectual property goes to extremes:
directions and maps are licensed. Zorlack 65536 is not here at the start: a
quest gets him his career (Jon, 2026-12-26).

The concept art (2026-11-22) is in the assets submodule,
`assets/concept_art/misc/`: `Business Dimension_ Corporate Cityscape.png`,
`... Corporate Climb.png`, `... Paperwork Metropolis (1).png` and the four
`ChatGPT Image Nov 22, 2026, 08_0{8,9}_*` sheets (the paperwork works, the
records hall, the airport, the open-plan floors, the college campus). They
are a reference for the look, not a layout.

| | |
| --- | --- |
| world file | `business.ldtk` (`data/worlds.ron`: `world.business_ldtk`) |
| biomes | `business` (the city, outdoors), `business_office` (inside) |
| gate address | `DEALINGS`, Founders' Plaza (`data/gate_network.ron`, posted `LEGAL`) |
| generator | `game/ambition_map_assets/ambition_content/generators/business/make_specs.py`; Sybil & Associates in `associates.py` beside it |
| dialogue | `dialogue/sandbox/business.yarn`; the Hall's nodes in `hall.yarn` |
| art | renderer `backgrounds/business.py`, `targets/props/business_props.py` and `business_associates_props.py`, the skins and decor rows, `data/townsfolk/business_*.chargen.yaml` |
| music | `series_a_bloodbath` in every room for now |

## The names

| What | Name | Why |
| --- | --- | --- |
| The city | **Capital** | It is the capital of the dimension, and it is money. |
| The gate's address | **DEALINGS** | Every letter is on the ring; it is what the city does. |
| The plaza | **Founders' Plaza** | The gilt statue of the Founder, SELF-MADE*, with a small loan in the small print. |
| The café | **The Bottom Line** | Where every table is pitching another. The cups' shape is patented. |
| The firm | **Sybil & Associates** | The billboard has the name and DISCRETE OPERATIONS, and no other services (Jon, 2026-12-26). It is the building's one joke sign: one woman in many separate bodies. The mark is a cut stone of gold. |
| The union | **Local 17**, the records clerks | Paid by the form; the forms got longer. |

## The rooms

```
                                   door
                          [the Business College]
                                    |
    [ Arm's Length Lane ] == [ Founders' Plaza ] == [ Records & Processing ]
        | street door   \ roof door
    [ the lobby ] ==== [ the offices ] == (hidden) == [ the private room ]
```

- **Founders' Plaza** (`business_founders_plaza`) has a gate and terminal at
  the west end. The Bottom Line café has a chest on its balcony. Visitors
  can climb from the west by way of the delivery bench, awning, and window
  ledge. Service steps connect the fountain rim to the balcony from the
  east. Dirk Quarterly stays near the fountain. Solly Darity leads the
  picket line near the Business College entrance. The east edge leads to
  Records & Processing.
- **Records & Processing** (`business_records_processing`): the conveyor and
  the APPROVED press on the floor, the shredder's pit (a `HazardBlock` at its
  foot). The service stairs on the east lead to the folder carrier
  (`MovingPlatform`, look `business_folder_carrier`). It crosses to the west,
  where the intake shelf leads to Marguerite Pell's desk and the archive
  chest.
  The background is the records hall: arched bays of binders, brass tubes.
- **Lecture Hall 101** (`business_college_lecture_hall`): Professor Gail
  Margin teaches Synergy from the stage. Visitors can climb the seating
  tiers or take the aisle below them and use the rear ladder.
- **Arm's Length Lane** (`business_arms_length_lane`): the front of Sybil &
  Associates. The street door leads to the lobby. The other way up is
  outside: the brokerage's roof, the fire escape, the firm's roof and its
  billboard. The hut on the roof leads to the top floor.
- **The lobby** (`business_associates_lobby`): reception, and an edge into
  the offices.
- **The offices** (`business_associates_offices`): four floors around a
  paternoster, a loop of open cars that never stops (`KinematicPath`,
  `mode: Loop`). Each floor sells one service: a crowd in rehearsal, people
  who stand in queues, a family for dinner, and the owner's own office. The
  files and the back of the stage set are climbs of their own.
- **The private room** (`business_associates_private`) is behind the owner's
  bookcase, which breaks. In it is the one tank in the game (Jon,
  2026-12-26: "exactly one tank, and it's going to be Sybil in it"), with the
  main Sybil asleep in a wetsuit (`npc_sybil_tank`). She is a character; the
  tank is two props, one behind her and one before her.

The Corporate Ladder is in the city's background, rising into the clouds
with no top in sight. It is a landmark there and not a room yet.

## The people

| Id | Name | Where | Note |
| --- | --- | --- | --- |
| `npc_business_dirk_quarterly` | Dirk Quarterly | plaza | An executive always on a call; he speaks the city's jargon on purpose. |
| `npc_business_solly_darity` | Solly Darity | plaza | Picket captain of Local 17. |
| `npc_business_barista` | Ines Vale | plaza | The Bottom Line's barista. |
| `npc_business_records_clerk` | Marguerite Pell | Records | Eleven years on Form 27-B; still inside, processing the strike notices. |
| `npc_business_professor` | Gail Margin | college | Professor of Synergy. |
| `patent_troll` | Patent Troll | plaza | The bridge troll in a suit. He claims the road to Records with a rubber stamp. Refuse to pay and he fights (`patent_troll_litigant`). |
| `npc_sybil` | Sybil | her office, top floor | The owner. Her look is design A of Jon's concept sheets (2026-12-26): full curls, gold rings, a violet top with one gold stripe. Drawn by the sprite tools' `experiments/sybil_chargen`. |
| `npc_sybil_*` | by their jobs | all of Sybil & Associates | Ten associates, and the one in the tank. Each one is her in other clothes (`form_of: npc_sybil`). No one says so and nothing explains it. |

## Next

- **More of Sybil** from Jon's concept sheets: faceted gold masks and copies
  of herself as magic, not as an idle gesture (Jon, 2026-12-26: "the mask is
  not something I'm super into as like a gesture that she does"); a set of
  moves for the platform fighter; people she stands in for.

Ideas in the concept art and the brainstorm, not built:

- **The Corporate Ladder** as a place: rungs named for job titles, and a
  glass ceiling. A room of tiers and platforms, not a shaft
  ([levels, not shafts](../../authoring/level-design-guide.md)).
- **Capital International Airport**: the business trip, the moving walkway,
  baggage conveyors, security.
- **The open-plan floors** and the executive suite over them.
- **The patent court**: trial by combat for GNU-ton's gravity patent, with
  the Patent Troll for the other side
  (user-proposed, open).
- **Licensed cartography**: Alice and Bob arrested for sharing a map.
- Enemies of the place, and its own music.

## Ideas for the bare foot

The generator draws a true bare foot (`chargen/bare_foot.py`, 2026-12-26).
Jon's ideas to use it: a character that is only a foot, as the Dealer's Hand
is only a hand (what it is and why it is funny are open), and a **Sasquatch**.
