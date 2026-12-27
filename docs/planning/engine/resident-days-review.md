# The days of residents: faults, and where we do not use them

**State:** open. Jon asked for this review on 2026-12-26.
**How sure:** all of it is read from source, the data and the maps. Nothing was
run. Each fault has a confidence. Write the test first. If it passes without
the fix, delete the fault from this page.
**Owners:** [Radiant NPC planning](radiant-npc-planning.md) (the design),
[Author a resident routine](../../authoring/npc-routines.md) (the guide).
**Works in:** `game/ambition_content/assets/data/npc_lives.ron`,
`game/ambition_content_schemas/src/npc_lives/schedule.rs`,
`crates/ambition_npc_lives/src/life.rs`.

One day is 1,440 s, so **one hour of the day is 60 s of play**. A resident with
`keeps_to_its_tasks` walks 40 px/s: 2,400 px in an hour.

The planner is sound. A resident plans, claims a seat, crosses rooms, is talked
to and goes on. The faults are in the hours that we wrote, in how a window ends,
and in what a resident does between two walks.

## Faults

| ID | Severity | Fault | Confidence |
|---|---|---|---|
| D1 | medium | Some walks take longer than their window, so the visit never happens | 92% |
| D2 | medium | A resident who goes to bed after midnight does not go to bed the next night until midnight | 92% |
| D3 | medium | When you open a door, the residents there start their hour from the beginning | 90% |
| D4 | medium | Most residents stand still for almost all of the day | 97% |
| D5 | low | A new hour cancels a task that is under way, and the greeting is said again | 88% |
| D6 | low | The Wet Whistle's trio and the Twin Primes stop after six hours | 90% |
| D7 | low | A rest moves the clock and no traveler | 85% |

### D1. Walks that are longer than their window

The lengths are the shortest way through the doors, across plus down. A walk in
an unloaded room takes more (`travel_seconds` adds slack), so these are the best
case.

| Walk | Length | Time | Window | Result |
|---|---|---|---|---|
| Mutton, flock to Purl's stall (`wool_to_purl`) | 8,214 px | 3.4 h | 8 to 10 | never arrives in time |
| Rima, stall to Merritt (`took_merritt_his_bread`) | 3,028 px | 1.3 h | 14 to 15 | never |
| Nell, platform to Rima (`had_a_roll`) | 2,628 px | 1.1 h | 12 to 13 | never |
| Purl, stall to Kit (`thanked_kit`) | 2,407 px | 1.0 h | 12 to 13 | never, and Kit leaves for Temper's at 12 |
| Mutton, inn to bothy (`home_to_the_bothy`) | 7,453 px | 3.1 h | 20 to 21 | in bed after 23:00, and after midnight if the slack is large, which starts D2 |
| Mutton, flock to inn (`by_the_inn_door`) | 6,324 px | 2.6 h | 17 to 20 | about 20 s at the inn |
| Rusk, mill to inn (`delivered_flour`) | 4,106 px | 1.7 h | 10 to 12 | arrives with 17 s left |

A journey under way is not cut by a new hour. So Mutton walks to Purl's, finds
the window closed, says nothing, and walks back. The overheard scenes that need
these pairs do not play either (`overheard.ron`: Mutton and Purl; Purl and Kit).

`hobford_residents_keep_their_days.rs` does not see this. It starts the day in
the window and checks that the resident sets off.

**Fix, in the data:**

1. Add a brain preset `walks_to_town` in `character_catalog.ron`: a copy of
   `keeps_to_its_tasks` with `speed` and `trot_speed` 90. Use it as
   `dormant_brain` **and** as the placement's `brain_override` for each resident
   who walks between rooms. A live body keeps the brain that it has, so one
   without the other changes the pace at the door. Goose, Anvil and Wren keep
   `goes_on_its_way` (150).
2. `thanked_kit`: hours (10, 12). End `opened_stall` at 10. Kit is at his bench
   from 8 to 12.
3. `by_the_inn_door`: hours (16, 19). `watched_the_flock` ends at 16.
   `home_to_the_bothy`: hours (19, 21).
4. `took_merritt_his_bread`: hours (13, 15). `morning_rolls` ends at 13. Nell's
   roll is at 12 to 13 and Rima must be at the stall for it.

At 90 px/s the longest walk with a window, Mutton's to Purl, takes 1.5 h of 2.

**Test:** for each row above, start the day one hour before the window with
`DormantJourneyPace` at 1, let the window pass, and assert that the window's
fact is `true` in the ledger.

### D2. The night after midnight

A `Sleep` window sets its own fact when the sleep ends. Each day's facts are
cleared on the first plan of the day. A body that lies down at 21:00 makes no
plan at midnight (it is `Doing::Sitting`), wakes at 5:00, sets `slept`, then
plans and clears it. That night works.

A body that plans after midnight has already cleared the day. It wakes at 5:00
and sets `slept` for the **new** day. At 21:00 `Ne("slept", true)` fails, no
window is open, and the resident goes to `otherwise`: Kit stands in his room,
Goose on the river bank, Mutton in the meadow, Jean in her kitchen. At midnight
the fact clears and the resident goes to bed, so the next night is the same.

It starts when you enter the room, load a save or talk to the sleeper between
midnight and morning. It touches Kit, Goose, Agnes, Anvil, Mutton and Jean: each
resident who has a bed.

**Fix:** in `Window::lower`'s caller (`Schedule::lower`), do not add the
`Ne(id, true)` condition for an `Activity::Sleep` window. Its end hour already
limits it (`activity_ends`). Set `holds.sleep` to 12.0, so that the end hour
always decides: Agnes and Jean have a 9 h night and `sleep` is 8 h.

**Test:** start at 1:00 in `hobford_rented_home`. Run to 21:30 of the same day.
Kit holds `kit_bed`. Control: start at 20:00.

### D3. The room wakes when you walk in

`catch_up` returns early for a life with a schedule (`retrospective: false`). It
plans and does not place the body. A resident with no journey is built at its
authored placement. So at 19:00 you open the door of the Drover's Rest and see
the band walk to the stage. At 2:00 Kit gets into bed as you come in.

**Fix:** place the body where its hour has it.

1. In the `!retrospective` arm of `catch_up`, after `replan`, take each leading
   `go_to` step whose place is in this room and finish it. Use the resolver of
   `carry_out` (`seat_place`, then `contact:approach`, then `place_named`), not
   `place_named` alone: move those lines to one function that both call. Resolve
   an `@anchor` whose room is this room too. Stop at the first step that is not
   a `go_to`, or whose place is in another room.
2. Set `put_at` to the last place. `put_returning_lives` puts the feet there in
   the same tick. The claim and the seat begin on the next tick by the normal
   path, behind the room's fade.
3. Do this for a **new** life too. `attach_lives` gives `Life::new` with
   `returning: false`, so a first visit has the same fault. Set `returning` for
   a life that is attached in the tick that its room is published. A life that a
   story flag turns on in a live room must walk.
4. A body on a journey is not touched. That arm already runs first.

A portable instrument needs no special case: the performer stands at the
station and takes it if it is in reach.

**Test:** enter `hobford_plough` at 19:00. After 30 ticks Mara and Roan have a
`FurnitureUse`. Control: Goose, who arrives by the door, still walks.

### D4. Residents stand still

These are the hours in a day in which a resident who is awake does something
that you can see (works, sits, plays, or holds a pose at the end of a visit).
Walks are not counted.

| Residents | Awake | Doing something |
|---|---|---|
| Temper, Oiler and Fia, Tare, Widdershins | 24 h | 0 |
| Jean | 15 h | 0 |
| Purl, Tuppence, Rusk, Rima, Nell, Merritt | 24 h | 0.25 h (15 s) |
| Agnes, Mutton | 15 to 16 h | 0.25 h |
| Anvil, Gherkin | 16 h, 24 h | 0.35 h, 0.5 h |
| Kit | 16 h | 0.95 h |
| The five of the adventuring party | 24 h | 1.3 h |
| Goose | 17 h | 5.3 h |

Two causes. `Visit` with `remain` is a place to stand. And each window happens
once: Kit's morning is 4 h long, he repairs for 21 s of it (`holds.work` 0.35),
and stands at the pickup for the rest.

**Fix, in two parts:**

1. **Work and Sit last.** Add `lasts: bool` (default `false`) to `Window`. When
   it is set, `prepare_life` puts the task in `activity_ends`, as it does for
   `sleep` and `play`, and the task's length is the time to the end of the
   window. `carry_out` uses `activity_length` for `WORK` as it does for `SIT`.
   The duration comes from the end hour alone when `lasts` is set, not from
   `holds`. Set it for Kit's two repair windows, both fishing windows, and
   Goose's stool. This needs D5.
2. **A round of the shop.** Add `Activity::Round(Vec<(String, String)>)`: places
   and the row to play at each, for example
   `Round([("$counter", "interact"), ("tuppence_shelf", "think")])`. Lower it to
   `go_to`, then a new timed verb `tend` (`holds.tend: 0.12`, 7 s), for each
   place, and repeat the list until the steps fill an hour: 4 passes are enough.
   The next hour's plan starts it again, so it needs no counter and no new
   state. `tend` takes its row from the step, so `activity_pose` must read the
   row by task before it reads it by verb. Do not set the window's fact.

   Give a round to Temper, Tuppence, Gherkin, Purl, Rusk, Rima, Merritt, Nell,
   Tare, Oiler, Fia, Agnes and Jean. Use the props that their rooms already
   have. Two or three places each, 80 to 300 px apart. Change `Visit("$x")`
   with `remain: "$x"` to a round. Use only rows that the body publishes.

**Test:** Tuppence, 8:00 to 9:00: she stands at two places and plays both rows.
Kit, 9:00 to 11:00: he works for more than 100 s.

### D5. The hour cuts a task

At a new hour `live_lives` makes a new plan unless the body sits or plays. A
hold that ends exactly on the hour is settled. One that ends 2 s later is lost
with its effect. `linger` is the step that sets a visit's fact, and it comes
after the greeting. So a visitor who arrives in the last 18 s of an hour says
the line, is cut, walks nowhere, and says the line again.

**Fix:** a hold of half an hour or less finishes before the new plan. In the
`new_hour` test, add: `life.doing` is not a `Holding { until }` with
`until > now` whose verb has `holds` of 0.5 or less, or whose task is in
`activity_ends`. `planned_in` keeps the old hour, so the plan is made on the tick
after the hold ends. `rest` (1 h) is still cut, so the scientists keep their
hours.

**Test:** put Gherkin at the inn 8 s before 12:00. `vegetables` is said once and
`delivered_vegetables` is true.

### D6. Bands that stop

`holds.play` is 6 h. `whistle_*` has a window of 12 h with the comment "from noon
to midnight", and `twin_*` a window of 24 h with "do not stop". After six hours
in the room the set is done and each player goes to `remain`. Six hours is 6
minutes of play.

**Fix:** set `holds.play` to 24.0. The end of the window already limits it.

### D7. A rest leaves travelers where they were

`jump_clock` changes the clock. A journey is measured in ticks, so a resident
halfway home at 20:00 is still halfway home after "rest until morning", and the
people who were at work at 17:00 are at work at 5:00.

**Fix:** after a jump of one hour or more, finish each journey that is not live
and that the skipped time covers. `advance_dormant_journeys` has the step to use:
run it with the skipped seconds. Then call `start_dormant_lives` for the last
hour that was skipped, and finish those journeys too, so that people are home in
the morning. Do it in the tick of the jump, so that a rewind repeats it.
An expedition keeps its own deadlines: do not advance its members.

## Where we do not use it

About 680 people and animals are placed outside the Halls. **49 have a day.**

| Map | People | With a day | Do they need one? |
|---|---|---|---|
| Fantasy | 68 | 21 | Hobford is done. Brackenford is not |
| Frontier | 61 | 10 | Yes: Dry Dock, the siding, six capital shops |
| Math | 56 | 11 | **Yes: none of the 11 is in the town.** All are two hotel rooms |
| Business | 36 | 0 | Yes: an office has hours |
| Science | 35 | 6 | Yes: two scientists and the band |
| Evil | 27 | 0 | Yes: watches, a complaints office that closes |
| Pirates and ninjas | 39 | 0 | The village and the tavern |
| Art, Magical | 21, 25 | 0 | A few |
| History | 150 | 0 | No. They are exhibits, one to a niche |

Counts are of character IDs, so an animal or a story placement is in them.

The parts of the system that shipped content uses once or not at all:

| Part | Used by |
|---|---|
| News that passes between friends (`resident.learn`, `resident.tell`) | **nobody.** No line of dialogue or scene calls it |
| `people` (what a resident knows, and family) | 4 rows, 1 fact, and no dialogue asks for the fact |
| `in_rain` | Gherkin. The town of Math has rain and six people who walk in it all night |
| `weekdays` | Wren |
| `gatherings` (a table with a scene) | the party's supper, the calculator joke |
| `expeditions` | the party's salt mine trip |
| Lives that observe `Knows` or `WitnessedHarm` | nobody. A witness's day does not change |
| Seats | 14 seats in 2 rooms. The maps have 122 chairs, stools and benches, and **Scout cannot sit on the others** |
| Beds | 6 residents. Beds for Purl, Rusk, the mayor, Oiler, Fia and Galwah are drawn and nobody sleeps in them |

## Order of work

Each step is one commit.

1. **D6, D2 and D1.** Data and one condition. Small, and they repair days that
   are already written.
2. **D5, then D3.** Both are in `life.rs`.
3. **D4.** The rounds change how each town feels more than any new resident.
4. **Beds that exist.** Purl in `hobford_tailor_home`, Rusk in
   `millstream_mill`, Widdershins in `hobford_mayor_home`, Oiler and Fia in
   `frontier_capital_workshop`. Name the bed in the map if it has no name, add it
   to the place's `beds`, and replace the night's `Visit` with `Sleep`. The body
   needs `sleep_start`, `sleep` and `wake` and a head landmark: check its sheet,
   and publish it again if it has none. Mrs. Tallow has no bed: leave her.
5. **Seats without a list.** A chair prop that publishes `contact:approach` and
   `contact:seat` is a seat, as a bed prop is a bed (`bed_points`). Its focus is
   the point 40 px in front of it. `seats` stays for a seat that has a table.
   Residents still need the row in `seated_rows`.
6. **Math Town's day.** Peggy, Victor, Data Lovelace, Olivia, Leib Knives and
   Hypatia Prime roam one street for 24 h. Give each a round on the street by
   day, the café for an hour, `in_rain` to the café (climate `math_town`), and a
   door to go in by at 21:00. A home that has no room is an anchor in
   `math_hotel_lobby` or the surveyors' office. Emmy and Erdish keep the café.
7. **The capital's shops.** Clothier, landlady, tinsmith, shopkeeper, bookseller
   and potter stand at a counter all night. Copy `tare_day`: a round of the shop,
   one errand to another shop, home at 19:00. Each has a bill for breakages, so
   a shop with no keeper is one where nobody sees you: `tare_day` uses that on
   purpose.
8. **Evil, Business, Science.** Watches at the castle gate (two shifts, one body
   each), office hours at the complaints office and at Sybil & Associates, and a
   home for Nicholas and Coulomba: at night both now stand at the lab door.
9. **News.** Give it one real story: a witness in Hobford learns `news.<fact>`
   from a scene, and a friend's greeting changes after they meet. The inn is the
   place where they meet, so do it after D1. Take the fact from the story
   repository. Add the relationships that the
   story has written down first: Mrs. Tallow and Rusk are `Family`, Gherkin and
   Widdershins are `Rival`.

Do not give a day to a person whose scene needs them in place. Use
`active_after_flag` or `away_between` for them. One agent at a time writes an
`.ldtk` file.

## Done when

- Each window with a `requires` happens on an ordinary day.
- At any hour, a town room that you enter looks as if it was busy before you
  came.
- At 23:00 the streets of Hobford, Math Town and the capital are nearly empty,
  and the beds are not.
