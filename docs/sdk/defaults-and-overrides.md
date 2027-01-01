# Defaults and overrides

It must be easy to author a game, and one that is distinct from Ambition (Jon, 2026-12-27). The engine offers defaults
that look good. A game can replace the presentation. Things take parameters, and a game can override nearly anything, down
to the [movement kernel](own-movement.md).

## The four rungs

Go down only as far as the change needs.

| Rung | The author writes | The engine promises |
| --- | --- | --- |
| **1. Value** | One field in a data file | Each number and each asset has a name and a default. An absent field keeps the default |
| **2. Row** | A named row: a [look](looks.md), an [item](held-items.md), a [template](object-templates.md), a [panel](panels.md) | A row can be chosen for a game, a room, a character or an object. A wrong name is refused with the names that exist |
| **3. Script** | A [Rhai function](script-ports.md) at a phase | It decides. The engine still draws, sounds, saves and rewinds the result |
| **4. Part** | A Rust plugin | It takes the place of one engine part, through the public facade only. The engine's part then does not run |

If no rung fits, [replace a system](replace-a-system.md).

## Who wins

From weak to strong. The next one that states a value replaces it, field by field:

1. the engine's default
2. the preset of the starting point (`PlatformerApp`)
3. the game
4. the room
5. the character or the object
6. an effect or a script, while it runs. It gives the value back at its end
7. **the player's settings.** Flash, shake, text size and volume are limits that no author can pass

A preset is only a set of values of rung 1. It is not a mode: a game can take a preset and change one number.

## Leave out or replace a part

- **The whole program:** `ModuleDraft::without(Part)` and `ModuleDraft::replace(Part, plugin)` for `Title`, `Pause`, `Hud`, `Dialogue` and
  `Panels`. Two modules that take one part are refused.
- **The rooms of one game:** `left_out` in [`game_look`](game-look.md). The host keeps its own parts.
- **A part that is data** is left out when the game does not state it: the light of the hour, the weather, area cards, ground shadows, a HUD.

`run_if` stops a system and leaves its picture on the screen. The system that draws must also remove.

## Names of engine rows

Looks, themes, HUD pictures and bases of held items that ship with the engine have ids that start with `engine.`, for example `engine.night`.

- A row with a **new** id is a new look. A row with an `engine.` id **replaces** that look for the whole game.
- An `engine.` id that the engine does not have is refused, with the nearest one.
- Another provider never replaces a character, a move or an item. Two providers with one id are an error.

## When a default is finished

1. A game that writes nothing gets something that looks good and is not Ambition: no name, picture, sound or line of Ambition.
2. One value of it changes with one line of data.
3. Two games in one process can have different values at the same time. A look belongs to a game, not to the process: it is a
   field of `GameLook`, or `DeclaredRules<T>` for a `RulesScope`
   ([ADR 0033](../adr/0033-death-is-a-state-the-ruleset-resolves.md)).
4. A mistake names the file, the field and the values that are allowed.
5. A game can leave it out, and can replace it through the public facade.
6. A change of data shows after a reload, with no restart.

A system that has a view reads the look of the room of that view. There is no one "the" room while two are live.

## What an author cannot override

| Fixed | Why |
| --- | --- |
| The 60 Hz step, the order of its phases, how it rewinds | Two machines must agree |
| How a room is admitted, saved and left | A half-loaded room is a broken save |
| Collision geometry and the body's sweep | A kernel decides where to go. The engine decides what is solid |
| The player's limits on flash, shake, volume and text | They belong to the player |
