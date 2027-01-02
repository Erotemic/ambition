// Each helper returns an ordinary declaration or value.
fn script(provider, key, schemas, entries) {
    #{provider: provider, key: key, schemas: schemas, entries: entries}
}
fn on(event, handler) {
    let port = event.port;
    let phase = switch port {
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
