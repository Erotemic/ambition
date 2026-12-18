# Autonomous character travel

**State:** implemented, second pass, 2026-12-13. The first pass (engine
source `038930e96`) gave journeys and the Alice/Bob adoption; the second
pass repaired continuity, ownership and the dormant leg, and moved the
opening story to the Story repo's handoff
(`ambition_story/docs/storylines/arcs/opening-handoff.md`). The customer is
Alice and Bob in the Fantasy overworld (Level Zero).

## Ownership map

| Question | Owner | Where |
| --- | --- | --- |
| Who chooses the destination | A scene or a talk (`actor.travel_to`), or a life step (`go_to <room>:<place>`) | `body/direction.rs`, `body/life.rs` |
| Which body travels | The character's canonical occurrence (`canonical_occurrence`): identity does not depend on the destination | `body/journey.rs` |
| Who owns the accepted request | `Journey` on the live body; its `JourneyRecord` in `Journeys` while the body is not live | `body/journey.rs` |
| Who owns the current activity | One owner of the body's `Visit` (`VisitOwner`: Life, Direction, Journey); a journey leg is a `Journey` visit | `body/visit.rs` |
| Who produces movement | The body's own brain and navigation (`Visit`, `advise_navigation`) | unchanged |
| Who owns a live crossing | `leave_through_zones` with `CrossingRoad` | unchanged: a hop is a `Leaving` |
| Who admits a dormant crossing | `CrossingAdmission::lets_through` (locks, portals): the same rule a live body meets | world rooms `admission.rs` |
| Who owns durable whereabouts | `AuthoredOccurrences`, sparse: no row means as authored | shared_tangle lifecycle |
| Who owns the character's condition | `OccurrenceConditions`, by occurrence, sparse: no row means whole | `body/condition.rs` |
| Who settles the outcome | `drive_journeys` (live) and `advance_dormant_journeys` (dormant) | actor, runtime |
| Who builds a body into a live room | `live_presence::materialize`, the one road a placement arrives by (ADR 0030) | runtime `live_presence.rs` |

## Design

**One journey, two fidelities.** A journey is the intent "go to `place` in
`room`". While the body is live, `drive_journeys` reads the room graph
(`RoomSet::route`) and gives the body its next leg: a `Journey` visit to
the next hop's zone and a `Leaving` through it, or, in the destination
room, a visit to the place. The body walks with its own movement and
crosses by the native road. A live crossing keeps the `Journey` on the
body, and the next tick gives the next leg. The room route is searched
when a leg starts, not while the body walks one.

`keep_journey_records` writes each live traveler's record (intent, brain,
arrival fact, walking speed) into `Journeys`, keyed by its occurrence
`SimId`. The record does not keep health: the condition belongs to the
occurrence (below).

**Outcomes.** A journey ends `Arrived`, or `Refused` with a reason:
`NoRoute` (the room graph has no road), `CannotLeaveWhole` (the crossing
cannot take the body whole), `Incapacitated` (the body is down), `Gone`
(the occurrence is dead or consumed). A leg that fails while a road exists
(the body cannot walk to the zone, the next room has no space at its
arrival) is a **setback**, not an end: the journey waits
(`SETBACK_WAIT_TICKS`) and tries again. After `SETBACKS_BEFORE_BLOCKED`
setbacks in a row it is **blocked** and waits longer
(`BLOCKED_WAIT_TICKS`). An arrival at a hop clears the count. A dormant
leg that cannot end waits with a reason (`DormantWait`: `Shut`, a crossing
the admission refuses; `NotBuilt`, a live room could not build the body;
`Ambiguous`, the next room is live more than once) and tries again each
second.

**Activity ownership.** A body has one `Visit` and one owner of it.
`VisitOwner::Journey` is the journey's own; a direction (`actor.walk_to`,
`actor.send`, `actor.fetch`) takes the body over (`take_over`): it ends the
journey, binds the direction, removes the errand, the fight and the leg,
and makes the life yield. A life does not plan over a body whose visit is
a direction's or a journey's (`Life::directed`). A visit owned by someone
else makes the journey wait, not end. A pose (`actor.pose`) suspends the
journey: it removes the leg and the journey takes up again when the pose
ends.

**A life's journey.** A life step `go_to <room>:<place>` in another room
starts a journey with the brain the body walks with now. The life holds
while the journey is under way (as it holds for a scene's walk) and plans
again when it ends; the same step is then a visit in the room the journey
came to. A refused journey is a failed step (`unreachable:<target>`). A
body that comes back into a room on a journey is not placed by its
schedule's catch-up: the journey put it where it is.

**Persistent whereabouts.** A body with `KeepsItsWhereabouts` (a traveler,
a directed body) has its place kept in `AuthoredOccurrences`: its first row
is written when it stands away from its authored feet, through the same
admission a crossing uses. A body that never moved has no row. A live body
is the authority; a row is what a room builds from when it comes back.

**Condition.** `OccurrenceConditions` keeps the health pool and damage
meter of each persistent occurrence (authored, `DeadStaysDead`) while it is
less than whole. A room that builds the body spends its pool down to the
kept value (a cost, not an injury: no invulnerability and no death report).
Starting, ending or resuming a journey does not change the condition; a
dormant leg does not heal. A dead occurrence is not built again (its fate
keeps it), and a journey on a dead occurrence ends `Gone`.

**Dormant advance.** `advance_dormant_journeys` (runtime crate) reads each
record with no live body. Where the traveler is comes from
`whereabouts_of`: its row, else its authored feet. A leg is fixed when it
starts (`DormantLeg`): the room, the hop the route takes out of it, the two
points, and the estimate (the straight walk at the traveler's pace, times
1.5, plus two seconds). The pace is the one its brain walks to a far place
(a roamer's trot, `Brain::travel_pace`), at most the body's top speed: a
traveler is not faster unseen than seen. The route search runs once a leg, not each tick.
Only a gameplay tick counts. The row moves at half the leg and at its end;
a leg does not shorten when it is read again. At the end:

- the crossing is admitted by `CrossingAdmission` (a lock or an off portal
  makes it wait);
- the next room comes from the hop's own transition, not from a reverse
  connection;
- a next room that is not live gets the row;
- a next room that is live builds the body first (`materialize`,
  relocated to the arrival); the row moves only when the build succeeds,
  and a failed build leaves the row and the record as they were;
- in the destination room the row ends at the place, the arrival fact is
  set, and the record goes.

No dormant step runs while a room replays alone (`RoomReplay`).

`DormantJourneyPace` (1 in play) divides each new leg's length: a test that
waits for an unseen traveler sets more, and the rooms, rows and admissions
are the same. It is not a rule of the game, and it is not saved.

**Observation handoff.** A room the traveler is in builds the body at its
row. `resume_journeys` puts the `Journey` back on any body built with a
record: a body that walked in, a body whose room came back, and a body
that its own room rebuilt. A direction that takes a journey away drops the
record (`end_journey_of`). The error of the handoff is bounded by the leg:
the body is at its start, at its half or at its end.

**A journey that starts dormant.** `actor.travel_to npc_alice ...` names a
character. The command takes its canonical occurrence: the present
placements outside a gallery whose occurrence is not dead; one is the
answer; of several, the one in play (a live body, a journey record or a
row). Otherwise the request is ambiguous and refused. The destination does
not choose the body: a body that has no road is refused `NoRoute`, it is
not exchanged for another copy. `send_unseen` writes the record and no
row: the dormant advance starts from the authored feet.

**Save and rewind.** `Journey`, `Journeys`, `OccurrenceConditions` and
`KeepsItsWhereabouts` are rollback rows (`actor.journey`,
`actor.journeys`, `actor.conditions`, `scope.keeps_its_whereabouts`).
`Journeys` and `OccurrenceConditions` are durable sections
(`actor.journeys`, `actor.conditions`). A load gives each record no leg; it
starts a new one from the row. A New Game clears both.

## Production adoption in Act Zero

The [Act Zero plan](../game/act-zero-playtest.md) names the story checks.
Alice, Bob, and Widdershins have separate destinations and arrival facts.

| Beat | Travel |
| --- | --- |
| Alice visits Garrett | Lane → workshop; at the end of the visit she goes to the Drover's Rest. |
| Bob finishes the meeting | Lower meadow → Barrow entrance on the moor. Widdershins goes into town. |
| Bob is taken prisoner | The night scene places the same resident beside the cot in the gaol with `actor.stage_offscreen`. The operation uses the resident's saved whereabouts and clears the previous journey. Both rooms must be unloaded. |
| Alice looks for Bob | Drover's Rest → first landing in the Barrows. She returns to the inn when Scout opens the cell. |
| Bob is freed | Gaol → Drover's Rest. Bob crosses the rooms on his own. |
| They reunite | Both journeys have recorded their arrivals. The person who heard about Garrett tells the other. |
| Scout accepts passage | Both walk from the inn to the gate precinct. They prepare in town if Scout defers. |
| Halfway Siding | The station stages the two arrivals. They walk from the station to the Lie-Down Inn. |

A resident who travels uses an open room route when one exists. If all routes
contain a closed exit, the journey can wait for the obstruction to clear.
This lets Alice take the public road before Scout obtains the survey pass.

To reproduce the story paths, start a new game at the workshop. Deliver the
map at the west approach to Hobford and take the incline and mail tram
home. Rest and play the raid. On one run, tell Alice about Garrett at the
Barrows. On another, return with Bob before either cartographer hears the
news. At the Drover's Rest, postpone passage and return to accept it.
Check that each cartographer arrives before the bear falls.

## Decisions and approximations

- The dormant estimate is 1.5 times the straight walk at the body's top
  speed, plus two seconds a room. It does not simulate fights, falls or
  jumps, or the solids inside a room.
- A setback waits three seconds; three setbacks block the journey for ten
  seconds a try. A blocked journey goes on trying; a scene can send it
  again or take the body over.
- The reunion is Bob's arrival at the Plough after Alice's visit is over,
  or both at the gate clearing.
  If Alice is not there yet (she is still on her way home), they are still
  treated as met.
- Alice and Bob keep the `keeps_to_its_tasks` brain: they do not fight back
  on the road.

## Not measured, not tested

- Performance: not measured. The dormant step runs only while a journey is
  under way: one record per traveler a tick, one route search a leg.
- Save and load in the middle of a journey: the sections are written and
  read; no test saves mid-walk and loads.
- Rewind and hosted play with a journey under way: the rows are registered
  and the rollback guards pass; no sync test walks a traveler.

## Not in this slice

Self-defense on the road beyond the rally (a peaceful body strikes back
when it is struck, and joins Scout's fight in a dangerous room; a body
alone on the road does not start a fight), the schedule catch-up of a life
whose missed hours went to another room (the body stays where it is), gate
crossings by travelers, gate sickness, journey inspection in the navigation overlay, hosted transfer of a
dormant record.
