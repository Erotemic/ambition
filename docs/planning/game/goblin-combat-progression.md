# Goblin combat progression and fighter move selection

Status: first attack and hit-volume authoring pass, 2026-11-28. The new
spearman is a catalog prototype. Encounter placement and live combat validation
are not complete. This plan does not depend on the directional chirality plan.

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
- The forest spearman and the alternative fighter shiv-lunge clip use the same
  chamber/extension/recovery pose family. The spearman's Lunge has a 12-pixel
  active rush, owned by simulation. Its 400/120/400 ms clock matches its sprite.
  The source is the existing forest spear config, not a new art generator.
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

## Remaining work

1. Play the workshop raid and test all three enemies alone in the goblin lab.
   Measure first notice-to-contact time, whiff recovery, spacing and interruption.
   Do not add the spearman to the workshop cutscene yet. Add a separate lab or
   later trail encounter after its range and attack cadence have been checked.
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
