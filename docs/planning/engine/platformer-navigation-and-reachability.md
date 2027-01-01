# Platformer navigation and reachability

**State:** built for a room, for routes through doors and gates, for a player's seat, and for
flight. [Open work](#open) is small. For an author:
[NPC navigation](../../systems/npc-navigation.md) and
[character journeys](../../systems/character-journeys.md).

## Goal

Give answers that depend on the body: can this body reach a place, by which ability, and where
does it land. Use the movement, the collision and the body of the simulation. Do not keep a
second physics for AI.

## The parts

| Part | Where | What it is |
| --- | --- | --- |
| Traversal envelope | `ambition_platformer2d_world::navigation::envelope` | How far and how high one body jumps and walks off. The kernel measures it in an empty world |
| Standing surfaces | `...::navigation::surfaces` | Where a body of a given size can stand in a room |
| Surface graph | `...::navigation::graph` | The legs between surfaces. Geometry and the envelope propose a leg. It stays only if a rollout in the kernel arrives on the surface that it names |
| Leg contract | `ambition_platformer2d_core::navigation` | `NavLeg`, and `follow_leg`: the one rule that turns a leg and a body into input |
| Follower | `RouteFollower` | The goal, the leg, the clock and the misses. Brains and the autopilot use it |
| Cache | `world::navigation::cache` | `NavGraphKey` has the geometry, the tuning, the abilities, the canonical size, the scale and the whole `MotionFrame` |
| Advisor | `body/navigation.rs` (`advise_navigation`) in the actor crate | Writes a `NavAdvice` for each body whose brain navigates: places in reach, and the next leg |
| Flight | `world::navigation::flight`, `follow_flight` | A grid of the free air, a route that stays away from walls, and a follower that can brake for each turn |
| Autopilot | `ambition_platformer2d::autopilot` | An input source for a player's seat |

`GraphMethod` selects how legs are found. A direct walk on one surface needs no graph. The
estimated method samples the measured arc and does no rollout for each room. The hybrid method
checks the first link of the cheapest route natively. A cold and a warm cache select the same
route.

## The legs

The builder proposes a leg from the cheapest kind to the dearest, and a dearer kind only where no
cheaper one arrives.

| Leg | How |
| --- | --- |
| Walk, slope, swim | On one support, a grade or through water |
| Hop, drop | A jump with a run-up, or a step off an end |
| Drop through | On a one-way surface: hold down and press jump |
| Double hop | The second press is on the first step that the body falls |
| Dash hop | Jump, and dash at the top of the arc |
| Wall climb | Hop to the face, hold into it and up. Up to 600 px |
| Wall jump | Kick off each wall below the landing. Up to 600 px |
| Fly | Toggle, rise above the landing, go along, toggle off. It is proposed last |

- The rollout fails if the kernel resets the body (a hazard, or a fall out of the world).
- A leg carries the span of its landing surface. A landing at the right height on another surface is a
  miss. After three misses the goal fails.
- For a body that a zone takes to another room (a player), a leg that enters an exit fails. A
  brain's graph has no exits.
- A leg that is below its landing and falls has missed, but not a wall climb or a wall jump.
- `LegInput` carries each press to the rollout, to the brain and to the walkers. A new kind of leg
  must give the same input in the three.

## Rules

- **The planner proposes, and the simulation executes.** A leg is in the graph because the body did
  it with `follow_leg`, and a brain follows it with `follow_leg`.
- **A brain reads no room.** The advisor is perception. The brain owns the goal and the rhythm.
- **Intent, not position.** A leg becomes ordinary input in `ActorControlFrame`. The control gate and
  the abilities apply.
- **The graph is derived and complete.** It is a function of authored geometry, tuning and the motion
  frame. It is not in a snapshot and is never published in part: an answer that depends on when it was
  asked for differs after a rewind. CPU time, thread order, platform speed and cache warmth never
  select a behavior. Goal, leg, retry history and kept belief are rollback state.
- **The advisor waits for the first step of a body.** A body is born with a motion model that is not
  its own.
- **Answers stay apart:** no request, unsupported, waiting, no route in the model, and execution
  failed. `NoRoute` means that the admitted graph has no route. It does not prove that no motion
  exists. Cache eviction is never `NoRoute`.
- **A held body is charged nothing.** See
  [TR2](scripted-travel-and-navigation-execution.md#tr2--charge-a-route-only-when-it-can-execute).
- Presentation data of a chain (`filled`, `earth`, `hidden`) gives no support. A polygon blocks by its
  own shape and not by its bounding box. A closed Solid chain blocks flight.
- A flat with no solid under it is ground only when enough of it is clear of other lines
  (`STACK_SHARE`). To admit each bare flat made the room of the Hanoi disks very slow.
- Physical ability, activity, competence, risk and planning effort are independent. Do not control
  them with one parameter. Do not name a character or the Hall in engine code.
- Do not find a proven jump and then add a random miss. Let mistakes come from bounded knowledge and
  estimates. An NPC can think that a jump is possible, try it, miss and recover.
- A failure at a temporary obstruction is not proof that the route is impossible.
- Reuse `WhyNot` (`ambition_authored_logic`) for "why is this route shut". Do not make a second type.
- An autopilot is outside the timeline. Its graphs are built on a background task. A goal that
  something outside the timeline gives to a body is undone by the next rewind, so the giver must be a
  system of the simulation.
- A seat runs at its top speed and lets go where its measured slide ends (`ApproachLaw`). A stick
  under 0.1 does not move a body.
- Room geometry is that of the subject's own live room (`LiveRooms::of`, `CollisionWorld::room`).
  No path identity uses an `Entity`.

### Rejected on measurement

- A tighter prefilter of the envelope lost links in six rooms.
- To keep the first proposal that arrives made the total route cost 12.6% higher.

### Terms

An exact specialization gives the same observable result. A deliberate approximation gives a result
of a weaker contract that it states. An omission gives no result, because nobody asked. A deferred
answer gives no result yet, and is not a negative answer. Do not call a changed answer an exact
optimization.

## Through doors, gates and rooms

- `RoomSet::route` finds a route of rooms by authored zones. `GateNetworkCatalog::route` adds the
  links that `resolve_dial` permits now, and `RoomHop::dial` names the gate to open.
- `NavGoal::FlyInto` needs a free body position inside the opening. A near grid point is not success.
  `LoadingZone::reached_by` is the shared test for a traveler and for the room transition.
- An `Errand` names an item by its `SimId`. The advisor writes what it sees of it (at a place, behind a
  door, no route, gone). `settle_errands` ends it with the reason. The take is a typed request, not a
  press.
- A body on an errand goes through a door with no press, but a shut gate portal and a door lock
  refuse it as they refuse a player.
- A crossing into a live room moves the body with its custody. A crossing into a room that is not live
  writes a `Placed` row and despawns the body, and only for a body with durable whereabouts. The
  arrival rules are in [live rooms](../../systems/live-rooms.md#crossings).

`scripts/checks/check_world_graph_is_navigable.py` checks the shipped worlds: each `LoadingZone`
targets a real area, and no area can be entered but not left. Portals are not in it. It fails if a
portal pair spans two areas. It skips with exit 3 when the map submodule is absent.

## Limits

- **The pogo has no leg.** It is a hit of a down air, and a rollout runs only the movement kernel. A
  pogo leg needs the hitbox in the rollout first.
- There is no leg for a second air jump, an air jump in a drop, or a dash on the ground or up.
- Geometry that is not authored in the room (a breakable) is not in the graph of a brain. The leg
  fails, and the brain plans again.
- The envelope takes a cardinal down only. Curves and planets wait for
  [their own decision](curved-surfaces-and-local-gravity.md).
- The place beside a target uses the true position of the target, also when the brute believes that
  it is elsewhere.
- A flight route is not rolled out before the flight. It does not see other bodies in the air, blocks
  that move, or water.
- The follower of a `MeleeBrute` is rewound, but it is not in the brain's checksum.

## Open

- **A person who is sent starts at once.** Garrett at the cart started late and stopped at a ramp.
  Later changes walk the clear part while the graph is built, and carry a walk through slopes. Measure it
  again, and then close or fix it. `GroundMap::slope_exit` still replaces a start on a slope with an
  end of the slope. If the check fails, give slopes real standing intervals
  ([ECP](environmental-collision-profiles.md)) and remove it.
- **Passengers.** A body on a platform that moves stands on no surface of the graph, and waits. A
  ride needs legs to board, ride and alight, rolled out with the platform at its predicted places.
  Start when a companion must use a lift. Residents on trains use their own road.
- **A ladder in the same room.** A traveler climbs a ladder that ends at an exit (`body/ladder.rs`).
  A place that only a ladder of the same room reaches has no route. Add a ladder leg when content
  needs it.
- **The advisor and the autopilot** read the stance of a body in two ways (`canonical_size` and
  `base_size`). Use one description of the standing body for the key and for the probe.
- **Build cost.** Large rooms build a graph at room load. If a trace shows a hitch, build the graph
  with the content, because it is a function of authored data.
