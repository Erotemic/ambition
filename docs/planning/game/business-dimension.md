# The Business dimension: Capital

**State:** LIVE. Twenty-one rooms in five districts and the gate are in the game.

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
| generator | `game/ambition_map_assets/ambition_content/generators/business/make_specs.py`, with a module for each district beside it: `associates.py`, `supplies.py`, `slop.py`, `exchange.py`, `write_off.py` |
| dialogue | `dialogue/sandbox/business.yarn`; the Hall's nodes in `hall.yarn` |
| art | renderer `backgrounds/business.py`, `targets/props/business_props.py`, `business_associates_props.py` and `business_{supply,slop,exchange,write_off}_props.py` (on `_business_kit.py`), the skins and decor rows, `data/townsfolk/business_*.chargen.yaml` |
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
 [Works]   [Surprise Supplies]  [Sybil & Associates]  [College]            [Patent Office] [Summit]
    |        | door, roof          | door, roof          | door                  | door       | door
[Slop campus]==[Supply Row]==[Arm's Length Lane]==[Founders' Plaza]==[Records]==[ Exchange Street ]
                                                      | door                        | through the floor
                                                   [ the Paper Trail ]=========[ the Write-Off ]
                                                                                    | door
                                                                               [ the Pawn Shop ]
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

- **Supply Row** (`business_supply_row`): the yard with its crates and crane,
  the warehouse and the shop of **Surprise Supplies**. The pallet lift goes to
  the roof, and the shop's front is a climb of its own.
- **Surprise Supplies** (`business_surprise_supplies`): the shop with Rhea's
  counter, Janet's office over it, and the racks of the warehouse, which are
  the way to the office and the roof. The **Surprise Closet**
  (`business_surprise_closet`) has a Surprise Elemental in one of its boxes. The
  player has met one loose in the warehouse. The **loading dock**
  (`business_loading_dock`) has the takeover fight.
- **Slop Solutions**: the campus (`business_slop_campus`: tanks, main, tower
  with the cleaners' skip, a fountain of product) and the works
  (`business_slop_works`: three vats, the high walk, the line of evaluation).
  Over the atrium is the empty office of the **assistant regional manager**.
- **Exchange Street** (`business_exchange_street`): the Exchange, the
  insurer's kiosk, the Patent Office and the hotel of the summit. There are
  two bulls and one bear, because the market is up.
- **The Trading Floor** (`business_trading_floor`), behind the doors of the
  Exchange: the board, the pit, the galleries. **Hostile Takeovers**
  (`hostile_takeover`) are its enemies: briefcases with teeth. One is also at
  the doors of Surprise Supplies.
- **The Loop** (`business_the_loop`), behind the brokerage of Arm's Length
  Lane: four firms of consultants. Each one's only client is the next, and
  trays carry one report round past them all. Nothing goes out of it, and no
  line explains it away.
- **The Patent Office** (`business_patent_office`): the wall of files, the
  Patent Clerk's window, and the court with its ring. Who comes to the ring is
  served with a literal summons (bismuth).
- **The Perpetual Summit** (`business_perpetual_summit`): a ballroom of two
  storeys and a gallery, with a talk that does not end.
- **The Write-Off** (`business_write_off`): the low quarter, under the street.
  **The Pawn Shop** (`business_pawn_shop`) is on it.
- **The Paper Trail** (`business_paper_trail`): the tunnel from the Write-Off
  to the plaza. The paper that falls in it is from the shredder of Records,
  which is over it on the map.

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
| `npc_ninja_shadow_oni_leader_business` | Mr. Zorlack | Surprise Supplies, then Slop Solutions | He at work: all of his ceremonial garb, a red tie on top of it, and brown dress shoes for his sandals (Jon, 2026-12-27). His sword is in its scabbard at his hip. `form_of: npc_ninja_shadow_oni_leader`, drawn by the same module. |
| `npc_ninja_shadow_oni_leader_conference` | Mr. Zorlack (Conference Badge) | nowhere yet | His office look with a badge on a lanyard, for a conference; not worn in his office (Jon, 2026-12-27). |
| `npc_business_janet` | Janet | Surprise Supplies | The office, and the birthdays. Zorlack's friend to be. |
| `npc_business_rhea_ream` | Rhea Ream | Surprise Supplies | The owner. A first proposal: the story leaves the owner open. |
| `npc_business_moira_volume` | Moira Volume | Slop Solutions | The regional manager. A first proposal. |
| `npc_business_justin_case` | Justin Case | Exchange Street | The insurer. |
| `special_patent_clerk` | Patent Clerk | Patent Office | He has the window (Jon, 2026-12-26). He goes to the dinner on the comet from here. Art Pryor has the branch in Eureka. |
| `npc_business_kay_note`, `npc_business_annette_works` | Kay Note, Annette Works | the summit | The speaker, and a guest. |
| `npc_iomal_underfoot` | Iomal Otto Underfoot | pawn shop | The octopus, formerly of the Administration. Four of his arms work while two hold the news. His napkin is private, and no line or prop shows it. |
| `npc_business_vig` | Vig | pawn shop | The owner, a loan shark of twenty-three. A first proposal for the name. |
| `npc_business_connie_sultan`, `npc_business_reed_commend`, `npc_business_phil_d_back`, `npc_business_cy_kull` | Connie Sultan, Reed Commend, Phil D. Back, Cy Kull | the Loop | They consult for each other, in that order. |
| `npc_paul_diracula` | Paul Diracula | the insurer's kiosk | His claim: a needle on a pivot came down on a circle, which the insurer's model calls impossible. |
| `npc_business_ward_count` | Ward Count | the Write-Off | He sells used words. He knows that the Patent Troll has filed for "affirmative". |
| `npc_business_sue_poena` | Sue Poena | the Patent Office | A lawyer. Her summons is literal: `business_patents.summons`, three waves of bismuth in the ring of the court. |
| `something_bad` | Something Bad | the Write-Off, the Paper Trail | A foot in a hood. Ward Count says that something bad is afoot, and he is right. |
| `the_footnote` | The Footnote | plaza | A foot, and a scholar. He fights whoever says that no one reads the small print. |

## Zorlack's vacancy

His career is built from the sign to the office. There is no row in the quest
log: the story wants the player to find the sign, not to be sent to it.

| Step | What does it |
| --- | --- |
| The **HELP WANTED** sign is on the pavement of Surprise Supplies | `help_wanted_sign`, `supplies.VACANCY`: `zorlack_clan_story_done` is set and `business_vacancy_filled` is not. |
| Rhea tells what she needs | She sets `business_vacancy_known`. |
| Scout takes the lead to Zorlack in the Shadow Dojo | `ninja_leader__lead` sets `business_vacancy_filled`. He leaves the dojo, the clan calls Scout its leader, and he is in the warehouse. He still spars in the Bamboo Pass on his day off. |
| Scout holds the loading dock (`business_loading_dock`) | A shutter stands in its way in until he has the post. The fight is `business_supplies.takeover`: three waves of hostile takeovers. |
| Zorlack gets his letter from Slop Solutions | `business_zorlack_supplies__offer` sets `business_zorlack_promoted`. He is in the office over the atrium, and Janet and Moira speak of him. |
| The epilogue: a hostile takeover of Surprise Supplies, for Janet | `business_zorlack_slop__merger` sets `business_merged`. Janet is by the stair of the works. |

**He is only in Pirates and Ninjas until much later** (Jon, 2026-12-28: "his
story takes him to the business dimension much later"). `zorlack_clan_story_done`
opens the vacancy, and nothing in the game sets it yet: set it at the end of his
story with the clan. Until then no player finds the sign, and he stays in the
dojo. The developer's flag tools can set it. His conference look has no room.

## Next

- **The front of Sybil & Associates must look as good as its inside** (Jon, 2026-12-27). Read from source: `associates_front`
  (`targets/props/business_associates_props.py` in the sprite renderer) is flat colour with no outline: five storeys of eleven equal windows,
  and a ground floor of closed blinds. The rooms use the ink pen (`T`, `p.shape` with a shade and a lit edge), brass, panels and borrowed furniture.
  - Draw it again with that pen, in the same frame and on the same walk lines: the roof at 480, the canopy at 1216 (x 1100 to 1380), the door at
    x 1200 to 1280, and the street at 1344. `associates.py` stands ledges on them, so no ledge moves.
  - From the ground up: a base of dark plum stone in blocks; brass and glass double doors under a deep marigold canopy with a scalloped edge, brass rods and two
    sconces (`_sconce`); two shop windows that show the lobby's own drapes, plants and lamp (`_window`, `_borrowed`); above them pilasters with
    capitals in line with the bays, belt courses with a shadow, and a deep bracketed cornice (`_cornice`).
  - Make three kinds of window, not one: arched on the first storey, plain in the middle, small and paired under the cornice. Vary drapes,
    blinds, a plant and a lamp by window. Follow the rule of [painted windows](../../authoring/level-design-guide.md#windows).
  - The firm is discreet: no new sign, no words, and no person in the picture. The mark over the door stays.
  - Then give the same pen to `associates_roof_hut`, `associates_fire_escape`, the frame of the billboard (its words stay) and `lane_brokerage`,
    or they will look like another game beside it.
  - Done when a still of the lane and one of the lobby, side by side at the player's camera, look like one building.
- **The desk bell of Surprise Supplies** (Jon, 2026-12-27: "Probably should just be reusing those props"). `counter` in
  `business_supply_props.py` draws its own bell from two flat ovals. The good one is in `reception` of `business_associates_props.py` (its comment starts "The bell").
  - Move that code to `_furniture.py` as `desk_bell(p, x, foot)`, beside `chain`. Draw it in both places, at the same size to the counter. In
    `counter` it replaces the four calls about x 150, with its foot on the counter's top (y 29).
  - Then look at the desk of the Grand Hotel and use the same bell there if its own is worse. Publish the counter, and see that the reception did not change.
- **More of Sybil** from Jon's concept sheets: faceted gold masks and copies
  of herself as magic, not as an idle gesture (Jon, 2026-12-26: "the mask is
  not something I'm super into as like a gesture that she does"); a set of
  moves for the platform fighter; people she stands in for.
  The moves and the masks as magic are in [Sybil as a Smash fighter](../demos/sybil-fighter.md).

- **One vertical place.** Build the mountain of the Perpetual Summit, with false
  summits, or the Corporate Ladder: rungs named for job titles and a glass ceiling.
  Make it a room of tiers and platforms, not a shaft
  ([levels, not shafts](../../authoring/level-design-guide.md)).
- **Music by district.** `series_a_bloodbath` plays in all 21 rooms.
- **The end of Zorlack's story with the clan** sets `zorlack_clan_story_done`.
  Nothing sets it now, so no player can start his career here.

Ideas, not selected:

- **Capital International Airport**, and the **open-plan floors** with the
  executive suite over them.
- **The patent court**: a trial by combat for GNU-ton's gravity patent, with the
  Patent Troll for the other side (user-proposed, open).
- **Licensed cartography**: Alice and Bob arrested for sharing a map.
- Enemies of the place.
