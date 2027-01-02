# Agent 2: countries and story places

**In hand:** item 1, the posts in the rooms of Castle Godwin (`evil.ldtk`). The agent 1 session has this queue also.

**Result:** the opening plays from a new save to its end, and the countries round
it have people, goals and a way round.
**Writes:** `fantasy.ldtk`, `evil.ldtk`, `noodle.ldtk`, `math.ldtk`, `magical.ldtk`,
`pirates_and_ninjas.ldtk` and `voyage.ldtk`, their generators and dialogue files,
and cutscenes.
**Owners:** [from story to play](../game/story-to-play.md),
[story mechanics](../game/story-mechanics.md),
[Castle Godwin](../game/castle-godwin-walls-and-way-out.md),
[Noodle](../game/noodle-dimension.md) and
[world composition](../game/world-composition.md).

Sizes: S is hours, M is a day, L is more than a day.

## Items

1. **Take the posts out of the rooms of Castle Godwin** (P1, M; Jon
   2026-12-27). Posts cross the bunks, the mess table, the vats and the
   searchlights in the barracks, the tower and the great hall. Show corbels in
   the wall bays. Then compare the hall with the throne room, and add depth
   cards if it looks flat.
2. **Join the ride, the separation, the repair and the lesson** (P1, L). One
   playable route from an ordinary story save, made from parts that exist. Done
   when normal play, a missed ride and a reload all reach a next action. See
   [from story to play](../game/story-to-play.md).
3. **One full run of the salt mine** (P2, M; Jon 2026-12-28). Inn, key, drop,
   carrots, bars, wage and forest exit in one run with the player's inputs and
   live enemies. Do it alone and with the party, at most 3 s apart. Add map pins
   for the party. See [salt mine](../game/salt-mine-trip.md).
4. **The woods west of the Magical gate, and a first quest** (P2, L). From the gate a
   player goes left to the pond, or down into woods under it. Only the pond exists.
   No mushrooms and no toadstools.
5. **Villagers for Brothlehem** (P2, M). The square and the market have one speaker
   each. Add stall keepers, pilgrims and the inside of a house.
6. **Empty rooms of Hobford, and days for the kobolds** (P2, M). The town office,
   the mayor's home and the schoolhouse have no person. The kobolds of Slatewater
   stand and talk: give them work, hours and a shop.
7. **The country east of Math Town** (P2, M). Five rooms have no person, enemy or
   chest, and the gorge is a dead end. Add people and finds, and a reward at the gorge.
8. **Springtime: days for its six residents, then its street scene** (P2, M). Read
   the private page first. See [Springtime](../game/springtime.md).
9. **The capital of the Evil dimension** (P2, L). No room of it exists. First
   slice: a gate road, one avenue and the front of the gallery. See
   [world composition](../game/world-composition.md).
10. **Continue the western road of Fantasy** (P2, L) past the Reed Undercroft: an
    upland route, a settlement, a deep place with a climax. See
    [Fantasy expansion](../game/fantasy-expansion.md).
11. **Use the backdrops that are already drawn** (P2, S). All 16 rooms of Noodle have
    the same backdrop. `room_themes.json` has six more for Fizzuvius and the village,
    and no room selects them.
12. **Soda that looks like soda** (P2, S to M). Six hazards of Noodle show plain
    spikes in dark water. `DamageVolume.look` can select the soda art.
13. **Film the first morning at the desk** (P2, S; Jon 2026-12-29) with the text
    hidden. Correct what you see.
14. **Two door skins** (P2, S): `clearing_gate_office` and `clearing_barracks`
    still have `hobford_iron`.
15. **Measure Garrett's start again** (P2, S). A person who is sent must start at
    once and not stop at a ramp. Later commits probably corrected it. Measure,
    then correct it or delete this row.
16. **Faults in the pictures of the voyage and the port** (P3, M). Look again first. See
    [voyage](../game/voyage-of-the-beagle.md).

## Gated

- **The end of the clan story of Zorlack** (L). Nothing sets
  `zorlack_clan_story_done`, so the career in Business cannot finish. Jon wants it
  much later.

## Rules for this area

- The lighthouses of the pirate port stay. Make no new one outside Mara Town.
- Paint no living thing into a backdrop or a prop.
- Take a place from the private story pages, and keep its plot out of public text.

## Requests

- Agent 4 asks to add sound sources for a mill and the sea in `fantasy.ldtk` and `pirates_and_ninjas.ldtk`. Tell agent 4 if you need either file.
