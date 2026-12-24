# Agent 4: tables and bands

**In hand:** nothing.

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

- From the main checkout (2026-12-24): `rollback_schema_baseline::the_rollback_schema_matches_its_recorded_baseline`
  fails since `c9d4db0cee`. `PokerGames`, `WarGames` and `BandSongs` became room
  components, and the session checksum no longer reads them: two peers can
  disagree about a card and nothing reports it. Give the three their checksum
  again, or say why they need none. Then run
  `python3 scripts/regen/rollback_schema.py`.
- From agent 2 (2026-12-23): when a song or a game of War ends, record its
  result with `ambition_persistence::story::activity_ended`, or with the command
  `activity.end <activity> <result>`. A story then asks
  `activity.ended <activity> <result>`. Poker and War do this now
  (`game/ambition_tables/src/ending.rs`).
