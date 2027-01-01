---
status: current
last_verified: 2026-11-30
related_docs:
  - docs/tools/generated-visual-tools.md
  - docs/concepts/asset-management.md
---

# Asset inspector

`scripts/asset_inspector.py` provides an inventory of authored and published
assets, source and generation evidence, known game uses, and asset reviews.
It helps locate missing or stale products; it does not publish them.

On the computer with your browser, start the Inspector with
`./scripts/asset_inspector.py serve --host localhost --open`.
Use **Tools** for specialist editor launch commands. From a room in
**Worlds**, select **Edit scenery with room collision** to open its study
with the LDtk platforms in view.

```bash
python3 scripts/asset_inspector.py --help
python3 scripts/asset_inspector.py status --current-game --needs-generation --json
python3 scripts/asset_inspector.py inspect npc_tower_voss --animation death --json
python3 scripts/asset_inspector.py coverage --missing death --json
python3 scripts/asset_inspector.py build --open
```

In the served inspector, open a character and expand **Transform GIFs**
under **Forms, parts, and derivations**. Select a form, then select
**Preview GIF** or **Download GIF**. To save the preview, right-click the
image and select **Save image as**.

```bash
python3 scripts/asset_inspector.py transform-gif train_robber -o train-robber.gif
python3 scripts/asset_inspector.py transform-gif npc_coal_bear --list
```

Use `--form` to select a form by ID. For a character with two forms, the GIF
uses each available direction. Families with several forms list the arrival
clips separately. The GIF pauses for one second at each end. Use `--hold-ms`
to change the pause.

`build` opens an offline view of character forms, parts, animation coverage,
lineage, publication tiers and available previews. A character's page starts
with its canonical image in a zoomable viewer: the vector design from its
bundle's review files when the target writes one (a chargen character's
five-view turnaround, sharp at any zoom), and the canonical image (one pose
at the sheet's frame size). A character's animation player loops by default
and scales up to 8x. Its Sounds section plays each sound effect the game's
data and scripts name for the character, with the file and line of each place
(`asset_index/character_sounds.py`):

- content data: the sound belongs to the nearest record round it that names a
  catalog character (a catalog row, a moveset entity, a fighter facet, a boss
  profile's `character`). A moveset that borrows an archetype's table has the
  sounds of the archetype's moves it does not replace;
- scripts (Rhai, and Rust modules that declare an extension): the characters
  of the script's trigger selectors, such as the boss of `boss_conduct`;
- the dialogue voice: the voiceprint the game resolves for the character's
  display name.

A procedural sound (`sfx_registry.ron`, synthesized at run time) shows with no
clip. A sound effect's page lists the characters that play it. A sound that a
character plays only through a name built at run time is not found. `serve --open` can also save
reviews of every asset kind, in the music tool's review format: a score from 1
to 10, notes and issue tags for one exact version. `reviews backlog --json`
lists the reviews that ask for work.
See [the editor tool README](../../tools/ambition_editor/README.md) for storage
and current command details.

Open **Recently modified** to see assets from all categories, newest first.
Use **Category** or the search box to narrow the list. In the image galleries
and Characters, select **Sort by → Recently modified**. In Music, Sound,
Fonts, and Worlds, select the **Modified** column.

The list shows the source of each date. Image and character dates use
render receipts when available, or image file dates. Music uses the latest
score change in Git or recorded render. Sound effects use the file date of
each cue's source. Fonts and worlds use the dates of their files. Copying
or restoring files can change file dates. Assets with unknown dates sort last.

**Interactable props** lists objects that a body or a script can use. **Scenery**
lists static props. When a sheet has both uses, its entry under **Interactable props**
also gives the rooms that use it as scenery. **Vehicles** lists mounts. The character
coverage report excludes objects such as pans. A category change keeps the asset
key and all reviews. Build the inspector before you run triage for one category.

Select **Breakables only** in the Interactable props browser to find props with sound
assignments. Open a prop sheet and select **Show breakable sounds** to play
its assigned cues.
Each row shows the event, sound ID, and source. The panel lists different
responses when placements override the material or fracture style. Select
a room link to open the sounds for its placed breakables, including
platforms and pogo orbs. The sound's own page links back to the prop sheets
that use it. The player uses clips from the selected sound bank. A row
identifies sounds that have no preview clip.

Maintained lineage previews use current authored targets and configs. Draw them
with `./scripts/regen/lineages.sh --all`, then build the inspector again. They
appear separately from archive reference images. Normal lineage rendering does
not read Git history. Use `--archive-reference` only for archive research.
See [maintained lineage variants](generated-visual-tools.md#maintained-character-lineage-variants).
Survey attribution labels are not verified by an ordinary inspector build.
Unsigned-commit and date-selected model labels are inferences.

A music page shows when the score was created and when its current
composition was made, and which model made each, then every change Git
records. The music list sorts by the newest change and filters to songs
changed since their review, this week or this month, so a reworked song can
be found and reviewed again. Creation and composition come from the score's
own `created:` and `composed:` lines
([score records](../../tools/ambition_music_renderer/docs/musicir_v3.md#score-records-created-and-composed)),
which hold without the Git history; recent changes come from Git
(`asset_index/score_history.py`). With the design history store
(`python -m design_history fetch` in `tools/ambition_sprite2d_renderer`) the
Git view reaches back through the renderer's epochs; without it, it starts
at the 2026-09-06 epoch import. An import or a move is not counted as a
change. The model is `design_history.attribution`'s: the resource ledger, a
`Co-Authored-By` trailer or a model named in the message, and otherwise GPT
(Jon's rule for a commit with no trailer).

A record made before provenance existed stays "unknown". Do not write a guessed
source for it. The `status` command reads records and never draws an asset.

## Catalog storage

Each build keeps the current and previous distinct chunk maps. It also keeps
chunks for one hour after the current map stops using them. Each later build
removes expired chunks. Reload an old page if it needs a removed chunk.

Use these commands to measure the catalog and to remove unreferenced chunks
immediately. Both commands use the two saved maps. They do not rebuild the
catalog or change previews, lineage images or publication bundles.

```bash
python3 scripts/asset_inspector.py storage
python3 scripts/asset_inspector.py storage --apply
```

The report counts allocated bytes for chunk files, including gzip copies.
Use `build --prune` to also remove obsolete generated previews. That option
keeps the separate lineage directory.

## Browser memory and index refreshes

The Characters roster mounts cover images only near the viewport (at most 96
attached images); scrolling away removes those images without removing the
cards or changing their layout. Collapsed forms and parts do not load their
covers. The roster reads lineage counts from the compact catalog; full design
history is loaded on demand for detail pages. An older saved index still works
but needs one rebuild to gain the compact lineage counts.

To isolate browsing memory from the automatic background index rebuild, use an
existing index with:

```bash
./scripts/asset_inspector.py serve --open --kill --no-refresh --host localhost
```

This serves the saved index without rebuilding it automatically; if no index
exists, it builds once before serving. To refresh it explicitly while minimizing
preview worker pressure, stop the inspector and run:

```bash
./scripts/asset_inspector.py build --jobs 1 --no-previews
```

Omit `--no-previews` when new preview images are needed. Then reopen the
inspector. Compare the browser tab and GPU process in the browser task manager
with the Python server and any build subprocesses in the system process monitor.
The existing `List previews` checkbox is also useful for an A/B comparison.
The live-cover limit bounds the application's attached images, not the browser's
internal decoded-image or GPU caches, which can reclaim memory asynchronously.

Ordinary status queries rely on manifests and receipts without rerendering.
`--deep` rechecks bytes, `--no-previews` avoids generating preview strips, and
`--authorship` adds an optional Git history scan.

`capture_scene --art-snapshot` exports actor/presentation facts from a running
scene. Pass the file to `build --runtime-snapshot PATH` to compare them with
local manifests. A local inventory cannot prove what a running game displayed.

### Check draw order

Use `capture_scene --renderer perspective --art-snapshot` with the room,
camera position and output path. Each active card camera has a
`draw_order` entry in the snapshot. Check `draws` first. A zero count
means that the tool could not compare any cards.

For each pair in `reversals`, examine `overlap_px` in the image. The
rectangle uses logical pixels from the top left. The source farther
back in the plane has a higher paint depth in the card view. Compare
the source names and entities with the art at that position.
Transparent borders, vessel layers and material bias can make a
reversal harmless. The check excludes ties, parts of one source,
meshes without a projected bound and draws without a source card.
It cannot detect a mistake common to both views.

The renderer owns generation status; the publisher owns accepted bundles.
Source definitions, authored content, and curated art history remain their
respective authorities. See [sprite publication](sprite-publication.md).
