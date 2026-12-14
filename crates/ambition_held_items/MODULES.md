# `ambition_held_items` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_held_items** — The PRESSED collectible: pick up / use / throw held items.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`conditions`](src/conditions.rs) | What the item domain lets authored content ask about custody. |
| [`delivery`](src/delivery.rs) | Send an object out of a hand to a place in another room: the hand empties, the occurrence ledger places it there, and it stands there at once when that room is live, or is built there when the room is built next. |
| [`hand`](src/hand.rs) | A hand's two native operations that make or return an object: drawing one of a body's goods into its empty hand as an object ([`draw_into_hand`]), and letting go of whatever the hand holds ([`HandLetGo::let_go`]). |
| [`motion`](src/motion.rs) | Loose-item motion and contacts are one admitted transaction. |
| [`release`](src/release.rs) | Physical item release from custody into an admitted world chart. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declarations for state owned by this crate. |

_6 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
