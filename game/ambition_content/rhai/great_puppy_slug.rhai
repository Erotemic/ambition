import "ambition/boss_beats.rhai" as beats;

// The Great Puppy Slug's fight (`boss_profiles.ron`, "great_puppy_slug"). The
// pattern says which move and when. This script crawls it to and fro between
// its moves, draws each move, and says where it hits.
//
// Its body is 244 long and 64 tall; its head is at the front of it.
const HEAD = 96.0;
const SLAM_REACH = [40.0, 176.0];
const SLAM_TALL = 62.0;
const RUSH_SPEED = 330.0;
const RUSH_REACH = 330.0;
// The rush hits with its chin: a low box, which a jump goes over.
const RUSH_BOX = [54.0, 21.0];
const WALL_GAP = 10.0;
// It crawls this far from its place, each way, and turns for a target that is
// this far behind it.
const CRAWL_REACH = 190.0;
const BEHIND = 150.0;
const CRAWL_SPEED = [92.0, 112.0, 128.0];
const GLOBS = 3;
const GLOB_FLIGHT_S = 0.9;
const GLOB_GRAVITY = 1000.0;
const GLOB_SPREAD = 92.0;
const HOWL_AT_S = 0.36;
// Its marks are the green of its back.
const SLIME = [0.25, 1.0, 0.62, 1.1];

fn declare() {
    #{
        provider: "ambition", key: "great_puppy_slug",
        schemas: [
            beats::schema("great_puppy_slug.beat"),
            #{ key: "great_puppy_slug.self", fields: [
                #{ tag: 1, name: "side", kind: "f32", initial: 1.0 },
                #{ tag: 2, name: "goal", kind: "vec2" },
                #{ tag: 3, name: "floor", kind: "f32" },
                #{ tag: 4, name: "cry_s", kind: "f32" },
                #{ tag: 5, name: "pinned", kind: "bool" },
                #{ tag: 6, name: "held", kind: "bool" },
                #{ tag: 7, name: "trail_s", kind: "f32" },
                #{ tag: 8, name: "home", kind: "f32" },
                #{ tag: 9, name: "crawl_s", kind: "f32" },
                #{ tag: 10, name: "turn_s", kind: "f32" },
            ] },
        ],
        entries: [#{
            key: "perform", phase: "boss_conduct",
            trigger: #{ port: "boss_conduct", selector: "great_puppy_slug" },
            writes: ["great_puppy_slug.beat", "great_puppy_slug.self"],
            requests: ["attack_mark", "held_damage_box", "drawn_row", "conducted_pose",
                       "projectile", "sound", "camera_shake", "effect"],
            limit: 24,
        }],
    }
}

fn sound(cue, at) { request("sound", #{ cue: cue, at: at }) }
fn splat(at, scale) { request("effect", #{ at: at, fx: "slime_splat", scale: scale, angle: 0.0 }) }
fn row(name, elapsed, looping) {
    request("drawn_row", #{ on: "body", names: [name], elapsed: elapsed, looping: looping })
}

fn slam_box(x, floor, side) {
    let a = x + side * global::SLAM_REACH[0];
    let b = x + side * global::SLAM_REACH[1];
    beats::box_between(min(a, b), floor - global::SLAM_TALL, max(a, b), floor)
}

// How far it can still slide that way.
fn room_ahead(boss, side) {
    if boss.reach == () { return 1000.0; }
    if side < 0.0 { boss.reach[0] } else { boss.reach[1] }
}

// Glob `n` lands `GLOB_SPREAD` from the next, about where the target stood.
fn goal_of(slug, n) { slug.goal[0] + (n.to_float() - 1.0) * global::GLOB_SPREAD }

fn spit(boss, slug) {
    let mouth = [boss.position[0] + slug.side * (global::HEAD + 16.0), slug.floor - 84.0];
    let requests = [sound("enemy.slime.attack", mouth), splat(mouth, 0.7)];
    for n in 0..global::GLOBS {
        let t = global::GLOB_FLIGHT_S;
        let x = goal_of(slug, n);
        let vx = (x - mouth[0]) / t;
        let vy = (slug.floor - 10.0 - mouth[1]) / t - 0.5 * global::GLOB_GRAVITY * t;
        requests.push(request("projectile", #{
            origin: mouth, dir: [vx, vy], speed: sqrt(vx * vx + vy * vy), gravity: global::GLOB_GRAVITY,
            half_extent: [12.0, 12.0], max_lifetime: t + 0.4, damage: 1, visual_id: "spit",
        }));
        // The place stays lit until the glob is there.
        requests.push(request("attack_mark", #{
            slot: n + 1, center: [x, slug.floor - 18.0], half_extent: [30.0, 18.0], progress: 0.9,
            active: false, color: global::SLIME, hold_s: t,
        }));
    }
    requests
}

fn perform() {
    let boss = this.trigger;
    let frame = beats::advance(this.state.beat, boss, this.dt);
    let beat = frame.beat;
    let slug = this.state.self;
    let x = boss.position[0];
    let feet = if boss.hall != () && !boss.driven { boss.hall.floor }
               else { boss.position[1] + boss.size[1] * 0.5 };
    let y = min(feet - boss.size[1] * 0.5, boss.position[1] + 900.0 * this.dt);
    // Its speed along the floor this tick: `()` leaves it to its controller.
    let vx = ();
    let drawn = ();
    if !slug.held && !boss.awake && !boss.driven {
        slug.home = x;
        slug.side = boss.facing;
        // It sleeps until someone is near.
        slug.crawl_s += this.dt;
        drawn = row("sleep", slug.crawl_s, true);
    }

    // Its entrance: it hears you, and throws its head back and howls. It
    // howls again between its phases.
    let cries = boss.alive && boss.awake && (boss.invulnerable || boss.between_phases) && !boss.driven;
    if cries {
        let before = slug.cry_s;
        slug.cry_s += this.dt;
        if before == 0.0 && boss.target_body != () {
            slug.side = if boss.target_body.position[0] < x { -1.0 } else { 1.0 };
        }
        if before < global::HOWL_AT_S && slug.cry_s >= global::HOWL_AT_S {
            this.requests.push(sound("boss.inugami.howl_large", boss.position));
            this.requests.push(request("camera_shake", #{ amplitude_px: 5.0 }));
        }
        drawn = row("cry", slug.cry_s, false);
        vx = 0.0;
    } else {
        slug.cry_s = 0.0;
    }

    if frame.started {
        slug.side = if boss.target_body != () && !boss.driven && boss.target_body.position[0] < x { -1.0 }
                    else if boss.target_body != () && !boss.driven { 1.0 } else { boss.facing };
        slug.floor = feet;
        slug.goal = if boss.target_body == () || boss.driven { [x + slug.side * 200.0, feet] }
                    else { boss.target_body.position };
        slug.trail_s = 0.0;
    }

    let warning = beat.stage == "warning";
    let strike = beat.stage == "strike";
    if !cries && (warning || strike) {
        vx = 0.0;
        switch beat.key {
            "slug_slam" => {
                let region = slam_box(x, slug.floor, slug.side);
                if warning {
                    drawn = row("slam_tell", 0.8 * frame.progress, false);
                    this.requests.push(beats::show_box(0, region, frame.progress, false, global::SLIME));
                } else {
                    drawn = row("slam", beat.age, false);
                    // It hurts as it lands, not while it lies there.
                    if beat.age >= 0.05 && beat.age < 0.20 {
                        this.requests.push(beats::show_box(0, region, 1.0, true, global::SLIME));
                        this.requests.push(beats::strike_box(0, region, beat.generation, 2, 0.5));
                    }
                    if frame.entered {
                        let at = [x + slug.side * 120.0, slug.floor - 6.0];
                        this.requests.push(sound("boss.gnu_ton.stomp", at));
                        this.requests.push(splat(at, 1.6));
                        this.requests.push(request("camera_shake", #{ amplitude_px: 5.0 }));
                    }
                }
            }
            "slug_rush" => {
                if warning {
                    drawn = row("rush_tell", 0.8 * frame.progress, false);
                    let ahead = slug.side * (global::HEAD + 70.0);
                    let lane = #{ center: [x + ahead, slug.floor - 20.0], half: [70.0, 20.0] };
                    this.requests.push(beats::show_box(0, lane, frame.progress, false, global::SLIME));
                } else {
                    drawn = row("rush", beat.age, true);
                    // It does not leave its cavern.
                    let blocked = room_ahead(boss, slug.side) <= global::WALL_GAP
                               || (x - slug.home) * slug.side > global::RUSH_REACH;
                    vx = if blocked { 0.0 } else { slug.side * global::RUSH_SPEED };
                    let chin = #{ center: [x + slug.side * (global::HEAD - 14.0), slug.floor - global::RUSH_BOX[1]],
                                  half: global::RUSH_BOX };
                    this.requests.push(beats::strike_box(0, chin, beat.generation, 1, 0.5));
                    if frame.entered { this.requests.push(sound("boss.trex.growl_snarl_a", boss.position)); }
                    slug.trail_s -= this.dt;
                    if slug.trail_s <= 0.0 && !blocked {
                        slug.trail_s = 0.14;
                        this.requests.push(splat([x - slug.side * 90.0, slug.floor - 4.0], 0.8));
                    }
                }
            }
            "slug_spit" => {
                if warning {
                    drawn = row("spit_tell", 0.66 * frame.progress, false);
                    for n in 0..global::GLOBS {
                        let spot = #{ center: [goal_of(slug, n), slug.floor - 18.0], half: [30.0, 18.0] };
                        this.requests.push(beats::show_box(n + 1, spot, frame.progress * 0.6, false, global::SLIME));
                    }
                } else {
                    drawn = row("spit", beat.age, false);
                    if frame.entered { this.requests += spit(boss, slug); }
                }
            }
        }
    } else if !cries && beat.stage == "recovery" && beat.key == "slug_rush" && beat.age < 1.2 && boss.alive {
        // It ran out of floor: the time to hit it.
        drawn = row("dazed", beat.age, true);
        vx = 0.0;
    } else if !cries && boss.alive && boss.awake && !boss.driven {
        // Between its moves it crawls, to one end of its cavern and back.
        slug.turn_s = max(0.0, slug.turn_s - this.dt);
        let to_target = if boss.target_body == () { 0.0 } else { (boss.target_body.position[0] - x) * slug.side };
        let blocked = (x - slug.home) * slug.side >= global::CRAWL_REACH || room_ahead(boss, slug.side) <= global::WALL_GAP;
        let holds = blocked && (to_target > 0.0 || slug.turn_s > 0.0);
        if !holds && slug.turn_s <= 0.0 && (blocked || to_target < -global::BEHIND) {
            slug.side = -slug.side;
            slug.turn_s = 1.2;
        }
        let pace = global::CRAWL_SPEED[if boss.enraged { 2 } else if boss.health <= 12 { 1 } else { 0 }];
        slug.crawl_s += this.dt * pace / 92.0;
        drawn = row(if holds { "idle" } else { "walk" }, slug.crawl_s, true);
        vx = if holds { 0.0 } else { slug.side * pace };
    }

    if drawn != () { this.requests.push(drawn); }
    else if slug.pinned { this.requests.push(beats::pose("", 0.0)); }
    slug.pinned = drawn != ();
    if vx != () {
        this.requests.push(request("conducted_pose", #{
            pose: #{ position: [x + vx * this.dt, y], velocity: [vx, 0.0] }, side: slug.side,
        }));
    } else if slug.held { this.requests.push(request("conducted_pose", #{})); }
    slug.held = vx != ();
    this.state.beat = beat;
    this.state.self = slug;
}
