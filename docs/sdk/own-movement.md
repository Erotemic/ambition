# Choose how a character moves

Use the first method that gives the character the movement it needs.

1. Set the numbers in the character row. For example, use
   `axis_tuning: Some((jump_speed: 720.0, coyote_time: 0.1))`.
2. Select the horizontal or jump law in the tuning. For a body that
   follows slopes and loops, use `momentum`.
3. Use a move or a script for a short change in velocity, such as a dash.
4. Add a Rust controller for part of the movement. Return
   `KernelTurn::Walk` to use the engine walker on other ticks.
5. Use `KernelTurn::Done` on each tick to control all movement.

## Register a controller

See [WallRunner and TopDown](../../fixtures/external_consumer/src/movement.rs)
and [the module that installs them](../../fixtures/external_consumer/src/lib.rs).
Import the types from `ambition_platformer2d::movement`. Register each type
once in the module definition.

```rust
module.motion_kernel::<WallRunner>();
module.motion_kernel::<TopDown>();
```

Select one of the registered names in the character row.

```ron
motion: Some((
    kernel: "outlander.wall_runner",
    params: ({"speed": 150.0, "seconds": 0.8}),
)),
```

You can set `axis_tuning` for the walker under the controller. Remove
`momentum` from this row. The content checker can read the row without
the game. The game checks the controller name and parameters when it
assembles the cast. Use `deny_unknown_fields` on the parameters. Use
`problems` to explain values that the controller cannot use.

## Write one step

`WallRunner` stores the time left on the wall. It charges this time
on the ground. It checks for a wall in the direction the body faces
while the jump button is down. On a wall, it sets velocity along the
wall, calls `slide()`, and selects clip 0 from `CLIPS`. Supply a
`wall_run` row on the sheet to show this pose. After a hit it gives
control to the walker.

`TopDown` uses both axes of the stick. It limits diagonal speed and
keeps the launch velocity on the tick of a hit. It uses `ride_support()`
for a moving floor. It does not apply gravity.

Use `side()` and `down()` to convert local input to world directions.
Use `slide()` for velocity or `shift(delta)` for a displacement.
Both check the path against solids and portals. After a sweep, return
`Done`. A refused sweep ends the attempt. The engine can call the
controller again with a shorter time interval or fewer open portals.

Keep all mutable state in `State`. Use small fields of fixed size.
The encoded parameters and state each have a limit of 254 bytes.
Do not read a global clock or write external state. Route searches and
replays run the same code. Stop timers when the body rests so the
engine can reuse the result.
