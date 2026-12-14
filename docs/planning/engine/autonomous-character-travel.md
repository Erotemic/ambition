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

## Production adoption: the opening (2026-12-13)

The authority is the Story repo's handoff. Each character is one body.

| Beat | Content | Travel |
| --- | --- | --- |
| Alice's morning visit | `intro_wake` | Plough → workshop (`alice_at_the_workshop`), then home (`alice_back_at_the_plough`) |
| Alice hears of Garrett | `alice_plough__bob_missing`, before Bob is free | Plough → gate clearing (`alice_waits_at_the_gate`, `alice_at_the_gate`): she waits for Bob on his way home |
| Bob is freed | `intro_bob_freed` | the king's gaol → gate clearing (`bob_at_the_gate`) when Alice waits there; otherwise → Plough (`bob_back_at_the_plough`): he walks by himself |
| The reunion | `intro_reunion` at the Plough, or `intro_reunion_at_the_gate` (world scenes) when both are there: what one knows, the other learns (`intro_alice_told_bob`, `intro_bob_told_alice`); both set `intro_reunited` | the news passes only between people who meet |
| The meeting point | `intro_cartographers_wait_at_the_gate` (a world scene) when they are together and both know, unless Scout told them together in a talk (`intro_told_together`: that talk's answer sends them) | both to the gate clearing (`alice_at_the_gate`, `bob_at_the_gate`), on Scout's way back from the Barrows |
| Scout agrees ("I'll come.") | `alice_clearing__home`, at the gate (or at the Plough, if Scout tells them there) | both to the gate clearing, if not there |
| The bear | `intro_bear_on_the_dial` starts only when both are at the gate; it sets the bear on Scout (`actor.fight`), and `intro_bear_runs` sends it off when it is at half health | the bear out down the freight track (`actor.exit_through`) |
| Halfway Siding | `intro_siding_to_the_inn` | station → Lie-Down Inn (`intro_arrived_siding`, `intro_bob_at_the_inn`) |

The two world scenes hold no one (`holds: Cast`, no roles): such a scene
plays beside the room scenes, and its commands are asked from no room
(`actor.travel_to npc_alice ...` finds her where she is). A world scene
that holds the players still waits for every room's scene to end.

Bob on the road says he is going back to the Plough (`bob_on_the_road`),
and Scout can tell him the news there. Alice, before Bob is back, can hear
from Scout that he is on his way. If nobody told them, they stay at the
Plough after the reunion, and Scout tells them there.

This keeps D37's short walk (Scout goes five rooms back from the Barrows to
the gate, not ten to the Plough and four out again) and the Story's
physical reunion. When Alice heard the news first, Bob meets her at the
gate, on his way home: his walk is about as long as Scout's, and Scout does
not wait minutes there. When she did not, Bob walks the rooms home and the
two walk out again, while Scout plays on.

Still staged:

- The gate crossing to Halfway Siding: the station copies appear with
  `intro_departed`. A traveler crossing a ring is not built.
- Bob's lane copy (the day before the raid): a night passes off screen,
  and the gaol copy takes over.

## Human playtest recipe

1. New Game. Wake in the workshop and watch the yard door: Alice walks in
   from the lane after about two minutes.
2. Take her errand and end her visit: she walks home. Follow her to the
   Plough.
3. After the raid, tell Alice at the Plough, or go to the Barrows first and
   tell Bob in his cell in the king's gaol (its door is past the crown seal).
4. Free Bob. He thanks Scout and walks out. Follow him a room or two, or
   talk to him on the way.
5. Go back to the gate clearing. If Alice heard the news first, she waits
   there, and Bob comes to her on his way. If only Bob knew, they come
   there together after some minutes (Bob walks home to the Plough first).
   If neither, go to the Plough and tell them; then they go to the gate.
   Say "I'll come.": the bear falls.
6. Dial SIDING. At Halfway Siding they walk to the Lie-Down Inn.
7. Judge: how long the wait for Bob at the gate feels; whether the walk
   to the gate after "I'll come." reads well; whether an enemy on Bob's way
   home is a risk the player sees.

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
