# `ambition_poker` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_poker** — Ambition's poker: the saloon table on `bevy_poker`.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`in_world`](src/in_world.rs) | Poker in the world: a story sits the player down at a table, and reads how it went. |
| [`music`](src/music.rs) | The table's music and the route's sound. |
| [`prompts`](src/prompts.rs) | The table's prompts in Ambition: the pictures of the player's own keys and pad buttons. |
| [`puppets`](src/puppets.rs) | The seated characters: the sprite renderer's `poker_seated` target draws each from the character's own rig, and the library publishes the sheet as `sprites/full/poker/<id>.png` and `<id>.puppet.ron` ([`crate::skin`] loads them). |
| [`showcase`](src/showcase.rs) | The showcase: the table's characters and motions, the same every time. |
| [`skin`](src/skin.rs) | The saloon skin: the table's look in Ambition. |
| [`sounds`](src/sounds.rs) | The table's sounds: each of the plugin's cues played as one of Ambition's sound effects. |
| [`tables`](src/tables.rs) | Who sits at Ambition's tables, how they play, and what they say. |

_8 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
