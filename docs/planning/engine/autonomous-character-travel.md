# Autonomous character travel

**State:** design receipt and first implementation, 2026-12-13. Engine
source at the start: `038930e96`. The customer is Alice and Bob in the
Fantasy overworld (Level Zero): they warped between story places.

## Ownership map

| Question | Owner | Change |
| --- | --- | --- |
| Who chooses the destination | A scene (`actor.travel_to`), later a life step or a policy | New command; the destination is a room id and a place name in it |
| Who owns the accepted request | `Journey` on the live body; its `JourneyRecord` in `Journeys` while the body is not live | New, in `body/journey.rs` |
| Who produces movement | The body's own brain and navigation (`Visit`, `advise_navigation`) | None |
| Who owns a crossing | `leave_through_zones` with `CrossingRoad` (gates, arrival fit, custody, hosted cut) | None: a hop is a `Leaving` |
| Who owns durable whereabouts | `AuthoredOccurrences` (`Placed { room, at }`) | The dormant advance moves the row hop by hop |
| Who settles the outcome | `drive_journeys` (live) and `advance_dormant_journeys` (dormant) | New |
| Who builds a body into a live room | `RuntimeConstruction` (as `live_presence` does) | Reused, with the home room's lowering plan |

Missing links before this work: no request named a place in another room
(Errand fetches an item, Visit is in-room, `leave_through` is one zone); a
body that left the live rooms stopped at the next room's arrival; a body
rebuilt from its row had forgotten what it was doing; nothing built a
dormant traveler into a room that is already live.

## Design

**One journey, two fidelities.** A journey is the intent "go to `place` in
`room`". While the body is live, `drive_journeys` reads the room graph
(`RoomSet::route`) and gives the body its next leg: a `Visit` to the next
hop's zone and a `Leaving` through it, or, in the destination room, a
`Visit` to the place. The body walks with its own movement and crosses by
the native road. A live crossing leaves the `Journey` on the body, and the
next tick gives the next leg.

`keep_journey_records` writes each live traveler's record (intent, its
health pool and damage meter, walking speed) into `Journeys`, keyed by its occurrence
`SimId`. When the body crosses into a room that is not live it is despawned
and its `Placed` row names that room. The record stays: it is the dormant
truth.

**Dormant advance.** `advance_dormant_journeys` (runtime crate) reads each
record with no live body. Its row names the room the body is in. The leg
there lasts the walking distance from the row's point to the next hop's
zone (or to the place) at the body's walking speed, times 1.5, plus two
seconds, in simulation time: the leg counts the ticks it walked, and only
a tick the gameplay runs counts (a conversation or a pause stops a dormant
walk as it stops a live one). At half the leg the row moves to
the room's far anchor (the arrival point of the reverse link, which stands
beside the exit zone). At the end the row moves to the next room's arrival
point. If that room is live, the body is built there (the home room's
lowering plan, relocated) and walks in. In the destination room the row
ends at the place and the journey is done.

**Observation handoff.** A room the traveler is in is built with the body
at its row (the outlook reinstates it). `resume_journeys` puts the
`Journey` back on any body built with a record, with its health pool and
meter: a body that walked in, a body whose room came back, and a body that
its own room rebuilt (a presence condition changed: a played run lost
Alice's walk home this way when Dennis's line set a flag). A direction
that takes a journey away (`actor.walk_to`, `actor.release`, ...) drops the
record itself (`end_journey_of`), so no rebuilt body takes it up again.
The error of the handoff is bounded by the anchors: the body is at the
room's entry or beside its exit.

**A journey that starts dormant.** `actor.travel_to npc_alice ...` names
a character. When no body of it is in the asking room, the command takes
the character's canonical occurrence (`canonical_occurrence`): its one
placement in the session that is present now (no `present_when`, or one
that holds), outside a gallery room, with a route of rooms to the
destination. Two such placements are a refusal: no one of them travels.
If that occurrence is live in another room, the journey goes on its body.
If not, `send_unseen` writes its row (its home record's feet, if it never
moved) and a dormant record; the dormant advance walks it from there. A
traveler that never was live walks at `UNSEEN_WALK_SPEED` (120 px/s) in
the estimate. A second request for a traveler under way replaces its
destination and keeps its leg.

**Save and rewind.** `Journey` (component) and `Journeys` (resource) are
rollback rows (`actor.journey`, `actor.journeys`). `Journeys` is the
durable section `actor.journeys`: each record without its clock. A load
makes every saved record dormant with its leg starting at the load tick;
a room that builds the traveler gives the journey back (`resume_journeys`).
A New Game clears the records, and each session starts with none.

**What dormant execution guarantees.** Progress only by gameplay ticks,
in route order, never faster than the estimate; no completion while the
row's room is the same as the body's live room; no progress for an
incapacitated traveler (health at zero). It does not simulate fights, falls
or jumps; a route that the graph has but the body cannot walk is found only
when the body is live there.

## Production adoption: Alice (2026-12-13)

Alice is one placement, at the Plough (`alice_plough`, present until
`intro_departed`). The workshop and gate-clearing copies are gone; their
places are marks (`alice_visit`, `alice_gate_wait`, and `alice_lodging` at
the Plough).

- `intro_wake`: Dennis says she is walking up from the village, and the
  scene sends her: `actor.travel_to npc_alice intro_wake_room alice_visit
  keeps_to_its_tasks alice_at_the_workshop`.
- Her visit's last line sends her home (`alice_back_at_the_plough`). If
  Scout rests before her visit ends, Dennis sends her home first. The night
  (`intro_nightfall`) starts only when no Alice body is live
  (`actor.count_is npc_alice 0`): it does not fall on her in the barn,
  where the raid comes. (Before this rule, a played run had her felled in
  the yard by the raid.)
- `intro_bob_freed` sends her from the Plough to the gate clearing
  (`alice_at_the_gate`).
- Her dialogue node is `alice_plough` wherever she is; it goes to the
  workshop talk before her visit ends and to the clearing talk once Bob is
  free.

Witnesses (`game/ambition_app/tests/a_journey_over_rooms.rs`):

| Witness | Test |
| --- | --- |
| Scout stays behind; she comes in at the lane door, walks to the bench, then home | `alice_comes_up_to_the_workshop_and_walks_home` |
| Scout goes ahead and meets her on the way | `scout_waits_in_the_lane_and_sees_alice_walk_through` |
| Scout follows her out, then goes ahead to the Plough and sees her come in | `scout_follows_alice_out_of_the_workshop` |
| A road the graph has and her body cannot take (the clearing's barrier, down): refused where she stands, no false arrival; with the barrier lifted the same request takes her through | `a_closed_barrier_refuses_her_journey_and_an_open_one_lets_her_through` |
| A traveler felled on the way goes no further, live or unseen | `a_traveler_felled_on_the_way_goes_no_further` |
| Bob walks from the tomb and Alice from the Plough; the news reaches them at the gate | `the_barrow_king_keeps_a_cartographer` |

The conversation hold is the gameplay gate: a talk stops every gated
system, and the live and dormant halves of a journey are both gated.

## Production adoption: Bob (2026-12-13)

Bob's tomb placement (`bob_crypt`) is present from the raid until
`intro_departed`, and his clearing copy is gone (its place is the mark
`bob_gate_wait`). When Scout opens the cage, `intro_bob_freed` sends him:
`actor.travel_to @bob intro_gate_clearing bob_gate_wait
keeps_to_its_tasks bob_at_the_gate`. He walks out of the tomb live and on
by the barrows, the moor, the fell and the freight yard; Scout can follow
him. His node `bob_crypt` goes to the clearing talk once he is free.

Still staged, not travel:

- The Halfway Siding copies of Alice and Bob: they go through the gate
  with Scout, and a gate crossing by a traveler is out of scope here.
- Bob's lane copy (`bob_lane`, the day before the raid). Between that
  evening and the raid's morning he goes to the Barrows and is caged: a
  night passes off screen, and the tomb copy takes over.
- Bob says he will "get word to Alice"; Alice sets off from the Plough
  when he is freed, not when word reaches her.

## Defects the played opening found

Each was found by playing the opening end to end (`dev_checks::the_opening_is_played_to_the_inn`), not by a unit fixture:

1. Authored dialogue's `<<command>>` carried at most three arguments, and
   `actor.travel_to` takes five: every journey sent from a Yarn line was
   refused with only a log warning, and content validation did not see it.
   The bridge now carries five (`MAX_AUTHORED_ARGS`).
2. A journey admitted in a conversation had no record until the next
   gameplay tick, and the same talk's flag rebuilt the body first: the
   journey was lost. `actor.travel_to` writes the record at once
   (`note_journey`).
3. A rebuilt body whose record was not dormant was not resumed, and its
   record was dropped as "taken away". Now every body built with a record
   resumes, and a direction that takes the journey drops the record itself.
4. A record kept the damage meter and not the health pool: a hurt
   traveler came back whole. It keeps both.
5. The night fell on Alice in the barn and the raid felled her. The night
   now waits until no Alice body is live.

## Human playtest recipe

1. New Game. Wake in the workshop. Do not talk to Dennis yet: watch the
   yard door. Alice walks in from the lane after about two minutes and
   goes to her place by the bench.
2. Instead, go out to the lane at once and wait by the survey station:
   Alice comes up the bank path from the mill and walks past you to the
   workshop door. Talk to her on the path: it is her workshop talk.
3. Take her errand, then (a) thank her after Bob, or (b) ask Dennis to rest
   at once. Either way she says she is going and walks out by the yard
   door; the night falls only after she has gone.
4. Follow her out at once: she is walking down the lane. Overtake her to
   Hobford and the Plough, and wait: she comes in and sits at her place.
5. After the raid, at the Plough she hears the news. Free Bob in the royal
   tomb: he walks out of the tomb; follow him a room or two. Alice sets off
   from the Plough at the same moment. At the gate Alice waits by the
   office and Bob on the dialer side of the barrier.
6. Things to judge (no test judges them): whether two minutes is too long
   to wait for Alice in the morning; whether Bob waiting beyond the barrier
   reads well; whether a traveler seen walking past at the edge of a room
   feels like a person on her way or like a patrol.

## Decisions and approximations

- The morning visit starts at the Plough when Scout wakes, so Alice is
  about two minutes away. Starting her nearer is a one-line content change
  (send her when the night before ends, or place her row in the lane at
  the start); the length is the maintainer's call.
- Dormant walking is an estimate: 1.5 times the straight walk at the
  body's top speed (120 px/s for a body never seen live), plus two seconds
  a room. It never simulates fights, falls or jumps.
- A body in a room no road for its walk crosses (a lowered barrier) is
  refused (`no_route` or `execution_failed`): it stands where it is. It
  does not wait for the barrier and try again by itself; the scene sends
  it again (the barrier witness).
- The canonical occurrence is the one placement present now, outside a
  gallery, with a route to the destination. Copies that a condition shows
  only beyond a gate (Halfway Siding) stay staging.

## Not measured, not tested

- Performance: not measured. The dormant step runs only while a journey
  is under way and touches one record per traveler a tick.
- Save and load in the middle of a journey: the section is written and
  read, but no test saves mid-walk and loads.
- Rewind and hosted play with a journey under way: the rows are
  registered and the rollback guards pass; no sync test walks a traveler.
- Combat on the road (an enemy on her route): not built; only the felled
  witness exists.
- A Rhai life that sends a journey, and the navigation overlay's view of
  a journey: not built.
- A fixture that writes a never-moved occurrence's row by hand into a room
  before Scout enters it left every talk in that room unopened; the same
  arrival made by a journey does not. Not explained; the fixture was
  replaced by the journey road.

## Not in this slice

Gate crossings by travelers, gate sickness, proper time, life-planned
journeys, journey inspection in the navigation overlay, performance
measurement, hosted transfer of a dormant record.
