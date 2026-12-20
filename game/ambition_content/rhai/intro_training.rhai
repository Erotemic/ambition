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
            ] },
        ],
        entries: [
            #{ key: "lesson", phase: "actor_think",
               trigger: #{ port: "story_tick", selector: "intro_wake_room" },
               writes: ["intro_training.lesson"],
               requests: ["story_command", "play_cutscene"], limit: 4 },
        ],
    }
}

fn command(line) { this.requests.push(request("story_command", #{ line: line })); }
fn scene(id) { this.requests.push(request("play_cutscene", #{ id: id })); }

// The visit follows live bodies. The room can load again during the visit.
fn visit(room, phase) {
    let guests = room.bodies.filter(|body| body.form == "npc_alice" && body.alive);
    let hosts = room.bodies.filter(|body| body.form == "npc_creator" && body.alive);
    if guests.is_empty() || hosts.is_empty() { return 0; }
    let host = hosts[0];
    let guest = guests[0];
    if phase == 0 {
        this.command("actor.walk_to npc_creator intro_writing_station goes_on_its_way");
        return 1;
    }
    if !("alice_at_the_workshop" in room.flags) { return phase; }
    let distance = guest.position[0] - host.position[0];
    if !host.on_ground || !guest.on_ground || distance < 36.0 || distance > 74.0 { return phase; }
    if phase == 1 {
        this.command("actor.face npc_creator npc_alice");
        this.command("actor.face npc_alice npc_creator");
        this.command("actor.pose npc_creator sit loop");
        this.command("actor.pose npc_alice sit loop");
        return 2;
    }
    let listeners = room.bodies.filter(|body| body.driven && body.alive);
    for listener in listeners {
        // Both speakers must be within earshot. Camera state is local to a view.
        if abs(listener.position[0] - guest.position[0]) > global::SPEAKING_DISTANCE
            || abs(listener.position[0] - host.position[0]) > global::SPEAKING_DISTANCE
            || abs(listener.position[1] - host.position[1]) > 160.0 { continue; }
        if !("intro_workshop_welcomed" in room.flags) && !("alice_met_scout" in room.flags) {
            if phase == 2 || !("intro_greeting_started" in room.flags) {
                this.scene("intro_workshop_welcome");
            }
            return 3;
        }
        if !("intro_invited" in room.flags) && !("alice_met_scout" in room.flags) {
            let side = if listener.position[0] < host.position[0] { "left" } else { "right" };
            this.command("actor.face npc_creator " + side);
            this.scene("intro_workshop_invitation");
        }
        break;
    }
    return phase;
}

fn lesson() {
    let room = this.trigger;
    let state = this.state.lesson;
    if !room.busy && "intro_charger_used" in room.flags {
        this.scene("intro_charger");
        return;
    }
    if !("intro_training_active" in room.flags) {
        // The raid started (`intro_raiders_coming`, set inside the arrival
        // scene) is not the arrival done (`intro_raid_arrival_seen`): a save
        // taken between them brings the raiders back with the room, and the
        // arrival plays again to stage and release them.
        let called = "intro_raid_ready" in room.flags || "intro_raiders_coming" in room.flags;
        if !room.busy && called && !("intro_raid_arrival_seen" in room.flags) && !("intro_creator_fragment_seen" in room.flags) {
            this.scene("intro_raid_at_the_door");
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
    if room.busy { return; }
    let learners = room.bodies.filter(|body| body.driven && body.alive);
    let teachers = room.bodies.filter(|body| body.form == "npc_creator" && body.alive);
    let bags = room.bodies.filter(|body| body.form == "practice_sandbag");
    if learners.is_empty() || teachers.is_empty() || bags.is_empty() { return; }
    let teacher = teachers[0];
    let bag = bags[0];
    let learner = learners[0];
    let stations = room.marks.filter(|mark| mark.name == "intro_practice_station");
    if stations.is_empty() { throw "the workshop has no intro_practice_station mark"; }
    let can_speak = teacher.on_ground
        && abs(teacher.position[0] - learner.position[0]) <= global::SPEAKING_DISTANCE
        && abs(teacher.position[0] - stations[0].position[0]) <= global::TEACHING_STATION_RADIUS;
    state.visit = 0;
    if state.phase == 0 {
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
            this.command("world.set_flag intro_training_movement_done true");
        }
    }
    if state.phase == 5 && can_speak {
        state.was_struck = bag.struck_recently;
        state.phase = 2;
        this.scene("intro_training_combat");
    } else if state.phase == 2 {
        if bag.struck_recently && !state.was_struck {
            state.phase = 3;
            state.settled = 0.0;
        }
        state.was_struck = bag.struck_recently;
    } else if state.phase == 3 {
        state.settled += this.dt;
        if state.settled >= global::HIT_SETTLE_SECONDS && learner.on_ground && can_speak {
            state.phase = 4;
            this.scene("intro_training_finished");
        }
    }
    this.state.lesson = state;
}
