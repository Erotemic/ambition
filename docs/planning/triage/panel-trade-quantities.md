# A script can overflow the item count in a panel trade

**P2 · Static review at `f2b3c809fe`** (2027-01-01)

A script can give two costs for the same item. Counts of `u32::MAX` and 2 each fit the port. Their sum can panic with overflow checks or wrap to 1 without them. In the latter case a player can pay one item for the row.

## Cause

`InventoryTerms` carries a list. `spec_of_given` adds the counts in a `u32` map before `problems_as` checks the row. The original quantities never reach the checked sum in `InventoryExchange`. A zero count beside a positive count also escapes the normal refusal.

## Correction and check

Keep the quantity checks of the inventory exchange when the panel converts the list to a map. Refuse the invalid request before it replaces an open panel. Check both costs and grants. Two valid counts for the same item must still add up.

**Owner** — [Panels](../engine/declared-panels-and-looks.md)

**Trigger to promote** — Before more scripts supply trades through `open_panel`.

## Evidence from the repository root

```bash
rg -n 'fn spec_of_given|sum.entry|problems_as' crates/ambition_platformer2d_runtime/src/panels.rs
rg -n 'count: u32|Vec<ItemAmount>' crates/ambition_world_port/src/inventory.rs
rg -n 'fn totals|checked_add|line.count == 0' crates/ambition_items/src/transaction.rs
```
