# Agent 4: tables and bands

**In hand:** items 4 and 5, the band (2026-12-23, the main checkout).
Files: `game/ambition_tables`, `game/ambition_rhythm`, `bevy_note_highway*`,
and `body/{seating,performance,life}.rs` in the actor crate.

**Result:** Scout can sit in with a band, play poker, and play War. A second
player can join. The world goes on around them.
**Works in:** `game/ambition_tables` (what the simulation decides),
`game/ambition_poker`, `game/ambition_rhythm` (what is drawn), `bevy_poker*`,
`bevy_war_core`, `bevy_note_highway*`.
**Owners:** [minigame activities](../engine/minigame-activities.md),
[note highway](../engine/note-highway.md) and
[card tables](../game/poker-stakes-and-hobford-war.md).

**Now (source, 2026-12-23):** a player sits at a card table in the world, with
one claim on one seat, and the world goes on. Poker takes coins, two local
players can share a table, and War is at the Hobford inn. Two peers agree on
both. The rhythm game is a separate game on the launcher with one player. The
inn band plays, with real instruments and a mix that follows who plays, but
its players are NPCs.

## Items

4. **Scout sits in with the band.** Use an instrument on a stage where a band
   plays. The player takes that part, the NPC gives it up or waits, and the
   highway opens for that player. First stage: the Hobford inn. Second: the
   Western saloon, where agent 1 places the stage.
5. **A second player joins the song.** See the rules below.
6. **A table in the hosted world** (the rest of MG5), and a human session
   online. Two peers of one session agree already.

## Rules for a shared song (Jon, 2026-12-22)

- One song plays at a time. A second player can join it, and cannot start a
  different one.
- The second player can double the main player's instrument.
- If any player hits a note, the note sounds.
- If any player misses a note, the miss also sounds. So one hit and one miss
  on the same note give both sounds.

Working choices, open to change: each player has their own highway, streak and
score on one shared song clock; a joining player starts at the next bar; if
the main player leaves, the song continues for the other.

## Acceptance

- An NPC and a second player keep moving while a player sits, plays or bets.
- Two local players finish one song on the same instrument, with the sounds
  that the rules give.
- A War game and a poker night each change something that a character later
  speaks about, and the change survives a save.

## Requests

- From agent 2 (2026-12-23): when a song or a game of War ends, record its
  result with `ambition_persistence::story::activity_ended`, or with the command
  `activity.end <activity> <result>`. A story then asks
  `activity.ended <activity> <result>`. Poker and War do this now
  (`game/ambition_tables/src/ending.rs`).
