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
const RUSH_REACH = 470.0;
// The rush hits with its chin: a low box, which a jump goes over.
const RUSH_BOX = [54.0, 21.0];
const WALL_GAP = 10.0;
// It crawls this far from its place, each way, and turns for a target that is
// this far behind it.
const CRAWL_REACH = 350.0;
const BEHIND = 150.0;
const CRAWL_SPEED = [92.0, 112.0, 128.0];
// The carrots hang this far from its place (`ROOT_OFFSETS` of the room).
const ROOTS = [-344.0, 0.0, 344.0];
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
                #{ tag: 2, name: "goals", kind: #{ seq: 3, of: "f32" } },
                #{ tag: 3, name: "floor", kind: "f32" },
                #{ tag: 4, name: "cry_s", kind: "f32" },
                #{ tag: 5, name: "pinned", kind: "bool" },
                #{ tag: 6, name: "held", kind: "bool" },
                #{ tag: 7, name: "trail_s", kind: "f32" },
                #{ tag: 8, name: "home", kind: "f32" },
                #{ tag: 9, name: "crawl_s", kind: "f32" },
                #{ tag: 10, name: "turn_s", kind: "f32" },
                #{ tag: 11, name: "ticket", kind: "u32" },
                #{ tag: 12, name: "sniff", kind: "f32" },
                #{ tag: 13, name: "chew", kind: "f32" },
                #{ tag: 14, name: "meal", kind: "i32" },
                #{ tag: 15, name: "tired", kind: "i32" },
                #{ tag: 16, name: "stun", kind: "f32" },
                #{ tag: 17, name: "fallen", kind: "u32" },
                #{ tag: 18, name: "calm", kind: "f32" },
                #{ tag: 19, name: "regrow", kind: #{ seq: 3, of: "f32" } },
                #{ tag: 20, name: "rush_stopped", kind: "bool" },
                #{ tag: 21, name: "hurt_s", kind: "f32" },
                #{ tag: 22, name: "struck", kind: "bool" },
                #{ tag: 23, name: "shake", kind: "bool" },
            ] },
        ],
        entries: [#{
            key: "perform", phase: "boss_conduct",
            trigger: #{ port: "boss_conduct", selector: "great_puppy_slug" },
            reads: ["room_props", "boss_roster"],
            writes: ["great_puppy_slug.beat", "great_puppy_slug.self"],
            requests: ["attack_mark", "held_damage_box", "drawn_row", "conducted_pose",
                       "projectile", "sound", "camera_shake", "effect", "contact_threat",
                       "boss_vitals", "boss_yield", "pogo_impact", "create_breakables", "retire_creation"],
            limit: 24,
        }, #{
            key: "roots_made", phase: "actor_think",
            trigger: #{ port: "action_result", selector: "roots_made" },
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

// Keep the three marks where the warning put them.
fn aim(at, challengers) {
    let goals = [at - global::GLOB_SPREAD, at, at + global::GLOB_SPREAD];
    if challengers.len() < 2 { return goals; }
    let next = 0;
    let found = false;
    for body in challengers {
        if body.controlled && !found {
            goals[1] = body.position[0];
            found = true;
        } else if next < 3 {
            goals[next] = body.position[0];
            next += 2;
        }
    }
    goals
}

fn crowded(boss, side, roster) {
    if boss.driven || (roster.phase != "phase2" && roster.phase != "enrage") { return false; }
    let behind = 0;
    for body in roster.challengers {
        let dx = (body.position[0] - boss.position[0]) * side;
        let below = body.position[1] + body.size[1] * 0.5 - boss.position[1];
        if abs(dx) <= boss.size[0] * 0.5 && abs(below + boss.size[1] * 0.5) <= 12.0 { return true; }
        if dx < 0.0 && dx >= -130.0 && abs(below) <= boss.size[1] * 0.5 + 12.0 {
            behind += 1;
        }
    }
    behind >= 2
}

fn spit(boss, slug) {
    let mouth = [boss.position[0] + slug.side * (global::HEAD + 16.0), slug.floor - 84.0];
    let requests = [sound("enemy.slime.attack", mouth), splat(mouth, 0.7)];
    for n in 0..global::GLOBS {
        let t = global::GLOB_FLIGHT_S;
        let x = slug.goals[n];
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

// Each root has one loose end. The other part stays in the roof.
fn roots_made() {
    if this.trigger.stage == "rejected" { throw this.trigger.message; }
}

fn root_key(n) { `salt_carrot_${n}` }

fn hang(n) {
    let slug = this.state.self;
    slug.ticket += 1;
    this.requests.push(request("create_breakables", #{
        reply: #{ request: slug.ticket, selector: "ambition::great_puppy_slug/roots_made" },
        objects: [#{ key: root_key(n), look: "salt_carrot_tip",
            at: [slug.home + global::ROOTS[n], 355.0], size: [30.0, 90.0],
            collision: "none", unbreakable: true,
            loose: #{ mass: 1.0, bounce: 0.28, gravity: 1.0, hung: true, manual_release: true } }],
    }));
    this.state.self = slug;
}

// A meal is complete when the last bite goes down. A blow cannot take
// the last point of a phase.
fn feed(boss, x, feet, busy) {
    let slug = this.state.self;
    let floor = if boss.health > 12 { 13 } else if boss.health > 5 { 6 } else { 1 };
    let after = floor - 1;
    let take = 0;
    let nearest = ();
    let hanging = ();
    let distance = 9999.0;
    let which = 0;
    let hit = false;
    let fresh = slug.ticket == 0;
    if fresh { slug.regrow = [0.0, 0.0, 0.0]; }
    let falling = 0;
    for n in 0..3 {
        let key = root_key(n);
        let bit = 1 << n;
        if fresh {
            this.state.self = slug;
            this.hang(n);
            slug = this.state.self;
        } else if boss.practice && slug.regrow[n] > 0.0 {
            slug.regrow[n] = max(0.0, slug.regrow[n] - this.dt);
            if slug.regrow[n] <= 0.0 {
                this.state.self = slug;
                this.hang(n);
                slug = this.state.self;
            }
        }
        for piece in this.observe.room_props {
            if piece.key != key || !piece.alive { continue; }
            if piece.hung {
                let offset = piece.position[0] - x;
                if hanging == () || abs(offset) < abs(hanging) { hanging = offset; }
                continue;
            }
            let dx = piece.position[0] - x;
            // Zero means no meal. Once the slug takes a carrot, a blow
            // that lifts it off the floor must not restart the meal.
            if slug.meal == n + 1 {
                nearest = piece;
                which = n;
                distance = abs(dx);
            } else if piece.on_ground && slug.meal == 0 {
                if abs(dx) < distance {
                    nearest = piece;
                    distance = abs(dx);
                    which = n;
                }
            } else if !piece.on_ground {
                falling = falling | bit;
                let tip = piece.position[1] + piece.size[1] * 0.5;
                if (slug.fallen & bit) == 0 && abs(dx - slug.side * global::HEAD) <= 42.0
                && tip >= feet - boss.size[1] && tip < feet {
                    hit = true;
                    slug.fallen = slug.fallen | bit;
                }
            }
        }
    }
    slug.fallen = slug.fallen & falling;
    let pose = ();
    let speed = 0.0;
    if !boss.awake || boss.invulnerable || boss.between_phases {
        slug.meal = 0;
        slug.stun = 0.0;
    } else {
        if hit { slug.stun = max(slug.stun, 0.8); }
        if boss.health == floor && slug.tired != floor {
            slug.tired = floor;
            if hanging != () { slug.side = if hanging < 0.0 { -1.0 } else { 1.0 }; }
            slug.stun = 3.0;
        }
        // A carrot on the floor brings it round: a blow must not delay a meal.
        if nearest != () { slug.stun = min(slug.stun, 0.4); }
        if slug.stun > 0.0 {
            slug.stun = max(0.0, slug.stun - this.dt);
            pose = row("dazed", slug.stun, true);
        } else if nearest != () && (slug.meal != 0 || !busy) {
            if slug.meal == 0 {
                slug.meal = which + 1;
                slug.sniff = 0.4;
                slug.chew = 0.0;
                this.requests.push(sound("npc.dog.woof", boss.position));
            }
            if slug.chew == 0.0 { slug.side = if nearest.position[0] >= x { 1.0 } else { -1.0 }; }
            if slug.sniff > 0.0 {
                pose = row("cry", 0.4 - slug.sniff, false);
                slug.sniff = max(0.0, slug.sniff - this.dt);
            } else if slug.chew == 0.0 && distance > global::HEAD + 10.0 {
                speed = slug.side * 160.0;
                slug.crawl_s += this.dt * 1.7;
                pose = row("walk", slug.crawl_s, true);
            } else {
                let before = slug.chew;
                slug.chew += this.dt;
                pose = row("spit", slug.chew % 0.4, false);
                if before == 0.0 || floor(before / 0.4) != floor(slug.chew / 0.4) {
                    let mouth = [x + slug.side * 108.0, feet - 22.0];
                    this.requests.push(sound("kitchen.chop", mouth));
                    this.requests.push(request("effect", #{ at: mouth, fx: "sand_burst", scale: 0.32 }));
                }
                if slug.chew >= 1.6 {
                    this.requests.push(request("retire_creation", #{ object: nearest.object }));
                    slug.regrow[which] = 4.0;
                    take = boss.health - after;
                    if after == 0 { this.requests.push(sound("enemy.ai_slop.gurgle", boss.position)); }
                    slug.meal = 0;
                }
            }
        } else { slug.meal = 0; }
    }
    this.requests.push(request("boss_vitals", #{ floor: if take > 0 { after } else { floor }, take: take }));
    this.state.self = slug;
    #{ pose: pose, speed: speed }
}

fn rush_end(slug, x, wall) {
    let chin = [x + slug.side * global::HEAD, slug.floor - 4.0];
    [sound("boss.gnu_ton.stomp", chin), splat(chin, 1.2),
     request("camera_shake", #{ amplitude_px: if wall { 4.0 } else { 3.0 } })]
}

fn perform() {
    let boss = this.trigger;
    let frame = beats::advance(this.state.beat, boss, this.dt);
    let beat = frame.beat;
    let slug = this.state.self;
    let x = boss.position[0];
    let feet = if boss.hall != () && !boss.driven { boss.hall.floor }
               else { boss.position[1] + boss.size[1] * 0.5 };
    // It falls to the floor, and it never goes up to one: a floor more than a
    // small step above its feet is the top of a wall.
    let stand = feet - boss.size[1] * 0.5;
    let y = if stand < boss.position[1] - 24.0 { boss.position[1] }
            else { min(stand, boss.position[1] + 900.0 * this.dt) };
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
        let roster = this.observe.boss_roster;
        slug.shake = beat.key == "slug_slam" && crowded(boss, slug.side, roster);
        if beat.key == "slug_spit" {
            let at = if boss.target_body == () || boss.driven { x + slug.side * 200.0 }
                     else { boss.target_body.position[0] };
            slug.goals = aim(at, if boss.driven { [] } else { roster.challengers });
        }
        slug.trail_s = 0.0;
        slug.rush_stopped = false;
    }

    let warning = beat.stage == "warning";
    let strike = beat.stage == "strike";
    let crawling = false;
    let meal = ();
    slug.hurt_s = max(0.0, slug.hurt_s - this.dt);
    let hit = boss.struck_recently && !slug.struck;
    slug.struck = boss.struck_recently;
    if !boss.alive {
        slug.calm += this.dt;
        vx = 0.0;
        if slug.calm < 0.8 {
            drawn = row("dazed", slug.calm, false);
        } else if slug.calm < 1.52 {
            drawn = row("lie_down", slug.calm - 0.8, false);
        } else {
            drawn = row("rest", slug.calm - 1.52, true);
            if !boss.practice {
                this.requests.push(request("boss_yield", #{
                    character: "great_puppy_slug", dialogue: "great_puppy_slug_calm",
                }));
            }
        }
    } else if !boss.driven {
        this.state.self = slug;
        meal = this.feed(boss, x, feet, warning || strike);
        slug = this.state.self;
    }
    if meal != () && meal.pose != () {
        drawn = meal.pose;
        vx = meal.speed;
    } else if boss.alive && !cries && (warning || strike) {
        vx = 0.0;
        let action = if slug.shake { "slug_shake" } else { beat.key };
        switch action {
            "slug_shake" => {
                let region = #{ center: [x, slug.floor - 26.0], half: [110.0, 26.0] };
                if warning {
                    drawn = row("shake_tell", 0.8 * frame.progress, false);
                    this.requests.push(beats::show_box(0, region, frame.progress, false, global::SLIME));
                } else {
                    drawn = row("shake", beat.age, false);
                    this.requests.push(beats::show_box(0, region, 1.0, true, global::SLIME));
                    this.requests.push(beats::strike_box(0, region, beat.generation, 1, 0.3));
                    if frame.entered || (beat.age >= 0.30 && beat.age - this.dt < 0.30) {
                        for side in [-1.0, 1.0] {
                            this.requests.push(splat([x + side * 84.0, slug.floor - 38.0], 0.9));
                        }
                    }
                }
            }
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
                        this.requests.push(request("pogo_impact", #{ at: at, radius: 90.0, damage: 2 }));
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
                } else if slug.rush_stopped || room_ahead(boss, slug.side) <= global::WALL_GAP
                       || (x - slug.home) * slug.side >= global::RUSH_REACH {
                    // Stop the chin hit as soon as it meets a wall.
                    if !slug.rush_stopped {
                        slug.rush_stopped = true;
                        this.requests += rush_end(slug, x, room_ahead(boss, slug.side) <= global::WALL_GAP);
                    }
                    drawn = row("dazed", beat.age, true);
                } else {
                    drawn = row("rush", beat.age, true);
                    vx = slug.side * global::RUSH_SPEED * min(1.0, beat.remaining / 0.25);
                    let chin = #{ center: [x + slug.side * (global::HEAD - 14.0), slug.floor - global::RUSH_BOX[1]],
                                  half: global::RUSH_BOX };
                    this.requests.push(beats::strike_box(0, chin, beat.generation, 1, 0.5));
                    if frame.entered { this.requests.push(sound("boss.trex.growl_snarl_a", boss.position)); }
                    slug.trail_s -= this.dt;
                    if slug.trail_s <= 0.0 {
                        slug.trail_s = 0.14;
                        this.requests.push(splat([x - slug.side * 90.0, slug.floor - 4.0], 0.8));
                    }
                }
            }
            "slug_spit" => {
                if warning {
                    drawn = row("spit_tell", 0.66 * frame.progress, false);
                    for n in 0..global::GLOBS {
                        let spot = #{ center: [slug.goals[n], slug.floor - 18.0], half: [30.0, 18.0] };
                        this.requests.push(beats::show_box(n + 1, spot, frame.progress * 0.6, false, global::SLIME));
                    }
                } else {
                    drawn = row("spit", beat.age, false);
                    if frame.entered { this.requests += spit(boss, slug); }
                }
            }
        }
    } else if !cries && beat.stage == "recovery" && beat.key == "slug_rush" && beat.age < 1.2 && boss.alive {
        if !slug.rush_stopped {
            this.requests += rush_end(slug, x, false);
            slug.rush_stopped = true;
        }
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
        if hit && slug.hurt_s <= 0.0 { slug.hurt_s = 0.6; }
        drawn = if slug.hurt_s > 0.32 { row("hurt", 0.6 - slug.hurt_s, false) }
                else { row(if holds { "idle" } else { "walk" }, slug.crawl_s, true) };
        crawling = !holds;
        vx = if holds { 0.0 } else { slug.side * pace };
    }

    // Only a crawl can bump a body. Each attack has its own strike box.
    if !boss.driven {
        this.requests.push(request("contact_threat", #{ withdrawn: !crawling }));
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
