# Portals are moving frames: one accepted motion, several charts

**Status (2026-11-29):** reviewed at engine source
`c903d99e8c2e3be689d4225fe466911cf995afa7`. The initial frame work and the
November 25–27 motion slices below have landed: the kernel owns body root
crossings and residual motion (M2a–d), items/projectiles keep their native
continuation, and the recorded M1/M3 history/contact corrections remain.
Generic transit publishes accepted crossings; it no longer maps a completed
endpoint or discovers another physical path. Current follow-through is R1–R3
below. The historical failure descriptions explain the subsequent receipts.
**Delivery owner:** [portal parts, similarity and chirality](portal-parts-similarity-and-chirality.md),
executed through [PORTAL-SIMILARITY](../queue.md#portal-similarity--canonical-parts-and-scaled-mirror-portals).
This page specifies the motion contract and its migration packets. It adds
no independent queue or general-purpose physics framework.

The November 29 follow-through used source inspection and exact scalar
arithmetic. It did not run Rust, the game or a native reproduction. Earlier
receipts retain their own stated validation; test source read in this pass
is not a newly executed result. Preserve the implemented material and
moving-frame mathematics.

## Current-source follow-through (2026-11-29)

The [current portal review](portal-implementation-review.md) owns the full
producer/consumer traces, bounded changes and proposed native witnesses:

- [R1 — commit a complete motion attempt](portal-implementation-review.md#r1--commit-a-complete-motion-attempt).
  Kernel continuation commits a prefix and root change before its recursive
  suffix can refuse. Outer recovery then retries the original full window
  from that changed body, while the prefix's local chart events were lost.
  An assisted exit can reach a scale-refused second pair that the unassisted
  whole-window probe never reached. Give the attempt one accepted commit, or
  retain an explicit accepted prefix and recover only its remaining interval.
  Reuse the existing scratch/result owners and narrowed recovery policy.
- [R2 — convert frame rates at the mover clock boundary](portal-implementation-review.md#r2--convert-frame-rates-at-the-mover-clock-boundary).
  The M3 surface-step correction remains. `RootTransfer` and
  `ContactVelocityFrame` still combine stored native velocity with aperture
  `velocity`/`spin` published per shared simulation second. Kernel bodies,
  items and projectiles can spend a different effective duration. Supply the
  comparison clock at that boundary, including residual-window and source-turn
  meaning; retain identity-rate fast paths and the existing zero-pace policy.
- [R3 — expose accepted history before its first reader](portal-implementation-review.md#r3--expose-accepted-history-before-its-first-reader).
  M2 moved root changes into WorldPrep, before loose-item physics. That reader
  still passes no crossed history, while the kernel's prefix legs become
  `CrossedTravel` only in the later Transit phase. Expose the current accepted,
  stamped result before this physical reader. Passing the old component alone
  would read last tick's history; its clear/write currently happens later.

The R1 endpoint and R2 rate examples are source-derived predictions checked
with scalar arithmetic, not executed native outcomes. Their production-path
acceptance remains work. These cuts keep the landed continuation, moving
contact, finite-aperture and ordinary single-leg paths.

## Implemented foundation to preserve

- The host publishes displacement and turn; its adapter supplies linear
  velocity and spin in shared simulation seconds. Some motion callers use
  room-effective seconds instead; the conversion required below is not yet
  established by this adapter. Readers do not infer rates from differences
  between observed portal poses.
- `PlacedPortal.step` retains the continuous start and host travel.
  `ApertureStep` samples translation and rotation, including full winding.
  Matching start/end normals do not imply a stationary aperture.
- Explicit placement and host wrapping are discontinuities. They do not
  invent a sweep across the intervening room. The existing closure eviction
  policy remains distinct from ordinary continuous contact.
- Directed links carry both endpoint steps. `MaterialCast` and its prefix
  retain the original world-tick interval, source material and attempted
  curve. Temporal cells retain material present only between endpoint poses.
- Static/translation specializations and curved motion share the canonical
  material contract. Preserve the cheaper static and affine solvers.
- Projectile and loose-item flight already spend remaining time after root
  crossings. They share prepared root transfer and commit primitives.

The source owners are `platformer2d_core::frame::{motion,crossing,material_cast}`,
`portal2d::{placement,transit}`, and
`crates/ambition_platformer2d_runtime/src/portal_world/hosts.rs`. Existing arc, full-winding,
common-boost, hosted-platform, spinning-plank and wrap cases remain useful.
`a_moving_portal_is_carved_where_it_is` establishes the published host pose.

## The distinction that must become explicit

A body has **current root state** and an **accepted path during this tick**.
A portal rebase changes the coordinates used for the current root. It must
preserve the path's physical events and their times. A later contact reader
still needs the portions before and after the rebase.

For an instantaneous map `M` and part maps `P_i`, changing root material
`R` to `M R` and part paths to `P_i M^-1` leaves `P_i R` unchanged.
That identity holds at the crossing instant. It does not authorize mapping
an already completed tick through a map sampled earlier in that tick.

The same distinction separates a **candidate** from its **accepted operation**.
An operation accepted with a pair closed cannot later acquire a crossing
through that pair because another system asks the original room topology.
The accepted trajectory, restriction snapshot and root changes belong to
one operation, with one owner deciding when its writes become authoritative.

## Source evidence and counterexamples

The failures described in this section are the November 21 starting points.
Their subsequent landed receipts specify the corrections. The current source
gaps are the R1–R3 follow-through above.

### A moving exit exposes the endpoint-remap error

At the November 21 source, `PortalTransfer::at_crossing`
(`crates/ambition_portal2d/src/placement.rs:315–324`) sampled the entry and
exit at crossing time, then mapped its `center` argument through that map.
`swept_crossing_step` at 399–419 passed the completed body's center.
Generic `portal_transit` committed that map after integration
(`crates/ambition_portal2d/src/transit.rs:542–575`). M2d later deleted this
completed-endpoint route.

Let entry be fixed, exit translate at velocity `u`, the map's linear part
be `L`, crossing time be `tau`, and tick end be `T`. With constant root
velocity `v` and no later response, the completed exit trajectory is

`M_tau(x(tau)) + (L v + u) (T - tau)`.

Mapping the completed entry-chart endpoint instead produces

`M_tau(x(T)) = M_tau(x(tau)) + L v (T - tau)`.

The missing displacement is `u (T - tau)`. A change caused by exit-speed
assistance also changes remaining displacement, even for static apertures.
Rotation requires continuation from the event; a translation correction
added at the final endpoint would not solve the general problem.

The November 12 kernel receipt in the delivery plan measured a static
translation pair. Preserve that result and narrow its completion claim.
`placement/tests.rs::a_moving_portal_scoops_a_stationary_body` checks transfer
and outward velocity, while `a_full_turn_takes_a_still_root_at_the_crossing_pose`
checks the instantaneous crossing pose. Neither establishes residual motion.

**Landed (2026-11-25): generic transit continues from the crossing.**
`PortalTransfer::at_crossing_completed` maps the root where it crossed
(`M_tau(x_tau)`), sends its remaining travel relative to the entry surface
through the map's linear part, and adds the exit surface point's own travel
for the rest of the tick. Each surface point moves at its published step's
per-tick rate (`shift + turn x arm`), so a translating exit is exact and a
turning aperture releases the body straight rather than along the turn.
`PortalCrossing` carries both steps. A static pair still gives
`M_tau(x(T))`. Probe (deleted): a body crossing at `tau = 0.5` into an exit
that moves 40 px this tick ends where a still exit at the end pose puts it
(x 500, not the old 480).
`a_full_turn_takes_a_still_root_at_the_crossing_pose` now asserts the
released root's straight travel at its mapped velocity, not the exit plane.
Not covered: the kernel still collapses the step at the crossing (M2's
continuation in the destination chart, with its contacts, and two crossings
in one tick); exit-speed assistance changes velocity, not this tick's
travel; the item/projectile road (`prepare_body_crossing`) is unchanged.

### A chart change erases the target trajectory before projectile contact

The November 21 `reconcile_transit`
(`platformer2d_core/src/movement/authority.rs:172–202`) collapsed
`SweepSample` to the final pose over `[0,1]`.
The runtime orders PlayerSimulation before Combat
(`platformer2d_runtime/src/schedule.rs:83–95`); portal transit is in the former
and projectile stepping is CombatSet::Materialize
(`portal_schedule.rs:132–144`, `combat_schedule.rs:456–468`).

`combat/src/components/features.rs:309–355`, `swept_body_contact`, accepts
that replacement as the target's path. Thus a crossing target is represented
at its final exit pose for the whole projectile query. Pre-crossing contact
can disappear, and a query can see the target before it physically arrived.
The input substitution is visible in source; a specific hit/miss still needs
an integrated witness. Ordinary moving-target CCD tests do not cover it.

That generic transit also committed only the first root crossing. With aligned
static pairs A: x=0 to 100 and B: x=150 to 300, a small body travelling
from x=-10 to x=70 in its original chart should finish at x=320 after
both crossings. One final map through A produces x=170. Canonical cells
can describe both cuts; generic root state and its collapsed record cannot.
Use a budget admitting two crossings when witnessing this case.

**Landed (2026-11-25): contact reads the travel before the crossing.**
Generic transit records the tick's travel up to the root crossing
(`ae::CrossedTravel`: the body's sample cut at the crossing point and
world time, in the chart it left). `clear_crossed_travel` runs before
transit every tick, so no reader sees an older tick's, and the record is
declared rollback-derived (`portal.crossed_travel`). `swept_body_contact`
queries that prefix over `[t0, tau]` and the arrival record only over
`[tau, 1]`. Probe (deleted): a shot where the body was before it crossed now
hits (t 0.15, was a miss); a shot at the exit before the crossing no longer
hits (was a hit at t 0); a later one at the exit hits from t 0.5. The
strike-victim road (projectiles) passes the record, and since 2026-11-27 so
does the boss feature road (`BossTargets`, same system, same tick). At the
initial cut, held-item physics ran before the root transfer and correctly
omitted `CrossedTravel`. M2 moved the transfer into WorldPrep; the item reader
still omits the now-needed prefixes. R3 above owns that current gap and the
history publication cut. M2d subsequently deleted the kernel's old transit
reconciliation route; the next-step seed remains the accepted arrival state.

**Landed (2026-11-25): generic transit takes every root crossing the
budget admits.** After a transfer, the rest of the tick is a straight leg in
the exit's chart (from the mapped crossing point at `tau` to the transfer's
end); `continue_after_crossing` searches that leg for the next root crossing
(not the exit just left) and composes the transfers: one map, the last exit
pair, the input warp of each hop, the final position and velocity. The
hop budget is the portal geometry's (`PortalGeometry::budget().max_hops`), so
the default single hop runs no extra search. Witness
`placement/tests.rs::a_body_crosses_two_pairs_in_one_tick`: the pairs above,
under a composed budget, end at x 320 with the entry velocity; under single
hop the same travel ends at 170 through A only. The kernel still integrates
the whole tick in the entry chart (its material collision already threads
both cuts).

**Landed (2026-11-25): contact reads the legs between crossings.** A chained
transfer keeps each leg it searched, cut at the next crossing
(`TransitStep::Transfer::between`), and `CrossedTravel` holds every leg
before the arrival: the one in the chart the body left, then each between
two crossings. `swept_body_contact` queries each over its own interval and
the arrival from the last crossing on. In the two-pair witness the middle
leg runs from x 100 at tau 0.125 to x 150 at tau 0.75, in A's exit chart;
a single crossing records none.

### Refusal recovery can be overridden by later crossing discovery

`platformer2d_core/src/movement/kernel.rs:182–198` retries a refused motion
with only occupied links, or with every link closed. The accepted fallback
retains the original refusal for diagnosis.
`movement/kernel/tests.rs:1775–1806`,
`a_motion_refusal_steps_with_portals_closed_and_does_not_replay_an_old_sweep`,
sets `max_hops=0` and an unbacked aperture. It correctly records `HopLimit`,
then lets the body fall beyond the closed mouth into empty space, with a
fresh sweep and unchanged material. Its comment states this recovery policy.

The November 21 generic `portal_transit` later collected all room portals and read that sweep
(`transit.rs:476–531`). It had no accepted-link context or body budget input.
Its `PreparedPortalTransfer::new` checked finite body/material payloads, while
the stronger `prepare_body_crossing` at 377–409 checked link membership, hop
budget and rebased occupancy for item/projectile owners. The kernel fixture
stopped before this generic phase, which could rediscover the refused crossing.
The landed receipt below closes that override.

**Landed (2026-11-25): transit keeps the accepted restriction.** A probe of
`transit_step_with_tuning` over the fixture's recovered travel (the same
mouth, the body from y 465 to 600) returned `Transfer` to the exit: the
crossing the kernel refused at `HopLimit` was taken by generic transit.
`SweepSample` now carries `restriction` (`PortalRestriction::Open`,
`Straddled` or `Closed`). The kernel writes `Closed` when it recovers with
every portal closed and `Straddled` when it keeps only the straddled
pairs. Transit reads it: closed is no portal, straddled is only the pair of
the body's `PortalTransit`. Under `Closed` the same probe is `Idle`, and the
fixture's sweep records `Closed`. The field rides in `body.sweep_sample`'s
codec (schema 545). This closes the override; M1's accepted completed-step
history apart from the next-step seed is still open.

### Exact CCD is followed by an incomplete velocity rule

The November 21 `platformer2d_core/src/movement/collision.rs:149–152` filtered native contact
using `hit.map.vector(delta) - collider.displacement()`. Its surface carry
and response at 203–236 also used inverse-vector maps of displacement.
That omitted moving-portal drift and a rotating surface's point velocity;
the M3 receipts below record the correction.

For mapped root displacement `-1` along x, exit drift `+3`, and a stationary
obstacle with normal `-X`, physical motion is `+2` and approaches the obstacle.
The filter sees `-1` and rejects the native hit as separating. This is an
algebraic sign reversal, not a reported runtime tunnel. Later repair would
still fail the intended contact-at-TOI contract.

The geometric moving-frame law already exists in `frame/material_cast/payload.rs:11–31`
and 81–99 (`ContactVelocityFrame`) and `world.rs:1294–1328`
(`MaterialCollider::velocity_in_root`, `velocity_at`). Loose-item response
uses it in `held_items/src/motion.rs:263–288`. Reuse this authority, but first
give its input rates the same derivative clock. The existing helpers do
not establish that unit conversion for their callers.

Receipt (M3, axis filter, 2026-11-25): the axis contact filter now measures
the material point's travel with `MotionAdmission::carry_displacement`
(`frame/thread.rs`). For each link on the hit path it subtracts the entry
surface point's per-tick travel, maps the rest through the link, and adds
the exit surface point's per-tick travel (`ApertureStep::point_travel`,
shared with the transfer's surface rates in `portal2d/src/placement.rs`).
Every term is per tick, the same unit as `delta`, so the example above now
reads `+2` and is kept. A hit with no portal on its path still uses
`hit.map.vector(delta)`. The witness is
`a_moving_exit_carries_its_drift_into_the_contact_frame`.

Receipt (M3, surface carry, 2026-11-25): the swept contact's carry and the
reported `Contact::surface_velocity`, at the sweep and at repair, now use
`surface_step_in_body_chart` (`movement/collision.rs`). That function pulls
the obstacle's per-tick step back with `MotionAdmission::uncarry_displacement`,
the inverse of the carry above. When an exit drifts `+3` into a still wall,
the wall appears to approach the body by 3 in the body's chart, so the carry
holds the body's image on the wall face. Under the still map, the step was 0
and the image sank in by the drift. The witness checks that the two carries
round-trip.

The clock question, read at the writer: one system,
`platformer2d_runtime/src/portal_world/hosts.rs:150-159`, writes a hosted
portal's per-second `vel`/`spin` and its per-tick `step`. Both come from
the same host `shift`/`turn`, scaled by `1/dt` of the simulation tick.
`ApertureStep::sample` keeps those rates across the tick, and
`MaterialCollider::velocity_at` divides the same per-tick displacement by
the caller's `dt`. So the per-second law (`carry_velocity`,
`ContactVelocityFrame`) and the per-tick law (`carry_displacement`) agree
whenever the reader's `dt` is the tick's. The contact comparisons against
`delta` now use the per-tick law, so they need no `dt` at all. Impact speed
reads the body's own velocity against the source normal, as it does with no
portal.

Receipt (M3, still body, 2026-11-25): `sweep_player_axis_clusters` skips
the sweep for a zero axis delta only while `geometry_moves_near` finds no
moving source within reach. That means no block with a velocity, no moving
line other than the body's own carrier, and no moving portal link whose
swept bounds reach the body. Otherwise the still body is swept like a moving
one. The witness `a_still_body_is_met_by_a_wall_that_sweeps_across_it_in_one_tick`
uses an 8 px wall that crosses the body inside one tick and carries it to
the far side. The control (the old unconditional skip) leaves the body at
x 195–225 with the wall at 229–237. The skip remains for still geometry,
which is the common case. The gate costs one grid query over the region
repair already reads.

Receipt (M3, spinning obstacle, 2026-11-25): `MaterialCollider::displacement_at`
gave a rigid line only its translation (`chain.velocity`) and dropped its
`turn`. A bar spinning about a still pivot therefore read as still: its
contacts failed the axis filter as separating, and it tunnelled through a
still body. Its point now also goes round the pivot, at the per-tick rate of
the same law `velocity_at` applies per second. The witness is
`a_still_body_is_met_by_a_bar_that_spins_across_it_in_one_tick` (movement
`slopes` tests). Before the turn term, the body stayed wholly on the bar's
start side. The swinging and lifting plank riders are unchanged.

Receipt (M3, whole step, 2026-11-25): through `step_motion` with no gravity,
a body hangs half through a floor mouth while the exit drifts 3 px a tick
toward a still wall beside the half that is through
(`a_drifting_exit_holds_the_material_through_it_at_a_still_wall`, movement
`wall_collision` tests). Each tick the body is admitted, and it still
straddles the mouth. The far half's edge on the exit side reaches the wall
face and stays there for the rest of the run (x 625.00 with the wall at 625);
the root moves 3 px a tick to pay for the drift. In the control without the
wall, the same drift carries that edge more than 20 px past the face.

Receipt (M3, paced rooms, 2026-11-25): `MaterialCollider::velocity_in_root`,
the surface rate that loose items, projectiles and surface momentum compare
with their own stored velocity, now uses the per-tick law of the kernel's
contact. It takes `step_in_root` (the material point's travel in the tick,
with each mouth's travel taken out by `uncarry_displacement`) and divides it
by the caller's own `dt`. A step has no clock, so dividing by the room's
effective `dt` gives the surface's speed on that room's clock. The old body
mixed two clocks: the surface step over the room's `dt`, plus the mouths'
per-shared-second `velocity`. The witness is
`a_co_moving_mouth_and_body_have_no_relative_speed_at_any_room_pace`. A mouth
hosted at full pace drifts 0.5 a shared tick, and a body in a room at pace 1
or 0.5 keeps up with it. On the body's clock the still block seen through the
mouth moves at exactly the body's stored velocity at both paces, while the
per-second law reads the shared-clock rate (half the body's speed at half
pace). At pace 0 there is no clock to state a rate on: `velocity_in_root`
refuses and divides by no epsilon, and the step still reports the mouth's
travel. Held items keep their frozen-body policy (a frozen item skips its
tick). At pace 1 the two laws agree, as the clock reading above showed.

The guard's deflect chart (`ambition_combat::guard::DeflectChart`) mixed
the clocks the same way. It subtracted the per-shared-second
`uncarry_velocity` from a body's stored velocity. It now keeps the
stationary root step (`uncarry_displacement`) and reads it on each body's own
clock, the `dt` that `tick_guard_states` already uses (proper time scale,
dilation, room freeze). Two tests had modelled a moving mouth by its
per-second fields alone (frame `velocity`/`spin` with fixed steps), a pair
no host publishes. They now give the matching steps, as
`portal_world::hosts` does, and keep their expected values, because the laws
agree at pace 1: the far-side projectile bounce still gives −26.5, and the
guard's portal rebound tests pass unchanged.

Still open in M3:
- SUP1's changing-support input through a portal. (Status 2026-11-27:
  landed for a cut cell, a cell beyond one, a curve-carried cell and a round
  body in a cut cell, a line on an aperture's own plane and a line reaching
  or leaving one; see S1–S3 below. Only a line on a turning plane reads
  the rigid fit, which is exact when it turns with the plane.) Without portals the
  kernel's contact already reads SUP1's per-point travel (`displacement_at`
  on a deforming line, landed with SUP1). A cell cut by a portal still reads
  the published rigid fit, because the deforming cast does not admit portal
  cells. That is the portal case SUP1's page leaves open under P2/M1/M2.
  Read 2026-11-25 for its size (`MaterialCast::against_deforming_where`).
  The fallback is taken whenever the cast has a `scene`, and every
  admitted link builds one, so even an uncut root cell near a static pair
  reads the rigid fit. The rigid path does not just clip the cell: for a
  line obstacle under a scene it splits the line into the pieces each cell
  may see (`obstacle_scopes`, `CurveCell::line_parts`). The deforming
  case needs that split for a line whose ends move apart, plus the clipped
  cast. A clipped cast alone is exact for a polygonal body: the first
  contact is a segment end on the region's boundary, or one of the
  region's corners reaching the segment, and each moves linearly. Without
  the line split it would change which line pieces a cell sees.

  **Landed (2026-11-26): an uncut root cell under a scene.** `line_parts`
  splits only a line that lies on an aperture's plane, moving with it (the
  portal's own host line). For any other line it returns the cell
  unchanged. So the rigid path under a scene equals the no-portal case for
  a cell with no path, no planes and no curve. `against_deforming_where`
  now admits that cell unless the scene may split the line
  (`Scene::may_split_line`: either pose of the line lies on an enter or exit
  aperture's plane, within a tolerance far wider than the split's own).
  Witness `a_stretching_line_beside_a_portal_is_met_when_its_end_arrives`:
  a pair admitted beside the body gives the cast a scene. The stretching
  line meets the body at t 0.5, where its end arrives, with that end's
  travel (+10). Before, it read the rigid fit, a contact at once. Its
  second case, a mouth on the line's own plane, read the rigid fit until
  the on-plane split below landed; it is now met at t 0.5 too.
  Core lib (942), runtime with `portal` (306) and the app's portal tests
  (53) pass.
  A cell cut by a portal or beyond one landed as S2's clipped cast, and a
  curve-carried cell and a round body in a cut cell as S3 (2026-11-27).
  **Landed (2026-11-27): a line on an aperture's own plane.** A
  deforming line that lies on an aperture's plane, each of its ends
  crossing that plane's normal exactly as the (translating) plane moves
  (`Scene::plane_carrying_line`), is split by the rigid path's
  `line_parts` from its end pose; the split holds through the tick, and
  each piece is read by its ends' own travel (`deforming_in`: the clipped
  cast, or the curved search for a curve-carried piece or a round body).
  A line that leaves the plane, or lies on a turning one, still reads the
  rigid fit. Witness
  `a_deforming_line_on_a_portals_plane_is_read_by_its_shape_motion`: a
  wall flush with a static entry, above the opening, its lower end sliding
  down onto a body that straddles the opening's end, is met at t 2/3, as
  the same wall with no portal. The rigid fit met it at t 1/3, and so did
  the old dispatch (control run with the old `material_cast.rs`: 0.333).
  Core lib (976) and portal2d lib (145) pass.
  **Landed (2026-11-27): a line reaching or leaving an aperture's plane.**
  A line that lies on a plane at one of its poses only is off the plane
  through the open tick, so each cell's planes clip it as any other line
  (`deforming_in`). Only a line on a plane at both poses that no
  translating plane carries, one on a turning plane, reads the rigid fit.
  That is exact when the line turns with the plane, as a portal's host on a
  turning support does. It is approximate only for a line that stretches
  along a turning plane. Witness
  `a_deforming_line_reaching_a_portals_plane_is_read_by_its_shape_motion`:
  a wall 5 px in front of a static entry slides onto its plane while its
  lower end slides down, and is met at t 2/3, as with no portal. The rigid
  fit, which the old dispatch read for this line, meets it at another time
  (the witness asserts that premise).

## Required motion operation

The existing motion owner prepares a bounded sequence of accepted legs.
Each leg retains its interval, departure material, original source curve,
accepted restriction snapshot and contact/crossing outcome. Existing
`SweepSample` and `LinearTravel::Prefix` supply the single-leg primitives.
Keep the no-crossing single-leg case cheap.

At a crossing, end the current prefix at its accepted point and time,
prepare the checked root rebase and its material/payload changes, and
continue the remaining interval in the destination chart. Multiple roots
use the same time and budget accounting. A pose-owned limb remains in its
owner's chart; its carried pieces do not independently transfer the owner.

Keep the completed tick's full path until its simulation contact/publication
readers finish; retain its compact crossing projection separately for views
(M4). Next-step initialization must preserve that history. Explicit relocation
records a discontinuity and the real travel preceding it; it must not draw
a physical segment across the relocation gap.

Full path means compact source/interval/relation provenance and accepted
outcomes, not stored copies of every solver cell. Keep a single leg inline;
share heavy prepared query values only through their exact reader cut. World,
recipient and payload consumers reuse one prepared leg where their meanings
agree, including the root-search result when no crossing was found. Prefix
reuse must preserve the original clock and admit an earlier valid prefix
without requiring a refused suffix. The delivery plan owns the
[preparation and specialization contract](portal-parts-similarity-and-chirality.md#reuse-preparation-and-specialize-execution).

Bind history to the body occurrence, simulation tick/rollback generation and
accepted aperture snapshot. Store the maps or stable directed identities
needed to interpret it without resolving against a later topology. The
delivery plan's topology owner defines those identities and edit lifetime.
Do not persist array positions as cross-tick or rollback identity.
An aperture born or edited after integration has an explicit effective cut.
Earlier legs and full-tick contact queries use the topology valid during
their intervals; a new aperture cannot retroactively exist for the whole tick.

Commit root state, material, accepted path and crossing publication together
at the motion owner's declared commit cut. Refused candidate legs publish
no crossing or unaccepted contact consequence. Previously accepted prefixes
may remain where the owner's existing policy permits; a refusal must not
silently undo their results or publish a successful later leg. Lifetime/age
advancement follows its explicit owner clock.

The later portal phase projects accepted overlap, input and cue facts. It
does not discover a new physical trajectory from completed endpoints or
reopen links excluded by the accepted fallback. Keep the existing playable
refusal recovery and explicit portal-close eviction policy. A numerical
failure does not itself prove a physical wall or authorize a shared topology
edit. A named narrowed recovery is per operation, retained with its accepted
history; its cost containment and meaning survive the migration.

## Driven aperture motion is admitted before the host commits

Body motion is not the only source that changes material occupancy. A moving
host can translate or turn a portal into an invalid placement for material
already through it. Keeping the same connection incarnation does not prove
that its new trajectory is admissible.

`crates/ambition_platformer2d_runtime/src/portal_world/hosts.rs::refresh_hosted_portal_frames`
consumes published host motion and writes the aperture pose, velocity and
step. The November 21 source had no material admission before that host
writer. C5 later added the host admission boundary; see the M2e receipt.
The contract remains: the material owner checks proposed host/aperture
travel and affected occupancy, and the host's motion law consumes the
accepted result or refusal. Host, aperture and material commit together.

On refusal, retain a valid combined state or accepted prefix, or use an
explicitly admitted close/eviction policy. Never move the host and silently
freeze or detach just its portal. Ordinary obstacle response and portal-close
eviction remain distinct. This constraint applies to the existing host
motion owner; it does not require a new universal force solver.

For a changing support admitted as a portal host, the proposal must also
name the same material place. Current `PortalHost::Line` stores world arc
distance: `attribute_line` records it and `point_on_line` reuses it on the
new chain, clamping at the end. On a line stretching from `[0,100]` to
`[0,200]`, an attachment at material `u = 0.75` must move from x=75 to x=150;
the current distance lookup stays at x=75. Atomic admission alone cannot
repair that input.

Bind that host center to SUP1's stable surface occurrence and source place,
and derive its position, normal and point-motion interval from that place.
The point rate must include local shape motion; a midpoint rate is not
enough. Keep the proven rigid host path. Until the changing-host binding
and trajectory exist, do not admit that host capability through a rigid
fallback. Material attachment does not decide whether opening width or
lift scales: keep the selected portal sizing and lift policy explicit.
If the opening no longer fits, use admission/refusal or a separately
authorized close, never slide it to another material place. This is a
conditional SUP1/P2 obligation; local SUP1 can land first.

**Landed (2026-11-25): a line host binds the material place.**
`PortalHost::Line` now names `segment` and `fraction`, SUP1's place on a
line, instead of a world arc distance. On a line whose shape changes
(`shape_before`), the portal moves by its own point's travel
(`SurfaceChain::travel_at`), and turns by its segment's change of angle
about that point, not by the rigid fit. A rigid line keeps the proven
velocity, turn and pivot path. A segment that no longer exists, or has
no length, closes the portal as a vanished host does; it is not slid to
another place. Witness:
`a_portal_on_a_stretching_line_keeps_its_material_place`. The line goes
from x 0..100 to 0..200, and the portal at u 0.75 goes from x 75 to x 150,
with a step of +75 from x 75 and no turn. The spinning-plank host test and
the three spinning-exit projectile transits still pass. Still open here:
proposal/admission before the host writer commits (a refused trajectory
keeps the combined state), and opening fit on a stretch, which the place
binding does not decide.

Which of the host, the portal and the material gives way on a refusal was
ruled on 2026-11-26 (Q187): the general [crushing and obstruction
response](crushing-and-obstruction-response.md), with no crush rules of
the portal's own. The host's motion authority meets the body's
resistance; the portal is not closed by default. The admission boundary
is its stage C5, which needs C1 and C3.

## Shared kinematics, distinct movement policy

At a contact point and time, velocity obeys
`v_physical = L v_source + drift(point,time)`.
Entry/exit surface motion and imposed source turn contribute to drift.
Use the same checked contact witness for approach eligibility, impact speed,
surface carry and response. Unit directions, normals and carried vectors
retain their own transformation laws; drift is not added to a direction.

World-selected gravity direction and explicit world fields retain their
meaning. The [scale-relative gameplay contract](scale-relative-gameplay.md)
converts canonical body gravity response once before publishing a resolved
world frame. Body-carried acceleration is converted at creation or chart
transfer, not multiplied by cumulative scale on each read. Preserve each
movement owner's declared
integration law: the current projectile age and force kick happen once per
tick. A leg loop must not apply the full force kick, timers or ability ticks
again. If a policy samples forces between legs, it states those sample cuts
and integrates only their actual remaining duration. No global force solver
or analytic-trajectory mandate is introduced by this plan.

Axis stopping, crawler attachment, surface momentum, item bounce and
projectile interception keep distinct response policy and private state.
They share event chronology, material validity and contact-frame kinematics.
Keep `step_motion` as the kernel gateway. Do not add player/AI dispatch or
force all bodies through one integrator law.

### One chronology does not give rates the same unit

Static review at `6d100f9d9e0d` exposes a present boundary:
[platforms advance](../../../crates/ambition_platformer2d_world/src/platforms/simulation.rs)
with `WorldTime::sim_dt() * RoomFreeze::scale_in(room)`, while the
[host adapter](../../../crates/ambition_platformer2d_runtime/src/portal_world/hosts.rs)
divides their displacement by unscaled `sim_dt()` for aperture velocity.
[Loose-item flight](../../../crates/ambition_held_items/src/motion.rs)
integrates stored velocity with room-effective `dt` and also passes that
duration to `MaterialCollider::velocity_in_root`. The latter divides surface
displacement by its caller's duration before combining it with aperture
drift. A normalized contact time in `[0,1]` does not make these rates
compatible. This boundary matters with several live rooms, where
[`RoomFreeze`](../../../crates/ambition_platformer2d_shared_tangle/src/lifecycle/room_pace.rs)
keeps room pace separate from the shared clock.

For one shared second at room pace `0.5`, a stored native body speed of
100 produces travel of 50. A co-moving hosted aperture also travels 50,
but publishes speed 50 per shared second. Their common-clock relative
speed is zero; subtracting the raw stored speed and aperture rate invents
a relative speed of 50. This is an algebraic contact witness, not a claim
that co-moving roots spontaneously cross.

Retain each native phase/effective-time mapping on the accepted interval.
Before combining body, support, imposed-turn and aperture rates, express
each as a derivative with respect to one named comparison clock `T`.
For a constant native pace `alpha = dt_native/dT`, its local contribution
is `v_T = alpha * v_native`. Use the accepted trajectory's derivative for
the full point motion: external carry and changing support motion remain
separate contributions. Do not multiply an already resolved shared-clock
rate by room pace again. Normalized TOI remains an interval coordinate.

The native owner converts an accepted response back to its stored units
only where that conversion is defined. At zero native pace, no epsilon
division can recover a native rate from external carry. Preserve the
owner's frozen-body policy and stored continuation; a stopped local clock
does not by itself forbid its support from carrying the body. A zero-duration
shared interval is a stationary sample or an admitted discontinuity, not
nonzero continuous travel. If root transfer changes the native clock, its
owner must state whether native control speed or common-clock motion is
preserved; a coordinate rebase must not silently choose that product rule.

This correction preserves native action clocks, room pace and integration
policy. It needs no clock registry or global scheduler. Keep an identity-pace
direct path and the existing static/affine geometry specializations.

## Bounded delivery packets

### M1 — Preserve accepted history and restriction context

Expose the completed-step history separately from the next-step seed, using
the existing record/prefix primitives. Bind narrowed refusal recovery to
that accepted operation. Carry source-frame contact facts through readers.
Extend the max-hops-zero fixture through real transit: the recovered body
must not transfer or emit a crossing. Its admitted control still crosses.
Delete generic transit's authority to override the accepted restriction set.

The restriction half landed 2026-11-25 (above, "transit keeps the accepted
restriction").

**History and seed, read 2026-11-26.** The two are already separate
records:
- The next step's seed is the body's `BodyKinematics` at phase entry (pos,
  vel, material).
- The completed step's history is its `SweepSample`, plus the
  `CrossedTravel` legs of any crossing:
  - The kernel writes the sample from phase entry to phase exit on every
    invocation, early returns included (`write_sweep_sample`), so a stepped
    body never keeps an older tick's path.
  - Transit clears the crossing legs every tick before it writes them.
  - Post-kernel authorities (`carry_body`, `constrain_body_pose`,
    `reconcile_transit`) extend or collapse the path to where they put the
    body.
- An explicit relocation is the remaining case. It leaves `curr` (where
  the real travel ended) apart from the live `pos`. That gap is the
  recorded discontinuity: `SweepSample::ending_at(pos)` refuses to place the
  path at the live pose, so no reader draws a segment across it.

A census of every non-test file that names `SweepSample` (50 files) looked
for readers of the path's geometry (`prev`, `delta`, `touches`,
`material_cast`, the end/start boxes) without that guard. Most of those
reads are guarded, read the record itself (`prev → curr`: the geometry
observer, the crossing legs, the righting proposal, the kernel's own gate
in the step that wrote it), or are unrelated methods of the same name.
One reader placed the step at the live pose unguarded:
`mount_backs_are_ground` published a mount's ground with velocity
`curr − prev` wherever the mount now stands. After a relocation that was
ground travel that never happened, ending at the new place, and a rider
was carried along it. It now publishes the step only when it
`ending_at(mount.pos)`, and zero motion otherwise. A probe (deleted) gave a
stepped mount's ground +10 with and without the guard, and a relocated
one (sample ending 20 short of the mount) +10 before and 0 after. Mount lib
(21) and the app's mount tests pass, except
`smash_ride::a_mounted_launch_carries_the_same_travel_as_an_unmounted_one`.
It fails on this VM with the change set aside too: the opening ceremony
waits for entry music this VM has no registry for.

Still open in M1:
- binding the history to the simulation tick and the accepted aperture
  snapshot. The sample has no tick stamp, so a body that skips the kernel
  for a tick (not through an early return) keeps the previous path. For
  players and actors that does not happen inside the step:
  `ambition_characters::actor::step_body` sends every arm through
  `step_motion`. Out of play, held in place, collapsing and in hitlag, it
  runs with `dt` 0, which writes a zero-length sample at the pose. A skip
  is then a whole-system one (a gated schedule), whose readers are gated
  with it. The other steppers (2026-11-26):
  - Projectiles (`ambition_projectile_combat::systems`) write a sample on
    every arm. A held room scales `dt` to 0 and still writes. The one exit
    that writes none is a shot whose room is not live, and that room's
    readers do not run either.
  - Loose items (`ground_item_physics`) skipped a held room's item before
    their reset, and so did the settled-item step. A held item kept its
    last step as "this tick's" path for as long as the hold lasted. It now
    records a zero-length sample at its pose, as an actor does at `dt` 0.
    A probe (deleted) set a held item's sample from x −20 to 80, with the
    item at 80 and moving at 2 000. After one held tick the sample was
    80 → 80 with the fix; without it, the 100 px path survived. Held-items
    lib passes (61; 63 with `portal`).

  What remains is tying the sample to the accepted aperture snapshot;
- carrying source-frame contact facts through readers.

### M2 — Continue the kernel at its actual chart-change events

Use the prepared prefix/rebase primitives inside the kernel operation.
Adopt the same history in established item/projectile motion while keeping
their response, force and contact-budget rules. Witness a mid-tick moving
exit and two static root crossings, with exact final position and velocity.
Delete completed-endpoint remapping and chart-change history collapse.
Include a hosted aperture whose proposed motion makes carried material
overlap a solid. Admission must reach the host before commit; the refused
control preserves the combined state and never leaves the aperture behind.
(The admission half is
[crushing C5](crushing-and-obstruction-response.md#stages).)

**Size of the remaining error, derived 2026-11-26 (not measured).** Today the
kernel integrates the whole tick on the entry side. Generic transit then
carries the rest of it across with `at_crossing_completed`. It maps the
crossing point, sends the leftover travel through the map's linear part,
and adds each aperture point's own rate, so a moving or turning pair is
already continued from the crossing. What it cannot undo is the policy
the kernel ran after the crossing. For the last fraction `r` of the tick,
gravity (and drag, input and max-fall clamping) acted in the entry
chart's frame, and the map then turns that change with everything else.
The figures below use `GRAVITY` 2 250 px/s² and a 60 Hz tick, for a body
in free flight (no contact on the exit side in the rest of the tick).
- **A quarter-turn pair** (floor to wall): the rest of the tick's gravity
  change in velocity, `g r dt` = 37.5 `r` px/s, comes out sideways instead
  of down. The error is `√2 × 37.5 r` ≈ 53 `r` px/s (up to 53 px/s for a
  crossing at the start of the tick). In position it is
  `√2 × ½ g (r dt)²` ≈ 0.44 `r²` px.
- **A half-turn pair** (floor to ceiling, mirrored): the change comes out
  reversed, an error of 75 `r` px/s.
- **An aligned pair** (same orientation): none.

Contact on the exit side in the rest of the tick is found through the
admitted cells, but in the entry chart's policy. A support it finds there is
read as the entry side's ground. The witness the packet asks for needs a
crossing early in the tick through a quarter-turn pair. Its exact answer
is the crossing point's map, then free flight under exit-side gravity for
`r dt`.

### Staged plans for the large packets (2026-11-26)

Jon (2026-11-26): the large packets get staged plans with regression tests,
and their size is no reason to leave them untouched. Each stage below lands
alone, with its test, and keeps the existing portal suites green. Only M2e
waits on other work ([crushing C1 and C3](crushing-and-obstruction-response.md#stages)).

**M1 (what remains).**
- **M1a — stamp the history with its tick.** The `SweepSample` records the
  simulation tick that wrote it; a reader that wants this tick's path
  checks the stamp. Test: a body whose stepping system is skipped for a
  tick keeps an old-stamped sample, and the geometry observer and a
  mount's ground read no motion from it.
  *Done 2026-11-26 (schema 550).* `SweepSample::tick` names the step;
  `integrate_sim_bodies` stamps it on both roads beside `BodyStepStamp`
  (the kernel itself writes `0`, so a scratch body names no step), and a
  pose carry keeps the stamp of the record it extends. Readers ask by
  number with `SweepSample::of_step`: the room zones read this step's path,
  and a mount's ground, built before the bodies step, reads the step before.
  Witnesses: `rooms::tests::a_path_left_by_a_skipped_step_crosses_no_zone`
  (session) and `back_tests::a_mount_whose_last_step_was_skipped_moves_no_ground`
  (mount), each with this step's record as the control. Other readers of the
  record (hazards, feature contact, snag, held items, transit) still use
  `ending_at` alone; each moves to `of_step` when its writer population is
  stamped (items and projectiles write `0` today).
- **M1b — bind the history to the accepted aperture snapshot.** A crossing
  records the pair snapshot (revision and pose) it was admitted against.
  Test: an aperture that moves after the step leaves the crossing's record
  on the snapshot it crossed; a rewind restores record and snapshot
  together.
  *Done 2026-11-26.* `publish_portal_apertures` keeps the pairs it built
  `BodyGeometry`'s links from as `AdmittedPortals` (derived, written each
  tick before the bodies step, from the placed portals a rewind restores),
  and `portal_transit` crosses through that snapshot instead of collecting
  the live portals again: one snapshot for the step and its crossings, so
  a pair that moves, opens or closes after the step cannot give a crossing
  a pose the step was not admitted against. Witness:
  `body_contract_tests::a_crossing_comes_out_of_the_exit_its_step_was_admitted_against`
  (the exit is moved 400 px between publication and transit; control: no
  move, same arrival). Fixtures that ran transit alone now publish first.
  Items and projectiles still find their crossings from the live portals
  of their own step; that moves with M2c.
- **M1c — source-frame contact facts.** A contact keeps the chart it was
  met in through to its readers. Test: a support met on the exit side
  reports the exit chart's normal and surface velocity.
  *Done 2026-11-26.* `Contact::met` (`MetThrough`: first link, hops, and
  the point, normal and surface motion where the surface is) is written by
  the kernel's sweep and repair contacts whenever the material met the
  surface through a path; `point`/`normal`/`surface_velocity` stay the
  root-chart facts the response is solved in. `Contact::physical()` is the
  reader for anything placed on the surface: the wall-arrival dust now
  sits at the wall, not behind the near wall. Scripts read the same facts
  as `world[i].met` on `ambition.body.contact@4`. Contacts are not
  rolled back (the step derives them), so no codec change. Witness:
  `wall_collision::a_support_met_through_a_turned_pair_keeps_the_exit_charts_facts`
  (a floor mouth to a wall exit a quarter turn away: the root normal faces
  up, the met normal faces the exit, the met motion is the sliding
  block's; control: the room floor carries no `met`).

**M2 — kernel continuation at chart changes.**
- **M2a — continue the rest of the tick in the exit chart.** Integrate to
  the first chart-change event, map, then run the remaining `r dt` under
  the exit side's policy (gravity, drag, input, max fall). Test: an early
  crossing through a quarter-turn pair ends at the crossing's map followed
  by free flight under exit gravity, exactly (the derived 53 `r` px/s
  error above goes to zero); the aligned pair is unchanged.
  *Done 2026-11-26.* The kernel owns the crossing of a body it steps.
  `MotionAdmission::span` (`StepSpan`) says which part of the tick an
  operation covers and whether the kernel moves the root (`Reroot`: the
  links closed to the body, the exit assistance). With it, `try_motion`
  probes the whole window, finds the first admitted root crossing on the
  probe's path (`MaterialCast::crossing`, the primitive transit used), steps
  the window up to it, moves the root at the crossing point with the
  velocity the policy reached by then (`RootTransfer::through`, moved into
  core and shared with `PortalTransfer`), releases the departure facts
  (`release_departure`), and steps the rest of the window in the exit's
  chart, crossing again up to the hop budget. Each part is an ordinary
  step over its own window: the material casts and the end-of-step repair
  read the world and the links at that window's times, and the record
  (`SweepSample::time`) is the arrival leg. The step reports each crossing
  (`FrameEvents::chart_changes`: link, pose, time, point, transfer, the leg
  before). `BodyGeometry` asks for this in the portal app
  (`set_kernel_reroot`, links of a `PortalBackside` pair closed), and
  `portal_transit` publishes a kernel body's crossings (latch, straddle,
  message, `CrossedTravel`, carried acceleration) and searches none of that
  body's travel itself. Through a pair that mirrors the run, the
  held run and facing intent are mirrored for the part after the crossing,
  the rule the seat's `PortalInputWarp` applies from the next tick (caught
  by `portal_similarity_slice`: unwarped, a held body turned round
  mid-step). Items and projectiles keep the old road
  until M2c. Witnesses: `movement::tests::chart_change` (a quarter turn
  ends where the step up to the crossing, the map and the rest of the tick
  in the exit chart put it, and falls `g r dt` down there; the aligned
  pair gives the mapped whole step exactly; with no `Reroot` the kernel
  crosses nothing) and
  `body_contract_tests::transit_publishes_the_crossing_the_kernel_took_and_takes_none_of_its_own`.
  Limits: geometry the kernel reads other than through a cast (a block's
  box) is at the tick's end in both parts; the frame's carried
  acceleration is not turned for the part after the crossing; the exit
  side's frame is the body's frame for the step (pairs are in one room).
  *Corrected 2026-11-26 (with M2d):* a step kicks the velocity, then
  drifts at it, so the velocity a body keeps is its velocity at the middle
  of the tick, and each part of an interrupted step ends half a part behind
  the crossing. Mapped as it was, a floor-to-floor loop lost one tick of
  gravity (`g dt`) per crossing, and a 400 px drop came back up 378 px:
  the old road's mapped overshoot had balanced the same loss on average.
  The kernel now brings the velocity to the crossing before the map (the
  step's own change per tick, measured by the whole-window probe, over the
  half tick to go) and back to the middle of the tick after it, by the same
  change: the body's frame is the same on both sides. A 400 px drop comes
  back to 400 px. Only a free step is read so: a step the probe found held
  or touching had its velocity changed by contact, not by an acceleration
  (read as one, a walk across the lab's slope pair overshot into a refused
  cast; `portal_lab_usable::a_body_can_return_through_the_authored_slope_portal`). Witnesses: the content energy audits
  (`floor_floor_bounce_conserves_crossing_speed_over_many_transfers`, the
  three `floor_floor_round_trip_*`), now run on the kernel's own crossing.
- **M2b — two crossings in one tick.** Test: a body that goes in and out
  of two static root pairs in one tick ends at the exact composed result.
  *Done 2026-11-26* with M2a: the part after a crossing is itself an
  interruptible step, up to the admission's hop budget. Witness:
  `chart_change::a_body_crosses_two_pairs_in_one_step` (A at x 0→100 and
  B at x 150→300: crossings at τ 0.125 and 0.75, the end 20 px past B's
  exit; control: A alone, 70 px past its exit). Under a single-hop budget
  the material cast through A that reaches B's mouth is refused and the
  existing refusal recovery closes the portals, as before.
- **M2c — the same history for items and projectiles**, each keeping its
  own response, force and contact budget. Test: a projectile and a loose
  item through the quarter-turn pair match their analytic continuation.
  *Done 2026-11-26.* Both roads already cut their tick into legs at each
  root crossing; what they turned with the map was the tick's whole change
  of velocity, integrated before the first leg. At a crossing each now
  takes back the change still to come (`rest` of the tick) before
  `prepare_body_crossing` and gives it again after the transfer, in the
  exit's chart: an item its fall at its exit scale (`falling`), a
  projectile its gravity and the acceleration it carries, as mapped there
  (`ProjectileGameplay::velocity_rate`, which `tick` now uses too). Each
  keeps its own response and contact budget. Witnesses:
  `held_items motion::tests::an_item_through_a_turned_pair_falls_down_after_the_crossing`
  and runtime `a_falling_shot_through_a_turned_pair_falls_down_after_the_crossing`
  (a floor mouth to a wall exit: the fall before the crossing comes out
  along +x, the rest of the tick falls down). The app test of a scaled
  crossing now states the kick split at the crossing instead of all of it
  mapped (`a_projectile_spends_remaining_time_once_after_a_scaled_root_crossing`).
  Both read their velocity as the middle of the tick's, as the kernel does
  (the M2a correction): the map takes the velocity at the crossing, and the
  exit side's change brings it back to the middle of the tick.
- **M2d — delete the old paths.** Completed-endpoint remapping and
  chart-change history collapse go once M2a–c pass.
  *Done 2026-11-26.* Transit moves no root. The census of bodies whose
  travel transit still crossed found one shipped user: a settled item its
  platform carries (`carry_or_wake_settled_items`), which now takes the
  crossing in its own step as a flying item does (`prepare_body_crossing`,
  `commit_body_transfer`; the rest of that tick it waits at the exit, and
  its support being behind it, it wakes into flight). Projectiles and
  pickups write zero-length records, pose-held bodies take the held road,
  and every `MotionModel` body is the kernel's. Deleted:
  `swept_crossing_step`, `continue_after_crossing`, `transfer_step`,
  `PortalTransfer::at_crossing_completed`, `TransitStep::Transfer`,
  transit's own commit branch, `reconcile_transited_bodies` and
  `PortalBodyTransited::continued`. `transit_step_with_record` keeps the
  straddle machine; the record says only which pairs the step admitted.
  Tests that drove the old road through bare test bodies run through
  `test_owner::cross_recorded_steps` (feature `test-owner`, dev only), a
  motion owner that takes a recorded step's crossing the way items and
  shots do; tests of crossing detection and transfer math call
  `first_portal_crossing_through` and `PortalTransfer::at_crossing`; the
  content energy audits step the real kernel with the pair admitted. Three
  tests of the old road alone went: a stopped body's entry momentum, a
  cooldown rescue of a deep crossing, and the two-pair chain (the kernel's
  `chart_change::a_body_crosses_two_pairs_in_one_step` holds it). In the app
  suite, the bare body sent through the lab pair with no owner went (shots
  are witnessed crossing it by the chain and remaining-time tests), and the
  lab G spinner's full-turn test now asserts the cast every owner takes a
  crossing from (`first_portal_crossing` over the recorded turn). Witnesses:
  `placement::tests::transit_takes_no_crossing_from_a_record` and held
  items `a_settled_item_its_platform_carries_into_a_mouth_comes_out_of_the_exit`.
- **M2e — host admission before the aperture writer commits** (crushing
  C5, after C1 and C3). Test: the refused control keeps host, aperture and
  material in one combined state.
  *Done 2026-11-26* as [crushing C5](crushing-and-obstruction-response.md#stages):
  the portal layer publishes each straddling body's part through the pair
  before platforms advance, a host that may stall admits its move against
  it, and the aperture follows the host's accepted delta, so host, aperture
  and material commit together. Witness:
  `portal_world::tests::a_yielding_host_stalls_on_a_body_whose_far_side_meets_a_solid`.

**SUP1 through a portal cell** ([SUP1](slopes-feet-ride-surfaces.md#sup1--keep-a-changing-supports-material-motion)).
- **S1 — split a deforming line at an aperture.** The line's material place
  (segment, fraction) on each side is mapped through the pair. Test: a
  stretching line cut by a static portal; a body standing across the cut
  keeps its material place on both sides.
  *Split landed 2026-11-26:* `SurfaceChain::without` gave every piece the
  whole line's `shape_before`, so a piece usually read as rigid (its point
  count differed) and, when the counts matched, paired its segments with the
  wrong history. Each piece now carries its own history, the cut points at
  the same place along the same segment as the tick began
  (`a_cut_changing_line_keeps_each_pieces_material_history`). *Rider landed
  2026-11-27:* a body standing on either piece beside the hole is carried by
  its material place exactly as on the whole line
  (`a_rider_beside_the_cut_keeps_its_material_place_on_both_sides`). S1 is
  done.
- **S2 — carry and swept bounds in the cut cell** use the shape motion
  (`shape_before`) on each side. Test: a rider on the stretching line
  crosses the portal and keeps its material point; the deforming-segment
  cast finds the same contact time on either side.
  *Cast landed 2026-11-27:* a cell a portal cuts, and a cell beyond one,
  reads a deforming segment by its shape motion, clipped to the piece the
  cell's (moving) planes keep (`clipped_deforming_segment_cast`): an end or
  a body corner where the cell keeps it, a cut point reaching a face, and
  the piece appearing over the body (an end crossing a plane, or the segment
  passing the corner where two planes meet). With equal end motion it
  answers the cut translation cast
  (`a_clipped_deforming_cast_with_equal_end_motion_is_the_cut_translation_cast`,
  600 random cut cells, also run at 6000); a cut root cell meets a stretching
  end half way through the tick where the rigid fit arrived at its end
  (`a_cut_root_cell_reads_a_stretching_line_by_its_shape_motion`). A line
  on a portal's plane landed 2026-11-27 (S1's receipt above); a
  curve-carried cell and a round body in a cut cell landed under S3.
- **S3 — a curve-carried cell** (a curved support on a moving host)
  through a portal. Test: the GNU hump's material place survives a crossing.
  *Cast landed 2026-11-27.* A cell carried on a curve (beyond a turning
  pair) read a deforming segment by its rigid fit. The curved interval
  search now takes its obstacle's motion as a parameter (`curved::Motion`):
  the rigid pose as before, or a segment whose two ends each travel
  straight (`Deforming`, bounded by its faster end against the cell's
  material variation), so `against_deforming_where` follows the ends there
  too. Witnesses: `a_curve_carried_deforming_cast_with_equal_end_motion_is_the_rigid_curved_cast`
  (200 random segments beyond a pair turning 0.6 rad: every contact time
  agrees within 1e-6, and the two motions refuse exactly the same grazing
  cases) and `a_curve_carried_cell_reads_a_stretching_line_by_its_shape_motion`
  (one end sweeping up through the far part is met when the search says,
  where the rigid fit read another time). The first version built the
  segment's bounding planes in `f32`; near x 100 that widened the bound by
  ~1e-6, so a near-grazing interval could never be excluded and refused
  with `Precision`. The planes are built in `f64` (`segment_planes`).
  Core lib (973), runtime with `portal` (311) and the app's portal tests
  (52) pass. Not run: the GNU hump
  itself crossing a portal in the game; this is the cast the world's chain
  contact calls (`World` → `against_deforming_where`).
  *Round body in a cut cell, same day.* A circle in a cut affine cell goes
  through the same search (`a_round_body_reads_a_deforming_line_in_and_out_of_a_cut`:
  300 random segments, uncut ones against the exact deforming cast,
  cut ones with equal end motion against the cut translation cast). Its
  first run found the translation cast itself wrong for circles. A circle
  met on a segment's interior was rejected, because the contact lies on
  the segment's other side by construction and the one-instant window
  test refused it by a rounding step. The cast then reported the cut point
  or an end, about 1e-3 of a tick later (t 0.05096 against the true
  0.05005). Every rigid round body meeting a line in a cut cell took that
  road. A face contact on a segment's side now skips its twin plane. A line
  on an aperture's plane landed the same day (S1's receipt above), and a
  line reaching or leaving one; only a line on a turning plane reads the
  rigid fit.

**P5/P6 — observer and capture** ([view/capture
contract](portals-one-transit-for-every-mover.md)). Keep the current
window pixel density, freshness and retained pools; measure CPU and GPU
separately.
- **V1 — observer identity.** Each view (a seat, a multiview split, the
  card view) names its observer, and a window's capture is keyed by it.
  Test: two same-room views each see the portal window from their own eye.
  *Done 2026-11-27.* A room has an eye for each observer that frames it
  (`PortalViewers::publish`; before, the room's first view was its only eye
  and a second view of the room saw the first view's windows). A rig is
  keyed by room, observer and channel, and while its room has the eyes of
  several observers its window carries `PortalWindowFor(observer)`, which the
  renderer maps to that view's projection (`present_portal_windows_for_their_views`
  → `PresentedForView`), so only that view's camera draws it; when the room
  has one eye again the window returns to the layers it rested on. Witnesses:
  `two_views_of_one_room_each_see_the_window_from_their_own_eye` (four rigs,
  each window kept to its observer, the two purple windows made from their
  own eyes; control one observer; the second leaves and its rigs go),
  `a_portal_window_kept_to_one_view_is_drawn_by_that_views_camera_alone`
  (render), and the host's eye test (two views of one room: two eyes, in id
  order). A Medium Portal Lab capture also checks a same-room split at one
  simulation tick. Each view draws its own windows in 2D, side-on 2.5D, and
  oblique 2.5D. Recursion between windows of a shared room stays off.
- **V2 — rolled viewport clipping.** Test: under a rolled camera the
  window clips to the rolled viewport (a pixel test and a capture).
  *Done 2026-11-27.* The camera's sample (`PortalCameraContinuityHostView`)
  now records the view's roll (`roll_radians`, `view_axis`), and a window is
  clipped to the view's rect turned with it (`CaptureCameraFrame::clip`),
  not the unrolled rect around the same centre; its capture frame maps the
  turned rect, so the capture turns with the view. Unrolled, the clip is the
  bounds as before. `capture_scene --camera-roll` pins the roll into the
  sample beside the centre and size. Witness:
  `a_window_under_a_rolled_camera_is_clipped_to_the_rolled_view` (an 800 x
  450 camera at (516, 550): unrolled it cuts the window at y 325; a quarter
  turn shows the whole window, every vertex inside the turned rect, and the
  capture's axis turned). Captures of `portal_lab` at the red mouth rolled
  0°, 30° and 90° draw the window to the corners of its side of the screen.
- **V3 — ordered crossing samples.** A body straddling a moving aperture
  is drawn in both charts at the sample its step used. Test: the two
  halves meet at the aperture on the frame of a fast crossing.
  *Done 2026-11-27.* Bodies are drawn off the tick's end (`PresentedPose`:
  a phase ahead by default, a phase into the last tick when the game
  interpolates), but every portal visual drew a moving opening at the
  tick's end, so a body riding a moving opening was cut, and its far half
  placed, by a plane up to a tick away from where it was drawn. The host
  now says when bodies are drawn (`PortalPresentedTime`, from
  `PresentationPhase`: `1 + phase`, or `phase` when interpolating), and the
  rim, glow, label, window and carry draw each opening at that time by its
  host's step (`presented_portal`: inside the tick it is the step's own
  sample; past the end it goes on at the same travel). The carry names the
  carried link by the links the body stepped through and cuts by the same
  link drawn at that time. A portal its host did not move is unchanged.
  Witnesses: `a_moving_portal_is_drawn_at_its_steps_sample_of_the_presented_time`
  and `a_body_straddling_a_moving_opening_is_cut_where_the_opening_is_drawn`
  (a pair carried 8 px a tick along the entry's normal, the body drawn half
  a tick ahead: the cut picture is the tick-end picture moved 4 px; control,
  the opening left at the tick's end, cuts elsewhere). A film of the lab's
  moving openings (c132/c133) draws each glow on its host.
- **V4 — demand and ready images.** A window draws only an admitted ready
  image, from the existing pools. Test: a new portal's first frame draws
  no stale image.
  *No stale picture landed 2026-11-27:* a window over the capture budget
  shows no view (its rims still draw) instead of its last capture; a new
  rig already waited for its first capture
  (`a_window_over_the_capture_budget_shows_no_stale_picture`: two windows
  drawn, the budget lowered to one, and every drawn window has a current
  capture). A Low-tier capture of `portal_lab` shows rims and no stale or
  blank opaque pane. Admission order landed the same day: rigs
  are offered the budget at the seam first, then nearest to their eye, then
  by channel slot, not in query order
  (`the_capture_budget_goes_to_the_window_nearest_the_eye`). Targets on demand landed
  the same day: a rig over the budget never allocated one, but a rig that
  had captured kept its image for as long as it lived. A rig without a
  capture for 0.5 s now removes its image and the material forgets it, so
  a budget passing between two windows takes no new allocation and a window
  that stays shut holds none (`a_window_without_a_capture_lets_its_target_go`,
  with the held-for-a-moment control; a Low-tier lab capture still draws its
  window). The rig itself (an inactive camera, no target) stays for each
  visible paired endpoint, so its blend and shape go on. V4 is done.
- **V5 — the card view's far-side window**, the remaining card-view item
  ([presentation order](presentation-order-and-25d-rendering.md)).
  *Done (found 2026-11-27, landed with the card view's launch,
  57735294e).* `realize_portal_windows` puts each window's capture mesh and
  texture on the play plane at `PORTAL_DEPTH`, kept in step with the 2D
  window (and hidden while it has no texture, so a V4-released target shows
  no stale picture); its test is in `card_view/portal_windows.rs`. A
  `--card-view` capture of `portal_lab` at the red mouth shows the far side
  beside the pink line in both views. A later Medium capture shows Scout
  straddling the floor opening in both views.

### M3 — Resolve contacts through the complete velocity witness

Migrate the axis contact filter, surface carry and impact calculation to
the existing moving-frame law with rates in the same comparison clock.
Witness an exit driving material into a stationary wall and a spinning
obstacle with a stationary pivot. Preserve
one-way rejection followed by a later valid approach. Delete local velocity
reconstructions. The delivery plan owns canonical rim contact and removal
of the separate AABB snag position writer.

Include the co-moving body/aperture witness above at pace one and half pace
with two live rooms. Common-clock relative velocity must stay zero, while
native stored speed retains its declared meaning. Exercise zero pace under
the existing frozen-body policy, not an invented divide-by-epsilon rule.

Include a stationary body and an admitted moving obstacle. A zero source
axis delta cannot select endpoint-only repair unless the relative geometry
is static under the declared policy. The current `collision.rs` early
return loses that distinction. Keep frozen-body/hitlag clock policy separate.

[SUP1](slopes-feet-ride-surfaces.md#sup1--keep-a-changing-supports-material-motion)
supplies the changing support's source motion. A complete chart-velocity
formula cannot recover scale or local material motion discarded by the
producer. Consume SUP1's point/time/source-location witness at the same
accepted interval; preserve ordinary rigid contact work in parallel.

### M4 — Consume one path in contact and presentation

Use retained target legs for projectile contact before and after a target's
root crossing. Publish a compact ordered crossing projection for views that
may span several simulation ticks. Each observer consumes events through its
own cursor/cut, selected through the same presented body pose, time and branch;
interpolation must not apply a chart change before or after that pose crosses.
Rollback/branch changes and observer retirement explicitly invalidate cursors.
Bound projection retention with explicit history cuts; a lagging observer
rebases at a declared compatible cut. Full collision-query history need not
remain resident for views. Keep gameplay budgets in simulation and exercise
these composed cases with the existing replay tools.

Measure cost on unchanged single-leg traffic and moving/chained portal
traffic. Reuse prepared aperture/scene and contact data within an operation;
avoid reconstructing searches merely to recover their velocity witnesses.
Keep static/affine dispatch and conservative candidate selection. No speedup
is asserted here. CPU simulation and GPU capture cost remain separate.

Completion means root state, material, accepted path, restriction decisions
and physical contact agree on one tick's events for every mover policy.
Passing isolated map or crossing tests alone does not establish that result.

**Landed (2026-11-25): an interpolated view crosses at the crossing time.**
An interpolated view (`CastFramingTuning::interpolate_poses`, Smash's)
drew a body that a pair carried at its exit for the whole presented tick,
so the chart change showed before the body had crossed. The host now
declares a single crossing in the last tick with its projection
(`PresentedCrossing`), built from the body's `CrossedTravel` leg and the
transfer's map:
- the leg up to the crossing, in the chart the body left, over
  `[start, tau]`;
- the crossing point carried by the map (`M_tau(x_tau)`), from which the body
  travelled straight to its end pose over `[tau, 1]`, as generic transit
  moved it.

`PresentedPose` draws the entry side before `tau` and the exit side from
`tau`. The witness
(`interpolated_draws_a_crossing_on_its_side_of_the_crossing_time`) checks
x 5 at a quarter of the tick, the mapped point at `tau`, and x 505 after it.
Its control, a plain warp, parks at the exit.

A chain is drawn leg by leg too (same day): `PortalTransfer` carries where
its last straight leg begins (`arrival_point`, `arrival_time`: the last
crossing point carried by that hop's map), and `PresentedCrossing` holds up
to `MAX_CROSSING_LEGS` (4) legs. The two-pair placement witness now asserts
the chain's arrival (x 300 at 0.75) and the single hop's (x 100 at 0.125).
`interpolated_draws_a_chain_of_crossings_leg_by_leg` draws x −5, x 125 (in
A's exit chart) and x 310 at those quarter-tick times.

**Multi-tick frames (2026-11-25).** A frame that runs several ticks reads
every tick's `PortalBodyTransited`, but `CrossedTravel` holds the last
tick's only, so a crossing in an earlier tick was declared a plain warp and
drawn parked at the exit for the whole presented tick. The message now
carries the step it crossed in (`tick`, stamped from `SimTick` when it is
written), and `declare_portal_pose_warps` declares an earlier tick's warp
as such (`DeclaredPoseWarps::declare_before`). The last tick was travel on
the far side, so the pose interpolates it along the new heading at the
pace it had (`push_warped_before`). A crossing in the last tick keeps its
projection however many ticks the push spans: an interpolated view draws
only the last tick, and the crossing's legs cover exactly that interval.
Before, a two-tick push dropped it. Witnesses:
- `interpolated_draws_an_earlier_ticks_warp_travelling_on_the_far_side`:
  x 494 at phase 0, x 497 at 0.5, against the parked control at x 500;
- the crossing witness's two-tick case now draws the entry side (x 5 at a
  quarter).

Sim-view pose tests: 22 pass. Host tests with `portal_render`: two
integration tests (`every_supported_profile_steps_a_body…`,
`a_second_session_in_one_process…`) fail on a missing resource with and
without this change. They are inherited, as is portal2d's
`the_pair_of_an_entry_that_is_no_longer_admitted_is_released`.

A chain longer than four legs (a tuning past the composed budget's four
hops; no authored tuning sets `max_hops`) no longer parks at the exit
(2026-11-25). `PresentedCrossing::new` keeps the four longest legs, in
order, so the pose stays a fixed-size `Copy` value. Over a dropped leg's
interval the body is drawn where the next kept leg begins. That point is on
its path, in the chart it is drawn in next. A dropped leg is shorter than
every kept one, so a frame rarely samples it. The leg-by-leg witness checks
that a five-leg chain drops its shortest leg and draws that start point.

**Replaced 2026-11-30 (portal review R6).** Sampling a kept leg over a
dropped one is not exact chronology. It drew the body on the wrong side of
that crossing, and it counted fewer crossings ahead than the body had, so
the camera's chart cursor could fold a transfer early. A chain past four
legs now has no projection. Its warp is an explicit cut to the tick's end
pose, with no crossing ahead. The leg-by-leg witness asserts that five legs
give none and four give one.

Extrapolated views draw past the tick's end, so the crossing is behind
them. Only position follows the crossing; the body's turn and material still
change with the tick's pose. No game run was made: the projection is unit
tested, and the host builds it from fields the M1/M2 receipts measured.
**Observers, cursors and the retention cut (2026-11-25).** Two observers
present a body that a pair carried: its own `PresentedPose`, and the
feature row an enemy or NPC is drawn by (`PresentedFeaturePoses`). The row
never read a declared warp. An interpolated view drew a thin-wall hop as
travel through the wall, and a long hop parked at the exit for the whole
tick. `advance_presented_feature_poses` now matches each declared body to
its row by the body's `FeatureId` and live room. It draws that row the
way the body's pose is drawn: the crossing's legs, or an earlier tick's
travel on the far side. It runs before `advance_presented_body_poses`,
which clears the declarations.

Each observer's cursor is its pose's tick, and it consumes the frame's
declarations only when that tick moves. The clear is the retention cut:
a declaration lives one frame, the frame whose ticks wrote it, so nothing
is resident for a lagging observer to rebase onto. Every observer presents
the one frame time. A rewind's resimulated ticks are declared again by
their messages. A resimulated crossing before the frame's last tick is
`Before`, drawn as travel on the far side. That is the same draw a pose
already past it on the same branch would have made, and the right one if
the branch changed. A mispredicted crossing that the correction removes
is caught by the ordinary travel test: the corrected pose is not
reachable by travel, so it is drawn parked, not interpolated across. The
witness is `a_feature_row_draws_its_bodys_declared_crossing`: x 5 at a
quarter of the tick, with an undeclared control row parked at x 510.

Still open in M4:
- ~~cost measurement on single-leg and chained traffic~~ (measured
  2026-11-25, below).
- ~~retained target legs for every projectile road~~ (2026-11-27): the
  boss feature road now passes its target's `CrossedTravel` as the body
  road does. Held-item contact runs before transit, where no leg of this
  tick exists yet (see the M1 receipt).

**Cost of one transit step (2026-11-25).** `transit_step_with_tuning` on the
two-pair fixture of `a_body_crosses_two_pairs_in_one_tick` (four wall
apertures, a 16 px body at 80 px a tick). Release build; 7 batches of 20 000
calls per case; the median batch, in two runs that agreed within 1 %. The
probe was deleted.

| Case | ns per step |
| --- | --- |
| Travel 400 px from every aperture, default tuning | 1 290 |
| The same, composed tuning (`max_hops` 4) | 1 274 |
| One crossing, default single hop | 1 700 |
| A chain through both pairs, composed | 3 800 |

A chained step costs about 2.2 times a single hop, which is about what two
hops plus their leg cost. The finding is the first row: a body that crosses
nothing pays three quarters of a crossing's cost. `transit_step_with_tuning`
asks every usable aperture in turn (sorted, then `MaterialCast::crossing`
for each in `first_portal_crossing_through`, then the begin test's
`material_fits` for each), with no bound test of its own; whether
`MaterialCast::crossing` rejects a distant aperture cheaply inside was not
read. A conservative swept-box test ahead of those queries is the candidate
saving. No speedup is claimed: the probe measures the step alone,
not a tick, and a room has few apertures.

**Candidate selection inside the crossing (2026-11-25).** A second probe
split the cost. Validation was most of it, not the root search.
`MaterialCast::crossing` validated the aperture step (`sample_wide`, 83 ns
alone) and the material map (49 ns) before it looked for a root. So an
aperture whose plane the body moves away from cost 196 ns, and one it
reaches but misses cost 300 ns. With neither the aperture nor the source
turning, `first` decides from two numbers: the root's distance to the
plane at the start, and its rate. `crossing` now computes those first,
with the same arithmetic as `first`. When no root on the plane can come
from the front within the interval, it answers none before validating.
Non-finite numbers do not compare, so they still go on to be refused.
This is a candidate selection: a far aperture's numeric faults are no
longer reported to a body that cannot reach its plane. The material
check now uses `validate_volume_map`, which applies the same checks as
`map_volume` (tested equal in `thread/tests.rs`) without building the
mapped volume and discarding it.

Same fixture, release build, median of 7 batches:

| Case | Before | After |
| --- | --- | --- |
| Whole step, no crossing | 1 374 ns | 739 ns |
| An aperture whose plane is not reached | 196 ns | 16 ns |
| An aperture whose plane is reached off the opening | 300 ns | 297 ns |

A turning aperture or rotating source takes the full path as before.
Core lib (941), portal2d lib (145), runtime portal tests (26) and the app's
portal tests (53) pass. The probes were deleted. The swept-box test is no
longer needed for this case. An aperture whose line the body does reach
still pays full validation; that would need a per-tick prepared aperture
step (`PreparedApertureStep`).
