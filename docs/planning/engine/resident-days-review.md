# The days of residents: where we do not use them

**State:** open. The faults of the review that Jon asked for (2026-12-26) are
fixed, and steps 1 to 9 of its order of work are done (2026-12-27). This page
keeps what is left.
**Owners:** [Radiant NPC planning](radiant-npc-planning.md) (the design),
[Author a resident routine](../../authoring/npc-routines.md) (the guide),
[Residents](../../systems/npc-lives.md) (what the system does now).
**Works in:** `game/ambition_content/assets/data/npc_lives.ron`.
**Tests:** `game/ambition_app/tests/residents_keep_their_windows.rs`. Each new
day adds a test there: the window happens in its hours, or the street is empty
at night. A test that only looks at how a resident sets off does not find a walk
that is too long or a door that does not let the body through.

One day is 1,440 s, so **one hour of the day is 60 s of play**. A resident with
`walks_to_town` walks 90 px/s: 5,400 px in an hour.

## Towns with no days

About 770 character IDs are placed outside the Halls. **69 have a day.** An
animal or a story placement is in these counts.

| Map | Placed | With a day | Do the others need one? |
|---|---|---|---|
| Fantasy | 68 | 21 | Hobford is done. Brackenford is not |
| Frontier | 61 | 16 | Yes: Dry Dock and the siding |
| Math | 60 | 17 | The hotel and the town street are done. The rest are a few |
| Pirates and ninjas | 42 | 0 | Yes: the village and the tavern |
| Business | 37 | 3 | Yes: only Sybil & Associates has hours |
| Science | 36 | 6 | A few |
| Evil | 27 | 3 | A few in the castle |
| Art, Magical | 22, 25 | 0 | A few |
| History | 152 | 0 | No. They are exhibits, one to a niche |

Start with the ninja village and the tavern, and then Brackenford. Do not give
a day to a person whose scene needs them in place. Use `active_after_flag` or
`away_between` for them. One agent at a time writes an `.ldtk` file.

## Residents do not climb ladders

The navigation of a walking body has slopes, stairs, hops and drops, and no
ladder. A resident whose way goes by a ladder stands and waits
(`ErrandSight::Waiting`), and an unseen one crosses it, because an unseen
journey reads only the doors. The review asked for watches at the gate of Castle
Godwin. The only way up to the gatehouse is a ladder, so the two watchmen keep
the porter's desk at its foot.

**To do:** add a ladder leg to `NavLegKind`
(`crates/ambition_platformer2d_core/src/navigation.rs`), proposed where a
climbable region joins two surfaces, or a surface and an exit in the floor or the
ceiling. Then a body that arrives in a shaft must climb out of it. **Test:**
Osgood walks from the kitchens to the gatehouse and back, in view.

## Parts that content uses little

| Part | Used by |
|---|---|
| News that passes between friends | one story: Rusk tells Tallow about Garrett |
| `gatherings` (a table with a scene) | the party's supper, the calculator joke |
| `expeditions` | the party's salt mine trip |
| `weekdays` | Wren |
| Lives that observe `Knows` or `WitnessedHarm` | nobody. A witness's day does not change |

## Done when

- Each town in the table that needs days has them, and its streets are nearly
  empty at 23:00.
- A resident goes up and down a ladder.
