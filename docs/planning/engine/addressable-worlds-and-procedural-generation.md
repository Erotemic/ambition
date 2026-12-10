# Addressable worlds and procedural generation

**State:** complete (2026-12-10), with a closure follow-up on travel
authority ([below](#closure-follow-up-travel-authority-2026-12-10)). AW0–AW8 landed with Hylbert's Hotel as
the first customer and the shifting wing as the second; the receipts below
record the checks and the gates not run. The queue row ADDRESSABLE-WORLDS
is retired; this page keeps the design and its history. The [hotel](../game/hylberts-hotel.md) owns
product details and provides the entry point for a hotel task.
**Initial source:** `1f32baefaba8` (2026-12-10 UTC). The observations below
are static source findings, not build, runtime or timing results. Re-measure
on the assigned checkout before edits.

## Goal and scope

A world need not be finite, and its complete topology need not be known at
session admission. Resolve a logical room address into an immutable room
definition and its outgoing connections. Construct, publish, transfer,
retire and restore that room through the existing native operations.
Authored worlds and generated worlds use one path. A finite explicit graph
remains a valid world definition, but not a requirement for every world.

The hotel requires direct access to positive integer room addresses with
hundreds of digits, bounded materialization, and ordinary persistent object
behavior. A second customer is a small seeded playable dungeon with a
planned finite topology. Together they test implicit and explicit generation.
The engine does not need to know what a hotel or a roguelike is.

Engine responsibilities are address resolution, definition lifetime,
construction, transitions, residency, persistence and exact content admission.
Game providers own topology, numerical addressing, generation rules, seed
selection, encounter and reward policy, run progression and death rules.
Extract small general utilities (stable seed derivation, template operations,
weighted selection) only when an actual consumer needs them. Do not select
an additional scripting backend, a generic constraint solver, a new editor,
a universal procedural grammar, or a new crate without evidence. A roguelike
run policy is not a native simulation policy.

## Existing contracts and first inspection points

Keep the [architecture owner](architecture.md),
[construction](construction-and-reconstitution.md),
[immutable content](immutable-content-and-transactional-construction.md),
[room transitions](room-transition-loading.md),
[checkpoint restoration](checkpoint-restoration-protocol.md),
[residency](open-world-runtime-and-residency.md),
[provenance](instance-lifetime-provenance-and-persistence.md),
[readiness](readiness-driven-room-transitions.md) and
[peer room commits](peer-room-commit-protocol.md) contracts. These plans own
their domains; this plan selects only the necessary generalization.
Preserve [ADR 0021](../../adr/0021-authoring-backend-agnostic-world-ir.md),
[ADR 0026](../../adr/0026-immutable-prepared-content-and-exact-session-identity.md),
[ADR 0030](../../adr/0030-spawn-provenance-is-data.md),
[ADR 0039](../../adr/0039-evidence-based-crate-boundaries.md), and
[ADR 0040](../../adr/0040-correctness-by-construction-and-permissive-composition.md).

| Source entry point at the initial revision | Question for AW0 |
| --- | --- |
| `crates/ambition_platformer2d_world/src/rooms/room_graph.rs` | `RoomSet` owns shared finite rooms, a graph, initial selections and the live-instance mint; `LiveRoomDefinition` is an index. Which readers require a finite catalog, and which need only a definition? |
| `crates/ambition_platformer2d_session/src/lifecycle_commit.rs` | `RoomTransitionIntent` names a target string, but ordinary `RoomArrival` positions can depend on destination geometry. Where can destination anchors become prepared facts without changing the commit contract? |
| `crates/ambition_platformer2d_publication/src/construction/mod.rs` | `OccurrenceContinuity` takes a slice of every room; the foreign-placement reconstruction loop searches it for records. How can construction resolve only the explicit origins it requires? |
| `crates/ambition_platformer2d_provider/src/world_identity.rs` | The current fingerprint enumerates rooms, canonical links and the LDtk runtime index. How can finite admitted inputs define an implicit graph with exact identity? |

Use the current source and generated task index to find all consumers,
including codecs, replay hashes, scripts, debug UI, navigation, preparation,
asset demand, hot reload, authored link validation and checkpoint restoration.
Do not treat this table as a complete census or a prescribed API. Record the
actual owner and a baseline witness for each affected contract.

## Target contracts

### Address, definition, and instance

The logical address names a room within an admitted world/run namespace. It
is stable, comparable, serializable and opaque to the engine. Preserve the
existing authored string identity where it already serves this purpose.
Hotel integer arithmetic belongs to the game. No floating-point conversion,
fixed-width truncation or hash-only address can define hotel identity.
Canonicalize before admission. Reject unsupported input without side effects.

A resolved definition includes the address, immutable room IR and outgoing
link/arrival information. Its revision identifies the exact admitted inputs.
A live instance has its own identity and retirement lifetime. Two live roots
can instantiate the same definition, or different definitions. Neither live
roots nor rollback frames may depend on a slot that a cache can reuse.
Use ownership of immutable definitions (for example, shared Rust values) or
an equivalent revision-bound reference; retain exact versions while needed.
Keep the existing authoritative instance mint and snapshot semantics.

### One room source and one construction path

The operation is conceptually `resolve(address) -> definition or refusal`.
An authored catalog implements the same contract as a generated region. A
room's outgoing links can be obtained without constructing its neighbors.
A finite catalog can keep local indices and efficient enumeration internally.
Any caller that really needs a complete finite graph must express that
requirement and handle its absence. Do not turn absence into an empty graph.
Use explicit work/visit limits for searches of an implicit graph; preserve
existing bounded navigation behavior and local navigation within rooms.

A provider owns a nonoverlapping address domain, or a defined override rule
within that domain. Resolve collisions at admission, not by registration
order. Static and generated outputs must use the same `RoomSpec`/world IR,
recipe admission and publication; no generated-room ECS spawn path. Prefer
ordinary Rust/data composition over a general provider registry until actual
consumers require one. Preserve the [level-data ownership rule](../queue.md#level-truth--authored-level-data-in-the-map-submodule-one-owner-per-room).
An authored template is not a second authoritative definition of each
materialized room. Do not write generated rooms back to an LDtk project.

A travel request names a destination and its arrival intent (for example, an
entry zone). Resolve geometry and required dependencies during preparation,
then publish the exact prepared facts through the existing lifecycle cut.
Preserve native point, pose and near-body arrivals where they are required.
Preserve source, body/custody cohort, readiness, succession, cancellation and
peer authorization semantics. A refused or stale destination must not retire
the source, move the cohort, consume a reward or expose a partial result.
Use the same path for eager/headless, ordinary travel, restore and applicable
rollback-host consumers. Do not add a hotel-specific teleport or new commit
protocol. Generation must not execute in a per-tick hot path or depend on
presentation readiness to decide the authoritative result.

### Deterministic definitions and exact identity

Treat generation as a pure function of the admitted source definition,
configuration, world/run seed and canonical address. No global RNG, entity
allocation, wall clock, traversal order, cache state or thread order selects
the result. Derive independent random streams from a specified stable hash
and PRNG with unambiguous input encoding and domain separation. Pin test
vectors and stable output ordering. Keep floats and platform-dependent
operations out of choices that must match across supported targets. A hash
used to select content is not logical room or occurrence identity.

Fingerprint the finite inputs to a generated world: provider/generator
implementation identity, canonical configuration, seed, exact template and
content dependencies, and schema/algorithm revisions as appropriate. Retain
all current finite-source fingerprint obligations. A revision label alone
is not proof that two executables use the same generator. Integrate with the
existing content/session admission and prepared-plan identity. No enumeration
of all possible rooms. A prepared plan pins its resolved inputs through
commit/replay; reject stale results under existing reload/restore rules.
Do not put cache hits, eviction order or pointer identity into authoritative
hashes. Do not claim network/profile support from a headless test alone.

### Persistence and bounded work

Use existing domain occurrence authority and explicit spawn provenance. A
procedural placement has stable semantic identity and an explicit source
address and placement key (or an admitted native recipe when appropriate).
Never parse `SimId` or use a truncated address hash to recover provenance.
Use a finite origin index for authored placements if necessary. Reconstruction
asks for origins named by the existing ledger, not a world-wide enumeration.
Preserve the disjoint authored/provider and dynamically minted reconstruction
populations and the rules for custody, disposition and live captures. Do
not create a second save ledger or change the policy for item ownership.

Separate disposable materialized definitions/plans from live roots, pending
transactions, replay-retained versions and durable changes. Bound retained
derived data, including per-address metadata, prefetch work and caches. Pin
only the definitions needed by admitted consumers. A visit with no durable
change does not require a permanent definition or visit record. An intentionally
recorded discovery or changed occurrence may consume durable storage. Do not
promise constant space for an unbounded number of actual changes. Account for
address byte length, live count and history when measuring bounds. Prefer no
cache over an unbounded cache; add reuse where a measurement warrants it.

Support current-version save/load, direct restore of an address that is not
yet materialized in the new process, and exact same-session replay. The queue's 2027 deferral of cross-version
saved-content compatibility remains in force. Do not silently restore an
old placement into a different definition; use the existing incompatibility
or explicit migration boundary. Run namespaces must prevent two runs of a
seeded dungeon from sharing durable occurrence state by accident.

### Validation and authoring

Validate finite templates, dependencies and generator configuration during
normal authoring/preparation. Use construction-by-contract and cheap local
checks of requested rooms/anchors. Distinguish an unresolvable room from a
nonfatal authoring diagnostic. Do not validate an entire generated universe,
re-run unchanged content validation at player startup, or add a second
validator. See [prevalidated content](prevalidated-content-artifacts.md) and
[reusable authored composition](reusable-authored-world-composition.md).
Keep [first-class procedural game authoring](first-class-procedural-game-authoring.md)
for gameplay composition; it is not an instruction to add script execution
to the room resolver. Game content should express changes through existing
prepared data and native operations where available.

## Parallel execution and integration boundary

The maintainer selected this task for a second agent on a different machine.
[SEMANTIC-AUTHORABILITY](semantic-authorability.md) is independently selected;
it is not a prerequisite and this campaign is not a replacement for it.
The [queue](../queue.md) remains the only selection ledger. Keep its other
product priorities unchanged for other agents.

| Boundary | Assignment |
| --- | --- |
| Logical room identity, address resolver, room graph, generated definition lifetime | ADDRESSABLE-WORLDS owns the necessary migration. |
| Room construction/transition/prefetch/restore | ADDRESSABLE-WORLDS owns the destination-resolution changes only. Existing domain operations and authorization remain authoritative. |
| Persistent placement origin lookup, A7 custody | ADDRESSABLE-WORLDS owns removal of finite-world lookup. [A7](../queue.md#a7--make-item-occurrence-authority-explicit-where-it-carries-a-real-invariant) and [item continuity](item-recipes-and-live-continuity.md) own inventory, recipe, disposition and custody policy. Preserve their accepted operations. |
| Test selector, agent discovery, model evaluation, general feedback infrastructure | SEMANTIC-AUTHORABILITY owns its SA0–SA2/SA5 work. Use current infrastructure and add focused hotel/world witnesses; do not replace shared tooling. |
| Native customer composition, actor decomposition | SEMANTIC-AUTHORABILITY selects SA3–SA7 with existing owners. Do not select the in-flight room resolver or provenance seam as a separate migration. Do not extend hotel work into actors, inventory presentation, general scripts or unrelated architecture. |
| Rollback/network authority, assets and unrelated product work | Existing owners. Adapt identity and readiness to the world contract; no broad rewrite. |

Follow [agent coordination](../../recipes/coordinator-and-worker-sessions.md),
AGENTS.md and the submodule policy. Work in the assigned checkout. Inspect
status and integrate published changes with `git merge`, not rebase. Commit
and push each independently usable slice with the required model attribution;
verify the resulting source and relevant submodule revisions at every slice
boundary. Do not stage another agent's changes, reset their work, or replace
a shared owner document to resolve a merge. Do not assume a clean merge
preserves semantics. SA0 benchmark revisions remain pinned: do not count
concurrent hotel work as a measured SA improvement.

AW0–AW3 may proceed immediately. Before AW4 (foreign-placement reconstruction)
and AW5 (content admission and persistence integration), integrate current
main and check the current SA/A7 changes against the named contract. If an
unpublished concurrent edit is known to affect the same operation, coordinate
that narrow cut through the agents/maintainer. Until resolved, defer only
that cut; continue independent hotel data, tests and pure generation work.
Do not start a duplicate owner or ship a temporary second authority to avoid
a conflict. Record an actual blocked dependency in the queue. Do not stop
for ordinary reversible design choices or await a whole unrelated campaign.

## AW0 receipt (2026-12-10, source `3e1a47408436`)

Static census; no build or runtime timing. Warm `cargo check -p ambition_app --tests`: 1 min 28 s.

| Domain | Finite assumption | Cut |
| --- | --- | --- |
| Live identity | `LiveRoomDefinition(usize)` indexes `RoomSet.rooms`; one canonical rollback codec (`rooms/rollback.rs`) stores the index; `room_set_checksum` hashes `activation`/`start` indices. Checkpoints, party travel and peer plan identity already use string ids. | AW1 |
| Graph | Private petgraph in `rooms/graph.rs`; links to rooms outside the set are dropped at construction. `RoomTransition.target_room`, `ActiveRoomTransitionLoad.{source,target}_room`, `StagedRoomTransition.target_room`, `RoomConstructionPlan.target_index` and the pending publication carry catalog indices. | AW2/AW3 |
| Routes and prefetch | `route`, `neighboring_room_indices_of`, `neighbors_nearest_first`, errands, autoplay, parallax/sprite residency and music preparation use indices. Route search is a whole-catalog BFS. | AW2/AW3/AW5 |
| Foreign origins | `OccurrenceContinuity.world: &[RoomSpec]` (construction/mod.rs) and `authored_occurrence_request` (construction/lib.rs, from pickup) scan every room. | AW4 |
| Fingerprint | `world_identity.rs` serializes every room, the canonical links and the LDtk runtime index. | AW5 |
| Presentation | Painted LDtk layers use `level_set_for(spec.id)`; the map/minimap are built from LDtk levels; music bindings, story triggers and content stagers match exact ids. Parallax, props, lights, asset manifest and default music read the `RoomSpec`. | AW6 (template area field; map node policy) |
| Persistence | Placement `SimId` excludes the room id, so every clone of a template shares saved placement state unless the generator namespaces placement ids. | AW4/AW6 |

Regression witnesses selected: the world crate's room graph tests,
`ambition_platformer2d_session` rooms/checkpoint tests, publication `stage`
tests, the runtime transition tests, and `app_it` modules `a_route_over_rooms`,
`neighbor_prefetch_prepares_rooms` and `hall_transition_cover`.

## AW1–AW4 receipts (2026-12-10)

- **AW1/AW2** (`40018c7fbf`): `LiveRoomDefinition` is a shared handle to an
  immutable definition (catalog version or resolved room) with its exits;
  identity is the address. `RoomSet::resolve` is the one address lookup:
  catalog id, else the `RoomSource` that owns the domain (admission refuses
  overlapping domains and a catalog room inside a domain). Plans, pending
  publications, transition loads and peer authorizations carry definitions;
  `TargetRoomUnresolved` refuses before retirement. Rollback clones the handle
  (schema v585). Neighbour queries return addresses without resolving, so
  per-frame prefetch and residency never generate a room. Routes and layout
  warnings stay catalog-local. `rooms::seed` (BLAKE3 derive, SplitMix64,
  pinned vectors) and `RoomSpec::instantiated_at` (per-address durable ids).
  World tests: cold resolution, refusal, catalog↔source doors, activation by
  address, admission refusals, held-version retention.
- **AW3**: no protocol change was needed: a crossing resolves its target in
  the sim at the crossing tick, and the transaction resolves the intent's
  address again during preparation (`TARGET_LOOKUP_WORK`). Native witnesses
  (`app_it hylberts_hotel_rooms`): lobby → sections 0–2 and guest rooms 6
  and 7 across the section boundary and back to the same door; cold native
  travel into a 1,000-digit room, out to its section, service lift home.
- **AW4**: the occurrence ledger notes each authored occurrence's origin
  address from its `SpawnOrigin` when it is carried or crosses (rollback,
  save: `PersistedOccurrence.origin`). Reconstruction and checkpoint custody
  resolve only the noted origin; a row without one (older current-version
  save) falls back to the catalog under `TODO(compat-remove)`. Witness: an
  apple of `hotel/guest/1` carried to the lobby comes back there once, and
  its home does not make a second one.

- **AW5**: checkpoint resume, checkpoint restore, map travel and level
  departures resolve their room by address. Map visit flags are written for
  authored rooms only (a resolved room has no map node). Witnesses
  (`hylberts_hotel_rooms`): a save naming a 1,000-digit room, written to RON
  and read back, resumes there in a new process; a restore returns to a
  1,000-digit checkpoint; 10,000 distinct addresses resolve identically in
  both orders and the set's state does not grow; 40 distinct rooms entered
  natively leave save flags, ledger rows, live roots and load plans at their
  warm values (2, 0, 1, 2). Not run: a rollback/peer crossing into a resolved
  room (the peer path is unchanged and covered for catalog rooms), Android
  and web.
- **AW6**: a travel request may name the zone it arrives through
  (`RoomTravelRequested::arrive_through`, `LiveRoomDefinition::arrival_at`).
  The express keypad (`hotel::express`; first opened by Hylbert's talk,
  since 2026-12-10 by the panel of the lift room, Jon's ruling) takes the
  full number by menu keys/d-pad, keyboard digits and
  mouse/touch, shows every digit in scrollable lines, refuses empty, zero,
  leading-zero and over-budget input, and sends one travel request to the
  room's section at its door. Witnesses: 10-, 100-, 500- and 1,000-digit
  rooms by the keypad, entered, left and home by the service lift; keyboard
  entry and the empty refusal; Girdle by number with no favour, and his
  courtyard rows; two 500-digit rooms live at once, one seat in each.
- **AW7**: the shifting wing (`hotel::shifting_wing`, domain
  `shifting_wing/<seed>/<stay>/<room>`) is the second customer of the same
  resolver: a seed makes a connected wing of 4-9 rooms (main line, side
  rooms, a loop passage) from five `math.ldtk` templates, removes unused
  doors with their art, and keeps a seeded part of each room's guests and
  chests. Hylbert starts the next unused stay of a seed
  (`<<shifting_wing SEED>>`, a save flag per stay). Placements are
  instantiated per address, so stays share no durable state. Witnesses:
  two seeds, each entered from the lobby, a side room in and out, through
  to checkout and back to the lobby; a chest opened in stay 0 stays open
  there and is shut in stay 1. No engine change was needed.
- **AW8**: hotel build-out (product owner's "Implemented choices"): no named
  guest is copied into ordinary rooms; seeded occupancy; round-number and
  palindrome signs; Girdle in his apartment; discovery by the lobby register
  and Hylbert (the number after the Gram Reaper favour; the lift needs no
  favour). Witness: rooms 1–300 place no character, occupancy agrees with
  the luggage and occurs both ways; only Girdle's room places Girdle.
  Kept on purpose: the occurrence ledger's catalog fallback for a row with
  no noted origin (`TODO(compat-remove)`, construction), because removing it
  would drop objects from saves written before AW4; it goes with the 2027
  saved-content decision. `RoomSet::room_index_by_id` keeps its stale-index
  scan for tests that rewrite the public catalog.
  Visible host (`capture_scene` at quality `low`, `--start-room` now also
  takes a resolvable address): section 288, the landing, a 1,000-digit
  room, Girdle's apartment, a courtyard row and the wing rendered. The
  captures found and fixed: undrawn numbered doors (now the interior door
  skin), a 1,000-digit sign in one line (now abbreviated; the lift shows
  every digit), and wing templates without wallpaper or floor art. The
  keypad (`capture_scene --hotel-express DIGITS --include-ui`) renders at
  1600x900 and, compact, at 800x480. The ten hotel dev checks pass
  (2026-12-10: haunted wing from the landing, Reaper and treasury, the
  ballroom show, guests, lift, corridor walk, express lift and wing by
  dialogue). The lift room replaced the looping lift shaft (Jon,
  2026-12-10); witness `the_lift_panel_opens_the_keypad` walks lobby ->
  lift -> panel -> 42 -> section 6 -> service lift back to the lift.
  Input roads: a gamepad's d-pad and South in the visible host
  (real gamepad events, `input_roads`); touch taps through Bevy picking in
  the capture host (`--press touch:...` enters 73 and travels to section
  12); keyboard digits (`express`). Rollback and peers: a sync-test
  crossing into a 1,000-digit room replays the crossing frame
  (`rollback_room_transition`), and two loopback peers cross from
  `hotel/guest/7` into `hotel/corridor/1` on one timeline and agree on
  every confirmed frame (`two_peers`). Web: the release bundle builds (a
  web compile break in `readiness.rs` was fixed) and boots to the launcher
  in headless Chromium/SwiftShader with no panic; at 0.02 FPS there it was
  not played into the hotel. Android: the x86_64 debug APK builds, installs
  on an API 35 emulator and boots to the startup card with the touch
  overlay and no panic (about 5 FPS on SwiftShader; not played into the
  hotel, which an Android build cannot start in). Not run: a session by a
  person on real touch hardware. Full default lane (2026-12-10): the
  Python guards pass after fixing what this work staled (MODULES.md, four
  sub-workspace lockfiles, the world-graph check now honours
  `room_sources.ron` domains, a waiver for the keypad's UI root, a triage
  line for `ExpressPresses`). Workspace integration: 450 of 452 passed;
  `engine_policies` failed on a virtiofs read error and passes on rerun,
  and `pulse_forge_host` found a real regression (hotel validation ran on
  a project world without the hotel and held its content reload; the
  validator now skips a world without the lobby), now passing. Workspace
  unit tests (libtest, every crate): pass. `app_it` (the full module, slow
  tier skipped): 1,300 passed, 8 failed, all 8 fixed and passing: the
  census lost a catalog room's index (AW1), three tests edited the catalog
  in place without seating the edit (AW1's held definitions), the keypad's
  three local resources lacked rollback waivers, and one test chose its NPC
  by ECS query order. Audits: doc links, LDtk policy and planning citations
  pass; math.ldtk's uid leak (17, from the generator runs) is reclaimed;
  the other worlds' uid leaks and props-over-walks findings predate this
  work and touch no hotel room. Slow tier: the 102 listed tests pass
  except one smash name no longer in its binary (81/81 `app_it`, run from
  the built binaries). Doctests: 4/4. Clippy (workspace, all targets,
  less `ambition_content_library`, which nothing in its feature set
  depends on): no deny-level lint; the two hotel warnings fixed. No-warnings
  check: passes after removing six older unused imports. External
  consumers: all five pass (outlander had not compiled since `13fe192d74`
  added `ContactDamage::hurts`; fixed). Render acceptance: the composition
  draws a frame and 4/4 portal windows are seamless. Wasm check of the
  final tree: passes. On 2026-12-10 the host's virtiofs intermittently
  refused cargo's walk of `ambition_content_library` (412k files, "Too many
  open files") and the `target/` bind dropped three times; jobs were
  retried until the share answered. Driven run in the windowed host
  (`capture_scene math_hotel_lobby ... --player-at 620,489 --press
  "wait:120,f,wait:60,enter,wait:60,enter,wait:60,down,down,enter,up,up,right,right,enter,down,down,down,enter,wait:300,f"`):
  F talks to Hylbert, Enter takes "Can the lift take me to a room?", the
  arrow keys and Enter enter 73 and GO, the lift arrives at
  `hotel/corridor/12`, and F at the door enters `hotel/guest/73`. Not
  done: a person's playthrough on real hardware with keyboard, gamepad and
  touch. A travel request is dropped when
  another lifecycle operation holds the slot (as before AW6); the
  witnesses wait for an idle slot.

## Implementation order and acceptance

Complete the smallest native vertical slice first. Each slice must leave the
existing authored path usable. The names below are design/acceptance slices,
not separate queue rows. Re-measure before each; skip already proven work
with a receipt, not a duplicate implementation. Use existing targeted tests
and the routine selector, with full affected profile/replay gates at the
appropriate integration cut. A static audit, a zero-test filter, a mock-only
construction or a green compile is not a runtime acceptance.

| Slice | Ordered work and independent acceptance |
| --- | --- |
| AW0 | Audit all finite enumeration/index assumptions by domain, including snapshots, codecs, navigation, foreign origin lookup and admission. Select existing regression witnesses and measure actual baseline costs. Make a small source-backed map of owners and cuts. Do not spend this slice designing a second engine or conducting the SA model benchmark. |
| AW1 | Decouple live definition identity/lifetime from permanent vector membership; retain stable room address, exact definition and live-instance semantics. Preserve authored activation, multiple live roots, replacement, snapshot round-trip and replay, including two instances of one definition. Remove superseded index assumptions, not useful local catalog indices. |
| AW2 | Introduce the common resolver, first with the authored catalog. Resolve starting rooms, ordinary lookups and explicit graph queries through it; introduce a minimal test source whose destination is not in a finite catalog. Prove cold direct resolution and refusal. Keep prepared-world consumers working; do not yet expose generated content that bypasses admission. |
| AW3 | Resolve destination anchors and required geometry during the normal prepare/authorize/commit path. Verify real travel into the test source and back (cold and warm), same-room rebuild, canceled/unresolvable travel with no partial mutation, multi-seat succession and the existing ordinary peer-travel contract. Use a bounded fixture for any unimplemented generated persistence. |
| AW4 | Replace world-slice foreign placement reconstruction with explicit origin lookup; integrate at the current A7/continuity boundary. Prove an object from a generated room can be left in an authored room, reconstructed with its home unloaded, and not duplicated at home. Preserve native minted items, custody, disposition and ordinary authored relocation; no second ledger. |
| AW5 | Complete exact generated-source/session identity, checkpoint and reload handling, bounded definition/residency/prefetch work and search budgets. Prove direct save/reload of a cold generated address, replay across travel, identical results with different cache/order, stale plan refusal, distinct run namespaces, and bounded derived storage over a long no-change traversal. Validate the relevant eager and rollback/profile paths. AW3–AW5 may share one small test source and reuse witnesses; do not build separate fixture frameworks. |
| AW6 | Ship the minimal real hotel path in Ambition: canonical arbitrary-precision addresses, numbered corridors, actual guest rooms, express travel, stable objects, authored integration and direct return. Implement the hotel acceptance in its [product owner](../game/hylberts-hotel.md). Include 10-, 100-, 500- and 1,000-digit addresses with native travel/restore evidence, not only integer parsing. |
| AW7 | Add a small playable seeded dungeon using the same resolver and construction. Generate a connected finite topology and bounded room population. Exercise two seeds and repeated runs with isolation from campaign persistence. Prefer data and existing mechanics; no independent roguelike engine or full permadeath campaign. If a concrete missing primitive appears, implement the smallest common fix at its owner. |
| AW8 | Build out the hotel experience (templates, guests, Girdle and discovery) and complete its product acceptance. Measure, integrate and remove migration scaffolding. The second customer is evidence for generality, not a reason to delay hotel art/content work or generalize every dungeon mechanic. |

After AW6, hotel content that depends only on the admitted contract can
proceed alongside AW7. Do not block the campaign on a Qwen evaluation: offer
the small dungeon or a further generated-content variant as an independent
SA evaluation only when its baseline and evaluator are ready. No hosted
model or GPU is required for routine acceptance.

## Closure follow-up: travel authority (2026-12-10)

The hotel's closure campaign ([hotel owner](../game/hylberts-hotel.md#remaining-work))
finished two findings of the architecture review, and added one native
operation the lift needed:

- **Live zone routes** (`world::rooms::ZoneRoutes`): a zone whose far side is
  a mechanism's state. Its owner states its routes each step in
  `ZoneRouteSet::State`, before the detector, from its own registered state;
  a stated route takes the place of the authored exit and is never written
  into a definition. A closed route refuses the crossing and reports the
  press (`ZoneRouteRefused`, the press spent). Derived state (restated each
  step).
- **Intent before preparation.** The crossing detector no longer makes the
  room a source resolves: it reads the source-side facts, the destination
  address and its zone (`routed_exit`), and records a symbolic arrival
  (`RoomArrival::Through(zone)`). Preparation makes the room once, refuses a
  missing arrival zone, and the commit reads the arrival point (and a door
  passage's far door) from the prepared room. An authored destination keeps
  its arrival point read from its catalog spec, as before. `admit_room_travel`
  makes no room either, except for a source's room with no arrival zone named.
- **Observable travel outcomes** (`session::rooms::TravelOutcomes`,
  rollback-registered). A request may carry a `TravelTicket`; its outcome
  goes Waiting (the lifecycle slot is taken; a ticketed request waits up to
  180 ticks instead of being dropped) → Admitted → Committed or Withdrawn,
  or Refused with a reason. The shifting wing records a stay only when its
  crossing commits, and reserves the stay while its request is outstanding;
  the lift's panel shows the answer to its own ticket.
- **Receipts** (`engine_core::receipts::Receipts`), the book under both: the
  owner opens a request's receipt before the request has an effect, so a
  request with no receipt (a key in use, a full book) changes nothing. An
  outstanding receipt is never evicted; a full book's refusal is noted under
  its key for the requester to read. A requester that finds neither after
  the keep time takes its request as lost.

The schema version went to 588 (the symbolic arrival and the passage's
unresolved far door) and 589 (the travel ticket in the lifecycle slot, and
the symbolic spawn arrival); the three rollback baselines were re-recorded
each time.

## Evidence at closure

Use cheap local pure tests for canonical addresses, deterministic generation,
link arithmetic, namespace isolation and template contracts. Use actual
native publication witnesses for travel, persistence, rejection and replay.
Reuse existing integration modules, and add only cases not covered there.
Check the exact selected tests and record counts and unrun lanes. Measure
at least 10,000 distinct no-change resolutions/transitions in a suitable
bounded test (cheap resolver test plus representative native transition
stress); report actual cache entries/bytes, live roots, durable records and
retained history after warm-up. A 10,000-step full graphical run is not a
required routine test. Verify two concurrent live addresses of 500 digits,
1,000-digit save/restore, origin reconstruction, finite authored regressions,
and stable fingerprints under cold/warm execution and changed admitted inputs.
Verify supported input paths and perform a real hotel playthrough; report
platforms or assets that are unavailable, without treating them as passes.

At completion update affected owner documents with concise receipts, retire
the queue row under its existing policy, and leave unrelated campaigns in
place. Preserve the focused hotel product owner for future content work.
