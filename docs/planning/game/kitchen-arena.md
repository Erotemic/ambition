# The Kitchen Arena (started 2026-12-26)

Jon, 2026-12-26: "there are mini games where like you're chopping the
vegetables and doing all the challenges [...] We're building out this cooking
battle zone in the noodle dimension, and we're building out the chairman, and
probably their iron chefs or steel chefs or whatever sort of metal chefs they
are."

The arena is a door in the market of Brothlehem
([the Noodle dimension](noodle-dimension.md)). Chairman Quison presides. A
contest is optional, it can be repeated, and it can be lost.

## The cooks

Each Metal Cook has the symbol of a metal for a first name. They are people of
Brothlehem. The names and the four designs are a first version: Jon has not
reviewed them.

| Cook | Metal | Character |
| --- | --- | --- |
| Fe Lafel | iron | `npc_noodle_fe_lafel` |
| Al Dente | aluminium | `npc_noodle_al_dente` |
| Au Gratin | gold | `npc_noodle_au_gratin` |
| Ti Ramisu | titanium | `npc_noodle_ti_ramisu` |
| Chairman Quison | the last rival | `npc_quison` |

A win opens the next cook. When all four are beaten, the player can call
Quison. A cook who does not compete is a judge.

## A contest

A contest has four rounds. Each round is worth ten points, and each uses moves
that the player already has.

| Round | What the player does | What costs points |
| --- | --- | --- |
| The Board (22 s) | Cuts the vegetables in the air. | A cut noodle: 1.5 points. |
| The Dough (20 s) | Strikes a ball of dough to keep it in the air. | A landing costs time. |
| The Fire (20 s) | Strikes the bellows to hold the needle in the green. | Time out of the green. |
| The Service (26 s) | Takes a bowl from the stove to each of three judges on the gallery. | A bowl loses value with time. |

The gauge on the wall shows the two scores. The long noodle next to it is the
clock: it goes up as the time goes.

A win pays 60 coins. The first win over Quison pays 500.

## The parts

- `game/ambition_content/rhai/kitchen_arena.rhai`: the rounds, the scores and
  the staged scenes. The numbers that set the difficulty are its constants
  (`SKILL`, `SECONDS`) and the points in each round.
- `dialogue/sandbox/noodle.yarn`: `noodle_quison`, `noodle_arena__call`,
  `noodle_arena__verdict`, and one talk for each cook. Each cook gives a true
  hint about one round.
- `generators/noodle_village/make_specs.py`, `kitchen_arena`: the room. The
  walks are drawn in `targets/props/noodle_kitchen_arena_props.py`, so change
  the two together.
- `targets/characters/noodle_arena_ingredients.py`: the food and the bellows.
  Each food takes the drawing that the pantry has. A new food is one line there,
  one character file, and its id in `FOODS`.
- Sounds: `kitchen.chop`, `kitchen.dough`, `kitchen.bellows`, `kitchen.gong`,
  `kitchen.bowl`.
- Music: `allez_quison` ("Allez, Quison!"), one loop of 76 seconds. A shamisen
  has the tune, the horns answer, and a knife, a pan and a shaker play in the
  band. The composer is `dev/compose_allez_quison.py` in the music renderer.

If the player leaves the room, the contest ends with no result.

Check: `dev_checks::the_kitchen_arena`. A simple player cooks a contest with
Fe Lafel and one with Quison. On 2026-12-26 it beat the first and lost to the
second.

## Open

- Each rival cooks the same four rounds, with a different skill. A round that
  belongs to one cook (oil for Fe Lafel, layers for Ti Ramisu) would make them
  differ more.
- The carried bowl is not drawn in the player's hands.
