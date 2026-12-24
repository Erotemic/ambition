# Environmental collision profiles and ground support (ECP)

**State:** proposed engine track, reviewed 2026-11-29 at `c903d99e8c2e`.
The maintainer prefers a hybrid
system: retain rectangles, investigate fighter ECBs and paired support for
quadrupeds first, and leave rounded shapes available for later customers.
The art must communicate collision and hits. Prefer axis-aligned platforms
and jumpable steps in level design, but make correctly authored ramps a
reliable engine capability. This document proposes delivery gates; it does
not select work in [the work queues](../queues/README.md).

**Evidence:** current engine source, exported map-authoring assets, the
maintainer's Hobford companion-dog report and the references below. This pass
extracted the authored High Meadow geometry and evaluated small Python
fixtures for source formulas. It did not run Rust, gameplay, replay or a new
benchmark. The exact reported snag remains unreproduced. Earlier statements
that the map source was absent no longer apply to this export. Published dog
sprite/body metrics and the stuck-frame native body remain unavailable.

## Goal and limits

A body can walk, stop, turn, land and replan on admitted terrain. Its collision
profile describes how it occupies and contacts space. A single accepted
mechanical pose supplies gameplay geometry and the corresponding art. Players,
companions, enemies and fighters use the same native movement operations.

Do not require every body to adopt a new shape. Do not require a new rigid-body
engine, a skeleton physics solver, continuous gravity or a universal curve
solver. Ordinary rectangular rooms must remain inexpensive. Use the current
movement law unless a selected character needs a different law. Preserve
intentional game behavior, not incidental limits of the rectangular code.

The first useful delivery is a diagnosed and repaired Hobford route, bounded
corrections to existing support/navigation readers, and reliable static ramp
joins. These do not require a new body shape. The first profile delivery adds
a fixed ECB fighter and a dog with paired support. Later deliveries extend
navigation, pose adaptation and dynamic profiles. Each delivery must be useful
without the later ones.

## Current evidence and boundaries

| Site | Source-backed state | Remaining question |
| --- | --- | --- |
| [`walkable_lines.rs`](../../../crates/ambition_platformer2d_core/src/walkable_lines.rs) and [`integration.rs`](../../../crates/ambition_platformer2d_core/src/movement/integration.rs) | Full-width support, boarding, downhill settlement and a bounded line/block seam allowance exist | The split horizontal/final-vertical path is not a proof of the intended grounded path; source-derived cases below isolate false blocking and missed clearance. The Hobford cause remains open. |
| [`SurfaceChain`](../../../crates/ambition_platformer2d_core/src/world.rs) and [SUP1](slopes-feet-ride-surfaces.md#sup1--keep-a-changing-supports-material-motion) | Native chain geometry, junctions, rigid and changing shape intervals | Which block/chain joins are legal support continuations? Keep source identities and material motion. |
| [`SupportFact`](../../../crates/ambition_platformer2d_core/src/movement/kernel.rs) | Native movement reports support semantics | Retain the accepted source place, extent and time needed for subsequent placement queries. |
| [`BodyMaterial`](../../../crates/ambition_platformer2d_core/src/frame/material.rs) and [`MotionModel`](../../../crates/ambition_platformer2d_core/src/movement/model.rs) | Material transformation and movement policy are distinct | Select environmental profile independently of controller kind; preserve the existing frame, scale and portal contracts. |
| [`StandSurface` and `GroundMap`](../../../crates/ambition_platformer2d_world/src/navigation/surfaces.rs) | Standing spans have a constant top; slope pieces join flat spans | A slope interior is not a general standing location. A chord between flats is not a compound hill. |
| [`NavGraph`](../../../crates/ambition_platformer2d_world/src/navigation/graph.rs) | Native rollout admits traversal legs; arrival-state cost and terminal walking are landed, and keys retain material scale | Live slope execution does not retain the rollout's longer time allowance. Preserve completed E4 work while fixing that handoff. |
| [Actor navigation](../../../crates/ambition_platformer2d_actor/src/body/navigation.rs) | `slope_exit` directs a body on an unrecognized slope to a flat end before planning | This workaround does not supply arbitrary slope destinations or general replanning. Remove it when continuous support queries cover its customers. |
| [CV1 and rig evidence](curved-surfaces-and-local-gravity.md#cv1--ground-the-picture-from-accepted-support) | Art placement and native support do not yet have the complete common grounding handoff | Prefer admitted physical pose and shared rig geometry to moving the whole picture independently of combat. |

The report can have more than one cause: a real protruding block corner, an
internal collision face, or an AI route that cannot start on its current
support. Do not diagnose all three as one failure.

## Native review, 2026-11-29

The following are current source findings and bounded implementation gates.
Their numeric examples are evaluated equations, not native test results.
They refine ECP0/ECP1/ECP5; they do not require ECP2–ECP7 to be complete.

### Locate the reported Hobford case

The exported [intro map](../../../game/ambition_map_assets/ambition_content/worlds/fantasy.ldtk)
contains the companion dog in `intro_high_meadow`, with spawn IID
`NpcSpawn-105874`, authored position `(1648,912)`, placement size `64×64`
and `companion_dog_roam`. These are level-local placement facts, not a captured
native body. The map gitlink is `5c9157f3361c423966d491da0abb489ccdc4ff4d`.

| Authored fact | Level-local geometry |
| --- | --- |
| Lower ramp | `(368,1280) → (400,1280) → (1152,976) → (1184,976)` |
| Upper ramp | `(1728,976) → (1760,976) → (2512,672) → (2544,672)` |
| Both grades | Lateral run 752, rise 304; each end has a 32-pixel flat runout |
| Middle shelf | Solid rectangle `[1152,976]–[1760,1408]` |
| Block left of the dog | Solid rectangle `[1392,912]–[1568,976]`, 64 pixels above the shelf |

The Collision layer has 3,088 nonzero cells. Applying its source row-run and
vertical-stack merge gives seven rectangles; these counts are extraction
facts, not runtime query costs. Both ramps are open ground chains. Their
`filled` art does not make the space below them solid. Keep the real raised
block and the shelf's exposed side distinct from an internal contact seam.

First capture the actual failing room/body/sample, direction and requested
route. Record canonical dimensions, material, active profile, support source,
contact kind/normal, accepted displacement, route leg/phase and remaining
deadline. Compare direct input with the same native body under its brain.
Inspect both directions and a halfway start; do not replace the body with a
small test robot. The actual loaded sheet can change the dog's width from
the authored placement box. No width inferred from a balance-test fixture
or a different sprite publication closes this reproduction.

**Captured 2026-11-30 (temporary app probes, not kept).** These ran the
shipped `intro_high_meadow` under `fixed_60hz_room_sim` with the real
loaded dog, `NpcSpawn-105874`.
- **Loaded body.** The canonical size is 91.6×64, not the 64×64 placement
  box, at material scale 1. It starts at (1680, 944) on the shelf.
- **Under its brain.** In 60 s of `companion_dog_roam`, the dog walked right
  to the shelf's join with the upper ramp and stalled at x 1721–1724 for
  about 18 s.
  - It commanded 36–40 px/s right.
  - It rose about 4 px off the shelf (y 944 to 940), lost ground (falling
    at 24 px/s) and settled back, over and over.
  - Its front edge was about 8 px onto the grade.
  - It later turned back, and returned to the same place.
- **Under a direct command, no brain.** With `Brain` removed and a native
  `CommandedMove` to (2100, 780) up the ramp, the same body climbed the
  whole ramp at 105 and 120 px/s. At 54, 70 and 90 px/s it stalled at the
  same x 1722–1724 in the same rise-and-drop cycle.
- **Width.** Shrinking the body to 48 wide, at 54 px/s, also stalled, with
  its front edge about 10 px onto the grade.

So the reported snag is in the native movement law at that join, not in
navigation, `slope_exit` or the dog's width: a slow walker cannot leave the
shelf's flat top for the grade, and a fast one can. The join is where the
shelf rectangle's top-right corner (1760, 976) meets the ramp chain's flat
runout (1728–1760) and its first rising segment. The width mismatch in
`slope_exit` below is real, but it is not this cause. Next: find which
contact in the step makes a slow body rise and drop at that corner
(support recognition, the step-up allowance per tick, or the
rectangle/chain seam), and repeat the sweep on an isolated ramp without the
rectangle corner.

**Diagnosed and fixed 2026-11-30: the dog's balance.** A temporary kernel
probe (not kept) copied the join: a solid shelf meeting an open ramp chain
with a 32 px flat runout at the meadow's grade (304/752). With the test
tuning and no balance, every width (48, 91.6) and speed (54–270 px/s)
climbed. With `Balance::LONG_BODY` (the dog's `balance: Some(())`), the
91.6-wide body stalled at the join up to 135 px/s, and the 48-wide one up
to 81.
- **The mechanism.** The ramp lifts the body's feet off the shelf by its
  lower box corner. That puts the shelf and the flat runout out of the
  contact band. `walkable_lines::spans_underfoot` then gives only the
  rising segment, whose span starts ahead of the centre. So `footing` read
  the centre as past the end of its support, and tipped the body back at
  4 half-widths per second. A fast walker outran the push.
- **The fix, in the balance check only.**
  `collision_semantics::centre_held_under_a_grade` lets a block top or a
  walkable line under the centre still hold it. The surface may lie no
  deeper below the feet than the steepest walkable grade underfoot rises
  over the half-width (`walkable_lines::steepest_grade_underfoot`,
  `line_under_point`). A ledge over a hole has nothing there and still
  tips. The 12 px join tolerance and every snap are unchanged.
- **Re-run.**
  - The kernel probe climbed at every width and speed with the balance on.
  - In the shipped room, the dog under a brainless `CommandedMove` climbed
    the upper ramp at 54 px/s (to x 2098.5) and at 90.
  - Under its brain over 60 s, it never walked in place (the longest such
    run was 1 tick). It did not choose the ramp in that minute.
  - The core suite passes (986), as do the app's dog, companion, balance,
    ramp, slope, navigation and walked-route tests (31).

The `slope_exit` width mismatch below remains a separate navigation
correction.

### Support recognition must use the native footprint

Native support uses the highest point under the body's full material span.
[`GroundMap::slope_exit`](../../../crates/ambition_platformer2d_world/src/navigation/surfaces.rs)
instead compares the centre-foot coordinate with a line chord, using the
fixed 12-pixel `SLOPE_END_REACH` join tolerance. Those are different questions.
On a straight grade `m`, an upright box's centre-foot offset is
`abs(m) * half_width`. On the High Meadow grade, a physical width above
`59.3684` exceeds that tolerance. Width 64 gives `12.9362`; that is a valid
placement-fallback example, not the verified loaded dog width.

There is a separate loss in `chain_walks`: a whole run of non-flat segments
becomes its endpoint pair. A compound hill cannot be recognized by that
chord. Keeping all segments fixes that loss but does not fix the footprint
mismatch. The [actor advisor](../../../crates/ambition_platformer2d_actor/src/body/navigation.rs)
can then project an unrecognized grounded start onto a lower flat support,
which is not necessarily the support that holds the body.

Use the existing native support query/result, with the selected profile,
material and source segment/place. Retain a bounded same-support route to a
known flat exit while continuous support starts/goals are added. Join tolerance
belongs to endpoint adjacency; it must not stand in for body contact geometry.
Do not fix this by widening 12 globally, flattening a hill or snapping the
body to a nearby lower floor.

**Accept:** wide and narrow boxes on the same straight grade; scaled material;
a two-segment hill whose middle is far from its chord; a floor below it.
Run native movement, advisor and real follower with stop/reverse/replan on
the slope. The correct support remains selected, or the result explicitly
states unsupported coverage. E4's landed material-scale and arrival-cost
corrections stay intact.

**Landed 2026-11-30 (recognition only).** `chain_walks` now keeps each
piece's whole polyline beside its chord (`GroundMap::slope_lines`); joins,
graph legs and touchdown splits still read the chord. `slope_exit` finds the
piece by the highest point of that polyline under the body's full width,
within `LAND_TOLERANCE`, which is the rule native support uses for an upright
box. `SLOPE_END_REACH` now only joins a piece's end to a surface. On the High
Meadow grade, the old centre test missed widths 48 and 64 at x 2300, and
91.6 (the loaded dog) at 2100 and 2300. A probe found an exit for widths 24,
48, 64 and 91.6 at x 1900, 2100 and 2300. The world-crate, actor and app
navigation tests pass. Still open: this is a navigation-side copy of the
native rule, not the native support query/result; the advisor's lower-flat
substitution is unchanged when no piece is found; and the stop/reverse/replan
acceptance above is not run.

**Native result, 2026-12-04.** The advisor reads the segment selected by the
same support query as the walker. A slope exit uses that segment's source
range. If no surface or source matches, the advisor has no route from that
point. The rollout starts with the leading edge outside the grade at both
ends of its approach tolerance. The meadow's 91.6-pixel footprint exposed
that requirement. The stop/reverse/replan acceptance runs natively in
`the_high_meadow_dog_can_stop_reverse_and_replan_on_the_grade`: the
companion dog's real Roam brain walks the grade, stops, turns back and
replans (passed 2026-12-05).

### A validated leg retains its time budget

[`NavGraph::rollout_from`](../../../crates/ambition_platformer2d_world/src/navigation/graph.rs)
extends its step limit for long slope legs. The live
[`RouteFollower`](../../../crates/ambition_platformer2d_core/src/navigation.rs)
starts a leg with approach-to-start time plus `LEG_TIME_MARGIN_S = 6`.
For a slope issued at its start, that is six seconds regardless of length.
A 1,000-pixel lateral leg at maximum speed 120 needs at least 8.33 seconds,
before acceleration or endpoint slowing. Even a High Meadow grade's 752-pixel
run takes at least 6.27 seconds at that speed. These lower bounds identify a
planner/executor mismatch; they do not establish which leg the reported dog
was following. The existing long graph test calls `follow_leg` directly and
does not exercise the live follower's deadline.

Retain the admitted traversal's duration or a justified execution bound in
the leg result. Approach time, actual leg time and bounded recovery margin
have separate meanings and a declared clock. Keep a progress/stall test for
a blocked route; do not allow infinite execution or merely raise a global
constant. Replanning, pause/hitlag and pace changes must use that same clock
policy. Keep this independent of the already-landed shortest-route costing.

**Accept:** the long leg through the real `RouteFollower`, Roam's
`DriveFollower` pacing and native kernel; it arrives while making valid
progress. An obstructed control still ends or replans within its declared
bound. Preserve ordinary short legs and rewind. A bare `follow_leg` fixture
does not cover the live deadline or pace selection.

**Landed 2026-11-30 (budget only).** `RouteFollower` now gives a leg its
walk to the approach point, plus its own travel past that point
(`|land − approach|`), at the pace its owner passes (Roam's `pace(false)`), plus
`LEG_TIME_MARGIN_S`. A walk's approach point is its landing, so walk legs
keep their old budget. All three terms run on the follower's body clock, so
they already share its pause and hitlag handling. A temporary probe walked a
1,044 px slope at 120 px/s. It arrived at 8.3 s with 6.4 s left; with travel
zeroed (the old budget), it gave up at 6.0 s, 718 px in. A blocked leg still
ends at its budget. Still open: the budget is derived from straight-line
distance at the pace the leg starts with, not from the rollout's admitted
duration. A pace change mid-leg does not re-derive it, and the real-room
Roam acceptance run is not done.

**Native result, 2026-12-04.** A route answer carries the seconds admitted by
its rollout from approach to landing. The follower adds its walk to the
approach point and its recovery margin. Changes in pace adjust the remaining
approach time. The committed leg uses the full input of the rollout.
The High Meadow integration test gives goals to the authored dog's Roam
brain. It walks onto the grade, stops, reverses and replans to the upper
surface. The published body pose agrees with the accepted position and
pitch. A route from the grade uses a flat exit. Continuous destinations
on a slope remain open.

The basement's first perches are narrower than the dog's foot span. The
ground map uses the profile's contact anchors and torso bounds to prepare
separate standing spans on those perches. The span between the two bands
cannot accept a landing. The ground cache keeps the profile with its key.
Native rollouts validate the route to the upper deck. The authored room
test confirms that the dog follows that route to the player.
The GGRS sync test sees the dog stand on multiple supports and jump while
it drops and rebuilds the graph. The checksums agree. The control that
moves the dog outside the timeline reports a mismatch.

### Admit grounded motion before the lateral obstruction decision

The current walker reads entry support, performs its lateral sweep, performs
its gravity sweep, then calls `settle_on_line`. Settlement checks only the
final vertical correction against solids. It cannot restore lateral motion
already refused, or prove clearance along a different grounded path.

Two source-derived cases distinguish the operations:

- On a solid 45-degree ramp, a rectangle's horizontal cast can contact at
  time zero while its supported tangent path is clear. Its horizontal
  velocity is already spent before settlement can raise it.
- A 28×20 rectangle on an open ramp `h(x)=14-x` starts at centre `(0,-10)`.
  A six-pixel move proposes grounded displacement `(6,-6)`. A ceiling lip
  at `[-14,-24]–[-11,-22]` is clear initially and finally. The horizontal
  leg and later vertical correction both miss it, while the continuous
  supported path meets its underside at one third of the move.

Use the existing movement owner to propose the supported path before its
obstruction decision. The selected support, boarding law and lateral speed
determine the height change. Admit that actual path against relevant occupied
material, including other faces of the selected support, ceilings and applicable
one-way boundaries. Intended support contact does not exclude the whole source
from clearance. Retain a valid prefix/refusal and
its contacts; do not add a post-step teleport, blanket side-face exemption or
unconditional step-up height. A real exposed obstacle still blocks.

Publish the path that was admitted. `SweepSample` currently has one line or
prefix plus a turn; a bent support path cannot be replaced by its endpoint
chord for hazards, contact or portal readers. Use compact bounded legs only
when actual support/trajectory boundaries require them. Flat and one-grade
travel stay simple. Coordinate with the portal review's accepted-motion
result; no terrain-only history or fabricated portal event is needed.

**Accept:** open and solid ramps with equal grades, both directions, a crest,
valley, the ceiling-lip case and a real exposed step. Verify the actual
recorded path and contact events as well as arrival. Preserve lateral-speed,
jump/drop and momentum-policy differences.

**Native result, 2026-12-04.** The rectangular walker admits a straight
support leg before its side sweep near a static grade. A change in support
height law ends the leg. The sweep records the accepted prefix and the
contact. The ceiling lip and the solid 45-degree ramp both failed before
this change. The core witnesses also cover a compound hill in both
directions, the exposed step and a flat walk beside distant slope geometry.
The [flat-cost control](../../../dev/ambition_dev_measurements/summaries/environmental-collision-flat-cost-20261204.md)
compares the same walk before and after the change. The final pose and
velocity agree. The timing samples cover the debug build under load.

### One support eligibility rule at every contact reader

[`material_lines`](../../../crates/ambition_platformer2d_core/src/walkable_lines.rs)
filters by the default 50-degree walker limit. The open-chain gravity pass in
[`sweep_player_axis_clusters`](../../../crates/ambition_platformer2d_core/src/movement/collision.rs)
accepts a correctly facing chain without that limit, zeroes gravity velocity,
then classifies support using `normal · up > 0.5`. A 55-degree line passes
that support classification although the standing/settlement query rejects
it. A steeper line can stop the gravity pass with a side contact. The existing
steep-line helper test does not exercise this complete producer path.

Share the selected walker's support/one-way eligibility across landing,
retained support, settlement and native standing probes. Preserve the actual
solid collision of a steep wall. Eligibility includes side, slope limit,
prior position/relative motion, drop-through, boarding and applicable source
interval; a single generic normal cutoff is not the complete rule. Preserve
the context of the query: an airborne landing and boarding a branch from an
existing support do not have the same input gate. In particular, the current
`Boarding::Up` branch gate must not become an unconditional requirement for
landing on that surface.

**Accept:** native falls and supported approach around the configured limit,
with 45/55/65-degree controls, drop-through and a moving source. A rejected
ground surface cannot grant support or silently cancel falling. Closed solid
obstacles retain their collision response.

**Native result, 2026-12-04.** Open-line landing, retention, settlement
and standing tests use the same face limit. An open 55-degree ramp caught a
fall before the change. The native test covers open grades at 45, 55, and
65 degrees, with and without source motion.

### Support queries use the accepted interval

SUP1 already records changing material and its point motion. Remaining
walker callers still query entry support at time 0, settlement at time 1,
and apply whole-tick support carry. M2 can invoke that same operation over
`[start,end]` inside a tick. A half-window on a line translating by ten pixels
needs the corresponding five-pixel point travel, not the full ten. Keep this
as a caller-composition correction, not a reversal of the SUP1 receipts.

Read the interval from the admitted operation, select support at its start
and end, and carry the retained source place over that interval once. Do not
multiply displacement by time again or reuse whole-tick motion for a suffix.
Evaluate rigid or changing-shape source placement at both interval times;
scaling a whole-turn displacement is not the same operation.
Full-tick, static and no-portal operations keep their current simple inputs.

**Accept:** a translating-line split-step control, then a changing source
place and one real portal-interrupted rider. Compare the accepted subinterval
poses/contact times with the same whole motion where the policies agree.
This continuation does not block the first static ramp/navigation repairs.

**Native result, 2026-12-04.** Entry and settlement use the start and end of
the accepted window. A line carries the same material place between those
times. The split-window test covers translation and a change in segment
length. A translating line that moves ten pixels carries five pixels during
its first half-window. The existing portal and moving-line witnesses pass.

## Related work and choices

Rivals of Aether II is the primary modern fighter reference. Its public
[1.2.0 update (2025-04-02)](https://steamdb.info/patchnotes/17957950/)
introduced animation-dependent environmental collision boxes (ECBs). The
change affected landing time, low aerial attacks and hitstun. Its
[1.2.1 update (2025-04-15)](https://steamdb.info/patchnotes/18114736/)
corrected several ECB interactions. Treat a change of environmental geometry
as a change of gameplay, not an art-only improvement.

The [Rivals II character template guide](https://rivals2.com/workshop/knowledge-base/character-creation/create-your-character-mod/)
associates the hurtbox physics asset with both ECB and hurtbox configuration.
The [hurtbox guide](https://rivals2.com/workshop/knowledge-base/character-creation/setting-up-hurtboxes/)
uses joint-attached capsules for hurtboxes. This supports common authored
geometry and separate contact semantics. It does not establish that Rivals
uses a capsule controller or any particular internal sweep algorithm.

| Reference | Useful technique | Limit for Ambition |
| --- | --- | --- |
| [Melee collision source](https://github.com/doldecomp/melee/blob/master/src/melee/mp/mpcoll.c) | Fixed and joint-derived ECBs, previous and current ECB, directional terrain contact and retained floor | An ECB is a gameplay contact proxy, not a guarantee that every limb stays outside material. Do not assume Rivals II has the same implementation. |
| [Sonic Physics Guide](https://github.com/trentbrew/sonic-physics-guide/blob/main/docs/06-slope-collision.md) | Directional sensors, terrain-follow state and ground-relative movement | Paired sensors do not by themselves establish quadruped occupancy, and momentum travel is not the default walker law. |
| [Box2D: Ghost Collisions](https://box2d.org/posts/2020/06/ghost-collisions/) | Neighbor-aware edges reject invalid internal contact normals | One-sided chains are not all of Ambition's solid and one-way geometry. Keep volume queries. |
| [Box2D geometric character mover](https://box2d.org/documentation/md_character.html) | Shape casts and contact-plane resolution outside rigid-body dynamics | The documented experimental mover uses a capsule and fixed-rotation assumptions. Compare only the needed corner cases; it does not establish admission for the dog's rotating occupancy or replace all profiles. |
| [Surfacer: platform graph](https://devlog.levi.dev/2021/09/building-platformer-ai-part-4-platform.html) | On-demand travel along supports and sparse inter-surface anchors | Keep Ambition's own discrete native rollouts and controller playback, not the example's independent trajectory correction. |
| [Johansen: locomotion system](https://runevision.com/thesis/) | Stance-aware adaptation of walking and running animation to terrain | Full locomotion synthesis is not necessary for the first dog or fighter. |
| Rain World | Physical core with creature-specific articulation | An interesting later model for serpents or multipart creatures. No compound-body solver is selected. |

The references motivate the design. They do not measure the cost of the
proposed implementation in Ambition.

| Model | Benefits | Costs and failure modes | Decision |
| --- | --- | --- | --- |
| Axis-aligned rectangle | Cheap axis sweeps, predictable clearance, simple occupancy | Wide base floats at slope midpoint; corners and steps can snag | First-class default; preserve specialized path |
| Fighter ECB | Directional floor/wall/ceiling semantics, animation correspondence, established fighter precedent | Corner coverage, limb penetration, support and landing changes | First new contact profile; fixed before dynamic |
| Paired support | Natural pitch for long bodies, two local ground samples on a simple grade | One or zero supports, crest penetration, rotation through walls, gap bridging | First new grounding configuration; use admitted occupancy |
| Circle/capsule | Smooth support and useful round-body approximation | Different ledge behavior, less precise angular fit, new casts | Later, from a real character need |
| Convex polygon | General bounded shape queries and explicit solid envelope | Rotation, contact ordering, greater implementation and tuning cost | Consider a shared low-level primitive if the pilots need it |
| Compound articulation | Expressive multipart bodies and material attachment | More state, constraints, navigation and authoring work | Defer until a concrete creature requires it |

Paired support is not itself a shape. ECB and capsule are not mutually
exclusive with an independent locomotion law. Do not expose all combinations
of possible settings. Admit and test a small number of coherent profiles.

## Design: one movement kernel, selected environmental profiles

Separate these responsibilities in the design. This table is not a request
for six traits, six components or a plugin registry.

| Responsibility | Initial choices |
| --- | --- |
| Environmental contact features | Existing rectangle, fixed fighter ECB |
| Physical occupancy and bounds | Existing rectangle; bounded authored material appropriate to each new profile |
| Support configuration | Full span, central ECB foot, front/rear contacts |
| Locomotion and orientation | Existing lateral walker; gravity-upright fighter; admitted paired-support pitch; existing momentum/crawler policies |
| Geometry source | Fixed prepared metadata, state-dependent then animation-dependent metadata |
| Resolution | Existing specialized axis sweeps; admitted directional sweep and corner operations for new profiles |

Select the profile in the body definition, not by character name, AI/player
ownership or game mode. Scout in Adventure and Smash uses the same body
capabilities. A transformation may request a different profile. Shape changes
are admitted by movement; changing the rendered row cannot silently resize a
solid body. Preserve [one body, one path](../../concepts/one-body-one-path.md)
and the [unified movement kernel](unified-movement-kernel.md).

Start with these supported combinations:

- **Rectangle:** existing full-width support and native rectangular movement.
- **Fighter:** fixed authored bottom/top/side ECB features, gravity-upright
  pose, and an explicit occupancy/clearance contract. Scout is the pilot;
  Alice and Bob check reuse before adoption.
- **Quadruped:** two longitudinal support anchors, a simple admitted solid
  profile, and a bounded pitch rule. The companion dog is the pilot. Reuse
  the operations for other long bodies only when their needs agree.

Do not equate an ECB with generic diamond polygon intersection. Its contact
features can answer distinct questions. A fixed ECB may have a central foot,
wall extent at a selected height and an upper contact. The sweep must still
cover relevant sides/corners and fast motion; four independent endpoint rays
alone do not prove nonpenetration. If separate occupancy limits would reject
all intended ECB placements, revise the authored solid profile rather than
retain a contradictory rectangular solid.

Use body-local canonical coordinates and existing `BodyMaterial` mapping for
scale, orientation and reflection. Preserve the distinction between material
pose, gravity/reference axes, motion policy and observer view. Directional
features follow their declared frame. Initial walking proofs may use the
existing cardinal frame domain. Do not silently advertise arbitrary down.

A small prepared profile and bounded native operations are preferable to a
heap-allocated polymorphic physics object per body. The exact Rust interface
follows ECP3/ECP4 evidence. Keep the hot path specialized; extract common
operations when the two new customers demonstrate the common need.

ECP2 includes the minimal authored input and preparation, not just a Rust
interface. Extend the existing [prepared character/body definition](../../../crates/ambition_characters/src/prepared.rs)
and content-generation path with supported profile selection, contact anchors
and response parameters. Wire these through existing content reload so the
supported choices and tuning can change without recompiling the host. Do not hardcode the dog or
Scout while deferring the first real authoring path to ECP8. Reuse compact
mechanical sprite metadata where anchors already belong; fixed contacts do
not require a visual skeleton evaluation in simulation.

Preparing a valid definition does not admit a new shape onto a live body.
Reload, form and state changes request a profile/geometry change at the native
movement boundary. Preserve the accepted old shape or use the declared
constrained transition if the new shape cannot fit. Carry the prepared identity
and necessary accepted profile/phase into scratch navigation, rollback and
contact history. Keep one body-definition owner and an inspectable fallback.

## Terrain connectivity and contact admission

Keep authored geometry, prepared exposed material boundaries, and legal
support continuations distinct. A shared source may supply all three.
Coincident endpoints alone do not establish a junction. Respect solid sides,
one-way pass/boarding/drop rules, depth lanes, explicit junctions, hazards,
portals and moving-material identity.

Prepare adjacency and bounds once for stable geometry. An internal solid
face covered by neighboring material must not block legal travel. A real
exposed step or wall still blocks. Do not weld different moving occurrences
by proximity or erase geometry identity to make an anonymous floor. A dynamic
join must be valid at the relevant time and use the actual material interval.
Begin with compatible static block/line and line/line joins; do not require
arbitrary polygon union.

### Prepare local terrain with source identity

Preserve the current preparation. [Collision IntGrid lowering](../../../crates/ambition_platformer2d_ldtk/src/intgrid.rs)
merges equal-value row runs and vertical stacks. [Painted Terrain](../../../crates/ambition_platformer2d_ldtk/src/terrain.rs)
already cancels reverse cell edges and traces exposed boundaries; Track keeps
upward runs. A second global union or index is not the missing abstraction.
The current [lateral sweep](../../../crates/ambition_platformer2d_core/src/movement/collision.rs)
also has a bounded grounded line/block seam allowance. Keep its successful
case while extending actual supported-path admission.

Prepare compatible static continuation candidates from the source spans:
block face or chain segment, side, interval and source occurrence. A legal
continuation and an internal solid face are different facts. High Meadow's
32-pixel line/shelf overlap can supply the former; an open `Ground` chain's
visual fill cannot establish the latter. Its shelf side remains an obstacle
when approached below. `SurfaceChain::open` and `closed_loop` construct ground
surfaces; their existence does not promise universal solid-volume behavior
for every motion profile. Preserve existing customers and declare each query's
physical coverage.

Keep prepared relations with the immutable authored publication and the
existing shared base/dynamic overlay. Dense chain indices and `SurfacePort`
values are addresses within that composition, not permanent IDs across a
replacement or reorder. Any retained relation must be invalidated/rebound
with its geometry generation. Reuse existing occurrence/source ownership;
do not introduce a global identity service for this cut. Moving continuations
remain a query at the relevant source interval, not a static weld.

First prove the runouts of both High Meadow ramps, a compound line crest and
valley, and a one-way fork. Preserve the exposed raised block, drop-through,
the existing seam control and overhead clearance. Exact native contact still
admits motion; prepared adjacency alone cannot authorize ignoring a wall.

### Admit the supported path

For a supported walker, propose the continuous grounded path in the selected
movement frame, including its change in height. Validate it against relevant
obstacles and admit only valid motion. This is not permission to snap through
ceilings, skip a step, erase a real impact, or ignore walls near an endpoint.
A branch needs its native boarding rule. Preserve ordinary lateral walking,
walkable angle (default 50 degrees), no sliding below the limit, crest
continuation and intentional momentum launch behavior. These are existing
defaults, not universal settings. Make surface-distance or momentum speed a
separate choice and charge navigation cost according to that choice.

For a continuous height profile `h`, measured against down, a body with local
lower boundary `b(u)` has the following minimum nonpenetrating root height
for this support alone:

```text
H(x) = max over valid u of (h(x + u) - b(u))
```

The full-width rectangle is the special case `b(u) = 0`. On a straight line
its midpoint clearance gap is `(width / 2) * abs(tan(angle))`. A support point
or narrower base can reduce that gap. This equation is not a general collision
solver: it assumes a single compatible height profile, known orientation and
applicable lower boundary. It does not establish overhead or side clearance,
one-way eligibility, branch choice, time of contact or occupancy at an edge.
Use local analytic segment queries when applicable. Let native motion admit
or reject the full candidate placement.

The result retains the supporting occurrence, source segment/place, contact
normal, applicable extent, accepted pose and motion time. Reuse SUP1's
material-place and time-sliced geometry. Loss of support, jumping, dropping,
portals and destruction have explicit release semantics. Do not independently
search for a prettier floor in navigation or rendering.

For simultaneous constraints, start with bounded directional sweeps and
coherent rechecks. If contact ordering still gives false blocking or missed
contacts, compare a small contact-plane solver with the specialized path.
Use a fixed work bound, deterministic tie rules and an explicit failure
result. Do not replace the rectangular kernel to complete a general solver.

## Spatial correspondence: one accepted mechanical pose

The [art-derived geometry rule](the-art-says-where-a-body-stands.md) applies to
all supported profiles. Preserve separate semantics:

| Geometry | What it answers |
| --- | --- |
| Environmental contact | How a body lands, walks and is blocked by terrain |
| Material occupancy | What solid body space must fit; spawn, crush, portal aperture and overlap decisions |
| Hurt/strike geometry | What can receive or deal a hit, with state and team rules |
| Broad-phase envelope | Conservative candidates, not a proof of contact or occupancy |
| Visual pose | How the accepted body, rig and attachments appear |

These are different projections of common authored geometry and accepted
placement. The same visible hand or weapon need not block terrain and deal
damage. A coat flap, hair or particle can be decorative. A visible solid
torso, planted sole, shield and active weapon must communicate their gameplay
location within declared tolerances. Do not infer gameplay shapes from image
alpha or render pixels. Author named features and intentional simplifications.

Use a bounded evaluation order. This is a logical order to reconcile with
existing phase ownership, not a new whole-tick ECS scheduler:

1. Evaluate the requested mechanical state/pose and the proposed local
   profile (fixed data first). Retain the prior accepted profile and phase.
2. Native movement admits the displacement and geometry change, including
   support and orientation. Retain the accepted physical trajectory.
3. Use the accepted support to propose bounded terrain-dependent rig changes
   when a profile requests them. Admit any change that affects material
   occupancy or contacts, or use the last valid/base pose. Do not iterate
   physics and animation until convergence. An obstructed mechanical shape
   change has a declared state-transition or constrained-pose result.
4. Publish one authoritative pose/geometry result for combat, attachments,
   body-owned surfaces and presentation at the declared cut. Preserve native
   contact/event timing and existing body-owned finalization. If geometry
   changes after the contact cut, it must not retroactively rewrite the path;
   schedule or admit it at the appropriate native boundary.

Do not move the complete art below the physical box as the general ramp
solution. A modest cosmetic correction for non-gameplay details may remain,
with a declared bound and fallback. If it moves a gameplay feature, derive
its hurt/strike/attachment placement from the same accepted adjustment. For
baked rows without suitable metadata or articulation, retain a compatible
mechanical placement and declared fallback. Do not introduce competing sprite
offset writers. Interpolate all gameplay-significant display geometry at the
same body/support cut, including hitlag, reaction, portal fragment mapping
and pose ownership. Presentation may smooth or interpolate between accepted
poses; it cannot make a simulation decision or shift gameplay independently.

Reuse the existing named rig anchors, body pose clock, mechanical geometry
publication and two-bone limb operations. Store/evaluate only necessary
mechanical features at simulation time; do not evaluate render meshes or full
skeletons merely to find fixed contact points. Publish true sole offsets,
stance/swing phase and reach limits if adapting feet. A planted foot can keep
a source place on moving material until toe-off or release. A leg adjustment
that cannot fit has a bounded fallback, not an unbounded solver.

### Profile pose changes stay in the motion owner

The current [movement candidate](../../../crates/ambition_platformer2d_core/src/movement/kernel.rs)
rights ordinary `Supported` bodies toward frame down; only `Riding` and
`Attached` follow the support normal. It already invokes
[`admit_body_righting`](../../../crates/ambition_platformer2d_core/src/movement/righting.rs)
before committing the candidate. That operation tests turning material against
solids, chains and rims, and can retain translation when a turn is blocked.
This is the first owner to extend for the paired-support proposal.

By comparison, [`prepare_body_pose`](../../../crates/ambition_platformer2d_core/src/movement/authority.rs)
has no world input and rejects a changed material; its translation counterpart
has collision input but rejects a changed canonical size. Calling external
`BodyPoseAdmission::constrain` after movement does not admit an arbitrary new
physical pitch or shape. Do not mark a walker `Riding` merely to borrow the
normal-following branch.

Let the selected profile propose its orientation within the existing motion
candidate. Keep gravity/control axes and lateral walking independent of the
body-material turn. Reuse righting/material casts where they cover the actual
proposal; the single-contact `support_lift` is not automatically a correct
root translation or pivot for two contacts. Admit the transformed anchors,
occupied material and complete path together, retaining accepted/constrained
orientation and support. Ordinary upright boxes keep their current rule and
unchanged-angle fast case. Combat, attachments and views consume the one
accepted pose. Rich limb adaptation can follow after this pilot works.

The current candidate computes its support/contact result before righting and
returns that result unchanged. A paired-support extension must validate and
publish support for the final constrained pose, not only choose a new target
angle. If pitch is blocked, retained translation must still be valid with the
accepted orientation; otherwise constrain the complete proposal. Do not publish
two planted anchors that belong only to the refused pose.

### Paired support rules

The dog has front and rear contacts in its longitudinal frame. On one straight
ramp, their supported configuration can determine height and pitch by simple
geometry. On mixed segments, solve for a bounded admitted pose: rotating the
body changes the world locations of its anchors, so two height samples taken
at an old pose alone do not prove the final contacts. Check actual transformed
anchors and material clearance, including the swept rotation. A sharp crest
may intersect the torso even when both feet have valid targets.

Define two-contact, single-contact and unsupported states. A lone contact
must have a declared pivot/retained-orientation and release rule. It is not
automatic permission to bridge a gap or stand on a second unrelated object.
Do not average arbitrary nearest floors. Begin with same/static compatible
support, then admit more complicated moving and branching cases with evidence.
A stable flat-ground pose needs no pitch solve. Use explicit fallback for
unreachable contacts or invalid orientation. Do not simulate four independent
rigid legs.

**Dog profile.** The catalog supplies its foot span, torso and pitch limit.
The movement candidate checks actual foot points and sweeps the torso. When
a grade blocks the paired pose, a foot can hold the dog while its torso
pivots clear. With no foot contact the body leaves support. The accepted
root and material pitch supply the pose to presentation and combat. The
native controls cover a grade, two crests, a valley, ledge release, ceiling
clearance, and jump and land.

The pilot finds foot contacts on static surfaces in the root chart.
Moving support and feet through an aperture need their own contact proof.
The torso uses the existing portal material casts.

### Dynamic ECB rules

After fixed profiles are useful, admit state-dependent changes before fully
animation-dependent changes. Prefer prepared collision tracks keyed by named
mechanical rows and simulation phase for the first fighter. Selected rig
anchors can supply tracks or evaluate equivalent compact geometry later.

Sweep actual previous and proposed geometry, not just the character root.
A stationary root may have a moving foot. A rising root may still have a
bottom point that crosses a floor. Specify floor eligibility for jump ascent,
shape changes, downward crossing, one-way platforms and moving material. Do
not let an animation manufacture a landing, teleport the root or bypass an
intentional drop. Landing and tech timing are deliberate tuning decisions.
Crouch/stand and morph transitions need clearance and explicit rejection or
constrained-state behavior. Keep previous profile/phase for resimulation and
contact intervals, including interrupted actions and hitlag. Coordinate with
[collision and CCD](collision-and-ccd.md), not a separate animation collider.

## Navigation: support locations, not flat platforms alone

ECP5 extends existing [navigation E4 and standing experiments](platformer-navigation-and-reachability.md).
Use a stable source occurrence and source place for a support position.
Separate geometry from body-dependent admissible standing/travel intervals:
profile, material, locomotion, frame, clearance, boarding and hazards can
split one geometric chain into multiple legal intervals. A continuous chain
is not necessarily one traversable span. Keep the original segment geometry,
not the chord joining its endpoints.

An arbitrary valid point on a supported span can be a start or goal. Use
actual accepted support when it is available; a request to project a target
onto terrain needs an explicit reachable projection rule. Never silently
replace an occupied upper slope with a floor underneath it. Connect adjacent
admitted positions along supports on demand (or by the existing sparse anchor
chain). Keep junctions, discontinuities and useful takeoff/landing anchors.
Do not create one graph node per tessellation vertex or a dense walking clique.

Travel cost includes the first and last walk and follows the selected motion
law: lateral length for constant lateral speed where applicable, arc length
for constant surface speed, or a declared rollout approximation. Retain E4's
arrival state and stable tie rules. Do not merge arrival states if future cost
depends on their different positions or velocities. Use exact native standing
experiments and rollout/follower for traversal links; do not duplicate profile
physics. Generalize starts, landings and recovery on slopes after ordinary
walking. Preserve the supported/unsupported and estimated/native distinctions.

Cache the prepared geometry by occurrence/revision and the admitted standing
experiment by relevant physical capability (including profile and mechanical
phase policy where necessary). Do not key only by name or current box size.
Do not build an all-phase dynamic graph for every fighter. Bound the selected
phase/stance used by a graph; verify at execution and replan or report
unsupported when the physical assumptions change. Moving support navigation
requires its own time/arrival model; static ramps can ship first. Cache drops
and rebuilds cannot change authoritative movement or route choice.

## Delivery gates

These are candidate milestones, not a second execution queue. Revalidate
HEAD, choose a concrete customer and move only the next executable slice into
the [work queues](../queues/README.md). ECP numbers identify scope, not a requirement to finish
all work before further game development.

| Gate | Deliverable | Evidence before promotion of dependent work |
| --- | --- | --- |
| ECP0 — baseline and Hobford | Capture actual room/body/input, accepted support, first refusal and route state; compare direct control and the companion brain. Reuse the extracted source geometry and a compact terrain course. | Confirm the reported cause or retain explicit unreproduced status; a focused native regression for each repaired defect; baseline cost. Independent reader defects need not wait for that diagnosis. |
| ECP1 — connected terrain | Admit the supported path before lateral refusal; share context-sensitive support eligibility; prepare only needed continuation facts. Preserve landed seams, one-way policy and SUP1. | Native solid/open grades, block/line joins and compound hills both ways; ceiling-lip path witness and real wall; flat mixed-room control. Partial-interval support follows as a bounded consumer correction. |
| ECP2 — profile boundary | Prepared data through the existing body definition; distinct material occupancy, contact features and bounds; profile pose proposal in the native movement owner. Inventory rectangular assumptions. | Existing rectangle behavior/cost; definition validation versus live change admission; explicit unsupported queries; usable data-driven seam for ECP3/ECP4. Extract only required shared operations. |
| ECP3 — fixed ECB | Scout pilot with fixed directional geometry, stable root and coherent corner/clearance law. Alice and Bob reuse check. | Same body in Adventure/Smash; ledges, one-way landing/drop, walls, tight passages, high-speed sweeps, combat alignment and relevant portal/scale cases. |
| ECP4 — quadruped | Dog pilot with paired support, admitted pitch/root path and occupancy. Reuse ECP1 terrain and ECP2 profile/pose operations; a completed fighter is not a prerequisite. | Grade, crest, valley, one-contact/ledge release, overhead obstruction, jump/land and shared visual/combat pose. Actual transformed anchors and swept material fit; blocked pitch leaves accepted pose and published support consistent. |
| ECP5 — navigation | First correct native-footprint recognition and retained live execution bounds for existing slope legs. Then add continuous support starts/goals and on-demand travel; later jump/drop anchors from and onto slopes. | Wide/narrow/scaled and compound-hill support controls; long route through real Roam/follower pacing plus a blocked control. Then stop/reverse/roam/replan on arbitrary slope positions, cache and rewind equivalence. Retire `slope_exit` only when its customers are covered. |
| ECP6 — pose adaptation | Shared accepted root/pitch from ECP3/ECP4, then optional stance-aware sole/limb adjustment and compact rig geometry. | Actual collision, hit/strike and attachments correspond to art; baked fallback; moving support, hitlag and release use same time cut. Root/angle correspondence is already required in the pilots. |
| ECP7 — dynamic profiles | State-dependent ECB, then one animation-track fighter experiment. | Previous/proposed profile sweeps, blocked expansion, apex/landing/tech/hitstun and one-way timing; intentional move retuning; deterministic rollback. |
| ECP8 — adoption and tools | Improve preview, diagnostics and authoring ergonomics around the prepared data introduced in ECP2; migrate only where useful. | Per-character gameplay acceptance, target performance and no silent unsupported behavior. Rounded/compound profiles require a new customer and separate gate. |

Dependency intent: capture ECP0 and start the bounded ECP1/ECP5 corrections
against current rectangles. The support-recognition and follower-bound fixes
do not wait for new profiles or for arbitrary continuous slope goals. ECP2
then supports either ECP3 or ECP4; share evidence and primitives without making
the pilots a serial roster migration. ECP6's accepted root/angle is part of
those pilots; richer feet remain optional. ECP7 requires the profile boundary,
fixed fighter and common mechanical pose. There is no requirement to wait
for dynamic ECB navigation before shipping a static dog route. ECP8 runs
incrementally. Move only the next bounded card into the execution queue.

## Cross-owner audit before a profile is enabled

| Consumer | Required answer |
| --- | --- |
| Native movement, ledge grab, wall jump | Valid feature/anchor, sweep and release semantics; no whole-tick fork |
| Spawn, teleport, portals, blink, crush, solid overlap | Actual admitted occupancy, material and path; broad-phase AABB is not proof. Retain portal charts, clipping, event time and source identity. |
| Hazards, projectile contact, push and combat | Select the correct gameplay geometry and actual path; preserve strict-overlap versus touch policy and hit identity. |
| Mounts and moving/deforming surfaces | Material places and actual time intervals; no double carry or world-space approximation of local geometry. |
| Native scratch bodies and navigation | Same selected profile/stance and motion law; explicit unsupported or approximation result. |
| Authoring, rollback, views | Immutable prepared definition and necessary authoritative state; stable ordering; shared accepted cut; inspectable fallback. |

See [world geometry](world-geometry-and-spatial-semantics.md),
[scale-relative gameplay](scale-relative-gameplay.md),
[portal delivery](portal-parts-similarity-and-chirality.md),
[simulation determinism](simulation-authority-and-determinism.md) and
[rigged animation](runtime-rigged-sprite-animation.md). Do not enable a profile
in a live world that requires an unimplemented physical query. A bounded
prototype may reject unsupported operations with a diagnostic. Do not silently
switch its physical shape to a rectangle in another subsystem.

### Profile geometry in the current body

The character catalog prepares the selected profile with the other body
facts. The seed puts the profile in the body's material record. The
similarity map carries scale, turn and parity. It preserves the separate
profile selection when it carries the body through a portal. The material
record saves both facts.

| Reader | Geometry it uses |
| --- | --- |
| World sweep, repair, materialization, obstruction and portal partition | Canonical occupancy in the accepted material map |
| Walker support | The rectangular footprint or the paired contact anchors |
| Broad phase, room exits and interaction reach | Body bounds and authored trigger regions |
| Body push and combat | The push envelope and the resolved combat volumes |
| Projectile material, geometry inspection and portal clips | Canonical occupancy and its actual cast |

The rectangle keeps its axis sweeps and its box primitive. The paired
definition supplies a torso and two foot anchors. The torso takes part in
material casts. A foot anchor supplies ground contact.

## Authoring and inspection

Prefer axis-aligned platforms and jumpable steps in ordinary levels. Use a
ramp for an intentional continuous grade, such as a hillside road or mount.
Do not approximate a correctly authored ramp with many invisible solid steps
just to avoid engine bugs. Keep existing stair-as-slope customers. Add seam
and angle diagnostics to the prepared geometry path, with the source IDs,
exposed face and legal continuation. Do not silently snap endpoints or join
incompatible materials. The level author can inspect the actual boundary.

Use one shared developer course with flat blocks, correct and bad ramp joins,
crest/valley, a one-way fork, a narrow passage and moving support. Include
character switching and current frame-step tooling. Extend the existing
geometry inspection view to show contacts, selected material place, admitted
profile, occupancy, broad-phase bounds, combat geometry and named anchors.
Show the prior and proposed profile if motion rejects a change. Do not add
an independent editor/visual physics layer. Show geometry of the accepted
simulation cut, not a guessed reconstruction from the picture.

## Cost and acceptance

Retain the rectangular fast path. Static terrain preparation and profile
metadata have their own lifetime; reuse them for native queries and navigation.
Use small fixed-size data, local candidate lookup, no heap allocations in
small contact solves where practical, bounded work, and deterministic ties.
Flat, unsupported and unchanged poses skip terrain adaptation. Query the
accepted support once for the required features. A quadruped does not search
the entire room for every foot. Use broad-phase envelopes that include the
actual admitted geometry interval, not only the root's displacement. Evaluate
mechanical poses once per needed simulation cut, not for every observer.
Do not let view distance or render detail change the mechanical pose.

### Flat zones remain local fast cases

The existing chain index already keeps remote chains out of exact contact
work. A ramp elsewhere does not cause a whole-world segment scan or replace
the rectangle solver. There is a smaller current cost: room-wide
`chains.is_empty()` guards in
[`material_lines` and `settle_on_line`](../../../crates/ambition_platformer2d_core/src/walkable_lines.rs)
stop applying. An ordinary grounded walking step can then prepare an entry
support cast and a settlement cast before local lookup discovers no nearby
chains. Two extra preparations is a source control-flow count for that path,
not a measured timing or a statement about every body/tick.

For an admitted ordinary no-link material, prove that no chain can participate
using a conservative envelope of the actual support query before preparing
support cells. Reuse the existing layered spatial lookup and preserve input
validation, inclusive contact, allowed rise/fall and moving-source bounds.
A root AABB cannot prove absence when a portal carries material elsewhere;
retain the material-cell path or reuse already-admitted cells for that case.
Do not add a second persistent cache. Preserve `CastCells::Whole` for ordinary
casts, shared authored geometry/dynamic overlays, and `SettledMotion`'s proved
unchanged-step reuse. A moving flat body still needs its ordinary collision.

There is a second bounded reuse: `World::first_material_contact` already
rejects remote segments within a candidate chain using conservative rigid or
changing-shape bounds. The support reader still visits every segment of that
chain for every material part. Share that segment candidate operation before
exact support contact, preserving source order, touching and refusal policy.
Do not start with a new segment tree or persistent all-purpose geometry cache.

**Required comparison:** identical flat corridor, bodies, input, build and
tick count, with and without one distant unreachable ramp in the same room.
Compare moving and settled bodies; the accepted physical traces must agree.
Count support preparations, candidate chains/segments and exact contact calls
separately from wall time. Add a moving support entering the envelope to prove
the rejection is conservative. Compare a long chain with only a local segment
near the body to exercise the shared segment filter. No numerical speedup is
claimed before these measurements.

### Measure the selected native work

Before changing the kernel, measure representative workloads with fixed
seeds/input, build profile, tick rate, room/body counts and device. Use the
existing measurement tools. Report CPU tick median and tail, relevant work
counts (candidates, contact solves, pose evaluations, allocations), navigation
build/query cost and rollback resimulation. Compare a dense flat AABB room,
ECB fighters in combat, mixed hill-follow companions and moving-support riders.
Measure on desktop and Android before broad adoption. No numeric time or
speedup target is asserted without a baseline. A material regression in the
rectangle-only workload blocks broad migration until explained and addressed.
Bound work per new profile; compare quality and cost before adding a generic
solver or index. The documented Hanoi graph blowup is a warning against
admitting every line as a standing surface without a meaningful work domain.

Prefer a few high-value behavioral fixtures over a combinatorial test matrix:

- Continuous flat/ramp/flat travel and compound hill both ways; no false
  blocking, unintended airborne tick, or penetration. Bad joins and genuine
  walls remain obstacles.
- One-way fork/boarding, drop-through, narrow ceiling, ledge and high-speed
  corner. Existing native collision, mount and Sanic witnesses still pass.
- Dog with direct input and brain; arbitrary slope start/goal, stop/reverse,
  crest clearance and loss of one contact. Verify actual Hobford after the
  general course; do not require a particular root cause before reproduction.
- Fixed fighter in Adventure and Smash; pose/geometry overlay for a planted
  stance and attack; dynamic-profile change while stationary or in flight
  when ECP7 is selected. Record intentional landing/attack timing changes.
- Selected moving and deforming support, reflected/scaled material and a
  90-degree frame; portal and crush/teleport checks before live enablement.
- Rollback with prepared navigation cache discarded; repeated runs have the
  same authoritative result for identical inputs. Use existing supported
  reconstitution/rollback evidence instead of creating a second harness.

Stop each slice when its native behavior, accepted result and declared cost
controls are proved. Estimate later work from those results rather than from
the document's length. Stop profile expansion when the delivered profiles
cover actual game needs; generic convex, capsule, compound, continuous local
gravity (CV3–CV5), planetary AI and universal IK are not completion requirements.
SUP1's landed geometry remains the source of material motion; the interval
consumer correction above is its bounded followthrough.
