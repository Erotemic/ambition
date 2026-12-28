# What a script can call

**State:** design, not started. Read from the code at `f6d2c40065`; nothing was built or run, and the example scripts were not parsed.
**Asked by:** Jon, 2026-12-27.
**Scope:** the requests, observations and triggers of a script: the 56 engine ports with no script name, feedback in each phase, an enemy's
buttons and senses, a driven platform, a body on a path.
**Owner of the problem:** [R1](architecture-review-2026-12-27.md#r1--the-same-feedback-in-each-phase), [R3](architecture-review-2026-12-27.md#r3--a-move-can-call-a-script),
[R4](architecture-review-2026-12-27.md#r4--an-enemy-script-can-press-buttons-and-see-walls), [R9](architecture-review-2026-12-27.md#r9--move-a-platform-take-a-body-along-a-path).

Other pages own the rest. Do not design it here: conditions, tables, events, the script library, modifiers and commands are in
[game rules in scripts](game-rules-in-scripts.md); `hud_value`, `open_panel`, `panel_chosen` and `look` in [panels and looks](declared-panels-and-looks.md); clips by name
(`actor_pose`) in [defaults and overrides](defaults-and-overrides.md); items in [held items as data](held-items-as-data.md); a kernel in [own movement kernel](own-movement-kernel.md).

**Rulings (Jon, 2026-12-27).** Do the important ports now, each with the design that it should have, not only a name. Defaults look good and work alone.
**Rule that stays.** A script asks the owner of a fact; it writes no position, velocity, health or custody itself. No port has the name of one game.

## The 56 ports: the decision

**12 get their own name now. 33 join another port now. 6 wait. 5 stay native.** A port is important when an author of another game needs it for a move, an enemy, a pickup, a
boss or a set piece.

| Now, own name (12) | Script name | Why it is important |
| --- | --- | --- |
| `FighterSpecial` | `move_effect` | A move (data) calls a script. This opens the whole move system |
| `Transit` | `transit` | Blink, teleport, a warp of an enemy |
| `BodyHold` | `hold_body` | A grab by a boss or an enemy |
| `HeldForce` | `force_field` | Wind, water, low gravity, a black hole |
| `ChangeForm` | `change_form` | A power-up, and its loss on a hit |
| `RefillResource` | `refill` | A pickup or a move gives ammunition, mana, energy |
| `MoveModuleEntity` | `move_module_entity` | A shot or trap that a script steers |
| `OwnedEntities` | `owned_entities` | "At most three mines", and to find them again |
| `BossStage` | `boss_stage` | The light, the flash and the name card of a boss |
| `BodyLine` | `body_line` | A hook or a tether that one can see |
| `Dismount`, `Dismiss` | `dismount`, `dismiss_self` | `summon_ride` has a name already; a script that starts a ride must be able to end it |

| Join now (33) | Into | Reason |
| --- | --- | --- |
| `DamageBox`, `Strike`, `BodyStrike`, `RidingHitbox` (and the named `held_damage_box`) | `strike` | Five requests for "hurt what is here", with five spellings of size, push and place |
| `OnGround`, `Tumbling`, `BodyPresses`, `AimedStick`, `PlayingMove`, `BodyRoom`, `BodyAttachments` | `body` | Each is one fact of the same body |
| `Foes`, `SpawnerFoes` | `foes` | One question; a module entity asks for its spawner |
| `Ride`, `Saddle` | `ride` | The two ends of one relation |
| `SpawnerBody`, `ItemState`, `ToucherCredits` | fields of `module_entity_tick` | The entity's own facts |
| `SpawnModuleItem`, `EndOwnedEntity` | `spawn_module_entity { item }`, `end_module_entity { handle }` | One optional field each |
| `BossHealthFloor`, `BossIntangible`, `BossScale` (and `boss_guard`) | `body_state` | Four switches that hold until changed |
| `BossWalk`, `MountWalk` | `walk_to { who }` | The same code for two bodies |
| `FoeLaunch`, `MountLaunch` (and `launch_toucher`) | `launch { who }` | The same |
| `HoldCourse` (and `boss_drive`) | `drive` | Hold a velocity through the body's own controls |
| `SleepArea`, `SlowBodies` | `afflict` | An area, an effect, a time |
| `AimCast` | `rays` | One ray with a fixed reach, where an entry can declare its own |
| `HitMark` | `particle_cue`, cue `hit_mark` | It is one particle look |
| `MovementCooldown` (and `spend_mana`) | `spend` | One price, paid whole or not at all |

| Wait (6) | Reason, and what starts it |
| --- | --- |
| `LimbPose`, `LimbOpening`, `LimbBlow`, `LimbStrike` | No data file can declare a body with limbs (`LimbRig` is built in Rust). When one can: one request `limb { slot, pose, open, blow, strike }`, one adapter |
| `LedgeAhead` | Only the Smash tether asks. `rays` and `surroundings` answer most questions. When a second move hangs on ledges: observation `ledge { at, distance }` |
| `Wear` | One boss puts gear on. `change_form` and `equip` cover power-ups. When a second game draws loose gear: `wear { who, gear, on }` |

| Stay native (5) | Reason |
| --- | --- |
| `LimbBond`, `LightLine` | The look of one boss. `ray` and `lightning` are the general forms |
| `RecoverySpace` | The search space of one Smash recovery, with its match seat |
| `Mark`, `SetMark` | A script keeps a point in its own state and uses `transit`; the beacon is one item's look |

## One vocabulary

These words hold for each new port, and step 9 gives them to the old ones.

| Word | Means | Frame, unit |
| --- | --- | --- |
| `at`, `to` | A place, type `Where` | see below |
| `toward` | A direction, type `Toward`. Its length has no meaning; zero is refused | see below |
| `size` | **Full** width and height, as each trigger says it now. Never a half | world units |
| `velocity`, `speed` | | world axes, +Y down, units per second |
| `seconds` | How long. A second time in one record is `<what>_seconds` | the caller's room clock |
| `damage`, `knockback` | `knockback: 1.3` is a multiple of a normal hit (the shipped band is 1.1 to 1.6). `#{ speed: 400, growth: 2.0 }` is a launch speed | |
| `launch` | Where a hit throws, type `Launch` | see below |
| `who` | Which body, type `Who` | the caller's live room |
| `id` | A body's `SimId`, as text. Replaces the number text "credit" in new values | |
| `slot` | A number that names a held thing of this entry. A held thing stays while the entry asks for it each tick | |
| `reply` | `#{ request: n, selector: "module/entry" }`, always optional. The answer is `action_result` in `actor_think` | |

New file `crates/ambition_combat_port/src/place.rs`. `Where` replaces `Place` and `Spot`; `Launch` replaces `LaunchDirection`. Write a `Field<T>` for each, as `Place` has one now.

```rust
pub enum Where { Body, World([f32; 2]), Offset([f32; 2]), Ahead([f32; 2]), Point(String), Part(PartSpot) }
//  script:      ()    [x, y]           #{offset: [x,y]}  #{ahead: [x,y]}  #{point: "jaw"}  #{part: ..} (as `Spot::Part` now)
pub enum Toward { World([f32; 2]), Ahead([f32; 2]), Aim, Target }          // [x,y]  #{ahead: [x,y]}  "aim"  "target"
pub enum Launch { Away, World([f32; 2]), AwayFrom([f32; 2]), Ahead([f32; 2]), Side(f32) }  // ()  [x,y]  #{away: ..}  #{ahead: ..}  #{side: -1.0}
pub enum Who { Own, Target, Mount, Id(String) }                            // "self"  "target"  "mount"  #{id: ".."}
pub enum Knockback { Feel(f32), Speed { speed: f32, growth: f32 } }
pub enum Shape { Box([f32; 2]), Circle(f32), Span { to: Where, width: f32 } }  // #{box: [w,h]}  #{circle: r}  #{span: #{to: .., width: w}}
```

- `Offset` is on world axes. `Ahead` is in the body's own frame: x the way it faces, y toward its feet; so turned gravity and a mirror are correct. `Point` is a point of its rig.
- `Launch` to the engine's own types: `Away` is no direction (`launch_dir: None`: away from the box, at the engine's angle); `World`, `AwayFrom`, `Ahead` are `HitboxLaunch::World`, `AwayFromSource`,
  `OwnerLocal`; `Side(-1.0 or 1.0)` is the `dir` of `DirectedFeelScale`. In `AwayFrom`, +x points away from the source and +y down.
- `Toward::Aim` is the aimed stick, or the facing when the stick is neutral. `Toward::Target` with no target refuses the request; a ray gives `()`.
- `Where::Body` is where the body is **when the request is lowered**. In `wielded_use` that is after a `transit` of the same call; in the other phases it is the departure, because the body moves in the next tick.
- One resolver, new `crates/ambition_combat/src/place.rs`: `WhereReads` (a `SystemParam`) with `point(scope, &Where, facing: Option<f32>) -> Result<Vec2, NoPlace>`, and
  `WhoReads` with `body(scope, &Who) -> Result<Entity, NoBody>` (`ActorTarget`, `RidingOn`, or a `SimId` in the same `LiveRooms::of`). `ambition_combat` gets a dependency on
  `ambition_mount` for `RidingOn`; that makes no cycle. Take the code from `resolve_place` (abilities), `ray_start` and `body_attachments_of` (combat).
- **A module entity has no `BodyKinematics`.** `ambition_abilities` wraps the resolver: when the scope has `ModuleEntity`, `Body` is `ModuleEntity::pos` and `Ahead` faces +x.
- **A room script has no body.** `()` is refused: "`x::y/tick` runs for a room, which has no place: give `at: [x, y]`".

**Names.** A new port's key ends with its script name (`ambition.combat.strike` is `strike`). The old keys stay: after step 1 an author sees no key.
No field is a reserved word of Rhai, because a script could not write it: not `throw`, `use`, `with`, `is`, `new`, `default`, `match`, `module`, `do`, `in`, `thread`, `shared`.
*Rejected:* rename about 40 old keys; nobody reads them. *Rejected:* keep old and new script names together; the repository has one road.

## The reference after this plan

Phases: **TE** `technique_execution`, **WU** `wielded_use`, **ME** `module_entity_tick`, **BC** `boss_conduct`, **AT** `actor_think` (also groups, room scripts and objects), **CO** `body_contact`,
**HR** `hit_reaction`. **All** is these seven. `= x` is the value when left out.

| Script name | Role | Value | Phases | Answer | Replaces |
| --- | --- | --- | --- | --- | --- |
| `move_effect` | trigger | `position, velocity, size, facing, driven, move_id, params` (a map with the move's own names) | TE | | `FighterSpecial` |
| `module_entity_tick` | trigger | as now, and `spawner: #{id, position, velocity, facing, stick}` or `()`, `item: #{in_world, impact_speed}` or `()`, `id` in each toucher | ME | | 3 ports |
| `body` | observation | `id, position, velocity, size, facing, down, on_ground, tumbling, in_play, driven, pressed: ["jump"], move: #{id, occurrence, aim}` or `()`, `points: [#{name, at}]`, `room: [w, h]`; or `()` | All | | 7 ports |
| `foes` | observation | list of `#{id, position, velocity, size, driven}`, nearest first, then by `id` | TE WU ME BC AT | | 2 ports |
| `ride` | observation | `rides: "no" \| "waits" \| "aboard", mount_alive, ridden, saddle_waits` | TE AT | | 2 ports |
| `surroundings` | observation | `right, left: #{wall, gap: #{distance, width, rise}}`, `floor, ceiling` | AT TE BC | | new |
| `rays` | observation | by the name in the entry's `rays:` list: `#{what: "wall" \| "body" \| "item", at, distance, normal, toward, id}` or `()` | WU TE AT BC | | `AimCast` |
| `owned_entities` | observation | list of `#{kind, handle, position, age}` | TE WU | | same |
| `intent` | request | `stick: [x, y], press, hold, release: [verbs], aim: Toward, face, move: "id", reply` | AT | `started`, or refused: `unknown_move`, `held`, `locked`, `busy` | new |
| `strike` | request | `at = (), shape, damage, knockback = 1.0, launch = (), seconds = 0.0, slot, generation = 0, sound, shown_by_body = false` | TE WU BC AT CO | the trigger `struck` | 5 ports |
| `afflict` | request | `on: Who` or `#{shape, at, side: "foes" \| "others"}`, `effect: "sleep" \| "stun" \| "freeze" \| #{slow: 0.4}`, `seconds` | TE WU BC AT CO | | 2 ports |
| `hold_body` | request | `act: #{seize: #{at, size, seconds, hold_at}} \| #{carry: #{hold_at}} \| #{pummel: #{damage}} \| #{fling: #{damage, knockback, launch}} \| "release"`, `reply` | BC TE AT | `seized` (names the body), `missed`, `flung`, `released`; refused `holds_nobody` | `BodyHold` |
| `force_field` | request | `at, size, force = [0, 0], lift = 0.0, pull: #{at, strength, near}` | BC AT TE CO | | `HeldForce` |
| `transit` | request | `to: Where, through_walls = false, face, velocity = "keep" \| "stop" \| [x, y], reply` | WU TE AT BC CO | `arrived`, `stopped_short`; refused `left_room` | `Transit` |
| `drive` | request | `who = "self", velocity, seconds = 0.0` | BC AT TE | | `HoldCourse`, `boss_drive` |
| `walk_to` | request | `who = "self", x, speed` (0 stops), `reply` | BC AT TE | `arrived`; `replaced` | 2 ports |
| `launch` | request | `who, velocity, flinchless = false` | BC AT TE ME CO | | 3 ports |
| `body_path` | request | `who = "self", points: [Where], seconds, ease = "smooth", through_walls = false, leave_velocity = [0, 0], reply` | AT TE CO | `arrived`, `blocked`, `interrupted`; refused `busy` | new |
| `drive_platform` | request | `platform: "id"` or an object, `to: [x, y], speed = 120.0, ease = "smooth", reply` | All | `arrived`, `replaced`, `gone`; refused `unknown_platform` | new |
| `body_state` | request | `passes_walls, guarded, scale, health_floor`; a field that is left out does not change | BC AT | | 4 ports |
| `boss_stage` | request | `lit = 1.0, flash = 0.0, card = 0.0` | BC | | same |
| `change_form` | request | `form: "row"` or `skin: "row"`, `reply` | TE WU AT CO HR | `changed`, `unchanged`; refused `not_a_form` | same |
| `spend` | cost | `resource = "mana", amount = 0.0, cooldown = 0.0` | WU TE | the call is refused whole | 2 ports |
| `refill` | request | `resource, amount` | All but ME | | same |
| `spawn_module_entity` | request | as now, and `item: "id"` | WU TE | | 2 ports |
| `end_module_entity` | request | `handle` or `()` for the entity itself | ME TE | | 2 ports |
| `move_module_entity` | request | `to: Where` | ME | | same |
| `body_line` | request | `to: Where`, or `()` to remove it | TE WU | | same |
| `dismount`, `dismiss_self` | request | `why = "bailed"`; none | TE AT | | same |
| `sound`, `effect`, `particle_cue`, `burst`, `camera_shake`, `speech_bubble`, `caption`, `lightning`, `attack_mark` | request | as now, with `at: Where = ()` | **All** | | |

**From the cheapest change to the deepest:** a parameter of the move or the placement; a data row (the look of a cue, a projectile, a clip); a script that calls these names; a Rust plugin that installs its
own port with `install_extension_submitted_request` and names it with one `.add`.

## Five scripts

The long form of `declare()`. The [script library](game-rules-in-scripts.md) makes it shorter; the calls stay the same.

**1. A special of a stage fighter, called from its move file.**

```ron
events: [ ( at_s: 0.18, kind: Effect((
    key: "my_game.ground_shock", params: ({ "reach": 140.0, "damage": 9 }),
)) ) ],
```
```rhai
fn declare() { #{ provider: "my_game", key: "ground_shock", entries: [ #{
    key: "shock", phase: "technique_execution", trigger: #{ port: "move_effect", selector: "my_game.ground_shock" },
    params: [ #{ name: "reach", kind: "f32" }, #{ name: "damage", kind: "f32" }, #{ name: "look", kind: "text 40", initial: "rune_circle" } ],
    requests: ["strike", "effect", "camera_shake"],
} ] } }

fn shock() {
    let p = this.trigger.params;
    let feet = this.trigger.size[1] * 0.4;
    for side in [-0.5, 0.5] {
        this.requests.push(request("strike", #{ at: #{ ahead: [side * p.reach, feet] }, shape: #{ box: [p.reach, 24.0] },
            damage: p.damage.to_int(), seconds: 0.12, launch: #{ away: [0.3, -1.0] }, sound: "world.rock.hit" }));
    }
    this.requests.push(request("effect", #{ fx: p.look, at: #{ ahead: [0.0, feet] } }));
    this.requests.push(request("camera_shake", #{ amplitude_px: 6.0 }));
}
```

**2. An enemy that patrols, jumps a gap, hits near and shoots far.** Its placement says `brain: Custom("my_game.bog_guard")`.

```rhai
const NEAR = 70.0; const FAR = 420.0;
fn declare() { #{ provider: "my_game", key: "bog_guard",
    schemas: [ #{ key: "guard", fields: [ #{ tag: 1, name: "way", kind: "f32", initial: 1.0 }, #{ tag: 2, name: "wait", kind: "f32" } ] } ],
    entries: [ #{ key: "think", phase: "actor_think", trigger: #{ port: "actor_think_sighted", selector: "my_game.bog_guard" },
        reads: ["surroundings"], writes: ["guard"], requests: ["intent", "fire"] } ] } }

fn think() {
    let me = this.trigger;
    let s = this.state.guard;
    s.wait = max(0.0, s.wait - this.dt);
    if me.target != () {
        let to = [me.target[0] - me.position[0], me.target[1] - me.position[1]];
        s.way = if to[0] < 0.0 { -1.0 } else { 1.0 };
        let attack = to[0] * s.way < global::NEAR;
        let shoot = !attack && s.wait <= 0.0 && to[0] * s.way < global::FAR;
        if attack || shoot {
            this.requests.push(request("intent", #{ face: s.way, press: if attack { ["attack"] } else { [] } }));
            if shoot { this.requests.push(request("fire", #{ toward: to })); s.wait = 1.6; }
            this.state.guard = s;
            return;
        }
    }
    let ahead = if s.way > 0.0 { this.observe.surroundings.right } else { this.observe.surroundings.left };
    let gap = ahead.gap;
    let edge = gap != () && gap.distance < 14.0;
    let jump = edge && gap.width != () && gap.width < 130.0 && gap.rise < 40.0;
    if me.on_ground && !jump && (edge || (ahead.wall != () && ahead.wall < 12.0)) { s.way = -s.way; }
    this.requests.push(request("intent", #{ stick: [s.way, 0.0], press: if jump && me.on_ground { ["jump"] } else { [] },
        hold: if jump || !me.on_ground { ["jump"] } else { [] } }));
    this.state.guard = s;
}
```

**3. A grappling hook.** An item with `use_behavior: UseSystem`; the selector is the item's id. `hang_on_rope` needs only its anchor (step 5 gives the rest defaults).

```rhai
fn declare() { #{ provider: "my_game", key: "hook", entries: [ #{
    key: "cast", phase: "wielded_use", trigger: #{ port: "wielded_use", selector: "my_hook" }, reads: ["rays"],
    rays: [ #{ name: "line", toward: "aim", reach: 300.0, hits: ["wall", "body", "item"] } ],
    requests: ["spend", "hang_on_rope", "let_go_of_rope", "velocity", "strike", "reel_in", "sound", "particle_cue"],
} ] } }

fn cast() {
    let w = this.trigger;
    if !w.pressed || !w.driven { return; }
    this.requests.push(request("sound", #{ cue: "player.dash" }));
    if w.on_rope { this.requests.push(request("let_go_of_rope", #{})); return; }
    let hit = this.observe.rays.line;
    if hit == () || !w.cooldown_ready { return; }
    this.requests.push(request("spend", #{ cooldown: 0.55 }));
    this.requests.push(request("particle_cue", #{ cue: "hit_mark", at: hit.at }));
    if hit.what == "body" {
        this.requests.push(request("strike", #{ at: hit.at, shape: #{ circle: 22.0 }, damage: 1, launch: #{ away: [-1.0, -0.3] } }));
    } else if hit.what == "item" {
        this.requests.push(request("reel_in", #{ at: hit.at, seconds: 0.4 }));
    } else if hit.at[1] < w.position[1] - 40.0 {
        this.requests.push(request("hang_on_rope", #{ anchor: hit.at }));
    } else {
        this.requests.push(request("velocity", #{ velocity: [hit.toward[0] * 620.0, hit.toward[1] * 620.0] }));
    }
}
```

**4. A boss phase with a stagger.** The first phase cannot end the fight. When it ends the boss falls back, stands open for 1.5 s, then grows and hunts.

```rhai
fn declare() { #{ provider: "my_game", key: "ogre",
    schemas: [ #{ key: "fight", fields: [ #{ tag: 1, name: "stage", kind: "u32" }, #{ tag: 2, name: "floor", kind: "i32" }, #{ tag: 3, name: "left", kind: "f32" } ] } ],
    entries: [ #{ key: "conduct", phase: "boss_conduct", trigger: #{ port: "boss_conduct", selector: "ogre" }, writes: ["fight"],
        requests: ["body_state", "afflict", "launch", "drawn_row", "boss_stage", "camera_shake", "walk_to"] } ] } }

fn conduct() {
    let b = this.trigger;
    let s = this.state.fight;
    if !b.alive || !b.awake { return; }
    if s.stage == 0 {
        s.stage = 1; s.floor = b.health / 2;
        this.requests.push(request("body_state", #{ health_floor: s.floor }));
    } else if s.stage == 1 && b.health <= s.floor {
        s.stage = 2; s.left = 1.5;
        this.requests.push(request("afflict", #{ on: "self", effect: "stun", seconds: s.left }));
        this.requests.push(request("launch", #{ who: "self", velocity: [-160.0 * b.side, -220.0], flinchless: true }));
        this.requests.push(request("camera_shake", #{ amplitude_px: 12.0 }));
    } else if s.stage == 2 {
        s.left -= this.dt;
        this.requests.push(request("boss_stage", #{ flash: max(0.0, s.left - 1.2) }));
        this.requests.push(request("drawn_row", #{ on: "body", names: ["stagger", "hurt"], elapsed: 1.5 - s.left }));
        if s.left <= 0.0 { s.stage = 3; this.requests.push(request("body_state", #{ health_floor: 0, scale: 1.25 })); }
    } else if s.stage == 3 && b.target != () {
        this.requests.push(request("walk_to", #{ x: b.target[0], speed: 150.0 }));
    }
    this.state.fight = s;
}
```

**5. A lift with four floors.** The map has a moving platform `tower_lift` with speed 0. A player who stands beside the shaft calls it. Stand on it to go up one floor (from the top: to the bottom); hop to go on.

```rhai
const FLOORS = [880.0, 640.0, 400.0, 160.0]; const X = 512.0;
fn declare() { #{ provider: "my_game", key: "tower",
    schemas: [ #{ key: "lift", fields: [ #{ tag: 1, name: "floor", kind: "u32" }, #{ tag: 2, name: "moves", kind: "bool" }, #{ tag: 3, name: "asked", kind: "u32" }, #{ tag: 4, name: "stood", kind: "f32" } ] } ],
    entries: [ #{ key: "tick", phase: "actor_think", trigger: #{ port: "story_tick", selector: "tower_room" }, writes: ["lift"], requests: ["drive_platform", "sound"] },
               #{ key: "came", phase: "actor_think", trigger: #{ port: "action_result", selector: "came" }, writes: ["lift"] } ] } }

fn tick() {
    let s = this.state.lift;
    if s.moves { return; }
    let want = s.floor; let rides = false;
    for body in this.trigger.bodies {
        if !body.driven || !body.on_ground { continue; }
        let feet = body.position[1] + body.size[1] * 0.5;
        let far = abs(body.position[0] - global::X);
        if far < 48.0 && abs(feet - global::FLOORS[s.floor]) < 24.0 { rides = true; }
        else if far < 110.0 { for n in 0..4 { if abs(feet - global::FLOORS[n]) < 24.0 { want = n; } } }
    }
    // -1: this rider had its floor. It counts again after a hop.
    s.stood = if !rides { 0.0 } else if s.stood < 0.0 { -1.0 } else { s.stood + this.dt };
    if s.stood > 0.5 { want = (s.floor + 1) % 4; }
    if want != s.floor {
        s.floor = want; s.moves = true; s.stood = -1.0; s.asked += 1;
        this.requests.push(request("drive_platform", #{ platform: "tower_lift", to: [global::X, global::FLOORS[want] + 8.0], speed: 160.0,
            reply: #{ request: s.asked, selector: "my_game::tower/came" } }));
        this.requests.push(request("sound", #{ cue: "world.switch.toggle", at: [global::X, global::FLOORS[want]] }));
    }
    this.state.lift = s;
}
fn came() { if this.trigger.terminal { this.state.lift.moves = false; } }
```

## Steps

Each step is one commit, or more where it says so. It moves every caller (Rhai, linked Rust modules, tests), deletes the old port, and makes the reference again. The ports' `KEY` version goes up when the value
changes, so a stale `.wasm` is refused by name. The first four steps are each useful alone.

### 1. Feedback in each phase, a readable refusal, a reference with phases (R1). Size S

- New `crates/ambition_abilities/src/feedback.rs`: move there `lower_effects`, `lower_body_sounds`, `lower_bursts`, `lower_cues` (from `extension.rs`) and `lower_camera_shakes`, `lower_lightning`, `lower_attack_marks`,
  `expire_attack_marks`, the bubble and the caption (from `ambition_boss_encounter/src/conduct.rs`). Write each as `fn lower_x<L: LowersIn>` that drains `L::PHASE`; join the two `drain_*`/`show_*` pairs, because the macro takes
  one function. Delete the boss crate's own `lower_bursts`.
- `pub fn install(app)` calls `install_submitted_request_in_body_phases!` for each, adds the messages and `AttackMarks`, and installs `expire_attack_marks::<L>` as maintenance in the seven phases. Remove every other install of these
  ports: a second one in a phase is `Refusal::DuplicateOffer`. `expire_attack_marks` now splits by "conducted or not"; make that the phase of the mark.
- Call it **last** in `install_ports` (`crates/ambition_platformer2d_runtime/src/extension_composition.rs`): requests lower in install order, and `()` in `wielded_use` must mean "after the transit".
- Room: use `LiveRooms::of(scope)` in all of them. `lower_effects` reads the body's stamp now, so an effect of a room script has no room.
- `Refusal::MissingPort` gets `offered: Vec<(PortRole, Phase)>`, filled in `entry_port_refusals` from `offers`. `Refusal::text(&PortNames)` has a sentence for each arm; `Display` calls it with no names. New resource
  `PortNames(BTreeMap<PortKey, String>)` in the host; `ExtensionCompositionPlugin` fills it from `script_ports()`. `admit_world` and `reload.rs` print `text`.

```text
my_game::bog/think: `strike` is not offered in `module_entity_tick`. It is offered in `technique_execution`, `wielded_use`, `boss_conduct`, `actor_think`, `body_contact`.
my_game::bog/think: `foes` is an observation. Put it in `reads`, not in `requests`.
my_game::bog/think: no part of this game offers `held_portal_pair`. Its owner is a feature or a plugin that is off.
```

- Move the example `script_port_reference` to `crates/ambition_platformer2d/examples/`, because `create_objects`, `create_breakables`, `consume_*` and `play_cutscene` are installed outside the runtime crate. It builds
  `add_headless_foundation(app)` and `PlatformerEnginePlugins::fixed_tick()` (`engine_preset.rs`), calls `finish`, and gives `AdmittedExtensions.0.offers` to `reference_markdown(&offers)`. Each port prints "Offered in: ...", or
  "Offered only with its plugin". Delete the hand-written phase table at the top of `extension_composition.rs`.

**Test:** `crates/ambition_abilities/src/feedback/tests.rs`, in the form of `extension/force_tests.rs` (a host, a test trigger, one small module): one entry in each of the seven phases asks for `sound` and `camera_shake`, and each message names the
caller's room. Change the `MissingPort` assertion in `crates/ambition_extension_host/src/tests.rs`. **Done when** the reference shows phases.

### 2. A move calls a script (R3). Size M

- `FighterSpecialPort` becomes `MoveEffectPort` (`ambition.combat.move_effect@1`), with the fields of the table. `queue_fighter_specials` becomes `queue_move_effects`; it still passes `message.move_instance` and `action_interval`.
- **Params as a map.** New codec `Params` in `special.rs` for `Vec<(String, SpecialParam)>`: the same bytes as `put_params`; `to_script` builds nested maps and lists from the paths (`half_extents[0]`, `a.b`). Use it in `move_effect`,
  `struck`, `spawn_module_entity` and `module_entity_tick`. Rust modules keep `number("half_extents[0]")`.
- **The key must be known when the cast is checked.** Today only `install_module_technique` declares a key, and a move with an unknown key is refused. A script has no Rust check function. So:
  - `EntryDescriptor.params: Vec<ParamSpec { name: Name, kind: FieldKind, initial: Option<Value> }>` in the SDK, for entries on `move_effect` and `struck`. `declare.rs` reads it with its own `kind_of` and `initial_of`. Legal kinds: `bool`, `f32`, `vec2`,
    `text n`. No `initial` means that the move must state it.
  - A new descriptor field goes in all of these: `module.rs` (`new`, the digest, `put`, `read`), `contract.rs`, `ambition_extension_host/src/inspect.rs`, `ambition_extension_rhai/src/declare.rs` (the list of legal keys), and the literals in
    `ambition_extension_rhai/src/lib.rs`, `ambition_world_port/src/camera.rs`, `ambition_portal2d` tests and `fixtures/extension_fixture_modules`. Raise `API_VERSION`. If the `asks` and `tables` of [game rules](game-rules-in-scripts.md) are built in the same week, raise it once.
  - `ambition_entity_catalog` must not know the SDK: add `TechniqueParams::Declared(Vec<DeclaredParam { name: String, kind: DeclaredKind, required: bool }>)`. Its check refuses an unknown name, a wrong kind and a missing required
    name. `TechniqueOffer.owner` becomes `Cow<'static, str>`. `TechniqueParams` is `Copy` now and cannot stay so: clone where the compiler asks.
  - New `ambition_combat::technique::technique_support(world) -> TechniqueSupport`: the installed table, plus one offer for each admitted **loaded** entry on `move_effect` (`Action`) or `struck` (`OnHit`) whose key nothing declares.
    Call it in `close_preparation_barrier_with_installed_techniques` and in `content/live_reload.rs`, in place of the clone. `ExtensionHostPlugin::finish` has admitted the modules before `PreStartup`, so the order is right.
  - `queue_move_effects` puts the missing `initial` values in before the call.
- **Reload.** Extend `technique_link::link_module_candidate`: a candidate that takes away an entry whose key a move of the running cast names is refused, as it refuses a lost `technique_use` now.

**Test:** new `game/ambition_app/tests/a_move_calls_a_script.rs` (list it in `app_it.rs`): a fixture script and a cast with one move; the press runs the script with its params and one default. In `crates/ambition_characters/src/prepared_tests.rs`: a move with a wrong param name is refused and the message names move, key and param.
**Done when** the next special needs no Rust file. Until step 4, example 1 uses `held_damage_box`.

### 3. An enemy presses buttons and sees (R4). Size M

- New `crates/ambition_combat_port/src/intent.rs` and `crates/ambition_combat/src/extension/intent.rs`. `lower_intents` writes `ActorControl` for the scope and refuses a body with `DrivingParticipant`. Install it **before** `fire`, so both in one tick work.
- `stick` is `LocalAxes`: x is the body's own right (world right in normal gravity), y toward its feet; clamp to length 1. A left-out `stick` is zero: `intent` states the whole of this tick, so a native brain under it does not walk. `face` sets `facing`.
- Verbs are the words of `BodyVerb` in snake case, with `attack` for `Melee`: new `BodyVerb::named(&str)`; an unknown word is refused at the script's line. `press`, `hold` and `release` set the three edges; clear the others. No state is kept, so nothing can leak. A press alone gives a full jump; `hold` is needed for a rise that depends on the hold.
- **`move: "id"`** cannot go in `ActorControlFrame`, which is `Copy`. New component `OrderedMove { id, reply: Option<ActionReply> }`, put on by `lower_intents` and always gone in the same tick, so it is not rollback state.
  `trigger_moveset_moves` gets it as a candidate and as the **first** arm of the choice (`moveset.0.move_by_id`, `ProposedVerb::Unbuffered`, no cancel names), so stun, lag, cost and cooldown refuse it as they refuse a press. That system is at Bevy's
  parameter limit: put the query in the tuple `(combats, enters_at_strike, collision, in_rooms)`. New `settle_ordered_moves` right after it takes the component off and answers: `started`; else `held` (`ControlHolds`), `busy` (a move plays), `locked`.
  An order does not cancel a playing move; `press` does, by the move's own windows.
- **`surroundings`**, new `crates/ambition_combat/src/extension/surroundings.rs`, a context observation. Take `with_room_in_world(world, room, ..)` and `raycast_surfaces`. Reach 400. `wall`: from the side of the box, at knee and head height, no one-way.
  `gap`: rays down each 16 units from the side of the box, from 40 above the feet to 72 below, one-way included; `distance` to the first with no floor, `width` to the next with one or `()`, `rise` is how much higher that floor is. Only for a body on ground.
  `right` and `left` and not "ahead": a body that skids still faces the old way, and a script would turn for ever. Use the body's `ResolvedMotionFrame`. It is computed only for an entry that reads it.

**Test:** beside `a_custom_brain_module_fires_through_the_gate.rs` (same harness, `modules` in `app_it.rs`): example 2 in a room with a gap and a wall: it crosses, turns, hits near, shoots far; the second case runs it with
`with_sync_test_rollback_settings`. A held body does nothing. **Done when** example 2 works as written.

### 4. The types, and one `strike`. Size L, three commits

1. `place.rs` with its types and resolver; `Place`, `Spot`, `LaunchDirection` go. Behaviour is the same.
2. `strike` in the phases of the table, installed with `install_extension_request` (it must run on an empty tick, to release). Rules:
   - A place that is relative to the body gives `HitboxAnchor::FollowOwner`; `[x, y]` gives `World` through `DamageBoxSpawner`. So no "follows" field.
   - Without `slot`: one box for each ask, for `seconds`; 0 is one tick. With `slot`: the rules of `HeldDamageBoxes` as they are (`generation` replaces it, a tick with no ask releases it, a hit-stop releases nothing); `seconds: 0` then means "while I ask".
   - Old value to new value. `half_extent` times 2 is the box; `radius` is the circle; a `Span`'s `from` is `at` and `pad` times 2 is its `width`. `BodyStrike.forward` is `at: #{ahead: ..}` and its `launch` is `#{ahead: ..}`; `StrikeKnockback.dir` is `launch: #{side: ..}`;
     `RidingHitbox.offset` is `at: #{offset: ..}`, and with `follows_owner: false` the module adds its own position and gives `[x, y]`. `lifetime_s` is `seconds`, `hit_sound` is `sound`, `RidingKnockback::LaunchSpeed { base, growth }` is `#{speed, growth}`.
   - The side is `effective_faction`, so a possessed body strikes for its driver. No faction: refused.
   - `StrikeOrigin::of_occurrence(submitted.occurrence)`, and the **move's** facing when the move is the body's own playing one (from `lower_body_strikes`). Without this, a strike is credited to a move that is over.
   - `shown_by_body` adds `DepictedByOwner`; the default draws the engine's plain slash, so a script with no art shows something.
   - `Knockback::Feel` out of `plausible_feel_scale` is refused, with "this is a multiple of a normal hit, not a speed".
   - Not in `hit_reaction`: that phase is after this tick's hits, and a box there would live into the next tick, across a rewind point. Use `projectile` there, and `blast` in `module_entity_tick` (it carries the spawner's credit).
3. Move the callers and delete the five ports. They are Rust modules in `game/ambition_content_modules/src` (18 files) and `game/ambition_demo_smash_modules/src`, `fixtures/extension_fixture_modules`, and the 8 Rhai scripts with `held_damage_box`.
   `grapple`, `dive` and `mark_recall` use `DirectedFeelScale`, which only sets the side: that is `Launch::Side`. `RidingHitbox` users pass `shown_by_body: true`.

**Test:** `crates/ambition_combat/src/extension/tests.rs` has a case for each old port: turn them into cases of `strike`. The parity tests of the boss modules must pass unchanged.

### 5. `body`, `foes`, `ride`, `rays`, `spend`, and `transit` for all. Size M, one commit for each

- `body`: new `crates/ambition_abilities/src/body_now.rs`, from `on_ground_of`, `tumbling_of`, `aimed_stick_of` and their neighbours. The supplier always gives a value (`()` for a room or a module entity): a port with no value faults the call.
- `foes`: from `foe_bodies_of`, sorted by distance, then `SimId`. In `module_entity_tick` it asks for the spawner's relation and measures from the entity. The seeker locks on `id` in place of the credit number.
- `rays`: `EntryDescriptor.rays: Vec<RaySpec { name, from: Where, toward, reach, hits }>`, at most 8, reach at most 800; the places of step 2 again. The supplier finds the specs with `AdmittedExtensions.0.entry_named(context.entry)` and casts with the body of
  `aim_cast_of`, which already asks only the caller's live room and breaks a tie by `SimId`. It does not go through portals.
- `spend`: `settle_costs` reads one port and pays any `ActorResources` by its id. `cooldown` works in `technique_execution` too, so queue the cooldown component there as `WU` does. `cooldown_ready` stays in the triggers.
- `transit`: `Destination::Along` becomes `to: #{offset: direction * distance}`, `through_walls: false`, which uses `blink_target` on the line to the place. `Destination::To` becomes `to: [x, y]`, `through_walls: true`. All phases but `wielded_use` go through `PendingTransit`, which moves in the next tick's `BodyPathSet::Carry`; hold `reply` in it. A body that left its room answers `left_room`.
- Give `hang_on_rope` the defaults of `grapple.rs`'s `ROPE`.

**Test:** the Rust `grapple` stays; example 3 runs beside its tests with the same cases (wall above, wall level, body, item, miss).

### 6. Boss and set-piece requests. Size L, one commit for each line

- `body_state`: `passes_walls` (`PassesSolids`) for any body; `guarded`, `scale` and `health_floor` only for a boss, refused by name for others. **Install it before `conducted_pose`.** Now `BossIntangible` is installed after it, so a pose and "intangible" in one call work one tick late
  (about 90%, read only).
- `drive`: `CommandedVelocity` gets `left: f32`. `drive_commanded_velocities` removes it when `left < 0`, else applies it and subtracts the tick's time. So a drive asked each tick holds, and one that nobody asks for ends by itself after a reload or a death. Delete `HeldCourse`,
  `retire_drives_without_a_conductor`. Keep `drive_bosses`' care for a mounted boss (release `PoseHold::Ride`, claim it at the end). One change: a control hold stopped a `HeldCourse` and does not stop a drive (the shark; about 80% harmless).
  `gram_reaper` and `new_car` must ask each tick.
- `walk_to`: one adapter from `walk_bosses` and `walk_mounts`; the reply lives in a marker `ScriptedWalk` that replaces `ScriptedMountWalk`. `launch`: `BodyFlightState::stage_launch`; in `module_entity_tick` the toucher is `#{ id: .. }`.
  `fights_beside` bosses (GNU-ton) pass `#{ id: this.observe.mount.id }`: add `id` to the `mount` observation.
- `afflict`: `HitStatusKind` for sleep, stun (`Paralyze`) and freeze, by the longer time; `slow` as `lower_slows`. A stun also ends the playing move (`cancel_move_playback(.., Interrupted)`). The old users pass `side: "others"`.
- `force_field`: `lower_held_forces::<L>` in its phases. `min`, `max` become `at`, `size`; `well { at, pull, near }` becomes `pull: #{at, strength, near}`; `lift` (0 to 1, the part of its own gravity that a body loses) and `force` stay. Drop `slot`: the
  field acts in each tick that asks for it and has no state. Wind of a room is one `story_tick` entry.
- `hold_body`: the five acts of `BodyHold` as they are; `Throw` is `fling`, because `throw` is a word of Rhai. `reach_offset` is `at: #{ahead: ..}`, `hold_s` is `seconds`. `hold_at` is a `Where`: `#{point: ..}` or `#{ahead: ..}`; no caller uses a point and an offset together. The reply
  names the held body in `subjects` of `action_result`. The capture relation (`ambition_combat::capture`) owns the rest.
- `boss_stage` gets its name.

**Test:** example 4 in `game/ambition_app/tests/the_boss_stage_has_scripted_pyro.rs`, which has a conducted boss: the health stops at the floor, the boss starts no move for 1.5 s, then grows. A boss takes a staged launch as any body does: `integrate_sim_bodies` steps
it, and the kernel spends `take_launch`. Not run: how far a boss in free flight goes back from `[-160, -220]`; tune the numbers of the example. The `limb` ports stay as they are.

### 7. `drive_platform` (R9). Size M

- New `crates/ambition_platformer2d_world/src/platforms/drive.rs`; the port is in `crates/ambition_world_port/src/mechanisms.rs`; the adapter is in `mechanism_creation.rs`, written like `set_door` there.
- `MovingPlatformMotion::Driven { from, to, seconds, elapsed, ease }`. `update` moves by it; `last_delta` then carries riders with no new code. `seconds` is distance over speed; `smooth` is `3t² - 2t³`. Another drive starts from where the platform is. A driven platform does not go back to its
  authored route; it stands until the room is built again.
- `find_platform(world, room, name)` gives one platform of the **caller's live room**, by `id` or by an object's `MechanismLift`. `send_lift_from_switch` uses it. The two-stop rule of `send` stays; a lift that a script drives answers `false` to `send`.
- The replies are on the room root: `PlatformDrives(Vec<(String, ActionReply)>)`, rollback state. `settle_platform_drives`, after `MovingPlatformsAdvanced`, answers `arrived`. `MovingPlatformSet` is saved as RON, so the new variant is in it already.
- **Traps.** A platform that may stall is cloned, moved, and moved again by a part (`advance_moving_platforms`): keep all of the state in the variant. A mechanism's lift that is retired answers `gone`: do it in `a_retired_lift_leaves_its_room`. A guest predicts the lift; the script runs in its forecast
  too, so the reply must not decide presentation.

**Test:** `scripted_mechanism.rs`: example 5, up and to the bottom, with a rider; and the same platform id in two live rooms, where only one moves. **Done when** example 5 works as written.

### 8. `body_path` (R9). Size M

- New `crates/ambition_abilities/src/body_path.rs`. Component `BodyPath { points, seconds, elapsed, ease, through_walls, leave_velocity, room, reply }`, rollback state. `follow_body_paths` in `BodyPathSet::Carry`, beside `move_pending_transits`, calls `transit_body` each tick, as `run_zone_passages` and Mary-O's pipe do.
  The places are resolved once, at the start.
- It holds its own bits: `ControlHold::ScriptPath = 1 << 9` and `PoseHold::ScriptPath = 1 << 5`. Do not borrow `Transit`: a door would free it. Claim them again on each tick that lacks them, so a restore is whole.
- It ends, and frees both, when it arrives, when the body dies, leaves play or leaves its room (`interrupted`), or when `through_walls` is false and `shift_frozen_body` moves it less than asked (`blocked`). A body that another `PoseHold` holds is refused with `busy`.
- A driven body may be taken, as by a pipe: the owner is the room, not the brain. Mary-O's pipe stays native; it works.

**Test:** in `ambition_abilities`, one body through three points: held, then free, with the leave velocity; and one that dies half way. One case under `with_sync_test_rollback_settings`.

### 9. The rest of the names, and the old words. Size M

1. `change_form` in its phases with a reply: `form` is the row to wear; `skin` puts a skin on, and takes it off when it is on, as `toggle_skin` does now (`form_change.rs`, one generic function; it still refuses a row that is not a form of the same character), `refill`, `body_line`, `dismount`, `dismiss_self`, `owned_entities`, `move_module_entity`, the fields of `module_entity_tick`, `spawn_module_entity { item }` (use the
   catalog of [held items as data](held-items-as-data.md), not `held_item_by_id`), `end_module_entity { handle }`.
2. The words of the vocabulary in the old requests: `projectile` (`origin`→`at`, `dir`→`toward`, `half_extent`→`size`, `max_lifetime`→`seconds`), `attack_mark`, `blast`, `lightning_aura`, `pull_bodies` (`center`→`at`, halves→`size`, `*_s`→`seconds`), `spawn_module_entity`, `summon_ride`, `boss_summon`,
   `create_actors`, `caption`, `reel_in`, `parry_window`, `fire` (`direction`→`toward`), `body_query` (`origin`→`at`); `held_ray` becomes `ray`, `held_art_strike` becomes `art_strike`. About 120 call sites in 20 scripts and their tests.
   **A half that becomes a full size must be doubled:** do each by hand; the parity tests of the sentry and the vortex show a miss.
3. The page `docs/recipes/` for a script author: the five scripts above, which are the test fixtures, by link. Update `docs/sdk/script-ports.md`.

## Traps for each step

- **Rollback.** What decides the next tick is a component with a rollback registration beside its neighbours (`rollback_registration.rs`). What starts and ends in one tick is not. A reply that is waiting is state: `ActionReply` is serializable.
- **Several live rooms.** `foes`, `rays`, `who`, areas, platforms and feedback ask `LiveRooms::of(scope)`. Never "the" room, never "the" player.
- **Possession.** `actor_think` does not run for a body that a player drives, so `intent` stops there. What must last is a status (`hold_status`), which ticks for each driver.
- **A guest.** Its forecast runs the same scripts. An answer comes again after a correction; entries must accept that, as `action_result` says now.
- **Reload.** A held thing is keyed by the entry's path: a renamed entry releases it in the next tick. A changed `rays` or `params` list changes the module's contract, and that is wanted.
- **A missing asset.** An unknown effect, cue, sound or row draws nothing and is reported once by its owner. It never stops the script.
- **Query conflicts.** An adapter that writes `BodyKinematics` cannot also take `WhereReads`: resolve the places in a first pass, then write.

## Left out, and why

- A visual script, joints, a general render call. Ruled out.
- A script that moves another body by position. `drive`, `launch`, `hold_body` and `body_path` cover it, with an owner.
- The 15 Rust specials and the Rust grapple stay Rust. They work, and the ruling is not to rewrite for show.
- The order of drawing for `body_path` (behind a pipe): the art of an enclosure covers it now.
- Rays through portals, and `strike` in `hit_reaction`: when a game asks.

**Order:** 1, 2, 3 are independent and first. 4 before 5 and 6. 7 and 8 need only 1. 9 last. **Confidence:** the decisions 90%; the size of step 4 and step 6 70%.
