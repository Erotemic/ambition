# `ambition_items` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_items** — The item catalog, stored quantities and their projections.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`body_inventory`](src/body_inventory.rs) | A body's own goods. |
| [`content_schema`](src/content_schema.rs) | The items capability's authored-content SCHEMA registration. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declaration owned by `ambition_items`. |
| [`shop`](src/shop.rs) | Merchant economy primitives: buy/sell transactions over the player's [`BodyWallet`] and the 24-item [`OwnedItems`] catalog. |
| [`transaction`](src/transaction.rs) | Atomic exchanges over stored item quantities and one body's wallet. |

_5 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
