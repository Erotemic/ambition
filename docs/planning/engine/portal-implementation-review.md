# Portal implementation review

**State:** source review and proposed followthrough, 2026-11-29.
**Engine source:** `c903d99e8c2e3be689d4225fe466911cf995afa7`.
Later checkout commits changed documentation only.
The [portal delivery plan](portal-parts-similarity-and-chirality.md) remains
the owner; [PORTAL-SIMILARITY](../queue.md#portal-similarity--canonical-parts-and-scaled-mirror-portals)
remains the execution lane. R1–R7 refine its existing packets.

This review read source, test source and earlier receipts. Small Python
fixtures evaluated selected equations and control-flow examples. They did
not execute Rust, the native schedule, a game, replay or GPU work. Numerical
examples below are source-derived arithmetic, not measured gameplay results.
Each correction still needs its stated native acceptance. No new performance
baseline or speedup is claimed.

## Assessment and progress

The main physical model is in place: canonical material, finite aperture
parts, composed similarities, kernel-owned root crossings and common transfer
operations. The next useful changes complete the result passed between these
owners. Several consumers still reconstruct an operation from its final pose,
an envelope, a shared-clock rate, an endpoint entity or the latest event.

| Boundary | Landed result to preserve | Remaining limit in this review |
| --- | --- | --- |
| Pair edits and replay | P1 scoped reset/recast, released-pair cooldown cleanup, unoccupied transfer between retained live rooms, held-slot outcomes; T3 room-scoped portal publication | Retirement after endpoints disappear and late fizzle cleanup, R5 |
| Root motion | M1 step identity/aperture snapshots; M2 kernel crossings and remaining-window continuation; generic transit no longer moves the root | Refused suffix ownership, rate conversion and early history readers, R1–R3 |
| Free movers | Item/projectile force kicks split at crossings; settled-item carry stays with its owner | Same rate boundary and the item recipient's departure-leg history, R2/R3 |
| Contact and support | Physical contact facts, M3 moving response, P3 canonical rims and deletion of the AABB snag writer; SUP1 cut/deforming support cases | Canonical compression and exact host-obstruction evidence, R4 |
| Query cost | Conservative full-turn/repeated-link candidates, prepared projectile leg reuse, cached aperture preparation and ordinary fast paths | Demand at the C5 caller; no new general cell cache |
| Views | V1 independent eyes in one room, V2 rolled clipping, V3 sampled moving openings, V4 fresh-window fallback/target lifetime, V5 card windows | One selected chart sample and a demand set independent of old rigs, R6/R7 |

Receipts and their recorded witnesses remain in the
[motion](portals-are-moving-frames.md),
[pair](portal-pair-identity-and-aperture.md),
[crush](crushing-and-obstruction-response.md) and
[presentation](portals-one-transit-for-every-mover.md) owners.
The completed V1–V5 list does not complete every older PV1–PV4 contract.
The two lists have different scopes.

## R1 — commit a complete motion attempt

**Owner:** P2/M2, core movement kernel.

The ordinary step prepares a `BodyClusterScratch` and commits only after
admission. The recursive crossing path calls `try_motion_once` on the actual
clusters for its prefix, then writes the root transfer. Its next recursive
call can return a refusal with `?`. This drops the prefix's local events while
leaving its body/model writes in place. `admit_motion` then narrows links and
retries with the original full context and duration from that changed state.
If no retry works, it halts at the changed position without the prefix history.
See [kernel admission](../../../crates/ambition_platformer2d_core/src/movement/kernel.rs)
and [crossing continuation](../../../crates/ambition_platformer2d_core/src/movement/kernel/continuation.rs).

A finite fixture separates the first probe from the refused suffix. Use an
axis body of half-width 0.1, no solids, unbacked mouths, no force or drag on
carried run, velocity/carried run 60 and `dt = 1/60`. Under Rotation, pair A
maps x0 to x100 at unit scale with an identity linear map. The root starts at x−0.5
and crosses halfway through the tick. The first probe reaches x100.5 through
A. Ordinary exit assistance of 220 lets the subsequent half-tick reach
x101.8333. Place pair B at x101.5 with scale 2 and the supported explicit
`max_scale_exponent = 0` budget. B is absent from the first probe's extent,
but the assisted suffix reaches its refused scale. The current recovery
flow can spend a full tick again from A's exit; the scalar endpoint prediction
is x103.6667 and A's event has been discarded. This native fixture remains
to be run; the arithmetic alone does not certify partition or runtime output.

Give the complete attempted continuation one owned checkpoint. Reuse the
existing scratch and accepted events, and commit body, model/private state,
final sweep and history together. If recovery intentionally retains an
accepted prefix, expose that result and retry only its remaining interval.
Either policy can be coherent; partial writes plus a full-duration retry
cannot represent the accepted operation. The staged loose-item `Flight` in
[item motion](../../../crates/ambition_held_items/src/motion.rs) is an existing
example of preparation before publication, not a reason to merge integrators.

**Remove:** a failed continuation returning to full-window recovery with an
unreported committed prefix. Keep the ordinary one-leg path and narrowed
closed/straddled recovery.

**Landed 2026-11-29 (restore policy).** The outermost crossing of a step
takes one checkpoint (body clusters, model, travel record) when it finds the
crossing, never on a step that crosses nothing. A refusal anywhere in the
prefix, transfer or suffix restores it before the refusal returns, so the
narrowed retry spends the whole window from the state the step began in. A
temporary probe (not kept) ran the fixture's shape in core: an axis body of
size 0.2 at 60 px/s crossing a floor mouth halfway, exit assistance 220,
pair B at scale 2 just beyond the first probe's reach, `max_scale_exponent =
0`. Without the checkpoint the body ended past B's plane at A's exit,
(600, 303.98) at 238.75 px/s, with no chart change reported; with it, the
retry ran once from the start, (100, 301.13), with the ScaleLimit refusal
reported. Keeping an accepted prefix and retrying only its remainder is the
other coherent policy; nothing needs it yet.

**Accept:** extend the existing kernel chart-change fixture with admitted A
and refused B. Check body/model, a retained maneuver timer, accepted windows,
refusal and crossing events, then their real transit publication. Include B
absent or admitted and an ordinary noncrossing control. Do not encode the
predicted faulty endpoint as the new contract.

## R2 — convert frame rates at the mover clock boundary

**Owner:** P2/P3, existing root-transfer and contact-velocity operations.

[Hosted portal motion](../../../crates/ambition_platformer2d_runtime/src/portal_world/hosts.rs)
publishes aperture velocity/spin per shared simulation second, with recorded
per-tick motion. Body, item and projectile motion can spend a different
effective duration through room pace and, for bodies, action/dilation policy.
[RootTransfer::through](../../../crates/ambition_platformer2d_core/src/frame/crossing.rs)
combines their stored native velocity with those aperture rates without a
duration input. The already-fixed `MaterialCollider::velocity_in_root`
derives point travel on the caller's duration; preserve that M3 correction.

For an aligned map, let native time advance at rate `a` per shared second.
If `v` is stored per native second and the exit's point rate is `u` per shared
second, the added native rate is `u / a`, for positive `a`. The current root
expression adds `u`. A body at 600 native px/s and an exit moving at 120
native px/s agree at pace 1: 720. At pace 1/2 the aperture publishes 60 shared
px/s, and the current expression gives 660 instead of 720. For a halfway
crossing from an exit initially at x100, shared tick `T = 1/60`, zero
acceleration/drag and no active assistance, the scalar final positions are
103.25 and 103.5 respectively.
These are evaluated equations, not native timing or gameplay measurements.

The same missing input reaches two contact consumers:

- [Loose-item impact](../../../crates/ambition_held_items/src/motion.rs)
  passes `leg.sample.vel` to `ContactVelocityFrame::to_physical` and publishes
  `ItemStruckBody.impact_speed`.
- [Projectile interception](../../../crates/ambition_projectile_combat/src/intercept.rs)
  maps stored velocity into the physical chart, reflects it and maps it back,
  using the frame built by the
  [projectile caller](../../../crates/ambition_projectile_combat/src/systems.rs).

The [contact payload](../../../crates/ambition_platformer2d_core/src/frame/material_cast/payload.rs)
also includes source-turn motion with its own duration. Do not multiply the
whole final drift by a clock ratio: that can convert an already-native term
twice. Supply the mover's interval/duration to the existing operation. Derive
surface point rates from recorded travel or convert each contribution into
one declared comparison clock and convert the result back. A suffix uses its
share of whole-tick travel. Keep assistance in canonical body/native-speed
units, midpoint integration and the owner's zero-duration policy. A frozen
clock has no inverse rate conversion; epsilon division is not that policy.

**Remove:** mixing native stored rates and unconverted shared aperture rates
at these three consumers. Static/identity paths need no extra geometry work.

**Accept:** a translating exit at pace 1 and 1/2 through the kernel and one
free mover, with final rate and remaining displacement. Exercise an actual
impact/reflection consumer and a source-turn control. Use two live rooms or
an explicit native-duration fixture: ordinary single-room slowdown can be
carried by the shared clock itself and would hide this seam.

**Landed 2026-11-29 (operation level).** A mover's clock is
`ClockRate` (native seconds per shared second) on its `StepSpan`; a
material cast's scene keeps it. `RootTransfer::through` puts both aperture
frames' velocity and spin on it before the relative map and the exit
assistance, and the contact payload reads link rates on it beside the
source turn, which its caller already gives in native seconds. A frozen
clock reads only still apertures; a moving one is refused, as
`MaterialCollider::velocity_in_root` refuses a moving surface over no time.
Actor bodies set `room pace × action share`; loose items and projectiles
set their room pace, which is the factor their own `dt` spends. A temporary
probe (not kept) evaluated the stated case: a static entry, an exit at 120
shared px/s on the shared clock and at 60 on clock ½ both gave 480 px/s
out against 600 in; the unconverted expression gave 540. A payload probe
read the exit spin at twice its published rate on clock ½.

**Run 2026-11-30 (two live rooms).** A temporary app probe (not kept) opened a
second live room beside `portal_lab`, held the lab's `RoomPace` at ½ and sent
a shot (free mover) and then the player (kernel) through the lab's moving
pair. The exit moved at 120 shared px/s against 240 at pace 1. The shot's
mapped velocity was 1440, the same native result as at pace 1, where the
unconverted shared expression gives 1320. The player's was (224.4, 13.7),
where the shared expression gives (104.4, 13.7). Both equal the clock-½
recompute from the transfer's own apertures.

**Run 2026-11-30 (impact consumer).** A temporary probe (not kept) threw a
coconut at 600 into the lab's moving pair, with the player just past the
exit. At pace 1 it struck the player on its far side at 840.3: its own 600
plus the exit's native 240, so the item's contact reads the moving exit's
drift. At pace ½ the lab's oscillating exit was in another phase of its motion
after the same warm-up, and the throw did not reach the player, so the pace-½
impact is still unmeasured; aligning the phase needs its own fixture. (A
loose item spawned with no room stamp while two rooms are live is in no room
and finds no portal: stamp it, as real spawns are.)

**Run 2026-11-30 (pace-½ impact, phase-aligned).** The same temporary probe
(not kept) warmed the lab for `30 / pace` frames, so the exit stood at the
same phase at both paces (x 1616 and 1618). It threw a room-stamped coconut
from `10 × pace` px before the entry, so it crossed on the first step at both
paces, during the frame the exit moved (4 and 2 shared px). At pace 1 it
struck the player at 840.32, and at pace ½ at 840.08: its own 600 plus the
exit's native 240. The shared, unconverted drift would give 720. An earlier
variant crossed one frame later at pace ½, while the exit stood still at its
turnaround, and read 600.45, which is also correct for a still exit. R2's
impact consumer is measured.

## R3 — expose accepted history before its first reader

**Owner:** P2/M1 and the existing held-item contact adapter.

M2 moved root crossings into `WorldPrep::Integrate`. Their prefix samples now
exist in `BodyFrameOutput.events.chart_changes` before item physics. The item
recipient query still supplies `None` for crossed history because the old
schedule crossed bodies only in the later generic transit phase.

| Current cut | Data available or read |
| --- | --- |
| WorldPrep integration | Kernel changes root and records prefix events; adapter stamps frame output and final sweep |
| CoreHeldItems physics | Recipient reads final body/sweep and omits prefixes |
| PortalSet::Transit | Clears old `CrossedTravel`, then publishes this tick's kernel history |
| Later combat | Can consume that published history |

Source: [body integration](../../../crates/ambition_platformer2d_actor/src/body/actors/update.rs),
[item motion](../../../crates/ambition_held_items/src/motion.rs),
[portal schedule](../../../crates/ambition_platformer2d_runtime/src/portal_schedule.rs),
[history publication](../../../crates/ambition_portal2d/src/transit.rs) and
[hurt-volume reader](../../../crates/ambition_combat/src/components/features.rs).

A target goes x−10→x0 before crossing at tick fraction 0.5. A loose item at
x−6 goes y−5→y20. Their point paths meet at fraction 0.2, outside the item's
initial-overlap exclusion. By item physics, the target's only supplied sweep
is its remote arrival leg. The arithmetic locates a missing candidate interval;
the native swept-volume hit still needs its acceptance witness.

Expose the accepted path at motion commit, with its current `BodyStepStamp`.
Reuse frame output or publish the existing compact history earlier. The later
portal phase can consume it for latches, input and cues. Passing today's
`CrossedTravel` unchanged is unsafe: it can still hold the previous tick's
record before the later clear. R1 makes the exposed path an accepted result.

**Remove:** the schedule-based omission of current target prefixes. Keep a
direct final sample for noncrossing bodies and explicit relocation gaps.

**Accept:** real kernel integration followed by real item physics before
Transit must detect a departure-leg hit and retain arrival-leg hits. A later
skipped/noncrossing step must not replay the old prefix. Keep the intentional
release-inside-holder exclusion. A helper given manual history after Transit
does not establish this producer/consumer cut.

**Landed 2026-11-30 (consumer side).** Item physics now reads a recipient's
crossing legs where the kernel left them, in its `BodyFrameOutput`, before
Transit drains them: each `ChartChange.before`, the same legs Transit later
publishes as `CrossedTravel`. Only an output stamped with the current
`SimTick` counts, so a skipped step never replays an older prefix; the
intentional `toi == 0` holder exclusion is unchanged. A temporary probe (not
kept) ran real item physics against a target whose stamped departure leg met
the item's path while its arrival was 400 px away: struck with this tick's
stamp, missed with last tick's stamp and with no output (the old reading).
The output was hand-built, so the full kernel-then-items app run named in
Accept is still to do.

**Run 2026-11-30 (app).** A temporary app probe (not kept) in `portal_lab`
started the player 40 px in front of a wall entry, moving into it at 3000
px/s, and swept a coconut along the entry's face 20 px out in the same tick.
The kernel carried the player through (it ended 540 px away, at the exit), and
the item step struck it on its departure leg in that tick. The next tick did
not strike again. The control, the same sweep 300 px out, was not struck.

## R4 — carry exact obstruction evidence through response

**Owner:** C4/C5 in [crushing and obstruction](crushing-and-obstruction-response.md),
with P3's canonical material/query authority. These are bounded continuations
of the landed pairwise host/crush work.

### Canonical compression must produce physical relief

[Obstruction response](../../../crates/ambition_platformer2d_runtime/src/obstructions.rs)
uses the world conflict axis as an index into `canonical_size`, divides only
by material scale, and credits the computed shrink as relief. A canonical
20×40 body turned 90 degrees has physical dimensions 40×20. A world-Y pinch
of 10 changes canonical size to 20×30 and physical dimensions to 30×20.
Actual Y relief is zero; credited relief is 10, which skips the residual
failure response. The `Vertical` filter also tests world Y although its
policy says the body's own up.

Retain the constraint chart and the material direction that a response can
change. Measure the proposed shape's actual relief and send the remainder
to the existing failure policy. Keep canonical rest size and `Squash`.
For oblique material, state what the current box-plus-similarity shape can
represent; do not credit an unsupported deformation. Recovery/ejection must
use admitted pose/shape changes when migrated. Pose preparation alone does
not prove clearance against solids.

**Landed 2026-11-30.** The response maps each canonical axis through the
body's material map and credits `|column[world axis]| × shrink`, the
physical relief that axis's squash opens; it squashes the canonical axis with
the largest gain (only canonical Y under `Vertical`) and sends the remainder
to the failure policy. Recovery grows about the centre by the same columns.
An oblique body is credited only its box relief. A temporary probe (not
kept) pinched a quarter-turned 24×48 body by 10 along world Y: under `Crush`
its canonical width went 24→14 and its world height 24→14; under `Vertical`
nothing squashed and the full 10 reached its damage. Recovery/ejection still
probe poses against solids directly rather than through admitted changes.

**Run 2026-11-30 (reflected, scaled and oblique controls).** A temporary
probe (not kept) pinched a 24×48 compressible body (`Crush`, `min_scale` 0.5,
damage 1/px) along world Y. Under a pinch of 10, the identity, reflected
(parity −1), ×2-scaled and 45°-turned bodies each opened exactly 10 of world
height and took no damage (canonical heights 38, 38, 43 and 33.86). Under 40,
the squash stopped at its limit and the rest reached damage: identity and
reflected 24 + 16, the 45° body its box relief 16.97 + 24 (the refusal case),
and the ×2 body absorbed all 40.

### An envelope must not decide exact host obstruction

[Carried obstruction publication](../../../crates/ambition_platformer2d_runtime/src/portal_world/carried.rs)
clips `body.aabb()` against an infinite mouth plane, maps the polygon,
collapses it to an AABB and insets it by 0.05.
[Host admission](../../../crates/ambition_platformer2d_world/src/platforms/obstruction.rs)
treats that AABB as occupied material. No material-turn guard limits this
specialization.

For a thin 20×2 body turned 45 degrees, a plane at x0 and ample half-opening
12, the actual through-part reaches only y1.4142; the inset envelope reaches
y7.7282. At an aligned exit translated to x100, a solid at [94,4]–[96,6]
blocks that envelope. Actual material stays below y4 for the complete proposed
horizontal move. The formula stalls a yielding host on empty space. This
needs one pair and a fixed exit, not chained or deforming geometry.

Carry the canonical subset/path/map into the existing proposal query. Use an
envelope for candidates and exact material for contact. Keep the cheap box
formula when its preconditions prove an exact box under translation. Preserve
finite aperture ends, selected pose/topology, budgets and explicit refusal;
unsupported preparation cannot silently become clear space.

**Landed 2026-11-30 (one pair, fixed exit).** Carried publication clips the
body's material polygon (its canonical box through its material map) at the
mouth and maps it; `CarriedObstruction.part` carries that convex polygon and
`mapped` only its bounds. `accepted_through` uses the bounds to select
candidate solids and times contact and spent depth on the part with a swept
separating-axis interval. A part that is an exact box under the map keeps the
old inset box; any other part is inset off its clip plane only. A temporary
probe (not kept) ran the stated case: part top y1.4142, envelope y7.7282; the
exact part admitted the whole horizontal move where the envelope admitted
none, and a solid the material does reach still stopped it. Finite aperture
ends and chained/deforming hosts are still outside this publication.

### A limited host has one total depth allowance

`accepted_through` adds the full `allowance_px / push_length` on each call.
It does not subtract existing depth as local host admission does. With a
limit of 3, initial gap 2 and successive proposed moves of 4, its box formula
permits overlaps 2, then 5. This is within the existing axis-box scope.
Use the same remaining-allowance meaning for local and through-portal
admission, with an explicit chart/scale and residual-depth check.

**Landed 2026-11-30.** `accepted_through` subtracts the depth the carried
part already has in the exit's solids, as `accepted_fraction` does, and both
measure that depth as the leading face's: how far the box would back up
along the push to clear. The old overlap-extent measure capped a box thinner
than its depth at its own width. A temporary probe (not kept) ran the stated
case, limit 3, gap 2, moves of 4: overlaps 2, 3, 3 (before: 2, 5, ...; with
the subtraction alone, a 1 px part still went 2, 4, 6).

**Landed 2026-11-30 (scaled chart).** The allowance is the host's, in the
host's own chart: through a pair that scales by `s` it is `s` times as deep at
the exit, so a limited host gives way by the same move of its own whatever the
pair magnifies. A temporary probe (not kept), limit 3, a part touching an exit
solid and a host move of 4, admitted 3 px of host move through an identity
pair and through a ×2 pair (6 px deep at the exit); before, the ×2 pair
admitted 1.5.

**Remove:** world-axis indexing as the general compression rule, envelope-as-
material authority and the independent remote full-allowance calculation.

**Accept:** the ordinary controls plus quarter-turn compression with measured
relief/body-up policy, the thin-body empty-corner host case, and limited
authority over several ticks then release/replay. Reflected/scaled controls
and one explicit oblique support/refusal case close the response contract.
Do not require a general chain solver before fixing these supported cases.

The C5 producer also prepares all matching bodies before the platform owner
knows whether their hosts can stall. Select such host demand first and share
immutable room/query input within the phase. Preserve body-specific pieces.
This removes identified discarded work; its elapsed cost is unmeasured.

**Landed 2026-11-30 (C5 demand).** The producer first selects each room's
hosts that may stall (`MovingPlatformState::stall_allowance`, the reading the
platform advance also uses) and prepares only bodies in their portals. A room
with none prepares nothing. Each room's portals and each host's exit solids are
gathered once per phase; the clipped part stays per body. The runtime C5 test
now states the demand: a yielding host's body is prepared, an unstoppable
host's is not. Elapsed cost is still unmeasured.

## R5 — retain held-pair lifetime and request identity

**Owner:** P1/T1–T4 in the [pair plan](portal-pair-identity-and-aperture.md).

P1's earlier receipts remain valid within their cases. Current
[held-pair lowering](../../../crates/ambition_portal2d/src/extension.rs) has
two further lifecycle paths:

- Foreign-room detection derives a record's room from a live endpoint. An
  ordinary room retirement can already have removed both room-scoped ends
  while the holder arrives in a new room. A continued same-slot ask then
  retains the old record, cannot update either end, and remains `Pending`.
  The landed transfer witness keeps both rooms/endpoints live, so it does
  not cover this retirement path.
- Overlap fizzle runs after released-pair cooldown cleanup and does not add
  its ends to the retiring set. A cooldown can survive fizzle and refer to a
  later reuse of that slot/channel. The inspected overlap-upkeep path uses
  it to suppress `TransitStep::Begin`. This does not establish that every
  M2 kernel root crossing is suppressed.

Retain accepted room/lifetime in the held record, separate from endpoint
handles. Route every retirement through the same owner cleanup. An occupied
release needs a stated close/drain policy and admission state; issuer loss
cannot bypass it. A retained old-room connection and a new destination-room
request are different results. An invalid update can retain accepted ends,
but its request reply must identify the rejected update and the retained
binding. `Open`/`Pending` describes connection state, not all request outcomes.

The [scripted held-pair integration](../../../game/ambition_app/tests/scripted_held_portal_pair.rs)
already exercises Rhai-held requests, outcomes, release and sync rollback in
test source. Extend that existing port. A new scripting runtime or parallel
portal registry is not needed to author these behaviors without an engine
recompile. This review did not run that test.

**Landed 2026-11-30 (fizzle cleanup).** An overlap fizzle now adds its ends
to the retiring set, and the cooldown cleanup runs once after every closing
road (used, released, orphaned, fizzled). A temporary probe (not kept)
fizzled a held pair carrying a body's cooldown: the cooldown survived before
and is cleared now.

**Landed 2026-11-30 (held room).** `HeldPortalPairRecord.room` keeps the room
its holder asked it in, apart from the ends, and "left behind" is judged from
it (schema 558: the record's cursor encodes it). A temporary probe (not kept)
opened a pair, despawned both ends as a room retirement does and moved the
holder to the other live room asking the same slot: a pair opened there,
where before nothing opened and the record stayed on the retired room.

**Landed 2026-11-30 (issuer loss).** The stated policy is drain: a released
pair with a body in it already stayed until the body was out, and a pair
whose holder is gone now does the same instead of closing on the straddler.
A temporary probe (not kept) despawned the holder of a pair a body straddled:
both ends stayed while it straddled and closed once it left; before, they
closed at once.

**Landed 2026-11-30 (request receipt).** Each held slot carries a
`HeldPairRequest` beside its connection outcome (port
`ambition.portal.held_pairs@3`, schema 559): `applied`, or
`rejected_invalid` when an invalid update was refused and the accepted ends
stayed. A temporary probe (not kept) opened a pair (`open`, `applied`), asked
an invalid update (`open`, `rejected_invalid`, both ends kept) and a valid
one (`open`, `applied`).

**Landed 2026-11-30 (Rhai witness).** The [scripted held-pair
integration](../../../game/ambition_app/tests/scripted_held_portal_pair.rs)
reads `request` too: its script asks a valid pair, then an update with an end
that faces nowhere, then stops. Under the sync-test host it reads `open` and
`applied`, then `open` and `rejected_invalid` with both ends still held, then
no slot.

**Remove:** room/lifetime inferred only from surviving ends and retirement
paths that omit common cleanup. Keep local authored slot names separate from
accepted connection occurrence and request receipt.

**Accept:** continue one held slot through actual source-room retirement,
including restoration/replay; fizzle A, then open C on A's freed channels
before its cooldown expires; release or lose an issuer while occupied.
Assert accepted endpoints and truthful observation, with the existing
unoccupied transfer between retained rooms and ordinary release as
controls. Extend the Rhai witness to the actual new outcome.

GNU-ton's held-slot requests also change aperture width. `ApertureStep`
records translation/turn but samples end width throughout its interval.
Keep the existing topology-edit requirement: declare the width edit's
effective cut and occupied-material outcome. Continuous size interpolation
is a separate choice, not established by current motion sampling.

**Landed 2026-11-30 (width edit).** A held pair's width edit is declared a cut
at the tick's start, as an asked place or turn is: it is written before
motion, and the step samples the end it is given. Over a body the outcome is
declared too. A narrower opening asked while a body straddles the pair waits
(the part past the plane would be cut into the host), and its receipt now
says so: `held_occupied` (port `held_pairs@4`). A temporary probe (not kept)
opened a 65-wide pair, asked 40 over a straddler (`open`, `held_occupied`,
still 65), then emptied the pair (`open`, `applied`, 40); before, the middle
ask read `applied`.

## R6 — present one selected chart sample

**Owner:** P5/PV1–PV2 in the [presentation plan](portals-one-transit-for-every-mover.md).

[PresentedCrossing](../../../crates/ambition_sim_view/src/presented_pose.rs)
can select the body's pre-crossing position. Other readers still select
latest simulation facts:

- [Host portal observation/continuity](../../../crates/ambition_platformer2d_host/src/portal.rs)
  builds the viewer from current body/material/transit state and consumes
  available transfer messages without the selected presented cursor.
- [Actor transforms](../../../crates/ambition_render/src/rendering/actors/mod.rs)
  combine presented position with current material rotation/scale/parity.
- Window takeover reads that latest eye/side while the moving aperture
  already uses `PortalPresentedTime`.

A body going x10→x0 by fraction 0.5, then x1000→x990, is drawn at x5 for
phase 0.25. The current viewer publishes x990 and the exit side. A 1→0.5
scale crossing can likewise select the pre-crossing position with the latest
0.5 material transform. These are inspected selection mismatches; final
carried pixels have not been reproduced here.

The older ordered-camera finding also remains. The event loop maps one
unchanged previous camera center for each event and overwrites its anchor.
For C=(10,0), H1=translation(100,0), and H2=90-degree rotation followed by
translation(0,200), it writes H2(C)=(0,210). The ordered result is
H2(H1(C))=(0,310). Per-view state fixed observer interference, not this fold.

**Landed 2026-11-30 (camera fold).** The continuity loop carries one camera
through a frame's transfers: each maps the camera the one before it left, the
anchor is the last result, and the view's last camera is the composed one. A
temporary probe (not kept) crossed a quarter-turn pair and back in one frame
from C=(300,500): the target is H2(H1(C))=(300,500), where the old loop gave
H2(C)=(−100,−700). The anchor's roll is composed the same way (2026-12-02):
the frame's transfer rolls add, wrapped to (−π, π], so a quarter-turn pair
and back in one frame leaves the anchor unrolled; a skipped entry restarts
the sum with the anchor it clears.

**Landed 2026-12-02 (rebinding).** The anchor names the body whose crossing
began it (`PortalCameraContinuityState::anchored_body`); a view that now
follows another body clears it, since the render camera frames the view's
current subject by that offset. A temporary probe (not kept) rebound a view
from a crossed body to another body still in its aperture: weight 0 with the
clear, and the first body's anchor (weight 1) without it.

**Landed 2026-11-30 (actor material).** `CrossingLeg` carries the leg's body
material (from its sweep record) and `PresentedPose::material` returns the
material of the leg it is drawn on, so the actor transform's turn, scale and
parity are of the same sample as its position. A temporary probe (not kept)
on a 1→0.5 scale crossing at fraction 0.5: phase 0.25 drew x5 at scale 1,
phase 0.75 x505 at 0.5; before, both drew the latest 0.5.

**Landed 2026-11-30 (viewer).** `sync_portal_viewer` runs after the pose
resample and publishes the eye, facing and extent of the drawn body (its
presented place and that sample's material). Drawn on a leg before a crossing
it made this tick, it is behind no portal and has come out of none. The app's
portal, camera-continuity and window tests pass (79), and a `portal_lab`
capture draws its windows as before. Window takeover reads only that
viewer's eye and `crossed_into`, so it takes the same sample. Feature rows
take their drawn leg's material too (`PresentedFeaturePoses::material`).
Composed roll across several transfers (2026-12-02), history beyond four
legs (an explicit cut, 2026-11-30) and per-observer room rules (2026-11-30)
landed later; see below.

**Landed 2026-11-30 (chart cursor).** The camera fold takes a transfer only
once the followed body is drawn past its crossing (PV2's cursor). Interpolated
on a leg before a crossing of its newest tick (`PresentedPose::crossings_ahead`),
the body's last transfers are held to a later frame, and its roll is left as it
was. An extrapolated body is never drawn behind, so every shipped game but the
interpolating smash demo consumes as before. A temporary probe (not kept)
crossed a wall pair at fraction 0.5: at phase 0.25 the view had no anchor on
two frames, and at phase 0.75 it took the transfer from the camera then
(300→1700). Roll is still per crossing: the post-loop roll reads the current
aperture, and the transient roll of an earlier pair is not carried into an
adjacent one's.

**Landed 2026-11-30 (per-room rules).** The host projects each live room's
camera-transit and window rules into `LiveRoomRules` (beside the active-room
resources). A view's camera mode is the rule of the room it frames, and each
room eye's windows take their room's mode (an Off room has none). A temporary
probe (not kept) opened a second live room under a `Pop`/`Static` rule: the
active-room resources read neither (two rooms are no room), and the per-room
rows gave the arena `Pop`/`Static` and the home room the host's
`Continuous`/`Dynamic`. The composed roll landed 2026-12-02 (above), and a
history beyond four legs is a cut since 2026-11-30 (below).

**Landed 2026-11-30 (framed scale).** The camera frames its subject at the
scale of the drawn sample, as it frames its place: drawn interpolated before
a scaling crossing, the subject's size and the view's focused scale are the
pre-crossing ones, so the zoom changes with the drawn body and the chart
cursor's transfer, not a frame ahead of them. Extrapolating games frame as
before.

**Landed 2026-11-30 (rewind and the held transfer).** A rewind clears the
transfer messages and its resimulation writes them again, so a transfer the
cursor held across the rewind arrived twice. A body's message at or before a
held tick now drops the held copy. A temporary probe (not kept) held a
transfer at phase 0.25 and then delivered it again with the body drawn past
it: the camera folded once (300→1700); without the drop it folded twice
(3100). A crossing the new branch does not repeat is still presented until
the general rollback correction (PV2) lands.

**Landed 2026-11-30 (rewind receipts).** The camera continuity and the pose
warps keep receipts of the transfers they took (`TransferReceipts`).
`SteppedTicks` (the first and last tick each render frame stepped; host
bookkeeping, not rollback state) says where a resimulation began. A taken
transfer from that tick on is either restated by the new branch (its new
message is dropped) or abandoned. An abandoned transfer is given back: the
camera, its eased target and the foreground carry go back through the
inverse map, and its anchor is dropped. A held one is just dropped.
Measured before the change: under a 4-tick sync test in `portal_lab`, one
crossing reached a presentation reader on three frames, and each reading
folded the camera again. A temporary rig probe (not kept) crossed a wall
pair (300→1700). A restated crossing kept 1700; without the receipts it
folded to 3100. An abandoned crossing returned the camera to 300 and the
carry to zero; without the receipts it stayed at 3100. The same change
restores the foreground carry. Since the camera fold (`6c730bba7c`), it had
been computed from the already-moved camera, so it was always zero. Not
covered: a rewind more than 600 ticks back is treated as a new world
(receipts cleared, nothing given back).

**Landed 2026-11-30 (scaled crossing, anchor release).** A temporary
headless-camera probe (not kept) walked through `portal_scale_lab`'s
halving door A. At the crossing, the body's screen position stayed
continuous (one 11 px walking step), and the zoom halved with it. When the
anchor cleared, the body jumped 76 px on screen. Under the anchor, the
ordinary camera had eased to a different place: the view's size changed
with the body, so the clamp allows other centres. Now the release seeds the
ordinary follow (`live_target_world`) and the clamp padding with the camera
the anchor last showed. The first free frame then moves 23 px, the
ordinary ease's own step toward its framing, and later steps shrink. A
translation pair whose ordinary camera agrees with the anchor sees no
change.

Extend the selected presented sample with chart/material facts and a crossing
cursor. Body material, visibility eye/facing/extent, side, camera and window
must use that sample. Fold only its newly consumed admitted maps, each from
the preceding result. Keep the persistent chart separate from shake/finishing
and preserve focused scale once. Current `CameraChartTransit` carries roll
only; continuous reflection still needs a full similarity basis or an explicit
parity-restoring cut. That policy requirement was already in PV2.

**Landed 2026-11-30 (history bound).** A chain past four legs is an explicit
cut, not a sample of kept legs over dropped intervals. `PresentedCrossing::new`
gives none, and the warp draws the tick's end pose with no crossing ahead.

`PresentedCrossing` retained at most four legs and dropped short legs from longer
histories. A higher-hop customer needs complete selected history or an explicit
cut when it is unavailable. Sampling a later retained leg over a missing
interval is not exact chronology. Bound compact history without retaining
solver cells. Per-observer room-rule resolution also remains in PV1: same-room
V1 support does not establish different policies for two live rooms.

**Remove:** mixed live/presented samples and map-each-event-from-old-center.
Do not introduce another simulation crossing machine in rendering.

**Accept:** present before/after a mid-tick crossing, then unequal scale and
reflection; check actual actor/feature material, native view row and window
takeover. Compose two noncommuting maps for one view, then rebind/cut and test
history loss. Keep V1–V3's independent-eye, rolled-view and moving-opening
controls. Image/device evidence remains a separate gate.

## R7 — admit all desired windows before reusing rigs

**Owner:** P6/PV3, existing window demand/allocation owner.

[Window sync](../../../crates/ambition_portal2d_presentation/src/view_cones.rs)
sorts existing rigs by seam priority, distance and stable tie fields, then
spends capture capacity. It considers newly desired rigs in a second pass.
At capacity 1, an existing far window at distance 800 takes the slot before
a new near window at distance 200 can compete. Next frame both rigs exist
and the sort can correct this. It is a first-admission error, not permanent
starvation or evidence of stale open pictures.

Build the complete desired set first, rank it once under the current policy,
then update or allocate admitted rigs. Pool membership is storage state.
Keep seam allowances, view density, fresh-window fallback, target reuse and
idle retirement. The existing
[first-capture guard](../../../crates/ambition_portal2d_presentation/src/view_cones/first_capture.rs)
waits for assets/pipelines, and the
[clip shader](../../../crates/ambition_portal2d_presentation/src/shaders/portal_clip.wgsl)
discards untouched zero-alpha samples. This review does not select a new
uninitialized-opaque-image failure or a replacement readiness mechanism.

**Landed 2026-11-30.** `sync_portal_view_cones` now defers every capture
decision: the live-rig pass records each open window that wants a capture,
the new-rig pass prepares its windows without spawning them, and one ranking
(seam, distance, channel slot, live before new, stable tie) admits the
budget before either applies or spawns. A temporary probe (not kept), at
budget 1 with a far live window (purple) and a nearer pair added (blue):
blue alone was captured on its first frame; before, that frame captured
both, over the budget. Seam priority, closed panes over the budget and the
first-capture wait are unchanged; the 102 presentation tests pass.

**Remove:** separate old-rig/new-rig budget decisions.
**Accept:** retain a far rig, add a nearer eligible demand, and check this
frame's admitted identity against an equivalent all-new demand set. Keep
seam priority, over-budget closed panes and first-capture readiness controls.

## Implementation route and cost limits

Within the existing portal lane, start R1 and R2; R2 can proceed independently.
Use R1's accepted result for R3. The three R4 cuts and R5 have separate owners
and can proceed without a general topology rewrite. R6 consumes the same
accepted history through a compact presentation projection; R7 is independent.
This order does not change the cross-campaign queue.

Each cut ends when its actual producer/consumer witness passes and the
replaced authority is removed. Preserve no-portal/single-leg paths, exact
box/affine/static specializations, prepared projectile legs, aperture caches,
bounded refusal, independent drawable roots, pools and configured density.
Physical live portals stay within one live simulation room; loading-zone
travel is a separate lifecycle operation.

The instrumented debug `portal_lab` P4 receipt reports portal-cut preparation
at about 2.4% of step wall time, including key formatting in the measured
region, and explicitly chose not to build a dependency-keyed cell cache.
That is historical evidence, not this tree's timing. Repetition
alone does not reopen the cache project. A measured dominant cost on a
matched build/customer would be new evidence. Current proposals select work
earlier and carry already-computed facts; they claim no measured speedup.

The common abstraction is a small accepted result at each existing boundary:
state plus interval/history, geometry plus contact/response coordinates,
connection plus lifetime/request result, or observer plus selected chart.
It need not become one large record or a cross-engine framework. The
implementing agent should name the duplicate reconstruction it removes,
prove the real consuming path, then compress the finding to a receipt.
