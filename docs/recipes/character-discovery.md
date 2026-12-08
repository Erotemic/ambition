---
status: current
last_verified: 2026-12-08
related_docs:
  - docs/recipes/adding-a-character.md
  - docs/concepts/hall-of-characters-is-not-special.md
  - tools/ambition_editor/README.md
---

# Find a character, its art, its uses and its Hall seat

Ask the owners; do not grep `character_catalog.ron`. Ambition is one of five
packs the hub installs, so a character missing from that one file may still be
in the game.

```bash
python3 scripts/asset_inspector.py characters summary              # counts, buckets, coverage
python3 scripts/asset_inspector.py characters inspect solid_snake  # a character, a renderer target, a draft, or a search
python3 scripts/asset_inspector.py characters list --where unconnected   # selected named designs no character selects
python3 scripts/asset_inspector.py characters list --where unpublished   # named designs with no selected art
python3 scripts/asset_inspector.py characters list --where alternatives  # other art for an existing character
python3 scripts/asset_inspector.py characters list --where unplaced      # no known non-Hall use
python3 scripts/asset_inspector.py characters list --where missing-hall  # no Hall seat, and the Hall's reason
```

Every command is read-only and ends with the evidence it read: the scope,
packs that did not read, sources it could not read, whether the selected
publication index was read, and renderer discovery failures. Add `--json` for
a script, `--all` or `--offset N` past the first 40 rows, `--refresh` after
repairing the renderer environment (cached discovery is otherwise reused).
`list --where drafts` lists unmerged drafts. Options may go anywhere after
`characters`. With an INCOMPLETE plan the summary says its design counts are
a floor: designs of modules that failed to import are in no bucket. The browser shows the
same facts: `python3 scripts/asset_inspector.py` → **Characters** (pack filter;
**Show → Designs no character selects**).

**Scope.** `--scope hosted` (default) is every game the hub installs; `--game
mary_o` (repeatable) narrows it with the host's rule that versus needs Mary-O
and Sanic. `--scope pack --pack <dir|game|namespace>` is one pack.
`--scope repository` adds the standalone packs (Pocket, Twintrack), reported
as not in the hub composition.

**Ambiguity.** `inspect` matches a character id or `namespace:id`, a display
name, a renderer target and a draft id exactly. Several matches are all
printed with their type; anything else searches ids, names, targets, actor
hints and drafts. One search hit is shown in full; more are listed for you
to choose.

**Two kinds of row.** Characters (catalog rows) and designs (renderer
products) are listed separately. `unplaced` and `missing-hall` list
characters and are independent of each other: a seated character can have no
known use, and a form has uses but no seat of its own. A design no row
selects has no Hall line at all, because the Hall seats catalog rows.

## What the words mean

| Term | Owner and meaning |
| --- | --- |
| target | A renderer generator (`products --catalog`). It can draw art for no character, one or many. |
| actor hint | The `character_id` a target's own metadata proposes. A clue, never a game identity. |
| character id | A row of a pack's `character_catalog` `characters` map. Unique across the hub's packs. |
| namespace / provider | The pack's `pack.ron` namespace (`mary_o_demo`) and its hub game (`mary_o`). The inspector key is `namespace:id`. |
| selected manifest | The row's `manifest`. Art links to a character only through this exact path. |
| selected / published | The selected publication (the library's `published.json`) selects the sheet; "selected, payload absent" means it is selected but its file is missing. Without the index, publication is **unknown**: nothing is called unpublished and named designs go to the `unknown` bucket. |
| known use | An LDtk `NpcSpawn`/`EnemySpawn` outside the Hall, an encounter wave, a boss profile or parts, a Smash fighter or roster entry, a versus seat. Rooms built in code are listed as not read. |
| Hall | The policy's decision (exhibit, form or part shown on its parent, stand-in sharing art) and the actual seat in `hall_of_characters.ldtk`. |
| construction | Per context (room, Hall, fighter, form/part): what the owners say, with a same-pack example of a route the character lacks. Never a spawn guarantee: run the printed `preflight` command to check art. |

Design buckets come from declared evidence only, strongest first: a selecting
row; a source naming the sheet; a design lineage (`design_history/lineages.yaml`);
an actor hint naming an existing character (alternative art); a review config
or runtime-collection exclusion (`authored/sprites.yaml`, with its reason);
an actor hint naming nobody (named design); otherwise unclassified.

## When an answer surprises you

A named design is reported unconnected only when every pack that could
select it read; otherwise it is `unknown` (registration unknown).
`list --where` accepts every bucket and list the summary names.

If a character you can see in the game is reported missing, question the
scope and the sources read before inventing an explanation. A negative from a
partial scan reads "no reference found in the sources read", not "absent".
An `INCOMPLETE` renderer plan or an absent publication index means some
designs or publication facts are unknown: do not register or publish anything
on that evidence; repair it and ask again (`--refresh`).

## Acting on a finding

The output names the source to edit and the next command:

- **A named design to integrate**: `inspect <target>` prints its source, its
  generate command and the manifest a row would select, plus a draft command
  (`ambition_ldtk_tools.character_notes --target <t> --display-name ...`) that
  prints a peaceful, combat-free row for review and writes nothing (its `# ...:
  no gameplay_description` line names fields the target's notes lack). Add the row
  to the owning pack's catalog, then seat it with the printed Hall command
  (`cd tools/ambition_ldtk_tools && python3 -m ambition_ldtk_tools.generate_hall_of_characters`).
- **Alternative art**: it shows the character's current art and the candidate.
  Switching is a design decision; nothing applies it.
- **Selected, not seated**: run the Hall generator it prints.
- **Unclassified or unknown designs**: no row or seat is suggested. Read the
  source, or repair the missing evidence, before deciding what it is.
- **Missing published art**: the target's `./scripts/regen/sprites.sh --target`
  command, or `asset_inspector.py preflight --character <id>`. Preflight runs in
  the pack that declares the character (its own check binary; the error names
  the build command when it is absent); preflight one pack's characters at a
  time. The browser's preflight does the same.

Costs: about 0.6 s warm. Cold, the authored sources take a second or two and
the renderer's product plan several seconds. Caches live in
`.agent/asset_inspector/character-*.json` and are safe to delete.

## Known limits

- The tools' hub list (`HUB_GAMES` in `tools/ambition_editor/asset_index/cast.py`)
  copies the host's install list in `game/ambition_app/src/app/shell_host.rs`;
  change both together.
- Rooms that Sanic, Mary-O, Smash and versus build in code are not read, so
  their "no known use" is weak evidence.
- Versus has no content check binary of its own, so its characters cannot be
  preflighted; the other packs' binaries need a build before their first
  preflight (the error prints the command).

The design and its receipts are in the Git history of the closed campaign
(`docs/planning/character-discovery-campaign.md`, removed 2026-12-08).
