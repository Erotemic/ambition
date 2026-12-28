# The pictures of a new game

The library `ambition_starter` holds what a game shows before its author draws anything. `StandardGame` imports it.

| What | Its name |
| --- | --- |
| The hero, 12 rows | `content://ambition_starter/sprites/full/starter_hero_spritesheet.ron` |
| The theme: four backdrop layers, ground, planks, a door that opens, a ladder, spikes, things on the ground | `starter` |
| Coin, heart, chest, switch, door, moving platform | the engine's own roles, `sprite.entity.*` |
| The tileset for a map that is painted in LDtk | `content://ambition_starter/sprites/full/starter_tileset.png` |
| The fonts Inter and JetBrains Mono | the engine's own roles, `font.*` |

Make the pictures, from the root of the repository:

```bash
./scripts/regen/starter_library.sh           # --plan and --check say what is absent
```

They are not in Git. A game starts without them and shows flat blocks and a plain body; the log has that command.

**To replace one:** a character states its own `manifest`, a room its own `parallax_theme` (`none` is flat shapes), and a library of the game
declares the role that it wants. This library has `"yields": true`: where another library has the same role, the other one wins.

**To change a drawing** (all are in `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/`): the hero is `targets/characters/_starter_hero/drawing.py`,
where each measure has a name; the things are `targets/props/starter_entities.py`; the ground and the door are `terrain/starter_skin.py`; the hills are `backgrounds/starter.py`.
Nothing here is, or looks like, a character of Ambition.

A program for another computer has the library in it: the Cargo feature `static_content` of `ambition_standard_game`.
