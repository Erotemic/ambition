# Open-world runtime and residency

**2026-10-26 scope:** Multi-room residency and canonical lifecycle exist, but several live rooms
do **not** imply independently advancing network islands. Existing GGRS host history is
App/session-wide; independent-region authority, committed transfer and replication are [research
goals](architecture-reassessment-and-composable-multiplayer.md), not a shipped consequence of
`RoomInstanceRoot`. Ordinary GGRS peer travel now applies on shared
frame inputs without a global hold/rebase; independently rewound regions and
remote world replication remain research, not shipped capabilities.
**State:** OPEN for remaining residency and remote-peer obligations. A session
can hold more than one live room, and the shipped app simulates and draws each
one. Two rooms are live when two seats' driven bodies are in different rooms.
Q153's local second-seat join road is built; menu leave and recovery policy
work remain in the queue. The customers are the maintainer's persistent
systemic platformer and separated multiplayer (Alice and Bob in different rooms). [The
queue](../queue.md) selects execution. This page owns residency and activity
semantics. Construction, custody, spatial facts and rollback keep their owners.

## World-object lifecycle and consumption review

**Source reviewed at `c903d99e8c2e`, 2026-11-29.** The breakable owner already covers construction, hit/stand/script
transitions, return state, volume publication and rollback. Native object
consumption commits its checked transition with the item/wallet exchange.
[A7 accounting](item-custody-and-accounting.md#native-object-consumption-and-exchange)
and [IR1–IR4 continuity](item-recipes-and-live-continuity.md) have completed
receipts; do not restart their extraction, exchange or storage migrations.

Both reconstruction handoffs landed (item continuity 2026-11-30, OW5
2026-12-01), and both native acceptances have run: the rebuilt creator's
crossed road on 2026-12-04
([receipt](item-recipes-and-live-continuity.md#reseed-a-rebuilt-creator-from-the-admitted-item-horizon)),
and OW5's held room, its rewind and the same-occurrence rebuild on
2026-12-11 ([receipt](#transfer-live-return-time-at-room-retirement)).
The table keeps the gaps as the review found them:

| Boundary | Current gap | Existing owner |
| --- | --- | --- |
| Live local timer to dormant return deadline | Landed 2026-12-01: an accepted retirement moves each recorded deadline to the session clock plus the live remainder. The first session-clock deadline had stayed fixed while a room hold or slowdown changed the live remainder, so reconstruction could restore an object early. | [OW5 time transfer](#transfer-live-return-time-at-room-retirement) |
| Retained child to rebuilt creator | Ordinary construction restores current retained recipes, but the new creator's counter floor reads checkpoint recipes only. A later throw can reuse a retained child's identity. | [Item creator continuation](item-recipes-and-live-continuity.md#reseed-a-rebuilt-creator-from-the-admitted-item-horizon) |

At admitted retirement, carry the current local remainder into the dormant
clock, retaining its original ownership and undo. At admitted reconstruction,
raise the new creator's counter from the same selected item horizon, retaining
constructor reservations. Candidate facts and committed authority must agree;
refusal must leave live state unchanged. Preserve shared dormant allocations,
cached checksums, live pose authority and ordinary direct operations.

This pass used source inspection, existing fixture inspection and small
source/branch models. It ran no native room transition, replay or performance
witness. The [next audit recommendation](architectural-audit-frontier.md#recommended-next-audit)
follows native capture through acquisition, held-body motion and release.

## Goal

Support a persistent world larger than its live simulation. An actor, item,
encounter or quest must not stop existing because a camera moved. Human, AI,
possessed and uncontrolled actors use the same body and domain rules. A
one-room profile and a multi-room profile use one implementation at different
populations.

Keep these axes separate:

```text
persistent existence != prepared data != live ECS population
                     != simulation activity != local view visibility
```

Rooms are the residency unit. Sub-room chunks or region hierarchies need a
measured consumer. Do not build a universal partition tree.

## Current shape

A session holds one or more **live rooms**. Each live room is one entity.

| Fact | Where it lives |
| --- | --- |
| The prepared room graph and the minting counter | `RoomSet` on the session root (`activation`, `next_live_room`) |
| One live room | A `RoomInstanceRoot` entity with `LiveRoomInstance` (an ordinal), `LiveRoomDefinition`, `RoomGeometry`, `MovingPlatformSet` and `FeatureEcsWorldOverlay` |
| Which live room an entity is in | `InRoomInstance(LiveRoomInstance)` on the entity, stamped by `SessionSpawnScope::apply_to` |
| One live occurrence of a body | `LiveBodyId` (`SimId` plus live room), resolved by `LiveBodies` |
| The rule "which room is this entity in" | `LiveRooms::of` (its stamp, else the sole live room); `live_room_of` for identity (its stamp only) |
| Per-room reads | `LiveRoomOf<T>`, `LiveRoomSpecs` (`definition_in`, `left_by`), `CollisionWorld::room(..)`, `RulesOf<T>` |
| Ambient gravity | `BaseGravity`: the turned live rooms only, keyed by `Option<LiveRoomInstance>`. A switch turns its own room; a body reads its own room's (else the sole room's); a replay forgets its room; a crossing that leaves a room standing forgets the room left when it retires. Gravity and force zones carry their room too (`zone_acts_in`) |
| Music | Boss and wave publication retains each source and encounter attempt. One `MusicGoal` reduction selects simple and adaptive choices across local listening rooms, with authored priority, primary-seat ties and source recency (Q150, Q72). Conversation music is released when the heard authored room changes. [MUS2](music-programs-and-playback.md#mus2--select-one-occurrence-owned-goal-for-all-music) owns the completed selection contract. The developer's gravity cycle turns the primary seat's room (`PrimaryLiveRoom`) |
| A recall mark | `PlayerMark` keeps the live room it was dropped in: a recall from any other room does nothing, and its beacon is drawn in its own room. Decided 2026-10-02 (a position names a place only with its room); before, a recall after a crossing moved the body to the old coordinates in the new room |
| Encounter camera zoom | `camera_ease::RoomZoomRequests` keeps the zoom per live room (`publish`, `zoom_in`); each view reads the zoom of the room it frames |
| The one-live-room read (named debt) | `SoleLiveRoom<T>`, `SoleLiveRoomSpec`, `RoomOverlays::sole()` (`SoleLiveRoomMut` is deleted) |

`InRoomInstance` is a value, not an `Entity`, so it snapshots without entity
mapping. The ordinal is never durable. The save names places by room id.

### Crossings

A crossing publication carries a `LiveRoomSuccession`, chosen by
`for_crossing`:

- `Replace { replaces, mints }`: nobody else holds the room it leaves.
- `Open { leaves, mints }`: an unselected participant keeps the source room.
  A new live room root is built.
- `Join { leaves, joins, retires }`: the destination is already live.
  Nothing is built or minted. Every selected body and its custody closure
  (`InCustodyOf`) move into the joined room.

`RoomTransitionIntent` records the initiating transfer and its companions at
admission. Each transfer retains its body identity, arrival, and participant.
`rooms_released_by_transfer` derives source-room retirement from the full
roster and the remaining claims. Additional released source rooms retire in
the same publication. The verifier refuses
a stale publication before anything is torn down (`StaleRoomInstance`,
`StaleMint`, `StaleJoinedRoom`). A room transaction's world is the pair of live
rooms it touches (`TransactionRooms`), so another live room's occupants are
never superseded. The GGRS carrier order and its census key by
(`SimId`, live room).

A crossing resets only what it leaves behind (`CrossingScope`). A crossing,
a dialogue, a replay or a hazard respawn stops or resets session-wide state
(the clock, gravity, `GameMode`) only when no other live room is in play.
`RoomTransitionCooldown` is one countdown per seat.

**Planned cohort correction, source `00bf92c22142`:** current custody is not
the full prospective companion set for every transfer root. A normal
room-scoped NPC rider can depart through direction/errand without its mount;
a possessed body can leave its inactive home in a source room retained by
another seat. [REL3](relationship-endpoints-and-transitions.md#rel3--prepare-a-transfer-cohort-and-native-relation-dispositions)
prepares native companions from the actual roots, distinguishes membership
from arrival pose, and resolves relations that cross the cohort boundary.
An active rider/mount needs one admitted destination configuration before
the next saddle pin; the inactive possession home needs membership only.
Apply the same domain decisions at publication and direct live-room crossing
cuts. Preserve their distinct authorization and dormant-execution limits.
Do not make every physical attachment into custody or durable state.

### Residency claims (OW4)

A live room is held by each driven body stamped into it.
`rooms::residency::claims_on` is the one rule, and `live_room_claims` gives
the answer for every room. `[census] rooms` prints it (`holders=[#0:slot1]`).
A claim is derived from bodies and stamps, not stored, so a departed body's
claim is gone with it. Views and pending transitions hold no claim yet. No
budget is stored, because a budget with no consumer is not a policy.

### Dormant records (OW3)

- A runtime mint (`SpawnOrigin::Dynamic`) enters the occurrence ledger where it
  lies, in the tick it appears (`AuthoredOccurrences::admit_mints`). A mint
  left in a retired room is rebuilt when the room is live again, and across a
  save.
- An occurrence that a row places in a live room, and that no entity is any
  longer, ended there (a bomb exploded): its row becomes `Consumed`
  (`AuthoredOccurrences::end`), so its room does not build it again, and
  the participants in the room own the ending (Q151, BAG-RECORD-HORIZON in
  [`../queue.md`](../queue.md)).
- A persistent (`DeadStaysDead`) authored body released in another room gets a
  `Placed { room, at }` row (`record_placed_bodies`). Its home room does not
  build it. The room it lies in builds it there.
- A respawning population body gets no row. While it lives in a room another
  player holds, its home room does not build it a second time
  (`keeps_durable_whereabouts`). Its replacement comes from its authored room
  (Q38 ruling).
- An enemy death and an encounter outcome persist. A living enemy's HP and an
  encounter's wave index do not, so a returned room is fresh. Q149 (2026-10-03):
  keeping wounds is an opt-in actor policy for actors whose continuity
  matters; an ordinary respawning enemy is rebuilt fresh. No actor opts in yet.
- Dormant records add no all-world walk to an idle tick: the custody projection
  reads a custody index, and the save mirrors walk dormant rows only when an
  input changed (FI9).
  **IR1–IR4 are done (2026-11-24), source rechecked 2026-11-29.**
  [Native item recipes](item-recipes-and-live-continuity.md) retain the minted
  extent and share live plus dormant recipe storage. Motion stays in the
  live body; admission, custody/disposition and explicit pose captures update
  continuity at their owning cuts. Moving an item no longer invalidates
  dormant recipe preparation on every tick. The owner retains its measured
  moving-item receipt; this review did not rerun that measurement.
- A room has at most one live room, so the durable rows can name a place by
  its room id (`outlook_for(room)`, `WorldTimeSchedule`). The
  publication verifier refuses an open or a replace into a room another live
  room already is (`DefinitionAlreadyLive`). Measured 2026-10-02 before the
  refusal: no shipped road reached it. A crossing into a held room joins it,
  a replay or a checkpoint reset beside another player rebuilds the one live
  room with both players in it, and none of the 72 rooms has a door into
  itself. Q109 (2026-10-03): the room occurrence is a scope beside `SimId`,
  never part of it, so an instanced copy of a room names its bodies by
  `(LiveRoomInstance, SimId)`; lifting `DefinitionAlreadyLive` also needs the
  durable rows above to stop naming a place by room id alone.
- The save's occurrence/recipe arrays, the ledger and `WorldTimeSchedule`
  share unchanged allocations with
  checksums kept per allocation (M2; the schedule 2026-10-02, measured 2.0 ms
  per snapshot at 10,000 records before). Census of the readers that walk
  dormant rows: the custody projection reads an index, the save mirror walks
  only when its key changed, and the rest run at a commit or a restore.
  `MintedItemBaseline` now also shares its recipe allocation and retained
  checksum. [IR3](item-recipes-and-live-continuity.md#ir3-done-2026-11-24)
  removed the active-motion invalidation above. Whole-file serialization
  still visits exported rows, and persistent authored bodies retain their
  separate pose policy. IR4's save projection and bounded pose-only flush
  do not make every history or file operation constant cost.

### Logical time while a room is not live (OW5)

Two mechanisms keep time while their room is not live, through one schedule:
a broken breakable's respawn and a collected pickup's regrowth (Q152). Each is
due on `GameplayElapsed`, the session's sum of scaled simulation dt.
`WorldTimeSchedule` keeps the due time by (room definition id, authored id).
While the room is live, the occurrence's live `RespawnTimer` is the authority,
and it advances at that room's pace. `mirror_breakable_respawns` and
`regrow_pickups` create the schedule record on the first absence. When the
room retires, that record stays and nothing ticks it. The local-to-dormant
handoff below remains open. Construction builds an
occurrence that is not yet due as gone (a breakable broken, a pickup
collected), with the time that remains. A replay, a checkpoint restore and
session teardown forget the records. A pickup authors its regrowth as a
breakable authors its respawn (`respawn: AfterSeconds` with
`respawn_seconds`, one parser). Q152 (2026-10-03) sets the order: breakable
respawn, regrowth/restocking (regrowth done 2026-10-04; shop restocking has
no stock to refill, because a shop sells without a count), then scheduled
persistent characters.

#### Transfer live return time at room retirement

**Landed 2026-12-01.** `ambition_world_returns::transfer_live_returns` runs
in the publication commit after its refusal checks and before the outgoing
bodies are despawned. For each retiring body with a `RespawnTimer` whose
record exists, it writes `GameplayElapsed + timer` through the new
`WorldTimeSchedule::reschedule_from`. That call keeps the record's owners
and logs the replaced value as a write of the body's room. A join that
retires nothing has no outgoing bodies and transfers nothing. No per-tick
write was added.

A temporary probe (not kept) extended `breakable_respawn_across_rooms`. It
broke the 3 s platform, added one second to its live timer to stand for the
room's slower pace, crossed to the hub and came back 0.167 s later. Before
the fix the record stayed at 3.517 and the platform returned with 2.767 s
left. After the fix the record was 4.517 and 3.767 s were left. The
no-drift control kept 3.517 and 2.767 in both runs. Not built: the native
acceptance below (actual hold and slowdown paces, a room that stays live, a
return already due, a rewind across the replacement), and a publication that
retires and rebuilds the same occurrence in one commit (all built or closed
on 2026-12-11, below). The world-returns, publication,
breakables and items crate tests pass, as do 181 respawn, regrowth, rewind,
breakable, two-room, checkpoint and crossing app tests (rl_sim).

**Native hold acceptance built 2026-12-11:**
`a_held_room_keeps_its_platforms_return_across_retirement`. Bob breaks the
6 s platform in his live room while Alice holds the hub, so the session clock
runs on. His room's `RoomPace` holds it for a second, as an impact hold
does, and Bob then walks to the hub, which retires the room. The live timer
fell 0.98 s behind the first record. The schedule takes the live remainder
(within a frame), and Alice's rebuild finds the platform broken for exactly
what remains. The control at the shared pace shows no drift. On the other
cases:
- A room slowdown is not a separate case. Only Player 1's bullet time
  slows a room, `ease_room_clocks` eases any other room's scale back to 1,
  and the timer reads both pace kinds through the same `RoomFreeze::scale_of`.
- Rewind across the replacement: built the same day as
  `a_held_rooms_return_resimulates_across_its_retirement`. The same run
  under a GGRS sync test rolls back and resimulates every frame across the
  retirement commit and the rebuild. Health stays OK, loads ran, and the
  return is unchanged. The break, the hold and Bob's move to the door are
  setup writes, so each is rebased into the rollback baseline
  (`rebase_rollback_history`; `bob_goes_from` now rebases its move).

**Same-occurrence rebuild done 2026-12-11.** A publication that retires
residents and builds a room in place (the hot reload and the reset go
through `replace_live_world`) builds its candidate from
`CommitMoment::AfterRetiring(outgoing)`. The world-returns source answers
that moment with `remaining_after_retiring`. That function applies, to a
copy of the schedule, the same moves the commit's `transfer_live_returns`
then writes, and both take them from one function (`retiring_returns`), so
the candidate and the commit cannot disagree. Preparation changes nothing
live. A temporary probe in the held-room run read 5.450 s from the
projection, which is the live remainder, against 4.467 s from `Now`; at the
shared pace the two agree. The world-returns, construction, publication and
runtime crate tests pass, as do 308 respawn, regrowth, replay, reload,
breakable, checkpoint, two-room, restore and rewind app tests.

The audit that opened the case follows.

**Open OW5 case, source rechecked at `c903d99e8c2e`, 2026-11-29.**
The current first-departure record assumes that the live timer and the
session clock advance together. With several live rooms, a local hold or
slowdown breaks that assumption.

- `ambition_breakables::update_ecs_breakables` and
  `ambition_platformer2d_items::regrow_pickups` decrement `RespawnTimer` by
  `WorldTime::sim_dt() * RoomFreeze::scale_of(entity)`.
- `SessionElapsedPlugin` advances `GameplayElapsed` only by the shared
  `WorldTime::sim_dt()`. With multiple rooms, one room's local hold/scale
  does not stop or scale that shared clock.
- `WorldTimeSchedule::record_from` inserts `elapsed + remaining` only if
  the key is absent. The existing deadline and participant owners stay
  unchanged while the live timer runs.
- `remaining_scheduled_returns` later reads `due - GameplayElapsed`.
  The publication commit passes that result to native construction. There
  is no ordinary-retirement handoff from the still-running live timer.

Thus a live timer can retain two seconds while its schedule says one second,
or retain positive time after its recorded deadline has expired. If its room
then retires, reconstruction uses the older shared deadline. A breakable can
return, or a touched pickup regrow, earlier than the remaining interval at
retirement permits. This is a source-supported state mismatch; no native
early-respawn session was run in this review.

**Supported witness:** keep room B live while an authored `AfterSeconds`
platform in A is broken. Run A under a local slowdown or hold while B and
the session clock advance. Release the hold before travel, then move A's
last resident into B so that A actually retires. Return before the live
remainder should end. The held interval must not disappear at retirement.
The existing `breakable_respawn_across_rooms` and
`pickup_regrowth_across_rooms` fixtures establish ordinary return, replay
and checkpoint ownership, but do not compose this local-pace transition.

**Completion:** retain the established clock policy. A live occurrence uses
its room's pace; a dormant return uses the session's logical clock. At the
accepted retirement cut, transfer the actual remaining interval to the
dormant schedule before removing its live authority:

```text
dormant_due = session_elapsed_at_retirement + live_remaining
```

Preserve the original participant owners of the absence. The body that
leaves last must not become the new owner of another participant's break
or collection. Record replacement through the existing room-write/undo
mechanism so replay can restore the previous value. A request, refused
publication or crossing that leaves A live performs no transfer. Apply the
rule to each room an accepted transfer retires; do not assume the initiating
body's room is the only one released.

When one publication also reconstructs an affected occurrence, its candidate
must read the projected return facts that the same commit will publish.
Candidate preparation must not change the live schedule. Keep the transfer
and retirement within the accepted publication; a refusal leaves both live
timer and deadline intact. Same-room replay and checkpoint restoration
select their own horizon or reset policy. Preserve those choices instead
of applying ordinary retirement transfer to every reconstruction.

Do not replace `record_from` with an unconditional per-tick deadline write.
That would copy shared dormant records and grow undo work for every live
timer. Use the existing retirement work and only timers whose authority
ends. Keep value-based start/finish detection: an `Added<RespawnTimer>` gate
would let rollback loads create a different record on different peers.
Preserve unchanged `Arc` sharing, retained checksums, the original ownership
set and the dormant deadline road. No global timer service is required.

**Native acceptance:** compose actual room pace, a native break/collection,
accepted retirement and publication. Compare the remaining interval at
retirement with reconstruction after measured session time away. Include
normal two-room pace, a local hold followed by release, local slowdown,
one-room shared slowdown, a room that stays live, and a return already due.
Keep another room's records unchanged, preserve participant checkpoint
ownership, and rewind across the deadline replacement. Retain runtime props'
explicit room lifetime; they have no dormant reconstruction recipe and do
not acquire one from this correction.

### The view half

Each player sees their own live room:

- The camera resolve frames each view in the live room of the body it frames
  (V1). The camera stage places a view by that room's geometry (V2a).
- While two or more rooms are live, `isolate_live_rooms` puts each stamped
  entity and its descendants on its room's render band
  (`LIVE_ROOM_RENDER_LAYER_BASE` + the room's place in instance order). Each
  main camera adds the band of its view's room (V3).
- Static room visuals, LDtk levels and parallax are presented per live room
  and retire with it (`present_live_room_visuals`, V4).
- While the seats' driven bodies are in two or more live rooms, each seat gets
  a view (`split_views_by_live_room`, `present_split_view_rigs`, V5). The
  views close when the seats meet.
- Draw roads place each entity by its own room's geometry (V2). Sprites,
  items, projectiles, lock walls, nameplates, effects, body-riding visuals,
  zones, shrines, the blink ring, broken blocks, health bars, world labels,
  portals and the through-portal capture are per room.
- Every effect producer names a room. `VfxWriter::write` is deleted; a
  producer writes `write_in(room, …)`, and helpers take `&mut VfxForRoom`.
  `FxRequest::new(room, …)` and `FireworksRequest::around(room, …)` take the
  room. Each producer names the room of its subject by `LiveRooms::of`.
- `DebrisBurstMessage` identifies the live room. The fracture renderer
  admits the pieces and stamps them with the room and source tick. Both
  motion backends use these stamps during room retirement and rewind.
- Live rooms share one coordinate space, so interaction compares rooms: a body
  opens a chest, talks to an NPC, and collapses a breakable only in its own
  live room.
- Gravity and force zones act in their own live room. Each `GravityZones` and
  `ForceZones` row carries its room; `FrameEnv::resolve` and
  `GravityCtx::dir_for/dir_at` take the body's room. `gravity::zone_acts_in`
  separates a zone and a body only when both rooms are known and differ, so a
  one-room game is unchanged.
- The demo readers (Sanic rings, monitors, milestone and act clear; Mary-O
  bricks, power blocks, flag, pipes, title card and hidden blocks; Smash
  respawn platforms; the cut-rope props and music release) read their own
  subject's live room or every live room.

The banner is still one per session and follows the primary seat. The Q150
ruling (2026-10-03) makes the HUD per participant, also on one merged screen,
and the music an authored-priority choice across local participants with the
primary participant as the tie-break. The heard-room selection and built-in
vitals HUD per view are built. `6d100f9d` completed adaptive-only priority and
per-source encounter publication; the unified goal now selects both payloads.
The [music receipt](music-programs-and-playback.md#unified-selection-removes-the-intermediate-track)
owns the selection guards and later playback work. Do not reopen the
completed room filter or create a second music selector in residency.

## Ownership table

| Responsibility | Owner | Required output |
| --- | --- | --- |
| Authored room/region definition | World provider and preparation | Immutable definition and stable references |
| Live spatial instance | Spatial/world authority | Scoped geometry, membership and semantic entity resolution |
| Need for a room to be active | Gameplay/lifecycle policy using declared interests | Deterministic required set and reasons |
| Read/prepare/prefetch work | Existing source/load coordinator | Candidate data with identity and readiness |
| Construction and publication | Existing lifecycle plus typed domain constructors | One admitted live population and timeline boundary |
| Actor/item/quest durable facts | Existing corresponding domain owners | Pinned revision or accepted state handoff |
| Visual residency and quality | Asset/presentation owners | Device readiness independent of simulation truth |
| Rollback population/history | Existing registrar and GGRS host | The admitted active state under one generation |

Do not centralize these facts in a new `WorldContext` resource. A coordinator
combines owner results. It does not become a second item ledger, physics
engine, checkpoint router or query system.

## Identity and coordinates

A room definition can be instantiated more than once. A live query identifies
the instance whose geometry and occurrences it interprets. A construction
attempt and a `ContentEpoch` are not durable occurrence identities. A view ID is
never the identity of the simulated room it shows.

Where an occurrence must survive save/load, the world owner supplies its
stable location identity (room id, never the ordinal). Placement, runtime
spawn, custody and definition IDs keep their distinct meaning.

Spatial requests name units, coordinate frame and instance. A cross-instance
operation requires an installed transform or transfer service. Copying
coordinates or querying "the" live room is not that service. A portal may map
spaces. A camera looking through it does not transfer simulation ownership.

## Activity policy and deterministic inputs

The simulation-required set follows gameplay: controlled bodies, unresolved
contacts and projectiles, active encounters and declared cross-room mechanisms.
It does not follow local cameras, rendering quality, memory pressure or IO
completion order. Optional prefetch and visual detail can be best-effort.

The background policy is explicit suspension. A mechanism that needs time
evolution declares a supported rule: a scheduled logical event, deterministic
elapsed-time reconstruction, or full active simulation. Do not invent
approximate combat or resource production when a room leaves view.

Event-driven processing uses an admitted logical clock, input facts and wake
conditions. Persist and rewind its counters and next-event state at the owning
lifetime. Do not ship a second physics solver for dormant rooms.

The first concrete elapsed-execution refinement is
[NPC dormant completion](radiant-npc-planning.md#dormant-completion--execute-a-supported-prefix-of-the-plan).
A planner's predicted effects become settled local facts only for the
supported completed prefix. Account for total actor time separately from
object capacity, admit schedule destinations before arrival effects, and
declare the evidence used for historical conditions. Hourly cancellation
and restart remain valid; this does not require durable activity cursors or
exact hidden movement.

## Promotion and demotion

Use the existing prepare/admit/commit road. At a confirmed boundary:

1. Pin content generation, source instance, target instance and the required
   durable revisions.
2. Prepare the destination population through owning constructors. Resolve
   retained bodies, custody and relationship endpoints without duplicates.
3. Obtain lifecycle authorization. Partial asset loading may affect reveal,
   never collision truth.
4. Transfer write authority once. Demotion writes the settled disposition
   through its domain's accepted policy.
5. For a checkpoint restore or explicit rebuild, establish the accepted
   rollback baseline before resuming. An ordinary peer crossing instead
   applies on its shared input frame without a session-wide rebase. Retire
   only the departed instance, not every room with the same definition.

Failure before publication keeps previous ownership. Records that influence
future ticks join the rollback model or a pinned deterministic input revision.

The relation refinement above distinguishes representation retirement from
terminal death and reset. In particular, an accepted live mount cohort does
not make that ride durably reconstructible. Preserve the errand road's
refusal of unsupported dormant cohorts; do not remove it after adding the
missing live companions. Native owners must retain or release the facts that
remain observable after demotion, including an item's later exit context.

Ordinary peer room crossing commits on shared GGRS input frames without a
session-wide hold or rebase. Checkpoint restore and explicit world rebuild
still have distinct barrier semantics. Independently rewound per-room
histories are not a shipped part of this plan; see the
[peer commit protocol](peer-room-commit-protocol.md).

## Open work

This is the **residency owner checklist**, not an additional execution queue.
The October implementation table previously mixed completed witness logs with
future work. Active selections remain in [`queue.md`](../queue.md), and
unselected follow-ups in [`tracks.md`](../tracks.md). A reader should validate
an old finding against current source before promoting it.

| Remaining obligation | Scope and acceptance | Disposition |
| --- | --- | --- |
| **Native recipes and live continuity** | IR1 preserves a mint's physical recipe; IR2 moves native readers off the save codec; IR3 captures domain placement at accepted boundaries and removes motion-driven dormant work. Preserve room rewind, same-tick exit/checkpoint and item-center/body-feet conventions. | Selected in A7 and EXECUTION-COST; [owner](item-recipes-and-live-continuity.md) |
| **Subject-scoped sole-room readers** | Revisit `restore_checkpoint_on_session_start` (normally one-room only), `rebuild_ldtk_runtime_spine_index` (currently one `active_area`; simulation state must not depend on which peer is primary), and the fixture-only `room: None` gravity fallback in `drive_wave_encounters` if a real two-room customer uses them. Preserve one-room behavior. | Conditional, not a generic `Single` removal campaign |
| **Multi-instance identity** | `FeatureViewIndex` keys by bare `FeatureId`; maps of authored bodies likewise collapse two *simultaneous instances of the same definition*. Current crossings join an already-live destination and `DefinitionAlreadyLive` rejects duplicates. Before lifting that rule, key live occurrence and durable location consistently by instance and prove twin-body/view survival. | Deferred until instanced rooms are a supported product customer |
| **Local join, leave and recovery** | The Q153 second-seat join path exists. Remaining menu leave, fallen-seat return-by-crossing sync witness, interact/button prompts that show only primary, and declared per-seat readouts must work without losing control, inventory or capabilities. | Follow `LOCAL-PLAY-MODES`, the UI owners and [local co-op](local-coop-integration.md) |
| **Per-seat HUD, readouts and remote locality** | View vitals and multi-seat P1/P2 labels work; `HudReadouts` for Mary-O coins/Sanic rings remain session-wide, and remote peers need client-local layout rather than treating every seat as local. Preserve completed vitals and heard-room music selection. | UI/network backlog |
| **Death-horizon records** | Q151/Q161: when one participant dies, other participants' boss outcomes, rewards, placed pickups, breaks, and item custody in both live and dormant rooms must survive under one horizon rule. Named witnesses exist; remaining durability/accounting residuals belong to `BAG-RECORD-HORIZON`. | Selected elsewhere; no duplicate death-reset campaign |
| **Pickup restock (future customer)** | `WorldTimeSchedule` already supports broken blocks and authored `AfterSeconds` pickups in dormant rooms; `Never` pickups remain consumed. Shops presently have no stock to run out of, so restocking has no customer. Q154 ruled `OnRoomReload` remains the default; `Never` must be authored. | Deferred until authored limited-stock shop exists |
| **Residency claims and budgets (OW4)** | Driven bodies hold rooms. Views/pending transitions need claims or a capacity/eviction policy only when a measured consumer requires them; cancellation/reentry must not evict a room still held by another claimant. | Deferred; no speculative budget layer |
| **Cross-room reload cases** | Multi-room reload and all-room refusal are built. A missing-geometry room correctly holds a requested reload; a room-local actor can retire with its room, while a joined session-scoped seat body persists and relocates. Recheck the seat-home policy and unloaded rooms if a new customer changes ownership. | Built core with conditional lifecycle follow-ups |
| **Remote peer completion** | Ordinary crossings pass shared-frame commit and focused movement/combat/correction witnesses (2026-11-04); remaining broader feature/tooling verification, independent rollback islands, transport, remote replication and restore/rebuild barriers are separate work. | `MULTIPLAYER-SEAMS` and [peer commit protocol](peer-room-commit-protocol.md) |
| **Persistence policy** | Decide whether any global world clock must persist across a saved game only when a save/restock customer requires that product behavior; no new formal maintainer blocker is implied here. | Deferred product policy |
| **Replay effect visual witness** | Room-scoped reset and arrival effects are intentionally separate; retired-room render layers hide former-room particles from other views. Rendering of the old-room effect in every presentation composition was not measured in the October evidence. | Optional rendering acceptance if this effect becomes visible/reproducible |

### Completed residency milestones (reference only)

- `AttemptScoped`/`PerLiveRoom` protect Mary-O and Sanic breakables,
  power blocks and monitors; another seat affects its own room. Collision
  hooks isolate physics debris, whose floors and activity follow room scope.
- Room-scoped feature views, emitted trails, parallax retirement, neighbor
  prefetch (four-plan shared budget), primary-seat map/dev overlay, room music,
  recall marks, gravity zones and encounter cameras were implemented and
  witnessed in October. `FeatureViewIndex`'s **future** same-definition
  instance collision is the explicit exception above.
- A two-room reload rebuilds all live rooms; the newer generation's room IDs
  are resolved in the *new* set. Publication refusal does not partially
  replace the world. Reload moves retained session-scoped bodies out of new
  solids, but does not promise to retain a room-owned spawned actor.
- A participant's death is room-local in the existing witnesses; a full New
  Game retires prior rooms. The durable-record accounting campaign remains
  in its separate owner rather than reopened here.

### Design: a multi-room publication checks every room, then commits every room

**Implemented 2026-10-09 (PUBLICATION-FAULT).** One exclusive reload command
stages every live room and validates the entire proposed room set before
publishing any member. A later failed room refuses **all** candidates and
custody handoffs. On success, all rooms promote/finalize in one ordered
publication; no system tick runs between its check and commit phases.

Critical invariants:

- `next_rooms` and `RoomSet`/mint counters are projected across the staged
  rooms; each retained room resolves by stable room ID, never a stale index.
- `InactiveCandidate` hides unpromoted entities from unrelated baselines;
  `CustodyHandoffs` and `FrozenPublicationEffects` wait for the owner.
- Any apply-time refusal after successful validation is an invariant defect,
  not a reason to accept a partially committed world.
- The witnesses `a_later_room_refused_after_the_first_room_passed_rebuilds_none`
  and `a_world_reload_rebuilds_every_live_room` must continue to pass.

## Forbidden regressions

- No `Single` fast path and no fallback to "the live room" in a reader that has
  a subject. One live room is the same implementation as two.
- Do not key a live identity by `SimId` alone or by authored room id. Two
  instances of one room share both.
- Do not store the live room ordinal in a save.
- Do not let a camera, a view or device pressure decide which room simulates.
- Do not despawn mechanical actors, shorten rollback history or reduce physics
  accuracy in response to local device pressure.
- Do not gate a rewinding-schedule system on `is_changed()`, `Changed<>` or
  `Added<>` unless its output is identical on a load frame. A rollback load
  marks every snapshotted value changed.
- One authority defines room aliases. A caption or art key is not occurrence
  identity. One owner retracts a fact; two fallback retractors hide each
  other's defects. The producer publishes identity with a prefetch plan; the
  consumer does not fabricate it.
- Settled architecture, not open questions: two-instance identity, one writer
  during handoff, generation-aware preparation, and no camera-owned simulation.

## Measurement

- `[census] rooms` prints every live room, its definition, its instance and its
  holders.
- The two-player witnesses are in
  `game/ambition_app/tests/two_players_two_live_rooms.rs`.
