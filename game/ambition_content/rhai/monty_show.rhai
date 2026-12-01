// The game show of Hylbert's ballroom, on stage (`make_specs.py`
// `hotel_ballroom`). Yarn deals each round and asks the questions
// (`math.yarn` `hotel_monty_carlo`); its flags say what the round is. This
// room story stages each answer as a composed scene: the camera closes in on
// a door, a drumroll, the panel rolls up, and what is behind it arrives
// (`present_when`). Then it gives the show back to the host. A won round
// ends on A NEW CAR, which wakes when its scene is over, drives out and runs
// the host down.
//
// Flags it reads: `monty_host_N` (the door the host opens), `monty_final_N`
// (the contestant's last door), `monty_car_is_N`. Flags it writes:
// `monty_open_N` (the panel is up), `monty_goat_N`, `monty_car_N` (the car
// of a lost round, parked), `monty_prize_N` (the prize car), `monty_won`
// (the prize case opens), `monty_car_go` (the prize car wakes).

// The door centres, as `make_specs.py` `ALCOVES` places them.
const DOORS = [560.0, 900.0, 1240.0];
// Where the camera looks at a door, and at the host.
const DOOR_LOOK_Y = 700.0;
const HOST_LOOK = [260.0, 760.0];
// The view in a scene: the player's own (the stage's camera shows the
// whole room at twice that).
const CLOSE = 1.0;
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

fn command(line) { this.requests.push(request("story_command", #{ line: line })); }

// A composed scene from its beats (RON text).
fn scene(id, beats) {
    let text = "(beats: [" + beats.reduce(|sum, beat| sum + beat + ", ", "") + "])";
    this.requests.push(request("play_cutscene", #{ id: id, scene: text }));
}

// ---- Beats. A scene is a list of these. ----
fn pan(x, y, seconds) { `CameraPan(target: (${x}, ${y}), seconds: ${seconds}, zoom: Some(${global::CLOSE}))` }
fn release(seconds) { `CameraRelease(seconds: ${seconds})` }
fn wait(seconds) { `Wait(seconds: ${seconds})` }
fn sound(cue) { `Sound(cue: "${cue}")` }
fn flag(id) { `SetFlag(id: "${id}", on: true)` }
fn run(line) { `Command(line: "${line}")` }

// The beats that raise door n on what `behind` (a flag) puts there.
fn reveal(n, behind) {
    let x = global::DOORS[n - 1];
    [
        pan(x, global::DOOR_LOOK_Y, 1.1),
        sound("show.drumroll"),
        wait(2.6),
        flag(behind),
        run(`set_piece.slide show_panel_${n} 0 ${-global::PANEL_RISE} ${global::PANEL_UP_SECONDS}`),
        sound("show.panel_slide"),
        sound("show.reveal_crash"),
        wait(global::PANEL_UP_SECONDS),
        flag(`monty_open_${n}`),
    ]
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
                let away = if gap < 0.0 { -1.0 } else { 1.0 };
                this.command(`actor.launch npc_math_monty ${away * 950.0} -1150 1.6`);
                this.command("world.sound show.ko_twinkle");
                state.hit = true;
            }
        }
    }
    if !("monty_car_go" in flags) { state.hit = false; }

    if room.busy {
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
            this.command(`set_piece.slide show_panel_${n} 0 ${-global::PANEL_RISE} 0.0`);
            state.up = state.up | bit;
        } else if !is_open(flags, n) && up {
            this.command(`set_piece.slide show_panel_${n} 0 0 ${global::PANEL_DOWN_SECONDS}`);
            if !closing { this.command("world.sound show.panel_slide"); }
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
            for family in ["monty_goat_", "monty_car_", "monty_prize_"] {
                if `${family}${n}` in flags { this.command(`world.set_flag ${family}${n} false`); }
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
        let beats = reveal(host, `monty_goat_${host}`);
        beats += [
            sound("show.goat_bleat"),
            wait(1.4),
            pan(global::HOST_LOOK[0], global::HOST_LOOK[1], 0.9),
            wait(0.4),
            release(0.6),
            wait(0.6),
            run("actor.talk_to npc_math_monty hotel_monty_carlo__switch"),
        ];
        this.scene("monty_show_host_door", beats);
        state.asked = 1.0;
    } else if fin > 0 && !is_open(flags, fin) {
        // ---- The final door: A NEW CAR, or a goat and a sad trombone. ----
        let car = door_of(flags, "monty_car_is_");
        let beats = [];
        if fin == car {
            beats += reveal(fin, `monty_prize_${fin}`);
            for n in 1..=3 { beats.push(run(`set_piece.blink show_lights_${n} 0.12 6.0`)); }
            beats += [
                sound("boss.new_car.horn_fanfare"),
                sound("show.crowd_cheer"),
                wait(2.2),
                flag("monty_won"),
                release(0.7),
                wait(0.7),
                // The car wakes: its card, its horn, and it drives out.
                flag("monty_car_go"),
            ];
        } else {
            beats += reveal(fin, `monty_goat_${fin}`);
            beats += [
                sound("show.goat_bleat"),
                wait(0.5),
                sound("show.sad_trombone"),
                sound("show.crowd_aww"),
                wait(2.4),
            ];
            // And where the car was.
            if car > 0 && !is_open(flags, car) {
                let x = global::DOORS[car - 1];
                beats += [
                    pan(x, global::DOOR_LOOK_Y, 0.9),
                    flag(`monty_car_${car}`),
                    run(`set_piece.slide show_panel_${car} 0 ${-global::PANEL_RISE} ${global::PANEL_UP_SECONDS}`),
                    sound("show.panel_slide"),
                    wait(global::PANEL_UP_SECONDS),
                    flag(`monty_open_${car}`),
                    wait(1.4),
                ];
            }
            beats += [
                pan(global::HOST_LOOK[0], global::HOST_LOOK[1], 0.9),
                wait(0.3),
                release(0.6),
                wait(0.6),
                run("actor.talk_to npc_math_monty hotel_monty_carlo__lost"),
            ];
        }
        this.scene("monty_show_final_door", beats);
        state.asked = 1.0;
    }
    this.state.stage = state;
}
