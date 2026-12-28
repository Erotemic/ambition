# Architecture review, 2026-12-27

**State:** OPEN. No item is built. Each has a [plan](#the-order). **Asked by:** Jon, 2026-12-27: composability, the SDK and its usability, what
scripts still cannot do, and what is missing to rival Godot and Unity.
**Read at:** `0d8add6ed5`. **Static only:** nothing was built or run. Each finding has a confidence.
**Goal:** [vision](../vision.md) and [Godot-class 2D capability](godot-class-2d-capability.md). An editor clone, visual
scripting and general 3D stay out of scope.
**Rule for this page:** delete an item when it lands. When no item is left, delete the page.

## The answer

**The engine core is strong. The way in is not finished.**

- For the platformer simulation itself (moving surfaces, local gravity, rollback, headless play, checked content, scripts
  that rewind) the engine is ahead of Godot and Unity.
- A stranger cannot ship a small game with it. The public entry point has no sound, no save and no doors between
  rooms. A level painted in LDtk shows none of its tiles. There is no Windows build for a game of their own.
- A script can now make a whole boss fight. It cannot make a HUD number, a shop screen, a moving platform or the rules
  of a game.
- The engine is still where most new things go. A new idea in a game often needs an engine edit.

One cause is behind much of this: **our own games do not use the front door that we offer to others.** So nobody here
feels what is missing there.

## What is good: keep it

1. **Scripts and state rewind.** Script state has typed fields; a replay gives the same state and the same results.
2. **The game runs headless with the same rules**, from one builder call. An agent can play and check a game with no screen.
3. **A refusal names all problems at once**, and content is checked before the game runs.
4. **One module contract, three languages** (Rhai, WASM, Rust). A failed reload keeps the last good version.
5. **The script SDK depends on nothing** (`crates/ambition_extension_sdk`, 0 dependencies).
6. **One body road.** Players, enemies and possessed bodies share it. In the engine crates only a handful of queries
   exclude a player.
7. **The pack's schemas are open.** A game adds its own data kinds without an engine edit. Rendering is outside the
   mandatory closure.
8. **Conditions and commands are data.** "Three switches open a door" is one line. That is shorter than in Godot.

## Measurements

Textual counts. Compare them with a later review; they are not targets and need no check script.

| Measure | 2026-12-27 |
| --- | --- |
| December commits that touch a game | 1,445 |
| ... of them, data or script only | 627 (43%) |
| ... of them, that also change engine Rust | 599 (41%) |
| Growth since 2026-10-01, lines without test files | engine +312,000; games +83,000; Rhai +7,800 |
| Largest growth of one crate | `ambition_render`, 30,700 to 81,700 |
| Engine crates that `ambition_content` names beside the facade | 48. Mary-O 3, Sanic 3, Smash 6 |
| Whole-crate mirrors in the facade | 64, from 51 on 2026-10-01 |
| Game Rust that a Rhai author could not write today | 71% of 62,827 code lines |
| ... because no port, operation or schema exists | 52% |
| ... because the engine has the port and Rhai has no name for it | 19% |
| Game Rust that is rightly native (maths, services, wiring) | 20% |

The 71% is **not** a list of code to port. The ruling stands: do not migrate working gameplay to show coverage. It shows
what the next author will need Rust for. Each share can be wrong by about 5 points.

## The order

Each item below says what is wrong. Its **plan** says how to build it: what an author writes, the types and files, one commit for each step, the tests and the traps.
Four lanes that do not block each other. Take the first open step of a lane.

| Lane | Plans, in order | Take first |
| --- | --- | --- |
| **A. A game of your own** | [Public entry point](public-entry-point.md) (G1, G3 to G7), [painted tiles](painted-tiles.md) (G2), [own movement kernel](own-movement-kernel.md) (G9) | Keys and Exit in a windowed game: [step 1](public-entry-point.md#1-a-windowed-game-that-you-can-play-s) |
| **B. Scripts** | [Script ports](script-ports.md) (R1, R3, R4, R9), [game rules](game-rules-in-scripts.md) (R2, R6, R7, R11 to R13), [panels, HUD and looks](declared-panels-and-looks.md) (R5, R8, R10) | R1, R2 and the fix of S142: each is S and useful alone |
| **C. Composition** | [Held items](held-items-as-data.md) (C1), [object templates](object-templates.md) (C4); C2, C3 and C5 have their steps here | C1, the clearest single defect |
| **D. Defaults and overrides** | [Defaults and overrides](defaults-and-overrides.md) | `game_look`: today one hosted game can change the look of another |

What waits for what:

- The title and pause of a new game (entry point, step 5) need the first parts of lane D. Its shop and "game over" need panels.
- Panels and the HUD draw with `ui_theme`, so that is the first piece of their page.
- `like` for held items and object templates share the rule for [engine rows](defaults-and-overrides.md#4-engine-rows-by-name). The first of them that lands builds it.
- `asks` and `tables` (game rules) and `params` (script ports, step 2) all change the entry record of the SDK. If they land close together, raise its version once.
- The starter and its guide come last: they teach the other parts.

Ambition is the first goal, so lanes B, C and D come first when only one or two agents are free: they help Ambition itself.
Sizes: S is about a day of one agent, M a week, L a month. They are guesses.

---

## Lane A: a game of your own

### G1 — the front door has sound, save, doors and a HUD

**Now (95%).** `PlatformerApp` (`crates/ambition_platformer2d/src/app.rs`) is the documented entry. No shipped game uses it
outside tests. It does not install:

| Missing | Who installs it today |
| --- | --- |
| Audio output | `Platformer2dAudioPlugin` and a start system that builds `AudioLibrary`, copied in each game (`install_mary_o_audio`, `game/ambition_demo_mary_o_app/src/lib.rs`) |
| Save and settings on disk (on hold: Jon, 2026-12-27) | `PersistenceSchedulePlugin` only in `ambition_app`; Mary-O adds `UserSettingsPersistencePlugin` by hand |
| Links between rooms | `experience_installer` passes `Vec::new()` for the links |
| HUD, starting items, loading look | They exist on `PlatformerExperienceAuthoring`; `playable()` exposes none |
| Collision overlay (F1) | `DebugVizPlugin`, added by each game |

**Plan:** [the public entry point](public-entry-point.md#steps), steps 1, 2, 4 and 5. Step 3, the save, is on hold until Jon says that saves matter. Step 1 also corrects a worse fault: a windowed game of another author has **no keys at all**, and its Exit row does
nothing (95%).
**Done when** `outlander_visible` can be played with keys, has sound and a simple tune, has two rooms with a door between them, and names no plugin of the engine for it. **Size** L.

### G2 — draw the tiles that LDtk paints

**Now (97%).** `gridTiles` is parsed as raw JSON and never read (`crates/ambition_platformer2d_ldtk/src/project.rs`).
`autoLayerTiles` is not parsed. Blocks draw as a flat colour, one repeated tile or a theme skin. Tile maps are the first
thing a 2D author uses in Godot and Unity, and no plan owned this. [ADR 0015](../../adr/0015-ldtk-tileset-rendering.md) sets
the rule: tiles are presentation and never collision.

**Plan:** [draw the tiles that LDtk paints](painted-tiles.md). **Correction:** Mary-O and Sanic hold about 151,000 tiles that are only for the editor. They need the tag `editor` in the same commit as step 1, else they
appear in the game.
**Done when** a painted room and an auto-layer room show the same picture as LDtk, a flipped tile included, and no room of ours changes. **Size** L.

### G3 — plain art and sound files

**Now (95%).** A PNG sheet needs a RON file with each frame rectangle and two durations, by hand. A recorded sound effect
needs this repo's bank tool: an `SfxRegistry` row can only make a waveform (`crates/ambition_audio/src/spec.rs`). A row
name outside a fixed list of about 70 is dropped (`CharacterAnim::from_name`).

**Plan:** [plain sheets and sounds](public-entry-point.md#7-sheets-and-sounds-from-plain-files-m-needs-2) and [clips by name](defaults-and-overrides.md#3-clips-by-name).
**Done when** the consumer's sheet RON is gone and a free sound pack plays with no tool. **Size** M.

### G4 — a player that is not Ambition

**Now (97%).** `project.ron` lets an author make a game with no Rust. Its loader is in `game/ambition_app/src/app/project.rs`, so the only
host is the flagship. The example packs name 20 files of `game/ambition_content`, because the host needs them:
`AmbitionRules` must state GNU-ton's duel. The README gives the packaged one-room example as about 5.7 GB. So a project is a
mod of Ambition.

**Plan:** [a neutral player](public-entry-point.md#9-a-neutral-player-for-projectron-l-6-to-8-commits-needs-4-and-8), with [neutral art](public-entry-point.md#6-neutral-art-m-needs-1) first.
**Done when** `bridge_warden` has no path into `game/` and runs in `ambition_player`. **Size** L. The byte provider for Android and the browser
stays with the [extension model](extension-model.md#open-work).

### G5 — one command makes a build for a friend

**Now (97%).** Each package script names one game. An external game has only the Linux folder script of the fixture, with a
fixed path. macOS has nothing. [B6](project-build-and-distribution.md#b6--packagingdistribution) owns packaging and does not
name Windows or macOS.

**Plan:** [one command makes a build](public-entry-point.md#10-one-command-makes-a-build-for-a-friend-m-needs-4-and-9-for-a-project). Windows first, then the web. macOS stays unsupported until somebody with a Mac builds it.
**Done when** the consumer and a project package with the same command, and the Windows build starts on a Windows PC. **Size** M.

### G6 — a starter project and one page that teaches it

**Now (97%).** The SDK pages are a good reference. No page takes a newcomer from nothing to a small game: the 21 pages of
`docs/sdk` do not contain `.png`, `.wav`, `project.ron` or HUD. The worked consumer uses 47 facade names, and
27 of them are in no SDK page.

**Plan:** [the starter and one page](public-entry-point.md#11-the-starter-and-one-page-m-needs-1-to-9-and-painted-tiles), written last. A guide that is written earlier teaches the workarounds.
**Done when** an agent that reads only `docs/sdk` and the starter makes the game without opening `crates/`. **Size** M.

### G7 — the tools to see a game belong to each game

**Now (93%).** Frame step, slow motion, the inspectors and the map reload are in `game/ambition_app/src/dev/` (about 8,000 lines).
`inspect_geometry`, `capture_scene` and `trace_replay` are bound to the flagship.

**Plan:** [the developer tools belong to each game](public-entry-point.md#8-the-developer-tools-belong-to-each-game-m-needs-4).
**Done when** the consumer steps a frame, shows its collision and captures a room. **Size** M.

### G8 — a version that somebody can name

**On hold (Jon, 2026-12-27).** No tag, no announcement and no outside users until the engine is really usable. The guide and the
starter of G6 are for our own use until then.

### G9 — a movement kernel of your own

**Now (95%).** `MotionModel` (`crates/ambition_platformer2d_core/src/movement/model.rs`) is a closed list of three. A game tunes them with numbers and cannot add one. Its own movement then has to fight the engine's, or edit it.

**Plan:** [a movement kernel of your own](own-movement-kernel.md). A small Rust type takes over only when it wants to, and the normal walker does the rest; or it does all of it.
**Done when** the fixture has a wall runner and a top-down mover that cross a portal, take a hit, ride a lift and rewind. **Size** L.

---

## Lane B: scripts

Boss fights prove the road: each new fight since 2026-11-26 is Rhai. The items below take the same road to enemies, moves,
game rules and screens. Ten ordinary jobs, today:

| Job | Today | Item |
| --- | --- | --- |
| A door that opens with three switches | Data; easier than in Godot | |
| A double-jump pickup | Data | |
| A save flag that changes a room | Data; an open room does not change | |
| An enemy that dives at you | Rhai; silent, and it cannot use its own moves | R1, R4 |
| A coin counter on the HUD | Coins only; another counter needs Rust | R5 |
| A new grappling hook | No ray for a script | R3 |
| A shop | As dialogue only; a screen needs Rust | R8 |
| A camera that zooms for a boss | Half: a zone is always on | R2 |
| A new button for a new verb | The verb yes, the button no | R11 |
| A platform that a script drives | Not possible | R9 |

### R1 — the same feedback in each phase

**Now (97%).** `camera_shake` works only in `boss_conduct`. `sound` does not work in `actor_think` or `hit_reaction`. `effect` does not
work in `actor_think`, `body_contact` or `hit_reaction`. The reference lists no phases, and the refusal is a debug print of
`MissingPort`.

**Plan:** [step 1 of script ports](script-ports.md#1-feedback-in-each-phase-a-readable-refusal-a-reference-with-phases-r1-size-s).
**Done when** one script line gives a sound in each phase, and the reference shows the phases. **Size** S.

### R2 — a script can ask a condition

**Now (97%).** A script can run 90 commands (`story_command`) and ask none of the 87 conditions. `barrow_wheelworks.rhai` reads the state
of a lock wall to learn the answer to one.

**Plan:** [ask a condition](game-rules-in-scripts.md#2-ask-a-condition-r2).
**Done when** `barrow_wheelworks` does not read `lock_walls` as a messenger. **Size** S to M. This is the best value for its cost.

### R3 — a move can call a script

**Now (98% for the count).** `script_ports()` (`crates/ambition_platformer2d_runtime/src/extension_composition.rs`) names 127 ports. 56 installed
engine ports have no name there. One of them is `FighterSpecial`: a move's timeline calls a module. So a move (data) and a
Rhai script (text) cannot meet, and 15 Smash specials are Rust.

**Plan:** [what a script can call](script-ports.md). It has a verdict for each of the 56: 12 get their own name, 33 join another port, 6 wait and 5 stay native.
[Step 2](script-ports.md#2-a-move-calls-a-script-r3-size-m) is the move that calls a script.
**Done when** the next stage special needs no Rust file. **Size** L; step 2 alone is M.

### R4 — an enemy script can press buttons and see walls

**Now (93%).** `ActorThink` (`crates/ambition_combat_port/src/think.rs`) gives place, speed, size, ground, health and target. The script answers with
`velocity` and `fire`. It cannot jump, start a move or sense a wall, although its character has a full move set as data.

**Plan:** [an enemy presses buttons and sees](script-ports.md#3-an-enemy-presses-buttons-and-sees-r4-size-m).
**Done when** the patrol enemy of that page works as written, and a replay agrees. **Size** M.

### R5 — HUD values from data and scripts

**Now (97%).** `HudReadouts` is a good typed model with one kind of writer: Rust. No pack schema and no port names it.

**Plan:** [`hud`](declared-panels-and-looks.md#b-hud), after [`ui_theme`](declared-panels-and-looks.md#a-ui_theme).
**Done when** Sanic's three values come from data, and `pulse_forge` shows a key count. **Size** M.

### R6 — numbers that an effect can change

**Now (97%; the fault below 88%).** `NumericAttribute` has six values. `TopSpeed` and `GroundAccel` change only a surface-momentum body
(`params_under`, `crates/ambition_platformer2d_core/src/movement/model.rs`). An ordinary axis-swept body does not read them, so gate sickness
gives Alice its look and not its slow walk ([S142](../static-code-review.md)). No port grants a modifier.

**Plan:** [numbers that an effect changes](game-rules-in-scripts.md#5-numbers-that-an-effect-changes-r6). Its step 1 fixes S142 and can go first.
**Done when** Alice walks at 0.55 of her speed for 60 s, and a Rhai pickup gives five seconds of speed. **Size** S to M.

### R7 — a game has its own table and its own rules

**Now (90%).** Story entries need one exact room id. No entry runs for a session. A script cannot read a pack table; Mary-O and Sanic made three
ports only to pass their own numbers to their own modules. No port hears "a body struck this block".

**Plan:** [a table of the game](game-rules-in-scripts.md#3-a-table-of-the-game-r7-first-part) and [events of the whole game](game-rules-in-scripts.md#4-events-of-the-whole-game-r7-second-part). The shared, saved numbers exist already as world values, so there is no new store.
**Done when** a project has lives, a level timer and "game over" with no Rust. **Size** L.

### R8 — a panel that a game can declare

**Now (97%).** About 11,600 lines of screens are built by hand: character select, gate terminal, lift keypad, card choice. This is the
largest group of game Rust with no other road.

**Plan:** [`panels`](declared-panels-and-looks.md#c-panels).
**Done when** a project has a shop with pictures and no Rust. **Size** L.

### R9 — move a platform, take a body along a path

**Now (93%).** A lift has two stops and one speed. Only a switch can send it. No request takes a body through a pipe or up a flag pole.

**Plan:** [`drive_platform`](script-ports.md#7-drive_platform-r9-size-m) and [`body_path`](script-ports.md#8-body_path-r9-size-m).
**Done when** a script runs a lift with four floors. **Size** M each.

### R10 — a look is a row

**Now (92%).** Each new shader needs a Rust material. 11 game files define one. Three finished shaders of the engine say "NOT YET
WIRED" (`gram_reaper_fx`, `hylbert_haunted_field`, `spectral_perturbation_fx`). In Godot this is one file and a uniform. It is also why
`ambition_render` grows fastest.

**Plan:** [`looks`](declared-panels-and-looks.md#d-looks).
**Done when** the three waiting shaders run with no new material type. **Size** M.

### R11 — own commands, dialogue verbs and buttons

**Now (93%).** `buy_item`, `give_item`, `music`, `transform` and about ten more verbs are registered by the flagship
(`game/ambition_content/src/yarn_vocabulary.rs`), so no other game has them. `kitchen_arena` uses save flags as a function call from
dialogue. A 13th button needs `offer_actions`, and only tests call it.

**Plan:** [its own commands, words and buttons](game-rules-in-scripts.md#6-its-own-commands-words-and-buttons-r11).
**Done when** `kitchen_arena` uses no save flag as a function call, and a project has a button of its own in the rebind page. **Size** M.

### R12 — less to copy between scripts

**Now (95%).** `fn command` is in five shipped scripts, and each writes its own timers. A shipped script can import only the engine's
library: `add_shipped_script` refuses each other one, and all 19 installs of the flagship use it.

**Plan:** [less to write](game-rules-in-scripts.md#1-less-to-write-r12).
**Done when** `switch_lab.rhai` (134 lines) is below 60 with the same checks. **Size** M.

### R13 — measure the cost of a script

**Now.** The only numbers are for the development profile: 0.24 to 0.50 ms for each call.

**Plan:** [what a call costs](game-rules-in-scripts.md#7-what-a-call-costs-r13). **Size** S. It needs a machine that can build.

---

## Lane C: composition

### C1 — held items are data

**Now (97%).** All 50 held items are one Rust table inside the engine: `static HELD_ITEMS`,
`crates/ambition_characters/src/brain/action_set/mod.rs`, about 590 lines. It holds `mayor_top_hat`, `quine_bass`, `frontier_revolver` and the bombs of the Smash
polygons. The pack has the art of a held item (`held_item_art`, `wielded_item_art`) and the inventory row (`item_catalog`), but not the item in the hand.
**So no other game can add a weapon, and each new one of ours is an engine edit.** `HeldItemSpec` derives `Serialize` and `Deserialize` already, and its comment
promises RON.

**Plan:** [held items as data](held-items-as-data.md).
**Done when** the consumer adds a sword with one RON row, and no id of a game is left in that file. **Size** M.

### C2 — publish the sets that games order on

**Now.** `scripts/measure/measure_foreign_system_ordering.py` reads 20 edges where one crate names a private system of another. `ambition_content` has the most: portal, art, labels and
gate visuals. A rename inside a crate then breaks a game. Three of them already have a public set to use. For the others, publish a set at the meaning ("the art of an entity is
applied"), not one set for each system. **Size** S.

### C3 — one shipped game on the public SDK

**Now (97%).** The facade has 27 modules of its own and 64 mirrors of whole crates. Paths in the games, mirror against module: Mary-O 668 to 229,
Sanic 246 to 120, Smash 478 to 247. Ambition goes around the facade 1,740 times. The one consumer that uses the modules is a fixture. The number of mirrors rises.

**Steps**
1. Mark the mirrors `#[doc(hidden)]`. The documentation then shows only what we support. (S, now.)
2. After G1, move the Mary-O app to `PlatformerApp` and delete its hand-made composition. This is the real test of G1.
3. Make Mary-O use zero mirrors. Each name that it needs gets a home in a module, or shows a missing word in `ModuleDraft`.
   Three or more games use these, and no module names them (by regex; check each):

   | Meaning | Names |
   | --- | --- |
   | Live rooms | `LiveRooms`, `LiveRoomOf`, `LiveRoomInstance`, `InRoomInstance`, `RoomSet`, `RoomGeometry` |
   | Rules of a room | `DeclareRulesExt`, `RulesScope`, `RoomRules` |
   | Control and people | `ActorControl`, `ControlledSubject`, `PlayerEntity`, `OutOfPlay`, `BodyWallet` |
   | Effects | `VfxWriter`, `VfxInRoom`, `VfxMessage`, `SfxMessage`, `OwnedSfxMessage`, `BodySfxWriter`, `HitEvent` |
   | Replay | `ReplayMessageReader`, `RoomReplayAdmitted` |

4. Delete a mirror when its last user goes. Then Sanic. Do not start a campaign in `ambition_content`: change a file there when
   other work opens it.

**Done when** Mary-O names no mirror. **Size** L.

### C4 — objects and map nouns without Rust

**Now (90%).** A placed object is one of six kinds (`PlacementSchema`: hazard, interactable, pickup, chest, breakable, portal). A game adds an LDtk noun with a Rust
function (`LdtkEntityConverter`), so a project cannot. A script can create an object from parts at run time, but an author cannot name that object and place it. Godot has scenes for this, and Unity has prefabs.

**Plan:** [object templates](object-templates.md). It is slice W3 of [reusable authored world composition](reusable-authored-world-composition.md#w3--expose-placement-and-reuse-through-existing-authoring-tools), which owns the identity rules.
**Done when** a project places one template in two rooms with other parameters, and no Rust. **Size** L.

### C5 — which closed lists to open

A closed list is not wrong. Open one only where a game needs a new member.

| List | Verdict |
| --- | --- |
| Held items (50) | **Open**: C1 |
| Quest steps (6: talked, collected, defeated, cleared, flag, room) | **Open**: let a step state a condition line. 87 conditions exist already. S |
| Placement kinds (6) | **Open** by templates: C4 |
| Buttons (12) | **Open** by `input_actions`: R11 |
| Animation rows (about 70) | **Open** for a clip that a move or a script names; keep the fixed names for the states that the engine selects: [clips by name](defaults-and-overrides.md#3-clips-by-name) |
| Ability grants (32) | Leave. They are verbs of the movement kernel. A new verb is a technique (R3) |
| Brain templates (11) | Leave. A script brain is the road (R4) |
| Block kinds (8, about 280 uses) | Leave. Give a surface new data (a belt's speed, a sound, damage), not a new kind |
| Particle kinds (8), engine sounds (12) | Leave. `particle_looks` and the `id` of a sound are open |

### Not work of this review

- **A smaller minimum.** The smallest game links about 70 engine crates. [Capability composition](capability-and-runtime-composition.md#optional-domains-are-customers-of-the-core) owns it.
  If somebody takes it, cut cutscenes, resident lives and boss encounters first: a small game has none of them.
- **Long functions.** 105 functions have more than 300 lines; `trigger_moveset_moves` has about 980. Split one when a change needs a seam inside it, not for the number.
- **Session state in global resources:** C03 of the [consolidation plan](../consolidation/consolidation-plan.md).

---

## Against Godot 4 and Unity 6

From general knowledge of those engines, for this goal: 2D platformers that an agent or a person writes as text.

| Area | We are | Item |
| --- | --- | --- |
| Platformer movement, moving and curved ground, portals, local gravity | Ahead | |
| Rollback, replay, headless play | Ahead | |
| Navigation for bodies that jump | Ahead | |
| Cameras with zones, split view | Ahead | R2 for a condition |
| "Why did this happen" and content checks | Ahead | |
| Input, rebinding, save format | Equal; the save is not installed for others | G1 |
| Script speed to edit; live reload | Equal; ahead in keeping state | R12, R13 |
| Rules of a game in script | Behind | R5, R7, R8 |
| Reusable placed objects | Behind | C4 |
| Shaders and effects as assets | Behind | R10 |
| Asset import | Behind | G3 |
| Tools to look inside your own game | Behind | G7 |
| **Tile maps** | Absent | G2 |
| **Export for a game of your own** | Linux only | G5 |
| **Tutorial and starter** | Absent | G6 |
| Localization | Absent; text has keys, there is no language switch | Later: a table of texts for each language, when a game wants one |
| Own animation states and blends, tweens, normal-mapped lights, joints | Behind | Later, when a game asks for one |
| Consoles, asset store, community | Absent | Not now |

**Do not compete on the editor.** Compete on this: an agent makes, runs, inspects and corrects a whole game as text, with no screen, and the result is
deterministic and can go online. No other engine offers that whole chain. It needs G1 to G6 to be true for others than us.

## Decided

Jon answered on 2026-12-27 ([decision ledger](../maintainer-decisions.md)).

| Question | Answer |
| --- | --- |
| May a game declare a panel (R8)? | **Yes.** Simple panels are declared. A script touches no UI node |
| Names for all 56 ports (R3)? | **By importance.** Do the important ones now, each with a proper design |
| A dated preview tag (G8)? | **No.** Nothing is advertised until it is really usable |
| What must a game be able to change? | **Nearly anything.** Good defaults, presentation always replaceable, parameters, down to its own movement kernel |

## Limits

- "No sound" and "no save" come from who installs the plugins, not from a run.
- The class of each game file was decided by reading; about 30 of 311 were read twice.
- The build time and memory of an outside game were not measured.
- The commit counts include corrections and refactors, not only new features.
