# The final boss: the bossofthegame on the shoulders of a giant (started 2026-11-12)

**Queue row:** [FINAL-BOSS](../queue.md#final-boss--the-bossofthegame-on-the-shoulders-of-a-giant).
**Model:** GNU-ton's fight ([bosses](bosses.md#gnu-ton--standing-on-shoulders),
[GNU-ton as a fighter](gnu-ton-fighter.md)): a rider who is the boss, on a
giant that is a mount and a stage.
**Sources** (story repo): `original_brainstorm.md` (the "vibe kill", the
typed characters that fall on a climbing player, an agent that carries the
Boss on its shoulders) and
`good_llm_ideas/creator_agents_and_endgame.md` (the Boss
acquiesces; "the bossofthegame is the bossofthegame until the day he dies or
retires").

Jon, 2026-11-12: *"the bossofthegame fight should mirror gnuton somewhat in
that he stands on the shoulders of giants. ... The shoulders of the giant he
stands on is a giant square robot with an electric guitar. This is the final
boss of the game, so it needs to be grand. ... There is a gate address that
goes directly to the boss dimension."*

## Who is in the fight

- **The bossofthegame** (`npc_bossofthegame`, boss id `bossofthegame`). The
  creator of the game inside the fiction: he is the Director (`director`,
  the person writing the game; Jon, 2026-11-13: "the director already
  existed (i.e. that is me)"), in the Director's own drawing, with a
  mechanical keyboard on a strap like a keytar. He is the rider and the boss: his body takes the hits. He seeks a
  worthy challenge, not a victory. He is not the Creator of the intro (the
  robot's maker, `npc_creator`).
- **Full Stack** (`npc_full_stack`, the mount). His agent at its largest
  setting: a giant square robot built like a guitar amplifier stack (a
  speaker grille for a chest, the amp head's panel of knobs for its
  shoulders, the knobs go to eleven) with an electric guitar, and a robot's
  head of the 1960s on top (Jon, 2026-11-13: "a real 60s/70s robot head"): a
  riveted chrome box, round bulb eyes, a grille for a mouth, ear bolts and an
  antenna with a lamp. It is the giant whose shoulders he
  stands on. The pun: he stands on the full stack. It is polite, eager and
  verbose ("Great question!"), and it does what it is told, not what is
  meant. It is a mount of class `giant`, like the giant GNU: it is scenery
  that a body can stand on, and the player cannot hurt it.
- **His three named agents** (Jon, 2026-11-13: "Add Gepetto, Clause and Wren
  to the fight"), each drawn from Jon's concept sheets
  (`assets/concept_art/misc/agent-concepts/`), beside Full Stack, which stays
  its own giant:
  The three are one family, as the sheets draw them: a dark visor for a face
  with two glowing eyes (one shape per expression) and round earpieces, a
  cream garment over a dark chassis, one accent colour each.
  - **Geppetto** (`npc_geppetto`, the GPT parody), the sheet's Orchestrator:
    a wide-brimmed plum hat with a magenta band and a gold gear, a long open
    cream coat with magenta gears on its skirts, a magenta scarf, a plum
    mantle down his back, and a conductor's baton. He orchestrates. The
    spelling is the concept sheets' (the catalog had no row for him; the
    Boss's bark said "Gepetto" and now says "Geppetto"; the endgame
    brainstorm still spells it with one p).
  - **Clause** (`npc_clause`, the Claude parody), the Analyst: a cream
    mask with two almond orange eyes, a crown of broad orange petals, a high
    collar with a section-sign clasp, a cream half-cape with his starburst on
    the shoulder and a crack mended in gold, a long coat, and plates over a
    violet chassis (`_clause_gear.py`). The coat is hidden while he drums.
  - **Wren** (`npc_wren`, the Qwen parody; they/them), the Generalist: a dark
    visor with golden eyes in a cream mask, swept cream hair with a crest of
    violet and gold feathers, a violet scarf, an open cream cape with their
    knot on it, and a big wrench (`_wren_gear.py`). The recipe's
    `outfit.hood` (none, down, up) and `outfit.hat` change what is on their
    head; the sheet `wren_hooded` has the hood up. Jon, 2026-12-22: the
    hood is for when they are out in an occupied dimension. In the Boss
    dimension (the band and the fight) and in the unfinished dimension they
    have the hair and the feathers. Two evenings a week they
    sit in with the inn's band in Hobford (their life in
    `npc_lives.ron`, which wears the look `npc_wren_hooded`). They are not `npc_port_wren`, the Drowned Compass's innkeeper
    (renamed Lark, 2026-11-01; its id kept).

## The band (direction, Jon 2026-11-13)

Jon: in the final battle the agents play in a band with the Boss and Full
Stack. Who plays what (a default; change it in the agents' clips and this
table):

| Who | Plays |
| --- | --- |
| The bossofthegame | Vocals and the keytar (his keyboard on its strap). The microphone is his alone: the agents are instrumentalists (Jon, 2026-11-13). |
| Full Stack | Bass (its knobs go to eleven). |
| Geppetto | Rhythm guitar (Jon, 2026-11-17). |
| Clause | Drums: the methodical one keeps time. |
| Wren | Triangle: the smallest instrument, for the model Jon gives the smallest jobs (Jon, 2026-11-17: a joke on Qwen). |

The bass assignment is the current design (2026-11-27). The instrument
art and animation still need a separate review. Keep the existing path
up the neck to Full Stack's shoulders.

Every agent can play every instrument: the guitar, the bass, the keytar, the
drumsticks and the triangle are parts of each agent's rig, hidden until a row
shows one (`band_guitar`, `band_bass`, `band_keytar`, `band_drums`,
`band_triangle`; each drawn from the
front three-quarter view). The drum kit is a prop of the stage, not of a body
(renderer target `band_drum_kit`: rows `idle` and `played`); the drummer sits
at it in `band_drums`. The Boss's microphone is in his far hand, with his
rows at it: `mic_sing` (the riff's tell), `mic_point` (the feedback's),
`mic_call` (Geppetto's call) and `mic_encore` (Clause and Wren's). Full
Stack plays `solo` (a windmill, both heads banging, the cones flashing)
while he holds his beat between phases, and `outro` (a slow strum, the
robot's head bowed) once he is down: it plays him off.

How it folds into the fight. Built 2026-11-13: the intro's band, and each
call taking the called agents off their instruments. As the show opens the
module's conductor summons Geppetto, Wren and Clause themselves onto the
trusses, with Clause at the drum kit (`band_drum_kit`, a prop of both
stages), and asks each to play the row of its instrument
(`ambition.boss.perform`): out of the fight, and nothing can hurt it. A call
ends the performance, and the same body fights from where it played. There
is one catalog row for each agent (Jon, 2026-12-22: "the same character that
can just do different things"). Witness:
`an_agent_leaves_the_band_for_the_fight_as_the_same_body`. The rest is still
to build:

- **Intro**: the lights come up on the band playing the opening chord;
  the agents are at their instruments upstage, the Boss at the front of
  Full Stack's top.
- **Phase 1**: the agents play on while Full Stack fights; the chord, the
  riff and the feedback are the band's song.
- **Phase 2**: "Do I need to get Geppetto to do it?": the rhythm guitar
  stops, Geppetto puts it down and joins the fight.
- **The encore**: Clause leaves the drums and Wren their triangle; the Boss's
  keystroke rain and backspace are his keytar solo.
- **The departure**: the band plays him off.

## The place: the Boss dimension

One world file, `boss.ldtk` (dimension `boss`), three rooms. The rooms are
written by `game/ambition_map_assets/ambition_content/generators/boss_stage/make_specs.py`.

| Room | What it is |
| --- | --- |
| `boss_lobby` | The arrival. The gate ring (address **LEGACY**), a ticket booth, the tour posters ("THE BOSSOFTHEGAME — FINAL TOUR"), tiered steps up to the stage door. |
| `boss_main_stage` | The arena. A wide concert stage with tiered risers, two speaker towers and a lighting truss. Full Stack stands at the centre; the Boss stands on its right shoulder, beside its head. A sign over the show reads *THE BOSSOFTHEGAME - FINAL TOUR*. |
| `boss_green_room` | Behind the stage, past the grille that opens on `boss.cleared boss_stage.bossofthegame`. The Early Early Access scene plays here. A door leads back to the lobby. |

**The gate address is `LEGACY`** (Λ Ε Γ Α Χ Υ, all on the ring). It dials
straight to the lobby ring, one door from the stage. The address is
`hidden`: it is in no directory, as the brainstorm asks that the reveal can
be missed for a whole game. With `start_known: All` (development) it is
listed; with `Discovered` a traveller must learn it. Its terminal posts
`LEGAL` (home). The ring is the triangle ring.

Why LEGACY: what a retiring boss leaves. It spells on the inscription with
each letter used once.

## How the player reaches the Boss

As in GNU-ton's hall, the way to hurt the rider is to climb the giant. Full
Stack's body is a box; its surfaces are ground:

- **Its top** (its back, `back`): a flat span from shoulder to shoulder.
  The Boss stands on its right shoulder (the saddle, 140 right of its
  middle), beside the robot's head, which is drawn over the middle of the
  top behind the playable plane.
- **Its guitar neck** (a `slope`): the neck rises from the guitar body at
  its hip to the headstock over its shoulder. A body walks up the neck to the
  shoulders. This is the hump of the giant GNU.
- **The amp's top handle and the cabinet's step** (`ledges`): one-way
  ledges on each side.

The stage's camera zone uses zoom 1.4, about 430 world units high at scale 1.
It follows the player's climb. From the risers, the view includes Full
Stack's top and the Boss. The stage generator keeps this closer view in
place of the earlier whole-stage view.

The look: the dimension has a biome of its own, `boss_stage` (the renderer's
`backgrounds/boss_stage.py` and its skin, decor, door and confetti in
`terrain/`): a stadium at night, beams of the light rig over the smoke, the
stands full of lights held up, an LED wall with the show's meter over the
stage, speaker arrays hung on scaffold towers and a truss of lamps, the
crowd's hands in front. Its floor is black stage boards with a magenta edge,
its risers a steel catwalk, its floor decor monitor wedges, cable, mic
stands, flight cases, a setlist and a pedal board; its door is a stage door
with a star on it. Nothing on the backdrop is writing: the game draws some
rooms' backdrops mirrored (`parallax.rs` `room_mirrors_its_backdrop`), so
the tour's name is a sign in the room.

The stage gives the second way: tiered risers (low, middle, high) at each
side and a lighting truss over the stage. From the high riser a jump reaches
the Boss. Jon prefers tiered rooms to shafts; this room is tiers, with no
ladder.

## The phases

The health bar measures the Boss's resolve. When it runs out, he leaves
the stage. The phase thresholds use a maximum of 60.

### Intro — "Vibe Kill" (cinematic)

The stage's `entry_cutscene` (`boss_vibe_kill`), as the player comes in from
the lobby door. The lights come up from black. A banner: *THE BOSSOFTHEGAME —
FINAL TOUR*. He speaks to his agent and not to the player:

> **bossofthegame:** Okay. Full Stack. Listen carefully.
> **bossofthegame:** Kill the player. Make it right. Make no mistakes.
> **Full Stack:** Great question! Here is a five-step plan to kill the player:
> **bossofthegame:** No plan. Just do it. I'm going to walk away for a few minutes.
> **bossofthegame:** When I come back the player should be dead. Do not ask me for input.

Full Stack strikes its first chord in the encounter intro (`intro_seconds`).
The name card adds *or retires* after *Until the day he dies…*.

### Phase 1 — "Make No Mistakes" (100% to 66%)

The agent does the work. The Boss stands on its shoulders and types prompts
(his idle barks are prompts: *"Make it right."*, *"Why is the player still
alive?"*, *"Do not ask me for input."*, *"You're absolutely sure? Check
again."*). Full Stack's moves:

- **Power chord** (`stack_power_chord`): it strums; a shock wave rolls out
  along the floor from its feet to each side. Jump it, or be on a riser.
- **Feedback** (`stack_feedback`): its grille locks on the player's height
  in the tell, then a level beam of sound crosses the stage at that height.
  Change height in the tell.
- **Riff** (`stack_riff`): a fan of notes from the guitar's head, at the
  player, that arcs and falls.

He is open while he types: the player on the giant's top can strike him at
any time. A blow sends a bark (*"Hey. HEY. That's my shoulder."*).

### Transition — "Fine. I'll Do It Myself."

Under 66% he loses patience: *"What is the hard part of killing this
player? Do I need to get Geppetto to do it?"* and then *"Fine. I'll do it
myself."* He swings the keyboard round from his back.

### Phase 2 — "Manual Override" (66% to 30%)

As the phase opens he calls Geppetto in (`boss_call_geppetto`, the
phase's `OnPhaseEnter` interrupt, once): Geppetto drops onto the stage left
of Full Stack, on the open stage clear of the guitar, and fights the player
as a melee brute (8 health): his master types while he orchestrates. Then he types, and what he types falls on
the player:

- **Keystroke rain** (`boss_keystroke_rain`): keycaps fall from the top of
  the stage, each one a letter, a word's letters side by side; each word
  starts at a golden-ratio place across the stage and no key falls on him.
  The letters spell what he types (`KILL`, `GG`, `RM`, `DIE`, `GIT PUSH
  FORCE`, ...; the module's `WORDS`).
- **Backspace** (`boss_backspace`): the tell locks the player's height;
  a row of three backspace keys flies at that height from him toward the
  player's side. Jump it or drop under it.
- Full Stack goes on with the power chord and the riff, less often.

### Enrage — "The Encore" (under 30%)

*"Okay, new plan. Spawn subagents. Parallelize the kill."* The music goes up
a level and:

- **Clause and Wren** (`boss_call_clause_wren`, the phase's `OnPhaseEnter`
  interrupt, once): Clause drops in left of Full Stack and Wren right of it,
  6 health each; Wren is the quicker. With Geppetto, if he still stands, the
  player now fights his three named agents under him.
- **Subagents** (`boss_subagents`): two Agent Swarm bodies drop onto the
  stage (`npc_agent_swarm`, `BossSummon`), again on its cooldown.
- **The solo**: power chord, backspace, feedback, keystroke rain and riff
  one after another with short rests (the enrage steps of the profile row).
- **Stage jets** (`boss_stage_pyro`): the encore entrance warns for 1.4
  seconds at four points across the side risers. Two outer jets and two
  inner jets fire in alternating pairs for 1.1 seconds. The central climb
  stays clear. A 1.3-second rest follows. The beat also runs once per normal
  encore cycle, after the riff. The
  [Rhai script](../../../game/ambition_content/rhai/boss_stage_pyro.rhai)
  owns the warning and pulse sequence. Native projectile collision owns
  the damage. The [authoring recipe](../../recipes/scripted-stage-attacks.md)
  describes live edits and measurement.

### The Early Early Access endpoint

The name card shows “Until the day he dies…” and adds “or retires” after a
pause.

On the main stage, the fight uses his resolve. When it runs out, the
encounter records the defeat and removes the boss controller from his body.
He falls, gets up, and walks through the green room door. The door opens on
`boss.cleared boss_stage.bossofthegame`. The Hall practice fight has its own
result and does not start this scene.

The green room scene marks the end of Early Early Access. The boss still
holds his title, and the game returns control to the player. The stage and
lobby doors remain usable.

## Music

His anthem is **Make No Mistakes** (cue `make_no_mistakes`, 2026-12-03;
`tools/ambition_music_renderer/dev/compose_make_no_mistakes.py`): arena rock
in E minor at 150 BPM, played by the band in the table above, one playback
layer per player so the fight can take one away.

| Boss phase | Cue state | What plays |
| --- | --- | --- |
| Intro | `intro` (once) | His keytar call, Full Stack's guitar answering an octave lower, stop-time hits on C, D, E, Wren's triangle. |
| Phase 1, Transition | `fight` (loops) | The riff, a verse, a climb, the chorus (the call's own cell over C, D and E minor; the keytar sings, the guitar answers), a guitar-and-keytar duel, a feedback break, and the chorus again on twin guitars. |
| Phase 2, Stagger | `called` | The same loop without Geppetto's rhythm guitar: he has put it down to fight. |
| Enrage | `encore` (loops) | The keytar solo and the chorus a whole step up in F# minor, everyone on it. The rhythm guitar stays quiet. Clause and Wren play on when they join the fight. |
| Death | `outro` | The chorus's head in F# minor, a resolution to A major, and the triangle. |

Jon's bar for it (2026-12-03): "really really good, gnutons is already
fantastic, so we would have to outdo ourselves." Edit the composer and
republish with `scripts/regen/music.sh --cue make_no_mistakes`.

## The note highway (planned, 2026-12-22)

Jon's idea (story repo, `original_brainstorm.md`): *"it would be fun if I was
playing guitar hero, in the fight, and your job was to make me mess up."*
[The note highway](../engine/note-highway.md) owns the crate and the order of
work. This section owns its use in the fight.

- The highway is a lit 3D ramp behind the band, in the 2.5D view only. It must
  stay clear of Full Stack, who stands at the centre.
- The Boss's band plays the chart of *Make No Mistakes*.
- When the player hits the Boss, he misses the next notes. His instrument
  stops in the mix for that time, and the rock meter goes down.
- The missed notes are presentation. They do not change his attacks or his
  resolve.
- The 2D view has no highway. It keeps the sound of the miss and the
  reactions of the band.
- If notes become attacks later, each attack must keep a warning that the 2D
  view shows: a pose, a sound or a marker on the stage.

## Art

- **The Boss** (renderer target `bossofthegame_boss`): the Director's SVG
  and motion library with a keyboard slung on a strap (`director_boss`,
  derived from `director.svg` by `scripts/svg_art/director_boss_art.py`), his
  clips under the boss slots: `Rest` (`idle`), `FloorSlam` (`smash_down`),
  `SideSweep` (`smash_forward`), `SpikeHalo` (`smash_up`, the pen raised),
  `Hit`, and `Death` (the `knockdown` pose). His library has no sitting clip. The first drawing of him
  (a developer in a hoodie and headset) is kept, unworn, as
  `hoodie_developer`.
- **Full Stack** (renderer target `full_stack_giant`): a square amp stack on
  two short legs, with arms and an electric guitar; rows `idle` (a low
  strum), `strum` (the power chord), `riff`, `feedback` (the grille glows).
- **Full Stack's head** is drawn into its body art behind the playable
  plane; its strings run straight and parallel from the headstock to the
  bridge (Jon, 2026-11-13).
- **Geppetto, Clause and Wren** (renderer targets `geppetto`, `clause`,
  `wren`): each is drawn by the character generator (`chargen`), as Alice v2
  is, so each has the standard views (front, front three-quarter, side, back
  three-quarter, back, and their mirrors: eight angles), the turns through
  the front and the back, the generator's whole fighter vocabulary, and the
  band's rows. A spec per agent (`data/characters/<name>/<name>.chargen.yaml`)
  draws the body and clothes; `targets/characters/_band_agents_gear.py`
  draws what makes each that agent, in 3D in every view; the instruments
  and the rows that play them are `_band_instruments.py`; the sheet is
  `_band_agent_sheet.py`. All three are in the `runtime` collection.
- **The stage** (`boss_stage` biome): parallax layers, foreground crowd,
  terrain skin, decor, door, motes; bound in `authored/catalog.json`
  (`background.parallax.boss_stage.*`, `room.dressing.boss_stage.*`), so
  `--only-missing` builds them as `theme:boss_stage` units.
- **Projectile looks:** `keycap_a` to `keycap_z` and `keycap_back`
  (renderer target `boss_keycaps`, one row a key); the chord, the riff and
  the feedback use the shot kit's `sound_ring`.

## Where it is built

- The techniques: `game/ambition_content_modules/src/bossofthegame.rs`.
- The fight: `boss_profiles.ron` and `boss_encounters/bossofthegame.ron`
  (`bossofthegame`); the sheets `boss_sheets.ron`, `boss_art_keys.ron`; the
  catalog rows `npc_full_stack`, `npc_bossofthegame`, `npc_geppetto`,
  `npc_clause` and `npc_wren`. A summoned character must state how its body
  moves (`locomotion`): only such rows are in the prepared cast, and a summon
  of any other is refused. `npc_agent_swarm` lacked it, so the encore's
  subagents had never appeared until 2026-11-13.
- The cinematics: `data/cutscenes/boss_stage.ron`.
- The rooms: the map's `generators/boss_stage/make_specs.py`, which also
  makes the Hall of Bosses' practice copy (`hall_bossofthegame_stage`,
  `hall.bossofthegame`) and its door.
- The art: the renderer's `scripts/svg_art/director_boss_art.py` (the
  Director with the keyboard), `scripts/svg_art/full_stack_art.py` and
  `scripts/build_full_stack_rig.py`, the agents' chargen specs
  (`data/characters/{geppetto,clause,wren}/*.chargen.yaml`) and
  `targets/characters/_band_agents_gear.py`, `_band_instruments.py` and
  `_band_agent_sheet.py`, the drum kit `targets/props/band_drum_kit.py`,
  `backgrounds/boss_stage.py` (the stage), the targets
  `bossofthegame_boss`, `full_stack_giant`, `boss_keycaps`, `geppetto`,
  `clause`, `wren` and `band_drum_kit`, all in the `runtime`
  collection of `game/ambition_content_library/authored/sprites.yaml`, so
  `regen/assets.sh --only-missing` builds them.
- Witness: `the_final_boss_stands_on_full_stack` (removed in the 2026-12-04 test rationalization, `docs/planning/test-suite-rationalization.md`).

Full Stack is drawn by the Boss's move: the module's conductor (`conduct`,
`BossConductPort`) pins its `strum` row on the power chord, `riff` on the
riff and `feedback` on the feedback (each from the tell to the strike's
end), and its `idle` strum between.

## Not in this design (later work)

- The brainstorm's endgame road (restrict his remote models and compute
  before the fight, so he changes the world more slowly). The fight does not
  read any of that state yet.
- Keystrokes that land and stay as steps to climb (the brainstorm's
  "characters fall on the player as they try to climb"). Deferred: it needs a
  generic engine piece, a falling body that settles into a one-way platform
  and expires; the first cut has keycaps that hurt and break on the floor.
- Ideas kept for a later pass, none started: the light rig's colour follows
  the phase (blue for Make No Mistakes, red for the encore); the crowd's hands go up on a
  phase change; the agents bark to each other (Clause hedges, Wren answers in
  another language, Geppetto overpromises).
- A fork ending ("change the rules in a fork of the open-source game").
- His appearance at other places in the game (the brainstorm: a later-game
  reveal).

## Rulings

- **Q175** (2026-11-26): Full Stack is its own agent, the giant; the three
  named agents join the fight beside it (Geppetto in phase 2, Clause and
  Wren at the encore). The spelling is **Geppetto**.
- **Q176** (2026-11-26): the bar is his resolve, and emptying it leads to a
  noncombat scene. The Early Early Access scene leaves the boss in office.
  See queue FINAL-BOSS for the full ending.

## An agent met in the world (Jon, 2026-12-23)

An agent that the player meets early, such as Wren in Hobford, fights back when
attacked and has far more health than an early player can remove (500 for Wren).
The player must be able to try, and not succeed. The boss fight states its own,
small health for the same agents; it will be tuned later.
