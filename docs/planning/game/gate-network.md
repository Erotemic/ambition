# The gate network

The terminal reads names and order from `dimensions` in `gate_network.ron`.
Administration comes first. History is in Development, after Boss. Sandbox
comes last. LATENT and CELLS both go to Automaton.

**State:** built core. The interdimensional gate system and authored destinations are built and
tested. The [Act Zero encounter](act-zero.md#7-fight-the-bear-together-and-break-the-dial-on-screen)
has impact damage, allies and a freight route. Review the timing and the
[dial presentation](#dial-and-address-presentation). Keep dialing and crossing separate.
Rules for the engine: `ambition_platformer2d_world::rooms::gate_network`.
Ambition's catalog: `game/ambition_content/assets/data/gate_network.ron`.

## What a gate is

A gate is a **ring**: a loading zone that a live **link** opens. A traveller
uses the ring's **terminal** (a `Switch` with action `GateTerminal`), dials an
**address**, and walks into the ring when it is open. The ordinary room
transition (`detect_room_transition_system`, its passage, the confirmed
lifecycle commit, readiness and rollback) takes the traveller to the far
ring's zone. A dial never moves a body.

## The rules

1. **One catalog.** Addresses, facilities and rings are authored in one
   typed file (schema `gate_network`, world capability). The pack refuses a
   catalog with a duplicate address or ring, an address with a letter on no
   chevron, an unknown facility or posted address, or an empty reason
   (`gate_network_problems`).
   `gate_network_ring_zones` (LDtk validator) and the content tests hold each
   ring to the world files.
2. **The inscription** is the ring's fifteen chevrons, ΛΕΓΑΛΛΥ ΔΙΣΤΙΝΧΤ,
   written as the letters `LEGALLYDISTINCT`. Each chevron is its own glyph
   (a repeated Λ, Ι or Τ wears a small ring). An address is a sequence of
   chevrons (a chevron may repeat). The catalog names it by a word, which
   spells into chevrons by the inscription's rule: the k-th use of a letter
   takes the k-th chevron of it, round again past the last
   (`GateNetworkCatalog::spell`; LEGAL is Λ Ε Γ Α Λ₂). A dial must enter
   exactly those chevrons (Jon, 2026-10-24): Λ Ε Γ Α Λ is no address.
   **An address has at most 16 chevrons, each used at most 4 times**
   (`MAX_ADDRESS_LEN`, `MAX_CHEVRON_USES`), so a ring can show it whole:
   each plaque has a 4x4 position grid, row k the chevron's k-th use, its
   columns that use's place in 4 bits, most significant first
   (`position_grid`). The lit ring spells the address, its order too. The
   pack refuses a longer address; a dial of one is refused `illegal`; the
   terminal enters no fifth use and no seventeenth chevron.
3. **An address reaches one ring, and every ring has one and a terminal**
   (Jon, 2026-10-24: "every gate placed needs an address and a gate interface
   so it can always be used"). An important ring's address is a word; any
   other ring's is random glyphs (`glyphs`), with its name as its label. A
   **hidden** address is in no directory, and a dial reaches it the same way.
4. **Any valid address can always be dialed.** Knowledge never changes what a
   dial does. It changes only what a terminal lists.
5. **The dial decision** (`resolve_dial`) checks, in this order: the address
   is not empty and each chevron is on the ring; the dialing ring works; a
   ring answers; that ring is not in the dialing ring's facility; the far
   ring works and its room is in the world; the far ring is not in another
   link. Each refusal has its own kind and message: `empty`, `illegal`,
   `unknown`, `same_facility`, `offline`, `busy`. The source can require a credential and the destination can
   refuse calls. A personal pass on either ring requires the named character
   and the pass item. The control applies to a new dial only. It does
   not change a link that is open or grant authority at another ring.
6. **Same facility, same dimension.** Two rings in one facility never dial
   each other: that is a walk. Two facilities in one dimension can: the
   Science dimension's gravity trail (`ASCENT`) and its orbital station
   (`GALACTIC`) are far apart, and each dials the other.
7. **Status is deterministic.** A ring is `Online`, `Offline(reason)`,
   `PoweredBy { switch }` (offline until the save switch is on),
   `BusyWhile { flag }`, or `DialsOnlyWhile { flag, zone }` (while the flag
   is set, a dial from the ring reaches only the ring at `zone`; dialed from
   another ring, it works). Hobford's ring has the last: the bear smashes its
   dial as the cartographers leave, and it keeps only the freight route's
   address, SIDING. A ring can also have a `busy` period. From `from_flag`
   until `until_flag`, neither end can dial through that ring. A change in
   status closes open or queued connections that the new status forbids.
   Only the original dialing end must obey a dial restriction. Live links
   make a ring busy for another link.
8. **A connection works both ways.** Both rings open, and either one reaches
   the other without another dial. Each end shows its own destination colour
   and address. A traveller does not close the connection. It closes after
   `idle_timeout_secs` without use (30 simulation seconds by default). A passage
   or pending crossing keeps it open. Use from either end restarts the shared
   timer. A hangup from either terminal closes both ends; a redial replaces the
   whole connection. Leaving the terminal panel keeps the connection open.
9. **Every terminal away from home posts a way home** (`posted`). Every
   terminal posts `LEGAL`, the Gate Authority capital's public ring, and the
   capital's terminal posts `TESTING`, the sandbox hub ([Q185](../maintainer-decisions.md),
   2026-11-26): home is at most two dials from anywhere. The Known view
   always lists a posted address, so no destination needs a known address
   to leave.
10. **Knowledge** is the save flag `gate.known.<ADDRESS>`. A dial that answers
    sets it; a sign, a person or a document sets it with Yarn
    `<<command "world.set_flag" "gate.known.TANGENT" true>>`. The catalog's
    `start_known` decides what a traveller knows before learning anything:
    `All` (every address, hidden ones too) or `Discovered` (only what was
    learned). **Development uses `All`** (Jon, 2026-10-24: development starts
    with everything unlocked). To release with discovery, write
    `start_known: Discovered` in `gate_network.ron`; nothing else changes.

The connection lifetime guards are
`a_connection_routes_both_ways_and_counts_idle_time_after_use`,
`an_active_crossing_holds_the_connection_and_either_terminal_can_close_it`, and
`a_second_participant_can_follow_the_connection_and_return_without_a_dial`.
Travel intents retain the source zone while a crossing is pending. Schema 415
includes that field and both connection endpoints.

## State and ownership

| what | where | kind |
| --- | --- | --- |
| the catalog | `GateNetworkCatalog` resource, lowered from the pack's `gate_network` | authored; reload replaces it |
| the inscription and address words | `GateWordsResource` (`ambition_content::gate_network`) | authored; lowered beside the catalog |
| terminal use and reports | `GateNetworkState` (`resource.gate_network_state`) | rollback state, keyed by `LiveBodyId` |
| links and recent addresses | `GateNetworkState` | rollback state; one connection keyed by its dialing endpoint; recent addresses shared |
| a terminal's dial, hangup, close | `GateTerminalIntent` host intent | stamped tick, released into the sim |
| what the player knows | save flags `gate.known.*` | persisted |
| the panel's focus, entered chevrons, pointer, list cursor | `TerminalUi` | host presentation |
| the chevrons being entered, lit on the ring | `GateDialPreview` | host presentation |
| a ring's portal phase | `GatePortalPhases`, commanded by `GatePortalCommand::Dialed` | rollback state |

The simulation step is `run_gate_network` (Progression, `WorldSync`, after
the switch drain, before the portal tick). The terminal panel
(`presentation::gate_terminal`) opens a directory of dimensions. Each row
shows the number of listed gates in that dimension. Select a dimension,
then select a gate to dial it. Back returns to the dimension list and
restores its cursor and scroll position. Recent addresses have a separate
page. Knowledge and posted addresses still control what the directory
lists. Local portal arches keep a direct list of their destinations.

The **Dial an address** row opens a **dial wheel**: the ring's chevrons
laid out as on the ring (the first at the lower left, Δ at the top), a big
solid Δ in the bottom slice that engages a dial, the address entered in the
middle. A gamepad points its
stick at a chevron and presses to enter it; the arrow keys and d-pad step
round the wheel (up: the top, down: the Δ); a mouse or a finger hovers and
presses. There is no typing: only the wheel tells Λ from Λ₂. Back takes the
last chevron back, then returns to the directory; the page buttons swap
between the wheel and directory. The panel
claims the seat's input (`gate_terminal`, between dialogue and inventory)
while a terminal is open; the pause menu outranks it. The chevrons entered
light on the ring as they are entered, and a sending ring keeps its link's
chevrons lit (`gate_portal_visuals::sync_ring_lit_glyphs`, the `lit` row of
`interdimensional_gate_glyphs`), with each one's position grid (its `bit`
and `used` rows: a set bit bright, a used row's clear bit dim). Each wheel
plaque draws the same grid. A ring is 288 x 288 world units (2026-10-24, so
the grids read; its sheets are 384 px frames over 192 design units).

The triangle is the standard gate. Its glyphs run along the sides with
Δ at the apex. The two older designs use a round dial. The bronze arch
has a glyph sheet. The steel ring turns its band during charge and shows
the address on the terminal. Select the shape with `gates.ring(..., shape=)`.

## Dial and address presentation

The dial reads the local portal's ring prop. The pointer and stick
use the same key positions. The trailhead and the rookery both use a triangle.
The local mossy arches keep their own shape.

Put a gate name in guillemets in speech or a choice. For example,
write `«Halfway Siding»`. Use the exact name from `gate_network.ron`.
The dialogue box and history read the address from that entry.
The symbol names in the same file describe the dial keys.

Keep these checks for changes to the ring art or the controls.
Lay out a triangle for a triangular gate and a circle for a round gate.
Use the ring art's plaque order, orientation and glyphs. Share placement
data between drawing, pointer hit areas, touch and controller focus.
Keep the engage control distinct from the address keys. Check all fifteen
positions, repeated letters with marks, selection, correction and the
corresponding lights on both physical rings.

Use the catalog's ordered chevron IDs for every displayed address.
Keep word codes such as `LEGAL` and `SIDING` in authoring and diagnostics.
A character can say “the Concourse” or “Halfway Siding” and show the
actual symbol sequence. A player must be able to copy the shapes in order
without reading a hidden word. Preserve marks and repeats. Provide an
accessible description of the symbols and their positions.

Start with Alice and Bob in `intro.yarn`. Show the intended destination
before the fall and the surviving freight address after it. Use one
address display in speech, overheard lines, history, player choices,
the directory and the dial. Check other gate speakers, including Augusta,
Ottilie and the Kernel Guide. Keep secret entries out of public lists.
Do not add a second spelling table.

Start without the code. Read the address in conversation, close it,
retrieve it in history and dial from the symbols alone. Repeat at the
round gate with a valid route. Check a wrong repeated glyph, cancel,
retry, reload, narrow text areas and the damaged terminal. Keep existing
authorization and dialing rules.

## The address table

New game = a fresh save; with `start_known: All` every address is listed
from the start.

| address | ring (zone) | arrival room | local routes from the arrival | reachable from a new game |
| --- | --- | --- | --- | --- |
| `TESTING` | `hub_public_gate_zone` | `central_hub_complex` | the hub's local doors, the basement, the developer wing | yes (home; posted on the capital's terminal) |
| `TANGENT` | `math_gate_return_zone` | `math_gate_hall` | east along the floor to `math_town_street`, its cafe, surveyors' office, observatory | yes |
| `GENESIS` | `primeval_trailhead_gate` | `primeval_trailhead` | the trail east to the tyrant's hall | yes |
| `CITADEL` | `evil_gate_return_zone` | `evil_gate_forest` | the road to Castle Godwin's gatehouse | yes |
| `ASCENT` | `orchard_gate` | `gnu_ton_orchard` | the gravity trail toward GNU-ton, the spoke to the station | yes |
| `GALACTIC` | `orbital_station_gate_arrival` | `orbital_station_gate_dock` | the station's decks | yes |
| `SAILING` | `pirate_port_gate_arrival` | `pirate_port_gate_plaza` | the port's docks and the cove | yes |
| `SILENT` | `ninja_village_gate_arrival` | `ninja_village_gate_shrine` | the village, the forest, the dojo | yes |
| `ALDENTE` | `noodle_village_gate` | `noodle_village_square` | Brothlehem's market, the Pilgrims' Way up to the Noodly Temple, the road east to Mount Fizzuvius | yes |
| `DESTINY` | `magical_gate_zone` | `magical_gate_garden` | east to Starlight Square, down its well to the Starless Hollow, out along the Dune Road | yes |
| `STALE` | `museum_old_gate_zone` | `museum_old_gates` | steel ring, east to the Recovery Lounge | Scout with the museum pass |
| `GILT` | `museum_bronze_gate_zone` | `museum_old_gates` | bronze arch, same gallery | Scout with the museum pass |
| `EASEL` | `art_plaza_gate` | `art_painters_plaza` | east to the Sculpture Garden, west to the Story Stacks, the lift up to the Sketchbook Cliffs (the Amphitheatre west of them, the Resonant Reach east), down to the Inkfall Caverns and on to the Workshop Deeps | yes |
| `DYNASTIC` | `history_cradle_gate` | `history_cradle` | the grid of history: east through the ages, ladders between the regions, from the Cradle out of Africa to every land mass | yes |
| `ANTILLES` | `history_ayiti_gate` | `history_haitian_revolution` | west to the Taino islands and the Americas floor; the far end of the Door of No Return, which goes one way, from the fort on the Gold Coast | yes |
| `SENTINEL` | `military_gate_zone` | `military_gate_annex` | back through the General's tower | yes; on foot, the checkpoint wants the clearance or the crawlway |
| `NEST` (hidden) | `primeval_rookery_gate` | `primeval_rookery` | down the trail to the trailhead ring | yes |
| `TESLA` (hidden) | `trail_survey_gate` | `gnu_ton_works_approach` | the tower top by GNU-ton's door; the lift down to the spoke | yes |
| `LEGACY` (hidden) | `boss_lobby_gate` | `boss_lobby` | the stage door to the final boss ([final-boss](final-boss.md)); the green room's door home to the lobby | yes |
| `LEADENSADDLE` | `frontier_pad_gate` | `frontier_landing_pad` | east into Dry Dock, up through the refinery to Marshal Gallus's corral ([leadensaddle](leadensaddle.md)) | yes |
| `SIDING` | `frontier_siding_gate` | `frontier_siding_station` | Halfway Siding's street, the inn, the trestle (down onto the Number 9 freight), on to Clinker Flats and the rail line east to Pad Three ([first slice](techno-western-frontier-first-slice.md)) | yes |
| `SIDELINE` | `frontier_capital_gate` | `frontier_capital_civic` | Civic Concourse in the Western capital, with stairs to the heights. ([Iron Road](world-composition.md#western-capital)) | yes |
| `DEALINGS` | `business_plaza_gate` | `business_founders_plaza` | Capital: Founders' Plaza, Records & Processing east of it, the Business College by a door ([business dimension](business-dimension.md)) | yes |
| `LATENT` | `neural_callosum_gate` | `neural_callosum` | the Callosum: the Neural Cathedral west, the Weights east and the Echo Chamber in it ([Automaton](automaton-dimension.md#the-mind)) | yes |
| `LEGAL` | `authority_concourse_gate` | `authority_concourse` | the Gate Authority's capital: the Concourse and the baggage hall under it, Authority Plaza east, the Manifest Office by a door ([central hub](administration-dimension.md)) | yes |
| `INSTALLING` | `unfinished_staging_gate` | `unfinished_staging` | the Staging Area, the Site Office by a door, the Draft east over the void ([unfinished dimension](unfinished-dimension.md)) | yes |
| `CELLS` | `automaton_works_gate` | `automaton_works` | the Works, the Tape Room by a door, the Life field east ([automaton dimension](automaton-dimension.md)) | yes |
| glyphs | `math_gate_home_zone` | `gate_stack_lower` (Ring 7) | the gate stack | when its breaker is on; `LEGAL` and `TANGENT` are posted on it |
| glyphs | `intro_portal_zone` | `gate_stack_lower` (Ring 1, the intro's gate) | the gate stack; its door to the hub | when its power switch is on; `LEGAL` is posted on it |

## The hub

The central hub's main floor has one public gate (ring, dialer, power
cabinet, traffic board, bags for organic travellers) east of the start. The
door to the gate stack stands on the middle platform by the start, paired
with the stack's door to the hub (`gate_stack_to_hub`). The gate stack
(`home_gate_stack`, its own facility, so the public gate dials it) holds
Ring 1 (the intro's gate) and Ring 7, each with its power switch and its
terminal. The halls of bosses, characters and biomes have their doors on
the main floor (Jon put them back); the doors to test rooms and the old doors
to other dimensions are in the **developer wing** (`central_hub_dev_wing`), a
level of the same room east of the main floor, through the old east exit.
`specs/gate_network/make_gates.py` made all of this; it makes the wing and
the annex once and never replaces them.

## The military gate

**Location (2026-12-14):** the Iron Bastion (`military_tower`) and its
annex stand in the Gate Authority dimension (`authority.ldtk`). The tower's
door opens on Authority Plaza (`plaza_tower_door`, the Bastion's arched
door); the annex is still off its ground floor. SENTINEL, the clearance flag
and the maintenance crawlway are unchanged. `make_gates.py` writes the annex
into `authority.ldtk`.

The annex (`military_gate_annex`, its own facility) opens off the ground floor
of the General's tower (`military_tower`). Its ring answers `SENTINEL`. No
faction refuses a dial, so any ring dials `SENTINEL` and `TESLA` (Jon,
2026-10-24); what the military guards is the annex itself, on foot.

- **Later, by permission.** The save flag `gate.clearance.military` opens the
  annex's checkpoint (a `LockWall`, `gated_by: world.flag_set
  gate.clearance.military`). The General gives it once Castle Godwin's dog is
  down (`boss_cleared("castle_godwin.wolfenstein")`, `factions.yarn`).
- **Early, by one fair trick.** The checkpoint stops 32 px above the floor:
  the maintenance crawlway. A standing robot (48) does not fit; a crouching
  one (24) walks under. The wall is 64 thick and reaches the ceiling, so no
  blink or flight crosses it. The General's line names the crawlway.

## Knowledge sources

The Kernel Guide (`hub_guide`, the public gate's question) teaches TANGENT,
GENESIS and CITADEL; the gate janitor of the gate stack teaches TANGENT; the
General teaches SENTINEL with the clearance. A content test holds every
address a dialogue teaches to the catalog.

## Startup rendering

Jon reports wormhole flicker on desktop and Steam Deck. Warmed High and Ultra
captures show one opening flare, then continuous steady rendering. Cold startup
remains unverified. Capture the first incorrect frame before changing the art
or shader. GATE-STARTUP-FLICKER
owns this issue.

**A tier landing broke the loop (fixed 2026-11-11).** At startup the art
arrives a tier at a time, and each landing rebinds every prop's sprite
(`refresh_prop_sprites_on_game_assets_change`) with a new animator. The
membrane's and ring's systems were not ordered against that rebind, so on the
landing frame the membrane drew the new bundle's idle cell, and the next frame
started its stable loop again from frame 0. Measured with a temporary probe
(the robot sheet as a membrane, phase `On`, a Half then a Full realization):
before, the landing frame drew cell 0 (Idle) where the loop was at cell 14,
then the loop restarted at frame 0; after, the landing frame drew frame 7
(cell 15), the loop's next. The rebind now keeps the animator's cursor
(`CharacterAnimator::continued_on`) and the gate's systems run after it. This
is one wrong frame per landing, so it is a candidate for the reported flicker,
not a proof: a cold-start capture on the Deck is still owed.

**Desktop cold start captured 2026-12-14.** `capture_scene central_hub_complex
1440,832 cold.png 640x360 --warmup 0 --frames 150 --stride 1 --dial-gate
hub_public_gate_zone:LEGAL@1` films the hub's gate from the first frame,
dialed on tick 1, so it opens while the art tiers land. Measured over the
portal's opening (mean and frame-to-frame change):
- Frames 0–2 are black (nothing drawn yet).
- Frame 3 draws the room before its full tier: no purple wash, and a red
  placeholder where the gate terminal stands. The full tier lands by frame 6.
- The opening flare is frames 3–10 (mean 134–153), and the wormhole settles
  by frame 11.
- From frame 11 to 149 the membrane loops with a 13-frame period (mean
  97–101). No frame differs from both of its neighbours by more than they
  differ from each other: there is no dropped or wrong frame.
Without the dial the hub's gate stays idle and its portal image is never
drawn, so a startup flicker in the hub is the room's tier landing, not the
wormhole. This is the offscreen production renderer on this VM, stepped one
simulation frame per shot. It is not a real-time display, and the shader
layer it draws is the one the desktop uses. The Steam Deck capture is
still owed.

## Engine and game parts (planned 2026-11-26)

Jon (2026-11-26): the gate network's Ambition details belong to the game,
not the engine, and the games are to move to their own repository so the
engine's is dedicated. The tier rule is already stated
([architecture](../engine/architecture.md#converged-shape): engine crates in
`crates/`, named games in `game/`), and an author outside the engine
repository is the [project road](../engine/extension-model.md).
Shared conventions sit between the two as opinions (`opinions/`, as the
input bindings did on 2026-11-24). About 2 400 lines of gate code live in
engine crates today (`ambition_platformer2d_world::rooms::{gate_network,
gate_portal}`, `ambition_platformer2d_session::rooms::gate_network`, and the
terminal and ring visuals in `ambition_render`). They are two things:

| Part | What it is | Where it belongs |
| --- | --- | --- |
| A dialed passage | Endpoints in rooms, each with a key; a dial that finds the endpoint or refuses (none answers, down, busy, same site); one link joining two endpoints, its idle timeout and hangup; the phases a passage opens, holds and closes through (`GatePortalPhases`); rollback, room retraction and the navigator's route through a link | engine: a generic "linked passages" capability another game can use with any key |
| Ambition's gates | Addresses as words over the ring's inscription (the k-th use of a letter is its k-th chevron, `position_grid`), the fifteen-chevron limit, posted addresses and `gate.known.*` knowledge, facilities and dimensions as a directory, the terminal panel and its words, `LEGAL` and the Gate Authority | game (`game/`, the gate catalog's own crate or `ambition_content`), with the terminal's UI conventions as an opinion if a second game wants them |

The cut: the engine keeps endpoint keys opaque (an address is a key the game
supplies and compares), the dial reasons generic, and the panel out. The
game supplies the spelling, the directory and the terminal. Witness: the
same engine capability serves a fixture game that dials numbered endpoints
with no inscription, and Ambition's gate tests pass unchanged. Queue:
GATE-SPLIT. Changing the addresses (GATE-LEGAL) touched only game data.

*Slice 1 (2026-11-27).* The spelling is the game's: `position_grid`, the
limits and `address_fits` live in `ambition_content::gate_inscription`, and
the content plugin installs them as the engine's `GateAddressRule`, which
the dial asks before it looks an address up (`DialRefusal::Malformed`;
Ambition words it with its limits). The engine's catalog check no longer
knows the limits; `every_shipped_address_keeps_the_inscription` checks
Ambition's rings. What a ring lights is the game's too: the terminal
presentation turns the address being entered (`GateDialPreview`, moved to
content) or sent into `GateRingOverlays`, and the engine draws each
overlay's row and place of the ring's glyph sheet.

*Slice 2 (2026-11-27).* Knowledge is the game's. The engine's dial writes
no save: it reports `GateAddressLearned { ring }` when a ring answers or a
portal's terminal is opened at it, and Ambition's
`remember_learned_addresses` (in the same tick, after the dial) sets
`gate.known.<ADDRESS>`. The flag's spelling and `knows` (what a terminal
lists) are `ambition_content::gate_network`'s.

*Slice 3 (2026-11-27).* What a terminal lists is Ambition's own file:
`data/gate_directory.ron` (schema `gate_directory`,
`ambition_content_schemas::gate_directory`) holds `start_known` and each
ring's `posted` addresses by zone; the engine's catalog no longer has either.
A content reload restates it. `the_directory_posts_only_addresses_of_the_network`
checks the file against the network, which the engine's per-file check could
not.

*Slice 4 (2026-11-27).* The words are the game's. The engine's
`GateNetworkCatalog` is a number of chevrons and rings whose `address` is
their chevrons (no inscription, no word, no `spell`), built in code by the
game, and the engine registers no `gate_network` schema. Ambition's file
(schema `gate_network`, `ambition_content_schemas::gate_network`, its own
capability) keeps the inscription and the word or glyph addresses; its
lowering spells each word into chevrons and keeps the words apart
(`GateWords`, the `GateWordsResource`): what a terminal shows, the ring a
word names, and the `gate.known.*` key. The engine's own tests now dial a
fixture network of numbered endpoints with no inscription.

*Slice 5 (2026-11-27).* The refusal words are the game's: the engine's
`DialRefusal` has a `kind` and its payload, no `message`; Ambition's
`gate_inscription::refusal_words` words every kind. The network's checksum
folds each refusal's payload, not its words.

*Slice 6 (2026-11-27).* The engine speaks of symbols and worlds: its
address is a sequence of `GateSymbol` (`symbols` on the catalog,
`DialRefusal::NoSuchSymbol`), a facility is in a `world`, and a portal
refuses `OtherWorld`. Chevrons and dimensions are Ambition's words: its file
keeps `dimension` (`AuthoredGateFacility`, lowered to the engine's `world`)
and its code calls a symbol a `Chevron` (the alias in
`ambition_content_schemas::gate_network`). No engine crate names an
inscription, a chevron, a dimension directory or an Ambition address; the
engine's own tests dial a fixture of numbered endpoints; the terminal's
simulation (a press opens it, a request dials, a close leaves) stays the
engine's, and its panel is the game's. GATE-SPLIT is done.

## Future expansion

- Several public gates in one hub (the rules hold already: one facility).
- More knowledge sources: signs and documents that set `gate.known.*` (the
  addresses on the away terminals are posted already), and the news board.
- A guard at the checkpoint (no fitting NPC character yet; the sign and the
  General carry it now).
- More bands (freight), tolls, schedules of outages from authored time.
- Rings in the other 8 of the 17 dimensions.
