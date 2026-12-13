# Unified movement kernel — remaining work

The frame-aware movement kernel, typed resolution seams, rollback
registration, surface-momentum operations and portal transit geometry
are implemented. Git history has the architecture and migration record.
Customer-gated items and dated receipts remain below. Independent scripted
pose ownership is built. The current travel review adds command lifetime
after a true ride end; it does not reopen pose-hold composition.

## Portal motion completion selected 2026-11-21

The [portal delivery plan](portal-parts-similarity-and-chirality.md) selects
P2/P3 for accepted root chronology, complete contact-frame velocity and exact
aperture-rim constraints. Static endpoint remapping does not complete a moving
exit's residual interval; the post-step snag AABB is not precise material.
The [moving-frame contract](portals-are-moving-frames.md) keeps separate
movement laws while making their accepted path and root changes coherent.

Preserve the kernel gateway, controller parity and private axis/momentum/crawler
state. A current-tick trajectory remains available to later contact readers;
reconciliation initializes the next step without erasing that trajectory.
Portal-free single-leg motion stays the cheap complete case. This is selected
engine work, not a reason to reopen settled movement tuning.

## Scale-relative behavior selected 2026-11-21

The maintainer wants the same ordinary movement and action timing at different
material scales. [Scale-relative gameplay](scale-relative-gameplay.md) owns
SR1–SR3: canonical controls and gravity response scale together, followed by
contact affordances and concrete action/relation consumers. The frame resolver
publishes world acceleration once; the kernel must not rescale the completed
frame or an already mapped carried vector. Navigation consumes the same
standing physical experiment. Preserve identity fast paths, canonical
parameters, dimensionless phase rules and the P2/P3 time/contact owners.

## Selectable environmental profiles (proposed 2026-11-27)

[ECP](environmental-collision-profiles.md) owns the ramp and body-profile
roadmap. Keep `MotionModel` as the locomotion owner and `BodyMaterial` as the
canonical material mapping. Select environment contacts, occupancy and
support configuration separately from player/AI authority. Preserve the
rectangular fast path; admit fixed ECB and paired-support pilots in the
native gateway. Extract shared geometry operations, not another whole-tick
mover. Publish accepted pose and support facts to navigation, combat and
rendering. Initial profiles do not require continuous gravity. Revalidate
selected portal and scale-relative work before migration; ECP is not a
queue selection.

## Continuous local gravity: a tentative capability gate

Static review at `00bf92c22142` finds a distinction between the frame
representation and ordinary walker behavior. `AccelerationFrame` admits
continuous directions, but `movement/integration.rs` chooses gravity-X
whenever `down.x != 0`, while `collision_semantics::gravity_axis` chooses
the dominant component. An off-axis direction can give opposite roles.
Changing that one condition would still leave cardinal response, repair
and some AABB feet/one-way assumptions.

[CV3](curved-surfaces-and-local-gravity.md#cv3--make-continuous-down-an-honest-walker-capability)
proposes a bounded adaptation inside the existing kernel: explicit leg
direction and role, exact material projections, coherent response and
admitted righting, with cardinal specializations retained. Existing
arbitrary-vector material casts are useful foundations. They do not prove
the complete controller. Start with a fixed tilted frame before a radial
field. Do not add a second whole-tick mover, rotate/copy the entire world,
or silently make all walkers adhesive.

The [decision aid](curved-surfaces-and-local-gravity.md) keeps ordinary
hill presentation, curve compilation, spatial attraction and attachment
separate. This is tentative and unselected; a human-only planetary proof
does not require general navigation or a field-composition framework.

## Remaining

### A crawler on a wall reports an unturned box (found 2026-11-11)

**Current-source qualification (2026-11-22):** this is a historical
failure receipt. `try_motion` now rights `Riding`/`Attached` material
toward the contact normal through `admit_body_righting` before committing
the candidate. The earlier claim that attachment never turns material is
not a description of that current path. Recheck the named witness before
treating the old failure as live. This static audit did not run it and does
not certify every crawler corner or body-footprint consumer.

`02cabae983` moved a body's turn into its material (`BodyMaterial`) and
removed the separate surface-upright state; `write_sweep_sample` now records
`half_extent()` (the material envelope) where it recorded the box turned to
the step's DOWN. A crawler that climbs a wall still only changes its DOWN:
its material stays the identity. So its step collides a box turned to the
wall, while `BodyKinematics::aabb`, the step record (`SweepSample::half`)
and the hazard gate that shares that half all report the unturned box.

Measured on `ow1_bob` (53.76 x 14.15) walking into a party exit wall in
`party_follower_hits_an_exit_wall_and_can_cross_after_the_policy_changes`
(red on `fc7ce4d3eb`; not bisected): he stops with his centre
at x 685.59, flush with the wall (692.67) for a turned half of 7.07, and
climbs it; the record says half (26.88, 7.07) with down (1, 0), 20 units
into the wall. The doc comment on `write_sweep_sample` still states the turned
box. The owner is the body-material work under PORTAL-SIMILARITY (PSIM):
either the crawler turns its material when it attaches, or the record turns
its half to the DOWN again.

### Block-to-chain crawl transfer (customer-gated)

A crawler attached to a block surface does not transfer directly onto an
overlapping chain surface (or the reverse) without detaching first.
`step_adhesive_crawler` (`movement/kernel.rs`) dispatches
`CrawlAttachment::Chain` into `crawl_chain` and returns, while `Block` falls
through to the riding path. Only the block road has a face-transition rule
(`wall_ahead`, then re-attach). The fix is one shared attachment-transfer rule,
without a second crawler controller.

No authored level places both a `SurfaceChain` and a crawler
(`npc_puppy_slug` and variants). `SurfaceChain` is placed only in the Sanic <!-- cite-ok: a character id in the catalog data, not a Rust item -->
levels. Do not build the rule speculatively: a rule nothing exercises cannot be
falsified.

How to re-check: count placements per **level**, not per file. Every world file
carries the `SurfaceChain` entity definition, so a file-level grep matches all of
them. `sandbox.ldtk` holds many levels. A crawler is placed through a generic
spawn entity with `npc_puppy_slug` in a field value, so read field values, not <!-- cite-ok: a character id in the catalog data, not a Rust item -->
only `__identifier`.

### Portal transit inside gravity zones (behavior test owed)

Transit resolves "down" per body (`ambition_portal2d/src/transit.rs` calls
`GravityCtx::dir_for` with the transiting body's box). It does not read `GravityField`,
which mirrors the primary body's frame. `ResolvedMotionFrame` is the per-body
answer for every other reader. `GravityField` is a presentation mirror that no
simulation reader takes.

`gravity_dir` reaches two decisions in `portal2d/src/placement.rs`
(`somersault_roll_for_convention`, `portal_facing_flips_for_convention`). Both
apply only under `MapConvention::Reflection`. The shipped default is
`PortalConvention::Rotation`; Reflection is selectable only from the dev portal
inspector. So the per-body repair is behavior-neutral in shipped play and is not
yet verified as a behavior fix.

Customer: `sandbox.ldtk:symmetry_room` places four `GravityZone`s and a portal
gun spawn, so a player can put a portal inside a zone. No room authors a portal
pair inside a zone.

Owed: a test where a non-primary body and the player are in different zones,
the non-primary body transits, and its orientation follows its own frame. Two
obstacles:

- The orient-to-gravity system also writes `ActorRoll` from the same per-body
  fact, so a body in a zone moves both. The test needs an observable only
  `wall_to_wall` can move, or must subtract the roll contribution.
- A pair of exactly opposed normals is degenerate: `portal_transit_roll`
  returns 0, so both branches agree. Use a pair with a non-zero transit roll,
  under Reflection.

A direct unit test of the wiring may be cheaper than an end-to-end assertion.

### Pose ownership under script, encounter and plant control (new customer)

**Completed 2026-10-12.** `PoseOwnedExternally` is a set of independently
owned bits (`PoseHold::{Ride, Conductor, Transit, Path}`), with native
claim/release helpers. It suppresses the body's own displacement operations
without declaring it out of play. The saddle, conductor, pipe and Snake
Plant withdraw only their bit; the marker disappears after the last one.
The rollback clone retains these facts (`mount.pose_owned_externally`).
Do not reintroduce a common boolean or a second gameplay integrator.

The Snake Plant releases `Path` when dead, out of its pot or no longer a
plant. It observes participants in its own live room and stores its own
`SnakePlantOut` continuation instead of inferring it from a corrected pose.
Receipts: `mary_o_it a_hold_is_its_holders` (three tests/five poisons) and
`mary_o_it rollback_restore` (the unearned hold disappears on restore; the
poison without registration retains it). These remain recorded native
results, not fresh executions in the capture audit. Two incompatible path
owners still need a concrete customer before selecting arbitration work.

### Scripted walk ownership after a ride ends

**Source review 2026-11-29 at `fd607443742c`; native acceptance owed.**
[TR1](scripted-travel-and-navigation-execution.md#tr1--retire-the-accepted-scripted-walk)
follows GNU-ton's mount walk through a true native dismount. The adapter
installs CommandedMove on the current mount. Dismount removes RidingOn
but leaves that command. The conductor's next missing MountView returns
before its normal stop, so the old mount retains script travel authority.
A later valid rider receives facing control only while the command remains.

Bind the issuer and exact target at command admission. Stop, replacement
and owner retirement act on that operation and preserve newer work.
The command owner consumes the relation's native end; the mount owner
must not delete unrelated commands. Preserve GNU-ton's retained inactive
association after defeat, which intentionally permits the finale and
reset. Requiring every observation to find an active saddle would break
that customer.

Use the existing identity, lifecycle and rollback boundaries, with
authority checked before an endpoint hidden by foreign-room replay is
treated as lost. Only active commands need maintenance. Keep the
no-command schedule gate, frame-aware steering and one native integration.
The local adapter must also see effective starts/stops within its
application cut; a pre-application absent query cannot cancel a queued start.

First acceptance uses the actual conductor, native dismount, a later rider
and rewind, with a replacement-command control and the existing finale
fixture. The shared native result can feed action replies when a script
asks to await it. Optional spacing, one-axis walking and routed travel
retain their different completion policies.

### Mounted launch and release already retain the native result

**Source/fixture review 2026-11-29 at `c903d99e8c2e`; no fresh native run.**
The mount road already distinguishes constrained motion from a lost hit
result. The kernel classifies a pending external launch while pose is held:
it absorbs a non-tumbling launch and retains a tumbling launch's travel.
The body clocks and attacks continue. Saddle placement can set current
velocity to zero without consuming the retained launch.

The shark's authored `smash.riding` policy reads the native tumble result
in `TECHNIQUE_EXECUTION` / `CombatSet::ContentSpecials`, then requests a
native dismount. REL2's Settle drain accepts one end and releases only the
Ride claim. The first free body step consumes the retained travel. An
independent pose holder can correctly delay that free step further. This
states the shark's hit-release policy, not a rule that every authored ride
must end on a tumbling hit.

The [native ride suite](../../../game/ambition_app/tests/smash_ride.rs)
includes `a_flinch_leaves_the_admiral_aboard_and_a_launch_takes_him_off`
and `a_mounted_launch_carries_the_same_travel_as_an_unmounted_one`.
The latter uses the same strike, body and damage, then compares velocity
within 1% on the first free step. Preserve that discriminating assertion,
as well as clock progression, A1 saddle maps and admitted footprint writes.
The kernel's weak/strong unit fixture supports the same distinction.

The new [REL7 rearm case](relationship-endpoints-and-transitions.md#rel7--rearm-only-the-accepted-saddle-grant)
can give a refused rider a Ride pose hold. Fix the accepted grant at the
mount owner; replacing the movement kernel would not correct that fact.
Capture below has a different hit-release policy and still needs its own
motion projection. Keep the current native launch storage and ordinary
free-body path; this audit establishes no performance change.

**Reconciliation at `fd607443742c`:** `b9cc6cbd` adds landing-class
resource refresh for `SurfaceMomentum` and `AdhesiveCrawler`. Keep that
newer support refresh and its recovery receipts in the queue. The change
does not alter the constrained-launch branch reviewed here; the capture
held-step and mount rearm witnesses remain open.

### Capture owns displacement during the held-body step

**REL6 landed 2026-12-01** ([receipt](relationship-endpoints-and-transitions.md#rel6--project-capture-motion-ownership-without-changing-hit-policy)): capture claims `PoseHold::Capture`, and the current hit cuts release it before any held step meets a staged launch. The review below is kept for its constraints.

**Source review 2026-11-29 at `c903d99e8c2e`.**
[Capture's native lifecycle](relationship-endpoints-and-transitions.md#capture-admission-motion-and-release-review)
already owns the captive's final pose through
[`BodyPoseAdmission::constrain`](../../../crates/ambition_combat/src/capture/systems.rs).
It claims `ControlHold::Relationship`, but never `PoseOwnedExternally`.
Actor and home-body integrators derive the body-step flag from that marker,
so capture alone does not reach the existing maneuver gate. Blanking current
verbs does not remove a still-live buffered press.

**Source-derived witness.** Use the supported native airborne `BodyHold`
seize, an airborne captor, and an airborne victim with dodge enabled and
dash disabled. Its air dodge is spent, active dodge/endlag is over, and a
recent refused second dodge leaves `buffer_burst` live. Acquisition refills
`air_dodge_spent` but does not claim pose ownership. On the next held step,
[`update_body_control_in_frame`](../../../crates/ambition_platformer2d_core/src/movement/mod.rs)
therefore still calls `apply_dodge`. The old press can spend the new budget
and emit `MovementOp::AirDodge` despite neutral input. The later hold pin
cannot undo that budget spend or emitted operation. The branch model does
not execute the Bevy schedule, dodge physics or a portal crossing.

**Implementation boundary.** Add capture's own claim to the existing pose
vocabulary on accepted acquisition, and withdraw only that claim on every
accepted end: throw, explicit release, escape, interruption, endpoint loss,
separated transfer, anchor loss and pose refusal. Coordinate deferred claim
settlement with [REL5](relationship-endpoints-and-transitions.md#rel5--settle-capture-endings-once-at-their-native-cut).
Use the existing presence read in both integrators. Do not teach the kernel
to inspect `CapturedBy`, create an executable owner registry, erase buffers,
freeze body time or mark the captive out of play. Buffers expire on their
normal clock; an unexpired one can become spendable after release.

Keep the existing constraint's admitted material/pose, sweep and contact
baseline, box mirror, named-anchor map and airborne release semantics.
Externally owned pose does not mean skipping all body processing: combat,
clocks and the selected launch disposition still have work to do. Empty
capture paths and unconstrained body steps keep their current branches.

**Do not import the saddle's launch policy by adding a bit.**
[`step_admitted_motion`](../../../crates/ambition_platformer2d_core/src/movement/kernel.rs)
currently defers external launch travel while pose is owned, then discards a
non-tumbling launch as absorbed. That serves a rider whose weak hit does not
end the saddle. Capture releases on `BodyCombat::is_knocked`, which includes
non-tumbling hitstun/recoil. Applying the same absorption rule could consume
the launch that a capture release should retain.

Separate permission to perform one's own displacement from the native
owner's decision to absorb or release an involuntary launch. Use the smallest
existing seam: settle an already accepted release before launch consumption,
or pass its passive retain/absorb disposition into the existing pending-launch
road when timing requires it. Trace both before-integration and later-combat
hit cuts. Retain `PendingLaunch` as the one staged travel fact; do not add a
second velocity cache. Mount weak-hit absorption and capture hit-break remain
distinct policies. A later ordinary release must not replay an old absorbed
hit, and an accepted capture-breaking hit must not lose its travel.

**Native acceptance.** Extend the real capture/held-body fixture with the
prebuffered airborne case. Assert no budget spend or maneuver operation while
held, normal clock advancement, release with an unexpired buffer, expired/no
buffer controls and preservation of an independent pose claim. Exercise the
supported actor and home-body module paths, without assuming fighter-grab
eligibility is identical. Include weak and strong hit release at the actual
receiver cuts, one landing after release, pose refusal at the last accepted
pose, and rewind across grant/hold/end. Compare the next accepted motion and
launch state, not only the pose after pinning. Reuse the existing direct,
ordinary unheld and mount controls; no runtime saving is measured here.

### Grounded attack momentum (GROUNDED-ATTACK-MOMENTUM, Q169)

**Measured 2026-11-10, the robot (axis law) in the shipped Ambition game.**
Probe: `grounded_attack_momentum` (removed in the 2026-12-04 test rationalization, `docs/planning/test-suite-rationalization.md`),
`probe_what_a_grounded_attack_does_to_a_running_body` (ignored). The robot
runs right in `central_hub_complex` for 45 frames (270 px/s, on the ground).
It then presses attack on one frame (`blade_rise`, which plays for 29
frames), with the stick as each row says, and is followed for 90 frames.

| Case | Speed at the press | Travel during the move | Travel in 90 frames | Speed after the press, every 6 frames |
|---|---|---|---|---|
| No attack, hands off (the brake) | 270 | – | 0.9 px | 57, 0, 0, … |
| Attack, hands off | 270 | 0.9 px | 0.9 px | 57, 0, 0, … |
| Attack, stick forward | 270 | 130.5 px | 405 px | 270 throughout |
| Attack, stick back | 270 | −98.2 px | −373 px | 183, −162, −270, … |
| No attack, stick forward (the run goes on) | 270 | – | 405 px | 270 throughout |

- **The move takes the stick.** With the stick held, the body walks through
  the swing at full run speed, forward or back. That is the authored intent
  (`player_robot.ron`: "a swing does not root it", the knight of Hollow
  Knight, Jon 2026-10-12).
- **It keeps no speed of its own.** Hands off, an attack brakes exactly as
  standing still does: 270 to 0 in under a pixel. The move adds no
  displacement.
- **Ledge carry follows from the two above.** Hands off, the body stops at
  once, so a grounded attack cannot carry it off a ledge. With the stick held,
  it walks off a ledge as a run would. The probe's "left the ground" flag also
  fires in the no-attack run, so the hall's floor sets it, not the move; a
  controlled-ledge witness is still owed.

**Recommendation for the robot:** no change. The measured behaviour is the
authored one, and the axis law's instant brake already rules out a slide.

**Measured 2026-11-11, the Smash fighters (the responsive axis law at
Ultimate's traction).** Instrument: `fighter_motion` (`ambition_app_tools`),
its run-attack rows: a full run (315 px/s) on the Smash stage, then Attack
with the stick let go on the press, and again with the stick held; read off
the body. Run with `demo` (the demo shell; this machine's app host waits for
entry music it does not have).

| Fighter | Case | Move | Length | Travel during the move | Slide to rest / speed at its end |
|---|---|---|---|---|---|
| any | no attack, let go (the brake) | – | – | – | 42.5 px (1050 px/s², Mario's 0.102 u/f² is 0.0972 here) |
| `smash_george_booul` | Attack, run let go | `jab` | 15 f | 42.1 px | 42.5 px to rest |
| `smash_george_booul` | Attack, run held | `george_booul_dash_attack` | 30 f | 115.6 px | 43 px/s at its end |
| `smash_duelist_a` | Attack, run let go | `jab` | 15 f | 42.1 px | 42.5 px to rest |
| `smash_duelist_a` | Attack, run held | `jab` | 15 f | 46.7 px | 58 px/s at its end |

- **A move does not take the stick.** Unlike the robot, a Smash jab held
  forward travels about what it does let go (46.7 against 42.1 px): the run
  brakes under it.
- **It keeps the run's speed and brakes at traction.** Let go, an attack
  out of a run slides exactly the stop slide, 42.5 px: the move adds and
  removes nothing.
- **A dash attack carries the run.** Stick held, the run is still a run on
  the press tick (`BodyMotionFacts::running`), so the press is the running
  attack; its authored forward impulse (`authoring::dash_attack`, 260 px/s at
  the swing) keeps it moving: 115.6 px in 30 frames. Let go on the press
  tick, the body is no longer running, so the press is a jab.
- The stand-in duelists bind no `attack_dash` (an incomplete kit by Q89),
  so a running press is their jab.

**Recommendation for Smash:** no change: this is Ultimate's model (traction
under a grounded move, the dash attack as the move that carries a run). A
dash cancel and a ledge are not measured.

**Measured 2026-11-19, Sanic's roll (the surface-momentum law)** in the
demo's Act 1 (`build_demo_app`, scripted controls, a temporary probe deleted
after). His live `MomentumParams`: ground_accel 900, brake 1800, friction
400, top_speed 1200, jump_speed 700 (px/s, px/s²). Sanic has no crouch-roll
at speed and no grounded attack: his only roll is the spin dash (crouch, rev
with Attack, release; `ball_dash.rs`).

| Case | Measured |
|---|---|
| Crouched at speed on a flat stretch | 1314 to 1147 px/s in 25 frames: 400 px/s², the law's hands-off `friction`. A crouch neither brakes nor balls him. |
| Spin dash, 3 revs, hands off | Launch 1241 px/s (0.4 a rev, less 0.55/s decay while crouched, times `launch_speed` 1600). The ball rolls 3109 px over 269 frames on the act's hills and unballs at `exit_speed` (90 px/s). |
| Spin dash, stick forward | Speeds up to 1350 px/s (top speed, plus slopes): the roll takes the stick. |
| Spin dash, stick back | Brakes at `brake` and reverses; this run rolled off the act's west end, airborne (a roll carries its speed off a ledge). |
| One rev | Below `min_launch_charge` after the decay: no launch, he stands. |
| Jump out of the roll (Sanic's dash cancel), on a rise at 915 px/s | Keeps the surface speed and adds `jump_speed` along the surface normal (915, -412 to 628, -1013), and stays a ball to the landing. |

- **The roll is the run's law in a ball's box.** `Rolling` changes only the
  body box (`tick_rolling`); friction, braking and the stick are the run's.
  Classic Sonic's roll differs on both: half the friction, and the stick
  can only slow it, never speed it up.
- **Recommendation for Sanic:** if the roll should be a commitment (the
  momentum this row asks about), give it its own rule as data on the
  `spin_dash` row: a friction factor while `Rolling`, and input that only
  brakes. Ruled (a) on 2026-11-26 (Q181): a committed classic roll,
  distinct from the run; the work is queue SANIC-ROLL.
- **The frozen ball (2026-11-11) does not reproduce on main.** The old
  route now meets a badnik first. 14 spin dashes from seven start points,
  with the stick held or let go after, never rode at speed without moving.

**Measured 2026-11-19, a Smash dash cancelled and a move at the stage's
edge** (`fighter_motion demo`, its `dash_cancels` and `ledge_attacks` rows;
George and the stand-in duelist give the same numbers except their moves):

| Case | Measured |
|---|---|
| Dash jump (3 ticks into the initial dash at 345 px/s) | 308 px/s five ticks up: the jump keeps the dash's speed (Ultimate's dash jump). |
| Dash shield, stick let go | **Was a defect, fixed:** the guard went up and the body slid on at 345 px/s off the stage. A raised guard brakes only speed the body made itself (not a launch), bounded by `max_run_speed` (315), and the dash is faster. The bound now includes `initial_dash_speed`; the dash shield stops in 30 ticks, 82 px. |
| Jab pressed 20 px before the edge, stick let go | Slides off the stage (leaves the ground at its 11th frame). |
| Dash attack 20 or 60 px before the edge, stick held | Carried off the stage (9th and 15th frames). |
| Jab 60 px before the edge, stick held | Stops on the stage (550 of 560). |

- **A grounded move did not stop at a ledge; fixed 2026-11-19.** Teetering
  is a pose fact only (`teetering_at_edge`: "nothing here refuses it"). After
  Melee a grounded action slides off an edge only where a move is made to
  (Ultimate's cliff stop; ssbwiki "Ledge-canceling": in later games it "can
  only be performed with specific actions and moves"). Now
  `MoveGates::stops_at_ledge` (default `false`) is set on the Smash
  posture's grounded moves (`smash_repertoire.rs`) and on every authored
  grounded move that roots steering (328 gates in 25 movesets). While such a
  move plays, `InputState::holds_floor_edge` makes the side sweep cut the
  step where the floor under the body's middle ends
  (`collision::floor_held_step`) and spends the speed off the edge.
  Re-measured: the jab 20 px from the edge stops at x 559.5 of 560, on the
  ground, stick off or held; every other row of the demo is unchanged. The
  robot's campaign attack does not root and keeps walking off with the stick
  held, its authored Hollow Knight model.

**Found while measuring Sanic (2026-11-11, not fixed): a ball frozen at
speed.** In the demo's act, after 150 frames of running right from the
start (1314 px/s at x 2265), a spin dash (crouch, three revs, release)
launches the ball at 1517 px/s. At x 2919.3 it stops for good: `Riding`
chain 0 at s 9699.5 with `v_t` 1470.67 that friction never touches, because
every tick's movement step is refused (`BodyFrameOutput::events.motion_refusal`
is `Refusal { path: [], link: None, reason: WorkLimit }`), and a refused step
commits nothing. No control hold, no room pace, no component change. The
`WorkLimit` sites are the frame-threading and material-cast admission
(`frame/thread.rs`, `frame/crossing.rs`, `frame/material_cast/*`), the
portal owner's code, so it is left for that owner. Probe to rebuild it: a
`sanic_it` test on `build_demo_app()` driving `drive_control_frame` with the
inputs above. Measured on the same run: a crouch held at speed neither
brakes nor balls Sanic (identical to letting go: he coasts from 1314 px/s,
losing about 400 px/s per second). The act is not flat, so these are not
clean momentum numbers.

Compare them with Hollow Knight's Dash Slash before changing either.

## Re-measuring these gates

The `.ldtk` worlds are versioned in the `game/ambition_map_assets` submodule, so
a count over them is a repository fact another machine can check. See
[`../../recipes/re-measuring-a-planning-claim.md`](../../recipes/re-measuring-a-planning-claim.md).

## LEDGE-REACH — reported excessive acquisition

**Open, maintainer playtest 2026-12-13.** Ledge grab catches ledges from too far
away. Reproduce with the intended ability mask and actual body dimensions.
Inspect `crates/ambition_platformer2d_core/src/ledge_grab.rs` and its contact
queries before changing tolerances. Measure approach gaps, side/vertical reach,
body scale and gravity frame. Separate hand/reach geometry from visual snap.
Use the common movement and collision path for human and autonomous controllers.
Acceptance: normal near-edge grabs remain reliable, distant grabs fail, no
through-wall acquisition, and scaled/rotated/portal cases retain their contracts.
Add boundary regression tests and playtest natural jumps. Exact threshold and
root cause remain open; not a prerequisite for the reunion fix.
