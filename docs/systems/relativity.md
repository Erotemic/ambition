---
status: current
last_verified: 2026-12-23
related_docs:
  - docs/adr/0010-time-domains-and-regime-policies.md
  - docs/adr/0011-per-entity-proper-time-and-sr-ladder.md
  - docs/planning/demos/twintrack.md
---

# Special relativity

Relativity is an optional capability: a spacetime model with consumers, not a
set of visual effects. TwinTrack is its only game now. A game that does not
enable the facade's `relativity` feature does not link either crate, and an
installed plugin does no more than a presence check until a session owns an
`ActiveSpacetime2d`.

## Ownership

- `ambition_relativity` owns the mathematics: intervals, proper time, rapidity,
  velocity composition, boosts and photon frequency. It has no Bevy dependency
  and no 2D assumption. A policy row keeps it that way.
- `ambition_relativity2d` is the adapter. It reads body kinematics, samples the
  session's spacetime, writes the existing `ProperTimeScale`, moves light
  signals and publishes views for each observer.
- Relativity never writes a pose or a velocity. The movement owner does that.

## Rules

- **Clocks.** A marked body gets its proper-time rate from the spacetime. A
  mechanism that already uses `ProperTimeScale` needs no relativity branch.
  Session coordinate time advances once per tick. A reset starts a new epoch,
  so two experiments never share a history.
- **Signals.** A light signal is state: its emission event, direction,
  frequency, packet identity and an opaque payload. Its position is computed
  from the emission, not integrated. A swept test against each receiver prevents
  a miss, and arrivals apply in the order of their time. The signal layer does
  not read the payload.
- **Frequency.** An emitter states its own local frequency. A receiver measures
  the arriving light against its own motion. A passband is content policy.
- **Observers.** `RelativisticObserver2d` and `OpticalSource2d` select what is
  seen. The solver finds where a source's past path meets the observer's light
  cone, with a fixed number of steps, so the answer is deterministic. The view
  is derived and is rebuilt after a rewind. It is a view: the simulation keeps
  one world that no observer bends.
- **Aim.** `RelativisticTarget2d` publishes four separate directions: where the
  target appears, where it is now, where to fire to meet it, and that firing
  direction in the observer's own frame. It steers nothing.
- **Flight.** The shared flight limb can integrate in proper velocity.
  `FlightTuning::coordinate_speed_cap` bounds every control policy's output below
  the authored invariant speed, also a boss pattern that commands an exact
  velocity.
- **History.** Worldline telemetry is opt-in, bounded and derived, and it drops
  a future that a rewind abandoned. Signal arrivals, passbands and signal slots
  are rollback state, because game rules can depend on them.

Cost follows the marked data only. There is no global history buffer, and no
scan of ordinary bodies.

## Growth

Minkowski spacetime is the flat limit and the reference for a later provider,
such as a stationary metric or sampled field data. Such a provider adds metric
samples, local frames and geodesics behind the same consumer facts. Not built:
curved metrics, light-delayed drawing of large geometry, full-screen Doppler or
aberration shaders, and intercepts for an accelerating target. The later 3D game
is [Slower Light](../planning/engine/slower-light.md).
