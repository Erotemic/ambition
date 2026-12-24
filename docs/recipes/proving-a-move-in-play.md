# Prove a move in play

A platform-fighter move is not done until it works in a match. A moveset test proves the
authored data, not the move.

1. Seat a real roster on the Smash stage, and drive ordinary control frames. `trap_probe`
   and `wire_probe` in `ambition_app_tools` do this and print each tick. Extend them
   instead of starting from a unit test. Do not verify a Smash move in an Ambition room.
2. Observe visible behavior through a host with a render app. `NoWindow` has no render app,
   so its presentation numbers have no meaning. Use `OffscreenGpu` through
   `build_visible_app_with` with a `HeadlessDisplaySurface`.
3. When you step the app by hand, first pump `plugins_state()`, `finish()` and `cleanup()`.
   A plain `app.update()` does not wait for the graphics device.
4. Check both draw roads: `BodyPoseView` (the exploration player) and `FeatureView` (every
   actor, a fighter also). A rule on one road only is not a rule.
5. Bound a measurement by the state that it measures, not by a tick count.
6. Guard two layers: the authored move has one motion authority, and the engine moves the
   body.

`capture_scene` cannot hold or time a press. Use it to look, not to stage a move.

## Movement moves

- A move that runs the teleport executor is a teleport, with its sound. Do not mute the
  cue: the move must stop using that executor.
- A swing or a lift keeps the recovery gate of its slot. It must not become flight.
- Do not add a hard stop at a swing limit. The exit speed then depends on which side of a
  tick the stop occurs.
- Keep a derived rate beside the profile that it inverts, so the executor and the tests ask
  one function. The Performer's up-B wire (`performer_moveset.rs`) is the example.

