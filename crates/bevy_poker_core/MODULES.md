# `bevy_poker_core` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**bevy_poker_core** — Texas Hold'em tables without Bevy.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`cards`](src/cards.rs) | Cards, ranks, suits and the standard deck. |
| [`deal`](src/deal.rs) | Where each hand's cards come from: a seeded shuffle, or an authored deal. |
| [`dice`](src/dice.rs) | Chance from a seeded stream, and from nothing else. |
| [`hand`](src/hand.rs) | Hand values: the best five of up to seven cards, their order, and their names. |
| [`observation`](src/observation.rs) | What one seat can see: its own cards and the public table, nothing else. |
| [`pace`](src/pace.rs) | How long each thing at the table takes, at speed 1. |
| [`strategy`](src/strategy.rs) | Computer players: a strategy decides from an observation and the legal actions, never from the table. |
| [`table`](src/table.rs) | The table: the authoritative state of a session of hands, the actions it admits, and the ordered events each change produces. |

_8 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
