# Behavioral fidelity and approximate navigation

**State:** the navigation work of this plan is built: demand, the ground path,
estimated jumps and drops, hybrid validation, results and policies. The first
perception and cadence slices are also built. The remaining items are options
for later work. Select work from [the queues](../queues/README.md).

Related owners:
[platformer navigation](platformer-navigation-and-reachability.md),
[execution specialization](../../concepts/execution-cost.md),
[bounded perception](bounded-perception-and-attention.md) and
[performance](performance-and-iteration.md).

## Direction

The engine must support a large population of characters, also on Android. An
actor does not pay for a capability that it does not need. The Hall of
Characters is a scalability customer. Its final population is mostly
stationary, but a population that walks is still a valid benchmark.

Approximation also has gameplay value. An NPC can think that a jump is
possible, try it, miss and recover. A player must not see every ordinary
character make the same exact edge-to-edge jump.

The goal is a composition of fidelity levels through one contract. It is not a
numerical slider. A change of planning policy can change a future route. It
must not change the actor's physical state.

## Terms

| Kind | Result | Example |
| --- | --- | --- |
| Exact specialization | The same observable result | Keep a destination cost table |
| Deliberate approximation | A result of a declared weaker contract | Estimate a jump |
| Work omission | No result, because nobody asked | An idle actor asks for no graph |
| Deferred work | No result yet, with a continuation | A bounded search continues later |

Do not call a changed answer an exact optimization. A search that finds no
route in a model does not prove that no route exists. A native rollout proves
only the experiment that it ran. A deferred answer is not a negative answer.

Physical capability, activity, competence, risk tolerance, planning effort and
decision cadence are independent. Do not make one parameter control them. Do
not infer an activity from a risk value.

## Current shape

`GraphMethod` in
[the navigation cache](../../../crates/ambition_platformer2d_world/src/navigation/cache.rs)
selects how traversals are found.

- **Demand.** A brain asks for a destination only when it needs one. A kept leg
  continues without a new route search.
- **Ground.** A direct walk on one support needs no motion measurement and no
  graph. Slope walks use the native follower.
- **Estimated.** The planner samples the measured arc of the body and checks
  bounded sweeps. It does no rollout for each room. It covers jumps and drops
  on still blocks. Chains, moving blocks, water and exits on the trajectory
  give a refusal.
- **Hybrid.** The first link of the cheapest route is validated natively. A
  cold cache and a warm cache select the same route.
- **Landing preference.** A profile can ask for more space from an edge. This
  adds a cost. It does not change what the body can do.
- **Results.** No request, unsupported, incomplete, no route in the model and
  execution failed are different answers.

## Rules

- The planner proposes. Native simulation executes. There is no second physics
  or collision model for NPCs.
- A takeoff interval and a landing interval are not independent. Do not accept
  every pair.
- Keep physical limits separate from character preference.
- Escalation to a costlier method is a policy of the task. Do not escalate on
  each failure.
- Do not find a native-proven jump and then add a random miss. Let mistakes
  come from bounded knowledge and estimates.
- A failure from a temporary obstruction is not proof that a route is
  impossible. The experience of one NPC is not the knowledge of all NPCs.
- A policy change keeps the body, goal, task and active maneuver.
- Elapsed CPU time, thread order, platform speed and cache warmth never select
  a behavior. All peers use the same admitted configuration.
- Intention, active leg, retry history and kept belief are canonical state.
  Prepared geometry and counters are not.
- Do not name the Hall or a story character in reusable engine code.
- Do not add a `Fidelity` trait, a fidelity manager, a second scheduler or an
  eager warm-up for all characters.

## 12. Subsequent customer: bounded perception

A room with no reader prepares no peer rows. A body in a committed pursuit leg
can use its kept belief. The pause in sight does not refresh or decay that
belief.

Open: the crowd representation, owned by
[bounded perception](bounded-perception-and-attention.md#target-representation).
Bound the acquisition of candidates, not only the number of returned rows. A
lower cadence must not refresh or decay memory as if a full scan occurred.

## 13. Subsequent customer: deliberation cadence

Roam and grazing use periodic decisions, and followers advance each active
tick. Open: extend this to an active pursuit or directed customer. Do not run a
whole `Brain` every N ticks and hold its last output, because that repeats
press edges. Keep the fighter, scripted and autoplay cadence until the contract
supports them. A slow brain must not lose events.

## Other open options

- Estimated traversal for more abilities (double jump, dash, wall jump, ledge,
  flight, morph, portal), each with a real customer and honest coverage.
- A population sweep above 500 actors, and fighting and mixed populations. The
  [Hall receipt](../../../dev/benchmark-candidates/android-hall-contact-and-perception-work.md#desktop-navigation-demand-sweep)
  has the measured part. Do not claim an Android gain from a desktop timing.
- A comparison of estimated jumps with native results and with what a player
  sees. An exact estimate that gives consistently surgical jumps is still bad
  gameplay.

For a measurement, separate cold preparation from the warm state, and resident
actors from active actors. Use work counters: a lower time does not prove that
work was omitted. A passive population against an active one is a policy
comparison, not a speedup.
