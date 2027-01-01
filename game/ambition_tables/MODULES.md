# `ambition_tables` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_tables** — What a body sits down to: card tables and stages, as simulation state.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`band`](src/band.rs) | A band's song that players join, as simulation state. |
| [`claim`](src/claim.rs) | The seat of a body at a table or a stage, which the engine keeps (`ambition_platformer2d::runtime::activity_seat`), and the players of this machine. |
| [`ending`](src/ending.rs) | How an activity ended, as a fact of the world that a story asks for (`activity.ended <activity> <result>`). |
| [`fifty_two`](src/fifty_two.rs) | 52 Pickup: somebody throws a deck of cards about the room, and a player picks it up. |
| [`hosted`](src/hosted.rs) | The card tables of a hosted world, on the link. |
| [`poker`](src/poker.rs) | Poker tables in the world. |
| [`rummy`](src/rummy.rs) | Games of rummy in the world. |
| [`war`](src/war.rs) | Games of War in the world. |

_8 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
