// The boss pattern owns time. This record tracks the edges of each beat.
fn schema(key) {
    #{ key: key, fields: [
        #{ tag: 1, name: "key", kind: "text 96" },
        #{ tag: 2, name: "stage", kind: "text 12", initial: "idle" },
        #{ tag: 3, name: "generation", kind: "u32" },
        #{ tag: 4, name: "duration", kind: "f32" },
        #{ tag: 5, name: "remaining", kind: "f32" },
        #{ tag: 6, name: "age", kind: "f32" },
        #{ tag: 7, name: "driven", kind: "bool" },
    ] }
}

fn advance(beat, boss, dt) {
    let started = false;
    if beat.driven != boss.driven {
        beat.key = "";
        beat.stage = "idle";
        beat.driven = boss.driven;
    }
    let previous = beat.stage;
    let previous_remaining = beat.remaining;
    let active = boss.active;
    let continued = active != () && active.key == beat.key &&
                    (previous == "warning" || previous == "strike");
    if !boss.alive || !boss.awake || boss.invulnerable || boss.between_phases {
        beat.stage = "idle";
        beat.key = "";
        beat.remaining = 0.0;
    } else if boss.telegraph != () {
        let warning = boss.telegraph;
        started = previous != "warning" || beat.key != warning.key || warning.remaining > beat.remaining;
        if started {
            beat.key = warning.key;
            beat.generation += 1;
        }
        beat.stage = "warning";
        beat.remaining = warning.remaining;
    } else if active != () && (continued || boss.driven) {
        if !continued {
            beat.key = active.key;
            beat.generation += 1;
            started = true;
        }
        beat.stage = "strike";
        beat.remaining = active.remaining;
    } else if beat.key != "" {
        beat.stage = "recovery";
        beat.remaining = 0.0;
    }

    let entered = started || previous != beat.stage;
    if entered {
        beat.duration = beat.remaining;
        beat.age = 0.0;
    } else {
        beat.age += dt;
    }
    let progress = fraction(beat, beat.remaining);
    let previous_progress = if entered { 0.0 } else { fraction(beat, previous_remaining) };
    #{ beat: beat, started: started, entered: entered, progress: progress,
       previous_progress: previous_progress }
}

fn fraction(beat, remaining) {
    if beat.duration <= 0.0 { return 0.0; }
    1.0 - min(1.0, remaining / beat.duration)
}

// Save the same rectangle for the warning and the strike.
fn box_kind() {
    #{ record: [
        #{ tag: 1, name: "center", kind: "vec2" },
        #{ tag: 2, name: "half", kind: "vec2" },
    ] }
}

fn box_between(left, top, right, bottom) {
    #{
        center: [(left + right) * 0.5, (top + bottom) * 0.5],
        half: [(right - left) * 0.5, (bottom - top) * 0.5],
    }
}

fn show_box(slot, box, progress, active) {
    show_box(slot, box, progress, active, ())
}

// Light where the blow lands, in the boss's own `color` (linear RGBA).
fn show_box(slot, box, progress, active, color) {
    let mark = #{
        slot: slot, center: box.center, half_extent: box.half,
        progress: progress, active: active,
    };
    if color != () { mark.color = color; }
    request("attack_mark", mark)
}

fn strike_box(slot, box, generation, damage, knockback) {
    request("strike", #{
        slot: slot, generation: generation, at: box.center, shape: #{box: [box.half[0] * 2.0, box.half[1] * 2.0]},
        damage: damage, knockback: knockback, seconds: 0.08,
    })
}

fn slice_at(progress, count) {
    min(count - 1, floor(progress * count.to_float()).to_int())
}

// A number in [0, 1) from a beat's generation and a slot, the same on every
// replay of that beat: the variation in a strike's look is part of the beat.
fn vary(seed, i) {
    let h = (seed * 7919 + i * 104729 + 31337) % 65521;
    let h = (h * h + 17) % 65521;
    h.to_float() / 65521.0
}

// How one layer of a strike or warning looks: which effects (`fx`, one picked
// per point), where across the rectangle (`along`: "floor", "center",
// "column", "base" or "spot"), one point every `every` px up to `most`,
// `scale` between `lo` and `hi`, turned by `angle` plus up to `tilt` either
// way (radians), and `lift` px above the floor for the floor and base rows.
fn style(fx, along, every, most, lo, hi, angle, tilt, lift) {
    #{ fx: fx, along: along, every: every, most: most, lo: lo, hi: hi,
       angle: angle, tilt: tilt, lift: lift }
}

// The effects of `layers` (a list of `style`s) across one rectangle.
fn look_fx(box, layers, seed) {
    let requests = [];
    if layers == () { return requests; }
    let left = box.center[0] - box.half[0];
    let top = box.center[1] - box.half[1];
    let bottom = box.center[1] + box.half[1];
    let n = 0;
    for layer in layers {
        let column = layer.along == "column";
        let length = if column { box.half[1] * 2.0 } else { box.half[0] * 2.0 };
        let count = if layer.along == "base" || layer.along == "spot" { 1 }
                    else { max(1, min(layer.most, (length / layer.every).round().to_int())) };
        for i in 0..count {
            let k = n * 8;
            n += 1;
            let u = (i.to_float() + 0.5 + (vary(seed, k) - 0.5) * 0.6) / count.to_float();
            let at = switch layer.along {
                "floor" => [left + length * u, bottom - layer.lift],
                "center" => [left + length * u, box.center[1]],
                "column" => [box.center[0] + (vary(seed, k + 3) - 0.5) * box.half[0], top + length * u],
                "base" => [box.center[0], bottom - layer.lift],
                _ => box.center,
            };
            let pick = (vary(seed, k + 1) * layer.fx.len().to_float()).floor().to_int();
            requests.push(request("effect", #{
                at: at,
                fx: layer.fx[min(pick, layer.fx.len() - 1)],
                scale: layer.lo + (layer.hi - layer.lo) * vary(seed, k + 2),
                angle: layer.angle + (vary(seed, k + 5) - 0.5) * 2.0 * layer.tilt,
            }));
        }
    }
    requests
}

// Play all rectangles together, or one per equal part of the strike.
fn boxes(frame, regions, in_order, damage, knockback) {
    boxes_with(frame, regions, in_order, damage, knockback, ())
}

// The `field` layers ("warn" or "strike") of a look for rectangle `i`: its
// own entry in `regions` when the look lists one, else the look's own.
fn layers_for(look, field, i) {
    if look == () { return (); }
    let own = if "regions" in look && i < look.regions.len() { look.regions[i] } else { look };
    if field in own { own[field] } else { () }
}

// `boxes`, with a look (`#{ warn: layers, strike: layers }`, or per rectangle
// `#{ regions: [#{ warn, strike }, ...] }`; any part may be left out). A
// rectangle plays its warn layers when its warning begins and its strike
// layers where it strikes; the marks are kept, so the fight still states
// where a strike is live.
fn boxes_with(frame, regions, in_order, damage, knockback, look) {
    boxes_with(frame, regions, in_order, damage, knockback, look, ())
}

// The same, with the warning light in the boss's own `color`.
fn boxes_with(frame, regions, in_order, damage, knockback, look, color) {
    let requests = [];
    let fired = ();
    let count = regions.len();
    let active = frame.beat.stage == "strike";
    if count == 0 || (!active && frame.beat.stage != "warning") {
        return #{ requests: requests, fired: fired };
    }
    let seed = frame.beat.generation;

    let slice = slice_at(frame.progress, count);
    for i in 0..count {
        let box = regions[i];
        if box.half[0] <= 0.0 || box.half[1] <= 0.0 { continue; }
        let live = active && (!in_order || i == slice);
        let progress = if active && in_order {
            max(0.0, min(1.0, count.to_float() * frame.progress - i.to_float()))
        } else { frame.progress };
        if !active || live || (in_order && i > slice) {
            requests.push(show_box(i, box, progress, live, color));
        }
        if live {
            requests.push(strike_box(i, box, frame.beat.generation, damage, knockback));
        }
        if !active && frame.entered {
            requests += look_fx(box, layers_for(look, "warn", i), seed * 31 + i);
        }
    }
    if active && (frame.entered || (in_order && slice != slice_at(frame.previous_progress, count))) {
        fired = if in_order { slice } else { 0 };
        if in_order {
            requests += look_fx(regions[slice], layers_for(look, "strike", slice), seed * 31 + 17 + slice);
        } else {
            for i in 0..count {
                requests += look_fx(regions[i], layers_for(look, "strike", i), seed * 31 + 17 + i);
            }
        }
    }
    #{ requests: requests, fired: fired }
}

fn pose(row, elapsed) {
    let names = if row == "" { [] } else { [row] };
    request("drawn_row", #{ on: "body", names: names, elapsed: elapsed })
}
