# `scripts/regen/` — content regeneration

Every script here rebuilds generated content from its authoring source. They are
all independently runnable and take `--help`. The asset umbrella prepares
current runtime products. Lineage previews are a separate, explicit operation
and use maintained current sources.

## Synchronize accepted generated content between development machines

Install `scripts/sync_assets.sh` (and the renderer submodule that supplies
`publication_store.py`) in both checkouts through the normal Git workflow.
Both hosts need Python 3.11+, SSH and rsync with `--secluded-args` support.
No renderer environment or game build is needed for transfer.

```bash
./scripts/sync_assets.sh --from namek                      # pull, including a fresh assetless checkout
./scripts/sync_assets.sh --to toothbrush                   # push
./scripts/sync_assets.sh --from namek --dry-run             # no destination writes
./scripts/sync_assets.sh --from namek --only sprites        # sprites, VFX, atlases, gameplay metadata
./scripts/sync_assets.sh --to toothbrush --only audio       # music and SFX
./scripts/sync_assets.sh --from namek --only backgrounds    # backgrounds and quality variants
./scripts/sync_assets.sh --from namek --remote-root /home/joncrall/code/ambition
./scripts/sync_assets.sh --from namek --objects-only         # import bundles without changing selection
```

The local root comes from the script location, not the working directory. The
remote root defaults to `$HOME/code/ambition` on the SSH host. Use your normal
SSH host aliases, users, ports and identity settings. `--only` is repeatable;
`fonts`, `music`, `sfx`, `sprites`, `backgrounds` and `variants` are supported.
`audio` means music and SFX; backgrounds and variants always travel together.

**When SSH cannot reach the other host,** send one file by any route, such as
`wormhole send`. The import checks each payload and follows the same rules as a
sync.

```bash
./scripts/sync_assets.sh --export art.tar.gz --only sprites   # on the host with the art
./scripts/sync_assets.sh --import art.tar.gz                  # on the other host (--dry-run plans)
```

For a smaller file, first write `--inventory have.txt` on the receiving host,
send that list back, and add `--have have.txt` to the export.

**A sync updates; it does not replace.** Units that only the destination has
stay selected. When a unit's two bundles differ, the histories decide. Each
store records in `.sync-shared.json` the bundles that it has had, and that
history travels with a bundle:

- the source has had the destination's bundle: the source's is newer, and is
  taken;
- the destination has had the source's bundle: the destination's is newer, and
  stays;
- neither: a conflict. The destination's stays, and the output names every
  conflict and the inputs that differ. A first sync between two stores has no
  history, so each unit that differs is a conflict.

Settle a conflict with `--take UNIT` (the source's) or `--keep UNIT` (the
destination's). Both repeat and accept patterns such as `'target:museum_*'`.
The answer is recorded and travels with later syncs. A choice is per unit, and
some units are large: all SFX are one unit, and so are `target:entities` and
`target:item_props`. When both sides added something to one unit, merge its
sources in Git and regenerate it.

An incoming unit that needs files of a unit that was not taken is held back and
named. If a path moved to another unit on the source, the unit that owned it is
deselected.

To collect the work of several machines, pull each one with `--objects-only`
first. Then pull each one again and settle its conflicts, and push the result
to all of them.

`--only` limits this to the requested families and their selected dependencies.
`--mirror` makes the selection equal the source's instead: it deselects the
units the source does not have. Use it to drop retired units. The plan prints
both selection generations and counts of added, replaced and removed units;
`--dry-run` shows it without a write. `--objects-only` imports complete bundles
and leaves the active selection unchanged. Nothing deletes historical bundles
or objects.

All six current producer families publish through the same store. The command
captures the selected bundle closure and transfers only missing immutable
manifests and payloads. Runtime PNGs share `objects/<sha256>.png`, so a shared
object travels once even if many bundles reference it. Old inline PNGs still
work. Complete bundles include all their runtime tiers, review products,
provenance, recipes and private atlas packing state. They can be reused for
subsequent incremental generation. The command does not copy Git or authored
sources, build outputs, producer caches, staging directories, historical
unselected bundles, legacy loose runtime files or standalone review exports.
The latter are not part of an accepted publication; publish them through their
owner first if they are needed. Custom environment-selected stores are outside
this command: it operates on the shared library declared in each checkout.
Use an independent destination checkout, not a worktree with a mirrored
publication selection or bundle manifests.

The source scan reads bundle metadata in parallel. Both stores check the
selected closure on each run. A sync with only a few changed bundles can
spend more time on store checks than on transfer.

Rsync writes to `.sync-incoming/` inside the destination store. It uses normal
incremental transfer with compression and retains partial files. It does not
use `--delete`. Newly received payloads are checked against recorded digests
before installation; already accepted files are reused by identity and size
rather than rehashed. Use the existing deep publication audit if there is a
reason to suspect corruption of same-size accepted files. New bundle directories
are installed atomically; missing members of an existing bundle can be repaired
with atomic file replacements. The existing `Store.publish()` lock and atomic
selection replacement install the selection last. If another publisher moved
the destination selection during transfer, the selection cut refuses rather
than overwriting that work. The received bundles remain available: rerun the
same command to reuse them. Ordinary generation is not locked for the duration
of the transfer. A separate sync-session lock serializes use of the destination's
resumable staging area.

There is no online garbage collector or reader-lease protocol in the current
store. Source bundles remain available when ordinary generation advances the
selection. Do not manually prune either store during synchronization, and do
not delete its staging area while rsync is active. As with regeneration, do not
change the active selection during a static-content build. Sync is not a
transaction over arbitrary generated directories or the already-running game.

When sync replaces a previous selection, it retains that selection under
`.sync-selections/<generation>.json` and prints the generation to restore. On
the destination, run:

```bash
./scripts/sync_assets.sh --restore <previous-generation>
```

Restoration uses the same publication owner and requires retained dependencies;
it does not resurrect manually deleted bundles or bypass publication dependency
checks. The [offline collector](../../docs/tools/sprite-publication.md#offline-publication-cleanup) keeps all saved selections.

Different Git revisions are allowed. Transfer does not make stale generated
assets current and does not run Git updates or regeneration. Schema, immutable
identity, authored path collisions and publication dependency checks can refuse
the selection while retaining the old one. In particular a stale derived
variant that the source kept selected may be refused as a newly selected unit
by the existing publisher. Regenerate that variant at the source or import
with `--objects-only`. A successful publication cut is not a proof that every
runtime metadata format is supported by a different engine revision.

The command reports the destination's existing quick content status after a
successful cut (before transfer for dry-run). For an exact producer plan, run on
the destination:

```bash
python3 scripts/content_status.py
./scripts/regen/assets.sh --plan
```


## Remove the light dots from art that is already published

Art published before 2026-12-24 can have light dots along its outlines. New
renders do not. To correct the published sheets without a redraw, run this once
on each machine that renders its own art:

```bash
cd tools/ambition_sprite2d_renderer
PYTHONPATH=. ~/.cache/ambition-tool-venvs/ambition_sprite2d_renderer/bin/python \
    -m ambition_sprite2d_renderer.devtools.settle_published_edges --jobs 4
```

It took about a minute for 165 bundles. Art that was current stays current. Use
`--dry-run` to count the pages first. If another publication lands at the same
time, the command stops and changes nothing: run it again. Do not run it on a
machine that gets its art from `sync_assets.sh`; sync again instead.

A strong glow against a dark outline can still show a faint line. The game
filters straight-alpha textures, and stored colours cannot correct that fully.

## Rollback schema baselines

`python3 scripts/regen/rollback_schema.py` records the rollback schema after a
rollback row is added, removed or renamed: the readable dump
(`game/ambition_app/tests/rollback_schema_baseline.txt`, from the live registry)
and the guards' frozen slice (`scripts/baselines/rollback-schema-baseline.json`).
A row change needs no schema version bump; the peer fingerprint hashes every
row. Bump `GGRS_ROLLBACK_SCHEMA_VERSION` only when encoded bytes change
(`scripts/measure/rollback_codec_shape.py`) or when the script refuses because a
custom checksum's projection changed under an unchanged row.

## Maintained lineage variants

Use `./scripts/regen/lineages.sh --all` to draw maintained character variants
with the current authoring framework. Use `--plan --json` to inspect their
sources. No Git archive is required. `--archive-reference` selects the separate
archive research tool. Neither mode publishes runtime skins.
See [maintained lineage variants](../../docs/tools/generated-visual-tools.md#maintained-character-lineage-variants).

## Why these outputs are gitignored

⭐⭐ **The megabytes are DERIVED; git carries the small authored sources.** A
renderer target is a few KB of Python or config; its published sheet is a PNG
plus metadata. A cue is a `.music.yaml`; its render is audio. Keeping the inputs
under version control means they diff, review and merge like code, while the
large outputs stay reproducible rather than committed — so "the asset is
missing" is never data loss, it is a build that has not run here yet.

⇒ That also fixes where to make a change: **edit the source and re-render.**
Hand-editing a published `.png`/`.ron`/audio file produces work the next regen
silently discards.

## ⛔ If a test fails in a crate you did not touch, check for missing assets FIRST

The sheet table comes from the accepted art publication. A development build
reads its immutable files at runtime. A static build embeds the same selected
metadata. See [sprite publication](../../docs/tools/sprite-publication.md) for
planning, generation, exact membership, and unmanaged files.

| symptom | fix |
|---|---|
| one list naming EVERY move: *"no shipped FX spritesheet has a row by that name"* | `./scripts/regen/sprites.sh` |
| `expect("its manifest is baked")` on a portrait | `./scripts/regen/sprites.sh` |
| `error: couldn't read …/assets/fonts/bundled/InterDisplay-Regular.otf` | `python3 scripts/regen/grab_font_assets.py` |
| art draws at a stale tier | `./scripts/regen/quality_variants.sh` |

Read the selected sprite products with `./scripts/regen/sprites.sh --check`.

A bundle is current only when every input it recorded is unchanged: that is the
guarantee. A stale bundle is directly stale when one of its own inputs changed,
or possibly stale when only shared renderer code, the toolchain or the set of
renderer files changed. An input is the bundle's own when at most five bundles
read it or its name matches the target. `--loose` rebuilds only directly stale
and missing bundles and keeps possibly stale ones. A plain run renders those too.

```bash
./scripts/regen/sprites.sh --loose          # what its own edits changed
./scripts/regen/sprites.sh                  # everything not strictly current
```
Use `--plan --json` to see definitions and selected builds, and `--audit --json` to inspect old loose
files. `./scripts/regen/sprites.sh --check-toolchain` checks the renderer setup.

A regen needs no Cargo build and can run beside one.
⚠ Do not run a regen concurrently with a `static_content` build or with a
running test: one writes the files the other is reading.

## Select what to regenerate

Sprites, backgrounds, quality variants, music, SFX, and fonts accept the same
selection options. Pass them to a family command or to `assets.sh`.

| Option | Result |
|---|---|
| `--plan` | Show the units that the command would build. |
| `--check` | Report freshness and return a nonzero status for a missing or stale unit. Add `--loose` to accept possibly stale units. |
| `--loose` | Build missing, incomplete, and directly stale units. Keep units that are only possibly stale. |
| `--only-possibly-stale` | Select published units whose staleness comes only from shared inputs. |
| `--only-missing` | Select unpublished units. `--missing-only` is an alias. |
| `--force` | Build every selected unit, including current ones. |

```bash
./scripts/regen/assets.sh --plan --only-possibly-stale backgrounds sprites
./scripts/regen/assets.sh --only-possibly-stale backgrounds sprites
./scripts/regen/assets.sh --check --loose
./scripts/regen/music.sh --plan --only-possibly-stale --json
```

A unit can be a sprite bundle, a background scene, a quality conversion, a
music cue, the SFX bank, or the font bundle. For backgrounds, `--theme` and
`--skin` select individual scene bundles. The bulk background bundle includes
the placeholder profiles. The background `--only-missing` workflow selects
unpublished scene, terrain, and sky bundles. Sprite atlases are maintained with
a regular unscoped sprite build. Native scenery tiers are part of their source
bundle. Standalone quality conversions follow the accepted full-size source.

Music uses loose selection by default. `--include-shared` adds possibly stale
cues to an ordinary music run. Use `--cue id,id` to limit the cue selection.
Each family command accepts `--json` with `--plan` or `--check`.

## Selected library and accepted products

The `producers` table in `game/ambition_content_library/library.json` selects
fonts, backgrounds, sprites, quality variants, music, and SFX. Set
`AMBITION_CONTENT_LIBRARY` to use another library manifest.

Each producer writes to a private staging root. The existing immutable store
accepts a complete result. A failed build keeps the accepted selection. Runtime
readers and packages use that selection. Old loose outputs do not define runtime
membership within a published producer's declared roots.

```bash
python3 scripts/regen/generate_library_content.py --check        # all declared media
python3 scripts/regen/generate_library_content.py --check music  # one family
./scripts/regen/sprites.sh --check                         # sprite bundles
python3 scripts/checks/check_quality_variants_are_fresh.py        # quality products
```

Freshness includes source files, generator code, tool versions, and the audio
renderer's dependency identities. Audio generation can reuse current renders.
`--skip-render` refuses stale audio. Review reports and conversion receipts stay
in review roots. They are not runtime package members.

## The umbrella, and the pieces

```bash
./scripts/regen/assets.sh                    # everything, in dependency order
./scripts/regen/assets.sh sprites variants   # just these, same order rules
```

`assets.sh` with no arguments runs every declared producer in dependency order.
It also refreshes music cues that are stale because of shared inputs. Use
`--jobs 1` to limit each renderer to one worker.
`run_developer_setup.sh` calls `scripts/setup/generated_content.sh`, which builds
the validator, runs the producers, and checks accepted products. A required
producer or freshness failure makes setup fail.

| script | what it rebuilds | notes |
|---|---|---|
| `assets.sh` | the umbrella | takes category names; `--help` lists them |
| `grab_font_assets.py` | declared fonts and licenses | archive hashes are pinned in library policy |
| `backgrounds.sh` | procedural background / parallax families | |
| `sprites.sh` | the sprite suite and shared atlases | the long one |
| `quality_variants.sh` | reduced-resolution tiers of the above | `--sprites-only`, `--backgrounds-only`, `--tier`, `--target`, `--force` |
| `music.sh` | in-game music cues | checks its submodules out at their pins and builds its venv itself; `--setup` does only that. See [music from a fresh clone](../../docs/tools/generated-audio-tools.md#music-from-a-fresh-clone) |
| `music_provenance.py` | each music score's `created:` and `composed:` lines | `--check`, `--fill` (from Git), `--stamp <cue> --by <model> [--recomposed]`; renders nothing. See [score records](../../tools/ambition_music_renderer/docs/musicir_v3.md#score-records-created-and-composed) |
| `sfx.sh` | SFX cues and the packed `.sfxbank` | needs the SFX renderer submodule; downloads the public samples that are absent |
| `source_navigation.sh` | the generated `.agent/` navigation index | not content; regenerates agent aids |

## ⛔ The trap: "the setup ran" is not "the content is current"

Measured on `calculex`, 2026-08-29: **998 sprite sheets ~11 days stale**, and
`backgrounds/parallax_layers_0_5x` / `_0_25x` / `_potato` did not exist at all.
The game therefore drew OLD art at Low/Medium and NO parallax art at all — so the
tiers meant for weak hardware were the ones most likely to be broken, on the
machines least able to notice.

⭐ **The checker already existed and nothing called it.**

```bash
python3 scripts/checks/check_quality_variants_are_fresh.py   # says exactly what is stale
./scripts/regen/quality_variants.sh                   # fixes it, incrementally
```

`run_developer_setup.sh` runs that check at the end. A stale result makes setup
fail. ⚠ Regeneration is INCREMENTAL — a sprite bundle is rebuilt when its
recipe or an accepted member has changed — so re-running is cheap and
`--force` is the escape hatch when a freshness check is what you distrust.

Timings on `calculex` (i7-7700HQ, 6 threads): backgrounds ~3.5s, all 998 sprite
sheets ~175s.

## Coverage checks

Run `python3 scripts/checks/check_regeneration_coverage.py` to check the sprite publish
plan, the music roster and files, the SFX bank, and generated scenery files.
Use `--family sprites` (or `music`, `sfx`, `backgrounds`) for one family.
Use `--plans-only` when runtime assets are absent. This mode checks source
coverage, not published file presence. The repository tooling tests run this
mode. The asset umbrella checks published files after regeneration. The music
script also checks its published files and registry.

Active music scores define registry entries even before a render exists. A
missing render must fail the coverage check; it must not remove the track from
the registry.

## Adding one

Keep the shape the others have, because it is what makes them composable:

1. `--help` prints the header comment (the `print_help` awk idiom the others use
   — the file's own comment block is the usage text, so they cannot drift apart).
2. Compute `repo_root` two levels up — ⚠ these live in `scripts/regen/`, not at
   the repo root, and a script that gets this wrong writes its output into
   `scripts/regen/` and silently produces nothing the game will load.
3. Be incremental by default and offer `--force`.
4. Register it in `assets.sh`'s category list if a fresh machine needs it, and
   in the table above either way.

## Python coordination commands

`generate_library_content.py` stages and publishes the selected library's
producer families. `generate_background_assets.py`,
`generate_visual_quality_variants.py`, `grab_font_assets.py`, and
`regen_music_registry.py` coordinate the existing producer owners.
`build_extension_modules.sh` compiles authored extension modules. These drivers
own repository coordination. Renderer algorithms remain in their tool packages.
