# Scenery edge-visibility audit

Status: proposal, not selected. No implementation yet.
Date opened: 2026-12-18.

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

### 4. Attachment: investigate reuse, do not assume it

Prop grounding fits a `PropSpec` to a named surface chain at load time and
refuses a bad fit. For `Prop` entities, an attachment check can reuse
`PropGrounding` and `painted_floor_under`. For `SceneryCard` entities there
is no grounding today. The open question is whether the checker should ask
"does the attachment region overlap a terrain surface or another card's
opaque region in room space", and whether that overlaps the load-time
grounding contract or stays purely diagnostic. Decide during the experiment.

### 5. Camera sampling is the main approximation

At one card depth, projection is scale plus translation, and the magnification
is `1 + depth / eye_distance` (the parallax layer already uses this). But the
checker must sample reachable camera positions, not one position per room,
because parallax changes which occluders cover an edge. The sample set should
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

### 7. Validate the checker with the renderer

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
deliver, before committing to the metadata schema.

1. Pick about 20 placements from `fantasy.ldtk`: hillside fringes, one tree
   kind, and a root curtain.
2. Hand-write `hidden_regions` for three to five of those kinds directly in
   `prop_sheets.ron` rows, as a schema sketch, without Rust changes.
3. Write a throwaway script that reads the LDtk placements and the hand
   annotations, projects the hidden regions at a few sampled camera positions,
   and reports exposed fractions. Reuse `SceneryCardSpec::point` and
   `pieces()` semantics by hand or by a small Rust test harness.
4. Render the top offenders with `capture_scene` and compare with the script.
5. Record in this document: what matched, what diverged, and the smallest
   schema and checker that the calibration supports.

Success for the experiment: the script and the renders agree on the obvious
cases, and the disagreement list is short enough to motivate a real checker.

## Non-goals

* No blocking validation. The audit never refuses a scene.
* No new camera model. Reuse the production projection and camera policy.
* No polygon or mask regions in the first version.
* No changes to renderer behavior. The checker reads existing semantics.

## Future direction (recorded, not scheduled)

The same kind-level metadata tells a placing agent what its card needs:
"this bottom and these sides need coverage", "these roots need ground".
Composition-time guidance is the larger prize; the audit finds today's
mistakes with the same data.