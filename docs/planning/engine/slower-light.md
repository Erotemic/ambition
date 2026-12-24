# Slower Light: a future 3D game

**State:** deferred until Ambition has a 3D game surface. Nothing here builds it.
Jon wants a mechanic where the speed of light can be lowered, with shaders that
change what is seen, and he wants the engine to make it easy when the time
comes. TwinTrack is the separate 2D laboratory. What exists is in the
[relativity system page](../../systems/relativity.md).

## Design

The simulation keeps one honest world. No space is bent in it. What bends is the
view of the observer, at the camera boundary. MIT's *A Slower Speed of Light*
does it this way.

Three effects are real in the simulation and make the gameplay: a cap on speed,
slower clocks for a fast body, and information that arrives late. The rest is
presentation:

| Effect | Where |
| --- | --- |
| Speed cap, by proper-velocity flight | Built, in the flight limb |
| Slower clocks | Built, through `ProperTimeScale` |
| Late light from a compact source | Built, in the observer views |
| Late light from large geometry | Not built |
| Length contraction, aberration, Doppler colour | Not built: a full-screen pass from the observer's velocity, one switch for each effect |
| Brains that react to late light | Not built: a third perception policy beside the current ones |

## Order when it starts

1. A `LightZone` with its own light speed, infinite by default, so other rooms
   pay nothing. Check it with the twin test: a fast looping body ages less by the
   exact factor.
2. Late information for brains and for the HUD, from a bounded history that only
   exists inside such a zone.
3. The observer shaders, each with its own switch.
4. Rooms and puzzles.

## Keep possible

- The view of a body carries its position and its velocity, and the camera
  snapshot carries the observer's velocity.
- `build_world_view` stays a function of its inputs, so a history can feed it.
- Speed caps stay parameters at the shared movement seams.
- One full-screen effect seam stays in the renderer (`ScreenEffects`).

## Not in scope

Bent space or light-limited collision in the simulation, gravity as curved
space, and the question of whose frame wins with several players.
