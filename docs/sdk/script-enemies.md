---
status: current
---

# An enemy with a script for a brain

A placement with `brain: Custom("my_game.bog_guard")` gives its body to the
entry with that selector. The entry presses the buttons of the body. The body's
own character states what a button does.

```rhai
entries: [#{ key: "think", phase: "actor_think",
    trigger: #{ port: "actor_think_sighted", selector: "my_game.bog_guard" },
    reads: ["surroundings"], requests: ["intent", "fire"] }]

fn think() {
    let right = this.observe.surroundings.right;
    let gap = right.gap;
    let jump = gap != () && gap.distance < 14.0 && gap.width != () && gap.width < 130.0;
    this.requests.push(request("intent", #{ stick: [1.0, 0.0],
        press: if jump { ["jump"] } else { [] }, hold: ["jump"] }));
}
```

- **`intent`** is the whole tick. A button or a stick that it leaves out is not
  used, and nothing stays down for the next tick. `stick` is in the body's own
  frame: x is right, y is toward the feet.
- `press`, `hold` and `release` take the words `jump`, `burst` (dodge or dash),
  `blink`, `fly_toggle`, `fast_fall`, `attack`, `special`, `projectile`,
  `shield`, `grab`, `interact`, `taunt`, `pogo` and `modifier`.
- `aim` points an attack: `[x, y]`, `#{ahead: [x, y]}` or `"target"`. Without
  it, the stick does.
- `start_move: "smash_up"` starts a move of the body's table by its id. Locks,
  costs and cooldowns refuse it as they refuse a press, and it does not cancel a
  move that plays. With a `reply`, the [result](action-results.md) is `started`,
  or `unknown_move`, `held`, `busy`, `locked` or `driven`.
- **`surroundings`** gives `right` and `left`, each with the distance to a `wall`
  and the first `gap` in the floor, and the distance to the `floor` and the
  `ceiling`. It looks 400 units far. `()` is "nothing there". Right and left do
  not turn with the body.
- `actor_think_sighted` gives the target that the body sees. `actor_think` always
  gives the target's real place.
- The script does not run while a player drives the body. A body that a scene or
  a grab holds does nothing.

A guard that patrols, jumps, hits near and shoots far is the test
`game/ambition_app/tests/a_script_presses_the_buttons.rs`.
