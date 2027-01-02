# Give a game a command

Declare a command in a module. Use the name of the provider before the dot.

```rhai
fn declare() {
    #{provider: "arena", key: "rules",
      commands: [#{name: "arena.call", runs: "call_round",
          doc: "Open the gate for round three.",
          args: [#{name: "round", kind: "number"}],
          requests: ["story_command"]}]}
}
fn call_round() {
    if this.trigger.args.round == 3.0 {
        this.requests.push(request("story_command", #{line: "world.set_flag gate_open true"}));
    }
}
```

Use `arena.call 3` where a game accepts a command line. In Yarn, use
`<<command "arena.call" 3>>`. Yarn can pass up to five arguments.
A script can send the same line with `story_command`.

The argument list gives the order on the line. The handler reads each value
by name in `this.trigger.args`. Use `name` for text, `truth` for a Boolean,
`number` for a number and `individual` for the simulation ID of a body.
Bind a role such as `@talker` at the call site.

The command runs at the next active `actor_think` in the caller's scope.
A body that made the request is the subject. A request from a room runs
on its root. State the reads, writes and requests of the handler as for
other entries. Each handler has its own entry key.

The first answer means that the command is in the queue. If you ask for a
reply, `ran` means the handler committed its records and requests. A request
that it sent can still fail. Ask for a separate reply on that request if
the result matters. A script fault gives `faulted`. If the caller or the
command generation is gone before delivery, the result is `gone`.

A project can assign a different command domain to a provider. For example,
`command_domains: {"league": "arena"}` in `project.ron` lets the provider
`arena` publish `league.call`. Restart to change ownership. The engine reserves
the domains of its built-in commands. Two entries cannot own the same command.
A valid reload replaces the commands with the module. A refused edit keeps
the running commands.
