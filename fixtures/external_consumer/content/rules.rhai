// The rule of the ridge: it counts the blows that land, and shows the count.
// `room_rules.ron` sends the hits of each room here, and `hud.ron` shows
// `script.blows`. An edit acts while the game runs.
fn declare() {
    #{ provider: "outlander", key: "rules",
       schemas: [#{ key: "ridge", fields: [#{ tag: 1, name: "blows", kind: "u32" }] }],
       entries: [#{ key: "count", phase: "hit_reaction",
           trigger: #{ port: "hit_receptions", selector: "outlander.blows" },
           writes: ["ridge"], requests: ["hud_value"], limit: 1 }] }
}

fn count() {
    let landed = this.trigger.events.filter(|hit| hit.decision == "damaged" && hit.damage > 0).len();
    if landed == 0 { return; }
    this.state.ridge.blows += landed;
    this.requests.push(request("hud_value", #{ key: "blows", value: this.state.ridge.blows }));
}
