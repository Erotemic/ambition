---
status: current
last_verified: 2026-11-29
related_docs:
  - docs/tools/generated-visual-tools.md
  - docs/concepts/asset-management.md
---

# Asset inspector

`scripts/asset_inspector.py` provides an inventory of authored and published
assets, source and generation evidence, known game uses, and asset reviews.
It helps locate missing or stale products; it does not publish them.

```bash
python3 scripts/asset_inspector.py --help
python3 scripts/asset_inspector.py status --current-game --needs-generation --json
python3 scripts/asset_inspector.py inspect npc_tower_voss --animation death --json
python3 scripts/asset_inspector.py coverage --missing death --json
python3 scripts/asset_inspector.py build --open
```

`build` opens an offline view of character forms, parts, animation coverage,
lineage, publication tiers and available previews. A character's page starts
with its canonical image in a zoomable viewer: the vector design from its
bundle's review files when the target writes one (a chargen character's
five-view turnaround, sharp at any zoom), and the canonical image (one pose
at the sheet's frame size). A character's animation player loops by default
and scales up to 8x. `serve --open` can also save
reviews of every asset kind, in the music tool's review format: a score from 1
to 10, notes and issue tags for one exact version. `reviews backlog --json`
lists the reviews that ask for work.
See [the editor tool README](../../tools/ambition_editor/README.md) for storage
and current command details.

Maintained lineage previews use current authored targets and configs. Draw them
with `./scripts/regen/lineages.sh --all`, then build the inspector again. They
appear separately from archive reference images. Normal lineage rendering does
not read Git history. Use `--archive-reference` only for archive research.
See [maintained lineage variants](generated-visual-tools.md#maintained-character-lineage-variants).
Survey attribution labels are not verified by an ordinary inspector build.
Unsigned-commit and date-selected model labels are inferences.

A music page shows the score's history: when it was added and last changed,
and which model made each change, newest first. The music list sorts by the
newest change and filters to songs changed since their review, this week or
this month, so a reworked song can be found and reviewed again. The history
comes from Git, not from the score (`asset_index/score_history.py`): the
score records no dates or authors, so they cannot drift from Git or mark a
render stale. It follows the music renderer back through its epochs when the
design history store has them (`python -m design_history fetch` in
`tools/ambition_sprite2d_renderer`); without the store, a score that came in
with the 2026-09-06 epoch import reads "≤ 2026-09-06". An import or a move is
not counted as a change. The model is `design_history.attribution`'s: the
resource ledger, a `Co-Authored-By` trailer or a model named in the message,
and otherwise GPT (Jon's rule for a commit with no trailer).

Ordinary status queries rely on manifests and receipts without rerendering.
`--deep` rechecks bytes, `--no-previews` avoids generating preview strips, and
`--authorship` adds an optional Git history scan.

`capture_scene --art-snapshot` exports actor/presentation facts from a running
scene. Pass the file to `build --runtime-snapshot PATH` to compare them with
local manifests. A local inventory cannot prove what a running game displayed.

The renderer owns generation status; the publisher owns accepted bundles.
Source definitions, authored content, and curated art history remain their
respective authorities. See [sprite publication](sprite-publication.md).
