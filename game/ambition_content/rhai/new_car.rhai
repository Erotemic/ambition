// A NEW CAR! (`docs/planning/game/bosses.md`): the conductor of the game
// show's prize car. The boss pattern says which move and when; this script
// drives the car (`boss_drive`, the body step moves it, so it goes through its
// portals), holds its hit boxes and its guard, and draws its rows.
//
// The car has no gravity of its own (a boss is a free mover): the script adds
// it, so a jump is an arc. On the floor it rides a few pixels over the floor,
// so its feet do not catch on the face where a portal end meets the floor.
//
// It never drives into a wall (Jon, 2026-12-01): where a drive, a slide or a
// jump would reach one, a pair of portals opens there, and it comes out of the
// other wall going the same way. A charge brakes once it is past the
// contestant, and turns and comes back while its strike lasts.
//
// From phase 2 a wall portal also leads up and down (Jon, 2026-12-01). The
// leap: into the wall, up out of the floor under the contestant. The dive:
// into the wall, down out of the ceiling over the contestant; a portal opens
// in the floor under it to catch it, and its other end in the far wall puts
// it back on the floor, level, going the way it went in. The portal turns
// the car; the script turns its velocity with it.
import "ambition/boss_beats.rhai" as beats;

fn g_() { 1600.0 }            // gravity, units/s/s
fn hover_() { 3.0 }           // ride height over the floor
fn accel_() { 2600.0 }        // to full speed in about 0.3 s
fn brake_() { 1900.0 }        // braking deceleration
fn spin_decel_() { 1300.0 }   // the slide of a spin-out
fn wall_gap_() { 14.0 }       // where a brake stops it before a wall
fn turn_s_() { 0.52 }         // the turn round (13 frames x 40 ms)
fn spin_s_() { 0.85 }         // a spin-out after a landing
fn coil_s_() { 0.45 }         // the spring tell
fn pop_vy_() { -720.0 }       // the spring jump
fn half_end_() { 60.0 }       // half the length of a portal end
fn damage_() { 3 }
fn portal_slot_() { 0 }
fn linger_() { 4.0 }          // the pair stays open after the car, for anyone
fn overrun_() { 140.0 }       // how far past the contestant a charge brakes
fn look_s_() { 0.45 }         // how far ahead (s) a wall pair opens
fn rerev_s_() { 0.35 }        // the rev before a charge comes back
fn wraps_() { 2 }             // wall passes in one charge, before it brakes
fn through_() { 240.0 }       // the least speed it goes through a pair at
fn catch_slot_() { 1 }
fn catch_half_() { 135.0 }    // the catch fits the car lying flat (243 long)
fn ceiling_() { 560.0 }       // how far over the floor the dive comes out
fn edge_() { 300.0 }          // a leap or a dive comes out this far from a wall
fn hop_s_() { 0.3 }           // the dive's hop, this long before its wall end
fn hop_vy_() { -600.0 }

fn declare() {
    #{
        provider: "ambition", key: "new_car",
        schemas: [
            beats::schema("new_car.beat"),
            #{ key: "new_car.drive", fields: [
                #{ tag: 1, name: "mode", kind: "text 12", initial: "park" },
                #{ tag: 2, name: "t", kind: "f32" },
                #{ tag: 3, name: "dir", kind: "f32" },
                #{ tag: 4, name: "vel", kind: "vec2" },
                #{ tag: 5, name: "key", kind: "text 32" },
                #{ tag: 6, name: "sprung", kind: "bool" },
                #{ tag: 7, name: "exit_y", kind: "f32" },
                #{ tag: 8, name: "portal", kind: "bool" },
                #{ tag: 9, name: "passed", kind: "bool" },
                #{ tag: 10, name: "gen", kind: "u32" },
                #{ tag: 11, name: "intro", kind: "f32" },
                #{ tag: 12, name: "health", kind: "f32" },
                #{ tag: 13, name: "max", kind: "f32" },
                #{ tag: 14, name: "hit_t", kind: "f32" },
                #{ tag: 15, name: "dead_t", kind: "f32" },
                #{ tag: 16, name: "entry_x", kind: "f32" },
                #{ tag: 17, name: "exit_x", kind: "f32" },
                #{ tag: 18, name: "beat_t", kind: "f32" },
                #{ tag: 19, name: "puff_t", kind: "f32" },
                #{ tag: 20, name: "between", kind: "bool" },
                #{ tag: 21, name: "last_x", kind: "f32" },
                #{ tag: 22, name: "high", kind: "bool" },
                #{ tag: 23, name: "rebound", kind: "bool" },
                #{ tag: 24, name: "glow_t", kind: "f32" },
                #{ tag: 25, name: "pulse_t", kind: "f32" },
                #{ tag: 26, name: "struck", kind: "bool" },
                // When the reveal's brake began (its seconds on `intro`).
                #{ tag: 27, name: "brake_at", kind: "f32" },
                // Seconds the pair stays open after the car is out of it.
                #{ tag: 28, name: "linger", kind: "f32" },
                // The height of the way in.
                #{ tag: 29, name: "entry_y", kind: "f32" },
                // Walls passed in this charge.
                #{ tag: 30, name: "wraps", kind: "u32" },
                // The open pair is a wall's, not the portal jump's.
                #{ tag: 31, name: "wall", kind: "bool" },
                // The contestant was in front of this charge.
                #{ tag: 32, name: "seen", kind: "bool" },
                // The way out of the open pair (slot 0): 0 a wall's or the
                // portal jump's, 1 down out of the ceiling, 2 up out of the
                // floor.
                #{ tag: 33, name: "shape", kind: "u32" },
                // The catch of a dive (slot 1): open, and the car through it.
                #{ tag: 34, name: "net", kind: "bool" },
                #{ tag: 35, name: "caught", kind: "bool" },
                // Its end in the floor and its end in the far wall.
                #{ tag: 36, name: "catch_x", kind: "f32" },
                #{ tag: 37, name: "catch_y", kind: "f32" },
                #{ tag: 38, name: "out_x", kind: "f32" },
                #{ tag: 39, name: "out_y", kind: "f32" },
                #{ tag: 40, name: "catch_linger", kind: "f32" },
                #{ tag: 41, name: "last_y", kind: "f32" },
            ] },
        ],
        entries: [#{
            key: "perform", phase: "boss_conduct",
            trigger: #{ port: "boss_conduct", selector: "new_car" },
            writes: ["new_car.beat", "new_car.drive"],
            requests: ["boss_drive", "boss_guard", "drawn_row", "held_damage_box", "attack_mark",
                       "held_portal_pair", "sound", "effect", "burst", "camera_shake",
                       "caption", "conducted_pose"],
            limit: 24,
        }],
    }
}

fn sgn(x) { if x < 0.0 { -1.0 } else { 1.0 } }

fn approach(v, target, step) {
    if v < target { min(target, v + step) } else { max(target, v - step) }
}

// The speed of a charge in each phase.
// The way a charge goes: at the target, unless the run that way is too short
// to drive (a contestant thrown behind it, against the wall). Then across the
// room, the long way: a car cannot charge a wall it is touching.
fn charge_dir(x, half, hall, target_x, facing) {
    let at = if abs(target_x - x) < half * 0.5 { facing } else { sgn(target_x - x) };
    let room_right = hall.right - (x + half);
    let room_left = (x - half) - hall.left;
    let room = if at > 0.0 { room_right } else { room_left };
    if room >= 360.0 { at } else if room_right >= room_left { 1.0 } else { -1.0 }
}

fn top_speed(boss) {
    if boss.enraged { 920.0 } else if boss.health < 0.66 * 24.0 { 860.0 } else { 780.0 }
}

// The damage suffix of the sheet's boss rows.
fn wear(car, boss) {
    let max = if car.max > 0.0 { car.max } else { boss.health };
    let frac = if max > 0.0 { boss.health / max } else { 1.0 };
    if frac < 0.30 { "_critical" } else if frac < 0.66 { "_damaged" } else { "" }
}

fn row(name, suffix, elapsed, looping) {
    let names = if suffix == "" { [name] } else { [name + suffix, name] };
    request("drawn_row", #{ on: "body", names: names, elapsed: elapsed, looping: looping })
}

fn sound(cue, at) { request("sound", #{ cue: cue, at: at }) }

fn puff(fx, at, scale) { request("effect", #{ fx: fx, at: at, scale: scale }) }

fn body_box(car, x, y, w, h, gen) {
    request("held_damage_box", #{
        slot: 0, generation: gen, center: [x, y], half_extent: [w * 0.5 - 6.0, h * 0.5 - 4.0],
        damage: damage_(), knockback: 1.5, lifetime_s: 0.08,
    })
}

// The colours of the two ends: the way in and the way out.
fn entry_color() { [0.35, 0.7, 1.0, 1.0] }
fn exit_color() { [1.0, 0.6, 0.2, 1.0] }

// Sparks that stream off an end while it is open, so the player sees it.
fn end_glow(at, nx, color) {
    request("burst", #{ at: [at[0] + nx * 8.0, at[1]], count: 9, speed: 220.0, color: color, kind: "spark" })
}

fn upright(at, nx) { #{ at: at, normal: [nx, 0.0], half_length: half_end_() } }

// The pair of a portal jump: the entry in front of the wall the car drives
// at, facing it; the exit in the air in front of the other wall, facing the
// other way, so the car comes out still driving the same way.
// The ends are asked in the same order whichever way the car goes, the end
// at the left wall first: a pass the other way changes their heights and
// colours, and neither end jumps across the room.
fn portal_pair(car) {
    if car.shape > 0 {
        // A leap or a dive: the way in at the wall, the way out facing down
        // from the ceiling or up from the floor.
        let ny = if car.shape == 1 { 1.0 } else { -1.0 };
        let half = if car.shape == 1 { catch_half_() } else { half_end_() };
        return request("held_portal_pair", #{
            slot: portal_slot_(),
            ends: [#{ at: [car.entry_x, car.entry_y], normal: [-car.dir, 0.0], half_length: half },
                   #{ at: [car.exit_x, car.exit_y], normal: [0.0, ny], half_length: half }],
            looks: [24, 25],
        });
    }
    let entry = upright([car.entry_x, car.entry_y], -car.dir);
    let exit = upright([car.exit_x, car.exit_y], car.dir);
    let left_in = car.entry_x < car.exit_x;
    request("held_portal_pair", #{
        slot: portal_slot_(),
        ends: if left_in { [entry, exit] } else { [exit, entry] },
        looks: if left_in { [24, 25] } else { [25, 24] },
    })
}

// The catch of a dive: an end in the floor that faces up, and one in the
// far wall that faces into the room. Both are long enough for the car lying
// flat, and of one length (ends of two lengths would scale it).
fn catch_pair(car) {
    request("held_portal_pair", #{
        slot: catch_slot_(),
        ends: [#{ at: [car.catch_x, car.catch_y], normal: [0.0, -1.0], half_length: catch_half_() },
               #{ at: [car.out_x, car.out_y], normal: [car.dir, 0.0], half_length: catch_half_() }],
        looks: [24, 25],
    })
}

// How far a car going `vx` slides before it stops, braking at `decel`; a
// car that does not brake goes on.
fn slide(vx, decel) {
    if decel > 0.0 { vx * vx / (2.0 * decel) } else { 1.0e9 }
}

// The height the car will be at when it has gone `gap` at `vx`: an arc
// under its gravity, or the floor once it is down (`rest_y`).
fn arrival_y(y, vx, vy, gap, airborne, rest_y) {
    if !airborne { return y; }
    let t = max(gap, 0.0) / max(abs(vx), 1.0);
    min(rest_y, y + vy * t + 0.5 * g_() * t * t)
}

// The wall rule. A car going at a wall that it will not stop short of opens
// a pair there, in time to see it: the way in at the wall, at the height the
// car will be at when it gets there (re-aimed each tick until it is
// through), and the way out at the other wall at the same height, so it
// comes out still going the same way. Called on the car
// (`car.guard_wall(...)`), which it changes; gives the requests to make.
fn guard_wall(x, y, half, vx, vy, decel, airborne, rest_y, hall, floor) {
    let way = sgn(vx);
    let wall = if way > 0.0 { hall.right } else { hall.left };
    let gap = (wall - (x + way * half)) * way;
    let low = floor - half_end_() - 2.0;
    let aim = max(half_end_() + 12.0, min(low, arrival_y(y, vx, vy, gap, airborne, rest_y)));
    // A pair open at the wall it goes at already takes it (a wall's is
    // re-aimed); one at the other wall gives way to a pair at this one.
    if this.portal && !this.passed && way == this.dir {
        if this.wall {
            this.entry_y = aim;
            this.exit_y = aim;
        }
        return [];
    }
    if abs(vx) < 60.0 { return []; }
    if gap > abs(vx) * look_s_() + 60.0 || slide(vx, decel) < gap - wall_gap_() { return []; }
    this.dir = way;
    this.entry_x = if way > 0.0 { hall.right - 2.0 } else { hall.left + 2.0 };
    this.exit_x = if way > 0.0 { hall.left + 4.0 } else { hall.right - 4.0 };
    this.entry_y = aim;
    this.exit_y = aim;
    this.portal = true;
    this.passed = false;
    this.wall = true;
    this.shape = 0;
    this.linger = 0.0;
    this.glow_t = 0.0;
    this.pulse_t = 0.45;
    [
        sound("boss.gnu_ton.portal_open", [this.entry_x, this.entry_y]),
        puff("shockwave", [this.entry_x, this.entry_y], 1.2),
        puff("shockwave", [this.exit_x, this.exit_y], 1.2),
    ]
}

// The open pair, each tick: through it, the car is out of the other end;
// once it is wholly out, the pair stays open a while for the contestant
// (`linger_`); a pair the car will not use closes. Called on the car; gives
// the requests to make.
fn keep_portals(x, y, vx, half, beat, dt) {
    let requests = [];
    if this.portal && !this.passed && (abs(x - this.last_x) > 200.0 || abs(y - this.last_y) > 200.0) {
        this.passed = true;
        requests += [
            sound("boss.new_car.horn", [this.exit_x, this.exit_y]),
            puff("starburst", [this.exit_x, this.exit_y], 1.3),
            request("burst", #{ at: [this.exit_x, this.exit_y], count: 26, speed: 380.0,
                                color: exit_color(), kind: "spark" }),
            request("camera_shake", #{ amplitude_px: 6.0 }),
        ];
        if this.wall { this.wraps += 1; }
    }
    if this.portal {
        // Wholly out of the end it came out of. Out of the floor or the
        // ceiling, the pair closes behind it: a car that fell back into it
        // would go back the way it came.
        let out = this.passed && if this.shape == 1 { y - this.exit_y > half + 24.0 }
                                 else if this.shape == 2 { this.exit_y - y > half + 24.0 }
                                 else { (x - this.exit_x) * this.dir > half + 24.0 };
        let unused = if this.wall { abs(vx) < 30.0 || vx * this.dir < 0.0 }
                     else { beat.key != this.key };
        let late = !this.passed && unused;
        if out || late {
            this.portal = false;
            this.linger = if out && this.shape == 0 { linger_() } else { 0.0 };
        }
    }
    if !this.portal && this.linger > 0.0 {
        this.linger -= dt;
        requests.push(portal_pair(this));
    }
    if this.portal {
        requests.push(portal_pair(this));
        this.glow_t -= dt;
        this.pulse_t -= dt;
        if this.pulse_t <= 0.0 {
            // A ring that beats at each end while the pair is open.
            this.pulse_t = 0.45;
            requests.push(puff("shockwave", [this.entry_x, this.entry_y], 0.8));
            requests.push(puff("shockwave", [this.exit_x, this.exit_y], 0.8));
        }
        if this.glow_t <= 0.0 {
            this.glow_t = 0.05;
            requests.push(end_glow([this.entry_x, this.entry_y], -this.dir, entry_color()));
            if this.shape == 0 {
                requests.push(end_glow([this.exit_x, this.exit_y], this.dir, exit_color()));
            } else {
                let ny = if this.shape == 1 { 1.0 } else { -1.0 };
                requests.push(request("burst", #{ at: [this.exit_x, this.exit_y + ny * 8.0], count: 9, speed: 220.0,
                                                  color: exit_color(), kind: "spark" }));
            }
        }
    }
    requests
}

// The catch of a dive, each tick: the car falls into its floor end and
// comes out of its wall end; then it stays open a while, as a wall's pair
// does. It closes unused if the car is not falling at it. Called on the
// car; gives the requests to make.
fn keep_catch(x, half, dt) {
    let requests = [];
    // Its ends are at least `edge_` apart across the room.
    if this.net && !this.caught && abs(x - this.last_x) > 200.0 {
        this.caught = true;
        requests += [
            sound("boss.new_car.horn", [this.out_x, this.out_y]),
            puff("starburst", [this.out_x, this.out_y], 1.4),
            request("burst", #{ at: [this.out_x, this.out_y], count: 26, speed: 380.0,
                                color: exit_color(), kind: "spark" }),
            request("camera_shake", #{ amplitude_px: 8.0 }),
        ];
    }
    if this.net {
        let out = this.caught && (x - this.out_x) * this.dir > half + 24.0;
        let late = !this.caught && this.mode != "dive";
        if out || late {
            this.net = false;
            this.catch_linger = if out { linger_() } else { 0.0 };
        }
    }
    if !this.net && this.catch_linger > 0.0 {
        this.catch_linger -= dt;
        requests.push(catch_pair(this));
    }
    if this.net {
        requests.push(catch_pair(this));
        if this.glow_t <= 0.0 || !this.portal {
            requests.push(request("burst", #{ at: [this.catch_x, this.catch_y - 8.0], count: 7, speed: 220.0,
                                              color: entry_color(), kind: "spark" }));
            requests.push(end_glow([this.out_x, this.out_y], this.dir, exit_color()));
        }
    }
    requests
}

fn perform() {
    let boss = this.trigger;
    let dt = this.dt;
    let frame = beats::advance(this.state.beat, boss, dt);
    let beat = frame.beat;
    let car = this.state.drive;
    let requests = this.requests;
    if boss.room == () {
        this.state.beat = beat;
        return;
    }

    let x = boss.position[0];
    let y = boss.position[1];
    let w = boss.size[0];
    let h = boss.size[1];
    let half = w * 0.5;
    let feet = y + h * 0.5;
    let hall = if boss.hall == () { #{ left: 0.0, right: boss.room[0], floor: feet + hover_() } } else { boss.hall };
    let floor = hall.floor;
    let ride = floor - hover_();
    let grounded = feet >= ride - 2.0;
    let target_x = if boss.target_body == () { x + boss.facing * 200.0 } else { boss.target_body.position[0] };
    let suffix = wear(car, boss);
    let rear = [x - boss.facing * half * 0.6, feet - 6.0];
    car.max = max(car.max, boss.health);
    car.t += dt;
    car.beat_t += dt;
    car.puff_t -= dt;
    car.hit_t -= dt;
    if car.dir == 0.0 { car.dir = boss.facing; }
    let vx = car.vel[0];
    let vy = car.vel[1];

    // ---- Totaled. ----
    if !boss.alive {
        if car.dead_t == 0.0 {
            requests += [
                sound("boss.new_car.crash", boss.position),
                puff("classic_burst", [x, y - 10.0], 2.6),
                puff("smoke_burst", [x + half * 0.4, y - 20.0], 2.0),
                request("burst", #{ at: boss.position, count: 40, speed: 380.0,
                                    color: [1.0, 0.72, 0.35, 1.0], kind: "spark" }),
                request("camera_shake", #{ amplitude_px: 12.0 }),
            ];
            car.portal = false;
            car.linger = 0.0;
            car.net = false;
            car.catch_linger = 0.0;
        }
        let before = car.dead_t;
        car.dead_t += dt;
        if before < 0.9 && car.dead_t >= 0.9 {
            requests += [
                sound("boss.new_car.total", boss.position),
                // The math dimension loves a total.
                request("caption", #{ text: "TOTALED!", duration_s: 2.6 }),
                puff("smoke_burst", [x - half * 0.3, y - 30.0], 1.6),
            ];
        }
        // A wreck falls to the floor: its body has no gravity, and a dead
        // body is not driven.
        if !grounded {
            vy = min(vy + g_() * dt, 1200.0);
            let ny = min(y + vy * dt, ride - h * 0.5);
            requests.push(request("conducted_pose", #{ pose: #{ position: [x, ny], velocity: [0.0, vy] } }));
        }
        car.vel = [0.0, vy];
        let r = if car.dead_t < 1.4 { "death" } else { "death_idle" };
        requests.push(row(r, "", if r == "death" { car.dead_t } else { car.dead_t - 1.4 }, r == "death_idle"));
        requests.push(request("boss_guard", #{ guarded: false }));
        this.state.beat = beat;
        this.state.drive = car;
        this.requests = requests;
        return;
    }

    // ---- A blow that lands. ----
    if car.health > 0.0 && boss.health < car.health {
        requests.push(sound("boss.new_car.hit", boss.position));
        requests.push(request("burst", #{ at: boss.position, count: 10, speed: 240.0,
                                          color: [1.0, 0.9, 0.6, 1.0], kind: "spark" }));
        car.hit_t = 0.27;
    }
    car.health = boss.health;

    // ---- Asleep: the plain prize. ----
    if !boss.awake {
        requests.push(request("boss_drive", #{ velocity: [0.0, 0.0] }));
        requests.push(row("idle", "", car.t, true));
        // No shield on show: a sleeping boss takes no damage anyway.
        requests.push(request("boss_guard", #{ guarded: false }));
        car.vel = [0.0, 0.0];
        this.state.beat = beat;
        this.state.drive = car;
        this.requests = requests;
        return;
    }

    // ---- The reveal: it wakes, honks, revs and bursts out at the
    // contestant, through whatever stands between (a game show's host, who
    // did not expect it); it brakes when it is close or its time is up. ----
    let intro = boss.invulnerable && !boss.between_phases && car.intro >= 0.0 && car.intro < 3.2;
    if intro {
        let i0 = car.intro;
        car.intro += dt;
        let i = car.intro;
        let toward = sgn(target_x - x);
        if i0 == 0.0 {
            requests.push(sound("boss.new_car.horn_fanfare", boss.position));
            car.dir = toward;
        }
        if i0 < 0.7 && i >= 0.7 { requests.push(sound("boss.new_car.rev", boss.position)); }
        if i0 < 1.6 && i >= 1.6 { requests.push(sound("boss.new_car.roar", boss.position)); }
        let close = (target_x - x) * car.dir < half * 0.5;
        // The reveal stops short of a wall: no pair opens in it.
        let wall = if car.dir > 0.0 { hall.right } else { hall.left };
        let walled = (wall - (x + car.dir * half)) * car.dir < slide(vx, brake_()) + wall_gap_() + 20.0;
        let mode = "park";
        if i < 0.7 {
            requests.push(row("notice", "", i, false));
            vx = 0.0;
        } else if i < 1.6 {
            requests.push(row("windup", suffix, i - 0.7, false));
            vx = 0.0;
        } else if i < 2.75 && !close && !walled && car.mode != "intro_brake" {
            requests.push(row("boss_drive", suffix, i - 1.6, true));
            vx = approach(vx, car.dir * 1000.0, accel_() * dt);
            mode = "intro_drive";
        } else {
            if car.mode != "intro_brake" {
                requests.push(sound("boss.new_car.screech", boss.position));
                car.brake_at = i;
            }
            requests.push(row("brake", suffix, i - car.brake_at, false));
            vx = approach(vx, 0.0, brake_() * dt);
            mode = "intro_brake";
        }
        vy = if grounded { (ride - feet) / max(dt, 0.001) } else { min(vy + g_() * dt, 1200.0) };
        car.vel = [vx, vy];
        requests.push(request("boss_drive", #{ velocity: car.vel }));
        requests.push(request("boss_guard", #{ guarded: true }));
        car.mode = mode;
        this.state.beat = beat;
        this.state.drive = car;
        this.requests = requests;
        return;
    }
    if car.intro < 3.2 { car.intro = 3.2; }
    if car.mode == "intro_drive" || car.mode == "intro_brake" { car.mode = "park"; }

    // ---- The beats between phases: a fanfare; the springs come. ----
    if boss.between_phases {
        if !car.between {
            requests.push(sound(if boss.enraged || boss.health < 0.32 * car.max { "boss.new_car.spring_coil" }
                                else { "boss.new_car.horn_fanfare" }, boss.position));
            requests.push(request("burst", #{ at: boss.position, count: 22, speed: 260.0,
                                              color: [1.0, 0.85, 0.3, 1.0], kind: "spark" }));
        }
        car.between = true;
        vx = approach(vx, 0.0, brake_() * dt);
        vy = if grounded { (ride - feet) / max(dt, 0.001) } else { min(vy + g_() * dt, 1200.0) };
        requests += car.keep_portals(x, y, vx, half, beat, dt);
        requests += car.keep_catch(x, half, dt);
        requests += car.guard_wall(x, y, half, vx, vy, brake_(), !grounded, ride - h * 0.5, hall, floor);
        car.vel = [vx, vy];
        car.last_x = x;
        car.last_y = y;
        requests.push(request("boss_drive", #{ velocity: car.vel }));
        requests.push(row(if boss.health < 0.32 * car.max { "spring_coil" } else { "boss_idle" }, suffix, car.t, true));
        requests.push(request("boss_guard", #{ guarded: true }));
        car.mode = if grounded { "park" } else { "air" };
        this.state.beat = beat;
        this.state.drive = car;
        this.requests = requests;
        return;
    }
    car.between = false;

    // ---- Through a pair: out of its other end. ----
    let was_through = car.passed;
    let was_caught = car.caught;
    requests += car.keep_portals(x, y, vx, half, beat, dt);
    requests += car.keep_catch(x, half, dt);
    if car.passed && !was_through && !car.wall {
        let speed = max(abs(vx), 700.0);
        if car.shape == 1 {
            // Down out of the ceiling, nose first, and the catch opens
            // under it, its way out in the far wall.
            car.mode = "dive";
            car.t = 0.0;
            vx = 0.0;
            vy = speed;
            car.net = true;
            car.caught = false;
            car.catch_linger = 0.0;
            car.catch_x = x;
            car.catch_y = floor;
            car.out_x = if car.dir > 0.0 { hall.left + 4.0 } else { hall.right - 4.0 };
            car.out_y = floor - catch_half_() - 2.0;
            requests += [
                sound("boss.gnu_ton.portal_open", [car.catch_x, car.catch_y]),
                puff("shockwave", [car.catch_x, car.catch_y], 1.6),
                puff("shockwave", [car.out_x, car.out_y], 1.2),
            ];
        } else if car.shape == 2 {
            // Up out of the floor, nose first.
            car.mode = "air";
            car.t = 0.0;
            car.sprung = false;
            vx = 0.0;
            vy = -speed;
            requests.push(puff("landing_puff", [car.exit_x, floor - 4.0], 2.2));
            requests.push(request("camera_shake", #{ amplitude_px: 8.0 }));
        } else {
            // The portal jump comes out in the air.
            car.mode = "air";
            car.t = 0.0;
            vy = if car.high { -220.0 } else { -90.0 };
        }
    }
    if car.caught && !was_caught {
        // Out of the far wall, level, the way it went in; the dive's pair
        // is spent.
        car.mode = "drive";
        car.t = 0.0;
        car.wraps = wraps_();
        vx = car.dir * min(max(abs(vy), 600.0), top_speed(boss));
        vy = 0.0;
        car.portal = false;
        car.linger = 0.0;
    }

    // ---- A new beat of the pattern. ----
    let key = beat.key;
    if frame.started {
        car.key = key;
        car.beat_t = 0.0;
        car.sprung = false;
        car.rebound = false;
        car.struck = false;
        let toward = charge_dir(x, half, hall, target_x, boss.facing);
        car.dir = toward;
        let parked = car.mode == "park" || car.mode == "dizzy";
        if beat.stage == "warning" && parked {
            car.mode = if toward != boss.facing { "turn" } else { "rev" };
            car.t = 0.0;
        }
        if (key == "car_dive" || key == "car_leap") && beat.stage == "warning" {
            // The way out opens first, over or under where you are: that is
            // the tell, and the place to leave.
            car.entry_x = if toward > 0.0 { hall.right - 2.0 } else { hall.left + 2.0 };
            car.shape = if key == "car_dive" { 1 } else { 2 };
            car.entry_y = floor - (if car.shape == 1 { catch_half_() } else { half_end_() }) - 2.0;
            car.exit_x = max(hall.left + edge_(), min(hall.right - edge_(), target_x));
            car.exit_y = if car.shape == 1 { max(half_end_() + 12.0, floor - ceiling_()) } else { floor };
            car.portal = true;
            car.passed = false;
            car.wall = false;
            car.linger = 0.0;
            car.glow_t = 0.0;
            car.pulse_t = 0.45;
            requests.push(sound("boss.gnu_ton.portal_open", [car.exit_x, car.exit_y]));
            requests.push(puff("shockwave", [car.exit_x, car.exit_y], 1.4));
            requests.push(puff("shockwave", [car.entry_x, car.entry_y], 1.0));
        }
        if key == "car_portal_jump" && beat.stage == "warning" {
            car.shape = 0;
            car.entry_x = if toward > 0.0 { hall.right - 2.0 } else { hall.left + 2.0 };
            car.exit_x = if toward > 0.0 { hall.left + 4.0 } else { hall.right - 4.0 };
            car.entry_y = floor - half_end_() - 2.0;
            // The height of the exit is the dodge: high, stay low; low, jump.
            car.high = beat.generation % 2 == 0;
            car.exit_y = if car.high { floor - 270.0 } else { floor - 92.0 };
            car.portal = true;
            car.passed = false;
            car.wall = false;
            car.linger = 0.0;
            car.glow_t = 0.0;
            car.pulse_t = 0.45;
            requests.push(sound("boss.gnu_ton.portal_open", [car.exit_x, car.exit_y]));
            // The exit opens with a ring, so the eye goes to its height.
            requests.push(puff("shockwave", [car.exit_x, car.exit_y], 1.4));
            requests.push(puff("shockwave", [car.entry_x, car.entry_y], 1.0));
        }
    }
    // The strike of a charge, a donut or a jump starts the drive: on the
    // first tick of the strike the car is ready, so a car still turning or
    // spinning out when the strike comes goes as soon as it can.
    if beat.stage == "strike" && !car.struck && (car.mode == "rev" || car.mode == "park") {
        car.struck = true;
        car.t = 0.0;
        car.gen += 1;
        car.wraps = 0;
        car.seen = false;
        if key == "car_donut" {
            car.mode = "donut";
            requests.push(sound("boss.new_car.screech", boss.position));
        } else {
            car.mode = "drive";
            // A portal jump, a leap or a dive drives at its way in; a
            // charge, the way it faces.
            if car.portal && !car.wall && !car.passed && car.key == key {
                car.dir = sgn(car.entry_x - x);
            } else if car.dir != boss.facing {
                car.dir = boss.facing;
            }
            requests.push(sound("boss.new_car.roar", boss.position));
            requests.push(sound("boss.new_car.horn", boss.position));
        }
    }

    // ---- The car's own motion, by mode. ----
    let guarded = false;
    let hurts = false;
    let decel = brake_();
    let mode = car.mode;
    if mode == "turn" {
        vx = 0.0;
        requests.push(row("boss_turnaround", suffix, car.t, false));
        if car.t >= turn_s_() {
            // Face the other way: a crawl that way turns its control.
            vx = -boss.facing * 6.0;
            car.t = 0.0;
            // A charge with its strike still running comes back for you.
            let again = beat.stage == "strike" && key == "car_charge" && beat.remaining > 0.9;
            car.mode = if beat.stage == "warning" { "rev" } else if again { "rerev" } else { "park" };
            if again { requests.push(sound("boss.new_car.rev", boss.position)); }
        }
    } else if mode == "rev" {
        vx = 0.0;
        guarded = true;
        requests.push(row("windup", suffix, car.t, false));
    } else if mode == "rerev" {
        // A short rev, then the charge again.
        vx = 0.0;
        guarded = true;
        requests.push(row("windup", suffix, car.t, false));
        if car.t >= rerev_s_() {
            car.mode = "rev";
            car.struck = false;
        }
    } else if mode == "drive" {
        let top = top_speed(boss);
        vx = approach(vx, car.dir * top, accel_() * dt);
        decel = 0.0;
        guarded = true;
        hurts = abs(vx) > 200.0;
        requests.push(row("boss_drive", suffix, car.t, true));
        if car.puff_t <= 0.0 && car.t < 0.4 {
            requests.push(puff("skid_puff", rear, 1.2));
            car.puff_t = 0.08;
        }
        let portal_drive = car.portal && !car.wall && !car.passed;
        // The dive hops into its wall end, so it goes in with room under it:
        // its tail turns in the end it went in by as it rights itself out of
        // the ceiling, and on the floor the tail met the floor.
        let to_entry = (car.entry_x - (x + car.dir * half)) * car.dir;
        if portal_drive && car.shape == 1 && !car.sprung && to_entry < abs(vx) * hop_s_() {
            car.mode = "air";
            car.t = 0.0;
            car.sprung = true;
            vy = hop_vy_();
            requests.push(sound("boss.new_car.spring_pop", boss.position));
        }
        // The spring of the enrage: a tell, then a jump over where you are.
        let ahead = (target_x - x) * car.dir;
        if ahead > 0.0 { car.seen = true; }
        // Done: past the contestant, through enough walls, or out of time;
        // never while it is still coming out of a pair.
        let emerging = car.portal && car.passed;
        let done = !emerging && (car.seen && ahead < -overrun_() || car.wraps >= wraps_() || beat.stage != "strike");
        if car.key == "car_spring_charge" && !car.sprung && ahead > 0.0 && ahead < 330.0 + coil_s_() * abs(vx) {
            car.mode = "coil";
            car.t = 0.0;
            car.sprung = true;
            requests.push(sound("boss.new_car.spring_coil", boss.position));
        } else if !portal_drive && done && car.t > 0.3 {
            car.mode = "brake";
            car.t = 0.0;
            requests.push(sound("boss.new_car.screech", boss.position));
        }
    } else if mode == "coil" {
        // It keeps driving while its springs coil.
        vx = approach(vx, car.dir * top_speed(boss), accel_() * dt);
        decel = 0.0;
        hurts = true;
        requests.push(row("spring_coil", suffix, car.t, false));
        if car.t >= coil_s_() {
            car.mode = "air";
            car.t = 0.0;
            vy = pop_vy_();
            requests.push(sound("boss.new_car.spring_pop", boss.position));
            requests.push(puff("landing_puff", [x, floor - 4.0], 1.8));
        }
    } else if mode == "air" {
        hurts = true;
        decel = 0.0;
        let r = if car.t < 0.32 && car.sprung { "spring_jump" } else { "airborne" };
        requests.push(row(r, suffix, car.t, r == "airborne"));
        if car.t > 0.05 && grounded && vy >= 0.0 {
            car.mode = "spin";
            car.t = 0.0;
            requests += [
                sound("boss.new_car.land", [x, floor]),
                sound("boss.new_car.skid", boss.position),
                puff("landing_puff", [x - half * 0.5, floor - 4.0], 2.0),
                puff("landing_puff", [x + half * 0.5, floor - 4.0], 2.0),
                request("camera_shake", #{ amplitude_px: 9.0 }),
            ];
            // In the enrage a portal jump springs again where it lands.
            if boss.enraged && car.key == "car_portal_jump" && !car.rebound {
                car.rebound = true;
                car.sprung = true;
                car.mode = "coil";
                vx = car.dir * 520.0;
                requests.push(sound("boss.new_car.spring_coil", boss.position));
            }
        }
    } else if mode == "dive" {
        // Down out of the ceiling onto where you stood, into the catch.
        vx = 0.0;
        decel = 0.0;
        hurts = true;
        requests.push(row("airborne", suffix, car.t, true));
        // The catch stays under it while it falls (it comes out of the
        // ceiling end where it went into the wall end, not at its middle):
        // a car past an end of the catch would stand on the floor there.
        if car.net && !car.caught && y < floor - 200.0 { car.catch_x = x; }
        // No catch took it: it lands as a jump does.
        if !car.net || car.t > 1.6 { car.mode = "air"; }
    } else if mode == "brake" {
        vx = approach(vx, 0.0, brake_() * dt);
        hurts = abs(vx) > 260.0;
        requests.push(row("brake", suffix, car.t, false));
        if car.puff_t <= 0.0 && abs(vx) > 60.0 {
            requests.push(puff("skid_puff", rear, 1.4));
            car.puff_t = 0.07;
        }
        if abs(vx) < 1.0 {
            car.mode = "turn";
            car.t = 0.0;
            requests.push(sound("boss.new_car.skid", boss.position));
        }
    } else if mode == "spin" {
        vx = approach(vx, 0.0, spin_decel_() * dt);
        decel = spin_decel_();
        requests.push(row("donut", suffix, car.t, true));
        if car.puff_t <= 0.0 {
            requests.push(puff("skid_puff", rear, 1.5));
            car.puff_t = 0.09;
        }
        if car.t >= spin_s_() && abs(vx) < 1.0 {
            car.mode = if charge_dir(x, half, hall, target_x, boss.facing) != boss.facing { "turn" } else { "park" };
            car.t = 0.0;
        }
    } else if mode == "donut" {
        // Donuts on the spot, drifting at you: a ring of smoke that hurts.
        vx = approach(vx, sgn(target_x - x) * 110.0, 400.0 * dt);
        decel = 400.0;
        guarded = true;
        requests.push(row("donut", suffix, car.t, true));
        let ring = beats::box_between(x - half - 40.0, y - h * 0.5 - 20.0, x + half + 40.0, floor);
        requests.push(request("held_damage_box", #{
            slot: 1, generation: car.gen, center: ring.center, half_extent: ring.half,
            damage: damage_(), knockback: 1.3, lifetime_s: 0.08 }));
        requests.push(request("attack_mark", #{ slot: 1, center: ring.center, half_extent: ring.half,
                                                progress: min(1.0, car.t / 1.7), active: true }));
        // The ring is its smoke: a puff at each edge, never the same twice.
        if car.puff_t <= 0.0 {
            let n = (car.t * 10.0).floor().to_int();
            for side in [-1.0, 1.0] {
                let k = n * 2 + if side < 0.0 { 0 } else { 1 };
                let fx = switch (beats::vary(car.gen, k) * 3.0).floor().to_int() {
                    0 => "smoke_burst", 1 => "skid_puff", _ => "smoke_puff",
                };
                let edge = x + side * (half + 20.0 + 18.0 * beats::vary(car.gen, k + 40));
                let lift = 10.0 + (h * 0.6) * beats::vary(car.gen, k + 80);
                requests.push(puff(fx, [edge, floor - lift], 0.9 + 0.5 * beats::vary(car.gen, k + 120)));
            }
            car.puff_t = 0.1;
        }
        if beat.stage != "strike" {
            car.mode = "dizzy";
            car.t = 0.0;
            requests.push(sound("boss.new_car.skid", boss.position));
        }
    } else if mode == "dizzy" {
        vx = approach(vx, 0.0, brake_() * dt);
        requests.push(row("recover", suffix, car.t, false));
        if car.puff_t <= 0.0 {
            requests.push(puff("dizzy_stars", [x, y - h * 0.7], 1.4));
            car.puff_t = 0.8;
        }
    } else {
        // Parked.
        vx = approach(vx, 0.0, brake_() * dt);
        if beat.stage == "warning" && car.mode == "park" {
            car.mode = "rev";
            car.t = 0.0;
        }
        requests.push(row("boss_idle", suffix, car.t, true));
    }
    if car.hit_t > 0.0 && (car.mode == "park" || car.mode == "dizzy" || car.mode == "turn") {
        requests.push(row("hit", suffix, 0.27 - car.hit_t, false));
    }

    // ---- Vertical motion: its own gravity, or the ride over the floor. ----
    if car.mode == "air" || car.mode == "dive" || car.mode == "coil" && vy < 0.0 {
        vy = min(vy + g_() * dt, 1200.0);
    } else if grounded {
        vy = (ride - feet) / max(dt, 0.001);
        vy = max(-300.0, min(600.0, vy));
    } else {
        // Off a ledge or a portal's low end: it falls.
        vy = min(vy + g_() * dt, 1200.0);
        if car.mode == "drive" && car.t > 0.05 && car.passed && !car.wall { car.mode = "air"; }
    }

    // ---- Never at rest in a pair: going in or coming out, it goes on. ----
    if car.portal {
        let into = !car.passed && (x + car.dir * half - car.entry_x) * car.dir > -4.0;
        if car.passed && car.shape == 1 {
            vy = max(vy, through_());
        } else if car.passed && car.shape == 2 {
            vy = min(vy, -through_());
        } else if (car.passed || into) && vx * car.dir < through_() {
            vx = car.dir * through_();
        }
    }
    if car.net && car.caught && vx * car.dir < through_() {
        vx = car.dir * through_();
    }

    // ---- The wall rule: never into a wall. ----
    let airborne = car.mode == "air" || car.mode == "coil" && vy < 0.0 || !grounded;
    requests += car.guard_wall(x, y, half, vx, vy, decel, airborne, ride - h * 0.5, hall, floor);

    // ---- Where the jump comes out: the band it flies through. ----
    if car.portal && !car.wall && beat.stage == "warning" {
        let band = if car.shape == 1 {
            beats::box_between(car.exit_x - 80.0, car.exit_y, car.exit_x + 80.0, floor)
        } else if car.shape == 2 {
            beats::box_between(car.exit_x - 70.0, floor - 340.0, car.exit_x + 70.0, floor)
        } else if car.high {
            let reach = car.exit_x + car.dir * 520.0;
            beats::box_between(min(car.exit_x, reach), floor - 300.0, max(car.exit_x, reach), floor - 120.0)
        } else {
            let reach = car.exit_x + car.dir * 640.0;
            beats::box_between(min(car.exit_x, reach), floor - 90.0, max(car.exit_x, reach), floor)
        };
        requests.push(request("attack_mark", #{ slot: 2, center: band.center, half_extent: band.half,
                                                progress: frame.progress, active: false }));
    }

    if hurts { requests.push(body_box(car, x, y, w, h, car.gen)); }
    car.vel = [vx, vy];
    car.last_x = x;
    car.last_y = y;
    requests.push(request("boss_drive", #{ velocity: car.vel }));
    requests.push(request("boss_guard", #{ guarded: guarded }));
    this.state.beat = beat;
    this.state.drive = car;
    this.requests = requests;
}
