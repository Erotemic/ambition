# Ways to start a system

**Status** The local Developer menu, the command file and the dialogue choices are in the game.
The [command reference](../../sdk/authored-operations.md) gives the parameters.

## Use the same command

Select **Developer → Start something**. The rows come from
`game/ambition_content/assets/data/developer_triggers.ron`. A row can show a
reason why its command cannot run. In a local development session the file
`.agent/game_requests/story_line.json` also accepts one request. For example, use
`{"line":"band.play hobford_inn"}`. The game removes the file when it takes
the request. Both inputs bind `@initiator` to the primary seat on the simulation
tick. The developer controls refuse requests in a session with remote peers.

- `f385d8a6a4` added band requests. Ask a musician to call the band or to stop
  it. A second call during the walk cannot extend the first one. See
  `hobford_band::a_morning_request_brings_the_band_to_the_stage_once`.
- `9669a2362b` added the table request, the early transfer of an office and
  a repeat of a practice boss. A story boss stays dead. See the tests in
  `mara_town_mayor` and `the_hall_of_bosses_has_its_own_bosses`.
- `a53f8c7227` added the list and the request file. The list also covers
  climates, trains, expeditions, card tables and encounters. Ask Mrs Tallow
  for rain or to let the local weather resume. Ask the Kernel Guide for
  practice. Ask a mayor to pass the hat.
- The day controls already change the hour. A request for a storm includes
  lightning. The player starts a song by using an instrument. Journeys,
  fires, set pieces and room looks have commands in the reference.

## A raid from the wheel

In **Encounters**, use **Voyage / go raiding from the ship** aboard
`pvn_voyage_ship` after the story. This sets `voyage_raiding`, as Roo does.
The trip includes the approach, the next fight and the return. To start
only the fight in `pvn_voyage_raid`, select **Voyage / defend the Thrasher**
or **Voyage / board Musgrave**. See `e07a7b8759` and the
[ship checks](../game/badelys-ship-flies.md).

## Decisions

1. **A command states a wish; the system decides.** `band.play` calls the band. The band still walks to the stage, claims its instruments and plays by
   the rules it has. A command never makes a body appear, and never writes music.
2. **Each command has a condition with it** (`band.can_play`), so a row can be hidden when it would do nothing.
3. **A refusal is heard.** In a dialogue the row is hidden, or the talker says no. In the menu the refusal text is shown on the row.
4. **The Developer list is data.** It holds command lines, not code.
5. **The menu does not write to the simulation.** It writes a host intent, as the day clock does (`game/ambition_app/src/menu/day_time.rs`). With another
   machine in the session it is refused, for the same reason. A dialogue row has no such limit: it goes on the narrative-input ledger.
6. A row in the story is written as story. The talker has a reason to say yes.

## Verification

A headless check of the menu action at `1640a3d958` gave the local seat
seven coins. The balance went from zero to seven with and without a rewind.
Both ends of a loopback peer session refused the same row. The check used
`AskLine::choose` and the session ledger. Keep the refusal at the time of
the press even if the menu already shows the row as unavailable.

A headless check at `e07a7b8759` sent `band.play` and `band.stop` through
the host request queue at 08:00. The Wet Whistle trio, Quine and the
Hobford inn band played and stopped. Each group could play again with one
member absent. The check read each instrument or performance seat. The seated guests
in room 58008 spoke after a host request (`343759b6b0`).

The [script ports](script-ports.md#start-a-system-on-request) page gives the rule for new systems.
