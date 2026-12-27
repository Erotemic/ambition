# The days of residents: who has one

**State:** done (2026-12-27). The seven faults of the review that Jon asked for
(2026-12-26) are fixed, and its nine steps are done. [Done when](#done-when)
has the proof of each line. This page keeps who has a day, and what a new day
must do.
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

A resident that goes home needs a bed there: a place with `beds` in
`npc_lives.ron`, a bed in the room, and the `sleep_start`, `sleep` and `wake`
rows in the sheet. Without a bed, the resident stands in the room all night. Add
the room to `LODGINGS` in the tests.

## Who has a day

About 770 character IDs are placed outside the Halls. **116 have a day.** An
animal or a story placement is in these counts.

The review said which maps need days. Its words for two of them are:
Science "two scientists and the band", and Evil "watches, a complaints office that
closes". Both are done.

| Map | Placed | With a day | The others |
|---|---|---|---|
| Fantasy | 68 | 26 | Hobford and Brackenford are done. The rest stand on a road or in a story |
| Frontier | 61 | 26 | The capital, Dry Dock, Clinker and the siding are done. The rest are the train crews, the guards and the story's cast |
| Pirates and ninjas | 42 | 18 | The port and the village are done. The cove, the dojo of the raiders and the voyage are scenes |
| Math | 60 | 17 | The town street and two hotel rooms are done. The rest stay in their rooms |
| Business | 37 | 14 | The plaza, the offices and the shops are done. The loop does not end, and the staff of Associates upstairs are placed twice |
| Science | 36 | 6 | Nikobolt, Coulomba and the four of the band. The rest stay in their labs |
| Evil | 27 | 3 | Osgood and Dunmore, the two watches of the castle gate, and Mudge at the complaints office. The rest are guards and prisoners |
| Art | 22 | 3 | Pablo and Rob Boss go in to the studio, and Crow to the library. The rest have a scene in place |
| Magical | 25 | 2 | Fred and Theo share the pond and the cottage. The rest have a scene in place |
| History | 152 | 0 | Exhibits, one to a niche |

Do not give a day to a person whose scene needs them in place, or whose ID is
placed in more than one room. Use `active_after_flag` or `away_between` for the
first. One agent at a time writes an `.ldtk` file.

## Done when

Each test is in `residents_keep_their_windows.rs`.

- **Each window with a `requires` happens on an ordinary day.** There are
  thirteen, and each has a test that lets the day run and reads the fact:
  Mutton's wool, Rima's bread, Nell's roll, Purl's thanks, Rusk's flour, Kit's
  parts, Goose and Anvil at the pond (two), Goose's call, Gherkin's vegetables
  and his cabbage, Tuppence's order, and Merritt's housing. The mayor and Oiler
  have a day only after their part of the story, so the cabbage and the housing
  start from a save that has it.
- **At any hour, a town room that you enter looks as if it was busy before you
  came.** The six `a_room_is_busy_before_you_came_…` tests take each of the 24
  hours. At each hour Scout goes into four to nine rooms where people are, in
  seven maps. In two seconds somebody there works, sits, plays, walks or sleeps.
  `the_band_is_at_its_instruments_when_the_door_opens` is the case that the
  review found. `a_home_is_busy_before_you_came_in_the_evening_and_at_night`
  and `hypatia_is_busy_at_the_telescope_before_you_came_at_night` go to the rooms
  where people live: a flat, a lodging, the castle kitchens, the pond cottage and
  the two observatories.
- **At 23:00 the streets of Hobford, Math Town and the capital are nearly empty,
  and the beds are not.** `the_street_of_hobford_is_empty_at_eleven`,
  `the_street_of_math_town_is_empty_at_eleven`,
  `the_streets_of_the_capital_are_empty_at_eleven`,
  `the_shops_of_the_capital_have_no_keeper_at_eleven`, and
  `the_beds_of_hobford_are_not_empty_at_eleven`. Each lodger of the other towns
  has a bed also. The three `the_lodgers_of_each_town_are_in_bed_…` tests go
  through 26 rooms before midnight, after midnight and until four, and each
  lodger sleeps in a bed.

## Parts that content uses little

| Part | Used by |
|---|---|
| News that passes between friends | one story: Rusk tells Tallow about Garrett |
| `gatherings` (a table with a scene) | the party's supper, the calculator joke |
| `expeditions` | the party's salt mine trip |
| `weekdays` | Wren |
| Lives that observe `Knows` or `WitnessedHarm` | nobody. A witness's day does not change |
