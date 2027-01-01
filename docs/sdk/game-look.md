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
    rooms: {
        "engine_room": (camera: (shake: (max_amplitude_px: 14.0)), scenery_tint: (1.0, 0.85, 0.8)),
    },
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
| `portal_colors` | The colours of the portals, by name, as `(purple: "#3b5bdb", yellow: "#ff8a3d")`. The names are `blue` and `orange` (the two ends of the first portal gun), `purple`, `yellow`, `teal`, `red`, `green`, `magenta`, `cyan` and `rose`. The line, the shot and the name have the colour. The light core is made from it. The picture of a gun is not changed. Portals that a `link` joins have a number and not a name: `pairs: [("#3b5bdb", "#ff8a3d")]` has the colours of their two ends, and the pairs of a room take the rows in turn. A portal without a stated colour keeps the colour of the engine. |
| `portal_view` | What is seen through a portal: `Off`, `Static` (a small window of one shape) or `Dynamic` (it follows the eye of the player). Absent: the player's setting. |
| `portal_camera` | The camera when its body goes through a portal: `Pop`, or `Continuous`. |
| `scenery_tint` | The colour of background art beside the things that a player can use: red, green, blue, each 0 to 1. |
| `daylight` | The light of the time of day: `hours`, each `(hour, "#rrggbbaa")`, and `under_the_sky`, each theme with the strength of the light there (1 is full). |
| `left_out` | What the engine does not draw in the rooms of this game, of `Dialogue`, `Panels`, `BossCard` and `Pause`. A plugin of the game can draw it. The rooms of a host keep theirs. |
| `rooms` | The parts that one room has of its own, by room id: `camera`, `transition` (how the entry to it is covered), `ground_shadows`, `scenery_tint`. |

List the file in `pack.ron` (schema `game_look`, version 1). A game that gives its pack to its description (`module.content_pack(&PACK)`) writes nothing more: see [Your files](README.md#your-files). Another plugin states it for its own rooms:

```rust
PACK.state_game_look(app, RulesScope::Mode("my_game"));   // a game that a host can mount
PACK.state_game_look(app, RulesScope::EveryRoom);         // a game that is alone in its process
```

- A view has the look of the room that it frames. Two views can frame the rooms of two games.
- A wrong field name or a number that cannot be drawn is refused, with the name of the field.
- A part that a room states takes the place of that whole part of the game: a room's `shake` does not keep the numbers of the game's `shake`.
- A room id that no world has gives a warning in the log. A room that is built from a template (a hotel room) has its address as its id.
- An edit acts after a content reload, with no restart.
- `RoomTransitionStyles` (another cover for one room change) is stated in Rust for a scope, with `app.declare_rules(scope, ..)`.
- The hour of `daylight` comes from the game's clock, the resource `ambition_time::DayCycle`. A game without one has no light of the hour.

## Area cards

`area_cards` is a file of its own (schema `area_cards`, version 1): the name that is shown when a player enters another area.

```ron
// data/area_cards.ron
[
    (name: "The Salt Mine", subtitle: "Mind the lamps", rooms: ["salt_mine_*", "pit_head"]),
]
```

A room id that ends in `*` is each room whose id starts so. A room that is named exactly is before a prefix, and a longer prefix before a shorter one.
A room in no area shows nothing. State it with `PACK.state_area_cards(app, scope)`.
