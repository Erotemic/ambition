# Hylbert's Hotel

**State (2026-12-10, later):** the closure and polish campaign is under
way ([below](#closure-and-polish-2026-12-10)). The maintainer's playtest
found the topology, the lift and the ground-floor route not yet a coherent
place; the baseline (numbered rooms, Girdle, the shifting wing) stays. The
ADDRESSABLE-WORLDS queue row is retired; its receipts are in the
architecture owner.
**Architecture:** [addressable worlds and procedural generation](../engine/addressable-worlds-and-procedural-generation.md).

## Agent entry point

A request to "do the Hylbert hotel plan" selects the queue row above in the
assigned checkout, including its necessary native infrastructure and a small
seeded dungeon customer. Start at the first incomplete AW slice after a
source check, not at an isolated map edit. Follow the architecture owner's
ordered acceptance and parallel-agent boundaries. Continue to the playable
hotel and product acceptance; commit/push usable slices, record evidence and
move to the next slice without waiting for routine approval. Reconcile the
other machine's published work with merges at slice boundaries. If an actual
shared-authority dependency blocks one cut, continue independent work and
record the dependency. Do not take over SEMANTIC-AUTHORABILITY or reorder the
rest of the queue. The plan is not a reason to work on unrelated architecture.

## Closure and polish (2026-12-10)

The maintainer's playtest: walking right from the lobby led into an area
with no way out, and the lift was a keypad that set the player at a door.
The cause of the trap was measured with real key presses: the spectral
wing's way back led into the template corridor (its door was
`bidirectional` on a template, so the wing's entry had two exits and the
template's won). The template's ends led nowhere.

Settled choices (each supersedes the matching line of "Implemented
choices" below):

- **Floors.** Room n is on floor (n − 1) div 6, door (n − 1) mod 6, west to
  east; address `hotel/floor/<f>`. Floor 0's corridor opens off the lobby
  (its west end) and holds rooms 1–6 and the named residents. Every other
  floor's corridor has the lift's landing at its west end. A corridor's east
  end is a wall: no corridor leads to another floor; the lift does. The last
  floor in budget holds only its rooms in budget, and its other doors are
  not there. Courtyard rows have their own digit budget.
- **Spectral wing.** Its door is a cold stone arch in the lobby, between the
  street door and the ballroom; its way back leads to that door.
- **Templates author no exits.** `check_world_graph_is_navigable.py` refuses
  a zone with two ways out and any link into or out of a template;
  `hotel::validate` refuses a generated zone that leads nowhere.
- **The lift is one cabin** (`hotel::lift::HotelLift`, simulation state:
  rollback-registered, saved as `hotel.lift`, reset with each session). It
  has a stop, a journey (doors closing, moving, arriving with the chime,
  doors opening), an arrival count, the room sought and the answer to the
  last request with its ticket. The cabin's doors lead to the landing of its
  stop while open; a landing's doors lead into the cabin while it stands
  there with its doors open; both are shut otherwise. These are live zone
  routes (`ZoneRoutes`, a native operation: a zone whose far side is a
  mechanism's state), never written into a room definition.
- **Policy.** One shared cabin. Whoever is in it rides; a journey is asked at
  the panel by a body in the cabin. A press on a landing's shut doors calls
  the cabin when it is empty and still; otherwise the call is refused. The
  doors do not close while a body goes through a lift door. Asking for the
  floor the cabin stands at is no journey. A journey is 2.25–3.5 s: longer
  with the digits of the distance, capped at six. The save keeps the floor
  the cabin stands at or goes to; a loaded session finds it there with its
  doors open.
- **Panel.** Floor mode (0 is the lobby) and Room mode (from 1; the panel
  shows the floor and which door from the lift before the journey, and the
  lift keeps the room sought). LOBBY asks for floor 0; CLR removes every
  digit. The keypad belongs to the body that opened it and closes when it
  leaves the cabin; it shows the lift's state and the answer to its request,
  and closes when the journey it asked for opens its doors.

## Implemented choices (2026-12-10)

- Addresses: `hotel/corridor/<c>`, `hotel/guest/<n>`, `hotel/courtyard/<k>`
  (canonical decimal). Source: `game/ambition_content/src/hotel/`; templates in
  `math.ldtk` (`make_specs.py`), declared in `data/room_sources.ron`.
- Work budget 4,096 digits; leading zeros trimmed on input; a number over the
  budget, zero, empty or non-decimal is refused with a message.
- Section 0 is the authored landing (named guests, trolley); the spectral
  wing's door moved past room 6 so every painted door is a numbered room.
  Every other section has a service lift to the lobby.
- Girdle: the Gödel number of `□∃x G(x)` with □=1, ∃=2, x=3, G=4, (=5, )=6
  and prime-power encoding: 46138310684631787371750. His apartment has a
  kitchen and a courtyard door; every courtyard row has a gate back.
- A perfect square is a suite; other rooms pick a template by seed (hotel
  seed 1729). Each guest room has an apple (a durable object).
- Asset limits: guest furniture reuses castle/household/cafe props; the
  courtyard uses orchard trees as stand-ins for orange trees.
- Express travel: the lift is a room off the lobby (Jon, 2026-12-10: "You
  enter the lift (which should just be a room), where you can enter a
  floor"). Its panel opens a keypad; GO arrives at the room's door in its
  section. Keyboard digits, menu keys/d-pad and touch all enter digits; the
  display shows every digit in numbered lines and scrolls. Every section's
  service lift comes back to the lift room.
- Guests: no named person is in an ordinary room (the template's resident
  was Trent, the lobby's traveller, copied into every room; removed). An
  ordinary room is occupied two times in three by its seed: the guest's
  luggage and "Do not disturb", or "Vacant". A power of ten is "a round
  number" and a palindrome "a palindrome" on the room's sign. Girdle is in
  his apartment (`hotel_girdle`, with the caveat that the theorem names no
  Creator and is not a gate address).
- Discovery: the lobby register prints the encoding and Girdle's formula;
  Hylbert explains it, and after the Gram Reaper is cleared (his favour)
  gives the number. The lift's panel takes the number with or without either.
- The shifting wing (AW7's seeded dungeon): Hylbert's "staff door" offers
  the north (seed 1) or south (seed 2) stairs; each visit is a new stay.
  Templates `math_shifting_*` (`generators/math_town/shifting_wing.py`).

## Product requirements and provisional choices

Maintainer requirements (2026-12-09 local time): the hotel must actually be
procedural and effectively infinite within the machine's limits. It must
represent at least ten-digit room numbers; hundreds of digits are desirable.
Use arbitrary-precision integer addresses and test through 1,000 digits as
the implementation target. The solution must not add technical debt or a
special engine path; it must provide useful general foundations for
roguelike capabilities. Girdle must be independently reachable by knowledge
of his room number, without completing Hylbert's favor. Prefer a genuine
Gödel encoding for that address. The exact encoding and number are open.
The apartment/kitchen and infinite courtyard with orange trees are favored
directions; exact layout and story details are open. Do not invent new
mandatory quest dependencies or change other dimension canon.

The corridor grouping, numerical patterns, room templates and travel controls
below are proposed implementation defaults. Select reversible details without
asking for routine approval. Preserve the product requirements and existing
content. This plan selects the implementation, not an approval of every
suggested mathematical joke, encounter, art style or narrative detail.

## Starting content

At `1f32baefaba8`, the map generator
`game/ambition_map_assets/ambition_content/generators/math_town/make_specs.py`
contains the authored lobby, corridor, lift and Monty Hall ballroom. The
corridor has six numbered-door positions labelled from n; its east exit
returns to itself, and its west exit returns to the lobby. The lift loops
from the top to the bottom. The corridor also has the haunted spectral-wing
entrance, a service trolley and named guests (Paradox Barber, Joseph Furrier,
Python Goras). Most displayed guest doors are labels rather than actual
numbered destinations. Re-measure these facts at the map submodule's current
revision. Preserve the lobby, Hylbert, ballroom, spectral wing, named guests,
Gram Reaper content and intentional entrances. See [art and ambiance](art-and-ambiance.md)
and [inhabited world dialogue](inhabited-world-dialogue-pass.md).

## Actual topology and numbers

Use canonical positive integers for guest rooms and nonnegative indices for
corridor sections. For the initial six-door grouping, section c contains
rooms 6c+1 through 6c+6. A number n maps to section (n-1) div 6 and door
(n-1) mod 6. This calculation uses arbitrary-precision integer arithmetic,
never a floating-point coordinate or machine-sized room count. The engine
address stays opaque; example game-side addresses are `hotel/corridor/0`
and `hotel/guest/1729` (proposed syntax, not current content IDs).

- The lobby leads to section zero. Its west boundary returns to the lobby;
  a section greater than zero leads west to its predecessor. East leads to
  the successor, not a loop to the same logical room. Use aligned edge exits
  for continuous corridors, following the [level connections rule](../../concepts/level-connections.md).
- Each numbered guest door enters its actual room. The return arrives at
  the same door and section. Every section and room uses ordinary local
  spatial coordinates, regardless of address magnitude. Reserve separate
  landmarks or openings for existing special facilities instead of replacing
  one numbered room with an unrelated unreachable destination.
- Keep named residents at deliberate addresses/locations. Do not spawn a copy
  of each named NPC in every generated section. Preserve the authored
  spectral and ballroom routes. Ordinary guest content is a stable function
  of address and admitted seed, not visit count.
- Offer express travel via Hylbert's lift or reception: enter a complete
  decimal room number and arrive at its section with a usable route to the
  selected door. Do not traverse or generate intervening sections. Preserve
  the existing lift gag when practical. Every generated section must have a
  practical express return to the lobby (for example, a service lift); no
  player must walk back through an astronomical number of sections. Prefer
  the existing UI/input and travel operations. Keep controller,
  keyboard and touch paths usable; no debug-console-only travel feature.

Store the entire canonical number in address, save and travel state. Trim
leading zeros or reject them consistently before admission. Reject empty,
zero, negative, non-decimal and resource-exceeding inputs with a usable
message. Define an explicit safe input/work budget that supports at least
1,000 decimal digits, with no smaller integer ceiling hidden elsewhere.
Where a machine limit is reached, refuse the out-of-budget operation rather
than wrap, clamp, alias or panic. Do not treat 1,000 digits as the mathematical
limit of the hotel. Long room signs may use an abbreviation for legibility,
but a player must be able to inspect and enter the full number without
loss of digits, including on small viewports. Adjacent arithmetic at digit
boundaries must work and must not generate an invalid empty section.

## Room generation and the hotel experience

The first playable version needs only a few good templates, real doors and
persistent objects. Use existing art, templates and native room construction
before requesting new assets. Templates are authored in the normal content
source; the generator produces the same room IR as an authored room. Each
placement has a stable semantic key. Change template revision deliberately;
visit order and cache state cannot select layout, guest or loot.

Expand after the first path works: ordinary bedrooms, occupied and vacant
rooms, suites and apartments, service areas, haunted rooms and a small number
of mathematical puzzles. Select compatible furniture and layouts using
explicit sockets, clearance and traversal constraints when the actual
content needs them. Make functional bedrooms and living areas, not arbitrary
platform layouts. Provide reasons to explore without making every room a
combat encounter. Keep useful rewards bounded by game progression; infinite
rooms do not imply infinite rare rewards. Reuse existing actors, recipes,
props, dialogue and puzzle mechanisms. If a new mechanic is necessary, route
it to its native owner and coordinate with SEMANTIC-AUTHORABILITY.

The integer structure can select content as well as seed randomness. Early
candidates are powers of ten, squares, palindromes and Fibonacci numbers.
Prime-themed rooms are possible with a bounded and appropriately specified
primality test. No expensive factorization or unbounded search on address
entry. Do not require special categories for every number or treat a
probabilistic result as a mathematical proof. Ensure high addresses are as
valid as low ones and room selection does not depend on visiting previous
rooms. Test generated layouts for approach, landing and exits.

## Girdle and the courtyard

Make Girdle's address a deliberate override of the ordinary guest room
provider, with one authoritative definition. Pick an actual mathematical
encoding (for example, prime-power encoding of a specified token sequence),
record its convention, source expression and reproducible integer, and test
that the full address resolves to the override. Do not use an arbitrary
large decimal string and call it a Gödel number. Use a number within the
supported input budget; exact choice is a reversible content decision.

Give Girdle an apartment with a kitchen and access to a courtyard where
orange trees grow. For the initial infinite courtyard, a small authored
landing can connect to one repeatable, procedurally addressed courtyard
section with distinct neighbor addresses and a usable return route. Reuse
the same addressable-world mechanism; do not build a second chunk engine. Hylbert can give information about
the number after a favor (the haunted wing is a candidate, not a new required
quest). The engine and hotel UI must accept the number without a favor flag,
quest key or prior discovery. Keep the story's mathematical caveat: an
ontological result under its axioms does not identify the Creator or the FSM,
and does not construct a gate address. Preserve the established knowledge-based
progression in the maintainer's story notes. Do not block a valid sequence break.

Optional later mechanic: move existing occupants from n to n+1 or 2n when
new guests arrive, via a symbolic occupancy map rather than enumerating the
hotel. Keep guest identity distinct from room identity. Before selecting that
work, decide how fixed residents, moved possessions, saves and Girdle's
address clue behave. This mechanic is not a prerequisite for the initial
hotel or the seeded dungeon, and does not authorize a second persistence
system. Similarly, full roguelike progression, permadeath and a generic
dungeon-generation framework are not prerequisites.

## Product acceptance

Use the AW native acceptance and verify these paths in the actual Ambition
host (not only a resolver test or mocked UI):

1. Enter from Math Town and reach Hylbert, the ballroom and haunted wing by
   their intended routes. Walk through successive distinct numbered sections
   east and west. Enter doors on both sides of a section boundary and return
   to the correct door. Named residents and unique landmarks do not multiply.
2. Use the shipped express-travel interaction for ordinary and very large
   numbers (10, 100, 500 and 1,000 digits). Inspect the full address, enter
   its guest room, return, and test the error/limit path. Exercise actual
   native travel and current-version checkpoint restoration for a 1,000-digit
   address. No hidden finite room registry or full intervening traversal.
3. Revisit cold and warm rooms; verify the same furniture, occupants and
   placement identities. Change an ordinary durable object, leave and return;
   verify the native occurrence policy and no duplicated reward. Transfer an
   object to the authored lobby and restore with its home absent. Verify a
   long no-change traversal does not accumulate room definitions or unnecessary
   durable records (use the architecture owner's bounded-work witness).
4. Build out a small, coherent range of bedroom/suite/service templates and
   guest variations using existing reusable content. Playtest normal paths,
   two-way access and landing clearance. Include one mathematical pattern
   and the deliberate Girdle override. Reach Girdle by entering the full number
   on a run that has not completed Hylbert's favor. Verify the apartment,
   courtyard access, and travel between distinct courtyard sections with a
   usable return route. Record asset or platform limits honestly.
5. Demonstrate the second playable seeded dungeon customer from AW7. It may
   be an optional Ambition area or a small existing-host demo, chosen by
   implementation evidence. Do not add a duplicate host or demand final
   roguelike art, progression or balance before completing the hotel.

The baseline product is complete when these witnesses and the architecture
acceptance pass, with scope and any unrun platform gates recorded. Further
hotel variety, mathematical puzzles and symbolic guest reassignment are
follow-up product work, not reasons to keep the foundational migration open.
