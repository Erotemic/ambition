import "ambition/std.rhai" as std;
// The workshop lesson advances on a landing and a real hit. It has no time limit.
const LANDING_RADIUS = 34.0;
const LANDING_TOLERANCE = 3.0;
const HIT_SETTLE_SECONDS = 0.5;
const SPEAKING_DISTANCE = 280.0;
const TEACHING_STATION_RADIUS = 24.0;

fn declare() {
    #{
        provider: "ambition", key: "intro_training",
        schemas: [
            #{ key: "intro_training.lesson", attachment: "body", fields: [
                #{ tag: 1, name: "phase", kind: "u32" },
                #{ tag: 2, name: "was_struck", kind: "bool" },
                #{ tag: 3, name: "settled", kind: "f32" },
                #{ tag: 4, name: "visit", kind: "u32" },
                #{ tag: 5, name: "defending", kind: "bool" },
                #{ tag: 6, name: "advance_left", kind: "f32" },
                #{ tag: 7, name: "dock", kind: "u32" },
            ] },
        ],
        entries: [
            #{ key: "lesson", phase: "actor_think",
               trigger: #{ port: "story_tick", selector: "intro_wake_room" },
               writes: ["intro_training.lesson"],
               requests: ["story_command", "play_cutscene"], limit: 5 },
        ],
    }
}

fn scene(id) { this.requests.push(request("play_cutscene", #{ id: id })); }

// The visit follows live bodies. The room can load again during the visit.
fn visit(room, phase) {
    let guests = room.bodies.filter(|body| body.form == "npc_alice" && body.alive);
    let hosts = room.bodies.filter(|body| body.form == "npc_creator" && body.alive);
    if guests.is_empty() || hosts.is_empty() { return 0; }
    let host = hosts[0];
    let guest = guests[0];
    if phase == 0 {
        // Meet at the desk. Garrett can finish the invitation at the cart
        // while Alice crosses the yard.
        let desks = room.marks.filter(|mark| mark.name == "intro_writing_station");
        if desks.is_empty() { throw "the workshop has no intro_writing_station mark"; }
        let desk = desks[0].position[0];
        let approach = abs(host.position[0] - desk) + global::SPEAKING_DISTANCE * 0.5;
        if abs(guest.position[0] - desk) > approach { return 0; }
        this.requests.push(std::command("actor.walk_to npc_creator intro_writing_station goes_on_its_way"));
        return 1;
    }
    if !("alice_at_the_workshop" in room.flags) { return phase; }
    let distance = guest.position[0] - host.position[0];
    if !host.on_ground || !guest.on_ground || distance < 36.0 || distance > 74.0 { return phase; }
    let sit = "alice_errand_accepted" in room.flags || "alice_errand_declined" in room.flags;
    if phase == 1 {
        this.requests.push(std::command("world.set_flag intro_greeting_started true"));
        this.requests.push(std::command("actor.face npc_creator npc_alice"));
        this.requests.push(std::command("actor.face npc_alice npc_creator"));
        return 2;
    }
    if phase == 2 && sit {
        this.requests.push(std::command("actor.sit npc_creator garrett_seat"));
        this.requests.push(std::command("actor.sit npc_alice alice_seat"));
        return 3;
    }
    return phase;
}

fn lesson() {
    let room = this.trigger;
    let state = this.state.lesson;
    let dock = if "intro_creator_dead" in room.flags { 2 }
        else if "alice_met_scout" in room.flags && !("intro_rest_requested" in room.flags) { 1 }
        else { 0 };
    if state.dock != dock {
        let row = ["idle", "night", "ready"][dock];
        this.requests.push(std::command(`set_piece.play charger_dock ${row} 0`));
        state.dock = dock;
    }
    // The raid started (`intro_raiders_coming`, set inside the arrival
    // scene) is not the arrival done (`intro_raid_arrival_seen`): a save
    // taken between them brings the raiders back with the room, and the
    // arrival plays again to stage and release them.
    let called = "intro_raid_ready" in room.flags || "intro_raiders_coming" in room.flags;
    // The raid ends a lesson. Scout can accept one in a talk that was still
    // open when the day ended.
    if called || !("intro_training_active" in room.flags) {
        if !room.busy && called && !("intro_raid_arrival_seen" in room.flags) && !("intro_creator_fragment_seen" in room.flags) {
            this.scene("intro_raid_at_the_door");
            // The door scene gives the first group its approach order.
            state.advance_left = -1.0;
        }
        let raid_live = !room.busy && "intro_raid_arrival_seen" in room.flags
            && !("intro_case_in_transit" in room.flags) && !("intro_creator_dead" in room.flags);
        // A saved raid restores the group in the yard, outside sight of the cart.
        // Repeat only the approach. Leave Scout free to meet them on the way.
        if raid_live && state.advance_left >= 0.0 {
            let band = room.bodies.filter(|b| b.alive && b.form == "npc_lab_raider");
            if state.advance_left == 0.0 {
                if band.len() == 3 {
                    this.requests.push(std::command("actor.form_up npc_lab_raider intro_bench_station -48 runs_where_sent"));
                    state.advance_left = 5.0;
                }
            } else {
                state.advance_left -= this.dt;
                let station = room.marks.filter(|mark| mark.name == "intro_bench_station")[0].position[0];
                if state.advance_left <= 0.0 || band.filter(|b| b.position[0] > station + 12.0).is_empty() {
                    if !band.is_empty() { this.requests.push(std::command("actor.release npc_lab_raider")); }
                    state.advance_left = -1.0;
                }
            }
        }
        // Each live workshop needs its own defense order.
        if raid_live && !state.defending {
            let foes = room.bodies.filter(|b| b.alive && (b.form == "npc_lab_raider" || b.form == "npc_raid_brute"));
            if !foes.is_empty() && !room.bodies.filter(|b| b.alive && b.form == "npc_creator").is_empty() {
                this.requests.push(std::command("actor.defend_against npc_creator " + foes[0].form + " 12"));
                state.defending = true;
            }
        }
        if !room.busy && "intro_started" in room.flags && !("alice_left_workshop" in room.flags)
            && !("intro_rest_requested" in room.flags) && !called {
            state.visit = this.visit(room, state.visit);
        }
        state.phase = 0;
        state.settled = 0.0;
        this.state.lesson = state;
        return;
    }
    // Scout can hit the bag while Garrett gives the instruction.
    if room.busy && state.phase != 2 { return; }
    let learners = room.bodies.filter(|body| body.driven && body.alive);
    let teachers = room.bodies.filter(|body| body.form == "npc_creator" && body.alive);
    let bags = room.bodies.filter(|body| body.form == "practice_sandbag");
    if learners.is_empty() || teachers.is_empty() { return; }
    let teacher = teachers[0];
    let burst = bags.is_empty() || !bags[0].alive;
    let struck = !burst && bags[0].struck_recently;
    let learner = learners[0];
    let stations = room.marks.filter(|mark| mark.name == "intro_practice_station");
    if stations.is_empty() { throw "the workshop has no intro_practice_station mark"; }
    let can_speak = teacher.on_ground
        && abs(teacher.position[0] - stations[0].position[0]) <= global::TEACHING_STATION_RADIUS;
    state.visit = 0;
    if state.phase == 0 {
        // A restored lesson can start without the invitation dialogue.
        this.requests.push(std::command("actor.walk_to npc_creator intro_practice_station goes_on_its_way"));
        state.phase = 1;
    }
    if state.phase == 1 {
        let marks = room.marks.filter(|mark| mark.name == "intro_training_landing");
        if marks.is_empty() { throw "the workshop has no intro_training_landing mark"; }
        let mark = marks[0].position;
        let feet = learner.position[1] + learner.size[1] * 0.5;
        if learner.on_ground && abs(feet - mark[1]) <= global::LANDING_TOLERANCE
            && abs(learner.position[0] - mark[0]) <= global::LANDING_RADIUS {
            state.phase = 5;
            this.requests.push(std::command("world.set_flag intro_training_movement_done true"));
        }
    }
    if state.phase == 5 && can_speak && !burst {
        state.was_struck = struck;
        state.phase = 2;
        this.scene("intro_training_combat");
    } else if state.phase == 2 {
        if burst || (struck && !state.was_struck) {
            state.phase = 3;
            state.settled = 0.0;
        }
        state.was_struck = struck;
    } else if state.phase == 3 {
        state.settled += this.dt;
        if state.settled >= global::HIT_SETTLE_SECONDS && learner.on_ground && can_speak {
            state.phase = 4;
            state.settled = 0.0;
            this.scene("intro_training_finished");
        }
    } else if state.phase == 4 {
        // The scene ends the lesson. The room is not busy and the lesson is
        // still on: the scene did not start, so ask for it again.
        state.settled += this.dt;
        if state.settled >= global::HIT_SETTLE_SECONDS {
            state.settled = 0.0;
            this.scene("intro_training_finished");
        }
    }
    this.state.lesson = state;
}
