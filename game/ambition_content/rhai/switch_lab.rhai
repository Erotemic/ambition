import "ambition/std.rhai" as std;
fn declare() {
    let room = "switch_lab.room"; let lever = "switch_lab.lever"; let gate = "switch_lab.barrier";
    std::script("ambition", "switch_lab", [
        std::schema(room, [[2,"target","opt object"], [4,"left","f32"], [5,"poll","u32"]]),
        std::schema(lever, [[1,"revision","u64"], [2,"requests","u32"], [3,"applied","u32"], [4,"refused","u32"], [5,"replies","u32"]]),
        std::schema(gate, [[1,"busy","bool"], [2,"pending","u64"], [3,"requests","u32"], [4,"replies","u32"]]),
    ], [
        std::handler("story_tick", "switch_lab", "room", room, []), std::result("located", room),
        std::handler("object_activated", "activated", "activated", lever, []),
        std::handler("object_method", "reconcile", "reconcile", lever, ["object_activation"]),
        std::handler("object_method", "open", "open", gate, ["destructible"]),
        std::result("opened", lever), std::result("spent", gate), std::result("ack", ()),
    ])
}
fn ticket(n, name) { std::reply(n, "ambition::switch_lab/" + name) }
// A missed notification cannot lose a press. The lever checks its revision on each poll.
fn room() {
    let next = std::poll_when_due(this.state.room, this.dt, 0.5, "switch_lab_toll", "lever",
        "reconcile", "ambition::switch_lab/located", "ambition::switch_lab/ack");
    this.state.room = next[0];
    if next[1] != () { this.requests.push(next[1]); }
}
fn located() { if this.trigger.stage == "applied" { this.state.room.target = this.trigger.subjects[0].object; } }
fn activated() {
    let press = this.observe.object_activation;
    if press == () || press.revision == this.state.lever.revision || press.actor == () { return; }
    this.state.lever.revision = press.revision;
    this.state.lever.requests += 1;
    this.requests.push(std::ask(this.observe.behavior.references.barrier, "barrier", "open",
        #{actor: press.actor}, ticket(this.state.lever.requests, "opened")));
}
fn reconcile() {
    this.activated();
    this.state.lever.replies += 1;
    this.requests.push(std::complete(this.trigger.sequence, true, "reconciled", ticket(this.state.lever.replies, "ack")));
}
fn opened() {
    if !this.trigger.terminal { return; }
    if this.trigger.stage == "completed" { this.state.lever.applied += 1; } else { this.state.lever.refused += 1; }
}
fn answer(sequence, accepted, code) {
    this.state.barrier.replies += 1;
    this.requests.push(std::complete(sequence, accepted, code, ticket(this.state.barrier.replies, "ack")));
}
fn open() {
    if this.state.barrier.busy || this.observe.destructible == () { this.answer(this.trigger.sequence, false, "barrier_busy"); return; }
    this.state.barrier.busy = true;
    this.state.barrier.pending = this.trigger.sequence;
    this.state.barrier.requests += 1;
    this.requests.push(request("consume_self", #{recipient: this.trigger.data.actor,
        exchange: #{pay_coins: this.observe.behavior.params.price}, reply: ticket(this.state.barrier.requests, "spent")}));
}
fn spent() {
    if !this.trigger.terminal { return; }
    this.state.barrier.busy = false;
    this.answer(this.state.barrier.pending, this.trigger.stage == "applied", this.trigger.code);
}
fn ack() { if this.trigger.stage == "rejected" || this.trigger.stage == "failed" { throw this.trigger.code; } }
