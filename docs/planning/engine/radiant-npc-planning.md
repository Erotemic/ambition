# Radiant NPC planning

**State:** built. Residents keep schedules, share places and objects, react, travel, and go on
living in rooms that are not live. [Open](#open) has one item. How it works:
[NPC lives](../../systems/npc-lives.md). How to write one:
[resident routines](../../authoring/npc-routines.md).
**Related:** [agentic character runtime](agentic-character-runtime.md),
[world facts](world-facts-observations-and-memory.md),
[navigation](platformer-navigation-and-reachability.md),
[scripted travel](scripted-travel-and-navigation-execution.md).

## The boundary

```text
authored domain (data)
  -> planner core, no Bevy types. In: the facts of one NPC. Out: a list of steps and why
  -> executor in the simulation. Each step becomes a typed goal on the body
  -> brain, errand and navigation. They report done, refused or interrupted
```

- **The planner reads facts, never the `World`.** The same facts give the same plan, so a rewind plans
  the same steps. It returns a plan. It writes no component.
- **The plan is rollback state. The planner is not.** It runs only when the executor asks.
- **The planner can be replaced.** The executor holds a `LifePlanner`
  (`crates/ambition_life_planning`). `ambition_htn` is the first one. It was chosen because it takes its
  domain as data, has no random number or clock, and explains each method that it set aside.
- **A smart object is a fact with a claim.** One NPC holds the bench at a time through a claim of the
  simulation, not through a belief. A lost claim makes a new plan. Contenders go in the order of their
  character IDs.
- **Explain.** The life keeps the method chain, the failed conditions and why the last plan stopped.
- **The planner sits above navigation.** It does not move a body. A new policy drives goals through the
  existing brain, not through a new `CharacterBrainTemplate` for each behavior.

## Live task ownership

`Visit` names its owner: `Life { revision }` or `Direction`. A scene takes a resident over, and the life
leaves the body alone until `actor.release`. An equal place is not the same request. See
[TR3](scripted-travel-and-navigation-execution.md#tr3--give-a-visit-one-admitted-owner).

A conversation stops the plan and lets go of the claim and the walk. A seated body keeps its seat. A
place without a route, or a place that is gone, becomes a fact (`unreachable:<place>`, `absent:<place>`)
until the next hour. The same failure two times in a row waits for the next hour.

## Dormant completion

A plan alone does not prove that its effects occurred. A missed hour admits an ordered prefix of the
plan:

- The actor has one hour of time in each hour, and each shared object has one too. A partial step spends
  both and has no effect. A refused place or claim reserves nothing for the steps after it.
- A step completes at the exact cut of the hour before the new plan replaces it, live and dormant.
- Resolve each destination before its effects. Placement by schedule is not a successful native `Visit`.
- A past hour that needs who was present, or who saw something, is suspended. Missing history is not
  `false`. An author can set `reconstruct_presence` to use the present as an estimate.
- Physical activities need a live body. Hours of objects are a sum, not a timetable.
- Do not simulate a room that is not live to make this visible.

## Settlement routines and activities

Hobford is the first settlement. The same systems must support the others.

### Resident and place identity

- Each named resident has a stable ID that is not its LDtk placement. Households, work, relationships
  and preferences are in game data.
- Each place has a stable ID. LDtk binds it to rooms and marks. A map edit moves the bindings, and the
  IDs stay. If a place no longer exists, use an authored fallback and report the failed binding.
- Resolve the place first, and then find a free slot that this body can reach. If it is closed,
  occupied or out of reach, try another slot, wait, or select another activity.
- A change of home or employer is saved.

### Time, company and story

- Use broad time windows. The planner is idle between events and windows.
- Confirm the participants and the seats before a shared activity starts.
- RON owns routine data. Rust owns destinations, claims, execution and outcomes. Yarn and Rhai ask for
  a temporary override through the same owner. After it, plan from the present place and time.
- Witnessed harm can interrupt a routine. What a character learns and keeps is in
  [world facts](world-facts-observations-and-memory.md#witnessed-actions-and-local-response).

### Furniture, poses and tasks

- A usable object has slots. A slot gives the activity, the approach, the contact and the way out. The
  art gives these as contacts (`seat`, `work`, `pillow`, `foot`, `hands`, `approach`), and the sheet of
  the body gives the matching landmark.
- The body stands at the approach, and only the drawing moves to the contact. So it can stand up and
  walk from the floor.
- The native action owns the claim, the occupied state and the result. It is the same for a resident, a
  player and the story. On an interruption it releases the claim.
- If a pose is missing, use an activity that the body has, such as rest while standing.
- Place usable furniture as props, not in wall or backdrop art.

### Simulation detail

| Resident | Execution |
| --- | --- |
| On the screen, or able to affect live bodies | Full movement, navigation, activity and animation |
| In a room that is not live | Logical place, journey leg, progress and activity. Time moves them, and the route is not loaded |

The identity and the intention are the same at each level. When a room loads, a resident stands at a
valid point of the leg or the activity.

### Shared activities and expeditions

- One record holds the participants, the phase and the outcome. Each member keeps its own place and
  action, and travels with its own `Journey`.
- Before a departure, check the members, the routes and the destination. Members wait, regroup or turn
  back. A delay or a cancellation is a valid result. The entry of Scout into a room has no effect on the
  decision to leave.
- A trip that nobody sees can record only an outcome that its rules admit from known conditions and
  time. Combat, injury, loot and quest progress need their own owners. An outcome is published one time.
- `expedition.ask_guard` asks a pool of volunteers (`GuardRequest`). A volunteer needs a fighting move, a
  response to danger, health, a route out and back, and time before the next trip.

## Help on the road

In `61f18954dc`, a blocked resident at the rendezvous can ask for a guard
on a route in `helps_blocked_to`. The guard uses the same conditions as a
request from dialogue. A refusal stops the traveler with `no_escort`.
If the traveler leaves, the guard cancels the departure or returns home.
Cricket can invite Scout to join. See
`a_blocked_resident_asks_for_help_and_can_leave_the_escort`.
