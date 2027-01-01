# Advanced fighter brain — evaluation, difficulty and regression contract

**State:** the reactive option brain is the live one. Recovery forecasts are good enough for
play. The open work is optional, because only the fighting games use it.

This page owns the meaning of the difficulty profiles, the rules for the evaluation rigs, the
no-cheat limits, and the rules that new brain code must follow. General navigation and recovery
belong to [platformer navigation](platformer-navigation-and-reachability.md).

## Give the CPU a new move

Start with the result of the move. Keep the fighter name and button out
of the decision. The action kit supplies the binding, legality and move
data. The controller sends the same input as a human.

- For a strike, publish the contact regions and timing. For a projectile,
  describe its travel and damage in the hazard data. Count the hit on the
  projectile when it arrives. The animation can end before contact.
  If the shot reads the caster’s stick, supply `ShotGuidance` from the
  launch event. Use the same speed, offset, radius, lifetime and turn
  rate as the flight system. Convert degrees per second to radians per
  second at the catalog boundary. The CPU checks the turn arc and the
  path after control ends against the predicted target bounds.
  The accepted move gives the CPU the release time, even
  between decisions. The CPU estimates flight from the muzzle and aims
  at the delayed target. Movement takes control when the move ends.
  A homing shot does not need stick input.
- For an effect on the user, publish the benefit in `MoveSpec::frame_data`.
  A direct positive vitality event can restore health. A cost or a response
  to a successful counter does not offer a free heal. A transformation
  needs an explicit damage threshold. Check every visible opponent and
  incoming shots before committing and again before the delayed press.
- For movement, distinguish travel in a fight from a way back to support.
  An upward wire with a free anchor supplies its catch time, swing and
  lift to the kernel probe. A fixed anchor needs a room query.
  For a directional teleport, set the recovery route to `Teleport`.
  The brain aims at the visible lip until transit. It uses the current
  position and the distance of the pending effect. A teleport behind
  a target does not take stick input.
  For a ride, `resolve_ride_motion` reads the mount from the character
  catalog. A drive can close a horizontal gap. A cruise supplies a
  direction and speed. A free flight can close a gap in any direction.
  The recovery probe still uses the authored reach for rides. It does
  not simulate the complete path of the mount.
- For a move that transfers control, publish the carrier's movement and
  exit options in `RecoveryControl`. Check the input after boarding, the
  exit and the landing. A vehicle can keep moving after the rider leaves.
- For an effect on an opponent, use the body's control clocks. A status
  that locks input contributes to `BodyCombat::hit_lock_timer`. Account
  for the age of the observation and the remaining protection before
  selecting an opening. Repeat with a second attacker in reach.

When a new mechanic needs another prediction, add it where the effect
or movement is defined. Exercise a second move or a synthetic kit with
a different binding. In a match, trace the selected move through the
press, playback and consequence.

## Current architecture

### The brain acts through normal perception and actor control

Higher difficulty may improve what the brain decides and how reliably it commits.
It may not bypass actor control, use privileged future state, ignore physical
constraints, or directly scale combat outcome merely to make a rung win.

The brain receives semantic resolved facts rather than reimplementing core body
rules from lower-level state wherever possible.

### Difficulty and player-facing gameplay difficulty are different systems

Brain difficulty/profile parameters may change:

- reaction delay;
- decision cadence/APM;
- commit probability;
- accuracy/noise;
- policy/scoring weights;
- planning breadth/depth where enabled.

`ambition_persistence`'s player-facing gameplay `Difficulty` may legitimately
change damage multipliers. Do not confuse that product setting with the no-cheat
rule for fighter AI profiles.

### Recovery uses the shared body capability

The level-6 recovery regression was an integration/decision bug, not evidence
that fighter AI needs a private navigation engine. Keep the reusable recovery
probe/`RecoveryLens` authority and integrate fighter decisions against it.

### Rollout/shadow simulation must call canonical rules

A shadow state may not guess a future maneuver when the real body resolves that
maneuver from cooldown/budget/grounding state.

The `Dodge` lesson is the durable rule: if a semantic verb can resolve to roll,
air-dodge, dash, etc., the shadow path should call the same resolver on
shadow-stepped state or decline to model it. Do not expose hidden inputs merely
so a second implementation can re-derive the rule.

## Evaluation-rig contract

A table is not evidence about the shipped fighter unless the run states the
inputs that define the fighter and scenario.

Every report must print/record:

- exact Git HEAD;
- fighter ladder/profile source path;
- fighter/roster identities and movesets;
- stage/fixture;
- paired/unpaired design;
- difficulty/rung;
- decision/scoring weights or source thereof;
- seed set/count;
- bout clock/time limit;
- relevant feature/profile toggles.

Defaults must appear in the output even when the caller did not pass them.

A parse/load failure for an explicitly requested shipped ladder must fail the
run rather than falling back to a different ladder.

## Regression methodology

### Trace before tuning

Do not tune rollout depth, heuristics, APM, reaction, accuracy or utility weights
until a trace identifies the responsible decision/path.

Required workflow:

```text
reproduce
-> trace decisions/options/facts
-> identify the decision seam
-> make one targeted change
-> run matched control + changed arm
-> re-run representative scenarios
```

### Use null controls

When you doubt a rig, run one fighter in both seats at one rung. Equal rungs do not make equal
fighters: without `--character` and `--opponent`, the two seats have different bodies.

```bash
cargo run --release -p ambition_demo_smash_app --bin smash_tool -- ladder-rig \
  --rungs 6,6 --paired --seeds 40 \
  --character smash_duelist_a --opponent smash_duelist_a \
  --ladder game/ambition_content/assets/data/fighter_brain_ladder.ron
```

`--paired` exchanges the noise streams of the two seats, and not the seats. So it does not
cancel a term that depends on the seat.

### The mirror-divergence probe

`--noise 0` zeroes `execution_noise`, the brain's only per-seat stream, so one
fighter against itself at one rung becomes two deterministic policies in a
mirror-symmetric world. Every divergence is a defect or an adjudicated tie,
visible in one bout at a named decision:

```bash
AMBITION_FIGHTER_TRACE=1 cargo run --release -p ambition_demo_smash_app \
  --bin smash_tool -- ladder-rig --rungs 6,6 --seeds 1 --seconds 54 \
  --character smash_george_booul --opponent smash_george_booul --noise 0
```

The trace emits one line per decision per seat. Reflect seat 1's `x` about the
stage centre, negate its `vx` and `emit_x`, and compare field by field; the
first mismatch is the defect. If a line cannot explain a mismatch, add the
missing field (for example, `facing`) before you guess.

Mirror drift is an event, not a rounding floor: the simulation snaps bodies to
surfaces, and the reflected positions agree exactly on almost every decision. Ask
what happened on the decision where they part. A fighter whose bout contains no
knockout never reaches the respawn road; do not read a clean mirror as evidence
about a kit when the population is missing.

### Mirror symmetry is a correctness property (Q49)

Ruling Q49 (2026-10-04, [maintainer decisions](../maintainer-decisions.md)): two CPUs with
mirrored starting states and one profile on a symmetric stage behave identically up to
reflection, until a modelled asymmetric fact breaks the symmetry. For the Emmy Noether case this
is required. Do not add random variation only so that CPUs look different. Each new asymmetric
tie-break needs a reason.

The tests are `the_decision_of_a_reflected_scene_is_the_reflected_decision` and
`the_shadow_of_a_reflected_scene_is_the_reflected_shadow`.

### Use a sample that can answer the question

- Each change sends every match down a different path. A gain over 12 matches vanished on 48
  fresh ones. Use at least 48 matches that were not used to tune, on every variant.
- Count stock losses from positions (`AMBITION_MATCH_REPORT_TRACE_TICKS=1`). The `KOs` column
  also counts a restart of the match, and misses a loss at 0%. Separate a self-loss (no hit in
  the 90 ticks before) from a knockout.
- A short clock with unresolved bouts measures pace and not strength.
- A static opponent does not measure reaction. A fighter with no kit does not measure the choice
  of a special. A stand-in may keep an incomplete kit (Q89), so label it as a control.
- Two copies of one brain can repeat a cycle exactly. Before you believe a `0%` row, seat another
  opponent (`AMBITION_GRID_FOE`).
- The `gap` column of the sweep is horizontal only. Read the trace for a near miss.
- An attack rate on the rig is a reading of `apm_cap`, which orders the rungs.

## Modeling rules for the option layer

Each rule comes from a defect. Check new code against it.

**What the brain knows**

- The brain learns from the accepted move. Its pending choice, its watch and its refusals are
  rollback state.
- A press that the body cannot act on is buffered, not spent. The latest decision replaces it. A
  press with no charge policy holds nothing.
- Foe and world views are delayed on purpose (`DelayedPerception`). A fighter sees its own whole
  `SelfView` live (Q167). Do not mix a live position with delayed grounded facts.
- Attack admission carries the foe forward over the delay and the time to connect. Scoring does
  not: the delay is the difficulty axis. If you widen the lead, state at which rung the
  prediction must be wrong.
- The brain dies where the game dies: `WorldView::death_line`, and not the box of the room. Off
  the stage is beside the room or below it, not above it.
- A body outside the room also perceives the solids inside it. A body flush with the side of the
  stage has no ground below.
- The offer and the trigger use one admission (`moveset::motion_refuses_moves`). The brain must
  not plan a move that the body will refuse.

**Where and when a move hits**

- One authority says where a move hits: `ambition_combat::authored_coverage`, from the same
  geometry as the strike.
- Startup is the first live hit, not the first Active window. A counter's stance hits nobody.
  Use `threat_live_at_s` for "when is this dangerous", and not `startup_s`.
- Refuse a poke that the foe closes through before it opens. For a foe that falls onto a grounded
  body, sample the arc through the whole strike.
- Read the bounds of the target in the frame of the attacker.
- A recovery special is an attack only when the foe is inside its region as it opens.
- A grab that catches has connected. An attack that misses needs a named cause: read live 2D
  geometry, and not two separate medians.
- A hazard carries its travel law (`ThreatTravel`). A new shape is a new variant, never a new
  scalar. A placed bomb reaches its own region.
- Recovery authority is a travel number. Do not read it as the reach of a hazard.

**How a choice is scored**

- A published number answers the question that its owner wrote. If a knob fails in the same way at
  both ends, ask what the number means.
- A fallback for an `Option` belongs to the law and not to the callers. `ambition_entity_catalog::launch`
  has the one launch law.
- Wear of a move is part of its price. A common factor can still reorder candidates if it
  multiplies only a part of each expression.
- The kill term is a threshold on damage, and the ladder scales it by rung.
- A landing is a commitment. A charge is not longer than the opening.
- A counter is priced by the swing that it meets. A move that also strikes is priced as a strike.
- Shield a swing that reaches, and not each swing. A spot dodge and a short hop are mix-ups within
  a small margin, drawn one time for each decision so that the random stream is a function of the
  tick count.
- Neutral keeps a distance of the kit's reach. Retreat to bait only a foe that stands and is not
  committed.
- A hold selects its throw from the damage and the nearest edge.
- A low score is not a reason to hold a press. Only the worst scores lose the exchange.

## Settled findings

- **The ladder (Q88).** The brain owns the knobs, and the content of a game owns the ladder. A room
  with no ladder uses `FighterBrainProfile::engine_default` at each level. A failed authored load is
  an error.
- **`read_weight` is deleted (Q90).** Do not keep a knob that no code reads.
- **Each rung is a real but small step.** Rollouts are off at each rung, and turning them on gave no
  measured gain. Improve their fidelity first.
- **Changes to attack choice moved the menu and not the stocks:** reach for shots, and a score floor
  for a press. Do not tune the press again until an instrument shows a choice that costs a stock.
- A match that states a fighter body (`MatchBody`) puts a momentum rider on the axis model.

### Level-6 recovery integration regression is closed

The fault was in the decision layer. The fighter uses the shared recovery capability, and no
private navigation.

## Recovery

### REC1 — Execute the recovery after the move starts

Built for a ride on a leased mount. The fighter waits for the reservation, steers the carrier to a
selected floor, releases, and lands. `the_admiral_cpu_regains_stage_support_after_a_ride` checks it.

- The selected floor travels with the accepted move, in rollback state. Without it, the fighter
  replans.
- Completion is the rider's own contact with support. The end of the move, the receipt of the
  summon and a reached flight point are not completion.
- Emit a flight target through the ordinary control. Do not replace the brain when it boards.
- Check the whole path from the observed pose to the first node, with the clearance of the mount
  and of the rider.
- Only the release policy can press a release edge while aboard. Read the native lease, and keep no
  second countdown.

### REC2 — Execute the policy the forecast evaluated

A forecast is evidence only for the input sequence that it searched. An endorsed route is pressed
with no execution jitter.

Open, and not selected: a fighter that starts a long aerial at the edge calls its recovery too
late. It costs about 0.04 stocks in a match. A check that refused such aerials cost more than it
saved. The next attempt needs several hundred matches for each variant.

### REC3 — Preserve live motion inputs and prepare only demanded queries

The recovery body uses the live movement controller of the subject, and a world is lowered only on
the first question. A solid that is open for this body is not ground for it. A cache across
decisions is not worth its key: the lowering is a small part of a decision.

Open, and not selected: the older `tick_smash` brain asks a sight ray if a shot can pass. A shot has
its own size and contact policy. Ask the projectile owner instead.

### Tactical intent experiment (deferred, not active BRAIN work)

The question: does one persistent intent (`Space`, a held range band, or
`Punish`, one armed move against an opening) make the CPU better to fight than
the reactive policy? The code is `intent.rs` behind the `tactics` flag, and
`whiff_drill` is its fixture. The intent constrains the scorer; it is not a
second decision system. `Recover` and `Defend` stay reactive and override it.

The gate did not pass. `Space` worked as defense at rung 9, but `Punish`
converted fewer openings than the reactive ranking. Jon paused the work
(2026-10-31), and `tactics` stays off in shipped profiles. If the work is
selected again, first trace whether `Punish` arms on the window, closes at the
speed it assumed, and is then stopped by admission, the decision cadence or the
press jitter. `scripts/measure/smash_punish_windows.py` says which openings a
rung can reach at all: at rung 5 only slow moves leave one. The gate compares
`tactics` off and on with the same seeds, fighters, stage and rung: a scripted
whiffer, a passive foe that must not cause a stall, and full matches. This is
deferred work in `../tracks.md` and is **not** part of the BRAIN acceptance.

## No-cheat acceptance

Brain difficulty/profile code must remain unable to:

- multiply damage directly;
- read privileged future state;
- teleport/skip physical execution;
- bypass actor-control budgets/cooldowns;
- change deterministic physics merely because the opponent difficulty is high.

Prefer structural API boundaries that make these operations unavailable over a
long list of tests that merely hopes nobody adds one.

## Brain policy stays outside combat ownership

The [target logical authorities](architecture.md#target-logical-authorities) treat combat-adjacent
brain code as decision policy over an authored capability menu. A scoring function
can consume combat/action facts without owning damage, capture or live actor
mutation. Do not absorb the fighter brain into a generic combat context to reduce
imports.
