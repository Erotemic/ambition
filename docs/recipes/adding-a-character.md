---
status: current
last_verified: 2026-11-10
related_docs:
  - docs/systems/actors-brains-and-character-content.md
  - docs/concepts/content-and-provider-boundaries.md
---

# Add a character

A character's reusable identity, body, abilities, actions, presentation, and
behavior are resolved into one `PreparedCharacterDefinition`. Placement,
disposition, encounter role, and control assignment remain contextual. Do not
create a player/enemy-specific body-construction branch for a new character.

## 1. Find the provider's character sources

Check whether the design already has a character, and which pack would own it
([character discovery](character-discovery.md)):

```bash
python3 scripts/asset_inspector.py characters inspect <target-or-id>
python scripts/agent_query.py "CharacterDefinition character catalog prepared character"
python scripts/agent_query.py tests "try_register_character PreparedCharacterDefinition"
```

Ambition has one file for each character, in
`game/ambition_content/assets/data/characters/`. The file has the character's ID
as its name, and `assets/pack.ron` has a line for it. The presets that
characters share are in `data/character_catalog.ron`. A character's row holds presentation, writing, and character composition
fragments. Code-authored characters register `CharacterDefinition` values.
Preparation folds the registered definitions and provider fragments into the
single runtime value. Read a nearby character that uses the features you need.

Edit `display_name` in the catalog row. Use `character_id` in sprite
metadata and design history. Give a sprite an `art_label` if its look needs
a label. A cutscene dialogue beat can use `speaker_character_id` alone. Add
`speaker` when the scene calls for a title or a voice with no character ID.

For a game that defines a character entirely in its catalog, a row specifying
`locomotion` or `locomotion_preset` participates in character construction. A
host-code character can register intrinsic facts separately. Avoid duplicating
those same facts in an unrelated runtime lookup.

## 2. Author the intrinsic character

Choose existing typed fields or presets where possible:

- **Body:** shape, size, health, death behavior, hurt regions, locomotion, and
  physical tuning.
- **Actions:** moveset/action-set presets, abilities, ranged weapons, and
  contact behavior.
- **Autonomy:** an intrinsic profile or a shared named profile; a provoked
  profile where needed.
- **Presentation:** sheet/posed body, sizing, portrait, and other visual facts.
- **Writing:** bark pools, fallback dialogue, and character descriptions.

These are examples, not a parallel schema. Consult the actual catalog row and
`CharacterDefinition` API for supported fields. For Ambition's human characters,
the header of `character_catalog.ron` documents the current standing-height convention; the
standard default body is intentionally shorter than most people in that cast.

A character's faction/hostility in one encounter, session seat, spawn point, and
controller ownership are supplied by placement or ruleset, not fixed into the
reusable character identity.

If the character needs genuinely new shared behavior, extend the corresponding
engine action/body vocabulary and make the authoring path express it.

### Classify the character in the cast

Add a `cast` field to the character's catalog row:

```ron
cast: (
    importance: Secondary,
    roles: {
        "story": ["ally", "mentor"],
        "service": ["quest-giver"],
    },
),
```

Choose `Primary`, `Secondary`, `Tertiary`, or `Background` for importance
in the pack's story. If you omit importance, the inspector shows the character
as unclassified.

A character can have more than one role. Use `story` for roles such as foil
or antagonist, `encounter` for roles such as boss or mob, and `service` for
roles such as quest giver or shopkeeper. Use lower-case words joined by
hyphens for role names. A pack can add groups and roles. Filters in the asset
inspector read the groups and roles that the pack supplies. Use the placement
or encounter source to set behavior for each instance.

## 3. Prepare the art

A sprite target with `ACTOR_METADATA` can seed authoring notes and the catalog
row:

```bash
PYTHONPATH=tools/ambition_ldtk_tools:tools/ambition_sprite2d_renderer \
  python3 -m ambition_ldtk_tools.character_notes --splice --target <target> --display-name "Character Name"
```

The authored sprite target owns its source and generation inputs. Publish the
runtime art through the renderer's target commands:

```bash
cd tools/ambition_sprite2d_renderer
python -m ambition_sprite2d_renderer list
python -m ambition_sprite2d_renderer canonical <target>
python -m ambition_sprite2d_renderer sheet <target>
python -m ambition_sprite2d_renderer publish <target>
```

Treat generated notes as a draft. Keep generated binaries out of Git and do
not require every character to use the same rig/art generator.

## 4. Place the character

Use the LDtk editor or provider room-generation tools and reference its stable
character ID. Keep controller, disposition, and per-instance overrides on the
placement/ruleset. Do not hand-edit `.ldtk` JSON or modify generated world output
without changing its source.

## 5. Exercise the character

Prepare the provider and spawn the character through the actual game. Check its
body scale, actions, control/AI behavior, art, and transition/respawn behavior
as relevant to the change. Reuse a focused existing test for a significant
construction defect; avoid reproducing the entire construction pipeline in a
new test harness.

See [actors and character content](../systems/actors-brains-and-character-content.md)
for the ownership model and
[extending brains and action sets](extending-brains-and-action-sets.md) for new
reusable action capabilities.
