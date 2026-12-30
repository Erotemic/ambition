# Agent 4: tables and bands

**In hand:** nothing.

**Order:** 13 first (small), then 8 (`panels`, `ui_theme`, `looks`). Items 6 and 7 need people.

`panels` is started on the branch `wip/panels` of GitHub (2026-12-28). Its three shop tests pass. Rows that a script gives, and
the drawing, are not tested. Next: merge main into it, run `a_panel_in_the_world`, and look at a panel.

**Result:** Scout can sit in with a band, play poker, and play War. A second
player can join. The world goes on around them.
**Works in:** `game/ambition_tables` (what the simulation decides),
`game/ambition_cards`, `game/ambition_rhythm` (what is drawn), `bevy_cards*`,
`bevy_war_core`, `bevy_rummy_core`, `bevy_note_highway*`.
**Owners:** [minigame activities](../engine/minigame-activities.md),
[note highway](../engine/note-highway.md) and
[card tables](../game/poker-stakes-and-hobford-war.md).

**Now (source, 2026-12-23):** a player sits at a card table in the world, with
one claim on one seat, and the world goes on. Poker takes coins, two local
players can share a table, War is at the Hobford inn, and rummy is at the Wet Whistle. Two peers agree on
each. War is drawn on the poker table's scene (`TableGame`). At the Hobford inn
a player can take an instrument while the band plays: the musician gives it up,
and a second local player can double it. The Wet Whistle in Dry
Dock has the same, for its trio (`bands.ron`). The track is drawn only in a build
with the 2.5D view; another build offers no instrument.

## Items

6. **A human session online at a hosted table.** A guest of a hosted world
   plays poker, War and rummy at the host's tables
   (`card_tables_in_a_hosted_world`). Gated: it needs two people and two machines.
7. **[Rain and thunderstorms](../engine/rain-and-thunderstorms.md)** is built, with what it listed for later that
   the frames ask for: Gherkin goes in, a guest has the host's hour, and plants move in the wind. Nobody has
   played it or heard it yet. More climates come with the places that need them.

8. **[The architecture review](../engine/architecture-review-2026-12-27.md#lane-b-scripts), lane B: what scripts cannot do.** (Jon, 2026-12-27.)
   It is here because this queue has room. Each item has a plan with its steps, so follow the plan. Take these first, in order:
   1. [`panels`, then `looks`, and what `ui_theme` has left](../engine/declared-panels-and-looks.md): a shop with no Rust.

   The rest of the three plans follows in their own order.
9. **[Ways to start a system](../engine/ways-to-start-a-system.md).** (Jon, 2026-12-29.) A dialogue row that makes a band play, then the other systems.
10. **[Rain on the sprites](../engine/rain-on-sprites.md).** (Jon, 2026-12-29.) Only at the highest quality. The cheap rain stays.
11. **[One card for each dimension](../game/map-of-dimensions.md).** (Jon, 2026-12-29.) The moon and the comet go into Frontier, and History is a special place.
12. **[Neural goes into Automaton](../game/automaton-dimension.md#neural-moves-in-open-jon-2026-12-29).** (Jon, 2026-12-29.) Five rooms move into `automaton.ldtk`, and the Weights join the Works. Do it before item 11.
13. **[A way out of War that a player can see](../game/poker-stakes-and-hobford-war.md#open-a-way-out-that-a-player-can-see-jon-2026-12-29).**
    (Jon, 2026-12-29.) Small, do it first. A Leave button, L, Select and B, at every card table.
14. **[How an overheard line and a bark look](../engine/lines-over-the-world.md).** (Jon, 2026-12-29.) The overheard line looks like a conversation, and a bark looks soft.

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
- The launcher offers poker, War and rummy.

## Requests

None. Songs, poker, War and rummy record their results (`activity.ended`).
