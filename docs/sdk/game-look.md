# Game look

`game_look` is one file that says how a game looks and feels. Each field is optional. A field that is absent is the engine's default, and never
the look of another game in the same process.

```ron
// data/game_look.ron
(
    camera: (
        shake: (max_amplitude_px: 6.0),              // the other numbers of `shake` keep their default
        ease: (zoom_out_rate: 2.5),
    ),
    transition: Wipe(color: (0.9, 0.9, 1.0), from: Left, seconds: 0.35),
    nameplates: (full_opacity_count: 2, fade_out_count: 4),
)
```

| Field | Meaning |
| --- | --- |
| `camera.ease` | How fast the camera goes to a wider or a closer view: `zoom_out_rate`, `zoom_in_rate`, `snap_epsilon`. |
| `camera.shake` | The most that it shakes, and how fast it is still: `max_amplitude_px`, `decay_px_per_s`. |
| `camera.finish_zoom` | The close view of a last blow: `max_close_fraction`, `hold_secs`, `release_per_s`. |
| `transition` | How the entry to a room is covered: `Fade(color, out_s, in_s)`, `Cut(color)` or `Wipe(color, from, seconds)`. |
| `ground_shadows` | `None`, or `OfTheTheme`: the shadow picture that the theme of the room has. |
| `nameplates` | The names over people and doors: `names` (`Shown` or `Hidden`), how many, how far, the size, the colours. |
| `labels` | How the words in the world make room for each other: `spacing` (`Apart` or `AsAuthored`), `padding_px` and more. |
| `portal_line` | `Own`, or `Partners`: the far side of a portal's line has the colour of the portal it leads to. |

List the file in `pack.ron` (schema `game_look`, version 1). The plugin of the game states it for its own rooms:

```rust
PACK.state_game_look(app, RulesScope::Mode("my_game"));   // a game that a host can mount
PACK.state_game_look(app, RulesScope::EveryRoom);         // a game that is alone in its process
```

- A view has the look of the room that it frames. Two views can frame the rooms of two games.
- A wrong field name or a number that cannot be drawn is refused, with the name of the field.
- An edit acts after a content reload, with no restart.
- Three looks are stated in Rust for a scope, with `app.declare_rules(scope, ..)`: `DaylightStyle`, `AreaCards` and `RoomTransitionStyles`
  (another cover for one room change).
