# Simulation tick-rate compatibility

**State:** PLANNED. Only 60 Hz works today. Nothing here is evidence that
another rate works. The [work queues](../queues/README.md) select execution.
The current-rate clock and replay defects are in
[simulation authority and determinism](simulation-authority-and-determinism.md);
they do not wait for this plan.

## Goal

The game must not need 60 Hz to be correct. The first product target is a
40 Hz fixed-step offline Android build without GGRS, compared with 30 and
60 Hz. 120 Hz is a design and test target. A different rate can give a
different trajectory or feel. It must not give a broken collision, a missed
event, a wrong elapsed time or clocks that disagree.

## Rules

- **One immutable rate** for a session, an integer, resolved before plugins
  register the simulation schedule. Do not change it during a session and do
  not adapt it when frames are slow. Frame cap, art tier and simulation rate
  are separate choices.
- The type accepts any sensible integer. The product offers only rates that
  passed the acceptance below. The default stays 60.
- **No mixed-rate session.** Refuse a peer, a replay or a save that has a
  different rate before the first shared frame, with a clear error. Do not
  build mixed-rate rollback or input resampling.
- **Do not replace 60 with the configured rate everywhere.** Convert the
  meaning of each number:

| Meaning | Rule |
|---|---|
| Elapsed gameplay time | Use `WorldTime::sim_dt()`. It is not ticks divided by rate during a pause or hitstop |
| Unscaled duration | Convert authored seconds to ticks with one documented rounding rule |
| Short one-shot window | Never round to zero ticks |
| Input, rollback, replay identity | One tick is one decision step. It is not a render frame |
| Conceptual 60 Hz frames (`LiveMatchTicks`, "six frames at 60") | A unit, not a clock. Leave it |
| Render frames, frame caps, music, pixels | Not simulation time. Leave them |

## Work

### P0-1. One rate authority

`SIM_TICK_HZ`, `SimulationHost::Fixed60Hz`, the harness timestep and the
manual-step period each choose 60. Select the period once and let all of them
read it. Prefer the name `FixedStep` for the host. Do not add a second
schedule.

### P0-2. A real offline product without GGRS

A fixed host exists for hosted play, but the offline Android lifecycle has not
been accepted on it. Do not install the rollback backend there. Saves,
checkpoints, item custody and room transitions use the ordinary host contract.
The input latch must give one press when several render frames fall between
ticks, and must not repeat it when several ticks fall in one render frame.
Prove this at 60 Hz first.

### P0-3. Convert hitstop using the selected rate

`impact_hitstop` and `death_beat` each multiply seconds by a private
`TICKS_PER_SECOND`. At 40 Hz a 100 ms freeze would last 150 ms. Keep the
tick-based expiry, because a freeze must end while scaled time is zero, and
read the session rate. This is not the same task as the question of which
connect modifier changes hitstop.

### P0-4. Rising one-way platforms

`MAX_ONE_WAY_CLIMB` is safe only because a rise in one 60 Hz tick is less than
the one-way crossing slop. At 40 Hz a rider can fall through. Resolve contact
from the platform's motion over the tick. Do not lower the authored speed for
one platform, and do not raise the global tolerance.

### P0-5. Thin water and climbable regions

`MIN_STATE_REGION_THICKNESS` is the body's top speed divided by 60. Validate
against the slowest supported rate, or sweep the entry and exit. The policy
must not depend on the rate of the author's machine.

### P0-6. Navigation rollouts

`EnvelopeProbe` predicts at 1/60 s, and leg and stall limits are step counts.
The graph key does not hold a rate. Give graph construction the real period,
put the rate in the key, and state horizons in seconds. Keep a bound on work,
and measure build cost at 120 Hz.

### P1. Gameplay timing

- **Predictive probes:** the recovery and containment probes and the settled
  chest use 1/60 s. Runtime verdicts take the session rate. A deliberate
  60 Hz reference test stays as it is.
- **Projectiles and short hits:** the projectile speed census uses 60 Hz.
  Run it at the slowest rate and against the narrowest hurt volume. Where it
  fails, sweep that path. Do not use a union of the end boxes.
- **Fighter AI:** `DEFAULT_TICK_HZ`, the decision interval and the hold lengths
  are 60 Hz values. Bind the rate before the perception buffer is built.
- **Ceremonies and gestures:** the opening countdown and the flick and
  special-turn windows are raw ticks. So are the versus
  round calls and the Mary-O plant's cycle. A rhythm that changes its length
  also changes which enemies act together. Author them in seconds and say
  whether each clock is scaled.
- **Match time limit:** it reads the conceptual 60 Hz unit. Verify it; do not
  convert it.
- **Compatibility data:** a recorded stream holds its rate, but validation does
  not compare it with the host. The rollback timeline contract does not name a
  rate. Add the rate to both. List saved fields that hold a raw tick deadline,
  and convert or refuse them.

### P2. Presentation and tools

- `NOMINAL_TICK_DT` decides interpolation against teleport. Give it the
  selected period. Hit flash, shield and dizzy-star phases count ticks.
- A tool that runs the shipping host reports the real rate. A tool that models
  60 Hz names that reference. Do not overwrite 60 Hz golden traces.
- One `app.update()` is not one tick. Count simulation advances.

## Order

1. **Host at 60 Hz:** P0-1 and P0-2, then profile the same scene with and
   without GGRS. This shows the cost of the host before the rate changes.
2. **Correct mechanics at other rates:** P0-3 to P0-6, then P1.
3. **Feel and selection:** P2, then compare 30, 40 and 60 Hz with the same
   frame cap and art tier on Android hardware.

Fewer ticks are not a measured frame-rate gain. Physics, catch-up, scheduling
and rendering all change the result.

## Acceptance

Required at 30, 40 and 120 Hz, with 60 Hz as the baseline:

- the full game steps at the selected period, and one tap is used once;
- riders stay on rising, falling and reversed-gravity platforms, and a body
  from below still passes through a one-way platform;
- a fast body does not skip an admitted water or climbable region;
- projectiles and short active windows hit the narrowest supported volume;
- hitstop, fighter reactions, countdowns and enemy rhythms keep their elapsed
  time within **one selected tick**. The unconverted rhythm at 40 Hz must fail
  this test;
- an NPC lands its planned jump and does not reuse a graph from another rate;
- poses interpolate and a teleport is still suppressed;
- a replay or a peer at the wrong rate is refused before it advances.

Save, load, room crossing and checkpoint must work without GGRS at 30, 40 and
60 Hz. Do not compare state hashes across rates.

The plan is complete when these pass, 60 Hz play is unchanged, and Android
measurements support the rate that ships.
