# Reusable authored world composition

**State:** open. Local references and native construction of mechanisms are
built (W1, W2, W4). Authored placement and reuse (W3) is open. **Scope:** a
reusable mechanism whose parts refer to each other. The
[work queues](../queues/README.md) select work.

## Goal

An author places or creates a mechanism with local names, explicit parameters
and explicit external bindings. Each occurrence owns its state. It uses ordinary
domain construction, behaviour and publication. An authored hierarchy, a spatial
parent tree and a lifetime owner are three separate relations.

## Current authority

| Operation | Owner |
| --- | --- |
| Tell an existing object from a name local to a batch | `ObjectTarget::{Live, Local}` in `ambition_world_port` |
| Allocate references, resolve local names, prepare state, commit hidden roots | `RuntimeConstruction::commit` in `ambition_platformer2d_construction` |
| Bind behaviour references and first subscriptions | `BehaviorInitialization::prepare` in the runtime's `object_behaviors` |
| Create actors with relations | The runtime's `actor_creation` |
| Create lifts, switches and doors in one request | `create_mechanism` in the runtime's `mechanism_creation` |

Two customers use the same local binding: the
[Bridge Warden](../../../examples/projects/bridge_warden/README.md) and the
scripted lift, switch and door mechanism.

## Identity rules

| Identity | Meaning |
| --- | --- |
| Definition | Shared authored content of one generation |
| Local child key | A part within that definition |
| Authored placement | One persistent use of the definition |
| Live occurrence | The live object under its session and lifetime rules |
| External binding | A reference that the caller supplies through a declared slot |

- A child key resolves only in its instance. It never falls back to a lookup by
  name in the room.
- A persistent child gets its identity from the placement and the child key.
  A new order of the declarations must not change it. A renamed child key is a
  new identity unless a mapping says otherwise.
- Save the placement and the child key. Do not save an `Entity` or a session
  reference.
- Unknown parameters, duplicate keys and conflicting values are refused. Start
  with a flat definition, with no inheritance and no field-path patches.
- One invalid part refuses the whole instance before publication. The message
  names the definition, the key, the field and the source.
- A part keeps its native owner. A lift uses kinematic motion and a door uses
  the gate solids of its own live room. An assembly does not interpret them.

[Capability linking](capability-linking-and-prepared-facets.md) resolves the
shared definitions. Occurrence construction resolves the local names. They have
different reference types and lifetimes.

### Local operation authority in admission and retirement

- A local operation counts and changes only what its simulation island owns. The
  behaviour allowance is `max_bindings_per_island`. A count of all visible
  entities changes when a room replay hides foreign rooms.
- Creator provenance does not give the right to change an object in another
  island. Retirement resolves the target in the caller's session and island
  first, and then checks the creator. A foreign target gets the same refusal
  when it is visible and when a replay hides it.

## Implementation slices

W1 binds a creation batch by local keys. W2 adds a mechanism with parts of
different domains. Do not index a result vector or attach a behaviour after the
fact to complete a local binding.

### W2 — bind a mechanism with different domain parts

`create_mechanism` is the shared operation. Each lift, switch and door is an
occurrence of its own that retires and rewinds alone.

**Open:** a lift that is built again through the native room snapshot loses its
platform key, so it can have no lifetime facet. The owner is
[native continuation after a destructive restore](construction-and-reconstitution.md#native-continuation-after-destructive-restore).

### W3 — expose placement and reuse through existing authoring tools

**Open.** The design and its steps are in [object templates](object-templates.md).

1. Let an LDtk placement select a prepared definition, with its parameters and
   external slots. Let scripted creation select the same definition. Use one
   expansion and one binding path.
2. Show the expanded parts, the local references, the external slots and their
   source in the existing inspection tools. This is a view of prepared content.
   It is not an editor database.
3. Remove the per-instance wiring from both customers.

Nested definitions, exported interfaces and more backends wait for a real need.
So does a new crate.

### W4 — admit a door that would occupy a body's space

The door owner decides whether a door can close (`mechanism_doors`).
`DoorClose::IfClear` refuses when an occupant is in the space, and leaves the
door open. `DoorClose::Immediate` keeps the force-close. A script cannot query
first and toggle later, because the answer can change.

- Occupants are the bodies that a moving solid meets in that live room, ground
  items included. A part that is through a portal counts where it is.
- The overlap is strict. Unknown coverage is not clear.
- The check runs at the change, after deferred commands. A shut door in a new
  mechanism uses the same check, and a refusal makes none of the parts.
- Authored condition walls and encounter seals keep their own policies.

## Not verified

- Retirement and the behaviour allowance across two live room authorities, with
  real travel and a creator-room replay. Only temporary probes covered them.

## Acceptance for W3

- Two copies in one room bind to their own children, and one explicit external
  binding is the only connection.
- A missing local target or an invalid parameter refuses the whole instance.
- A new order of the child declarations keeps the identities.
- A restore or a rewind through one child's retirement does not change another
  instance.

Another live instance of the same authored room does not occur in Ambition: a
seat that enters joins the existing instance (Q188). Keep room identity and
instance identity separate; do not make instancing a gate.

## Forbidden regressions

- A universal entity tree, a recursive component bag, or a runtime inheritance
  chain.
- Bevy parenting that mirrors authored composition by default.
- A lift or a door that becomes a character to use the first request type.
- A spatial assembly that imports prepared character sheets.
