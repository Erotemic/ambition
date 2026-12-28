---
status: current
---

# Tables of a game

A game keeps its own numbers and words in `data/script_tables.ron`. Its scripts
read them by name.

```ron
{
    "levels": (
        shape: { "seconds": "u32", "name": "text 40", "boss": "opt text 40" },
        rows: {
            "level_1": ( seconds: 90, name: "The Pit" ),
            "level_2": ( seconds: 120, name: "Up", boss: Some("ogre") ),
        },
    ),
}
```

```rhai
entries: [#{ key: "tick", phase: "actor_think",
    trigger: #{ port: "story_tick", selector: "level_2" },
    tables: ["levels"], .. }]

fn tick() {
    let level = this.tables.levels.level_2;      // or this.tables.levels[name]
    if this.tables.levels.contains("level_3") { .. }
    for name in this.tables.levels.names() { .. }
}
```

- `shape` gives each field one of the kinds of [script state](script-state.md),
  as text. A table holds content, so `body`, `item` and `object` are not
  permitted. A row states each field; an `opt` field may be left out.
- A wrong kind, a missing field and an unknown field are refused, and the
  message names the table, the row and the field.
- An entry names the tables it reads. A name means the table of the module's own
  game, else the only table with that name. `my_game:levels` names one exactly.
  A name that no game states refuses the module.
- A table is read-only. A wrong row or field name faults and says so.
- A pack has at most 64 tables, 4,096 rows and 256 KiB.
- In a development build an edit of the file is live. A number that changes
  in play is a [world value](world-values.md), not a row.
- Rust and WASM modules state `tables: vec!["levels".into()]` and call
  `inv.row("levels", "level_2")?`, which gives `None` for a row that is not there.
  A camera entry reads no tables.

A game with an embedded pack states the file at start with
`PACK.state_script_tables(app, "my_game")`. Use the provider id of its modules.
