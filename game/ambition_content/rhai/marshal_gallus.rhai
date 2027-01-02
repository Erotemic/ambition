import "ambition/boss_beats.rhai" as beats;

// Marshal Gallus's moves (`docs/planning/game/leadensaddle.md`): each is a
// `Special` of his pattern (`boss_profiles.ron`, "marshal_gallus"). The
// pattern says which move and when; this script says what each one throws.
// The spur kick is the body's own `side_sweep` strike, not a move here.
//
// The corral's floor is 64 over the room's bottom; its loading docks stand
// 224 wide at each side, so the tumbleweeds start at the docks' inner faces.
// Room-local coordinates, +Y down.
const FLOOR_INSET = 64.0;
const DOCK_W = 240.0;

// The quickdraw: three shots, each aimed where you are as it leaves.
const DRAW_SHOTS = 3;
const DRAW_INTERVAL_S = 0.14;
const SHOT_SPEED = 640.0;
// The gun's muzzle, from his body's centre, before facing.
const MUZZLE = [70.0, -18.0];
// Rocq stands on a car's roof. A target under it is safe from an aimed shot,
// so he marks three places as the warning starts and shoots down through the
// planks: where the target is, and one on each side. The gaps between them are
// wider than a robot.
const ROOF_DEEP = 20.0;
// The inside of his car, from end to end. It is at the same place in the
// freight's tail and in the Hall (`make_specs.py`, `tail_cars`).
const CAR = [1088.0, 1568.0];
const PLANK_SPREAD = 72.0;
const PLANK_ORDER = [0.0, -1.0, 1.0];

// The dynamite: three sticks lobbed to land round you, each a blast.
const STICKS = 3;
const STICK_INTERVAL_S = 0.18;
const STICK_FLIGHT_S = 0.95;
const STICK_GRAVITY = 900.0;
const STICK_SPREAD = 96.0;

// The tumbleweeds his whistle drives in from both docks, a pair each wave.
const WEED_INTERVAL_S = 1.05;
const WEED_SPEED = 360.0;
const WEED_GRAVITY = 1100.0;

// The whistle: rings of sound along the floor, both ways.
const RING_SPEED = 430.0;

// High noon: he marks where you stand as the warning starts, and fires down
// that line when it ends.
const NOON_SHOTS = 6;
const NOON_INTERVAL_S = 0.05;
const NOON_SPEED = 1500.0;

const WARN_INTERVAL_S = 0.25;

// The light of his marks: a lamp's gold, brighter than the yard's dust.
const LAMP = [1.0, 0.62, 0.1, 1.6];
// The lasso's loop: a thin ring in daylight, so it is much stronger.
const ROPE = [1.0, 0.8, 0.4, 3.0];

fn declare() {
    #{ provider: "ambition", key: "marshal_gallus",
       schemas: [
           #{ key: "marshal_gallus.draw", fields: [
               #{ tag: 1, name: "cooldown_s", kind: "f32" },
               #{ tag: 2, name: "shots", kind: "u32" },
               #{ tag: 3, name: "under", kind: "bool" },
               #{ tag: 4, name: "mark_x", kind: "f32" },
               #{ tag: 5, name: "mark_y", kind: "f32" },
           ] },
           #{ key: "marshal_gallus.sticks", fields: [
               #{ tag: 1, name: "cooldown_s", kind: "f32" },
               #{ tag: 2, name: "thrown", kind: "u32" },
           ] },
           #{ key: "marshal_gallus.weeds", fields: [
               #{ tag: 1, name: "cooldown_s", kind: "f32" },
               #{ tag: 2, name: "waves", kind: "u32" },
           ] },
           #{ key: "marshal_gallus.whistle", fields: [
               #{ tag: 1, name: "blown", kind: "bool" },
               #{ tag: 2, name: "cooldown_s", kind: "f32" },
           ] },
           #{ key: "marshal_gallus.rope", fields: [
               #{ tag: 1, name: "thrown", kind: "bool" },
               #{ tag: 2, name: "cooldown_s", kind: "f32" },
           ] },
           beats::schema("marshal_gallus.beat"),
           #{ key: "marshal_gallus.rows", fields: [
               #{ tag: 1, name: "pinned", kind: "bool" },
               #{ tag: 2, name: "change_s", kind: "f32" },
           ] },
           #{ key: "marshal_gallus.haul", fields: [
               #{ tag: 1, name: "pulled", kind: "bool" },
           ] },
           #{ key: "marshal_gallus.noon", fields: [
               #{ tag: 1, name: "marked", kind: "bool" },
               #{ tag: 2, name: "mark_x", kind: "f32" },
               #{ tag: 3, name: "mark_y", kind: "f32" },
               #{ tag: 4, name: "cooldown_s", kind: "f32" },
               #{ tag: 5, name: "shots", kind: "u32" },
           ] },
       ],
       entries: [
           #{ key: "marshal_rows", phase: "boss_conduct",
              trigger: #{ port: "boss_conduct", selector: "marshal_gallus" },
              writes: ["marshal_gallus.beat", "marshal_gallus.rows"], requests: ["drawn_row"], limit: 1 },
           #{ key: "rocq_rows", phase: "boss_conduct",
              trigger: #{ port: "boss_conduct", selector: "rocq" },
              writes: ["marshal_gallus.beat", "marshal_gallus.rows"], requests: ["drawn_row"], limit: 1 },
           #{ key: "quickdraw", phase: "technique_execution",
              trigger: #{ port: "boss_special", selector: "gallus_quickdraw" },
              writes: ["marshal_gallus.draw"], requests: ["attack_mark", "projectile", "effect", "sound"], limit: 8, idle: "reset" },
           #{ key: "dynamite", phase: "technique_execution",
              trigger: #{ port: "boss_special", selector: "gallus_dynamite" },
              writes: ["marshal_gallus.sticks"], requests: ["attack_mark", "projectile", "effect", "sound"], limit: 12, idle: "reset" },
           #{ key: "tumbleweeds", phase: "technique_execution",
              trigger: #{ port: "boss_special", selector: "gallus_tumbleweeds" },
              writes: ["marshal_gallus.weeds"], requests: ["attack_mark", "projectile", "effect", "sound"], limit: 12, idle: "reset" },
           #{ key: "whistle", phase: "technique_execution",
              trigger: #{ port: "boss_special", selector: "gallus_whistle" },
              writes: ["marshal_gallus.whistle"], requests: ["projectile", "effect", "sound"], limit: 8, idle: "reset" },
           #{ key: "lasso", phase: "technique_execution",
              trigger: #{ port: "boss_special", selector: "gallus_lasso" },
              writes: ["marshal_gallus.rope"], requests: ["attack_mark", "spawn_module_entity", "effect", "sound"], limit: 10, idle: "reset" },
           #{ key: "haul", phase: "module_entity_tick",
              trigger: #{ port: "module_entity_tick", selector: "marshal_gallus.lasso_loop" },
              writes: ["marshal_gallus.haul"], requests: ["launch", "effect", "end_module_entity"], limit: 6 },
           #{ key: "high_noon", phase: "technique_execution",
              trigger: #{ port: "boss_special", selector: "gallus_high_noon" },
              writes: ["marshal_gallus.noon"], requests: ["attack_mark", "projectile", "effect", "sound"], limit: 14, idle: "reset" },
       ],
    }
}

// The row that draws each move, and the seconds in it where the move lands and
// where it is over. The warning plays the row up to the first; the strike plays
// the rest, so a shot, a kick or a throw is drawn when it can hurt.
fn row_of(key) {
    switch key {
        "side_sweep" => ["spur_kick", 0.325, 0.64],
        "gallus_quickdraw" => ["quickdraw", 0.49, 0.83],
        "gallus_lasso" => ["lasso", 0.60, 1.04],
        "gallus_dynamite" => ["dynamite", 0.525, 0.89],
        "gallus_whistle" => ["whistle", 0.45, 0.89],
        "gallus_high_noon" => ["high_noon", 0.42, 1.11],
        _ => (),
    }
}

fn marshal_rows() { this.draw_moves(); }

fn rocq_rows() { this.draw_moves(); }

fn draw_moves() {
    let boss = this.trigger;
    let frame = beats::advance(this.state.beat, boss, this.dt);
    let beat = frame.beat;
    let rows = this.state.rows;
    let row = row_of(beat.key);
    let name = "";
    let at = 0.0;
    if boss.alive && boss.awake && boss.between_phases {
        name = "enrage";
        at = rows.change_s;
        rows.change_s += this.dt;
    } else {
        rows.change_s = 0.0;
        let warns = beat.stage == "warning";
        if warns || beat.stage == "strike" {
            if beat.key == "gallus_tumbleweeds" {
                // He whistles for as long as they come.
                name = "call";
                at = beat.age % 0.64;
            } else if row != () {
                name = row[0];
                at = if warns { frame.progress * (row[1] - 0.01) } else { row[1] + frame.progress * (row[2] - row[1]) };
                // The loop turns over his head at its own speed until he throws it.
                if warns && beat.key == "gallus_lasso" { at = beat.age % row[1]; }
                if !warns && beat.key == "gallus_dynamite" { at = throw_at(beat.age); }
            }
        } else if beat.stage == "recovery" && beat.key == "gallus_high_noon" && beat.age < 0.9 {
            // His gun is empty: the time to go in.
            name = "reload";
            at = beat.age;
        }
    }
    if name != "" || rows.pinned { this.requests.push(beats::pose(name, at)); }
    rows.pinned = name != "";
    this.state.beat = beat;
    this.state.rows = rows;
}

// One throw for each stick: it leaves his hand, and the arm comes back with
// the next one.
fn throw_at(age) {
    let n = floor(age / global::STICK_INTERVAL_S);
    let since = age - n * global::STICK_INTERVAL_S;
    if n >= (global::STICKS - 1).to_float() { 0.525 + age - (global::STICKS - 1).to_float() * global::STICK_INTERVAL_S }
    else if since < 0.10 { 0.525 + since }
    else { 0.38 + (since - 0.10) * 1.7 }
}

fn floor_y(caster) {
    caster.room_size[1] - global::FLOOR_INSET
}

fn muzzle(caster) {
    [caster.position[0] + global::MUZZLE[0] * caster.facing, caster.position[1] + global::MUZZLE[1]]
}

// Light where a move will hit, `half` either way of `center`.
fn mark(slot, center, half, progress, shape, angle, hold_s) {
    request("attack_mark", #{
        slot: slot, center: center, half_extent: half, progress: progress, active: false,
        shape: shape, angle: angle, color: if shape == "round" { global::ROPE } else { global::LAMP }, hold_s: hold_s,
    })
}

// Where stick `n` lands: they stand `STICK_SPREAD` apart about the target.
fn stick_goal(caster, n) {
    let x = caster.target[0] + (n.to_float() - 1.0) * global::STICK_SPREAD;
    max(global::DOCK_W, min(caster.room_size[0] - global::DOCK_W, x))
}

fn aim(from, to) {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    if dx == 0.0 && dy == 0.0 { [1.0, 0.0] } else { [dx, dy] }
}

// Where shot `n` comes through the roof. At an end of the car, the place that
// would be outside is on the other side, past the two that are inside.
fn plank_x(at, n) {
    let side = global::PLANK_ORDER[n];
    let x = at + side * global::PLANK_SPREAD;
    if x < global::CAR[0] + 16.0 || x > global::CAR[1] - 16.0 { at - 2.0 * side * global::PLANK_SPREAD } else { x }
}

fn quickdraw() {
    let caster = this.trigger;
    if !caster.alive || type_of(caster.room_size) == "()" { return; }
    let draw = this.state.draw;
    draw.cooldown_s = max(0.0, draw.cooldown_s - this.dt);
    let gun = muzzle(caster);
    let roof = caster.body_center[1] + caster.body_half_size[1] + global::ROOF_DEEP;
    if caster.telegraphing && caster.telegraph_progress < 0.2 && !draw.under && type_of(caster.target) != "()"
        && caster.target[1] > roof && caster.target[0] > global::CAR[0] && caster.target[0] < global::CAR[1] {
        draw.under = true;
        draw.mark_x = caster.target[0];
        draw.mark_y = caster.target[1];
    }
    if caster.telegraphing && draw.under {
        let floor = draw.mark_y + 24.0;
        for n in 0..global::DRAW_SHOTS {
            this.requests.push(mark(n, [plank_x(draw.mark_x, n), (roof + floor) * 0.5], [(floor - roof) * 0.5, 9.0],
                                    caster.telegraph_progress, "band", 1.5708, 0.0));
        }
    }
    if caster.telegraphing && draw.cooldown_s <= 0.0 {
        this.requests.push(request("effect", #{ at: gun, fx: "alert_ping", scale: 0.9 }));
        draw.cooldown_s = global::WARN_INTERVAL_S;
    }
    if caster.pressed && draw.under {
        if draw.shots == 0 { draw.cooldown_s = 0.0; }
        if draw.cooldown_s <= 0.0 && draw.shots < global::DRAW_SHOTS {
            let hole = [plank_x(draw.mark_x, draw.shots), roof];
            this.requests.push(request("projectile", #{
                origin: hole, dir: [0.0, 1.0], speed: global::SHOT_SPEED,
                damage: 1, max_lifetime: 0.6, half_extent: [8.0, 4.0], visual_id: "marshal_round",
            }));
            this.requests.push(request("effect", #{ at: hole, fx: "alert_ping", scale: 0.7 }));
            this.requests.push(request("sound", #{ cue: "enemy.pirate.pistol_shoot", at: hole }));
            draw.shots += 1;
            draw.cooldown_s = global::DRAW_INTERVAL_S;
        }
        this.state.draw = draw;
        return;
    }
    if caster.pressed && type_of(caster.target) != "()" {
        if draw.shots == 0 { draw.cooldown_s = 0.0; }
        if draw.cooldown_s <= 0.0 && draw.shots < global::DRAW_SHOTS {
            this.requests.push(request("projectile", #{
                origin: gun, dir: aim(gun, caster.target), speed: global::SHOT_SPEED,
                damage: 1, max_lifetime: 1.6, half_extent: [8.0, 4.0], visual_id: "marshal_round",
            }));
            this.requests.push(request("sound", #{ cue: "enemy.pirate.pistol_shoot", at: gun }));
            draw.shots += 1;
            draw.cooldown_s = global::DRAW_INTERVAL_S;
        }
    }
    this.state.draw = draw;
}

fn dynamite() {
    let caster = this.trigger;
    if !caster.alive || type_of(caster.room_size) == "()" || type_of(caster.target) == "()" { return; }
    let sticks = this.state.sticks;
    sticks.cooldown_s = max(0.0, sticks.cooldown_s - this.dt);
    let floor = floor_y(caster);
    if caster.telegraphing {
        for n in 0..global::STICKS {
            this.requests.push(mark(n, [stick_goal(caster, n), floor - 22.0], [38.0, 22.0], caster.telegraph_progress * 0.5, "ground", 0.0, 0.0));
        }
    }
    if caster.pressed {
        if sticks.thrown == 0 { sticks.cooldown_s = 0.0; }
        if sticks.cooldown_s <= 0.0 && sticks.thrown < global::STICKS {
            // Thrown to land at `goal` after the flight time: v = d/T - g T / 2.
            let from = [caster.position[0], caster.position[1] - 40.0];
            let goal_x = stick_goal(caster, sticks.thrown);
            let t = global::STICK_FLIGHT_S;
            let vx = (goal_x - from[0]) / t;
            let vy = (floor - 8.0 - from[1]) / t - 0.5 * global::STICK_GRAVITY * t;
            let speed = sqrt(vx * vx + vy * vy);
            this.requests.push(request("projectile", #{
                origin: from, dir: [vx, vy], speed: speed, gravity: global::STICK_GRAVITY,
                damage: 2, max_lifetime: t + 0.6, half_extent: [10.0, 10.0],
                splash_half_extent: 52.0, visual_id: "gallus_dynamite",
            }));
            // The place stays lit until the stick is there.
            this.requests.push(mark(sticks.thrown, [goal_x, floor - 26.0], [48.0, 26.0], 0.9, "ground", 0.0, t));
            sticks.thrown += 1;
            sticks.cooldown_s = global::STICK_INTERVAL_S;
        }
    }
    this.state.sticks = sticks;
}

fn tumbleweeds() {
    let caster = this.trigger;
    if !caster.alive || type_of(caster.room_size) == "()" { return; }
    let weeds = this.state.weeds;
    weeds.cooldown_s = max(0.0, weeds.cooldown_s - this.dt);
    let width = caster.room_size[0];
    let floor = floor_y(caster);
    let starts = [[global::DOCK_W + 24.0, 1.0], [width - global::DOCK_W - 24.0, -1.0]];
    if caster.telegraphing {
        for (s, i) in starts {
            this.requests.push(mark(i, [s[0] + s[1] * 26.0, floor - 30.0], [50.0, 30.0], caster.telegraph_progress, "ground", 0.0, 0.0));
        }
    }
    if caster.telegraphing && weeds.cooldown_s <= 0.0 {
        for s in starts {
            this.requests.push(request("effect", #{ at: [s[0], floor - 24.0], fx: "wind_curl", scale: 1.2 }));
        }
        weeds.cooldown_s = global::WARN_INTERVAL_S * 2.0;
    }
    if caster.pressed {
        if weeds.waves == 0 { weeds.cooldown_s = 0.0; }
        if weeds.cooldown_s <= 0.0 {
            for s in starts {
                this.requests.push(request("projectile", #{
                    origin: [s[0], floor - 26.0], dir: [s[1], -0.45], speed: global::WEED_SPEED,
                    gravity: global::WEED_GRAVITY, bounces: 12, damage: 1, max_lifetime: 3.4,
                    half_extent: [18.0, 18.0], visual_id: "gallus_tumbleweed",
                }));
                this.requests.push(request("effect", #{ at: [s[0], floor - 20.0], fx: "leaf_swirl", scale: 1.0 }));
            }
            weeds.waves += 1;
            weeds.cooldown_s = global::WEED_INTERVAL_S;
        }
    }
    this.state.weeds = weeds;
}

fn whistle() {
    let caster = this.trigger;
    if !caster.alive || type_of(caster.room_size) == "()" { return; }
    let blow = this.state.whistle;
    blow.cooldown_s = max(0.0, blow.cooldown_s - this.dt);
    let floor = floor_y(caster);
    let chest = [caster.position[0] + 20.0 * caster.facing, caster.position[1] - 50.0];
    if caster.telegraphing && blow.cooldown_s <= 0.0 {
        this.requests.push(request("effect", #{ at: chest, fx: "wind_curl", scale: 0.8 }));
        blow.cooldown_s = global::WARN_INTERVAL_S;
    }
    if caster.pressed && !blow.blown {
        for side in [-1.0, 1.0] {
            this.requests.push(request("projectile", #{
                origin: [caster.position[0] + side * 50.0, floor - 16.0], dir: [side, 0.0], speed: global::RING_SPEED,
                damage: 1, max_lifetime: 2.0, half_extent: [14.0, 16.0], visual_id: "sound_ring",
            }));
        }
        this.requests.push(request("effect", #{ at: chest, fx: "phase_ripple", scale: 1.6 }));
        this.requests.push(request("sound", #{ cue: "enemy.chicken.notice", at: chest }));
        blow.blown = true;
    }
    this.state.whistle = blow;
}

fn lasso() {
    let caster = this.trigger;
    if !caster.alive || type_of(caster.room_size) == "()" || type_of(caster.target) == "()" { return; }
    let rope = this.state.rope;
    rope.cooldown_s = max(0.0, rope.cooldown_s - this.dt);
    if caster.telegraphing {
        // The loop lies round your feet, on the floor.
        this.requests.push(mark(0, [caster.target[0], caster.target[1] + 4.0], [44.0, 20.0], caster.telegraph_progress, "round", 0.0, 0.0));
    }
    if caster.pressed && !rope.thrown {
        // The loop drops where you are; whoever is in it is hauled to him.
        this.requests.push(request("spawn_module_entity", #{
            kind: "marshal_gallus.lasso_loop", at: caster.target, lifetime_s: 0.3,
            half_extents: [44.0, 40.0], params: #{ pull_x: caster.position[0] },
        }));
        this.requests.push(request("effect", #{ at: caster.target, fx: "wind_curl", scale: 1.4 }));
        this.requests.push(request("sound", #{ cue: "boss.trex.tail_whip", at: caster.target }));
        rope.thrown = true;
    }
    this.state.rope = rope;
}

fn haul() {
    let lasso = this.state.haul;
    let pull_x = this.trigger.params.pull_x;
    let touchers = this.trigger.touchers;
    let holds = false;
    for i in 0..touchers.len() {
        let body = touchers[i];
        let dx = pull_x - body.position[0];
        // The one who threw it, when the loop drops at his feet.
        if abs(dx) < 60.0 { continue; }
        // Up off the feet, then along: the rope pulls until the body is out of
        // the loop. A short throw from near, a long one from across the yard.
        let speed = max(-760.0, min(760.0, dx * 2.4));
        let lift = if lasso.pulled { body.velocity[1] } else { -300.0 };
        this.requests.push(request("launch", #{ who: #{ id: body.id }, flinchless: true, velocity: [speed, lift] }));
        if !lasso.pulled {
            this.requests.push(request("effect", #{ at: body.position, fx: "dash_streak", scale: 1.0 }));
        }
        holds = true;
    }
    if lasso.pulled && !holds { this.requests.push(request("end_module_entity", #{})); }
    if holds { lasso.pulled = true; }
    this.state.haul = lasso;
}

fn high_noon() {
    let caster = this.trigger;
    if !caster.alive || type_of(caster.room_size) == "()" { return; }
    let noon = this.state.noon;
    noon.cooldown_s = max(0.0, noon.cooldown_s - this.dt);
    if caster.telegraphing {
        if !noon.marked && type_of(caster.target) != "()" {
            noon.marked = true;
            noon.mark_x = caster.target[0];
            noon.mark_y = caster.target[1];
            this.requests.push(request("sound", #{ cue: "enemy.chicken.tell", at: caster.target }));
        }
        if noon.marked {
            // The line he fires down, on past the mark.
            let gun = muzzle(caster);
            let way = aim(gun, [noon.mark_x, noon.mark_y]);
            let long = 1.4 * sqrt(way[0] * way[0] + way[1] * way[1]);
            this.requests.push(mark(0, [gun[0] + way[0] * 0.7, gun[1] + way[1] * 0.7], [long * 0.5, 9.0],
                                    caster.telegraph_progress, "band", atan(way[1], way[0]), 0.0));
        }
        if noon.marked && noon.cooldown_s <= 0.0 {
            this.requests.push(request("effect", #{ at: [noon.mark_x, noon.mark_y], fx: "alert_ping", scale: 1.4 }));
            noon.cooldown_s = global::WARN_INTERVAL_S * 0.8;
        }
    }
    if caster.pressed && noon.marked {
        if noon.shots == 0 { noon.cooldown_s = 0.0; }
        if noon.cooldown_s <= 0.0 && noon.shots < global::NOON_SHOTS {
            let gun = muzzle(caster);
            this.requests.push(request("projectile", #{
                origin: gun, dir: aim(gun, [noon.mark_x, noon.mark_y]), speed: global::NOON_SPEED,
                damage: 2, max_lifetime: 1.2, half_extent: [10.0, 5.0], visual_id: "marshal_round",
            }));
            if noon.shots % 2 == 0 {
                this.requests.push(request("sound", #{ cue: "enemy.pirate.pistol_shoot", at: gun }));
            }
            noon.shots += 1;
            noon.cooldown_s = global::NOON_INTERVAL_S;
        }
    }
    this.state.noon = noon;
}
