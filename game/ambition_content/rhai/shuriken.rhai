// Shuriken from the hand: a star for each press, straight along the aim, and
// one after another for as long as the slot is held. They cost nothing.
//
// The body pushes its hand out (the `shoot` row, above the hips: the legs walk
// under it). A star is quick and light: it does what one cut of the sword
// does, from across the room, and it does not charge as the fireball does.
const SPEED = 470.0;
const DAMAGE = 1;
const LIFETIME_S = 0.75;
// Seconds between two stars while the slot is held.
const EVERY_S = 0.24;
// How long the row is shown after a throw: the length of `shoot`.
const SHOWN_S = 0.18;
// Half the drawn star.
const HALF = 9.0;
// Where the star starts, in parts of the body's height: in front of the hand.
const AHEAD = 0.30;
const BELOW = 0.02;

fn declare() {
    #{
        provider: "ambition", key: "shuriken",
        schemas: [#{ key: "shuriken.hand", fields: [
            #{ tag: 1, name: "wait", kind: "f32" },
            #{ tag: 2, name: "shown", kind: "f32" },
            #{ tag: 3, name: "showing", kind: "bool" },
        ] }],
        entries: [#{ key: "toss", phase: "technique_execution",
            trigger: #{ port: "technique_use", selector: "shuriken" },
            writes: ["shuriken.hand"],
            requests: ["projectile", "drawn_row", "sound"], limit: 4 }],
    }
}

fn toss() {
    let h = this.state.hand;
    let user = this.trigger.user;
    h.wait = max(0.0, h.wait - this.dt);
    if h.showing { h.shown += this.dt; }
    if (user.pressed || this.trigger.held) && h.wait <= 0.0 && user.names_spawns {
        h.wait = global::EVERY_S;
        h.shown = 0.0;
        h.showing = true;
        // The aim, or straight ahead with none.
        let side = if user.facing < 0.0 { -1.0 } else { 1.0 };
        let aim = user.aim_local;
        let long = (aim[0] * aim[0] + aim[1] * aim[1]).sqrt();
        let lx = if long > 0.2 { aim[0] / long } else { side };
        let ly = if long > 0.2 { aim[1] / long } else { 0.0 };
        let dir = [user.frame_side[0] * lx + user.frame_down[0] * ly,
                   user.frame_side[1] * lx + user.frame_down[1] * ly];
        let tall = user.size[1];
        let ox = lx * global::AHEAD * tall;
        let oy = (global::BELOW + ly * global::AHEAD) * tall;
        let at = [user.position[0] + user.frame_side[0] * ox + user.frame_down[0] * oy,
                  user.position[1] + user.frame_side[1] * ox + user.frame_down[1] * oy];
        this.requests.push(request("projectile", #{
            origin: at, dir: dir, speed: global::SPEED, damage: global::DAMAGE,
            max_lifetime: global::LIFETIME_S, half_extent: [global::HALF, global::HALF], visual_id: "shuriken",
        }));
        this.requests.push(request("sound", #{ cue: "swing.light", at: () }));
    }
    if h.showing {
        if h.shown >= global::SHOWN_S {
            h.showing = false;
            // The body's own row back.
            this.requests.push(request("drawn_row", #{ on: "body", names: [] }));
        } else {
            this.requests.push(request("drawn_row", #{ on: "upper_body", names: ["shoot"],
                                                       elapsed: h.shown, looping: false }));
        }
    }
    this.state.hand = h;
}
