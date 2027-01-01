# `ambition_cards` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_cards** — Ambition's card games, on the tables of `bevy_cards`.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`launcher`](src/launcher.rs) | The Cards route puts the table menu over the saloon. |
| [`controls`](src/controls.rs) | The table's controls in Ambition: which of the player's devices play it, which buttons stay with the game's menus, and the prompts. |
| [`floor_cards`](src/floor_cards.rs) | A deck thrown about a room (52 Pickup), as it is drawn in the world. |
| [`house_rummy`](src/house_rummy.rs) | Rummy at the launcher's table: the player against the saloon's regulars. |
| [`house_war`](src/house_war.rs) | War at the launcher's table. |
| [`in_world`](src/in_world.rs) | The table in the world, as the players of this machine see it. |
| [`music`](src/music.rs) | The table's music and the route's sound. |
| [`pause`](src/pause.rs) | The table's rows in the pause menu, and the rules that one of them opens. |
| [`puppets`](src/puppets.rs) | The seated characters: the sprite renderer's `poker_seated` target draws each from the character's own rig, and the library publishes the sheet as `sprites/full/poker/<id>.png` and `<id>.puppet.ron` ([`crate::skin`] loads them). |
| [`rules`](src/rules.rs) | The rules of each game, for a player to read at its table. |
| [`showcase`](src/showcase.rs) | The showcase: the table's characters and motions, the same every time. |
| [`skin`](src/skin.rs) | The saloon skin: the table's look in Ambition. |
| [`sounds`](src/sounds.rs) | The table's sounds: each of the plugin's cues played as one of Ambition's sound effects. |
| [`tables`](src/tables.rs) | Who sits at Ambition's tables, how they play, and what they say. |

_14 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
