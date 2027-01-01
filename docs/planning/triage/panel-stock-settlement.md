# Two seats can buy the last item when rooms rewind independently

**P2** — no row in `panels.ron` has `stock` today. Correct it before a shop sells a limited item in a hosted world.

Enable `SimulationIslands`. Open a row with one unit left for two seats. Give each seat enough coins and leave space for two items. If both accept on the same tick, both can receive the item. If the bag refuses one exchange later, that choice can still consume stock and run its command.

## Cause

`play_panels` visits the seats in order. `taken` reads the saved count. In a room that can rewind alone, `world_values::admit` queues the increment. The next seat still reads the old count. `strike_deal` returns `Ok(Deal::Proposed)` for a held exchange. `take_row` handles it as a completed sale. It sends the choice, runs the command and can close the panel. The bag decision checks the inventory and wallet separately from the stock increment.

## Correction and check

Settle stock and trade as one purchase. Publish success only for a completed sale. Preserve the order of seats and the ability to retract an unconfirmed purchase. Combine the two buyers in `two_players_want_the_last_sword` with independent room rollback. Check one debit, one grant, one stock change and one successful choice after confirmation and replay. Also force a refusal at settlement.

**Owner** — [Panels](../../sdk/panels.md)

**Queue** — 5, [simulation and scripts](../queues/engine-simulation-and-scripts.md).

## Evidence from the repository root

```bash
rg -n 'fn (taken|play_panels|take_row)|strike_deal|add_count' crates/ambition_platformer2d_runtime/src/panels.rs
rg -n 'fn (admit|row_as_read|apply_confirmed_writes)|SimulationIsland::Room' crates/ambition_platformer2d_runtime/src/world_values.rs
rg -n 'Deal::Proposed|fn (admit_exchange|decide|settle_wallet)\(' crates/ambition_platformer2d_items/src/{narrative,committed_bag}.rs
```
