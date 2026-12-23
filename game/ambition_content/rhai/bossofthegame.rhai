// The final boss: the bossofthegame on the shoulders of Full Stack
// (`docs/planning/game/final-boss.md`). He plays a song at you, and your job
// is to make him mess up.
//
// The pattern (`boss_profiles.ron`, "bossofthegame") says which move and
// when. Its times are whole beats of his song: 0.4 s at 150 beats a minute.
// This script says what each move does. Room coordinates, +Y down. "The lane"
// is the height of Full Stack's top, which is the height of the two trusses.
//
// Each note that you cut and each blow that lands is a mistake. Enough
// mistakes break his streak: he stops, and he is open. If you stay beside him
// while he plays, he throws you off with a blast of the amp.
import "ambition/boss_beats.rhai" as beats;

const BEAT_S = 0.4;
// The song's grid: a half beat is 12 ticks of 1/60 s. The song starts when he
// wakes, and a note leaves on a line of the grid, so to cut one is to play on
// the beat. Ticks do not stop for a hit, and the music does not either.
const HALF_BEAT_TICKS = 12;
// Where he stands, right and left of the middle of Full Stack's top.
const SHOULDER_X = 140.0;

// Cut notes that break his streak, by phase.
const NERVE = [4, 5, 6];
// He lies there for eight beats. He gets up in the last part of them.
const FLUB_S = 3.2;
const GETUP_S = 0.86;
// He staggers and sits down hard for this long, then sits with his head down.
const FALL_S = 0.868;

// Blows in a row that he takes before the amp answers.
const PATIENCE = 4;
const PATIENCE_MEMORY_S = 2.4;
const BLAST_WARN_S = 0.6;
const BLAST_LIVE_S = 0.16;
const BLAST_HALF = [120.0, 80.0];

const NOTE_DAMAGE = 3;
// Health that a cut note gives back to the one who cut it.
const CUT_MENDS = 1;
const KEY_DAMAGE = 3;
const SHOCK_DAMAGE = 4;
const SLIDE_DAMAGE = 6;
const BLAST_DAMAGE = 5;

// His solo: one character for each half beat. `l` is a note at your knees (jump it
// or cut it), `h` is one over your head (stay down, or cut it in the air),
// `b` is both. A phrase loops through the strike.
const PHRASES = [
    ["l---l---l---h---", "l---h---l-l-----", "l-l---h---l-l---"],
    ["l-l---h-l---h---", "h---l-l-h---l---", "l-l-l---b-------"],
    ["l-l-h-l-l-h-l-b-", "l-h-l-h-l-l-l-b-", "llh-l-h-llh-b---"],
];
const NOTE_SPEED = [360.0, 400.0, 440.0];

// The last solo. At this health nothing hurts him but his own mistakes. The
// phrase is one strike long, and each new try needs fewer cuts.
const LAST_HEALTH = 8;
const LAST_PHRASE = "l-l-h-l-l-l-h-l-l-h-l-l-h-l-l-l-";
const LAST_NEED = [11, 9, 7, 5];
const LAST_NOTE_DAMAGE = 2;
const LAST_FLUB_S = 5.2;
const LOW_Y = 20.0;
const HIGH_Y = 80.0;

const SHOCK_SPEED = 380.0;

// What he types, letter by letter, and where each key falls beside you.
const TYPED = "killgitpushforcerootdelgg";
const KEY_X = [0.0, -84.0, 62.0, -36.0, 110.0, 0.0, -66.0, 46.0];
const KEY_DROP = 320.0;

const AGENTS = [
    #{ who: "npc_geppetto", row: "band_guitar", x: -500.0, called_by: "boss_call_geppetto", health: 18, yields: "Cut. Cut! ...Take five." },
    #{ who: "npc_wren", row: "band_triangle", x: 520.0, called_by: "boss_call_clause_wren", health: 14, yields: "Okay. That one I can't fix." },
    #{ who: "npc_clause", row: "band_drums", x: 760.0, called_by: "boss_call_clause_wren", health: 16, yields: "This is a good place to stop." },
];
// A beaten agent goes down on one knee in this many ticks, and stays there.
const KNEEL_TICKS = 34;

fn declare() {
    #{ provider: "ambition", key: "bossofthegame",
       schemas: [
           beats::schema("bossofthegame.beat"),
           // The state of his show. The note highway over the stage reads
           // `mistakes`, `flub_s` and `solo` (`ambition_app`, `boss_highway`).
           #{ key: "bossofthegame.show", fields: [
               #{ tag: 1, name: "started", kind: "bool" },
               #{ tag: 2, name: "mistakes", kind: "u32" },
               #{ tag: 3, name: "streak_broken", kind: "u32" },
               #{ tag: 4, name: "nerve_left", kind: "u32" },
               #{ tag: 5, name: "flub_s", kind: "f32" },
               #{ tag: 6, name: "health", kind: "i32" },
               #{ tag: 7, name: "blows", kind: "u32" },
               #{ tag: 8, name: "blow_age_s", kind: "f32" },
               #{ tag: 9, name: "blast_s", kind: "f32" },
               #{ tag: 10, name: "blasts", kind: "u32" },
               #{ tag: 11, name: "side", kind: "f32" },
               #{ tag: 12, name: "part", kind: "u32" },
               #{ tag: 13, name: "solo", kind: "bool" },
               #{ tag: 14, name: "stack_row", kind: "text 16" },
               #{ tag: 15, name: "stack_s", kind: "f32" },
               #{ tag: 16, name: "called", kind: "u32" },
               // How many mistakes this streak can take, and the last solo.
               #{ tag: 17, name: "nerve", kind: "u32" },
               #{ tag: 18, name: "last", kind: "bool" },
               #{ tag: 19, name: "tries", kind: "u32" },
               // The tick the song started on, and whether it has.
               #{ tag: 20, name: "song_from", kind: "u32" },
               #{ tag: 21, name: "sings", kind: "bool" },
               // The tick each agent was beaten on, or 0. It kneels, out of
               // the fight, until the show ends.
               #{ tag: 22, name: "out_0", kind: "u32" },
               #{ tag: 23, name: "out_1", kind: "u32" },
               #{ tag: 24, name: "out_2", kind: "u32" },
           ] },
           // The notes that you cut since he last looked.
           #{ key: "bossofthegame.cut", fields: [
               #{ tag: 1, name: "count", kind: "u32" },
               #{ tag: 2, name: "at", kind: "vec2" },
           ] },
           #{ key: "bossofthegame.solo", fields: [
               #{ tag: 1, name: "elapsed", kind: "f32" },
               #{ tag: 2, name: "step", kind: "u32" },
               #{ tag: 3, name: "phrase", kind: "u32" },
           ] },
           #{ key: "bossofthegame.last", fields: [
               #{ tag: 1, name: "elapsed", kind: "f32" },
               #{ tag: 2, name: "step", kind: "u32" },
           ] },
           #{ key: "bossofthegame.chord", fields: [
               #{ tag: 1, name: "elapsed", kind: "f32" },
               #{ tag: 2, name: "waves", kind: "u32" },
           ] },
           #{ key: "bossofthegame.typing", fields: [
               #{ tag: 1, name: "elapsed", kind: "f32" },
               #{ tag: 2, name: "step", kind: "u32" },
               #{ tag: 3, name: "letter", kind: "u32" },
           ] },
       ],
       entries: [
           #{ key: "conduct", phase: "boss_conduct",
              trigger: #{ port: "boss_conduct", selector: "bossofthegame" },
              reads: ["mount", "boss_roster"],
              writes: ["bossofthegame.beat", "bossofthegame.show", "bossofthegame.cut"],
              requests: ["conducted_pose", "drawn_row", "lightning", "held_damage_box", "burst", "effect",
                         "sound", "camera_shake", "speech_bubble", "boss_summon", "perform_summon", "boss_guard"], limit: 48 },
           #{ key: "solo", phase: "technique_execution",
              trigger: #{ port: "boss_special", selector: "boss_solo" },
              writes: ["bossofthegame.solo", "bossofthegame.show"],
              requests: ["projectile", "hold_status", "sound"], limit: 8 },
           #{ key: "last_solo", phase: "technique_execution",
              trigger: #{ port: "boss_special", selector: "boss_last_solo" },
              writes: ["bossofthegame.last", "bossofthegame.show"],
              requests: ["projectile", "hold_status", "sound"], limit: 8 },
           #{ key: "chord", phase: "technique_execution",
              trigger: #{ port: "boss_special", selector: "stack_power_chord" },
              writes: ["bossofthegame.chord", "bossofthegame.show"],
              requests: ["projectile", "sound", "effect"], limit: 8 },
           #{ key: "typing", phase: "technique_execution",
              trigger: #{ port: "boss_special", selector: "boss_keystroke_rain" },
              writes: ["bossofthegame.typing", "bossofthegame.show"],
              requests: ["projectile", "hold_status", "effect", "sound"], limit: 8 },
           #{ key: "cut", phase: "hit_reaction",
              trigger: #{ port: "projectile_outcomes", selector: "bossofthegame.notes" },
              writes: ["bossofthegame.cut"], requests: ["mend"], limit: 8 },
       ],
    }
}

fn smooth(t) {
    let t = max(0.0, min(1.0, t));
    t * t * (3.0 - 2.0 * t)
}

// A line of light, for this tick.
fn line(key, from, to, glow) {
    request("lightning", #{ key: key, from: #{ world: from }, to: #{ world: to }, glow: glow, look: "force", hold_s: 0.05 })
}

fn sound(cue, at) {
    request("sound", #{ cue: cue, at: at })
}

// The part of the show: 0, 1 or 2. It follows the encounter's phases by his
// health, which the pattern's phases do too.
fn part_of(boss, part) {
    if boss.enraged { 2 } else { part }
}

fn conduct() {
    let boss = this.trigger;
    let mount = this.observe.mount;
    if type_of(mount) == "()" || type_of(mount.back) == "()" { return; }
    let show = this.state.show;
    let cut = this.state.cut;
    let mid = (mount.back[0] + mount.back[2]) * 0.5;
    let lane = mount.back[1];
    if !show.started {
        if type_of(boss.room) == "()" || !boss.alive { return; }
        show.started = true;
        show.side = 1.0;
        show.health = boss.health;
        show.nerve = global::NERVE[0];
        show.nerve_left = show.nerve;
        for i in 0..global::AGENTS.len() {
            let agent = global::AGENTS[i];
            this.requests.push(request("boss_summon", #{
                label: "bossofthegame_agent", serial: [i],
                position: [boss.room[0] * 0.5 + agent.x, lane - 34.0], half_size: [15.0, 30.0],
                character_id: agent.who, health: agent.health, keeps_contact_damage: true,
            }));
        }
    }
    if boss.awake && !show.sings {
        show.sings = true;
        show.song_from = this.tick;
    }
    // The end: the band plays, and it is him and you.
    let last = show.last || (boss.enraged && boss.alive && boss.health <= global::LAST_HEALTH);
    if last && !show.last {
        show.last = true;
        show.tries = 0;
        show.nerve = global::LAST_NEED[0];
        show.nerve_left = show.nerve;
        show.flub_s = 0.0;
        show.blast_s = 0.0;
        this.requests.push(request("speech_bubble", #{ at: [boss.position[0], boss.position[1] - boss.size[1] * 0.5 - 14.0], text: "Everybody stop. This one is mine." }));
        this.requests.push(sound("show.crowd_cheer", boss.position));
    }
    let active = if boss.active != () { boss.active.key } else { "" };
    for i in 0..global::AGENTS.len() {
        let agent = global::AGENTS[i];
        let bit = 1 << i;
        if active == agent.called_by && (show.called & bit) == 0 { show.called += bit; }
        let out = "out_" + i;
        if show[out] == 0 {
            for body in this.observe.boss_roster.summons {
                if body.label == "bossofthegame_agent" && body.serial[0] == i && body.health <= 1 {
                    show[out] = this.tick;
                    this.requests.push(request("speech_bubble", #{ at: [body.position[0], body.position[1] - 46.0], text: agent.yields }));
                    this.requests.push(request("burst", #{ at: body.position, count: 12, speed: 180.0, color: [0.8, 0.8, 0.9, 1.0], kind: "spark" }));
                    this.requests.push(sound("show.missed_note", body.position));
                }
            }
        }
        let row = if show[out] != 0 { if this.tick - show[out] < global::KNEEL_TICKS { "kneel_down" } else { "kneel_hurt" } }
                  else if (show.called & bit) == 0 || last { agent.row }
                  else { () };
        this.requests.push(request("perform_summon", #{ label: "bossofthegame_agent", serial: [i], row: row, spared: true }));
    }

    let frame = beats::advance(this.state.beat, boss, this.dt);
    this.state.beat = frame.beat;
    let key = frame.beat.key;
    let warns = frame.beat.stage == "warning";
    let strikes = frame.beat.stage == "strike";
    if key == "boss_call_geppetto" || key == "boss_keystroke_rain" { show.part = max(show.part, 1); }
    show.part = part_of(boss, show.part);

    // His own body goes back to the scenes when he is down.
    if !boss.alive || boss.driven {
        this.requests.push(request("conducted_pose", #{}));
        this.requests.push(request("drawn_row", #{ on: "body", names: [] }));
        show.flub_s = 0.0;
        show.blast_s = 0.0;
        show.solo = false;
        this.requests.push(show.stack_row(if boss.alive { "idle" } else { "outro" }, true, this.dt));
        this.state.show = show;
        this.state.cut = cut;
        return;
    }

    // The mistakes: the notes that you cut, and the blows that landed.
    let at = boss.position;
    let mistakes = 0;
    // His streak breaks on the notes that you cut. A blow hurts him and spoils
    // a note, but no more: a player that only swings at him is thrown off.
    let cuts = cut.count;
    if cut.count > 0 {
        mistakes += cut.count;
        this.requests.push(request("speech_bubble", #{ at: [cut.at[0], cut.at[1] - 26.0], text: if show.nerve_left > cut.count { "MISS " + (show.nerve - show.nerve_left + cut.count) + "/" + show.nerve } else { "STREAK BROKEN" } }));
        this.requests.push(request("burst", #{ at: cut.at, count: 14, speed: 260.0, color: [1.0, 0.85, 0.98, 1.0], kind: "spark" }));
        this.requests.push(request("effect", #{ at: cut.at, fx: "glass_shatter", scale: 0.8 }));
        this.requests.push(sound("player.parry", cut.at));
        cut.count = 0;
    }
    show.blow_age_s += this.dt;
    if show.blow_age_s > global::PATIENCE_MEMORY_S { show.blows = 0; }
    let flubs = show.flub_s > 0.0;
    if boss.health < show.health {
        // You hear each mistake in his playing: the missed note and the hole in
        // the music follow `mistakes` (`ambition_rhythm::final_boss`).
        if !flubs { mistakes += 1; show.blows += 1; }
        show.blow_age_s = 0.0;
    }
    show.health = boss.health;
    show.mistakes += mistakes;
    let home = mid + show.side * global::SHOULDER_X;
    let x = home;
    let hit_at = [at[0], at[1] - 10.0];

    if boss.invulnerable || boss.between_phases {
        // A new part of the show: he starts it with all of his nerve.
        show.nerve = global::NERVE[show.part];
        show.nerve_left = show.nerve;
        show.flub_s = 0.0;
        show.blast_s = 0.0;
        show.blows = 0;
    } else if flubs {
        show.flub_s -= this.dt;
        if show.flub_s <= 0.0 {
            show.flub_s = 0.0;
            if last { show.tries += 1; }
            show.nerve = if last { global::LAST_NEED[min(show.tries, global::LAST_NEED.len() - 1)] } else { global::NERVE[show.part] };
            show.nerve_left = show.nerve;
            show.blows = 0;
            // He clears his stage before he plays on.
            show.blast_s = global::BLAST_WARN_S + global::BLAST_LIVE_S;
            show.blasts += 1;
            this.requests.push(sound("show.crowd_cheer", hit_at));
        }
    } else if mistakes > 0 {
        show.nerve_left = if show.nerve_left > cuts { show.nerve_left - cuts } else { 0 };
        if show.nerve_left == 0 {
            show.flub_s = if last { global::LAST_FLUB_S } else { global::FLUB_S };
            show.streak_broken += 1;
            if last {
                // The last note goes back where it came from.
                this.requests.push(line("boss_last_note", cut.at, hit_at, [1.0, 0.95, 0.8, 1.0]));
                this.requests.push(request("effect", #{ at: hit_at, fx: "shockwave", scale: 2.2 }));
                this.requests.push(request("camera_shake", #{ amplitude_px: 9.0 }));
            }
            show.blast_s = 0.0;
            this.requests.push(sound("show.crowd_aww", hit_at));
            this.requests.push(request("camera_shake", #{ amplitude_px: 7.0 }));
            this.requests.push(request("effect", #{ at: hit_at, fx: "time_shatter", scale: 1.4 }));
            this.requests.push(request("burst", #{ at: hit_at, count: 28, speed: 340.0, color: [0.35, 0.95, 1.0, 1.0], kind: "spark" }));
            let words = ["No. No no no.", "Who is on the soundboard?", "Take it from the top.", "I meant to do that."];
            this.requests.push(request("speech_bubble", #{ at: [at[0], at[1] - boss.size[1] * 0.5 - 14.0], text: words[show.streak_broken % words.len()] }));
        } else if show.blows >= global::PATIENCE && show.blast_s <= 0.0 {
            show.blast_s = global::BLAST_WARN_S + global::BLAST_LIVE_S;
            show.blasts += 1;
            show.blows = 0;
            this.requests.push(request("speech_bubble", #{ at: [at[0], at[1] - boss.size[1] * 0.5 - 14.0], text: "Off my stage!" }));
        }
    }
    flubs = show.flub_s > 0.0;
    if last && !flubs && key == "boss_last_solo" && frame.entered && !warns && !strikes && show.nerve_left > 0 {
        // The phrase is over and he is still up. The next one asks for less.
        show.tries += 1;
        show.nerve = global::LAST_NEED[min(show.tries, global::LAST_NEED.len() - 1)];
        show.nerve_left = show.nerve;
        this.requests.push(request("speech_bubble", #{ at: [at[0], at[1] - boss.size[1] * 0.5 - 14.0], text: "Again! From the top!" }));
    }
    this.requests.push(request("boss_guard", #{ guarded: last && !flubs }));

    // The knee slide: from one shoulder to the other.
    let slides = key == "boss_knee_slide" && !flubs;
    if slides {
        let to = mid - show.side * global::SHOULDER_X;
        if warns {
            // The lane he will take lights up from his knees to the other side.
            let reach = home + (to - home) * smooth(frame.progress * 1.6);
            let glow = [1.0, 0.62, 0.16, 0.35 + 0.5 * frame.progress];
            this.requests.push(line("boss_slide_floor", [home, lane - 5.0], [reach, lane - 5.0], glow));
            this.requests.push(line("boss_slide_top", [home, lane - 52.0], [reach, lane - 52.0], glow));
        } else if strikes {
            x = home + (to - home) * smooth(frame.progress);
            if frame.entered { this.requests.push(sound("show.knee_slide", at)); }
            this.requests.push(beats::strike_box(0, #{ center: [x, lane - 28.0], half: [32.0, 28.0] }, frame.beat.generation, global::SLIDE_DAMAGE, 1.6));
            this.requests.push(request("effect", #{ at: [x + show.side * 30.0, lane - 12.0], fx: "dash_streak", scale: 0.9 }));
            this.requests.push(request("drawn_row", #{ on: "body", names: ["knee_slide", "side_sweep"], elapsed: frame.beat.age, looping: true }));
        } else if frame.entered {
            // The strike is over: he is on the other shoulder.
            show.side = -show.side;
            x = mid + show.side * global::SHOULDER_X;
        }
    }

    // The amp's answer to a body that stays beside him.
    if show.blast_s > 0.0 && !flubs {
        let box = #{ center: [x, lane - global::BLAST_HALF[1]], half: global::BLAST_HALF };
        let was = show.blast_s;
        show.blast_s = max(0.0, show.blast_s - this.dt);
        let live = show.blast_s <= global::BLAST_LIVE_S;
        let progress = if live { 1.0 } else { 1.0 - (show.blast_s - global::BLAST_LIVE_S) / global::BLAST_WARN_S };
        // A triangle grows round him, and it is full size when it goes off.
        let grown = 0.35 + 0.65 * smooth(progress);
        let left = [x - global::BLAST_HALF[0] * grown, lane - 4.0];
        let right = [x + global::BLAST_HALF[0] * grown, lane - 4.0];
        let top = [x, lane - global::BLAST_HALF[1] * 2.6 * grown];
        let glow = if live { [1.0, 0.95, 0.8, 1.0] } else { [1.0, 0.35, 0.55, 0.4 + 0.5 * progress] };
        this.requests.push(line("boss_blast_floor", left, right, glow));
        this.requests.push(line("boss_blast_left", left, top, glow));
        this.requests.push(line("boss_blast_right", right, top, glow));
        this.requests.push(request("drawn_row", #{ on: "body", names: ["amp_smash", "spike_halo"], elapsed: if live { 0.53 + (global::BLAST_LIVE_S - show.blast_s) } else { progress * 0.52 } }));
        if live {
            this.requests.push(beats::strike_box(1, box, show.blasts, global::BLAST_DAMAGE, 3.4));
            if was > global::BLAST_LIVE_S {
                this.requests.push(request("effect", #{ at: box.center, fx: "shockwave", scale: 2.0 }));
                this.requests.push(request("camera_shake", #{ amplitude_px: 6.0 }));
                this.requests.push(sound("boss.gnu_ton.stomp", at));
            }
        }
    } else if flubs {
        let down = (if last { global::LAST_FLUB_S } else { global::FLUB_S }) - show.flub_s;
        let row = if show.flub_s < global::GETUP_S { #{ names: ["sit_rise", "getup"], at: global::GETUP_S - show.flub_s, looping: false } }
                  else if down < global::FALL_S { #{ names: ["death"], at: down, looping: false } }
                  else { #{ names: ["sit_slump", "death"], at: down - global::FALL_S, looping: true } };
        this.requests.push(request("drawn_row", #{ on: "body", names: row.names, elapsed: row.at, looping: row.looping }));
        if (down * 2.5).floor() != ((down - this.dt) * 2.5).floor() {
            this.requests.push(request("effect", #{ at: [at[0], at[1] - boss.size[1] * 0.5], fx: "confusion_swirl", scale: 0.8 }));
        }
    } else if !(slides && strikes) {
        // The rows of his show. A row that loops is one beat of the song.
        let row = if (key == "boss_solo" || key == "boss_last_solo") && strikes { "shred" }
                  else if key == "boss_keystroke_rain" && strikes { "type_rage" }
                  else if slides && warns { "slide_tell" }
                  else { "" };
        this.requests.push(request("drawn_row", #{
            on: "body", names: if row == "" { [] } else { [row] }, elapsed: frame.beat.age, looping: row != "slide_tell",
        }));
    }

    let side = if slides && strikes { -show.side }
               else if type_of(boss.target) != "()" && abs(boss.target[0] - x) > 12.0 { if boss.target[0] > x { 1.0 } else { -1.0 } }
               else { boss.side };
    this.requests.push(request("conducted_pose", #{
        pose: #{ position: [x, lane - boss.size[1] * 0.5], velocity: [0.0, 0.0] }, side: side,
    }));

    show.solo = (key == "boss_solo" || key == "boss_last_solo") && (warns || strikes) && !flubs;
    let row = if boss.between_phases { "solo" }
              // It bows its head when he falls.
              else if flubs { "outro" }
              else if warns || strikes {
                  switch key { "boss_solo" | "boss_last_solo" => "riff", "stack_power_chord" => "strum", "boss_keystroke_rain" => "feedback", _ => "groove" }
              // It plays the song's groove from the first chord, and rests before it.
              } else if show.sings { "groove" } else { "idle" };
    this.requests.push(show.stack_row(row, row != "strum", this.dt));
    this.state.show = show;
    this.state.cut = cut;
}

// Draw Full Stack in `row`, on a clock that starts with the row. Call it on
// the show.
fn stack_row(row, looping, dt) {
    if this.stack_row == row { this.stack_s += dt; } else { this.stack_row = row; this.stack_s = 0.0; }
    request("drawn_row", #{ on: "mount", names: [row], elapsed: this.stack_s, looping: looping })
}

fn cut() {
    let cut = this.state.cut;
    for event in this.trigger.events {
        if event.kind == "spent_by_clash" {
            cut.count += 1;
            cut.at = event.position;
            // The crowd likes it: the one who cut it gets some health back.
            if type_of(event.interceptor) != "()" && event.interceptor.token != "0" {
                this.requests.push(request("mend", #{ body: event.interceptor.token, amount: global::CUT_MENDS }));
            }
        }
    }
    this.state.cut = cut;
}

// Whether this tick is a line of the song's half-beat grid. Call it on the show.
fn on_the_half_beat(tick) {
    (tick - this.song_from) % global::HALF_BEAT_TICKS == 0
}

fn lane_of(caster) {
    caster.body_center[1] + caster.body_half_size[1]
}

fn toward(caster, show) {
    if type_of(caster.target) == "()" { return -show.side; }
    if caster.target[0] >= caster.position[0] { 1.0 } else { -1.0 }
}

fn note(origin, dir, speed, lane, damage) {
    request("projectile", #{
        origin: origin, dir: dir, speed: speed, damage: damage, max_lifetime: 3.0,
        half_extent: [15.0, 15.0], visual_id: "boss_note_" + lane, properties: #{ clash: "cuttable" },
    })
}

fn solo() {
    let caster = this.trigger;
    let solo = this.state.solo;
    let show = this.state.show;
    if caster.telegraphing || caster.pressed {
        this.requests.push(request("hold_status", #{ kind: "bossofthegame.notes", held: true }));
    }
    if !caster.pressed || !caster.alive || show.flub_s > 0.0 {
        if solo.step > 0 && !caster.pressed { solo.phrase += 1; }
        if !caster.pressed { solo.elapsed = 0.0; solo.step = 0; }
        this.state.solo = solo;
        return;
    }
    let phrases = global::PHRASES[show.part];
    let phrase = phrases[solo.phrase % phrases.len()];
    if show.on_the_half_beat(this.tick) {
        let what = phrase.sub_string(solo.step % phrase.len(), 1);
        let lane = lane_of(caster);
        let side = toward(caster, show);
        let color = (solo.step / 2 + solo.phrase) % 5;
        let speed = global::NOTE_SPEED[show.part];
        let x = caster.position[0] + side * 46.0;
        if what != "-" {
            let below = type_of(caster.target) != "()" && caster.target[1] > lane + 60.0;
            if below {
                // You are under the lane: he plays down at you.
                let from = [x, lane - 40.0];
                this.requests.push(note(from, [caster.target[0] - from[0], caster.target[1] - from[1]], speed, color, global::NOTE_DAMAGE));
            } else {
                if what == "l" || what == "b" { this.requests.push(note([x, lane - global::LOW_Y], [side, 0.0], speed, color, global::NOTE_DAMAGE)); }
                if what == "h" || what == "b" { this.requests.push(note([x, lane - global::HIGH_Y], [side, 0.0], speed, (color + 2) % 5, global::NOTE_DAMAGE)); }
            }
            this.requests.push(sound("player.projectile.shoot", [x, lane - 40.0]));
        }
        solo.step += 1;
    }
    solo.elapsed += this.dt;
    this.state.solo = solo;
}

// The last solo: one phrase, one note at a time, at an even speed.
fn last_solo() {
    let caster = this.trigger;
    let last = this.state.last;
    let show = this.state.show;
    if caster.telegraphing || caster.pressed {
        this.requests.push(request("hold_status", #{ kind: "bossofthegame.notes", held: true }));
    }
    if !caster.pressed || !caster.alive || show.flub_s > 0.0 {
        if !caster.pressed { last.elapsed = 0.0; last.step = 0; }
        this.state.last = last;
        return;
    }
    if last.step < global::LAST_PHRASE.len() && show.on_the_half_beat(this.tick) {
        let what = global::LAST_PHRASE.sub_string(last.step, 1);
        if what != "-" {
            let lane = lane_of(caster);
            let side = toward(caster, show);
            let from = [caster.position[0] + side * 46.0, lane - if what == "h" { global::HIGH_Y } else { global::LOW_Y }];
            let dir = [side, 0.0];
            if type_of(caster.target) != "()" && caster.target[1] > lane + 60.0 {
                dir = [caster.target[0] - from[0], caster.target[1] - from[1]];
            }
            this.requests.push(note(from, dir, global::NOTE_SPEED[1], (last.step / 2) % 5, global::LAST_NOTE_DAMAGE));
            this.requests.push(sound("player.projectile.shoot", from));
        }
        last.step += 1;
    }
    last.elapsed += this.dt;
    this.state.last = last;
}

fn chord() {
    let caster = this.trigger;
    let chord = this.state.chord;
    let show = this.state.show;
    if !caster.pressed || !caster.alive || show.flub_s > 0.0 {
        if !caster.pressed { chord.elapsed = 0.0; chord.waves = 0; }
        this.state.chord = chord;
        return;
    }
    let waves = if show.part == 0 { 1 } else { 2 };
    if chord.waves < waves && show.on_the_half_beat(this.tick) && chord.elapsed >= global::BEAT_S * chord.waves.to_float() - 0.01 {
        let lane = lane_of(caster);
        for side in [-1.0, 1.0] {
            this.requests.push(request("projectile", #{
                origin: [caster.position[0] + side * 40.0, lane - 18.0], dir: [side, 0.0], speed: global::SHOCK_SPEED,
                damage: global::SHOCK_DAMAGE, max_lifetime: 2.6, half_extent: [14.0, 17.0], visual_id: "sound_ring",
            }));
        }
        this.requests.push(request("effect", #{ at: [caster.position[0], lane - 20.0], fx: "shockwave", scale: 1.3 }));
        this.requests.push(sound("boss.gnu_ton.stomp", caster.position));
        chord.waves += 1;
    }
    chord.elapsed += this.dt;
    this.state.chord = chord;
}

fn typing() {
    let caster = this.trigger;
    let typing = this.state.typing;
    let show = this.state.show;
    if caster.telegraphing || caster.pressed {
        this.requests.push(request("hold_status", #{ kind: "bossofthegame.notes", held: true }));
    }
    if !caster.pressed || !caster.alive || show.flub_s > 0.0 || type_of(caster.target) == "()" {
        if !caster.pressed { typing.elapsed = 0.0; typing.step = 0; }
        this.state.typing = typing;
        return;
    }
    if show.on_the_half_beat(this.tick) && typing.elapsed >= global::BEAT_S * typing.step.to_float() - 0.21 {
        let letter = global::TYPED.sub_string(typing.letter % global::TYPED.len(), 1);
        let x = caster.target[0] + global::KEY_X[typing.step % global::KEY_X.len()];
        if type_of(caster.room_size) != "()" { x = max(56.0, min(caster.room_size[0] - 56.0, x)); }
        let ground = caster.target[1] + 24.0;
        this.requests.push(request("projectile", #{
            origin: [x, max(48.0, ground - global::KEY_DROP)], dir: [0.0, 1.0], speed: 150.0, gravity: 760.0,
            damage: global::KEY_DAMAGE, max_lifetime: 3.0, half_extent: [15.0, 15.0],
            visual_id: "keycap_" + letter, properties: #{ clash: "cuttable" },
        }));
        this.requests.push(request("effect", #{ at: [x, ground - 8.0], fx: "alert_ping", scale: 0.9 }));
        this.requests.push(sound("ui.menu.move", caster.position));
        typing.step += 1;
        typing.letter += 1;
    }
    typing.elapsed += this.dt;
    this.state.typing = typing;
}
