---
status: current
last_verified: 2026-12-23
---

# Body relations: capture, ride, possession and custody

A relation connects two live bodies, or a body and an item. Two endpoints that
exist are not enough for a valid relation. The owner of the relation admits the
pair, keeps the active state, and ends it. The code is in
`ambition_combat::capture`, `ambition_mount`, the actor control modules and
`ambition_held_items`. Open work is in the
[relations plan](../planning/engine/relationship-endpoints-and-transitions.md).

| Relation | Same body, new form or driver | A crossing | The end |
| --- | --- | --- | --- |
| Capture (`CapturedBy`) | Stays. A missing anchor releases it. | Ends if it separates the pair | Releases only the holds that capture made |
| Active ride (`ActiveRides`) | Stays | The mount and its limbs go with the rider | Ends once, with one `DismountReason` |
| Ride association (`RidingOn` with no seat) | Stays for a revival | Gives no travel | A revival asks for admission again |
| Possession | The body keeps its identity | The home body changes room with its target. It is not a second arrival. | The home returns at the place of release |
| Held item | Keeps its material basis | Goes with the holder | Goes back to its last accepted place |

## Capture

- A body takes part in at most one capture, in either role. `CaptureOccupancy`
  is the one rule for a grab and for a script seize. `SimId` order decides
  between competing grants.
- One pass can grant and end a hold. A second throw or release for an ended hold
  does nothing.
- `begin_capture` also claims `PoseHold::Capture`, so a captive cannot spend a
  buffered dodge. `release_capture` removes only that claim. An accepted hit
  releases the captive before the next step, so the launch keeps its speed.
- A hit beats a grab at the captor. A captor in hitstun catches nothing.
- A hit-grab replaces only the reaction of the captor's own accepted hit on that
  body in that tick. A contact that the receiver did not accept, or a hit from
  another body or a hazard, refuses the grab.
- The hold replaces the reaction, refills the air jump and air dodge, and ends
  the captive's move only after `finalize_new_capture_pose` admits the first
  pose. A refused grab changes nothing on the victim. A module's seize ends the
  move at the grant, because that move could still strike in the same tick.
- The hit on a home body drains on the next tick. The catch marks that staged
  hit, so its damage lands and its reaction does not end the hold.

## Ride

- `BoardCase` is the one boarding law: life, role, licence, other rides, the
  saddle, reservations and one shared room. Selection asks it, and `board` asks
  it again.
- When two riders revive for one saddle, `enforce_mount_rider_link` selects the
  least `SimId`. Only that rider gets the ride constraints.
- `ExecutionScope` states a shared space. Two bodies of unknown room share none
  when several rooms are live.

## Separation

- Current custody is not the group of a new departure. Start from the bodies
  that leave and add their native attachments (`attachment_edges`).
- A refused or held crossing changes no relation. An accepted crossing ends the
  split relations before another system reads an endpoint.
- Do not infer a policy from `despawn`. Retirement of a room, death, a reset and
  a dormant booking are different operations.
- Live `Entity` references are correct while both bodies live. A rollback maps
  them. A durable row uses a `SimId` and the room that it was captured in.
- A same-id body in another live room is not a successor.

Do not add a general relation graph or an entity for each relation.
