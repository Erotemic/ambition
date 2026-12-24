# ADR 0037: Investigate causally isolated simulation islands

## Status

**Proposed research boundary (2026-10-26). The decision is not accepted; one part is implemented
(see the 2026-12-23 note).** Region-scoped
rollback is a candidate, not a commitment to automatic per-room GGRS sessions.

**2026-11-10:** the maintainer set the direction for the Ambition metroidvania: a hybrid model,
with rollback kept inside one live room (the island) while it is easy to maintain and its
room-level cost measured, and hosted authority around the rooms. The plan
and the ISL-1 census are in
[the owner plan](../planning/engine/island-rollback-and-compact-peer-input.md#isl-1-result-2026-11-10-what-has-a-room).

**2026-12-23 note:** rollback of one live room is implemented in
`crates/ambition_hosted_world/src/room_rollback.rs`. The
[island plan](../planning/engine/island-rollback-and-compact-peer-input.md#acceptance-closed-2026-12-15)
closed on 2026-12-15. The app feature `hosted_world` enables the hosted path and is off by default.
The GGRS host still uses one App-wide timeline, as the Context says. This note does not claim the
other mechanisms in the proposed decision.

## Context

Ambition permits several live rooms and players exploring independently, but its current GGRS
host saves and resimulates one App-wide timeline. Ordinary peer room commits can hold the whole
simulation. Full-world rollback can scale with unrelated live state. A room is a useful spatial
unit but may not be a valid simulation isolation unit.

## Proposed decision

- A **simulation island** is a set of authoritative mutable facts closed under immediate causal
  interactions; it may include one room, part of a room, or several connected rooms.
- Independent histories are permitted only when a rollback or resimulation in one island cannot
  alter another island's already-committed facts.
- Cross-island writes, transfers of bodies and carried objects, persistent rewards, quest events
  and ownership changes occur through **identified, ordered, idempotent committed
  transactions**, with one canonical owner before and after transfer.
- Immediate cross-boundary physical interactions (e.g. pushing a body or attacking through a
  portal) require either a shared island or an explicit delayed/committed interaction policy;
  merely drawing a remote portal view does not imply shared simulation.
- A common logical world clock is the initial simplification for ordering events, while tick
  rate, room residency, host assignment and synchronization backend remain separate axes.
- Ordinary room travel should not require all unrelated participants to pause, rewind or restart
  their synchronization sessions.
- Region-specific rollback, isolated Bevy `World` instances, scoped snapshots, authority
  partitioning and dynamic island merging/splitting are **engineering options to compare**, not
  accepted implementations.

## Rejected shortcuts

Do not equate `InRoomInstance` with an automatically safe rollback partition, filter a global
physics solver by room and call its state independent, or simply scope `Rollback` markers while
running one App-wide `GgrsSchedule`. Do not invent zero-cost handoffs between speculative
histories. Confirmed state exported from one island cannot be retroactively revoked without an
explicit compensation protocol.

## Feasibility gates

- Two real regions advance without sharing rollback history; rewind one while the other and its
  committed world facts remain unchanged.
- Two bodies cross different room boundaries while a third continues fighting, with no lost or
  duplicated authority, identities, custody or state.
- A portal-mediated cross-room interaction reveals whether islands must merge or can use a
  delayed committed event.
- Measure memory, scheduler overhead, physics compatibility and snapshot cost of isolated worlds
  versus scoped snapshots before choosing one.

See [ADR 0035](0035-distributed-multiplayer-without-required-services.md) and [regional architecture investigation](../planning/engine/architecture-reassessment-and-composable-multiplayer.md).
