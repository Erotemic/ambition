fn declare() { #{ provider: "my_game", key: "hook", entries: [ #{
    key: "cast", phase: "wielded_use", trigger: #{ port: "wielded_use", selector: "grapple" }, reads: ["rays"],
    rays: [ #{ name: "line", toward: "aim", reach: 300.0, hits: ["wall", "body", "item"] } ],
    requests: ["spend", "hang_on_rope", "let_go_of_rope", "velocity", "strike", "reel_in", "sound", "particle_cue"],
} ] } }

fn cast() {
    let w = this.trigger;
    if !w.pressed || !w.driven { return; }
    this.requests.push(request("sound", #{ cue: "player.dash" }));
    if w.on_rope { this.requests.push(request("let_go_of_rope", #{})); return; }
    let hit = this.observe.rays.line;
    if hit == () || !w.cooldown_ready { return; }
    this.requests.push(request("spend", #{ cooldown: 0.55 }));
    this.requests.push(request("particle_cue", #{ cue: "ledge_catch", at: hit.at }));
    let side = hit.toward[0] * w.frame_side[0] + hit.toward[1] * w.frame_side[1];
    let down = hit.toward[0] * w.frame_down[0] + hit.toward[1] * w.frame_down[1];
    if hit.what == "body" {
        this.requests.push(request("strike", #{ at: hit.at, shape: #{ circle: 22.0 }, damage: 1, launch: #{ side: -side } }));
    } else if hit.what == "item" {
        this.requests.push(request("reel_in", #{ at: hit.at, flight_s: 0.4 }));
    } else if w.swept && down < -0.5 {
        this.requests.push(request("hang_on_rope", #{ anchor: hit.at }));
    } else {
        this.requests.push(request("velocity", #{ velocity: [hit.toward[0] * 620.0, hit.toward[1] * 620.0] }));
    }
}
