# Ways to start a system

**Status:** plan, 2026-12-29. Nothing is built.
**Jon asked:** "We need a dialog option to get bands to play. Effectively any in-game system needs some developer way to
trigger it that can be snuck into gameplay sometimes."
**Method:** the code was read at `88361e34c0`. Nothing was built or run. A percentage is the confidence in a statement that comes from reading.

## The idea

**One command for each system, and three doors to it.** A system publishes one authored command `<domain>.<verb>`. The same line then
works in a dialogue row, in a script or a scene, and in a list in the Developer menu. No system gets a private developer button.

This needs two new parts only: the commands that are missing, and the list in the menu.

## What can start each system today

Commands are in `docs/sdk/authored-operations.md` (generated). There is no console (95%). "Script" means `story_command` in a script and `Command` in a
scene: each published command is there at once.

| System | Runs by itself when | Command today | Developer menu | Used in a dialogue | Gap |
|---|---|---|---|---|---|
| **Bands** | the hours in `npc_lives.ron` `schedules` | **none** | only by moving the clock | no | **`band.play`, `band.stop`** |
| A song with the player | the player uses an instrument on a stage | none | no | no | none: the player starts it |
| Rain, storm | `Climates`, from the clock | `world.set_region weather_<climate> <sky>`; `free` lets go | no | no | a list row |
| Lightning | in a storm | none | no | no | not needed: `storm` makes it |
| Time of day | always | `world.wait`, `world.wait_until`, `world.advance_clock` | "Advance hour", "Advance day phase" | yes | none |
| Trains | the timetable | `world.wait_for_train`, `world.set_train_speed`, `world.change_train` | no | yes (`west.ron`) | a list row |
| Resident days | each hour | the clock | the clock | through the clock | a call to one resident: see step 1 |
| Resident journeys | their plan | `actor.travel_to`, `actor.travel_via` | "Journeys" only draws them | in scenes | none |
| Expeditions | the talk, or a day | `expedition.start`, `.join`, `.leave` | no | yes (`intro.yarn`) | a list row |
| Gatherings (hotel room 58008) | hours in `gatherings` | none | no | no | `gathering.start` |
| Offices (the mayor's hat) | hours in `offices` | none | no | no | `office.pass` |
| Poker, War, rummy, 52 Pickup | the player sits | `poker.sit`, `war.sit`, `rummy.sit`, `fifty_two.throw` | no | yes | a list row |
| Encounters | their trigger | `encounter.start`, `encounter.signal` | no | in scenes | a list row |
| Boss, again | a red switch in the Hall of Bosses (`life_switch.rs`) | none | no | no | `boss.revive` |
| Fires, set pieces | their script | `fire.*`, `set_piece.*` | no | in scenes | none |
| Room looks | the look | `look.cycle` | the art mode | no | none |
| Guards and jail | a crime | planned: `law.report` | no | planned | see [Guards and jail](../game/guards-and-jail.md) |

So the engine has the road already, and most systems are on it. Bands are the largest gap. The second gap is that nobody can run a command
without writing it in a content file.

## Decisions

1. **A command states a wish; the system decides.** `band.play` calls the band. The band still walks to the stage, claims its instruments and plays by
   the rules it has. A command never makes a body appear, and never writes music.
2. **Each command has a condition with it** (`band.can_play`), so a row can be hidden when it would do nothing.
3. **A refusal is heard.** In a dialogue the row is hidden, or the talker says no. In the menu the refusal text is shown on the row.
4. **The Developer list is data.** It holds command lines, not code.
5. **The menu does not write to the simulation.** It writes a host intent, as the day clock does (`game/ambition_app/src/menu/day_time.rs`). With another
   machine in the session it is refused, for the same reason. A dialogue row has no such limit: it goes on the narrative-input ledger.
6. A row in the story is written as story. The talker has a reason to say yes.

## Steps

Each step is one commit.

### 1. `band.play` and `band.stop`

**What there is.** A musician plays because the hour is in their window: `Play([..slots])` in `npc_lives.ron`, lowered by
`game/ambition_content_schemas/src/npc_lives/schedule.rs`. `performance_scores` picks the arrangement from the instruments in use, so a trio with one member out is already a
duo with its own music. `in_rain` is a method that goes before the windows on an observed fact (`Observation::Raining`). A call is made the same way.

**Data.**
- `BandDef` (`game/ambition_tables/assets/data/bands.ron`) stays as it is: it is for players. It has two stages only.
- In `npc_lives.ron` add `calls`, one row for each stage. A stage is a set of residents:

```ron
calls: {
    "hobford_inn": (members: ["npc_hobford_bard_mara", "npc_hobford_bard_roan", "npc_hobford_bard_sable"], hours: 3),
    "wet_whistle": (members: ["npc_frontier_pianist", "npc_frontier_drummer", "npc_frontier_bassist"], hours: 3),
    "eureka_quine": (members: ["npc_quine_freddy", "npc_quine_brian_maybe", "npc_quine_roger_tailor", "npc_quine_john_beacon"], hours: 3),
},
```

  The Twin Primes play all day, so they need no call. Three game hours are 180 seconds.
- A `Play` window gets `when_called: Some("hobford_inn")`.

**Code.**
- `life.rs`: `Observation::Called(String)`. `LifeLedger.calls: BTreeMap<String, Call>`, `Call {from: i64, until: i64}` in game minutes. The ledger is rollback state and is saved: add `calls`
  to the same rows, with an empty default.
- `schedule.rs`: for a window with `when_called`, put one method before the rain method: when the call is on, do the window's activity. Do not read the window's hours, and
  do not read its "done" fact, or a band that played tonight could not play again. Give the called activity its own task name (`<id>.called.<n>`), and
  let its end be the end of the call, not the hour in `activity_ends`.
- `band.play <stage>`: write the call. Then stop the plan of each member that can come with `LifeStop::Interrupted("called".into())`, which plans again at once.
  Refuse, with the reason, if the band plays already ("one song at a time") or if no member can come.
- `band.stop <stage>`: remove the call. In the band's own hours the band goes on: the command ends a call, not a job.
- Conditions: `band.playing <stage>` (one member is at an instrument) and `band.can_play <stage>` (not playing, and at least one member can come).
- Put the four in `ambition_npc_lives/src/performance.rs`, published as `property.rs` does. Run `operation_reference` to make the page again.

**If a member is away.**

| The member | What happens |
|---|---|
| in the room, awake | goes to the stage. The first to arrive starts, and the arrangement grows as the others sit down |
| in another room, with a `dormant_brain` | walks in and joins. If the way is longer than the call, does not come |
| in another room, without one | does not come. The band plays with one part less |
| asleep, in a fight, held by a scene, on an expedition, erased, or provoked | is not called |
| in the talk that made the call | goes when the talk ends |
| their instrument is taken by a player | rests, as today; the player has the part |
| nobody can come | the command is refused and the row is hidden |

**How it ends.** The time is over: the members finish and go back to their day. Or "That's enough." Or the story takes a member: the others go on. If a player
sits in, the player's song is not cut: the call lasts until `band.rs` says that the song is over. A player who leaves the room ends nothing; the call ends by the clock.

**The rows.** Hobford, `intro.yarn`. The three nodes have no choices now. Mara:

```
title: hobford_bard_mara
---
<<present_speaker "npc_hobford_bard_mara">>
The piano took six of us and a cart from the Gate. Worth it when the room sings back.
-> Would you play something? <<if condition("band.can_play", "hobford_inn")>>
    Mara: Now? With nobody in? ...That's the best time. Roan! Sable!
    <<command "band.play" "hobford_inn">>
-> That's enough for now. <<if condition("band.called", "hobford_inn")>>
    Mara: You're the first person ever to ask us to stop politely.
    <<command "band.stop" "hobford_inn">>
-> ‹go›
===
```

`band.called <stage>` is a fifth word: true only for a set that somebody asked for. The stop row needs it, because in the band's own hours there is nothing to stop.

| Who, node | Row | Answer |
|---|---|---|
| Roan, `hobford_bard_roan` | "Would you play something?" | "If Mara's playing, I'm playing. Mara! They want it fast!" |
| Sable, `hobford_bard_sable` | "Would you play something?" | "Give me a moment. I'll get the one that isn't the triangle." |
| Bea, `frontier_pianist` | "Play something for me?" | "Before noon? The piano isn't awake. Then again, it's never in tune either. Tom! Hattie!" |
| Hattie, `frontier_drummer` | "Play something for me?" | "I thought you'd never ask. Watch the hat." |
| Low Tom, `frontier_bassist` | "Play something for me?" | "All right. If you can't hear me, put your hand on the floor." |
| Bea, the stop row | "That's enough for now." | "Good. My feet hurt." |
| Freddy, `quine_freddy` | "Will you play one now?" | "'Will you play one now' is a fine thing to say, and we shall." |

Before the rows of the talk above, keep the lines that are there. The three Whistle nodes already have rows: add these before `‹go›`.

Tests, in `hobford_band.rs`, `eureka_quine_band.rs` and `a_player_sits_in_with_the_band.rs`: at 10:00 the inn has no music; `band.play` starts it, and the state is the arrangement of
who sits; with Sable held by a scene the state is the duet; 3 game hours later the band rests; at 18:00 a call is refused as playing; a call at 23:00, after the evening set, plays; a player who sits in at the end of
the call finishes the song; a rewind over the call gives the same tick for the first note; a save in the set loads in the set.

### 2. "Start something" in the Developer menu

- `game/ambition_content/assets/data/developer_triggers.ron`:

```ron
[
    (group: "Music",   label: "Band at the inn",      line: "band.play hobford_inn", when: Some("band.can_play hobford_inn")),
    (group: "Music",   label: "Trio at the Whistle",  line: "band.play wet_whistle", when: Some("band.can_play wet_whistle")),
    (group: "Weather", label: "Storm over Hobford",   line: "world.set_region weather_hobford storm"),
    (group: "Weather", label: "Rain over Hobford",    line: "world.set_region weather_hobford rain"),
    (group: "Weather", label: "Hobford: let it go",   line: "world.set_region weather_hobford free"),
    (group: "Tables",  label: "Poker at the Whistle", line: "poker.sit @initiator wet_whistle", when: Some("poker.can_sit @initiator wet_whistle")),
]
```

  Add one row for each climate, table, expedition and encounter that has a command. Content validation prepares each line with `CommandCatalog::prepare_line` and
  `ConditionCatalog::prepare_line`, so a wrong line fails when the content loads. Another game gives its own file, or none.
- `ambition_settings_menu`: a page "Start something" under Developer, beside the God Mode page. Its rows come from a resource, `DeveloperTriggers`, and not from
  `DevToggleId`, because the enum has a fixed `ALL`. A row whose `when` is false is grey and shows the reason.
- `game/ambition_app/src/menu/`: a press writes the host intent `AskedLine(String)` with `HostIntentWriter`. Copy the refusal of `ClockAdvance`. The simulation prepares the line,
  binds `@initiator` to the body that seat 1 drives, sets the room to that body's room, and writes `RunAuthoredCommand`.
- For agents: read `.agent/game_requests/story_line.json` (`{"line": "band.play hobford_inn"}`) beside `goto_room.json` in `game/ambition_app/src/dev/room_jump.rs`. It writes the same intent.

Tests: a press on the band row starts the band; the press is replayed after a rewind and the band is called one time; with a remote peer nothing changes.

### 3. The commands that are missing

| Command | Where | What it does | Refused when |
|---|---|---|---|
| `boss.revive <boss>` | `ambition_boss_encounter/src/life_switch.rs`: call the function that the red switch calls | the boss lives again, as in the Hall | the boss is alive, or a story placement: only a `practice` room or the Hall. A dead story boss stays dead |
| `gathering.start <gathering>` | `gathering.rs` | the next scene of the table begins now, with the members who sit there | fewer than `minimum` sit there |
| `office.pass <office>` | `office.rs` | the holder starts the walk to the next seat now | a handover is under way |

Use the names of the rows in `npc_lives.ron`. Add one list row for each.

Tests: each command has the same result as the hour or the switch that starts the system now.

### 4. Rows in the story

Put a few in, each where the talker has a reason. Default set:

| System | Who | Row and answer |
|---|---|---|
| Storm, Hobford | the salt or weather talker that the climate's own place has; default Mrs. Tallow, `valley_innkeeper` | "Do you think it'll rain?" "My knee does. The left one. Give it a minute." then `world.set_region weather_hobford rain`; the row "How's the knee?" lets it go |
| Practice boss | the Hall of Bosses guide | "Can I fight that one again?" "It would like that. It's been practising." |
| The mayor's hat | a holder, Mara Town | "Is your turn nearly over?" "It's been over for a minute. I was enjoying the hat." |

A held sky stays until something lets it go. So a row that holds one must have a row that frees it.

## The rule for new systems

Add to `docs/planning/engine/script-ports.md`, one paragraph: a system that starts by a clock or a condition publishes a command that starts it and a condition that says if it can start; and it has a row in
`developer_triggers.ron`. This is a rule for authors, not a check.

## Traps

- Do not write the call from Yarn's own system: the runner is outside rollback. `<<command ..>>` already goes through the ledger.
- A band called at 15:30 is still on stage at 16:00, when its own set begins. The two must join with no stop: when the call ends inside the window, the window's method takes the same slot.
- The inn's cue starts by the instruments in use. Do not start a cue in `band.play`.
- `band.playing` is false while the members walk. A second `band.play` then must not extend or restart the call: refuse it.
- Wren and Goose play at the inn on some evenings by their own schedules. They are not called.
- `condition(..)` takes one argument and `condition_pair(..)` two.

## Out of scope

A text console, a choice of song, tips for the band, a dance, a trigger for each part of a system, and starting a system on another player's machine.

## When it is done

The bands play when asked, in the three places, with a member away, and stop. Each system in the table has a command, or a stated reason that it needs none. The Developer list starts each of them.
