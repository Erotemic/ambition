# One portal transit, presented in every view

**Status:** PARTLY IMPLEMENTED. Reviewed at `c903d99e8c2e`, 2026-11-29.
V1–V5 are bounded completed receipts; the wider PV1–PV4 contracts below are
not all complete. The [current review](portal-implementation-review.md#r6--present-one-selected-chart-sample)
names the remaining sample/fold and demand-admission corrections.
[Portal parts, similarity and chirality](portal-parts-similarity-and-chirality.md)
is the delivery owner. This page owns presentation handoff, observer geometry
and capture lifetime. [Moving frames](portals-are-moving-frames.md) owns the
motion interval and continuation details; this page does not define another
crossing machine.

## Product contract and current receipts

The maintainer's October 15–25 direction remains binding: every mover uses
portals, arbitrary drawables work without a game-specific portal adapter,
material is drawn on both sides while crossing, and the view has no seam.
An **open window captures every presented frame at every quality tier**.
Quality tiers retain the configured view-matched pixel density and may cap
the number of open captures. An older picture beside current material is not
a valid cheaper open window. The carry's separate byte budget may reduce its
source-image resolution or use material proxies; that is not permission to
reduce window density by tier. The gauge/seam lab and `capture_scene` remain
the existing tools for visible evidence.

| Current mechanism | Keep; do not rebuild it as new work |
| --- | --- |
| Shared `PortalTransit` / `PortalBodyTransited` road | Kernel, loose-item and projectile integrations use the common transfer authority; remaining-time motion is owned by the moving-frame plan. |
| Canonical material partitions and admitted `Sim2` maps | Body, attack and picture geometry share map/cut operations; physical domains and art extents may differ. |
| Universal drawable carry | Top-level Sprite, Mesh2d and Text2d sources are eligible by geometry; explicit families follow their root. No new effect kind needs portal opt-in. |
| Independent family roots and depths | R4 stopped merging independent bodies into one raster source. Preserve their identity, cut root and order. |
| `ClipQuadPool`, reused targets and material proxies | Entities/materials/meshes already persist; same-size targets reuse storage and idle targets retire. The carry's 32 MiB default budget reduces resolution then draws admitted proxies. |
| Per-view camera state and focused scale | The camera resolver adopts `CameraFocus2d::scale` immediately after ordinary zoom easing. Use this once; do not add a second portal scale multiplier. |
| Cached composed-body images | Source images wait for their own GPU work before resting. Readiness is an existing mechanism, not an assumed one-frame delay. |
| V1/V2 observer geometry | Independent eyes in one room have their own rigs/private bindings. Rolled host basis, final output coverage and density reach window clipping. |
| V3/V5 selected consumers | Moving openings use `PortalPresentedTime`; card views publish their window geometry. Body position can select a pre-crossing leg. |
| V4 capture lifetime | Over-budget panes close; targets allocate on demand and retire after 0.5 idle seconds. First capture waits for mesh/pipeline readiness and untouched zero-alpha samples are not exposed. |

Source owners: `ambition_portal2d::{transit,view}`, core `frame::{similarity,thread}`,
`ambition_portal2d_presentation::{carry,clip_material,view_cones}`, and
`ambition_sim_view::camera_snapshot`. The
[November review receipt](../../../dev/reviews/portal-correctness-and-cost-review-2026-11-10.md)
and [GNU limb image receipt](../../../dev/ambition_dev_measurements/summaries/portal-gnu-limb-render-20261111.md)
record completed fixes and their limits. The October seam-lab measurements are
historical controls, retained in Git; they do not certify today's cameras,
multiple views or target hardware.

## One presented chart per observer

**Planned invariant:** a portal window is a projection for a particular observer
through a directed portal path. A room/channel alone cannot identify it.
Two views of one room can have different eyes, facing, viewport, roll and
occlusion. Two paths reaching one endpoint can have different maps and clips.
The endpoint occurrence and topology snapshot come from the topology owner in
[the pair plan](portal-pair-identity-and-aperture.md); rendering must not mint a
parallel pair identity. A new pose does not create a new endpoint occurrence.

The shared presented sample names the observer and scene lifetime, selected
source pose/time, crossing cursor, physical viewport and already-resolved
policy. It keeps the persistent observer chart distinct from the final
projection after shake and finishing zoom. Footprint clipping, source capture
and density use the actual final projection; continuity transports the
persistent chart and applies transient effects once, without accumulating
them into the next anchor. Diagnostic targets and zone names add no authority.

The gameplay visibility eye, body extent and facing are also explicit facts
at the selected source sample. They are not the eased/clamped camera center.
A complete chart must not replace body-eye LOS with camera-origin LOS or
change authored turn-away behavior. These facts and the final projection
travel in one coherent sample, with parallax consuming its declared camera
placement. Resolve a room's portal mode for that observer's room; one
active-room rule resource cannot govern independent rooms correctly.

**V1/V2/V5 receipt:** current `PortalViewers` accepts distinct observers in a
room; rigs retain room, observer and channel. Host capture retains roll, the
capture frame clips in that basis, and final output coverage/density includes
the card view. Parallax copies filter by the rig's room and use its private
binding. Preserve foreground parallax in the main view only. The earlier
first-eye, axis-aligned footprint and cross-room backdrop failures are closed
within these receipts; do not reimplement them from the old case files.

**Remaining:** [R6](portal-implementation-review.md#r6--present-one-selected-chart-sample)
traces a different gap. Body position can use a pre-crossing presented leg
while viewer eye/side, material basis and camera use latest simulation facts.
Resolve those facts and crossing cursor at one selected phase. Room-rule
projection still uses global active-room resources; independent live rooms
need rules resolved for each observer's room. This is separate from V1's
completed same-room identity correction.

## Ordered crossings and explicit cuts

Let `C` map pre-effect screen coordinates into the persistent observer chart
and let `H` be an admitted crossing map. Instantaneous chart continuity of
corresponding points requires:

`C_after = H ∘ C_before`, or `P_after ∘ H = P_before` for the inverse
pre-effect projection `P`.

Transport the complete chart, not just its center. Apply the selected final
presentation effects once on either side of this relation; their intentional
change over time is separate from a chart discontinuity. The existing focused
camera-scale adoption participates in the chart result exactly once.
Overview/director framing is explicit observer policy; it cannot accidentally
inherit a focus-only assumption.

`apply_portal_camera_continuity` currently drains all transfer messages, selects
one previous camera center, then maps **that same center** for each transfer.
It maps the ease target sequentially but overwrites the anchor. Two translations
of +100 and +200 between presentations therefore store C+200 instead of C+300.
Several fixed ticks can precede one presentation even when a mover crosses
only once per tick. Fold the motion owner's ordered admitted transfers once,
using their sampled maps; do not reconstruct the chain from the last pair,
current endpoints or event/query iteration without its declared ordering.

Resolve each view's source pose and crossing cursor together. Fold only the
accepted transitions between its previous cursor and the chosen presented
sample, not every simulation event available. An interpolated pose can trail
the latest simulation crossing; an extrapolated pose cannot invent an
unadmitted transfer. The view's chart, follow target and foreground carry
consume that same fold. Subject binding, scene lifetime and presentation
branch are part of its identity.

Project compact crossing receipts while motion history is available, and
retain them until the relevant cursors consume them or explicitly cut. This
does not retain every contact cell and full tick history for a slow observer.
Bound retention; if a cursor loses its required history, declare the view cut
rather than reconstructing a path from current endpoints.

On a subject/room/session change, an explicit director cut, missing history,
or abandonment of the presented rollback branch, discard the old anchor and
rebase to the accepted presented sample. A body still straddling a
pair is not a request to replay its transfer. Presentation history is derived;
it adds neither rollback authority nor another crossing event.

### Reflection is a policy boundary, not an angle

**Proposed Continuous contract:** transport the full finite `Sim2`, including
scale and reflection, and retain the transported chart parity for this view.
It remains that chart until another accepted map or an explicit view reframe
changes it. This can change reflected presentation; it never reflects the
shared physical world again and never rewrites authoritative controls.

An orientation-reversing map changes the sign of the camera basis determinant.
No continuous nonsingular interpolation can restore an unmirrored positive
basis: the determinant would have to pass through zero. Angle or quaternion
easing cannot provide this transition. Current `CameraChartTransit` carries
only a roll; `camera_roll_for_portal_transit` returns zero for reflected
opposite-wall pairs even though their map flips a tangent coordinate.

[WorldFixed and SubjectFrame](../../systems/camera-reference-frames.md) remain
per-view orientation goals. A policy that also requires an unmirrored result
must explicitly select a **parity-restoring cut/fade/reframe**, with its own
handoff boundary; it cannot describe that restoration as continuous easing.
Which of these a game's Continuous camera does is open as
[Q189](../awaiting-maintainer-decision.md#q189--after-a-reflecting-portal-pair-does-the-camera-show-the-mirrored-world-or-cut-back-to-an-unmirrored-one).
Keep the existing **Pop** option for an intentional camera cut. Do not silently
make a requested Continuous reflection fall back to Pop, and do not infer input
frame from camera parity. The first implementation must represent these choices
explicitly and demonstrate the continuity claim of the selected one.

Retire or replace the unused `view::map_viewpoint_frame` angle-only API rather
than moving production onto it: it omits scale/parity and simply adds angles
even when its view map reflects. Use exact composition of the appropriate
maps; a virtual LOS eye construction and a physical body map remain named
different operations where their definitions differ.

## Capture demand and ready pictures

A desired view, an allocated target, a scheduled capture and a completed
usable picture are distinct. Keep this state in the presentation owner.
Desired work and storage admission precede allocation; readiness gates
exposure or dependent consumption, not allocation. A source producer may
need an allocated target before it can produce a ready picture.
A render dependency may produce the picture before its consumer in the same
presented frame; readiness does not prescribe an extra CPU round trip or a
fixed one-frame delay. A scheduled but unavailable pipeline is not ready.

| State | Meaning |
| --- | --- |
| Desired | The observer/path has a nonempty clipped domain and the authored policy wants a window. No texture allocation is implied. |
| Admitted | Current-frame capture work and storage have been assigned for this projection. Required source images/dependencies are identified. |
| Ready/open | The matching completed picture can be composited for this presented sample. Every open view is current. |
| Non-view/retired | The pane uses the explicitly selected non-view fallback or no window, and releases obsolete dependencies/targets. The physical portal remains unchanged. |

**V4 receipt:** `sync_portal_view_cones` now closes over-budget panes,
allocates targets on demand and releases idle targets. Existing rigs are
sorted by seam priority, distance and stable tie fields. The first-capture
guard waits for required assets/pipelines; the clip shader discards untouched
zero-alpha samples. Preserve these guards and the fresh-window rule.

**Remaining:** [R7](portal-implementation-review.md#r7--admit-all-desired-windows-before-reusing-rigs)
finds that existing rigs spend the budget before newly desired rigs compete.
At cap 1 a far existing window can deny a new nearer one for its first frame;
the next frame can correct the choice. Admit the union of desired windows
before selecting storage. This is not the old stale-open failure.

Admit open work from explicit observer/path demand, with deterministic
priority and required crossing views first. A tier may bound the admitted
open set; excess views must use the declared non-view presentation, never an
uninitialized or stale opaque picture pretending to be a live view. Preserve
current seam priority, including an explicitly accounted temporary capture
allowance if a crossing needs it. Budget loss must not close a physical portal,
remove an admitted material piece, or change collision.

A completed image carries its source scene, observer/path, sampled map,
capture frame and content/dependency version. Publish it only to the request
that still owns those facts. Retirement/replacement, another scene, observer
rebinding or an abandoned branch cannot adopt an old completion. Current
`PortalViewRig::captured` already retains the capture frame and adjusts UVs
when showing a held picture; retain that provenance fact, but remove stale
held pictures as an open-window quality policy. Reuse without a new raster
only when the relevant source semantics are actually unchanged and the result
is equivalent to this frame's capture. Age alone is never such evidence.

### Visibility and nested views

Keep authored Static/Dynamic modes, turn-away behavior and the near-face
opening response. Separate their appearance mask from geometric coverage.
`compute_cone` currently reduces 1/3 aperture sample rays per body corner to
one fraction, then grows a full-aperture trapezoid. Cover only the left end,
then only the right: equal fractions can generate identical windows although
the visible mouth regions differ. Increasing ray count after discarding its
locations cannot recover those regions. This is approximate visibility, even
with the half-plane assist off; avoid calling it exact LOS geometry.

A geometric visibility result retains visible aperture intervals/regions and
maps their clipped beams into the source scene. It can use core similarity
and half-plane operations, with its own sight-blocking policy. It is not a
physical material partition, and art overhangs/visibility do not inherit body
snag rules. Shared immutable room occluder data and spatial candidates replace
per-eye copies and a whole-room AABB scan for every sampled ray. Retain sample
time and geometry revisions so moving hosts/occluders invalidate the right
result; topology identity alone is insufficient.

Each nested view uses the mapped viewpoint and the visible polygon of its
parent. The child mouth must intersect that polygon. Its capture draws before
the parent. The parent capture is the only view that can draw the child
window. The full mapped view sets the backdrop position and its extent along
the world axes. The child capture keeps the pixel grid of the parent target.
The depth limit and the capture budget bound this work. The default depth is
zero.

## One piece geometry, two image sources

The current common carry is the correct fallback for arbitrary drawables.
Its source family, material domain, partition/cuts and transformed output are
the same whether its image comes from a live raster capture or an already
complete local image. This is a producer specialization, not object opt-in.

`declare_portal_body_demand` currently requests composed images for every
animated root in every portal room, and carry then rasterizes each carried
family again. The November GNU witness records 12.125 MiB of carry targets
and 51.2578125 MiB of upstream image-pair descriptors outside that budget;
its six upstream image cameras were already resting. Those are historical
software-renderer resource descriptors, not device timings or a new baseline.

Start with a plain Sprite or existing `DeclaredFrame` whose whole appearance
is represented by its texture, UVs, anchor, flip, tint and alpha semantics.
A completed composed-body image can follow when it proves coverage of the
whole requested family. Unrepresented children, gear, glow, custom materials
or time-dependent shaders retain the universal family capture. Do not merge
independent roots/depths, silently omit an overlay, or recreate per-game
portal renderer branches. Source-domain image bounds may exceed the collider.

World placement and a portal's changing cuts do not by themselves change
local source pixels. Animation, relative member transforms and material/image
inputs do. Reuse the image with those dependencies, then feed the same clipped
material path. Early demand comes from available geometry/appearance facts
before the image producer; asking whether the image already exists to decide
whether to request it recreates the dependency cycle. Preserve first-use
readiness and the explicit proxy/non-view fallback before narrowing the
current room-wide eager demand.

## Shared appearance order and a second rendering consumer

The [presentation composition plan](presentation-order-and-25d-rendering.md)
is selected from the cart, part/effect ordering and 2.5D customers at
`f41218979625`. Keep three facts separate: source appearance order,
observer-relative pane overlap, and pass/capture dependency. A local
appearance's stable rank and occurrence tie must survive projection.
Current carry puts roots in an exit z band. The 2D and card draw passes
order those pieces by the resolved source order. The carry also supplies
numeric depths for hosts that use the default Bevy sort. At equal source
z, those depths use the drawable entity. The free-drawable loop uses
`z <= PORTAL_GROUND_TOP` to exclude the ground, and components to exclude
exit copies and a portal's own parts. Room
props use `PortalFixedScenery`, which keeps them in the
room's draw pass even when an aperture intersects their art. Migrate the
remaining eligibility checks to source roles when changing rank
lowering. It must not be inferred from the new order value.

The carry publishes its admitted parts for rigid native meshes. The card
view clips the triangles against those planes and draws them with the
source material. Mixed families use the same cut for their raster and mesh
parts. An admitted oblique window draws along the observer's view direction
after the portal maps it. The projection keeps the same image coordinates
on the play plane. Cards and native meshes use the same projection. The
side-on view also uses this capture when a native mesh is visible in its
room. Each capture uses the window's size, room mask, and backdrop. The
window uses the 2D image until the 3D capture draws its first image.
The window can read that image in the same frame. The shader samples
the 2D image while the 3D target has zero alpha.

The exit plane extends along depth. An oblique capture draws the mesh
geometry on the visible side of that plane. It uses a clipped mesh when a
draw crosses the plane. The private backdrop fills its mapped view.

The plane and card views use the same nested window paths. An oblique
capture maps its view direction through each aperture on the path. At
Medium in Portal Lab, the side-on view shows a mesh beyond the smaller
reflected exit in one 256 by 600 capture. The plane view uses zero 3D
captures. Keep complete family capture for PV4.
[Portal Lab capture record](../../../dev/ambition_dev_measurements/summaries/spatial-portal-windows-20261205.md)
[Oblique Portal Lab capture record](../../../dev/ambition_dev_measurements/summaries/oblique-portal-views-20261205.md)
[Nested Portal Lab capture record](../../../dev/ambition_dev_measurements/summaries/nested-portal-views-20261205.md)

The first 3D cart pilot can explicitly omit portals. General rollout must
cover two observers of one room and cannot silently omit 3D carried objects.
Do not replace the world's window/foreground composition policy with a
private depth adjustment on each drawable.

## Delivery packets

These are slices of the main portal program, not a second queue.

V1–V5 close their stated observer, footprint, aperture-sample and target-life
cases. In the list below, PV1 retains coherent sample and per-room policy
work; PV2 retains the ordered/full chart contract; PV3 retains R7 and broader
dependency meaning; PV4 retains the complete-image specialization. Do not
treat the historical delete lists as instructions to remove already-fixed
mechanisms again.

1. **PV1 — complete observer binding.** Publish persistent chart, final
   projection/viewport and distinct gameplay eye/facing together. Retain V1/V2's
   observer binding, private panes/parallax and pixel density; finish selected
   phase and governing room rules. Remove mixed live/presented state. Keep
   the same-room/two-room and 90° footprint controls, then compare a body,
   visibility eye and window on both sides of a selected crossing phase.
2. **PV2 — ordered chart handoff.** Consume the motion owner's ordered admitted
   maps with the cursor of the same presented source pose/time. Retain compact
   receipts until consumption or an explicit cut. Carry view state consistently;
   separate full Continuous transport, ordinary orientation response and an
   explicit parity-restoring transition. Delete map-every-event-from-old-center
   and angle-only chart authority. Witness two translations between frames,
   unequal apertures using the existing focused scale, a reflected asymmetric
   landmark, and view rebinding/rollback correction. No physical/input state
   changes because of the camera policy.
3. **PV3 — admitted capture dependencies.** Make desired/admitted/ready/retired
   images explicit before material exposure. Admit demand before allocation;
   gate exposure on readiness. Refresh every open view at its configured
   view-matched density, retire completion receipts by their owner,
   and apply an explicit non-view fallback under pressure. Retain V4's
   demand allocation and closed over-budget panes. Delete the separate
   old-rig/new-rig admission passes. Establish
   depth-one readiness before adding path-derived nested views. An allocated
   but never drawn target must never become an opaque view.
4. **PV4 — reuse local image sources.** Feed a proven complete source image
   through the common cut/map path, leaving universal family capture intact.
   Then reduce eager composed-body demand and redundant raster passes.
   Compare the same asymmetric source with overlays, independent family depths,
   scaled/reflected cuts, first publication and teardown. Delete only producer
   work whose full appearance is already represented.

The existing seam lab measures crossings and grid continuity; app camera and
rig tests cover the source-level examples. Pixel area must be interpreted
through physical scale and camera projection. Record current visible-host
CPU/GPU/resource evidence for the selected slice; the October timings and
November llvmpipe films do not establish hardware frame-time savings.
[Render/VFX R8](render-animation-and-vfx.md#r8---portal-fragment-lifetime-and-measured-render-churn)
and [performance](performance-and-iteration.md) own integration and cost
attribution. Preserve `BodyOwnedDrawableSync` and carry's current-frame
PostUpdate-before-extraction boundary throughout.
