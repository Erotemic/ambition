// Each helper returns an ordinary declaration or value.
fn script(provider, key, schemas, entries) {
    #{provider: provider, key: key, schemas: schemas, entries: entries}
}
fn on(event, handler) {
    if type_of(event) == "string" {
        if event.starts_with("every ") {
            event = #{port: "every", selector: event.sub_string(6)};
        } else {
            event = #{port: event, selector: event};
        }
    }
    let port = event.port;
    let phase = switch port {
        "game_began" | "game_loaded" | "room_entered" | "body_defeated" | "player_returned" | "all_players_down" | "every" | "block_struck" => "actor_think",
        "story_tick" | "action_result" | "object_activated" | "object_method" | "group_think" => "actor_think",
        "boss_conduct" => "boss_conduct",
        "technique_use" => "technique_execution",
        "module_entity_tick" => "module_entity_tick",
        _ => throw "unknown event: " + port
    };
    let reads = switch port {
        "object_activated" => ["behavior", "object_activation"],
        "object_method" => ["behavior"],
        _ => []
    };
    #{key: handler, phase: phase, trigger: event, reads: reads, requests: "phase"}
}
fn method(name, handler) { on(#{port: "object_method", selector: name}, handler) }
fn command(line) { request("story_command", #{line: line}) }
fn reply(number, selector) { #{request: number, selector: selector} }
fn vec(x, y) { [x, y] }
fn near(a, b, radius) {
    let x = a[0] - b[0];
    let y = a[1] - b[1];
    x * x + y * y <= radius * radius
}
fn timer(left, dt) { if left > dt { left - dt } else { 0.0 } }
fn every(tick, interval) { tick % interval == 0 }
fn sequence(beats) { "(beats: [" + beats.reduce(|sum, beat| sum + beat + ", ", "") + "])" }
fn pick(options, index) { options[index % options.len] }

// The number of a field stays fixed when an author moves or removes other fields.
fn schema(key, rows) {
    let fields = [];
    for row in rows { fields.push(#{tag: row[0], name: row[1], kind: row[2]}); }
    #{key: key, fields: fields}
}
fn handler(port, selector, name, state, extra) {
    let entry = on(#{port: port, selector: selector}, name);
    for read in extra { entry.reads.push(read); }
    if state != () { entry.writes = [state]; }
    entry
}
fn result(name, state) { handler("action_result", name, name, state, []) }
fn ask(target, binding, action, data, ticket) {
    request("call_object", #{target: target, binding: binding, method: action, data: data, reply: ticket})
}
fn complete(sequence, accepted, code, ticket) {
    request("complete_object_call", #{sequence: sequence, accepted: accepted, code: code, reply: ticket})
}
// Repeat the lookup or the call with a new ticket at each interval.
fn poll(placement, target, binding, action, number, located, done) {
    if target == () {
        request("resolve_authored_objects", #{placements: [placement], reply: reply(number, located)})
    } else {
        ask(target, binding, action, #{}, reply(number, done))
    }
}
fn poll_when_due(state, dt, interval, placement, binding, action, located, done) {
    state.left -= dt;
    if state.left > 0.0 { return [state, ()]; }
    state.left = interval;
    state.poll += 1;
    [state, poll(placement, state.target, binding, action, state.poll, located, done)]
}
