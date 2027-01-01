# Simulation tick-rate compatibility

**State:** PARKED. Only 60 Hz works. No target game or device asks for another
rate. This page lists what a change must touch.

A different rate can give a different trajectory. It must not give a broken
collision, a missed event, a wrong elapsed time or clocks that disagree.

## Rules

- One integer rate for a session, resolved before plugins register the simulation
  schedule. It does not change during a session. Frame cap, art tier and
  simulation rate are separate choices. The default is 60.
- No mixed-rate session. Refuse a peer, a replay or a save with a different rate
  before the first shared frame.
- Do not replace 60 with the configured rate everywhere. Convert the meaning:

| Meaning | Rule |
|---|---|
| Elapsed gameplay time | Use `WorldTime::sim_dt()`. It is not ticks divided by rate during a pause or hitstop |
| Unscaled duration | Convert authored seconds to ticks with one documented rounding rule |
| Short one-shot window | Never round to zero ticks |
| Input, rollback, replay identity | One tick is one decision step. It is not a render frame |
| Conceptual 60 Hz frames (`LiveMatchTicks`, "six frames at 60") | A unit, not a clock. Leave it |
| Render frames, frame caps, music, pixels | Not simulation time. Leave them |

## Where 60 is assumed

- **The period:** `SIM_TICK_HZ`, `SimulationHost::Fixed60Hz`, the harness timestep
  and the manual-step period. Select it once.
- **Hitstop:** `impact_hitstop` and `death_beat` multiply seconds by a private
  `TICKS_PER_SECOND`. Keep the tick-based expiry, because a freeze must end while
  scaled time is zero.
- **Rising one-way platforms:** `MAX_ONE_WAY_CLIMB` is safe only because a rise in
  one 60 Hz tick is less than the crossing slop. Resolve contact from the motion
  of the platform over the tick. Do not raise the tolerance.
- **Thin water and climbable regions:** `MIN_STATE_REGION_THICKNESS` is the top
  speed divided by 60. Validate against the slowest rate, or sweep.
- **Navigation:** `EnvelopeProbe` predicts at 1/60 s, limits are step counts, and
  the graph key holds no rate.
- **Probes:** recovery, containment and the settled chest use 1/60 s.
- **Projectiles and short hits:** the speed census uses 60 Hz.
- **Fighter AI:** `DEFAULT_TICK_HZ`, the decision interval and the hold lengths.
- **Ceremonies and gestures:** the opening countdown, flick and special-turn
  windows, versus round calls and the Mary-O plant cycle are raw ticks.
- **Recorded data:** a stream holds its rate, but validation does not compare it.
  The rollback timeline contract names no rate. Saved tick deadlines need a rule.
- **Presentation:** `NOMINAL_TICK_DT` decides interpolation against teleport. Hit
  flash, shield and dizzy-star phases count ticks.

Start with an offline product without GGRS at 60 Hz. Fewer ticks are not a
measured gain in frame rate.
