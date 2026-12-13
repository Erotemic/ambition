# Construction and reconstitution

**State:** typed construction and lifecycle convergence is in place, and A10
candidate publication is closed. C1-C4 are convergence receipts. The checkpoint
contract is [A1](checkpoint-restoration-protocol.md). C5 remains
transport-specific.

## Goal

Construct the same authoritative population through one domain-owned path:

```text
prepared generation + pinned durable facts + accepted lifecycle policy
    -> typed domain plans -> verified candidate -> publication
    -> admitted live population + rollback baseline
```

New session, crossing, replay, checkpoint restore and development reconstruction
have different authorization and retention policies. They must not grow separate
semantic constructors. Domain state stays with its owner; the lifecycle coordinator
selects inputs and ordering rather than implementing body/item/world behavior.

## Current source and limits

| Source | Established interface or responsibility |
| --- | --- |
| Shared `construction/mod.rs` | Typed `ConstructionDomain`, plans, receipts, relationships and roster verification |
| `ConstructionRootCtx` / `RootScope` in that module | What a recipe receives; root-bound inserts only, no `Commands` and no `spawn` |
| Runtime `room_transition/` | Preparation, readiness, commitment and prefetch identity |
| Runtime `session_world.rs` | Immutable prepared source is distinct from live session selection |
| Actor monolith `session/checkpoint.rs` | `AcceptedCheckpointRestore` pins selected inputs and operation identity |
| Shared `lifecycle/horizon.rs` and `lifecycle/continuity.rs` | Occurrence restoration consumes explicit checkpoint inputs |
| Actor monolith `session/durable_horizon.rs` | Durable occurrence facts enter activation before population construction |

These interfaces are useful foundations. None is a generic transaction engine for
arbitrary Bevy plugins. [Immutable content](immutable-content-and-transactional-construction.md)
states the exact current and target guarantees.

## Authorization before consequences

A reset, replay, transition or reload request is an ask. No domain changes state
merely because the ask exists. Session admission selects the subject, destination,
content generation, pinned facts and operation key. Consumers use that accepted
value. Rejection terminalizes the operation once; it cannot leave an automatic
per-frame retry loop.

For checkpoint work, use the complete [checkpoint protocol](checkpoint-restoration-protocol.md).
Its accepted selected snapshot drives preparation and application. Do not read a
live mutable ledger in prefetch and a different ledger in commit. Rest-point
interaction/healing/capture remain content responsibilities; restoration progress
belongs to session lifecycle, including startup before normal gameplay.

Keep same-session replay distinct from a new gameplay session. A timeline rebase
preserves that session's rollback-health diagnosis. A new generation cannot be
used to hide an unhealthy timeline.

## Retention is explicit policy

| Operation | Population policy | State policy |
| --- | --- | --- |
| New session | Construct the selected starting population | Adopt admitted save facts or explicit new-game values |
| Room crossing | Retire departed room residents; retain eligible controlled/carried objects | Preserve domain occurrence/custody and progress under their contracts |
| Same-room replay | Reconstruct that room through the same constructors | Retract attempt state; retain session progress where its owner requires it |
| Checkpoint restore | Reconstruct from the accepted checkpoint's pinned inputs | Restore the selected domain baselines, not arbitrary current globals |
| Development generation change | Reconstruct the selected pinned scenario against the admitted new generation | Validate state mapping; reject unsupported migration without altering the durable save |

Do not classify an object from the constructor that created it. Use provenance,
attachment, custody and declared lifetime. A possession target is not necessarily
the home avatar. Human/AI/controller identity cannot select a second body path.
A relationship survives only when both endpoint authorities can be restored.

Room residents, carried objects, authored occurrences and dynamic effects do not
all share one deletion rule. The existing custody/occurrence authorities decide
what persists. A no-record state can mean 'as authored' under the owning domain;
it is not a general instruction to remint every dynamic spawn on re-entry.

## Hosted continuation and native population

**Planned, source `34b4ab0b7f4f`:**
[HP2/HP5](hosted-prediction-contract.md) applies this same construction
contract to guest correction. Retain an admitted correction outside the
population that native restore may replace. Resolve its stable occurrence
after restore, then rebind affected transport attachments from `RoomRestore`
or the construction receipt; preserve the in-place path.

Native recipe/provenance, current form and current control assignment are
different inputs. A received transport entity or matching signature is not
a native construction receipt. Prove an unpredicted host projectile through
the existing native constructor, then predicted adoption when that profile
supports spawning. Exact transport rebinding after recreation remains a
native-link proof. The first fixed-body prediction slice can reject that
population change without introducing a second construction transaction.

## Native continuation after destructive restore

**State:** done. `cf5f113fc` (2026-12-01, schema 562) saves the lift's platform key with its occurrence (`entity.mechanism_lift`, a component value row beside its enrollment), and the rollback coverage waiver is gone. The finding below is kept as the record.

**DONE 2026-12-04: native acceptance**
(`a_lift_recreated_by_a_room_restore_takes_its_row_when_retired`, in
[`a_guests_room_rewinds_on_the_host`](../../../game/ambition_app/tests/a_guests_room_rewinds_on_the_host.rs)).
A room script in Bob's guest room makes two lifts through `create_mechanism`
and retires the first through `retire_creation`. On tick 130 its occurrence
is despawned and its platform row leaves; the sibling stays. Bob's inputs
reach the host ten frames late. His direction at tick 128 rewinds the room
from 128, before the retirement, and a second sample for 128 rewinds it from
128 again. The second restore uses the snapshot the first replay saved.
- Each restore recreates the retired lift, and each replay retires it
  again. An observer on `MechanismLift` removal during the replay reads the
  recreated occurrence's key, which names the first lift's row. The row
  leaves; the sibling's occurrence and row stay.
- Rewinds from 134 and 135, after the retirement, restore the sibling in
  place and retire nothing.
- A forward-only run with the same final inputs and no rewinds ends with the
  same occurrences and platform rows in Bob's room, and the same bodies in
  the hub, which advanced alone.

The restore runs before `RoomReplay` is in scope, so the key is observed at
the replay's retirement rather than at its insertion. The GGRS mechanism
fixture (`scripted_mechanism`) remains the separate backend receipt.

**Lift row landed 2026-12-01.** `MechanismLift` now implements
`SnapshotState` (its `platform` key), and the world registration adds
`rollback_component_canonical` (`entity.mechanism_lift`) beside its
enrollment, as `MechanismDoor` declares. The construction-only waiver in
`rollback_coverage` is removed. The rollback schema is 562, with the codec
shape and wire-format baselines re-recorded. The native acceptance below
(two lifts through `create_mechanism`, retire, room replay restore, retire
again, a repeated restore) was not run. World 198 pass, as do 69 app tests,
`rollback_coverage` among them.

**Source `c903d99e8c2e`, reviewed 2026-11-29:** a recreated object
must retain the native state needed by its next operation. The first customer
is a scripted lift after a native room rewind. The
[W2 GGRS receipt](reusable-authored-world-composition.md#w2--bind-a-mechanism-with-different-domain-parts)
remains valid at its recorded scope. This review inspected source and ran a
small control-flow model; native room replay acceptance is still open.

The [room snapshot owner](../../../crates/ambition_platformer2d_runtime/src/rollback/room_snapshot.rs)
recreates a missing saved entity with `spawn_empty`, restores its registered
component value rows, and maps saved entity references to the new stand-ins.
The [hosted replay caller](../../../crates/ambition_hosted_world/src/room_rollback.rs)
then runs the room again. Neither step reruns an actor construction recipe.
This path must preserve three distinct obligations:

| Obligation | Required result |
| --- | --- |
| Enrollment | The occurrence participates in the selected rollback backend. `require_rollback` alone does not save component values. |
| Native value restoration | A recreated occurrence receives the state needed by its next native operation, including immutable lifetime links. |
| Derived publication | A declared projection is rebuilt from restored authority before its readers run. A derived-state declaration alone does not perform that rebuild. |

The [world registration](../../../crates/ambition_platformer2d_world/src/rooms/rollback.rs)
enrolls `MechanismLift` but gives it no component value row. It does save the
room's `MovingPlatformSet`. The
[lift constructor](../../../crates/ambition_platformer2d_construction/src/lib.rs)
inserts `MechanismLift { platform }`; its field names the physical platform
row. The [platform owner](../../../crates/ambition_platformer2d_world/src/platforms/mod.rs)
uses that facet in `a_retired_lift_leaves_its_room` to remove the named row
when the occurrence leaves.

After a saved lift is retired and its room is restored, the physical platform
row returns. The occurrence's registered identity, room and creator rows can
also return, but its `MechanismLift` facet has no restoration path. A later
`retire_creation` can resolve and remove that occurrence without running the
missing facet's removal observer. The physical platform can then remain.
An in-place rewind does not expose this gap: the original entity still holds
the field that construction inserted.

**Owner and deletion boundary.** Keep the correction in the world domain.
Retain the platform key through a component value registration that feeds
both registrars' native room rows, beside the existing enrollment. The nearby
`MechanismDoor` already declares both. Remove the specific construction-only
`MechanismLift` waiver in
[rollback coverage](../../../game/ambition_app/tests/rollback_coverage.rs)
once the row exists. A value written only at construction can still be needed
after the entity that held it has been destroyed. This is a bounded lifetime
correction, not a new whole-engine snapshot census.

Keep the generic snapshot owner free of concrete actor types. Do not solve
this by calling constructors on every restored entity: construction can mint
identities, add children and publish effects. Any future recipe-based restore
must prove those effects occur once and that saved identities survive. This
lift needs its saved native key, not another construction transaction.

**Native acceptance.** Use the installed mechanism capability and its real
registration. A fixture that manually registers the missing row does not
test this seam.

1. Create two lifts through `create_mechanism`. Save their room after native
   construction completes. Retire the first through `retire_creation` and
   verify that its platform row leaves while the sibling remains.
2. Restore through the native room replay path. Inspect the restored key
   before historical execution, or use a corrected history that omits the
   first retirement. Resolve the surviving lift's original object reference
   and retire it again. Its physical row must leave; the sibling must remain.
   If replay repeats the original retirement, the lift must instead be gone
   at replay's end; do not assert that a correctly retired lift still exists.
3. Restore the same saved snapshot a second time and retire the recreated
   lift again. Preserve the existing repeated-restore stand-in mapping.
4. Keep an in-place value-restore control and an independently advancing
   foreign room. Its population and platform state must match a forward-only
   control after the target room's restoration. Retain the GGRS mechanism
   fixture as a separate backend receipt.

Preserve carried-row selection: a room without scripted lifts needs no lift
value slice. Add no per-tick reconstruction, global platform-key scan, or
whole-world component copy. Prepared authored catalogs remain shared; the
new historical value is the lifetime link on each actual lift occurrence.

## Open item recipe and capture completion

[IR1–IR4](item-recipes-and-live-continuity.md) are complete (2026-11-24),
rechecked at `c903d99e8c2e` on 2026-11-29. The retained item recipe carries
canonical extent through both reconstruction roads. Ordinary continuity reads
the native retained recipes; save rows are their export. Current pose stays
in the live body and is captured at the declared lifecycle and output cuts.
Preserve those receipts, item-center/body-feet conventions, target-input
revalidation and the accepted checkpoint's pinned inputs.

The remaining [creator-sequence handoff](item-recipes-and-live-continuity.md#reseed-a-rebuilt-creator-from-the-admitted-item-horizon)
is a different continuation input. Ordinary reconstruction can restore a
post-checkpoint child from current recipes while its rebuilt creator starts
from a counter floored only by checkpoint recipes. The next throw can reuse
that child's identity. Raise the new root's counter from the same admitted
item horizon used by this construction, preserving any existing constructor
reservation. Do not scan arbitrary live descendants during replay or reset
already-live counters from a later horizon. This belongs in the current
construction/item boundary, with no second constructor or publication bracket.

## Open native summon completion

[AC1](native-action-completion.md#ac1--complete-summons-from-the-construction-receipt)
completes the relation between an admitted summon and its result. The ride
adapter predicts the shared allocator's next ID from only its own requests,
then polls existence. Mixed native/portable summons can make that prediction
name another body. The executor already has the exact `ConstructionReceipt`.
Retain it for reservation, birth statuses and the result subject, then publish
completion after initialization and counter advance.

The receipt proves which root was allocated, not that an unsupported recipe
populated it. Move the current limbed-minion refusal into preflight before
birth. This bounded correction keeps current whole-batch refusal and the
existing construction guarantees. Boarding and later survival remain mount
lifetime decisions. No second allocator or constructor is needed.

## Linked domain inputs, one construction transaction

**Planned 2026-11-21:** [capability linking and prepared facets](capability-linking-and-prepared-facets.md)
changes what the existing constructor consumes. Selected domain owners bind
their immutable facets against one definition identity and generation. The
construction coordinator receives those proved inputs; it does not add a
new catalog field and fallback path for each capability.

The current candidate bracket remains the authority for entity allocation,
relationship closure, verification and publication. A domain facet may
contribute typed construction work, but it cannot publish its part early or
look up a newer catalog during the transaction. Omitted domains contribute
no work. An authored reference to omitted support refuses before mutation.
The absence of a boss service must not require a dummy BossCatalog solely
to run a common body constructor.

One body still uses one coordinated construction path. Splitting prepared
facts by owner does not authorize separate player, enemy, boss or form
builders, independent plugin spawn callbacks, or a general TypeId lookup
service. Use the existing BOSS-CHARACTER common seed as a customer.

For a repeated authored structure, bind local child keys and explicit external
slots through the existing construction reference pass; see
[reusable world composition](reusable-authored-world-composition.md).
Definition identity, local binding names, live occurrence identity and Bevy
Entity handles remain distinct.

Candidate publication and [cross-history gameplay commit](causal-world-commit.md)
share the need for pinned inputs, but they are different protocols. Do not
turn them into one generic transaction engine.

## Construction phases and visibility

Domain plans resolve typed parameters and references. Authoring adapters such as
LDtk lower into those values; the generic geometry owner does not import character
catalogs to answer placements. No universal recipe enum or string/TypeId executable
registry is introduced.

| Phase | Required behavior |
| --- | --- |
| Prepare | Resolve immutable content and pinned continuity; determine exact intended population |
| Admit | Check installed domain support, source identity, scope and lifecycle authorization |
| Draft | Produce typed candidate state and relationship/resource changes without live mutation |
| Verify | Check the supported candidate's invariants and full relationship closure |
| Publish | Materialize/select at the declared visibility barrier; establish the timeline baseline |
| Retire | Release only obsolete owners, instances and attempt resources |

Room and session construction run these stages through the A10 candidate
bracket below. Plugins outside that bracket keep explicit fail-stop behavior on
post-commit defects.

Prepared values may share immutable memory. Runtime callbacks, live resources and
registered state are not portable artifact payloads. Candidate building must not
call a publishing function and later attempt to undo it.

## A10 - candidate world publication

**State:** closed at room and session scope. A failed candidate world leaves the
playable world N intact and unchanged. The queue's A10 row lists the acceptance
arms. [Generation/reload](content-generation-and-reload.md) owns the candidate
seal and activation state machine; this section states the construction model that
all roads now use.

### Ownership model

```text
CANDIDATE SESSION                          CANDIDATE ROOM
CandidateSessionRoot + InactiveCandidate   every root minted InactiveCandidate
  + SessionScopedEntity(scope) on every      and stamped with the lane
    entity spawned through                   TransactionId
    SessionSpawnScope::candidate(scope)
  + ActiveContentBinding on the root       + PendingWorldReplacement,
  + the world bundle on the root             FrozenPublicationEffects and
  + process projections held as data in      CustodyHandoffs on the
    CandidateSessionPublication              RoomPublication entity
```

- **Visibility.** `InactiveCandidate` is a registered Bevy disabling component and
  is `pub(crate)` to `shared_tangle`. `SessionSpawnScope::apply_to` applies it to
  every entity a candidate session spawns. Hiding the root alone is not enough:
  disabling components do not inherit through ownership.
  `a_hidden_candidate_session_is_invisible_to_the_live_world_and_visible_to_its_transaction`
  pins this. Two facts depend on it: the session root's `SimId` is a constant
  (`SimId::singleton("session", "root")`), which is sound only because one root is
  visible; and the session-activation reset's rollback waiver holds because the
  incoming root is hidden until adoption.
- **Staged state lives on the publication**, not in a process global. A domain
  that needs candidate-owned state holds it as a component on the
  `RoomPublication` entity. Publication adopts it; both refusal arms remove it
  explicitly (the publication entity has no `TransactionId`, so
  `retire_candidate` does not reach it).
- **Supersession** is a baseline declaration: `TransactionBaseline::superseding`
  states that the live body stands until publication. `PublicationEffects`
  carries `supersedes` (with a `DepartureAuthority` of `Publication` or
  `Custodian`), `retires` and `owners`. Custody handoffs record the holder and
  item spec when the supersession is declared, and publication drains them on
  every path.
- **What a candidate session owns:** room state, geometry, moving-platform state,
  content binding, prepared content, `SessionMechanics`, the player's mechanical
  transition state, construction roots, its minted durable horizon
  (`CandidateDurableHorizon::minted`) and its scope reservation. These are
  installed by adoption. `PlatformerSessionBuilder` holds no live durable
  resource, so candidate construction cannot read one.

### Verification

`project_post_publication_roster` builds live − declared retirements − superseded
live bodies + this publication's owned candidates. `verify_projected_roster`
checks: one authoritative occupant per identity (a declared deferred pair of two
is admitted, a third holder is not); no unowned candidate; every declared
supersession has both participants; and the roster invariants of
`verify_committed_roster`. `verify_staged_world` checks the non-entity world the
publication would install, and `apply_world_replacement` applies to the same
entity that was verified. The commit boundary compares the plan's generation with
the `ActiveContentBinding` on the target root.

There is no extra endpoint check for relations minted within one construction
receipt: `ConstructionPlan::commit` resolves both endpoints from that receipt,
and any other endpoint is `unreachable!`. Keep this local proof. If a planned
new relation gains an external live endpoint, verify that endpoint too.

It does not prove validity of **existing** relations touching retained arrivals
or retiring bodies. The `00bf92c22142` audit found capture room splits,
possession return homes left in retained sources, and handoffs that resolve a
holder by bare authored ID. [REL3/REL4](relationship-endpoints-and-transitions.md#rel3--prepare-a-transfer-cohort-and-native-relation-dispositions)
add native disposition of those relations at final acceptance. The actual
cohort precedes source retention and history-footprint decisions. An accepted
intent slot is not permission to release a relation before publication.

`stage::construct_room_candidate` is one exclusive-world command that consults
`opening_refused` and builds nothing when the opening refused. A refusal that has
to be repaired afterwards is not a refusal: hooks and observers run during command
application.

### Publication boundary

One authority per level, in fixed order, inside one exclusive-world call:

```text
ROOM      publish_candidate -> apply_world_replacement -> retire_superseded
SESSION   install the aggregate's projections -> publish_candidate_session
CALLERS   every effect that means the operation happened is queued behind
          publication_succeeded(P)
```

- Each publication primitive has one production call site.
  `only-the-publication-authority-publishes-a-candidate` and
  `only-the-candidate-builder-hides-a-root` in `check_absence_contracts.py` keep it
  so. `apply_world_replacement` is private to its file.
- A room published inside a pending candidate session freezes the effects it owes
  the world outside its population (`FrozenPublicationEffects`), and
  `PreparedCandidateSession::adopt` finalizes them. `RoomLoaded` is such an effect:
  it voids checksummed pending hits.
- A road's effects include everything the system does, not only the writes inside
  its transaction. Developer status messages and rollback restarts are effects.
  Audit the whole system when you add a road.
- Planned endpoint disposition obeys this same boundary: finish all refusal
  checks first, execute native releases while source context exists, and make
  those writes visible before endpoint retirement or new-room readers. Keep
  the final application preflight in scope: `apply_world_replacement` still
  checks arrivals and publication sinks after promotion starts. A new release
  placed at the earlier promotion seam would be too early. Keep
  external effects of candidate sessions frozen until their actual adoption.
  A scoped holder handoff follows an explicit accepted successor, never a
  global `SimId` scan. These are new customers of A10, not a second publication
  protocol or a reopen of its completed demolition.
- There is one activation road: an activation with no prepared candidate panics.

### Candidate session exits

A candidate session has exactly four exits:

```text
ADOPTED      publish_candidate_session   (the gate said Admit)
REFUSED      discard_candidate_session   (the gate said Refuse)
SUPERSEDED   discard_candidate_session   (a later pending route replaced it)
ABANDONED    discard_candidate_session   (ShellCommand::CancelPending ended it)
```

`discard_abandoned_candidate` handles the last two at the head of the preparer.
The slot is emptied by a discard, never by an assignment. Each exit owes four
releases: the candidate's entities, its publication receipt, its scope reservation
(`ReservedGameplayScopes::release`), and its gate registration, route hold first
and evaluator second. If you add an exit, check all four.

When a lifecycle moves from a call bracket into a resource that spans frames,
enumerate its exits: the compiler no longer shows them. `construction::outstanding_candidates`
and `rooms::outstanding_publications` count leftovers; arms assert both are 0
after a cancelled candidate and after a committed reload, with a positive control
while the candidate stands.

For each `debug_assert`, read the line after it:

```text
unreachable, or a contract the types enforce   -> debug_assert
control continues and picks an answer          -> log it as well (keep the assert)
control continues into data loss               -> handle it: discard, refuse, error
```

### Open items beside A10

- **Refused door feedback (design question).** A refused room transition cancels
  cleanly on both hosts, but the player gets no signal; only a `warn!` and a
  `room_commit_refused` world-log line. Ask the maintainer what a player should
  see (nothing, a diegetic refusal, or a developer-only overlay) before building
  anything. Refusals do not occur on shipped roads today.
- **Save-described mint fixture.** The positive half of "a candidate's first room
  rebuilds a save-described mint" has no witness. It needs a save whose ledger,
  custody and minted rows describe a mint the start room reinstates.
- `DepartureAuthority::Custodian` remains a defensive fallback for a hand the world
  cannot resolve; the production witness asserts `left_to_custodian == 0`.
- The first room of the shipped app cannot be made to refuse (its binding is
  written from its own plan), so session-scope refusal is witnessed through a
  handoff instead.

Out of scope: peer-stable identity (ID-PEER), general native-plugin undo and
arbitrary schema migration. Unexpected native panic, allocator exhaustion or unsafe
plugin mutation remains an engine fault; do not convert it into a successful
refusal. If a fallback reconstructs the pinned old scenario, label it recovered,
not unchanged.

## Autonomous transfer and dormant admission

The [cross-room review](cross-room-travel-and-custody.md), at engine
`fd607443742c`, distinguishes direct transfer between live rooms from room
construction. Direction and errands can restamp and transit a body without
candidate publication. Keep that cheap road, but require the same truthful
native admission facts before it mutates membership, pose or relations.

Resolve the destination occurrence and prepare the actual required body
configuration. A valid root point does not admit its attached mount or
limbs. Current direct paths use the nominal door arrival without checking
destination space. Participant staging does more, but `validated_spawn`
returns its base when no fit exists; it is not a fallible proof of admission.
Use actual native geometry and an explicit bounded placement/refusal policy.
Then apply through the existing body transit and relation owners.

For dormant travel, prepare each required member's supported obligation
before retiring any live member. A root Placed row does not reconstruct
its held goods or a SessionOnly mount graph. The first correction may
refuse unsupported groups with a native result. Keep the completed lone
durable-body booking and IR1–IR4 recipe construction. Terminal scene exit
is a separate declared disposition, not a fallback for ambiguous routing.

The accepted transfer also supplies the affected room histories to
[ISL-3](island-rollback-and-compact-peer-input.md#autonomous-travel-must-publish-through-the-same-history-cut).
This does not require a new session, a global rebase, asset readiness for an
already-live destination or another construction protocol. Test the native
NPC carrying a physical item, source retirement/re-entry and destination
replay; a manually restamped fixture does not establish this boundary.

## The session edge

A session starts from nothing the last one left: a session that follows
another is equal, on every tick from 0, to the first session of a fresh host
with the same save. The rules:

- **What a session spawns as it runs ends with it.** A run-time spawn takes its
  session scope (`spawn_room_in_session` with `SessionCommands::spawn_scope()`).
  The plain-`Commands` road `SpawnScopedExt` is deleted. ⚠ No source guard <!-- cite-ok: a deleted name -->
  forbids a plain `spawn` that names `RoomScopedEntity` by hand; the witness
  asks a running world for each room-scoped entity with no session owner.
- **Channels end at the activation.** Every simulation channel a domain
  declares to the rollback census is emptied (`lifecycle::session_messages`).
  Each presentation channel ends too (`end_presentation_effects_with_their_session`;
  a new family ends by default). `OwnedSfxMessage` crosses, because its reader
  plays only for the live audio owner. The camera rests
  (`rest_the_camera_on_activation`).
- **Session state resets at the activation.** The domain that owns a
  session-lived resource declares it (`DomainDeclaration::session`,
  `reset_with_each_session::<T>`), among them portal frames
  (`PortalDomain`), the life ledger (`ActorDomain`) and the cut-rope
  heavy-object cycle (`CutRopeDomain`). An owner whose reset is not a default
  resets it itself in `SessionScopeSet::Activate`: every per-attempt ledger
  (`install_attempt_scoped` registers `forget_attempts_on_activation`).
- **A session is built from its own experience's save.** Persistence prepares
  it (`prepare_the_save_of`); the builder reads it through `CandidateSave`, and
  the first room's fates are a stated value. A candidate remembers the save it
  was built from (`PreparedFromSave`); `candidate_session_gate` discards a
  stale one, and `advance_pending_route` asks each gate on each frame the route
  waits (Q118).
- **A session begins with the bag its experience declares**
  (`PlatformerExperienceAuthoring::with_initial_inventory`, installed by
  `StartingBag::begin_the_session`); a persisted inventory overlays it.
- **Host configuration is not session state.** `FriendlyFire`, `RegimePolicy`
  and `FactionRelations` cross the edge on purpose.
  `scripts/checks/check_host_configuration_has_no_session_writer.py` fails when a
  system writes one inside a session; it must then join the reset.
- **The timeline starts with the session world.**
  `rollback::start_the_timeline_with_the_session_world` orders the maintainer
  after the providers; every rollback composer calls it.

Witnesses are in `game/ambition_app/tests/shell_host_lifecycle.rs`
(`what_a_session_spawned_and_cycled_does_not_reach_the_next_session`,
`a_session_that_follows_another_starts_as_a_fresh_hosts_does`,
`an_effect_that_a_session_asked_for_is_not_presented_by_the_next`,
`a_session_prepared_while_another_experience_plays_is_built_from_its_own_save`,
`each_experience_begins_with_its_own_bag`,
`a_block_broken_in_one_session_is_whole_in_the_next`,
`the_victory_npc_of_a_cleared_boss_ends_with_its_session`),
`a_session_that_replaces_its_own_experience_is_built_from_the_save_at_its_adoption`
and `id_peer_audit::a_new_session_starts_at_the_neutral_pace_with_an_empty_clock_bus`.

Named limits, not measured or not built:

- A shell App that lowers a composition-level bag into its one experience. No
  composition builds one; one that did would get an error at preparation.
- A content reload that changes item uniqueness between a candidate's
  preparation and its adoption (the bag is built from the catalog at
  preparation).
- A save that changes on each frame would hold the route for as long as it
  changes. No save field does that.
- For two peers, a door plan lowers from this host's save
  (`minted_baseline_from_save`); it must lower from a horizon the peers agree
  on ([netcode](netcode.md)).
- The pocket demo composes the shell with no rollback backend, so it has no
  maintainer to order.

## Rollback, persistence and multiple rooms

The existing confirmed room transition starts a new baseline; snapshots do not
silently cross that boundary. Eager and rollback hosts use the same construction
semantics but different authorization. A local synchronous test is not proof of
an external peer barrier.

A8 extends scoped population semantics to two simultaneous instances. Q109
(2026-10-03) keeps the room occurrence out of `SimId`: `SimId` is the authored
identity, and `(LiveRoomInstance, SimId)` names one live occurrence. Membership
changes must retain unaffected instances while establishing a coherent session
baseline. Do not implement this by clearing every room or creating a separate
simulation for each local camera. The one-instance profile uses the same path.

Durable save data is product state, not opaque ECS snapshots. Item/wallet restore
may need an existing body; that does not justify creating an incorrect room first
and repairing its authoritative occurrence population later. Adopt the pinned
facts before the constructor whose population they control.

Do not assert whole-save equality across replay: session progression may correctly
survive while attempt-local facts retract. Tests compare each owner's declared
retention semantics and the later door/dialogue/combat observations that consume
those facts, not only final entity counts.

## Convergence receipts

| Row | Established direction and standing constraint |
| --- | --- |
| C1 | Retention classes are explicit at lifecycle boundaries, including room residence and custody |
| C2 | Replay consumes canonical construction; acceptance follows the actually controlled body and excludes duplicate carried objects |
| C3 | The saved occurrence ledger is adopted at activation before initial construction; keep the every-frame interim-population witness |
| C4 | Eager/headless and confirmed rollback hosts consume the same prepared construction semantics |
| C5 | External/P2P lifecycle coordination remains a real-transport task; do not substitute local sync testing for it |

Checkpoint restoration reads A1's accepted, pinned inputs; the
[A1 matrix](checkpoint-restoration-protocol.md) owns its witnesses. Only room and
session construction are reversible; other domain application after the commit
is fail-closed.

## Existing test entry points and new evidence

Start in `game/ambition_app/tests/canonical_reconstitution.rs` and
`game/ambition_app/tests/rollback_lifecycle_reset.rs`. Reuse the existing app_it
module registration rather than create another integration executable.

Useful controls include the nonempty population premise, room leave/return, same
room replay, actually controlled body, carried object retention, relocated authored
occurrence, replayed attempt residue, and session progress. Preserve
`a_load_never_authors_the_occurrence_it_is_about_to_suppress` as the startup control.

New FI4 adds supported candidate isolation and repeated reload. New FI9 adds duplicate
room definitions, independent teardown and active/dormant work accounting. Poison
one obligation at a time: early retirement, stale pin, missing occurrence input,
foreign resource mutation, wrong scope or premature effect. An empty census or an
endpoint-only check cannot prove the intermediate population was safe.

## Exit

Every supported lifecycle path uses one set of domain constructors, pinned accepted
inputs, explicit retention, coherent publication and correct replay ownership.
Reload safety is demonstrated for the migrated path. General native-plugin undo,
arbitrary schema migration and peer coordination are not implied by that result.

## Portal leases at lifecycle boundaries

[Portal P1](portal-parts-similarity-and-chirality.md) makes portal lease residence
explicit. Moving a body and its custody closure does not transfer physical
endpoints left in the old room. The portal owner must retire or explicitly
rebind that lease at the admitted transition. Pending compulsory closure has
portal/room ownership, so the caster's retirement does not erase the data
needed to settle old material. Keep source residency until settlement, or
refuse travel before the lifecycle commit; never publish a partial handoff.

A scoped room replay retains its room through the native clear request.
Mechanical generation replacement still uses the existing hidden-candidate
publication. Local topology edits reuse their own accepted relation boundary;
they do not create another session-construction protocol.
