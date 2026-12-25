# Editable SVG component scenes for character sprites

**State:** a direction, not an order to rewrite the roster. A slow change is not a
defect. Raise it only when a character needs this road and cannot use it.

The tools are in the `tools/ambition_sprite2d_renderer` submodule. The
[remaining authoring work](../../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md#authoring-and-iteration)
selects a character. The
[visual tools guide](../../tools/generated-visual-tools.md#authoring-families-and-renderer-rules)
describes the authoring families.

## The end state

- **Characters without a rig:** the Python drawing code stays the source, and can
  stay so for ever. The SVG scene is a second output and a way to give notes. Jon
  edits the scene in Inkscape to show what is wrong. An agent puts the change in
  the Python code, draws again, and the comparison tool proves it. These scenes can
  be made again and stay out of the repository.
- **Characters with a rig** (Oiler, `hunny_horror`): the SVG component scene is the
  source.
- A Python drawing retires for one target only after Jon approves the picture and
  the layer groups in Inkscape.

```text
SVG component scene   anatomy, curves, colors, named parts, pivots, sockets
Python pose program   timing, transforms, visibility, order, IK, effects
sheet pipeline        crop, measurement, packing, manifests, publication
```

A scene is a drawing tool, not a necessary humanoid skeleton. Editable motion data is
a valid source for a family that needs it. It does not replace a pose program, and a
sample of its output cannot be written back without loss.

## One render authority for each target

- **legacy:** the Python drawing ships. SVG tools can run, but do not change output.
- **svg-shadow:** both draw. Legacy ships, and the tool records the differences.
- **svg:** the scene and the pose program ship. The old drawing stays as a reference
  until it is deleted.

Do not mix two authorities in one run. Delete the old drawing, its adapters and its
migration fixtures after the SVG target is accepted. One target has one source.

## The comparison

Compare animation names, frame counts, times, canvas and crop, decoded pixels, alpha
edges, feet, body, sockets, hit data, portraits and render time. Compressed file bytes
are not a goal.

- **exact pixels** and **raster-equivalent** (only a small edge difference, and equal
  geometry) are the usual bar.
- **visually accepted** needs Jon's approval. It is an exception. This work is not a
  new design.
- **contract-match** means equal data with a different picture.

Rules for the tools (`equivalence_harness.py`, `authoring/auto_capture.py`):

- Put each transform into the geometry before you match parts. If not, two copies that
  differ only by a parent transform become one placement.
- The identity of a part is its full label path. Two named parts with equal shapes stay
  separate.
- `captured` means that every published frame was compared. `sampled` means a part of
  them. `partial` means that something is missing. Do not report more than you compared.
- Measure missing alpha over the union of both pictures, and measure color only where
  both have paint. A test of solid pixels alone accepts a missing translucent beam.
- Do not draw a full SVG document for each frame. Draw each part one time, keep it, and
  transform it.

## When to convert

Convert a character when it is already in work for a repair, a new design or a cost
problem. Prefer a family to one copy. For each target, state which source a person
edits, which outputs can be made again, and the unit of each motion value. A change of
raster scale must not change the motion.

Do not convert tiles, explosions, swarms or algorithmic art only to make all art agree.
Do not let generated SVG replace a hand edit.

## Before a roster-wide change

Three real cases must first pass: an SVG character such as Oiler, a procedural humanoid
family, and one character that is not a humanoid. They must show that:

- the scene is easy to edit by hand;
- the pictures meet the usual bar, and the runtime data does not change;
- the target has less code than before;
- the draw time is acceptable with stored parts.
