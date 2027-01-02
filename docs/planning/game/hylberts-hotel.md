# Hylbert's Hotel

**State:** in the game. This page is the description of the hotel's behaviour.
**Architecture:** [addressed and generated rooms](../../architecture/spatial-model.md#addressed-and-generated-rooms).
Do not reopen the architecture of addressed rooms for a hotel task.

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

### Packed suitcases in the spectral wing

Six packed cases stand in the wing: the landing has Bidwell's open 17, the suites a closed 10
and an open 11, the chute the open 5, and the treasury a closed 17 and an open 10. For what a broken thing leaves see [adding an asset](../../recipes/adding-an-asset.md). Keep each one clear of ledges,
walls, crystals, the grille and the arena of the Reaper.

## Notes

- Switch commands, gated lock walls and door-locked zones are refused in a template
  (`hotel::validate`). A named guest's room is one room by each route.
- A source states its algorithm version and a digest of the files that `resolve` reads.
  A change of the generator is another generation of rooms.
- Clipboard paste and copy are not wanted on the panel (Jon, 2026-12-10).
- Every guest room has an apple, so there is no limit to apples. If an apple gets a value,
  keep it in some rooms by seed.

## Open

- **A companion in the lift.** Two players, an idle body and an apple are tested in one cabin
  (`hylberts_hotel_rooms.rs`). A body that `actor.follow` sends after its leader is not.
- **Unused art:** `math_hotel_lift_shaft`, since the lift is a cabin.
- **Hylbert away from his desk.** In the story he goes into the spectral wing to help the Reaper find a room, and the
  player finds him in the treasury after the fight. Then he gives Girdle's number with thanks. Now he is at the desk
  at all times and offers the number as pay for the fight. Before the story part begins he is at the desk as
  today. If the Reaper is already beaten, he gives the number at once. The number and the notes of room 25519 keep
  working for a player who never meets him. Story source (private): `adventures/hylberts-hotel.md`. <!-- cite-ok: ambition_story path -->
- **Girdle's visitors and his letter.** He has a letter to show, and the Patent Clerk comes to see him as a friend. Scout and a
  companion fit in the apartment. His talk today has no visitor in it.
- **The treasury is an empty end room.** Give it something to be: what the wing was for, or where the Reaper's room went.
- **What the crystals are worth.** Jon: the rank of the Reaper fight can come from one crystal, and it must
  judge the whole set that holds him. Find where the rank is made first.
- **A lasting prize for A NEW CAR.** A health upgrade for the first win is the idea. The `healthplate` item exists.
