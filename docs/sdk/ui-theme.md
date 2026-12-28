---
status: current
---

# The colours of menus and boxes

`ui_theme` is one file that gives the menus and the default dialogue box of a
game their colours. Each colour has a role, and a role that is absent has the
colour of the engine theme that `like` names.

```ron
// data/ui_theme.ron
(
    like: "engine.paper",
    colors: ( cursor: "#d9482b", panel: "#f4ecd8f0" ),
)
```

- The engine themes are `engine.night` (dark, blue-grey), `engine.paper` (light)
  and `engine.arcade` (black and bright). Without `like`, a role keeps the
  colour that the engine's menu has with no file.
- A colour is `"#rrggbb"`, or `"#rrggbbaa"` with an alpha.

| Role | Used for |
| --- | --- |
| `backdrop` | behind the box of a menu |
| `panel`, `panel_edge` | a box and its border |
| `row`, `row_important`, `row_chosen`, `row_off` | a row at rest, one that asks to be seen, a chosen value, one that is not available |
| `cursor`, `cursor_bright` | where the player is; the same on a chosen value, a focus ring and an ornament |
| `tab` | a tab at rest. The open tab has the colour of the cursor |
| `scroll_track`, `scroll_thumb` | a scroll bar |
| `text`, `text_dim`, `text_on_cursor`, `title` | words |

List the file in `pack.ron` (schema `ui_theme`, version 1). The plugin of the
game states it for its own rooms, as [`game_look`](game-look.md):

```rust
PACK.state_ui_theme(app, RulesScope::Mode("my_game"));
```

- A menu over a room has the theme of the game of that room. The title and the
  launcher have the theme of the host.
- A text that is hard to read on its box (a contrast below 4.5) is a warning in
  the log with both roles.
- An edit acts after a content reload, with no restart.
- The HUD, the load screen, the touch buttons and the map still have colours of
  their own.
