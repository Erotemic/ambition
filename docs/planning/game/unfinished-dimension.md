# The Unfinished dimension: the site the Boss's agents are building (started 2026-11-25)

**State:** BEGUN. Six rooms, two biomes, the residents below, two enemies and
the gate are in the game. [Mara Town](#mara-town) began on 2026-12-25. What is under "Next" is not built.

Jon (2026-11-24): "The Unfinished Dimension (the dimension that the boss's
agents are still working on)", with a note on its concept art: "the concept
is a bit too colorful, probably not the greatest". The colour here is held
down on purpose: blueprint paper, unpainted greys and browns, muted greens,
blueprint ink for what is only drawn, and one accent, the yellow of a hard
hat.

The agents are the Boss's ([final boss](final-boss.md): Geppetto, Clause
and Wren, one family with dark visors and two glowing eyes). The endgame
brainstorm (the story repo's `good_llm_ideas/creator_agents_and_endgame.md`,
non-canonical) calls Clause's smaller instances **subclauses**; the workers
here are subclauses in hard hats. Geppetto also has three smaller instances on the site: the Planner, Builder and Tester. The same brainstorm's "unfinished world"
(abandoned concepts surviving in the Void) is a direction for later, not
what this slice builds.

The concept art (2026-11-24) is in the assets submodule,
`assets/concept_art/misc/`: `Unfinished Dimension_ Building Tomorrow.png`
and four sheets named `ChatGPT Image Nov 24, 2026, 11_28_*.png` (workers in
hard hats with glowing eyes, a painter rolling colour onto the sky,
surveyors with theodolites and blueprint easels, wireframe trees and
castles beside painted ones, cranes lowering chunks of land, gauges of
gravity, weather and layers, and the void with a galaxy under it). They are
a reference for the look, not a layout, and not for its colours.

| | |
| --- | --- |
| world file | `unfinished.ldtk` (`data/worlds.ron`: `world.unfinished_ldtk`) |
| biomes | `unfinished` (the building site), `unfinished_void` (where nothing is built yet) |
| gate address | `INSTALLING`, in the Staging Area (`data/gate_network.ron`, posted `LEGAL`) |
| generator | `game/ambition_map_assets/ambition_content/generators/unfinished/make_specs.py` |
| dialogue | `dialogue/sandbox/unfinished.yarn`; the Hall's nodes in `hall.yarn` |
| art | renderer `backgrounds/unfinished.py`, `targets/props/unfinished_props.py`, `targets/characters/unfinished_subclause.py`, `targets/characters/unfinished_geppetto.py`, `targets/characters/glitch_bug.py`, `data/townsfolk/unfinished_placeholder.chargen.yaml` |
| music | `something_worth_building` |

## The shape of it

```
      door                                       door
 [the Site Office]                            [the Copper Cog]
        |                                          |
 [ the Staging Area ] ==== [ the Draft ] ==== [ Mara Town ] ==== [ the Light ]
                             (the void under it)
```

- **The Staging Area** (`unfinished_staging`): the gate on the first
  ground the agents laid; the site cabin (the Site Office's door); the
  survey post and Subclause 4(b); three trees painted on one side and
  still a drawing on the other. The scaffold gives visitors an upper route
  past a chest. The west step starts beside the trees. The east steps
  go down toward the Draft.
- **The Draft** (`unfinished_draft`), east: the built ground ends and a
  stream falls into the void. From the spill landing, visitors can jump
  across the crane slabs or climb down to two inspection decks. A ladder
  connects the decks to Subclause 4(c)'s painting platform. From there, the
  eastern slabs reach the finished corner. Blue outlines mark future
  platforms. A Bug and Feature Creep guard the built ground.
- **The Site Office** (`unfinished_site_office`), by a door: the gauges of
  GRAVITY, WEATHER and LAYERS, the backlog, and the Placeholder. Windows
  look out on the work site. Visitors can jump onto the gauge bench and
  cross to the records table. The floor between them leads to Placeholder.

## Mara Town

Jon (2026-12-19): "What if we just make a town where everyone is named Mara?",
"Everyone has gears. Everyone is competent. Everyone is an engineer.", "Oh,
they've got to have a lighthouse", "the keepers and the wardens". It is a
satire of what a language model writes when it gets no direction. The ruling is
in the story repo (`docs/storylines/worlds/unfinished.md`, D19).

> **Agents: this town is the counterexample.** The names Mara, Voss, Vance,
> Elias and Elara, the wardens and keepers, the clockwork, and the resident who
> is quietly good at everything are correct here and in no other place. If you
> want one of them for another town, it belongs in this one. Add it here.

The rules of the joke:

- There is one house, and the street has it five times. The women have one
  face and one colouring. Each has her own hair and the tools of her trade
  (Jon, 2026-12-27: "visually different a little bit").
- Nobody in the town sees a problem. Nobody explains the joke, and no line
  names language models or prompts.
- A gear turns, and what it turns does nothing.
- The habits of speech go here too (Jon, 2026-12-25): "it's not X, it's Y", "this
  matters", "you're absolutely right", "the thing that turns", "that
  substantially changes my assessment", and quiet things done quietly, the one
  slight adjustment that undoes what it agrees with, and a
  claim with the note that nobody has checked it. What follows one is empty or plain.
- The residents talk to each other about how competent they all are
  (`data/overheard.ron`, `mara_competence_*`). They agree, so nothing happens.
  The talk is quick, and it goes round again while the player stays (Jon,
  2026-12-25): give a new scene here `pace` and `repeat_after` too.
- The town looks finished. The sky behind it is still a blueprint.

- The Boss's agents visit on some days of the week, and see the town as
  themselves: Clause flags it, Geppetto admires it and does not notice, Wren
  is done before the sentence is. `present_when` reads `calendar.weekday.<0 to 6>`
  (`day_cycle.rs`). Clause comes on weekday 1, Geppetto on 3, Wren (Fixer) on 4
  (away from the Staging Area), and all three on 6. The visitor is not
  `npc_wren`: that character's life in Hobford, and the hood, go with each body.

The rooms:

- **Mara Town** (`mara_town`), east of the Draft's built corner. The gate; the
  five houses, with a second way over their balconies and roofs; the clock
  tower, with a chest at its spire; the Works.
- **The Copper Cog** (`mara_tavern`), by the door of the third house.
- **The Light** (`mara_light`), east: the lighthouse on the edge of the void,
  a boat on trestles, and a scaffold up to the lamp and its chest.

| Id | Name | Where | Note |
| --- | --- | --- | --- |
| `npc_mara_warden` | Warden Mara | the gate, and the Light | Wards a gate that does not close. |
| `npc_mara_voss` | Mara Voss | houses 1, 4 and 5, and two in the Copper Cog | Five of them. The first two in the street have never met. |
| `npc_mara_vance` | Mara Vance | house 2, and the Copper Cog | The librarian. She has glasses. |
| `npc_mara_elara` | Mara Elara | the Copper Cog | Forty gears pour the ale. |
| `npc_mara_subclause` | Subclause 4(d) | the clock tower | Looks after the variety of the residents. Uses the art of 4(b). |
| `npc_mara_elias` | Elias | the Light | The one resident with a different name. |

Art: `targets/props/mara_town_props.py`, and `data/townsfolk/mara_*.chargen.yaml`.
Dialogue: `dialogue/sandbox/mara_town.yarn`.

The mayor: the residents take turns (Jon, 2026-12-27). The mayor wears the one
top hat, walks to the next resident every three hours, and gives them the hat
by hand. Who has a cap takes it off for the hat (`covers` in `worn_gear.ron`):
Jon does not want a hat on a hat. The order is the Warden, Voss of the clocks, Vance, Elara, Voss of the
gears, Elias (`offices` in `npc_lives.ron`).

The pencil (Jon, 2026-12-27: "some sort of pencil factory, or Mara's borrowing
some other Mara's pencils"): the fifth house is Mara & Mara Pencils, which has
made one pencil. Quest `mara_pencil`: the player follows it from Mara to Mara
and finds it behind Mara Vance's ear, where it has been drawn all the time. Who
notices it can ask her at once. The factory then writes down how to make a
second one, and that takes the whole pencil.

### The house that moves (next, small)

Jon (2026-12-29): "add the smart house as a character to Maratown because Maratown really wanted a moving house, and that's a really cheap way to
get it in there." Nothing is built. Read from source.

`npc_smart_house` has all that is needed: a house with a face, feet and a `walk` row (90% that the published sheet has it; look first), 84 px tall. It stands only in the Hall. The street
has five houses that are the same, and this is the sixth.

1. **Place it.** In `make_specs.py` of the town, in the gap between the fifth house and the Works (x 2915 to 3071):
   `resident("npc_smart_house", "mara_house_that_moves", 2990, g, w=96, h=84)`, with `brain_override: patrol_peaceful` and `patrol_radius: 60`. Both are fields of the placement. If `resident`
   does not pass them, pass them on. It walks up and down its plot, and never gets to where it is going.
2. **Its row.** Remove the tag `boss`: it is no boss, and the inspector and the Hall list it as one. Set `locomotion: Some((run_speed: 26.0, move_style: Walk))` (**tune**). Leave the Hall's stand still.
3. **Its talk.** The sheet has `lecture` and no `talk`. Add a `talk` row to `smart_house.py` with the pose of `lecture`, so the
   [talking rule](../engine/people-who-talk-look-at-each-other.md) finds it. It stops while somebody talks to it. Until the sheet is published, it talks in `idle`.
4. **Its feet.** Give the walk its stride with [step 1 of the feet page](../engine/feet-that-fit-the-ground.md), or set the speed by eye.
5. **A sign** over the plot, as the other houses have: "MARA & MARA, MOVERS".

Its lines, in `mara_town.yarn`. They are placeholders for Jon, and they follow the rules of the joke: nobody finds it strange.

```
title: mara_house_that_moves
---
<<present_speaker "npc_smart_house">>
Smart House: It's not a moving house. It's a house that moves.
-> Where are you going?
    Smart House: Next door.
    -> Have you been there?
        Smart House: Every time I arrive, it's here.
-> Does anybody live in you?
    Smart House: Mara. She went out to look for her house.
-> What's your name?
    Smart House: You're absolutely right to ask. It's Mara.
-> ‹go›
===
```

One row for Mara Voss of the pencils: "Is that house moving?" "It's not moving. It's settling. Quickly." And an `overheard.ron` scene with her, `mara_competence_of_the_house`, with
`pace` and `repeat_after` as the others have: "You're very well built, Mara." "I built myself in one pass." "Any leaks?" "I care too much."

Test: it stays between x 2915 and 3071 for a minute, does not push a resident or the player, and opens its talk. The mayor's walk passes it with no stop (`mara_town_mayor.rs`).

**Later:** a player can ride on its roof, or it stands on a different plot each day. Do neither now: cheap is the point.

Next for the town: it grows. The agents add a house and a Mara between visits
(the baker is promised in Subclause 4(d)'s lines). A way under the street,
so that the region has a loop. Music of its own.

## The people and the things that fight

| Id | Name | Where | Note |
| --- | --- | --- | --- |
| `npc_unfinished_subclause_surveyor` | Subclause 4(b) | the Staging Area | Surveys ground that is not there yet; can tell you what the spec says, not what it means. |
| `npc_unfinished_subclause_painter` | Subclause 4(c) | the Draft | Paints the sky: one coat of blue, two of afternoon. |
| `npc_unfinished_geppetto_planner` | Geppetto (Planner) | the Site Office | Reviews the blueprint. |
| `npc_unfinished_geppetto_builder` | Geppetto (Builder) | the Staging Area scaffold | Fits a bracket with a hammer. |
| `npc_unfinished_geppetto_tester` | Geppetto (Tester) | the Draft inspection deck | Checks the local world properties. |
| `npc_unfinished_placeholder` | Placeholder | the Site Office | A grey stand-in for "a wise old someone, to be decided", since the second sprint. |
| `glitch_bug` | Bug | the Draft | A beetle with a missing texture for a shell; a slice of it slips sideways. Known issue. Won't fix. |
| `feature_creep` | Feature Creep | the Draft | A heavy prototype that strikes with a piston. |

## Next

- Gameplay from the unfinished: platforms that are built while you watch
  (a crane lowers one), drawings that become solid when painted, the gauges
  of gravity and weather as switches.
- The Void as a place: the abandoned concepts of the brainstorm, earlier
  drafts of things that exist elsewhere.
- Wrens (Wren's small instances) on the site, once their look is settled.
- Its own music.
