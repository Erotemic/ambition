# The rules of a game, in data and scripts

**Status:** design, not started (2026-12-27). Read from the code; nothing was built. Items R2, R6, R7 and R11 to R13 of the
[architecture review](architecture-review-2026-12-27.md). What a script can *do* in a phase is in [script ports](script-ports.md).

## The goal

This is a whole small game: three lives, a clock for each level, a combo, a power-up, and "game over". An author must write it with no Rust.

```rhai
// scripts/rules.rhai
import "ambition/std.rhai" as std;

fn declare() { std::script("my_game", "rules", [
    std::on("game_began",       "start"),
    std::on("body_defeated",    "lost_a_life"),
    std::on("room_entered",     "new_level"),
    std::on("every 1.0",        "clock"),
], #{ asks: #{ boss_down: "world.count_at_least bosses 1" }, tables: ["levels"] }) }

fn start()     { this.world.set("lives", 3); }
fn new_level() { this.world.set("seconds", this.tables.levels[this.trigger.room].seconds); }

fn clock() {
    if this.asks.boss_down { return; }
    this.world.add("seconds", -1);
    if this.world.get("seconds") <= 0 { this.run("world.defeat_players"); }
}

fn lost_a_life() {
    if !this.trigger.is_player { return; }
    this.world.add("lives", -1);
    if this.world.get("lives") <= 0 { this.run("panel.open game_over"); }
}
```

## What exists already, so do not build it again

| Need | Exists |
| --- | --- |
| Numbers that all rooms share, that are saved and rewind | [World values](../../sdk/world-values.md): `set_world_value`, `add_world_count`, `world_values`, the trigger `world_value_changed`. A room that rewinds alone holds its write until the tick is final |
| Private state of a module | [Script state](../../sdk/script-state.md): for a body, a room or the session |
| 90 commands and 87 conditions | `story_command`; [the list](../../sdk/authored-operations.md) |
| "This was hit, broken, taken, activated" | [Reactive mechanisms](../../sdk/reactive-mechanisms.md) |

**So the owner of a game's numbers is the world value.** The review asked for "a record for the session" and an owner in hosted play. The world domain is
that owner: see [consequences that leave a room](../../systems/hosted-multiplayer.md#consequences-that-leave-a-room). This plan adds no new store.

## 1. Less to write (R12)

**Now.** `switch_lab.rhai` has 134 lines for one lever and one barrier. 40 of them declare. `fn command` is copied in five scripts. A shipped script can import
only the engine's library, because `add_shipped_script` refuses each other name.

- **`ambition/std.rhai`**, an engine library beside `boss_beats.rhai`: `script`, `on`, `method`, `command`, `reply`, `vec`, `near`, `timer`, `every`,
  `sequence`, `pick`. They return the maps that `declare()` returns today, so the host does not change for them.
- **`on(event, function)`** fills in phase, trigger port, selector and the usual reads and requests. It has a table of event names. A module that needs more writes the
  long form; both can be in one module.
- **`requests` may be left out** for an entry made by `on`: it then may use each request of its phase, up to 8 in one call. The long form keeps the exact list. The list
  is a help to a reader and a bound for the host; the host's bound stays.
- **`this.world`, `this.run(line)`** are host methods on `this`: `get`, `set`, `add` push the world requests, and `run` pushes `story_command`. `get` reads
  `world_values` and sees the writes of this call. `set` with no reply is allowed: a refusal is logged with the module, the key and the reason.
- **Trap:** Rhai 1.27 reserves `module`, `do`, `use`, `with`, `default`, `match`, `shared` and `throw`. A library function or a method with
  such a name does not parse.
- **A game's own libraries.** `add_shipped_script(app, artifact, text, libraries: &[(&str, &str)])`. Refuse an import that is in neither set, as now.
- **`this.random(a, b)`**: a stream from the session's seed, the module, the entry, the tick and the call's number. A replay gives the same value. Never `rand`.
- **A map field:** the kind `map <bound> <kind>` with text keys, written in key order.
- **`std::ask(object, method, args, "on_answer")`** keeps the ticket and tries again; it is the pattern that `switch_lab` writes by hand.

**Steps.** The library with `script`, `on`, `command` and the game's own libraries (**S**); `this.world`, `this.run`, `this.random` (**M**); the map kind (**S**); then
`switch_lab` and `kitchen_arena` use them. **Done when** `switch_lab.rhai` has fewer than 60 lines and its tests pass unchanged.

## 2. Ask a condition (R2)

`asks: #{ open: "world.switch_on a and world.day_phase night" }` in an entry gives `this.asks.open`.

- **When the module is admitted,** `ConditionCatalog::prepare_line` prepares each line, as a lock wall does. A bad line refuses the module and
  names the module, the entry, the ask and the word that is wrong.
- **Before each call,** the host evaluates the prepared line in the caller's live room, at the read cut of the phase, with the subject as `@self` (a new name). The value is `true`,
  `false` or `()`: the catalog has "no answer", for example for a boss that is not in this room.
- Evaluate only when the entry runs. Two entries with the same line in one room and tick share one answer.
- **Where:** `ambition_extension_host/src/exec.rs` builds the call's input. Add `asks` to `EntryDescriptor` in the SDK. For WASM and linked Rust it is one more record in the
  wire form, so raise the revision of the wire form once for sections 2 and 3 together.
- The same prepared line gives `CameraZone` a `when`, `panels` a row's `when` and `hud` a slot's `when`. Put the prepared type in one place.

**Test:** a wrong word refuses the module; a flag that changes in a tick is seen on the next; a rewind gives the same answers. **S to M.** First customer:
`barrow_wheelworks.rhai` stops reading a wall to learn a flag.

## 3. A table of the game (R7, first part)

```ron
// data/tables/levels.ron, listed in the project as a `script_table`
( shape: { "seconds": "u32", "name": "text 40", "boss": "opt text 40" },
  rows:  { "level_1": ( seconds: 90, name: "The Pit" ), "level_2": ( seconds: 120, name: "Up", boss: Some("ogre") ) } )
```

- Schema `script_table`: a name, a shape in the kinds of script state, and rows by name. A field that the shape does not have, or a value of another
  kind, is refused with the row's name.
- An entry names it: `tables: ["levels"]`. `this.tables.levels.level_1.seconds` reads it. The host gives a **shared, read-only** value: do not copy the table for each
  call. Rhai's `Dynamic::into_shared` with a read-only flag; for WASM, a host function `table(name, row)`.
- Frozen with the content generation, part of its identity, and it follows a reload like other content.
- A bound: 64 tables, 4,096 rows, 256 KiB for all.

**Test:** a wrong kind, a missing table, and a reload that changes a number. **S to M.** First customers: Mary-O's and Sanic's three ports that only carry their numbers to
their own modules; delete the ports.

## 4. Events of the whole game (R7, second part)

| Event | Says | Runs at |
| --- | --- | --- |
| `game_began` | a new game started (not a load) | the session |
| `game_loaded` | a save was opened | the session |
| `room_entered` | `room`, `from`, `is_first` | the session, once for each player that enters |
| `body_defeated` | `object`, `by`, `is_player`, `seat`, `room`, `how` | the live room |
| `player_returned` | `seat`, `room` | the live room |
| `all_players_down` | `room` | the live room |
| `block_struck` | `block`, `side`, `by`, `at` | the live room |
| `every <seconds>` | – | the session, on the active clock |
| `every <seconds> in a room` | – | each live room |

- **Session events** run once for the session, with its root as the owner, as `world_value_changed` does. Their records are `attachment: "session"`. On a host whose
  rooms rewind alone they run on ticks that no room can simulate again, on the same road as `world_value_changed`. So `every 1.0` is at most a few ticks late there, and
  never double.
- **Room events** run in the room's own time and rewind with it. What they tell other rooms goes through world values.
- `body_defeated` and the others exist as facts for one named object (`object_defeated`). The new part is a trigger that needs no subscription: "each
  one in this room". Its limit is 16 a tick in a room; more are dropped with a warning that names the event.
- **`all_players_down`** and `how` come from the owners that exist: the death rules (`room_rules.death`) decide what happens; this event reports it.
  A game that wants its own answer sets `death: ( replay_level_after_death_s: None )` and uses the event.
- **`block_struck`**: from the kernel's contacts with a named block, on the tick of a new contact. The requests `set_block { block, kind | gone }` and `create_item { item, at }`
  come with it: this is the `?` block. No command can defeat a body today, so add `actor.defeat <who>` and `world.defeat_players`: a death with no
  attacker, on the road that a fall out of the world takes. `set_block` writes the live room's own geometry, as a breakable does; never the room definition.

**Steps.** `every`, `room_entered`, `body_defeated`, `player_returned` (**M**); `game_began`, `game_loaded`, `all_players_down` (**S**); `block_struck` and its two requests (**M**).

**Test:** the game at the top of this page, as a fixture with no Rust: lose three lives, see `game_over`. The same game hosted with two players in two rooms: the count
goes down once for each defeat, also when the guest's input is late.

## 5. Numbers that an effect changes (R6)

**Now (97%).** `NumericAttribute` (`crates/ambition_platformer2d_core/src/effects.rs`) has six values. `TopSpeed`, `GroundAccel`, `GroundFriction` and `GroundBrake` act
only on a surface-momentum body. So gate sickness does not slow Alice ([S142](../static-code-review.md)). No script can grant one.

1. **They act on each body.** Resolve them once for each step where `step_body` (`characters/src/actor/body_step.rs`) refreshes the axis parameters: multiply `max_run_speed`,
   `walk_speed`, `initial_dash_speed` and `max_air_speed` by `TopSpeed`; `run_accel` by `GroundAccel`; the friction and the brake by theirs. `scale_speed` there already does
   the first for a slow, so extend it and keep one place. Correct the comments of the enum. **S.** This fixes S142.
2. **New:** `JumpSpeed` (same place), `DamageDealt` and `DamageTaken` (one read each, in the damage resolver), `KnockbackTaken` (the launch). Not a general "any number": each
   value has one owner that reads it. **S.**
3. **Request `grant_modifier`** `{ key, terms: [#{ attribute: "top_speed", times: 1.4 }], seconds }` in the body phases. `times` and `plus`; terms of different sources
   multiply. The source is the module and the key, so a second grant with the key restarts the time and does not add up. `seconds: ()` lasts until `end_modifier` or
   the end of the behaviour. **S.**
4. **Data:** an equipment row and a status can state `terms`. **S.**
5. The four values have limits (0.05 to 20), and a value that is not finite is refused.

A custom movement kernel reads `body.speed_scale()`, which has the same product ([own movement kernel](own-movement-kernel.md)).

## 6. Its own commands, words and buttons (R11)

- **Commands.** `commands: [#{ name: "arena.call", args: [#{name: "round", kind: "number"}], runs: "call_round", doc: "…" }]` in a module. The host publishes it in the
  `CommandCatalog` when the module is admitted. Then a door, a cutscene, a quest, a panel and dialogue can say `arena.call 3`. The function runs with the caller as its
  subject and `this.trigger.args`. The first part of the name must be the module's provider or a name that the project claims, and the engine's names are refused.
  A command from a module answers later (`Queued`), through the action result.
  **Trap:** `CommandCatalog::publish` is private because the catalog must not change during play. Publish in the App build and in the content reload's commit only. **M.**
- **Conditions** in the same form, `conditions: [..]`: a function that returns true or false, with no requests. It runs at a read cut, so it may read
  records and world values and nothing else. **S**, after commands.
- **Dialogue words.** `buy_item`, `sell_item`, `sell_valuables`, `give_item`, `transform`, `music`, `play_sfx`, `pet`, `use_brain`, `restore_brain`, `challenge` and `checkpoint` are Rust in
  `game/ambition_content/src/yarn_vocabulary.rs`, so only Ambition has them. Publish each as an authored command in the crate that owns its effect (`item.buy`, `item.give`,
  `music.play`, `actor.transform`, ..). Dialogue can run any command already (`YARN_COMMAND_NAME` in `ambition_conversation`). Keep the short words in Ambition as aliases of one line. **M.**
- **Buttons.** Schema `input_actions`: `"grapple": ( label: "Grapple", key: "E", pad: "West", hold: false )`. Lower to `SemanticActionDef` and `offer_actions`
  (`crates/ambition_input/src/semantic.rs`), which only tests call now. The rebind page and the prompts read the registry, so they get it. Scripts and moves name it
  as a verb. `SemanticActionDef` uses `&'static str`: keep the strings with the interner. The button travels as `ControlButton::game(index)`, which has room for 16; give the
  indices in the order of the ids, and refuse the seventeenth by name. Two actions on one button in one context is a warning. **M.**

## 7. What a call costs (R13)

The only numbers are of the development profile: 0.24 to 0.50 ms for each call. Before section 4 is used widely, measure in the release profile, on a machine that can
build: 20 `actor_think` entries in one room, 600 ticks, time for each call and in all. State it here.

If a call costs more than 0.05 ms, do these in order and measure after each: compile once and keep the scope with its constants; build `this` with only the fields that
the entry declares; share `trigger` and `observe` values instead of cloning them; skip the encoding of a record that did not change. **S** to measure.

## Order

1, 2, 5.1 (it fixes a bug), 3, 4, 5, 6. Section 7 before 4 ships in a game of ours.

## Done when

The game at the top runs as a project with no Rust, alone and hosted, and `docs/sdk` has it as the first example of rules.
