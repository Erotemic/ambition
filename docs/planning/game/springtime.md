# Springtime, the capital of the Evil dimension

Status: the first six rooms are in the game (2026-12-25). What is under "Next" is not built.

Canon: the story repo, `docs/storylines/worlds/fascist.md` (§ Gold and Springtime; D15, D24) and
`characters/supreme-leader.md`. Jon chose the name, the robot artists whose work is good, and the painter who is hurt
because his work was not in the degenerate show.

## The rules

- It is a satire of a regime that is proud of its taste. The place is pretty, and that is what is wrong with it. Jon
  (2026-12-25) did not want the red sky here: it is always a fine spring morning.
- The blossom is paper, and wire holds it on.
- The Academy's pictures are good. The Leader's are careful and small. The Unacceptable Art is the best, and everybody
  goes to see it to disapprove.
- The people are polite, cultured and complicit. A pleasant resident is not a secret friend. Show what a small act costs
  (Nettie Thorne's weed, Apprentice 7).
- The Leader does not appear. His statue has a cloth over the head.
- Only the invented mark of `evil_faction_mark.py` is used, and no real symbol. The people who disappeared are not a joke.
  The people who did not ask are.

## The rooms

```
                         [the Academy]
                               | door
[the Gardens] ========== [the Avenue] ==== [Lower Godwin]
      | ladder                 | door
      |                  [the State Gallery]
      |                        | door
[the Flower Works] ===== [the Unacceptable Art]
```

World file `evil.ldtk`, biome `springtime`. The generator is
`game/ambition_map_assets/ambition_content/generators/springtime/make_specs.py`; Lower Godwin's west exit is in
`evil_moor/make_specs.py`. The cornices and roofs of the avenue are a second street, with crawlers and two chests.

| Id | Name | Where |
| --- | --- | --- |
| `npc_springtime_kerchief` | Dorothea Kerchief | the perspiration check |
| `npc_springtime_laurel` | Augusta Laurel | the Academy. The committed artist. |
| `npc_springtime_cartouche` | Ambrose Cartouche | the State Gallery. The art dealer who looks at where a painter stood (the lead to the gate in Art). |
| `npc_springtime_frith` | Dudley Frith | the Unacceptable Art, ninth visit |
| `npc_springtime_smudge` | Percival Smudge | beside the space on its wall |
| `npc_springtime_thorne` | Nettie Thorne | behind the last hedge, with the weed |

Art: `targets/props/springtime_props.py`, `backgrounds/springtime.py`, `data/townsfolk/springtime_*.chargen.yaml`.
Dialogue: `dialogue/sandbox/springtime.yarn`, and `springtime_the_goat` in `data/overheard.ron`.

## Next

- Apprentice 7 can be taken out through the Flower Works before Thursday.
- The Ministry of Seasons inside: the offices that decide the weather.
- A street with ordinary people in it, and a check that goes badly for one of them beside Scout.
- The Leader's residence, seen and not entered; a boss for the city.
- Music of its own.
