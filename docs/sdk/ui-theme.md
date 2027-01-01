---
status: current
---

# The colours of menus and boxes

`ui_theme` is one file that gives the menus, the default dialogue box, the
readouts, the map, the load screen and the touch buttons of a game their colours. Each colour has a role, and a role that is absent has the
colour of the engine theme that `like` names.

```ron
// data/ui_theme.ron
(
    like: "engine.paper",
    colors: ( cursor: "#d9482b", panel: "#f4ecd8f0" ),
    font: ( regular: "fonts/book.ttf", semibold: "fonts/book_bold.ttf" ),
    panel_picture: ( image: "ui/box.png", border: 24.0 ),
)
```

- The engine themes are `engine.night` (dark, blue-grey), `engine.paper` (light)
  and `engine.arcade` (black and bright). Without `like`, and with no file, a
  game has `engine.night`.
- A colour is `"#rrggbb"`, or `"#rrggbbaa"` with an alpha.

- **`font`**: the files for all words on the screen, as `regular`, `semibold` and
  `mono`. Only `regular` is necessary: it also draws a weight that is absent.
  An absent `mono` is the engine's.
- **`panel_picture`**: a picture over the box of a menu, a panel and the default
  dialogue box, in place of `panel` and `panel_edge`. The corners, `border`
  pixels of the picture wide, keep their size, and the rest stretches.
- A path is a path of the game's assets. While a file is not loaded, or if it is
  missing, the engine's font and the colours stay.
- **The sounds of a menu are not in this file.** State the cues
  `ui.menu.move_icon`, `ui.menu.accept` and `ui.menu.back` in the game's
  [`sfx_registry`](pictures-and-sounds.md).
- Menus and boxes fit their words to the space. A readout states its `font_size`.

| Role | Used for |
| --- | --- |
| `backdrop` | behind the box of a menu |
| `panel`, `panel_edge` | a box and its border |
| `row`, `row_important`, `row_chosen`, `row_off` | a row at rest, one that asks to be seen, a chosen value, one that is not available |
| `cursor`, `cursor_bright` | where the player is; the same on a chosen value, a focus ring and an ornament |
| `tab` | a tab at rest. The open tab has the colour of the cursor |
| `scroll_track`, `scroll_thumb` | a scroll bar |
| `text`, `text_dim`, `text_on_cursor`, `title` | words |
| `screen` | a whole screen with nothing behind it: a load |
| `plate` | behind words that are over the game |
| `meter`, `meter_full`, `meter_empty` | a meter, the same when it is full, and its empty part |
| `touch`, `touch_held`, `touch_off`, `touch_text` | a button on a touch screen: at rest, held, not ready, and its words |
| `map_here`, `map_seen`, `map_unseen`, `map_text` | a room of the map: where the player is, one that they saw, one that they did not, and its name |

List the file in `pack.ron` (schema `ui_theme`, version 1).
A game that gives its pack to its description (`module.content_pack(&PACK)`) writes nothing more: see [Your files](README.md#your-files).
Another plugin states it for its own rooms, as [`game_look`](game-look.md):

```rust
PACK.state_ui_theme(app, RulesScope::Mode("my_game"));
```

- A menu over a room has the theme of the game of that room. The title and the
  launcher have the theme of the host.
- A text that is hard to read on its box (a contrast below 4.5) is a warning in
  the log with both roles.
- An edit acts after a content reload, with no restart.
- A readout of `hud.ron` has the colour that its row states.
- Ambition's cube menu has colours of its own.
