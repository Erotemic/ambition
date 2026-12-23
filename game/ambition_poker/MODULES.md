# `ambition_poker` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_poker** — Ambition's poker: the saloon table on `bevy_poker`.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`controls`](src/controls.rs) | The table's controls in Ambition: which of the player's devices play it, which buttons stay with the game's menus, and the prompts. |
| [`in_world`](src/in_world.rs) | The table in the world, as the players of this machine see it. |
| [`music`](src/music.rs) | The table's music and the route's sound. |
| [`puppets`](src/puppets.rs) | The seated characters: the sprite renderer's `poker_seated` target draws each from the character's own rig, and the library publishes the sheet as `sprites/full/poker/<id>.png` and `<id>.puppet.ron` ([`crate::skin`] loads them). |
| [`showcase`](src/showcase.rs) | The showcase: the table's characters and motions, the same every time. |
| [`skin`](src/skin.rs) | The saloon skin: the table's look in Ambition. |
| [`sounds`](src/sounds.rs) | The table's sounds: each of the plugin's cues played as one of Ambition's sound effects. |
| [`tables`](src/tables.rs) | Who sits at Ambition's tables, how they play, and what they say. |
| [`war`](src/war.rs) | The game of War at a table in the world, as each player of this machine sees it. |

_9 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
