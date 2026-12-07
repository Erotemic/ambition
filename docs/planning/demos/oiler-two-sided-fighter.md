# Oiler, a two-sided Smash fighter

Lane opened 2026-12-07. Status: mechanics, both kits, their effects and
the max-power poses are built and published; the sounds await Jon's pick;
the quality pass is open.

## Rulings (Jon, 2026-12-07)

- "Oiler's down-b should do a transform move that puts him into his buff
  form, a slower, heavier character, and it changes his moveset. It's like a
  zelda sheik transform, but he turns from a caster range fighter to a close
  up brawler."
- "Buff oiler shouldn't be more powerful, just a different style fighter with
  a different unique moveset, vfx, and sfx."
- "oiler's movesets are currently meh at best, there is little we need to
  preserve ... for new moves you shouldn't use the old one as a template for
  a good smash character. I don't think we have one yet."
- "getting mechanics first is most important, although I do want you to take
  a major quality pass before calling this work done."

## Mechanics (built)

- A move authors `smash.change_form` with `into: <catalog row>`
  (`ambition_entity_catalog::smash_form`). The module
  (`ambition_demo_smash_modules::form`) asks `ambition.body.change_form`
  (`ChangeFormPort`).
- The runtime lowers it (`ambition_platformer2d_runtime::form_change`) through
  the one wear, `ambition_platformer2d_actor::body::wear_look`, which a Hall
  conversation's `<<transform>>` also uses. A row that is not a look of the
  same character (`form_of`) is refused.
- The re-wear resolves the new form's kit under the match's seat terms
  (damage, verbs, clocks), its weight, and, new in this lane, its movement
  through `MatchRules::seat_movement` (before, a seated fighter that re-wore
  lost the stage's body). The form's `transform` row plays as an untouchable
  beat.
- Data: `npc_oiler` down-B `oiler_power_up` (`movesets/oiler.ron`);
  `npc_oiler_buff` down-B `oiler_power_down` (`movesets/oiler_buff.ron`);
  the max-power facet `fighters/npc_oiler_buff.ron` (Incineroar at 0.8:
  weight 1.13 vs 1.05, gravity 1492 vs 1024, run 234 vs 309).
- Test: `game/ambition_app/tests/smash_change_form.rs`.

## The two kits (authored 2026-12-07)

- Running speed (`movesets/oiler.ron`, guards `oiler_moveset.rs`): a
  caster. A homing cog (neutral-B), a held steam burst at a fixed distance
  (side-B), long thin normals with a slide-rule tipper, a down smash that
  leaves a launching slick, a weak one-hit jab and a slow grab. Up-B keeps
  the reviewed geyser.
- Max power (`movesets/oiler_buff.ron`, guards `oiler_buff_moveset.rs`): a
  brawler. A three-hit jab string, a rooted armored Pressure Punch, a
  command-grab clamp that beats shields, a fast up-B out of shield, a
  longer grab, short heavy normals and a weak recovery.
- Parity: each move sits inside the roster's band for its button, and the
  two kits' total damage over the standard buttons stays within 15% of each
  other (a guard). Both facets author their own clocks; `smash_retime.py`
  leaves them alone.

## Open

1. Sounds: three candidates per cue and reels in
   `untracked/sfx-candidates/oiler/` (`INDEX.md`); none ships until Jon
   picks, then the pick is ported sample-exact and wired.
2. Effects with no slot yet: knuckle bursts on jab 1-2 and the f-tilt, the
   down-air meteor spark and slam, gauges on the smash charges (each needs
   an event); `armor_hiss` needs an engine hook for an absorbed hit; the
   slick (`oil_slick_idle`) is drawn only when it lands and throws, not for
   its life (the spring would sustain its effect). The floor-slam dust reads
   as lumps.
3. Max-power art: jab and cross share the `jab` row (one hand); the Valve
   Chop shares the shove's `attack_side`; several boxes reach past the pose
   (u-tilt, d-smash, d-air, f-smash, Pressure Punch): tighten the boxes, not
   the poses.
4. Quality pass: the end-to-end match test (`smash_change_form`) and the
   clamp's grab-then-throw in a live match; frame data and knockback
   measured (`ko_envelope`); renders of every move; the transform's
   commitment and its untouchable beat; the CPU's use of the down-B.
