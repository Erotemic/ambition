# Slopes: a body keeps its support

**Current state (2026-11-29, source `c903d99e8c2e`):** fixed walker slopes,
rigid moving lines, tilted ledges and SUP1 changing-shape support have landed.
The SUP1 source-phase, portal-cut and material-place fixes below are receipts,
not open implementation tasks. This review did not rerun their native tests.

[Environmental collision profiles and ground support (ECP)](environmental-collision-profiles.md#native-review-2026-11-29)
owns the current ramp review and proposed followthrough. The reported Hobford
dog snag remains unreproduced. Current source establishes three bounded cuts:

- [Admit the grounded path before the lateral obstruction decision](environmental-collision-profiles.md#admit-grounded-motion-before-the-lateral-obstruction-decision).
  A horizontal projection can block a free supported climb. A clear final
  vertical correction does not prove clearance along the supported path.
- [Use one support eligibility rule at native contact readers](environmental-collision-profiles.md#one-support-eligibility-rule-at-every-contact-reader).
  The material gravity sweep can accept an open line that the walker's
  50-degree support query rejects.
- [Use the accepted operation interval for support queries and carry](environmental-collision-profiles.md#support-queries-use-the-accepted-interval).
  M2 can divide a tick, while support consumers still request whole-tick
  carry and literal start/end samples. This follows the static ramp cut and
  preserves the landed SUP1 geometry and history.

The evidence is current source and small executed Python calculations, not a
native gameplay result. ECP owns the exact witnesses, deletion conditions and
implementation boundaries. Its rectangular path remains first-class; later
ECB or paired-support profiles do not need to block a native ramp repair.
[The work queues](../queues/README.md) alone select implementation order.

[Curved surfaces and local gravity](curved-surfaces-and-local-gravity.md)
separates grounded appearance from optional curve authoring, continuous
local-frame walking and a static planetary proof. Those proposals do not
reopen completed SUP1 work or select themselves ahead of ECP.

## The defaults this work takes (2026-10-15; feel is Jon's, each is a knob)

- The default rectangular profile uses the full width of the box. New
  profiles may have different contact features, with compatible material
  occupancy and native clearance checks. [CV1](curved-surfaces-and-local-gravity.md#cv1--ground-the-picture-from-accepted-support)
  and [ECP](environmental-collision-profiles.md) require the accepted
  mechanical pose to supply gameplay geometry and its corresponding art.
  Translating the whole picture onto the slope below its physical body is
  not the general solution. No new grounding result is claimed here.
- A walker's speed on a slope is its speed ACROSS the floor: up or down a
  ramp it covers the same ground per second as on the flat.
- A segment steeper than a walker's limit (default 50 degrees) is not ground
  for it. Below the limit it does not slide.
- At a crest a walking body stays on the ground (it is held down onto the
  surface on the far side within its limit). A jump leaves it. The momentum
  rider keeps its own launch rule.
- A stair is a slope: the art draws the steps, the body rides one line.

## Built (2026-10-15): a walker on fixed slopes

`crates/ambition_platformer2d_core/src/walkable_lines.rs`, called from the
walker's step after its box sweeps (`movement/integration.rs`). It is
stateless, not the lasting attachment proposed below: what a body stands on
is found again each tick, and the line it stood on at the start of the step
is what it keeps to. Moving-line carry has also landed; a broader lasting
attachment migration remains separate from that delivery.

- A chain segment within 50 degrees of up is a one-way floor for a walker;
  it stands on the highest point under its box; it is held on the line down
  a ramp, over a crest and off the line's end onto a floor below, with no
  tick in the air.
- Forks: a body keeps to the line it stands on while that line goes on; it
  steps up only onto a line ahead of it; at a fork (its ground goes on) it
  takes a line whose `boarding` is `up` only while holding up. A stair
  beside a street is `up`, so the street is walked past its foot. Walking
  off the end of a terrace onto a stair down takes the stair.
- A chain with `visual: "none"` is not drawn (the room's art draws it).
- Tests: `movement/tests/slopes.rs` (ramp up and down with no landing, a
  fall onto a ramp, a jump up through one, a drop through, a stair passed
  and boarded, a switchback both ways, a terrace edge to a stair down).
- Moved to it: the gate cradle (one line) and the Math town's switchback
  (two lines and a parapet). The wake room's cart stands still, so its ramp
  is one line too (its first step stays, as the holder of the ramp's
  picture).

## Built (2026-10-15): lines that move (phase C)

- The room's collision overlay takes lines (`FeatureEcsWorldOverlay::chains`),
  composed after the room's own by name.
- A mount states a `slope` (points about its centre, mirrored with its
  facing); while it is ridden it contributes it as a hidden line. The giant
  gnu's back is one line from the rump to the shoulders in place of ten
  steps a body hopped (`gnu_ton_fight::a_body_walks_up_the_giants_back_to_his_shoulders`).
- A line or block of a mount moves by the displacement the mount made in its
  last step (`SweepSample`), not by its `vel` (per second: it carried a
  rider 60 times too far).
- A body that stood on a moving line is carried by that line's displacement
  before its own motion; which line it stood on is measured with each line
  moved back by its displacement (`walkable_lines::stood_on_line`). Kernel
  test: a body stands still on a ramp that moves both ways and ends where the
  ramp went, and walks up it, with no tick in the air.

## Built (2026-10-26): ledges that tilt, and lines that lift and turn

Jon: "we could let a slightly tilted platform have a ledge grab, no? or have
a tilt knock a ledge grabber off?"

- A LEDGE is a lip, the way its standing surface goes in from it, and the
  side face (`ledge_grab::Ledge`). A block's top corner is the level case;
  the free end of an open one-way line (`ledge_grab::chain_ledges`) is a
  ledge that tilts as the line does. One probe for both
  (`probe_ledge_grab_in_frame`): the anchor is at the lip, the climb target
  stands on the tilted surface. A surface tilted more than
  `LEDGE_TILT_LIMIT_DEG` (20) is no ledge, and a moving line that tilts past
  it under a hanging body knocks it off (`LedgeCarry::KnockOff`); under it,
  the line carries the hanger with its lip (its move and its turn).
- A line's motion is a move and a turn about a pivot (`SurfaceChain::turn`,
  `pivot`): the giant's drawn shoulders lift and tilt as the art does.
  Kernel test: `a_body_rides_a_plank_that_lifts_and_tilts`.
- A frozen body (hitlag, a tick with no time) is still carried by the line
  or block it stands on (`movement::carry_frozen_rider`): a rider was left
  under a lifting shoulder for the length of its own blow's hitlag and fell
  through it.
- A one-way BLOCK that rose toward a body this tick is crossed from where it
  was (`one_way_landing_from_previous_feet` takes the block's velocity).

## SUP1 — Keep a changing support's material motion

**Invariant:** the surface at the start of an interval equals the surface
published at that start. Its geometry at contact time, material-point
carry, point velocity and swept bounds describe the same accepted motion.
The shape at the end does not determine the shape or travel before it.

### Landed scope and standing contract

The original customer was GNU's drawn shoulder: an eleven-point slope whose
endpoint-fitted similarity changes length. A rigid midpoint/turn record could
not retain the previous shape or carry a fixed material place. A contraction
from `[-20,20]` to `[-10,10]` exposed the error: a point at x=10 must move to
x=5, and bounds must keep the old extent.

**Landed 2026-11-25, verified in source at `c903d99e8c2e`:**

- [`SurfaceChain::shape_before`](../../../crates/ambition_platformer2d_core/src/world.rs)
  retains the changing line's start points. `segment_before`, `place_before`,
  `travel_at` and `segment_at_time` use a source segment and fraction `u`.
  Static and rigid producers retain their direct paths.
- The mount producer publishes previous shape only for an actual drawing
  change. Prior support, material carry, ledge carry, point motion and swept
  bounds consume that law. No shape vector is copied per rider.
- The native material sweep casts each changing segment from its endpoints'
  own motion. Contact time and material-point travel no longer come from a
  rigid fit of a line that changed length.
- [`follow_drawn_ledges`](../../../crates/ambition_platformer2d_runtime/src/drawn_ledges.rs)
  samples `PinnedRow.elapsed`, the phase selected by its owner. It no longer
  adds `1/60` to forecast another owner's clock. A held row contributes no
  local shape change, while accepted host motion can still carry it.

The geometry at a declared time, material-point carry, contact motion and
conservative bounds must describe the same admitted law. A source place is a
segment and fraction, not changing world arc length. A transient place within
one operation does not require a persistent attachment framework. A place
retained across publications must use stable occurrence identity, not a
rebuilt list index. Keep logical endpoint identity through winding/reflection
and retain source parameter ranges when a line is cut.

For the current changing-shape record, endpoints interpolate linearly from
`shape_before` to `points` over the published interval. This is the native
motion law being tested; it does not establish every intervening drawn shape
when an authored phase crosses several source spans. Keep that coverage limit
explicit when admitting richer source trajectories.

A row restart, disappearance or relocation is a cut unless its owner supplies
a continuous transition. Do not turn missing geometry into a large finite
velocity or keep support on an absent floor. A new motion law must establish
its intervening geometry and bounds, including any segment collapse; two
valid endpoint samples alone do not prove that law.

For fixed material `u`, a segment's point is
`(1-u) * a(t) + u * b(t)`. Its motion is evaluated at that same `u`. The
walker's own travel, a crawler's adhesion and ledge release remain separate
movement policies. Source phase belongs to the content/action owner; host
motion belongs to the native motion owner. Neither reader creates a second
clock. [The comparison-clock contract](portals-are-moving-frames.md#one-chronology-does-not-give-rates-the-same-unit)
still applies when their rates differ.

### Landed witnesses

These are recorded implementation receipts, not new results from this review:

| Guard | What it establishes |
| --- | --- |
| `a_contracting_line_carries_its_material_and_keeps_its_old_extent` (core) | The x=10 place moves to x=5; bounds keep the old extent; start-time support differs from end-time support; rigid control |
| `a_slope_that_follows_the_drawing_is_where_its_ends_are_drawn` (mount) | The two actual lengths and start/end geometry; each material point reaches its own place |
| `a_stretching_segment_meets_the_body_when_its_end_arrives` and `a_tilting_segment_meets_a_body_corner_between_its_ends` (core) | Continuous contact from endpoint and interior motion; circle case |
| `the_sweep_meets_a_stretching_line_when_its_end_arrives` (core) | The changing-segment result reaches `World::first_material_contact` |
| `a_drawn_ledge_is_where_the_pinned_phase_draws_it` (runtime) | Placement at the selected source phase; a held phase moves no shape |
| `a_body_on_a_shoulder_rides_it_through_a_hammer` (app_it) | Real GNU shoulder carry through windup, strike, hold and recover with its selected phase and host |

The November 25 no-portal receipt records all 43 `gnu_ton_fight` tests passing.
That result is historical. It is not new coverage of the ECP findings.

**Portal followthrough also landed:**

- November 27: a cut or curved cell, a line on an aperture plane and a line
  reaching/leaving one use its own endpoint travel (portal S2/S3). The special
  rigid fit for a line turning with the plane is exact for that case.
- November 25: a portal on a stretching line binds by material place
  (`PortalHost::Line { segment, fraction }`), guarded by
  `a_portal_on_a_stretching_line_keeps_its_material_place`.
- November 27: a rider beside a portal hole keeps its source place on either
  cut piece, guarded by
  `a_rider_beside_the_cut_keeps_its_material_place_on_both_sides` (portal S1).

Do not reintroduce the rigid-only reduction, predicted source phase, lost old
extent or private material-place reconstruction that these guards removed.

### Remaining consumer interval cut

[The current ECP source trace](environmental-collision-profiles.md#support-queries-use-the-accepted-interval)
finds a different composition gap. M2 passes a prefix or suffix of the shared
tick to ordinary movement. Its material sweeps and repair read that window,
but entry support still samples time 0, settlement samples time 1 and line
carry still uses the full tick. A half-tick operation on a translating line
therefore requests motion outside its own interval.

Use the existing material law at the operation's actual start and end. Carry
the selected source place over that same range and test target support and
other obstacles at the same end time. Do not scale a full-turn displacement as
if it were linear translation. Preserve zero-body-clock host carry, native
refusal, source cuts and the completed SUP1 portal cases. The required native
partial-window and M2 witnesses remain open; scalar arithmetic does not close
them. This cut follows static ramp work and does not require a new global
schedule or trajectory framework.

### Keep the efficient cases

Static, translating and rigid supports retain direct native variants. Select
the variant from the admitted motion law, not equal endpoint poses or a
threshold that erases a real shape change. Prepare changed support geometry
and bounds once and share them among its readers. Preserve material-place
identity and the spans of the admitted source law; do not enumerate repeated loops before native work
limits apply. A genuinely curved law needs conservative curved bounds.

The existing contact path is not claimed to be allocation-free. Measure
preparation, candidate work and allocation before a speed claim or another
cache. Preserve ordinary static/rigid traffic; do not add per-rider shape
copies or room scans to support the changing-shape case.

### Separate authoring decision: the whole curved hump

GNU's `_barrel_placed` stretches along the barrel's axis. The native hump
uses a uniform endpoint-fitted similarity. For a curved source line, these
can differ between the endpoints. Fixing temporal consistency does not
prove exact correspondence to the art, and that difference alone does not
prove the current gameplay shape is wrong.

If the full hump must follow the axial stretch, publish its support map
or vertices from the same authoring recipe that draws it. Two endpoints
cannot determine a general affine map. Keep this as a separate product
choice; do not infer missing deformation, read renderer transforms into
simulation, or scale the giant's entire collision body to repair a surface.

## Completed adoption

The fixed-walker and moving-line deliveries replaced the Math town's invisible
stair treads, the gate cradle's treads, the wake-room cart's treads and the
giant GNU's ledge sequence with native lines. GNU's shoulder lines also lift,
turn and retain shape change. These are existing customers, not a proposed
migration list.

## Portals on angled surfaces (historical delivery)

The following is the October 15 investigation and receipt. Its missing paths
are not a description of current source. Current portal contracts and open
cuts are owned by [the portal review](portal-implementation-review.md) and
[moving frames](portals-are-moving-frames.md).

Read from the code, 2026-10-15 (an audit; not run). The frame math is
general already (`frame.rs`: points and velocities map through any normal,
and Alice's up-B tilts a portal 32 degrees in free air). What is cardinal:

- A portal's host: the gun's ray (`gun_projectile.rs` -> `raycast_solids`)
  hits only boxes and gives a face normal; it can not hit a chain. The LDtk
  `Portal` takes only up/down/left/right.
- `portal_fits` rounds the normal to an axis.
- The piece layer (`ambition_portal2d/src/pieces.rs`): `map_aabb`,
  `clip_halfspace`, `clip_to_aperture`, `straddles` and the carve all pick
  one axis.
- The extents and the capture box are boxes round a tilted face
  (`types.rs`); the view cone's source and the compositor are exact only
  for cardinal portals.

The order: (P1) the ray hits chains and gives their normal, the LDtk portal
takes an angle, `portal_fits` measures along the tangent; (P2) the pieces
are clipped by half planes of any normal and a carve on a chain cuts an
interval of it; (P3) the capture and the view are exact for a tilted face.

Built 2026-10-15: P1 and P2, and the capture of P3. `FaceRect` (core
`frame`) is the face-turned rectangle every capture, approach, carve and
free-body test uses (it is the old box for a cardinal portal, so those are
unchanged); the pieces are the boxes that bound the turned pieces. A portal
rides a line (`PortalHost::Line`): a slope, or a plank platform
(`MovingPlatform` with `line: true`, which may `spin` or `swing` and
collides as a turning line). The portal lab's right bay has three stations
for it: E (slope to wall), F (a sweeping, swinging plank to the floor), G
(a spinning plank to the shelf); a body goes through each (filmed). Left:
the see-through window's source for a turned face is still the box that
bounds it (`view.rs`).

## Original problem (2026-10-11; superseded by the built slices above)

- An ordinary body (the axis-swept model: the player, each NPC, each mount)
  has NO slopes. Its ground is the top face of a box, and nothing else.
- "On the ground" is found again each tick. Nothing remembers what the body
  stands on, and nothing holds it to the ground. A body that leaves a step
  is in the air until gravity brings it down.
- So a "ramp" is a stair of one-way boxes: the cart of the wake room (14
  steps of 4), the back of the giant gnu (10 steps of 12 to 27). The jumps
  come from that:
  - Up: the feet are put on the next step in one tick (a pop of 4 to 8).
  - Down: the body falls from each step and lands again. Each landing is a
    `Landed` edge: a sound, dust, and a tick of "in the air".
  - The body stands at the height of the step under its uphill EDGE, not
    under its middle, and which step wins depends on the order of the boxes.
  - Faster than about 14 per tick, the next step is too high over the feet:
    the body runs under the ramp.
- A second mover has real slopes: surface momentum (`SurfaceChain`, the
  Sanic demo). An ordinary body can not use it. It has its own jumps: at
  each vertex of a chain the middle of the body moves by `2 r sin(θ/2)` in
  one tick (about 5 at 11 degrees, 18 at 45, for a radius of 24), and its
  direction and its roll turn by θ in that tick. A launch at a crest is
  decided by the angle of ONE vertex, so the same hill launches or holds by
  how many points it was drawn with.
- Only boxes can be ground that moves. A room's chains are fixed. A mount
  can give boxes each tick; it can not give a slope.

## The idea (revised 2026-10-11 after a review by GPT, which Jon sent)

**A body on the ground remembers its support. The support is a surface with
an identity that lasts. The shape of the body says how it sits on the
surface. The policy of its mover says how it travels and when it lets go.**

The first draft said more than that: that the middle of the feet is ON the
line, and that each mover moves one number `s` along it. The review showed
two faults in that, and both are right:

- A body has a width. A box 32 wide with the middle of its feet on a slope
  of 30 degrees has its uphill corner 9.2 under the slope
  (`w / 2 * tan(θ)`). The draft did not say if that is allowed.
- The kernel has three movers (`AxisSwept`, `SurfaceMomentum`,
  `AdhesiveCrawler`), not two, and the third has its own chain attachment
  (`CrawlAttachment::Chain`). What they can share is the surface: its
  identity, its frame, its motion, the loss of it. Not the law of motion.

### What is shared: the support

- `SupportAttachment { surface_id, location }` is rollback state. The id
  lasts: not an index into a list that is made again each tick (today's
  `SurfaceRef::Chain(usize)` / `Block(usize)` and the crawler's chain
  index). Blocks have `GeoId`; chains need the same, in the scope of their
  live room. A block that a portal carves into parts must resolve to the
  part that is still under the body, or to no support.
- A surface is geometry in its own coordinates, and a pose. A surface that
  moves changes its pose; the kernel reads the displacement the surface
  DID make in the tick (not the velocity it asked for: a mount can be
  stopped). Rigid motion keeps its fast path. GNU's changing support is the
  customer for [SUP1](#sup1--keep-a-changing-supports-material-motion): its
  `location` names source material, and its motion retains the full
  supported shape change. A changing world arc length is not that address.
- From the attachment and the body's shape the kernel derives a contact:
  point, tangent, normal, the surface's velocity there, and if the body may
  stand there at all.
- Where a surface ends and exactly ONE other surface that the body may
  stand on starts at that place, the support goes to it. Where there is a
  choice, an authored junction decides (`SurfaceJunction`): two lines that
  cross are not joined by being at one place.
- A supported body is swept along the path it does travel, cut at the
  joints of the surface, with the sweep and contact rules of today. Not a
  sweep to the side and then a sweep down: on a slope that is not the path,
  and a low ceiling or a wall on the way would be missed or struck falsely.

### What each mover owns: how it sits, how it travels, when it lets go

- **A walker (the ordinary body).** The current default above is a full
  FOOT SPAN along the bottom of its box. The body rests on the highest point of the
  surface under that span.
  - With the span as wide as the box, no part of the box is under the
    slope, and a flat box top is the same rule (a body with any part over
    it stands on it, as today). But the middle of the body is over the
    slope by up to `w / 2 * tan(θ)`: 10 for the player (28 wide) on the
    giant's back (36 degrees). Lowering this physical box would penetrate
    the slope. ECP considers a different compatible profile instead of
    shifting the complete picture away from the mechanical body.
  - A narrower span alone puts the uphill corner of the same box under
    the line. A different span needs a compatible contact/occupancy profile.
  - The support configuration is a property of a body; full width remains
    the rectangular default. See ECP for other supported configurations.
  Its `location` is where the middle of its span is across the floor, not
  an arc length: a surface a walker can stand on has one height at each
  place. A segment steeper than its limit is not ground for it; if the
  surface is the edge of solid earth, that segment is a wall for its box.
- **A rider (Sanic).** A circle. Around a sharp convex corner its middle
  goes on an arc about the corner, one radius out: the offset path of a
  circle, not the line itself. Its launch at a crest is from the load on
  the surface, `g_press - v² κ`, with speed and outward-crest curvature
  measured on the same **center path**. State the world-length window used
  to estimate curvature so the count of points does not decide release.
  [CV2's finite-body distinction](curved-surfaces-and-local-gravity.md#a-support-curve-is-not-the-path-of-a-finite-body)
  explains why source arc distance and center distance differ, even for a
  smooth curve. A new smooth `frame_at` alone does not complete phase D.
  This is its own improvement, not a condition for a walker on a ramp.
- **A crawler.** It holds to a surface on purpose, walls and ceilings
  also. It keeps its law; it takes the shared support.

### Three things that "smooth" means, and they are not one

| What | What gives it |
|---|---|
| No jump of place | The place is a continuous function of the support |
| No jump of the direction of travel | A tangent that is continuous, or a path made smooth |
| No jump of the picture's turn | A bounded rate of turn |

A walker needs the first, a grounded state that does not break, and a true
sweep. Gameplay-significant body turn must also be admitted; cosmetic
interpolation of accepted poses is separate.

## Design dependencies

This older phase map states dependencies, not the live delivery order. ECP
owns the current bounded ramp work; the queue selects it.

| Phase | What it gives |
|---|---|
| A | The support that lasts: ids for blocks and chains in a composed world (carved blocks also), the contact derived from it, and the decision of the foot span. |
| B | A walker on fixed slopes, WHOLE: floor to ramp to floor with no tick in the air, the true swept path, a jump, a drop through, a hit that knocks it off, the events of the ground. Not a walk on a lone chain. |
| C | Preserve the built rigid/displacement slices and complete lasting support and release velocity where selected. The cart ramp and giant back are already lines. SUP1's shape motion also landed; it does not reopen the fixed per-second/per-step displacement fault. |
| SUP1 | Changing support geometry, source-phase selection and portal material-place followthrough landed November 25–27. The separate partial-operation consumer interval cut is described above. |
| D | The rider and the crawler on the shared support; the circle's path at a corner and the launch from curvature. |
| Later | Flat box to flat box by the same support; richer shape laws beyond SUP1 when a concrete mechanic needs them. |

"A room with no chain runs today's code byte for byte" is a check for the
rollout, not a law. The game is not released: a rule that is better and
keeps what the play needs may replace the rule of today.

## Acceptance for remaining support changes

- Up and down a slope of some short segments: no jump of place, no `Landed`
  edge after the first.
- A wide box on a slope of 30 degrees: no part of it in the earth that it
  is not allowed to be in (by the foot span that was chosen).
- Flat box to ramp to flat box: supported all the way.
- A sprint over some segments in one tick: no tunnel, the support kept.
- A jump, a drop through, a knock-back from a slope: the right release,
  velocity, coyote time and jumps.
- Up a slope into a wall, and under a low ceiling: stopped where the swept
  box does touch.
- A ramp that rises and goes to the side: the body on it follows on both
  axes with no drift.
- A mount that stops, turns back, or is gone: carried right, or let go; no
  support that names a surface that is not there.
- The order of the surfaces in the composed world changes: the attachment
  resolves to the same surface.
- A rollback over the taking and the loss of a support: the same state and
  the same events.
- A block with a portal's aperture carved in it: the body is on the part
  that is left, and is not held over the part that is gone.
- The same Sanic hill drawn with different counts of points: the same
  path and the same launch, within a stated tolerance.
- A room with no chain: the cost of a tick is still acceptable.
  (`SurfaceChain::frame_at` scans from the start of the chain. For a few
  riders that is fine; for each body each tick it needs a measure, and
  may need a cursor or a table of lengths.)

## What it costs, and the risks

- A change in the movement kernel, in the part each body runs each tick.
- A rollback schema bump in phase A or B (the attachment), with its three
  baselines.
- Feel, which is Jon's: the foot span; how fast a body goes up and down a
  slope (its speed along the surface, or across the floor); if it slides
  on a steep one; if a run off a crest leaves the ground.
