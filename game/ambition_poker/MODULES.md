# `ambition_poker` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_poker** — Ambition's poker: the saloon table on `bevy_poker`.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`in_world`](src/in_world.rs) | Poker in the world: a story sits the player down at a table, and reads how it went. |
| [`puppets`](src/puppets.rs) | The seated characters: their sheets, drawn by `art/render_seated.py` from each character's own rig. |
| [`showcase`](src/showcase.rs) | The showcase: the table's characters and motions, the same every time. |
| [`skin`](src/skin.rs) | The saloon skin: the table's look in Ambition. |
| [`sounds`](src/sounds.rs) | The table's sounds: each of the plugin's cues played as one of Ambition's sound effects. |
| [`tables`](src/tables.rs) | Who sits at Ambition's tables, how they play, and what they say. |

_6 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
