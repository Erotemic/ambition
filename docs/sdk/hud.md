---
status: current
---

# The readouts over a game

`hud` is one file that states what a game shows over its world: hearts, coins,
a clock, a boss. No code fills it.

```ron
// data/hud.ron
(
    slots: {
        "hearts": (region: "top_left", show: Pips(value: "body.health", of: "body.max_health", icon: "engine.heart")),
        "coins": (region: "top_right", show: Text("{wallet.coins:03}"), icon: "engine.coin", hide_zero: true),
        "clock": (region: "top", show: Text("TIME {world.seconds}"), when: "world.value_is race on"),
        "power": (region: "bottom", show: Gauge(value: "script.power")),
    },
)
```

- **`show`**
  - `Text("..")`: words with values in `{}`. After a colon are the width and the
    decimals: `{world.score:06}`, `{script.speed:.1}`. `{{` is a brace.
  - `Gauge(value: .., of: .., text: "..")`: a bar, `value` of `of`. Without `of`,
    the value goes from 0 to 1.
  - `Pips(value: .., of: .., icon: ..)`: a row of pictures. A part of one is drawn
    as a part. The row has at most ten: with a health of 20, a heart is 2.
    `each: 1.0` states what one is; above 20 pictures it is then one picture and
    a number.
- **`region`**: `top_left`, `top`, `top_right`, `bottom_left`, `bottom` or
  `bottom_right`. Slots at one place stack, in the order of the file. A game with
  a strip beside its picture has them in the strip.
- **`card: true`**: large, over the middle of the view.
- **`icon`**: a picture before the words. `engine.heart` and `engine.coin` need no
  file; another name is the path of a picture.
- **`when`**: a [condition](authored-operations.md) line; the slot is up while the
  answer is yes. `@self` is the body that the view follows. `hide_zero` hides a
  slot whose first value is 0.
- **`plate: true`**: a dark plate behind the words, for a game with a light sky. The
  basic HUD has it. A `card` has none.
- **`size`** in dots, and **`color`** as `"#rrggbb"`.
- A slot with a value that nothing has written draws nothing.
- On a split screen, a slot about a body is drawn in the view of each player. The
  others are drawn once.

## Values

A wrong name is an error in the log, with the nearest right one. A reload of a
file with one is refused.

| Name | Value |
| --- | --- |
| `body.health` | the health of the body that the view follows |
| `body.health_part` | its health from 0 to 1 |
| `body.mana` | its mana; no value for a body with none |
| `body.max_health` | its full health |
| `body.max_mana` | its full mana |
| `body.name` | its name |
| `clock.day` | the day, from 1; no value in a game with no days |
| `clock.time` | the time of the day, as 08:30 |
| `item.<name>` | how many of an item the player's bag holds, by the item's id |
| `match.seconds` | how long the match has gone on |
| `match.stocks` | the lives that the body has left in the match |
| `quest.step` | what that quest asks for now |
| `quest.title` | the title of the first quest that is under way |
| `room.name` | the title of the room, or its id |
| `script.<name>` | what a script shows with `hud_value`, by its key |
| `wallet.coins` | the coins in its purse; 0 for a body with none |
| `world.<name>` | a world value, by its key; no value until something writes it |

A script gives a value with the request `hud_value`, in each body phase:

```rhai
this.requests.push(request("hud_value", #{ key: "power", value: this.state.bow.pull }));
```

The value rewinds, and goes with the body, the room or the session that keeps
the state of the script. `value: ()` takes it back. A Rust game gives its own
with `app.hud_source("my_game.lives", HudWhose::Shared, "the lives", read)`.

## Where it goes

List the file in `pack.ron` (schema `hud`, version 1).
A game that gives its pack to its description (`module.content_pack(&PACK)`) writes nothing more: see [Your files](README.md#your-files).
Another plugin states it for the route of the game: `PACK.state_hud(app, MY_ROUTE)`. An edit acts after a
content reload.

`like: "engine.hud.basic"` begins with the engine's hearts and coins, and a slot
of the file with the same name replaces one. `()` is an empty HUD. A HUD from Rust
(`with_hud`) and a file in one game are refused.
