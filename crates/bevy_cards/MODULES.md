# `bevy_cards` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**bevy_cards** — A Texas Hold'em table for Bevy.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`director`](src/director.rs) | The director: plays the table's events one beat at a time. |
| [`hands`](src/hands.rs) | Games where each seat holds a hand of cards ([`TableGame::Hands`]): a stock to draw from, a pile of thrown cards, and hands that keep their order. |
| [`input`](src/input.rs) | Keys and pads. |
| [`layout`](src/layout.rs) | Where things sit at the table: the part of the canvas a view shows, the table's shape, and each seat's anchors. |
| [`motion`](src/motion.rs) | Motion: an entity travels from one pose to another along an eased arc. |
| [`peek`](src/peek.rs) | Hold to peek: on a shared screen, a viewer's own cards rest face down, and show while its player holds the control ([`HoldToPeek`]). |
| [`prompts`](src/prompts.rs) | Button prompts: the key or pad button beside a control's name. |
| [`puppet`](src/puppet.rs) | Seated characters: a sheet of posed frames, played by channels. |
| [`rules`](src/rules.rs) | The rules of the game, for a player to read at the table. |
| [`scene`](src/scene.rs) | The table as drawn: the room, the table, the seats, the cards and the chips, and how each presented beat moves them. |
| [`session`](src/session.rs) | A session at the table: how a host starts one, the driver that advances the table, the commands a player gives, and the result the host receives. |
| [`skin`](src/skin.rs) | The table's look: cards, chips, felt, rail, room, fonts and colours. |
| [`spatial`](src/spatial.rs) | The table in depth: a 2.5D presentation (the `spatial` feature). |
| [`ui`](src/ui.rs) | The player's controls: the action bar, the bet sizer, the speed and skip controls, and the end-of-session panel. |
| [`view`](src/view.rs) | What a viewer has been shown so far: the table as the presented events leave it. |
| [`viewer`](src/viewer.rs) | Viewers: the presentations of one table. |

_16 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
