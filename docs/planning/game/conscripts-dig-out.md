# The Risen Conscript digs himself out again

**Status:** built, 2026-12-26 (`digs_out.rs`, `DeathBeat::grave`, `death_traits: (digs_out: ..)`). Open: tune the times in play, and step 3. (Jon, 2026-12-26: "have zombie conscripts raise and … dig themselves out of the ground after you
kill them, so like they keep coming back. That might be a fun little mechanic.")

**Method:** read from the source on 2026-12-26. Nothing was built. The times are first values: tune them in play.

**Who:** `npc_evil_zombie`. The Crawling Conscript stays dead for now.

## What the player sees

1. He falls on his face and lies **still** for 4 s. (Today a hand twitches now and then. Remove that: see step 1.)
2. The ground takes him: he sinks into it in 1 s and leaves a mound of rubble.
3. The mound lies for 3 s. In the last second it shakes and a hand comes up through it. This is the warning.
4. He climbs out in 1.6 s, stands, groans and comes on as before.

He does this each time, for as long as Scout is in the room. A new visit starts fresh, as now. He is slow and hits for little, so
a conscript who returns moves a player on. He does not wall a player in.

## What exists

- `DeathBeat` (`crates/ambition_combat/src/components/actors.rs`) counts the seconds since a death (`since_s`) and holds the length of the death
  row (`row_s`). Each phase follows from those two, so no new timer is necessary.
- `death_effects::run_death_row_finales` (`crates/ambition_platformer2d_actor/src/body/`) already does things at a set time after a death.
- `restart_body` brings a body back to life.
- The sheet already has an `emerge` row: from his knees to his feet. It does not come out of the ground.

**Do not use `RespawnPolicy::InPlace`.** It is close, and it is wrong here in three ways: it puts the body at its **spawn point**
(`em.spawn.pos` in `body/movement.rs`), not where it fell; it pays nothing for any kill; and it is set by the placement, so each
of the 13 placements must change. (Its comment says "where it stood". Correct the comment.)

## Steps

### 1. The art (`targets/characters/evil_zombie.py` in the sprite renderer)

| Row | Frames | What |
|---|---|---|
| `death_idle` | 1 | `PRONE`, with no twitch. Do the same in `evil_zombie_crawler.py` |
| `bury` | 10 x 100 ms | from `PRONE` down through the ground line, with dust; the mound grows |
| `buried` | 10 x 100 ms, loop | the mound. Still |
| `dig_out` | 26 x 100 ms | the mound shakes (frames 0 to 9, a hand from frame 6), then arms, helmet, chest, a knee, up. It ends in the first pose of `idle` |

Draw nothing below the ground line: the sprite is in front of the terrain, so the game cannot hide his lower half. The rubble is
grey-brown stone, because he falls on moor and on castle flagstones.

### 2. The rule

1. `CharacterDeathTraits` gets `digs_out: Option<DigsOut>` with `DigsOut { lies_s: f32, under_s: f32 }`. Copy it into `CombatCapabilities` beside
   `bursts_into`. The conscript states `death_traits: Some((digs_out: Some((lies_s: 4.0, under_s: 2.0))))`.
2. The phase is a pure function of `since_s`, `row_s`, the two times and the lengths of the rows: `Lying`, `Sinking`, `Under`, `Climbing`, `Up`.
   Read the lengths of `bury` and `dig_out` at spawn, as `row_s` is. A sheet without the rows never digs out.
3. The view (`anim_index.rs`, where a dead body asks for its clip) asks for the row of the phase.
4. At `Up`, call `restart_body` with the body's **present** position and `ResetFacing::Keep`, after `health.reset()`. Set `DeathBeat::risen`. Do not play the
   damage blink that the in-place path plays.
5. He stays dead until `Up`: he cannot be hit, he does not hurt, and no brain runs. The first swing after `Up` waits for his `notice_s`, so a
   player who stands over the mound gets one free hit.
6. **When he does not dig out:** his id starts with `encounter:` (two waves of `goblin_encounter` use him, and an encounter that
   waits for its last enemy would never end); he left the world; he is not on the ground at the end of `Lying`; or he lies in water.
7. **Pay:** the first kill pays as today. A kill with `risen` set pays no coin, heart or weapon.
8. Until `Up`, each rule that asks "is an enemy near?" reads him as dead. Look for a door or a chest that waits for a clear room in the
   rooms below. None was seen.
9. `DeathBeat` is saved by rollback. Add `risen` to its codec and run `scripts/regen/rollback_schema.py`.

### 3. Later, if he is annoying

A downward strike on the mound keeps him down for the visit. Do not build it first.

## Tests

- He dies, and at `Up` he is alive, at full health, within 1 px of where he fell and not at his spawn.
- A kill of a wave conscript ends the wave, and he stays dead.
- Two kills pay once.
- A rewind across `Up` gives the same body.
- He dies on a moving platform that leaves: he digs out where he is, or not at all if nothing is under him.

## Done when

A capture at Medium in `evil_gate_forest` shows all four phases, and the route through the forest, the gatehouse, the crypt, the catacombs, the
hill, the allotments and the moor can still be walked by a headless player who does not fight each one twice.
