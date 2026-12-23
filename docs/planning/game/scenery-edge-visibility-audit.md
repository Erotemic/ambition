# Scenery edge-visibility audit

Status: **shipped** (2026-12-22) as `scenery edges`
(`tools/ambition_ldtk_tools/ambition_ldtk_tools/scenery_edges.py`; use in
`docs/systems/parallax-backgrounds.md`). It differs from the plan below: the cuts
are measured from the art, so only pictures that are straight by design are
annotated (`art_edges.json`), and nothing went into `prop_sheets.ron`. The
`attach` regions were not built; `scenery audit` tests feet. The calibration
(2026-12-18) follows. Date opened:
2026-12-18.

## Goal

Find scenery-card placements where art edges that should be hidden are
visible, and placements where art that should attach to a surface does not
meet it. The result is a ranked diagnostic report for art direction. It is
not a pass/fail gate. Scenes that look acceptable stay acceptable.

A second, larger opportunity follows from the same metadata: an agent that
places a hillside or a tree can read the constraints at placement time and
compose correctly the first time.

## Facts already verified in the repository

These receipts are from recon on 2026-12-18 at commit `6fb2c70400`.

* The card is `SceneryCardSpec`
  (`crates/ambition_platformer2d_world/src/rooms/specs.rs`), authored as the
  LDtk `SceneryCard` entity and lowered in
  `crates/ambition_platformer2d_ldtk/src/conversion/entity_converters.rs`.
* The spec already carries edge-adjacent fields:
  * `cover`: rects that hold every non-clear texel (art extent).
  * `core`: opaque interior rects. The doc comment calls them an occlusion
    hint. `card_view/spatial_scenery.rs` draws them set back so they hide
    deeper cards, but only for opaque cards deeper than `CORE_BEHIND`.
  * `skirt` and `foot`: the last solid art row stretched below the card box.
    This mitigates a cut bottom edge, but nobody has inspected rendered
    examples to confirm the result looks right.
* Census: 6,315 placed `SceneryCard` entities in five worlds: fantasy (2,684),
  frontier (1,574), math (1,080), magical (597), noodle (380). `cover` is
  authored on 4,244, `core` on 2,756, `skirt` on 2,334, `foot` on 6,303.
  The kinds include the exact cases in question: hill masses, verges, banks,
  ridges, trees, and root curtains.
* Camera geometry is fronto-parallel. The perspective eye distance is
  `height / (2 * tan(fov/2))` with fov 22 degrees
  (`crates/ambition_render/src/rendering/camera.rs`). At one card depth the
  projection is one scale and one translation. Cards at different depths move
  relative to each other when the camera moves (parallax), so a single camera
  position is not enough.
* **Projection equations in the code, resolved 2026-12-18.** Three distinct
depth math forms exist, and they are not interchangeable:
  * `HeadOnEye::scale(depth) = d / (d + depth)`
    (`rendering/parallax/scenery.rs`) is the true perspective scale for the
    head-on parallax view, with positive depth behind the play plane.
  * The card camera is a real Bevy `PerspectiveProjection` (fov 22°) with the
    eye at `CAMERA_DISTANCE = 2000` / `eye_distance()`
    (`rendering/card_view.rs`). True perspective: magnification at offset z
    from the play plane is `d / (d - z)` with z toward the camera.
  * `1 + depth / d` appears once, in `SceneryLayout::migrate`
    (`parallax/scenery.rs`), as a panel-size heuristic for backdrop layer
    sizing. It is the first-order Taylor approximation of the perspective
    scale, and it is NOT the draw-time projection. An earlier draft of this
    plan cited it by mistake.
  The checker must reuse the production projection code (`HeadOnEye::scale`
  for the head-on view, or the same `lens()` parameters as `card_view`), not
  an approximation. One division costs nothing.
* Camera reach is already a first-class concept.
  `crates/ambition_sim_view/src/camera_snapshot.rs` holds the follow-camera
  policy: world bounds, clamp modes, arena clamps, padding. The checker can
  sample reachable camera positions from this policy instead of inventing a
  second camera model.
* Paint order is a total order (`card_view/paint_order.rs`): depth first,
  then vessel draw ties, then entity id. The checker can reuse the same
  ordering rules to decide which card draws over which.
* Prop grounding exists for `Prop` entities only: `support_surface` and
  `support_base` fields, validated at load in
  `crates/ambition_platformer2d_ldtk/src/conversion/prop_grounding.rs`.
  `painted_floor_under` finds the terrain surface below a point. Scenery
  cards have no grounding today.
* Kind-level tuning lives in `AuthoredPropSheet`
  (`crates/ambition_sprite_sheet/src/prop_sheets.rs`), stated in each game's
  `prop_sheets.ron` (for example
  `game/ambition_content/assets/data/prop_sheets.ron`). Card kinds resolve to
  sheets through `prop_asset_for_kind`. This is the natural home for the new
  metadata.
* `game/ambition_app_tools` already has `capture_scene`, which renders a room
  offscreen with the production app composition. It can verify checker
  findings with real pixels.
* A second placement surface exists: layered scene JSON in
  `tools/ambition_editor/scenes/` (camera fov 22, card pos/scale/band). The
  checker should consume the lowered room IR, not the JSON, so both surfaces
  are covered where they reach the engine.

## Design decisions

These come from maintainer feedback on 2026-12-18.

### 1. Two different constraints

| Constraint | Meaning |
| --- | --- |
| `hidden_regions` | Artificial boundaries that normal gameplay should conceal (a cut hillside bottom, a card side seam). |
| `attachment_regions` | Roots, bases and mounting points that should meet a plausible supporting surface. They may stay visible. |

A tree can have visible roots and look correct. A tree can be half-hidden by
a bush and still look like it floats. The two constraints need separate
metadata and separate checks.

### 2. Metadata lives on the art kind, and placements inherit it

The fact that a hillside has a cut edge is a property of the artwork. One
annotation on the kind covers every placement. Placement-level overrides are
allowed for the cases that differ, but the normal workflow is:

1. Annotate the kind once in `prop_sheets.ron` (extend `AuthoredPropSheet`;
   the struct uses `deny_unknown_fields`, so the schema change is explicit).
2. Placements inherit the constraint automatically.
3. The audit checks every scene that uses the kind.

### 3. Regions are normalized rectangles

Use the same grammar as `core` and `cover`: normalized `[x0, y0, x1, y1]`,
y down, before the mirror, separated by `;`. Do not restrict annotations to
the four cardinal edges. Polygons or masks can come later if rectangles are
not enough. Do not build them now.

### 4. Attachment: geometric grounding and apparent attachment are different

Prop grounding fits a `PropSpec` to a named surface chain at load time and
refuses a bad fit. For `Prop` entities, an attachment check can reuse
`PropGrounding` and `painted_floor_under`. For `SceneryCard` entities there
is no grounding today.

Distinguish two attachment outcomes:

* **Geometric attachment**: the region meets real terrain or geometry. This
  matters for gameplay-plane objects.
* **Apparent attachment**: the rendered composition reads as connected, even
  if no surface is under the roots. For background scenery this is often all
  that matters.

A technically floating tree can be artistically correct when a nearer bank
or haze hides the gap. Do not impose gameplay collision semantics on distant
decorative scenery. Decide during the experiment which case the card's depth
and role imply.

### 5. Camera sampling is the main approximation

Projection is exact when the checker reuses the production code (see the
projection receipts above). The approximation is in camera reach: the checker
must sample reachable camera positions, not one position per room, because
parallax changes which occluders cover an edge. The sample set should
include:

* camera positions across the room's reachable bounds (from the
  `camera_snapshot` policy),
* vertical traversal,
* supported zoom levels,
* representative viewports, including split-screen aspect ratios.

The goal is an effective diagnostic, not a mathematical proof for every
camera position.

### 6. Report severity, not violations

Each finding reports:

* maximum exposed region fraction,
* maximum exposed screen-space area,
* the fraction of sampled camera positions with the problem,
* the worst offending camera position,
* asset kind, room, and placement id.

This lets thousands of placements be ranked, so repair work starts with the
placements that hurt ordinary traversal.

### 7. Classify three outcomes, not two

Only 2,756 of 6,315 placements author an opaque `core`. A card without a
`core` can still be almost fully opaque. Treating "no core metadata" as
"no occluder" is the largest source of false positives. Every marked region
gets one of three classifications:

| Classification | Meaning |
| --- | --- |
| Concealed | Known opaque geometry covers the marked region. |
| Exposed | The region appears visible from the available geometry and opacity data. |
| Uncertain | Potential occluders exist, but their coverage is not characterized well enough. |

To shrink the Uncertain class, investigate extracting conservative opaque
rectangles automatically from the sprite alpha channel, cached per asset.
This is measurement of existing art, not mask-based constraint authoring:
artists still specify simple rectangular constraints.

### 8. Validate the checker with the renderer

The analytic model will differ from production rendering in transparency,
skirts, paint ties, repeats, shaders, and incomplete `core` metadata. Use
`capture_scene` to render the highest-ranked violations and compare. The
eventual output can be an audit report with annotated screenshots, not only
coordinates.

Known accuracy factors to model or tolerate:

* `opacity < 1.0` disables the core occlusion hint in the renderer.
* `skirt` applies to `Xy` plane cards at the foot row only.
* `repeat` and `flip_x` change which piece of the frame lands where;
  `SceneryCardSpec::pieces()` already computes the mapping.
* `haze` and `tint` change apparent contrast at the edge.
* Frame trim (`frame_trim_at`) moves the drawn art inside the logical frame.
* Portal exit copies draw at a fixed paint depth.

Distinguish conservative opaque coverage from actual rendered visibility in
the report, and let the capture pass settle the difference.

## Small initial experiment

Purpose: measure how much of the full tool existing infrastructure can
deliver, before committing to the metadata schema. Do not change scenery
placement or renderer behavior during calibration.

1. Pick about 20 placements from `fantasy.ldtk`: hillside fringes, one tree
   kind, and a root curtain. The set must include known-good placements,
   known-bad placements, and borderline cases. A checker that only finds the
   worst offenders does not prove it can tell good composition from bad.
2. Write the annotations for three to five kinds in a **temporary sidecar
   file**, not in production `prop_sheets.ron`. The production rows use
   `deny_unknown_fields`; unsupported fields there would break the loader.
   Move the annotations into the real schema only after the experiment shows
   they are useful.
3. Annotate both `hidden_regions` and `attachment_regions`. The attachment
   cases must cover all three outcomes: attached (roots meet terrain),
   floating with a visible separation, and floating but concealed by nearer
   art. Classify each as geometric or apparent attachment.
4. Write a throwaway checker that reads the LDtk placements and the sidecar
   annotations, projects the marked regions with the production projection,
   samples reachable camera positions, and reports the three-outcome
   classification with exposed fractions. Reuse `SceneryCardSpec::point` and
   `pieces()` semantics by hand or by a small Rust test harness.
5. Extract conservative opaque rectangles from the alpha channels of the
   involved sheet pages, and measure how much they shrink the Uncertain class.
6. Render the top offenders and the known-good controls with `capture_scene`.
   Produce annotated screenshots in this experiment: draw a rectangle around
   the offending region on the capture. Annotated images are part of the
   initial output, not a later feature.
7. Record in this document: precision against the known-good/bad controls,
   false positives, what matched the renders, what diverged, computational
   cost, and the smallest schema and checker that the calibration supports.

Success for the experiment: the checker separates the known-good from the
known-bad set, the disagreement list against the renders is short, and the
recommended permanent metadata schema is written down.

## Calibration experiment results (2026-12-18)

Experiment code and full record: `dev/experiments/scenery-edge-audit/`
(`record.md`). Python-only; no Rust, no authored-content change. The checker
reuses the sanctioned offline renderers (`scene_authoring.room_geometry`,
`scene_preview`'s compositor + pick buffer) instead of reimplementing them.

**Projection.** The production desktop view is fronto-parallel perspective
(fov 22°, `SideOn`), room coordinates y-down, magnification `D/(D−z)` about
the play plane. Verified against an engine `capture_scene` render: predicted
quad colour overlap 0.186 (y-down) vs 0.058 (y-flipped) vs 0.065 (shifted
baseline). Gameplay view height is camera-policy output, read per room from
the engine's art snapshot (368 world units for five rooms, 320 for reedwater
whose authored zoom 0.9 floors to 1.0); zone-zoom application is not a flat
formula, so snapshots are ground truth.

**Real-world audit** (17 placements, 6 rooms, 20 clamped camera samples each):
10 attached (geometric valley walls/ceiling drapes/reedwater oaks; apparent
brackenford fringes whose seam is buried under valley-floor art), 2
`floating_concealed` (a root drape floating 128.6 units yet fully hidden
behind a nearer cave-roof card at 20/20 cameras), and 5 `never-on-screen`.
All five invisible placements lie **wholly outside their room's bounds** under
the default `RoomBounds` clamp — 29% of the sample is invisible decoration the
structural gap screen cannot see. That is an authoring finding independent of
edge visibility.

**Known-bad control.** `floating_sweep.py` framed and probed all 36 in-bounds
fringe/tree/drape cards across every fantasy level: **zero** naturally
floating-visible placements. The authored content is clean, so the bad class
cannot be *found*; it is *constructed*. `synthetic_witness.py` builds a tiny
in-memory scene and checks the classifier against its geometry: planted →
`attached_geometric`, floating → `floating_visible_gap`, seam-covered →
`floating_concealed`. 3/3 match. The classifier separates the three outcomes.

**False positives / refinement.** Two early `uncertain` outcomes were
viewport-edge artifacts (card on screen, seam probe off it); they are now
excluded as `probe_offscreen` rather than counted as uncertain.

**Divergences.** The audit renderer is the authoring preview's compositor, not
the engine's GPU card view: lighting, haze and the parallax backdrop are
absent, so photometric detail differs while projection and depth ordering
match. Camera sampling is a clamped grid, not the player-reachable set; zones
with `target_offset_y` are not modeled per-sample. Terrain occluders are the
Collision IntGrid solids; the textured terrain skin may cover slightly
different pixels. Room-transition visibility is out of scope.

**Cost.** ~15 min for the 17-placement audit run in parallel (one process per
room); ~20 min for the full-world floating sweep. Per-card classification is
sub-second once the room is rendered; viewport culling keeps per-camera renders
cheap.

**Smallest schema the calibration supports.** Per kind: an `attach` band
(normalized rect, the seam that must meet ground) plus a `probe` spec (side +
world height) and optional `edges` regions — exactly the sidecar in
`annotations.json`. The geometric/apparent split needs the probe's covering
kinds (ground-like vs arbitrary), which the existing kind names already
provide. No polygon or mask regions were needed. Recommendation: promote this
sidecar shape into `prop_sheets.ron` behind `deny_unknown_fields`-safe
additions, and keep the conservative-opaque-rectangle refinement (plan step 5)
as a later shrink of the `uncertain` class only if real placements ever need
it.

## Non-goals

* No blocking validation. The audit never refuses a scene.
* No new camera model. Reuse the production projection and camera policy.
* No polygon or mask regions in the first version.
* No changes to renderer behavior. The checker reads existing semantics.

## Future direction (recorded, not scheduled)

The progression is:

**asset annotation → placement audit → repair suggestions → constraint-aware
composition**

The severity measurements can become an objective function for automated
placement refinement: an agent evaluates small changes to a hillside's
position, scale or depth, and keeps the changes that reduce exposed boundaries
without altering the intended composition. The same kind-level metadata also
tells a placing agent what its card needs at placement time ("this bottom and
these sides need coverage", "these roots need ground"), which matters most
when composing reusable scenery atoms across biome transitions.

Do not implement automatic repair yet. First establish that the diagnostic
correlates with what we actually consider visually incorrect.