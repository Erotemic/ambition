# Oiler, a two-sided Smash fighter

**State:** both forms, their moves, effects and sounds are in the game.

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
  the one wear, `ambition_combat::wear::wear_look`, which a Hall
  conversation's `<<transform>>` also uses. A row that is not a look of the
  same character (`form_of`) is refused.
- The re-wear resolves the new form's kit under the match's seat terms
  (damage, verbs, clocks), its weight, and its movement
  through `MatchRules::seat_movement`. The form's `transform` row plays as an untouchable
  beat.
- Data: `npc_oiler` down-B `oiler_power_up` (`movesets/oiler.ron`);
  `npc_oiler_buff` down-B `oiler_power_down` (`movesets/oiler_buff.ron`);
  the max-power facet `fighters/npc_oiler_buff.ron` (Incineroar at 0.8:
  weight 1.13 vs 1.05, gravity 1492 vs 1024, run 234 vs 309).
- Test: `game/ambition_app/tests/smash_change_form.rs`.

## The two kits

- Running speed (`movesets/oiler.ron`, guards `oiler_moveset.rs`): a
  caster. A homing cog (neutral-B), a held steam burst at a fixed distance
  (side-B), long thin normals with a slide-rule tipper, a down smash that
  leaves a launching slick, a weak one-hit jab and a slow grab. Up-B keeps
  the reviewed geyser.
- Max power (`movesets/oiler_buff.ron`, guards `oiler_buff_moveset.rs`): a
  brawler. A three-hit jab string, a rooted armored Pressure Punch, a
  command-grab clamp that beats shields, a fast up-B out of shield, a
  longer grab, short heavy normals and a weak recovery.
- No move out-hits the roster's hardest on its button (a guard). Both forms author their own clocks, so
  `smash_retime.py` leaves them alone.

## Max power

Jon, 2026-12-07: "focus on pose and effect visuals so they don't read as generic, and they really evoke Leonhard Euler".

At range the caster draws curves. At max power Oiler is the rigid body. Each strong move is a rotation, a torque or a
stepped impulse of his own mass. The brass lines are the diagram of that motion, and go with it.

Effect language: thin brass lines with steel-blue accents (compass arcs with
ticks, radius vectors, pivot dots, step polylines, wireframe solids), a small
knuckle spark for ordinary blows; steam only for exertion (charge, armor,
landing). No standing equations.

| Button | Move | Motion | Geometry / effect |
|---|---|---|---|
| jab 1 | Rivet Jab | lead (near) fist, half step | circles on fist and forearm; spark |
| jab 2 | Rivet Cross | rear (far) fist; the body turns to three-quarter, rear heel up | circles on fist; spark |
| jab 3 | Rivet Hammer | overhand hammer-fist over the top onto the crown | arc sub-windows; rivet flash |
| f-tilt | Moment Arm | stiff-arm lever from the shoulder, high to level | hand sweet, forearm sour; pivot, radius, torque arc |
| u-tilt | Half Turn | one arm through a semicircle front to back (e^{i&pi;}) | three sub-windows round the arc; semicircle +1 to -1 |
| d-tilt | Crank Sweep | low, a hand on the floor, the leg sweeps the floor | foot sub-windows; floor scuff |
| dash | Boiler Ram | drive step, shoulder ram, stumble out | shoulder strong then weak; steam trail |
| f-smash | Angular Momentum | coiled haymaker; side to three-quarter at contact | fist sweet, arm sour; log spiral into the fist |
| u-smash | Euler's Polyhedron | squat, double fist thrust up; front view | above the fists; a wireframe solid that bursts along its edges |
| d-smash | Standing Wave | front view, fists into the floor both sides | fists strong, then the floor wave weaker; crests both ways |
| nair | Flywheel | one full in-plane turn, limbs as spokes | early strong, late weak, on the turning spokes; unit circle with a turning radius |
| fair | Trip Hammer | two-fist axe-handle over the top | sub-windows along the arc; bottom-front meteor; protractor arc |
| bair | Back Piston | mule kick, torso pitched forward | heel strong then weak; short impulse arrow |
| uair | Convergence Clap | arms from the sides meet overhead | strong where the hands meet; nested arcs closing on a point |
| dair | Brachistochrone | knees gathered, heels driven down | sole meteor early, weak late; cycloid trail, meteor spark |
| B | Pressure Punch | rooted charge, straight piston release (linear, vs the f-smash's rotation) | arrows 1, 1/2, 1/4 stacked head to tail to the charge limit |
| side-B | Hydraulic Clamp | command grab; both hands visibly on the foe | as before, posed to its events |
| side-B air | Euler Step | three straight impulses, each a little lower | its own row; step polyline with tangent ticks |
| up-B | Boiler Uppercut | rising uppercut through the three-quarter turn | rising arrow, steam column |
| down-B | Ease Off | as built | |

## Pictures

- Three-quarter is the default view for walking, casting and most attacks of the caster. A run, a dash and a committed
  side-on move stay in profile. The buff form keeps his profile kicks.
- The caster uses hot brass, chalk, pressure and oil. The buff form uses steam, compression and fragments. He has no
  permanent aura.
- The source of the caster's clips is `scripts/oiler_caster_motion.py` in the sprite renderer. It reads the active
  windows and the release times from the move file. `scripts/refresh_oiler_combat_motion.py` updates the clips.
- A throw of the buff form moves the held foe with carries. His suplex goes over his head and into the floor.
- `scripts/dev/combat_lab/lab.py --fighter oiler` shows both forms. It does not simulate a seeker, a captured target, a
  charge or the movement of the world.

## Open

No queue selects these, because only Smash uses them. A held sound loop would be a shared part.

- The cog of Cog Toss has a trail (`cog_spin`) and no body. `oiler_cog` is in `projectile_visuals.ron`. The module entity
  (`ambition_demo_smash_modules/src/seeker.rs`) must opt in. Add no Oiler branch to a general renderer.
- The charge cues (`oiler_buff.steam.charge.loop`, `oiler.pressure_build.loop`) play one cycle. The engine cannot hold a
  loop while a charge is held.
- An absorbed hit has no cue.
- The constructions of the caster do not follow the solving hand.
- The forward, up and down throws release from the hold point.
