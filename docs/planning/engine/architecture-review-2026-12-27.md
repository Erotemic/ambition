# Architecture review, 2026-12-27

**State:** OPEN. No item is built. **Asked by:** Jon, 2026-12-27: composability, the SDK and its usability, what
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

Three lanes that do not block each other. Take the first open item of a lane.

| Lane | Order | Why this order |
| --- | --- | --- |
| **A. A game of your own** | [G1](#g1--the-front-door-has-sound-save-doors-and-a-hud), [G2](#g2--draw-the-tiles-that-ldtk-paints), [G3](#g3--plain-art-and-sound-files), [G5](#g5--one-command-makes-a-build-for-a-friend), [G6](#g6--a-starter-project-and-one-page-that-teaches-it); [G4](#g4--a-player-that-is-not-ambition) and [G7](#g7--the-tools-to-see-a-game-belong-to-each-game) beside them; [G8](#g8--a-version-that-somebody-can-name) last | The guide comes after the parts that it teaches |
| **B. Scripts** | [R1](#r1--the-same-feedback-in-each-phase), [R2](#r2--a-script-can-ask-a-condition), [R3](#r3--a-move-can-call-a-script), [R4](#r4--an-enemy-script-can-press-buttons-and-see-walls), [R5](#r5--hud-values-from-data-and-scripts), [R6](#r6--numbers-that-an-effect-can-change), then [R7](#r7--a-game-has-its-own-table-and-its-own-rules) to [R13](#r13--measure-the-cost-of-a-script) | Small and useful alone first |
| **C. Composition** | [C1](#c1--held-items-are-data), [C2](#c2--publish-the-sets-that-games-order-on), [C3](#c3--one-shipped-game-on-the-public-sdk), [C4](#c4--objects-and-map-nouns-without-rust), [C5](#c5--which-closed-lists-to-open) | C1 is the clearest single defect |

Ambition is the first goal, so lanes B and C come first when only one or two agents are free: they help Ambition itself.
Sizes: S is about a day of one agent, M a week, L a month. They are guesses.

---

## Lane A: a game of your own

### G1 — the front door has sound, save, doors and a HUD

**Now (95%).** `PlatformerApp` (`crates/ambition_platformer2d/src/app.rs`) is the documented entry. No shipped game uses it
outside tests. It does not install:

| Missing | Who installs it today |
| --- | --- |
| Audio output | `Platformer2dAudioPlugin` and a start system that builds `AudioLibrary`, copied in each game (`install_mary_o_audio`, `game/ambition_demo_mary_o_app/src/lib.rs`) |
| Save and settings on disk | `PersistenceSchedulePlugin` only in `ambition_app`; Mary-O adds `UserSettingsPersistencePlugin` by hand |
| Links between rooms | `experience_installer` passes `Vec::new()` for the links |
| HUD, starting items, loading look | They exist on `PlatformerExperienceAuthoring`; `playable()` exposes none |
| Collision overlay (F1) | `DebugVizPlugin`, added by each game |

**Steps**
1. **Audio.** Move the start system into the engine. `install_into` adds `Platformer2dAudioPlugin` when the feature `audio` is
   on and the display is a real window. A system in `PresentationSetupSet` reads
   `AudioCatalogRegistry::music_for(<primary experience>)` and inserts what
   `AudioLibrary::new_with_playback_state` returns. No music catalog gives an empty library, not a panic.
2. **Save.** `PlatformerApp::save_as("my_game")` inserts `PersistenceRoot::at(data_dir_root().join("my_game"))` and adds the two
   persistence plugins. Without the call nothing is written. Settings use the same root: today `SETTINGS_FILE` is
   `ambition/settings.ron` for each game that sets no root (`settings/persistence.rs`).
3. **Words for the rest.** `ModuleDraft` gets `.links(Vec<RoomLink>)`, `.hud(HudDeclaration)`, `.starting_items(..)`,
   `.loading_activity(..)`. Keep them in the experience's definition and pass them to `RoomSet::try_from_parts` and to
   the `with_*` calls that already exist.
4. **Overlay.** Add `DebugVizPlugin::default()` in a windowed build with debug assertions.
5. **The wrong advice.** A typo in the starting room logs the true reason and returns; the author then reads "call
   `playable(..)`", which they did. Build the `RoomSet` beside the "declares no rooms" test and push its refusal into
   `problems`. Add "call `no_audio()` for a silent game" to the audio refusal (`provider/src/catalogs.rs`).
6. **First customer.** `fixtures/external_consumer` gets two linked rooms, one OGG and a coin count that survives a restart.

**Done when** the consumer names no plugin of the engine for these five things, and a wrong room id returns the list of
rooms in the `Err`. **Size** M.

### G2 — draw the tiles that LDtk paints

**Now (97%).** `gridTiles` is parsed as raw JSON and never read (`crates/ambition_platformer2d_ldtk/src/project.rs`).
`autoLayerTiles` is not parsed. Blocks draw as a flat colour, one repeated tile or a theme skin. Tile maps are the first
thing a 2D author uses in Godot and Unity, and no plan owned this. [ADR 0015](../../adr/0015-ldtk-tileset-rendering.md) sets
the rule: tiles are presentation and never collision.

**Steps**
1. **Read.** `LdtkTile { px: [i32; 2], src: [i32; 2], f: u8, a: f32 }` (`f`: bit 0 flips x, bit 1 flips y). The layer also needs
   `autoLayerTiles`, `__tilesetRelPath`, `__tilesetDefUid`, `__opacity`, `__pxTotalOffsetX/Y`. The project needs
   `defs.tilesets` for `tileGridSize`. `release_cells` drops both tile lists, as it drops the cells.
2. **Carry.** `RoomTileLayer { image, tile_px, opacity, in_front, tiles: Vec<RoomTile> }` in a new field of `RoomSpec`
   (`crates/ambition_platformer2d_world/src/rooms/room_graph.rs`). Place each level's tiles in its area with the offset that its
   IntGrid cells use. `image` is a path beside the world file and takes that file's asset source.
3. **Draw.** In `spawn_room_visuals`: one mesh for each layer and chunk of 32 by 32 tiles, one material for each tileset, nearest
   sampling, and the source rectangle inset by half a texel so that no seam shows. LDtk lists the top layer first.
   A layer below the `Ambition` entity layer goes behind bodies; a layer above it goes in front.
4. **Do not draw it twice.** A room with a painted layer does not draw its flat block colours. A level field
   `draw_blocks: always` keeps them. The collision overlay still shows the truth.
5. **Check.** The validator warns when a tileset image is missing. It does not compare tiles with collision.
6. **Ship `starter.ldtk`:** the layer and entity definitions and the IntGrid values, with no level of Ambition. `world_init.py`
   then copies it and not `sandbox.ldtk`.

**Not now:** another grid than 16 px (`GRID` is a constant), animated tiles, a Tiled reader.
**Done when** a painted room and an auto-layer room show the same picture as LDtk in an offscreen capture, a flipped tile
included, and no existing room changes. **Size** M.

### G3 — plain art and sound files

**Now (95%).** A PNG sheet needs a RON file with each frame rectangle and two durations, by hand. A recorded sound effect
needs this repo's bank tool: an `SfxRegistry` row can only make a waveform (`crates/ambition_audio/src/spec.rs`). A row
name outside a fixed list of about 70 is dropped (`CharacterAnim::from_name`).

**Steps**
1. **Grid form** for a sheet, in Rust and RON: `grid("hero.png", (32, 32))`, then `row("idle", line: 0, frames: 4, fps: 8)`.
   Lower it to the record that exists today. One duration field; compute the other.
2. **Sample row:** `SfxSpec` takes `sample: "sfx/jump.wav"` in place of `waveform`; exactly one of them. Load it through
   the game's asset source.
3. **Say what was dropped:** a dropped row gives a warning with the name and the nearest known names. `ambition_binding`
   has that code.
4. **Aseprite:** read its JSON export; a tag is a row.

**Done when** the consumer's sheet RON is gone and a free sound pack plays with no tool. **Size** M.

### G4 — a player that is not Ambition

**Now (97%).** `project.ron` lets an author make a game with no Rust. Its loader is in `game/ambition_app/src/app/project.rs`, so the only
host is the flagship. The example packs name 20 files of `game/ambition_content`, because the host needs them:
`AmbitionRules` must state GNU-ton's duel. The README gives the packaged one-room example as about 5.7 GB. So a project is a
mod of Ambition.

**Steps**
1. Move `ProjectManifest`, `Project` and the path checks to a facade module `project`. It knows engine schemas only.
   `Project::mount(PlatformerApp)` lowers a project to the front door of G1.
2. The manifest gets `title`, `window`, `save_id`, `icon` and `starting_character`.
3. Each engine schema has a default that means "none", so a pack names only what it uses.
4. Split `AmbitionRules`: dialogue look, day, thrown impacts and power fields become engine schemas; the duel, the trap
   and the like stay in one flagship schema.
5. A binary `ambition_player` with no dependency below `game/`. The flagship mounts the same type and adds its schemas.
6. Move `reload` and `content_watch` of `ambition_content` to the engine, so a project reloads live.

**Done when** `bridge_warden/content/pack.ron` has no path into `game/` and runs in `ambition_player`. **Size** L; steps 1
and 2 are M. The byte provider for Android and the browser stays with the [extension model](extension-model.md#open-work).

### G5 — one command makes a build for a friend

**Now (97%).** Each package script names one game. An external game has only the Linux folder script of the fixture, with a
fixed path. macOS has nothing. [B6](project-build-and-distribution.md#b6--packagingdistribution) owns packaging and does not
name Windows or macOS.

**Steps**
1. `scripts/package/package_game.py --manifest-path <Cargo.toml> --target linux|windows|web`. It reads
   `[package.metadata.ambition]`: name, icon, asset folders, features.
2. Take the parts from `package_outlander.py`, `package_single_exe.py` and `build_for_web.sh`, and make those call it.
3. Windows first, then web. State macOS as unsupported until somebody with a Mac builds it.

**Done when** the flagship and the consumer package with the same command, and the Windows zip starts on a Windows PC.
**Size** L; Windows alone is M.

### G6 — a starter project and one page that teaches it

**Now (97%).** The SDK pages are a good reference. No page takes a newcomer from nothing to a small game: the 21 pages of
`docs/sdk` do not contain `.png`, `.wav`, `project.ron` or HUD. The worked consumer uses 47 facade names, and
27 of them are in no SDK page.

**Steps**
1. `examples/starter/`: an own PNG, two painted rooms, one enemy, one coin, one sound, a HUD, a save. No content of Ambition.
2. `docs/sdk/make-a-small-game.md`: each step ends in something that the author sees. First line: which road is for whom,
   Rust or project.
3. Write it after the first slices of G1, G2 and G3. A guide that is written earlier teaches the workarounds.

**Done when** an agent that reads only `docs/sdk` and the starter makes the game without opening `crates/`. **Size** M.

### G7 — the tools to see a game belong to each game

**Now (93%).** Frame step, slow motion, the inspectors and the map reload are in `game/ambition_app/src/dev/` (about 8,000 lines).
`inspect_geometry`, `capture_scene` and `trace_replay` are bound to the flagship.

**Steps.** A facade module `dev` with one plugin: pause, step, slow, overlay, inspector, map reload. The flagship then uses it.
Next, make the capture and geometry tools a library that takes a `PlatformerApp`. **Done when** the consumer steps a frame
and captures a room. **Size** M to L. Owner: [inspection](inspection-diagnostics-and-workbench.md).

### G8 — a version that somebody can name

**Now (99%).** No tag, no change log, version 0.1.0 everywhere, a path dependency only. The `bevy_ggrs` patch must be copied by
hand. The rule "zero external dependents, redesign freely" is right for speed. A dated tag with a page "what broke, what to
write now" and **no** promise keeps that rule. Do it after G6: before that, nobody can use it. **Size** S. *Jon decides.*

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

**Steps**
1. Offer `sound`, `effect`, `particle_cue`, `burst`, `camera_shake`, `speech_bubble` and `caption` in each body phase. The lowering functions are
   generic over the phase already (`lower_effects::<L>` in `crates/ambition_abilities/src/extension.rs`); install the missing ones.
   Move `camera_shake` out of the boss crate.
2. The generator (`crates/ambition_platformer2d_runtime/examples/script_port_reference.rs`) prints "Offered in: ..." for each port.
3. `impl Display for Refusal` (`crates/ambition_extension_host/src/admission.rs`) has a text for each arm: "`camera_shake` is not
   offered in `actor_think`; it is offered in ...".

**Done when** one script line gives a sound in each body phase, and the reference shows the phases. **Size** S.

### R2 — a script can ask a condition

**Now (97%).** A script can run 90 commands (`story_command`) and ask none of the 87 conditions. `barrow_wheelworks.rhai` reads the state
of a lock wall to learn the answer to one.

**Steps**
1. An entry declares `asks: #{ open: "world.switch_on a and world.day_phase night" }`.
2. At admission, prepare each line with `ConditionCatalog::prepare_line` (`crates/ambition_authored_logic/src/prepared.rs`), as a lock wall does.
   A bad line refuses the module and names the entry.
3. Before the call, evaluate each prepared line in the live room of the caller and pass `this.asks.open`: `true`, `false` or
   `()` when it has no answer. The evaluation is at the read cut of the phase, so a replay gives the same value.
4. Give `CameraZone` a `when` line, with the same preparation. That closes the boss camera of the table above.

**First phase:** `actor_think`, then the story phases. **Done when** `barrow_wheelworks` does not read `lock_walls` as a messenger.
**Size** S to M. This is the best value for its cost.

### R3 — a move can call a script

**Now (98% for the count).** `script_ports()` (`crates/ambition_platformer2d_runtime/src/extension_composition.rs`) names 127 ports. 56 installed
engine ports have no name there. One of them is `FighterSpecial`: a move's timeline calls a module. So a move (data) and a
Rhai script (text) cannot meet, and 15 Smash specials are Rust.

**Steps.** For each port: `port_record!` for its value, `script_port!` for the marker, one `.add` line, one use in a loaded fixture
script. In this order:
1. `FighterSpecial`. Its `params` are a list of name and value; give the script a map.
2. `Transit`, `Foes`, `Strike`, `BodyStrike`, `AimCast` (the ray).
3. The boss ports: scale, stage, intangible, health floor, wear, body hold, slow bodies.
4. The module entity ports. Limbs and mounts last.

Join near doubles first: give `held_damage_box` a circle, a launch direction and a launch speed, and `RidingHitbox` needs no
name. **Done when** the next stage special needs no Rust file. **Size** M; the first step is S. *Jon decides*
[in bulk or one by one](#jon-decides).

### R4 — an enemy script can press buttons and see walls

**Now (93%).** `ActorThink` (`crates/ambition_combat_port/src/think.rs`) gives place, speed, size, ground, health and target. The script answers with
`velocity` and `fire`. It cannot jump, start a move or sense a wall, although its character has a full move set as data.

**Steps**
1. Request `intent` in `actor_think`: `stick: [x, y]` in the body's own frame, `press: [..]` and `hold: [..]` by verb, `move: "id"`.
2. Its owner writes the body's `ActorControl` before the control gate, as `lower_steers` does (`crates/ambition_abilities/src/group.rs`). So a stun, a
   hold and a lock stop it as they stop a player. Refuse it for a driven body.
3. `move` goes through move admission. The answer is an `action_result`: applied, or refused with the reason.
4. Observation `surroundings`: distance to a wall ahead, a ledge ahead, a ceiling and the floor, from the collision of the
   body's live room, in the body's own frame.
5. Observation `rays`: up to eight that the entry declares. Bound the length.

**Done when** a script of about 30 lines makes an enemy that patrols, jumps a gap, attacks near and shoots far, and a replay
agrees. **Size** M.

### R5 — HUD values from data and scripts

**Now (97%).** `HudReadouts` is a good typed model with one kind of writer: Rust. No pack schema and no port names it.

**Steps**
1. Schema `hud`: the fields of `HudSlotSpec`, plus `value`: a wallet, a world count, a timer or nothing. It lowers to the
   `HudDeclaration` that `with_hud` takes.
2. An engine system writes the bound values. The simple case then has no script.
3. Request `hud_readout { slot, label, value, gauge }` in each body phase and story phase. An unknown slot is refused by name.
4. The value belongs to the live room and the seat that asked. A guest sees their own, and a rewind takes it back: keep it
   in rollback state and copy it to `HudReadouts` at presentation.

**Done when** Sanic's three values come from data, and `pulse_forge` shows a key count. **Size** S to M.

### R6 — numbers that an effect can change

**Now (97%; the fault below 88%).** `NumericAttribute` has six values. `TopSpeed` and `GroundAccel` change only a surface-momentum body
(`params_under`, `crates/ambition_platformer2d_core/src/movement/model.rs`). An ordinary axis-swept body does not read them, so gate sickness
gives Alice its look and not its slow walk ([S142](../static-code-review.md)). No port grants a modifier.

**Steps**
1. Let `TopSpeed` and `GroundAccel` act on an axis-swept body too: resolve them where the ground law and the air law read
   `max_run_speed` and the accelerations (`movement/integration.rs`), as `Flight` and `Gravity` are resolved there now. Scale the
   walk speed by the same factor, so that a slow character does not walk faster than it runs.
2. Correct the comments of the enum: they say "a surface-momentum body's".
3. Add `JumpSpeed`, `DamageDealt` and `DamageTaken`, each read by its one owner.
4. Request `grant_modifier { source, terms, seconds }` in the body phases. The source is scoped to the module.
5. An equipment row can state terms while it is worn.

**Done when** Alice walks at 0.55 of her speed for 60 s, and a Rhai pickup gives five seconds of speed. **Size** S to M.

### R7 — a game has its own table and its own rules

**Now (90%).** Story entries need one exact room id. No entry runs for a session. A script cannot read a pack table; Mary-O and Sanic made three
ports only to pass their own numbers to their own modules. No port hears "a body struck this block".

**Steps**
1. **`script_table`** (S to M, first). A script declares the shape of a table; the pack holds the rows; the entry reads
   `this.tables.<name>`. It is frozen with the content generation and follows a reload.
2. **`game_tick`** and the triggers `game_began`, `room_entered`, `participant_defeated`, `participant_restarted`. One record for the
   session. In hosted play the session has more than one live room, and rooms rewind alone: state the owner of the record
   before you write code ([domain contracts](extension-domain-contracts.md)).
3. **Trigger `block_struck`** (block name, side, striker) and the requests `set_block` and `create_item`.

**Done when** a project has lives, a level timer and "game over" with no Rust. **Size** L.

### R8 — a panel that a game can declare

**Now (97%).** About 11,600 lines of screens are built by hand: character select, gate terminal, lift keypad, card choice. This is the
largest group of game Rust with no other road.

**Steps**
1. Schema `panel`: a list, a grid or a card. A row has an icon, a text, a price, an enabled condition (R2) and a command.
2. `panel.open <id>` is a command. The choice comes back as the end of an activity.
3. The engine draws it, moves the focus, shows the glyphs of the device and gives each player their own. Use the flat menu
   ([its rules](flat-menu-polish.md)), not a third menu.
4. A script fills rows. It never touches a UI node.

**First customer:** one shop. **Done when** a project has a shop with pictures and no Rust. **Size** L. *Jon decides*
[if this is inside the ruling](#jon-decides).

### R9 — move a platform, take a body along a path

**Now (93%).** A lift has two stops and one speed. Only a switch can send it. No request takes a body through a pipe or up a flag pole.

**Steps**
1. Request `drive_platform { platform, to, speed, easing }`. Its owner is `MovingPlatformSet` in the caller's live room. The answer is
   `arrived` or `refused`. The platform keeps its velocity for its riders, as a lift does.
2. `send_lift_from_switch` (`crates/ambition_encounter_features/src/systems.rs`) becomes a caller of the same owner.
3. Request `body_path { points, seconds, through_solids }`. It holds the control and the pose of the body and frees both at the
   end, also when the room ends or the body dies.

**Done when** a script runs a lift with four floors. **Size** M.

### R10 — a look is a row

**Now (92%).** Each new shader needs a Rust material. 11 game files define one. Three finished shaders of the engine say "NOT YET
WIRED" (`gram_reaper_fx`, `hylbert_haunted_field`, `spectral_perturbation_fx`). In Godot this is one file and a uniform. It is also why
`ambition_render` grows fastest.

**Steps**
1. One material with fixed bindings: the body's picture, up to two textures, four vectors, time, the view.
2. Schema `actor_looks`: WGSL path, start values, place (behind, over, in place of the picture, whole view), and `when`: a status, a form, a sheet row or
   a condition.
3. Attach it with the overlay road that exists. Request `look_value` sets a vector from a script.
4. A shader error keeps the last good look and names the line.

**First customer:** the Gram Reaper's shader. **Done when** the three waiting shaders run with no new material type. **Size** M.

### R11 — own commands, dialogue verbs and buttons

**Now (93%).** `buy_item`, `give_item`, `music`, `transform` and about ten more verbs are registered by the flagship
(`game/ambition_content/src/yarn_vocabulary.rs`), so no other game has them. `kitchen_arena` uses save flags as a function call from
dialogue. A 13th button needs `offer_actions`, and only tests call it.

**Steps**
1. `declare()` takes `commands: [#{ name: "arena.call", args: [..] }]`. The entry answers. LDtk, Yarn and cutscenes can then use it.
2. Move the item and shop verbs to `ambition_conversation`.
3. Schema `input_actions`: id, label, default key and pad button. The rebind page lists it.

**Done when** the flag channel of the arena is gone. **Size** M.

### R12 — less to copy between scripts

**Now (95%).** `fn command` is in five shipped scripts, and each writes its own timers. A shipped script can import only the engine's
library: `add_shipped_script` refuses each other one, and all 19 installs of the flagship use it.

**Steps**
1. `add_shipped_script` takes the library folder of the game.
2. An engine library `ambition/std.rhai`: `command`, `vec`, `near`, `timer`, `every`, `sequence`, `pick`, number to text.
3. `this.random`: a stream from the session seed, the entry and the tick, so a replay agrees.
4. A map field in state, with sorted keys.
5. `ask(object, method, args, "on_answer")` over the inbox. It keeps the ticket and the retry.

**Done when** `switch_lab.rhai` (134 lines) is below 60 with the same checks. **Size** M.

### R13 — measure the cost of a script

**Now.** The only numbers are for the development profile: 0.24 to 0.50 ms for each call. No release number exists. Measure 20
`actor_think` scripts in one optimized run. If a call costs more than 0.05 ms, prepare the constants once and convert only the
fields that the entry declares. **Size** S. It needs a machine that can build.

---

## Lane C: composition

### C1 — held items are data

**Now (97%).** All 50 held items are one Rust table inside the engine: `static HELD_ITEMS`,
`crates/ambition_characters/src/brain/action_set/mod.rs`, about 590 lines. It holds `mayor_top_hat`, `quine_bass`, `frontier_revolver` and the bombs of the Smash
polygons. The pack has the art of a held item (`held_item_art`, `wielded_item_art`) and the inventory row (`item_catalog`), but not the item in the hand.
**So no other game can add a weapon, and each new one of ours is an engine edit.** `HeldItemSpec` derives `Serialize` and `Deserialize` already, and its comment
promises RON.

**Steps**
1. A resource `HeldItemCatalog` beside `HeldItemSpec`, on `ProvidedEntries`, as `HeldItemArtManifest` is
   (`crates/ambition_platformer2d_shared_tangle/src/held_item_art.rs`): a provider states its rows, a reload replaces them, and two providers with one id are
   refused.
2. Schema `held_items`, owned by `ambition_characters` (feature `content_pack`) and listed in `ambition_engine_schemas`. Check: ids are unique, a `rebinds` target is a known verb, damage and
   times are not negative.
3. Freeze the rows with the content generation, as the character catalog is, so a peer with other rows is refused.
4. Replace `held_item_by_id(id)` with `catalog.get(id)`. About 20 production sites, all of them found by the compiler once the function is gone. Those with no
   `World` take `&HeldItemCatalog` as an argument: `emission_source` (`combat/src/moveset/mod.rs`), `authored_ground_item_requests` (construction), the
   admission in `characters/src/prepared.rs`, `held_spec_for_item` (held items).
5. The check of `item_wells` cannot see the catalog. Make its item ids typed references of the pack compiler, so a wrong id is refused there.
6. Move the rows to `game/ambition_content/assets/data/held_items.ron` and, for the polygon items, to the pack of Smash. Generate the file from the
   table once; compare the parsed rows with the table in the same commit; then delete the table.
7. A behaviour that has its own system (`bomb`, `gravity_grenade`, `puppy_slug_gun`) keeps its id constant. The row still belongs to the game. `axe_spec`, `javelin_spec` and
   `gunsword_spec` are for tests: move them there.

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

**Steps**
1. Schema `object_templates`: a name, the native part (one of the six kinds, or none), a picture, a body box, behaviour bindings with their parameters, and the
   conditions `present_when`. It uses the records that `create_objects` already takes ([object behaviors](../../sdk/object-behaviors.md)).
2. One LDtk entity `Object` with the field `template` and a field for parameters. The converter lowers it like the other placements, so save, rewind and
   room reload are the ones that exist.
3. A script creates the same template by name.
4. A room change of the template reloads like other content.

This is slice W3 of [reusable authored world composition](reusable-authored-world-composition.md) with a design; that page owns the identity rules. **First customer:** one
object that the project examples build by hand today. **Done when** a project places one template in two rooms with other parameters, and no Rust. **Size** L.

### C5 — which closed lists to open

A closed list is not wrong. Open one only where a game needs a new member.

| List | Verdict |
| --- | --- |
| Held items (50) | **Open**: C1 |
| Quest steps (6: talked, collected, defeated, cleared, flag, room) | **Open**: let a step state a condition line. 87 conditions exist already. S |
| Placement kinds (6) | **Open** by templates: C4 |
| Buttons (12) | **Open** by `input_actions`: R11 |
| Animation rows (about 70) | **Open** for a clip that a move or a script names; keep the fixed names for the states that the engine selects. See G3 |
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

## Jon decides

Work can start without an answer; the default is in the last column.

| Question | Recommendation and default |
| --- | --- |
| Is a declared panel (R8) inside your ruling "no general rendering or UI mutation API"? | Yes: rows go in, a choice comes out, and a script touches no UI. R8 waits for a word from you; no other item needs it |
| R3: names for all 56 ports now, or one when a customer comes (your ruling of 2026-12-11)? | All, in the order of R3: each has a native user already. Default: the first two steps only |
| G8: a dated preview tag with notes and no promise? | Yes, after G6. Default: no tag |
| How much of lane A now, with Ambition as the first goal? | One agent on lane A, the rest on B and C. Default: G1 and G2 only |

## Limits

- "No sound" and "no save" come from who installs the plugins, not from a run.
- The class of each game file was decided by reading; about 30 of 311 were read twice.
- The build time and memory of an outside game were not measured.
- The commit counts include corrections and refactors, not only new features.
