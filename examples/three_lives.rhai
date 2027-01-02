import "ambition/std.rhai" as std;

// The session owns the lives. Each room reports its own losses.
fn declare() {
    let watch = std::on("room_entered", "arrive");
    watch.writes = ["session"];
    let clock = std::on("every 0.25", "clock");
    clock.writes = ["session"];
    let advance_round = std::on(#{port: "story_tick", selector: "switch_lab"}, "advance_round");
    advance_round.writes = ["attempt"];
    std::script("three_lives", "rules", [
        #{key: "session", attachment: "session", fields: [
            #{tag: 1, name: "entries", kind: "u32"},
            #{tag: 2, name: "ticks", kind: "u32"},
        ]},
        #{key: "attempt", fields: [
            #{tag: 1, name: "armed", kind: "bool"},
            #{tag: 2, name: "line", kind: "f32"},
            #{tag: 3, name: "spent", kind: "bool"},
        ]},
    ], [
        std::on("game_began", "start"),
        std::on("game_loaded", "resume_game"),
        watch, clock, advance_round,
        std::on("body_defeated", "lost"),
        #{key: "score", phase: "actor_think",
          trigger: #{port: "world_value_changed", selector: "lives"}, requests: ["set_world_value"]},
        #{key: "answer", phase: "actor_think",
          trigger: #{port: "action_result", selector: "answer"}},
    ])
}
fn reply(id) { #{request: id, selector: "three_lives::rules/answer"} }
fn start() {
    this.requests.push(request("set_world_value", #{key: "lives", value: 3, reply: reply(1)}));
}
fn resume_game() {
    this.requests.push(request("set_world_value", #{key: "resumed", value: true, reply: reply(4)}));
}
fn arrive() { this.state.session.entries += 1; }
fn clock() { this.state.session.ticks += 1; }
fn advance_round() {
    if this.state.attempt.spent { return; }
    if !this.trigger.flags.contains("arm_trap") {
        this.state.attempt.armed = false;
        return;
    }
    for body in this.trigger.bodies {
        if !body.driven { continue; }
        if !this.state.attempt.armed {
            this.state.attempt.armed = true;
            this.state.attempt.line = body.position[0] + 20.0;
            return;
        }
        if body.position[0] > this.state.attempt.line {
            this.state.attempt.spent = true;
            this.requests.push(request("story_command", #{line: "world.defeat_players"}));
            return;
        }
    }
}
fn lost() {
    if this.trigger.is_player {
        this.requests.push(request("add_world_count", #{key: "lives", delta: -1, reply: reply(2)}));
    }
}
fn score() {
    if this.trigger.value == 0 {
        this.requests.push(request("set_world_value", #{key: "game_over", value: true, reply: reply(3)}));
    }
}
fn answer() {
    if this.trigger.terminal && this.trigger.stage != "applied" { throw this.trigger.code; }
}
