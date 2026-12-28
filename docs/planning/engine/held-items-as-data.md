# Held items as data

**Status:** built (2026-12-27), item C1 of the [architecture review](architecture-review-2026-12-27.md). A game adds a held item as one row of `held_items.ron`. Two steps are left.
The code is [`held_items.rs`](../../../crates/ambition_characters/src/held_items.rs), Ambition's rows are
[`held_items.ron`](../../../game/ambition_content/assets/data/held_items.ron), and the guide for an author is
[held items](../../sdk/held-items.md).

## What holds

- The engine has no item. It has three bases for `like`: `engine.gun`, `engine.sword`, `engine.throwable`.
- One `HeldItemCatalog` for the process. Two providers with one id are refused.
- The rows are part of the identity of the prepared content (`items.held`), and a session is built from the rows that were prepared with it.
- After a reload, a changed row acts at the next pick up. An item in a hand keeps what it was picked up with.
- The bombs of the Projectile Polygon are in Ambition's file, because that fighter is in Ambition's pack. The Smash demo alone has no item.

## Steps

### 1. An item with a script

`scripts: [( module: "my_game", behavior: "boomerang", params: { .. } )]` binds the phase `wielded_use` to the item, on the road that wielded abilities use
now. Then `use_behavior: System` is for the engine's own systems only, and the pack check can warn when nothing takes the attack of such an item.
**S**, after the [script ports](script-ports.md) give that phase its feedback.

### 2. The names that no check resolves

A character, a move's `equips`, a well, the bag and the art refer to a `held_item` id, and the pack compiler refuses a wrong one. Two names are not checked:

- The `visual` of a shot. `projectile_visuals` defines one id for its whole file, so nothing can refer to a look. Define one id for each look.
- An item without art is a warning when the game starts. The content CLI does not say it.

**S.**

## Rejected

- **A Rust function for each game that adds rows** (`app.register_held_items(..)`). It works, but a project with no Rust still cannot add one, and a
  change is still a build.
- **One file for the item, its art and its bag row.** It reads better, but three schemas have other owners, and items of the bag that are not held need the
  other two alone. The shared id and the typed references give the same safety.
- **Many levels of `like`.** Nobody can then say what an item does without a tool.
