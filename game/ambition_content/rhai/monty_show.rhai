import "show.rhai" as acts;
import "ambition/std.rhai" as std;
// The game show of Hylbert's ballroom, on stage (`make_specs.py`
// `hotel_ballroom`). Yarn deals each round and asks the questions
// (`math.yarn` `hotel_monty_carlo`); its flags say what the round is. This
// room story stages each answer as a composed scene: the camera closes in on
// a door, a drumroll, the panel rolls up, and what is behind it steps out of
// its alcove. It arrived behind the panel (`present_when`, `arrives_in:
// Behind`), and `actor.plane` brings it forward when the door is up. Then
// the scene gives the show back to the host. A won round ends on A NEW CAR,
// which wakes when its scene is over, drives out and knocks the host clean
// off the stage.
//
// "Let's play!" sets `monty_new_show`: the screen goes black, the stage is
// made ready (panels down, nothing behind them, the case locked) and comes
// back, and the host deals.
//
// Flags it reads: `monty_new_show`, `monty_host_N` (the door the host
// opens), `monty_final_N` (the contestant's last door), `monty_car_is_N`.
// Flags it writes:
// `monty_open_N` (the panel is up), `monty_goat_N`, `monty_car_N` (the car
// of a lost round, parked), `monty_prize_N` (the prize car), `monty_won`
// (the prize case opens), `monty_car_go` (the prize car wakes).

// The door centres, as `make_specs.py` `ALCOVES` places them.
const DOORS = [540.0, 880.0, 1220.0];
// Where the camera looks at a door, and at the host.
const DOOR_LOOK_Y = 588.0;
const HOST_LOOK = [300.0, 646.0];
// The view in a scene: the player's own (the stage's camera is at 1.6
// times that).
const CLOSE = 1.0;
// What stands behind a door, by the flag family that puts it there.
const PRIZES = #{ monty_goat_: "npc_math_goat", monty_car_: "npc_math_car", monty_prize_: "npc_new_car" };
// A panel rolls up this far, behind its header.
const PANEL_RISE = 230.0;
const PANEL_UP_SECONDS = 0.8;
const PANEL_DOWN_SECONDS = 0.9;
// How near (body centres, beyond the car's half width) the waking car must
// come to the host to run him down.
const HIT_REACH = 40.0;

fn declare() {
    #{
        provider: "ambition", key: "monty_show",
        schemas: [
            #{ key: "monty_show.stage", attachment: "body", fields: [
                // Bit n-1: this room's panel n is up (or going up).
                #{ tag: 1, name: "up", kind: "u32" },
                // Seconds until panel n is down, while it comes down.
                #{ tag: 2, name: "shut_1", kind: "f32" },
                #{ tag: 3, name: "shut_2", kind: "f32" },
                #{ tag: 4, name: "shut_3", kind: "f32" },
                // Seconds before another scene may be asked for: the ask
                // and the scene's start are not the same tick.
                #{ tag: 5, name: "asked", kind: "f32" },
                // The car ran the host down.
                #{ tag: 6, name: "hit", kind: "bool" },
                // The house cheered the wreck of the car.
                #{ tag: 7, name: "cheered", kind: "bool" },
            ] },
        ],
        entries: [
            #{ key: "stage", phase: "actor_think",
               trigger: #{ port: "story_tick", selector: "math_hotel_ballroom" },
               writes: ["monty_show.stage"],
               requests: ["story_command", "play_cutscene"], limit: 12 },
        ],
    }
}


// A composed scene from its beats (RON text).
fn scene(id, beats) {
    let text = std::sequence(beats);
    this.requests.push(request("play_cutscene", #{ id: id, scene: text }));
}

// ---- Beats. A scene is a list of these. ----
fn pan(x, y, seconds) { `CameraPan(target: (${x}, ${y}), seconds: ${seconds}, zoom: Some(${global::CLOSE}))` }
fn flag(id) { `SetFlag(id: "${id}", on: true)` }
fn unflag(id) { `SetFlag(id: "${id}", on: false)` }
fn fade(from, to, seconds) { `Fade(from_alpha: ${from}, to_alpha: ${to}, seconds: ${seconds})` }

// The beats that raise door n on what the flag family `family` puts there
// (`monty_goat_`): it arrives behind the panel, the panel goes up, and it
// steps forward.
fn reveal(n, family) {
    let x = global::DOORS[n - 1];
    [
        pan(x, global::DOOR_LOOK_Y, 1.1),
        acts::sound("show.drumroll"),
        acts::wait(2.6),
    ] + raise(n, family)
}

// Door n goes up on what `family` puts behind it.
fn raise(n, family) {
    [
        flag(`${family}${n}`),
        acts::run(`set_piece.slide show_panel_${n} 0 ${-global::PANEL_RISE} ${global::PANEL_UP_SECONDS}`),
        acts::sound("show.panel_slide"),
        acts::sound("show.reveal_crash"),
        acts::wait(global::PANEL_UP_SECONDS),
        flag(`monty_open_${n}`),
        acts::run(`actor.plane ${global::PRIZES[family]} playable`),
    ]
}

// The stage made ready for a new show, behind a black screen.
fn ready_the_stage() {
    let beats = [fade(0.0, 1.0, 0.6)];
    for n in 1..=3 {
        beats += [
            acts::run(`set_piece.slide show_panel_${n} 0 0 0.0`),
            acts::run(`set_piece.blink show_lights_${n} 0 0`),
            unflag(`monty_open_${n}`),
        ];
        for family in global::PRIZES.keys() { beats.push(unflag(`${family}${n}`)); }
    }
    beats += [
        unflag("monty_won"),
        unflag("monty_car_go"),
        acts::wait(0.5),
        unflag("monty_new_show"),
        fade(1.0, 0.0, 0.7),
        acts::run("actor.talk_to npc_math_monty hotel_monty_carlo__deal"),
    ];
    beats
}

// The door of a flag family that is set (`monty_host_` -> 2), or 0.
fn door_of(flags, family) {
    for n in 1..=3 {
        if `${family}${n}` in flags { return n; }
    }
    0
}

fn is_open(flags, n) { `monty_open_${n}` in flags }

fn stage() {
    let room = this.trigger;
    let flags = room.flags;
    let state = this.state.stage;
    let dt = this.dt;
    state.asked = max(state.asked - dt, 0.0);

    // ---- The car of a won round runs the host down. ----
    if "monty_car_go" in flags && !state.hit {
        let hosts = room.bodies.filter(|body| body.form == "npc_math_monty" && body.alive);
        let cars = room.bodies.filter(|body| (body.id.contains("new_car") || body.form.contains("new_car")) && body.alive);
        if !hosts.is_empty() && !cars.is_empty() {
            let host = hosts[0];
            let car = cars[0];
            let gap = host.position[0] - car.position[0];
            if abs(gap) <= car.size[0] * 0.5 + global::HIT_REACH {
                // Straight up and out through the ceiling: a smash hit, the
                // plume behind him and the knockout blast where he goes out.
                this.requests.push(std::command("actor.launch npc_math_monty 0 -2600 1.1"));
                this.requests.push(std::command("world.sound hit.impact.kill"));
                state.hit = true;
            }
        }
    }
    // ---- The car is totaled: the lights flash and the house cheers. ----
    if "monty_car_go" in flags && !state.cheered {
        let wrecks = room.bodies.filter(|body| (body.id.contains("new_car") || body.form.contains("new_car")) && !body.alive);
        if !wrecks.is_empty() {
            for n in 1..=3 { this.requests.push(std::command(`set_piece.blink show_lights_${n} 0.1 4.0`)); }
            this.requests.push(std::command("world.sound show.crowd_cheer"));
            state.cheered = true;
        }
    }
    if !("monty_car_go" in flags) {
        state.hit = false;
        state.cheered = false;
    }

    if room.busy {
        this.state.stage = state;
        return;
    }

    // ---- A new show: fade out, make the stage ready, fade in, deal. ----
    if "monty_new_show" in flags {
        if state.asked <= 0.0 {
            this.scene("monty_show_new_show", ready_the_stage());
            // The scene cuts the panels down.
            state.up = 0;
            state.shut_1 = 0.0;
            state.shut_2 = 0.0;
            state.shut_3 = 0.0;
            state.asked = 1.0;
        }
        this.state.stage = state;
        return;
    }

    // ---- The panels follow the flags. A scene raises a panel and then
    // sets its flag (the cut here then moves nothing); a rebuilt room puts
    // the raised ones up at once; a new show brings the open ones down, then
    // takes away what stood there. ----
    let shut = [state.shut_1, state.shut_2, state.shut_3];
    let closing = false;
    for n in 1..=3 {
        let bit = 1 << (n - 1);
        let up = (state.up & bit) != 0;
        if is_open(flags, n) && !up {
            this.requests.push(std::command(`set_piece.slide show_panel_${n} 0 ${-global::PANEL_RISE} 0.0`));
            state.up = state.up | bit;
        } else if !is_open(flags, n) && up {
            this.requests.push(std::command(`set_piece.slide show_panel_${n} 0 0 ${global::PANEL_DOWN_SECONDS}`));
            if !closing { this.requests.push(std::command("world.sound show.panel_slide")); }
            state.up = state.up - bit;
            shut[n - 1] = global::PANEL_DOWN_SECONDS;
            closing = true;
        }
        if shut[n - 1] > 0.0 {
            shut[n - 1] = max(shut[n - 1] - dt, 0.0);
            closing = true;
        }
        // Down: nothing stands behind it any more.
        if !is_open(flags, n) && shut[n - 1] <= 0.0 {
            for family in global::PRIZES.keys() {
                if `${family}${n}` in flags { this.requests.push(std::command(`world.set_flag ${family}${n} false`)); }
            }
        }
    }
    state.shut_1 = shut[0];
    state.shut_2 = shut[1];
    state.shut_3 = shut[2];

    if closing || state.asked > 0.0 {
        this.state.stage = state;
        return;
    }

    // ---- The host opens a goat door, then asks "switch or stay". ----
    let host = door_of(flags, "monty_host_");
    let fin = door_of(flags, "monty_final_");
    if host > 0 && !is_open(flags, host) {
        let beats = reveal(host, "monty_goat_");
        beats += [
            acts::sound("show.goat_bleat"),
            acts::wait(1.4),
            pan(global::HOST_LOOK[0], global::HOST_LOOK[1], 0.9),
            acts::wait(0.4),
            acts::release(0.6),
            acts::wait(0.6),
            acts::run("actor.talk_to npc_math_monty hotel_monty_carlo__switch"),
        ];
        this.scene("monty_show_host_door", beats);
        state.asked = 1.0;
    } else if fin > 0 && !is_open(flags, fin) {
        // ---- The final door: A NEW CAR, or a goat and a sad trombone. ----
        let car = door_of(flags, "monty_car_is_");
        let beats = [];
        if fin == car {
            beats += reveal(fin, "monty_prize_");
            for n in 1..=3 { beats.push(acts::run(`set_piece.blink show_lights_${n} 0.12 6.0`)); }
            beats += [
                acts::sound("boss.new_car.horn_fanfare"),
                acts::sound("show.crowd_cheer"),
                acts::wait(2.2),
                flag("monty_won"),
                acts::release(0.7),
                acts::wait(0.7),
                // The car wakes: its card, its horn, and it drives out.
                flag("monty_car_go"),
            ];
        } else {
            beats += reveal(fin, "monty_goat_");
            beats += [
                acts::sound("show.goat_bleat"),
                acts::wait(0.5),
                acts::sound("show.sad_trombone"),
                acts::sound("show.crowd_aww"),
                acts::wait(2.4),
            ];
            // And where the car was.
            if car > 0 && !is_open(flags, car) {
                let x = global::DOORS[car - 1];
                beats += [pan(x, global::DOOR_LOOK_Y, 0.9)];
                beats += raise(car, "monty_car_");
                beats += [acts::wait(1.4)];
            }
            beats += [
                pan(global::HOST_LOOK[0], global::HOST_LOOK[1], 0.9),
                acts::wait(0.3),
                acts::release(0.6),
                acts::wait(0.6),
                acts::run("actor.talk_to npc_math_monty hotel_monty_carlo__lost"),
            ];
        }
        this.scene("monty_show_final_door", beats);
        state.asked = 1.0;
    }
    this.state.stage = state;
}
