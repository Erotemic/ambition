---
status: current
last_verified: 2026-12-23
---

# Live rooms, crossings and dormant records

A session holds one or more live rooms. A room is live while a driven body is in
it. A one-room game and a many-room game use the same code.
Open work is in
[open-world runtime](../planning/engine/open-world-runtime-and-residency.md).

These facts are independent: an object exists, its data is prepared, its
entities are live, its room simulates, and a view shows it.

## Identity

- `RoomSet` on the session root holds the prepared rooms. Each live room is a
  `RoomInstanceRoot` with its own geometry, platforms and overlay.
- `LiveRoomInstance` is an ordinal. It is never durable. A save names a room by
  its room id.
- `InRoomInstance` on an entity states its room. `LiveRooms::of` gives the room
  of an entity.
- One live occurrence is (`SimId`, live room), or `LiveBodyId`. Two instances of
  one room have the same authored `SimId`s.
- At present one definition can be live once. A second one is refused
  (`DefinitionAlreadyLive`).
- Live rooms share one coordinate space. A system that joins two entities must
  compare their rooms.
- `claims_on` derives the holders of a room from the driven bodies. No system
  stores a claim. `[census] rooms` prints the live rooms and their holders.

## Crossings

A crossing with a participant is a publication. `LiveRoomSuccession` selects
one result:

| Result | When |
| --- | --- |
| `Replace` | Nobody else holds the room that the body leaves |
| `Open` | Another participant stays, and the destination is not live |
| `Join` | The destination is live. Nothing is built. |

A crossing resets only what it leaves (`CrossingScope`). It does not stop or
reset another live room.

An NPC on an errand or in a scene uses a direct crossing: `CrossingRoad::cross`.
A caller decides where the body goes and when it stands in the zone. It does not
write the transaction again.

**The group that travels comes from the body that leaves.** It includes held
items, an active mount and its limbs, and the home body of a possession.
`InCustodyOf` alone is not the group. A capture is not custody, so a crossing
that separates a captor and a captive ends the hold.
[Body relations](body-relations.md) gives those rules.

- The whole group must fit at the arrival. A refusal changes nothing, and the
  caller gets the reason (`no_room_to_arrive`, `cannot_leave_whole`).
- Check the gate, the destination and the fit in the same call that moves the
  bodies.
- On a host that rewinds rooms, a direct crossing waits until its deciding tick
  is confirmed. A replay does not make it. A new destination is a new decision.
- Finish each refusal check before you end a relation.

### A room that is not live

A durable body can go alone into a dormant room. Its row in the occurrence
ledger places it there. An item in its hand is put down at the arrival, if the
ledger can remember that item. Any other durable group is refused and stays
whole. A body that is not durable leaves the world.

## Dormant records

- A runtime mint enters `AuthoredOccurrences` on the tick it appears. Its room
  builds it again later.
- A row for an object that ended in a live room becomes `Consumed`.
- A persistent body left in another room has a `Placed { room, at }` row. Its
  home room does not build it.
- An enemy that respawns has no such row. Its home room builds the replacement.
- A returned room builds an ordinary living enemy fresh.
- Dormant rows add no work to an idle tick.

### Time

A live return timer runs at the pace of its room. A dormant return is due on
`GameplayElapsed`, in `WorldTimeSchedule`. When a room retires,
`transfer_live_returns` writes the real remaining time. A room that is retired
and rebuilt in one publication reads the same projection
(`remaining_after_retiring`). A dormant room does not simulate. A mechanism that
needs time must state a rule, such as a due time or a supported plan prefix.
A [character journey](character-journeys.md) is one such rule.

## Views

A view shows the room of the body it follows. Each room has a render band, and a
camera draws the band of its view. An effect, zone or debug drawing names the
room of its subject. A view, a camera or a slow device never decides which room
simulates.

## Prohibitions

- Do not read "the" live room when the system has a subject.
  `SoleLiveRoom` marks the accepted one-room readers.
- Do not gate a rewinding system on `Changed<>` or `Added<>`, unless a load
  frame gives the same output. A rollback load marks each restored value
  changed.
- Do not put custody of a persistent object in a view or an unload callback.
