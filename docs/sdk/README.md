# Ambition SDK

**Building a game on this engine? Start here — and you should not need to open
anything under `crates/` for ordinary game authoring or host composition.**

Real Ambition and secondary-game consumers should expose missing public
affordances through semantic APIs instead of depending on internal crate
topology. Current API evolution is owned by
[`../planning/engine/public-sdk-1.0.md`](../planning/engine/public-sdk-1.0.md) and
[`../concepts/api-growth.md`](../concepts/api-growth.md).

## Status: usable public surface, still pre-1.0

| Area | Status |
|---|---|
| Host composition — visible and headless | **IMPLEMENTED** — `ambition_platformer2d::app` |
| Declaring content — characters, rooms, packs | **IMPLEMENTED** — `ModuleDraft` and provider composition |
| Multi-experience composition and host policy | **IMPLEMENTED** — multiple experiences and launcher/gameplay routes |
| Rollback — sessions, participants, consumer-owned state | **IMPLEMENTED**, with ownership/composition cleanup still planned |
| Capability-selective dependency closure | **PARTIAL** — see the current Engine 1.0 composition plan |
| Runtime content revision / broader hot reload | **INCREMENTAL** — grow from real authoring customers |

The reusable simulation harness and capability-demo host tests are also SDK
customers. They are constrained to semantic facade modules (`actor`, `engine`,
`participant`, `session`, `sim`, `world`, and installed capability surfaces),
so adding a raw implementation-crate import there fails the architecture
ratchet instead of expanding the public API by accident.

[Script libraries](script-libraries.md) provide captured imports, reusable behavior
functions, and typed state factories. [Structured state](script-state.md) adds reusable
nested records and bounded text. [Actor creation](actor-creation.md) composes native
character bodies and initializes their behavior state. [Movement](own-movement.md)
covers tuning, moves and custom controllers. [Prop creation](breakable-creation.md)
builds native room destructibles with collision, art, and optional respawn. Scripts can receive native command outcomes through
[action results](action-results.md). This includes correlated replies, retries,
cancellation, and rollback delivery. [Inventory exchanges](inventory-exchanges.md)
apply exact item and wallet changes through the native owner.
[Held items](held-items.md) are one row of data each: a sword, a gun, a lantern.
[Object templates](object-templates.md) name a group of placed things (a gate and its lever), which a map places as one thing.
[Game look](game-look.md) is one file for the camera, the room changes and the words of a game.
See [Replace a system](replace-a-system.md) for ordering and full control of a step.
[The readouts over a game](hud.md), [shops, lists and questions](panels.md) and
[the colours of menus and boxes](ui-theme.md) are three more.
[Looks](looks.md) put an effect or a shader on a character or a prop.
[Item operations](item-operations.md) give, draw, put away, hand over and
throw items in scenes, and name the exact object a story asks about.
[Contact consumption](contact-consumption.md) commits a contacted destructible
and its exchange together. [Body queries](body-queries.md) provide
bounded, identified same-room facts for scripts. [Hit receptions](hit-receptions.md)
report native damage and defense decisions. [Body and world contacts](body-contacts.md)
provide native physical contacts, geometry identities, and responses for any controller. The broader
[script capability program](../planning/engine/script-first-ambition-gameplay.md)
remains open. [Projectile ownership](projectile-ownership.md) explains native
credit, reflection, and script-authored parry windows.
[Game events](game-events.md) shows how to give a game three lives and keep the count through a save.
[World values](world-values.md) are named state the save keeps and every room reads,
written only through the confirmed world road. [Conditions in a script](script-conditions.md)
are the questions of a lock wall or a quest, asked by an entry.
[Tables of a game](script-tables.md) are its own rows of numbers and words. [A move calls a script](script-moves.md) with the numbers that its file states.
[An enemy with a script for a brain](script-enemies.md) presses buttons and sees walls and gaps. [Projectile outcomes](projectile-outcomes.md) report native creation,
interception, clash spending, and retirement through bounded observer queues.

## Before any of that: your `Cargo.toml`

This is an example dependency for a desktop game with LDtk and the basic
visible/input shell. Select additional capabilities, such as audio or
rollback, only as the game needs them. Rollback consumers need the patch table
shown below because Cargo patch tables do not cross workspace boundaries.
Omit that table when rollback is not selected:

```toml
[dependencies]
ambition_platformer2d = { path = "../path/to/ambition/crates/ambition_platformer2d", default-features = false, features = ["ldtk", "visible", "input", "desktop_platform", "basic_shell_presentation"] }

# Only if you `#[derive(Component)]` or `#[derive(Resource)]` yourself — the
# derive macros resolve `::bevy_ecs` through YOUR manifest and a re-export does
# not satisfy that. Otherwise `ambition_platformer2d::bevy` is enough.
bevy = "0.19"

# The repository has been checked with rustc/cargo 1.95.0 or newer, but no
# `rust-version` currently enforces that floor. `edition = "2021"` is fine.
[profile.dev]
debug = 0

# Required only for rollback consumers (the default `all_capabilities` selects it).
# Ambition's GGRS backend needs `GgrsFrameTiming`, which was merged UPSTREAM as
# gschup/bevy_ggrs#134 but landed AFTER the v0.22.0 release, so the crates.io
# crate does not have it yet. Cargo patch tables do NOT cross a workspace
# boundary, so a rollback consumer must repeat this entry. A
# `default-features = false` fixed-step game that does not select `rollback`
# does not link bevy_ggrs and needs no patch. Drop this entry once a bevy_ggrs
# release contains #134.
[patch.crates-io]
bevy_ggrs = { git = "https://github.com/gschup/bevy_ggrs", rev = "f1853823bfb888fcd9d468a136bb81fd6b9ed481" }
```

**Optional Linux build-speed configuration** in `.cargo/config.toml`
(requires the named linker tools):

```toml
# Optional developer linker configuration for a Linux host with clang and mold.
# This is a build-time optimization, not required for the engine API.
[target.x86_64-unknown-linux-gnu]
linker = "clang"
rustflags = ["-C", "link-arg=-fuse-ld=mold"]
```

When rollback is selected, omitting the patch table lets a fresh lockfile resolve
`bevy_ggrs` from crates.io and the rollback backend fails with `cannot find type
GgrsFrameTiming in crate bevy_ggrs` — an error with no visible connection to a
patch table you have never seen. Fixed-step consumers no longer pay this cost.

You do **not** need to declare `bevy` yourself for ordinary use: `ambition_platformer2d`
re-exports it (`ambition_platformer2d::bevy`). You *do* need it in your own manifest if you
`#[derive(Component)]` or `#[derive(Resource)]`, because Bevy's derive macros
resolve `::bevy_ecs` through the consuming crate's manifest and a re-export does
not satisfy that.

## Standing a game up

```rust
use ambition_platformer2d::app::prelude::*;

fn main() {
    PlatformerApp::for_game()                         // the title is your game's
        .mount(ambition_standard_game::StandardGame) // keys, pad, sounds, a tune, settings pages
        .mount(MyModule::default())
        .run();
}
```

`ambition_standard_game::run(MyModule::default())` is the same in one
line. `StandardGame` gives what a game does not state. To state the keys
yourself, call `module.controls(..)`; a game with its own input says
`module.no_controls()`. A window with none of the three is refused.

Your module's `define` needs at least this much:

```rust
fn define(&self, module: &mut ModuleDraft) {
    module
        .game(GameDescription::new("my_game", "My Game"))
        .characters(MY_ROSTER_RON)   // or `.no_characters()`
        .rooms([my_room()]);
}
```

With one room and one character, or one with the tag `player`, the game starts
with them. Otherwise say `.start("my_room", "my_hero")` on the description.
Doors join the rooms:

```rust
.rooms([cave(), exit()])
.links([RoomLink::both_ways(("cave", "east"), ("exit", "west"))]) // (room, loading zone)
```

Rooms drawn in LDtk come with `.world(content_text!("assets/worlds/cave.ldtk"))`,
and their loading zones are the doors ([how to draw one](../recipes/ldtk-authoring.md)).
`GameDescription::start_with("lantern", 1)` puts an item in the first bag.

`GameDescription::assets(folder)` names the folder of the game's own files, which
a path then reads as `game://…`. A start room, a character or a door that does
not exist is refused when the app is built, with the names that do.

⚠ Without `StandardGame`, a game states its sound: `sounds(..)`, `music(..)` or
`no_audio()`. A session of a game with none of them is refused.

⚠ **Check that it started.** Composing successfully is not the same as reaching
a running host:

```rust
let mut app = PlatformerApp::headless().mount(MyModule::default()).build();
for _ in 0..600 {
    app.update();
    if host_status(&app).is_running() { break; }
}
assert!(host_status(&app).is_running(), "{:?}", host_status(&app));
```

`HostStatus::Refused { reasons }` tells you why a host will never start, so a
poll loop can stop instead of spinning. Use `is_refused()` as the other exit.

The same poll applies to the windowed face — `without_gpu().build()` returns an
`App` you step exactly like the headless one, and "composed" is not "running"
there either.

**On a machine with no display** — CI, a container, a headless box — the
windowed face still composes and runs:

```rust
PlatformerApp::for_game().mount(MyModule::default()).without_gpu().build()
```

A window opens on the title screen: the game's name, Play, Settings and Exit,
over the backdrop of the first room when it names one. `opens_in_the_room()` on
the description leaves it out. Insert a `title_screen::TitleLook` to change how it
looks. Every other face opens in the room, and `start_at_launcher()` asks for the
title there.

A bare `run()` there panics inside `bevy_winit`, and the message depends on
which flavour of "no display" you have — neither mentions Ambition:

* **`DISPLAY` unset** — `neither WAYLAND_DISPLAY nor WAYLAND_SOCKET nor DISPLAY
  is set`;
* **`DISPLAY` set but no server reachable** (CI, a container with a stale
  `DISPLAY`, `ssh` without `-X`) — `XNotSupported(XOpenDisplayFailed)`.

If you need to prove a real window in CI, install Xvfb and set `DISPLAY=:99`.

And `without_gpu()` proves COMPOSITION and art preparation — not winit, not
wgpu, not pixels. On a display-less box you cannot verify a real window at all,
and reporting "windowed boot achieved" from `without_gpu()` alone overstates
what was tested.

### Cargo features

The facade currently defaults to `all_capabilities`, which includes portal
and rollback dependencies. A new game should normally select the capabilities
it uses with `default-features = false` and explicit features. Use the broad
default for compatibility or for a host that deliberately wants that closure.
Some facade dependencies are still unconditional; feature selection does not
yet produce a completely minimal engine. Check the current facade manifest when
minimizing a game's closure. Useful features include:

| Feature | For |
|---|---|
| `visible` | the render chain — required for a real window |
| `input` | the standard host input path |
| `basic_shell_presentation` | the minimal shell's own frames |
| `desktop_platform` / `web_platform` / `android_platform` | target selection |
| `audio` | sound. `StandardGame` selects it. Without `StandardGame`, a game with no sound says `no_audio()` |
| `dialogue` | conversations with bodies and the dialogue box (`ambition_conversation`, `ambition_dialog`); without it Interact still works switches |

`ambition_platformer2d::app::prelude` re-exports `PlatformerApp`, `GameModule`,
`ModuleManifest`, `ModuleDraft`, `AssetSource`, `SessionMode`, `StartAt`,
`CompositionError`, `HostStatus`, `host_status`, `RoomSpec`, `RoomMetadata`,
`EMPTY_CHARACTER_ROSTER_RON`, `MINIMAL_CHARACTER_ROSTER_RON` — and Bevy's `App`,
which you need the moment you factor the poll loop into a helper and have to
name a parameter type.

**The full surface is [api-reference.md](api-reference.md)** — every method on
`PlatformerApp`, `ModuleDraft` and `HostStatus`, in one page, kept in sync with
the source by a test in both directions. A module written in Rhai names
ports from [script-ports.md](script-ports.md), generated from the ports' own
descriptions.

`cargo doc -p ambition_platformer2d -p ambition_platformer2d_world --no-deps --open` is useful for
detailed browsing after the public surface in this directory has oriented you.

## Asking your game what it is doing

`host_status` answers *did the engine start*. It does not answer *is my game
playable*. Inspect game state when the test needs to prove playability:

```rust
use ambition_platformer2d::actor::{BodyKinematics, PrimaryPlayer};
use ambition_platformer2d::bevy::prelude::With;          // Bevy's query filter
use ambition_platformer2d::sim::{drive_control_frame, ControlFrame};

// where is my character?
let mut bodies = app.world_mut()
    .query_filtered::<&BodyKinematics, With<PrimaryPlayer>>();
let pos = bodies.single(app.world_mut()).unwrap().pos;

// make it walk right for a frame
drive_control_frame(app.world_mut(), ControlFrame { axis_x: 1.0, ..Default::default() });
```

### A room, in full

The room vocabulary lives in **`ambition_platformer2d::world::prelude`** — not in
`ambition_platformer2d::app::prelude`, which carries `RoomSpec` but not `Block` or
`AuthoredWorld`. `use ambition_platformer2d::world::*` resolves to nothing; you want the
prelude.

```rust
use ambition_platformer2d::world::prelude::*;

fn my_room() -> RoomSpec {
    let size = Vec2::new(640.0, 360.0);
    let world = AuthoredWorld::new(
        "My Room",
        size,                          // room extent
        Vec2::new(64.0, 256.0),        // where the character spawns
        vec![Block::solid(
            "floor",
            Vec2::new(0.0, 320.0),     // MIN corner
            Vec2::new(size.x, 40.0),   // size
        )],
    );
    RoomSpec::new("my_room", world)
}
```

`AuthoredWorld` is the authored world IR, exported under that name because
`bevy::prelude::World` is a different type and every Bevy game imports it.

**If you use `MINIMAL_CHARACTER_ROSTER_RON`, your starting character id is
`my_hero`** — that is the character it declares, and a starting character no
roster contains is refused at build.

`RoomSpec` is not `Copy`. If you pass both `.room(room.metadata.clone())` and
`.playable(.., vec![room])`, clone the metadata.

**`AssetSource` is optional.** You need one only if your game ships its own art.
There is no engine art to fall back to: a source reads your folder and the
content libraries that your pack imports, and nothing else.

### Your files

What a game looks like and how it plays can be files of a pack. Name the pack once:

```rust
static PACK: EmbeddedPack = ambition_platformer2d::content_pack! { root: "content" };

module.game(GameDescription::new("my_game", "My Game")).content_pack(&PACK);
```

The engine reads each of these files that `content/pack.ron` lists, and no
other call is necessary:

| file (schema) | what it says |
| --- | --- |
| `character_catalog` | who is in the game, unless the module states `.characters(..)` |
| [`game_look`](game-look.md), `area_cards` | camera, room changes, shadows, daylight, the name of an area |
| [`ui_theme`](ui-theme.md), [`hud`](hud.md), [`panels`](panels.md) | the menus and readouts, and the shops and lists |
| [`looks`](looks.md), `look_shader`, `particle_looks` | effects on a body or a prop, and dust and sparks |
| `room_rules` | rules of combat, death and feel |
| `portal_rules` | `min_exit_speed` (the least speed out of a portal), `teleport_cooldown_s` (the wait before the same pair again) and `emission_time_s` (the guard of the input at an exit) |
| [`held_items`, `held_item_art`](held-items.md), `world_item_art` | items of the hand |

Two games in one program each keep their own. The game reads the files from your
folder, and an edit shows while it runs. For a package, put the files in the program:
put `static_content = []` in the `[features]` of your `Cargo.toml` and
`ambition_content_pack` in its `[build-dependencies]`, and write this `build.rs`:

```rust
fn main() {
    ambition_content_pack::embed::embed_pack("content", &[], &[]);
}
```

A build with `--features static_content` then needs no folder.

**A rule of your own** is a script. With the engine's `script_modules` feature:

```rust
module.script(ambition_platformer2d::content_text!("content/rules.rhai"));
```

The script declares itself and names the event that starts it, such as a
[hit](hit-receptions.md) or a changed [world value](world-values.md). `hud.ron` can show what it
counts. An edit acts while the game runs. A script that does not load stops the
start, and the error names the file.

`fixtures/external_consumer/content/` has a small example of most of them.
`rules.rhai` there counts the blows that the player takes.

### Observing what the engine drew

`ambition_platformer2d::view` is the read side of presentation — what exists to be drawn,
rather than how it is drawn:

```rust
use ambition_platformer2d::view::{GameAssets, RoomVisual, Platformer2dAssetCatalog};
```

`GameAssets` holds the decoded sheets, `Platformer2dAssetCatalog` every asset
path/source policy the presentation reads, and `RoomVisual` marks the entities a
room contributed. A game reads these; it does not own the render path.

### Developer tools

To use the inspectors, enable the `dev` feature of `ambition_standard_game`.
Use `ambition_standard_game::run(game)`. If you set a profile, pass the
configured builder to `ambition_standard_game::run_configured`.

Outlander enables the tools in its visible development build. Run these
commands in `fixtures/external_consumer`.

```sh
cargo run --features visible --bin outlander_visible -- --geometry
cargo run --features visible --bin outlander_visible -- --room outlander_hollow --headless-ticks 40 --describe
cargo run --features visible --bin outlander_visible -- --capture ridge.png --ticks 65 --size 1280x720
```

Give `--geometry` a room ID to show only that room. Use `--room ID` and
`--as CHARACTER` to override the start. The game checks both names.
The capture includes the HUD. The simulation and inspection commands
do not need a window. Use `--help` for the full list.

In the window, press F1 for the overlay, F3 and F4 for inspectors,
F6 for the frame rate and F11 for the room editor. Use Shift+F11 to apply
a map change. A game can change
the bindings. For a package, omit the tools with `--no-default-features`
and select the features for the package.

### Room coordinates

**+y points DOWN**, and `Block::solid(name, min, size)` takes a **MIN CORNER,
not a centre**. If the coordinates are wrong, the host can run correctly while
the authored room is unplayable.

**Shipping more than one game?** Mount each as its own module and start at a
launcher instead of inside one of them:

```rust
PlatformerApp::windowed("My Collection")
    .mount(ambition_standard_game::StandardGame)
    .start_at_launcher()
    .mount(FirstGame::default())
    .mount(SecondGame::default())
    .run();
```

Experiences are keyed by id, so distinct ids coexist and a duplicate is refused
naming both modules. Without `start_at_launcher()` the host boots straight into
the first one mounted.

`PlatformerApp::headless()` is the same game with no display, where one
`App::update` is exactly one simulation tick. Both faces mount the same module
and install the same engine in the same order.

The visible face additionally prepares art, which needs a character roster —
declare one with `characters(MINIMAL_CHARACTER_ROSTER_RON)` and a minimal module
reaches it fine.

**Everything you need is on this page and in
[api-reference.md](api-reference.md)**, and your own art and sound are in
[pictures and sounds](pictures-and-sounds.md). You should not have to read engine
source to write a game — that is this SDK's acceptance test, not a courtesy.

`fixtures/minimal_game` and `fixtures/external_consumer` remain the engine's own
worked examples, for engine developers. If you find yourself needing them,
that is a bug in this directory — please say which page failed you.

`fixtures/external_consumer` (Outlander) is the larger worked example — a
character, an enemy, a construction recipe, a transition, and a rollback host —
and it still composes some things by hand for the areas above that are not
started.

## The compatibility promise

A game depends on **`ambition_platformer2d`** and nothing else from this workspace (plus
`bevy`, because derive macros resolve `::bevy_ecs` through the consumer's own
manifest).

The promise is made at that surface and nowhere else. Inner `ambition_*` crates
stay independently usable by engine developers and carry **no stability
promise** — if your imports name one, you are depending on our implementation
topology and we will move it.

That is enforced, not asked for: `scripts/checks/check_absence_contracts.py` carries a
module allowlist over consumer code, with a frozen baseline that may only
shrink. Run it to see what the reference consumer still names and how often:

```bash
python3 scripts/checks/check_absence_contracts.py
python3 scripts/checks/check_absence_contracts.py --allowlist-open-count
```

Every module in that output is a dependency the SDK has not yet hidden behind a
narrower semantic seam.

## Rules for a new feature

For the reviewer of a change to the engine:

See [defaults and overrides](defaults-and-overrides.md) for how a game changes one.

1. A number that a player can see or feel is a field with a default, not a constant.
2. No new look or feel type is a bare `Resource`. It is a field of `game_look` or `room_rules`, or a row.
3. A default has no name of a game in it.
4. A new part has a public read model from its first day.

## Known gaps

Current gaps in the supported public surface:

* **A standalone castless game cannot be expressed.** `no_characters()` exists,
  but `playable()` requires a starting character and a gameplay route depends on
  `playable()`.
* **Component names are unavailable through generic Bevy inspection.** The facade
  re-exports Bevy without its `debug` feature, so `World::inspect_entity` cannot
  report component names.
* **Runtime content revision remains incremental.** Add it from concrete authoring
  requirements rather than exposing internal content machinery preemptively.

The SDK tests cover route refusal, roster validation, host refusal diagnostics,
multi-experience composition, worked examples, rollback registration, and the
curated public-module surface.
