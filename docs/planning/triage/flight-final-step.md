# Flight exit speed replaces the last step of the route

**P3** — a flight loses about one tick of travel. Only Smash fighters use it.

A body can leave a flight short of its endpoint. A one-tick leg with zero retained speed loses its entire displacement. The automaton also has a nonzero step on its final tick.

## Cause

`fly` calls `MotionModel::steer` with the step divided by the tick duration. When the last leg ends, the same system calls `steer` again with exit speed. Both calls assign `body.vel`. No movement occurs between them. `the_cells_of_a_step_add_up_to_the_way` sums `step_on` alone. The match check allows a range of distances.

## Correction and check

Let the shared motion system resolve the final step before exit speed takes effect. Check the position of an unobstructed body at the end of a one-tick leg and its speed on the next tick. Check the last cell of the stepped route with neutral input. Keep contact resolution active.

**Owner** — `game/ambition_fighter_specials`

**Queue** — 5, [simulation and scripts](../queues/engine-simulation-and-scripts.md).

## Evidence from the repository root

```bash
rg -n 'step_on\(|motion.steer|flight.leg \+=|speed \* params.keeps' game/ambition_fighter_specials/src/flight.rs
rg -n 'body.vel = drive' crates/ambition_platformer2d_core/src/movement/authority.rs
rg -n 'step_s|keeps' game/ambition_content/assets/data/movesets/cellular_automaton.ron
```
