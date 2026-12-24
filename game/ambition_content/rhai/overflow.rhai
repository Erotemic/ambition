// Overflow: a counter that cannot stop counting.
//
// A number hangs by him. Each attack he makes and each hit he takes
// adds to it, and the higher it is, the more each attack throws. It holds
// eight bits: past 255 it goes round to 000, and he falls to the floor, open,
// for `WRAP_S`. After the first time round his shots have the fault too: one
// that leaves by a side of the room comes in at the other side.
import "ambition/boss_beats.rhai" as beats;

const WRAP_S = 4.5;
const FULL = 256;
const PER_ATTACK = 14;
const PER_DAMAGE = 9;

fn declare() {
    #{
        provider: "ambition", key: "overflow",
        schemas: [
            beats::schema("overflow.beat"),
            #{ key: "overflow.register", fields: [
                #{ tag: 1, name: "count", kind: "u32" },
                #{ tag: 2, name: "wraps", kind: "u32" },
                #{ tag: 3, name: "health", kind: "u32" },
                #{ tag: 4, name: "stunned", kind: "f32" },
                #{ tag: 5, name: "fall_from", kind: "vec2" },
                #{ tag: 6, name: "aim", kind: "vec2" },
                #{ tag: 7, name: "clock", kind: "f32" },
                #{ tag: 8, name: "pinned", kind: "bool" },
                // The shots that are out of the room, until they come in again.
                #{ tag: 9, name: "carried", kind: #{ seq: 12, of: #{ record: [
                    #{ tag: 1, name: "at", kind: "vec2" },
                    #{ tag: 2, name: "dir", kind: "vec2" },
                    #{ tag: 3, name: "speed", kind: "f32" },
                    #{ tag: 4, name: "wait", kind: "f32" },
                ] } } },
                // Where a stoop starts and where it ends.
                #{ tag: 10, name: "stoop_from", kind: "vec2" },
                #{ tag: 11, name: "stoop_to", kind: "vec2" },
            ] },
        ],
        entries: [#{
            key: "perform", phase: "boss_conduct",
            trigger: #{ port: "boss_conduct", selector: "overflow_boss" },
            writes: ["overflow.beat", "overflow.register"],
            requests: ["attack_mark", "held_damage_box", "drawn_row", "conducted_pose", "projectile",
                       "sound", "burst", "camera_shake", "effect", "speech_bubble"],
            limit: 96,
        }],
    }
}

// Which segments of a digit are lit: top, upper left, upper right, middle,
// lower left, lower right, bottom.
fn segments(digit) {
    switch digit {
        0 => [1, 1, 1, 0, 1, 1, 1],
        1 => [0, 0, 1, 0, 0, 1, 0],
        2 => [1, 0, 1, 1, 1, 0, 1],
        3 => [1, 0, 1, 1, 0, 1, 1],
        4 => [0, 1, 1, 1, 0, 1, 0],
        5 => [1, 1, 0, 1, 0, 1, 1],
        6 => [1, 1, 0, 1, 1, 1, 1],
        7 => [1, 0, 1, 0, 0, 1, 0],
        8 => [1, 1, 1, 1, 1, 1, 1],
        _ => [1, 1, 1, 1, 0, 1, 1],
    }
}

// The colour of the register: cold when it is empty, hot when it is full.
fn heat(count) {
    let f = count.to_float() / 255.0;
    [0.15 + 0.85 * f, 0.85 - 0.65 * f, 1.0 - 0.45 * f, 1.5]
}

// The same number in the eight cells of the Register's wall, the high bit
// first, where the room's art has their glass.
fn cells(count, room, color) {
    let requests = [];
    for i in 0..8 {
        if ((count >> (7 - i)) & 1) == 1 {
            requests.push(request("attack_mark", #{
                slot: 64 + i, center: [room[0] * 0.5 + (i.to_float() - 3.5) * 76.0, 104.0], half_extent: [22.0, 9.0],
                progress: 0.0, active: true, shape: "band", angle: 1.5708, color: color,
            }));
        }
    }
    requests
}

// Three digits of light about `at`.
fn digits(count, at, color) {
    let requests = [];
    let slot = 40;
    let places = [count / 100, (count / 10) % 10, count % 10];
    // Each segment: its middle in a digit, its half length, and whether it stands.
    let bars = [
        [0.0, -17.0, 8.0, false], [-10.0, -8.5, 7.5, true], [10.0, -8.5, 7.5, true], [0.0, 0.0, 8.0, false],
        [-10.0, 8.5, 7.5, true], [10.0, 8.5, 7.5, true], [0.0, 17.0, 8.0, false],
    ];
    for i in 0..3 {
        let x = at[0] + (i - 1).to_float() * 34.0;
        let lit = segments(places[i]);
        for s in 0..7 {
            if lit[s] == 1 {
                let bar = bars[s];
                requests.push(request("attack_mark", #{
                    slot: slot, center: [x + bar[0], at[1] + bar[1]], half_extent: [bar[2] + 3.0, 4.0],
                    progress: 0.0, active: true, shape: "band", angle: if bar[3] { 1.5708 } else { 0.0 }, color: color,
                }));
            }
            slot += 1;
        }
    }
    requests
}

fn shot(at, dir, speed) {
    request("projectile", #{
        origin: at, dir: dir, speed: speed, damage: 1, max_lifetime: 5.0, half_extent: [9.0, 9.0],
    })
}

fn turned(dir, by) {
    let c = by.cos();
    let s = by.sin();
    [dir[0] * c - dir[1] * s, dir[0] * s + dir[1] * c]
}

fn toward(from, to) {
    let x = to[0] - from[0];
    let y = to[1] - from[1];
    let far = max(1.0, (x * x + y * y).sqrt());
    [x / far, y / far]
}

// A shot that will leave by a side wall before the floor or the ceiling, as
// it comes in again at the other side; or unit.
fn carry(at, dir, speed, room) {
    if dir[0].abs() < 0.05 { return (); }
    let left = 26.0;
    let right = room[0] - 26.0;
    let out = if dir[0] > 0.0 { (right - at[0]) / dir[0] } else { (left - at[0]) / dir[0] };
    let y = at[1] + dir[1] * out;
    if out <= 0.0 || y < 40.0 || y > room[1] - 84.0 { return (); }
    #{ at: [if dir[0] > 0.0 { left } else { right }, y], dir: dir, speed: speed, wait: out / speed }
}

// How many shots an attack throws: from `least`, one more for each `per`.
fn many(count, least, per) { least + count / per }

fn claws(boss, at, count) {
    let reach = 78.0 + 0.14 * count.to_float();
    let out = boss.size[0] * 0.42 + reach * 0.5;
    // Down to his hem, which a stoop puts on the floor.
    let y = at[1] + boss.size[1] * 0.5 - 62.0;
    [#{ center: [at[0] - out, y], half: [reach * 0.5, 62.0] },
     #{ center: [at[0] + out, y], half: [reach * 0.5, 62.0] }]
}

// He flies too high for a claw or a burst to reach the floor, so he comes
// down for both, to the height you stand at. The claws land beside you, on the side he came from: go
// under him or away. The burst opens part of the way to you, and never on
// you: his body must not land before the light has said where.
fn stoop_end(boss, key, aim, room) {
    let from = boss.position;
    let side = if from[0] < aim[0] { -1.0 } else { 1.0 };
    let half = boss.size[0] * 0.5 + 20.0;
    let floor = floor_of(boss);
    let to = if key == "ov_claws" {
        [aim[0] + side * (boss.size[0] * 0.42 + 44.0), min(aim[1], floor - boss.size[1] * 0.5 - 2.0)]
    } else {
        [from[0] + max(-150.0, min(150.0, aim[0] + side * (boss.size[0] * 0.5 + 40.0) - from[0])), min(aim[1], floor - 118.0)]
    };
    [max(half, min(room[0] - half, to[0])), to[1]]
}

// He draws up a little, and then falls on the place.
fn stooped(from, to, progress) {
    if progress < 0.3 { return [from[0], from[1] - 16.0 * progress / 0.3]; }
    let f = min(1.0, (progress - 0.3) / 0.6);
    let f = f * f;
    [from[0] + (to[0] - from[0]) * f, from[1] - 16.0 + (to[1] - from[1] + 16.0) * f]
}

fn floor_of(boss) {
    if boss.hall != () { boss.hall.floor } else if boss.room != () { boss.room[1] - 64.0 } else { boss.position[1] }
}

fn perform() {
    let boss = this.trigger;
    let reg = this.state.register;
    let requests = this.requests;
    let fights = boss.alive && boss.awake;
    let health = max(0, boss.health);
    reg.clock += this.dt;

    // What he has lost since the last tick goes into the register.
    if fights && reg.health > health { reg.count += global::PER_DAMAGE * (reg.health - health); }
    reg.health = health;

    let frame = beats::advance(this.state.beat, boss, this.dt);
    let beat = frame.beat;
    let busy = boss.invulnerable || boss.between_phases;
    if fights && reg.stunned <= 0.0 && beat.stage == "strike" && frame.entered { reg.count += global::PER_ATTACK; }

    if fights && !busy && reg.stunned <= 0.0 && reg.count >= global::FULL {
        reg.count = 0;
        reg.wraps += 1;
        reg.stunned = global::WRAP_S;
        reg.fall_from = boss.position;
        reg.carried = [];
        requests.push(request("sound", #{ cue: "boss.gnu_ton.stomp" }));
        requests.push(request("camera_shake", #{ amplitude_px: 7.0 }));
        requests.push(request("burst", #{ at: boss.position, count: 26, speed: 240.0, color: [0.95, 0.4, 1.0, 1.0], kind: "spark" }));
    }

    if !fights {
        if reg.pinned { requests.push(beats::pose("", 0.0)); requests.push(request("conducted_pose", #{})); reg.pinned = false; }
        reg.stunned = 0.0;
        reg.carried = [];
    } else if reg.stunned > 0.0 {
        // He drops, and lies there with the register empty.
        reg.stunned -= this.dt;
        let fell = min(1.0, (global::WRAP_S - reg.stunned) / 0.45);
        let down = floor_of(boss) - boss.size[1] * 0.5;
        let y = reg.fall_from[1] + (max(down, reg.fall_from[1]) - reg.fall_from[1]) * fell * fell;
        if reg.stunned > 0.0 {
            requests.push(request("conducted_pose", #{ pose: #{ position: [reg.fall_from[0], y], velocity: [0.0, 0.0] } }));
            // His fall is the first of his death row: over in a second, and up
            // again in the last half second.
            let age = global::WRAP_S - reg.stunned;
            requests.push(beats::pose("death", 0.8 * min(1.0, min(age / 1.0, reg.stunned / 0.5))));
            // Said from the floor: in the air it would be over his face.
            if age >= 1.0 && age - this.dt < 1.0 {
                requests.push(request("speech_bubble", #{ at: [boss.position[0], floor_of(boss) - boss.size[1] - 110.0],
                                                          text: "...and carry the one." }));
            }
        } else {
            requests.push(request("conducted_pose", #{}));
            requests.push(beats::pose("", 0.0));
        }
        reg.pinned = reg.stunned > 0.0;
    } else {
        let room = if boss.room != () { boss.room } else { [1280.0, 640.0] };
        let aim = if boss.target_body != () { boss.target_body.position } else if boss.target != () { boss.target }
                  else { [boss.position[0] + boss.facing * 200.0, boss.position[1] + 100.0] };
        let stoops = beat.key == "ov_claws" || beat.key == "ov_burst";
        if frame.started {
            reg.aim = aim;
            reg.stoop_from = boss.position;
            reg.stoop_to = stoop_end(boss, beat.key, aim, room);
        }
        if stoops && (beat.stage == "warning" || beat.stage == "strike") {
            let at = if beat.stage == "warning" { stooped(reg.stoop_from, reg.stoop_to, frame.progress) } else { reg.stoop_to };
            requests.push(request("conducted_pose", #{ pose: #{ position: at, velocity: [0.0, 0.0] } }));
        }
        let color = heat(reg.count);
        let shots = [];
        let strikes = beat.stage == "strike" && frame.entered;
        switch beat.key {
            // Claws, both sides at once.
            "ov_claws" => {
                if beat.stage == "warning" {
                    for (box, i) in claws(boss, reg.stoop_to, reg.count) { requests.push(beats::show_box(i, box, frame.progress, false, color)); }
                } else if beat.stage == "strike" {
                    for (box, i) in claws(boss, reg.stoop_to, reg.count) {
                        requests.push(beats::show_box(i, box, 1.0, true, color));
                        requests.push(beats::strike_box(i, box, beat.generation, 2, 1.1));
                        if strikes { requests.push(request("effect", #{ at: box.center, fx: "air_slice", scale: 2.6, angle: if i == 0 { 3.1416 } else { 0.0 } })); }
                    }
                }
            }
            // A burst all round him, as wide as the register is full.
            "ov_burst" => {
                let radius = 120.0 + 0.32 * reg.count.to_float();
                if beat.stage == "warning" || beat.stage == "strike" {
                    requests.push(request("attack_mark", #{ slot: 0, center: reg.stoop_to, half_extent: [radius, radius],
                        progress: if beat.stage == "warning" { frame.progress } else { 0.0 }, active: beat.stage == "strike",
                        shape: "round", color: [color[0], color[1], color[2], if beat.stage == "strike" { 3.0 } else { 1.3 }] }));
                }
                // The box is inside the ring, so its corners never hit out of it.
                if beat.stage == "strike" {
                    let box = #{ center: reg.stoop_to, half: [radius * 0.72, radius * 0.72] };
                    requests.push(beats::strike_box(0, box, beat.generation, 2, 1.3));
                }
            }
            // A fan at where you stood when it began.
            "ov_shift" => {
                if beat.stage == "warning" {
                    requests.push(request("attack_mark", #{ slot: 0, center: reg.aim, half_extent: [34.0, 34.0],
                        progress: frame.progress, active: false, shape: "round", color: color }));
                }
                if strikes {
                    // An odd number: the middle shot is for you, so you must move.
                    let n = many(reg.count, 1, 104) * 2 + 1;
                    let middle = toward(boss.position, reg.aim);
                    for i in 0..n {
                        let by = (i.to_float() - (n - 1).to_float() * 0.5) * 0.2;
                        shots.push([boss.position, turned(middle, by), 330.0]);
                    }
                }
            }
            // Values fall across the whole room, but for a lane beside you:
            // the light on the floor stops where it is.
            "ov_flood" => {
                let gap = 84.0;
                let n = (room[0] / 72.0).to_int();
                let beside = if reg.aim[0] < room[0] * 0.5 { 180.0 } else { -180.0 };
                let lane = max(gap + 40.0, min(room[0] - gap - 40.0, reg.aim[0] + beside));
                if beat.stage == "warning" {
                    let floor = floor_of(boss);
                    let spans = [[32.0, lane - gap], [lane + gap, room[0] - 32.0]];
                    for (span, i) in spans {
                        if span[1] - span[0] > 20.0 {
                            requests.push(beats::show_box(i, beats::box_between(span[0], floor - 60.0, span[1], floor), frame.progress, false, color));
                        }
                    }
                }
                if strikes {
                    for i in 0..n {
                        let x = 36.0 + 72.0 * i.to_float();
                        if (x - lane).abs() > gap { shots.push([[x, 48.0], [0.0, 1.0], 250.0 + 60.0 * beats::vary(beat.generation, i)]); }
                    }
                }
            }
            _ => {}
        }
        for s in shots {
            requests.push(shot(s[0], s[1], s[2]));
            if reg.wraps > 0 && beat.key == "ov_shift" && reg.carried.len() < 12 {
                let again = carry(s[0], s[1], s[2], room);
                if again != () { reg.carried.push(again); }
            }
        }
        if strikes && beat.key != "" {
            requests.push(request("sound", #{ cue: if shots.len() > 0 { "projectile.energy_orb.charge" } else { "enemy.decomposing_specter.swing" } }));
        }
        let row = switch beat.key { "ov_claws" => "side_sweep", _ => "spike_halo" };
        let long = if row == "side_sweep" { 0.5 } else { 0.73 };
        if beat.stage == "warning" {
            requests.push(beats::pose(row, long * 0.45 * frame.progress));
            reg.pinned = true;
        } else if beat.stage == "strike" {
            // The rest of the halo row draws a ring of spikes round him, which
            // is true of the burst only.
            let through = if row == "spike_halo" && beat.key != "ov_burst" { 0.0 } else { 0.54 * frame.progress };
            requests.push(beats::pose(row, long * (0.45 + through)));
            reg.pinned = true;
        } else if reg.pinned {
            requests.push(request("conducted_pose", #{}));
            requests.push(beats::pose("", 0.0));
            reg.pinned = false;
        }
    }

    // Shots come in again at the side across from where they left.
    let waiting = [];
    for one in reg.carried {
        one.wait -= this.dt;
        if one.wait > 0.0 {
            // The place it will come in at is lit first.
            if one.wait < 0.5 {
                requests.push(request("attack_mark", #{ slot: 20 + waiting.len(), center: one.at, half_extent: [40.0, 40.0],
                    progress: 1.0 - one.wait / 0.5, active: false, shape: "round", color: [1.0, 0.3, 0.9, 2.2] }));
            }
            waiting.push(one);
        } else {
            requests.push(shot(one.at, one.dir, one.speed));
        }
    }
    reg.carried = waiting;

    if fights {
        let shown = min(255, reg.count);
        let blink = (reg.stunned > 0.0 || shown > 224) && (reg.clock * 6.0) % 1.0 < 0.35;
        if boss.room != () { requests += cells(shown, boss.room, heat(shown)); }
        // Under his hem, clear of the wall's cells; over him when he is low.
        let y = boss.position[1] + boss.size[1] * 0.5 + 62.0;
        if y > floor_of(boss) - 40.0 { y = boss.position[1] - boss.size[1] * 0.5 - 62.0; }
        if !blink { requests += digits(shown, [boss.position[0], y], heat(shown)); }
    }
    this.state.beat = beat;
    this.state.register = reg;
    this.requests = requests;
}
