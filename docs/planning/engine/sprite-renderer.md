# Sprite renderer

The asset pipeline is a large Python tool, the `tools/ambition_sprite2d_renderer`
submodule (`github.com/Erotemic/ambition_sprite2d_renderer`). Paths below such
as `core/draw.py` are relative to the submodule root. A small publishing surface
hides its size. The principle that matters to the engine is
**measure-by-default**: a sprite ships the geometry the gameplay layer needs, so
the body and its hitbox cannot silently disagree.

## The thesis

> Plural authoring, one validated published-asset contract.

The runtime contract is the generated result: part atlas/draw tables for
part-based characters, sheet pages where required, animation/frame layout,
and measured or authored actor metadata. Whole-frame reference output is
on demand under the completed [part-first plan](part-first-publication.md).
A character's internal construction is not part of that contract.

The tool keeps distinct authoring families because they express different
artistic needs: imperative per-character PIL, YAML/config-driven generators,
shared procedural family helpers, bone/rig documents and SVG parts
(`skeleton.py`, rigdoc, GUI, codegen), scene-graph or multipart targets, and
drawer props, tiles and icons.

A small **Pillow + stdlib core** (`core/`) owns the truly common operations:
draw and composite helpers, measurement, packing support and RON emission.
`FrameSet` and `FrameSource` are authoring seams for pipelines that fit them.
They are not the universal definition of a character, and they must not force
bespoke targets into a common pose model or rig.

## Principles

- **Plural authoring is kept.** No authoring path is deleted until a
  replacement Jon likes more than the original exists.
- **Rigs are optional.** Use a rig when articulated parts, reusable poses, IK
  or editor-backed authoring help the sprite. Do not move procedural or
  specialized characters onto a rig for consistency.
- **Families unify at the right scope.** Share anatomy, pose math, palettes,
  framing or part composition among related characters only.
- **The publishing boundary is universal.** Registry, generation, validation,
  install and runtime consumers work on sheets and metadata without knowing
  which family produced them.
- **Editable source and generated projection are distinct.** A target's
  owner says what a save changes. Source inspection does not rebuild a
  tracked rig. The existing motion binding is one authoring path; procedural
  programs and standalone authored rigs remain valid. See
  [SA1](asset-authoring-and-prepared-media.md#sa1--editable-sources-and-disposable-sprite-projections).
- **Motion units are not output pixels.** The binding resolves library
  motion into rig units before sampling. Raster conversion remains a
  presentation choice; it does not prove body-proportion compatibility.
  [SA2](asset-authoring-and-prepared-media.md#sa2--make-motion-space-conversion-explicit)
  replaces the current equal-raster-factor test with a bounded unit proof.
- **Dependencies stay at the edges.** The core uses only Pillow and the
  standard library (`test_core_minimal_deps`). PySide6 and rich live in the
  GUI and CLI only.
- **The manifest is RON via stdlib.** No YAML in the write path.
- **The pixel-parity harness is the safety net.** It is a per-target render
  hash. Drift is not a hard failure. Jon blesses or rejects before/after diffs
  in `tmp/sprite-drift/`. `--strict` fails CI.

## Measure-by-default

The renderer measures each frame's canonical `body` and `feet` geometry,
including the last opaque row, and bakes it into the manifest. The gameplay
layer reads geometry from data instead of guessing.

Sockets, anchors, face guides and default poses may be authored, derived from
pixels, or exported from a rig. Their presence does not imply that the
character is rigged.

## Landmines

- **Alpha-clobber (the "gnu_ton rule").** `ImageDraw.Draw(img)` on an RGBA
  image replaces destination alpha instead of blending. Use a scratch layer and
  `Image.alpha_composite`, wrapped as `core/draw.overlay_draw`. Never draw a
  translucent fill straight onto a content image.
  `tests/test_no_raw_imagedraw.py` scans `targets` and `authoring` and requires
  a `# raw-draw-ok` marker with a reason. Gap: the scan does not reach `core`,
  and `core/pipeline.py`'s supersampling seam hands a raw `ImageDraw.Draw(img)`
  to a content callback. Widen the scan root and mark legitimate sites; do not
  exempt files by basename.
- **The `*_spritesheet.yaml` sidecar is load-bearing** (discovery, install,
  actor-sidecar generation, CLI freshness, tests). The manifest write is
  YAML-free. Removing the sidecar is a separate, larger rewire.
- **Harness coverage gaps.** Non-registry pipelines (the mockingbird multi-file
  boss, pirate standalone, `item_icons`, factions) are not covered, so changes
  there do not trip parity.
- **The two sheet assemblers are both needed.** Adapters union-crop across
  frames; tack-ons recenter each frame. Only grid-packing is shared. Do not
  merge them without a new concrete benefit.
- **Requested output size is not native rerendering.** Some sources resize a
  rendered raster. A caller that needs new high-resolution detail (dialog
  portraits) needs an explicit family or target capability.
- **A missing asset can look like a code bug.**
  `scripts/checks/check_published_sheets_are_present.py` checks that every sheet the
  publish roster claims is on disk, so a roster/disk mismatch fails as itself.
  It counts rostered targets. The `ambition_sprite_sheet` floor counts
  published sheets. They are different populations.

## Portraits

Every registered character target publishes `<target>_portraits.png` and
`<target>_portraits.ron` with a required `default` clip.

- Config-driven generators rerender at portrait resolution and compose a face
  guide. Module-authored families may supply high-detail hooks. The fallback
  invokes the target's canonical authoring path. It never samples an installed
  gameplay sheet.
- Named clips (`visual.portraits.<name>.frame` / `frames`, `duration_ms`,
  `looping`) are baked into a cross-platform runtime registry
  (`ambition_sprite_sheet::portrait`).
- `PortraitSheetRegistry::resolve_still` returns one frame;
  `resolve_animated` returns a clip to play. A still of an animated clip is its
  first frame, unless the manifest names a `still_clip`. An animation of a
  one-frame clip is a held still.
- Speaker ids and clip names flow through `DialogState` and `DialogView`.
  Presentation never reverse-matches localized speaker labels. Yarn uses
  `present_speaker` and `portrait_clip`.
- `HudStanding` carries a source rect beside its image path.
- `scripts/regen/sprites.sh` validates every Hall portrait and writes
  `generated/portrait_gallery.png`.

Native portraits use family-specific rerendering, never enlarged crops of
gameplay sheets. A character whose gameplay frames compose effects owes those
effects to its portrait too. Remaining portrait work is per-character art.

## Open

- **Source ownership and motion spaces:** SA1/SA2 above are selected
  bounded work after the 2026-11-21 source review. They preserve plural
  families, immutable publication, part-first output, and the held
  cast-wide texel-density rollout. A target-result preview uses family
  composition, including clip history when an effect requires it; a raw
  rig preview identifies its narrower scope.
- **Select work before family preparation:** the 2026-11-29 source review
  found that townsfolk selects published rows after full-library solving,
  while `write_character` draws the same views for both SVG and rig output.
  [G1](sprite-generation-and-iteration.md#g1--select-work-before-family-preparation)
  passes the selected dependency closure through existing APIs and shares
  drawn geometry within a worker. Full SVG/review coverage, composite turns,
  physical asymmetry and required geometry frames remain explicit consumers.
- **Resolve anatomy before family motion:** ratites derive skeleton/IK rest
  positions from SVG joints while their shared clips use copied rest measures.
  [G2](sprite-generation-and-iteration.md#g2--derive-motion-from-resolved-family-geometry)
  joins those existing owners and removes the copied geometry. Authored stride,
  attacks and other motion tuning stay with the family.
- **Describe the target recipe and reuse inputs:** Studio's generic spec
  preview omits townsfolk gear and other target policy, and its spec-only pose
  cache cannot detect an overlay-only edit.
  [G5](sprite-generation-and-iteration.md#g5--make-preview-and-build-reuse-describe-their-inputs)
  extends SA1 with shared family input resolution and actual derivation identity.
  Keep the useful spec-only scope labelled; correct the existing cache without
  a new persistent intermediate format or dependency service.
- **Melee hitbox-agreement tooling** (a melee animation and its hitbox visibly
  agree) needs a spec from Jon: overlay-to-verify, or hitbox follows the
  authored part.

## Pointers

`core/draw.py` (`overlay_draw`), `core/measure.py`, `core/pipeline.py`,
`core/manifest_ron.py`; `sheet.py` and `sheet_build.py` (the two assemblers);
`skeleton.py`, rigdoc and `part_editor.py` (one optional bone/rig family);
`registry/discovery.py` and `registry/character_generators.py`;
`docs/actor_contract.md` (runtime-facing metadata).

## Related

- SVG scenes: [`svg-component-character-migration.md`](svg-component-character-migration.md).
  For non-rigged characters the PIL code stays the source and the SVG scene is
  an interchange and annotation format. For rigged characters the SVG scene is
  the source.
- Runtime part animation (transform flipbooks):
  [`runtime-rigged-sprite-animation.md`](runtime-rigged-sprite-animation.md).
