# Oiler, a two-sided Smash fighter

Lane opened 2026-12-07. Status: mechanics, both kits, their effects and
the max-power poses are built and published; Jon's sound picks ship;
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
  the one wear, `ambition_combat::wear::wear_look`, which a Hall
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
- Power: no move out-hits the roster's hardest on its button (a guard). The
  summed-damage parity guard was dropped in the second pass: it ignored
  reach, speed, combos and recovery. Both facets author their own clocks; `smash_retime.py`
  leaves them alone.

## Max power, second pass (2026-12-07)

Jon: "carefully audit and improve oiler's normal, special, and aerial
movesets ... focus on pose and effect visuals so they don't read as generic,
and they really evoke Leonhard Euler"; Melee is the bar.

The first kit read as a generic heavy with brass decals: one arm for jab and
cross, a shove for the f-tilt, four fists-overhead up moves, boxes that miss
the limbs. The idea for this pass: the caster draws curves at range; at max
power Oiler IS the rigid body. His strong moves are a rotation, a torque or a
stepped impulse of his own mass, and the brass construction lines are the
diagram of that motion, drawn by it and gone with it.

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

Smash charge: no `smash_charge` row; a charging smash freezes in its own
windup (`derived_charge_hold_at_s`, half the startup), Melee's model, so each
smash's frame there is its loaded pose.

Tooling: the brawler rows read their windows from the moveset (no copy), may
change view per frame (side, three-quarter, front), and strike circles are
placed from the solved limbs.

Hydraulic Clamp now starts its lunge on tick 11. From 36 px away, Pointed
Polygon was 16 px in front of Oiler on the tick before capture. The first
take left only 2 px, and Oiler stepped past the target. The rig reads the
lunge, squeeze and throw times from the move. With the target holding
guard, the clamp captured from 36, 76 and 108 px and missed from 180 px.
The caster's Pressure Burst hit from 124 px and missed from 36 px.
See the [Oiler take](../../../dev/ambition_dev_measurements/summaries/smash-fq4-fq5-2026-12-08.md#oiler).

## Open

1. Sounds: DONE. 13 picks (chosen by Claude at Jon's request, 2026-12-07) from `untracked/sfx-candidates/oiler/`
   ship as `sounds/active/oiler_buff.*` and `oiler.*` (each render is
   sample-exact to its audition) and the movesets play them. Open: the
   engine has no hook that holds a looping cue while a charge is held, so
   `oiler_buff.steam.charge.loop` and `oiler.pressure_build.loop` play one
   cycle at the move's start.
2. Throws: the suplex is DONE: carries every two ticks move the held foe
   over his head and into the floor behind him before the release
   (`smash_change_form::max_powers_suplex_*`). The forward, up and down
   throws still release from the grab's hold point; the same carries can
   shape them.
3. `armor_hiss` and the cue `oiler_buff.armor.absorb` (rendered, not
   played) need an engine hook for an absorbed hit; the slick
   (`oil_slick_idle`) is drawn only when it lands and throws.
4. The caster's normals, aerials and specials have not had this pass.
5. Live play: the match test (`smash_change_form`), the clamp end to end,
   frame data and knockback measured (`ko_envelope`), the CPU's use of
   down-B.

## Visual quality pass (2026-12-14)

The caster uses hot brass and chalk constructions with pressure and oil.
The brawler uses compression fronts, steam and fragments with the original
mathematical curves. He has no standing magic aura. The wireframe solid is
still the same icosahedron, with shaded faces that split at release. The log
spiral keeps its curve and tick marks. Both strike sheets keep their logical
frame size and clock. The changed detached rows keep their names, frame
counts, durations and sound families.

The oil-recovery tell is now a swell at the feet. The repeated stream points
down in body coordinates. The event offset and scale place the outlet near
the feet at the catalog size. The impact row also serves throws and remains a
separate splash. The event clocks and upward impulse are unchanged. Check
placement on actual stages. This visual fix does not make the three detached
streams one continuous jet.

The Combat Lab (`scripts/dev/combat_lab/lab.py --fighter oiler`) reads both
move files, both forms' SVG rigs, and the effect generators. It does not
simulate a seeker, a captured target, charge holds, or world movement.

### Remaining playable work

1. **Continuous oil recovery.** Extend the action-scoped presentation seam in
   `docs/planning/engine/remaining-gameplay-and-authoring-work.md` (Oil Geyser),
   not a second Oiler-only clock. Preserve the accepted action use, owner,
   body frame and room. Emit the stream from the current feet and keep a short
   world-space tail at prior positions. Start at the accepted upward impulse.
   Stop on completion, interruption or room departure. Let detached droplets
   finish. Clip or dissipate the visible column at terrain; do not change the
   recovery impulse or add damaging volumes. Use the existing loop sound
   work so sound and stream stop together. Keep the finite repeated Vfx events
   as the playable fallback until continuous presentation replaces them.
2. **Pressure and charge.** Use the existing move-charge and smash-charge
   clocks to drive the gauge, inward steam and release intensity from the
   accepted charge fraction. Keep hit timings and damage in the move
   contracts. A held visual must not expire on a one-shot clock. Use
   `pressure_gauge_charge`, `impulse_series`, `impulse_release` and
   `steam_burst`. Add absorbed-hit feedback for `armor_hiss` at the existing
   armor-resolution/presentation boundary.
3. **Cog Toss flight.** Review the `smash.seeker` moving body and its
   `cog_spin` trail in the game. A trail mark is not the projectile sprite.
   If the moving body needs its own rotating cog, bind the visual through the
   shared projectile presentation contract. Keep the steering, lifetime and
   damage unchanged.
4. **Caster motion.** Refine poses against the active windows in the direct
   SVG source and build scripts. Start with the slide-rule thrust, Euler
   rotation and ranged casting. Then review transformation arrivals and the
   brawler's throws. Make each construction follow the solving hand or tool.

Use short native playthroughs of both forms in Smash and Ambition to tune
placement, rhythm and readability. Do not add a fixed-content regression
suite or require a maintainer playtest before further progress. Use focused
render checks for this art cut.


## Combat motion pass V2 (2026-12-14)

The caster now has separate gestures for the slide rule, overhead steam vent,
low oil sweep, three smashes, Cog Toss, Pressure Burst, Oil Geyser, and Max
Power. The forward smash traces the circle ahead of the body. The up smash
works the governor overhead. The down smash directs oil to both sides. The
Pressure Burst has a distinct hold pose at its `move_charge.hold_at_s`, a
valve-opening gesture, and recoil when the remote burst starts. Cog Toss
uses the `smash.seeker` event as its flick time. The Oil Geyser starts with a
crouch, lifts its legs at the active window, and ends in an airborne pose.
Max Power builds pressure before the existing destination transformation.

The sprite-renderer source `scripts/oiler_caster_motion.py` reads the current
move file for the active windows, release events and charge hold. The other
rows still use their existing animation sources. To update these clips in
place, run `uv run python scripts/refresh_oiler_combat_motion.py` from the
sprite-renderer checkout inside Ambition. This updates the selected clips
in the existing rig documents without changing the art or skeleton. The
full normal-rig builder also uses the new authoring source on a fresh build.
The sprite frame counts and runtime move contracts do not change. A sprite
frame can cover two short active windows: the later contact pose wins.

Buff Oiler has a deeper pressure-punch load, stronger straight-line extension,
recoil, and deeper crouch before Boiler Uppercut. Both ground and airborne
pressure punches use the same authored arm action, with their own leg poses.
His existing view changes and asymmetric face bindings are unchanged.

### Next work and compile boundary

- Keep the caster's math gestures readable in gameplay. The current fixed
  target VFX do not follow the solving hand. Use an actor socket for the
  gathering part of each construction, then detach at the accepted event.
  The remote target of Euler's Identity and Pressure Burst does not move
  with the hand; do not bring the hit volumes closer to the body.
- The caster's shared `smash_charge` row still exists. Evaluate per-move
  charge poses using the existing freeze-in-windup mechanism used by Buff
  Oiler. Check that the correct charge gesture is shown in each form.
- Give the `smash.seeker` a rotating cog body, separate from its existing
  `cog_spin` trail, if native review shows a generic or missing projectile
  image. Keep the direct-SVG body propless and use a socket for a held cog.
- Implement continuous geyser exhaust and pressure feedback through the
  action-scoped presentation plan above. The body-local Combat Lab cannot
  show the actual ascent, a held-charge duration, projectile steering, or
  a captured opponent; it does not substitute for native play.
- Keep the existing destination transformation and cloth morph. Add
  synchronized steam, valve sound, and release shockwave to the transformation
  through presentation cues, not through a second transformation mechanic.
- Polish the remaining caster aerials and brawler throws after this pass.

No move timing, hit volume, damage, or world physics changes are part of V2.

## V3: front-oblique combat and casting presentation (2026-12-14)

Three-quarter is the default for walking, most caster attacks, casting and
standing defensive motions. Running, dashing, horizontal aerials, and other
committed side-on movements retain profile art. Buff Oiler retains his
profile kicks, traveling specials and explicit front-facing smash poses;
his guard-based attacks and non-traveling specials favor three-quarter.
Turnaround now passes between the two three-quarter views via the front.
Fast movement still uses the same turnaround row if the runtime requests it;
context-dependent run turns are a possible later improvement. This is a
visual policy, not a change to movement vectors, hitboxes or move clocks.

The source and generated rigs are updated together. The refresh script solves
IK against the selected view's skeleton instead of reusing absolute targets
from the side view. Both anatomical facings are retained. The Cog Toss windup
now presents the hand away from the face. Existing explicit front poses and
profile moves remain available. No general change to other characters yet;
apply the same principle where it benefits their authored choreography.

New visual targets:

- `oiler_cog`: 16-frame held and travel loops, identical solid brass gear
  diameter and a transparent bore. `projectile_visuals.ron` registers the
  candidate travel look at `FixedWidth(38.4)` (64px cell, 30px gear diameter;
  approximately the seeker's 18-unit collision diameter). The module entity
  does not yet consume this visual. `cog_spin` is still a separate trail.
- `oiler_cast_vfx`: centered hand-origin `euler_trace` (unit-vector half turn),
  `pressure_gather`, `governor_gather`, `cog_impact`, and two finite Max Power
  pressure effects. The gather loops are presentation, not charge-level logic.
- The buff destination `transform` row now records its compression and steam
  release as a transient part, synchronized with the existing clothes tear.
  Retain the existing body scale, tear, return morph, row timing and form wear.
  Do not spawn a duplicate pressure burst in a future runtime integration.

Use `python scripts/dev/combat_lab/oiler_choreography.py --kind all --out-dir
/tmp/oiler-review` (or `--kind cog`, `--left`, `--hold-ms 400`, `--board-only`).
This is a staged visual review. It evaluates each selected rig, including foot
plant offset and actual palm locations, then paints the draft effects on a
fixed scale. The launch/impact demo is not native seeker steering; the charge
hold is staged. Existing remote-target cues are shown at their authored
world offsets. New cast effects also appear in Combat Lab's draft picker.

### Runtime integration jobs (remaining; no Rust changes in V3)

1. **Persistent seeker look.** `ambition_demo_smash_modules/src/seeker.rs`
   `shot_of` issues a `ModuleEntitySpawn` of kind `smash.seeker_shot`, and the
   module tick moves it. Do not replace this with a different ballistic
   projectile merely to gain art. Extend the shared module-entity presentation
   boundary (if it lacks a visual binding) to accept a content-selected visual
   ID and draw an animated look on the existing entity. Bind Oiler's seeker to
   `oiler_cog`; keep radius, offset, speed, lock, turn rate, credit and lifetime.
   Inspect actual renderer support for the `projectile_visuals` contract before
   choosing the bridge. Follow the existing entity on every tick; remove the
   look on hit, expiry, reset or despawn. The trail and impact are distinct
   transient cues. No hardcoded Oiler branch in the general renderer.
2. **Action-scoped cast presentation.** Use evaluated palm/tool sockets for the
   initial cog, pressure/gauge, unit-circle tracing and governor constructions.
   Account for the resolved view, authored alternate facing, per-frame IK and
   published crop. Static catalog sockets are not equivalent to animated hands.
   The cue must use independent presentation time while a charge pose is held,
   with intensity driven by actual charge fraction. Stop or detach on accepted
   release, interruption, transformation, death or reset. Do not infer the hit
   from visual location. Keep Euler's Identity at (80,-10) and Pressure Burst
   at its authored remote target; existing remote effects and hit windows are
   preserved. Do not draw two copies of the same held construction.
3. **Continuous recovery exhaust.** Attach the sustained oil stream below the
   moving Oiler for the actual launch window, using existing action timing and
   the V1 downward stream art. World-locked startup/impact residue stays at its
   respective source. Avoid repeated impulse or collision from the visuals.
4. **Direction-aware turns and art review.** If a context-specific turnaround
   row is useful, choose the oblique-to-oblique or profile-to-profile turn from
   the movement/animation state. Do not make three-quarter a universal forced
   view. Play both forms in Smash and Ambition, checking contact, readable
   charge, release location, asymmetric eye and effect cleanup. Use focused
   checks directly supporting the playable implementation, not a broad suite
   or a playtest gate. No mechanics rebalance is requested by this art pass.
