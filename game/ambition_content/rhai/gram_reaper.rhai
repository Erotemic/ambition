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
            ] },
            #{ key: "gram_reaper.basis", fields: [
                #{ tag: 1, name: "stage", kind: "text 12", initial: "absent" },
                #{ tag: 2, name: "generation", kind: "u32" },
                #{ tag: 3, name: "age", kind: "f32" },
                #{ tag: 4, name: "positions", kind: #{ seq: 6, of: "vec2" } },
                #{ tag: 6, name: "origin", kind: "vec2" },
                #{ tag: 7, name: "axis", kind: "vec2" },
                #{ tag: 8, name: "guides", kind: #{ seq: 4, of: "vec2" } },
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
                       "boss_summon", "dismiss_summon", "lightning_aura"],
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

fn safe_lane(regions, progress) {
    let left = regions[0].center[0]+regions[0].half[0];
    let right = regions[1].center[0]-regions[1].half[0];
    let floor = regions[0].center[1]+regions[0].half[1];
    let glow = [0.40,0.94,0.85,0.45+0.35*progress];
    [
        link("null.safe.left", [left,floor-5.0], [left,floor-141.0], glow),
        link("null.safe.right", [right,floor-5.0], [right,floor-141.0], glow),
        link("null.safe.floor", [left,floor-8.0], [right,floor-8.0], glow),
    ]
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

// The basis is the vectors from the Reaper's chest to each live crystal,
// measured where he is NOW. It guards him while they span the plane. Every
// formation is built so that some crystals lie on one line (a dependent set):
// break the others and bring him onto that line, and what is left of his
// basis no longer spans: he weakens. Any two crystals are such a line, so a
// basis worn down to two always has a way in; the authored sets of three let
// a player who reads the geometry stop breaking sooner.
fn basis_origin(boss) {
    [boss.position[0], boss.position[1]-boss.size[1]*0.18]
}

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

// Crystals on one line through `at`, tilted `deg` from level (90 is a
// column), at the given offsets along it.
fn dependent_line(at, deg, offsets) {
    let r = deg * 3.14159 / 180.0;
    let d = [cos(r), -sin(r)];
    let points = [];
    for k in offsets { points.push([at[0]+d[0]*k, at[1]+d[1]*k]); }
    points
}

// A line of three that falls away from his chest band `c` toward `dir`: he
// lines up where it meets the band, past its end, and the guide line shows
// the spot.
fn falling_line(x, c, dir) {
    dependent_line([x, c], if dir > 0.0 { -20.0 } else { 200.0 }, [60.0, 150.0, 240.0])
}

// The formation for `count` crystals with spread `w`. `s` points from where he
// stands toward the far half of the hall: the line that weakens him is drawn
// there, so the player has to bring him to it. Every crystal is within a
// jump of the floor `f`; `c` is his chest when he stands on it.
fn formation(cx, f, c, w, s, count) {
    switch count {
        // Phase I: a column pair, and one crystal off it. Break the lone one
        // and catch him passing the column.
        3 => [[cx + s*w*0.45, f - 50.0], [cx + s*w*0.45, f - 120.0], [cx - s*w*0.45, f - 95.0]],
        // Phase II: a falling line of three, and two crystals off it.
        5 => falling_line(cx + s*w*0.15, c, s)
             + [[cx - s*w*0.55, f - 60.0], [cx - s*w*0.15, f - 140.0]],
        // Enrage: a column of three and a falling line of three. Clear one
        // line, and the other is his weakness.
        6 => [[cx + s*w*0.62, f - 40.0], [cx + s*w*0.62, f - 90.0], [cx + s*w*0.62, f - 140.0]]
             + falling_line(cx - s*w*0.18, c, -s),
        _ => [],
    }
}

// The authored lines of a formation, as pairs of end crystals: the column
// pair of Phase I, the line of three of Phase II, both lines of the enrage.
fn formation_guides(points) {
    switch points.len() {
        3 => [points[0], points[1]],
        5 => [points[0], points[2]],
        6 => [points[0], points[2], points[3], points[5]],
        _ => [],
    }
}

fn formation_fits(points, b) {
    for i in 0..points.len() {
        let at = points[i];
        if at[0] < b.left || at[0] > b.right || at[1] < 32.0 || at[1] > b.floor-30.0 || at[1] < b.floor-150.0 {
            return false;
        }
        for j in (i+1)..points.len() {
            let o = points[j];
            if (at[0]-o[0])*(at[0]-o[0]) + (at[1]-o[1])*(at[1]-o[1]) < 46.0*46.0 { return false; }
        }
    }
    true
}

fn basis_positions(boss, count) {
    let b = basis_bounds(boss);
    let cx = (b.left + b.right) * 0.5;
    // His chest when he stands on the floor: where he is when he lines up.
    let c = b.floor - boss.size[1]*0.68 - 2.0;
    let s = if boss.position[0] > cx { -1.0 } else { 1.0 };
    let half = (b.right - b.left) * 0.5 - boss.size[0]*0.5;
    for spread in [1.0, 0.85, 0.7, 0.55] {
        for side in [s, -s] {
            let points = formation(cx, b.floor, c, max(120.0, half*spread), side, count);
            if points.len() == count && formation_fits(points, b) { return points; }
        }
    }
    // A smaller hall raises a smaller basis; a cramped one none (never
    // unwinnable: the basis stays open).
    if count > 3 { return basis_positions(boss, if count == 6 { 5 } else { 3 }); }
    []
}

// The rank of the live crystals' vectors from `origin`: 2 when they span the
// plane, 1 when they all lie on one line through it, 0 when none is left. A
// crystal at the chest itself adds no direction.
fn span_rank(origin, slots) {
    let vs = [];
    for at in slots {
        if at != () {
            let v = [at[0]-origin[0], at[1]-origin[1]];
            if v[0]*v[0]+v[1]*v[1] > 36.0 { vs.push(v); }
        }
    }
    if vs.len() == 0 { return 0; }
    for i in 0..vs.len() {
        for j in (i+1)..vs.len() {
            let a = vs[i];
            let b = vs[j];
            let cross = a[0]*b[1]-a[1]*b[0];
            let la = sqrt(a[0]*a[0]+a[1]*a[1]);
            let lb = sqrt(b[0]*b[0]+b[1]*b[1]);
            // Within about five degrees of one line through the origin is
            // the same line.
            if abs(cross) > 0.09*la*lb { return 2; }
        }
    }
    1
}

// The unit direction the surviving crystals lie along, or [0,0] when none
// survives (the aura collapses to a point).
fn span_axis(origin, slots) {
    for at in slots {
        if at != () {
            let v = [at[0]-origin[0], at[1]-origin[1]];
            let l = sqrt(v[0]*v[0]+v[1]*v[1]);
            if l > 0.001 { return [v[0]/l, v[1]/l]; }
        }
    }
    [0.0, 0.0]
}

// Whether `p` lies on the line through `a` and `b`, within `tol` px.
fn on_line(a, b, p, tol) {
    let d = [b[0]-a[0], b[1]-a[1]];
    let l = sqrt(d[0]*d[0]+d[1]*d[1]);
    if l < 0.001 { return false; }
    abs((p[0]-a[0])*d[1] - (p[1]-a[1])*d[0]) / l <= tol
}

// A line through `a` and `b` drawn across the hall: faint while other
// crystals still hold the plane, gold when its crystals are all that is left,
// brighter as his chest nears it. It shows where to bring him.
fn guide_line(key, a, c, only, origin, floor) {
    let d = [c[0]-a[0], c[1]-a[1]];
    let l = sqrt(d[0]*d[0]+d[1]*d[1]);
    if l < 0.001 { return (); }
    let u = [d[0]/l, d[1]/l];
    let reach = 420.0;
    let from = [a[0]-u[0]*reach, a[1]-u[1]*reach];
    let to = [a[0]+u[0]*reach, a[1]+u[1]*reach];
    let gap = abs((origin[0]-a[0])*u[1] - (origin[1]-a[1])*u[0]);
    let near = max(0.0, 1.0 - gap / 160.0);
    let glow = if only { [0.98, 0.84, 0.42, 0.30 + 0.55*near] }
               else { [0.58, 0.80, 1.0, 0.14 + 0.16*near] };
    link(key, clip_floor(from, to, floor), clip_floor(to, from, floor), glow)
}

// The formation's authored lines while two or more of their crystals stand,
// and the last two crystals' line wherever they stand.
fn kernel_lines(boss, origin, points, guides) {
    let requests = [];
    let floor = basis_bounds(boss).floor;
    let shown = false;
    let i = 0;
    while i + 1 < guides.len() {
        let a = guides[i];
        let c = guides[i+1];
        let members = 0;
        for p in points { if on_line(a, c, p, 6.0) { members += 1; } }
        if members >= 2 {
            let only = members == points.len();
            if only { shown = true; }
            let line = guide_line("basis.kernel." + i, a, c, only, origin, floor);
            if line != () { requests.push(line); }
        }
        i += 2;
    }
    if points.len() == 2 && !shown {
        let line = guide_line("basis.kernel.last", points[0], points[1], true, origin, floor);
        if line != () { requests.push(line); }
    }
    requests
}

// Keep a guide line's end off the floor's underside.
fn clip_floor(p, other, floor) {
    if p[1] <= floor { return p; }
    let t = (floor - other[1]) / (p[1] - other[1]);
    [other[0] + (p[0]-other[0])*t, floor]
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
        requests.push(link("basis.collapse." + (k*2.0).to_string(), from, to, glow));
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
        requests.push(link("forming.v." + i, [at[0], at[1]-r], [at[0], at[1]+r], glow));
        requests.push(link("forming.h." + i, [at[0]-r, at[1]], [at[0]+r, at[1]], glow));
    }
    requests
}

fn break_basis(boss, positions, generation) {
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
    requests.push(request("camera_shake", #{ amplitude_px: 5.0 }));
    requests
}

fn severed_links(boss, positions, progress) {
    let requests = [];
    let chest = basis_origin(boss);
    for i in 0..positions.len() {
        let at = positions[i];
        let inwards = [at[0] + (chest[0]-at[0])*progress, at[1] + (chest[1]-at[1])*progress];
        requests.push(link("basis.drain." + i, inwards, chest, [0.74,0.83,1.0,0.65*(1.0-progress)]));
    }
    requests
}

// Use the *observed* positions, not the formation's desired coordinates.
// These are non-damaging presentation leases, renewed only when protected.
fn basis_links(boss, slots) {
    let requests = [];
    let live = [];
    for i in 0..slots.len() { if slots[i] != () { live.push(i); } }
    for n in 0..live.len() {
        let i = live[n];
        requests.push(request("lightning", #{ key: "basis.feed."+i.to_string(),
            from: #{ world: slots[i] }, to: #{ body: [0.0,-boss.size[1]*0.18] },
            look: "tether", glow: [0.56,0.88,1.0,0.76], hold_s: 0.025 }));
        if live.len() < 3 { continue; }
        let next = slots[live[(n+1)%live.len()]];
        requests.push(request("lightning", #{ key: "basis.edge."+i.to_string(),
            from: #{ world: slots[i] }, to: #{ world: next },
            look: "tether", glow: [0.48,0.61,1.0,0.32], hold_s: 0.025 }));
    }
    requests.push(request("lightning_aura", #{ key: "basis.guard", center: [0.0,-boss.size[1]*0.14],
        half: [boss.size[0]*0.48,boss.size[1]*0.44], look: "aura",
        glow: [0.51,0.74,1.0,0.25], hold_s: 0.025 }));
    requests
}

// The gold core, open to attack: it beats like a heart, so it reads as the
// place to hit even while his frame is held.
fn core_pulse(boss, age) {
    let beat = 0.5 + 0.5*sin(age * 6.2832 * 1.6);
    let s = 0.80 + 0.35*beat;
    let requests = [request("lightning_aura", #{ key: "core.pulse", center: [0.0, -boss.size[1]*0.16],
        half: [30.0*s, 34.0*s], look: "aura",
        glow: [1.0, 0.78, 0.30, 0.35 + 0.45*beat], hold_s: 0.03 })];
    // A spray of gold on each beat's rise.
    let phase = (age * 1.6) % 1.0;
    let before = ((age - 0.017) * 1.6) % 1.0;
    if age > 0.05 && phase < before {
        requests.push(request("burst", #{ at: basis_origin(boss), count: 6, speed: 70.0,
            color: [1.0, 0.82, 0.36, 1.0], kind: "spark" }));
    }
    requests
}

fn basis_step(basis, boss, roster, new_phase, dt) {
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
        basis.guides = [];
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
    let origin = basis_origin(boss);
    let slots = live_basis(roster, basis.generation, n);
    if basis.stage == "ready" && span_rank(origin, slots) < 2 {
        // The basis fails when what is left of it no longer spans the plane.
        // Remaining satellites shatter in the same beat, and the aura
        // collapses onto the subspace they span; no hidden timer sets immunity.
        basis.origin = origin;
        basis.axis = span_axis(origin, slots);
        requests += break_basis(boss, basis.positions, basis.generation);
        basis.stage = "open";
        basis.age = 0.0;
    } else if basis.stage == "absent" {
        basis.stage = "forming";
        basis.age = 0.0;
        basis.positions = basis_positions(boss, basis_count(roster, boss));
        basis.guides = formation_guides(basis.positions);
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
    if basis.stage == "open" && basis.age >= 3.40 {
        basis.stage = "forming";
        basis.age = 0.0;
        basis.positions = basis_positions(boss, basis_count(roster, boss));
        basis.guides = formation_guides(basis.positions);
        basis.origin = origin;
        requests += formation_tell(basis.positions);
    }
    if basis.stage == "forming" && basis.age < 0.80 {
        requests += forming_links(basis.positions, basis.age / 0.80);
    }
    if basis.stage == "forming" && basis.age >= 0.80 {
        if basis.positions.len() >= 3 {
            basis.generation += 1;
            for i in 0..basis.positions.len() {
                requests.push(request("boss_summon", #{ label: "reaper_basis", serial: [basis.generation,i],
                    position: basis.positions[i], half_size: [21.0,21.0], character_id: "gram_reaper_basis_node",
                    health: 2, side: "boss", keeps_contact_damage: false }));
            }
            basis.stage = "await";
            basis.age = 0.0;
        } else {
            // Never hide a missing target or make a cramped room unwinnable.
            basis.stage = "open";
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
            requests.push(request("burst", #{ at: boss.position, count: 14, speed: 110.0,
                color: [0.55,0.86,1.0,1.0], kind: "spark" }));
        } else if basis.age >= 0.50 {
            requests += dismiss_basis(basis.generation, n);
            basis.stage = "open";
            basis.age = 2.70;
        }
    }
    let guarded = basis.stage == "ready" && span_rank(origin, slots) == 2;
    if guarded {
        // Track the crystals where they are; a broken one keeps its last place.
        for i in 0..n {
            if slots[i] != () { basis.positions[i] = slots[i]; }
        }
        requests += basis_links(boss, slots);
        requests += kernel_lines(boss, origin, live_points(slots), basis.guides);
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
    } else if cut.pinned {
        requests.push(beats::pose("", 0.0));
        cut.pinned = false;
    }
    #{ cut: cut, requests: requests }
}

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
    let guard = basis_step(this.state.basis, boss, roster, new_phase, this.dt);
    this.state.basis = guard.basis;
    requests += guard.requests;
    requests.push(request("boss_guard", #{ guarded: guard.guarded }));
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
        let elapsed = if guard.basis.stage == "open" { min(0.85,guard.basis.age) }
                      else { 0.85 };
        requests.push(beats::pose("exposed", elapsed));
        requests += core_pulse(boss, guard.basis.age);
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
            let boxes = beats::boxes_with(frame, cut.regions, beat.key == "reaper_projection", damage, 0.8, look(beat.key, cut.side));
            requests += boxes.requests;
            if beat.key == "reaper_null_space" {
                requests += constellations(frame, cut.regions);
                requests += safe_lane(cut.regions, frame.progress);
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
    } else if cut.pinned {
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
