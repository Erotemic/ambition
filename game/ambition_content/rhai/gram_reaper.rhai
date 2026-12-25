import "ambition/boss_beats.rhai" as beats;

fn declare() {
    #{
        provider: "ambition", key: "gram_reaper",
        schemas: [
            beats::schema("gram_reaper.beat"),
            #{ key: "gram_reaper.cut", fields: [
                #{ tag: 1, name: "regions", kind: #{ seq: 3, of: beats::box_kind() } },
                #{ tag: 2, name: "pinned", kind: "bool" },
                #{ tag: 3, name: "transition", kind: "bool" },
                #{ tag: 4, name: "anchor", kind: "vec2" },
                #{ tag: 5, name: "ground_y", kind: "f32" },
                #{ tag: 6, name: "side", kind: "f32" },
                #{ tag: 7, name: "held", kind: "bool" },
                #{ tag: 8, name: "destination", kind: "vec2" },
                #{ tag: 9, name: "arrival_side", kind: "f32" },
                #{ tag: 10, name: "cast_allowed", kind: "bool" },
                #{ tag: 11, name: "aim", kind: "vec2" },
                #{ tag: 12, name: "drive", kind: "bool" },
                #{ tag: 13, name: "glide_s", kind: "f32" },
                #{ tag: 14, name: "wisp_s", kind: "f32" },
                #{ tag: 15, name: "shift_s", kind: "f32" },
                #{ tag: 16, name: "open_s", kind: "f32" },
                #{ tag: 17, name: "stand_core", kind: "f32" },
                #{ tag: 18, name: "rest_s", kind: "f32" },
            ] },
            #{ key: "gram_reaper.basis", fields: [
                #{ tag: 1, name: "stage", kind: "text 12", initial: "absent" },
                #{ tag: 2, name: "generation", kind: "u32" },
                #{ tag: 3, name: "age", kind: "f32" },
                #{ tag: 4, name: "positions", kind: #{ seq: 6, of: "vec2" } },
                #{ tag: 6, name: "origin", kind: "vec2" },
                #{ tag: 7, name: "axis", kind: "vec2" },
                #{ tag: 9, name: "open_for", kind: "f32" },
                // Which crystals are anchored (struck, they slide; never break),
                // the health each was last seen with (a blow shows as a drop),
                // and where along its track each is sliding to.
                #{ tag: 10, name: "anchored", kind: #{ seq: 6, of: "bool" } },
                #{ tag: 11, name: "struck", kind: #{ seq: 6, of: "i32" } },
                #{ tag: 12, name: "track", kind: #{ seq: 6, of: "vec2" } },
            ] },
        ],
        entries: [#{
            key: "perform", phase: "boss_conduct",
            trigger: #{ port: "boss_conduct", selector: "gram_reaper_boss" },
            reads: ["boss_roster"],
            writes: ["gram_reaper.beat", "gram_reaper.cut", "gram_reaper.basis"],
            requests: ["attack_mark", "held_damage_box", "held_art_strike", "held_ray", "drawn_row",
                       "conducted_pose", "boss_drive",
                       "boss_guard", "sound", "burst", "camera_shake", "lightning", "effect",
                       "boss_summon", "dismiss_summon", "place_summon", "lightning_aura"],
            limit: 128,
        }],
    }
}

fn clamp_x(x, hall, margin) {
    let safe_margin = min(margin, (hall.right - hall.left) * 0.5);
    max(hall.left + safe_margin, min(hall.right - safe_margin, x))
}

fn cuts_for(key, hall, x, target_x, side) {
    let floor = hall.floor;
    switch key {
        "reaper_projection" => {
            let axis = clamp_x(target_x + side * 18.0, hall, 35.0);
            [beats::box_between(max(hall.left, min(x, axis)-35.0), floor-42.0,
                                min(hall.right, max(x, axis)+35.0), floor),
             beats::box_between(axis - 35.0, max(0.0, floor - 305.0), axis + 35.0, floor)]
        }
        "reaper_null_space" => {
            let pull = max(-145.0, min(145.0, (x - target_x)*0.55));
            let axis = clamp_x(target_x + pull, hall, 125.0);
            [
                beats::box_between(hall.left, floor - 152.0, axis - 86.0, floor),
                beats::box_between(axis + 86.0, floor - 152.0, hall.right, floor),
            ]
        }
        _ => [],
    }
}

fn pose_for(key) {
    switch key {
        "reaper_graph_cut" => row("attack_side", 0.06, 6, 10, 15),
        "reaper_projection" => row("ortho_slash", 0.06, 6, 11, 15),
        "reaper_edge_volley" => row("edge_volley", 0.07, 5, 9, 11),
        "reaper_null_space" => row("null_space", 0.09, 6, 10, 11),
        _ => (),
    }
}

fn row(name, frame_s, strike_frame, recovery_frame, last_frame) {
    #{ name: name, strike_s: frame_s * strike_frame.to_float(),
       recovery_s: frame_s * recovery_frame.to_float(), end_s: frame_s * (last_frame.to_float() + 0.5) }
}

// What each cut looks like where it lands (`beats::boxes_with`), facing the
// way the reaper swings (`side`).
fn look(key, side) {
    let back = if side < 0.0 { 3.14159 } else { 0.0 };
    let slash = beats::style(["air_slice", "dash_streak"], "center", 64.0, 4, 1.3, 1.8, back, 0.22, 0.0);
    switch key {
        "reaper_projection" => #{ regions: [
            #{ strike: [slash] },
            #{ warn: [beats::style(["rune_circle"], "base", 1.0, 1, 0.55, 0.7, 0.0, 0.0, 4.0)],
               strike: [
                beats::style(["shadow_wisp", "smoke_column"], "column", 95.0, 3, 0.8, 1.15, 0.0, 0.15, 0.0),
                beats::style(["rune_burst", "magic_seal_break"], "base", 1.0, 1, 0.8, 1.0, 0.0, 0.0, 10.0),
            ] },
        ] },
        "reaper_null_space" => #{
            warn: [beats::style(["confusion_swirl", "shadow_wisp"], "center", 120.0, 2, 0.6, 0.85, 0.0, 0.0, 0.0)],
            strike: [
                beats::style(["time_shatter", "rewind_echo"], "center", 90.0, 3, 0.9, 1.3, 0.0, 0.4, 0.0),
                beats::style(["sonic_ripple", "shockwave"], "floor", 120.0, 2, 0.8, 1.1, 0.0, 0.0, 8.0),
            ],
        },
        _ => (),
    }
}

fn impact(key, box, boss_x) {
    let floor = box.center[1] + box.half[1];
    let at = if key == "reaper_null_space" { [boss_x, floor - 30.0] }
             else { [box.center[0], floor - min(34.0, box.half[1])] };
    let cue = switch key {
        "reaper_projection" => "boss.gram_reaper.projection_fire",
        "reaper_null_space" => "enemy.gram_reaper.notice",
        _ => "enemy.gram_reaper.swing",
    };
    [
        request("burst", #{ at: at, count: 15, speed: 220.0,
                            color: [0.84, 0.55, 1.0, 1.0], kind: "spark" }),
        request("sound", #{ cue: cue, at: at }),
        request("camera_shake", #{ amplitude_px: if key == "reaper_null_space" { 8.0 } else { 4.0 } }),
    ]
}

fn constellations(frame, regions) {
    let requests = [];
    let live = frame.beat.stage == "strike";
    let glow = if live { [0.78, 0.32, 1.0, 0.75] } else { [0.55, 0.40, 1.0, 0.46] };
    for i in 0..regions.len() {
        let box = regions[i];
        let outward = if i == 0 { -1.0 } else { 1.0 };
        let edge = box.center[0] - outward * box.half[0];
        let span = min(144.0, box.half[0] * 1.8);
        let y = box.center[1] + box.half[1];
        let inner = [edge + outward * span * 0.12, y - 20.0];
        let middle = [edge + outward * span * 0.48, y - 78.0];
        let outer = [edge + outward * span, y - 35.0];
        requests.push(link("reaper.outer." + i.to_string(), outer, middle, glow));
        if live || frame.progress >= 0.32 {
            requests.push(link("reaper.inner." + i.to_string(), middle, inner, glow));
        }
    }
    requests
}

fn link(key, from, to, glow) {
    request("lightning", #{ key: key, from: #{ world: from }, to: #{ world: to },
                           glow: glow, look: "tether", hold_s: 0.05 })
}

fn projection_axis(regions, progress) {
    let row = regions[0];
    let col = regions[1];
    let x = col.center[0];
    let y = row.center[1];
    let glow = [0.94,0.64,1.0,0.42+0.39*progress];
    [
        link("projection.floor", [row.center[0]-row.half[0],y], [row.center[0]+row.half[0],y], glow),
        link("projection.normal", [x,y], [x,col.center[1]-col.half[1]], glow),
        link("projection.angle.x", [x,y-14.0], [x+14.0,y-14.0], glow),
        link("projection.angle.y", [x+14.0,y-14.0], [x+14.0,y], glow),
    ]
}

fn volley(frame, cut, positions) {
    let requests = [];
    let live = frame.beat.stage == "strike";
    let firing = beats::slice_at(frame.progress, positions.len());
    for i in 0..positions.len() {
        if live && i < firing { continue; }
        let at = positions[i];
        let tx = cut.aim[0] + cut.side*(i.to_float()-1.0)*45.0;
        let toward = [tx-at[0], cut.aim[1]-at[1]];
        let distance = sqrt(toward[0]*toward[0] + toward[1]*toward[1]);
        if distance < 16.0 { continue; }
        if live && i == firing {
            requests.push(request("held_ray", #{ slot: i, generation: frame.beat.generation,
                from: #{ world: at }, toward: toward, reach: distance+18.0,
                width: 14.0, damage: 5, knockback: 0.7, lifetime_s: 0.09, look: "force" }));
            if frame.entered || firing != beats::slice_at(frame.previous_progress, positions.len()) {
                requests.push(request("sound", #{ cue: "boss.gram_reaper.edge_fire", at: at }));
                requests.push(request("burst", #{ at: at, count: 7, speed: 100.0,
                    color: [0.84,0.57,1.0,1.0], kind: "streak" }));
            }
        } else {
            let p = if live { 1.0 } else { frame.progress };
            requests.push(link("volley.ray." + i, at, [tx, cut.aim[1]], [0.77,0.40,1.0,0.20+0.34*p]));
            let r = 10.0 + 8.0*p;
            requests.push(link("volley.charge." + i, [at[0]-r,at[1]], [at[0]+r,at[1]], [0.94,0.74,1.0,0.62]));
        }
    }
    requests
}

fn held_pose(cut, x, y) {
    request("conducted_pose", #{
        pose: #{ position: [x, y], velocity: [0.0, 0.0] },
        side: cut.side,
    })
}

// Choose a destination once at the beginning of the warning. Respect the
// measured unobstructed horizontal reach as well as the room walls; the
// relocation is not a way to bypass solid-pose admission.
fn transpose_destination(boss, hall, positions, target_x) {
    let x = boss.position[0];
    if boss.reach == () { return boss.position; }
    let desired = target_x + if x <= target_x { 205.0 } else { -205.0 };
    let margin = boss.size[0]*0.5 + 8.0;
    let bounded = clamp_x(formation_limit(desired, positions), hall, margin);
    let left = x-max(0.0, boss.reach[0]-6.0);
    let right = x+max(0.0, boss.reach[1]-6.0);
    let dest = max(left, min(right, bounded));
    // A cramped arena can fizzle into an in-place dissolve rather than
    // force a teleport into a wall or an unmeasured obstruction.
    if abs(dest-x) < 35.0 { return boss.position; }
    [dest, boss.position[1]]
}

fn formation_limit(x, positions) {
    if positions.len() == 0 { return x; }
    let left = positions[0][0];
    let right = left;
    for at in positions {
        left = min(left, at[0]);
        right = max(right, at[0]);
    }
    max(left-85.0, min(right+85.0, x))
}

fn transpose_omen(cut, progress) {
    // A non-damaging reconstruction glyph, not an attack_mark. The target
    // is fixed during the entire warning; the player sees where he will be.
    let x=cut.destination[0]; let y=cut.destination[1];
    let a=[x, y-38.0]; let b=[x-31.0,y+10.0]; let c=[x+31.0,y+10.0];
    let glow=[0.70,0.60,1.0,0.30+0.45*progress];
    [link("reaper.transpose.ab", a,b,glow),link("reaper.transpose.bc", b,c,glow),
     link("reaper.transpose.ca", c,a,glow)]
}

// The large, cyan-white diamonds are actual targetable bodies. The smaller
// violet nodes in attack artwork are only transient cast geometry. This
// record is rollback state; the roster, not a spawn request or a timer, is the
// evidence that a complete basis exists. `n` is the formation's size.
fn live_basis(roster, generation, n) {
    let slots = [];
    for i in 0..n { slots.push(()); }
    if roster != () {
        for member in roster.summons {
            if member.label == "reaper_basis" && member.serial.len() == 2 &&
               member.serial[0] == generation && member.alive {
                let slot = member.serial[1];
                if slot >= 0 && slot < n { slots[slot] = member.position; }
            }
        }
    }
    slots
}

// The health each live crystal of the generation has, by slot (`()` gone).
fn basis_health(roster, generation, n) {
    let health = [];
    for i in 0..n { health.push(()); }
    if roster != () {
        for member in roster.summons {
            if member.label == "reaper_basis" && member.serial.len() == 2 &&
               member.serial[0] == generation && member.alive {
                let slot = member.serial[1];
                if slot >= 0 && slot < n { health[slot] = member.health; }
            }
        }
    }
    health
}

fn complete_basis(slots) {
    if slots.len() == 0 { return false; }
    for at in slots { if at == () { return false; } }
    true
}

fn live_points(slots) {
    let points = [];
    for at in slots { if at != () { points.push(at); } }
    points
}

fn dismiss_basis(generation, n) {
    let requests = [];
    for i in 0..n {
        requests.push(request("dismiss_summon", #{ label: "reaper_basis", serial: [generation, i] }));
    }
    requests
}

// The basis is the vectors from the Reaper's gold core to each live crystal,
// measured where his core is drawn NOW. It guards him while they span the
// plane: while the crystals and his core are not all on one line. Break
// crystals until what is left lies on one line, and bring his core onto it:
// what is left no longer spans, and he weakens. Breaking down to one crystal
// always works, and opens him briefly; a line opens him long.
//
// Phase I's three crystals all break, and every two of them make a line his
// core can reach. Later formations add ANCHORED crystals: they never break,
// so the only way in is a line through them; struck, one slides away from the
// blow, which swings their line, until it is a line he can cross. Its ring
// shows which ways it slides: level, up and down, or both.

// His core where the frame on screen draws it: the sheet's `core` point.
// Without one (the first tick, before the conductor has drawn a row; a
// driven Reaper the engine draws), the chest estimate.
fn drawn_core(boss) {
    for p in boss.points {
        if p.name == "core" { return p.at; }
    }
    [boss.position[0], boss.position[1]-boss.size[1]*0.18]
}

fn core_is_drawn(boss) {
    for p in boss.points {
        if p.name == "core" { return true; }
    }
    false
}

// How far his core may be from a line, in px, and be on it: the gem's own
// half-height, so he is on the line when the drawn line crosses the gem.
fn on_line_px() { 9.0 }

// How far a crystal may be from a line and be on it. The authored lines are
// exact, so this only absorbs rounding; it is small because two crystals
// close together are "on" any line through them that passes near a third.
fn crystal_on_line_px() { 3.0 }

// How many crystals each part of the fight raises. A phase lock forms the
// basis of the phase it leads into, while the label still names the old one.
fn basis_count(roster, boss) {
    if roster == () { return 3; }
    let ahead = boss.between_phases;
    switch roster.phase {
        "phase1" => if ahead { 5 } else { 3 },
        "transition" => 5,
        "phase2" | "stagger" => if ahead { 6 } else { 5 },
        "enrage" => 6,
        _ => 3,
    }
}

fn basis_bounds(boss) {
    let floor = if boss.hall != () { boss.hall.floor }
                else { min(boss.room[1]-24.0, boss.position[1]+boss.size[1]*0.5+90.0) };
    let left = if boss.hall != () { boss.hall.left+32.0 } else { 32.0 };
    let right = if boss.hall != () { boss.hall.right-32.0 } else { boss.room[0]-32.0 };
    #{ floor: floor, left: left, right: right }
}

// Crystals on one line through `at`, tilted `deg` from level, at the given
// offsets along it.
fn dependent_line(at, deg, offsets) {
    let r = deg * 3.14159 / 180.0;
    let d = [cos(r), -sin(r)];
    let points = [];
    for k in offsets { points.push([at[0]+d[0]*k, at[1]+d[1]*k]); }
    points
}

// A shallow line of crystals that leaves his core height `c` at `x` toward
// `dir`, falling toward the floor or rising into jump reach. He lines up where
// it meets his core, 140 px or more from the nearest crystal: clear of his
// body, so no crystal sits inside him when he does.
fn shallow_line(x, c, dir, rising, offsets) {
    let deg = if rising { 13.0 } else { -13.0 };
    dependent_line([x, c], if dir > 0.0 { deg } else { 180.0 - deg }, offsets)
}

// The formation for `count` crystals with spread `w`, its crystals' heights
// measured from `c`, the height of his core when he stands (+y down). `s`
// points from where he stands toward the far half of the hall. Every crystal
// is within a jump of the floor. (Laid out by search, checked for every hall
// from 1000 px wide up: see `formation_fits`.)
fn formation(cx, c, w, s, count) {
    switch count {
        // Phase I: one crystal above his core, two below. Break any one, and
        // the other two make a line that crosses his height in his reach,
        // well clear of both.
        3 => [[cx + s*w*0.74, c - 40.0], [cx - s*w*0.80, c + 55.0], [cx + s*w*0.06, c + 25.0]],
        // Phase II: two anchored crystals low on the near side, their line
        // too level to reach his core: raise the one that rises, or bring the
        // other to it, and it tilts up into his reach. Three crystals that
        // break, off their tracks.
        5 => [[cx - s*w*0.80, c + 55.0], [cx + s*w*0.10, c + 40.0],
              [cx - s*w*0.82, c - 3.0], [cx + s*w*0.32, c - 7.0], [cx - s*w*0.23, c - 39.0]],
        // Enrage: a falling line of three, anchored at its ends, and three
        // crystals above it, one far on the near side (it keeps the line's
        // crossing inside his roam). Break those three and keep the middle one, and
        // the line of three opens him longest; break it too, and the anchors'
        // line is the same line.
        6 => shallow_line(cx + s*w*0.02, c, s, false, [140.0, 210.0, 280.0])
             + [[cx - s*w*0.90, c - 12.0], [cx + s*w*0.36, c - 35.0], [cx + s*w*0.69, c - 34.0]],
        _ => [],
    }
}

// How each of a formation's crystals slides when it is struck: "level",
// "rise" (up and down) or "both". "" is a crystal that breaks. Phase II has
// one of each kind, so raising one tilts the line and moving the other slides
// where it crosses. The enrage's two go every way.
fn formation_axes(count) {
    switch count {
        5 => ["level", "rise", "", "", ""],
        6 => ["both", "", "both", "", "", ""],
        _ => ["", "", ""],
    }
}

// Which of a formation's crystals are anchored: the ones that slide.
fn formation_anchors(count) {
    let anchors = [];
    for axis in formation_axes(count) { anchors.push(axis != ""); }
    anchors
}

fn crystal_character(axis) {
    switch axis {
        "level" => "gram_reaper_basis_anchor",
        "rise" => "gram_reaper_basis_anchor_rise",
        "both" => "gram_reaper_basis_anchor_free",
        _ => "gram_reaper_basis_node",
    }
}

// The authored lines of a formation, as pairs of end crystals.
fn formation_guides(points) {
    switch points.len() {
        6 => [points[0], points[2]],
        _ => [],
    }
}

// The height his core is drawn at while he stands: the height he lines up at.
// `stand_core` is its offset from his centre (0 before it was seen).
fn stand_height(boss, stand_core) {
    let b = basis_bounds(boss);
    let below = if stand_core != 0.0 { stand_core } else { drawn_core(boss)[1] - boss.position[1] };
    b.floor - boss.size[1]*0.5 - 2.0 + below
}

// Where he can take his core, across: his glide keeps him off the walls and
// within reach of the crystals (`glide`, `formation_limit`).
fn roam_x(boss, points) {
    let margin = boss.size[0]*0.5 + 16.0;
    let lo = if boss.hall != () { boss.hall.left + margin } else { margin };
    let hi = if boss.hall != () { boss.hall.right - margin } else { boss.room[0] - margin };
    if points.len() > 0 {
        let left = points[0][0];
        let right = left;
        for at in points {
            left = min(left, at[0]);
            right = max(right, at[0]);
        }
        lo = max(lo, left - 85.0);
        hi = min(hi, right + 85.0);
    }
    [lo, hi]
}

// Where the line through `a` and `b` is at height `y`; `()` when it is level.
fn crossing_x(a, b, y) {
    if abs(b[1]-a[1]) < 0.5 { return (); }
    a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
}

// Whether he can stand with his core on the line through `a` and `b`: it
// crosses his standing core height `c` inside his roam `range`, at least
// `clear` px from both.
fn crossable(a, b, c, range, clear) {
    let x = crossing_x(a, b, c);
    if x == () { return abs(a[1] - c) <= on_line_px(); }
    x >= range[0] && x <= range[1] && min(abs(x - a[0]), abs(x - b[0])) >= clear
}

// Whether his core can reach the line at all: from his standing height up to
// as high as his hover lifts it (`glide`), somewhere in his roam.
fn reachable(a, b, c, range) {
    let top = c - 30.0;
    let bottom = c + 2.0;
    let x0 = crossing_x(a, b, top);
    if x0 == () { return a[1] >= top && a[1] <= bottom; }
    let x1 = crossing_x(a, b, bottom);
    max(x0, x1) >= range[0] && min(x0, x1) <= range[1]
}

fn formation_fits(points, b, boss, c, strict) {
    for i in 0..points.len() {
        let at = points[i];
        if at[0] < b.left || at[0] > b.right || at[1] < 32.0 || at[1] > b.floor-30.0 || at[1] < b.floor-165.0 {
            return false;
        }
        for j in (i+1)..points.len() {
            let o = points[j];
            if (at[0]-o[0])*(at[0]-o[0]) + (at[1]-o[1])*(at[1]-o[1]) < 46.0*46.0 { return false; }
        }
    }
    // A crystal off a line must be well off it, so it reads as off it.
    let guides = formation_guides(points);
    let i = 0;
    while i + 1 < guides.len() {
        for p in points {
            let d = line_distance(guides[i], guides[i+1], p);
            if d > crystal_on_line_px() && d < 30.0 { return false; }
        }
        i += 2;
    }
    // No three crystals nearly on one line but an authored line's: an
    // accidental line would weaken him where no formation meant one. Twice
    // the tolerance the fight reads lines with. Only threes that can be left
    // count: anchored crystals never break, so a three without every anchor
    // in it is never all that is left.
    let n = points.len();
    let anchors = formation_anchors(n);
    for i in 0..n {
        for j in (i+1)..n {
            for k in (j+1)..n {
                let left = true;
                for a in 0..n {
                    if anchors[a] && a != i && a != j && a != k { left = false; }
                }
                if !left { continue; }
                let three = [points[i], points[j], points[k]];
                let pair = widest_pair(three);
                let lined = true;
                for p in three {
                    if !on_line(pair[0], pair[1], p, 2.0*crystal_on_line_px()) { lined = false; }
                }
                if lined && !authored(three, guides) { return false; }
            }
        }
    }
    // The lines a player can leave him must be lines he can cross: in Phase I
    // any two crystals; later, the line the formation is authored around.
    // (`strict` false only for a hall too small for that: one pair will do.)
    let range = roam_x(boss, points);
    if n == 3 {
        let pairs = 0;
        for i in 0..n {
            for j in (i+1)..n {
                if crossable(points[i], points[j], c, range, 90.0) { pairs += 1; }
            }
        }
        let needed = if strict { 3 } else { 1 };
        if pairs < needed { return false; }
    }
    if n == 6 && !crossable(guides[0], guides[1], c, range, 90.0) { return false; }
    true
}

// Whether all of `three` are on one of the formation's authored lines.
fn authored(three, guides) {
    let i = 0;
    while i + 1 < guides.len() {
        let all = true;
        for p in three {
            if !on_line(guides[i], guides[i+1], p, crystal_on_line_px()) { all = false; }
        }
        if all { return true; }
        i += 2;
    }
    false
}

// `stand_core` is where his core is drawn while he stands or glides, as an
// offset from his centre (+y down; 0 before it was seen): the height he lines
// up at. A basis that forms while he is held open, his core dropped, still
// forms for his stance.
fn basis_positions(boss, count, stand_core) {
    let b = basis_bounds(boss);
    let cx = (b.left + b.right) * 0.5;
    // The formations are laid out for a core 95 to 125 px above the floor
    // (his is about 112); a misread stance must not leave him with none.
    let c = max(b.floor - 125.0, min(b.floor - 95.0, stand_height(boss, stand_core)));
    let s = if boss.position[0] > cx { -1.0 } else { 1.0 };
    let half = (b.right - b.left) * 0.5 - boss.size[0]*0.5;
    for strict in [true, false] {
        for spread in [1.0, 0.85, 0.7, 0.55] {
            for side in [s, -s] {
                let points = formation(cx, c, max(120.0, half*spread), side, count);
                if points.len() == count && formation_fits(points, b, boss, c, strict) { return points; }
            }
        }
    }
    // A smaller hall raises a smaller basis; a cramped one none (never
    // unwinnable: the basis stays open).
    if count > 3 { return basis_positions(boss, if count == 6 { 5 } else { 3 }, stand_core); }
    []
}

// The distance of `p` from the line through `a` and `b`, in px.
fn line_distance(a, b, p) {
    let d = [b[0]-a[0], b[1]-a[1]];
    let l = sqrt(d[0]*d[0]+d[1]*d[1]);
    if l < 0.001 { return sqrt((p[0]-a[0])*(p[0]-a[0]) + (p[1]-a[1])*(p[1]-a[1])); }
    abs((p[0]-a[0])*d[1] - (p[1]-a[1])*d[0]) / l
}

fn on_line(a, b, p, tol) {
    line_distance(a, b, p) <= tol
}

// The two live crystals farthest apart: the line the rest must be on.
fn widest_pair(points) {
    let best = [points[0], points[1]];
    let far = -1.0;
    for i in 0..points.len() {
        for j in (i+1)..points.len() {
            let a = points[i];
            let b = points[j];
            let d = (a[0]-b[0])*(a[0]-b[0]) + (a[1]-b[1])*(a[1]-b[1]);
            if d > far { far = d; best = [a, b]; }
        }
    }
    best
}

// The rank of the vectors from his `core` to the live crystals: 2 when they
// span the plane, 1 when the crystals and his core are all on one line, 0
// when none is left.
fn span_rank(core, slots) {
    let points = live_points(slots);
    if points.len() == 0 { return 0; }
    if points.len() == 1 { return 1; }
    let pair = widest_pair(points);
    for p in points {
        if !on_line(pair[0], pair[1], p, crystal_on_line_px()) { return 2; }
    }
    if on_line(pair[0], pair[1], core, on_line_px()) { 1 } else { 2 }
}

// The unit direction of the line what is left lies on, or [0,0] when none
// is left (the aura collapses to a point).
fn span_axis(slots) {
    let points = live_points(slots);
    if points.len() == 0 { return [0.0, 0.0]; }
    if points.len() == 1 { return [1.0, 0.0]; }
    let pair = widest_pair(points);
    let d = [pair[1][0]-pair[0][0], pair[1][1]-pair[0][1]];
    let l = sqrt(d[0]*d[0]+d[1]*d[1]);
    if l < 0.001 { [1.0, 0.0] } else { [d[0]/l, d[1]/l] }
}

// `p`, pulled back along the line from `a` to the hall's walls, its floor
// and the room's top.
fn clip_hall(p, a, b) {
    let t = 1.0;
    let d = [p[0]-a[0], p[1]-a[1]];
    if p[0] < b.left && abs(d[0]) > 0.001 { t = min(t, (b.left - a[0]) / d[0]); }
    if p[0] > b.right && abs(d[0]) > 0.001 { t = min(t, (b.right - a[0]) / d[0]); }
    if p[1] > b.floor && abs(d[1]) > 0.001 { t = min(t, (b.floor - a[1]) / d[1]); }
    if p[1] < 0.0 && abs(d[1]) > 0.001 { t = min(t, (0.0 - a[1]) / d[1]); }
    [a[0] + d[0]*t, a[1] + d[1]*t]
}

// A basis line: ghostly, not lightning. Lightning is the fight's attacks.
fn ghost_link(key, from, to, glow) {
    request("lightning", #{ key: key, from: #{ world: from }, to: #{ world: to },
                           glow: glow, look: "ghost", hold_s: 0.05 })
}

// The line that would collapse the plane: when the live crystals (two or
// more) lie on one line, his core crossing it leaves them dependent. It
// emerges when that line becomes available (`ghost_surge` grows out of its
// middle and fades in) and fades when it goes: the same blue as the basis,
// roused. Drawn across the hall, so it reads as a line, not a mark. A line
// out of his reach (`c` is his standing core height, `range` his roam) is
// only a faint ghost: shove an anchored crystal, and it swings; once he can
// reach it, it rouses.
fn collapse_line(boss, points, c, range) {
    if points.len() < 2 { return []; }
    let pair = widest_pair(points);
    for p in points {
        if !on_line(pair[0], pair[1], p, crystal_on_line_px()) { return []; }
    }
    let d = [pair[1][0]-pair[0][0], pair[1][1]-pair[0][1]];
    let l = sqrt(d[0]*d[0]+d[1]*d[1]);
    if l < 0.001 { return []; }
    let u = [d[0]/l, d[1]/l];
    let mid = [(pair[0][0]+pair[1][0])*0.5, (pair[0][1]+pair[1][1])*0.5];
    let b = basis_bounds(boss);
    let from = clip_hall([mid[0]-u[0]*1600.0, mid[1]-u[1]*1600.0], mid, b);
    let to = clip_hall([mid[0]+u[0]*1600.0, mid[1]+u[1]*1600.0], mid, b);
    if !reachable(pair[0], pair[1], c, range) {
        return [ghost_link("basis.out_of_reach", from, to, [0.50, 0.74, 1.0, 0.20])];
    }
    [request("lightning", #{ key: "basis.collapse_line", from: #{ world: from }, to: #{ world: to },
        glow: [0.55, 0.86, 1.0, 0.85], look: "ghost_surge", hold_s: 0.05 })]
}

// The determinant: the two live crystals whose vectors from his core span
// the most area, and that area (half the cross product). `()` with fewer
// than two.
fn span_area(core, points) {
    if points.len() < 2 { return (); }
    let best = #{ area: -1.0, a: points[0], b: points[1] };
    for i in 0..points.len() {
        for j in (i+1)..points.len() {
            let a = [points[i][0]-core[0], points[i][1]-core[1]];
            let c = [points[j][0]-core[0], points[j][1]-core[1]];
            let area = abs(a[0]*c[1]-a[1]*c[0]) * 0.5;
            if area > best.area { best = #{ area: area, a: points[i], b: points[j] }; }
        }
    }
    best
}

// The area those two vectors span, shown: a faint fan from his core across
// the segment between them, the triangle filled in. As his core nears their
// line it narrows to the line and is gone.
fn span_fan(core, span) {
    let requests = [];
    if span == () { return requests; }
    for j in 1..6 {
        let t = j.to_float() / 6.0;
        let at = [span.a[0] + (span.b[0]-span.a[0])*t, span.a[1] + (span.b[1]-span.a[1])*t];
        requests.push(ghost_link("basis.span." + j, core, at, [0.56, 0.84, 1.0, 0.12]));
    }
    requests
}

// The aura collapsing onto the subspace that is left: parallel strands of the
// guard close onto the surviving line through the origin (or onto the point).
fn collapse_aura(boss, origin, axis, progress) {
    let requests = [];
    let o = origin;
    let along = if axis[0] == 0.0 && axis[1] == 0.0 { [1.0, 0.0] } else { axis };
    let normal = [-along[1], along[0]];
    let width = boss.size[1]*0.44*(1.0-progress);
    let length = if axis[0] == 0.0 && axis[1] == 0.0 { boss.size[0]*0.5*(1.0-progress) }
                 else { boss.size[0]*0.9 + 60.0*progress };
    let fade = 0.85*(1.0-progress*0.6);
    for k in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        let off = [normal[0]*width*k, normal[1]*width*k];
        let from = [o[0]+off[0]-along[0]*length, o[1]+off[1]-along[1]*length];
        let to = [o[0]+off[0]+along[0]*length, o[1]+off[1]+along[1]*length];
        let glow = if k == 0.0 { [0.80, 0.92, 1.0, fade] } else { [0.51, 0.74, 1.0, fade*0.6] };
        requests.push(ghost_link("basis.collapse." + (k*2.0).to_string(), from, to, glow));
    }
    requests
}

fn formation_tell(positions) {
    let requests = [];
    for at in positions {
        requests.push(request("effect", #{ at: at, fx: "rune_circle", scale: 0.60, angle: 0.0 }));
    }
    if positions.len() > 0 {
        requests.push(request("sound", #{ cue: "world.crystal.hit", at: positions[0] }));
    }
    requests
}

fn forming_links(positions, progress) {
    let requests = [];
    for i in 0..positions.len() {
        let at = positions[i];
        let r = 25.0 - 9.0 * progress;
        let glow = [0.48, 0.78, 1.0, 0.25 + 0.38 * progress];
        requests.push(ghost_link("forming.v." + i, [at[0], at[1]-r], [at[0], at[1]+r], glow));
        requests.push(ghost_link("forming.h." + i, [at[0]-r, at[1]], [at[0]+r, at[1]], glow));
    }
    requests
}

// `standing` crystals were left when it failed: two or more is a line he
// crossed, which shatters it hardest.
fn break_basis(boss, positions, generation, standing) {
    let requests = dismiss_basis(generation, positions.len());
    for at in positions {
        requests.push(request("burst", #{ at: at, count: 10, speed: 155.0,
            color: [0.63,0.90,1.0,1.0], kind: "shard" }));
        requests.push(request("effect", #{ at: at, fx: "magic_seal_break", scale: 0.75, angle: 0.0 }));
    }
    requests.push(request("burst", #{ at: boss.position, count: 24, speed: 230.0,
        color: [1.0,0.80,0.32,1.0], kind: "spark" }));
    requests.push(request("sound", #{ cue: "enemy.gram_reaper.notice", at: boss.position }));
    requests.push(request("sound", #{ cue: "world.crystal.break", at: boss.position }));
    requests.push(request("camera_shake", #{ amplitude_px: if standing >= 2 { 8.0 } else { 5.0 } }));
    if standing >= 2 {
        let core = drawn_core(boss);
        requests.push(request("burst", #{ at: core, count: 30, speed: 260.0,
            color: [0.62, 0.88, 1.0, 1.0], kind: "shard" }));
        requests.push(request("effect", #{ at: core, fx: "magic_seal_break", scale: 1.3, angle: 0.0 }));
    }
    requests
}

// How long he stays open after his basis fails with `standing` crystals:
// breaking down to one is a stagger; crossing the line of two, or of three,
// opens him wide.
fn opening_s(standing) {
    if standing >= 3 { 4.6 } else if standing == 2 { 3.4 } else { 1.4 }
}

fn severed_links(boss, positions, progress) {
    let requests = [];
    let chest = drawn_core(boss);
    for i in 0..positions.len() {
        let at = positions[i];
        let inwards = [at[0] + (chest[0]-at[0])*progress, at[1] + (chest[1]-at[1])*progress];
        requests.push(ghost_link("basis.drain." + i, inwards, chest, [0.74,0.83,1.0,0.65*(1.0-progress)]));
    }
    requests
}

// How far one blow shoves an anchored crystal, in px, level and upright, and
// how quickly it eases there (per second). A crystal's height tilts the line
// more than its place across does, so an upright shove is the shorter.
fn push_px(upright) { if upright { 30.0 } else { 44.0 } }
fn slide_rate() { 14.0 }

// The heights a crystal can be shoved between, over the floor: low enough to
// strike from below, high enough to strike from above.
fn rise_floor_px() { 36.0 }
fn rise_top_px() { 172.0 }

// An anchored crystal struck (its health dropped since last seen) is shoved
// away from whoever struck it: the player, whom he hunts. A crystal that
// slides level goes left or right, one that rises goes up when struck from
// below and down when struck from above, and one that does both goes the way
// the blow came at it most. It stops at the hall's edges (room to get behind
// it) and short of another crystal. Each tick it eases toward where it was
// shoved, and is held there: the conductor places it.
fn push_anchors(basis, boss, roster, slots, dt) {
    let requests = [];
    let n = slots.len();
    if basis.anchored.len() != n { return #{ basis: basis, requests: requests }; }
    let health = basis_health(roster, basis.generation, n);
    let axes = formation_axes(n);
    let b = basis_bounds(boss);
    for i in 0..n {
        if !basis.anchored[i] || slots[i] == () || health[i] == () { continue; }
        let at = slots[i];
        if health[i] < basis.struck[i] {
            let from = if boss.target_body != () { boss.target_body.position } else { boss.position };
            let away = [at[0]-from[0], at[1]-from[1]];
            // `k` is the part of a position the shove changes: 0 across, 1 up.
            let k = if axes[i] == "rise" || (axes[i] == "both" && abs(away[1]) > abs(away[0])) { 1 } else { 0 };
            let across = 1 - k;
            let dir = if away[k] >= 0.0 { 1.0 } else { -1.0 };
            let low = if k == 1 { b.floor - rise_top_px() } else { b.left + 40.0 };
            let high = if k == 1 { b.floor - rise_floor_px() } else { b.right - 40.0 };
            let track = basis.track[i];
            let to = max(low, min(high, track[k] + dir*push_px(k == 1)));
            for j in 0..n {
                if j == i || slots[j] == () || abs(slots[j][across] - at[across]) >= 46.0 { continue; }
                if dir > 0.0 && slots[j][k] > at[k] { to = min(to, slots[j][k] - 50.0); }
                if dir < 0.0 && slots[j][k] < at[k] { to = max(to, slots[j][k] + 50.0); }
            }
            // Never back past where it stands: a blocked shove is no shove.
            track[k] = if dir > 0.0 { max(at[k], to) } else { min(at[k], to) };
            basis.track[i] = track;
            requests.push(request("burst", #{ at: at, count: 8, speed: 150.0,
                color: [0.62, 0.78, 1.0, 1.0], kind: "streak" }));
            requests.push(request("sound", #{ cue: "world.crystal.hit", at: at }));
        }
        basis.struck[i] = health[i];
        let to = basis.track[i];
        if abs(to[0]-at[0]) > 0.05 || abs(to[1]-at[1]) > 0.05 {
            requests.push(request("place_summon", #{ label: "reaper_basis",
                serial: [basis.generation, i], position: [eased(at[0], to[0], dt), eased(at[1], to[1], dt)] }));
        }
    }
    #{ basis: basis, requests: requests }
}

fn eased(at, to, dt) {
    let gap = to - at;
    if abs(gap) < 0.5 { to } else { at + gap*min(1.0, slide_rate()*dt) }
}

// The basis vectors themselves: a ghostly thread from his drawn core to
// each live crystal (where it is, not where it formed), the area the
// strongest pair spans, and his guard, which thins as that area does.
// Non-damaging presentation leases, renewed only while protected.
fn basis_links(boss, slots, basis, stand_core) {
    let requests = [];
    let core = drawn_core(boss);
    let at_core = [core[0]-boss.position[0], core[1]-boss.position[1]];
    for i in 0..slots.len() {
        if slots[i] == () { continue; }
        requests.push(request("lightning", #{ key: "basis.feed."+i.to_string(),
            from: #{ world: slots[i] }, to: #{ body: at_core },
            look: "ghost", glow: [0.56,0.86,1.0,0.60], hold_s: 0.05 }));
    }
    let points = live_points(slots);
    let span = span_area(core, points);
    requests += span_fan(core, span);
    requests += collapse_line(boss, points, stand_height(boss, stand_core), roam_x(boss, basis.positions));
    // An anchored crystal's track: a short, faint rail through it along each
    // way it moves.
    let axes = formation_axes(slots.len());
    for i in 0..slots.len() {
        if slots[i] == () || basis.anchored.len() <= i || !basis.anchored[i] { continue; }
        let at = slots[i];
        if axes[i] != "rise" {
            requests.push(ghost_link("basis.rail." + i, [at[0]-64.0, at[1]], [at[0]+64.0, at[1]],
                [0.50, 0.72, 1.0, 0.22]));
        }
        if axes[i] != "level" {
            requests.push(ghost_link("basis.rise." + i, [at[0], at[1]-64.0], [at[0], at[1]+64.0],
                [0.50, 0.72, 1.0, 0.22]));
        }
    }
    // A spanning pair of 200 px vectors at right angles guards fully.
    let strength = if span == () { 0.0 } else { min(1.0, span.area / 20000.0) };
    requests.push(request("lightning_aura", #{ key: "basis.guard", center: [0.0,-boss.size[1]*0.14],
        half: [boss.size[0]*0.48,boss.size[1]*0.44], look: "aura",
        glow: [0.51,0.74,1.0,0.06 + 0.22*strength], hold_s: 0.025 }));
    requests
}

// The gold core while his guard is down: `exposed` carries him into the
// hold, then `exposed_beat` loops in it (the art's heartbeat: a lub at 0.08 s
// of each 0.8 s, a weaker dub, then rest). `t` is how long the guard has been
// down. A few gold sparks leave the core on each lub.
fn core_heart(boss, t, dt) {
    let into = 0.85;
    let beat = 0.8;
    if t < into {
        return [beats::pose("exposed", t)];
    }
    let now = (t - into) % beat;
    let before = (t - dt - into) % beat;
    let requests = [beats::pose("exposed_beat", now)];
    if t - dt >= into && before < 0.08 && now >= 0.08 {
        requests.push(request("burst", #{ at: drawn_core(boss), count: 7, speed: 85.0,
            color: [1.0, 0.82, 0.36, 1.0], kind: "spark" }));
    }
    requests
}

fn basis_step(basis, boss, roster, new_phase, stand_core, dt) {
    let requests = [];
    let active = boss.alive && boss.awake && !boss.driven && !boss.invulnerable &&
                 !boss.between_phases && boss.room != ();
    // Materialize the initial basis during the intro, before the first
    // attack. Intrinsic intro immunity remains encounter-owned.
    let intro = roster != () && (roster.phase == "intro" || boss.between_phases)
                && boss.alive && !boss.driven && boss.room != ();
    let n = basis.positions.len();
    // The basis can form during a phase lock. Remove it on defeat or possession.
    if !active && !intro {
        if basis.stage == "ready" || basis.stage == "await" {
            requests += dismiss_basis(basis.generation, n);
        }
        basis.stage = "absent";
        basis.age = 0.0;
        basis.positions = [];
        return #{ basis: basis, active: false, guarded: false, slots: [], requests: requests };
    }
    if new_phase {
        if basis.stage == "ready" || basis.stage == "await" {
            requests += dismiss_basis(basis.generation, n);
        }
        basis.stage = "absent";
    }
    // Measured from where his chest is now: walking onto a dependent line is
    // what leaves the rest of the basis without a span.
    let origin = drawn_core(boss);
    let slots = live_basis(roster, basis.generation, n);
    if basis.stage == "ready" && span_rank(origin, slots) < 2 {
        // The basis fails when what is left of it no longer spans the plane.
        // Remaining satellites shatter in the same beat, and the aura
        // collapses onto the subspace they span; no hidden timer sets immunity.
        basis.origin = origin;
        basis.axis = span_axis(slots);
        let standing = live_points(slots).len();
        requests += break_basis(boss, basis.positions, basis.generation, standing);
        basis.open_for = opening_s(standing);
        basis.stage = "open";
        basis.age = 0.0;
    } else if basis.stage == "absent" && (stand_core != 0.0 || core_is_drawn(boss)) {
        // A formation is laid out from where his core is drawn: it waits
        // for the first drawn row.
        basis.stage = "forming";
        basis.age = 0.0;
        basis.positions = basis_positions(boss, basis_count(roster, boss), stand_core);
        basis.origin = origin;
        requests += formation_tell(basis.positions);
    } else {
        basis.age += dt;
    }
    // The opening includes the reconstruction tell, and the guard collapsing
    // onto the subspace that was left.
    if basis.stage == "open" && basis.age < 0.24 {
        requests += severed_links(boss, basis.positions, basis.age / 0.24);
    }
    if basis.stage == "open" && basis.age < 0.6 && basis.positions.len() >= 3 {
        requests += collapse_aura(boss, basis.origin, basis.axis, basis.age / 0.6);
    }
    if basis.stage == "open" && basis.age >= basis.open_for {
        basis.stage = "forming";
        basis.age = 0.0;
        basis.positions = basis_positions(boss, basis_count(roster, boss), stand_core);
        basis.origin = origin;
        requests += formation_tell(basis.positions);
    }
    if basis.stage == "forming" && basis.age < 0.80 {
        requests += forming_links(basis.positions, basis.age / 0.80);
    }
    if basis.stage == "forming" && basis.age >= 0.80 {
        if basis.positions.len() >= 3 {
            basis.generation += 1;
            let anchored = formation_anchors(basis.positions.len());
            let axes = formation_axes(basis.positions.len());
            basis.anchored = anchored;
            basis.struck = [];
            basis.track = [];
            for i in 0..basis.positions.len() {
                basis.struck.push(0);
                basis.track.push(basis.positions[i]);
                // An anchored crystal's health is never spent: a blow only
                // shows as a drop in it, and shoves it along its track.
                requests.push(request("boss_summon", #{ label: "reaper_basis", serial: [basis.generation,i],
                    position: basis.positions[i], half_size: if anchored[i] { [23.0,23.0] } else { [21.0,21.0] },
                    character_id: crystal_character(axes[i]),
                    health: if anchored[i] { 9999 } else { 2 }, side: "boss", keeps_contact_damage: false }));
            }
            basis.stage = "await";
            basis.age = 0.0;
        } else {
            // Never hide a missing target or make a cramped room unwinnable.
            basis.stage = "open";
            basis.open_for = 3.4;
            basis.age = 2.70;
        }
    }
    // A new generation cannot be satisfied by the previous generation.
    n = basis.positions.len();
    slots = live_basis(roster, basis.generation, n);
    if basis.stage == "await" {
        if complete_basis(slots) {
            basis.stage = "ready";
            basis.age = 0.0;
            let health = basis_health(roster, basis.generation, n);
            for i in 0..n { basis.struck[i] = health[i]; }
            requests.push(request("burst", #{ at: boss.position, count: 14, speed: 110.0,
                color: [0.55,0.86,1.0,1.0], kind: "spark" }));
        } else if basis.age >= 0.50 {
            requests += dismiss_basis(basis.generation, n);
            basis.stage = "open";
            basis.open_for = 3.4;
            basis.age = 2.70;
        }
    }
    let guarded = basis.stage == "ready" && span_rank(origin, slots) == 2;
    if guarded {
        // Track the crystals where they are; a broken one keeps its last place.
        for i in 0..n {
            if slots[i] != () { basis.positions[i] = slots[i]; }
        }
        let pushed = push_anchors(basis, boss, roster, slots, dt);
        basis = pushed.basis;
        requests += pushed.requests;
        requests += basis_links(boss, slots, basis, stand_core);
    }
    #{ basis: basis, active: active, guarded: guarded, slots: slots, requests: requests }
}

fn glide(boss, slots, dt, cut) {
    let hall = boss.hall;
    let target = boss.target_body;
    let side = if abs(target.position[0]-boss.position[0]) < 14.0 { boss.side }
               else if target.position[0] < boss.position[0] { -1.0 } else { 1.0 };
    let desired = formation_limit(target.position[0]-side*118.0, slots);
    let x = clamp_x(desired, hall, boss.size[0]*0.5+16.0);
    let hover = min(45.0, max(0.0, (hall.floor-target.position[1]-45.0)*0.42));
    let y = hall.floor-boss.size[1]*0.5-2.0-hover;
    let speed = if boss.enraged { 225.0 } else { 182.0 };
    let dx = x-boss.position[0];
    let vx = max(-speed, min(speed, dx*4.0));
    let vy = max(-116.0, min(116.0, (y-boss.position[1])*4.0));
    let requests = [
        request("boss_drive", #{ velocity: [vx,vy] }),
        request("conducted_pose", #{ side: side }),
    ];
    cut.held = false;
    cut.drive = true;
    if abs(vx) >= 35.0 {
        cut.glide_s += dt;
        requests.push(beats::pose("walk", cut.glide_s % 0.88));
        cut.pinned = true;
    } else {
        cut.rest_s = (cut.rest_s + dt) % idle_s();
        cut.pinned = true;
        requests.push(beats::pose("idle", cut.rest_s));
    }
    #{ cut: cut, requests: requests }
}

// At rest he breathes in his `idle` row, named by the conductor rather than
// left to the engine, so his core is always where a row it drew puts it. The
// row is 8 frames of 0.12 s, looped.
fn idle_s() { 0.96 }

fn perform() {
    let boss = this.trigger;
    let frame = beats::advance(this.state.beat, boss, this.dt);
    let beat = frame.beat;
    let cut = this.state.cut;
    let requests = this.requests;
    let roster = this.observe.boss_roster;
    // He weakens only when what is left of his basis stops spanning the
    // plane where he stands: never on his own, never on a timer.
    let new_phase = boss.between_phases && !cut.transition;
    let guard = basis_step(this.state.basis, boss, roster, new_phase, cut.stand_core, this.dt);
    this.state.basis = guard.basis;
    requests += guard.requests;
    requests.push(request("boss_guard", #{ guarded: guard.guarded }));
    // The heart's clock runs only while the guard is down.
    if !(guard.active && !guard.guarded) { cut.open_s = 0.0; }
    // A phase lock plays its transition row through: `phase_shift` into
    // Phase II, `ascend` into the enrage, while the new basis forms.
    let shift = if roster == () || !boss.between_phases || !boss.alive || boss.driven { () }
                else if roster.phase == "phase1" || roster.phase == "transition" { "phase_shift" }
                else if roster.phase == "phase2" || roster.phase == "stagger" { "ascend" }
                else { () };
    if shift != () {
        if !cut.transition {
            cut.shift_s = 0.0;
            requests.push(request("burst", #{ at: boss.position, count: 22, speed: 235.0,
                color: [0.68, 0.39, 1.0, 1.0], kind: "spark" }));
            requests.push(request("sound", #{ cue: "enemy.gram_reaper.notice", at: boss.position }));
            requests.push(request("camera_shake", #{ amplitude_px: 6.0 }));
        }
        cut.shift_s += this.dt;
        if cut.drive {
            requests.push(request("boss_drive", #{}));
            cut.drive = false;
        }
        requests.push(beats::pose(shift, min(cut.shift_s, 1.075)));
        cut.pinned = true;
        cut.transition = true;
        this.state.beat = beat;
        this.state.cut = cut;
        this.requests = requests;
        return;
    }
    // A skipped warning must never turn into an untelegraphed strike when
    // the nodes reappear. Possessed attacks retain their normal controls.
    if frame.started { cut.cast_allowed = guard.guarded || boss.driven; }
    if !guard.guarded && !boss.driven { cut.cast_allowed = false; }
    cut.wisp_s -= this.dt;
    if guard.active && guard.guarded && cut.wisp_s <= 0.0 {
        cut.wisp_s = if abs(boss.velocity[0]) > 60.0 { 0.16 } else { 0.31 };
        requests.push(request("effect", #{ at: [boss.position[0]-boss.side*20.0, boss.position[1]+boss.size[1]*0.35],
            fx: "shadow_wisp", scale: 0.58, angle: if boss.side < 0.0 { 3.14159 } else { 0.0 } }));
    }
    let pursuing = guard.active && guard.guarded && boss.hall != () && boss.target_body != ()
                   && (beat.stage == "idle" || (beat.stage == "recovery" &&
                       (beat.age > 0.46 || !cut.cast_allowed))) && guard.basis.age >= 0.21;
    if pursuing {
        // His stance: where his core is drawn while he glides, eased. Read
        // only when the row drawn last tick was his glide's own (`walk` or
        // `idle`: he glided then), never an attack's recovery, whose core
        // sits elsewhere and would carry every later formation off his
        // height.
        if core_is_drawn(boss) && cut.drive {
            let seen = drawn_core(boss)[1] - boss.position[1];
            cut.stand_core = if cut.stand_core == 0.0 { seen } else { cut.stand_core*0.9 + seen*0.1 };
        }
        let motion = glide(boss, guard.basis.positions, this.dt, cut);
        cut = motion.cut;
        cut.transition = boss.between_phases;
        this.state.cut = cut;
        this.state.beat = beat;
        this.requests = requests + motion.requests;
        return;
    }
    if cut.drive {
        requests.push(request("boss_drive", #{}));
        cut.drive = false;
    }
    if guard.active && !guard.guarded {
        // All the timing and visuals follow the same guard decision. Pin the
        // gold-core row until confirmed reconstitution, not for a fixed clip.
        let y = if boss.hall != () { min(boss.hall.floor-boss.size[1]*0.5-1.0,
                                            boss.position[1]+180.0*this.dt) }
                else { boss.position[1] };
        requests.push(request("conducted_pose", #{ pose: #{ position: [boss.position[0],y], velocity: [0.0,0.0] }, side: boss.side }));
        cut.held = true;
        cut.open_s += this.dt;
        requests += core_heart(boss, cut.open_s, this.dt);
        cut.pinned = true;
        cut.transition = boss.between_phases;
        this.state.beat = beat;
        this.state.cut = cut;
        this.requests = requests;
        return;
    }
    if frame.started && boss.room != () {
        if cut.cast_allowed && beat.stage == "warning" {
            let cue = switch beat.key {
                "reaper_projection" => "boss.gram_reaper.projection_tell",
                "reaper_edge_volley" => "boss.gram_reaper.edge_tell",
                "reaper_null_space" => "enemy.gram_reaper.notice",
                "reaper_transpose" => "enemy.gram_reaper.notice",
                _ => "enemy.gram_reaper.tell",
            };
            requests.push(request("sound", #{ cue: cue, at: boss.position }));
        }
        let x = boss.position[0];
        let y = boss.position[1];
        let feet = y + boss.size[1] * 0.5;
        let hall = if boss.hall == () { #{ left: 0.0, right: boss.room[0], floor: feet } }
                   else { boss.hall };
        let target_x = if boss.driven || boss.target_body == () { x + boss.facing * 120.0 }
                       else { boss.target_body.position[0] };
        let target_y = if boss.driven || boss.target_body == () { hall.floor-22.0 }
                       else { min(hall.floor-16.0, boss.target_body.position[1]+6.0) };
        if boss.driven { hall.floor = min(hall.floor, feet); }
        cut.anchor = boss.position;
        cut.ground_y = hall.floor - boss.size[1] * 0.5 - 1.0;
        cut.side = if target_x < x { -1.0 } else { 1.0 };
        cut.aim = [target_x, target_y];
        cut.regions = cuts_for(beat.key, hall, x, target_x, cut.side);
        if beat.key == "reaper_transpose" {
            cut.destination = transpose_destination(boss,hall,guard.basis.positions,target_x);
            cut.arrival_side = if target_x < cut.destination[0] { -1.0 } else { 1.0 };
            if abs(cut.destination[0]-x) < 35.0 { cut.cast_allowed = false; }
        }
    }

    let pose = pose_for(beat.key);
    let warning = cut.cast_allowed && beat.stage == "warning";
    let strike = cut.cast_allowed && beat.stage == "strike";
    let recovery_s = 0.32;
    let lift_s = 0.20;
    let recovering = cut.cast_allowed && beat.stage == "recovery" && beat.age < recovery_s + lift_s;
    // Two halves of the existing vanish row. Frame 3 is fully disembodied
    // at the origin; frame 4 is fully disembodied at the locked destination.
    // On release the normal controller takes over at the admitted position.
    if beat.key == "reaper_transpose" && (warning || strike) && !boss.driven && boss.room != () {
        let at = if warning { cut.anchor } else { cut.destination };
        let side = if warning { cut.side } else { cut.arrival_side };
        requests.push(request("conducted_pose", #{ pose: #{ position: at, velocity: [0.0,0.0] }, side: side }));
        cut.held = true;
        let elapsed = if warning { min(0.319,0.32*frame.progress) }
                      else { min(0.639,0.32+0.32*frame.progress) };
        requests.push(beats::pose("vanish",elapsed));
        cut.pinned = true;
        if warning { requests += transpose_omen(cut,frame.progress); }
        if strike && frame.entered {
            requests.push(request("burst", #{ at: at, count: 20, speed: 160.0,
                color: [0.67,0.50,1.0,1.0],kind: "spark" }));
            requests.push(request("sound", #{ cue: "enemy.gram_reaper.notice", at: at }));
        }
        cut.transition = boss.between_phases;
        this.state.beat = beat;
        this.state.cut = cut;
        this.requests = requests;
        return;
    }
    if pose != () && (warning || strike || recovering) && !boss.driven && boss.room != () {
        let y = if warning {
            let descent = min(1.0, frame.progress / 0.50);
            cut.anchor[1] + (cut.ground_y - cut.anchor[1]) * descent
        } else if strike || beat.age < recovery_s { cut.ground_y }
        else { cut.ground_y - 50.0 * min(1.0, (beat.age - recovery_s) / lift_s) };
        let x = if beat.key == "reaper_graph_cut" && !warning {
            let u = if strike { frame.progress } else { 1.0 };
            cut.anchor[0] + cut.side * 54.0 * u
        } else { cut.anchor[0] };
        requests.push(held_pose(cut, x, y));
        cut.held = true;
    } else if cut.held {
        requests.push(request("conducted_pose", #{}));
        cut.held = false;
    }

    if pose != () && (warning || strike) {
        let row_time = if strike { pose.strike_s + (pose.recovery_s - pose.strike_s) * frame.progress }
                       else { min(pose.strike_s - 0.015, pose.strike_s * frame.progress) };
        requests.push(beats::pose(pose.name, row_time));
        cut.pinned = true;
        let damage = switch beat.key {
            "reaper_projection" => 7,
            "reaper_edge_volley" => 4,
            "reaper_null_space" => 11,
            _ => 8,
        };
        if beat.key == "reaper_graph_cut" {
            if strike {
                requests.push(request("held_art_strike", #{ slot: 0, generation: beat.generation,
                    damage: 9, knockback: 0.92 }));
                if frame.entered {
                    requests.push(request("sound", #{ cue: "enemy.gram_reaper.swing", at: boss.position }));
                    // The cut lands where the blade comes down, in front of
                    // him, after the blade has passed: nothing ahead of it.
                    let at = [boss.position[0] + cut.side*96.0, cut.ground_y + boss.size[1]*0.30];
                    requests.push(request("effect", #{ at: at, fx: "air_slice", scale: 1.35,
                        angle: if cut.side < 0.0 { 3.14159 } else { 0.0 } }));
                    requests.push(request("burst", #{ at: at, count: 10, speed: 190.0,
                        color: [0.84, 0.55, 1.0, 1.0], kind: "streak" }));
                    requests.push(request("camera_shake", #{ amplitude_px: 3.0 }));
                }
            }
        } else if beat.key == "reaper_edge_volley" {
            let live = live_points(guard.slots);
            let positions = if guard.guarded && live.len() > 0 { live }
                            else { [[boss.position[0]+cut.side*40.0, boss.position[1]]] };
            requests += volley(frame, cut, positions);
        } else {
            let boxes = beats::boxes_with(frame, cut.regions, beat.key == "reaper_projection", damage, 0.8, look(beat.key, cut.side), [0.5, 0.14, 1.0, 1.0]);
            requests += boxes.requests;
            if beat.key == "reaper_null_space" {
                requests += constellations(frame, cut.regions);
                // The gap between them stays dark: that is the safe place.
            } else if beat.key == "reaper_projection" {
                requests += projection_axis(cut.regions, frame.progress);
            }
            if boxes.fired != () {
                requests += impact(beat.key, cut.regions[boxes.fired], cut.anchor[0]);
            }
        }
    } else if pose != () && recovering {
        // Ordinary recovery in the later phases is NOT a guard break.
        let elapsed = pose.recovery_s + (pose.end_s-pose.recovery_s)*min(1.0,beat.age/recovery_s);
        requests.push(beats::pose(pose.name, elapsed));
    } else if guard.active && guard.guarded && guard.basis.age < 0.21 {
        // Gold is gone on the first protected frame. The skeleton straightens.
        requests.push(beats::pose("exposed", 0.915+0.14*min(1.0,guard.basis.age/0.21)));
        cut.pinned = true;
    } else if boss.alive && boss.awake && !boss.driven {
        cut.rest_s = (cut.rest_s + this.dt) % idle_s();
        cut.pinned = true;
        requests.push(beats::pose("idle", cut.rest_s));
    } else {
        // A driven or fallen Reaper is the engine's to draw. Said every tick:
        // the pin is derived from this script's state each tick, never kept.
        requests.push(beats::pose("", 0.0));
        cut.pinned = false;
    }
    if boss.alive && boss.awake && !boss.driven && boss.between_phases && !cut.transition {
        requests.push(request("burst", #{
            at: boss.position, count: 22, speed: 235.0,
            color: [0.68, 0.39, 1.0, 1.0], kind: "spark",
        }));
    }
    cut.transition = boss.between_phases;
    this.state.beat = beat;
    this.state.cut = cut;
    this.requests = requests;
}
