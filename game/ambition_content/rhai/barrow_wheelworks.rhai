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
          reads: ["lock_walls"], writes: ["wheelworks.mechanism"], requests: ["story_command"], limit: 9},
    ]}
}

fn command(line) { this.requests.push(request("story_command", #{line: line})); }

fn mechanism() {
    let upper = ();
    let lower = ();
    let sluice = ();
    for wall in this.observe.lock_walls.walls {
        if wall.id == "wheel_upper_gate" { upper = wall.standing; }
        if wall.id == "wheel_lower_gate" { lower = wall.standing; }
        if wall.id == "wheel_sluice_bolt" { sluice = !wall.standing; }
    }
    if upper == () || lower == () || upper == lower || sluice == () { return; }

    let state = this.state.mechanism;
    let seconds = if state.ready { global::SECONDS } else { 0.0 };
    if !state.ready || state.counterweight != upper {
        let travel = if upper { 48.0 } else { 0.0 };
        let sheave = if upper { -250.0 } else { 0.0 };
        let capstan = if upper { -275.0 } else { 0.0 };
        let crank = if upper { -106.0 } else { 0.0 };
        this.command(`set_piece.slide wheel_weight_west 0 ${travel} ${seconds}`);
        this.command(`set_piece.slide wheel_weight_east 0 ${-travel} ${seconds}`);
        this.command(`set_piece.turn wheel_sheave_west ${sheave} ${seconds}`);
        this.command(`set_piece.turn wheel_sheave_east ${sheave} ${seconds}`);
        this.command(`set_piece.turn wheel_capstan ${capstan} ${seconds}`);
        this.command(`set_piece.turn wheel_crank ${crank} ${seconds}`);
        this.command(`set_piece.scroll wheel_belt_west y ${travel} 6 ${seconds}`);
        this.command(`set_piece.scroll wheel_belt_east y ${-travel} 6 ${seconds}`);
    }
    if !state.ready || state.sluice != sluice {
        let valve = if sluice { 135.0 } else { 0.0 };
        this.command(`set_piece.turn wheel_sluice ${valve} ${seconds}`);
    }
    state.ready = true;
    state.counterweight = upper;
    state.sluice = sluice;
    this.state.mechanism = state;
}
