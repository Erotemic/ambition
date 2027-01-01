# Held items

A held item is a thing that a body can carry in its hand: a sword, a gun, a lantern. A game states its items as data. No Rust is necessary
for the item.

```ron
// data/held_items.ron
{
    // a thing to carry and throw
    "lantern": (),

    // one swing, and the item's own up attack
    "bone_sword": (
        melee: Some(Swipe(( windup_s: 0.08, active_s: 0.10, recover_s: 0.16, damage: 2, reach_px: 46.0 ))),
        rebinds: { "attack_up": "bone_rise" },
    ),

    // a gun that starts from the engine's
    "pepperbox": ( like: "engine.gun", ranged: Some(( speed: 620.0, visual: Some("pepper") )) ),
}
```

```ron
// data/held_item_art.ron: the same ids. `grip` is where the hand holds the picture, from 0 to 1.
{
    "bone_sword": ( path: "sprites/bone_sword.png", size: (46.0, 10.0), grip: Some(0.1) ),
}
```

| Field | Meaning |
| --- | --- |
| `like` | The row to start from: a row of the pack, or `engine.gun`, `engine.sword`, `engine.throwable`. That row can have no `like`. |
| `melee` | The swing: `Swipe`, `Lunge`, `Slam`, `Bite`, `PunchWeak`, or `Batter` when the item itself is what hits. |
| `ranged` | The shot. A field that is absent keeps the value of `like`. With no `like`, `speed` and `damage` are necessary. |
| `use_behavior` | What a plain attack does with it: `Auto` (use the swing or the shot, else throw it), `Throw`, `Keep`, `System`. |
| `rebinds` | A verb to a move of the holder, while the item is in the hand. |
| `script` | The script that takes the use of the item. `use_behavior` is then `System` if the row states no other. |

## An item with a script

A script takes the use of an item with a `wielded_use` trigger. Its `selector` is the `script` of the item, or the id of an item that states no
`script`. Many items can have one script, each with its own numbers in a [table](script-tables.md):

```ron
// data/held_items.ron
"ice_staff":  (script: "staff"),
"fire_staff": (script: "staff"),
```

```rhai
entries: [#{ key: "cast", phase: "wielded_use",
    trigger: #{ port: "wielded_use", selector: "staff" }, tables: ["staffs"], .. }]

fn cast() {
    if !this.trigger.pressed { return; }
    let staff = this.tables.staffs[this.trigger.item];
    ..
}
```

The requests of that phase are in [the ports](script-ports.md). An item whose script is not there gives a warning in the log.

List both files in `pack.ron` (schemas `held_items` and `held_item_art`, version 1). A game that gives its pack to its description (`module.content_pack(&PACK)`) writes nothing more: see [Your files](README.md#your-files). Another plugin states them:

```rust
PACK.state_held_items(app, "my_game");
PACK.state_held_item_art(app, "my_game");
```

Then a ground item of a room (`held_item: "bone_sword"`), a character (`held_item: Some("bone_sword")`), a move (`equips`), the bag
(`held_item_id` in `item_catalog`) and a well can name it. The pack check refuses a name that no row has.

- A body picks an item up with Attack, so it needs an attack of its own (`melee` in its action set).
- Two games in one process cannot have the same id. The second is refused.
- The `visual` of a shot is a row of `projectile_visuals`. The pack check refuses a name that no row has.
- An item with no art gives a warning in the content check and at the start of the game.
- An edit acts after a content reload, at the next pick up. An item in a hand does not change.

## Why it has this form

These designs were rejected:

- **A Rust function that adds rows.** A project with no Rust could not use it, and each change would be a build.
- **One file for the item, its art and its bag row.** Three schemas have three owners, and a bag item that nobody holds needs only two of them. The
  shared id and the typed references give the same safety.
- **Many levels of `like`.** Nobody could then say what an item does without a tool.
