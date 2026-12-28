# The way in for another game

**State:** design, not started (2026-12-27). Read from the code; nothing was built or run.
**Asked by:** Jon, 2026-12-27: "make it easy to author a game … that's distinct from exactly what I'm doing. We should offer defaults, like nice looking defaults".
**Scope:** the front door with sound, save, doors and a HUD; plain sheets and sounds; a neutral player for `project.ron`; developer tools for each game; one package command; a starter and its guide.
**Owner of the problem:** [G1](architecture-review-2026-12-27.md#g1--the-front-door-has-sound-save-doors-and-a-hud), [G3](architecture-review-2026-12-27.md#g3--plain-art-and-sound-files), [G4](architecture-review-2026-12-27.md#g4--a-player-that-is-not-ambition), [G5](architecture-review-2026-12-27.md#g5--one-command-makes-a-build-for-a-friend), [G6](architecture-review-2026-12-27.md#g6--a-starter-project-and-one-page-that-teaches-it), [G7](architecture-review-2026-12-27.md#g7--the-tools-to-see-a-game-belong-to-each-game).

Other pages own parts of the picture. Use their names; do not build a second form.

| Subject | Page |
| --- | --- |
| Value, row, script, part; who wins; `Part`, `PartSet`, `module.replace`, `module.without`; `game_look`; `engine.` rows | [defaults and overrides](defaults-and-overrides.md) |
| `ui_theme`, `hud`, `panels`, `looks` | [panels and looks](declared-panels-and-looks.md) |
| Lives, game over rule, a game's own table | [game rules in scripts](game-rules-in-scripts.md) |
| Painted LDtk tiles, the starter map | [painted tiles](painted-tiles.md) |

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

`run(game: impl GameModule)` is `standard(game).run()`. `standard(game)` is `PlatformerApp::for_game().mount(StandardGame).mount(game)` plus the developer flags of step 8.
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

New file `crates/ambition_platformer2d/src/game.rs`. `#[serde(default, deny_unknown_fields)]`, except `id`, which is required. In a file, a path is relative to the file.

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
| `save` | `Keep` | Step 3, on hold: the field comes with it. `Never` keeps the save in memory only; settings are still written |
| `default_music` | `true` | Step 2. `false`: a game with no music of its own is silent |
| `opens_on` | `Title` | `StartAt`. `Room` goes straight into play |
| `without` | `[]` | Each is a `Part`; the same as `module.without(part)` |
| `profile` | all capabilities | Name of an `EngineProfile` (`level-platformer`, …). Unknown: refused with the names |

**Not here, on purpose:** HUD, UI theme, looks, sounds, controls, words. They are rows of the pack, so a reload can change them and each hosted game can have its own.
`PlatformerExperienceAuthoring` stays the one lowering target: `experience_installer` in `app.rs` calls its `with_*` methods from the description.

**The trait.** `GameModule::define` is all that an author must write. `manifest()` gets a default body (the type's name, no source). `PlatformerApp::mount` turns `assets` into `AssetSource::at("game", ..)`.
`ModuleDraft::game(GameDescription)` fills the private `ExperienceDraft`: id, both routes, label, start. `deny_unknown_fields` gives the author the wrong word and its line.

**Builder words that stay on `ModuleDraft`:** `characters`, `no_characters`, `no_audio`, `content_pack` (renamed `content`), `capability`, `domain`, `content_domain`, and
`experience` + `launcher_route` + `gameplay_route` + `room` for a module whose capability registers its own route (the case that `GhostRoute` in the tests covers).
**Words that go:** `playable(..)`. `game` + `rooms` replace it in the three fixtures (`minimal_game`, `headless_profile`, `external_consumer`), in the same commit.
**New words:** `game`, `rooms`, `links`, `world`, `controls`, `no_controls`, `sounds`, `sheet`, `defaults`.

## The defaults, and how a game replaces each

`GameDefaults` (new, in `game.rs`) is what a starting point states with `m.defaults(..)`. The facade's own value is empty. A second module that states defaults is refused.

```rust
pub struct GameDefaults {
    pub controls: Option<BindingDefaults>,
    pub sounds: Option<SfxRegistry>,        // rows for ids that the game does not state
    pub room_theme: Option<String>,         // for a room that names no `visual_theme`
    pub character_sheet: Option<String>,    // for a catalog row with no `manifest`
    pub fonts: Option<UiThemeFont>,         // for a `ui_theme` that leaves `font` out; the type is that page's
    pub plugins: Vec<DefaultPlugin>,        // pause pages: Box<dyn FnOnce(&mut App) + Send + Sync>
}
```

| What | Default, and where it comes from | A value or row | Rust |
| --- | --- | --- | --- |
| Keys, pad, touch | `ambition_input_opinions::defaults()` | the game's `GameControls`; the player's remap wins | `m.controls(..)` |
| Sounds | `opinions/ambition_standard_game/data/sounds.ron`: about 25 waveform rows (12 cues, `ui.menu.*`, coin, door). **Text, so no binary** | `sfx_registry` | `m.sounds(..)`, `no_audio()` |
| Music | `standard.tune`: one very simple loop, two voices, 23 s. **A text file of notes**, so no recording and no generator goes with the engine | `music_registry` replaces it whole; `default_music: false` for silence | `m.music(..)`, `no_audio()` |
| Font | Inter and JetBrains Mono (open licence), fetched by `scripts/regen/grab_font_assets.py`. Absent: Bevy's own font | `ui_theme.font` | – |
| Colours of menus, dialogue, HUD | the theme `engine.night` | `ui_theme` | – |
| Backdrop and ground | new room theme `starter`: soft hills, earth and grass (step 6) | level field `visual_theme`; `"none"` for flat shapes | `Part::Terrain`, `Part::Backdrop` |
| Hero | new renderer target `starter_hero`, a plain figure with 12 rows (step 6) | `manifest` or `sprite_grids` | – |
| HUD | `engine.hud.basic`: hearts, and coins when there are some | `hud` | `Part::Hud` |
| Title and launcher | today's title of `ambition_app`: the drifting backdrop of the start room, the game's title, Play / Settings / Exit | `title_look` row | `Part::Title`, `Part::Launcher` |
| Pause | `ShellPauseMenuPlugin` with the video and rebind pages | more pages with `ShellPausePages::register`; a panel | `Part::Pause` |
| Loading, room change | `LoadExperienceSpec::basic`; fade to black | `loading` words; `game_look.transition` | `Part::Loading`, `Part::Transition` |
| Dialogue box, cutscene text | `DefaultDialogUiPlugin`, `sync_cutscene_ui` | `ui_theme` | `Part::Dialogue` |
| Game over | the panel `engine.game_over` (Try again, Quit to title). A rule opens it: `panel.open engine.game_over`. With no such rule a death returns the body to its room, as now | a panel row of the game | `Part::Panels` |

### How the shell surfaces are chosen today, and the change

| Surface | Today | Change |
| --- | --- | --- |
| Launcher, pause | Cargo feature `basic_presentation`: `MinimalShellPlugins` adds `BasicShellPresentationPlugin` and `ShellPauseMenuPlugin` for the whole build | The feature only links the code. `MinimalShellPlugins` asks `engine_draws(Part::..)` |
| Title | A provider that registers its own experience on the launcher route wins over `ShellExperienceId::basic_launcher()` in `ShellComposition::install`. Smash uses it | Keep this seam. `replace(Part::Title, P)`: the host does not register the basic launcher, and `P` registers the route |
| Good title look | `game/ambition_app/src/app/title_screen.rs` only | Moves to the facade, step 5 |
| Dialogue | `claim_dialog_presentation` panics on a second owner | Becomes the `Part::Dialogue` case |

**Host parts and room parts.** `Title`, `Launcher`, `Pause` and `Loading` belong to the **host**: one owner for the process. `Hud`, `Dialogue`, `Transition` and the world's parts belong to the room of a view.
So a game that Ambition hosts can replace its HUD, but not Ambition's pause menu. It adds a page to that menu. `replace` of a host part by a module that is not the first is a refusal that says this.

## Steps

Each step is one commit, unless it says more. Steps 1 to 4 are useful alone.

### 1. A windowed game that you can play (S)

**Found while reading:** `spawn_primary_input_participant` (`crates/ambition_platformer2d_runtime/src/input.rs`) uses `BindingDefaults` or an empty scheme. Only our own apps insert it. So a game on
`PlatformerApp` has **no key and no pad button**. Not run, but `BindingRecipe::resolve` with no scheme gives an empty map. No test sees it, because the tests write the control frame.

1. Fix the wrong attribute in `app.rs`: `#[cfg(feature = "rollback")]` and the comment of `rollback(..)` stand on `profile(..)`. So `profile` is absent without rollback. Move them down.
2. New crate `opinions/ambition_standard_game` (workspace member; add it to the policies that list crates): `pub struct StandardGame` (a `GameModule` with no experience), `standard(game)`, `run(game)`.
3. `GameDefaults` with `controls` and `plugins`; `ModuleDraft::{defaults, controls, no_controls}`. `install_into` inserts the bindings before the engine group.
4. A `Display::Window` face with no answer is a declaration problem: `no controls: mount StandardGame, or say controls(..) or no_controls()`. Headless and `NoGpu` do not ask.
5. `install_into` allows a module with no experience if another module has one. Check `draft.experiences.first()`: the primary is the first **experience**, not the first module.
6. **The Exit row does nothing outside Ambition:** only `game/ambition_app/src/app/shell_host.rs` turns `ShellEvent::ExitRequested` into `AppExit`. Move that system to `PlatformerHostPlugins`.
7. `DebugVizPlugin::default()` in a windowed build with `debug_assertions`. `VsyncPlugin` (not on web) and the two pause pages from `opinions/ambition_menu_opinions` in `StandardGame`.

**Test** in `fixtures/external_consumer/tests/gameplay.rs`: a `without_gpu` app with `StandardGame`, press the right arrow in `ButtonInput<KeyCode>`, the body moves.
**Done when** `outlander_visible` can be played with keys and left with Exit.

### 2. Sound (M)

1. `Platformer2dAudioPlugin` gets the start of the library: `Platformer2dAudioPlugin::for_provider(id)` runs, at `Startup` in `PresentationSetupSet`, what `setup_mary_o_audio_library` does. Delete the three
   copies: Mary-O's app, Sanic's app and `install_audio_library` in `game/ambition_app/src/app/scene_setup.rs`. The last one resolves paths through `Platformer2dAssetCatalog`: keep that for all.
2. `install_into` adds the plugin for each windowed face with the feature `audio`. `Offscreen` and `NoGpu` get `AudioOutputMode::Recording`.
3. `m.sounds(SfxRegistry)`, `m.music(MusicRegistry)`. A pack that states them is used without a call. One function builds the fragment:
   `game_audio(provider, music, sfx, defaults) -> AudioCatalogFragment`. It adds each default row whose id the game does not state and does not list in `silent`.
   `EmbeddedPack::audio` **and** `EmbeddedPackReloadPlugin::audio` call it; else the first reload of a sound file takes the default sounds away.
4. **The default tune**, a commit of its own (S). Jon, 2026-12-27: a new game gets very, very simple music, and the music generator does not have to go with it.
   So the tune is text that the engine plays, as a waveform row of a sound effect is.
   - New `crates/ambition_audio/src/tune.rs`: `Tune { bpm, beats_per_bar, voices: Vec<TuneVoice { wave: WaveformSpec, volume, notes: String }> }`, `Tune::render(sample_rate) -> KiraAudioSource`, and `TuneLoader`, a Bevy
     `AssetLoader` for `*.tune.ron` that gives a `KiraAudioSource`. **A track stays a path.** `AudioLibrary`, `music_preparation`, the asset catalog and the content check all read `resolved_asset_path()`, so none of them changes.
   - **Notes:** `C4` is one beat, `C4:2` is two, `-` is a rest, `F#3` and `Bb3` are the black keys, and `|` ends a bar. A bar with the wrong number of beats or an unknown note is refused with the voice and the bar.
   - **Render** at 22,050 Hz. Take the oscillators out of `audio_source_from_sfx_spec` into one function that both use. Each note has 0.02 s of attack and falls to nothing over 1.5 times its length. The length of the buffer is exactly `bars * beats * 60 / bpm`,
     and a tail that goes past the end is added at the start, so the loop has no gap and no click.
   - The file is in the program: `embedded_asset!` in `opinions/ambition_standard_game`, and the track is `(id: "standard.tune", display_name: "Standard tune", asset_path: "embedded://ambition_standard_game/standard.tune.ron")`.
     Not run: check that our asset setup keeps Bevy's `embedded` source. If it does not, put the file in the library of step 6.
   - It is the `default_track` of a `MusicRegistry` that `game_audio` uses only when the game states no music and `default_music` is true. Never mix it with a game's own tracks. (The field `default_music` comes with step 4.)

   ```ron
   // opinions/ambition_standard_game/data/standard.tune.ron. The notes are a first guess: tune by ear. Keep it plain and quiet.
   ( bpm: 84.0, beats_per_bar: 4, voices: [
       ( wave: Triangle, volume: 0.22, notes: "C3:4 | A2:4 | F2:4 | G2:4 | C3:4 | A2:4 | F2:2 G2:2 | C3:4" ),
       ( wave: Sine, volume: 0.16, notes: "E4 G4 C5:2 | A4:3 G4 | F4 A4 G4:2 | D4:3 - | E4 G4 C5:2 | D5 C5 A4:2 | A4 F4 G4 D4 | C4:3 -" ),
   ] )
   ```

   An author can write a `.tune.ron` for their own game too: it is the first music that needs no tool.
   *Rejected:* a rendered file in the starter library. It is a binary to build and to fetch, for 23 seconds of simple notes.
5. The refusal for an experience with neither (`AuthoredCatalogFragments::validate`) names the words: `mount StandardGame, state sounds, or say no_audio()`. Raise it at declaration, not at activation.

**Trap.** `MusicRegistry::validate` refuses an empty list, so "no music" is `None`, never an empty registry.
**Test** in `fixtures/minimal_game/tests/boots.rs`: with `StandardGame`, a jump gives a `SfxPlaybackRecord` with `SfxSourceKind::Procedural`; with a game row for `Jump`, the game's own. In `tune.rs`: a tune of two bars has the exact number of frames, and a short bar is refused by its number.

### 3. Save and settings (M): on hold

**Do not build this now (Jon, 2026-12-27): saves do not matter until he says that they do.** Nothing waits for it. Where another step says that it needs "1 to 9", this one is not counted.
Until then a game of another author writes no save and no settings, as today. The design stays here for that day.

Today `PersistenceRoot::default()` is the shared data folder, the settings file is `ambition/settings.ron` below it, and a save is `<root>/<experience>/sandbox_save.ron`.

1. The root is the game's own folder: `PersistenceRoot::of_game(id)`, with the id of the first experience, = `data_dir_root().join(id)`. Delete `Default`, so each host must choose; the compiler lists the callers. `ambition_app` says `of_game("ambition")`.
2. `SETTINGS_FILE` becomes `settings.ron`.
3. `save_path_for(root, owner, primary)`: the save of the primary experience is in the root; a hosted experience has `<root>/<owner>/`. New resource `PrimarySaveOwner(String)` from the first experience; it replaces `SANDBOX_SAVE_OWNER`.
4. `install_into` adds `PersistenceSchedulePlugin`. A `Display::Window` face uses `of_game(id)`; every other face uses `PersistenceRoot::isolated()`. An app that already has a root keeps it.
5. `save: Never` uses the owner that keeps its save in memory (`save_path_for` gives `None`).

**What this moves.** Ambition's two files stay where they are: `ambition/settings.ron`, `ambition/sandbox_save.ron`. On the web the keys are the same text. The saves of Sanic and Mary-O **inside** Ambition, and the settings of the
stand-alone demos, start new once. Write no migration: no save of any game must be kept.
**Test** in `fixtures/external_consumer/tests/gameplay.rs`: take 3 coins, save, build the app again on the same `PersistenceRoot::at(tmp)`, the wallet has 3. (`persist_inventory_to_save` in `ambition_platformer2d_items` writes the wallet, and `DurableSaveHorizonPlugin` installs it for each composition. I did not run it outside Ambition.)

### 4. The description, doors, HUD, first items (L; needs 1)

1. `GameDescription`, `ModuleDraft::game`, the default `manifest()`. `playable` goes. `experience_installer` reads the description. The field `save` comes with step 3, `without` and `opens_on` with step 5, `schema`, `modules` and `implementations` with step 9: no field exists before something reads it.
2. Build the `RoomSet` in the **declaration** pass with `RoomSet::try_from_parts(start, rooms, links)`. Today `experience_installer` logs the error and installs nothing. Each problem is one line: an unknown start room with the
   list of rooms; each `UnresolvedLink`, which has a good `Display`. Keep the set in the draft and hand it to the installer.
3. `RoomLink::both_ways((room, zone), (room, zone))` and `one_way`, in `room_graph.rs`.
4. `m.world(PackText)` and `description.worlds`: read with `LdtkProject`, convert with `to_room_set_with_entry`. Doors between LDtk rooms come from their loading zones, as now. A game has code rooms or worlds, not both.
5. `m.hud(HudDeclaration)` calls `with_hud`; the drawer (`DeclaredHudPlugin`) is there already. The default is `engine.hud.basic`, step 6 of [`hud`](declared-panels-and-looks.md#b-hud). If that is not built yet, declare two slots here, health and
   coins, in `StandardGame`, filled by one system from `PlayerHudFacts`; the `hud` work deletes them. Leave the `HP / MP / $` HUD of `ambition_app` alone: it is Ambition's look.
6. `PlatformerPresentationPlugin` installs the dialogue box (feature `dialogue`) and the cutscene text (`sync_cutscene_ui`, `fit_to_reading_rect::<CutsceneOverlayRoot>`). Delete the copies in the demo apps and in `ambition_app`. The room loading cover is there
   already: `PlatformerAssetsPlugin` adds it.
   Before [Part](defaults-and-overrides.md) exists, a game's own box still wins: install the default only if `DialogPresentationOwner` is absent, after the modules.
7. `start.items` through `with_initial_inventory`; the loading text is `title`, not `Prepare {id}`.

**Test:** extend the refusal tests at the end of `app.rs` with an unknown start room and a bad link; in the consumer, walk through the door and back.
**Done when** `fixtures/external_consumer` has two linked rooms and a health bar, with no line that names a routes constant.

### 5. The title and pause of a game that is not Ambition (M; needs `Part`)

Do the first commits of `Part` (`Hud`, `Pause`, `Title`) from [defaults and overrides](defaults-and-overrides.md#2-parts-that-can-be-left-out-or-replaced) first, or in this step.

1. Move `title_screen.rs` to `crates/ambition_platformer2d/src/title_screen.rs` (features `basic_shell_presentation` + `ambition_render`). `TitleLook` becomes an engine schema `title_look` with `Default` = the numbers of today's
   `title_look.ron`. Take `engine_card_s` out: it is Ambition's run-in and stays in the app.
2. One experience in the host: heading = `title`, tab `Play` in place of `Games`, footer `Enter plays`. Several: as now (`ShellLauncherPresentation`).
3. The backdrop is the theme of the start room, unless `launcher_look` says another. No art or no parallax budget: the window over the theme's flat colour.
4. `opens_on`: a `Display::Window` face opens on the title; every other face opens in the room, so no test changes. `start_at_launcher()` still asks for the title.
5. `ambition_app` uses the moved plugin with its own row.
6. After [panels](declared-panels-and-looks.md#c-panels), a commit of its own: the panel `engine.game_over` and the two story commands that its rows run, which do not exist: `game.again` and `game.quit`. Each waits for its tick to be confirmed, then sends the shell
   `GoTo(the session's route)` or `QuitToHome`. The new session reads the save, so "again" means "from the last save"; with no save the game starts new. From a guest, `game.quit` leaves the guest's own session and `game.again` is refused. Confidence 60% in `GoTo` for the running route: read `router.rs` first.

**Test** in `fixtures/minimal_game/tests/boots.rs`: with `start_at_launcher()` the app opens on the title, confirm starts the room, pause then quit returns to the title. One more: a module that replaces `Part::Title` draws, and the basic one does not.

### 6. Neutral art (M; needs 1)

1. A second content library: `opinions/ambition_standard_game/library/` with `library.json`, id `ambition_starter`, in the form of `game/ambition_content_library`. It holds the fonts, the theme `starter`, `starter_hero`, a coin, a door, a chest, a switch and the
   tileset of [painted tiles](painted-tiles.md), and its own `data/room_themes.json`. `--library` and `AMBITION_CONTENT_LIBRARY` choose the library for the regen scripts. `generate_background_assets.py` has the shared library's path as its default: read the variable there.
   The theme: one `Skin("starter", ..)` row in `terrain/skins.py` with the materials of `forest` and colours of its own, and four backdrop layers.
   **Trap: names.** A game can import `ambition_shared` too, and two libraries must not hold one theme, recipe or role id. So do not reuse `forest` or the ids `font.*`. The fonts are named by path in `GameDefaults::fonts` (`content://ambition_starter/fonts/…`). That field waits for fonts in [`ui_theme`](declared-panels-and-looks.md#a-ui_theme) (its step 4); until then a game has Bevy's own font.
2. New target `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/starter_hero.py`: a plain figure, rows `idle walk run jump fall land_recovery slash hit death crouch ledge_grab wall_grab`. No face or colour of one of our characters.
3. `StandardGame` selects the library in the App (`content::libraries::import`). Its names are `content://ambition_starter/…`.
4. `room_theme` and `character_sheet` of `GameDefaults` are applied in the installer: `metadata.visual_theme` when absent, and `manifest` when empty (make it `#[serde(default)]` in `character_catalog/entry.rs`).

**Why a second library:** the package of a one-room game is 5.7 GB today, because it carries `ambition_shared`. This one should be under 40 MB (a guess).
**Missing art** is not an error: with no producer run, the game shows flat blocks and the placeholder body, and logs one line with the command that makes the art.
**Test:** none for pictures. Look at one capture of the starter room and put it in the commit's report.

### 7. Sheets and sounds from plain files (M; needs 2)

1. `GridSheet` (serde) in `crates/ambition_sprite_sheet/src/grid.rs`, with `to_record(&self, name) -> Result<SheetRecord, String>`: `row_index = line`, `rects` from the cell, `duration_secs = 1 / fps` and `duration_ms` from it,
   feet at the middle of the bottom edge, `body_metrics: None`. Optional: `feet: (x, y)`, `faces_left`, `smooth: true`.
2. Schema `sprite_grids` in `ambition_sprite_sheet::content_schema`, listed in `ambition_engine_schemas`. Install: `AuthoredSheets` gets `insert_record`, and `SpriteContent::set_registered`, as `register_character_sheet_ron` does. Reload: a `Restater`
   on `sprite_grids`, prepared with the cast. A catalog row names the sheet by its key, `manifest: "hero"`.
3. **Pixel art is blurred today:** the App uses `ImagePlugin::default()`, which is linear. Load a grid image with a nearest sampler (`load_builder().with_settings(..)`, as `fire_shader.rs` in Mary-O does), unless `smooth`.
   Trap: Bevy keeps the settings of the **first** load of a path, so all roads to this image must use one helper, `load_grid_image`.
4. Aseprite JSON, array form (`frames`, `meta.frameTags`): each tag is a row, each frame has its own duration, so `SheetRow` needs the mean until it has a list. State that in the field's comment.
5. A row name that no animation uses is a **warning** in the content check, with the nearest names. With [clips by name](defaults-and-overrides.md#3-clips-by-name), a row is also a clip, so the text says "only a move or a script can play it".
6. `SfxSpec`: `waveform: Option<WaveformSpec>`, the numbers `#[serde(default)]`, new `sample: Option<String>`. `SfxSpec::source() -> Result<SfxSource, String>` with `SfxSource::{Wave, Sample}`: exactly one.
   `ProviderSfxHandleCache::handle_for` gives `asset_server.load("game://" + path)` with the new `SfxSourceKind::Sample`; its fingerprint is the path and the volume. `volume` is then a gain, 1.0 by default.
   Load all samples of a provider when it becomes active and keep the handles, else the first jump is silent. The decoder has WAV and OGG already.
7. Delete `from_renderer_output` (`crates/ambition_sfx/src/lib.rs`): it has no caller.

**Test:** in `ambition_sprite_sheet`, a grid of 2 rows gives the right rectangles and times. In `external_consumer`, whose `build.rs` already writes a PNG: write a short WAV there too, state both files, and check the drawn frame and the record of the played sample.
Then delete `OUTLANDER_SHEET_RON` and its call.

### 8. The developer tools belong to each game (M; needs 4)

The tools in `game/ambition_app/src/dev/` (about 9,400 lines) use the facade. One line names our content (the `RoomLookDepth` inspector in `mod.rs`: `ambition_content` adds it itself after the move), and one test builds `ambition_app`. So they move without a rewrite.

1. New crate `crates/ambition_dev_ui`, **above** the facade (it depends on `ambition_platformer2d` with `dev_tools`). Move `dev/` into it with `git mv`, and `DevToolsPlugin` with it. `ambition_app` keeps only what names its own menu.
2. In a second commit move the map reload: all of `app/dev_runtime.rs` (1,100 lines; it names only the facade and `rollback_observatory`), with its registration in `app/plugins.rs`. It reads `WorldReloadSources`, which any provider can state (`declare_world_reload_source`). The installer of step 4 states it for `worlds`.
3. `ambition_standard_game` has the feature `dev`: it adds the plugin in place of `DebugVizPlugin`. A game has `default = ["dev"]`, `dev = ["ambition_standard_game/dev"]`; a package builds with no default features. Keys as now: F1 overlay, F2 slow, F3 and F4 inspectors, F6 rate, F11 map reload.
4. `standard(game)` reads flags, so each game's own program has the tools: `--room ID`, `--as CHARACTER`, `--headless-ticks N`, `--capture OUT.png [--ticks N] [--size WxH]`, `--geometry ROOM`, `--describe` (what `extension_inspect` prints).
   `--capture` uses the public `capture` module. `capture_scene` (4,900 lines, about our own content) stays a tool of Ambition.
5. Without `dev`, `PlatformerHostPlugins` does not install `DeveloperHotkeyPlugin`: today its keys are bound in each host and most do nothing in an external game.

**Test:** the consumer with the feature `dev`: F1 through the key sets `DeveloperRuntimeState::debug`; `--geometry` prints the two rooms.

### 9. A neutral player for `project.ron` (L, 6 to 8 commits; needs 4 and 8)

**This differs from the review.** It says: move `reload` and `content_watch` of `ambition_content` to the engine. Do not. That is 3,000 lines, mostly about Ambition's own families. The engine has its own road since then:
`content::live_reload::EmbeddedPackReloadPlugin` with a `Restater` for each product, `EmbeddedPack`, and `WorldReloadSource`. Mary-O and Sanic use it. The player uses it too.

*9a. Install a whole pack with one call.* `content::install_pack(app, &'static EmbeddedPack, provider: &'static str, scope: RulesScope)`, new file `crates/ambition_platformer2d/src/content/install.rs`. It walks a list of families. A family that the pack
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

*9b. The project in the facade.* `crates/ambition_platformer2d/src/project.rs` (features `content_pack`, `ldtk`): `Project::load` with the checks of today's `Project::from_manifest`, and `impl GameModule for Project`.
The project's folder is the asset source `project://`, so `worlds/cave.ldtk` can name `../assets/cave.png`. Its pack is one leaked `EmbeddedPack::rooted(root, None)`: one project for each process, so the leak is bounded.
A project's watch is the `EmbeddedPackReloadPlugin` watch, the module watch and `WorldReloadSource`. Delete `watch_project`; a change of `project.ron` needs a restart, with one log line that says so.

*9c. The program.* `[[bin]] ambition_player` in `opinions/ambition_standard_game` (feature `player`: `script_modules`, `wasm_modules`, `content_pack`, `ldtk`, `dialogue`, `audio`, `dev`). `main` is `run(Project::load(path)?)`.

*9d. Remove the old road, same commit as 9c.* Delete `game/ambition_app/src/app/project.rs` and `--project`. Move its tests to the new file. `examples/projects/*` go to v2 and drop each path into `game/ambition_content` and the sources
`ambition_rules`, `ambition_text`, `ambition_autoplay`, `gate_network`, `flag_chains`, `npc_lives`, `area_cards`. They state `start.character`, which `ambition_rules` said before. They keep the library `ambition_shared`, because they use its robot sheet. `pulse_forge/host` depends on `StandardGame` in place of
`ambition_app`; `--linked` modules use `add_extension_module` in a `capability`. `project_export`, `inspect_geometry` and `extension_inspect` become flags of step 8.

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
6. `package_outlander.py` and `package_project.py` go away in this step. `package_single_exe.py` stays for Ambition and imports the shared parts from `scripts/package/game_bundle.py`.

Order: Linux, then Windows (the cross build exists for `ambition_app` and nobody has run its output on Windows), then web. macOS: say "not supported" and stop.
**Asset root.** `AssetSource::at("game", concat!(env!("CARGO_MANIFEST_DIR"), "/assets"))` is an absolute path of the build machine. With a bundle it must not be read: `ExeBundle::of_running_exe()` wins. Then delete `outlander_asset_root()`.
**Test:** `scripts/tests/`: a bundle of three small files and a fake program reads back. **Done when** the Linux file of `examples/projects/bridge_warden` and of `external_consumer` pass point 5. Report the Windows file as "built, not run" until somebody has run it.

### 11. The starter and one page (M; needs 1 to 9 and painted tiles)

Written before its needs, the page would teach workarounds.

1. `examples/starter/`: `project.ron`, `content/{pack,characters,sheets,sounds,hud}.ron`, `worlds/cave.ldtk`, `scripts/coin.rhai`, `assets/`, `README.md`. Two rooms, a door, a coin, an enemy, a switch and a lift. No Rust.
2. `examples/starter_rust/`: the same files, a `Cargo.toml` (own `[workspace]`, the `bevy_ggrs` patch) and 30 lines of Rust with one own rule. Its pictures come from `ambition_starter`; no binary is in Git.
3. `docs/sdk/make-a-small-game.md`, at most 200 lines, in this order: run it; change a number; draw a room; add a character from a PNG; add a sound; write a script; change the look; replace a part; build it for a friend. Each part links the page that owns the subject.
   Its first line says that it is for us and that the interface still changes.
4. `docs/sdk/README.md`: replace `Standing a game up`, and delete the false line that a module with no asset source still finds the engine's assets (`library_source.rs` has no fallback). The same line is in the rustdoc of `app.rs`.

**Test:** `Project::load("examples/starter")` runs 600 ticks headless and takes the coin. This is the one test that keeps the guide true.
**Done when** an agent that has read only the page adds a third room and an enemy, and reports each place where it had to open `crates/`. Fix those places; do not write them down as steps.

## Traps

- **Several games in one process.** `GameDefaults`, `PrimarySaveOwner` and the host parts are for the **first** experience. Everything else that a game states has its provider id or its scope. Do not add a resource that a second game would overwrite.
- **Order.** `install_into` does: declare, admit packs, sources, foundation, cast and audio, engine group, host, shell and capabilities, assets, presentation. Controls and defaults go in before the engine group. Engine parts go in **after** the capabilities.
- **`AssetPlugin` seals its sources.** The bundle, `game://`, `project://` and the library go in before the foundation.
- **Two peers.** The room record is in the session's fingerprint, and with it the default `visual_theme`: two peers need the same defaults, so the same build. Only `ambition_content` puts the fingerprint of its pack there (`SelectedContentIdentity`), and that resource is one for the App.
  `install_pack` writes it for the first experience only. Then peers with other packs are refused, as in Ambition.
- **Loop of crates.** `ambition_dev_ui` and `ambition_standard_game` depend on the facade. The facade and the crates below must not name them.
- **The policy test.** New crates go into the allowlists of `tests/ambition_workspace_policy/policies/` and the lists in `scripts/checks/check_absence_contracts.py` in the same commit. Add no new policy.

## Left out

| What | Why |
| --- | --- |
| A version, a tag, an announcement (G8) | Jon: not before it is usable |
| `hud`, `ui_theme`, panels, `Part`, lives, templates | Owned by the pages named above |
| Mary-O on the front door | Item C3 of the review; do it after step 5. It is the real test of this design |
| Several local players in the description | `RouteSeating` exists in Rust. Wait for a game that asks |
| macOS and Android from the package command | No machine to try macOS; `build_for_android.sh` is for our app |
| An editor for `project.ron` | The file is 6 lines |

**Order.** The numbers are the order for one agent. For several: 2 after 1. 3 is on hold. 4 opens 5, 8, 9 and 10. 6 and 7 fit anywhere after 2. 11 is last.

## Decided (Jon, 2026-12-27)

- **Saves** do not matter until he says so. Step 3 is on hold, and no old save must be kept.
- **Music:** a new game gets one very, very simple tune (step 2). The music generator does not have to go with the engine.
