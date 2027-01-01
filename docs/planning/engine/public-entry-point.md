# The way in for another game

**State:** a game of another author has a window, keys, sound, doors, a title, a HUD, neutral art, plain sheets and developer tools. OPEN: steps 9 to 11, and [small parts](#small-parts-that-are-left).
**Asked by:** Jon, 2026-12-27: "make it easy to author a game … that's distinct from exactly what I'm doing. We should offer defaults, like nice looking defaults".
**Scope:** a neutral player for `project.ron`, one package command, a starter and its guide.

Other pages own parts of the picture. Use their names; do not build a second form.

| Subject | Page |
| --- | --- |
| Value, row, script, part; who wins; `Part`; `engine.` rows | [defaults and overrides](../../sdk/defaults-and-overrides.md) |
| `ui_theme`, `hud`, `panels`, `looks` | [theme](../../sdk/ui-theme.md), [HUD](../../sdk/hud.md), [panels](../../sdk/panels.md), [looks](../../sdk/looks.md) |
| Lives, game over rule, a game's own table | [game rules in scripts](game-rules-in-scripts.md) |
| Painted LDtk tiles, the starter map | [paint a room](../../recipes/ldtk-authoring.md#paint-a-room) |

This work is for us and our agents. It has no release, no tag and no announcement: Jon decides that later.

## The design in five sentences

1. A game is a **description**: one typed value, `GameDescription`. Rust builds it, and `project.ron` states it.
2. What a room or a reload can change is **content** and stays in the pack. What the program needs before it reads a pack is in the description.
3. `ModuleDraft` holds one description and the game's Rust parts. `Project` is a `GameModule` too, so **one host** runs both.
4. The facade has no opinion about keys, sounds or art. A module, `StandardGame`, states them, and a game that says nothing gets them.
5. Nothing is silent: a windowed game with no controls, no sound choice or an unknown start room is an `Err` that names the word to write.

### Why `StandardGame` is its own crate

`docs/systems/input-control-and-ui.md` says that engine crates do not depend on `ambition_input_opinions`. That rule is good: it keeps our key choices out of the engine.
So the defaults live beside the opinions, in `opinions/ambition_standard_game`, which depends on the facade and on the two opinion crates.
**Rejected:** a Cargo feature of the facade that pulls the opinions in. Cargo joins features over a workspace, so one game would switch the defaults on for another.
**Rejected:** defaults inside `PlatformerApp`. A game could then not leave them out.

## What the author writes

### With no Rust

```ron
// project.ron: this is a whole game
(
    schema: "ambition.project.v2",
    id: "coin_cave",
    title: "Coin Cave",
    content: Some("content"),          // the folder with pack.ron
    worlds: ["worlds/cave.ldtk"],
)
```

`ambition_player path/to/project` opens a window with a title screen, sounds, a pause menu, a health bar, a quiet tune, and keys and pads that work.

```ron
// the same file, with more of it said
(
    schema: "ambition.project.v2",
    id: "coin_cave",
    title: "Coin Cave",
    summary: "Find the coins. Mind the bats.",
    content: Some("content"),
    worlds: ["worlds/cave.ldtk", "worlds/deep.ldtk"],
    modules: ["scripts"],
    start: (room: Some("cave_mouth"), character: Some("hero"), items: [("lantern", 1)]),
    window: (size: (1280, 720), icon: Some("assets/icon.png"), view: FourByThree),
    save: Never,
    without: [BossCard],                // a Part of the engine that this game does not want
)
```

### With Rust

```rust
use ambition_platformer2d::app::prelude::*;

struct CoinCave;

impl GameModule for CoinCave {
    fn define(&self, m: &mut ModuleDraft) {
        m.game(
            GameDescription::new("coin_cave", "Coin Cave")
                .start("cave", "hero")
                .assets(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")),
        );
        m.content(&PACK);                                       // content_pack!, as today
        m.rooms(vec![cave(), exit()]);                          // or m.world(content_text!("../worlds/cave.ldtk"))
        m.links([RoomLink::both_ways(("cave", "east"), ("exit", "west"))]);
        m.capability(CoinRules);
        m.replace(Part::Title, MyTitle);                        // only if the default is not wanted
    }
}

fn main() { ambition_standard_game::run(CoinCave) }
```

`run(game: impl GameModule)` is `standard(game).run()`. `standard(game)` is `PlatformerApp::for_game().mount(StandardGame).mount(game)` plus the developer flags.
`PlatformerApp::for_game()` is `windowed(..)` with the title of the first game.
A game that wants no defaults writes `PlatformerApp::for_game().mount(CoinCave)` and answers the questions itself: `m.controls(..)`, `m.sounds(..)` or `m.no_audio()`.

### A character from a picture, a sound from a file

```ron
// content/sheets.ron (new schema `sprite_grids`)
{
    "hero": (
        image: "sprites/hero.png",       // in the game's own assets folder
        cell: (32, 32),
        rows: {
            "idle":   (line: 0, frames: 4, fps: 8.0),
            "run":    (line: 1, frames: 6, fps: 12.0),
            "jump":   (line: 2, frames: 1),
            "slash":  (line: 3, frames: 5, fps: 18.0, loops: false),
        },
    ),
    "bat": (aseprite: "sprites/bat.json"),   // each tag is a row
}
```

```ron
// content/sounds.ron (schema `sfx_registry`, as today)
(
    sample_rate: 44100,
    sfx: [
        (cue: Some(Jump), sample: Some("sfx/jump.wav")),
        (id: Some("coin.take"), sample: Some("sfx/coin.ogg"), volume: 0.8),
        // a synthesized row still works:
        (cue: Some(Land), waveform: Some(Sine), frequency: 220.0, frequency_end: 90.0, duration: 0.08, volume: 0.2, attack: 0.002, release: 0.05, noise: 0.3),
    ],
)
```

A sound that the game does not state is the standard one. `silent: ["player.footstep"]`, a field that exists, takes one away.

## The description, field by field

`GameDescription` is in `crates/ambition_platformer2d/src/game.rs`. Built: `id`, `title`, `summary`, `start`, `assets`, `opens_on`. The other fields, and the serde form, come with step 9:
`#[serde(default, deny_unknown_fields)]`, except `id`, which is required. In a file, a path is relative to the file.

| Field | Default | Read by |
| --- | --- | --- |
| `schema` | `""` | `Project::load` demands `ambition.project.v2`. Rust leaves it empty. (No wrapper with `serde(flatten)`: RON reads that badly) |
| `id` | – | Experience id, provider id of cast and audio, routes `<id>/title` and `<id>/play`, save folder. `[a-z0-9_]+`, else refused |
| `title` | the id in words | Window title, title screen, launcher row, loading text |
| `summary` | `""` | Launcher row, second line |
| `content` | `None` | Pack admission. In Rust: `m.content(&PACK)` |
| `worlds` | `[]` | LDtk files, in order. Used when the pack has no `world_manifest`. Both together are refused |
| `world_folder` | `"worlds"` | Where the names of a pack's `world_manifest` are found |
| `assets` | `"assets"`, if it exists | The `game://` source |
| `modules`, `implementations` | `[]` | `ExtensionModuleFiles`, `ModuleSelections`: as in v1 |
| `start.room` | `world_manifest.entry_room`, else the first level of the first file, else the only room | `RoomSet` |
| `start.character` | the only row of the cast; else the only one with the tag `player` | Session. No clear answer: refused, with the list |
| `start.items` | `[]` | `with_initial_inventory` through `PreparedStartingBag` |
| `window` | `(size: (1280, 720), icon: None, view: Full)` | `install_windowed_foundation`; `view` picks `profiles::fixed_four_by_three()` or the full view |
| `save` | `Keep` | On hold (section 3): the field comes with it. `Never` keeps the save in memory only; settings are still written |
| `default_music` | `true` | Not built. `false`: a game with no music of its own is silent |
| `opens_on` | `Title` | `StartAt`. `Room` goes straight into play |
| `without` | `[]` | Each is a `Part`; the same as `module.without(part)` |
| `profile` | all capabilities | Name of an `EngineProfile` (`level-platformer`, …). Unknown: refused with the names |

**Not here, on purpose:** HUD, UI theme, looks, sounds, controls, words. They are rows of the pack, so a reload can change them and each hosted game can have its own.
`PlatformerExperienceAuthoring` stays the one lowering target: `experience_installer` in `app.rs` calls its `with_*` methods from the description.

## The defaults, and how a game replaces each

`GameDefaults` is what a starting point states with `m.defaults(..)`. The facade's own value is empty. A second module that states defaults is refused.
`Part` has `Title`, `Pause`, `Hud`, `Dialogue` and `Panels`. Add one when a game asks for it.

| What | Default, and where it comes from | A value or row | Rust |
| --- | --- | --- | --- |
| Keys, pad, touch | `ambition_input_opinions::defaults()` | the game's `GameControls`; the player's remap wins | `m.controls(..)` |
| Sounds | `opinions/ambition_standard_game/data/sounds.ron`: about 25 waveform rows (12 cues, `ui.menu.*`, coin, door). **Text, so no binary** | `sfx_registry` | `m.sounds(..)`, `no_audio()` |
| Music | `standard.tune`: one very simple loop, two voices, 23 s. **A text file of notes**, so no recording and no generator goes with the engine | `music_registry` replaces it whole; `default_music: false` for silence | `m.music(..)`, `no_audio()` |
| Font | Inter and JetBrains Mono (open licence), in the library `ambition_starter`. Absent: Bevy's own font | `ui_theme.font` | – |
| Colours of menus, dialogue, HUD | the theme `engine.night` | `ui_theme` | – |
| Backdrop and ground | room theme `starter`: soft hills, earth and grass | level field `parallax_theme`; `"none"` for flat shapes | – |
| Hero | renderer target `starter_hero`, a traveller in a hood, with 12 rows | `manifest` or `sprite_grids` | – |
| HUD | `engine.hud.basic` | `hud` | `Part::Hud` |
| Title and launcher | today's title of `ambition_app`: the drifting backdrop of the start room, the game's title, Play / Settings / Exit | `title_look` row | `Part::Title` |
| Pause | `ShellPauseMenuPlugin` with the video and rebind pages | more pages with `ShellPausePages::register`; a panel | `Part::Pause` |
| Loading, room change | `LoadExperienceSpec::basic`; fade to black | `loading` words; `game_look.transition` | – |
| Dialogue box, cutscene text | `DefaultDialogUiPlugin`, `sync_cutscene_ui` | `ui_theme` | `Part::Dialogue` |
| Game over (not built) | the panel `engine.game_over` (Try again, Quit to title). A rule opens it: `panel.open engine.game_over`. With no such rule a death returns the body to its room, as now | a panel row of the game | `Part::Panels` |

**Host parts and room parts.** `Title` and `Pause` belong to the **host**: one owner for the process. `Hud`, `Dialogue` and the parts of the world belong to the room of a view.
So a game that Ambition hosts can replace its HUD, but not Ambition's pause menu. It adds a page to that menu. `replace` of a host part by a module that is not the first is a refusal that says this.

## Steps

Each step is one commit, unless it says more. The numbers are names that other pages use.

### Small parts that are left

- **The description:** the fields `window`, `profile` and `default_music`. Its serde form comes with step 9, which is the first to read it from a file.
- **Game over:** the panel `engine.game_over`, and the two story commands that its rows run: `game.again` and `game.quit`. Each waits for its tick
  to be confirmed, then sends the shell `GoTo(the session's route)` or `QuitToHome`. From a guest, `game.quit` leaves the guest's own session and
  `game.again` is refused. Confidence 60% in `GoTo` for the running route: read `router.rs` first.
- **A live reload of `sprite_grids`:** a `Restater`, prepared with the cast. Today an edit needs a restart.
- **Aseprite JSON**, array form (`frames`, `meta.frameTags`): each tag is a row. Each frame has its own duration, so `SheetRow` needs the mean until it has a list.
- **The content check** does not look for the files of `sample` and of a grid.
- **`from_renderer_output`** in `crates/ambition_sfx/src/lib.rs` has no caller. Delete it.

### 3. Save and settings: on hold

**Do not build this now (Jon, 2026-12-27): saves do not matter until he says that they do.** Nothing waits for it. A game of another author writes no
save and no settings. When he asks:

1. The root is the game's own folder: `PersistenceRoot::of_game(id)`. Delete `Default`, so each host must choose. `ambition_app` says `of_game("ambition")`, so its files stay.
2. The save of the first experience is in the root; a hosted experience has `<root>/<owner>/`.
3. `install_into` adds `PersistenceSchedulePlugin`. Only a window uses `of_game(id)`; each other face uses `PersistenceRoot::isolated()`.
4. `save: Never` keeps the save in memory. Write no migration.

### 9. A neutral player for `project.ron` (L, 6 to 8 commits; needs 4 and 8)

**Do not move `reload` and `content_watch` of `ambition_content` to the engine.** That is 3,000 lines, mostly about Ambition's own families. The engine has its own road since then:
`content::live_reload::EmbeddedPackReloadPlugin` with a `Restater` for each product, `EmbeddedPack`, and `WorldReloadSource`. Mary-O and Sanic use it. The player uses it too.

*9a. Install a whole pack with one call.* `content::install_pack(app, &'static EmbeddedPack, provider: &'static str, scope: RulesScope)`, new file `crates/ambition_platformer2d/src/content/install.rs`. It walks a list of families. A family that the pack <!-- cite-ok: not written yet -->
does not state is skipped. `install_into` calls it for `m.content(..)`, and Mary-O and Sanic replace their hand lists by it.

| Family | Today | Do |
| --- | --- | --- |
| cast, moves, fighter facet, audio, `room_rules`, `particle_looks`, `fighter_brain_ladder`, `prop_sheets`, `platform_looks`, `world_item_art`, `projectile_visuals`, `cutscene_library` | A method of `EmbeddedPack` with its restater | Call it |
| `dialogue_settings`, `cutscene_settings`, `action_delivery_rules`, `breakable_creation_rules`, `actor_creation_rules`, `fracture_materials` | Table `PACK_RULES` and `state_pack_rules` in `game/ambition_content/src/reload.rs` | Move both, with the scope as an argument. These need nothing else. Add `object_behavior_rules`: I found no installer |
| `item_catalog`, `encounter_waves`, `milestones`, `motion_techniques`, `rooflines`, `ignition_looks`, `gate_portals`, `door_locks`, `item_wells`, `held_item_art`, `wielded_item_art`, `worn_gear`, `dialogue_voiceprints` | Rows of the table `PACK_DERIVED_FAMILIES` in the same file, each a `publish_*` with the constant `AMBITION_CONTENT_PROVIDER` | Move the engine's rows and their functions, with a `provider` argument. Ambition's own rows (`ambition_rules`, `gate_network`, `flag_chains`, `npc_lives`, …) stay, and its reload walks both tables |
| `music_cue_catalog`, `quest_book` | `music.rs`, `quest.rs` in `ambition_content` | The same |
| `boss_profiles`, `boss_art_keys`, `boss_sheets`, `boss_encounter` | `boss_catalog_fragment_from` in `bosses/mod.rs` | Move the generic part. Largest piece; its own commit. The seed library and the bands are for an offline tool: skip them |
| `yarn_dialogue` | Schema in `ambition_content_schemas`, plugin `yarn_spinner_plugin` in `dialogue/yarn.rs` | Schema to `ambition_dialog`, plugin to the facade. Without this a project has no conversation |

One commit for each line. *The table is done when* a pack with **only** a cast, a sheet and a world compiles and plays, and Ambition's reload tests (`reload_tests.rs`) pass unchanged.

*9b. The project in the facade.* `crates/ambition_platformer2d/src/project.rs` (features `content_pack`, `ldtk`): `Project::load` with the checks of today's `Project::from_manifest`, and `impl GameModule for Project`. <!-- cite-ok: not written yet -->
The project's folder is the asset source `project://`, so `worlds/cave.ldtk` can name `../assets/cave.png`. Its pack is one leaked `EmbeddedPack::rooted(root, None)`: one project for each process, so the leak is bounded.
A project's watch is the `EmbeddedPackReloadPlugin` watch, the module watch and `WorldReloadSource`. Delete `watch_project`; a change of `project.ron` needs a restart, with one log line that says so.

*9c. The program.* `[[bin]] ambition_player` in `opinions/ambition_standard_game` (feature `player`: `script_modules`, `wasm_modules`, `content_pack`, `ldtk`, `dialogue`, `audio`, `dev`). `main` is `run(Project::load(path)?)`.

*9d. Remove the old road, same commit as 9c.* Delete `game/ambition_app/src/app/project.rs` and `--project`. Move its tests to the new file. `examples/projects/*` go to v2 and drop each path into `game/ambition_content` and the sources
`ambition_rules`, `ambition_text`, `ambition_autoplay`, `gate_network`, `flag_chains`, `npc_lives`, `area_cards`. They state `start.character`, which `ambition_rules` said before. They keep the library `ambition_shared`, because they use its robot sheet. `pulse_forge/host` depends on `StandardGame` in place of
`ambition_app`; `--linked` modules use `add_extension_module` in a `capability`. `project_export`, `inspect_geometry` and `extension_inspect` become flags of the developer tools.

**A loss to repair in 9c.** Under `ambition_app`, an edit of a move or a character reaches the running session. `EmbeddedPackReloadPlugin` keeps such an edit until the session ends. So with the feature `dev`, when a generation waits, the player starts the session again
in the same room: `ShellCommand::QuitToHome`, publish, enter, then the road of `room_jump` (`Departure::leave(Destination::Room)`). The body stands at the room's entry, not where it was. Only in a session with one local player.
**Test:** `Project::load` on `examples/projects/bridge_warden`, 600 ticks headless with no path below `game/ambition_content`; edit a copy of `characters.ron`, and the next session has the new number.

### 10. One command makes a build for a friend (M; needs 4, and 9 for a project)

`python3 scripts/package/package_game.py PATH --target linux|windows|web [--out DIR]`. `PATH` is a folder with `project.ron` or with `Cargo.toml`.

1. **What it reads.** The game answers itself: `<program> --describe-package` prints JSON: `id`, `title`, `icon`, asset roots, the files of each selected library, the pack sources. So there is no second parser and no `[package.metadata]` table to keep in step.
2. **What it builds.** For a `Cargo.toml`: `cargo build --release --no-default-features --features static_content`, so the pack is in the program (`content_pack!` does that today). For a project: `ambition_player` in release.
3. **What it writes.** For a `Cargo.toml`, one file: the program with its assets after it. `write_single_exe` and `verify_bundle` of `package_single_exe.py` do that for any program, and `register_game_source` reads the bundle.
   For a project, a zip: the player, and `project/` beside it with its files and the library's. The player with no argument opens the project beside it. One file is not worth it here: `Project::load` reads real files. For the web, a folder and a zip, from the parts of `build_for_web.sh` and `web_bundle.py`.
4. **Only used files.** The game's own `assets/`, and from a library only what its catalog names for the roles in use. If that query is not ready, take the whole `ambition_starter`: it is small.
5. **It proves itself** as `package_outlander.py` does: run it from an empty folder and refuse an asset opened outside. Use `strace` when it exists, else print that this check did not run.
6. `package_outlander.py` and `package_project.py` go away in this step. `package_single_exe.py` stays for Ambition and imports the shared parts from `scripts/package/game_bundle.py`. <!-- cite-ok: not written yet -->

Order: Linux, then Windows (the cross build exists for `ambition_app` and nobody has run its output on Windows), then web. macOS: say "not supported" and stop.
**Asset root.** `AssetSource::at("game", concat!(env!("CARGO_MANIFEST_DIR"), "/assets"))` is an absolute path of the build machine. With a bundle it must not be read: `ExeBundle::of_running_exe()` wins. Then delete `outlander_asset_root()`.
**Test:** `scripts/tests/`: a bundle of three small files and a fake program reads back. **Done when** the Linux file of `examples/projects/bridge_warden` and of `external_consumer` pass point 5. Report the Windows file as "built, not run" until somebody has run it.

### 11. The starter and one page (M; needs 1 to 9 and painted tiles)

Written before its needs, the page would teach workarounds.

1. `examples/starter/`: `project.ron`, `content/{pack,characters,sheets,sounds,hud}.ron`, `worlds/cave.ldtk`, `scripts/coin.rhai`, `assets/`, `README.md`. Two rooms, a door, a coin, an enemy, a switch and a lift. No Rust.
2. `examples/starter_rust/`: the same files, a `Cargo.toml` (own `[workspace]`, the `bevy_ggrs` patch) and 30 lines of Rust with one own rule. Its pictures come from `ambition_starter`; no binary is in Git.
3. `docs/sdk/make-a-small-game.md`, at most 200 lines, in this order: run it; change a number; draw a room; add a character from a PNG; add a sound; write a script; change the look; replace a part; build it for a friend. Each part links the page that owns the subject. <!-- cite-ok: not written yet -->
   Its first line says that it is for us and that the interface still changes.
4. `docs/sdk/README.md`: replace `Standing a game up`, and delete the false line that a module with no asset source still finds the engine's assets (`library_source.rs` has no fallback). The same line is in the rustdoc of `app.rs`.

**Test:** `Project::load("examples/starter")` runs 600 ticks headless and takes the coin. This is the one test that keeps the guide true.
**Done when** an agent that has read only the page adds a third room and an enemy, and reports each place where it had to open `crates/`. Fix those places; do not write them down as steps.

## Traps

- **Several games in one process.** `GameDefaults`, `PrimarySaveOwner` and the host parts are for the **first** experience. Everything else that a game states has its provider id or its scope. Do not add a resource that a second game would overwrite.
- **Order.** `install_into` does: declare, admit packs, sources, foundation, cast and audio, engine group, host, shell and capabilities, assets, presentation. Controls and defaults go in before the engine group. Engine parts go in **after** the capabilities.
- **`AssetPlugin` seals its sources.** The bundle, `game://`, `project://` and the library go in before the foundation.
- **Two peers.** The room record is in the session's fingerprint, and with it the default `parallax_theme`: two peers need the same defaults, so the same build. Only `ambition_content` puts the fingerprint of its pack there (`SelectedContentIdentity`), and that resource is one for the App.
  `install_pack` writes it for the first experience only. Then peers with other packs are refused, as in Ambition.
- **Loop of crates.** `ambition_dev_ui` and `ambition_standard_game` depend on the facade. The facade and the crates below must not name them.
- **The policy test.** New crates go into the allowlists of `tests/ambition_workspace_policy/policies/` and the lists in `scripts/checks/check_absence_contracts.py` in the same commit. Add no new policy.

## Left out

| What | Why |
| --- | --- |
| A version, a tag, an announcement (G8) | Jon: not before it is usable |
| Several local players in the description | `RouteSeating` exists in Rust. Wait for a game that asks |
| macOS and Android from the package command | No machine to try macOS; `build_for_android.sh` is for our app |
| An editor for `project.ron` | The file is 6 lines |

**Order.** 9, then 10, then 11. Step 10 can package a game with a `Cargo.toml` before step 9.

## Decided (Jon, 2026-12-27)

- **Saves** do not matter until he says so. Step 3 is on hold, and no old save must be kept.
- **Music:** a new game gets one very, very simple tune (`standard.tune.ron`). The music generator does not have to go with the engine.
