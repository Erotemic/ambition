# Oiler, a two-sided Smash fighter

Lane opened 2026-12-07. Status: mechanics built; the max-power kit, its
effects and sounds, and the quality pass are open.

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

## Open

1. The max-power kit: a close-range brawler designed from Ultimate references
   (Incineroar, Terry, Little Mac, Donkey Kong), not from `oiler.ron`. Equal
   in power to the caster side: less reach, slower movement, better frame
   data up close.
2. Running-speed Oiler as a caster: his ranged identity is thin today.
3. The max-power side's own effects and sounds (generated from descriptions,
   auditioned first).
4. Quality pass: frame data and knockback measured (`smash_retime.py`,
   `ko_envelope`), renders of every move, the transform's commitment and its
   untouchable beat, the CPU's use of the down-B.
