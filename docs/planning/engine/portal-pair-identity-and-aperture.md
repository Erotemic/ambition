# Portal connections: identity, topology edits and lifetime

**State:** stable channel assignment, held pair ports and the bounded P1 and
T3 receipts below are built. Connection identity, general edit admission and
the remaining lifetime work are **PLANNED**. Source review: 2026-11-29.
**Delivery owner:** [portal parts and similarity](portal-parts-similarity-and-chirality.md),
under [PORTAL-SIMILARITY](../queue.md#portal-similarity--canonical-parts-and-scaled-mirror-portals).
This page owns the topology detail, not a second delivery campaign.

This revision reviews implementation `c903d99e8c2e`. No runtime change, build,
benchmark or native reproduction was performed by this review. The remaining
failure scenarios are derived from the named production paths. Existing test
receipts prove only the cases they exercised. The
[current review](portal-implementation-review.md#r5--retain-held-pair-lifetime-and-request-identity)
owns the bounded held-lifetime follow-through.

## Decision

A physical portal is a connection with two directed ends, one live physical
residence and an explicit lifetime source. Its endpoint geometry can move.
Its color and its address in a query snapshot are separate facts.

The portal domain owns which connections are admitted and how they change.
The material owner supplies occupancy and geometric admission. Source adapters
state placement and lifetime intent. Presentation reads the accepted result.
No domain independently reconstructs the connection from colors or positions.

Use the existing room, occurrence, construction and rollback contracts. This
requires no universal scene graph, entity registry, spatial link database or
new public type names before the first migrated callers prove the boundary.

## Current implementation and retained receipts

- `ambition_portal2d::resolve_portal_links` keeps each living link group's
  channel pair and each endpoint's assigned role. Another group's arrival or
  removal does not renumber it. Position selects roles only at first assignment.
- Capacity is 63 explicit link groups **per live room**. A further group gets
  dead channel 255. Authored `c128` and above are refused. The October 12
  insertion, role-crossing and per-room capacity witnesses remain useful.
- `HeldPortalPairPort` and its domain adapter are built. GNU-ton, GNU2 and the
  Smash recovery use the port. `PortalLook` separates their look from pairing.
  The earlier plan to add this port is complete.
- Each endpoint keeps its full authored aperture. Unequal endpoints use the
  directed similarity ratio. The old derived-minimum aperture rule and its
  witnesses are historical; they are not future acceptance criteria.
- Room-scoped host attribution, carves, transit and portal-frame retraction
  exist. `PortalFramesInRooms` restores changed history for a room rewind.
- Transit, backside, cooldown and frame history still refer to channels.
  Stability while a pair lives does not prove continuity across its retirement,
  slot reuse, room transfer or replacement.

Source: [`link.rs`](../../../crates/ambition_portal2d/src/link.rs),
[`extension.rs`](../../../crates/ambition_portal2d/src/extension.rs),
[`types.rs`](../../../crates/ambition_portal2d/src/types.rs),
[`eviction.rs`](../../../crates/ambition_portal2d/src/eviction.rs).
The [main owner](portal-parts-similarity-and-chirality.md) records the material,
chirality and moving-frame implementation scope.

## The missing relation identity

The same physical relation currently acquires several different keys:

| Current key | Reader or producer | Limit of its meaning |
| --- | --- | --- |
| Hash of `PortalSchema.link` | `PortalLink`, `resolve_portal_links` | Unqualified authored name grouped within a live room |
| `PortalChannel` | Transit, backside, cooldown, host depth, frame history | Reusable channel slot; also carries visual history |
| Index from `links.len()` | `BodyGeometry::add_pair_with_steps` | Address within that publication's links |
| Index from position-sorted ends | `raycast_through_portals` | Independently numbered raycast snapshot |
| Equal aperture values | `add_straddler`, `prepare_body_crossing` | Join by mutable geometry |
| Exit point inside an end's box | Held close-on-use adapter | Inferred identity of the pair used |

Keep authored definition, persistent control/source slot, admitted connection
incarnation, endpoint role, placement revision, snapshot address and look
distinct. A local pair name resolves within its assembly. A live incarnation
includes its source and room lifetime; A/B is an explicit role. Use existing
occurrence vocabulary, not entity allocation or registration order.

Continuous host motion retains the incarnation and varies its pose sample.
A gun refire may retain the control slot and A/B role. Its discontinuous
physical binding must either renew the incarnation or publish an explicit
placement revision. No old straddle, cooldown or history may silently resolve
to a different opening. Retiring then reopening a slot cannot alias the old
physical binding merely because its slot or dense address was reused.

Publish accepted directed adjacency once for its consumers. Keep structural
relations separate from the endpoint pose samples that change each tick.
Pure kernels may use compact indices, but an index is valid only with its
snapshot. Retained paths, outcomes, refusals and views must retain or resolve
their directed occurrence identity. No reader joins links by equal geometry.

When raycasts adopt this snapshot and the connection's map convention, keep
their implemented initial-chart reach: each world segment spends
`world_distance / cumulative_scale`. Preserve deterministic first-hit order,
bounded traversal and an exact exit-face start without a world-unit advance.
The [aperture trace](../../../crates/ambition_platformer2d_core/src/cast/aperture.rs)
and its nearby-target/scaled-reach witnesses own that behavior.

Sources: [`BodyGeometry`](../../../crates/ambition_platformer2d_shared_tangle/src/body/geometry.rs),
[`passages.rs`](../../../crates/ambition_portal2d/src/passages.rs),
[`placement.rs`](../../../crates/ambition_portal2d/src/placement.rs),
[`transit.rs`](../../../crates/ambition_portal2d/src/transit.rs).

### T3 refinement — a publication replaces only its declared population

**DONE, 2026-11-27, `58bbf0d9`: scoped replacement inside the owner.**
`BodyGeometry::reset_apertures_except` replaces only the population a
publication covers. The portal publishers (`passages.rs`) read the run's
scope through `Publication`:

- A full live run replaces everything, as before.
- A run inside `RoomReplay` replaces the replayed room's links and the
  entries of the bodies it can see.
- It keeps each other room's links, and the budget, closed links and
  straddle of each hidden (`Disabled`) body.
- `AdmittedPortals` keeps the hidden rooms' portals the same way.
- The sole room is not rewritten from the one room a replay can see.

The recorded temporary publisher probe used two rooms, each with a pair,
straddler and body budget. Without replay scope, B lost its publication;
with replay scope for A, B stayed intact before another full tick. The probe
was deleted. This review checked the implementation and did not rerun it.
Visible portal-disabled rooms still clear their own old state.

**Standing contract:** replace only the declared population and simulation
cut. Hidden foreign rooms are not retired or empty rooms. Room retirement
must remove its entries. Preserve pre-motion aperture admission separately
from post-motion occupancy refresh. Do not use an unscoped local query as a
wildcard over room-owned geometry. Do not restore the old whole resource or
rely on the next full tick to repair a publication visible to readers.

This completes the partial-replay replacement fix. T3's stronger shared
adjacency identity remains open: retained readers must bind compact indices
to the accepted publication, rather than independently enumerate links or
join them by current geometry. Use the existing room and restore contracts;
no generic publication registry is required. Measure rows rebuilt or copied
before claiming a speed gain.

[ISL](island-rollback-and-compact-peer-input.md#derived-publication-during-partial-replay)
owns replay integration. Keep its completed writer-classification receipt:
being derived permits reconstruction, but reconstruction is valid only for
the population and cut it actually covered.

### The connection owns its map convention

The [2026-08-08 maintainer decision](../maintainer-decisions.md) requires
authored portal orientation per portal, not a global setting. The November 6
similarity decision did not replace that rule. Bind the map convention in the
prepared connection, with its endpoint geometry. At each sample the reverse
map is the mathematical inverse of the forward map; it is not an independently
selected policy. A game can supply an authored default while each admitted
connection records its resolved choice.

**Receipts, 2026-12-05.** The query-global convention is gone. Each
`PortalLink` and `PortalLinkPose` carries its connection's convention, and
`BodyGeometry`, `MotionAdmission` and the casts take it from there. A portal
states a `PortalConventionPolicy`: `Rotation` (the authored default),
`Reflection` or `Automatic` (the default of a gun's pair). An authored portal
names it in an optional LDtk `convention` field. `resolve_portal_connections`
runs in `PortalSet::Pose` after link resolution. It establishes each pair's
`PortalConnection` (partner entity and convention, on both ends, under
rollback with entity mapping) and writes the convention on both
`PlacedPortal`s. An automatic connection reads `GravityCtx::dir_at` on each
end's open side, once. It reflects when `dot(us, ts) * dot(ud, td) > 0`, and
it rotates on a tie or with no gravity. A connection keeps its convention while
both ends name each other, whatever the hosts or gravity do afterwards. A new
partner entity is a new connection. A lone end keeps the convention it was
last admitted with. `PortalTuning.convention_override` is the developer
override. Changing it re-establishes every connection. Carry, view cones,
camera continuity and the capture tools read the pair's convention. Guards:
`connection::tests`.

Changing convention is a topology/map edit. Query and view consumers read that
connection's resolved map. Adding an authored field alone cannot make
mixed-convention paths correct.

Held movement is another consumer of the accepted map.
[IN2](participant-action-system.md#in2--resolve-the-input-frame-before-applying-a-physical-constraint)
resolves body-relative input before a world-space emergence constraint and
retains the transit's mapping for continuation. A later global setting must
not reinterpret an old transit. Keep dimensionless stick magnitude and
per-verb policy separate from the portal's physical similarity transform.

## Edits of topology are one domain operation

Opening, replacement, resizing, release, owner loss and host loss change a
connection. The accepted old state must stay available until the change is
admitted and its material consequences have settled.

**P1 receipts, 2026-11-22:** `278eb575` makes the overlap list omit a pair
released in the same lowering, so a replacement at the same place opens.
`fd52cc04` removes matching room-local cooldowns when that release retires the
pair. Guards: `a_pair_asked_where_a_released_pair_was_opens_the_same_tick` and
`a_released_pair_ends_the_cooldowns_that_name_it`. Keep both controls.

The next bounded customer is a held update that fizzles against another pair.
In `extension.rs`, released-pair cooldown cleanup runs before the submitted
updates. The later fizzle branch despawns both ends without contributing to
that cleanup. A new pair can reuse their channels while the old cooldown
still names them. The overlap upkeep then suppresses `Begin` for the new pair
by channel (`transit.rs` to `placement.rs`); this does not establish that every
M2 movement-kernel crossing is blocked. Route every accepted retirement through
one owner result before cleanup and publication. Preserve deliberate fizzle
policy and the existing invalid-update rule which keeps the accepted pair.
See [R5](portal-implementation-review.md#r5--retain-held-pair-lifetime-and-request-identity).

The operation must:

1. Collect the source's desired removals, replacements and additions against
   one accepted version. A retiring predecessor is part of its replacement,
   not an unrelated obstacle. Contending sources have deterministic precedence.
2. Validate the complete candidate pair, residence, overlap, finite geometry
   and capacity before changing live endpoints. Distinguish an invalid request
   that preserves the old pair from an accepted game policy that fizzles it.
3. Ask the material owner about occupancy and the consequences of the edit.
   Canonical limbs, attachments and chained paths count. A root's single
   `PortalTransit` latch cannot prove that every directed connection is empty.
4. Retain the old accepted relation, endpoint samples and affected occupancy
   through drain or eviction. Do not delete the ends first and reconstruct the
   closing material from a new pose, reused channel or new map.
5. Publish endpoints, relation and applied result together. Deferred command
   timing cannot expose one end, a stale relation, or a false open result.

Closure policy remains explicit. The current held release may drain existing
occupants; a forced close may use the portal-close eviction authority. A
future lethal close is a different policy, not a side effect of dropping data.
A draining connection stops new admissions while preserving the map needed by
material already through it. If that cannot be represented, refuse the edit
and keep the accepted state. Do not add geometry-repair pushout elsewhere.

A resize is an edit even when it grows an end. Changing only one aperture
changes the ratio and thus the map of existing material. The current held
adapter delays shrink while a root straddles but permits growth. This is not
proof of valid continuous material motion for an arbitrary animated ratio.
The material owner must admit the change or retain the previous map.

### Publication timing and truthful outcomes

The host gives each edit an effective physical instant as well as a publication
boundary. A phase is not a fraction of the tick. `boss_conduct` currently runs
in `WorldPrepSet::AfterIntegrate`; `technique_execution` runs in
`CombatSet::ContentSpecials`. Both consume requests this tick. Consumption does
not make a late request effective in an interval that has already passed.

An edit published after full body integration takes effect at tick-end for
any full-tick trace. An opening exists at that boundary and may be presented
there; an earlier interval cannot traverse it. A source created at tick-end
has its admitted birth pose and starts its lifetime there, with no earlier
travel. An instantaneous effect may query that boundary. A deactivation at
tick-end retains the old relation for completed paths and their later readers.
Edits prepared before motion can govern that motion; no blanket next-tick
delay is required.

A later-scheduled projectile tracing the full tick must use the topology that
was effective during that interval. If a conducted pair must affect an
interval before tick-end, produce its request earlier or explicitly split
physical time and the affected motion. A new phase snapshot alone does not
establish causality. Name the time of each segment and retain its relation
sample; test this through the recovery and conducted-limb clients. Preserve
the port's same-tick consumption and make any changed effect timing explicit.

`held_pairs_of` reports each slot's `HeldPairOutcome` (port
`ambition.portal.held_pairs@2`, 2026-11-26): `open` only while both ends exist
and are joined off the dead channel, else `pending`; `closed_on_use` and
`fizzled` are held while the slot is asked; `refused_invalid` and
`refused_no_room` last one lowering, and the next ask is judged again. A
record's presence is not proof of an active connection. Since port version 3
(2026-11-30, portal R5) each slot also carries `request`: `applied`, or
`rejected_invalid` when an invalid update to a held pair was refused and the
accepted ends stayed, so a rejected update is not read as the pair's state.
Since version 4 (2026-11-30) a narrower opening asked while a body straddles
the pair reads `held_occupied`: the opening keeps its width until the pair is
empty. Witness:
`ambition_portal2d extension::tests::a_held_slot_reports_what_became_of_its_ask`.

The script path also exists. The Rhai module in
[`scripted_held_portal_pair.rs`](../../../game/ambition_app/tests/scripted_held_portal_pair.rs)
submits `held_portal_pair`, reads `held_portal_pairs`, branches on the outcome,
and releases by stopping its asks. Its integration test includes a sync-test
rollback check. This review inspected that test and did not run it.

The remaining result contract is about the request and its accepted binding.
An invalid update can leave the old pair open; a clamped occupied resize or a
destination ask waiting on an old source-room lease can also leave an old pair
open. That state does not say that the latest requested pose, size or residence
was applied. Extend the existing port only enough to identify that accepted
binding and distinguish an applied edit from a held or refused request. Start
with room transfer and occupied resize; do not add a second registry or a
global result type. [R5](portal-implementation-review.md#r5--retain-held-pair-lifetime-and-request-identity)
owns the bounded request follow-through.

Close-on-use consumes an outcome naming the exact directed occurrence. Specify
whether use means root completion or another material event. Do not infer use
from an exit point's overlap with the present endpoint box.

## Lifetime source is separate from physical residence

### Reset keeps its admitted scope

**DONE, 2026-11-22, `278eb575`:** the Ambition
[`reset adapter`](../../../game/ambition_content/src/portal/reset_adapter.rs)
carries the subject's room, or the sole live room, in `ClearPortals`.
[`clear_portals_on_reset`](../../../crates/ambition_portal2d/src/lifecycle.rs)
removes gun portals and cooldowns only in the reached scope. Authored portals
remain. The bridge tests cover known-room manual reset and whole-session New
Game. The old unit-scope loss is closed.

The current bridge uses whole-session `None` both for New Game and when it
cannot determine the room. This receipt does not prove that an ambiguous
multiroom request has explicit whole-session authority. Keep resolved scope
in the intended lifetime contract; do not reintroduce unit scope loss.

### Generator lifetime names its actual source

[`despawn_orphaned_portals`](../../../crates/ambition_portal2d/src/generator_lifecycle.rs)
collects a global set of generator pair numbers. A same-numbered generator in
another room can keep an orphaned pair alive. The inventory adapter gives a
new holder and a ground gun pair 0; `OwnedPortalPair` stays on the body after
the item leaves. This does not establish that a pair belongs to a gun occurrence.

State whether the source is an item occurrence, an actor capability or an
explicit shared room network. Then name that source and its residence. A
pickup, drop or stow changes custody or permission through that declared
policy. Matching a color number is not ownership. Do not assume the product
requires one unique pair for every physical gun.

### A room transfer cannot carry a hidden old-room connection

**P1 receipt, 2026-11-22, `fd52cc04`:** when both rooms and both endpoints
remain live and the pair is unoccupied, a changed holder room releases the
foreign pair and opens a new local pair. Guard:
`a_holder_that_changes_rooms_leaves_its_pair_behind_closed`. The continued
request no longer moves those foreign endpoints into destination coordinates.

**Source-derived follow-through, 2026-11-29:**
[`apply_world_replacement`](../../../crates/ambition_platformer2d_publication/src/transaction.rs)
can retire the source room while retaining its arrival body. Held ends are
room residents with `HeldPortalOf`, not custody, so that sweep despawns them;
the holder's `HeldPortalPairs` record remains. `extension.rs` infers a foreign
lease from the first end's room using `is_ok_and`. A missing end makes that
test false. A continued same-slot request retains the record, skips both
missing-end updates and never reaches creation. The current observation
correctly reports `pending`; it can remain pending until the module stops
asking. The retained-room test does not exercise this path. This is a source
trace, not a native reproduction performed by this review.

If the source room stays and a body straddles its pair, the adapter retains
that old pair and skips the destination request. Observation can still report
the old pair `open`, without identifying its source-room residence. Preserve
that occupied binding; do not move its ends to satisfy the new request.

Bind each connection lease to its physical residence independently of live
endpoint lookup. Settle or terminate source-room bindings before destination
use; a destination request creates a local occurrence. Reuse lifecycle
admission and custody hooks, not cleanup in every travel caller. A refused
transfer changes neither leases nor custody. Extend the existing transfer
guard with source retirement, an uninterrupted same-slot ask, an occupied
source and a refused-transfer control. Delete endpoint-room lookup as lease
authority. Keep the finite pending/drain result distinct from a missing-end
record that cannot make progress. This is
[R5](portal-implementation-review.md#r5--retain-held-pair-lifetime-and-request-identity).

Compulsory caster/host retirement cannot be handled by refusing an edit while
leaving ownership on a dead entity. Portal-domain closure state, owned by the
source room, must retain the old binding and material facts and may outlive
the caster. Before body/room retirement commits, settle each occupied binding
or give its drain an explicit owner and retained source-room residency. A room
with unresolved material cannot retire. If travel cannot meet this condition,
refuse or hold it before commit; never publish the destination and then try
to repair the source. Forced settlement is an admitted operation, not a later
best-effort cleanup. Retire old data only after its consumers finish.

A draining relation still uses the operational topology budget. Retained
closed samples use a separate bounded query/replay lifetime; freeing a visual
slot does not release material or history that still refers to the binding.

Rollback restores the relation, lease and closure policy together. The current
`HeldPortalPairs` clone restores its fields, but its semantic cursor omits
`phase` and `closes_on_use`. Include behavior-affecting policy in the revised
checksum; this is checksum coverage debt, not missing clone state.

## Authored linking and executable preparation

`PortalSchema.link` passes unchanged through LDtk conversion and is hashed at
spawn. Runtime grouping discovers malformed cardinality. Two reusable
assemblies with the same local pair name in one active area would form one
four-end group. Different live rooms are already separated correctly.

Prepare pair definitions through the portal facet of the existing
[selected-generation linker](capability-linking-and-prepared-facets.md).
Use [lexical assembly keys](reusable-authored-world-composition.md), explicit
A/B roles and typed external endpoint slots. Construction binds occurrences.
Diagnostics retain source, assembly, pair and endpoint. Source-only editing
may expose an incomplete pair; executable preparation must refuse malformed
relations or require an explicitly authored inactive terminal with a reason.
Dynamic pair requests still use runtime admission, not content recompilation.

Color becomes appearance only. Remove `author_portal_pair`'s obsolete
`channel_index >= 8` restriction: the current Smash module supplies that value
as `HeldPortalPair.looks`, while owner/module/slot determines pairing. Retire
legacy color pairing as callers migrate; do not preserve two permanent
mechanics authorities. A finite admission budget remains explicit and
independent of how many colors are available.

Both ends of a continuously interactive portal remain in one physical island.
Several LDtk levels composed into an active area can share it. Two instances
of the same area definition cannot. `GatePortalRegistry` and `GateNetworkState`
control loading-zone travel: they transfer committed body/custody between
rooms. Their shared name and appearance do not justify merging that protocol
with live material transit. See [islands](island-rollback-and-compact-peer-input.md).

Mechanical reload keeps [whole-generation publication](content-generation-and-reload.md).
Never bind retained latches to new dense indices by position. Preserve state
only through an admitted mapping of stable definitions and occurrences.

## Delivery slices and deletion requirements

The main PSIM owner schedules these cuts. The table states remaining ownership;
the bounded P1 and T3 receipts above stay complete.

| Cut | Owner, writer and installation | Failure guarantee and deletion |
| --- | --- | --- |
| T1: scoped lifetime | Portal domain reset/lease consumer; Ambition reset and item adapters supply scoped intent; lifecycle publication supplies accepted transfer | Keep the scoped-reset and retained-room transfer receipts. Source retirement must not strand a held request. Refusal preserves source leases. Delete endpoint lookup as lease authority and global pair-number liveness. |
| T2: occurrence identity | Portal domain binds pair/end identity; portal simulation plugin owns its state and rollback declarations | Reuse cannot retarget an old latch. Delete geometry/exit-position identity joins; channels become a temporary projection. |
| T3: one adjacency snapshot | Portal publisher writes accepted links; host schedules scoped publication before consumers | Preserve the completed partial-replay replacement fix. Every retained query names its accepted snapshot. Delete independent enumeration and repeated partner discovery; retain compact indexed kernel access. |
| T4: topology edit admission | Portal domain consumes held/shot/host/reset edits; material owner supplies occupancy; host declares publication boundaries | Invalid edits preserve accepted material and both ends. Start with late held fizzle and gun refire; keep same-place recast as a control. Delete direct close/replace paths that omit the admitted retirement result. |
| T5: authored binding | Portal authored facet links local references and map convention; construction binds occurrences | Malformed executable pairs fail before publication. Delete raw room-wide local-name grouping and obsolete palette restrictions. |

The next production witnesses are late held fizzle followed by channel reuse,
and a continued held ask whose source room retires. Preserve same-place recast,
normal release cooldown cleanup and retained-room transfer as controls. Then
check two same-numbered gun pairs in separate rooms, two simultaneous limbs,
an attached item and a chained third pair during close or resize. Repeat
accepted edits and refusals across rewind.
Capacity refusal must be visible; invalid second-end geometry preserves the
accepted pair. Two pairs with different authored conventions must coexist,
compose and reverse correctly. Views keep the same directed occurrence when
an unrelated pair is added.

Measure query construction, cloning, sorting and partner-search work before
claiming a speed gain. Retaining structural adjacency must not force a full
repartition of every body each tick. Reuse the resource-meter plan's identity
and policy discipline, not its numeric bank: connections are spatial relations,
and their closure semantics remain the portal domain's.
