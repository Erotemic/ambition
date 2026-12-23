# Agent 4: tables and bands

**In hand:** item 1, sit down without a stop (2026-12-23, the main checkout).
Files: `game/ambition_poker`.

**Result:** Scout can sit in with a band, play poker, and play War. A second
player can join. The world goes on around them.
**Works in:** `game/ambition_poker`, `game/ambition_rhythm`, a new War rules
crate, `bevy_poker*`, `bevy_note_highway*`.
**Owners:** [minigame activities](../engine/minigame-activities.md),
[note highway](../engine/note-highway.md) and
[card tables](../game/poker-stakes-and-hobford-war.md).

**Now (source, 2026-12-22):** poker opens from a line in the Western saloon,
and it stops the world for everyone. The rhythm game is a separate game on the
launcher with one player. The inn band plays, with real instruments and a mix
that follows who plays, but its players are NPCs. War does not exist.

The final boss and his show are on main (2026-12-23), so the note highway
crates and `game/ambition_rhythm` are free to change.

## Items

1. **Sit down without a stop.** One claim on one seat, for all activities
   (MG2). The body stays in the world and can be hurt. A hit stands it up.
   Poker is the first user.
2. **War at the inn.** A small rules crate with a seeded deck, then a table in
   Hobford with the adventurers. The first table has no stakes.
3. **Poker with stakes, for the story.** The buy-in and the winnings use the
   wallet that bodies already have. Then two local players at one table (MG3).
   The saloon outing needs a named result: who won the last hand.
4. **Scout sits in with the band.** Use an instrument on a stage where a band
   plays. The player takes that part, the NPC gives it up or waits, and the
   highway opens for that player. First stage: the Hobford inn. Second: the
   Western saloon, where agent 1 places the stage.
5. **A second player joins the song.** See the rules below.
6. **Poker and War in a peer session** (MG4, MG5), after the local ones.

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
  `activity.ended <activity> <result>`. Poker does this now
  (`game/ambition_poker/src/in_world.rs`).
