# Agentic character runtime — Engine 1.0 program

**State:** general agentic characters are open, for later. This page selects no
LLM provider and no general goal framework. The observation demand of
module-backed brains (OBS3) is built, with the open items below.

## Goal

Persistent characters pursue goals, move through the world, choose engine
actions and take part in dialogue. An AI model has no authority to rewrite
simulation truth. This is more than a combat `Brain` and less than "an LLM
controls the game".

## Current state

| Layer | State |
|---|---|
| World and actor facts | `world_facts`, `WorldFactConditionsPlugin` |
| Observations and memory | `WorldMemory`, `PerceptionMemory`; [world facts](world-facts-observations-and-memory.md) |
| Goals | Radiant authors scheduled work. Broader persistent goals are open |
| Navigation | [The navigation owner](platformer-navigation-and-reachability.md) |
| Policy | Native catalog templates, and `CharacterBrain::Custom`, which selects a module |
| Typed action intent | `ActionRequest` in `ActorActionMessage` |

A new policy does not need another provider registry: `CharacterBrain::Custom`
is the module route.

## Layering

The domain projects facts into the observations and memory that a policy is
permitted to have. A planner reads those and its goals and emits typed intent.
The ordinary actor, control and interaction owners admit and execute it. LLM
reasoning, scripted planners, utility AI and deterministic fallbacks are
interchangeable above that seam.

## OBS3 — resolve observation demand across controller providers

Three answers stay separate:

| Contract | Selected by |
| --- | --- |
| Knowledge scope: the body's own sight, or an explicit world read | The controller binding |
| Representation need | The actual consumer |
| Decision timing: which cut the decision can read | The policy |

- `ambition.actor.think` is authoritative: the module gets the live target.
  `ambition.actor.think_sighted` gives the module what its body perceives.
- The effective demand is the union of the native brain and its modules. The
  demand of a module does not give it wider knowledge. When the last consumer
  goes, the body perceives nothing again.
- A sighted module with no target evidence does not fall back to the live
  position of `ActorTarget`.
- The world-value, body-query and whereabouts ports are authoritative
  mechanism reads. A delivery label is not an access-control sandbox.

### OBS3 follow-through — publish availability for this decision

`ModuleObservation` holds a stable `demand` and a `decision` for this step.
`resolve_module_observation_demand` withdraws the old decision on each
execution, before the native filters run. The native decision writes the new one
only for a body that it decided. A dormant or skipped body thus fires nothing.
A kept value is not proof that this decision ran, and an equal `SimTick` is not
proof during a replay.

Open:

- A `TacticalWorld` demand from a module.
- The decision-timing contract: a delayed cut for a module. Fighter engagement
  reads the current target and tactical choice reads a delayed one. Do not put
  one latency on all decisions.
- Runs of the sighted route across possession, sleep and wake, and a restore.

## Requirements

- A typed action vocabulary, not free mutation.
- The deterministic simulation stays authoritative.
- A failed or late plan degrades to safe behavior.
- Movement uses ordinary navigation and body mechanics.
- Dialogue context comes from structured facts and memory.
- Headless inspection explains the goal, plan, action and refusal.
- No low-level actor or world crate depends on an LLM service. A service
  adapter is a separate optional crate.

## Runtime agent boundary versus authoring agent boundary

The [authoring control plane](authoring-and-tools.md) edits and publishes
content outside the simulation tick. A runtime agent receives bounded
observations and proposes intentions under the normal acceptance rules.

A delayed model response needs a subject and session identity, an observation
revision, an expiry and a cancellation policy. Rollback consumes the accepted
intent and does not ask the model again. Do not build a universal runtime
service bus.

## Open design questions

- Which decisions must be deterministic for rollback and network play?
- Can a remote decision be authoritative, or only advisory or outside the
  rollback window?
- What is the fallback with no model?
- How are long goals represented and interrupted?
- How do characters coordinate shared plans?
- What is the latency and cost budget?
- Which safety and content limits belong to the game?
