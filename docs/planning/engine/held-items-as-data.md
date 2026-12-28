# Held items as data

**Status:** design, not started (2026-12-27). Read from the code; nothing was built. Item C1 of the
[architecture review](architecture-review-2026-12-27.md); it replaces the short steps there.

## The fault

`static HELD_ITEMS` (`crates/ambition_characters/src/brain/action_set/mod.rs`, about 590 lines) has all 50 held items of all our games, from
`mayor_top_hat` to the bombs of Smash. A game outside this repository cannot add a sword. Each new item of ours is an engine edit
and a rebuild of nearly everything. The type `HeldItemSpec` already reads and writes RON, and its comment promises a file.

## What an author writes

```ron
// data/held_items.ron
{
    // a thing that you can carry and throw
    "lantern": (),

    // a sword: one swing, and its own up attack
    "bone_sword": (
        melee: Some(Swipe(( damage: 2, reach_px: 46.0, windup_s: 0.08, active_s: 0.10, recover_s: 0.16 ))),
        rebinds: { "attack_up": "bone_rise" },
    ),

    // a gun that takes its numbers from an engine item
    "pepperbox": ( like: "engine.gun", ranged: Some(( speed: 620.0, damage: 1, visual: "pepper" )) ),
}
```

The key is the id. `()` is valid: each field has a default. The art stays in `held_item_art` and the bag's row in `item_catalog`, with the same
id. An id with no art is a warning, and the item draws the engine's plain bundle.

**`like`** copies a row of this pack or of the engine's, then this row's fields replace it. One level only: a `like` that names a row with
a `like` is refused. That is enough for families, and a reader can still see what an item is.

**Fields:** those of `HeldItemSpec` today: `melee`, `ranged`, `use_behavior` (`auto`, `throw`, `keep`, `system`), `rebinds`. The file uses the
names of `MeleeActionSpec` and `RangedActionSpec` as they are. `RangedActionSpec::style` is required today: give it `#[serde(default)]`, because `RangedStyle`
has a default. Add `scripts` (a list of
`wielded_use` bindings) in step 6, so an item can have its own behaviour with no Rust.

## The catalog

```rust
/// Each held item that this process can put in a hand.
#[derive(Resource, Clone, Default)]
pub struct HeldItemCatalog(Arc<HeldItemRows>);

impl HeldItemCatalog {
    pub fn get(&self, id: &str) -> Option<&HeldItemSpec>;
    pub fn ids(&self) -> impl Iterator<Item = &str>;            // sorted
}
```

- **In** `ambition_characters`, beside `HeldItemSpec`. A new crate would gain nothing: characters are admitted against it.
- **Providers.** Built from `ProvidedEntries` as `HeldItemArtManifest` is, with one difference: two providers with one id are **refused**, not
  "the last wins". An item changes the simulation, so its meaning must not depend on the order of plugins.
- **`Arc`** because construction and the boss tools clone it into values that have no `World`.
- **Generation.** The rows are part of the content generation and of its identity, as the character catalog is
  (`prepared/catalog_registration.rs`). A peer with other rows is refused at the door.
- **Reload.** A changed row acts at the next pick up. An item that is in a hand keeps the spec that it has, because `HeldItem` stores the spec by value.
  A row that a reload removes stays in the hands that hold it, and nobody can pick up another.

## Steps

### 1. The catalog exists and is filled from the table

`HeldItemCatalog::builtin()` reads `HELD_ITEMS`. The engine group inserts it. Nothing else changes. **S.**

### 2. Each caller asks the catalog

Delete `held_item_by_id` and `held_item_ids`; the compiler lists the callers. About 20 are not tests.

| Kind | Where | How |
| --- | --- | --- |
| Systems | `combat/held_items.rs`, `platformer2d_items/{loot,regrowth,wells,match_spawn,pickup}`, `npc_lives/office.rs`, `sim_view/facts.rs`, `actor/body/direction/items.rs` | `Res<HeldItemCatalog>` |
| Exclusive code with a `World` | `abilities/module_entity.rs`, `held_items/hand.rs`, `actor_spawn/mod.rs`, `platformer2d_publication/construction/mod.rs` | `world.resource::<HeldItemCatalog>()`, cloned before the borrow |
| Pure functions | `emission_source` (`combat/moveset/mod.rs`), `held_spec_for_item` and `held_spec_by_id` (`held_items/lib.rs`), `authored_ground_item_requests` (`construction/lib.rs`) | A new argument `&HeldItemCatalog` |
| Admission | `characters/prepared.rs` (the item that a character's row names) | It joins the inputs of admission beside the character catalog |
| Pack check | `items/content_schema/item_wells.rs` | A typed reference, step 3 |
| Tools | `moveset_export`, `moveset_render`, `capture_scene` | They load the pack already; build the catalog from it |

`BOMB_ID`, `GRAVITY_GRENADE_ID` and the like stay constants in the crate of their system. `axe_spec`, `javelin_spec` and `gunsword_spec` are used by tests: give the
tests a `HeldItemCatalog::of([..])` and delete the three. **Trap:** `sim_view/facts.rs` asks each frame for each held item. `get` is one
map lookup and a borrow; do not clone. **M.**

### 3. The schema

`held_items`, version 1, capability `items`, in `ambition_characters/src/held_items_schema.rs` behind the feature `content_pack`, listed in
`ambition_engine_schemas::engine_schemas_without`. Use a handler of its own, not `rules_schema`, because each row is a definition that others refer to.

- **Defines** `held_item` ids. Then `item_wells`, `item_catalog`, `held_item_art`, `room placements` and a character's `held_item` make a `PendingRef` to it, and a wrong
  name is refused by the pack compiler with the nearest one. This removes the check of `item_wells` that reads the static table.
- **Problems:** a negative or infinite number; a melee window of zero; a `rebinds` key that is no verb; an unknown `visual`; `like` to a missing row or to a row
  with `like`; `use_behavior: system` for an id that no system of the engine or script takes (a warning).
- **Lower** to `HeldItemRows`, with `like` already applied. **M.**

### 4. Move the rows

1. A one-time tool writes `HELD_ITEMS` as RON. `#[serde(skip_serializing_if)]` on the defaults keeps the file short.
2. Split by owner: `game/ambition_content/assets/data/held_items.ron`; the polygon items to the pack of `ambition_demo_smash`.
3. In the same commit, a test parses both files and compares each row with the table. Then delete the table and the test.
4. The engine keeps **no** item. `engine.gun`, `engine.sword` and `engine.throwable` come with the engine's rows
   ([defaults and overrides](defaults-and-overrides.md#4-engine-rows-by-name)): they are bases for `like`, with neutral art.
5. Move the comments that explain a row into the RON file. Many hold a ruling of Jon. **M.**

### 5. The outside game

The fixture adds `bone_sword` with one row, its art and a placement. A character picks it up, swings it, throws it, and a rewind across the pick up
gives the same checksum. **S.**

### 6. An item with a script

`scripts: [( module: "my_game", behavior: "boomerang", params: { .. } )]` binds the phase `wielded_use` to the item, on the road that wielded abilities use
now. Then `use_behavior: system` is for the engine's own systems only. **S**, after the [script ports](script-ports.md) give that phase its feedback.

## Rejected

- **A Rust function for each game that adds rows** (`app.register_held_items(..)`). It works, but a project with no Rust still cannot add one, and a
  change is still a build.
- **One file for the item, its art and its bag row.** It reads better, but three schemas have other owners, and items of the bag that are not held need the
  other two alone. The shared id and the typed references give the same safety.
- **Many levels of `like`.** Nobody can then say what an item does without a tool.

## Done when

`git grep` finds no item id of a game in `crates/ambition_characters/src`, the fixture's sword is one row, and an edit of a damage value acts
after a content reload without a build.
