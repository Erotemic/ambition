# Springtime, the capital of the Evil dimension

**State:** seven rooms are in the game. What is under "Next" is not built.

Canon: the story repo, `docs/storylines/worlds/fascist.md` (§ Gold and Springtime; D15, D24) and <!-- cite-ok: ambition_story path -->
`characters/supreme-leader.md`. Jon chose the name, the robot artists whose work is good, and the painter who is hurt <!-- cite-ok: ambition_story path -->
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
- The city is not a place of combat (Jon, 2026-12-25; it can become one later). Guards that fight are only where Scout is
  not permitted: the Ministry of Seasons and the Flower Works.

## The rooms

```
               [the Academy]  [the Ministry of Seasons]
                               | doors
[the Gardens] ========== [the Avenue] ==== [Lower Godwin]
      | ladder                 | door
      |                  [the State Gallery]
      |                        | door
[the Flower Works] ===== [the Unacceptable Art]
```

World file `evil.ldtk`, biome `springtime`. The generator is
`game/ambition_map_assets/ambition_content/generators/springtime/make_specs.py`; Lower Godwin's west exit is in
`evil_moor/make_specs.py`. The cornices and roofs of the avenue are a second street, with two chests.

The Ministry of Seasons is the restricted zone, and the demo of guards that see. Three enforcers with the brain profile
`watching_guard` (`watches: true`) walk between filing cabinets. A guard sees only ahead, and not through a wall, a cabinet
or the walkway. Go behind them, or over them on the walkway, to the leaf that is the evidence and the autumn file. A window
leads out to the Ministry's roof.

| Id | Name | Where |
| --- | --- | --- |
| `npc_springtime_kerchief` | Dorothea Kerchief | the perspiration check |
| `npc_springtime_laurel` | Augusta Laurel | the Academy. The committed artist. |
| `npc_springtime_cartouche` | Ambrose Cartouche | the State Gallery. The art dealer who looks at where a painter stood (the lead to the gate in Art). |
| `npc_springtime_frith` | Dudley Frith | the Unacceptable Art, ninth visit |
| `npc_springtime_smudge` | Percival Smudge | beside the space on its wall |
| `npc_springtime_thorne` | Nettie Thorne | behind the last hedge, with the weed |

The look is a cartoon (Jon, 2026-12-25: the first art was "pretty plain and flat"). All of it, the paving and the skyline too,
is drawn with one pen, `authoring/toon_pen.py`: a bold contour, flat colour, a hard shade. The walls inside have no contour,
and the ink of the skyline is paler, so what is near is seen first. The pictures that are not allowed must stay the best
pictures in the city. A walk that the art draws has a block that draws nothing (`unseen` in the generator).

Art: `terrain/springtime_skin.py`, `targets/props/springtime_props.py`, `backgrounds/springtime.py`, `data/townsfolk/springtime_*.chargen.yaml`.
Dialogue: `dialogue/sandbox/springtime.yarn`, and `springtime_the_goat` in `data/overheard.ron`.

## The music

`springtime_for_fuhrer` ("Springtime for Führer", Jon's title) is two pieces in the same bars: a waltz in 3/4 in F major,
and an army's march in 6/8 in D minor, which has the same notes. Each is whole when it plays alone. The states of the cue
are the ratio: `waltz`, `facade` (the usual one), `uneasy`, `war`, `march`. A change of state moves the mix and does not
start the song again. The Gardens and the State Gallery have only the waltz, the Flower Works only the march.

In the Ministry the song follows the guards (`alert_states` in the room's binding): `facade` when they are calm, `uneasy`
when one sees Scout, `war` when one is alarmed. It goes down one level at a time after three seconds.

`springtime_autumn` ("The Autumn Left In") plays in the Unacceptable Art: one clarinet, not strict in time, and a piano. It
is the city's waltz, and it goes to the minor ending that the city cuts off. Jon has not judged it yet.

Jon (2026-12-25): "you're dancing and having a good time, but you know the army's behind the door". A march in a major key
was "triumphant", not sinister. In the usual mix the march must be heard, not only the waltz.
Jon (2026-12-26): "Springtime's waltz is perfect. It was made for springtime." Do not change it or replace it.

`world.set_region springtime war` puts the city's rooms in `war`. Nothing in the story does that yet.

## Next

- Apprentice 7 can be taken out through the Flower Works before Thursday.
- **Days for the six residents.** `npc_lives.ron` has no row for Springtime, so each one stands all day.
- A street with ordinary people in it, and a check that goes badly for one of them beside Scout.
- The Leader's residence, seen and not entered; a boss for the city.
- The city goes to war: the flag is ready, and the story is not.
