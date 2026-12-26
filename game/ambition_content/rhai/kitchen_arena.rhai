// The Kitchen Arena of Brothlehem (`noodle_village/make_specs.py`
// `kitchen_arena`): a cooking contest of four rounds, fought with the moves
// that a body already has. Yarn (`noodle.yarn` `noodle_quison`) calls a rival;
// this room story runs the rounds, keeps the scores and stages the verdict.
//
// The rounds:
//   1 THE BOARD   vegetables fly up. Cut them in the air. A cut noodle is a fault.
//   2 THE DOUGH   strike the ball of dough. It must not land.
//   3 THE FIRE    strike the bellows. Keep the needle in the green.
//   4 THE SERVICE take a bowl from the stove to each judge on the gallery.
// Each is worth ten. The rival has a score for each round too, and the gauge
// on the east wall shows both.
//
// The four metal cooks sit on the gallery. The one who is called goes to the
// counter at its east end, and the other three are the judges.
//
// Flags it reads: `arena_call_N` (the rival, 1 to 5), `arena_quit`.
// Flags it writes: `arena_on` (a contest runs), `arena_beat_N`, `arena_won`,
// `arena_lost` (the verdict, for the talk that follows).

const RIVALS = ["npc_noodle_fe_lafel", "npc_noodle_al_dente", "npc_noodle_au_gratin", "npc_noodle_ti_ramisu", "npc_quison"];
const NAMES = ["FE LAFEL", "AL DENTE", "AU GRATIN", "TI RAMISU", "CHAIRMAN QUISON"];
// How well each rival cooks: the middle of its score for a round.
const SKILL = [4.6, 5.5, 6.4, 7.2, 8.2];
const TITLES = ["THE BOARD", "THE DOUGH", "THE FIRE", "THE SERVICE"];
const ORDERS = [
    "Cut the vegetables! NEVER the noodles! A long noodle is a long life!",
    "Strike the dough! Keep it in the air! Dough that lands is a pancake!",
    "The bellows! Keep my needle in the green!",
    "Take a bowl from the stove to each judge! Quickly! Noodles go soft!",
];
const SECONDS = [22.0, 20.0, 20.0, 26.0];

// The food of the board. The last is the one that must not be cut.
const FOODS = ["arena_carrot", "arena_daikon", "arena_eggplant", "arena_leek", "arena_onion", "arena_pepper",
               "arena_cucumber", "arena_cabbage", "arena_udon_nest"];
const NOODLE = 8;
// The other things that the room makes, numbered after the food.
const DOUGH = 9;
const BELLOWS = 10;

// The room, in its own pixels (`make_specs.py`).
const FLOOR = 592.0;
const DECK = 304.0;
const STOVE_X = 788.0;
const SEATS = [560.0, 668.0, 776.0, 884.0];
// The pointers of the gauge climb this far for a full score of forty.
const GAUGE_CLIMB = 288.0;
const NOODLE_LENGTH = 236.0;
// Heat is 0 to 2, and the needle shows it from -120 to 120 degrees. The green
// part of the dial is drawn from -15 to 45.
const GREEN_LOW = 0.875;
const GREEN_HIGH = 1.375;

const IDLE = 0;
const TITLE = 1;
const PLAY = 2;
const REST = 3;
const VERDICT = 4;

fn declare() {
    #{
        provider: "ambition", key: "kitchen_arena",
        schemas: [
            #{ key: "kitchen_arena.contest", attachment: "body", fields: [
                #{ tag: 1, name: "phase", kind: "u32" },
                #{ tag: 2, name: "round", kind: "u32" },
                #{ tag: 3, name: "level", kind: "u32" },
                // Seconds left of this phase.
                #{ tag: 4, name: "left", kind: "f32" },
                #{ tag: 5, name: "seed", kind: "u32" },
                // The scores of the rounds that are over.
                #{ tag: 6, name: "cook", kind: "f32" },
                #{ tag: 7, name: "rival", kind: "f32" },
                // This round's: the cook's so far, and what the rival will have.
                #{ tag: 8, name: "points", kind: "f32" },
                #{ tag: 9, name: "rival_round", kind: "f32" },
                // Bit k: food k was asked for, and food k was thrown.
                #{ tag: 10, name: "asked", kind: "u32" },
                #{ tag: 11, name: "thrown", kind: "u32" },
                #{ tag: 12, name: "next", kind: "f32" },
                #{ tag: 13, name: "was_struck", kind: "bool" },
                #{ tag: 14, name: "heat", kind: "f32" },
                // Bit n: judge n has a bowl.
                #{ tag: 15, name: "served", kind: "u32" },
                #{ tag: 16, name: "carrying", kind: "bool" },
                // The number of the next creation request.
                #{ tag: 17, name: "ticket", kind: "u32" },
                // Seconds to the next time that the gauges move.
                #{ tag: 18, name: "beat", kind: "f32" },
                // This round's title went up.
                #{ tag: 19, name: "titled", kind: "bool" },
                // What the room made, by its number: the way to take it out.
                #{ tag: 20, name: "made", kind: #{ seq: 16, of: "opt object" } },
            ] },
        ],
        entries: [
            #{ key: "contest", phase: "actor_think",
               trigger: #{ port: "story_tick", selector: "noodle_village_kitchen_arena" },
               writes: ["kitchen_arena.contest"],
               requests: ["story_command", "play_cutscene", "create_actors", "speech_bubble", "caption", "retire_creation"], limit: 40 },
            #{ key: "made", phase: "actor_think", trigger: #{ port: "action_result", selector: "made" },
               writes: ["kitchen_arena.contest"] },
        ],
    }
}

// The answer to `create`. Its request number says what was made.
fn made() {
    if this.trigger.stage == "rejected" { throw this.trigger.message; }
    if this.trigger.stage != "applied" { return; }
    let made = this.state.contest.made;
    while made.len() < 16 { made.push(()); }
    made[this.trigger.ticket.request % 16] = this.trigger.subjects[0].object;
    this.state.contest.made = made;
}

fn command(line) { this.requests.push(request("story_command", #{ line: line })); }
fn title(text, seconds) { this.requests.push(request("caption", #{ text: text, duration_s: seconds })); }

// A line over the head of a body in the room.
fn say(form, text) {
    for body in this.trigger.bodies {
        if body.form == form && body.alive {
            let over = body.position[1] - body.size[1] * 0.5 - 22.0;
            this.requests.push(request("speech_bubble", #{ at: [body.position[0], over], text: text }));
            return;
        }
    }
}

fn scene(id, beats) {
    let text = "(beats: [" + beats.reduce(|sum, beat| sum + beat + ", ", "") + "])";
    this.requests.push(request("play_cutscene", #{ id: id, scene: text }));
}
fn pan(x, y, seconds, zoom) { `CameraPan(target: (${x}, ${y}), seconds: ${seconds}, zoom: Some(${zoom}))` }
fn release(seconds) { `CameraRelease(seconds: ${seconds})` }
fn wait(seconds) { `Wait(seconds: ${seconds})` }
fn sound(cue) { `Sound(cue: "${cue}")` }
fn flag(id, on) { `SetFlag(id: "${id}", on: ${on})` }
fn run(line) { `Command(line: "${line}")` }
fn speech(character, text) { `Dialogue(speaker_character_id: "${character}", text: "${text}")` }
fn banner(text, seconds) { `Banner(text: "${text}", seconds: ${seconds})` }

// Make the thing of number `k`.
fn create(state, k, form, at) {
    state.ticket += 1;
    this.requests.push(request("create_actors", #{
        reply: #{ request: state.ticket * 16 + k, selector: "ambition::kitchen_arena/made" },
        actors: [#{ key: form, character: form, at: at, half_extents: [15.0, 15.0], allegiance: "enemy" }],
    }));
    state
}

// Take the thing of number `k` out of the room.
fn sweep(state, k) {
    if k < state.made.len() && state.made[k] != () {
        this.requests.push(request("retire_creation", #{ object: state.made[k] }));
        state.made[k] = ();
    }
    state
}

// The next number of the contest, from 0 up to 1. It is in the state, so a
// rewind draws the same.
fn roll(state) {
    state.seed = (state.seed * 48271) % 2147483647;
    state
}
fn drawn(state) { state.seed.to_float() / 2147483647.0 }

// `bits` with `bit` off.
fn without(bits, bit) { if (bits & bit) != 0 { bits - bit } else { bits } }

fn tenth(x) { let v = (x * 10.0).round() / 10.0; `${v}` }

fn body_of(bodies, form) {
    let found = bodies.filter(|body| body.form == form);
    if found.is_empty() { () } else { found[0] }
}

// The judges: the first three cooks who do not compete.
fn judges(level) {
    let who = [];
    for n in 0..4 { if n + 1 != level && who.len() < 3 { who.push(n); } }
    who
}

fn gauge(cook, rival, seconds) {
    let climb = |score| -min(max(score, 0.0), 40.0) / 40.0 * global::GAUGE_CLIMB;
    this.command(`set_piece.slide arena_marker_cook 0 ${climb.call(cook)} ${seconds}`);
    this.command(`set_piece.slide arena_marker_rival 0 ${climb.call(rival)} ${seconds}`);
}

// The room as it is with no contest.
fn put_away() {
    this.gauge(0.0, 0.0, 0.6);
    this.command("set_piece.slide arena_timer 0 0 0.6");
    this.command("set_piece.turn arena_needle -96 0.5");
    this.command("fire.set arena_stove 0.4 1");
    this.command("set_piece.show arena_bowl_ready false");
    for n in 1..=4 {
        this.command(`set_piece.show arena_lamp_${n} false`);
        this.command(`set_piece.show arena_bowl_${n} false`);
    }
}

fn clear_food(state) {
    for k in 0..=global::DOUGH { state = this.sweep(state, k); }
    state
}

// ---- The rounds. Each takes the state and gives it back. ----

fn board(state, bodies) {
    let dt = this.dt;
    state.next -= dt;
    for k in 0..global::FOODS.len() {
        let bit = 1 << k;
        if (state.asked & bit) == 0 { continue; }
        let form = global::FOODS[k];
        let food = body_of(bodies, form);
        if (state.thrown & bit) == 0 {
            if food == () { continue; }
            // It is there: throw it up, a little toward the middle.
            state = roll(state);
            let across = (780.0 - food.position[0]) * 0.3;
            let up = 740.0 + drawn(state) * 170.0;
            this.command(`actor.push ${form} ${across} ${-up}`);
            state.thrown = state.thrown | bit;
        } else if food == () || !food.alive {
            // Cut. The body stays for its halves; the bits go when it does.
            if (state.thrown & (bit << 16)) == 0 {
                state.thrown = state.thrown | (bit << 16);
                if k == global::NOODLE {
                    state.points = max(state.points - 1.5, 0.0);
                    this.say("npc_quison", "THE NOODLE! You have shortened a LIFE!");
                    this.command("world.sound show.crowd_aww");
                } else {
                    state.points = min(state.points + 0.9, 10.0);
                    this.command("world.sound kitchen.chop");
                }
            }
            if food == () {
                state.asked = without(state.asked, bit);
                state.thrown = without(without(state.thrown, bit), bit << 16);
            }
        } else if food.on_ground {
            state = this.sweep(state, k);
            state.asked = without(state.asked, bit);
            state.thrown = without(state.thrown, bit);
        }
    }
    if state.next <= 0.0 && state.left > 1.6 {
        state = roll(state);
        let k = if drawn(state) < 0.12 + 0.03 * state.level { global::NOODLE } else {
            state = roll(state);
            (drawn(state) * 8.0).to_int() % 8
        };
        let bit = 1 << k;
        if (state.asked & bit) == 0 && body_of(bodies, global::FOODS[k]) == () {
            state = roll(state);
            state = this.create(state, k, global::FOODS[k], [540.0 + drawn(state) * 480.0, global::FLOOR - 40.0]);
            state.asked = state.asked | bit;
            state.next = 0.95 - 0.07 * state.level;
        } else {
            state.next = 0.05;
        }
    }
    state
}

fn dough(state, bodies) {
    let ball = body_of(bodies, "arena_dough");
    state.next -= this.dt;
    if ball == () {
        state.thrown = 0;
        if state.asked == 0 && state.next <= 0.0 {
            state = this.create(state, global::DOUGH, "arena_dough", [780.0, global::FLOOR - 170.0]);
            state.asked = 1;
        }
        return state;
    }
    if state.thrown == 0 {
        this.command("actor.push arena_dough 0 -420");
        state.thrown = 1;
        state.was_struck = false;
        return state;
    }
    if ball.struck_recently && !state.was_struck {
        // The blow sends it up, a little to one side, and back to the middle.
        state = roll(state);
        let across = (780.0 - ball.position[0]) * 0.9 + (drawn(state) - 0.5) * (120.0 + 40.0 * state.level);
        this.command(`actor.push arena_dough ${across} ${-(640.0 + 20.0 * state.level)}`);
        this.command("world.sound kitchen.dough");
        state.points = min(state.points + 10.0 / (12.0 + 2.0 * state.level), 10.0);
    } else if ball.on_ground {
        state = this.sweep(state, global::DOUGH);
        this.say("npc_quison", "It LANDED. We shall not speak of it. Again!");
        state.asked = 0;
        state.thrown = 0;
        state.next = 0.8;
    }
    state.was_struck = ball.struck_recently;
    state
}

fn fire(state, bodies) {
    let bellows = body_of(bodies, "arena_bellows");
    if bellows == () { return state; }
    if bellows.struck_recently && !state.was_struck {
        state.heat = min(state.heat + 0.36, 2.0);
        this.command("world.sound kitchen.bellows");
        this.command(`fire.flare arena_stove ${min(state.heat + 0.5, 2.0)} 0.3`);
    }
    state.was_struck = bellows.struck_recently;
    state.heat = max(state.heat - this.dt * (0.26 + 0.05 * state.level), 0.0);
    if state.heat >= global::GREEN_LOW && state.heat <= global::GREEN_HIGH {
        // Full marks for two thirds of the round in the green.
        state.points = min(state.points + this.dt * 10.0 / (global::SECONDS[2] * 0.66), 10.0);
    }
    if state.beat <= 0.0 {
        this.command(`set_piece.turn arena_needle ${-120.0 + state.heat * 120.0} 0.1`);
        this.command(`fire.set arena_stove ${state.heat} 0.1`);
    }
    state
}

fn service(state, bodies) {
    let cooks = bodies.filter(|body| body.driven && body.alive);
    let who = judges(state.level);
    for cook in cooks {
        let feet = cook.position[1] + cook.size[1] * 0.5;
        if !state.carrying {
            if feet > global::FLOOR - 60.0 && abs(cook.position[0] - global::STOVE_X) < 46.0 {
                state.carrying = true;
                this.command("set_piece.show arena_bowl_ready false");
                this.command("world.sound kitchen.bowl");
            }
            continue;
        }
        if abs(feet - global::DECK) > 24.0 { continue; }
        for n in who {
            if (state.served & (1 << n)) != 0 || abs(cook.position[0] - global::SEATS[n]) > 34.0 { continue; }
            state.served = state.served | (1 << n);
            state.carrying = false;
            // A bowl is worth more while it is hot.
            state.points = min(state.points + 2.4 + 1.2 * state.left / global::SECONDS[3], 10.0);
            this.command("world.sound kitchen.bowl");
            this.command(`set_piece.show arena_bowl_${n + 1} true`);
            this.command(`set_piece.show arena_lamp_${n + 1} false`);
            this.command(`actor.pose ${global::RIVALS[n]} happy hold`);
            let left = who.filter(|other| (state.served & (1 << other)) == 0).len();
            if left == 0 { state.left = 0.0; } else { this.command("set_piece.show arena_bowl_ready true"); }
            break;
        }
    }
    state
}

// ---- The verdict: what each judge says, then the two scores. ----
fn verdict(state) {
    let rival = global::RIVALS[state.level - 1];
    let won = state.cook >= state.rival;
    let beats = [pan(758.0, 236.0, 0.9, 1.1), sound("show.drumroll"), wait(1.0)];
    let turn = 0;
    for n in judges(state.level) {
        // A judge gives a number near a quarter of the score. The three do
        // not agree, and the gauge has the truth.
        let given = min(max(state.cook / 4.0 + [0.4, -0.5, 0.1][turn], 1.0), 10.0).round().to_int();
        beats += [
            run(`actor.pose ${global::RIVALS[n]} ${if given >= 6 { "happy" } else { "think" }} hold`),
            sound("show.panel_slide"),
            banner(`${global::NAMES[n]}: ${given}`, 1.1),
        ];
        turn += 1;
    }
    beats += [
        pan(1010.0, 330.0, 0.8, 1.3),
        sound("show.reveal_crash"),
        banner(`YOU ${tenth(state.cook)}   ${global::NAMES[state.level - 1]} ${tenth(state.rival)}`, 2.6),
        sound(if won { "show.crowd_cheer" } else { "show.crowd_aww" }),
    ];
    if won { beats.push(flag(`arena_beat_${state.level}`, true)); }
    beats += [
        flag(if won { "arena_won" } else { "arena_lost" }, true),
        flag(`arena_call_${state.level}`, false),
        flag("arena_on", false),
        pan(208.0, 470.0, 0.8, 1.0),
        run(`actor.pose npc_quison ${if won { "celebrate" } else { "talk" }} loop`),
        wait(0.8),
        // The cook is on the gallery, out of earshot. He calls them down, and
        // the rest is said when they talk to him (`noodle_arena__verdict`).
        speech("npc_quison", if won && state.level == 5 {
            "Beaten? In MY arena? ...You. Up there. Come down here. And bring the BOWL."
        } else if won {
            "The honour is YOURS! Come down, come down, and take your purse!"
        } else {
            "It was... food. Come down here. We will talk about the food."
        }),
        run("actor.release npc_quison"),
        release(0.6),
        wait(0.6),
    ];
    this.scene("kitchen_arena_verdict", beats);
}

fn send_home(level) {
    for n in 0..4 { this.command(`actor.release ${global::RIVALS[n]}`); }
    if level <= 4 { this.command(`actor.walk_to ${global::RIVALS[level - 1]} arena_seat_${level} goes_on_its_way`); }
}

fn contest() {
    let room = this.trigger;
    let flags = room.flags;
    let bodies = room.bodies;
    let state = this.state.contest;
    let dt = this.dt;

    if room.busy { return; }

    // The room is new: hide what a contest shows, and bring the bellows.
    if state.ticket == 0 {
        this.put_away();
        state = this.create(state, global::BELLOWS, "arena_bellows", [640.0, global::FLOOR - 28.0]);
        this.state.contest = state;
        return;
    }

    if state.phase == global::IDLE {
        // A contest that the cook walked out of: the room was built again.
        if "arena_on" in flags {
            this.command("world.set_flag arena_on false");
            for n in 1..=5 { if `arena_call_${n}` in flags { this.command(`world.set_flag arena_call_${n} false`); } }
            this.state.contest = state;
            return;
        }
        for n in 1..=5 {
            if !(`arena_call_${n}` in flags) { continue; }
            state.phase = global::TITLE;
            state.round = 1;
            state.level = n;
            state.cook = 0.0;
            state.rival = 0.0;
            state.left = 0.4;
            state.titled = false;
            // The rounds of two contests differ: the seed goes on from the last.
            state.seed = state.seed * 7 % 1000003 + 7919 * n + 11;
            this.put_away();
            let beats = [
                flag("arena_on", true),
                pan(208.0, 470.0, 0.8, 0.9),
                run("actor.pose npc_quison taunt hold"),
                wait(0.6),
                sound("kitchen.gong"),
                banner("TO THE KITCHENS!", 1.6),
            ];
            if n <= 4 {
                beats.push(run(`actor.walk_to ${global::RIVALS[n - 1]} arena_counter goes_on_its_way`));
            }
            beats += [
                pan(if n <= 4 { 860.0 } else { 208.0 }, if n <= 4 { 236.0 } else { 470.0 }, 0.9, 1.0),
                sound("show.reveal_crash"),
                banner(`YOUR RIVAL: ${global::NAMES[n - 1]}`, 2.0),
                run("actor.release npc_quison"),
                release(0.7),
                wait(0.7),
            ];
            this.scene("kitchen_arena_opening", beats);
            break;
        }
        this.state.contest = state;
        return;
    }

    if "arena_quit" in flags {
        this.command("world.set_flag arena_quit false");
        this.command("world.set_flag arena_on false");
        this.command(`world.set_flag arena_call_${state.level} false`);
        state = this.clear_food(state);
        this.put_away();
        this.send_home(state.level);
        state.phase = global::IDLE;
        this.state.contest = state;
        return;
    }

    let rival = global::RIVALS[state.level - 1];
    let index = state.round - 1;
    state.left -= dt;
    state.beat = if state.beat <= 0.0 { 0.1 } else { state.beat - dt };

    if state.phase == global::TITLE {
        if state.left <= 0.0 {
            if !state.titled {
                // The title goes up once, and the round starts when it goes.
                this.title(global::TITLES[index], 2.0);
                this.say("npc_quison", global::ORDERS[index]);
                this.command("set_piece.slide arena_timer 0 0 0.6");
                if state.round == 3 { this.command("set_piece.turn arena_needle -60 0.6"); }
                state.titled = true;
                state.left = 2.4;
            } else {
                state = roll(state);
                state.rival_round = min(max(global::SKILL[state.level - 1] + (drawn(state) - 0.5) * 1.8, 0.0), 10.0);
                state.titled = false;
                state.points = 0.0;
                state.asked = 0;
                state.thrown = 0;
                state.next = 0.0;
                state.was_struck = false;
                state.heat = 0.5;
                state.served = 0;
                state.carrying = false;
                state.left = global::SECONDS[index];
                state.phase = global::PLAY;
                this.command(`set_piece.slide arena_timer 0 ${-global::NOODLE_LENGTH} ${state.left}`);
                this.command(`actor.pose ${rival} ${if state.level == 5 { "interact" } else { "item_swing" }} loop`);
                if state.round == 4 {
                    this.command("set_piece.show arena_bowl_ready true");
                    for n in judges(state.level) { this.command(`set_piece.show arena_lamp_${n + 1} true`); }
                }
            }
        }
        this.state.contest = state;
        return;
    }

    if state.phase == global::PLAY {
        if state.round == 1 { state = this.board(state, bodies); }
        else if state.round == 2 { state = this.dough(state, bodies); }
        else if state.round == 3 { state = this.fire(state, bodies); }
        else { state = this.service(state, bodies); }
        if state.beat <= 0.0 {
            let done = 1.0 - max(state.left, 0.0) / global::SECONDS[index];
            this.gauge(state.cook + state.points, state.rival + state.rival_round * done, 0.1);
        }
        if state.left <= 0.0 {
            state.cook += state.points;
            state.rival += state.rival_round;
            this.gauge(state.cook, state.rival, 0.4);
            state = this.clear_food(state);
            this.command(`actor.release ${rival}`);
            this.title("TIME!", 1.2);
            this.command("world.sound kitchen.gong");
            if state.points >= 7.0 { this.command("world.sound show.crowd_cheer"); }
            state.phase = global::REST;
            state.left = 1.8;
        }
        this.state.contest = state;
        return;
    }

    if state.phase == global::REST {
        if state.left <= 0.0 {
            if state.round < 4 {
                state.round += 1;
                state.phase = global::TITLE;
                state.left = 0.0;
            } else {
                this.verdict(state);
                state.phase = global::VERDICT;
                state.left = 0.5;
            }
        }
        this.state.contest = state;
        return;
    }

    // The scene of the verdict is over (the room was busy while it played).
    if state.left <= 0.0 {
        this.put_away();
        this.send_home(state.level);
        state.phase = global::IDLE;
    }
    this.state.contest = state;
}
