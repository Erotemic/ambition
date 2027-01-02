import "ambition/std.rhai" as std;
// The lenses of Hylbert's spectral wing: the Gram Reaper's rule, with no
// Reaper. A room has crystals and a lens. When every live crystal and the lens
// are on one line, the lens lights and stays lit.
//
// A crystal slides one cell when it is struck, away from the blow, on the ways
// that its arrows show. The one with no arrows breaks, and a broken crystal is
// no longer on or off the line. Crystals and lens are on one grid of cells
// (`haunted_wing.py`), so the line can be exact.

const CELL = 32.0;
// How far off the line the lens can be. One cell of any crystal of these
// rooms moves the line more than this at the lens.
const ON_LINE = 6.0;
// A crystal goes to its place at a speed that falls with the distance (1/s).
const EASE = 12.0;
const TOP_SPEED = 300.0;
// A crystal this near its place is at rest. A blow moves the body too, and the
// ease can leave it a pixel or two short.
const AT_REST = 4.0;

fn entry(key, room) {
    #{ key: key, phase: "actor_think", trigger: #{ port: "story_tick", selector: room },
       writes: ["basis_lens.crystals"], requests: ["steer", "lightning", "burst", "story_command"], limit: 24 }
}

fn declare() {
    #{
        provider: "ambition", key: "basis_lens",
        schemas: [
            #{ key: "basis_lens.crystals", attachment: "body", fields: [
                #{ tag: 1, name: "ids", kind: "seq 6 body" },
                // The place that each crystal slides to, and whether the blow
                // that sent it there is still recent.
                #{ tag: 2, name: "places", kind: #{ seq: 6, of: "vec2" } },
                #{ tag: 3, name: "struck", kind: #{ seq: 6, of: "bool" } },
                #{ tag: 4, name: "lit", kind: "bool" },
            ] },
        ],
        entries: [
            entry("gallery", "math_hotel_eigen_gallery"),
            entry("gap", "math_hotel_spectral_gap"),
            entry("suites", "math_hotel_shifted_suites"),
        ],
    }
}

fn gallery() { this.lens("spectral_lens_gallery"); }
fn gap() { this.lens("spectral_lens_gap"); }
fn suites() { this.lens("spectral_lens_suites"); }


fn mark(room, name) {
    let found = room.marks.filter(|mark| mark.name == name);
    if found.is_empty() { throw "the room has no mark " + name; }
    found[0].position
}

// Which ways a blow can send a crystal: [across, upright].
fn ways(form) {
    switch form {
        "hylbert_basis_crystal_level" => [true, false],
        "hylbert_basis_crystal_rise" => [false, true],
        "hylbert_basis_crystal_free" => [true, true],
        _ => [false, false],
    }
}

fn index_of(list, id) {
    for (item, n) in list {
        if item == id { return n; }
    }
    -1
}

// Where a blow from `from` sends a crystal whose place is `place`. A place
// that another crystal has, or that is out of the crystals' area, is refused.
fn shoved(form, place, from, places, own, low, high) {
    let way = ways(form);
    let away = [place[0] - from[0], place[1] - from[1]];
    let k = if way[1] && (!way[0] || abs(away[1]) > abs(away[0])) { 1 } else { 0 };
    if !way[k] { return place; }
    let to = [place[0], place[1]];
    to[k] += if away[k] >= 0.0 { global::CELL } else { -global::CELL };
    if to[k] < low[k] || to[k] > high[k] { return place; }
    for n in 0..places.len() {
        if n != own && abs(places[n][0] - to[0]) < 40.0 && abs(places[n][1] - to[1]) < 40.0 { return place; }
    }
    to
}

fn off_line(a, b, p) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = sqrt(d[0] * d[0] + d[1] * d[1]);
    if l < 1.0 { return 9999.0; }
    abs((p[0] - a[0]) * d[1] - (p[1] - a[1]) * d[0]) / l
}

// The two points that are farthest apart.
fn ends(points) {
    let best = [points[0], points[1]];
    let far = -1.0;
    for i in 0..points.len() {
        for j in (i + 1)..points.len() {
            let dx = points[i][0] - points[j][0];
            let dy = points[i][1] - points[j][1];
            if dx * dx + dy * dy > far { far = dx * dx + dy * dy; best = [points[i], points[j]]; }
        }
    }
    best
}

fn beam(key, from, to, look, glow) {
    request("lightning", #{ key: key, from: #{ world: from }, to: #{ world: to }, look: look, glow: glow, hold_s: 0.05 })
}

fn lens(flag) {
    let room = this.trigger;
    let lens = mark(room, "basis_lens");
    let low = mark(room, "basis_area_from");
    let high = mark(room, "basis_area_to");
    let before = this.state.crystals;
    let live = room.bodies.filter(|body| body.alive && body.form.starts_with("hylbert_basis_crystal"));
    let lit = flag in room.flags;

    let ids = [];
    let places = [];
    let struck = [];
    for body in live {
        let n = index_of(before.ids, body.id);
        ids.push(body.id);
        places.push(if n >= 0 { before.places[n] } else { body.position });
        struck.push(n >= 0 && before.struck[n]);
    }
    let strikers = room.bodies.filter(|body| body.driven && body.alive);
    for (body, n) in live {
        // A lit lens holds its crystals.
        if body.struck_recently && !struck[n] && !lit && !strikers.is_empty() {
            let striker = strikers[0];
            for other in strikers {
                if abs(other.position[0] - body.position[0]) < abs(striker.position[0] - body.position[0]) { striker = other; }
            }
            let to = shoved(body.form, places[n], striker.position, places, n, low, high);
            if to != places[n] {
                places[n] = to;
                this.requests.push(std::command("world.sound world.crystal.hit"));
                this.requests.push(request("burst", #{ at: body.position, count: 8, speed: 150.0,
                    color: [0.62, 0.78, 1.0, 1.0], kind: "streak" }));
            }
        }
        struck[n] = body.struck_recently;
        let speed = [(places[n][0] - body.position[0]) * global::EASE, (places[n][1] - body.position[1]) * global::EASE];
        for k in 0..2 { speed[k] = max(-global::TOP_SPEED, min(global::TOP_SPEED, speed[k])); }
        this.requests.push(request("steer", #{ body: body.id, velocity: speed }));
    }
    this.state.crystals = #{ ids: ids, places: places, struck: struck, lit: lit };

    if live.len() < 2 { return; }
    // The line shows where the crystals are now, so it swings as they slide.
    // Only crystals at rest can light the lens, and then their places are
    // judged: the places are on the cells, so the line is exact.
    let points = live.map(|body| body.position);
    let pair = ends(points);
    let straight = points.all(|point| off_line(pair[0], pair[1], point) <= global::ON_LINE);
    let at_rest = true;
    for n in 0..points.len() {
        if abs(points[n][0] - places[n][0]) > global::AT_REST || abs(points[n][1] - places[n][1]) > global::AT_REST { at_rest = false; }
    }
    if at_rest && !lit {
        let line = ends(places);
        if places.all(|place| off_line(line[0], line[1], place) <= global::ON_LINE) && off_line(line[0], line[1], lens) <= global::ON_LINE {
            this.requests.push(std::command(`world.set_flag ${flag} true`));
            this.requests.push(std::command("world.sound world.crystal.break"));
            this.requests.push(request("burst", #{ at: lens, count: 26, speed: 240.0, color: [0.70, 0.92, 1.0, 1.0], kind: "streak" }));
        }
    }
    if straight || lit {
        let first = if pair[0][0] < pair[1][0] { pair[0] } else { pair[1] };
        let last = if pair[0][0] < pair[1][0] { pair[1] } else { pair[0] };
        // To the lens's own column, so a player sees how far it misses.
        let across = max(1.0, last[0] - first[0]);
        let foot = if lit { lens } else { [lens[0], first[1] + (last[1] - first[1]) * (lens[0] - first[0]) / across] };
        let meets = lit || off_line(pair[0], pair[1], lens) <= global::ON_LINE;
        this.requests.push(if meets { beam("lens.line", first, foot, "ghost_surge", [0.55, 0.86, 1.0, 0.85]) }
            else { beam("lens.line", first, foot, "ghost", [0.50, 0.74, 1.0, 0.45]) });
    } else {
        // Not one line yet: each crystal has its own thread to the lens.
        for n in 0..points.len() {
            this.requests.push(beam("lens.thread." + n, lens, points[n], "ghost", [0.50, 0.74, 1.0, 0.30]));
        }
    }
}
