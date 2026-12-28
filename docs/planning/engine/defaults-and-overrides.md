# Defaults and overrides

**Status:** design, not started (2026-12-27). Read from the code; nothing was built. Lane D of the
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
| Camera ease, shake, framing | a Rust resource | **no** | yes | yes | Step 1 |
| Labels, nameplates, shadows, daylight, transitions, area cards | a Rust resource | **no** | no | in part | Steps 1 and 2 |
| Particles, ignition, projectiles, props, platforms | yes | yes | by name | no | Enough |
| HUD | Rust | Rust | **no** | `DeclaredHudPlugin` | [Panels and looks](declared-panels-and-looks.md) |
| Menu, dialogue and pause style | about 80 colours in the code of 12 files | **no** | no | dialogue only | The same page, then step 2 |
| Font | one family, with its files fixed in `ui_fonts.rs` | **no** | no | no | The same page |
| Animation clips | – | rows of the sheet | from a closed list of about 70 | no | Step 3 |
| Sound and music | yes | yes | yes | yes | Enough |

**The main fault is the scope, not the lack of numbers.** Fifteen look and feel types are one Bevy `Resource` for the whole process:
`DaylightStyle`, `GroundShadowRooms`, `PlatformLooks`, `RoomTransitionStyles`, `AreaCards`, `ActorNameplateSettings`,
`WorldLabelLayoutSettings`, `CameraEaseTuning`, `CameraShakeTuning`, `FinishZoomTuning`, `CastFramingTuning`, `PortalTuning`,
`PortalGlowStyle`, `PortalViewConeConfig`, `FeelTuning`. When Ambition hosts Sanic, the second game to insert one changes the first.
[ADR 0033](../../adr/0033-death-is-a-state-the-ruleset-resolves.md) solved this for rules with `DeclaredRules<T>` and `RulesScope`. Presentation did not follow.

## Steps

### 1. `game_look`: one file for how a game looks and feels

One schema with optional fields, on the pattern of `room_rules` (`crates/ambition_combat/src/room_rules.rs`): checked in the pack, declared for
a scope, stated again by a reload.

```ron
// data/game_look.ron: every field is optional
(
    camera: ( ease: (up_s: 0.25, across_s: 0.12), shake: (scale: 0.5), look_ahead: 60.0 ),
    transition: ( style: "iris", seconds: 0.35 ),
    shadows: true,
    nameplates: ( show: "when_near" ),
    area_card: None,                     // this game has none
    portals: ( glow: "engine.portal.blue" ),
)
```

- **Types.** `GameLook` in `ambition_platformer2d_shared_tangle::gameplay_presentation`, beside `GameplayPresentationProfile`, which the
  provider already carries for each experience. Each field is `Option<T>`, where `T` is the type that exists today with
  `#[serde(default, deny_unknown_fields)]`, so a row may state one number of it.
- **Lower.** `state_game_look(world, scope, look, Statement)` states each field as `DeclaredRules<T>`. Copy `state_room_rules`; its exhaustive
  destructuring makes the compiler ask about a new field.
- **Read.** A `SystemParam` `Look<T>`: `look.of_view(view)` and `look.of_room(room)` give `DeclaredRules<T>::governing(..)`, else `T::default()`.
  No system reads the bare resource after its type has moved.
- **Room.** A room states the same fields in a level field `look` (one RON text), merged over the game's by field. Only the fields that
  make sense for a room are allowed: `camera`, `transition`, `shadows`, `daylight`. Others are refused by name.
- **Settings.** `ScreenShake` and flash limits of the player's settings multiply after the look is read, in the one place that they do now.

**Order of the move**, one commit for each line, because each is useful alone:
`CameraEaseTuning` + `CameraShakeTuning` + `FinishZoomTuning` + `CastFramingTuning`; `RoomTransitionStyles`; `AreaCards`; `ActorNameplateSettings` +
`WorldLabelLayoutSettings`; `DaylightStyle` + `GroundShadowRooms`; the portal looks. `PlatformLooks` has a schema already: only its scope
changes. `FeelTuning` goes to `room_rules`, because it changes the simulation. `PortalTuning` is split: its physics to `room_rules`, its picture here.

**Trap.** `CameraEaseTuning` is read in the camera snapshot, which runs for each view. Read by the room of the view's subject, not by "the" room.
**Test:** one app, two hosted rooms, two looks; each view reads its own. One test for the mechanism, not one for each field.
**Size** M in all; S for each line.

### 2. Parts that can be left out or replaced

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

A move can name any clip of a sheet. A pose claim, a script and a kernel can name only a `CharacterAnim`, which is a closed list.

- `PoseTerm { anim, priority }` gets `clip: Option<&'static str>`, kept by the interner that `ParallaxTheme` uses. The row pinned is
  the clip, then the row of `anim`, then its `base_pose` chain. So a sheet without the clip shows a sensible pose.
- `ClipRequest::named` already asks for a row from content. `rebuild_actor_anim_index` and the player's road put the winner's clip at the head of the chain.
- `PoseClaims::checksum` adds the clip. The rollback row of the type keeps its name.
- The content check knows the sheet of a character: a clip that no sheet of the pack has is a **warning** with the nearest names.

**First users:** the wall run of the kernel example, and the port `actor_pose`. **Size** S.

### 4. Engine rows, by name

Looks that ship with the engine get ids that start with `engine.` (`engine.panel`, `engine.portal.blue`, `engine.hit.spark`).

- A game's row with a **new** id is a new look. A game's row with an `engine.` id **replaces** that look for the whole game.
- An `engine.` id that the engine does not have is refused, with the nearest one. So a typing mistake is not a new row that nothing uses.
- Rows that are not looks (characters, moves, items) are never replaced by another provider. Two providers with one id stay an error.
  Two games in one process must not change each other's swords.

The engine's rows live in one pack, `crates/ambition_platformer2d/assets/engine_looks/`, compiled in. It uses the same schemas as a game, so our own
defaults prove the road. Start with particles, the UI theme and portals. **Size** S for the pack, then with each kind.

### 5. The last resort

Each engine part and phase is in a **public** set. A game can order against it, and with Bevy 0.19's `App::remove_systems_in_set` it can
remove it and add its own. Write this in `docs/sdk/` as the last road, with two warnings: a removed simulation set changes rollback, and both
players must have the same build. Item C2 of the review publishes the sets that are missing. **Size** S.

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

They go in `docs/sdk/README.md` when step 1 lands. They are for the reviewer of a change, not for a new check script.

1. A number that a player can see or feel is a field with a default, not a constant.
2. No new look or feel type is a bare `Resource`. It is a field of `game_look` or `room_rules`, or a row.
3. A default has no name of a game in it.
4. A new part has a public read model from its first day.

## Order

Step 1 first: it is small, it helps Ambition's own hosted games today, and it is the pattern for the rest. Then 3 and 4 (S each), then 2 with the
[panels and looks](declared-panels-and-looks.md) work, then 6. The kernel does not wait for any of them except step 3 for its pose.
