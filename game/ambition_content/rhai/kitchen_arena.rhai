import "show.rhai" as acts;
import "ambition/std.rhai" as std;
// The Kitchen Arena of Brothlehem (`noodle_village/make_specs.py`
// `kitchen_arena`): a cooking contest of four rounds, fought with the moves
// that a body already has. Yarn (`noodle.yarn` `noodle_quison`) calls a rival;
// this room story runs the rounds, keeps the scores and stages the verdict.
//
// The rounds that any cook can ask for:
//   1 THE BOARD   vegetables fly up. Cut them in the air. A cut noodle is a fault.
//   2 THE DOUGH   strike the ball of dough. It must not land.
//   3 THE FIRE    strike the bellows. Keep the needle in the green.
//   4 THE SERVICE take a bowl from the stove to each judge on the gallery.
// And one that belongs to each rival:
//   5 THE OIL     three pans. Strike each when its fritter is golden.
//   6 THE PULL    run a noodle from post to post, and jump the cheese wheels.
//   7 THE GOLD    catch the gold leaf as it falls, and not the soot.
//   8 THE LAYERS  strike the bell to drop a layer of cake on the stack.
//   9 THE SECRET INGREDIENT  cut only what the chairman calls.
// A contest has four of them (`MENUS`), each worth ten. The rival has a score
// for each round too, and the gauge on the west wall shows both.
//
// The four metal cooks sit on the gallery. The one who is called goes to the
// counter at its east end, and the other three are the judges.
//
// Flags it reads: `arena_call_N` (the rival, 1 to 5), `arena_quit`, and
// `arena_try_N` (practice of round N, 1 to 9, with no rival and no verdict).
// Flags it writes: `arena_on` (a contest runs), `arena_beat_N`, `arena_won`,
// `arena_lost` (the verdict, for the talk that follows).

const RIVALS = ["npc_noodle_fe_lafel", "npc_noodle_al_dente", "npc_noodle_au_gratin", "npc_noodle_ti_ramisu", "npc_quison"];
const NAMES = ["FE LAFEL", "AL DENTE", "AU GRATIN", "TI RAMISU", "CHAIRMAN QUISON"];
// How well each rival cooks: the middle of its score for a round.
const SKILL = [4.6, 5.5, 6.4, 7.2, 8.2];
// The four rounds that each rival asks for. Quison serves three of his cooks'
// own rounds, and another three the next time (`kind_of`); then his.
const MENUS = [[1, 5, 2, 4], [1, 6, 3, 4], [2, 7, 1, 4], [3, 8, 1, 4], [5, 6, 7, 9]];
// By the number of the round.
const TITLES = ["THE BOARD", "THE DOUGH", "THE FIRE", "THE SERVICE",
                "THE OIL", "THE PULL", "THE GOLD", "THE LAYERS", "THE SECRET INGREDIENT"];
const ORDERS = [
    "Cut the vegetables! NEVER the noodles! A long noodle is a long life!",
    "Strike the dough! Keep it in the air! Dough that lands is a pancake!",
    "The bellows! Keep my needle in the green!",
    "Take a bowl from the stove to each judge! Quickly! Noodles go soft!",
    "Three pans! Strike each one when it is GOLDEN! Not pale! Not black! GOLDEN!",
    "Pull the noodle, post to post! Two! Four! EIGHT! And mind the cheese!",
    "Gold leaf, from heaven! Catch it! But not the soot. The soot is just soot.",
    "Strike the bell and drop the layer! A cake must stand up straight, like a cook!",
    "I will call ONE ingredient. Cut that one! ONLY that one! Are you listening?",
];
const SECONDS = [22.0, 20.0, 20.0, 26.0, 22.0, 24.0, 22.0, 24.0, 24.0];

// The food of the board. The last is the one that must not be cut.
const FOODS = ["arena_carrot", "arena_daikon", "arena_eggplant", "arena_leek", "arena_onion", "arena_pepper",
               "arena_cucumber", "arena_cabbage", "arena_udon_nest"];
const CALLS = ["CARROT!", "DAIKON!", "EGGPLANT!", "LEEK!", "ONION!", "PEPPER!", "CUCUMBER!", "CABBAGE!"];
const NOODLE = 8;
// No food is called for.
const NOTHING = 99;
// The other things that the room makes, numbered after the food.
// Widths at the standing height of the food and the tools, in slot order.
const WIDTHS = [20.276, 39.103, 37.655, 26.793, 28.0, 36.522, 51.830, 34.759, 55.263,
                52.5, 95.2, 114.605, 114.605, 114.605, 41.067];
const DOUGH = 9;
const BELLOWS = 10;
const PAN = 11;
const BELL = 14;

// The room, in its own pixels (`make_specs.py`).
const FLOOR = 592.0;
const DECK = 304.0;
const STOVE_X = 788.0;
const SEATS = [560.0, 668.0, 776.0, 884.0];
// The pointers of the gauge climb this far for a full score of forty.
const GAUGE_CLIMB = 288.0;
const NOODLE_LENGTH = 236.0;
const PANS = [480.0, 1010.0, 1130.0];
const POSTS = [470.0, 1000.0];
// The middle of the cake, and how far a layer swings from it.
const CAKE_X = 1040.0;
const SWING = 130.0;
const LAYERS = 8;
// Pieces that move freely are authored with their middle here.
const HOME = [700.0, 330.0];
const LEAVES = 8;
const SOOTS = 3;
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
                // The body that carries the bowl or the noodle. Empty: nobody.
                #{ tag: 16, name: "carrier", kind: "text 128" },
                // The number of the next creation request.
                #{ tag: 17, name: "ticket", kind: "u32" },
                // Seconds to the next time that the gauges move.
                #{ tag: 18, name: "beat", kind: "f32" },
                // This round's title went up.
                #{ tag: 19, name: "titled", kind: "bool" },
                // What the room made, by its number: the way to take it out.
                #{ tag: 20, name: "made", kind: #{ seq: 16, of: "opt object" } },
                // The number of the round in `TITLES`.
                #{ tag: 21, name: "kind", kind: "u32" },
                // Which of the cooks' rounds Quison leaves out this time.
                #{ tag: 22, name: "omit", kind: "u32" },
                // For the round that is on: how many are done, and what is wanted.
                #{ tag: 23, name: "count", kind: "u32" },
                #{ tag: 24, name: "want", kind: "u32" },
                // For the round that is on: a pair for each moving thing.
                #{ tag: 25, name: "things", kind: #{ seq: 16, of: "vec2" } },
                // The one round of a practice. Zero in a contest.
                #{ tag: 26, name: "only", kind: "u32" },
            ] },
        ],
        entries: [
            #{ key: "contest", phase: "actor_think",
               trigger: #{ port: "story_tick", selector: "noodle_village_kitchen_arena" },
               writes: ["kitchen_arena.contest"],
               requests: ["story_command", "play_cutscene", "create_breakables", "object_push", "speech_bubble", "caption", "retire_creation"], limit: 96 },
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
    let text = std::sequence(beats);
    this.requests.push(request("play_cutscene", #{ id: id, scene: text }));
}
fn pan(x, y, seconds, zoom) { `CameraPan(target: (${x}, ${y}), seconds: ${seconds}, zoom: Some(${zoom}))` }
fn flag(id, on) { `SetFlag(id: "${id}", on: ${on})` }
fn speech(character, text) { `Dialogue(speaker_character_id: "${character}", text: "${text}")` }
fn banner(text, seconds) { `Banner(text: "${text}", seconds: ${seconds})` }

// Make the thing of number `k`.
fn create(state, k, form, at) {
    state.ticket += 1;
    let food = form in global::FOODS;
    let loose = food || k == global::DOUGH;
    let height = if loose { 42.0 } else { 56.0 };
    let piece = #{ key: form, look: form, at: [at[0], at[1] + 15.0 - height * 0.5], size: [global::WIDTHS[k], height],
                   collision: "none", unbreakable: !food };
    if loose { piece.loose = #{ gravity: 1450.0 / 1400.0, mass: if food { 1.0 } else { 0.6 } }; }
    if food { piece.fracture = "sever"; }
    this.requests.push(request("create_breakables", #{
        reply: #{ request: state.ticket * 16 + k, selector: "ambition::kitchen_arena/made" },
        objects: [piece],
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
// The seed of a contest that starts at `tick`. The room forgets the last one
// when it is built again, so the tick is what makes two contests differ.
fn seeded(last, n, tick) { (last * 7 + tick * 40503) % 1000003 + 7919 * n + 11 }
fn drawn(state) { state.seed.to_float() / 2147483647.0 }

// `bits` with `bit` off.
fn without(bits, bit) { if (bits & bit) != 0 { bits - bit } else { bits } }

fn tenth(x) { let v = (x * 10.0).round() / 10.0; `${v}` }

fn toss(piece, across, up) {
    this.requests.push(request("object_push", #{ object: piece.object, velocity: [across, -up] }));
}

fn piece_of(props, key) {
    let found = props.filter(|piece| piece.key == key);
    if found.is_empty() { () } else { found[0] }
}

// The thing that was carried is loose: its carrier is dead or gone.
fn lost(state, cooks) {
    if state.carrier == "" { return false; }
    for cook in cooks { if cook.id == state.carrier { return false; } }
    true
}

// The judges: the first three cooks who do not compete.
fn judges(level) {
    let who = [];
    for n in 0..4 { if n + 1 != level && who.len() < 3 { who.push(n); } }
    who
}

// The number of the round that is `state.round` in this contest.
fn kind_of(state) {
    if state.only > 0 { return state.only; }
    let kind = global::MENUS[state.level - 1][state.round - 1];
    // Quison's three come from 5, 6, 7 and 8, in order, with one left out.
    if state.level == 5 && state.round < 4 && kind - 5 >= state.omit { kind + 1 } else { kind }
}

// How far a slide has gone at `t`, as the room eases it.
fn eased(t) { let u = min(max(t, 0.0), 1.0); u * u * (3.0 - 2.0 * u) }

fn show(name, on) { this.requests.push(std::command(`set_piece.show ${name} ${on}`)); }
// Put the middle of a free piece at a place, now.
fn place(name, x, y) { this.requests.push(std::command(`set_piece.slide ${name} ${x - global::HOME[0]} ${y - global::HOME[1]} 0`)); }
// A thing in the hands of a cook.
fn hold(name, cook) { this.place(name, cook.position[0], cook.position[1] - cook.size[1] * 0.5 - 14.0); }

fn gauge(cook, rival, seconds) {
    let climb = |score| -min(max(score, 0.0), 40.0) / 40.0 * global::GAUGE_CLIMB;
    this.requests.push(std::command(`set_piece.slide arena_marker_cook 0 ${climb.call(cook)} ${seconds}`));
    this.requests.push(std::command(`set_piece.slide arena_marker_rival 0 ${climb.call(rival)} ${seconds}`));
}

// The room as it is with no contest.
fn put_away() {
    this.gauge(0.0, 0.0, 0.6);
    this.requests.push(std::command("set_piece.slide arena_timer 0 0 0.6"));
    this.requests.push(std::command("set_piece.turn arena_needle -96 0.5"));
    this.requests.push(std::command("fire.set arena_stove 0.4 1"));
    this.requests.push(std::command("set_piece.show arena_bowl_ready false"));
    for rival in global::RIVALS { this.requests.push(std::command(`actor.release ${rival}`)); }
    for n in 1..=4 {
        this.requests.push(std::command(`set_piece.show arena_lamp_${n} false`));
        this.requests.push(std::command(`set_piece.show arena_bowl_${n} false`));
    }
    this.clear_table();
}

// Hide what only one round shows.
fn clear_table() {
    for name in ["arena_bowl_held", "arena_post_1", "arena_post_2", "arena_skein", "arena_wheel_1", "arena_wheel_2",
                 "arena_stand", "arena_rail", "arena_order"] { this.show(name, false); }
    for n in 1..=6 { this.show(`arena_strands_${n}`, false); }
    for n in 1..=3 { for look in ["raw", "gold", "burnt"] { this.show(`arena_fry_${n}_${look}`, false); } }
    for n in 1..=global::LEAVES { this.show(`arena_leaf_${n}`, false); }
    for n in 1..=global::SOOTS { this.show(`arena_soot_${n}`, false); }
    for n in 1..=global::LAYERS {
        this.show(`arena_layer_${n}`, false);
        this.requests.push(std::command(`set_piece.turn arena_layer_${n} 0 0`));
    }
    for k in 0..8 { this.show(`arena_card_${k}`, false); }
    this.show("arena_dial", true);
    this.show("arena_needle", true);
}

// Set the room for the round that starts.
fn lay_table(state) {
    state.count = 0;
    state.want = global::NOTHING;
    state.things = [];
    for n in 0..16 { state.things.push([0.0, 0.0]); }
    switch state.kind {
        5 => {
            for n in 0..3 {
                state = this.create(state, global::PAN + n, `arena_pan_${n + 1}`, [global::PANS[n], global::FLOOR - 28.0]);
                // The three do not start together.
                state.things[n] = [-0.4 - 0.8 * n, 1.0];
            }
        }
        6 => {
            for name in ["arena_post_1", "arena_post_2", "arena_wheel_1", "arena_wheel_2"] { this.show(name, true); }
            state.things[0] = [330.0, 150.0 + 14.0 * state.level];
            state.things[1] = [1210.0, -(178.0 + 14.0 * state.level)];
            // The first end of the noodle hangs on the west post.
            state.want = 0;
        }
        7 => { for n in 0..(global::LEAVES + global::SOOTS) { state.things[n] = [0.0, -1.0]; } }
        8 => {
            for name in ["arena_dial", "arena_needle"] { this.show(name, false); }
            for name in ["arena_stand", "arena_rail"] { this.show(name, true); }
            state = this.create(state, global::BELL, "arena_bell", [900.0, global::FLOOR - 28.0]);
            state.things[0] = [-0.5, -1.0];
            state.things[1] = [0.0, 1.3];
        }
        9 => this.show("arena_order", true),
        _ => (),
    }
    state
}

fn clear_food(state) {
    for k in 0..=global::BELL { if k != global::BELLOWS { state = this.sweep(state, k); } }
    state
}

// ---- The rounds. Each takes the state and gives it back. ----

// The food that is in the air: throw what is new, find what was cut, and take
// out what fell. `cut` has the numbers of the food that was cut on this tick.
fn fly(state, props) {
    let cut = [];
    for k in 0..global::FOODS.len() {
        let bit = 1 << k;
        if (state.asked & bit) == 0 { continue; }
        let form = global::FOODS[k];
        let food = piece_of(props, form);
        if (state.thrown & bit) == 0 {
            if food == () { continue; }
            // Throw it straight up. Each lane must stay clear of the others.
            state = roll(state);
            let up = 740.0 + drawn(state) * 170.0;
            this.toss(food, 0.0, up);
            state.thrown = state.thrown | bit;
        } else if food == () || !food.alive {
            // Cut. The prop stays until its halves have flown; then it goes, so
            // that the same food can come again.
            if (state.thrown & (bit << 16)) == 0 {
                state.thrown = state.thrown | (bit << 16);
                cut.push(k);
                state.things[k] = [0.5, 0.0];
            }
            state.things[k] = [state.things[k][0] - this.dt, 0.0];
            if food == () || state.things[k][0] <= 0.0 {
                state = this.sweep(state, k);
                state.asked = without(state.asked, bit);
                state.thrown = without(without(state.thrown, bit), bit << 16);
            }
        } else if food.on_ground {
            state = this.sweep(state, k);
            state.asked = without(state.asked, bit);
            state.thrown = without(state.thrown, bit);
        }
    }
    #{ state: state, cut: cut }
}

fn noodle_cut() {
    this.say("npc_quison", "THE NOODLE! You have shortened a LIFE!");
    this.requests.push(std::command("world.sound show.crowd_aww"));
}

fn board(state, props) {
    let flown = this.fly(state, props);
    state = flown.state;
    for k in flown.cut {
        if k == global::NOODLE {
            state.points = max(state.points - 1.5, 0.0);
            this.noodle_cut();
        } else {
            state.points = min(state.points + 0.75, 10.0);
            this.requests.push(std::command("world.sound kitchen.chop"));
        }
    }
    state.next -= this.dt;
    if state.next <= 0.0 && state.left > 1.6 {
        state = roll(state);
        let k = if drawn(state) < 0.12 + 0.03 * state.level { global::NOODLE } else {
            state = roll(state);
            (drawn(state) * 8.0).to_int() % 8
        };
        let bit = 1 << k;
        if (state.asked & bit) == 0 && piece_of(props, global::FOODS[k]) == () {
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

fn dough(state, props, bodies) {
    let ball = piece_of(props, "arena_dough");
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
        this.toss(ball, 0.0, 420.0);
        state.thrown = 1;
        state.was_struck = false;
        return state;
    }
    if ball.struck_recently && !state.was_struck {
        // Each blow uses one draw from the contest seed, including blows after full marks.
        state = roll(state);
        // Let the dough travel a few pixels away from the nearest cook on each arc.
        let offset = 0.0;
        for cook in bodies {
            if cook.driven && cook.alive {
                let dx = ball.position[0] - cook.position[0];
                if offset == 0.0 || abs(dx) < abs(offset) { offset = dx; }
            }
        }
        let across = if offset >= 0.0 { 4.0 } else { -4.0 };
        this.toss(ball, across, 640.0 + 20.0 * state.level);
        this.requests.push(std::command("world.sound kitchen.dough"));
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

fn fire(state, props) {
    let bellows = piece_of(props, "arena_bellows");
    if bellows == () { return state; }
    if bellows.struck_recently && !state.was_struck {
        state.heat = min(state.heat + 0.36, 2.0);
        this.requests.push(std::command("world.sound kitchen.bellows"));
        this.requests.push(std::command(`fire.flare arena_stove ${min(state.heat + 0.5, 2.0)} 0.3`));
    }
    state.was_struck = bellows.struck_recently;
    state.heat = max(state.heat - this.dt * (0.24 + 0.025 * state.level), 0.0);
    if state.heat >= global::GREEN_LOW && state.heat <= global::GREEN_HIGH {
        // Full marks for two thirds of the round in the green.
        state.points = min(state.points + this.dt * 10.0 / (global::SECONDS[2] * 0.66), 10.0);
    }
    if state.beat <= 0.0 {
        this.requests.push(std::command(`set_piece.turn arena_needle ${-120.0 + state.heat * 120.0} 0.1`));
        this.requests.push(std::command(`fire.set arena_stove ${state.heat} 0.1`));
    }
    state
}

fn service(state, bodies) {
    let cooks = bodies.filter(|body| body.driven && body.alive);
    let who = judges(state.level);
    if lost(state, cooks) {
        state.carrier = "";
        this.show("arena_bowl_held", false);
        this.requests.push(std::command("set_piece.show arena_bowl_ready true"));
    }
    for cook in cooks {
        let feet = cook.position[1] + cook.size[1] * 0.5;
        if state.carrier == "" {
            if feet > global::FLOOR - 60.0 && abs(cook.position[0] - global::STOVE_X) < 46.0 {
                state.carrier = cook.id;
                this.requests.push(std::command("set_piece.show arena_bowl_ready false"));
                this.hold("arena_bowl_held", cook);
                this.show("arena_bowl_held", true);
                this.requests.push(std::command("world.sound kitchen.bowl"));
            }
            continue;
        }
        if state.carrier != cook.id { continue; }
        this.hold("arena_bowl_held", cook);
        if abs(feet - global::DECK) > 24.0 { continue; }
        for n in who {
            if (state.served & (1 << n)) != 0 || abs(cook.position[0] - global::SEATS[n]) > 34.0 { continue; }
            state.served = state.served | (1 << n);
            state.carrier = "";
            this.show("arena_bowl_held", false);
            // A bowl is worth more while it is hot.
            state.points = min(state.points + 2.4 + 1.2 * state.left / global::SECONDS[3], 10.0);
            this.requests.push(std::command("world.sound kitchen.bowl"));
            this.requests.push(std::command(`set_piece.show arena_bowl_${n + 1} true`));
            this.requests.push(std::command(`set_piece.show arena_lamp_${n + 1} false`));
            this.requests.push(std::command(`actor.pose ${global::RIVALS[n]} happy hold`));
            let left = who.filter(|other| (state.served & (1 << other)) == 0).len();
            if left == 0 { state.left = 0.0; } else { this.requests.push(std::command("set_piece.show arena_bowl_ready true")); }
            break;
        }
    }
    state
}

// Fe Lafel's. A pair for each pan: the seconds that the fritter is in the oil,
// and the second at which it is golden. Below zero the pan is empty.
fn oil(state, props) {
    let golden = 1.55 - 0.1 * state.level;
    for n in 0..3 {
        let pan = piece_of(props, `arena_pan_${n + 1}`);
        let was = state.things[n][0];
        let ready = state.things[n][1];
        let now = was + this.dt;
        let look = |t| if t < 0.0 { "" } else if t < ready { "raw" } else if t < ready + golden { "gold" } else { "burnt" };
        let fry = `arena_fry_${n + 1}`;
        let bit = 1 << n;
        let struck = pan != () && pan.struck_recently;
        let blow = struck && (state.served & bit) == 0;
        state.served = if struck { state.served | bit } else { without(state.served, bit) };
        if was < 0.0 && now >= 0.0 {
            // The next one goes in.
            for other in ["raw", "gold", "burnt"] {
                this.show(`${fry}_${other}`, other == "raw");
                this.requests.push(std::command(`set_piece.slide ${fry}_${other} 0 0 0`));
            }
            state = roll(state);
            ready = 1.5 + 1.7 * drawn(state);
            this.requests.push(std::command("world.sound kitchen.bellows"));
        } else if was >= 0.0 && blow {
            let done = look.call(was);
            if done == "gold" {
                state.points = min(state.points + 1.0, 10.0);
                this.requests.push(std::command("world.sound kitchen.bowl"));
            } else {
                if done == "raw" { this.say("npc_quison", "PALE! It is still a bean!"); }
                this.requests.push(std::command("world.sound kitchen.dough"));
            }
            // It flies out of the pan.
            this.requests.push(std::command(`set_piece.slide ${fry}_${done} ${if n == 0 { 40 } else { -40 }} -150 0.4`));
            now = -0.55;
        } else if was >= 0.0 && look.call(now) != look.call(was) {
            this.show(`${fry}_${look.call(was)}`, false);
            this.show(`${fry}_${look.call(now)}`, true);
            if look.call(now) == "burnt" { this.requests.push(std::command("world.sound show.crowd_aww")); }
        } else if now > ready + golden + 1.1 {
            this.show(`${fry}_burnt`, false);
            now = -0.3;
        }
        state.things[n] = [now, ready];
    }
    state
}

// Al Dente's. The first two pairs are the wheels: where, and how fast. `want`
// is the post to touch next, and `count` is how often the noodle is doubled.
fn pull(state, bodies) {
    for n in 0..2 {
        let x = state.things[n][0] + state.things[n][1] * this.dt;
        let speed = state.things[n][1];
        if x < 312.0 { x = 312.0; speed = abs(speed); }
        if x > 1230.0 { x = 1230.0; speed = -abs(speed); }
        state.things[n] = [x, speed];
        this.place(`arena_wheel_${n + 1}`, x, global::FLOOR - 24.0);
        this.requests.push(std::command(`set_piece.turn arena_wheel_${n + 1} ${(x * 2.6) % 360.0} 0`));
    }
    state.next -= this.dt;
    let cooks = bodies.filter(|body| body.driven && body.alive);
    if lost(state, cooks) {
        state.carrier = "";
        state.want = 1 - state.want;
        this.show("arena_skein", false);
    }
    for cook in cooks {
        let x = cook.position[0];
        let feet = cook.position[1] + cook.size[1] * 0.5;
        let carries = state.carrier == cook.id;
        if carries { this.hold("arena_skein", cook); }
        if state.next <= 0.0 && feet > global::FLOOR - 34.0 && (abs(x - state.things[0][0]) < 30.0 || abs(x - state.things[1][0]) < 30.0) {
            // A wheel: the noodle slips, and the cook goes back for its end.
            this.requests.push(std::command(`actor.push ${cook.form} ${if x < 740.0 { 120 } else { -120 }} -260`));
            this.requests.push(std::command("world.sound kitchen.dough"));
            state.next = 1.0;
            if carries {
                state.carrier = "";
                state.want = 1 - state.want;
                this.show("arena_skein", false);
                this.say("npc_quison", "It SLIPPED! Back to the post!");
            }
            continue;
        }
        if state.carrier != "" && !carries { continue; }
        if abs(x - global::POSTS[state.want]) > 30.0 || feet < global::FLOOR - 120.0 { continue; }
        if carries {
            state.count += 1;
            state.points = min(state.points + 10.0 / 7.0, 10.0);
            if state.count <= 6 {
                this.show(`arena_strands_${state.count}`, true);
                this.say("npc_quison", ["ONE!", "TWO!", "FOUR!", "EIGHT!", "SIXTEEN!", "THIRTY-TWO!"][state.count - 1]);
            }
            this.requests.push(std::command("world.sound kitchen.chop"));
        } else {
            state.carrier = cook.id;
            this.hold("arena_skein", cook);
            this.show("arena_skein", true);
            this.requests.push(std::command("world.sound kitchen.dough"));
        }
        state.want = 1 - state.want;
    }
    state
}

// Au Gratin's. A pair for each leaf and then each flake of soot: the middle of
// its sway, and its height. A height below zero is one that waits.
fn gold(state, bodies) {
    let cooks = bodies.filter(|body| body.driven && body.alive);
    for n in 0..(global::LEAVES + global::SOOTS) {
        let y = state.things[n][1];
        if y < 0.0 { continue; }
        let leaf = n < global::LEAVES;
        let name = if leaf { `arena_leaf_${n + 1}` } else { `arena_soot_${n + 1 - global::LEAVES}` };
        y += this.dt * (84.0 + 8.0 * state.level + 13.0 * (n % 3));
        let x = state.things[n][0] + 46.0 * sin(y / 32.0 + n * 2.0);
        let caught = cooks.some(|cook| abs(cook.position[0] - x) < 30.0 && abs(cook.position[1] - y) < cook.size[1] * 0.5 + 12.0);
        if caught {
            if leaf {
                state.points = min(state.points + 0.62, 10.0);
                state.count += 1;
                this.requests.push(std::command("world.sound kitchen.bowl"));
            } else {
                state.points = max(state.points - 0.9, 0.0);
                this.requests.push(std::command("world.sound show.crowd_aww"));
                this.say("npc_quison", "That is SOOT!");
            }
        }
        if caught || y > global::FLOOR - 14.0 {
            this.show(name, false);
            y = -1.0;
        } else {
            this.place(name, x, y);
        }
        state.things[n] = [state.things[n][0], y];
    }
    state.next -= this.dt;
    if state.next <= 0.0 && state.left > 1.5 {
        state = roll(state);
        let soot = drawn(state) < 0.16 + 0.03 * state.level;
        let first = if soot { global::LEAVES } else { 0 };
        let last = if soot { global::LEAVES + global::SOOTS } else { global::LEAVES };
        for n in first..last {
            if state.things[n][1] >= 0.0 { continue; }
            state = roll(state);
            let base = 370.0 + 800.0 * drawn(state);
            state.things[n] = [base, 336.0];
            let name = if soot { `arena_soot_${n + 1 - global::LEAVES}` } else { `arena_leaf_${n + 1}` };
            this.place(name, base + 46.0 * sin(336.0 / 32.0 + n * 2.0), 336.0);
            this.show(name, true);
            break;
        }
        state.next = 0.62 - 0.03 * state.level;
    }
    state
}

// Ti Ramisu's. The first pair is the swing: its seconds, and the side that it
// goes to. The second is the middle of the top layer, and the length of a swing.
// `count` is the layers that dropped, and `served` the layers that stayed.
fn layers(state, props) {
    let bell = piece_of(props, "arena_bell");
    let struck = bell != () && bell.struck_recently;
    let blow = struck && !state.was_struck;
    state.was_struck = struck;
    if state.count >= global::LAYERS {
        state.left = min(state.left, 0.8);
        return state;
    }
    let layer = `arena_layer_${state.count + 1}`;
    let was = state.things[0][0];
    let side = state.things[0][1];
    let top = state.things[1][0];
    let swing = state.things[1][1];
    let now = was + this.dt;
    if was < 0.0 {
        if now >= 0.0 {
            // The next layer comes out at one end of the rail.
            swing = max(1.35 - 0.07 * state.count - 0.03 * state.level, 0.62);
            this.requests.push(std::command(`set_piece.slide ${layer} ${-side * global::SWING} 0 0`));
            this.show(layer, true);
            this.requests.push(std::command(`set_piece.slide ${layer} ${side * global::SWING} 0 ${swing}`));
            now = 0.0;
        }
    } else if blow {
        let at = side * global::SWING * (2.0 * eased(was / swing) - 1.0);
        let off = at - top;
        let miss = abs(off);
        this.requests.push(std::command("world.sound kitchen.gong"));
        if miss > 72.0 {
            let way = if off > 0.0 { 1.0 } else { -1.0 };
            this.requests.push(std::command(`set_piece.slide ${layer} ${at + way * 50.0} ${global::FLOOR - 24.0 - 364.0} 0.45`));
            this.requests.push(std::command(`set_piece.turn ${layer} ${way * 14.0} 0.45`));
            this.requests.push(std::command("world.sound show.crowd_aww"));
        } else {
            // Close is as good as straight: it settles on the one below.
            if miss < 9.0 {
                at = top;
                state.points = min(state.points + 1.45, 10.0);
                this.title("PERFECT!", 0.7);
                this.requests.push(std::command("world.sound kitchen.bowl"));
            } else {
                state.points = min(state.points + 1.25 * (1.0 - miss / 90.0), 10.0);
                this.requests.push(std::command("world.sound kitchen.dough"));
            }
            state.served += 1;
            top = at;
            this.requests.push(std::command(`set_piece.slide ${layer} ${at} ${global::FLOOR - 30.0 - 24.0 * state.served - 364.0} 0.2`));
        }
        state.count += 1;
        side = -side;
        now = -0.5;
    } else if now >= swing {
        side = -side;
        now = 0.0;
        this.requests.push(std::command(`set_piece.slide ${layer} ${side * global::SWING} 0 ${swing}`));
    }
    state.things[0] = [now, side];
    state.things[1] = [top, swing];
    state
}

// Quison's. `want` is the food that he called, and `count` is 1 while its three
// are in the air and 2 when the right one is cut.
fn secret(state, props) {
    let flown = this.fly(state, props);
    state = flown.state;
    for k in flown.cut {
        if k == state.want {
            state.points = min(state.points + 1.3, 10.0);
            state.count = 2;
            this.requests.push(std::command("world.sound kitchen.chop"));
            this.requests.push(std::command("world.sound kitchen.bowl"));
        } else {
            state.points = max(state.points - 1.0, 0.0);
            if k == global::NOODLE { this.noodle_cut(); } else {
                this.say("npc_quison", "Did I SAY that one?");
                this.requests.push(std::command("world.sound show.crowd_aww"));
            }
        }
    }
    state.next -= this.dt;
    if state.asked != 0 { return state; }
    if state.count > 0 {
        this.show(`arena_card_${state.want}`, false);
        state.want = global::NOTHING;
        state.count = 0;
        state.next = 0.15;
    } else if state.want == global::NOTHING {
        if state.next <= 0.0 && state.left > 2.2 {
            state = roll(state);
            state.want = (drawn(state) * 8.0).to_int() % 8;
            this.show(`arena_card_${state.want}`, true);
            this.say("npc_quison", global::CALLS[state.want]);
            this.requests.push(std::command("world.sound kitchen.bowl"));
            state.next = 0.45;
        }
    } else if state.next <= 0.0 {
        // The one he called and two others, in any order.
        state = roll(state);
        let step = 1 + (drawn(state) * 3.0).to_int() % 3;
        state = roll(state);
        let turn = (drawn(state) * 3.0).to_int() % 3;
        for n in 0..3 {
            let k = (state.want + n * step) % 9;
            let x = 560.0 + 220.0 * ((n + turn) % 3);
            state = this.create(state, k, global::FOODS[k], [x, global::FLOOR - 40.0]);
            state.asked = state.asked | (1 << k);
        }
        state.count = 1;
    }
    state
}

// ---- The verdict: what each judge says, then the two scores. ----
fn verdict(state) {
    let rival = global::RIVALS[state.level - 1];
    let won = state.cook >= state.rival;
    let beats = [pan(758.0, 236.0, 0.9, 1.1), acts::sound("show.drumroll"), acts::wait(1.0)];
    let turn = 0;
    for n in judges(state.level) {
        // A judge gives a number near a quarter of the score. The three do
        // not agree, and the gauge has the truth.
        let given = min(max(state.cook / 4.0 + [0.4, -0.5, 0.1][turn], 1.0), 10.0).round().to_int();
        beats += [
            acts::run(`actor.pose ${global::RIVALS[n]} ${if given >= 6 { "happy" } else { "think" }} hold`),
            acts::sound("show.panel_slide"),
            banner(`${global::NAMES[n]}: ${given}`, 1.1),
        ];
        turn += 1;
    }
    beats += [
        pan(1010.0, 330.0, 0.8, 1.3),
        acts::sound("show.reveal_crash"),
        banner(`YOU ${tenth(state.cook)}   ${global::NAMES[state.level - 1]} ${tenth(state.rival)}`, 2.6),
        acts::sound(if won { "show.crowd_cheer" } else { "show.crowd_aww" }),
    ];
    if won { beats.push(flag(`arena_beat_${state.level}`, true)); }
    beats += [
        flag(if won { "arena_won" } else { "arena_lost" }, true),
        flag(`arena_call_${state.level}`, false),
        flag("arena_on", false),
        pan(208.0, 470.0, 0.8, 1.0),
        acts::run(`actor.pose npc_quison ${if won { "celebrate" } else { "talk" }} loop`),
        acts::wait(0.8),
        // The cook is on the gallery, out of earshot. He calls them down, and
        // the rest is said when they talk to him (`noodle_arena__verdict`).
        speech("npc_quison", if won && state.level == 5 {
            "Beaten? In MY arena? ...You. Up there. Come down here. And bring the BOWL."
        } else if won {
            "The honour is YOURS! Come down, come down, and take your purse!"
        } else {
            "It was... food. Come down here. We will talk about the food."
        }),
        acts::run("actor.release npc_quison"),
        acts::release(0.6),
        acts::wait(0.6),
    ];
    this.scene("kitchen_arena_verdict", beats);
}

fn send_home(level) {
    if level <= 4 { this.requests.push(std::command(`actor.walk_to ${global::RIVALS[level - 1]} arena_seat_${level} goes_on_its_way`)); }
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
            this.requests.push(std::command("world.set_flag arena_on false"));
            for n in 1..=5 { if `arena_call_${n}` in flags { this.requests.push(std::command(`world.set_flag arena_call_${n} false`)); } }
            for n in 1..=9 { if `arena_try_${n}` in flags { this.requests.push(std::command(`world.set_flag arena_try_${n} false`)); } }
            this.state.contest = state;
            return;
        }
        for n in 1..=9 {
            if !(`arena_try_${n}` in flags) { continue; }
            // A cook's own round is as hard as that cook makes it.
            state.level = if n > 4 { n - 4 } else { 2 };
            state.phase = global::TITLE;
            state.round = 1;
            state.only = n;
            state.cook = 0.0;
            state.rival = 0.0;
            state.left = 0.4;
            state.titled = false;
            state.seed = seeded(state.seed, n, this.tick);
            this.put_away();
            this.requests.push(std::command("world.set_flag arena_on true"));
            this.requests.push(std::command(`world.set_flag arena_try_${n} false`));
            this.state.contest = state;
            return;
        }
        for n in 1..=5 {
            if !(`arena_call_${n}` in flags) { continue; }
            state.only = 0;
            state.phase = global::TITLE;
            state.round = 1;
            state.level = n;
            state.cook = 0.0;
            state.rival = 0.0;
            state.left = 0.4;
            state.titled = false;
            state.seed = seeded(state.seed, n, this.tick);
            state = roll(state);
            state.omit = (drawn(state) * 4.0).to_int() % 4;
            this.put_away();
            let beats = [
                flag("arena_on", true),
                pan(208.0, 470.0, 0.8, 0.9),
                acts::run("actor.pose npc_quison taunt hold"),
                acts::wait(0.6),
                acts::sound("kitchen.gong"),
                banner("TO THE KITCHENS!", 1.6),
            ];
            if n <= 4 {
                beats.push(acts::run(`actor.walk_to ${global::RIVALS[n - 1]} arena_counter goes_on_its_way`));
            }
            beats += [
                pan(if n <= 4 { 860.0 } else { 208.0 }, if n <= 4 { 236.0 } else { 470.0 }, 0.9, 1.0),
                acts::sound("show.reveal_crash"),
                banner(`YOUR RIVAL: ${global::NAMES[n - 1]}`, 2.0),
                acts::run("actor.release npc_quison"),
                acts::release(0.7),
                acts::wait(0.7),
            ];
            this.scene("kitchen_arena_opening", beats);
            break;
        }
        this.state.contest = state;
        return;
    }

    if "arena_quit" in flags {
        this.requests.push(std::command("world.set_flag arena_quit false"));
        this.requests.push(std::command("world.set_flag arena_on false"));
        this.requests.push(std::command(`world.set_flag arena_call_${state.level} false`));
        state = this.clear_food(state);
        this.put_away();
        if state.only == 0 { this.send_home(state.level); }
        state.phase = global::IDLE;
        this.state.contest = state;
        return;
    }

    let rival = global::RIVALS[state.level - 1];
    let index = state.kind - 1;
    state.left -= dt;
    state.beat = if state.beat <= 0.0 { 0.1 } else { state.beat - dt };

    if state.phase == global::TITLE {
        if state.left <= 0.0 {
            if !state.titled {
                state.kind = kind_of(state);
                index = state.kind - 1;
                // The title goes up once, and the round starts when it goes.
                this.title(global::TITLES[index], 2.0);
                this.say("npc_quison", global::ORDERS[index]);
                this.requests.push(std::command("set_piece.slide arena_timer 0 0 0.6"));
                if state.kind == 3 { this.requests.push(std::command("set_piece.turn arena_needle -60 0.6")); }
                state.titled = true;
                state.left = 2.4;
            } else {
                state = roll(state);
                state.rival_round = if state.only > 0 { 0.0 } else { min(max(global::SKILL[state.level - 1] + (drawn(state) - 0.5) * 1.8, 0.0), 10.0) };
                state.titled = false;
                state.points = 0.0;
                state.asked = 0;
                state.thrown = 0;
                state.next = 0.0;
                state.was_struck = false;
                state.heat = 0.5;
                state.served = 0;
                state.carrier = "";
                state.left = global::SECONDS[index];
                state = this.lay_table(state);
                state.phase = global::PLAY;
                this.requests.push(std::command(`set_piece.slide arena_timer 0 ${-global::NOODLE_LENGTH} ${state.left}`));
                if state.only == 0 { this.requests.push(std::command(`actor.pose ${rival} ${if state.level == 5 { "interact" } else { "item_swing" }} loop`)); }
                if state.kind == 4 {
                    this.requests.push(std::command("set_piece.show arena_bowl_ready true"));
                    for n in judges(state.level) { this.requests.push(std::command(`set_piece.show arena_lamp_${n + 1} true`)); }
                }
            }
        }
        this.state.contest = state;
        return;
    }

    if state.phase == global::PLAY {
        state = switch state.kind {
            1 => this.board(state, room.props),
            2 => this.dough(state, room.props, bodies),
            3 => this.fire(state, room.props),
            4 => this.service(state, bodies),
            5 => this.oil(state, room.props),
            6 => this.pull(state, bodies),
            7 => this.gold(state, bodies),
            8 => this.layers(state, room.props),
            _ => this.secret(state, room.props),
        };
        if state.beat <= 0.0 {
            let done = 1.0 - max(state.left, 0.0) / global::SECONDS[index];
            this.gauge(state.cook + state.points, state.rival + state.rival_round * done, 0.1);
        }
        if state.left <= 0.0 {
            state.cook += state.points;
            state.rival += state.rival_round;
            this.gauge(state.cook, state.rival, 0.4);
            state = this.clear_food(state);
            if state.only == 0 { this.requests.push(std::command(`actor.release ${rival}`)); }
            this.title("TIME!", 1.2);
            this.requests.push(std::command("world.sound kitchen.gong"));
            if state.points >= 7.0 { this.requests.push(std::command("world.sound show.crowd_cheer")); }
            state.phase = global::REST;
            state.left = 1.8;
        }
        this.state.contest = state;
        return;
    }

    if state.phase == global::REST {
        if state.left <= 0.0 {
            if state.only > 0 {
                // A practice ends with a number, and nobody is beaten.
                this.put_away();
                this.requests.push(std::command("world.set_flag arena_on false"));
                this.say("npc_quison", `${tenth(state.cook)}! Out of ten! ${if state.cook >= 9.0 { "I felt that in my SPOON!" } else if state.cook >= 6.0 { "There is a cook in there!" } else { "Again! The noodles forgive you!" }}`);
                state.phase = global::IDLE;
            } else if state.round < 4 {
                this.clear_table();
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
