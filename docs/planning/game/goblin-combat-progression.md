# Goblin combat progression and fighter move selection

The first Forest Spearman thrust, the Raider's sword cuts and the Brute's
maul drop have live combat evidence. The fighter clock and the second
attacks for the Spearman and Brute need review.

## Direction

Develop the challenging combat baseline first. Make each enemy's attacks useful,
readable and punishable. Tune reaction times, decision frequency, damage and
encounters for other difficulty levels after the challenging baseline is fun.
The platformer and the fighter use the same bodies, rig and attack authoring.
Do not maintain a simplified artwork library for the first enemy.

## Roles to develop

| Role | Threat | Response | Next experiment |
|---|---|---|---|
| Raider | Sword cut and short-range pressure | Interrupt the load or evade the cut | Running cut, quick thrust, backstep |
| Forest spearman | Narrow thrust, longer spacing, committed step | Jump or enter the space behind the tip | Retreat, close-range butt strike, alternate thrust |
| Brute | Two-handed maul, armor during commitment | Interrupt early or punish the miss | Low sweep, shoulder check, heavy stumble |
| Veteran swordsman (proposed) | Parry, riposte and a choice of cuts | Bait the defense; vary attack timing | Reuse shared guard and strike paths |
| Captain (proposed) | Mixed group pressure and strong individual moves | Manage space and isolate the leader | Shared coordination, not a goblin-only scheduler |

A rank is a set of capabilities, not just a health multiplier. The spearman
and brute can appear in parallel. Weapon, body and AI profile need not identify
the same rank. Retain all three Smash skins.

## Current pass

- The raider and forward tilt use the same sword-cut pose family.
- The Forest Spearman holds through the chamber, steps forward with the point,
  and keeps his feet in place during recovery. The 400/120/400 ms move clock
  matches the sprite. He grips the longer shaft with both hands. The point
  supplies the hit region. If Scout stands inside that region's near edge,
  the spearman first steps back.
- The maul retains its two-handed grip and its existing active/recovery clock.
- The fighter's selected tackle and dirt kick have dedicated clips. Keep the
  capture effect and the tackle's explicit body volume. Remove its blade VFX.
  Keep the dirt kick's non-damaging sand push independent of its foot strike.
- The fighter's forward tilt names the published `slash` row instead of the
  absent `attack_side` row. No move duration or damage was retuned in its RON.
- Blade and hammer head landmarks are shared by the artwork and attack-volume
  author. Include the active contact pose and the sweep between contiguous
  active frames, not the sweep from a non-active windup. Where a unique config
  binding supplies start/end markers, use those markers for the art volume.
  The kick uses the displayed foot placement, not a generic line from the knee.

## Live review

- In `intro_moor` on Hard, Scout started at x 2038 or x 1930 on simulation
  tick 40. The original spear first hit at tick 252 from the east and
  missed from the west through tick 310. The revised spear hit at tick 84
  from the east and tick 86 from the west. From x 1995 it first steps
  back. No body-contact hit occurred.
- From x 2038, hold right on ticks 66 through 77, then left on ticks 88
  through 103. Attack left at tick 102. Scout takes no damage during the
  first thrust and hits the spearman at tick 104 during recovery.
- The Sandbox has one opponent each in `npc_review_raider`,
  `npc_review_forest_spear`, and `npc_review_goblin_brute`. Enter each
  room directly with `capture_scene`, or follow the east exit from
  `npc_review_kobold`. The same floor and platforms let Scout test both
  approaches under the same conditions. All three can hit a stationary
  Scout under the lower platform at `686,376@40`. The Forest Spearman
  also hit at the top of the Moor's east slope from `2108,520@40`.
- The workshop raid passed all four `the_raid_brute_takes_the_case`
  tests before and after the sword and maul changes. The first solo Raider
  run on Hard showed a body-contact hit at tick 110. The sword hit at tick
  117 was ignored during the resulting immunity. The revised running cut
  hit at tick 119 without an earlier body hit.
- From `394,376@40`, Scout starts behind the Raider and within its turn
  band. The revised Raider backs up, turns, and hits with the standing cut
  at tick 71. The previous Raider missed each standing cut through tick
  310 in this take.
- In the solo Raider room, Scout started at `538,376@40`. Hold right on
  ticks 110–117 and left on ticks 126–139. Attack left at tick 133.
  The running cut misses and Scout lands the recovery strike at tick 135
  with full health.
- In the solo Brute room, start at `538,376@40`. Jump at tick 88 and
  hold through 104. Hold left on ticks 88–102, then attack right at 123.
  Scout lands behind the maul and takes 4 HP from the Brute at tick 140
  with full health. The unopposed maul deals 4 damage on Hard from each
  side.
- At the same Brute start, an attack left at tick 58 stops the maul during
  its tell. An attack at tick 66 also removes 4 HP, but the Brute keeps
  the maul in motion and hits Scout at tick 107. Scout also interrupted
  the Raider's running cut and the spearman's thrust before contact.

Use this take to inspect the spear point with the strike overlay.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene intro_moor player /tmp/spear.png 864x486 \
  --player-at 2038,520@40 --at-tick 64 --frames 23 --stride 3 --combat-overlay --art-snapshot
```

## Remaining work

1. Check combat on raised ledges for the three roles. Keep the Forest
   Spearman in the Moor and the Sandbox review room.
2. Reconcile the live move clocks with the art clocks for every selected fighter
   move. `scrap_flail`, `scramble_leap` and `dive_stomp` also name rows not in the
   current published fighter bank. Decide if these moves deserve new poses or
   if a tested platformer move should replace them. The alternative shiv lunge,
   rock toss and play-dead clips are candidates, not automatic bindings.
3. Develop a second attack per role. Use the existing standing and running
   attack selection when it fits. Inspect move gates and shared AI selection
   before adding a generalized attack-choice policy. Do not change all users
   of `striker_swipe`. Preserve the beaten-at-one-health raid-brute sequence.
4. Distinguish active contact geometry from VFX, and from a coarse reach used
   for decisions. The existing runtime resolves manifest volumes at the active
   window's start; it does not continuously animate them across the window.
   The current authored polygon remains the convex union of active samples.
   The runtime also applies `strike_region` and the room art-area floor. Test
   the actual debug volumes in game, not just the sprite-space preview.
   For a multi-hit move, first evaluate separate active windows and the
   existing AnimationBox frame samples. Reconcile normalized move playback with
   native sheet frame time and per-victim hit deduplication before publishing
   per-frame shapes. Do not spawn a new hit event on every rendered frame.
5. When the platformer attacks stand out, select the fighter's final mix.
   Favor recognizable attacks over adding moves to fill slots. Keep variants
   of a signature move in the library even when not selected in Smash. A
   single goblin fighter can represent the combat vocabulary of the species.
6. Deferred: alternate-facing publication and anatomical chirality migration.
   See `docs/planning/engine/directional-anatomy-and-chirality.md` if present.

## Acceptance checks

- All active contact frames draw the damaging part within the volume. No damage
  volume covers the end of windup just because a visual trail begins there.
- Whiffs are punishable. Facing, weapon grip, support feet and recovery remain
  readable. Use shared pose and IK systems.
- A spear threatens a narrow lane; a maul threatens a larger vertical arc; a
  tackle grabs with its body, not a blade; sand pushes without a second hit.
- Each enemy can be fought on both sides, near a ledge, under a platform and in
  a group. No unexplained passive contact damage on the new spear fighter.
- Test the hard-mode baseline with Scout and without Dennis. Retain the existing
  story tests and full fighter movement vocabulary. Test selected moves with
  all three skins, generated volumes, part atlases and actual runtime playback.
