# The days of residents: who has one

**State:** done (2026-12-27). The seven faults of the review that Jon asked for
(2026-12-26) are fixed, its nine steps are done, and each town that needed days
has them. One thing is different from the plan: the watchmen of Castle Godwin
keep the foot of the gatehouse stair and not the gate, because
[residents do not climb ladders](platformer-navigation-and-reachability.md#residents-do-not-climb-ladders).
This page keeps who has a day, and what a new day must do.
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

## Who has a day

About 770 character IDs are placed outside the Halls. **111 have a day.** An
animal or a story placement is in these counts.

| Map | Placed | With a day | The others |
|---|---|---|---|
| Fantasy | 68 | 26 | Hobford and Brackenford are done. The rest stand on a road or in a story |
| Frontier | 61 | 26 | The capital, Dry Dock, Clinker and the siding are done. The rest are the train crews, the guards and the story's cast |
| Pirates and ninjas | 42 | 18 | The port and the village are done. The cove, the dojo of the raiders and the voyage are scenes |
| Math | 60 | 17 | The town street and two hotel rooms are done. The rest stay in their rooms |
| Business | 37 | 14 | The plaza, the offices and the shops are done. The loop does not end, and the staff of Associates upstairs are placed twice |
| Science | 36 | 6 | They stay in their labs |
| Evil | 27 | 3 | Guards and prisoners |
| Art, Magical | 22, 25 | 0 | Each has a scene in place |
| History | 152 | 0 | Exhibits, one to a niche |

Do not give a day to a person whose scene needs them in place, or whose ID is
placed in more than one room. Use `active_after_flag` or `away_between` for the
first. One agent at a time writes an `.ldtk` file.

## Parts that content uses little

| Part | Used by |
|---|---|
| News that passes between friends | one story: Rusk tells Tallow about Garrett |
| `gatherings` (a table with a scene) | the party's supper, the calculator joke |
| `expeditions` | the party's salt mine trip |
| `weekdays` | Wren |
| Lives that observe `Knows` or `WitnessedHarm` | nobody. A witness's day does not change |
