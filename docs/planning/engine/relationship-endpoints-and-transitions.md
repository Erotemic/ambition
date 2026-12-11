# Relationship endpoints and accepted transitions

**State:** REL1/REL2 LANDED 2026-11-23; REL3's native transfer roads LANDED
2026-11-24, with hosted history scoping in ISL-3a on 2026-11-25. REL4
LANDED in four slices (2026-12-01: the fallback placement by one rule, the
handoff scope and orphan admission; 2026-12-04: the custodian addressed in
its live room), with one stated limit (below). The 2026-11-29 capture review adds REL5/REL6 (both landed
2026-12-01) and refines AC3. The
later mount review adds REL7 and refines REL2's existing licence limit at
engine source `c903d99e8c2e3be689d4225fe466911cf995afa7`. Findings are from source/test-source inspection and small
branch models; no native gameplay, replay or timing run is claimed.

The [cross-room review](cross-room-travel-and-custody.md), at engine
`fd607443742c`, preserves REL3's ride, limb, possession and capture receipts.
It adds the missing native held-item edge/disposition, complete destination
placement and autonomous history-cut cases. Those are open consumers of
the contract; the earlier receipts do not establish them.

**Owners:** capture, mount, possession and item domains own their relations.
The existing lifecycle/publication owners coordinate accepted endpoint
changes. [Queue](../queue.md) selects bounded work under
ARCHITECTURE-COMPOSITION and A7. This page supplies the shared contract and
the mount refinement; it does not create a second execution queue.

## Decision

A relation is valid under more conditions than the existence of its two
endpoints. Its owner must admit the pair, distinguish an active relation
from an intent to form one, and preserve the context needed when it ends.
A transfer or reconstruction must decide whether those conditions still
hold before it changes either endpoint's authority or coordinate space.

Reconstruction must preserve the selected future behavior, not only the
current view. If two held objects look identical but their next legal
orphan release places them differently, their retained state is not
equivalent. Name that continuation at its native owner; do not retain every
component merely because some future reader might need it.

The principal correction is to separate **current residency custody** from
**the bodies required by this particular transfer**. `InCustodyOf` remains
a domain projection. It is not a complete answer for every newly selected
departure root. Prepare the actual transfer cohort from those roots and
native relation policy; then admit each affected relation's disposition.

Use existing domain components, native operations and publication receipts.
Share passive endpoint-change facts where two owners need them. Do not add
a general relationship graph, executable registry, entity per relation,
universal identity type or new per-frame world walk.

## Source evidence

| Boundary | Current evidence | Assessment |
| --- | --- | --- |
| Capture admission | [`CaptureOccupancy`](../../../crates/ambition_combat/src/capture/mod.rs) and [`lower_body_holds`](../../../crates/ambition_combat/src/extension.rs) reserve both endpoints in declared priority | REL1 is implemented; fighter and module entry policies remain intentionally distinct |
| Ride admission/end | [`BoardCase`, `ActiveRides`, `apply_dismount_requests`](../../../crates/ambition_mount/src/lib.rs) establish scope, active pair and one accepted end | REL2 is implemented; preserve reset association and its stated remaining limits |
| Revival rearm | `enforce_mount_rider_link` checks an empty saddle before deferred writes, then grants rider constraints separately | REL7 must condition every rearm effect on the accepted saddle grant |
| Possession in a foreign replay | Native loss cleanup mistakes hidden endpoints for removed ones and commands can still edit them | [Control authority](control-authority-and-ai-policy.md#keep-foreign-possession-intact-during-room-replay) owns scoped record/component transitions |
| Transfer | [`apply_world_replacement`](../../../crates/ambition_platformer2d_publication/src/transaction.rs) and native direct crossing include attachments and settle split relations | REL3's old forward-simulation defects are corrected; hosted split-capture proof is narrower work |
| Capture grant and terminal verbs | `lower_body_holds` retains new captors without their actual captive; [`apply_capture_throws`](../../../crates/ambition_combat/src/capture/systems.rs) rereads a relation whose removal is deferred | REL5 needs one effective relation state during the operation cut |
| Capture motion | Landed 2026-12-01: `begin_capture` claims `PoseHold::Capture` beside its control hold, and `release_capture` releases it | A held captive spends no buffered maneuver; hit release keeps its launch travel |
| Held-item continuation | [`restore_custody_to_checkpoint`](../../../crates/ambition_platformer2d_items/src/pickup/mod.rs) and [`CustodyHandoff`](../../../crates/ambition_platformer2d_publication/src/custody_handoffs.rs) | REL4 still owns retained exit placement and scoped endpoint succession; capture does not replace it |

### Two transfer witnesses expose the same missing operation

**Historical diagnosis, now implemented by REL3.** A room-scoped NPC rider
needed its actual departure cohort, including mount and limbs; possession
needed the inactive home's membership to follow its target when another seat
kept the source room live. Current custody alone was not that prospective
cohort, and moving membership alone did not place the mount under the rider.

The native transfer now grows from actual roots, places attachments through
their owner and carries the inactive home as membership without inventing a
second driven arrival. The receipts below cover NPC arrival without test-side
mount placement and retained-source possession. Keep capture separate from
custody; a generic reversed graph would lose these policy distinctions.

### A hold can outlive the spatial domain that admitted it

**Historical diagnosis, native split corrected by REL3.** Native T-rex and
Hunny holds are supported outside versus stages. A captured home body can
use an automatic exit; a captor can also travel without its captive. Before
the correction, a retained source left two live endpoints in different rooms
and a pose owner could apply one room's coordinates in the other.

Accepted publication/direct crossing now releases the split hold before the
next reader, and a refused crossing leaves it intact. The existing real-room
capture witness proves the retained-source automatic exit. Keep the narrower
hosted late-input proof under ISL-3a; do not hide foreign-room bodies less
strictly or reopen native REL3 because that composition proof is still owed.

## Capture admission, motion and release review

The 2026-11-29 pass finds four source/model failures in three bounded packets:

| Packet | Failure | Native result to retain |
| --- | --- | --- |
| [AC3](native-action-completion.md#ac3--replace-a-hit-reaction-only-with-an-admitted-capture) | Hit-grab lowering erases reactions before complete capture admission, including losers of one-captor matching | The winning capture and its first admitted pose may replace only their permitted accepted reaction |
| [REL5](#rel5--settle-capture-endings-once-at-their-native-cut) | Two throws can consume the same deferred relation; a new grant followed by release is invisible to the release branch | The actual admitted endpoints and the accepted end must be effective within the cut |
| [REL6](#rel6--project-capture-motion-ownership-without-changing-hit-policy) | Landed 2026-12-01. Capture had blocked current control but left the buffered-maneuver path enabled | The body step must know that capture owns displacement, with explicit launch disposition |

Preserve completed structure: `CapturedBy` is one stored pair with a derived
inverse, `SmashHoldState` owns fighter policy, `MapEntities` remaps the captor,
and A2 retains a named point plus cached slot. The slot fast path and rig-pose
provenance are implemented. Missing anchors release; an unavailable current
pose never substitutes the root or a stale rig sample. No new global relation
graph, durable capture ID or per-tick endpoint registry follows from these
findings. The new cases must exercise the actual adapter, operation and next
body step, not only a pure matching helper.

## Native states and the proposed disposition matrix

These are proposed first policies, except where a retained receipt is named.
They do not make all relations share one storage or lifetime.

| Native fact | Same live body changes form/control | Accepted live-room transfer | End, reconstruction or reset |
| --- | --- | --- | --- |
| Active capture | Keep the body endpoint; A2 rebinds the named anchor or releases if removed | Release if endpoints separate; preserve only with an explicitly supported joint transfer | Native release withdraws only its relationship hold; remap live references on supported rollback |
| Active ride | Revalidate mount role/licence when their effective inputs change; controller identity alone is not the ride | Rider-root departure includes its active mount/dependents in one admitted destination configuration; other splits need native dismount | End once; keep an independently stated reset association where policy permits |
| Ride reservation | It remains a pending attempt, not an occupied saddle | Refuse/end when endpoints separate in the first slice; no implied cross-room delivery | AC1 identifies construction; mount admission separately decides whether that result can be boarded |
| Remembered ride reset | A named association can remain without authorizing current riding | It supplies no active travel edge | Revival re-admits the pair; preserve the existing reset customer |
| Possession | Body identity, AI policy and seat assignment stay separate | When the possessed body travels, include its inactive home in membership, without making home a driven arrival | Release still places home at the target, at rest; source retention must not alter that rule |
| Held item | Preserve its own recipe and bind-time material relation | Keep custody; transport or replace its native exit context at the accepted cut | Reconstruction must retain the state used by later orphan release; normal release keeps its existing admitted materialization |

Retirement of a live representation, terminal death, resettable defeat and
durable demotion are distinct operations. Do not infer their policy from
`despawn`. Mount custody is currently `SessionOnly`; there is no durable
mount graph to reconstruct. `cross_on_errands` refuses a dormant cohort
larger than one, but [XR1](cross-room-travel-and-custody.md#xr1--derive-the-cohort-from-native-custody)
shows that its set can omit an NPC-held item. Direction's dormant arm
books only the eligible root and despawns its recognized group. These are
not complete dormant admission. [XR3](cross-room-travel-and-custody.md#xr3--settle-dormant-departure-before-retirement)
requires supported dispositions for the full native group before retirement.
Keep a declared terminal scene exit distinct from durable demotion.

## REL1 — capture owns admission at every ingress

**Completed contract.** A body takes part in at most one capture, in either
role. Check committed endpoints and this drain's admitted endpoints before
cancellation, budget refill or insertion. Native jaw holds retain their own
reach/anchor/airborne policy; fighter grabs retain grounded/defense and mutual
parry rules. Their existing schedule cuts remain separate. Calling one grant
helper is insufficient unless both ingresses use the same structural law.

**Landed 2026-11-23 (`cb705720a`).** `capture::CaptureOccupancy` is the one
structural law: committed holds at both ends, then both ends of each edge a
cut admits. `sort_by_capture_priority` is the declared priority (captor
`SimId`, then victim). The native seize resolves its proposals against
settled state and admits them in that priority; the captor-only `seized`
list is gone. The fighter grab asks the same law, so a body that holds
somebody is no longer caught. Witness:
`a_seize_admits_one_capture_per_body_in_its_declared_priority`
(`ambition_combat` extension tests); the fighter parry and matching tests
are the controls.

## REL2 — distinguish an active ride and admit its transitions once

**Completed contract.** A reset association and an occupied saddle answer
different questions. Native selection and final boarding share eligibility;
an accepted terminal transition emits once. Keep the dead-NPC revival
association and GNU's finale customer, while live steering, observations and
travel read the active pair. No demonstrated same-pair leave/reboard case
required a new occurrence token in this slice.

**Landed 2026-11-23 (`66e7d2386`, `e49d9dbd5`).**

- `lifecycle::ExecutionScope` states one physical space: a live room of a
  session, or the session in a composition with no live room. With two live
  rooms, two bodies of unknown room share none.
- `ambition_mount::BoardCase::refusal` is the one board law (liveness,
  role, licence, other ride, saddle, reservation, one scope). The selection
  adds reach (`nearest_commandeerable`), `board` asks it again at its write
  cut, a reservation that finds its rider apart ends with `RideRefused`, and
  the rearm ends a record the law refuses.
- `active_mount` / `ActiveRides`: a `RidingOn` whose mount's saddle names
  the rider back. Steering, the saddle pin, the `ambition.body.ride`
  observation, interaction selection, custody travel and the zone walls
  read it; boss conduct still reads the association. The reset association
  stays `RidingOn` without a separate component: it has one writer, and the
  active view gives each reader one meaning.
- `apply_dismount_requests` ends each ride once per tick, named by
  `DismountReason::precedence`; the ability adapter's `asked` list is gone.

Witnesses: `a_mount_in_another_live_room_is_neither_offered_nor_boarded`,
`a_reservation_does_not_board_a_rider_in_another_room`,
`two_unknown_rooms_are_not_one_room`,
`a_bail_and_an_expired_lease_on_one_tick_end_the_ride_once` (mount lib) and
the active-ride assertions in
`a_dead_rider_frees_the_saddle_and_its_revival_takes_it_back`.
Open: the saddle pin's own `PoseRefused` end is still a second writer of
`RiderDismounted`; it is safe because a dissolve empties the saddle at once
and the pin reads only an active ride. Form/control revalidation of an
active ride's licence is not done here.

### Revalidate the effective role and licence at publication

**Refinement of the existing REL2 limit, reviewed 2026-11-29.**
[`GrantedCharacterBody::retract`](../../../crates/ambition_platformer2d_actor_spawn/src/character_body.rs)
removes a previously granted `CanPilot`.
[Prepared character projection](../../../crates/ambition_platformer2d_actor/src/character_projection/mod.rs) then
derives the new licence from `prepared.mount.pilotable_classes`. Character
changes and activated cast replacement can use that road without an engine
rebuild. The active-ride steady branch, steering and saddle pin do not test
the new licence. A rider can therefore retain a ride that fresh boarding
would refuse. This trace proves the licence producer; it does not establish
every possible mount-role replacement producer.

`CanPilot` currently states an entry law. Define the continued-ride policy
before changing that meaning. If the published form must remain licensed,
revalidate the affected active pair after the replacement's effective inputs
settle, before the next dependent steering, saddle or body-step use. An
equivalent same-class retract/regrant preserves the ride. A final
licence that excludes the current mount produces one native end, preserving
other control/pose claims. If a domain deliberately keeps an admitted ride
through a form change, state and test that policy at the same owner.

Do not dismount on the temporary absence between retract and regrant, or
turn `RemovedComponents<CanPilot>` alone into an accepted end. A driver
change is not itself a mount-class change. Use affected native publications;
ordinary unchanged rides need no new all-body eligibility pass.

Prove one compatible publication, one published licence withdrawal and a
refused publication. Assert the active pair, selected native end, unrelated
claims and next body step; then restore across the accepted publication.
Keep rearm contention under REL7, where the inputs already admit each
candidate but only one saddle grant can succeed.

## REL3 — prepare a transfer cohort and native relation dispositions

**Native ride/capture roads completed; held-item follow-through open.**
Prepare the actual transfer roots and companions,
separate membership from arrival placement, and settle each affected native
relation after final refusal checks. Refused/held/canceled operations make no
relation change of their own. Preserve ordinary native progression while a
crossing waits, and re-read the current facts at its accepted cut.

A possession home follows in membership; a mount is placed beneath its rider
with the native anchor math. A split capture releases without making capture
a custody edge. Refuse unsupported dormant cohorts after the actual native
group is known; the current errand size guard is not sufficient. Keep publication
and direct direction/errand authorization distinct, with their native end
effects applied before the next endpoint reader. A late cleanup observer
cannot replace that cut. The existing construction receipt still owns proof
of endpoints newly minted together; A10 is not reopened.

The [cross-room follow-through](cross-room-travel-and-custody.md) supplies
three missing inputs at this boundary: native ItemCustody for a resident
holder, legal destination poses for the required attachments, and an
accepted history cut for direct autonomous travel. Current InCustodyOf is
a residency projection. Do not treat it as the full prospective transfer
graph or change ordinary room retirement to make it one. A legal rider
root and correct saddle alignment do not prove that the mount fits the
destination. Admit the complete required configuration before mutation.

**Progress (2026-11-24): the direct crossing roads.** Direction
(`leave_through_zones`) and errand (`cross_on_errands`) now find their cohort
from the crossing's actual root, through custody plus the native attachments
(`ambition_mount::attachment_edges`: an active ride's mount and each limb).
A room-scoped NPC rider therefore takes its mount and the mount's limbs. The
errand's dormant arm still refuses any cohort larger than the body. After the
membership writes, `body::crossing::settle_crossing` queues the native
effects. `ambition_mount::arrive_attachments` stands an actively ridden
mount beneath its arrived rider (`mount_root_beneath`, the saddle pin's own
alignment solved for the mount). Other attachments keep their offset from
their anchor, and each arrives at rest through the transit reconciliation.
A ride the crossing splits ends by `DismountReason::Separated` through
`apply_dismount_requests`. A hold it splits ends through `release_capture`
(`release_separated_captures`). The despawn arms settle the same splits
before they despawn. Witness:
[`a_rider_leaves_with_its_mount`](../../../game/ambition_app/tests/a_rider_leaves_with_its_mount.rs)
seats an NPC on `gnu_ton_arena`'s authored giant (two fists and a hoof) and
sends it through a door into a second live room. Rider, mount and limbs all
arrive, the rider's soles are on the seat, and the next pin keeps the rider
at the arrival. The test moves no body; it moves only the door.

**Progress (2026-11-24): the publication road.** `apply_world_replacement`
builds its moving set from the same edges: custody plus
`attachment_edges`. Each arrival's attachments stand at the arrival
(`apply_staged_arrival` → `arrive_attachments`). Split rides and holds end
after the last arrival (`settle_split_relations`). The rider/mount/limbs
crossing in `carried_item_crosses_rooms` no longer pins the mount; it now
asserts the mount arrives at the rider's riding offset.

An arrival held in another body's custody is a possessed body: the
inactive home is its custodian. The home's membership moves with it, one
hop from the arrivals, read at the accepted cut. It is not a reverse custody
edge and not an arrival: release still places the home.
`a_possessed_body_crossing_from_a_kept_room_takes_its_home_with_it` is the
retained-source witness. Bob keeps `vertical_shaft` live and Alice's
possessed enemy enters the hub. The home's room stamp follows, and release
puts it at the let-go point in that room.

The relation effects on both roads come after every refusal check in their
operation: the direct roads have none after the decision, and publication
applies them after its last arrival. So a refused or held crossing changes no
relation.

Late-refusal witness:
`a_late_refusal_keeps_relations_and_an_accepted_batch_settles_them`
(publication `batch_arrivals`). A held batch whose captor member also rides
a mount is refused at its final check, because the other member is gone.
The hold, the ride and every room stamp stay as they were. The same batch
committed takes the mount (an attachment of a room-scoped rider) and
releases the hold the crossing splits.

**Progress (2026-11-24): the captured body's automatic exit.**
`a_captured_body_crossing_from_a_kept_room_leaves_its_captor_and_the_hold_behind`
(`carried_item_crosses_rooms`). Bob keeps `vertical_shaft` live; its enemy
seizes Alice through `begin_capture`, and the hub door, made a walk-in exit
under her, takes her across with no press (a captive's input is held). A
hold is not custody, so the captor is outside the cohort and the crossing
splits the hold. On the frame the room changes, Alice has no `CapturedBy`
and no `Relationship` control hold, the captor is still stamped into the
shaft, and it holds nobody. Ten ticks later she is still where she arrived.
The late refusal for a held capture is the publication witness above; no
real-room fixture yet stages a crossing and then invalidates it before
commit.

**Hosted progress and remaining proof.**
[ISL-3a](island-rollback-and-compact-peer-input.md#isl-3a--retain-the-transfer-footprint-and-its-membership-cut)
landed history scoping and its membership cut on 2026-11-25. Do not keep the
whole host implementation open under this receipt. **Its split-capture
witness landed 2026-12-04:**
`a_captive_crossing_from_a_kept_room_ends_its_hold_once_through_rewinds`
(`a_guests_room_rewinds_on_the_host`). It runs the retained-source automatic
exit on the room rollback host. Both seats are guests, and Bob's inputs in
the shaft arrive ten frames late and change every three.
- The crossing waited 12 frames for confirmation. In that time a shaft
  rewind took the guessed crossing back (`crossings_retracted` 1) and the
  replay made it again. Alice stayed `CapturedBy` the captor on every frame
  before the cut.
- At the cut the hold ended once. Alice arrived free with her control back,
  and the captor stayed a member of the shaft, holding nobody.
- The 33 rewinds after the cut never brought the pair or the control hold
  back. Bob's five samples from before the cut were not rewound.
- There is one Alice, and her first input after the cut moved her 472 px.

That landing applies to recorded lifecycle operations. Direct direction
and errand travel do not record the transfer the host watches.
[XR4](cross-room-travel-and-custody.md#xr4--publish-the-room-history-cut)
adds their native import/history boundary without reopening the participant
implementation or requiring a new global coordinator.

## REL4 — retain exit context and authorize endpoint succession

**A7 and IR2/IR3 own this packet.** A held item's currently drawn pose is
derived from its hand; its stored body is also the current orphan fallback.
Those are different roles. A reconstruction that is indistinguishable
while held can still behave differently on the next legal release.

Name and retain the fallback placement with its coordinate meaning at the
item owner. Keep the intentional same-room return-where-taken receipt.
Do not update a second live pose every tick. Capture the selected exit
context at checkpoint/durable cuts and restore it even when the mint's
entity was absent. A dummy zero position is not that context.

**Proposed cross-room default:** at an accepted transfer, replace the old
fallback with an item-owned admitted placement in the destination, selected
from that transfer's arrival/binding context. From that cut it is the new
fallback until the next acquisition, accepted transfer or explicit fallback
policy change. Form, control or anchor rebinding alone does not replace it.
This preserves same-room behavior
and gives the previously unqualified foreign-room case an explicit rule.
It does not mean copy A's pickup numbers into B or sample the hand every
frame. Prepare any required map/material admission before final acceptance;
a refusal preserves the prior fallback and custody. Returning to the original
room would be a different authored policy with a dormant-placement customer,
not an implicit consequence of retaining an old coordinate.

**Landed 2026-12-01: the placement, by one rule.** The stored body stays the
one representation of the fallback, and it changes position only, so the
stored material keeps its `HeldMaterialBasis` pair. It is written at each
binding or accepted transfer and nowhere else:
- **Acquisition:** unchanged; the stored body is where the item was taken,
  which keeps same-room return-where-taken.
- **Accepted arrival:** `ambition_held_items::arrive_carried_items` sets
  every carried item of the moving bodies to its holder's arrival position.
  Both arrival roads call it beside `arrive_attachments`: the publication's
  `apply_staged_arrival` and the direct crossing's `settle_crossing`.
- **Checkpoint rebuild:** `restore_custody_to_checkpoint` builds a missing
  carried occurrence at its holder's place. That replaces a minted item's
  `Vec2::ZERO` and an authored item's record position, which could be in
  another room. The restore's own crossing then names the arrival.

So the checkpoint does not capture a separate coordinate: the fallback is
derived from the restored holder at the binding the restore performs. A
temporary app probe (not kept) carried `blink_run`'s pickup to
`portal_bridge` and orphaned it. Before the change it landed at
`blink_run`'s (140, 124) in `portal_bridge`; after it, at the holder's
arrival (1108, 438). In
`a_confirmed_restore_materializes_banked_custody_before_the_new_baseline`, a
rebuilt mint's stored body was the holder's (273, 328), not zero, and that
test's sync-test run stayed deterministic.

**Landed 2026-12-01: the handoff scope.** A `CustodyHandoff` keeps the exact
`holder` beside the custodian's `SimId`. `apply_custody_handoffs` strips the
recorded holder while it stands. Otherwise it strips the single body with
that id in the room root this publication published into (its `target`): a
reconstruction there is the succession the publication authorizes. A body
with the same id in another live room is never resolved. A temporary unit
probe (not kept) placed `guard` holding `axe` in live rooms A and B:
- **The old drain**, keyed on a global `SimId → Entity` map, stripped B's
  hand when A's holder was standing and when A's holder was gone with no
  successor. It was right only for a rebuilt successor.
- **The new drain** stripped A (standing), then the rebuilt successor in
  the published room, then nothing (gone, no successor); B's hand was
  untouched every time.

**Landed 2026-12-01: orphan admission.** `return_released_items` no longer
commits an orphan's stored body unadmitted. `ItemReleaseWorld::prepare_orphan_release`
admits it at rest against the item's own room and current geometry, with
the stored place as the reference, because the holder is gone. A refusal
leaves the item in custody of the absent holder, so the release asks again
at the next tick's boundary. That pending state reuses `ItemCustody`
rather than adding a variant. It is the one remaining relation to an
absent holder, and a dedicated pending placement is the next step if a
refusal is ever observed.

**Landed 2026-12-04: the custodian is addressed in its live room.**
`CustodyBaseline` rows name the custodian as a `LiveBodyId`: its `SimId`
and the live room it stood in (`None` for a session-level body and for a
row a durable load adopted). The capture reads the body's `InRoomInstance`
(`live_custody_rows`, which the save writer also uses, writing the `SimId`
alone: the save form is unchanged). A restore pins the rooms it spares in
`CheckpointRestoreInputs::spared`, and the kept rows of a spared room carry
that room. `CustodyBaseline::resolve` reads a row against that population:
a custodian that stood in a spared room is that instance's body and no
other; any other custodian is the one body with its `SimId` outside every
spared room (the rebuilt room, or session level). More than one such body
is not guessed between. `restore_custody_to_checkpoint` resolves both its
passes this way instead of a global `SimId → Entity` map. A temporary probe
(not kept): with the guard in spared room A and rebuilt room C, a row
captured in B (rebuilt as C) resolved to C, a row captured in A to A, a
loaded row to C, the player to the player; with nothing spared and both
candidates outside, it resolved to none. Limit: that last case (a restore
that spares nothing while one room is live twice) neither reinstates nor
guesses.

*What the paragraph below described, kept for its reasoning:* the
checkpoint's bare-`SimId` custodian lookup. `restore_custody_to_checkpoint` maps every live body by `SimId`
(`by_identity`) and every live item by occurrence `SimId`. The pinned
`CustodyBaseline` names custodians by bare `SimId`, both from the
checkpoint's capture and from a spared room's kept rows (`living_on` in
`resume_at_checkpoint_on_reset`). With one authored room live twice (OW1's
`Open` succession), a row cannot say which instance's body it means. Fixing
the lookup alone would guess. The row needs a durable address that resolves
within the restore's admitted population: the rebuilt room and the spared
rooms, which that function already computes. A live-room ordinal is
ephemeral and is not that address. This is a change to the custody
baseline's shape, rollback registration and save form, and it needs its
own design pass.

Prepare with the destination holder pose/material and destination geometry.
The current [`ItemReleaseWorld::prepare_release`](../../../crates/ambition_held_items/src/release.rs)
reads the holder's current room, so calling it before movement would still
admit against the source. If storage reuses the item's body/material as the
fallback, rebase `HeldMaterialBasis` with it atomically; changing only stored
material applies the holder's scale delta twice. A separate retained exit
placement can leave that material pair unchanged. Choose one native
representation, not both as independently mutable authorities.

Retain placement and its coordinate meaning, not an evergreen permission
to materialize. Geometry can change before the holder ends.
[`PreparedBodyPose::commit`](../../../crates/ambition_platformer2d_core/src/movement/authority.rs)
requires unchanged admission inputs. At orphan exit, prepare against the
current context or revalidate equivalent evidence. Do not serialize and
later replay a `PreparedItemRelease`. If admission fails after the holder
has gone, retain an explicit item-owned pending placement for that fallback
until its owner can admit it. It is neither a world body nor a continuing
relation to the absent holder. Use the existing retention/continuity owner
and retry at its relevant admission boundary, without a hand-pose mirror.

Keep recipe, current pose, relation exit context and serialized export
separate. Use the native continuity owner's placement representation; do
not create a second persistence schema or use an ephemeral live-room ordinal
as a durable place. Preserve `HeldMaterialBasis` and ordinary release's
current material/admission policy. This audit proves a placement loss; it
does not justify choosing a new release speed or changing throw behavior.

The handoff side has a separate scope defect. Two live instances may have
the same authored body `SimId`; native room opening already proves this in
`a_publication_that_opens_a_live_room_leaves_the_room_it_leaves_whole`
([stage tests](../../../crates/ambition_platformer2d_publication/src/stage.rs)).
A global `BTreeMap<SimId, Entity>` drops one holder, and a same-spec hand in
the wrong room passes the current drain comparison.

Retain the exact old holder occurrence and let the accepted publication's
explicit reconstruction/succession authorize any new holder. Keeping only
the old `Entity` fails reconstruction; keeping only its `LiveBodyId` can
fail legitimate room succession. Compose existing scoped identity with
the actual receipt instead of guessing a successor by definition. Audit
the same bare-ID lookup in checkpoint custody restoration against its
selected restore population. A durable custodian address must resolve within
that admitted population, not all current rooms.

Keep handoffs on their publication. A refusal discards only that operation's
effects. Use the handoff's item occurrence when establishing which binding
ends; spec equality alone cannot prove occurrence ownership. No current
same-spec equip-swap ABA interleaving was proved, so do not introduce a
general hand generation solely for that hypothetical.

**Proof:** extend the existing missing-mint checkpoint reconstruction prefix
in [death restore tests](../../../game/ambition_app/tests/death_restores_the_checkpoint.rs)
with native holder removal and a nonzero fallback; compare with the ordinary
orphan control. The existing app test stops after reconstruction and is not
already this witness. Also transfer a held item between differently placed
room charts before orphan release. For handoff, place same-ID holders in
two live instances with the same spec, affect one publication and assert
the other hand is unchanged. A legitimate reconstructed successor and a
refused publication are controls. Preserve IR1's canonical-extent receipt.

## REL5 — settle capture endings once at their native cut

### Two consequences of stale in-cut relation state

**Repeated throw.** The supported SDK can submit several requests for one
body in an invocation. `lower_body_holds` forwards each throw; authored
capture techniques also forward each valid throw. `apply_capture_throws`
loops over them and reads the same committed `CapturedBy`. Its first
`release_capture` only queues removal, so a second request damages and
launches the same captive again. Native damage-3 throws with no move-use
staling cause damage-6 and two launch reactions; authored staling can change
that arithmetic. A final assertion that the relation is absent misses this.
No shipped duplicate-throw content or gameplay run is claimed.

*Landed 2026-12-01.* `apply_capture_throws` keeps the holds its pass has
ended, and a later request for an ended hold finds no captive. A temporary
unit probe (not kept) sent two throws of one hold in one update: 18 damage
before, 9 after. The combat crate's 908 tests and 36 capture app tests pass.

*Grant then release, landed 2026-12-01.* `lower_body_holds` keeps each grant
of its drain as a captor-to-victim pair, and the holds a `Release` or a
`Throw` ended. A verb for an ended hold is a no-op. A release of a hold the
same drain granted is queued after the grant
(`release_capture_when_applied`). It then reads the inserted relation and
claim, so it removes both. A temporary probe through the extension host
(not kept) ran `Seize` then `Release` in one invocation. The old adapter
left the victim held and claimed; the new one leaves neither, and `Seize`
alone still holds and claims.

**Grant then release.** The same adapter admits all seize proposals before
its verb pass. It records only the captors, using `Entity::PLACEHOLDER` to
make carry/pummel/throw recognize a fresh grant. `Release` instead queries
the old committed inverse. A valid `Seize` followed by `Release` in one
supported invocation therefore leaves the grant standing.

Retaining the actual victim alone is insufficient. `begin_capture` also
queues its control claim. [`release_control_hold`](../../../crates/ambition_characters/src/control.rs)
returns when the current query has no claim; a later queued claim can survive
the relation removal. With another claim present, clearing the not-yet-set
relationship bit also cannot cancel that queued insertion. Settle relation
and owned projections against the same effective state.

### Native operation and order

Keep `CapturedBy` as the committed authority. Extend the existing drain's
local accepted state to retain actual pairs, including accepted new grants
and already consumed ends. A terminal operation must take its pair once
before damage, launch or move credit. Return the victim and necessary native
end context to the accepted consequence. A subsequent request for that ended
hold is a no-op/refusal, even before ECS removal is visible.

A local consumed set in the throw drain is a valid first fix for the duplicate
throw. Complete the adapter separately with actual endpoints and coordinated
owned-claim settlement; do not treat that set as proof of grant/release.
Use a command that reads the effective claim state when it applies, or an
equivalent native commit. End only capture's control and, after REL6, pose
claim. Preserve unrelated control/pose claims. No mirrored persistent
`Capturing` component, durable end log or new universal relation ID is needed.

State the operation order in the port card. Preserve stable `SimId` priority
for competing grants, pummel before throw, and throw before carry in the
existing `Materialize` chain. Separate systems already flush a throw before
a later carry; the defect is two throws inside one system. The first slice
can coalesce/refuse later terminal verbs under a declared native priority;
it must not imply arbitrary source-list order when the host still batches
verbs by phase. A grant accepted and then released has occurred: do not
silently undo its move cancellation or recovery refill as if it were refused.

### Removal and proof

Delete the placeholder presence fiction and terminal side effects on a
relation already consumed in the same cut. Preserve the existing one-end
release helper's airborne baseline, admitted pose/sweep, contact mirror and
other-owner claims.

At the real module fixture, submit two throws; then grant and release in one
invocation. Assert exact native damage, one launch consequence, relation and
owned claims, not just final pose. Include one/no hold, two independent holds,
refused grant, grant plus pummel/throw, pummel plus throw, throw plus carry and
an independent control claim. Exercise authored throw ingress too. Rewind
across the accepted terminal cut and compare the next native step. A malformed
or lost endpoint must fail before damage/credit. These source-model cases are
not yet native acceptance receipts.

## REL6 — project capture motion ownership without changing hit policy

*Landed 2026-12-01.* `PoseHold::Capture` (bit 16) joins the pose
vocabulary. `begin_capture`, the one grant for a fighter's grab and a
module's seize, claims it. `release_capture`, the one release that every
accepted end goes through (throw, escape, interruption, endpoint loss,
separated transfer, pose refusal, REL5's queued release), releases only that
bit. Both integrators already read the marker, so the body step zeroes the
captive's stick and movement verbs. The kernel then skips `apply_dodge`
without being taught about `CapturedBy`. Buffers are not erased.

The launch disposition needed no new seam, because of where the cuts fall.
An actor's hit is staged in `CombatSet::Resolve` and
`release_interrupted_captures` ends the hold in `CombatSet::Settle` on the
same tick, so the next `WorldPrep` integration sees a free body. A home
body's hit is staged at `PlayerSimulationSet::Outcome`, after its step, and
released at `Settle` too. So no body step runs while a captive both holds a
staged launch and keeps the capture hold. The mount's rule that a
non-tumbling launch is absorbed is therefore never reached by a capture. A
future hit cut placed before integration with the release still at `Settle`
would reach it; the kernel would then need the retain/absorb disposition the
movement owner describes.

A temporary probe (not kept) ran a real smash match with two pirate
admirals. It granted an airborne capture through `begin_capture`, refilled
the air dodge and left `buffer_burst` at 0.2. Without the hold, the first
held tick spent the dodge and consumed the buffer. With it the dodge stayed
unspent and the buffer ran down 0.183, 0.167, 0.150 while held. A weak
(150) and a strong (900) ownerless strike sent through `HitEvent` each
released the hold on the tick they landed. The full launch, (118, −92) and
(709, −554), was the body's velocity on the next tick. The rest of the
native acceptance (an independent pose claim, re-grant, landing after
release, pose refusal, rewind across grant, hold and end, and the home-body
path) was not run. Combat 908, core 986, actor 595 and mount 22 pass, as do
258 capture, grab, smash, hold, mount and ride app tests. That app run's
tree also held AC3's first step.

Capture claims control but does not currently claim the shared external-pose
fact. A still-live buffered air dodge can spend the budget that acquisition
just refilled, even while current input is blank and the body is later pinned.
[The movement owner](unified-movement-kernel.md#capture-owns-displacement-during-the-held-body-step)
contains the exact airborne witness, native projection and launch-policy
constraint. Claim on accepted acquisition; withdraw only capture's claim at
every accepted release, including pose refusal and separated transfer.

Keep this separate from REL5's one-end admission and AC3's reaction-replacement
permission. Adding a pose bit alone is not completion: the generic constrained
launch branch currently absorbs non-tumbling hits, while capture can release
on a non-tumbling reaction. Its accepted release must preserve the appropriate
launch travel without changing mount behavior or erasing buffered input.

## REL7 — rearm only the accepted saddle grant

**Planned; source finding at `c903d99e8c2e`, 2026-11-29.** The normal exclusive
`board` operation applies its pair after final admission. Revival rearm has
a separate write shape in
[`enforce_mount_rider_link`](../../../crates/ambition_mount/src/lib.rs):

1. A revived rider without `Mounted` checks `BoardCase` against committed
   saddle state. If the saddle is empty, it queues a guarded slot assignment.
2. It separately queues `Mounted`, `PoseHold::Ride`, and any legacy cached
   brain/action-set and control claim. These writes do not depend on whether
   the guarded slot assignment succeeds.
3. Two admissible revival candidates can both read the empty saddle. Only
   one guarded assignment wins, but both riders acquire their constraints.
   `ActiveRides` correctly rejects the loser, so it gets no saddle pin while
   the body kernel still sees its external pose hold. The next enforcement
   pass sees `Mounted` and takes its steady branch.

### Supported producer and observed limit

An autonomous rider A can board a mount, die and retain its reset association.
Rider B can take the freed saddle, then also die. Authored
`RespawnPolicy::InPlace` intervals can make their native revival timers end
on the same body step. The
[actor integration](../../../crates/ambition_platformer2d_actor/src/body/movement.rs)
resets health before the mount enforcement cut in `CombatSet::Settle`.
Both reset records can then compete for the one saddle.

This is supported authored composition, not a claim that a shipped scene
already produces simultaneous revival. The branch model checks the two
candidate orders and the loser on the next pass. It does not execute Bevy.
No production `MountedBrainCache` is needed: the uncached rearm branch also
grants both `Mounted` and the Ride hold.

### One decision must grant both sides

Use `BoardCase` and the current native mount owner. Retain accepted saddle
occupancy within this rearm cut, or perform final admission and all effects
in one native commit. Existing occupants and reservations retain their law.
Competing otherwise-admissible revivals need a stated deterministic native
priority, or an explicit all-refused policy. The current query loop has no
declared contest priority; this alone is not a runtime nondeterminism proof.
No new identity type is required.

Fresh `board` intentionally refuses a rider that already has `RidingOn`.
Rearm still has that reset record. Share the smaller admitted-pair grant,
or state a native rearm mode; do not bypass the fresh-board guard at callers.

Only the accepted rider receives `Mounted`, the Ride hold and any cached
controller restoration. Refusal ends its stale reset association under the
existing refused-rearm policy. It must not modify the winner's saddle or
erase an independent pose/control claim. Do not repair this later by pinning
every rider that holds a Ride bit; that would hide the disagreement between
the pair and its constraint.

Keep dead-rider saddle release, single-rider revival, GNU's reset association,
scope refusal, final reservation admission and one-end dismount. This is a
bounded rearm correction. It does not reopen REL2's shared eligibility or
REL3's transfer and attachment placement.

*Landed 2026-12-01.* `enforce_mount_rider_link` first picks one revival
winner per empty saddle: the board-law-admitted candidate with the least
`SimId` (then `Entity`). It does not use query order. Any other candidate
of that saddle is refused as a taken saddle, under the existing refused-rearm
policy (its `RidingOn` and lease end). The rearm itself reads the same
`BoardCase` through one helper.

A temporary unit probe (not kept) revived two licensed riders onto one
empty saddle. Before the fix, the saddle went to the first, yet both
received `Mounted` and the ride's pose hold. After it, only the winner did.
With `z_rider` visited before `a_rider`, `a_rider` took the saddle and
`z_rider` was refused. Mount 22, actor 595 and 44 mount app tests pass.

### Native proof and cost

**Landed 2026-12-04**
([`two_riders_revive_onto_one_saddle`](../../../game/ambition_app/tests/two_riders_revive_onto_one_saddle.rs)).
The fixture uses `gnu_ton_arena`'s giant with GNU-ton set down. Two passive
pirates are licensed for its saddle with an authored `InPlace` respawn.
The first boards and dies to a lethal `HitEvent`; its saddle is freed and
it keeps `RidingOn`. The second boards the freed saddle and dies the same
way. The fixture measures once how many ticks the first countdown leads,
and chooses the second interval so both revivals end on one step (asserted).
The result is read on the revival step and the next.
- **Both identity orders.** The rider with the least `SimId` alone has
  `Mounted`, the Ride hold, the seat and a ride on the next step. The other
  has none of them, and its `RidingOn` has ended, whichever boarded first.
- **A refused licence.** The least-`SimId` rider loses `CanPilot` before the
  revival, and the other is admitted alone.
- **An occupied saddle.** A third rider boards before the revivals. Both
  revivals are refused, and the third keeps the seat.
- **Restore across the cut**
  (`a_rearm_contest_is_the_same_when_restored_across_its_cut`). The test
  runs on the room rollback host, with Bob a guest in the arena. His input
  for two ticks before the revival arrives after it, different from the
  prediction. The arena rewinds from tick 260 over the revival on 262, and
  the replay admits the same rider alone. Sync-test rollback could not stage
  this: a hit message written from outside the session did not kill under
  it.

Not covered natively: separate mounts, a scope refusal, an independent pose
holder on the loser, and a single candidate. The actor crate's unit test
`a_dead_rider_frees_the_saddle_and_its_revival_takes_it_back` covers the
single-candidate rearm. No cost was measured.

The plan as written:

Build two licensed autonomous riders and one mount through native construction.
Use real hit deaths and authored InPlace timers to reach simultaneous revival.
Run native integration and mount settlement; inspect the result immediately.
Exactly the accepted relation may hold Ride pose authority. Check both proposal
orders, a reserved or occupied saddle, one candidate, separate mounts and a
refused licence/scope. A losing body's next step must be free of Ride authority;
an independent holder may still constrain it. Restore across the rearm cut and
require the same admitted result.

The temporary contest state is bounded by this cut's rearm candidates. Keep
existing mount run gating and active-pair reads. No persistent inverse graph,
per-tick all-body reconciliation or replacement movement solver is needed.
No frame-time or allocation improvement has been measured by this review.

## Cost, removal and limits

Admission needs current native endpoint reads, small local reservations and
explicit priority. Boundary work visits the affected cohort and its active
relations. Empty capture/ride paths stay empty; ordinary pose alignment
keeps A1's direct math. No persistent all-body graph, new all-world tick
scan, retained callback object or generic type family is needed.

The expected savings are removal of duplicate arbitration, adapter end
deduplication, wrong-scope recovery and repeated interpretation. They are
not measured frame-time or binary-size gains. If relation counts make the
boundary traversal expensive, measure that customer before adding an index
or data-structure package. Existing small vectors/sets and closure helpers
are enough to establish the semantics first.

Preserve A1/A2, I1/I2 target binding, completed AC1/AC2,
IR1, native rollback `MapEntities`, and independent pose/control claims.
Live `Entity` references are appropriate within these relations' current
lifetimes; the audit found no need to replace all of them with durable IDs.
Form replacement is not automatically endpoint retirement. Do not reopen
portal geometry, introduce exact reference physics on ordinary frames, or
promote Smash-only work through this shared Ambition correction.
