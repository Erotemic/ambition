---
status: current
---

# A move that calls a script

A move's file names a key and gives it numbers. A script entry with that key
runs at that moment of the move.

```ron
events: [(at_s: 0.18, kind: Effect((
    key: "my_game.ground_shock", params: ({ "reach": 140.0, "ahead": (12.0, 0.0) }),
)))],
```

```rhai
entries: [#{ key: "shock", phase: "technique_execution",
    trigger: #{ port: "move_effect", selector: "my_game.ground_shock" },
    params: [#{ name: "reach", kind: "f32" }, #{ name: "ahead", kind: "vec2" },
             #{ name: "look", kind: "text 40", initial: "rune_circle" }],
    requests: ["effect"] }]

fn shock() {
    let p = this.trigger.params;
    this.requests.push(request("effect", #{ fx: p.look, position: this.trigger.position }));
}
```

- `params` states what the move may give: `bool`, `f32`, `vec2` or `text <bytes>`.
  A parameter with an `initial` value may be left out, and the script then reads
  that value.
- The cast is checked against it. An unknown name, a wrong kind and a missing
  parameter withhold the character, and the message names the move, the key and
  the parameter. A key that no entry answers is refused in the same way.
- `this.trigger` also has the body's `position`, `velocity`, `size` and `facing`,
  the `move_id`, and `driven`: a player steers the body.
- An entry on `struck` (phase `hit_reaction`) answers the effect of a hit volume.
  It states its `params` in the same way.
- An edit of the script that a move of the running cast cannot call is refused,
  and the code that runs stays.
- Rust and WASM modules state `params: vec![ParamSpec { .. }]` and read
  `trigger.number("reach")` or `trigger.number("ahead[0]")`.
