# Cross-room travel and custody

**State:** source audit and bounded planning update, 2026-11-29. Engine
source: `fd607443742ce6550e8cdd2370e3260e85831802`. Planning starts after
the scripted-travel review.
This pass read production code and test source. It ran no native simulation,
replay or performance witness. The [queue](../queue.md) keeps its product
order.

## Assessment

The useful shared boundary is one accepted room crossing. It must name the
actual body and destination, include the native relations that travel,
settle their live or dormant disposition, and publish the affected history
cut. A room stamp, a residency exemption and a physical custody relation
answer different questions.

The engine already has most of these operations. Direct NPC travel does
not compose them all. Keep its live-to-live path small. Share the required
admission facts and native effects without forcing an NPC through player
input, room construction, asset readiness or a new global travel queue.

| Boundary | Current source finding | Existing owner |
| --- | --- | --- |
| A room-resident NPC carries an item through a live exit | First step landed 2026-12-01: a live crossing takes its members' held items and writes their `Placed` row. The crossing had read residency custody, which omits this native held-item relation | [XR1](#xr1--derive-the-cohort-from-native-custody), [A7](item-custody-and-accounting.md#autonomous-travel-with-a-held-occurrence), [REL3](relationship-endpoints-and-transitions.md#rel3--prepare-a-transfer-cohort-and-native-relation-dispositions) |
| A direction resolves and enters a destination | First step landed 2026-12-01: direction reads gate passability and the dialed route, and waits on several live instances. Closed gates, an already dialed route and ambiguous live instances had different meanings on the direct and participant roads | [XR2](#xr2--resolve-and-admit-the-actual-destination), [navigation](platformer-navigation-and-reachability.md#autonomous-crossing-admission) |
| A body leaves for a dormant room | First step landed 2026-12-01: an unsupported group (held item, ride, limbs) is refused with a reason and stays whole. A root booking had not settled every member of the actual carried group | [XR3](#xr3--settle-dormant-departure-before-retirement), [custody](item-custody-and-accounting.md#autonomous-travel-with-a-held-occurrence), [construction](construction-and-reconstitution.md#autonomous-transfer-and-dormant-admission) |
| An autonomous transfer joins independently rewinding rooms | Landed 2026-12-01 and 2026-12-04: direct crossings publish `DirectCrossingCuts`, which the host retires, and under a room-rewinding host a crossing commits only once the tick that decided it is confirmed. No recorded transfer had told the host to retire the affected pre-crossing histories | [XR4](#xr4--publish-the-room-history-cut), [ISL-3](island-rollback-and-compact-peer-input.md#autonomous-travel-must-publish-through-the-same-history-cut) |

These are source-derived findings. The existing dog, mount and participant
crossing fixtures remain evidence for the paths they execute. They are not
native reproductions of the new combinations below.

## Progress to preserve

- [The dog fetch fixtures](../../../game/ambition_app/tests/a_dog_sent_for_an_item.rs)
  already cover route-driven pickup, entry into another live room,
  source re-entry without a second dog, and a durable lone dog's dormant
  departure. Their whole-world sync tests cover live and dormant replay.
  The closed-gate errand fixture already proves that the dog waits until
  the gate opens. A fetch is allowed to supply the intent for a Door;
  requiring another human Interact press would break that contract.
- [Errand resolution](../../../crates/ambition_platformer2d_actor/src/body/errand.rs)
  preserves the live room of its selected item on the final hop. It refuses
  an ambiguous intermediate definition and a route to a live item through
  a dormant intermediate room. These are useful existing distinctions.
- [REL3](relationship-endpoints-and-transitions.md#rel3--prepare-a-transfer-cohort-and-native-relation-dispositions)
  already adds active mounts and limbs to the departure group, places the
  mount under its rider, carries a possessed body's home in membership,
  and ends split rides/captures through their native owners. The
  [NPC rider fixture](../../../game/ambition_app/tests/a_rider_leaves_with_its_mount.rs)
  and [publication fixtures](../../../game/ambition_app/tests/carried_item_crosses_rooms.rs)
  remain completed receipts. A capture is not a carry edge by default.
- [ISL-3a](island-rollback-and-compact-peer-input.md#isl-3a--retain-the-transfer-footprint-and-its-membership-cut)
  already records the affected histories of lifecycle operations, permits
  corrections before publication, and retires only those histories at the
  cut. Its participant witnesses remain completed.
- [IR1–IR4](item-recipes-and-live-continuity.md) retain item recipes,
  canonical extent, shared allocations and checksums, and capture at the
  required native boundaries. Ordinary motion does not rebuild dormant
  recipes. The new custody consumer does not reopen that work.
- The [movement transit](../../../crates/ambition_platformer2d_core/src/movement/authority.rs)
  resets departure contact state and records a discrete arrival. It does
  not turn a teleport into a swept contact path. Preserve that authority.

## XR1 — Derive the cohort from native custody

*First step landed 2026-12-01 (live-to-live crossings).* `CrossingCohort`
now reads native `ItemCustody::Held` as well (`held_by`). On the two direct
live-to-live roads, `leave_through_zones` and the errand crossing,
`crossing::carry_held_items` gives each item a member holds the
destination's `InRoomInstance`. It then writes the item's whereabouts as
`Placed` in the destination at the holder's arrival
(`AuthoredOccurrences::admit_crossing`, the road a walking body already
takes). It writes only for an authored item or one the ledger remembers.
Custody and terminal rows are refused there. `arrive_carried_items` places
the item at its holder as before. Residency is unchanged: no `InCustodyOf`
is added to an NPC-held item, and the dormant roads do not read
`held_by`, so XR3 keeps its scope.

A temporary native probe (not kept) extended the next-door Blink fixture.
The dog fetched the Blink in `basement_npcs`, then `actor.leave_through
return_door` sent it to the live hub. Alice left `basement_npcs`, which
retired, and walked back, which rebuilt it. Then the dog let go in the hub.
Before the change: after the crossing the Blink was still stamped
`basement_npcs` with its row `Placed{basement_npcs}`. The room's retirement
despawned it while the dog kept the `blink` hand spec, and re-entry built a
Blink lying in `basement_npcs`. After it: the Blink crossed with the dog,
its row became `Placed{central_hub_complex}`, and it survived the
retirement. Re-entry built no second Blink (5 roots admitted, not 6), and
released in the hub it was the one Blink, lying there. A second probe ran
the fetch and the crossing under a sync test (check distance 4) and stayed
healthy.

Still open:
- A row's `at` is the holder's arrival until the item's next resting
  capture.
- ~~Retained exit context and destination fallback (REL4).~~ Landed
  2026-12-01: an accepted arrival sets each carried item's fallback to its
  holder's arrival (`arrive_carried_items`).
- ~~The dormant group (XR3) and the hosted history cut (XR4).~~ Their first
  steps landed (below).

Run with this change (2026-12-01): `ambition_platformer2d_actor` lib 595,
`ambition_held_items` lib 61. The app filters `dog carried crosses rider
custody depart errand two_players raid_brute` gave 139 passed and 4
ignored. Not run: the full app suite.

### Source path

[take_ground_item](../../../crates/ambition_held_items/src/lib.rs) records
`ItemCustody::Held { holder }`, the hand and its material basis. The
residency projector deliberately adds `InCustodyOf` only when the holder
travels outside ordinary room residency. An item held by a room-resident
NPC remains resident with that room. The item-domain fixture preserves
this rule.

[CrossingCohort::edges](../../../crates/ambition_platformer2d_actor/src/body/crossing.rs)
reads `InCustodyOf`, active rides and limbs. It does not read native
ItemCustody. Thus an ordinary NPC that picks up a physical item can have
a crossing cohort that contains the body but omits the held occurrence.
This is the same distinction that required native mount edges in REL3;
the mount correction is present, but it does not cover items.

The live failure path is specific:

1. An NPC takes an item in room A through the ordinary pickup path.
2. `actor.leave_through` sends it into live B. The body's room stamp moves;
   the held occurrence keeps its stamp in A.
3. The residency projector still sees a room-resident holder and does not
   add a carry marker. It does not restamp the item from the holder.
4. A later publication retires A while a seat keeps B live. The
   [room-resident sweep](../../../crates/ambition_platformer2d_runtime/src/room_transition/commit.rs)
   includes the item. [Publication](../../../crates/ambition_platformer2d_publication/src/transaction.rs)
   despawns it, while the NPC in B retains its HeldItem specification.

The current defect loses the physical held occurrence. Do not describe
this trace as two simultaneous physical copies. That is a hazard of an
incomplete correction: moving only the item's stamp into B leaves its
authored-source suppression unresolved.

Pickup does not itself write an occurrence/custody row. The live occurrence
projection reads InCustodyOf and away-body facts; the placed-item recorder
skips Held items. With no row, source construction chooses Authored; an
older Placed row in A also permits reconstruction there. A correct live
transfer must therefore settle the item's occurrence disposition as well
as its membership. See
[continuity](../../../crates/ambition_platformer2d_shared_tangle/src/lifecycle/continuity.rs)
and [construction](../../../crates/ambition_platformer2d_publication/src/construction/mod.rs).

### Correction and first proof

Let the item owner supply its actual held-occurrence edge and the
disposition required by this crossing. Compose it with existing native
ride/limb edges at the accepted root. Keep room residency a derived
lifetime policy; inserting InCustodyOf on every NPC-held object would
change room retirement semantics to repair a different consumer.

Membership, source suppression, held relation and retained exit context
must agree after the cut. Keep the item owner responsible for those facts.
Use [REL4](relationship-endpoints-and-transitions.md#rel4--retain-exit-context-and-authorize-endpoint-succession)
for destination fallback/material meaning. Merely adding an item to a
generic entity list is insufficient. A live suppression record must survive
ordinary projection; it must not claim a durable holder reconstruction that
the dormant road cannot perform.

Extend the existing dog/NPC fixture: native pickup in A, authored departure
to live B, source retirement and re-entry, then native release. Assert one
physical occurrence with the original identity, one hand owner, correct
room membership and an admitted release in B. A room-resident holder that
never travels is the control. Do not require a new permanent global relation
graph or update a second hand pose on every frame.

## XR2 — Resolve and admit the actual destination

*First step landed 2026-12-01 (route and passability on the direction
road).* `leave_through_zones` now reads the same facts as a player's
crossing of the zone:
- A shut gate portal (`GatePortalRegistry::lets_through`) keeps the body
  waiting in its zone.
- A dialed ring route (`GateNetworkState::route_from`, then
  `transition_into`) is taken before the static edge, as `route_zone` does.
- A destination definition with several live instances is no longer the
  dormant branch: the body waits in the zone, whole, and nothing despawns.
  Only zero live instances is dormant.
- A zone with neither a route nor an edge still leaves the scene, as
  authored exits use it.

A temporary native probe (not kept) made the hub's basement door a gate
portal with its switch off and sent the dog through it with
`actor.leave_through`. With the check, the dog waited in the zone for 91
ticks and crossed 40 ticks after the switch was set. With the check switched
off it crossed the shut portal at tick 13. The ring-route and
several-instances arms were not driven natively.

*Second step landed 2026-12-01 (arrival admission for the moving body and
the mount it rides).* `crossing::admit_crossing_arrival` places a crossing's
cohort at a transition's arrival, which is the standard body's centre
(`PLAYER_HALF_H`; `rooms::arrival_feet`). The body that stands on the floor
keeps that body's feet:
- A body alone keeps those feet at its own height.
- A root that rides a mount in its cohort has that mount seated beneath it,
  as `ambition_mount::arrive_attachments` seats it afterwards
  (`mount_root_beneath`). The ride is lifted so the mount's feet are the
  arrival's feet, and the rider is on its seat.

Each of those bodies must fit whole (`rooms::body_fits`) in the destination
walls as it meets them: the live collision view
(`CollisionWorld::room(..).solids_for(body)`), or the authored world when the
room has none. A body that passes solids (`CollisionWorld::passes_solids`)
is not asked. A ridden mount whose seat cannot be read is not admitted.
There is no search. Both live crossing roads call it. Outcomes:
- A cohort that fits transits there, and its ledger feet follow.
- A cohort that does not fit stays whole in its source room:
  `LeaveRefusal::NoRoomToArrive` on the direction road,
  `ErrandRefusal::NoRoomToArrive` on the errand road.

A temporary probe used the REL3 arena fixture with a pirate NPC (catalog
size 36.8×67.7), sent through the arena's door into Alice's live room.
- **Clear:** it crossed with its feet at the nominal 445 and settled onto
  the floor at 448.
- **Clear, previous code:** it arrived centred on the arrival with its feet
  at 455.85, about 8 px into the floor, and was pushed out over the
  following ticks.
- **Solid block over the arrival in the destination's live geometry:** it
  was refused with `NoRoomToArrive` and stayed in the arena.
- **Same block, admission switched off:** it crossed into the block.

The mount's seat used the REL3 rider witness
(`a_rider_leaves_with_its_mount`): a pirate on the arena's authored giant
(630.5×464.1), sent through `gnu_ton_arena_exit` into the 512-high
`gnu_ton_approach`.
- **Authored size:** standing on the arrival's feet (445), the giant's top
  is at y=-19 and the rider above it, both outside the room. Neither fits,
  and the crossing is refused. The arena has no other door, so this ride
  cannot leave the arena by a door.
- **Half scale (the witness now uses this):** both fit. The giant's feet
  are at 445 and the rider is on its seat.
- **Half scale, admission switched off:** the rider came out at the nominal
  arrival and the giant was seated beneath it with its feet at 688.5, 243 px
  under the arrival floor.

Run with this change: `ambition_platformer2d_actor` lib 595 passed;
`ambition_platformer2d_world` lib 198 passed; the same app filters 233
passed, 1 failed and 12 ignored. The failure,
`a_candidate_session_the_transaction_refuses_leaves_the_live_session_playable`,
waits for the refusal against a wall-clock ceiling: it failed twice while the
box was loaded and passed alone on a quiet box.

*Dormant feet landed the same day.* A durable body that crosses alone into
a room that is not live is rebuilt there from its `Placed` row, on the
row's feet. `crossing::admit_dormant_arrival` gives those feet as a live
arrival's (`rooms::arrival_feet`), where both roads wrote the feet of a
body centred on the arrival. The body must also fit whole there in the
room's authored walls, its only walls while it is not live. Otherwise it
stays whole: `LeaveRefusal::NoRoomToArrive` or
`ErrandRefusal::NoRoomToArrive`. A temporary probe used the dog errand into
a room nobody holds (`a_dog_sent_for_an_item_in_a_room_nobody_holds_leaves_for_it`).
The dog is 64 high; its row now records its feet at 701, the arrival's,
where the previous code recorded 710, 9 px into the floor. The refusal arm
was not driven natively; it uses the fit check whose live arm was.
Run with this change: `ambition_platformer2d_actor` lib 595 passed; the app
filters `dog errand leave depart rider dormant a_save_remembers` 92 passed
and 6 ignored.

*Scoped errand item resolution landed the same day.* `errand_crossing`
took the first in-world item of the errand's identity, so ECS order chose
between two live instances of the room that authors it. It now reads every
such item. One in the body's own room is the in-room leg's (`Gone` for a
crossing). Exactly one in another live room is the target. Two or more in
other rooms are refused as `NoRoute`: the errand names neither, as a route
through a definition that is live twice is refused. A temporary unit probe
used the two-cellar fixture of
`the_crossing_goes_into_the_live_room_the_item_lies_in` with the Blink in
both cellars. It gave `NoRoute`, and with first-found selection restored it
gave `Live(2)`, the cellar spawned second. Run with this change:
`ambition_platformer2d_actor` lib 595 passed; the app filters `dog errand`
15 passed and 1 ignored.

*Every member fits, landed 2026-12-02.* `admit_crossing_arrival` now also
asks each other member of the crossing: a limb, a body in custody, an
attachment of the mount. It walks the cohort's anchor edges from the root
(and the seated mount) as `arrive_attachments` settles them. Each member
keeps its offset from its anchor and must fit whole in the destination
walls; a body that passes solids is not asked. `SeatReads` gained a
read-only kinematics query under the same filter, so the road's own moving
root stays out of it. A temporary probe (not kept) ran
`a_rider_sent_through_a_door_takes_its_mount_and_stands_where_it_arrived`:
- **As shipped:** the half-scale giant's three limbs arrive at
  (1408, 213) and fit, and the ride crosses.
- **One limb moved 3000 px up just before the crossing:** that limb would
  arrive at y −2787 and does not fit, so the crossing is refused.
- **Same limb, check switched off:** the ride crosses and the limb comes out
  3000 px from its giant (the test's limb assertion fails).

Run with this change (2026-12-02): `ambition_platformer2d_actor` lib 595.
The app filters `dog carried crosses rider depart errand two_players
raid_brute gate portal_npc leave` gave 234 passed, 1 failed and 13 ignored.
The failure, `the_shark_carries_its_rider_on_the_published_saddle`, panics
reading the shark sheet's published Saddle landmark before anything crosses
a room; this checkout's sprite store was not rebuilt for it. Not run: the
full app suite.

Still open:
- Rechecking gate, destination and body facts at an accepted cut. Read
  2026-12-02: on the live-to-live roads this holds by construction.
  `leave_through_zones` and `cross_on_errands` each read the gate
  (`lets_through`), resolve the destination, admit the arrival and move
  the cohort in one call of one system, so nothing changes between the
  permission and the mutation. A body that is refused or waiting asks
  again on its next tick from current facts. The one crossing held for
  confirmation, on the hosted road (XR4), asks all of them again on the
  tick it commits. The errand
  road plans through the static room graph (`transition_through`) and
  does not read a dialed ring route, as the direction road does; a ring
  zone with no static edge refuses the errand as `NoRoute`.
- ~~Returning a refused crossing to the travel owner (TR4).~~ Landed
  2026-12-10: a refused crossing settles the caller's ticket
  (`no_room_to_arrive`, `cannot_leave_whole`), and a departure answers at
  its crossing ([extension contracts](extension-domain-contracts.md#complete-native-operations-sa3)).

Run with this change (2026-12-01): `ambition_platformer2d_actor` lib 595.
The app filters `dog carried crosses rider depart errand two_players
raid_brute gate portal_npc leave` gave 235 passed and 12 ignored. Not run:
the full app suite.

### Current route distinctions

[leave_through_zones](../../../crates/ambition_platformer2d_actor/src/body/direction.rs)
uses static `RoomSet::transition_through`. It does not read gate phases or
the selected gate-network route. By contrast, the
[participant detector](../../../crates/ambition_platformer2d_session/src/rooms/systems.rs)
uses `route_zone`, which consults `GateNetworkState::route_from` before
falling back to the static transition. Errand crossing already asks
`GatePortalRegistry::lets_through`.

Consequences for a supported authored direction:

- A closed portal does not receive the errand/participant passability check.
  Reaching the direction's zone can commit a crossing anyway.
- An already dialed ring without a static edge can return no static
  transition. Direction treats this as leaving the scene and despawns the
  cohort. Consuming a currently selected route is separate from future
  AI planning that chooses and dials a route.
- A definition with zero live instances and one with several live instances
  both enter the same dormant/despawn branch. Ambiguity is not dormancy.
  It supplies no particular live destination and no evidence that the
  occurrence should retire.

Errand's final-hop distinction also has an admission limit. `Errand.fetch`
holds a SimId, and `errand_crossing` selects the first in-world item with
that ID across the visible rooms. Two live instances may contain the same
authored placement. The existing exact-room fixture creates only one
matching item. Preserve its result; require an exact accepted occurrence
or a unique scoped resolution before calling that selection exact. Do not
make ECS iteration order choose the target.

### XR2A — Duckworth below the mail tram

**Open.** During the [Act Zero opening](../game/act-zero.md), the party
used the mail tram and Scout followed. Two of the three visible travelers
moved along the ground. Duckworth's sprite **appeared** stuck about
100–200 pixels below the surface. The direction, body position and exact
offset are unknown. This report does not establish a failed transfer.

1. Open the survey pass. Follow the mine party from the inn through the
   precinct. Record the actual hops. Cover `ga_mail_tram_to_lane` in
   `intro_gate_clearing` and `lane_to_gate_mail_tram` in
   `intro_hobford_lane` in both directions. Cross immediately behind
   Duckworth, a few ticks before him, then after his next leg starts.
   Keep the destination live with a second seat on one run. On another
   run let the party enter it unseen and follow partway through the walk.
   Repeat from a save in transit. Keep real travel speed for the witness.
2. Capture the last source tick, the transfer, first visible frame and
   first movement after arrival. Compare Duckworth with a traveler who
   landed correctly. Follow each SimId through live room instance,
   occurrence position, route and hop, saved feet, body size, collision
   bounds and support surface. Draw the body and floor over the image.
   Compare the actor root, sprite parent, foot pivot, pose, interpolation
   history and camera transform in the same coordinate system.
3. If the body is wrong, trace `crossing::admit_crossing_arrival`,
   `journey_dormancy.rs` (`Step::Cross`, `Step::Enter` and intermediate
   `DormantLeg` positions), construction and `resume_journeys`. Check
   whether a point between two valid stops lies inside the hill.
   Resolve feet and clearance for the actual body on the correct
   traversable surface before it becomes live. Keep the next route
   reachable. If the body is correct, trace the view binding through
   retirement and recreation, rig origins and motion history. Check
   Duckworth's ordinary walk away from the tram as a control.
4. Fix the first owner that diverges. Do not move the tram, apply a
   Duckworth offset or snap every traveler to the nearest floor. Preserve
   intended airborne arrivals. Verify one body and view per traveler,
   feet on the same visible surface as the collider after landing, no
   penetration or freeze, continued progress to the arch and the return
   trip. Keep a focused regression for the fault and a Medium clip of the
   group crossing. Recheck during a renewed destination preparation
   [after a continuity change](room-transition-loading.md#t0--keep-a-valid-crossing-when-its-destination-changes).

### Arrival is another admission input

Both direct crossing paths call `transit_body` at the transition's nominal
arrival. A Door arrival in
[rooms::spawn](../../../crates/ambition_platformer2d_world/src/rooms/spawn.rs)
uses the fixed `PLAYER_HALF_H` of 23 plus a 3-pixel margin. The direct paths
do not check the arriving body's actual shape against destination geometry.
This proves a missing check; it is not a claim that a particular shipped
door has reproduced an overlap in this review.

Participant staging already consults destination geometry and actual size.
Do not copy `validated_spawn` as if it were a refusal API: when its search
finds no clear point it returns the clamped base. The common contract needs
an admitted placement or a refusal for the actual body/material and native
attachments. An explicit bounded placement policy may select a nearby
clear point. It must not claim arrival at an invalid point or introduce a
general collision repair step. The successful transit still uses the
existing movement owner.

The existing REL3 rider fixture supplies a concrete placement customer.
In [the authored map](../../../game/ambition_map_assets/ambition_content/worlds/sandbox.ldtk),
`gnu_ton_arena_exit` leads to room `gnu_ton_approach`, whose height is 512.
The target zone `gnu_ton_approach_to_arena` has bottom 448, with solid floor
below it, so the nominal rider root arrives at y=422. The fixture spawns
a rider 39 high. With ordinary material and the
[authored resting saddle](../../../game/ambition_content/assets/data/character_catalog.ron)
at y=-232.05, native saddle alignment gives the mount root y=673.55,
already below the room. This is source arithmetic, not a measured pose:
[drawn ledges](../../../crates/ambition_platformer2d_runtime/src/drawn_ledges.rs)
can change the saddle height. The native witness must read the actual
accepted seat, material and complete footprint. Preserve the existing
alignment receipt and add the missing physical admission.

### Correction and first proof

Resolve one crossing request through current source-zone routing and
passability. Keep these outcomes distinct: a selected live instance, a
supported dormant destination, a declared terminal scene exit, an ambiguous
target, a closed/unavailable route, and a refused arrival. A missing static
edge must not turn all other cases into successful terminal departure.

The arrival policy consumes the accepted body's geometry and the resolved
destination view. Recheck changed gate, destination and body facts at the
accepted cut. An operation held for confirmation may not use an earlier
permission after its inputs change. Return the result to the accepted
travel owner through [TR4](scripted-travel-and-navigation-execution.md#tr4--finish-story-work-from-native-results);
normal condition queries and fire-and-forget directions keep their role.

Reuse existing fixtures for native direction through a closed/open gate,
an already dialed ring, and duplicated destination instances. Add the
two-matching-item control to the scoped errand resolver. For placement,
use a body larger than the nominal doorway body, a clear destination and
a blocked destination; prove refusal leaves the source whole. These checks
do not require general dynamic-world route search or new navigation graphs.

## XR3 — Settle dormant departure before retirement

*First step landed 2026-12-01 (refuse what cannot be rebuilt).* The two
dormant roads now read the whole native group, including held items
(`CrossingCohort::held_by`), before they retire anything:
- The errand crossing refuses a group of more than the lone body, or a full
  hand. The errand ends `Refused(CannotLeaveWhole)`; before, it waited
  silently on the group, and a held item was not asked about.
- `leave_through_zones` refuses the same for a durable body. Its `Leaving`
  records `refused: Some(LeaveRefusal::CannotLeaveWhole)` (in the rollback
  probe) and the body stays, whole, instead of being booked and despawned
  with its group. A non-durable body's group still leaves the scene; that
  terminal policy is unchanged and still owes persistent goods a
  disposition.
- The empty-handed lone dog still leaves and is rebuilt.

A temporary native probe (not kept) had the dog fetch the Blink in the hub
with only the hub live, then sent it with `actor.leave_through npc_door`
to the dormant `basement_npcs`. With the change the dog reached the zone at
tick 709 and stayed, still holding the Blink, with the refusal recorded.
With the check switched off it was despawned on that tick, and the Blink
fell back into the hub `InWorld`. The errand arm was not driven natively.

*Second step landed 2026-12-04 (a held item is put down where its holder
arrives).* A durable lone body crossing into a room nobody holds can now
leave with a full hand on both dormant roads, provided the ledger can
remember every item in that room. That means each item is authored or
already has a row, and its row is absent or `Placed`. Each item's row then
places it in the destination at the holder's arrival
(`crossing::place_held_items_in_dormant`), and the item leaves the live
world with its holder. The destination builds the item lying there, and the
holder, rebuilt from its own row, has an empty hand. An item the ledger would
not remember (an anonymous mint) still refuses the crossing,
`CannotLeaveWhole`. A group of more than the lone body is refused as before.
This is the "placed item, empty hand" policy from the proof below; continued
holding across reconstruction is not built.

Witness: `a_dog_that_leaves_holding_an_item_puts_it_down_where_it_arrives`.
The dog fetches the hub's Blink, and `actor.leave_through` sends it through
`npc_door` while `basement_npcs` is dormant. Both rows then name the
basement. When Alice goes there, the room builds the dog once and the one
Blink, lying within 96 of it. Back in the hub, neither is built again. The
errand's dormant arm shares the helper but was not driven natively.

A navigation finding from the setup: sent from the hub's upper ledge
(998, 1600) toward `npc_door` on the floor below, the dog's walk ended
`ExecutionFailed`. Fixed 2026-12-05: the route's first leg is a drop through
the one-way ledge, and the NPC follower passed the leg's held down only at
full speed, so a walk-paced drop pressed a plain jump (six hops in place,
then out of tries). The follower now keeps the stick's up/down at any pace,
as the seat autopilot always did. A temporary probe (not kept) then dropped
through on its first press and left by the door at tick 562. The witness
still starts the dog on the door's floor, as the existing dormant test does.

The refusal now reaches a scene through `actor.departure_refused` (TR4).

Still open:
- A mount disposition the dormant constructor can rebuild, and continued
  holding across reconstruction.

Run with this change (2026-12-01): `ambition_platformer2d_actor` lib 595.
The app filters `dog errand rider depart leave raid_brute carried
boss_stage` gave 110 passed and 6 ignored. Not run: the full app suite.

The existing dormant dog receipt covers a durable lone body. It does not
establish an item, rider, mount or limb reconstruction protocol.

The errand dormant arm admits the root's Placed row only when
`moving.len() == 1`, then despawns the body. XR1 makes that guard incomplete:
an NPC-held item may be absent from the set. The item remains in the source
and later becomes an orphan release there. The dog leaves with a full
hand but its physical item does not make the trip.

Direction's dormant arm has no corresponding group restriction. It books
the eligible root and despawns the recognized group, which can include an
active mount and limbs. Mount custody is SessionOnly; a root Placed row
does not describe that graph. The code also discards the booking result.
This pass found no concrete live-root producer that makes that result false;
do not invent a separate terminal-row bug. Still, the accepted settlement
must be the condition for retirement, not a best-effort side effect.

The first correction is bounded: determine the full native cohort, admit
only dormant dispositions the existing constructor can reconstruct, and
refuse or retain the operation when required members are unsupported.
Report the reason to the travel owner. Do not silently shed an item, erase
a mount, or wait forever without a declared pending reason. A terminal
scene exit remains an explicit different policy; it still needs native
dispositions for persistent goods and split relations.

Prepare the root and every retained member's destination obligation before
retiring any member. Apply it at the same accepted boundary as membership,
relation ends and history. Reuse the occurrence/recipe owners and their
construction inputs. A full durable mount graph is later work unless the
selected content needs it. Cross-version save migration remains deferred.

**Proof:** a full-hand NPC and an active rider attempt the dormant road.
Unsupported groups must remain intact in the source with a truthful
result. The existing empty-hand dog must still leave and reconstruct once.
If a held-item disposition is implemented, wake the destination and then
reopen the source. Prove the original item once with the admitted outcome:
a placed item has the correct placement and an empty hand; continued
holding has restored custody and a later native release. Neither policy
may be implied merely by a root-only Placed assertion.

## XR4 — Publish the room-history cut

*First step landed 2026-12-01 (conservative cut).* The two direct crossing
systems now publish the rooms they touch into `DirectCrossingCuts`
(shared lifecycle; installed only by the hosted room-rollback host):
- A live crossing publishes its source and destination.
- A dormant departure publishes its source.

The host drains the cuts at its next live cut (`follow_the_live_cut`,
beside the lifecycle operation's footprint) and retires those rooms' saved
histories, as ISL-3a does. A late input for such a room then drives its seat
from the next tick, the declared disposition. Both crossing systems are
also gated off during a `RoomReplay`. There the destination is hidden and
would read as dormant, so the body waits for the next live tick. Room C's
history is untouched.

A temporary native probe (not kept) booted a hosted host in the hub with
`RewindsGuestRooms`. Alice went next door and her seat was made a guest
seat. `actor.leave_through npc_door` sent the dog from the hub into her room
(arrival at tick 207). A guest input dated three ticks before the arrival,
differing from the used one, then reached the host.
- With the change switched off, her room rewound to before the arrival and
  the dog was gone from the world: no body of it in any room.
- With it on, the room was not rewound (one `not_rewound`) and the dog stayed
  in her room.

The source-replay arm and an item carried through the same case were not
driven.

*Second step landed 2026-12-04 (a decision waits for confirmation).* Under
a host that rewinds rooms alone, a direct crossing no longer commits on the
tick it is decided. The first tick on which `leave_through_zones` or
`cross_on_errands` would move a body (it is at its zone and the gate lets it
through) records `DepartureDecided { zone, on }` on the body (rollback
component `actor.departure_decided`, schema v568). The crossing commits on a
later live tick, once `ConfirmedFrameBoundary.confirmed` has reached `on`,
and then reads gate, destination and arrival again from current facts.
- A source correction withdraws an undecided departure. The record is a
  rollback component, so a rewind to before `on` removes it, and the replay
  decides again from the corrected facts. A body that is no longer at its
  zone, whose gate has shut, or whose crossing now names another zone,
  drops the record.
- Both systems now run during a `RoomReplay`, so a replay records the same
  decision on the same tick. They commit only on a live tick, where the
  destination is visible. Without that, a host whose guest is always late
  re-decided on every rewind and never committed (the first probe below).
- The gate holds only on the hosted road: `DirectCrossingCuts` present and a
  `ConfirmedFrameBoundary` that is current (`current >= now`). GGRS is not
  gated. Its confirmed frame depends on the network, so peers would commit
  on different ticks and desync.

A temporary native probe (not kept) booted the hosted host with Alice in the
switch lab and Bob in the hub. It sent the hub's narrowest NPC
(`npc_kernel_guide`) through `switch_lab_door`; the companion dog, 93 px
wide, does not fit at that door's arrival and is refused `NoRoomToArrive`.
- Without `RewindsGuestRooms`: decided and crossed at tick 111.
- With it, inputs on time: decided at 111, crossed at 112.
- With it, Alice's input ten frames late (17 rewinds of her room): decided
  once at 111, crossed at 122. One body, in the lab.
- Before replay could decide, the late arm re-decided on every rewind
  (111, 121, 122, … 170) and never crossed.

*Third step landed 2026-12-04 (the destination binds the decision).* The
record now also stores where the crossing goes, as it read on the deciding
tick (`CrossingDestination`). The possible destinations are:
- the one live instance;
- a dormant room, by id;
- out of the scene;
- undetermined, meaning several live instances.

Each waiting tick reads the destination again. A crossing whose destination
changed while it waited is decided again on that tick, and so it waits for
that tick's confirmation. The destination can change because the ring was
dialed elsewhere, or because the instance was retired or joined by another.
The change may itself come from a room that a late input corrects. Without
this, a crossing confirmed toward B committed into C. The tick that showed C
had never been confirmed, and correcting it left the body in C. Both
`leave_through_zones` and `cross_on_errands` route before they decide. Unit
test: `a_crossing_whose_destination_changes_waits_again`.

Landed 2026-12-14: the destination keeps its history across an import.
The crossing cuts only the source and publishes its cohort as an import.
The host saves the cohort at its arrival, and a destination replay from
before the arrival restores it on its tick
([receipt](island-rollback-and-compact-peer-input.md#autonomous-travel-must-publish-through-the-same-history-cut)).

Run with this change (2026-12-01): `ambition_platformer2d_actor` lib 595,
`ambition_hosted_world` lib 10, `ambition_platformer2d_shared_tangle` lib
367. The app filters `guests_room hosted dog errand two_players island
rider depart` gave 133 passed and 5 ignored. Not run: the full app suite.

The direct systems run in GameplayGated after body/item custody. Neither
records a PendingLifecycleCommit nor an equivalent accepted history cut.
They change membership and pose inside the simulation.

[The hosted room coordinator](../../../crates/ambition_hosted_world/src/room_rollback.rs)
learns affected histories from the pending lifecycle operation. It also
tracks changes to guest-seat room membership. An autonomous body crossing
with no seat change triggers neither source. Its source and destination
histories remain eligible for replay.

The concrete destination failure is:

1. B has a guest and snapshots from before an NPC arrived from A.
2. The direct crossing moves that NPC to B on a live tick.
3. A changed late input makes B restore a pre-arrival snapshot.
4. [RoomSnapshotRows::restore](../../../crates/ambition_platformer2d_runtime/src/rollback/room_snapshot.rs)
   despawns current B members absent from that snapshot, including the NPC
   and any companions that actually transferred. A is not replayed, so
   it does not reproduce the outgoing crossing.

Source replay exposes the other side. Foreign room roots are Disabled;
normal LiveRoomSpecs queries cannot see them. Direction may interpret the
hidden destination as dormant and retire the actor during source replay.
Direct ledger booking does not supply the missing native import or cut.

ISL-3a fixed the analogous participant history boundary. Keep that receipt.
The dog sync fixtures use whole-world rollback settings; they are not
hosted independent-room proof. Missing rollback component registration is
not this diagnosis.

### Correction and first proof

Retain the exact accepted travel use before mutation. An equal-valued
replacement Visit or Errand cannot inherit its transfer or consume its
result. At its accepted live boundary, bind the complete cohort, source
and destination authority, dispositions
and affected room histories. Share this contract with the existing
lifecycle/host owner; do not require every NPC to occupy the participant
coordinator's single-operation slot.

The first implementation can use the current conservative confirmation
policy. Keep the affected prefixes available for correction before the
cut. A correction may withdraw a still-undecided departure. Once accepted,
apply native membership/transit/settlement and retain the published cut
until the host consumes it before the next late-input restore. Retire only
the affected pre-cut histories. An unrelated room C keeps simulation and replay.
Existing ISL-3a conservatively retires touched histories after a recorded
lifecycle refusal as well as success, unless withdrawn. Preserve that
declared policy; this audit does not require changing it.

Gating publication off during RoomReplay is necessary but insufficient:
it does not protect a body that arrived on an earlier live tick from B's
later restore. Keeping B's history across an import would require a
retained native import at B's replay input cut; ISL-3a already distinguishes
that later protocol. No global history reset is required for the first
correction.

Extend the existing hosted fixtures with a native NPC transfer and a
destination correction dated before arrival. After XR1, carry a physical
item through this same case. Assert one occurrence, one accepted custody
and the correct arrival. Correct the source before acceptance to cancel
the trip, including a dormant booking control. Keep room C correcting
while the operation waits and commits. A hand-stamped membership test
does not exercise the faulty boundary.

## One crossing road (SA7, 2026-12-10)

The errand's road (`errand::cross_on_errands`) and a scene's leave-through
(`direction::leave_through_zones`) each wrote the direct-crossing transaction
out in full: the XR4 confirmation gate, the cohort (XR1), live and dormant
arrival admission (XR2), the membership writes, the held items, the history
cut, the transit, the REL3 settlement and the ledger rows. Each XR slice had
to change both, and the copies had drifted:

- With no ledger, a durable body leaving for a room that is not live was
  despawned without a row; an errand waited in the zone forever.
- A ledger that refused the dormant row was ignored by one road and retried
  every tick by the other.
- Only the leave-through settled the splits (rides, captures) before the
  despawn.
- A refused crossing ended the errand without settling its caller's ticket.

`crossing::CrossingRoad` (one system parameter) now owns how a body goes:
`due` is the XR4 gate and `cross` is the transaction. A road decides only
where its body goes and when it stands in the zone. Where the copies
differed, one rule now applies. Into a room that is not live, a durable body
goes alone, and only when the ledger remembers it and what it holds there;
otherwise the crossing is `CannotLeaveWhole` and the cohort stays whole. Any
other body, and a cohort the zone leads nowhere, leaves the world after its
splits settle. A third road (a life's cross-room walk, for instance) calls
`cross` and does not reimplement it. No third road exists yet; when a
customer selects one, it is this section's next action.

Evidence: the actor crate's 572 unit tests, and 130 `app_it` tests covering
the dog's errands, a rider leaving with its mount, rooms that rewind alone,
a character left elsewhere, the gate network, the raid brute and intro
scenes (played, skipped and under the sync test), a broken wall, a carried
item crossing rooms, two players in two live rooms and room occupants.

## Execution order and cost

First establish XR1's complete native cohort and XR4's accepted publication
cut for one live-to-live customer, with XR2's destination, passability and
arrival admission required at that first cut. Then enforce XR3's supported
dormant subset before expanding it. This is an order within the existing correctness work; it
does not reorder the product queue.

Do work for an active crossing and its affected relations. Keep direct
flat navigation, cached geometry, the shared body transit and live-room
reuse. Dormant rooms need no per-tick simulation or relation scan. Do not
require asset preparation, all-room graph rebuilding, complete motion
journals, a global relation index or a full-session rebase for an NPC's
live-to-live crossing. Cost claims need measurement when implementation
changes; this review supplies no timing result.

## Recommended next audit

**Live content reload and active character/form replacement.** Follow one
NPC with an accepted Visit and a held item through a compatible content
reload, an incompatible capability change and a refused candidate. Inspect
what is retained, rebound or retired at publication, including the script's
pending result and the next native body step.

Start with [content generation and reload](content-generation-and-reload.md),
[prepared facets](capability-linking-and-prepared-facets.md),
[form rebind](controlled-character-actor-kernel.md#form-rebind--admit-and-apply-the-complete-intrinsic-form)
and [native completion](native-action-completion.md). Preserve candidate
publication, immutable prepared generations and existing retain/rebind
rules. Promote a new correction only from a concrete consumer failure.
This connects the custody/travel findings to faster scripted iteration
without selecting cross-version save compatibility or a new reload framework.
