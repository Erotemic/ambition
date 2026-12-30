# Hylbert's Hotel

**State (2026-12-10):** playable. The maintainer's visual playtest of
`e8f7616cfbae` confirmed the floors, the one-cabin lift, `ZoneRoutes` and the
symbolic travel preparation; the continued closure campaign
([below](#remaining-work)) is under way. This page is the one description of
the hotel's current behaviour and its remaining work: older topology and lift
instructions are superseded and removed.
**Architecture:** [addressed and generated rooms](../../architecture/spatial-model.md#addressed-and-generated-rooms).

## Agent entry point

A request to "do the Hylbert hotel plan" continues [remaining work](#remaining-work)
in its order: mechanical correctness first, presentation that communicates
mechanics second, aesthetic polish third. Commit and push usable slices with
their evidence; merge the other machine's work at slice boundaries. Do not
take over SEMANTIC-AUTHORABILITY (verification tooling, inventory authority,
unrelated native mechanics), and do not reopen the addressable-world
architecture.

## Product requirements

Maintainer requirements (2026-12-09): the hotel is procedural and effectively
infinite within the machine's limits: arbitrary-precision addresses, tested
through 1,000 digits and the 4,096-digit work budget. No special engine path;
useful foundations for roguelike work. Girdle is reachable by knowing his
number, with no favour flag. His number is a real Gödel encoding. The hotel
is a place a player understands: where they are, how to ride the lift, how to
go back.

## Current behaviour

**Entrance.** Walk east from the Gate Hall into Hotel Square. The hotel
has stepped limestone wings, copper roofs, and an octagonal window above
the lobby. A short set of steps leads to the recessed entrance between
the conservatories. The aqueduct crosses behind the front and in front
of the spire. Each turn of the spire has a square gallery and a short
stair at the west bend. The backdrop uses the fade of `math_hotel_helix`
at the top.

**Addresses.** `hotel/floor/<f>`, `hotel/guest/<n>`, `hotel/courtyard/<k>`
(canonical decimal, `game/ambition_content/src/hotel/`). Room n is on floor
(n − 1) div 6 at door (n − 1) mod 6, counted from the lift at the west end.
A number over the budget, zero, empty or not decimal is refused with words.
The last floor in budget has only its rooms in budget; its other doors are
not there (no zone, no sign). Courtyard rows have their own budget.

**Floors: a helix, unrolled.** The hotel is one continuous place. Each
floor's corridor is level, with six numbered doors and a lift landing near
its west end. At its east end a stair climbs 96 to a
landing whose edge leads into the next floor's west end. Holding right climbs
floor after floor (no jump, no up, no door); holding left walks back down to
the lobby. Floor 0's west end is the lobby. The last floor in budget has no
way up: a wall stands where its edge zone would be. The seam's two zones are
`Continuous` (no arrival flash or burst) and a body tall, so an arrival
stands on the floor; a corridor is 640 tall with a deep floor, so the camera
follows the walker up the stair and the walker keeps its place on screen
across the seam (measured: within 5 px). The lift is express travel within
this same place. Floor 0's rooms 3, 4 and 6 are the named guests' rooms (the
paradox barber, Joseph Furrier, Python Goras), the same room by any route.
Templates (`math_hotel_corridor`, `math_hotel_floor`, the guest and resident
rooms; `make_specs.py`) author no exits; `hotel::validate` refuses one that
does, and a generated zone that leads nowhere.

**Lobby.** The door to Hotel Square, Hylbert at the desk, the bellhop, the register
(Girdle's encoding), the guest directory, the ballroom, the staff return
door, and the cold stone arch of the spectral wing. Walk east to reach
the first lift landing in the corridor of floor 0.

**Spectral wing.** Use the arch to enter or leave the main wing. The wing has
three levels round one stair (`generators/math_town/haunted_wing.py`):

| Room | Part |
|---|---|
| landing | The entrance. The service lift's gate is shut. |
| eigen gallery | A walk with the bellhops, then the first lens, with no enemy near it. |
| grand stair | The hub. The shrine and the Reaper's seal are at its foot. |
| spectral gap | Platforms: a carrier, then loose ledges. A fall costs the climb out. The lens takes a crystal that rises. |
| shifted suites | A fight in three waves (`spectral_turndown`). The lens has a crystal that must be broken. |
| laundry chute | A climb with a lift. It joins the gap and the suites, so the two branches are a loop. |
| service landing | The breaker that opens both gates of the service lift. |
| Gram Reaper, treasury | The staff lift returns to the staff door in the lobby. |

- **The lenses** (`rhai/basis_lens.rhai`) use the Reaper's rule. When every live
  crystal and the lens are on one line, the lens lights and stays lit. A blow
  slides a crystal one cell of 32 px, on the ways that its arrows show. The
  crystal with no arrows breaks.
- **The order of the lessons.** Slide level; then slide up and down; then break
  the crystal that is off the line. The Reaper asks for all three.
- **The gates.** The gallery's lens opens the way to the stair. The lens of the
  gap or of the suites opens both gates of the chute, so a player in the chute
  can go out at each end. The two together open the seal.

**The lift** (`hotel::lift`, the simulation's authority; rollback row
`content.hotel_lift`, durable section `hotel.lift`, reset with each session).

- One cabin, one room (`math_hotel_lift`). Its doors' zones lead where the
  lift says, as live `ZoneRoutes` stated each step: the cabin's doors to the
  landing of its stop while open; a landing's doors into the cabin while it
  stands there open. A shut landing `Calls` (its prompt is "Call"); the
  cabin's doors while it moves are `Closed` ("Shut"). Nothing is written into
  a room definition.
- A journey: doors close (0.5 s), the cabin moves (1–2.5 s, longer with the
  digits of the distance to a cap of six; floors between are not
  simulated), arrives (the stop is committed, the chime, a small shake),
  doors open. Asking for the floor it stands at is no journey.
- Passengers: everything in the cabin rides (a journey changes where its
  doors lead, nothing in it moves): players, an unattended body, a
  companion, an object on its floor or in a hand. A body that goes out takes
  what it carries; a party that travels together goes together.
- The panel has one user (`HotelLift::holder`): the body that pressed it
  while no other held it, until its keypad closes, it leaves the cabin or is
  out of play, or the journey it asked for ends. Another body's press opens
  nothing; the cabin's players see "The panel is in use." Only the holder's
  requests are answered with a journey.
- A request's receipt (per body and ticket, a `Receipts` book) is opened
  before the request has any effect: a ticket in use or a full book changes
  nothing, and the keypad says "The panel is busy" (a full book's refusal is
  noted) or, after 120 ticks with no answer, "The panel did not answer".
- A landing press is a kept call (its lamp lights); the cabin answers the
  oldest call when it stands still with open doors for 1.5 s and no player
  is in it. A player in the cabin holds it. With eight calls kept, a landing
  says "Many floors call the lift. Press again soon." instead.
- Save: the floor the cabin stands at or goes to (section `hotel.lift`,
  canonical digits, written and read only by its declared mirror and restore,
  `DurableSectionApp::durable_section`). A loaded session finds it
  there with its doors open; a journey under way at the save is completed.

**The panel** (`hotel::express`, presentation `presentation/hotel_express.rs`).
Floor mode (0 is the ground corridor) and Room mode (from 1: shows the floor
and which door before the journey). Floor 0, CLR, HERE
(the lift's floor, or the room sought), every digit shown in numbered lines
that scroll. Keyboard digits, the menu keys and d-pad, a mouse or a finger.
The keypad belongs to the body that holds the panel; it closes when that
body leaves the cabin, dies, changes seat or no longer holds the panel. Once
the lift takes a request, it folds to a travel bar that reads only Back or
Close (which close it; the journey goes on). On the floor of the room sought, the landing says
which door and the door's sign is lit and marked.

**Travel authority.** A crossing is admitted from source-side facts and an
address with a symbolic arrival (`RoomArrival::Through(zone)` or `Spawn`);
the destination is made once, by preparation. A ticketed request carries its
ticket in the lifecycle slot to its commit or withdrawal; its outcome
(`TravelOutcomes`: waiting, admitted, committed, refused, withdrawn) is a
receipt kept 600 ticks after it settles. The shifting wing records a stay only
when its crossing commits, and reserves the stay while its request is
outstanding, so two requests never begin the same stay.

**Guest rooms.** A perfect square is a suite; other rooms pick a template
(a double room or a twin) by seed (hotel seed 1729). Each template authors
its furniture from the hotel's set (`math_hotel_furniture.py`) as variants of
groups (`pick.<group>.<variant>.<k>`: paper, bed, by the door, seat,
painting, luggage); `HylbertHotel::furnish` keeps one variant of each by the
room's seed. An ordinary room is occupied two times in three: luggage, "Do
not disturb", and one guest of the hotel's unnamed pool (eight chargen
guests, `npc_hotel_guest_*`, each with a conversation that points at
something real in the hotel); a vacant room has none. A power of ten is "a
round number", a palindrome "a palindrome". No named person is copied into a
room. Each room has an apple (a durable object). The housekeeper and her
cart are on one floor in three (`housekept`). A prop drawn in front of
bodies (the floor in section) keeps the theme's ground decor off it.

**Room 8675309.** Jon, 2026-12-23: *"do something special with room 8675309
... and have a band playing in the room"*; the number is the joke of a hit of
1981. The Twin Primes play there at each hour (`npc_lives.ron`,
`twin_primes_room`): Perry and Terry Prime, twins, on guitar and bass, and
Connie Composite on drums. Everybody telephones for Jenny. She moved up one, as
each guest does, so the signs in rooms 8675310 to 8675316 say so
(`JENNY_WAS_IN`). Their song is *Jenny Moved Up One*
(`jenny_moved_up_one.music.yaml`, also in the rhythm game); each chorus is a
half step higher. The bellhop tells the number. The room is a template with one
address, and an anchor of a template is in the room its source makes
(`RoomSet::anchor_room`). Test: `hotel_twin_primes`.

**Known numbers.** Jon, 2026-12-23. Each room is a template with one address
(`RESIDENTS`, `hotel/source.rs`).

| Room | What is there |
| --- | --- |
| 42 | A hitchhiker with a towel |
| 57 | Herman While, who printed that 57 is prime (Weyl did, in *A Half-Century of Mathematics*, 1951: "57 and 59"), and Alexander Grotendeck, of whom it is only said. He does not remember (the sprite of Socratease). Do not write that Grothendieck said it |
| 101 | A chair and a rat |
| 404 | Nothing. In the corridor of its floor, a guest cannot find the room |
| 451 | Books that burn (`ignition_looks.ron`) |
| 1337 | A tech bro |
| 9001 | Prince Fajita, who had to move up one room; look `royal_power` |
| 25519 | Edward and Montgomery (Curve25519). Their secret (`hotel_shared_secret_known`) adds a note for each room here, and for Girdle's, to the list that Notes opens on the lift panel (`SHARED_SECRET`) |
| 58008 | Eight women with a juvenile sense of humour. They sit at a table and walk about (`calc_<name>_day`), and tell jokes there (`calculator_1` to `calculator_8` in `npc_lives.ron`). Each is a form (`form_of`) of a woman from another place |
| 3735928559 | A dead cow (0xDEADBEEF) |
| 18446744073709551615 | The overflow boss (2^64 - 1) |
| 808017424794512875886459904961710757005754368000000000 | The Monster (the order of the Monster group). `npc_monster` is a general character, for use in other places too |

Test: `hylberts_hotel_rooms`.

**Girdle.** Room 46138310684631787371750: the prime-power Gödel encoding of
`□∃x G(x)` with □=1, ∃=2, x=3, G=4, (=5, )=6. His apartment has a kitchen from
the hotel's set and a courtyard door. The courtyard is a walled garden of
orange trees in planters, row after row; only row 0 has the gate back (the
apartment's door returns there, so a gate in another row would be a way out
with no return), and a body walks the rows back west. The register prints the
encoding. After the Gram Reaper is cleared, Hylbert gives the number and a
note. Note on the lift panel puts the number in Room mode. GO confirms
the destination. The player can also enter the number by hand. The sign
inside the apartment gives the room number. Its west door leads to the
numbered corridor and its east door leads to the courtyard.

**The shifting wing.** Hylbert's "staff door": north (seed 1) or south
(seed 2) stairs; each visit is a new stay. A distinct optional dungeon,
separate from the spectral wing and the numbered floors.

## Remaining work

In order; each item ends with its evidence.

**Guard reds closed 2026-12-11** (by the semantic-authorability session;
no hotel behaviour changed):
- `capture_scene --hotel-express` is split by data owner.
  `hold_the_hotel_panel` (sim, one tick, no memory) writes the
  rollback-registered `HotelLift` holder, and `open_hotel_express` (Update)
  opens the keypad once the holder is set. The capture still opens the
  keypad with the digits typed (checked at 1600x900).
- `LiftHint`, `LiftIndicator`, `PassingLight` and `SoughtMark` are waived as
  presentation markers. Each is spawned and filtered only by `Update`
  systems in `presentation/hotel_lift.rs`.
- `HotelLift` and `PendingWingStays` are recorded as not per-attempt in the
  census, with the reason given there.

1. **Travel authority and lift correctness** — landed: receipts with a
   lifetime, tickets carried to the commit, symbolic spawn arrival, zone-route
   conflicts refused by name, one panel holder, kept calls, passenger policy,
   keypad bound to its body. Review of 621ff3559e: receipts opened before any
   effect, full-book and call-queue refusals observable, wing stays reserved,
   folded inputs defined (tests `a_request_with_no_receipt_…`,
   `the_panel_has_one_user_…`, `the_doors_do_not_open_…`,
   `two_requests_at_once_reserve_two_stays`, receipts unit tests).
2. **Player-facing lift mechanics** — landed: Call/Shut prompts, call lamps
   and words, travel bar, sought door, HERE. Clipboard paste and copy are not
   wanted (maintainer, 2026-12-10).
3. **Addressable-world contracts.** Landed: exact generator identity (each
   source states its algorithm version, its configuration and an
   `implementation_digest` of the files `resolve` reads, plus the engine's
   `ENGINE_GENERATION_DIGEST` of `seed.rs` and `instantiation.rs`; the wing's
   stays moved to `wing_stays.rs` so they are not part of it; test
   `a_room_source_with_other_generator_code_is_another_generation`), and
   template diagnostics (`RoomSpec::instantiation_problems`, refused by
   `hotel::validate`; switch commands, gated lock walls and door-locked zones
   are refused in a template, and a value that does not serialize is a
   problem, not a pass). Catalog invariant: the catalog is private
   (`RoomSet::rooms()`, read-only; `into_rooms`), the catalog changes only through
   `RoomSet::edit_room` (ids kept), no fallback scan, and a source's address
   skips the catalog. Determinism: 10,000 addresses give the same complete
   `canonical_digest` in two worlds built apart, forward and backward, and
   10,000 distinct rooms. Retention: `RoomSet::resolved_alive` counts every
   resolved definition still held (live roots, rollback frames, plans); a
   walk through 36 more rooms keeps it at 3, with save flags, ledger rows,
   live roots and load plans unchanged. Done.
4. **Verification.** Topology (2026-12-10 maintainer playtest: the residents'
   corridor was cut off from the lift's floors, and no floor led to the next
   on foot): `holding_right_climbs_floor_after_floor_and_holding_left_comes_back`,
   `each_floor_leads_to_its_neighbours_at_every_size` (to the end of the
   budget), `a_named_guests_room_is_one_room_on_foot_and_by_lift`,
   `the_lift_and_the_stairs_are_one_hotel` (ride to a floor of twenty-one
   digits, walk to both neighbours, call the lift from the floor below, ride
   home; walk up two floors and call it home). Landed: two players and one panel
   (`the_panel_has_one_user_…`), competing and duplicate requests and a full
   book (`a_request_with_no_receipt_…`), an object left in the cabin rides
   and stays one (`an_apple_left_in_the_lift_…`), a journey replayed in
   every phase in a sync-test session with the save keeping its destination
   (`a_journey_replays_in_every_phase_…`), a save at a floor of a thousand
   digits (`a_save_at_a_distant_floor_…`), a holder's death
   (`a_holder_that_dies_…`), a stale keypad, a controller change at the panel
   (`a_controller_change_closes_the_keypad_…`), two players and an idle
   body in one cabin (`two_players_ride_one_cabin_…`). Open: a companion
   (a following body, not an idle seat) in the cabin.
5. **Mechanical presentation.** Landed: the doors open and shut by the
   lift's state (`PropClip` phases, landing and cabin), lit call buttons, the
   indicator's blinking arrow and floor, a band of light passing the cabin's
   shut doors (ramping with the journey), the chime and shake at arrival,
   plaques at each stair end, the hotel floor art in every room. Open: a
   body's own pose at the panel and doors (it uses the engine's interact
   pose), and a check of the presentation in 2.5D for the new rooms.
6. **Inhabitants and hotel art.** Landed: the hotel's furniture set (beds,
   nightstands, telephones, lamps, wardrobes, washstands, radiators, desks,
   chairs, armchairs, luggage, trunks, housekeeping cart, paintings, a
   window, three wallpapers; a stove, dresser and kitchen table; orange
   trees; the courtyard's wall and ground), furnished by seed; eight guests,
   a bellhop and a housekeeper (chargen), with a Hall wing. Evidence:
   `named_guests_do_not_multiply_and_ordinary_rooms_vary_by_number` (one
   variant per group, every variant and every guest somewhere in 1..=300,
   occupied rooms hold one guest, vacant none, the housekeeper with her
   cart, every way out of the apartment and courtyard a way back), captures
   of rooms 2–16, 3, 4, 6, floors 3 and 6, the lobby, the apartment and
   courtyard rows 0 and 1 (quality `low`).
   The art pass in renderer commit `43cfd58a` adds leaded glass, matching
   room finishes, and a clear space for the register text. The stair runner
   follows the walk surface. Map commit `c7b1c1fa` aligns the Spectral Gap
   art with the two floors. Use `capture_scene` at quality `medium` to check
   the room art and the position of the signs and walk surfaces.
   The corridor has deep window frames and door surrounds. Its cutaway
   rail is in front of the walk surface. The windows show a gallery and
   skyline at separate depths. The floor number selects one of 18
   combinations of these three layers. The same floor has the same
   composition on return.
7. **Visual acceptance** of every hotel place, then the regression gates.

### Packed suitcases in the spectral wing (open, Jon, 2026-12-30)

Jon: put the efficient square packing (for example 17) *"into the spectral
wing as luggage in addition to just being used in the GA"*. Read from source;
nothing was run.

**The art is done.** `math_luggage_<packing>_<open|closed>` has four packings
(`bidwell17`, `trump11`, `gobel10`, `gobel5`; renderer
`targets/props/math_packing_luggage.py`), and `prop_sheets/math.ron` has all
eight rows. Only the Gate Authority's baggage hall uses them
(`generators/authority/props.py`, `math_packing_case`). The places are a map
change in `generators/math_town/haunted_wing.py`.

**They break** (Jon, 2026-12-30: "We could even have them break into their
cubes"). [What a broken thing leaves](../engine/what-a-broken-thing-leaves.md)
has the art, the data and the rules. Its step 1 goes with this map change; its
step 2 makes each cube a thing that can be broken too.

1. In `builders`, next to `loaded_cart`, add the helper. The frame is 128 by
   104, the hinge is at x 50 and the feet are at y 100, so keep these numbers:

   ```python
   def packed_case(name, hinge, floor, packing, opened):
       state = "open" if opened else "closed"
       # The feet are at 100 of the 104, so the box ends 4 under the floor's line.
       return kit.breakable_prop(name, f"math_luggage_{packing}_{state}", hinge - 50, floor + 4, 128, 104,
                                 max_hp=1.0, respawn="OnRoomReload")
   ```

2. Put six cases down. `floor` is the floor of the room. An open case covers
   from 43 px left of the hinge to 73 px right of it; a closed one covers only
   the right part.

   | Room | Case | Hinge x | Why there |
   |---|---|---|---|
   | landing | `bidwell17`, open | 760 | Beside the abandoned cart, before the first enemy: the 17 is the first one that a player sees. |
   | suites | `gobel10`, closed | 850 | It fell off the cart at 700. |
   | suites | `trump11`, open | 1000 | Under the high balcony, clear of the grille at 1396. |
   | chute | `gobel5`, open | 408 | On the bottom floor, right of the lift (264 to 344), under the first ledges. It is the smallest case. |
   | treasury | `bidwell17`, closed | 290 | An unclaimed deposit, between the staff door and the chest. |
   | treasury | `gobel10`, open | 660 | Right of the chest and the health pickup. |

3. They have no collision, and are whole again at the next visit. Keep them out of the rooms with a lens puzzle's crystals (the gallery, the
   gap, and the suites east of the grille) and out of the Reaper's arena.
4. Do not scale or mirror a case. The squares must stay square, and Bidwell's
   packing has the orientation of the reference drawing.

**Done when** the map is generated again and a capture of each of the four
rooms shows the case on the floor, not in a wall or behind a ledge, and the
squares of the 17 can be counted at quality `medium`. If they are too small to
count, tell Jon; do not stretch the prop.

## Placeholders and known shortcomings

- The lobby's desk and key rack are part of its backdrop. The chair and palm
  are separate props.
- Girdle's drafting table is the Math town office's (`math_office_drafting`).
- Every guest room has an apple: infinite rooms give unbounded apples. An
  apple is a small reward, but if it becomes valuable, keep it in one room
  in several by seed.
- Guests stand still or roam their room; they have no activity of their own
  (reading, packing, card play).
- `math_hotel_lift_shaft` art is unused since the lift became a cabin.

## Product acceptance

Verify in the actual host, by normal input where a player would:

1. Walk from the lobby to the ground-floor lift and ride between floors.
   Return to floor 0 and walk west to the lobby. Cancel and refuse without moving the lift; no
   exit while it moves. Walk floor 0 from the lobby to both ends and back.
2. Room mode for ordinary numbers and 10, 100, 1,000 and 4,096 digits;
   arrive at the floor and walk to the door; enter and return to it.
3. Girdle by his full number with no favour; his apartment, courtyard rows
   and the way back. The spectral wing and back. The shifting wing's stays.
4. Two players sharing the cabin; a call from a landing; save and load at a
   distant floor; rollback during a journey.
5. Revisit rooms: the same furniture, occupants and identities; a moved
   durable object stays moved; a long walk accumulates nothing (the
   architecture owner's bounded-work witness).
6. Screenshots and short recordings of the lobby, cabin, departure, arrival,
   a landing, guest rooms and the spectral arch, inspected; the presentation
   modes and hardware exercised are recorded.
