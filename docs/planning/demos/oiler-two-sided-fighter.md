# Oiler, a two-sided Smash fighter

Lane opened 2026-12-07. Status: mechanics built; both kits authored; their
effects and sounds, the max-power attack poses, and the quality pass are
open.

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

1. Effects and sounds for both kits; each uses stand-ins today. Wanted
   (generated from these descriptions, auditioned first):
   - Running speed, effects: `cog_spin` (spinning brass cog and trail, Cog
     Toss), `steam_burst` (round steam burst with brass shrapnel, Pressure
     Burst), `oil_slick_idle` (the slick lying on the floor for its life,
     down smash and geyser pool: invisible between landing and throw today),
     `slide_rule_extend` (f-tilt), `tangent_line` (f-air),
     `unit_circle_burst` (f-smash final), `governor_spin` (u-smash),
     `steam_plume_up` (u-tilt, b-air), `oil_spray_floor` (d-tilt, d-smash).
     Sounds: `cog_toss_flick`, `pressure_build` (loop while side-B is held).
   - Max power, effects: `piston_knuckle_burst` (jabs, f-tilt, pummel),
     `piston_drive` (f-smash, Pressure Punch, jab 3),
     `pressure_gauge_charge` (charges, taunt), `armor_hiss` (armor absorbs a
     hit), `clamp_bite`, `floor_slam_crack` (d-smash, b/d-throw, clamp slam,
     d-air), `steam_jet_trail` (Steam Shoulder, Boiler Ram),
     `boiler_burst_column` (up-B, u-smash), `blowoff_valve` (u-smash,
     u-air), `anvil_meteor_spark` (d-air sweet spot), `vent_down` (Ease
     Off), `redline_flex` (taunt). Sounds: `oiler_buff.punch.light`,
     `.punch.heavy`, `.slam.floor`, `.steam.charge` (loop),
     `.steam.release`, `.clamp.bite`, `.armor.absorb`, `.swing.heavy`,
     `.power_down`, `.taunt.roar`.
2. Max-power attack poses: his sheet draws the caster's wrench swings on the
   bigger rig; punches, the clamp, the stomp and the uppercut need rows.
3. Quality pass: frame data and knockback measured (`ko_envelope`), renders
   of every move, the transform's commitment and its untouchable beat, the
   CPU's use of the down-B, the clamp's grab-then-throw in a real match.
