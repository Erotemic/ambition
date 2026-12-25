# Most bodies swim, and a few drown

**State:** PLANNED, not started. All three stages are ready for an autonomous session.
**Direction:** Jon, 2026-12-24: most things should be able to swim. Prefer to make a
thing swim than to make it drown. Drowning can be a thing.
**Queue:** [cast and combat](../queues/cast-and-combat.md).

## The problem

An enemy or NPC with no `swim` stops for ever when it touches water. The kernel gate
(`update_body_simulation_in_frame`, `crates/ambition_platformer2d_core/src/movement/mod.rs`)
reports `ResetCause::Drowned` and ends the step before gravity and motion. A player body
dies from that report. The actor code (`crates/ambition_platformer2d_actor/src/body/actors/update.rs`)
reads only `LeftTheWorld` and drops `Drowned`. So the body hangs at the surface. It can
attack and be hit, but it cannot move, fall or be knocked away.

This was finding S61 of the static review: read in source, not reproduced.

Few characters say anything about water:

- About 900 of the 1,036 character files state no `abilities`. They take the Ambition
  default, `AbilitySet::classic_actor()` (`game/ambition_content/src/character_catalog.rs`),
  which has no swim.
- 136 state a list, and only nine of those name `Swim`. The other 127 did not choose to
  drown: the dogs, the robots, the sea serpent and the walrus mayor are among them.
- Five animals start in water and cannot move: `saltwater_crocodile` in `history_dong_son`
  and `history_angkor`, `kooyang` in `history_budj_bim`, and two `coral_crab` in
  `history_nan_madol`.

48 rooms have water.

## The rule

- **A character of Ambition swims, unless its file says that it drowns.** A list of
  abilities with no `Swim` does not mean that it drowns.
- **A character that drowns dies in water**, by the same road as a body that falls out of
  the world. It never stops in place.
- **The default belongs to the game.** Ambition states it. The engine and the other games
  keep their own.

## Stage 1: they swim

1. Write the failing test first: an actor with the default abilities walks into a water
   volume. Assert that it keeps moving.
2. Add swim to the resolved actor abilities of each Ambition character, the ones with a
   list too. Do it in one place, where the abilities of a character are resolved
   (`actor_abilities`, `crates/ambition_characters/src/prepared.rs`), from a value that the
   game declares. Do not edit 127 files.
3. Leave the ability masks of a match (`match_rules.ron`, `swim: false`) as they are.
4. Look at what swim also changes, and correct what looks wrong: a jump in water is a
   stroke, a body in water turns with its stick, and a move for `attack_swim` replaces the
   usual attack.
5. Look at a body that flies and a boss in a pool (`biome_boss`). The gate runs before
   flight, so both stop in water today.

Done when: the crocodiles, the kooyang and the crabs move in their rooms, and no actor in
Ambition reports `Drowned`.

## Stage 2: a few drown

1. Add an explicit field to a character file for a body that drowns, for example
   `in_water: Drowns`. Absent means that it swims.
2. In the actor code, answer `Drowned` as `LeftTheWorld` is answered: one lethal hit with no
   attacker, only while the body is alive. The respawn rule, the banner and the death cue
   then work with no change. Name the cause in the hit, so that a death line can say that it
   drowned. `death_source_of` (`avatar/kernel_death.rs`) reports a drowned player as a
   hazard; use the same new cause there.
3. Test both: a body with the field dies once, and a body without it does not.
4. Give the field to no shipped character. **Jon picks who drowns.**

A body that must not die, such as a story NPC, must not have the field. Refuse the file if a
character has both the field and the ability `Swim`.

Done when: a test character drowns once and is counted as dead, and no shipped character
has changed.

## Stage 3: they get out again

A swimmer that cannot leave a pool looks almost as wrong as one that hangs there. A stroke with
the head out of the water is a jump, so the body can climb a bank. Nothing tells a brain to
press it, and the route finder has no way out of water
(`navigation/approximate.rs` refuses each path that touches water).

1. Give the shared brain code one rule: a body in water that wants to go somewhere and is
   stopped by a wall, or wants to go up, strokes.
2. Teach the route finder that a swimmer can cross water and leave it at a bank that its
   stroke can reach. A body that drowns keeps today's rule: no path through water.
3. A patrol that starts on land stays on land. Swimming is for a chase, a companion or a body
   that fell in.

Done when: an enemy that is knocked into the pool of `npc_review_kappa` comes back out, and
a companion follows a swimmer over a pool with no stones or planks.

## Not in this plan

- Air that runs out, or damage for time under water.
- Tar, acid or lava. A liquid that kills is a hazard and not water.
- New swimming pictures. A character with none uses what it has.
