# Defaults and overrides

**Status:** `game_look` is built ([guide](../../sdk/game-look.md)); step 1 has what is left of it. The rest is design (2026-12-27). Lane D of the
[architecture review](architecture-review-2026-12-27.md).

**Ruling (Jon, 2026-12-27).** It must be easy to author a game, and one that is distinct from Ambition. The engine offers
defaults that look good. Presentation can always be replaced. Things take parameters, and nearly anything can be overridden, down
to the movement kernel.

This page owns the rule and the shared mechanisms. Other pages own one area each:

| Area | Page |
| --- | --- |
| Movement, down to a kernel of your own | [own movement kernel](own-movement-kernel.md) |
| HUD, panels, menu style, looks as rows | [panels and looks](declared-panels-and-looks.md) |
| The first game: title, pause, player, sound, save | [public entry point](public-entry-point.md) |
| Rules of a game in scripts | [game rules in scripts](game-rules-in-scripts.md) |
| What a script can do and see | [script ports](script-ports.md) |
| Items and objects | [held items as data](held-items-as-data.md), [object templates](object-templates.md) |

## The four rungs

An author goes down only as far as the change needs.

| Rung | The author writes | The engine promises |
| --- | --- | --- |
| **1. Value** | One field in a data file | Each number and each asset has a name, a default and one line of documentation. An absent field keeps the default |
| **2. Row** | A named row: a look, an item, a template, a panel | A row can be chosen for a game, a room, a character or an object. A wrong name is refused with the names that exist |
| **3. Script** | A Rhai function at a phase | It decides. The engine still draws, sounds, saves and rewinds the result |
| **4. Part** | A Rust plugin | It takes the place of one engine part, through the public facade only. The engine's part then does not run |

### Who wins

From weak to strong. The first that states a value is replaced by the next that states it, **field by field**:

1. the engine's default
2. the preset of the starting point (`PlatformerApp`)
3. the game
4. the room
5. the character or the object
6. an effect or a script, while it runs; it gives the value back at its end
7. **the player's settings.** Flash, shake, text size and volume are limits that no author can pass

A preset is only a set of values of rung 1. It is not a mode, so a game can take the fighter preset and change one number.

### When a default is finished

1. A game that writes nothing gets something that looks good and is **not Ambition**: no name, picture, sound or line of Ambition.
2. One value of it changes with one line of data.
3. Two games in one process can have different values at the same time.
4. A mistake names the file, the field and the values that are allowed.
5. It can be left out, and it can be replaced through the public facade.
6. A change of data shows after a reload, with no restart.

## Where we are

| Area | 1 Value | 2 Row | 3 Script | 4 Part | Missing |
| --- | --- | --- | --- | --- | --- |
| Movement | yes, ~100 numbers for each character | yes | velocity only | **no** | The kernel; buttons for scripts |
| Combat rules | yes, `room_rules` | yes, for each game | yes | no | Enough |
| Moves, characters, bosses | yes | yes | yes | techniques | Enough |
| Held items | yes | yes, `like` too | – | – | [An item with a script](held-items-as-data.md#1-an-item-with-a-script) |
| Camera ease, shake, finishing zoom | yes, `game_look` | for each game | yes | yes | A look for one room (step 1) |
| Labels, nameplates, shadows, room changes, portal line | yes, `game_look` | for each game | no | in part | Step 2 |
| Daylight, area cards | in Rust | for each game | no | in part | An engine schema (step 1) |
| Particles, ignition, projectiles, props, platforms | yes | yes | by name | no | Enough |
| HUD | Rust | Rust | **no** | `DeclaredHudPlugin` | [Panels and looks](declared-panels-and-looks.md) |
| Menu, dialogue and pause style | about 80 colours in the code of 12 files | **no** | no | dialogue only | The same page, then step 2 |
| Font | one family, with its files fixed in `ui_fonts.rs` | **no** | no | no | The same page |
| Animation clips | – | rows of the sheet | yes, any row of the sheet | no | A warning for a wrong name (step 3) |
| Sound and music | yes | yes | yes | yes | Enough |

A look belongs to a game, not to the process: a new look type is a field of `GameLook`, or is stated as `DeclaredRules<T>` for a `RulesScope`.
[ADR 0033](../../adr/0033-death-is-a-state-the-ruleset-resolves.md) has the reason.

## Steps

### 1. `game_look`: what is left

`GameLook`, `state_game_look` and the reader `Look<T>` are in `ambition_platformer2d_world::game_look`; the schema is registered in
`ambition_engine_schemas`. `state_game_look` takes `GameLook` apart, so the compiler asks about a new field. Left, each S:

- **A look for one room.** A level field `look` (one RON text), merged over the game's by field, for `camera`, `transition` and `ground_shadows`.
- **Daylight and area cards as data for each game.** Their types are for each scope now, but only Ambition has a schema for them.
- **`FeelTuning`** goes to `room_rules`, because it changes the simulation. **`PortalTuning`** is split: its physics to `room_rules`, its picture here.
- **`PlatformLooks`** is stated by kind for each provider. Two providers with one kind are refused at the start, not kept apart by scope.
- **`PortalViewConeConfig`** has the player's settings and a developer's inspector as its writers. A game states its `PortalViewConeMode`.

`CastFramingTuning` needs no move: a match writes it at its start and takes it back at its end.
**Trap.** A system that has a view reads the look of the room of that view, not of "the" room, which is no room while two are live.

### 2. Parts that can be left out or replaced

**The first part is built 2026-12-28.** `ModuleDraft::without(Part)` and `ModuleDraft::replace(Part, plugin)` for `Title`, `Pause`, `Hud` and `Dialogue`, for the whole composition: the engine's plugin is not installed, or draws nothing, so
no picture is left behind and `PartRoot` is not needed yet. Two modules that take one part are refused. `Part` in `crates/ambition_platformer2d/src/app.rs` names what each replacement reads. The test is `a_game_replaces_the_title_and_leaves_parts_out`
in `fixtures/external_consumer`. **Left:** a part by scope, so that a hosted game replaces it and the host does not (`PartOwner`, below); the split of `SessionRoomVisualsPlugin`; the parts of the world. A game's own HUD needs no `Part` in a host: each game declares its readouts.

A **part** is one thing on the screen with one owner. The dialogue box is the pattern that works today: `DialogPresentationSet`,
`claim_dialog_presentation`, and `DefaultDialogUiPlugin` as a plain fallback. Make that the rule for each part.

```rust
#[non_exhaustive]
pub enum Part {
    // the screen
    Title, Launcher, Pause, Loading, Transition, Hud, Dialogue, Panels, AreaCard, BossCard, Results, Inventory, TouchControls,
    // the world
    Terrain, Backdrop, Daylight, Darkness, Weather, Motes, Shadows, Doors, Portals, Nameplates, Labels, HitMarks, Shield,
}

module.without(Part::BossCard);
module.replace(Part::Hud, MyHudPlugin);      // MyHudPlugin puts its systems in PartSet(Part::Hud)
```

- **`PartSet(Part)`** is a system set. Each engine part puts its systems in `PartSet(p).run_if(engine_draws(p))`.
- **`DeclaredRules<PartOwner>`** says who draws a part in a scope: the engine (default), nobody, or a game. `engine_draws` asks for the room of
  the first local view. A hosted game then replaces its HUD and leaves the HUD of Ambition alone.
- **A part cleans up.** When its owner changes, it removes what it spawned. Give each part one root marker, `PartRoot(p)`, and one shared system that
  despawns the roots of parts that the engine no longer draws. No part needs its own code for this.
- **A replacement reads the same facts.** Each part names one public read model: `HudReadouts` for the HUD, `DialogView` for dialogue, the panel's
  rows for panels. A part whose default reads a private type is not replaceable yet; publish the facts first. That is the real work of this step.

**Split first.** `SessionRoomVisualsPlugin::build` (`crates/ambition_render/src/platformer_presentation.rs`) is one function of about 270 lines that installs
most of the world's parts. Cut it into one plugin for each part and one `PluginGroup`. This commit moves code only.

**Order:** the split; `Hud`, `Pause`, `Title`, `AreaCard`, `BossCard`, `Transition`; the world's parts when a game asks for one.
**Trap.** `run_if` stops a system and leaves its picture on the screen. That is why `PartRoot` comes with the first part.
**Test:** the fixture game replaces the HUD and leaves out the boss card; the host's own HUD comes back when the hosted game ends. **Size** L.

### 3. Clips by name

**Built.** A pose claim names any row of the body's sheet: `PoseTerm::named(row, priority)`, and the port `pose_pin` of a script uses it. The row comes
after that of a move that plays. A sheet without the row draws the body at ease, and the collision box of a body that its sheet sizes is that of the
pose `anim` in each case.

`216c5aed62` added warnings for a missing `actor.pose` row. Run
`ambition_content_check PACK --inspect-art --sheet-root SHEETS` and
read `warnings`. The report names the scene, character, sheet and up to
three nearest rows. It checks direct references and roles with a known
character. A script can still compute a name at run time. Check that case
when the kernel uses `pose_pin`.
**First user:** the wall run of the kernel example. **Size** S.

### 4. Engine rows, by name

Looks that ship with the engine get ids that start with `engine.` (`engine.panel`, `engine.portal.blue`, `engine.hit.spark`).

- A game's row with a **new** id is a new look. A game's row with an `engine.` id **replaces** that look for the whole game.
- An `engine.` id that the engine does not have is refused, with the nearest one. So a typing mistake is not a new row that nothing uses.
- Rows that are not looks (characters, moves, items) are never replaced by another provider. Two providers with one id stay an error.
  Two games in one process must not change each other's swords.

**Built by kind:** the themes (`engine.night`), the bases of held items (`like: "engine.…"`) and the HUD pictures (`engine.heart`) have these ids.
Particle looks have a fixed list of meanings, and a game's row already replaces the engine's. **Left:** the looks of
[panels and looks](declared-panels-and-looks.md#d-looks), which are the first customer of a shared pack, and portals.

The engine's rows live in one pack, `crates/ambition_platformer2d/assets/engine_looks/`, compiled in. It uses the same schemas as a game, so our own
defaults prove the road. Start with particles, the UI theme and portals. **Size** S for the pack, then with each kind.

### 5. The last resort

Each engine part and phase is in a **public** set. A game can order against it, and with Bevy 0.19's `App::remove_systems_in_set` it can
remove it and add its own. Write this in `docs/sdk/` as the last road, with two warnings: a removed simulation set changes rollback, and both
players must have the same build. The sets that games order on are published (`MoveStep`, `EntityArtApplied` and others). **Size** S.

### 6. The proof: a game that is not Ambition

`fixtures/external_consumer` becomes a small game that uses each rung once: another camera and transition (1), its own particle look and
item (2), a scripted rule (3), its own HUD and kernel (4). No art or name of Ambition. It uses only the public facade.
One test starts it, plays 10 seconds of input and checks that each override acted. Its files are the examples that the guide links.

## What an author cannot override

Say it plainly in the guide, with the reason:

| Fixed | Why |
| --- | --- |
| The 60 Hz step, the order of its phases, how it rewinds | Two machines must agree |
| How a room is admitted, saved and left | A half-loaded room is a broken save |
| Collision geometry and the body's sweep | A kernel decides where to go; the engine decides what is solid |
| The player's limits on flash, shake, volume and text | They belong to the player |

## Rules for each new feature

They are in [the SDK guide](../../sdk/README.md#rules-for-a-new-feature).

## Order

Step 4 first (S), then 2 with the
[panels and looks](declared-panels-and-looks.md) work, then 6. The kernel does not wait for any of them except step 3 for its pose.
