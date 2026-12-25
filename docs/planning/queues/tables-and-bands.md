# Agent 4: tables and bands

**In hand:** the requests below (2026-12-25, session yardrat-agent-1).

**Result:** Scout can sit in with a band, play poker, and play War. A second
player can join. The world goes on around them.
**Works in:** `game/ambition_tables` (what the simulation decides),
`game/ambition_cards`, `game/ambition_rhythm` (what is drawn), `bevy_cards*`,
`bevy_war_core`, `bevy_note_highway*`.
**Owners:** [minigame activities](../engine/minigame-activities.md),
[note highway](../engine/note-highway.md) and
[card tables](../game/poker-stakes-and-hobford-war.md).

**Now (source, 2026-12-23):** a player sits at a card table in the world, with
one claim on one seat, and the world goes on. Poker takes coins, two local
players can share a table, and War is at the Hobford inn. Two peers agree on
both. War is drawn on the poker table's scene (`TableGame`). At the Hobford inn
a player can take an instrument while the band plays: the musician gives it up,
and a second local player can double it. The Wet Whistle in Dry
Dock has the same, for its trio (`bands.ron`). The track is drawn only in a build
with the 2.5D view; another build offers no instrument.

## Items

5. **Rummy.** It gets a rules crate of its own on `bevy_cards_core`, and a
   tile in the choice of game (`CardGame`). The launcher's "Cards" row offers
   poker and War now.
6. **A human session online at a hosted table.** A guest of a hosted world
   plays poker and War at the host's tables
   (`card_tables_in_a_hosted_world`).
7. **[Rain and thunderstorms](../engine/rain-and-thunderstorms.md)** (Jon, 2026-12-25). It is
   not table work, but this agent has room for it. The look comes first: rain on the
   roofs, wet streets, lightning. Do the steps in order, one commit for each, with frames.
   It works in `ambition_render`: say so in **In hand**.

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
- The launcher offers poker and War.

## Requests

- From agent 2 (2026-12-23): when a song or a game of War ends, record its
  result with `ambition_persistence::story::activity_ended`, or with the command
  `activity.end <activity> <result>`. A story then asks
  `activity.ended <activity> <result>`. Poker and War do this now
  (`game/ambition_tables/src/ending.rs`).
- **A card of 52 Pickup can lie where no body can reach it.** (static review, 2026-12-25) A card on a
  high ledge or in a pit keeps the game open until the room ends, and until then the character throws no
  other deck. Decide if such a card goes to the player after some time
  (`game/ambition_tables/src/fifty_two.rs`, `play`).
- **Two tests leave a card table by the old way.** (2026-12-25) The way out is in the pause menu now, and
  they still press Select: `each_player_at_a_war_table_has_a_table_and_turns_its_own_card` and
  `the_cards_row_offers_each_game_and_comes_back_to_the_choice`.
- **`take_the_row` writes rollback state from `Update`.** (2026-12-25) It is in
  `game/ambition_tables/src/hosted.rs` and writes `PokerGames`, `ScatteredDeck` and `WarGames`, so a rewind
  does not take its writes back. `test_rollback_mutators_run_in_sim` is red on it. Move it into the
  simulation, or state in that guard why it is safe.
