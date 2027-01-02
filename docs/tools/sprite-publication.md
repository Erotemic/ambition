# Sprite publication

The renderer registers authored targets. A collection selects the targets to
publish. All targets use one bundle publisher, including static props, parts,
portraits, quality variants, shared atlases, and the director card.

The default library is `game/ambition_content_library/library.json`.
Use `--library <manifest>` or `AMBITION_CONTENT_LIBRARY` to select another library.

## Query without rendering

```bash
./scripts/regen/sprites.sh --list --scope all
./scripts/regen/sprites.sh --plan --json
./scripts/regen/sprites.sh --plan --target hand_saint --json
./scripts/regen/sprites.sh --check --json
./scripts/regen/sprites.sh --audit --json
python3 scripts/asset_inspector.py status --needs-generation --json
```

Use `--check --target <name>` to check only the requested targets. Pass several
names in one flag, space-separated, or repeat the flag. This check does not require library-wide shared
atlases. A full collection check also reports the shared atlas products.

The default scope is the selected library's collection in
`game/ambition_content_library/authored/sprites.yaml`. The `runtime` collection
is every registered target except the ones its `except` map names, each with a
reason (review sheets, a retired rig). A new target is published by the next
full build without being listed anywhere. `--scope all` includes the excepted
targets too. A full build publishes the collection in place of the store's
targets, so it drops a target the collection does not name. A target published
by hand that is then excepted is reported by the renderer test
`tests/test_runtime_collection.py`.

Render an excepted target for review with `--reference --target <name>`.
The command writes pages to `.agent/sprite_reference/`. The Asset Inspector
shows the collection exclusion in the target's inventory and keeps the
historical references in its lineage. The playable Mechanical Bull and Train
Robber forms carry their own transformation clips.

A plan lists known logical paths and unresolved membership. The number of
packed pages can depend on rendered pixels. `--list-outputs` lists declared
full-resolution paths; it is not an exact page inventory. To resolve exact
membership without publishing:

```bash
./scripts/regen/sprites.sh --resolve-layout --target hand_saint
```

This can render art. It leaves the selected publication unchanged.

## Build and publish

To review a portrait edit, run the portrait command from the renderer directory.
It writes the portrait PNG and RON to `generated/<target>/`.

```bash
(cd tools/ambition_sprite2d_renderer && uv run ambition-sprite2d-renderer portraits alice)
```

Use the publication command below to make the edit available to the game.
If only the portrait fields change in a config job, publication can reuse an
accepted part-first sheet. The publisher verifies its source record. The
worker restores sheet files by digest, then renders portraits and quality tiers.
The first full build records the separate sheet inputs. Use `--force` to draw
the sheet again.

Art never needs cargo:

```bash
./scripts/regen/sprites.sh --target hand_saint
./scripts/regen/sprites.sh --target hand_saint --missing-only
./scripts/regen/sprites.sh
python3 scripts/checks/check_quality_variants_are_fresh.py --require-evidence
```

Each build reads a private source snapshot and writes into a clean directory.
Pass the targets with one flag, space-separated, or repeat the flag:
`./scripts/regen/sprites.sh --target hand_saint alice_v2 --jobs 4` builds both
in one run, `--jobs` targets at a time (default half the CPUs, at most 6), and
publishes once. A shell loop of one target per run builds them one at a time and
publishes the whole set again for each one. `--missing-only` keeps every
selected target, including stale and partial products. When all requested
targets have selected products, the publisher skips the source scan and digest
cache and reads the final selection under the publication lock.
A targeted request does not build shared atlases or their other
parents. A full collection request still builds the shared atlas products.

Add `--json` to a sprite build or a scoped `backgrounds.sh` build to read its
receipt. Each unit reports its outcome and any bundle accepted by the run.
The selection records which bundle was available before and after the
publication cut. A missing-only build can accept a bundle and retain a
bundle another process published first. A scenery failure can leave its
accepted bundles outside the selection. The command returns a receipt on
these normal failures and sends progress to standard error.

Parallax reductions record the full-size image's logical path and digest.
Moving that image to another bundle keeps the conversion current if the
bytes and converter inputs match. The publisher checks the source digest
again when it selects new reductions.

The form pairs in `shared_part_pages` each have one bundle. Request either form
to build the pair from the same source snapshot. Each form keeps its own sheet,
draw table, and review images. At each tier, the publisher packs the exact
common rasters together and keeps the other rasters on private pages.

The second form of a pair can be a look of the first (`wren: wren_hooded`): the
same body and motion with other headwear. Its render calls
`chargen/sheets.py::publish_look`. The publisher compares the two rigs, records
only the parts that differ, and writes a table with an `over` field: the base
target, the base tracks that the look does not draw, and the base track that
each added draw follows. The sheet record is a copy of the base record. The
publisher refuses a look whose frame, bones or clips differ from the base, and
compares the joined table with a painted frame for each paint order. The game
joins the two tables when it loads them
(`ambition_sprite_part_format::parts::Published::over`).
To derive a selection from a world, use
`python3 scripts/asset_inspector.py preflight --world art --generate-missing`.
The publisher checks required members, image data, sheet rows, portraits, part
tables, body rigs, and referenced pages. When a built game validator is already
there (`target/debug/ambition_content`, or `$AMBITION_ART_CONTENT_BIN`), it also
parses each sheet with the game's own parser. Without one, that check is not run
and the game's loader reports metadata it cannot read.

Python, packages, fonts and the machine do not make art stale. Do not add them to
a recipe check (`docs/concepts/testing-and-validation.md#a-check-must-pay-for-its-time`).

Publication does not refuse concurrent work:

- A source change during a request does not discard the request.
  Each bundle records the inputs it was built from, so it reads as stale and the
  next build replaces it.
- The targets that build are published. A target that fails keeps its previous
  bundle, and the request reports the failure.
- When another agent published after this request planned, the request's
  changes are merged onto the newer selection, unit by unit (the last writer of
  a unit wins).
- A derived bundle (an atlas) whose parent changed stays selected and is listed
  under `stale` in `published.json`.

Accepted bundles can be reused by a later build if their recipes and files are current.
A build checks the selected bundle first. A history search uses the first
eight manifest tails to measure read time. Slower searches read a bounded
set of tails in parallel. The search considers results in bundle ID order
and checks the full manifest, recipe, and payloads before reuse.
Set `AMBITION_ART_PERF=1` to see the count and time in `coordinator.reuse`.

To find slow targets, keep the log of a build and report it. Use the report on
any machine:

```bash
AMBITION_ART_PERF=1 ./scripts/regen/sprites.sh --jobs 12 2>&1 | tee regen.log
python3 tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/performance.py regen.log
```

A worker can use about 2 GB. Finished targets stay in the store: if the build
stops, run the same command again.

For a read-only test of a search with no matching unit, run
`scripts/benchmark_publication_history.py --store <store> --repeat 3`
from the sprite renderer. See the
[search measurements](../../dev/ambition_dev_measurements/summaries/2026-12-02-western-sprites-and-authoring.md#publication-history-search).

A target's recipe records the files its render read, the directories it listed
(a glob of a data folder), the optional files it looked for and did not find
(a per-clip spec, `absent`), and its own row of the sprite policy (its static
prop). One of those optional files appearing makes it stale; a file added
elsewhere in the renderer, or an edit to the collections, leaves it current. Recipes recorded before 2026-11-18 key the name of every
source file and the whole policy file instead, and so read as stale (shared)
after any such change until they are rebuilt once.

A focused request includes the target's named static props and quality products.
Full collection requests rebuild shared atlases when their parent bundles change.
An atlas bundle keeps its pack state (never published): the next pack restores
the accepted pages and state into private staging, checked against their
recorded digests, and redraws only the pages of a sheet whose pixels alone
changed. A changed frame size, sheet set, packer or setting, or a state that is
missing or damaged, packs the tier again in full; both roads write the same
bytes.
Native source quality rendering remains available for targets that support it.
Other sheets use frame conversion and packing. Every request builds all tiers
that its product definition supports. Quality conversion uses the same
publication contract.

Scenery has scoped requests through the same bundle store:

```bash
./scripts/regen/backgrounds.sh --theme art --skin art --missing-only
./scripts/regen/backgrounds.sh --missing-only
```

Repeat `--theme` and `--skin` to select several units; the run draws `--jobs`
units at a time and publishes once. These requests keep other published
scenery. `--missing-only` alone selects every scene, skin and sky
part, and builds only the ones that have no published product (the rule of
`sprites.sh --missing-only`). It does not draw the placeholder profiles.

The umbrella passes the flag to both bundle publishers:

```bash
./scripts/regen/assets.sh --missing-only                     # every category
./scripts/regen/assets.sh --missing-only backgrounds sprites
```

Music, SFX and the quality variants are incremental already, so they run as
they do without the flag. The T-rex's `trex_enemy_gameplay` target publishes gameplay
geometry without a sheet. The `trex_enemy` presentation target declares it as a
dependency. Both read the same source rig; gameplay does not read a quality tier.

`AMBITION_ART_CONTENT_BIN` selects a prebuilt validator. `--jobs N` limits render
workers, to a maximum of six. `--force` rebuilds selected targets.
`AMBITION_ART_PROFILE_DIR` records worker line profiles. `LINE_PROFILE=1` selects
a profile directory when the shell launcher is used.

On Linux with a systemd user manager, set `AMBITION_ART_MEMORY_LIMIT_MIB`
to give independent sprite publications one memory limit. For example,
run `AMBITION_ART_MEMORY_LIMIT_MIB=6144 ./scripts/regen/sprites.sh --jobs 2`.
Use the same value in each run that must share the limit. The scope counts
discovery, source snapshots, frame rendering, and child tools. It ends when
its last process exits. A run stops before discovery if joining would leave
a group with its own limit. The kernel can stop a process if the scope runs
out of memory.

## Characters that draw from parts

A character with a part flipbook publishes parts and draws. It publishes no
baked sheet page. Its sheet record keeps the rows, times, boxes and feet, and it
gets them from the recorded draws.

- The publisher records each draw. It paints a whole frame only where something
  reads the picture: one sample of each clip, the canonical frame and the
  portraits. The sample must match the replay of the draws.
- Art that reads its own painted pixels (a trail made from earlier frames) must
  paint its frames to record them. Draw through the shared rig functions. A
  direct `ImageDraw` call on the frame is not recorded, and the sample refuses it.
- To paint each frame for review, use `--reference --target <name>`. To check
  each frame against its paint, set `AMBITION_PART_FIRST_AUDIT=1`.
- `baked_pages` in `authored/sprites.yaml` names each sheet that must keep its
  pages, and the reason.
- Quality tiers crop and reduce each part. They never reduce a packed page.
- The publisher compares the cost of parts and pages (`realization_by_cost`).
  Do not convert a character only to use parts. The Art cast kit
  (`_art_cast_kit.py`) keeps its pages: its shapes bend in each frame, and its
  parts used more texels than its trimmed pages.
- A clip moves between its keys only when an oracle of its own rig accepts the
  middle poses (`devtools/tween_oracle.py`, `tween_rows` in the policy). Two
  draws that pair are not sufficient evidence: limbs went to wrong places.
- An optimization can join or split a named track. The point and box readers use
  `track_geometry`, which keeps the geometry from before the optimization.
- An alternate-facing row uses the same clock, tween rows and reflection plane as
  its source row (`mirror_of`).

## Accepted files

The default store is
`game/ambition_content_library/generated/art_publication/`.
`AMBITION_ART_STORE` selects another store. The store is generated and ignored
by Git. Its structure is:

```text
bundles/<digest>/manifest.json
bundles/<digest>/runtime/full/...
bundles/<digest>/runtime/half/...
bundles/<digest>/runtime/quarter/...
bundles/<digest>/runtime/potato/...
bundles/<digest>/review/full/...
objects/<sha256>.png
published.json
```

The bundle manifest lists every member, its hash, the recipe, and parent bundle
identities. `published.json` maps logical asset paths to accepted immutable files.
One atomic replacement selects a complete request. If another
publication moved the base, the request merges onto the newer selection. Only a
layout migration refuses a changed base. Previously selected bundles remain readable.

Runtime readers, static embedding, packaging, and the inspector use this
selection. Logical asset names remain independent of bundle storage paths.
Consumers can still provide authored overrides through their own asset source.

When the store accepts a runtime PNG, its bundle member links to the verified
payload in `objects/`. A repair of that payload restores all links to it.
`./scripts/regen/sprites.sh --share-selected-pngs` shares repeated PNGs from
older selections. The command keeps the accepted bundle manifests, member
paths, and `published.json`.

A bundle keeps two review files of a target, which the art inspector shows: a
still image (`<target>_canonical.webp`) and a vector design (`<target>.svgz`).
`publication_review.py` of the renderer has the rule. Labeled sheets, debug
sheets, rigs and mirrored copies are not published, and a publication does not
draw a labeled sheet. To see a full sheet, use `./scripts/regen/sprites.sh
--reference --target NAME`. `./scripts/regen/sprites.sh --compact-reviews` puts
older selected bundles in this form. It renders nothing. Use `--gc` after it.

An absent `published.json` is an empty selection, not an error. A runtime
that reads its files continues without the generated art: each missing sheet
shows as a placeholder. The library prints one warning per process that names
the missing families, the store, and the query command. A build that embeds
its content (`static_content`) stays strict and refuses an absent store.

To ask what is missing or stale without a build or a renderer toolchain:

```bash
python3 scripts/content_status.py            # all families, text
python3 scripts/content_status.py --json     # the same, for a tool
python3 scripts/content_status.py --require-complete   # status 1 when incomplete
```

It reads `library.json`, `published.json`, the manifest of each selected
bundle, and the library sources that each game pack declares. It is fast and
it always exits 0 unless `--require-complete` is given. The exact check of
each producer is `python3 scripts/regen/generate_library_content.py --check` (it
needs the renderer toolchains).

`--audit` reports old loose files as unmanaged. It compares their logical names
and bytes with the selected publication when possible. It also lists historical
bundles. It deletes nothing. No known game use is not a reason to delete art.

For an existing checkout, `--adopt-existing PATH` can import old runtime files.
Imported bundles have unknown source evidence. Only a real build establishes a
current recipe. The import does not claim that current source produced old pixels.

Generation and Cargo builds can run at the same time. The exception is a
`static_content` build; see the
[regen guide](../../scripts/regen/README.md).

## Offline publication cleanup

Inspect the whole library first. The summary groups allocated bytes by reason.
The JSON report also lists each bundle ID, unit, age in days, size and reason,
and each shared PNG object. The estimate excludes files with multiple hard
links. A report can change if a producer writes to the store during the scan.

```bash
./scripts/regen/sprites.sh --storage-report
./scripts/regen/sprites.sh --gc --dry-run --json > /tmp/art-report.json
```

The collector keeps the current selection, all saved sync selections, explicit
pins, and their bundle dependencies. It also keeps bundles whose manifests
are less than seven days old and the newest other bundle for each selected
unit. Manifest time gives the age of a local copy. It cannot tell which
bundle the game used last. Use `--grace-days N` to change the time limit.
The collector follows parent links from all retained bundles. It keeps PNG
objects that retained bundles reference and objects within the grace period.

`--gc --no-history --grace-days 0` keeps only the selection and the pins. Use it when
space is short. A sync then has no saved selection to restore.

To keep an exact build or character, put a JSON object in `pins.json` next
to `published.json`. Each label maps to a list of full bundle IDs from the
report. For example, this command shows the entry for one selected target.

```bash
jq '{"Fia review": [.bundles["target:fia"]]}' game/ambition_content_library/generated/art_publication/published.json
```

For a release, pin all bundle IDs from its selection and save its selection
file. Keep the pin file with the store. Remove a label when you retire that
pin. Pins do not transfer through sync. The collector does not change
[maintained looks](generated-visual-tools.md#maintained-character-lineage-variants)
or inspector lineage previews.

**Stop all readers and writers in all checkouts that share the store before
deletion.** Include games, inspectors, producers, sync and package jobs.
The sync and publication locks cannot detect readers of old bundle paths or
a producer that has yet to publish. Review the report and pins, then run
`./scripts/regen/sprites.sh --gc --apply` with the same grace period.
This command computes a fresh plan and removes only entries marked `unused`.
A later build may need to regenerate removed products.
