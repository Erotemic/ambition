# Reusable authored world composition — Engine 1.0 design program

**State:** W1 and W2 are implemented. They share checked local references and
native construction across actors, lifts, switches and doors. W3 remains a
content-authoring proposal. W4 below is the remaining occupied-door operation
found by source review at `c903d99e8c2e` on 2026-11-29. It does not reopen the
construction work. The gameplay review at the same source adds the
[local-operation authority follow-through](#local-operation-authority-in-admission-and-retirement)
below. [The work queues](../queues/README.md) select work. These reviews ran no engine,
gameplay test or benchmark.

## Goal

An author can place or create a reusable mechanism whose parts refer to each
other. The mechanism has local names, explicit parameters and explicit external
bindings. Each occurrence owns its state. It uses ordinary domain construction,
behavior and publication.

The useful shared operation is to bind a definition's local references to one
instance. An authored hierarchy, a spatial parent tree and a lifecycle owner
are separate relations. None requires the others to have the same shape.

## Current authority and evidence

The former hold relied partly on the absence of a type named `Assembly`,
`Prefab`, `Composition` or `Motif`. That is no longer a useful design test.
The authored `PlacementKind` is still flat, but current construction can bind
references among several objects before they become visible:

| Existing operation | Owner |
| --- | --- |
| Distinguish an existing occurrence from a name local to a creation batch | [`ObjectTarget::Live` and `ObjectTarget::Local`](../../../crates/ambition_world_port/src/object_target.rs) |
| Prepare root state and state owned by each object | [`ComposedInitialization`, `OwnedObjectState`, `ObjectInitialization`](../../../crates/ambition_platformer2d_construction/src/runtime.rs) |
| Allocate the batch's occurrence references, resolve local names, prepare state, then commit hidden roots | `RuntimeConstruction::commit` in the same owner |
| Bind behavior references and initialize subscriptions from the complete local map | [`BehaviorInitialization::prepare`](../../../crates/ambition_platformer2d_runtime/src/object_behaviors.rs) |
| Lower actor creation, behavior bindings and native actor relations through that construction | [`actor_creation::lower`](../../../crates/ambition_platformer2d_runtime/src/actor_creation.rs) |

The [Bridge Warden script](../../../examples/projects/bridge_warden/modules/bridge_warden.rhai)
now binds its posts during construction. W2's
[`create_mechanism`](../../../crates/ambition_platformer2d_runtime/src/mechanism_creation.rs)
uses the same local-reference operation for lifts, switches and doors, each
with its native owner. These are two distinct consumers of checked local
binding. They do not by themselves establish a reusable authored format.
Keep the W1/W2 receipts below and evaluate W3 against actual repeated authoring.

## Decision: local names and explicit bindings

A reusable definition describes its parts using names local to the definition.
Its placement or creation supplies parameters and any external references. The
owning domains prepare the parts. Construction binds their local names to new
occurrence references and publishes the complete instance through the current
transaction.

Keep these identities separate:

| Identity | Meaning |
| --- | --- |
| Definition | Shared authored content, with its admitted generation |
| Local child key | A part within that definition |
| Authored placement | One persistent use of the definition in authored world content |
| Live occurrence | The live object's identity under the owner's session and lifetime rules; distinct from a current Entity handle |
| External binding | A reference supplied by the caller or placement under a stated access rule |

A child key resolves only in its instance. It cannot fall back to a room-wide
name lookup when a local target is absent. A reference outside the instance
must use an explicit external slot. The slot declares the domain or capability
the target must provide; successful name lookup alone is not admission.

For persistent authored instances, derive child identity from the authored
placement and stable child key, within the existing room/session scope.
Reordering declarations must not change those identities. Ordinary dynamic
creation retains its occurrence and provenance rules. Do not give two dynamic
invocations the same live identity because they use the same definition.
`RuntimeConstruction` currently uses a creation sequence and row index; adapt
the authored-instance input deliberately instead of treating that index as a
persistent child key.

A persistent child-key rename changes authored identity unless an explicit
mapping says otherwise. Store the durable placement/child key in persistent
data, not a session-local ObjectRef or Entity. Restore and reconstitution
re-establish live references through the existing occurrence policy; a
rollback can restore the same occurrence, while a retired reference must not
become valid merely because a later child has the same authored name.

Parameters are typed inputs to owner preparation. Each domain states which
values can be supplied. Reject unknown parameters, duplicate local keys and
conflicting assignments. Start with a flat definition. Do not add inheritance,
arbitrary field-path patches or implicit override precedence to obtain reuse.

## Two binding stages, two lifetimes

The [capability linking plan](capability-linking-and-prepared-facets.md) owns
composition of shared definitions. At that stage, resolve the character,
movement, behavior and other definition references the assembly uses. Preserve
the source and local key in diagnostics. The result is immutable content.

Occurrence construction then resolves local child names and explicit external
bindings to live references. It prepares all required private state and
subscriptions before publication. A required child or binding that fails
preparation refuses the instance; it does not leave the other children live.
Both stages use typed domain contributions, but their reference types and
validity periods are different.

Keep domain semantics with their owners. A lift still uses kinematic motion;
a door still uses its normal gate or portal behavior; a post still receives
native damage and defeat. An assembly does not interpret those mechanics or
add a universal spawn dispatcher. LDtk and scripts can be frontends to the same
prepared construction operation.

An invocation can bind existing objects through the same occurrence vocabulary
without constructing them. [Story SS7](story-sequences.md) selects lexical
roles for a scene and conversation. Definition/local-child names, a bound
invocation role and a live population query are different values. The shared
operation is checked reference binding; construction publication and narrative
playback remain separate owners.

## Implementation slices

### W1 — express one complete creation using the existing local map

Change the Bridge Warden example to supply the warden's behavior and post
references in its creation request. Use local keys for the posts. Remove the
result-vector indexing and the follow-up attachment action that exist only to
complete this binding. Keep result handling for actual creation refusal.

If the authored declaration remains repetitive, add the smallest typed
authoring helper that expresses that batch. Do not add another port, runtime
state machine, file format or crate for this slice. Preserve the current
native defeat, retirement, durable world-count and gate behavior.

**Landed (2026-11-22).** The shipped script
(`examples/projects/bridge_warden/modules/bridge_warden.rhai`) now creates the
warden with its `ward` binding in the same `create_actors` node. The binding
names the posts by their local keys (`#{local: "north"}`), so binding and
subscriptions are complete when the batch commits, and no post can fall
before the warden is listening. Removed: the indexing into the result vector,
the `attach_behaviors` follow-up, the `attached` entry and its state field.
`made` keeps the refusal check and records what was made. The test's inline
caller makes the warden the same way. Its own `clearer` watch is still
attached after creation, because the caller is an existing body outside the
batch, which is an external reference, not a local one. No helper was needed:
the declaration is one function. Witnesses: the five `scripted_bridge_warden`
tests, unchanged in what they assert (defeats, retirements, world count, the
gate in the next room, the live edit, the portable-module methods).

### W2 — bind a mechanism with different domain parts

Use a lift, two switches and a door as the second customer. The switches bind
explicitly to the lift or its controller; the door uses its existing domain
operation. The caller supplies placement and any external destination. Domain
owners still prepare and execute motion, interaction and gate semantics.

This is a new acceptance customer, not a claim that the current actor-only
request already handles it. Extend existing typed construction contributions
where needed. Do not force a lift or door into a character solely to reuse the
first request type.

The shared part must be local naming, parameter binding, construction and
occurrence isolation. If W1 and W2 share only the spelling of a container,
keep their helpers separate. If they share that operation, define the minimal
authored assembly format and its domain lowering at this point.

**Progress (2026-11-24): the native binding a switch makes to a lift.**
Before this, a lift moved only when ridden, and no switch could drive one. Now:
- A lift authored with `lift_called` (LDtk field; spec
  `MovingPlatformMotionSpec::Lift { called }`) is sent by a switch instead.
  It waits at both stops (`LiftStage::Parked` at the far one), ignores
  riders, and `MovingPlatformState::send` takes it to the stop it is not at.
  A lift already travelling, or a rider's lift, refuses the send.
- A switch whose action is `MoveLift` names the lift's id as its target.
  `ambition_encounter_features` resolves the press in the switch's own live
  room, so the switch explicitly binds to the lift, and the platform domain
  still owns the motion. Each floor's switch sends the lift away from where
  it stands, so two switches serve both stops.

Witnesses:
- `a_called_lift_goes_only_when_sent_and_waits_at_each_stop` (world lib);
- `a_lift_switch_sends_only_the_lift_in_its_own_live_room` (app_it): the
  same lift id in two live rooms, and Bob's press sends only Bob's.

**Progress (2026-11-24): one request builds the mechanism.**
`create_mechanism` (`ambition_world_port::mechanisms`, lowered in
`ambition_platformer2d_runtime::mechanism_creation`) makes lifts and switches
together. A switch's `sends` names a lift of the same request by local key
(`#{local: "lift"}`, the `ObjectTarget` W1's bindings use). Each part keeps
its native owner:
- a switch is the interactable placement an authored `Switch` lowers to,
  committed through the runtime construction road, with `MoveLift` bound to
  its lift's construction identity;
- the lift is a switch-sent row added to the caller's room's
  `MovingPlatformSet` once the switches have committed.

Everything is checked before anything is made: keys unique, boxes finite,
each `sends` naming a lift of the request. A refusal names the switch, the
field and the key, and makes nothing. Both kinds of part have the caller
room's lifetime, as scripted breakables do. The switch wire parser now keeps
the rest of the payload as the target, because a construction identity can
contain its separator.

Witness: `a_scripted_mechanism_binds_each_switch_to_its_own_lift`
(`scripted_mechanism`, under sync-test rollback). Two copies made with the
same keys in one room each bind their switch to their own lift. A player's
press on the first sends only its lift, which parks at its far stop. A third
request with a dangling key is refused whole. Then the caller retires the
first copy's switch (`retire_creation`) under the same rollback. It leaves,
its lift stays where it was, and the second copy's switch still sends only
its own lift: a rollback through one child's retirement leaves the other
instance alone.

Still open:
- ~~the door~~ (landed 2026-11-25, below: a door is its own occurrence);
- ~~a lift has no object occurrence~~ (landed 2026-11-25, below);
- ~~the third copy in a second live instance of the same authored room~~:
  not applicable (Q188, ruled (a) 2026-11-27). In Ambition a seat entering
  an authored room joins its live instance, so no concurrent copy exists.
  The isolation and rollback witnesses stand: per-room binding across two
  different live rooms (`a_lift_switch_sends_only_the_lift_in_its_own_live_room`)
  and rollback through one child's retirement. Authored room identity and
  live instance identity stay distinct; optional instancing waits for a
  gameplay customer.

**Progress (2026-11-25): a lift is an object of its own.**
Each lift of a mechanism is now a row of the same construction batch as its
switches: `ActorConstructionParams::MechanismLift` (recipe
`ambition.mechanism-lift`) builds its occurrence, a `MechanismLift` naming
the platform row. Its identity is minted like every runtime creation's
(the caller's identity and a sequence), and a request names it by local
key.

- **The answer.** `create_mechanism` lists the switches, then the lifts'
  occurrences.
- **Retirement.** `retire_creation` takes a lift away alone. The platform
  domain's observer `a_retired_lift_leaves_its_room` removes the row from
  the occurrence's own live room only, whichever road removed the
  occurrence.
- **Rollback.** GGRS reproduces the occurrence (`entity:mechanism_lift`,
  schema 543), so a rewind across a creation or retirement brings back the
  object and its row together. The platform set is already rollback state.

Witness: `a_scripted_mechanism_binds_each_switch_to_its_own_lift` goes on,
under the same sync-test rollback, to retire the first copy's lift by its
occurrence. Its row leaves the room, the second copy's lift stays where it
was, and only the retired occurrence is gone.

**Native room continuation remains open.** The GGRS receipt above does not
cover recreation through `RoomSnapshotRows`. The lift's immutable platform
key has enrollment but no value row on that path. Keep the W2 receipt and
complete the bounded
[destructive-restore continuation](construction-and-reconstitution.md#native-continuation-after-destructive-restore):
restore the lifetime facet, then prove two resurrection/retirement cycles
with a sibling and foreign-room control.

**Progress (2026-11-25): a door is an object of its own room.**
An authored gated lock wall or loading-zone door is room data, shared by
every live instance of the room, so it could not be one copy's door. A
mechanism door is an occurrence instead:

- **The part.** `create_mechanism` takes `doors` (`DoorNode`: key, centre,
  size, `open`). Each is a construction row of the same batch
  (`ActorConstructionParams::MechanismDoor`, recipe `ambition.mechanism-door`),
  and the occurrence holds its own box and whether it is open
  (`ambition_platformer2d_world::mechanism_doors::MechanismDoor`).
- **The gate road.** A shut door is a solid in its own live room's
  `gate_solids`, under the block name `mechanism_door:<id>`. Its contributor
  is the third writer `WorldGatingSchedulePlugin` schedules, and it runs only
  while a door exists. The lock-wall visual draws it like any gate solid.
- **The switch.** A switch's `sends` names a lift or a door by local key. A
  door's switch carries the `ToggleDoor` action, resolved in the switch's own
  live room, so a press opens or shuts only that copy's door. The switch
  stores nothing; the door keeps its state.
- **Rollback.** GGRS reproduces the occurrence (`entity:mechanism_door`), and
  its state rewinds with it (`entity.mechanism_door`, canonical; schema 544).
- **The answer.** The switches, then the lifts' occurrences, then the doors.

Witness: `a_scripted_mechanism_binds_each_switch_to_its_own_lift` goes on,
under the same sync-test rollback, to make a door and its switch in one
request. The new door is shut and stands in its room's gate solids; a press
opens it and removes the solid, and the next press shuts it again.

### Local operation authority in admission and retirement

**State:** source-confirmed gaps at `c903d99e8c2e`, reviewed 2026-11-29.
Small source-checked branch models support the cases; native authority and
replay acceptance remains required. W1/W2 construction and child-specific
retirement stay implemented within their existing fixtures.

The current [object-call target resolver](../../../crates/ambition_platformer2d_runtime/src/object_behaviors.rs)
checks the caller's actual session and `shares_simulation_island`. A foreign
visible target and one hidden during local replay receive the same local
refusal. Whole-app authority can span physical rooms. Apply that existing
contract to the admission population and retirement mutation below; a valid
object reference or creator relation alone is not operation authority.

#### Admit behavior population under a replay-stable authority

Before 2026-11-30, `prepare_creation` and `attach` in the same behavior
owner counted all query-visible bindings in a session, then compare the requested total with
`max_bindings_per_session`. The limit is explicitly named for the session;
its value comes from the subject's room through `RulesOf<ObjectBehaviorLimits>`.
During [room replay](../../../crates/ambition_hosted_world/src/room_rollback.rs),
foreign room members, including their private behavior states, receive
`Disabled` and disappear from these ordinary queries.

With one local binding, one foreign binding, a configured bound of two and
one requested local binding, live admission counts two and refuses. Replay
of the local room counts one and admits. This is a configured-bound witness;
no shipped level is claimed to have reached the default bound of 1024.

Make the allowance's authority explicit. A local operation can use an
allowance owned by `SimulationIsland`; whole-app authority then keeps a
session-wide allowance. This would change the public field's current meaning,
so its schema, compatibility and authoring wording must be deliberate. If the
contract instead retains a hard session-global cap across independent islands,
allocate through a committed, replay-stable shared boundary. Counting hidden
foreign entities is insufficient: their current population is still outside
the local rewind. Do not silently reinterpret a documented session cap as a
physical-room cap.

Creation and attachment must use the same chosen population/admission
operation. Begin with an authority-correct count on demand. A shared view at
the current request cut is valid only if intervening committed additions and
removals are reflected. Keep any reservation and commit with native
construction: refusal consumes no occurrence range and publishes no partial
root. Measure before introducing another persistent population index.

**Native acceptance:** configure a small bound and run the same create and
attach requests with a foreign room's bindings visible and hidden. Local
results, allocation and state must agree under the chosen policy; a local
over-capacity batch still refuses whole. Include room travel, privately owned
bindings and whole-app authority. A retained global policy instead proves
the recorded allocation and its replay. Use the real construction cut, not
only a count helper with a hand-selected population.

**Landed 2026-11-30 (allowance owned by the simulation island).**
`prepare_creation` and `attach` both count `island_population`: the behavior
instances whose `simulation_island` is the caller's (for attach, the
target's, which `target` requires to be the caller's). Under whole-app
authority the island is the session, so every shipped game counts exactly
what it counted before. Where rooms are independent authorities (hosted
guest-room rewind), the allowance is per room. A replay of the room then
counts what its live tick counted. The field is renamed
`max_bindings_per_island`, so the change in meaning is explicit, and a serde
alias still reads `max_bindings_per_session`. No shipped data sets it. The
count is computed on demand at the construction cut; there is no new index.
A temporary probe (not kept) placed one local and one foreign binding under
room islands. The local count was 1 live and 1 with the foreign room
disabled as in a replay; the old session count was 2 then 1. With islands
off, it was 2. A configured-bound create/attach through room travel and a
real replay was not run.

#### Creator provenance does not grant foreign mutation authority

[`actor_creation::retire`](../../../crates/ambition_platformer2d_runtime/src/actor_creation.rs)
resolves `retire_creation` against the session written in the requested
object reference, checks `SpawnOrigin::Dynamic.parent` against the caller's
`SimId`, then despawns. It does not check the caller's actual session or
simulation island. The [occurrence resolver](../../../crates/ambition_platformer2d_shared_tangle/src/lifecycle/object_refs.rs)
answers identity and liveness across rooms; it does not grant mutation rights.

A creator can leave a child in room A and travel to B while another seat
keeps A live. Its retained child reference and provenance remain valid.
With independent room authorities, the live retirement request can despawn
that visible child; replay of B hides A and instead reports `unknown_object`.
This concerns direct mutation, separately from the
[committed retirement notification](addressed-behavior-inbox.md#committed-world-boundary-between-islands)
already planned at the inbox owner.

Resolve against the caller's session, require the existing shared simulation
authority, then check creator provenance before mutation. Factor the narrow
local-target rule with object calls/attachment where it removes a duplicate
interpretation; do not build a general remote method layer. Foreign-visible
and foreign-hidden targets have the same local refusal. Whole-app authority
can still retire its own child across physical rooms. A truly remote retirement
would need an explicitly committed domain operation; it is not required here.

**Native acceptance:** construct a child through the native creation path,
retain its reference, and put the creator and child in different live room
authorities. Before and during creator-room replay, the request must refuse
with no foreign mutation and one terminal local result. Keep same-authority
success, wrong-creator refusal, wrong-session and stale-reference controls,
plus whole-app cross-room success. Keep the child and creator's actual
provenance/lifetime rules in the witness rather than matching two invented
strings. The correction adds an authority check to requested work; it does
not add a per-tick scan or replace the existing occurrence index.

**Landed 2026-11-30.** `actor_creation::retire` now resolves the target
through the object-call rule (`object_behaviors::target`, now crate-visible),
then checks creator provenance. That rule resolves in the caller's own
session and requires `shares_simulation_island`. A target held by another
authority, whether visible or hidden by a replay, gets the same terminal
`unknown_object` with no mutation. Whole-app authority still spans rooms,
since the island is the session there. A temporary probe (not kept) ran
`scripted_retirement`'s fixture with a room-island policy, the creator in its
session island and the child in a room island. Retirement was refused as
`unknown_object`, and the child still resolved. The existing same-authority,
wrong-creator and stale-reference receipts pass (48 creation/retirement/
behavior tests). Not covered: two live room authorities through real room
travel, and the creator-room replay. The behavior-population allowance above
remains open.

### W3 — expose placement and reuse through existing authoring tools

Let an LDtk placement select the prepared definition and supply its parameters
and external slots. Let scripted creation select the same definition under its
normal creation authority. Use one definition expansion and one binding path.
Remove duplicated per-instance reference wiring from the two customers.

Expose the expanded parts, local references, external slots and their source
provenance through the existing semantic inspection tools. This is a projection
of prepared content, not an editor database. Runtime inspection adds occurrence
identity and state from existing domain read models.

Nested definitions, exported interfaces and additional authoring backends can
follow a real need. They are not prerequisites for the first two customers.
Do not create a crate until the shared API and a useful dependency boundary are
established.

### W4 — admit a door that would occupy a body's space

**State:** complete. The operation, the script request and construction
landed 2026-12-02, and the proof's last two cases on 2026-12-04 (below). The
source review at `c903d99e8c2e` had found the operation missing. First customer: the existing scripted mechanism.
An author must be able to request a door close only when its new solid fits.
The native operation decides and returns the result. A script-side query
followed by a separate toggle cannot own that decision at the mutation cut.

*First slice landed 2026-12-02: a switch can close its door only if the
space is clear.* The door owner
([`mechanism_doors`](../../../crates/ambition_platformer2d_world/src/mechanism_doors.rs))
gained `toggle_door(world, room, id, DoorClose)` and `occupant`. Under
`DoorClose::IfClear`, a shut that would stand over a body is refused and
the door stays open (`DoorOutcome::Occupied`). `DoorClose::Immediate` is
the previous force-close. Opening needs no clearance.
- **Population:** the bodies a moving solid meets (crushing's): bodies of the
  door's live room (`LiveRooms::of`) in a playable plane and not in storage,
  ground items included. Bodies that pass solids and projectiles are out.
- **Overlap rule:** each body is asked by its admitted parts when an
  opening cuts it, so a part carried through a portal counts where it is,
  and by its step box otherwise. Overlap is strict, so a body flush against
  the door is clear. Refused parts count as occupied.
- **Decision cut:** the switch effect in `Progression`, against the bodies
  as the tick left them. The wall stands from the next tick's overlay
  contribution, which runs before any body steps. A refusal is terminal;
  the next press asks again.

A switch selects the policy: `create_mechanism`'s switch node has
`close_if_clear: bool` (default false), lowered to the authored action
`ToggleDoorIfClear` (`SwitchAction::ToggleDoor { if_clear }`). It is
refused on a switch that works a lift.

Witness: `a_scripted_mechanism_binds_each_switch_to_its_own_lift`
(app_it, under sync-test rollback) now also stands a pirate in each door:
- **Immediate control:** the `ToggleDoor` lever shuts its door over him.
- **Refusal:** the `close_if_clear` lever's open door stays open with him
  in its space.
- **Acceptance:** with him moved 200 px away, the same lever shuts it.

A temporary control (not kept) treated `IfClear` as `Immediate`, and the
refusal assertion failed (pirate at (1698, 318), door at (1698, 320)).
Run with this change: world lib 198, encounter 69, encounter_features 61,
world_port 5 and runtime 285 passed; app filters `mechanism switch door
lift gate script` 203 passed and 7 ignored.

*The script request landed the same day.* `set_door` (port
`ambition.world.set_door@1`) asks for a desired state: `door` (an object
`create_mechanism` answered), `open`, and `close_if_clear` (default true).
It completes the action from the door owner's one operation, `set_door`,
which the switch's `toggle_door` now also calls. The terminal codes are
`door_opened`, `door_shut` and `door_unchanged` (the door already stood so),
or the refusals `door_occupied`, `unknown_object` and `not_a_door`. A
refusal holds no pending close. The occupancy room is the door's own,
read by the same `LiveRooms::of` rule as the bodies. The witness's script
then stands the careful door itself:
- open: `door_opened`;
- shut with the pirate inside: `door_occupied`, and the door stays open;
- shut with him moved away: `door_shut`;
- shut again: `door_unchanged`, and the door stays shut.

Run with this change: world lib 198, encounter_features 61, world_port 5
and runtime 285 passed; app filters `mechanism switch door script` 143
passed and 2 ignored.

*Construction follow-through landed the same day.* A `create_mechanism`
door node has `close_if_clear` (default false, the previous behaviour).
For a door that starts shut and sets it, `create_mechanism` refuses the
whole batch while a body is in the door's space ("Door \"gate\" would shut
over …"), and no part is made. The check runs after a deferred flush,
immediately before `RuntimeConstruction::commit` (whose own first flush is
then empty), so nothing runs between the decision and the batch's
publication. The caller's room is the occupancy room. `occupant` no longer
excludes its reference entity: a door has no body, and a caller standing
for its room may itself be in the space.

In the witness, a shut, clear-asking `gate` over the pirate is refused,
with no door made; with him 200 px left of the player, the same request
makes it. A temporary control (not kept) skipped the check, and the
refusal assertion failed (created 5, refused 1, against 4 and 2).
Run with this change: world lib 198, encounter_features 61, world_port 5
and runtime 285 passed; app filters `mechanism switch door script` 143
passed and 2 ignored.

Rollback through the refusal and the later acceptance is covered: the
witness runs under a GGRS sync test with check distance 4, which rolls back
and resimulates every frame and compares checksums, and `MechanismDoor` is
rollback state (`entity.mechanism_door`). So each refusal and acceptance
tick was decided again from restored state and agreed.

A ground item counts as an occupant (2026-12-04). A temporary probe (not
kept) in the witness moved one of `intro_wake_room`'s ground items into
the careful door's space, where it came to rest at (1698, 342) inside the
door's box (1690–1706, 288–352). The pirate stood clear at x 1591.6. The
`ToggleDoorIfClear` press left the door open. With the item moved 300 px
away, the witness's later press shut the same door.

A part carried through a portal occupies a door where it is (2026-12-04).
A temporary unit probe (not kept) called `occupant` on the straddle of
`touch_through_openings_tests`: the root is 5 px in front of an entry at
(500, 500) and 7 px of the body is out of an exit at (100, 200). The probe
asked about two spaces: one at the far end, which only the carried part
reaches, and one behind the entry, which only the cut-away root box covers.
Without the pair, the far space was clear and the space behind was
occupied. With the pair and the straddle in `BodyGeometry`, the far space
was occupied by the body and the space behind was clear. The proof's
stated cases are complete.

**Current path.** [`toggle_door_from_switch`](../../../crates/ambition_encounter_features/src/systems.rs)
finds the room's door and calls `MechanismDoor::toggle`. The
[door owner](../../../crates/ambition_platformer2d_world/src/mechanism_doors.rs)
flips `open` and contributes a `Block::solid` on the next overlay publication.
Neither operation asks whether new material intersects an occupant. Initial
door creation validates keys, finite positive boxes and local bindings;
[`RuntimeConstruction::commit`](../../../crates/ambition_platformer2d_construction/src/runtime.rs)
validates the source and publishes the objects. That transaction does not
supply an occupied-space policy for the new solid. The existing
[mechanism witness](../../../game/ambition_app/tests/scripted_mechanism.rs)
checks the door bit and overlay count with the player at its switch. It does
not close the door over another body.

The current immediate close is a supported behavior, not proof that every
door should wait. The missing distinction is **the requested state versus
the spatial change the world accepts**. General collision repair or crush
damage after publication does not express refusal before the wall exists.
[Crushing](crushing-and-obstruction-response.md) owns a moving driver's accepted
motion and a body's response. A new static solid has no implied sweep,
driver velocity or preferred ejection direction. Do not invent those facts.

**First operation.** Add an explicit desired-state request for a mechanism
door, with `CloseIfClear` as the bounded new policy. The names here describe
semantics, not required public type names. Keep an explicit immediate policy
for content that wants the current force-close behavior. Opening removes the
solid and keeps the ordinary support-loss rules. A second close of a closed
door reports that state; it must not toggle it open. The switch adapter and a
script request call the same native door operation.

The door owner must:

1. Resolve the exact door occurrence, session and live room. State changes and
   construction stay in their existing domains.
2. Evaluate the proposed added material against the collision participants at
   one declared simulation publication cut, before changing `open`. Use the
   native room/body material queries. Candidate AABBs select work; actual
   occupied parts decide it, including portal parts in that room. A body
   outside the root box can still occupy a far-side part. Unknown coverage
   cannot certify clearance.
3. State the relevant population. Use the engine's physical collision rules
   for bodies and physical items; do not check only the controlled actor or
   the camera's room. Deliberately nonsolid objects remain outside the test.
   Keep strict overlap separate from boundary contact and preserve the
   query owner's numerical tolerance.
4. On occupancy or unsupported geometry, leave the old state and collision
   contribution intact. Return a native domain outcome. The script adapter
   completes its action ticket from that outcome; an ordinary switch need
   not allocate a script ticket. On success, publish the accepted state before readers use the
   corresponding collision view. State when the result becomes observable;
   an entity's construction receipt and effective collision publication are
   different milestones.
5. Recheck at the apply cut. A prior inspection is not a reservation. Two
   requests in one tick must use a defined native order and see prior accepted
   changes. Replay must reproduce the same decision with no host-local
   occupancy read. Do not retain an admission result across a new execution.

The first refusal is terminal. A caller may retry on its next native trigger.
Persistent wait-for-clearance behavior can later own a pending close and
cancellation, but it is not required to implement one honest close request.
Use the existing [action result and inbox](addressed-behavior-inbox.md)
contracts. Do not add a general geometry transaction engine or task scheduler.

**Construction follow-through.** After the door operation works, let the
mechanism's closed-door declaration select the same clearance policy. Prepare
all required occupancy decisions before publishing any child. Preserve the
existing whole-batch refusal: a refused closed door cannot leave its lift and
switches behind. Explicit immediate construction remains distinct. Do not
assume the generic occurrence transaction already makes this spatial decision.
`RuntimeConstruction::commit` flushes deferred commands before admission.
Final clearance must follow that flush, at the actual publication cut; a
preflight made before it cannot authorize a now-occupied location.

**Cost and deletion.** Inspect occupancy only for a requested spatial change.
An unchanged door continues to use the existing overlay contribution. Reuse
room candidate queries and exact material; add no per-tick all-body clearance
scan. Remove the direct state-flip path for callers selecting `CloseIfClear`.
Keep authored condition walls and encounter seals with their current policies
until one of them selects this operation. Do not migrate all gates by name.

**Proof.** Extend the existing mechanism witness: one body operates the switch
while another occupies the open door; close-if-clear refuses without changing
the door or either body. After the occupant leaves, the same request closes
it. Cover a same-room NPC or ground item as an occupant, a portal-carried
occupied part at the material-query owner, a repeated desired-state request,
and rollback through the refusal and later acceptance. The immediate-policy
control retains its stated behavior. A source-text guard or a new whole-engine
matrix would not prove this operation.

## Acceptance

- The Warden mechanism still observes native defeat and retirement, writes
  durable world state and opens the existing gate. Removing the post-result
  binding code does not change that behavior.
- The lift mechanism uses the normal movement, interaction and gate owners.
  It does not add copies of those implementations to the assembly layer.
- Two copies in one room bind internally to their own children. Bindings in
  different live rooms stay separate. Q188 makes another simultaneous instance
  of the same authored room inapplicable to Ambition; test that optional
  composition only when a game selects it. One explicit external binding is
  the only permitted connection in the scenario.
- A missing local target or invalid child parameter refuses the complete
  instance before publication. The refusal identifies the definition, local
  key, field and source.
- Reordering authored child declarations keeps persistent child identities.
  A save/restore or rollback through one child's retirement does not affect
  another instance's state or subscriptions.

Use the existing construction and gameplay witnesses at the narrowest useful
scope. Do not add source-name, file-count or planning-text guards.

## Boundaries to preserve

The provider-neutral world input in A3 of the
[frontier](actor-monolith-work-frontier.md) stays separate from actor/catalog
lowering. An authored spatial assembly must not import prepared character
sheets merely to expose placements.

The [open-world residency](open-world-runtime-and-residency.md) vocabulary keeps
authored room identity separate from a live occurrence. Q188 makes Ambition
join the existing live instance of an authored room. Preserve the distinction
for optional instancing without making that unselected feature an acceptance
gate for the current mechanism.

Do not mirror authored composition in Bevy parenting by default. Spatial
transform inheritance, ownership of private state, lifetime ownership and
semantic references have different rules. Do not add a universal entity tree,
recursive component bag, game-specific dispatch or runtime inheritance chain.
Ordinary direct domain construction remains a valid authoring path.
