import "ambition/boss_beats.rhai" as beats;

fn declare() {
    #{
        provider: "ambition", key: "gram_reaper",
        schemas: [
            beats::schema("gram_reaper.beat"),
            #{ key: "gram_reaper.cut", fields: [
                #{ tag: 1, name: "regions", kind: #{ seq: 3, of: beats::box_kind() } },
                #{ tag: 2, name: "pinned", kind: "bool" },
                #{ tag: 3, name: "transition", kind: "bool" },
                #{ tag: 4, name: "anchor", kind: "vec2" },
                #{ tag: 5, name: "ground_y", kind: "f32" },
                #{ tag: 6, name: "side", kind: "f32" },
                #{ tag: 7, name: "held", kind: "bool" },
                #{ tag: 8, name: "destination", kind: "vec2" },
                #{ tag: 9, name: "arrival_side", kind: "f32" },
                #{ tag: 10, name: "cast_allowed", kind: "bool" },
            ] },
            #{ key: "gram_reaper.basis", fields: [
                #{ tag: 1, name: "stage", kind: "text 12", initial: "absent" },
                #{ tag: 2, name: "generation", kind: "u32" },
                #{ tag: 3, name: "age", kind: "f32" },
                #{ tag: 4, name: "positions", kind: #{ seq: 3, of: "vec2" } },
            ] },
        ],
        entries: [#{
            key: "perform", phase: "boss_conduct",
            trigger: #{ port: "boss_conduct", selector: "gram_reaper_boss" },
            reads: ["boss_roster"],
            writes: ["gram_reaper.beat", "gram_reaper.cut", "gram_reaper.basis"],
            requests: ["attack_mark", "held_damage_box", "drawn_row", "conducted_pose",
                       "boss_guard", "sound", "burst", "camera_shake", "lightning", "effect",
                       "boss_summon", "dismiss_summon", "lightning_aura"],
            limit: 64,
        }],
    }
}

fn clamp_x(x, hall, margin) {
    let safe_margin = min(margin, (hall.right - hall.left) * 0.5);
    max(hall.left + safe_margin, min(hall.right - safe_margin, x))
}

fn sweep(hall, x, side, reach, height) {
    let near = x - side * 12.0;
    let far = x + side * reach;
    beats::box_between(max(hall.left, min(near, far)), hall.floor - height,
                       min(hall.right, max(near, far)), hall.floor)
}

fn cuts_for(key, hall, x, target_x, side) {
    let floor = hall.floor;
    switch key {
        "reaper_graph_cut" => [sweep(hall, x, side, 218.0, 36.0)],
        "reaper_projection" => {
            let axis = clamp_x(x + side * 118.0, hall, 45.0);
            [sweep(hall, x, side, 280.0, 44.0),
             beats::box_between(axis - 45.0, max(0.0, floor - 310.0), axis + 45.0, floor)]
        }
        "reaper_edge_volley" => {
            let origin = clamp_x(target_x - side * 128.0, hall, 183.0);
            let regions = [];
            for i in 0..3 {
                let lane = origin + side * 126.0 * (i.to_float() - 1.0);
                regions.push(beats::box_between(lane - 57.0, floor - 84.0, lane + 57.0, floor));
            }
            regions
        }
        "reaper_null_space" => {
            let axis = clamp_x(x - side * 88.0, hall, 104.0);
            [
                beats::box_between(hall.left, floor - 104.0, axis - 94.0, floor),
                beats::box_between(axis + 94.0, floor - 104.0, hall.right, floor),
            ]
        }
        _ => [],
    }
}

fn pose_for(key) {
    switch key {
        "reaper_graph_cut" => row("attack_side", 0.06, 6, 10, 15),
        "reaper_projection" => row("ortho_slash", 0.06, 6, 11, 15),
        "reaper_edge_volley" => row("edge_volley", 0.07, 5, 9, 11),
        "reaper_null_space" => row("null_space", 0.09, 6, 10, 11),
        _ => (),
    }
}

fn row(name, frame_s, strike_frame, recovery_frame, last_frame) {
    #{ name: name, strike_s: frame_s * strike_frame.to_float(),
       recovery_s: frame_s * recovery_frame.to_float(), end_s: frame_s * (last_frame.to_float() + 0.5) }
}

// What each cut looks like where it lands (`beats::boxes_with`), facing the
// way the reaper swings (`side`).
fn look(key, side) {
    let back = if side < 0.0 { 3.14159 } else { 0.0 };
    let slash = beats::style(["air_slice", "dash_streak"], "center", 64.0, 4, 1.3, 1.8, back, 0.22, 0.0);
    switch key {
        "reaper_graph_cut" => #{ strike: [
            slash,
            beats::style(["shadow_wisp", "smoke_puff"], "floor", 90.0, 3, 0.7, 1.0, 0.0, 0.3, 6.0),
        ] },
        "reaper_projection" => #{ regions: [
            #{ strike: [slash] },
            #{ warn: [beats::style(["rune_circle"], "base", 1.0, 1, 0.55, 0.7, 0.0, 0.0, 4.0)],
               strike: [
                beats::style(["shadow_wisp", "smoke_column"], "column", 95.0, 3, 0.8, 1.15, 0.0, 0.15, 0.0),
                beats::style(["rune_burst", "magic_seal_break"], "base", 1.0, 1, 0.8, 1.0, 0.0, 0.0, 10.0),
            ] },
        ] },
        "reaper_edge_volley" => #{ strike: [
            beats::style(["hit_energy", "psychic_pulse", "electric_burst"], "center", 60.0, 2, 0.7, 1.0, 0.0, 0.6, 0.0),
            beats::style(["poof_magic", "skid_puff"], "base", 1.0, 1, 0.6, 0.85, 0.0, 0.0, 6.0),
        ] },
        "reaper_null_space" => #{
            warn: [beats::style(["confusion_swirl", "shadow_wisp"], "center", 120.0, 2, 0.6, 0.85, 0.0, 0.0, 0.0)],
            strike: [
                beats::style(["time_shatter", "rewind_echo"], "center", 90.0, 3, 0.9, 1.3, 0.0, 0.4, 0.0),
                beats::style(["sonic_ripple", "shockwave"], "floor", 120.0, 2, 0.8, 1.1, 0.0, 0.0, 8.0),
            ],
        },
        _ => (),
    }
}

fn impact(key, box, boss_x) {
    let floor = box.center[1] + box.half[1];
    let at = if key == "reaper_null_space" { [boss_x, floor - 30.0] }
             else { [box.center[0], floor - min(34.0, box.half[1])] };
    let cue = switch key {
        "reaper_projection" => "boss.gram_reaper.projection_fire",
        "reaper_edge_volley" => "boss.gram_reaper.edge_fire",
        "reaper_null_space" => "enemy.gram_reaper.notice",
        _ => "enemy.gram_reaper.swing",
    };
    [
        request("burst", #{ at: at, count: 15, speed: 220.0,
                            color: [0.84, 0.55, 1.0, 1.0], kind: "spark" }),
        request("sound", #{ cue: cue, at: at }),
        request("camera_shake", #{ amplitude_px: if key == "reaper_null_space" { 8.0 } else { 4.0 } }),
    ]
}

fn constellations(frame, regions) {
    let requests = [];
    let live = frame.beat.stage == "strike";
    let glow = if live { [0.78, 0.32, 1.0, 0.75] } else { [0.55, 0.40, 1.0, 0.46] };
    for i in 0..regions.len() {
        let box = regions[i];
        let outward = if i == 0 { -1.0 } else { 1.0 };
        let edge = box.center[0] - outward * box.half[0];
        let span = min(144.0, box.half[0] * 1.8);
        let y = box.center[1] + box.half[1];
        let inner = [edge + outward * span * 0.12, y - 20.0];
        let middle = [edge + outward * span * 0.48, y - 78.0];
        let outer = [edge + outward * span, y - 35.0];
        requests.push(link("reaper.outer." + i.to_string(), outer, middle, glow));
        if live || frame.progress >= 0.32 {
            requests.push(link("reaper.inner." + i.to_string(), middle, inner, glow));
        }
    }
    requests
}

fn link(key, from, to, glow) {
    request("lightning", #{ key: key, from: #{ world: from }, to: #{ world: to },
                           glow: glow, look: "spark_gap", hold_s: 0.05 })
}

fn held_pose(cut, y) {
    request("conducted_pose", #{
        pose: #{ position: [cut.anchor[0], y], velocity: [0.0, 0.0] },
        side: cut.side,
    })
}

// Choose a destination once at the beginning of the warning. Respect the
// measured unobstructed horizontal reach as well as the room walls; the
// relocation is not a way to bypass solid-pose admission.
fn transpose_destination(boss, hall) {
    let x = boss.position[0];
    if boss.reach == () { return boss.position; }
    let middle = (hall.left + hall.right) * 0.5;
    let desired = if x <= middle { hall.left + (hall.right-hall.left)*0.76 }
                  else { hall.left + (hall.right-hall.left)*0.24 };
    let margin = boss.size[0]*0.5 + 8.0;
    let bounded = clamp_x(desired, hall, margin);
    let left = x-max(0.0, boss.reach[0]-6.0);
    let right = x+max(0.0, boss.reach[1]-6.0);
    let dest = max(left, min(right, bounded));
    // A cramped arena can fizzle into an in-place dissolve rather than
    // force a teleport into a wall or an unmeasured obstruction.
    if abs(dest-x) < 35.0 { return boss.position; }
    [dest, boss.position[1]]
}

fn transpose_omen(cut, progress) {
    // A non-damaging reconstruction glyph, not an attack_mark. The target
    // is fixed during the entire warning; the player sees where he will be.
    let x=cut.destination[0]; let y=cut.destination[1];
    let a=[x, y-38.0]; let b=[x-31.0,y+10.0]; let c=[x+31.0,y+10.0];
    let glow=[0.70,0.60,1.0,0.30+0.45*progress];
    [link("reaper.transpose.ab", a,b,glow),link("reaper.transpose.bc", b,c,glow),
     link("reaper.transpose.ca", c,a,glow)]
}

// The three large, cyan-white diamonds are actual targetable bodies. The
// smaller violet nodes in attack artwork are only transient cast geometry.
// This record is rollback state; the roster, not a spawn request or a timer,
// is the evidence that a complete basis exists.
fn live_basis(roster, generation) {
    let slots = [(), (), ()];
    if roster != () {
        for member in roster.summons {
            if member.label == "reaper_basis" && member.serial.len() == 2 &&
               member.serial[0] == generation && member.alive {
                let slot = member.serial[1];
                if slot >= 0 && slot < 3 { slots[slot] = member.position; }
            }
        }
    }
    slots
}

fn complete_basis(slots) {
    slots[0] != () && slots[1] != () && slots[2] != ()
}

fn dismiss_basis(generation) {
    let requests = [];
    for i in 0..3 {
        requests.push(request("dismiss_summon", #{ label: "reaper_basis", serial: [generation, i] }));
    }
    requests
}

// The satellites are reachable from the floor. Choose three distinct,
// bounded lanes beside the Reaper, not positions inside his combat box.
// The formation is fixed until destroyed, including across a transposition.
fn basis_positions(boss) {
    let floor = if boss.hall != () { boss.hall.floor }
                else { min(boss.room[1]-24.0, boss.position[1]+boss.size[1]*0.5+90.0) };
    let left = if boss.hall != () { boss.hall.left+32.0 } else { 32.0 };
    let right = if boss.hall != () { boss.hall.right-32.0 } else { boss.room[0]-32.0 };
    let x = boss.position[0];
    let near = boss.size[0]*0.5+60.0;
    let positions = [];
    let preferred = if right-x > x-left { 1.0 } else { -1.0 };
    for k in 0..3 {
        for side in [preferred, -preferred] {
            let nx = x + side*(near+104.0*k.to_float());
            if nx >= left && nx <= right && positions.len() < 3 {
                let y = max(32.0, min(boss.room[1]-32.0, floor-54.0-32.0*k.to_float()));
                positions.push([nx,y]);
            }
        }
    }
    positions
}

fn formation_tell(positions) {
    let requests = [];
    for at in positions {
        requests.push(request("effect", #{ at: at, fx: "rune_circle", scale: 0.60, angle: 0.0 }));
    }
    requests
}

fn break_basis(boss, positions, generation) {
    let requests = dismiss_basis(generation);
    for at in positions {
        requests.push(request("burst", #{ at: at, count: 16, speed: 190.0,
            color: [0.63,0.90,1.0,1.0], kind: "spark" }));
        requests.push(request("effect", #{ at: at, fx: "magic_seal_break", scale: 0.75, angle: 0.0 }));
    }
    requests.push(request("burst", #{ at: boss.position, count: 24, speed: 230.0,
        color: [1.0,0.80,0.32,1.0], kind: "spark" }));
    requests.push(request("sound", #{ cue: "enemy.gram_reaper.notice", at: boss.position }));
    requests.push(request("camera_shake", #{ amplitude_px: 5.0 }));
    requests
}

// Use the *observed* positions, not the formation's desired coordinates.
// These are non-damaging presentation leases, renewed only when protected.
fn basis_links(boss, slots) {
    let requests = [];
    for i in 0..3 {
        requests.push(request("lightning", #{ key: "basis.feed."+i.to_string(),
            from: #{ world: slots[i] }, to: #{ body: [0.0,-boss.size[1]*0.18] },
            look: "force", glow: [0.56,0.88,1.0,0.93], hold_s: 0.025 }));
        requests.push(request("lightning", #{ key: "basis.edge."+i.to_string(),
            from: #{ world: slots[i] }, to: #{ world: slots[(i+1)%3] },
            look: "sight", glow: [0.64,0.72,1.0,0.50], hold_s: 0.025 }));
    }
    requests.push(request("lightning_aura", #{ key: "basis.guard", center: [0.0,-boss.size[1]*0.14],
        half: [boss.size[0]*0.48,boss.size[1]*0.44], look: "aura",
        glow: [0.51,0.74,1.0,0.48], hold_s: 0.025 }));
    requests
}

fn basis_step(basis, boss, roster, self_break, dt) {
    let requests = [];
    let active = boss.alive && boss.awake && !boss.driven && !boss.invulnerable &&
                 !boss.between_phases && boss.room != ();
    // Materialize the initial basis during the intro, before the first
    // attack. Intrinsic intro immunity remains encounter-owned.
    let intro = roster != () && roster.phase == "intro" && boss.alive &&
                !boss.driven && boss.room != ();
    // Phase locks and death belong to the encounter, not to the basis. Do
    // not leave satellites behind on transition, defeat or possession.
    if !active && !intro {
        if basis.stage == "ready" || basis.stage == "await" {
            requests += dismiss_basis(basis.generation);
        }
        basis.stage = "absent";
        basis.age = 0.0;
        basis.positions = [];
        return #{ basis: basis, active: false, guarded: false, requests: requests };
    }
    let slots = live_basis(roster, basis.generation);
    if basis.stage == "ready" && (!complete_basis(slots) || self_break) {
        // One lost critical node makes the entire basis fail. Remaining
        // satellites shatter in the same beat; no hidden timer sets immunity.
        requests += break_basis(boss, basis.positions, basis.generation);
        basis.stage = "open";
        basis.age = 0.0;
    } else if basis.stage == "absent" {
        basis.stage = "forming";
        basis.age = 0.0;
        basis.positions = basis_positions(boss);
        requests += formation_tell(basis.positions);
    } else {
        basis.age += dt;
    }
    // A 2.35s punish interval, then a 0.40s reconstruction tell. During
    // both the Reaper is still vulnerable. The actual spawn must succeed.
    if basis.stage == "open" && basis.age >= 2.35 {
        basis.stage = "forming";
        basis.age = 0.0;
        basis.positions = basis_positions(boss);
        requests += formation_tell(basis.positions);
    }
    if basis.stage == "forming" && basis.age >= 0.40 {
        if basis.positions.len() == 3 {
            basis.generation += 1;
            for i in 0..3 {
                requests.push(request("boss_summon", #{ label: "reaper_basis", serial: [basis.generation,i],
                    position: basis.positions[i], half_size: [21.0,21.0], character_id: "gram_reaper_basis_node",
                    health: 2, side: "boss", keeps_contact_damage: false }));
            }
            basis.stage = "await";
            basis.age = 0.0;
        } else {
            // Never hide a missing target or make a cramped room unwinnable.
            basis.stage = "open";
            basis.age = 2.0;
        }
    }
    // A new generation cannot be satisfied by the previous generation.
    slots = live_basis(roster, basis.generation);
    if basis.stage == "await" {
        if complete_basis(slots) {
            basis.stage = "ready";
            basis.age = 0.0;
            requests.push(request("burst", #{ at: boss.position, count: 14, speed: 110.0,
                color: [0.55,0.86,1.0,1.0], kind: "spark" }));
        } else if basis.age >= 0.50 {
            requests += dismiss_basis(basis.generation);
            basis.stage = "open";
            basis.age = 2.0;
        }
    }
    let guarded = basis.stage == "ready" && complete_basis(slots);
    if guarded {
        basis.positions = slots;
        requests += basis_links(boss, slots);
    }
    #{ basis: basis, active: active, guarded: guarded, requests: requests }
}

fn perform() {
    let boss = this.trigger;
    let frame = beats::advance(this.state.beat, boss, this.dt);
    let beat = frame.beat;
    let cut = this.state.cut;
    let requests = this.requests;
    let roster = this.observe.boss_roster;
    // The first phase demonstrates the rule: the Reaper overextends and
    // shatters his own basis at the end of an admitted damaging attack.
    // Later phases require the player to break a satellite.
    let self_break = roster != () && roster.phase == "phase1" && cut.cast_allowed &&
                     frame.entered && beat.stage == "recovery" && pose_for(beat.key) != ();
    let guard = basis_step(this.state.basis, boss, roster, self_break, this.dt);
    this.state.basis = guard.basis;
    requests += guard.requests;
    if boss.alive { requests.push(request("boss_guard", #{ guarded: guard.guarded })); }
    // A skipped warning must never turn into an untelegraphed strike when
    // the nodes reappear. Possessed attacks retain their normal controls.
    if frame.started { cut.cast_allowed = guard.guarded || boss.driven; }
    if !guard.guarded && !boss.driven { cut.cast_allowed = false; }
    if guard.active && !guard.guarded {
        // All the timing and visuals follow the same guard decision. Pin the
        // gold-core row until confirmed reconstitution, not for a fixed clip.
        let y = if boss.hall != () { min(boss.hall.floor-boss.size[1]*0.5-1.0,
                                            boss.position[1]+180.0*this.dt) }
                else { boss.position[1] };
        requests.push(request("conducted_pose", #{ pose: #{ position: [boss.position[0],y], velocity: [0.0,0.0] }, side: boss.side }));
        cut.held = true;
        let elapsed = if guard.basis.stage == "open" { min(0.85,guard.basis.age) }
                      else { 0.85 };
        requests.push(beats::pose("exposed", elapsed));
        cut.pinned = true;
        cut.transition = boss.between_phases;
        this.state.beat = beat;
        this.state.cut = cut;
        this.requests = requests;
        return;
    }
    if frame.started && boss.room != () {
        if cut.cast_allowed && beat.stage == "warning" {
            let cue = switch beat.key {
                "reaper_projection" => "boss.gram_reaper.projection_tell",
                "reaper_edge_volley" => "boss.gram_reaper.edge_tell",
                "reaper_null_space" => "enemy.gram_reaper.notice",
                "reaper_transpose" => "enemy.gram_reaper.notice",
                _ => "enemy.gram_reaper.tell",
            };
            requests.push(request("sound", #{ cue: cue, at: boss.position }));
        }
        let x = boss.position[0];
        let y = boss.position[1];
        let feet = y + boss.size[1] * 0.5;
        let hall = if boss.hall == () { #{ left: 0.0, right: boss.room[0], floor: feet } }
                   else { boss.hall };
        let target_x = if boss.driven || boss.target_body == () { x + boss.facing * 120.0 }
                       else { boss.target_body.position[0] };
        if boss.driven { hall.floor = min(hall.floor, feet); }
        cut.anchor = boss.position;
        cut.ground_y = hall.floor - boss.size[1] * 0.5 - 1.0;
        cut.side = if target_x < x { -1.0 } else { 1.0 };
        cut.regions = cuts_for(beat.key, hall, x, target_x, cut.side);
        if beat.key == "reaper_transpose" {
            cut.destination = transpose_destination(boss,hall);
            cut.arrival_side = if target_x < cut.destination[0] { -1.0 } else { 1.0 };
        }
    }

    let pose = pose_for(beat.key);
    let warning = cut.cast_allowed && beat.stage == "warning";
    let strike = cut.cast_allowed && beat.stage == "strike";
    let recovery_s = 0.32;
    let lift_s = 0.20;
    let recovering = cut.cast_allowed && beat.stage == "recovery" && beat.age < recovery_s + lift_s;
    // Two halves of the existing vanish row. Frame 3 is fully disembodied
    // at the origin; frame 4 is fully disembodied at the locked destination.
    // On release the normal controller takes over at the admitted position.
    if beat.key == "reaper_transpose" && (warning || strike) && !boss.driven && boss.room != () {
        let at = if warning { cut.anchor } else { cut.destination };
        let side = if warning { cut.side } else { cut.arrival_side };
        requests.push(request("conducted_pose", #{ pose: #{ position: at, velocity: [0.0,0.0] }, side: side }));
        cut.held = true;
        let elapsed = if warning { min(0.319,0.32*frame.progress) }
                      else { min(0.639,0.32+0.32*frame.progress) };
        requests.push(beats::pose("vanish",elapsed));
        cut.pinned = true;
        if warning { requests += transpose_omen(cut,frame.progress); }
        if strike && frame.entered {
            requests.push(request("burst", #{ at: at, count: 20, speed: 160.0,
                color: [0.67,0.50,1.0,1.0],kind: "spark" }));
            requests.push(request("sound", #{ cue: "enemy.gram_reaper.notice", at: at }));
        }
        cut.transition = boss.between_phases;
        this.state.beat = beat;
        this.state.cut = cut;
        this.requests = requests;
        return;
    }
    if pose != () && (warning || strike || recovering) && !boss.driven && boss.room != () {
        let y = if warning {
            let descent = min(1.0, frame.progress / 0.50);
            cut.anchor[1] + (cut.ground_y - cut.anchor[1]) * descent
        } else if strike || beat.age < recovery_s { cut.ground_y }
        else { cut.ground_y - 50.0 * min(1.0, (beat.age - recovery_s) / lift_s) };
        requests.push(held_pose(cut, y));
        cut.held = true;
    } else if cut.held {
        requests.push(request("conducted_pose", #{}));
        cut.held = false;
    }

    if pose != () && (warning || strike) {
        let row_time = if strike { pose.strike_s + (pose.recovery_s - pose.strike_s) * frame.progress }
                       else { min(pose.strike_s - 0.015, pose.strike_s * frame.progress) };
        requests.push(beats::pose(pose.name, row_time));
        cut.pinned = true;
        let damage = switch beat.key {
            "reaper_projection" => 7,
            "reaper_edge_volley" => 4,
            "reaper_null_space" => 11,
            _ => 8,
        };
        let in_order = beat.key == "reaper_edge_volley" || beat.key == "reaper_projection";
        // Clear the sweep area when the blade passes. The pose continues.
        if !strike || beat.key != "reaper_graph_cut" || beat.age < 0.18 {
            let boxes = beats::boxes_with(frame, cut.regions, in_order, damage, 0.8, look(beat.key, cut.side));
            requests += boxes.requests;
            if beat.key == "reaper_null_space" {
                requests += constellations(frame, cut.regions);
            }
            if boxes.fired != () {
                requests += impact(beat.key, cut.regions[boxes.fired], cut.anchor[0]);
            }
        }
    } else if pose != () && recovering {
        // Ordinary recovery in the later phases is NOT a guard break.
        let elapsed = pose.recovery_s + (pose.end_s-pose.recovery_s)*min(1.0,beat.age/recovery_s);
        requests.push(beats::pose(pose.name, elapsed));
    } else if guard.active && guard.guarded && guard.basis.age < 0.21 {
        // Gold is gone on the first protected frame. The skeleton straightens.
        requests.push(beats::pose("exposed", 0.915+0.14*min(1.0,guard.basis.age/0.21)));
        cut.pinned = true;
    } else if cut.pinned {
        requests.push(beats::pose("", 0.0));
        cut.pinned = false;
    }
    if boss.alive && boss.awake && !boss.driven && boss.between_phases && !cut.transition {
        requests.push(request("burst", #{
            at: boss.position, count: 22, speed: 235.0,
            color: [0.68, 0.39, 1.0, 1.0], kind: "spark",
        }));
    }
    cut.transition = boss.between_phases;
    this.state.beat = beat;
    this.state.cut = cut;
    this.requests = requests;
}
