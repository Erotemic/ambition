# Sprite generation and iteration

**State:** proposed implementation cuts after the 2026-11-29 focused source
review. Engine source: `c903d99e8c2e3be689d4225fe466911cf995afa7`.
Sprite source: `0905e4d3222574fbd0d84bcba6431704a8c8902f`.
The root's `a8888b76` commit adds the preceding planning review only.
This pass ran small Python source-path probes. It did not run the engine,
render the character roster, or inspect a selected publication store.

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

**Finding.** [Townsfolk](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/townsfolk.py)
computes `publication_rows(game)` before `_rigs`, but passes those rows only
to the later sheet publisher. `write_character` first calls `character_svg`
and then `build_rigs`; both call `draw_views`. `build_rigs` requests every clip
for every view. The existing
[`library_clips(names=...)`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/chargen/motion.py)
can restrict names, but that route does not supply them. `publish_views` also
constructs the full motion library to get its view policy.

A work-count probe ran the production writer and real vector drawing for
`port_wren`, replacing only `solve_clip` with a counting stub:

| Observation | Count |
| --- | ---: |
| Selected published rows | 27 |
| Available motion clips | 209 |
| Scheduled solves across five views | 1,045 |
| Motion-library constructions | 6 |
| Drawing passes for the same views | 2 |
| Direct selected row/view dependency pairs | 31 |

The 31 pairs include composed idle views and `Clip.turn` views. They are a
lower bound until reference, geometry, canonical, portrait and review demand
is included. This probe did not solve clips or time rasterization. It does not
establish a 1,045-to-31 end-to-end reduction.

**Change.** Resolve a family-local preparation request before building rigs.
It identifies the requested products and the clip/view closure they need.
Use the existing name filter and one built motion library. Share the existing
`Figure` and `DrawnView` results between SVG serialization and rig binding
within that request. Full exported SVG output can retain all views without
forcing every motion clip to be solved in every view.

The closure must include `COMPOSED` turn rows, source views selected during
`Clip.turn`, canonical/reference frames, required geometry and explicit full
review/export demand. Preserve physical asymmetry and existing mirrored clip
reuse. The [sheet consumer](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/chargen/sheets.py)
chooses views over time; filtering each row only by its default view is wrong.
It also builds `RiggedCharacter.views` from the first rig document's clip list.
That currently works because every view contains the full library. After
per-view pruning, a front document with only `idle` cannot serve as the global
row inventory. Carry the selected global row/view policy from the resolved
library, or merge the relevant document policies; remove the arbitrary-first-doc
assumption. Frame count/duration still come from the selected solved clip,
which can refine sampling. Exported chargen SVGs remain disposable projections
under SA1.

**First proof and removal.** Compare an ordinary townsfolk profile, a custom
one-row request and an asymmetric target with a turn. Check selected output
images, runtime parts, frame metadata and required preview/export coverage.
Record actual solve/library/draw counts and wall time separately. Remove the
second `draw_views` call and unconditional full-motion preparation from the
selected route. Keep an explicit full-library request. Do not add a persistent
geometry cache to remove same-request duplication.

## G2 — derive motion from resolved family geometry

**Finding.** The [ratite builder](../../../tools/ambition_sprite2d_renderer/scripts/build_ratite_rigs.py)
states that SVG owns the joints. Its `Bird` table nevertheless copies the
body/ankle rest coordinates, and `standing()` uses those copies to create
neutral foot channels before reading the SVG.
[`CreatureSpec` preparation](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/rigbuild/creature_rig.py)
later derives skeleton and IK rest positions from the actual SVG joints.

A no-raster probe used the real builders and a temporary copy of Kiwi's SVG.
Moving only `near_ankle.cx` by 16 SVG units changed the generated IK
`near_foot.rest_x` from **1 to 5 logical pixels**. The generated idle
`near_foot_x` stayed **1**. This shows that a supported source edit can leave
two rest authorities in disagreement. It does not show that the shipped Kiwi
is currently misaligned.

**Change.** Read and validate this family's geometry once. Give its resolved
rest measures to both the skeleton builder and the existing motion factory.
Make SVG-unit to logical-pixel conversion explicit. Keep stride, lift, sit,
wing, attack, taunt and death controls authored. An intentional neutral offset
is an offset from resolved rest, not another copy of the rest coordinate.

**First proof and removal.** Use Kiwi and one tall ratite. A joint edit must
update skeleton and neutral targets consistently; authored motion style and
timing remain stable. A numeric builder test can cover the geometry relation
without rendering a roster. Remove copied rest-geometry columns from `Bird`.
Keep `CreatureSpec`, shared IK and the family's motion vocabulary. Other
creature families can adopt this relation when they have the same need.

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

### Interpolation policy before sharing

**Finding.** [`_part_first_rows`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/sheet_build.py)
calls `build_rig_flipbook` with no tween rows. `publish_rig_flipbook` and
`write_part_first` assign the final tween policy after optimization. Yet
`_drawn_from_sources` already has a raster-swap guard that needs the row's
Linear policy before it shares a source.

A two-frame quarter-turn fixture retains two raster sources when Linear is
known early. With late policy it shares them into one source. The endpoint
images differ by at most one channel level, but the late-policy midpoint adds
a minus 45-degree turn and differs by up to 255 channel levels. The
[native sampling rule](../../../crates/ambition_sprite_sheet/src/character/rigged.rs)
rejects signed-scale reversals; that protection does not reject this positive
scale quarter-turn. The executed fixture used Python `tween_draws`; native
sampling source was inspected, not executed. This is a lowering witness,
not a character run.

**Change and proof.** Resolve final row tween policy before optimization and
pass it through the existing builder. Keep the raster-swap and signed-scale
guards. Compare endpoints and the midpoint using native sampling, including
the quarter-turn case. This correction can land before explicit semantic
boxes. Delete the late first assignment of policy; writing should not change
the assumptions under which the parts were optimized.

## G4 — reuse evaluated and validated frame results

**Finding.** `build_rig_flipbook(paint=False)` creates reference images and
recomposes all accepted frames for its final replay check. It discards those
images. `_part_first_rows` then repaints first/canonical frames and recomposes
the remaining frames to derive sheet measurements.

A real `build_sheet(parts=True)` fixture with six 32 by 32 frames produced no
baked sheet. It made six record-only calls, four painted calls and fourteen
recompositions: four unshared references, six final replays and four fresh
metadata recompositions. This is a call count, not a timing result. It locates
repeated work after the final replay; sharing candidates can add further work.

**Change.** Let the final validated frame supply the exact facts required by
the sheet builder. A callback or transient build result is enough. Retain
only needed facts and requested images, with bounded lifetime. Keep source
paint and accepted-replay roles explicit: the first/canonical painted image
can differ within replay tolerance, so replacing it can change alpha/body
measurements. Preserve density reduction, alpha semantics, whole-clip effects,
painted fallback, requested reference sheets and all replay guards.

The same rule applies earlier inside a family.
[Robot](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/player_robot_v3.py)
already passes a solved pose into drawing/effects, but `frame_meta` solves
again and `eye_landmarks` calls metadata again. Share the resolved sample
where source document, view, clip, phase, mirrored source, planting and mapping
are the same. Its body-rig row subset remains explicit. A bare `(row, index)`
key cannot describe all those inputs. Reuse current family structures and
`RigDocument.render_at(solved=...)`; a universal pose representation is not
required.

**First proof and removal.** Use the small part-first fixture to check exact
manifests, frame facts, sampled parity, quality products and page-less output.
Remove the post-validation recomposition loop used only to recover those
facts. A Robot follow-up removes duplicate frame metadata/eye solving for the
same sample. Measure peak memory and real target time; retaining every full
RGBA frame indefinitely would move the cost rather than remove it.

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
A later Fia customer can replace the generic
[`custom_head`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/chargen/custom_head.py)
overlay-name dispatch with an explicit family art contribution. Keep her
artist and shared motion; do not add another plugin registry.

### Optional inputs include absence

**Finding.** [`read_record`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/read_record.py)
observes successful reads and enumerated directories. It does not record an
absent `Path.exists()` candidate.
[`AuthoredSwingFighter.spec_for`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/_authored_swing_fighter.py)
uses that branch for optional per-clip spec files. Its library enumerates
`poses` and `clips`, not necessarily the sibling `specs` directory.

A scratch fixture called the production lookup, recorder and recipe checker.
The first lookup returned `None`. Adding the optional file changed the lookup
to its dictionary, but the old recipe still reported `current` with no reasons.
This was an API-boundary witness, not a full performer publication. A worker
that happened to enumerate the relevant directory could invalidate anyway;
correctness must not depend on that incidental read.

**Change and proof.** Record optional source absence/presence through the
existing evidence mechanism. A narrow directory observation can be the first
repair; a path-specific negative observation avoids invalidating unrelated
siblings. Include absent parent directories. Check absent-to-present,
present-to-changed, present-to-absent and unrelated-file controls. Preserve
scoped listings, per-target policy and immutable source snapshots. Do not
restore whole-tree invalidation or reuse a worker cache while omitting its
dependency observations. Studio reuse and bundle reuse have different owners;
both must describe the inputs that can change their result.

## G6 — reuse the existing incremental atlas operation

**Finding.** `publication.build_packs` skips a wholly current atlas. When work
is needed, it creates new temporary output and state paths. It accepts only
the catalog and PNG pages, then discards the state. The next rebuild therefore
cannot use `pack_tier`'s existing same-geometry patch path.
Focused `--target` builds do not maintain shared atlases. This cut applies to
the collection-build routes that do; it is not a claimed cost in every target
regeneration.

Atlas parents are whole target-bundle identities. A changed recipe, portrait,
review image or actor sidecar can invalidate all atlas tiers even if the
consumed sprite manifests and pixels are identical. Keep this distinct from
lineage: current selection correctly records which parent bundles produced a
derived output. A reuse change must preserve that relation.

A synthetic pack-only probe used 12 sheets, 24 frames each, four 512-pixel
pages and one worker:

| Work | Elapsed time | Sheets decoded | Pages rewritten |
| --- | ---: | ---: | ---: |
| Empty state | 0.1821 s | 12 | 4 |
| Warm unchanged, three runs | 0.0053–0.0055 s | 0 | 0 |
| One recolour, retained state | 0.0265 s | 1 | 1 |
| Identical edited inputs, fresh state | 0.1613 s | 12 | 4 |

The patched and fresh catalog and PNG bytes matched. The probe excludes
target rendering, source snapshots, subprocess startup, acceptance and final
selection. Cold and edit paths have one sample each. These results show the
helper's capability; they do not estimate a roster regeneration speedup.

**Change.** Restore verified prior state and pages into private staging, run
the existing incremental operation and accept new immutable output normally.
State is an optional acceleration artifact tied to exact inputs, code and
layout parameters. Missing/corrupt state must fall back. Never patch accepted
pages in place. The first cut can reuse state even while conservative parent
invalidation remains. A later cut can distinguish consumed-member identity
from parent lineage, updating eligibility and stale-parent reasoning together.
Preserve original derivation provenance and validate reuse against current
unit, logical member path/tier, digest set, sheet membership and pack settings.
Do not overwrite an old immutable parent map or exempt all parent changes
from staleness. Eligibility and selected-state checks need the same proof.

Ordinary atlas eligibility also calls `store.integrity` without the target
digest memo, so full-collection no-op checks read atlas payload bytes. Thread
the existing memo through this check; keep deep audit explicit. This is build
eligibility, not a regression in completed metadata-only `Store.publish`.

**First proof and removal.** Exercise the actual publication handoff with a
small store: unchanged, recolour, changed trim, changed manifest timing/offset,
added/deleted sheet, changed packer/settings, interrupted state write and
corrupt prior data. Compare fresh and reused outputs. A nonconsumed parent
edit must retain valid lineage while avoiding unnecessary packing after that
cut lands. Remove unconditional empty-state staging. Keep full layout fallback,
gutter/trim checks, stable output and current packing algorithms.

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

Within the sprite lane:

1. Pass tween policy before sharing (G3) and record optional absence (G5).
   Both have small correctness witnesses and can proceed independently.
2. Narrow demanded motion and reuse drawn geometry (G1). This is the strongest
   counted preparation candidate. Resolve the full dependency closure first.
3. Connect atlas state reuse (G6). It removes a proven caller/helper mismatch
   without changing the packer or target worker model.
4. Reuse validated frame facts (G4), preserving source-paint measurement roles.
5. Complete stable semantic points/boxes (G3) at the native reader, and join
   ratite rest geometry to motion (G2). These remove two independent meanings
   that can disagree after an otherwise valid edit.
6. Finish the named-target recipe/preview route (G5 with SA1). Use the same
   resolved inputs; then expand to Fia/Alice only as their hooks are needed.

This is implementation sequencing within one owner, not a change to the
queue's product priority. Parallel work must coordinate edits to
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
