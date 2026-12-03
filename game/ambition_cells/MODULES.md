# `ambition_cells` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_cells** — Cellular automata: a grid of cells, each in one of a few states, and a rule that gives each cell its next state from the cells around it.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`field`](src/field.rs) | The grid of cells and its generations. |
| [`pattern`](src/pattern.rs) | Cells to seed a field with. |
| [`rule`](src/rule.rs) | What a cell becomes. |
| [`watch`](src/watch.rs) | Tell when a field has stopped changing. |

_4 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
