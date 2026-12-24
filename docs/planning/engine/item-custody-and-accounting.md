# Item custody and accounting: open work

**State:** OPEN / NARROW. Custody, recipes, the shared exchange and the saved
horizon are built. [Items and custody](../../systems/items-and-custody.md) states
the contract. [ADR 0038](../../adr/0038-persistent-objects-and-optional-physics.md)
owns persistent objects in general. Weapon custody is not the model for all props.

## Open work

- **Held forms as content.** `HeldItemSpec` rows are still a Rust table
  (`HELD_ITEMS` in `ambition_characters`). A catalog item with no row there
  cannot be held. Move the forms into the catalog. A restore reads them by id,
  so keep the ids.
- **Goods of a body.** `BodyInventory` is not saved and is not dropped at death.
  An NPC gets its goods again when it is built. Decide this when an act needs an
  NPC that keeps or loses its goods.
- **A thrown bag item in a hosted room.** The throw spends the bag at once. It
  does not use the committed bag, so another room could read a spend that a
  rewind takes back.
- **Gesture timing.** Draw and throw use one table for all characters.
- **`item_report` on a live world.** The tool reads a save file only.
- **Crate boundary.** A later split separates pickup actions, held custody,
  equipment and minted accounting. `restore_custody_to_checkpoint` is checkpoint
  policy and stays out of the item crates. Startup restore stays with session. Do
  not make one item service that gets all contexts.

## Questions with no customer yet

- When does a merge or a split of a stack keep provenance?
- What happens when a unique item is destroyed?
- What does an online guest predict about custody?

Use [decision principles](../decision-principles.md) when a customer needs an
answer.

## Find the writers

```bash
python3 scripts/measure/measure_state_writers.py --domain item --sites
```

The count is a lower bound. A text scan does not see a codec, a restore or a
helper with `&mut T`. To get a complete list, seal the type and read the compiler
errors.

## Forbidden regressions

- No second held-item registry, and no item named in engine code.
- No object from a hand whose `HeldSource` does not allow it.
- No `GroundItem` literal outside `ambition_held_items`.
- No global "equipped" value.
- No generic item-request bus and no central mint.
- No pose of a moving item copied into the saved recipes on each tick.
- No sale that checks `inventory.holds`. That question includes objects in a
  hand. A sale takes from the bag.
- A restore that replaces a held item keeps the form that it replaced. It does
  not build the form from an id.
- `durably_held` stays the whole custody component. A narrower test drops saved
  rows, and that loses items.
