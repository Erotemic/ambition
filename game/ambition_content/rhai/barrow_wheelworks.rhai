import "ambition/std.rhai" as std;
const SECONDS = 0.85;

fn declare() {
    #{provider: "ambition", key: "wheelworks", schemas: [
        #{key: "wheelworks.mechanism", attachment: "body", fields: [
            #{tag: 1, name: "ready", kind: "bool"},
            #{tag: 2, name: "counterweight", kind: "bool"},
            #{tag: 3, name: "sluice", kind: "bool"},
        ]},
    ], entries: [
        #{key: "mechanism", phase: "actor_think", trigger: #{port: "story_tick", selector: "intro_barrow_wheelworks"},
          asks: #{counterweight: "world.switch_on barrow_counterweight", sluice: "world.switch_on barrow_sluice"},
          writes: ["wheelworks.mechanism"], requests: ["story_command"], limit: 9},
    ]}
}


fn mechanism() {
    let turned = this.asks.counterweight;
    let sluice = this.asks.sluice;
    if turned == () || sluice == () { return; }

    let state = this.state.mechanism;
    let seconds = if state.ready { global::SECONDS } else { 0.0 };
    if !state.ready || state.counterweight != turned {
        let travel = if turned { 48.0 } else { 0.0 };
        let sheave = if turned { -250.0 } else { 0.0 };
        let capstan = if turned { -275.0 } else { 0.0 };
        let crank = if turned { -106.0 } else { 0.0 };
        this.requests.push(std::command(`set_piece.slide wheel_weight_west 0 ${travel} ${seconds}`));
        this.requests.push(std::command(`set_piece.slide wheel_weight_east 0 ${-travel} ${seconds}`));
        this.requests.push(std::command(`set_piece.turn wheel_sheave_west ${sheave} ${seconds}`));
        this.requests.push(std::command(`set_piece.turn wheel_sheave_east ${sheave} ${seconds}`));
        this.requests.push(std::command(`set_piece.turn wheel_capstan ${capstan} ${seconds}`));
        this.requests.push(std::command(`set_piece.turn wheel_crank ${crank} ${seconds}`));
        this.requests.push(std::command(`set_piece.scroll wheel_belt_west y ${travel} 6 ${seconds}`));
        this.requests.push(std::command(`set_piece.scroll wheel_belt_east y ${-travel} 6 ${seconds}`));
    }
    if !state.ready || state.sluice != sluice {
        let valve = if sluice { 135.0 } else { 0.0 };
        this.requests.push(std::command(`set_piece.turn wheel_sluice ${valve} ${seconds}`));
    }
    state.ready = true;
    state.counterweight = turned;
    state.sluice = sluice;
    this.state.mechanism = state;
}
