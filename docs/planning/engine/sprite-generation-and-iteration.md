# Sprite generation and iteration

**State:** G1 to G6 landed on 2026-11-29, each below with its
measurement. The review that proposed these
cuts read engine source `c903d99e8c` and sprite source `0905e4d322`, and ran
small Python source-path probes only.

**Execution:** [ASSET-AUTHORING](../queue.md#asset-authoring--edit-owned-sources-and-prepare-the-meaning-once).
This page owns the focused generation cuts. [SA1/SA2](asset-authoring-and-prepared-media.md)
own source editing and motion units; [part-first publication](part-first-publication.md)
owns the output boundary; [asset lifecycle](asset-library-editor-and-delivery.md)
owns accepted bundles and delivery. Keep those owners and their completed work.

## Assessment

The generator already has useful family models, shared geometry and motion
solvers, runtime parts, isolated target workers and immutable publication.
The strongest next changes connect those owners in the order their consumers
need them. Requested rows arrive after full motion preparation. Some motion
defaults precede the geometry that defines them. Visual optimization precedes
some of its semantic and interpolation requirements. Publication discards
state that the atlas operation already knows how to reuse.

Organize around these handoffs. Each cut below removes a repeated computation,
an independent interpretation of the same fact, or a lost reuse opportunity.
Large file size alone does not justify splitting a module. A universal rig,
serialized authoring intermediate, second registry or new cache service is
not needed for these first customers.

## Existing work to preserve

| Boundary | Current implementation and implication |
| --- | --- |
| Family authoring | Chargen has `CharacterSpec`, `Figure`, `DrawnView`, `ViewSolver` and named motion. Creature families have `CreatureSpec` and shared IK. Preserve family anatomy and authored style. |
| Product selection | Runtime parts are the default; whole-body and component flipbooks remain valid. Mechanics-only targets, such as T-rex's body-rig product, must not acquire a visual build dependency. |
| Reuse inside a target | Mirrored chargen rigs reuse normal clip tables. Townsfolk reuses prepared rigs for its portrait. SVG subsets and rig transforms already have caches. |
| Visual optimization | Exact/near sharing, rigid merges, symmetric halves, replay checks and draw/texel cost limits are implemented. Complete their input contract; retain their savings. |
| Worker isolation | One worker imports its selected target through `read_record._one_target`. Source bytes come from a private snapshot. Do not replace this with mutable shared target state. |
| Publication | Observed reads/listings, per-target policy fingerprints, digest memoization, accepted-bundle reuse and concurrent unit merging are implemented. Ordinary final selection does not deep-hash all old payloads. |
| Atlas operation | `ultrapack.pack_tier` already patches same-geometry edits and falls back on layout changes. Current `packer.py` uses deterministic shelves; the README's MaxRects description is stale. |

These are current source findings, not new timing claims. Sources:
[chargen preparation](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/chargen/rig.py),
[part publication](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/part_flipbook.py),
[publication](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/publication.py),
[store](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/publication_store.py),
[atlas](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/ultrapack.py),
and [packer](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/packer.py).
Historical whole-roster and character timings in older plans are not a baseline
for this source revision.

## G1 — select work before family preparation

**Landed 2026-11-29.** A townsfolk resident's rigs hold only the clips its published rows draw, in
the views they are drawn from: `sheets.row_demand` (each row's library view;
every view `combat_turn.view_at` can choose for a clip with a turn; each
view's `idle`, which a `COMPOSED` turn draws). `build_rigs(rows=...)` builds
one motion library per figure, and `write_character` draws each figure once
for its SVG and its rigs. Every rig records the sheet's whole row policy
(`publish_views`), and `RiggedCharacter` reads it from all of them, not from
the first document's clips. The exported SVG keeps every view. A caller that
passes no rows still gets the whole library.

Measured against the same tree without the cut (real solving, one run each,
two renders at a time):

| Resident | Solves | Libraries | Draw passes | `render_sheet` |
| --- | ---: | ---: | ---: | ---: |
| `port_wren` (townsfolk rows) | 1,045 → 31 | 6 → 1 | 2 → 1 | 38.6 → 30.3 s |
| `village_nagisa` (one-sided, full rows with turns) | 1,045 → 57 | 7 → 1 | 4 → 2 | 135.3 → 123.4 s |
| `peyote_lean` (35 named rows, gun grip) | 1,045 → 39 | 6 → 1 | 2 → 1 | 66.7 → 56.9 s |

Every published member (sheet, part table and pages, actor, canonical) is
byte-identical; only the review rig documents hold fewer clips. Rasterizing
the frames is now most of a resident's time.

**Alice follow-through (2026-11-30, renderer `669eccc`).** The sheet uses its
own motion library to select clip views before solving. One draw pass supplies
the SVG and the rigs. Preparation solves 149 clip views instead of 605. Across
three runs, median time is 4.09 s instead of 9.42 s and median peak RSS is
70.8 MiB instead of 81.6 MiB. Sheet, actor, parts and portrait outputs match
with the same tween policy. The combat turn test checks contact geometry
through this build path.

**Portrait selection (2026-12-01).** The Alice v2 portrait and the chargen
idle still use the same rig builder with exact clip names by view. Alice's
portrait preparation solves 6 clip views in 3 rigs. Before this cut it
solved 605 in 5 rigs. In three cold runs the median portrait render time
decreases from 13.6 s to 11.5 s, and median peak memory decreases from
419 MiB to 400 MiB. The portrait files match. Temporary portrait rigs
leave the sheet's review rigs in place. See the
[authoring architecture plan](../../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md).

**Fia transformation inputs (2026-12-01, renderer `2432c2d`).** The
sheet draws the previous form in two selected cells and uses the
destination pose. This removes ten rigs and 114 clip-view entries from
each build. Across one local preparation per form, median time drops
from 25.7 s to 15.1 s and peak process memory drops from 93 MiB to 86 MiB.
The three bundles drop 39 duplicate review files. All 123 retained files
match, and each bundle passes deep verification and reuse.

## G2 — derive motion from resolved family geometry

**Landed 2026-11-29.** The ratite builder reads each bird's rest geometry
from its SVG's joints (`build_ratite_rigs.Rest`: the body joint, each ankle's
x from the centre line, the ankles' height, in SVG units like the clips), and
the clips' neutral feet are offsets from it; the copied columns are gone from
`Bird`. Stride, lift, sit, wing, attack, taunt and death stay authored. A
bird whose ankles are drawn at two heights is refused (the document has one
`ankle_h`).

Every committed ratite rig regenerates byte-identical except the
compsognathus, whose table had rounded its scaled joints: its neutral far
foot now equals its IK rest (−4.7 → −4.69), at most 0.012 sprite pixels on
any channel. The review's witness, Kiwi's near ankle moved 16 SVG units on a
scratch copy: before, IK rest 1 → 5 and idle foot 1 → 1; after, both 1 → 5
(the ostrich: both 10 → 18).

## G3 — preserve semantics through visual optimization

### Stable points and boxes

**Finding.** Part-first publication records draws, merges and shares them,
splits symmetric parts, checks replay pixels and writes the optimized table.
Native [`sprite_tree::landmarks_of`](../../../crates/ambition_sprite_sheet/src/sprite_tree.rs)
then derives points and boxes from exact optimized track names. Explicit
`Published.landmarks` overrides points, but there is no explicit box equivalent.
The [name projection](../../../crates/ambition_sprite_sheet/src/character/landmarks_published.rs)
does not recognize a merged `head+hair` or the second `shield~mirror` half.

Small fixtures ran the real optimizers and replay:

| Lowering | Visual result | Later exact-name projection |
| --- | --- | --- |
| Rigid head and hair merge | Maximum RGBA channel difference 0 | `head` becomes `head+hair`; the head point is no longer inferred |
| Symmetric 20 by 12 shield split | Maximum channel difference 1, within the replay guard | Quad bounds change from `[-10, -6, 10, 6]` to `[-10, -6, 4, 6]` when only the exact `shield` track is read |

The box calculation in this probe follows the native projection; Rust was
not run. Real readers make the boundary material: Shock Warden's authored
shield goes through [`BodyLandmarks::part_box`](../../../crates/ambition_combat/src/body_landmarks.rs)
to [guard volumes](../../../crates/ambition_combat/src/guard.rs). Robot already
publishes explicit eye points, but its [ray start](../../../crates/ambition_combat/src/extension.rs)
still uses inferred visor height. A horizontal split alone need not change
that height. No current selected Warden or Robot artifact failure is claimed.

**Change.** Produce required semantic points and complete part boxes from
the family source/solved pose or pre-optimization recording. Carry them beside
the visual product through the same padding, crop, density and feet mapping.
Reuse explicit published points. Extend the existing native-owned format for
boxes, or retain an explicit source-to-optimized relation that preserves their
whole geometry. Do not preserve an entire unoptimized draw table or add naming
rules for each optimizer. Preserve the current quad meaning; changing a box
to an alpha extent would be a separate gameplay change.

Keep full-resolution logical units and the existing canonical facing rule.
Raster quality tiers must not create different mechanical shapes. Current
gameplay selects discrete source frames; visual tweening does not silently
change that sampling law. Mechanical changes still use the existing admitted
generation and [reload boundary](../../../crates/ambition_platformer2d/src/content/sprite_reload.rs).
Body-rig hurt volumes retain their separate authority.

**First proof and removal.** Export tiny head-merge and shield-half fixtures,
parse them with the native part format and call `landmarks_of`. Check the
stable point, whole box, absence, units and mirror policy. Exercise an actual
guard query for a strike in the portion the old projection omitted. Remove
optimized-track inference for migrated semantic fields. Preserve the existing
fallback for unmigrated sources and visual hierarchy/pivot protections.
An explicitly absent migrated value must remain absent; omission cannot
silently reactivate track inference. Current point overrides alone do not
express that distinction. Visual-only lowering must leave the mechanical
digest unchanged; changed semantic facts must change it and pass the existing
session/cast admission.

**Landed 2026-11-29.** `build_rig_flipbook` measures each track's geometry
as recorded, before any optimization: per frame, its draw's place and its
quad bounds (`part_flipbook.track_geometry`). After the optimizers it
measures again by drawn pixels and keeps, in `Published.track_geometry`,
the recorded geometry of only the tracks an optimization renamed, merged,
split or moved by more than a pixel (`changed_tracks`). The record goes
through the same rebase onto the feet (`_rebased_flipbook`) and the same
density division as the draws, and the quality tiers drop it as they drop
the other semantic fields. `sprite_tree::landmarks_of` reads a recorded
track from the record in every frame of that clip, never from the optimized
draws, so a frame that recorded no draw of it has none; an unrecorded track
keeps the exact-name inference. The field is `serde(default)`: an older
table reads as before. The fixture test
`recorded_track_geometry_survives_merges_and_splits` checks a `head+hair`
merge, the whole box of a split shield, a recorded absence, and the half box
the projection reads without the record.

The draw-budget retry can join rasters before atlas optimization. For
tracks that a sheet recipe supplies in `geometry_tracks`, the publisher
keeps the first recording's points and bounds when the retry joins their
artwork. The full part table carries this geometry. [Authoring evidence](../../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md#22-local-artwork-and-stable-attachment-frames)

On real tables: Craig records 16 KB of a 277 KB flipbook (merged heads and
split feet); its `interact` head point in frames 0 and 7, missing before,
is the recorded one, and its other frames are unchanged. The goblin records
75 KB of 2.8 MB, 14 tracks including `shield`. In all 14 `block` frames
the projection without the record read only the shield's top half (y -132
to -63 of a 128 px shield, 1 px right of the source). With the record it
reads the whole shield, -132 to -4. (The goblin's part-first recording is
refused at `blink_out:0`, 88.92% of its pixels wrong, on HEAD before these
cuts too; it publishes from the painted route, which records the same way.)
A guard query against
an ECS world was not run. The projection is its only changed input, and
the landmark digest covers its tables (`baked_landmarks`, keyed by
`sprite_tree.rs`).

### Interpolation policy before sharing

**Landed 2026-11-29.** Every recorded route resolves its tween rows before the flipbook is built
(`part_flipbook.resolve_tween_rows`: given rows, else the policy's
`tween_rows`, else the locomotion loops): `build_sheet(tween_rows=...)`, the
generator route (which uses the policy's rows) and Sandbag.
`publish_rig_flipbook` refuses a recorded flipbook
whose tweens differ from the publication's; `write_part_first` no longer
assigns them.

The quarter-turn witness (a continuous rig whose arm raster is a turned copy
in the next frame, through `build_sheet(parts=True)`): before, 2 sources and a
midpoint arm turned −45°; after, 3 sources and the arm held. Alice: 462 → 465
sources, the same page texels, and against the rig's true in-between
(`render(row, i + 0.5)`), summed over the midpoints that changed, 28,880 →
28,594 pixels off by more than 64 levels. Kiwi: 48 → 50 sources, 28,992 →
34,189 part texels, no measurable change against the true in-between.
Goblin: 462 → 465 sources, 2,124,800 → 2,126,400 part texels. Busy
Beaver: byte-identical.

**Pose tracks, 2026-12-01.** Part schema 6 lets a sheet name tracks
that tween across raster changes. The prepared tween target uses the
track's pose. The draw keeps its source raster until the next key.
Chargen uses the rule for its foot tracks. The draw counts, atlas
texels, and keyframe art match for Fukuzawa and Port Wren.
[Authoring evidence](../../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md#22-local-artwork-and-stable-attachment-frames)

**Paired clip policy, 2026-12-01.** The generator and Chargen use the
same facing-row plan. It gives each side the same clip clock and
selects the tween rows before recording. The alternate rig supplies
the other side's artwork.

**Transform phase, 2026-12-01.** Part schema 7 supports `SmoothPose`.
Chargen selects it for its tweened locomotion loops. The publisher
and native reader ease the transform between keys. They use linear
time for tint and opacity and keep the source raster until the next
key. The prepared asset uses the same bounds for the transform path.
[Authoring evidence](../../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md#24-multiview-and-secondary-motion)

## G4 — reuse evaluated and validated frame results

**Landed 2026-11-29.** `build_rig_flipbook(accepted=...)` hands each frame
the finished flipbook redraws for its final replay check to the caller, and a
part-first sheet (`_part_first_rows`) keeps those, reduced to the logical
frame at once, instead of recomposing every frame again. The first row's
first and canonical frames stay painted (the body box is measured off the
paint), and the painted fallback keeps the same rule. The player robot
remembers each frame's metadata for one render (`remembered_frame_meta`), so
the sheet and its eye landmarks solve a frame once; its body-rig rows stay
explicit.

Against the same tree without the cut, every output byte-identical:

| Target | Recompositions | Target time |
| --- | ---: | ---: |
| `busy_beaver` | 182 → 135 | 17.1 → 14.1 s |
| `kiwi` | 301 → 238 | 7.9 → 4.8 s |
| `player_robot_v3` (supersampled; its recording falls back to paint) | 20,249 → 17,909 | 998.5 → 977.7 s |

The reference images the sharing steps measure against are still drawn; they
are what the steps are judged by.

### G4 follow-through — bound the active sprite publication working set

**2026-11-29, snapshot `b707ce3b2dba`.** The user's coordinator stayed at
11.46 GiB RSS while waiting for one GNU-ton worker (1.70 GiB RSS). The
coordinator held every historical manifest as a parsed object and as cached
JSON, including on forced builds. The change checks the selected bundle
first, streams history only for unresolved units, and limits the manifest
cache to 16 MiB and 128 entries. It keeps the historical order and checks
bundle integrity before reuse. A forced build does not search history.

The renderer also eliminates retained data and unnecessary work:

- A part-first page-less sheet measures each accepted frame once. It keeps
  crop and visible bounds, edge warnings and frame metadata rather than all
  pixels. The first and canonical images remain actual paint; explicit
  capture still receives pixels. Uniform crop translates the measured bounds.
- Interning uses raster digests with exact byte equality on a matching key,
  not a second persistent copy of every raster. Near-part matching converts
  the necessary crop arrays to float32 when it compares them, rather than
  retaining float32 arrays for all parts.
- Replay measures the direct pixel comparison once, and searches neighbors
  only for unmatched pixels. A dense mismatch uses the dense search. The
  original radius, threshold, alpha handling and blob rules remain in force.
- Derived reference frames are recomposed on demand, with a bounded raw
  reference cache (128 MiB by default). Evicted actual paint is compressed
  losslessly in RAM so replay never needs to repaint it. This compressed
  set can still grow with the number of painted frames; the cache limit is
  **not** a total worker memory budget. Disk spilling is optional, off by
  default (`AMBITION_ART_REFERENCE_SPILL=1`), and only for evicted actual paint.

The worker implementation and policy reader are separate from the
coordinator. New recipes retain all observed output inputs plus explicit
worker dependencies; coordinator-only source changes remain provenance
when the worker does not read that source. Old recipes keep their strict
input lists. This is not a blanket compatibility exemption and can require
an initial rebuild for the changed dependencies.

**Synthetic measurements:** fresh processes, no real publication store.
History selection used 1,000 historical bundles (about 99 MiB manifest JSON),
three runs per case. A current target went from 406 to 95 MiB peak RSS and
991 to 0.184 ms selection time. A forced target went from 406 to 95 MiB and
708 to 0.016 ms. These timings exclude rendering and publication.
A 30-frame page-less fixture went from 263 to 228 MiB and 0.644 to 0.514 s
(two runs per version; timing varies). A 30-comparison 840 x 680 sparse
replay fixture went from 7.815 to 0.957 s (two runs per version). The latter
two fixtures produced identical output digests with disk spilling off.

Reproduce with `scripts/benchmark_publication_history.py` and
`scripts/benchmark_part_working_set.py` in the sprite renderer. Both accept
`--legacy-pythonpath PATH` to compare with an unchanged renderer checkout.
Set `AMBITION_ART_PERF=1` for per-stage JSON records with PID, elapsed time,
current RSS and peak RSS. `AMBITION_ART_REFERENCE_CACHE_MB` controls the raw
reference cache. Use the existing target selection to measure a no-op build,
one forced GNU-ton build and a small prop against the real store; do not
force a full catalog to test this change.

**Real-store follow-through, 2026-11-29:** a forced GNU-ton build
launched its worker after 2.25 s. Coordinator RSS at launch was 317 MiB
(peak 430 MiB), compared with 11.46 GiB RSS in the earlier incident.
A 30-second `py-spy` capture of the GNU2 worker (2,969 samples) put all
samples in near-part withdrawal, 95.7% in on-demand reference painting,
and 89.0% in Pillow's image-transform leaf. The actual paint is retained
once it is made; this capture does not show repeated painting after eviction.
The standalone `rigdoc.blit_rotated` path allocated and rotated an
all-angle square for each part. It now transforms only the rectangle for
the current angle, with a transparent filter margin and the same bicubic
or bilinear filter. The nearest-neighbor path retains its old rounding.
Randomized parity tests compare the composed bytes to the old square,
including exterior pivots, opacity, squash, and clipping. The synthetic
`tools/ambition_sprite2d_renderer/scripts/benchmark_bounded_rotation.py`
compares full-frame digests and elapsed time. Three runs of 16 rotations
on a long limb went from 1.208 s to 0.268 s. A four-rotation exterior-pivot
case went from 1.451 s to 0.066 s in one run, with identical frame digests.
These are synthetic tests, not a measured GNU-ton build speedup.

**GNU-ton publication (2026-11-30, renderer `148c322`).** The hitbox review
now composites one frame at a time. Cropped layers and packed pages are
released after their last use, before work starts on the armored giant. One
forced build per version with one worker and isolated stores reduced worker
peak RSS from 9,639 to 5,686 MiB and worker time from 789 to 602 s. All 112
bundle members match, including the hitbox review and every quality tier.

**Near-part replay (2026-11-30, renderer `85018ac`).** A search keeps its fixed
paint references and reuses a result if the part rasters, resolved draws,
frame settings and tween policy match. The candidate still goes through the
tween guard. Timing records show nomination, paint, withdrawal and final
replay. Across two runs per version on 56 GNU2 frames, 84 of 201 checks reused
a result. Median time for the near-part stage was 13.67 s and 10.43 s. The
part rasters and resolved draws matched.

The full GNU-ton publication reused 1,636 checks across the two large rigs.
Together with the PNG alias copy, the worker took 534 s instead of 602 s in one
run per version. All 112 bundle files matched.

**Page allocation (2026-11-30, renderer `5166a00`).** The packer reuses an
image when its alpha bounds cover the entire raster. In a 50-frame packing
fixture the median peak fell from 293 MiB to 209 MiB across three runs per
version. All placements and pixels matched. One lock per Linux user covers
the check and initialization of large page batches. Other workers see these
pages in the next memory check. The full GNU-ton build kept all 112 bundle
files, with a 530 s worker time and a 5,656 MiB peak in one run.

**History lookup (2026-12-01, renderer `82b2b5e`).** A historical lookup
reads the unit name at the end of each manifest. It verifies the full
manifest and its payload before reuse. It falls back to reading the full
manifest if the layout differs. On this machine, a fresh-process search
for one stale Raider bundle checked 25,029 historical keys in 4.1 s
instead of 37.4 s, with the same result. Only five historical manifests
needed full verification. The selected bundle, history order, and lineage
records use the same formats.

**Procedural part-first scan (2026-12-01, renderer `0b2ac92`).** The final
part replay supplies the sheet crop and geometry measurements. It releases
each raster after the measurements. All five files in the paired Raider
trial matched. Worker peak RSS fell from 741 MiB to 582 MiB in these runs.
Other jobs ran at the same time. Compare wall time in an isolated run.

**Giant layer raster (2026-12-01, renderer `5cff032`).** The layers of the
current frame share one raster of the giant. The next frame releases it.
Across three 171-frame runs per version, median peak RSS fell from 457 MiB
to 116 MiB. Each run painted the giant once per frame and had the same
raster digest. A forced GNU-ton publication kept all 112 bundle members
and reduced peak worker RSS from 5,656 MiB to 4,478 MiB. Other builds ran
at the same time as that publication.

**Lockstep layer pages (2026-12-01, renderer `8227c28`).** The generator
keeps one packed page at a time and uses the same trim and placement for
each layer. In two runs per version with 71 frames, median peak RSS fell
from 1,002 MiB to 642 MiB. All four PNGs and the placement records matched.
The full worker peak fell from 4,478 MiB to 3,889 MiB in one run per
version. All 112 bundle members matched. The new bundle recipe records
the new generator source.

**Linux memory limits (2026-12-01, renderer `ee3bc9a`).** The page
check reads the current use and limit of each cgroup v2 ancestor. With
two processes in a 160 MiB group, the first held a 96 MiB page. The
check refused the second 96 MiB page while the first page was live
and admitted it after the first process exited.
Two independent forced Cave Dagger publications in one 1,500 MiB
group peaked at 1,032 MiB together. Both produced the same 22-member
bundle key. The kernel recorded no memory-limit events.

**Shared publication budget (2026-12-01, renderer `e0b1282`).** With
`AMBITION_ART_MEMORY_LIMIT_MIB`, Linux starts or joins one scope before
discovery. The scope covers preparation and frame processing across runs.
Two independent Cave Dagger publications shared a 1,500 MiB limit and
peaked at 1,014 MiB together. Both produced the same 22-member bundle as
the run without a cap. All three passed the deep check. A 128 MiB trial
stopped during preparation and kept the prior selection. The bundle recipe
records the budget coordinator with its orchestration sources.
See [sprite publication](../../tools/sprite-publication.md#build-and-publish).

**Part reduction probe (2026-12-01, renderer `3bdd9cc`).** In a
158-frame Goblin build, separate frame records requested 4,086 part
reductions. A trial cache kept up to 2 MiB of compressed source pixels
and reduced rasters for the build. It checked the exact pixels and reused
3,905 reductions. Across three runs per version, median CPU time went
from 30.78 to 29.76 s and median peak RSS from 196.63 to 193.36 MiB.
All five output files matched.

**Part reduction reuse (2026-12-01, renderer `670aee4`).** The recording keeps
up to 2 MiB of source and result pixels. The lookup includes resize filter,
factor and phase, and the draw still owns the pivot. The cache is released
before part sharing and replay. One full paired Goblin build took 417 s
instead of 457 s and peaked at 855 MiB instead of 878 MiB. Across three
runs per version, Alice V2's median worker time went from 79.92 to 76.91 s
and its median peak RSS from 839 to 859 MiB. The 52 bundle members match
byte for byte. Both targets passed native metadata and deep checks. Their
recipes record the revised implementation and reuse the result on repeat.

## G5 — make preview and build reuse describe their inputs

### One interpretation of a named target

**Finding.** A completed `CharacterSpec` is only part of a townsfolk target.
Its `game` section supplies gear, grip, selected rows, padding and actor facts.
[`Studio`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/chargen/studio.py)
sets that section aside. Wizard's spec says no hat, while its target recipe
adds a wizard hat and calculator. Generic spec preview is useful, but it does
not reproduce the named target.

Studio's posed-rig cache has a separate freshness defect. Its persistent
directory and `done` marker are keyed only by completed spec JSON. An edit to
the selected overlay leaves that key unchanged, while the overlay loader can
refresh the static view by mtime. Source establishes this stale derivation
path; this review did not run an end-to-end Studio raster session.

**Change.** Extend the existing target/family owner with one resolved recipe
for its spec, gear/art contributions, motion/grip, row demand, frame policy
and source dependencies. Inspection, named-target preview and publication
must interpret these fields together. Keep a labelled spec-only playground.
Correct the existing pose cache using actual derivation inputs; do not add a
parallel freshness database or a manually bumped builder version.

Validate this recipe before drawing or solving. A pure probe confirmed that
`game.row` is silently ignored and that
[`complete`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/chargen/spec.py)
replaces an invalid declared schema, though `CharacterSpec.from_dict` rejects
it. Check known fields and named gear/grip/rows with path/field diagnostics.
This is current input validation, not a cross-version content migration.

Wizard and overlay-only Nikobolt edits are the first proof. Unchanged inputs
reuse the existing result; changed derivation inputs invalidate it. Remove
duplicate recipe assembly and spec-only cache authority from target preview.

**Landed 2026-11-29.** Studio's posed rigs are keyed by what they
are made from (`studio.spec_key`): the completed spec, the bytes of its
overlay and the expression profiles, and the posing code. An overlay-only
Nikobolt edit changes the key; an unchanged spec keeps it. A resident file's
recipe is checked before drawing (`townsfolk.check_game`): an unknown `game`
field such as `row`, an unknown grip, gear or row profile, and a schema
`complete` would replace are refused with the file and field; all 285
residents pass. A named-target preview sends the resident's `game`
section beside its spec, and Studio rigs it through the publisher's own
`townsfolk.write_resident` (gear, grip, padding and the published rows), so
Wizard's preview wears the hat and carries the calculator its sheet does;
the key then also names the game section and the recipe code. Without a
game section Studio uses the spec only.

**Fia art selection, 2026-12-01, renderer `6362f2e`.** The target
selects the head for each look through `chargen.extras.using`. This is
the art scope that selects gear for Alice and residents. The sheet,
idle still, and transformation use those choices. All 162 publication
files match and the three bundles pass deep verification and reuse.
The maintained stills retain their image hashes and reference commits.

**Named poses, 2026-12-01, renderer `02ba46c`.** Studio uses the Fia
and Alice sheet renderers with the editable spec and the selected row.
The frame endpoint keeps native sheet coordinates. All 24 sampled
frames match their full-sheet frames. A change to the previous form's
overlay updates the Fia transformation preview. All 153 files across
the four native bundles match. The bundles pass deep verification and
reuse.

### Optional inputs include absence

**Landed 2026-11-29.** A render worker records each source path it asks about (`Path.exists`,
`is_file`, `os.path.isfile`): a present regular file as a read, a missing one
as `absent` (`read_record` wraps `os.stat` and `os.lstat`; no audit event
reports a stat). A target recipe keeps its `absent` paths, and one that is now
a source file reads `added-input`. Checked with the production recorder and
`recipe_state`: an unrelated sibling edit stays current; absent → present,
present → changed and present → absent are stale; an absent parent directory
is covered. Pointed Polygon records each optional `specs/<clip>.spec.json` it looked
for; Busy Beaver records none, and its recorded inputs are unchanged.

**Actor source path (2026-12-01, renderer `fd83e22`).** An actor sidecar
records its config path from the repository root. The worker still records
the input path and digest in the bundle recipe. Two forced Cave Dagger
builds in separate worker snapshots produced the same 22-member bundle key.

## G6 — reuse the existing incremental atlas operation

**Landed 2026-11-29.** An atlas bundle keeps its tier's pack state (role `state`, never published;
the staging mtimes removed, so the same pack is the same bundle).
`build_packs` restores the last accepted atlas's pages, catalog and state into
private staging, each checked against its recorded digest
(`publication._restore_atlas`), and `pack_tier` patches or packs again by its
own rules. Atlas eligibility passes the target digest memo to
`store.integrity`. Parent identity and lineage are unchanged: a nonconsumed
parent edit still repacks, now as a patch.

Exercised through `build_packs` on a scratch copy of this VM's four atlas
bundles and their four parents (592 frames): the cold pack reproduced the
accepted atlas byte for byte; unchanged reused all four tiers; a recolour of
one parent sheet patched 1 sheet on 1–2 pages per tier, byte-identical to a
fresh pack; a corrupt state and a trim change each packed in full,
byte-identical to fresh. This runtime atlas is small, so the time saved was
1–2 s of 10–14 s.

## Code organization and implementation order

The useful organization follows information ownership. These are roles for
existing code, not a required new package tree:

| Role | Existing owner to extend | Result shared with real consumers |
| --- | --- | --- |
| Resolve a character request | Target module/family, chargen spec and row policy | Validated family recipe and requested products |
| Resolve anatomy | `Figure`/`DrawnView`, SVG joint reader, family builder | One rest geometry for drawing, rig binding and motion defaults |
| Select and evaluate motion | Existing motion library and family solver | Needed view/clip closure and source-selected samples |
| Project semantics | Family geometry plus native part/body formats | Stable points/boxes and independent body-rig products |
| Optimize and validate visuals | `part_flipbook` and `sheet_build` | Parts, known tween policy, exact frame facts and requested images |
| Accept and select products | `publication`/`publication_store` | Immutable members, complete input evidence and parent lineage |
| Derive atlas pages | Existing `ultrapack` operation | Reusable verified state and fresh-equivalent pages |

First make these handoffs explicit in existing functions. Extract a module
only when it can own a coherent input/result and remove a duplicate branch.
Keep `core <- authoring <- targets`; generic chargen should not discover a
named character's artist by its overlay filename. The main repository owns
native schema and runtime meaning; the character-authoring submodule owns
chosen art, family sources and authored values. The stale submodule name does
not justify a rename campaign.

Studio can preview a selected Fia or Alice pose from its family sheet
recipe. A single-frame request uses the native sheet coordinates. See
[G5](#g5--make-preview-and-build-reuse-describe-their-inputs).

Parallel work must coordinate edits to
`sheet_build`/`part_flipbook` and to the publication evidence format.

## Cost evidence and stopping rules

Measure edit classes separately: unchanged focused target, unchanged full
collection, one-row motion edit, rest-joint edit, overlay-only edit, added
optional spec, recolour with unchanged trim, geometry/membership change and
portrait-only change. Record actual prepared clips/views, source reads,
recompositions, peak memory, atlas decoded sheets/pages and elapsed stage time.
Fresh output equivalence and mechanical facts are acceptance evidence, not
just a faster command exit.

The small setup probe found 3,242 source files (77,962,758 bytes). A source
snapshot took 0.323–0.705 s on this warm local filesystem. Toolchain identity
covered 129 distributions and 686 fonts (200,666,856 bytes); it took 0.857 s
first in-process and 0.273–0.280 s on repeats. These are environment-specific
API measurements. They do not establish the dominant cost on the maintainer's
machine. Whole-registry discovery, historical bundle scanning and toolchain
identity are later candidates after a populated no-op profile. Do not narrow
font/native inputs without proving fallback resolution, or snapshot only the
previous read set and omit newly selected optional files.

Probe environment: Python 3.12.14, Linux x86_64/glibc 2.41, Intel Xeon Platinum
8573C, nine reported logical CPUs. Pillow/PyYAML source APIs were available;
the native SVG backend and a selected publication store were absent. There
was no full generation timing, Rust validation, native gameplay run or device
measurement. Existing test source was read; do not report it as executed.

The accompanying `ambition-sprite-generation-review-2026-11-29.zip` keeps the
probe scripts, raw JSON, commands and detailed source reports under `evidence/`.
The six-frame and atlas fixtures are generated by those scripts. The
instrumented motion run replaces solving only to count scheduled work; the
semantic run uses real optimizers and Python projection/sampling witnesses.
Native acceptance described above remains implementation work.

Stop each cut when its concrete duplicate or lost contract is removed and
the stated consumer proof passes. Do not turn these packets into a universal
character DSL, mandatory skeleton migration, new dependency service, increased
worker concurrency, source-text policy test or full-cast parity campaign.
