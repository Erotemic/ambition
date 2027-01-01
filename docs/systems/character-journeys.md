---
status: current
last_verified: 2026-12-23
---

# Character journeys

A journey sends a character to a named place, which can be in another room. The
character arrives whether or not a player watches. A scene, a talk or a life step
starts it. See [NPC lives](npc-lives.md) for schedules and
[NPC navigation](npc-navigation.md) for the walk in one room.

## Who owns what

| Question | Owner |
| --- | --- |
| Who chooses the destination | A scene or talk (`actor.travel_to`), a life step (`go_to <room>:<place>`), or a follow of another body |
| Which body travels | The character's canonical occurrence. The destination does not choose the body |
| The accepted request | `Journey` on the live body, and its `JourneyRecord` in `Journeys` |
| The current activity | One owner of the body's `Visit` (`VisitOwner`) |
| Movement | The body's own brain and navigation. A journey owns no movement |
| A live crossing | `leave_through_zones`, the native road |
| A ladder to an exit in the floor or the ceiling, and out of the shaft in the next room | `climb_ladders` (`body/ladder.rs`), in the kernel's climbing mode |
| A dormant crossing | `CrossingAdmission`: the same locks and portals a live body meets |
| Durable whereabouts | `AuthoredOccurrences`. No row means as authored |
| Health and damage between rooms | `OccurrenceConditions`, by occurrence. No row means whole |
| Building the body in a live room | `live_presence::materialize`, the one road a placement arrives by ([ADR 0030](../adr/0030-spawn-provenance-is-data.md)) |

Code: `journey.rs`, `follow.rs`, `lead.rs`, `visit.rs`, `direction.rs` and `condition.rs` in the
actor crate's `body` module, and `journey_dormancy.rs` in the runtime.

## A companion

`actor.follow <follower> <leader> <brain>` makes a company (`companion.rs`):

- The leader and its followers are one side: they do not hurt or provoke each other.
- A follower joins its leader's fight in any room. A resident who does not
  follow joins only in a `dangerous` room. The foe that fights the leader comes
  before a nearer one.
- A follower at a quarter of its health leaves the fight. At rest it mends one
  health in two seconds, and it fights again at half.

`actor.stop_following` ends all of this.

## A traveler who leads

Jon, 2026-12-26: "when you're trying to follow characters, they often move much, much
slower than you do. [...] They need to rubber band somehow."

A traveler notices a nearby player who moves in the same direction for
20 ticks. The player can be up to 240 px behind. If the two come through a
door in the opposite order, they can resume the walk within 180 px.

The traveler tries to keep 130 px clear between the two bodies. At a run,
allow 0.7 seconds of travel, up to 240 px. On open ground the traveler can
increase its stride to 1.75 times its usual length. It keeps room to brake
before a jump. On a slope in the direction of travel, it keeps walking
through the entrance. It can take long strides onto the flat ground
beyond the slope. The nearer of the goal and the end of that support
is the limit. It waits at 300 px, or at 180 px near a door. After 8 seconds
it resumes its own walk. A raider, a body in a fight, a follower and a
resident on its own rounds do not lead.

When the player crosses first, a solo traveler that leads keeps its
pace and its lead for the crossing. If the next room is also empty,
it returns to the usual pace. After a load, the traveler checks for a
companion again. A party uses its formation instead.

`actor.lead` is `actor.travel_to` for a guide: it leads from the start, and it waits for as long as the player is in the room.

## Parties

An expedition can specify a `formation` in order from the back to the front.
Each member leads the companion nearest to the end of its leg in the same room.
The first place is 80 px ahead. Each subsequent place adds 56 px.
When members on the same floor get too close, the members at the rear
slow down to open the gaps. A member can pass a straggler. The party
uses the same spacing on the other side of a door.
Behind the companion, a member can increase its stride to 1.75 times
its usual length. Once it draws level, the limit returns to 1.5.
A member can take longer strides on the approach to a jump. It returns to
its usual stride when one body width and its stopping distance remain.
Without a companion, a member that falls behind the middle member increases its pace.
No member stops to wait for a slower member on the road.

With a companion the party goes directly to its meeting place. When a companion
gets near that place or enters a room closer to the site, the party goes to the site.
Use `needs_at_site` to name the members who must be there before work starts.
If the list is empty, work needs all the members.

Use **Journeys** in the developer menu to see the live legs and the progress of
travelers in other rooms. Each line gives the next stop and the distance or
the reason for a delay. The arrow for a member in another room points to
the first exit on the route to that room. Enable the minimap to see the
ground and exits too.

## Live and dormant travel

For a vertical edge exit, aim at the middle of the opening. A point at the
edge of a shaft can be inside a wall. For a floor exit, put the feet at
the top of the exit. This lets the traveler find the last step on the way down.

A journey is one intent at two fidelities. While the body is live, the room route
gives it one leg at a time: a visit to the next hop's zone and a crossing, or a visit
to the place in the destination room. The route is searched when a leg starts, not
on each tick.

A character with no live body walks its legs in simulation time. A leg fixes its
room, hop, end points and time estimate when it starts. A traveler that crosses into another dormant
room adds a pause. A traveler that starts where its room closed has no pause.
A follower or a party member can shorten a leg to catch up with a companion.
Allow up to two seconds for each room behind the companion. On the last
leg the first traveler follows within eight ticks. Add eight ticks per slot.
If an arrival point is inside a step, put the feet on the upper face.
A traveler ahead of the companion can wait past the door. A locked exit still
stops the traveler. A dormant traveler moves four times faster when its
destination room is live and its arrival writes a fact. A clear, level path
uses the walking pace. Another path adds time. The whereabouts row samples the leg, so a room
that opens builds the body at about the correct position. Dormant travel does not
simulate fights, falls, jumps or solids in a room.

Nothing dormant advances while a room replays alone.

## Outcomes

- **Arrived:** the body stands at the place, and the arrival fact is written.
- **Refused:** no route, the crossing cannot take the body whole, the body is down,
  or the occurrence is gone.
- **Setback:** a leg failed while a road exists. The journey waits and tries again.
  After some setbacks in a row it is blocked, waits longer, and stays an intention.
- **Waiting (dormant):** the exit is shut, the live room could not build the body, or
  the next room is live more than once.

A resident uses an open route when one exists. If each route has a closed exit, the
journey can wait for the obstruction to clear.

## Rules

- A body has one `Visit` and one owner of it. A direction (`actor.walk_to`,
  `actor.send`, `actor.fetch`) takes the body over and ends the journey. A pose
  suspends the journey. A life does not plan over a journey or a direction.
- A room that is live builds the traveler first. The row moves only when the build
  succeeds, so a failed build loses nothing.
- The next room comes from the hop's own transition, not from a reverse connection.
- Starting, ending or resuming a journey does not heal. A room that builds the body
  applies the kept condition as a cost, not as an injury.
- A request that matches more than one candidate occurrence is refused as ambiguous.
- Journeys and conditions are rollback state and save sections. A load gives a
  record a new leg from its row. A New Game clears both.
- `DormantJourneyPace` shortens dormant legs for a test. It is not a rule of the game.

## Limits

- Hosted transfer of a dormant record, travel of a resident through a gate, and
  journey inspection in the navigation overlay are not built.
- No sync test walks a traveler, and no test saves and loads in the middle of a
  journey. The cost of a journey is not measured.
