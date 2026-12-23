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
// it back on the floor, level, going the way it went in.
//
// Its portals are the engine's held pairs. A pair's ends (places, normals,
// order) are stored when it opens and asked as stored, never derived again
// from the way the car drives: a car that turns while a pair lingers must
// not turn the pair's faces into the walls. A new pair takes a new slot, so
// it replaces the pair before it (released) instead of moving it. The car
// reads its slots back (`held_portal_pairs`): the opening flash plays when a
// pair is open, not when it is asked; a pair that fizzled is not driven
// into; and the car knows it went through when the portal core says so (the
// slot's `crossings`), and comes out with the velocity the portal gave it.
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
fn catch_half_() { 135.0 }    // the least half length of the dive's and the catch's ends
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
                // The open pair's ends as asked: the way in's and the way
                // out's normals, their half length, and whether the way out
                // is asked first (a wall's pair asks its left end first).
                #{ tag: 42, name: "entry_n", kind: "vec2" },
                #{ tag: 43, name: "exit_n", kind: "vec2" },
                #{ tag: 44, name: "p_half", kind: "f32" },
                #{ tag: 45, name: "p_flip", kind: "bool" },
                // The slot it is asked in (0 or 2: each new pair the other),
                // whether the engine has it open, and its crossings read.
                #{ tag: 46, name: "p_slot", kind: "u32" },
                #{ tag: 47, name: "p_open", kind: "bool" },
                #{ tag: 48, name: "p_seen", kind: "u32" },
                // The catch's slot (1 or 3), open, crossings read, and the
                // normal of its end in the wall.
                #{ tag: 49, name: "c_slot", kind: "u32" },
                #{ tag: 50, name: "c_open", kind: "bool" },
                #{ tag: 51, name: "c_seen", kind: "u32" },
                #{ tag: 52, name: "out_n", kind: "vec2" },
                // Wall pairs that did not open in this charge, and the wait
                // before the next try.
                #{ tag: 53, name: "tries", kind: "u32" },
                #{ tag: 54, name: "retry_t", kind: "f32" },
                // The portal jump has popped, out of its way out.
                #{ tag: 55, name: "popped", kind: "bool" },
                // The catch's half length: the car's, lying flat.
                #{ tag: 56, name: "c_half", kind: "f32" },
                // At a wall with no open way through: it stops.
                #{ tag: 57, name: "blocked", kind: "bool" },
            ] },
        ],
        entries: [#{
            key: "perform", phase: "boss_conduct",
            trigger: #{ port: "boss_conduct", selector: "new_car" },
            reads: ["held_portal_pairs"],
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

// Sparks that stream off an end while it is open, out along its normal, so
// the player sees it and which way it faces.
fn end_glow(at, n, color) {
    request("burst", #{ at: [at[0] + n[0] * 8.0, at[1] + n[1] * 8.0], count: 9, speed: 220.0, color: color, kind: "spark" })
}

// The half length of an end the car goes through lying flat: as long as the
// car's body, with room. (A body wider than an opening does not go through
// it; the car's art and its body have grown since 135 was enough.)
fn lying_half(w) { max(catch_half_(), w * 0.5 + 12.0) }

// Where the car goes in: along the way-in end's normal, into it.
fn way_in(car) { -car.entry_n[0] }

// `v` carried through a pair whose way in faces `n_in` and way out `n_out`:
// the rotation that takes into the way in (`-n_in`) to out of the way out.
fn through_map(v, n_in, n_out) {
    let a = atan(n_out[1], n_out[0]) - atan(-n_in[1], -n_in[0]);
    let c = a.cos();
    let s = a.sin();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

// Open the car's pair: a new slot (the pair before it, if it still lingers,
// is released, not moved), the ends as given. `flip` asks the way out
// first. Called on the car.
fn open_pair(entry_at, entry_n, exit_at, exit_n, half, flip) {
    this.p_slot = if this.p_slot == 0 { 2 } else { 0 };
    this.entry_x = entry_at[0];
    this.entry_y = entry_at[1];
    this.exit_x = exit_at[0];
    this.exit_y = exit_at[1];
    this.entry_n = entry_n;
    this.exit_n = exit_n;
    this.p_half = half;
    this.p_flip = flip;
    this.p_open = false;
    this.p_seen = 0;
    this.popped = false;
    this.portal = true;
    this.passed = false;
    this.linger = 0.0;
    this.glow_t = 0.0;
    this.pulse_t = 0.45;
}

// The pair as it was opened. The ends keep their places and normals for as
// long as the pair is held, whichever way the car drives meanwhile; only a
// wall's pair moves, up and down its walls, before the car is through it.
fn portal_pair(car) {
    let entry = #{ at: [car.entry_x, car.entry_y], normal: car.entry_n, half_length: car.p_half };
    let exit = #{ at: [car.exit_x, car.exit_y], normal: car.exit_n, half_length: car.p_half };
    request("held_portal_pair", #{
        slot: car.p_slot,
        ends: if car.p_flip { [exit, entry] } else { [entry, exit] },
        looks: if car.p_flip { [25, 24] } else { [24, 25] },
    })
}

// The catch of a dive: an end in the floor that faces up, and one in the
// far wall that faces into the room. Both are long enough for the car lying
// flat, and of one length (ends of two lengths would scale it).
fn catch_pair(car) {
    request("held_portal_pair", #{
        slot: car.c_slot,
        ends: [#{ at: [car.catch_x, car.catch_y], normal: [0.0, -1.0], half_length: car.c_half },
               #{ at: [car.out_x, car.out_y], normal: car.out_n, half_length: car.c_half }],
        looks: [24, 25],
    })
}

// The read-back of the car's slot `slot`, or () before the engine has
// judged its first ask.
fn held(pairs, slot) {
    for pair in pairs {
        if pair.slot == slot && pair["module"].ends_with("new_car") { return pair; }
    }
    ()
}

// A slot that will not open while it is asked.
fn spent(state) {
    state != () && state.outcome != "open" && state.outcome != "pending"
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
// comes out still going the same way. A pair that is not open by the time
// the car must brake for the wall is not driven into: the car brakes. Called
// on the car (`car.guard_wall(...)`), which it changes; gives the requests to
// make.
fn guard_wall(x, y, half, vx, vy, decel, airborne, rest_y, hall, floor, dt) {
    let way = sgn(vx);
    let wall = if way > 0.0 { hall.right } else { hall.left };
    let gap = (wall - (x + way * half)) * way;
    let low = floor - half_end_() - 2.0;
    let aim = max(half_end_() + 12.0, min(low, arrival_y(y, vx, vy, gap, airborne, rest_y)));
    // At the wall with no way through it open, whatever it is doing (a
    // donut drifts too): it stops there (`blocked`, read by the caller).
    let through = this.portal && this.p_open && !this.passed && way == way_in(this);
    this.blocked = !through && abs(vx) > 1.0 && gap < wall_gap_();
    // A pair open at the wall it goes at already takes it (a wall's is
    // re-aimed); one at the other wall gives way to a pair at this one.
    if this.portal && !this.passed && way == way_in(this) {
        if this.wall {
            this.entry_y = aim;
            this.exit_y = aim;
        }
        // Not open yet, or never: brake while the wall can still be met.
        // (An asked pair opens in the engine's next lowering: a tick.)
        if !this.p_open && this.mode == "drive" && gap < slide(vx, brake_()) + abs(vx) * dt * 2.0 + 4.0 {
            this.mode = "brake";
            this.t = 0.0;
            return [sound("boss.new_car.screech", [x, y])];
        }
        return [];
    }
    if abs(vx) < 60.0 { return []; }
    if gap > abs(vx) * look_s_() + 60.0 || slide(vx, decel) < gap - wall_gap_() { return []; }
    // A wall pair that did not open waits before it is tried again, and a
    // charge tries a few times at most: then it brakes for the wall.
    if this.retry_t > 0.0 || this.tries >= 3 {
        if this.mode == "drive" && gap < slide(vx, brake_()) + wall_gap_() + abs(vx) * dt * 2.0 {
            this.mode = "brake";
            this.t = 0.0;
            return [sound("boss.new_car.screech", [x, y])];
        }
        return [];
    }
    this.dir = way;
    let entry_x = if way > 0.0 { hall.right - 2.0 } else { hall.left + 2.0 };
    let exit_x = if way > 0.0 { hall.left + 4.0 } else { hall.right - 4.0 };
    // The ends are asked left end first whichever way the car goes, so a
    // pass the other way changes their heights and colours, and neither end
    // jumps across the room.
    this.open_pair([entry_x, aim], [-way, 0.0], [exit_x, aim], [way, 0.0], half_end_(), way > 0.0);
    this.wall = true;
    this.shape = 0;
    []
}

// The flash of a pair the engine has opened: at its ends, as it opens. A
// portal does not explode: the way in draws in, the way out flares out.
fn opened(car) {
    [
        sound("boss.gnu_ton.portal_open", [car.entry_x, car.entry_y]),
        puff("teleport_depart", [car.entry_x, car.entry_y], 1.2),
        puff("teleport_arrive", [car.exit_x, car.exit_y], 1.2),
    ]
}

// The open pair, each tick. What the engine did with the slot decides:
// open, it flashes once; spent (it fizzled), the car gives it up; a
// crossing out of its way out is the car through it. Once the car is
// wholly out, the pair stays open a while for the contestant (`linger_`); a
// pair the car will not use closes. Called on the car; gives the requests
// to make.
fn keep_portals(x, y, vx, vy, half, beat, dt, pairs) {
    let requests = [];
    if this.portal || this.linger > 0.0 {
        let state = held(pairs, this.p_slot);
        if state != () && state.outcome == "open" && !this.p_open {
            this.p_open = true;
            requests += opened(this);
        }
        if spent(state) {
            // It did not open (an end would overlap a portal): the car does
            // not go at it, and a wall's pair is tried again in a while.
            if this.portal && !this.passed && this.wall {
                this.tries += 1;
                this.retry_t = 0.5;
            }
            this.portal = false;
            this.linger = 0.0;
            this.p_open = false;
            requests.push(puff("smoke_puff", [this.entry_x, this.entry_y], 1.0));
        } else if state != () && state.crossings != this.p_seen {
            this.p_seen = state.crossings;
            // Out of its way out: through. (Out of its way in, it went back.)
            let exit_end = if this.p_flip { 0 } else { 1 };
            if this.portal && !this.passed && state.out_end == exit_end {
                this.passed = true;
                requests += [
                    sound("boss.new_car.horn", [this.exit_x, this.exit_y]),
                    puff("teleport_arrive", [this.exit_x, this.exit_y], 1.3),
                    request("burst", #{ at: [this.exit_x, this.exit_y], count: 26, speed: 380.0,
                                        color: exit_color(), kind: "spark" }),
                    request("camera_shake", #{ amplitude_px: 6.0 }),
                ];
                if this.wall { this.wraps += 1; }
            }
        }
    }
    if this.portal {
        // Wholly out of the end it came out of: past it along its normal.
        // Out of the floor or the ceiling, the pair closes behind it: a car
        // that fell back into it would go back the way it came.
        let along = (x - this.exit_x) * this.exit_n[0] + (y - this.exit_y) * this.exit_n[1];
        let out = this.passed && along > half + 24.0;
        let toward = vx * way_in(this);
        let unused = if this.wall { abs(vx) < 30.0 || toward < 0.0 } else { beat.key != this.key };
        let late = !this.passed && unused;
        if out || late {
            this.portal = false;
            this.linger = if out && this.shape == 0 && this.p_open { linger_() } else { 0.0 };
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
        // The rings and sparks are the open pair's: none before it opens.
        if this.p_open && this.pulse_t <= 0.0 {
            // A ring that beats at each end while the pair is open.
            this.pulse_t = 0.45;
            requests.push(puff("release_ring", [this.entry_x, this.entry_y], 0.8));
            requests.push(puff("release_ring", [this.exit_x, this.exit_y], 0.8));
        }
        if this.p_open && this.glow_t <= 0.0 {
            this.glow_t = 0.05;
            requests.push(end_glow([this.entry_x, this.entry_y], this.entry_n, entry_color()));
            requests.push(end_glow([this.exit_x, this.exit_y], this.exit_n, exit_color()));
        }
    }
    requests
}

// The catch of a dive, each tick: the car falls into its floor end and
// comes out of its wall end (a crossing out of end 1); then it closes, as
// the leap's way out of the floor does: its floor end is a hole in the
// floor the car drives over, and a car that braked over it rested half in
// it. It closes unused if the car is not falling at it. Called on the car;
// gives the requests to make.
fn keep_catch(x, half, dt, pairs) {
    let requests = [];
    if this.net || this.catch_linger > 0.0 {
        let state = held(pairs, this.c_slot);
        if state != () && state.outcome == "open" && !this.c_open {
            this.c_open = true;
            requests += [
                sound("boss.gnu_ton.portal_open", [this.catch_x, this.catch_y]),
                puff("teleport_depart", [this.catch_x, this.catch_y], 1.6),
                puff("teleport_arrive", [this.out_x, this.out_y], 1.2),
            ];
        }
        if spent(state) {
            // No catch: the dive lands as a jump does.
            this.net = false;
            this.catch_linger = 0.0;
            this.c_open = false;
        } else if state != () && state.crossings != this.c_seen {
            this.c_seen = state.crossings;
            if this.net && !this.caught && state.out_end == 1 {
                this.caught = true;
                requests += [
                    sound("boss.new_car.horn", [this.out_x, this.out_y]),
                    puff("teleport_arrive", [this.out_x, this.out_y], 1.4),
                    request("burst", #{ at: [this.out_x, this.out_y], count: 26, speed: 380.0,
                                        color: exit_color(), kind: "spark" }),
                    request("camera_shake", #{ amplitude_px: 8.0 }),
                ];
            }
        }
    }
    if this.net {
        let out = this.caught && (x - this.out_x) * this.out_n[0] > half + 24.0;
        let late = !this.caught && this.mode != "dive";
        if out || late {
            this.net = false;
            this.catch_linger = 0.0;
        }
    }
    if !this.net && this.catch_linger > 0.0 {
        this.catch_linger -= dt;
        requests.push(catch_pair(this));
    }
    if this.net {
        requests.push(catch_pair(this));
        if this.c_open && (this.glow_t <= 0.0 || !this.portal) {
            requests.push(request("burst", #{ at: [this.catch_x, this.catch_y - 8.0], count: 7, speed: 220.0,
                                              color: entry_color(), kind: "spark" }));
            requests.push(end_glow([this.out_x, this.out_y], this.out_n, exit_color()));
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
    car.retry_t = max(car.retry_t - dt, 0.0);
    let vx = car.vel[0];
    let vy = car.vel[1];
    // The car's slots, as the engine last judged them.
    let pairs = this.observe.held_portal_pairs.pairs;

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
        requests += car.keep_portals(x, y, vx, vy, half, beat, dt, pairs);
        requests += car.keep_catch(x, half, dt, pairs);
        requests += car.guard_wall(x, y, half, vx, vy, brake_(), !grounded, ride - h * 0.5, hall, floor, dt);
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
    requests += car.keep_portals(x, y, vx, vy, half, beat, dt, pairs);
    requests += car.keep_catch(x, half, dt, pairs);
    // Through a pair, the velocity the car asks for is turned as the pair
    // turned the car. The portal core carries the body (its place and its
    // frame) and keeps a controller's velocity apart from the world's
    // (`PortalTransfer::carried_run`); the car's velocity is its controller's,
    // held each tick (`boss_drive`), so the car maps it: the rotation that
    // takes into the way in to out of the way out (a held pair's map).
    if car.passed && !was_through {
        let v = through_map([vx, vy], car.entry_n, car.exit_n);
        vx = v[0];
        vy = v[1];
    }
    if car.passed && !was_through && !car.wall {
        // The way out of a leap or a dive points up or down; the car comes
        // out of it at no less than this, nose first.
        let speed = max((vx * vx + vy * vy).sqrt(), 700.0);
        if car.shape == 1 {
            // Down out of the ceiling, and the catch opens under it, its
            // way out in the far wall.
            car.mode = "dive";
            car.t = 0.0;
            vx = car.exit_n[0] * speed;
            vy = car.exit_n[1] * speed;
            car.net = true;
            car.caught = false;
            car.catch_linger = 0.0;
            car.c_slot = if car.c_slot == 1 { 3 } else { 1 };
            car.c_open = false;
            car.c_seen = 0;
            car.catch_x = x;
            car.catch_y = floor;
            // Out of the far wall, the way it went into the near one.
            let onward = way_in(car);
            car.out_x = if onward > 0.0 { hall.left + 4.0 } else { hall.right - 4.0 };
            car.c_half = lying_half(w);
            car.out_y = floor - car.c_half - 2.0;
            car.out_n = [onward, 0.0];
        } else if car.shape == 2 {
            // Up out of the floor.
            car.mode = "air";
            car.t = 0.0;
            car.sprung = false;
            vx = car.exit_n[0] * speed;
            vy = car.exit_n[1] * speed;
            requests.push(puff("landing_puff", [car.exit_x, floor - 4.0], 2.2));
            requests.push(request("camera_shake", #{ amplitude_px: 8.0 }));
        } else {
            // The portal jump comes out in the air: level while it is still
            // in its way out (`straddles` below), then it pops.
            car.mode = "air";
            car.t = 0.0;
        }
    }
    if car.caught && !was_caught {
        // Out of the far wall, level, the way it went in; the dive's pair
        // is spent.
        car.mode = "drive";
        car.t = 0.0;
        car.wraps = wraps_();
        // Level, out along the catch's wall end, at its fall's speed (the
        // pair maps a fall into its floor end to a run out of its wall end).
        let speed = (vx * vx + vy * vy).sqrt();
        vx = car.out_n[0] * min(max(speed, 600.0), top_speed(boss));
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
            // the tell, and the place to leave. (It flashes when the engine
            // has it open: `keep_portals`.)
            let shape = if key == "car_dive" { 1 } else { 2 };
            let entry_half = if shape == 1 { lying_half(w) } else { half_end_() };
            let entry_x = if toward > 0.0 { hall.right - 2.0 } else { hall.left + 2.0 };
            let exit_x = max(hall.left + edge_(), min(hall.right - edge_(), target_x));
            let exit_y = if shape == 1 { max(half_end_() + 12.0, floor - ceiling_()) } else { floor };
            // Out of the ceiling facing down, or out of the floor facing up.
            let ny = if shape == 1 { 1.0 } else { -1.0 };
            car.open_pair([entry_x, floor - entry_half - 2.0], [-toward, 0.0], [exit_x, exit_y], [0.0, ny],
                          entry_half, false);
            car.shape = shape;
            car.wall = false;
        }
        if key == "car_portal_jump" && beat.stage == "warning" {
            let entry_x = if toward > 0.0 { hall.right - 2.0 } else { hall.left + 2.0 };
            let exit_x = if toward > 0.0 { hall.left + 4.0 } else { hall.right - 4.0 };
            // The height of the exit is the dodge: high, stay low; low, jump.
            car.high = beat.generation % 2 == 0;
            let exit_y = if car.high { floor - 270.0 } else { floor - 92.0 };
            // Asked left end first, as a wall's pair is.
            car.open_pair([entry_x, floor - half_end_() - 2.0], [-toward, 0.0], [exit_x, exit_y], [toward, 0.0],
                          half_end_(), toward > 0.0);
            car.shape = 0;
            car.wall = false;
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
        // A new charge tries its wall pairs afresh.
        car.tries = 0;
        if key == "car_donut" {
            car.mode = "donut";
            requests.push(sound("boss.new_car.screech", boss.position));
        } else {
            car.mode = "drive";
            // A portal jump, a leap or a dive drives at its way in; a
            // charge, the way it faces.
            if car.portal && !car.wall && !car.passed && car.key == key {
                car.dir = way_in(car);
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
        let to_entry = (car.entry_x - (x + way_in(car) * half)) * way_in(car);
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
                                                progress: min(1.0, car.t / 1.7), active: true,
                                                color: [1.0, 0.62, 0.14, 1.0] }));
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

    // ---- Level in a way out that faces sideways. ----
    // A car part through a pair is held in its opening, which is as tall as
    // the car with a little room. Falling there, it met the opening's edge
    // and stuck in the pair (the portal core holds a body that does not fit
    // its opening). It comes out level, and falls once it is out.
    let straddles = car.portal && car.passed && car.exit_n[1] == 0.0
        && (x - car.exit_x) * car.exit_n[0] + (y - car.exit_y) * car.exit_n[1] < half + 2.0;
    if straddles && !grounded {
        vy = 0.0;
    }
    // Out of the portal jump's way out: the pop, high or low.
    if car.popped == false && car.passed && !car.wall && car.shape == 0 && !straddles && car.mode == "air" {
        car.popped = true;
        vy = if car.high { -220.0 } else { -90.0 };
    }

    // ---- Never at rest in a pair: going in or coming out, it goes on. ----
    // Only a pair the engine has open: a car does not go at a wall that has
    // no way through (the wall rule brakes it).
    if car.portal && car.p_open {
        let inward = way_in(car);
        let into = !car.passed && (x + inward * half - car.entry_x) * inward > -4.0;
        if car.passed {
            // Out along the way out's normal, whichever way that points.
            let along = vx * car.exit_n[0] + vy * car.exit_n[1];
            if along < through_() {
                vx += car.exit_n[0] * (through_() - along);
                vy += car.exit_n[1] * (through_() - along);
            }
        } else if into && vx * inward < through_() {
            vx = inward * through_();
        }
    }
    if car.net && car.caught && vx * car.out_n[0] < through_() {
        vx = car.out_n[0] * through_();
    }

    // ---- The wall rule: never into a wall. ----
    let airborne = car.mode == "air" || car.mode == "coil" && vy < 0.0 || !grounded;
    requests += car.guard_wall(x, y, half, vx, vy, decel, airborne, ride - h * 0.5, hall, floor, dt);
    if car.blocked && !airborne { vx = 0.0; }

    // ---- Where the jump comes out: the band it flies through. ----
    if car.portal && !car.wall && beat.stage == "warning" {
        let band = if car.shape == 1 {
            beats::box_between(car.exit_x - 80.0, car.exit_y, car.exit_x + 80.0, floor)
        } else if car.shape == 2 {
            beats::box_between(car.exit_x - 70.0, floor - 340.0, car.exit_x + 70.0, floor)
        } else if car.high {
            let reach = car.exit_x + car.exit_n[0] * 520.0;
            beats::box_between(min(car.exit_x, reach), floor - 300.0, max(car.exit_x, reach), floor - 120.0)
        } else {
            let reach = car.exit_x + car.exit_n[0] * 640.0;
            beats::box_between(min(car.exit_x, reach), floor - 90.0, max(car.exit_x, reach), floor)
        };
        requests.push(request("attack_mark", #{ slot: 2, center: band.center, half_extent: band.half,
                                                progress: frame.progress, active: false,
                                                color: [1.0, 0.62, 0.14, 1.0] }));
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
