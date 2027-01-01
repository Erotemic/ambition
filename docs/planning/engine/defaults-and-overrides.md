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
| Movement | yes, ~100 numbers for each character | yes | velocity only | yes, [a controller](../../sdk/own-movement.md) | Enough |
| Combat rules | yes, `room_rules` | yes, for each game | yes | no | Enough |
| Moves, characters, bosses | yes | yes | yes | techniques | Enough |
| Held items | yes | yes, `like` too | yes, `script` | – | Enough |
| Camera ease, shake, finishing zoom | yes, `game_look` | for each game and room | yes | yes | Enough |
| Labels, nameplates, shadows, room changes, portal line | yes, `game_look` | for each game | no | in part | Enough |
| Daylight, area cards | yes, `game_look` and `area_cards` | for each game | no | in part | Enough |
| Particles, ignition, projectiles, props, platforms | yes | yes | by name | no | Enough |
| HUD | yes, `hud` | yes, for each game | no | `Part` | Enough |
| Menu, dialogue and pause style | yes, `ui_theme` | for each game | no | `Part` | Enough |
| Font | yes, `ui_theme` | for each game | no | no | Enough |
| Animation clips | – | rows of the sheet | yes, any row of the sheet | no | A warning for a wrong name (step 3) |
| Sound and music | yes | yes | yes | yes | Enough |

A look belongs to a game, not to the process: a new look type is a field of `GameLook`, or is stated as `DeclaredRules<T>` for a `RulesScope`.
[ADR 0033](../../adr/0033-death-is-a-state-the-ruleset-resolves.md) has the reason.

## Steps

### 1. `game_look`: what is left

`GameLook`, `state_game_look` and the reader `Look<T>` are in `ambition_platformer2d_world::game_look`; the schema is registered in
`ambition_engine_schemas`. `state_game_look` takes `GameLook` apart, so the compiler asks about a new field.

- **Decided:** `PlatformLooks` stays one table for the program. A row describes one picture (its frame, span, top and rows) and its key is the
  prop kind, as for a prop sheet. It is not a taste of one game. Two providers with one kind are refused at the start, so each names its own kind.

**Built:** `feel` in `room_rules` has bullet time, the windows of a double tap and an interact, and the flash and wait at a door, over the `FeelTuning` of the
process (`ambition_combat::feel::Feels` reads it for a body). `portal_view` and `portal_camera` are in `game_look`. `portal_rules` has the speed out of a portal and the waits, over `PortalTuning`
(`PortalRooms::tuning_in` reads it for the room of a body; the convention and the geometry stay with the process).

`CastFramingTuning` needs no move: a match writes it at its start and takes it back at its end.
**Trap.** A system that has a view reads the look of the room of that view, not of "the" room, which is no room while two are live.

### 2. Parts that can be left out or replaced

**Built.** A part is one thing on the screen with one owner. There are three roads:

- **The whole program:** `ModuleDraft::without(Part)` and `ModuleDraft::replace(Part, plugin)` for `Title`, `Pause`, `Hud`, `Dialogue` and `Panels`. The engine's plugin is
  not installed, or draws nothing, so no picture stays. Two modules that take one part are refused. `Part` in `crates/ambition_platformer2d/src/app.rs` names what a
  replacement reads. The test is `a_game_replaces_the_title_and_leaves_parts_out` in `fixtures/external_consumer`.
- **The rooms of one game:** `left_out` in `game_look`, for `Dialogue`, `Panels`, `BossCard` and `Pause` (`EngineParts`). The host keeps its own.
- **A part that is data** is left out when the game does not state it: the light of the hour, the weather, area cards, ground shadows, a HUD.

`SessionRoomVisualsPlugin` is a plugin for each group of parts of the world (`RoomTerrainPlugin`, `RoomBackdropPlugin`, `RoomLightPlugin` and more). Give one of them a
`Part` when a game asks for it. **Trap:** `run_if` stops a system and leaves its picture on the screen; the system that draws also removes.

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
Particle looks have a fixed list of meanings, and a game's row already replaces the engine's. Portals have
their colours in `game_look` (`portal_colors`), by the names that a room authors, with `pairs` for the portals that a link joins. They need no `engine.` id, because the list is closed.
**Left:** the looks of [panels and looks](declared-panels-and-looks.md#d-looks), which are the first customer of a shared pack.

The engine's rows live in one pack, `crates/ambition_platformer2d/assets/engine_looks/`, compiled in. It uses the same schemas as a game, so our own
defaults prove the road. Start with particles and the UI theme. **Size** S for the pack, then with each kind.

### 5. The last resort

`836b6b4a72` added [Replace a system](../../sdk/replace-a-system.md).
The example compiled against the renderer and its Bevy build. Keep the
set when you replace its systems. The guide gives the rollback and
network requirements. Check the public sets as you convert each feature.

### 6. The proof: a game that is not Ambition

**Built** in `fixtures/external_consumer`, with only the public facade and no art or name of Ambition: another camera and room change, theme, HUD, shop,
shader look, dust, rules and cast as files of `content/` (rungs 1 and 2), and its own title and panel drawer (rung 4).
The module names the pack once (`ModuleDraft::content_pack`), and the engine states each file. `tests/looks_and_rules_are_files.rs` plays about 10 seconds.
An item of the hand as a row is proved by `held_item_tests` in `ambition_platformer2d`.

`0e827b9e3c` and `19f94c7dc9` use `ModuleDraft::script` for the hit count
and map directions (rung 3). The shop test checks that the route appears
after purchase. `86d38debe4` adds two movement kernels (rung 4).
The tests in `src/movement.rs` cover rewind, lifts and portals.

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
