---
status: current
---

# Conditions in a script

An entry can ask the engine's conditions: the same lines that a lock wall, a
door or a quest uses. [The list](authored-operations.md) has each one.

```rhai
entries: [#{ key: "tick", phase: "actor_think",
    trigger: #{ port: "story_tick", selector: "mill" },
    asks: #{ open: "world.switch_on sluice and world.day_phase night",
             tired: "actor.health_at_most @self 3" },
    requests: ["story_command"] }]

fn tick() {
    if this.asks.open { this.requests.push(request("story_command", #{ line: "world.set_flag mill_runs true" })); }
}
```

- `asks` gives each line a name. `this.asks.<name>` is `true`, `false`, or `()`
  when nobody can answer: a boss that is not in this room. `if` on `()` faults,
  so test such a line with `== true`.
- A line joins its questions with `and` or with `or`. `not` denies the one
  question after it. A question with no answer has no answer when it is denied.
- `@self` is the body that the entry runs for. A room script or a session entry
  has no body, so its answer to `@self` is `()`. No other role is bound.
- The answer is about the live room of the entry's subject, as the world stands
  when the phase starts. What this call changes is seen on a later tick.
- The lines are checked when the module is admitted. A wrong word refuses the
  module, and the message names the entry, the condition and the word. A failed
  reload keeps the code that runs.
- Rust and WASM modules state `asks: vec![AskSpec::new("open", "..")]` and call
  `inv.ask("open")?`, which gives an `Option<bool>`.
