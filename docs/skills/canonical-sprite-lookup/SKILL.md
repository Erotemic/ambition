---
name: canonical-sprite-lookup
description: Find the canonical published sprite, quality tier, and authoring source for an Ambition character. Use when asked for a character's sprite, canonical art, look, or quality tier.
---

# Canonical sprite lookup

Run the helper script first. It does the whole lookup and prints the paths.

```bash
docs/skills/canonical-sprite-lookup/scripts/find_canonical_sprite.py "<character>"
```

The script prints the catalog id, the selected art, the selected publication
bundle, the canonical review image, and the runtime files for every selected
tier.

## Facts the script relies on

1. The search tool is `scripts/asset_inspector.py characters inspect <name>`.
   The search matches catalog ids and display names. It does not always match
   story names. Example: the story name "Fred Frog" is the catalog id
   `npc_frog_fred`, display name "Fredrick Frog".
2. The script greps the catalog for name parts on its own when the first
   search finds nothing. Manual fallback:
   `grep -n -i -E '<parts>' game/ambition_content/assets/data/character_catalog.ron`.
3. The "Selected art" line names the tier and the renderer target:
   `sprites/<tier>/<target>_spritesheet.ron [selected; made by target:<target>]`.
4. The canonical tier is `full`.
5. The selection index is
   `game/ambition_content_library/generated/art_publication/published.json`.
   Only the bundle this index selects for `target:<target>` is canonical.
   Other bundles on disk are older publications. Do not use them.
6. Canonical review image: `bundles/<hash>/review/full/<target>_canonical.png`
   (and `_transparent.png`). Runtime files:
   `bundles/<hash>/runtime/full/sprites/full/<target>_*`.
7. Tiers are `full`, `half`, `quarter`, `potato`. The web mirror is
   `game/ambition_app/web/assets/{sprites,sprites_0_5x,sprites_0_25x,sprites_potato}`.
   Not every character is in the web mirror.
8. Authoring sources live in
   `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/`:
   `<target>.py`, or `rigged/<target>/*.rig.json` for rigged characters.

## Story character list

The main characters come from the story bible:
`../ambition_story/docs/storylines/characters/README.md`. The index labels each
role (Core, Major, Supporting). Read it when the request names a story
character but not a catalog id.

## Other commands

- `python3 scripts/asset_inspector.py characters list --published` lists all
  selected designs.
- `python3 scripts/asset_inspector.py preflight --character <id>` checks the
  required products for one character.
- `python3 scripts/asset_inspector.py characters transform-gif <name>` exports
  the published transforms as a looping GIF.
- `python3 scripts/asset_inspector.py serve` opens the offline review page.

## Known id mappings

| Story name | Catalog id | Renderer target |
|---|---|---|
| Scout | `player_robot_v3` | `player_robot_v3` (rigged) |
| Fred Frog | `npc_frog_fred` | `civilian_frog` |
| Theo Toad | `npc_toad_theo` | `civilian_toad` |