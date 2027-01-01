# Smash combat quality campaign

**State.** The bounded implementation and simulation review are complete.
It is not playtested yet; that blocks nothing. Smash is the controlled test of combat
quality for Ambition. The main result is reusable combat for the flagship,
especially fighters in boss encounters. The wider D72 work stays open.

The initial evidence came from Ambition source `fca2d7174774` and selected
Melee source paths at `cf1955f4cc84`. The sections below record later match
<!-- cite-ok: `cf1955f4cc84` is a commit of the supplied Melee source archive, not of this repository -->
traces and renders. Reproduce each defect before editing it.

[Inventory §17](smash-parity-inventory.md#17-current-implementation-order)
owns the execution order and feature status. The
[feel audit](smash-feel-audit-2026-10-29.md) owns its earlier findings;
[the observatory](../moveset-inspector.md) owns the tools;
[moveset reviews](moveset-reviews.md) owns maintainer intent. This page
owns the fight-quality workflow, reference cast and acceptance. It does
not reopen S0 or copy the engine work queues.

## Combat review

**One special again and again (2026-12-30).** In a duel of each fighter
against itself at rung 6, the two Admirals fired their guns 58 times and
the two Eves slipped past 29 times in one minute of play. A brain now remembers its
last five presses (`RecentPresses`). With a kit of eight attacks or more
it does not press one special more than two times in those five. The kit
of an enemy with few attacks does not change. The duels are
`smash_cpus_damage_each_other` with `AMBITION_DUEL_FIGHTER`.

**CPU decisions in a four-player free-for-all.** The
[Medium match and controlled starts](../../../dev/ambition_dev_measurements/summaries/smash-cpu-2026-12-21.md)
at `43a642c5e5` cover the first pass. The brain now checks openings,
the direction of mount travel and the time of a wire catch. It avoids
an outward air dodge near a visible lip. Keep the tests for equal
reach in different directions, mirrored ledges and late wire catches.
Use the [move authoring notes](../engine/fighter-brain.md#give-the-cpu-a-new-move)
when adding a tool.

**Aimed recovery.** The Director and Scout could cross below the
floor and lose a stock. In `3f4a9fb67b`, the brain aims at the lip
during startup and uses the resolved air speed to allow for drift.
Keep `teleport_tracks_the_lip_until_transit` and the
[mirrored starts](../../../dev/ambition_dev_measurements/summaries/smash-cpu-2026-12-21.md#directional-teleport-recovery).

**Projectile decisions.** A forward step during startup could turn
the Director away from his target. In `c5ee32ea69`, a B-reverse needs
a back flick. The CPU can steer a shot from release until the move
ends. Keep the forward flick and guided shot tests. Use the input
before movement scaling to check aim.

A target high above the muzzle could be in range but outside the
turn arc. In `3bbf57bd48`, the CPU checks the predicted height against
the arc and the straight path after the move ends. Keep the test
for turn distance and heading after release. A predicted opening
can still close if the target changes direction.

See the [match and move trials](../../../dev/ambition_dev_measurements/summaries/smash-exchanges-2026-12-22.md).
The Officer, Medic and Admiral could ride twice and jump off each
time with an air jump in reserve. A hit on the rider could stop
each ride. Time the jump from boarding. The shark takes longer
to reach the rider.

### Move review

The following changes use game commit `3be364ca55` and sprite source
`0adcb19b` in the renderer repository.

- Medic side special. The needle moved up during the thrust. It now
  comes out low and stays level. A direct sleep hit holds the target
  for one second. A later launch clears both timers. The hold also works in
  the air. A miss does not hold the target. A deep stab could pass
  a front guard. In `f708c6cf49`, the source sets the side of a melee
  hit. The contact gives its height. Keep the front guard test and
  the hit reaction test.
- Oiler and the Officer. Both forms use a back throw with a lift,
  bridge and slam. A rooted carry must keep the grip direction even
  if the player holds back. Medium captures show the lift and
  inversion with the Director and the Goblin. Keep the carry control test.
- PCA. Ground down special opens a marked circle. The grid turns,
  stretches and turns again. The inverse closes it. The same transform
  supplies the contact polygon. The field stays with the caster.
  The Officer could shoot PCA during the last 15 ticks after a miss.
  Air down special keeps the dive.
- Officer. All three smashes extend the forearm and wrist together.
  The forward smash is The Long Arm of the Law. All three charged
  attacks hit later and did more damage in buff form. The
  [four-seat trials](../../../dev/ambition_dev_measurements/summaries/smash-exchanges-2026-12-22.md#charged-smashes)
  include a hit and a miss for each attack and form.

A powered hit could cause damage without a launch. A small time
error let ground contact cancel the launch on the last frozen tick.
In `9e32fc53dd`, the reaction clock keeps that tick frozen.
Keep the whole tick and partial tick tests in `BodyCombat`.
The capture tests use the Smash damage policy in `519c11653b`.

### Ambition checks

Alice and Bob could each grab a guarding opponent from either side
in the [room trial](../../../dev/ambition_dev_measurements/summaries/smash-exchanges-2026-12-22.md#ambition-room).
Keep the current resident abilities. The GNU-ton checks cover his
response to a slow attack, a swing away from him and the pose of his
fighter phase. The raid check covers the return to defense after a
load and Garrett’s response to stray hits.

### First match

1. Use the [four-way setup](#four-way-fight-with-the-easter-egg-cast).
   Record a full match with four level 8 CPUs, one team per fighter.
   Save the revision, stage, seed, seats and inputs. Watch at Medium with
   sound and no overlays. Then inspect the decisions for selected exchanges.
2. Compare a duel with the same pair in the crowd. Check who each fighter
   targets, when they switch, and why. Can a third fighter interrupt a grab,
   punish a miss or escape a crowd? Look for repeated reversals, idle waits,
   attacks into protection and pursuit that leaves a better target behind.
3. Trace an approach, a defensive reply, a follow-up and a recovery.
   Record what the CPU saw, the action it selected, the accepted input and
   the outcome. Check whether a player can bait an attack and punish it.
   Check spacing, braking, shield use, parries, grabs, throws, dodges, tech
   direction and combos. Check if the CPU uses and counters each special
   when it has an opportunity.
4. Start recoveries on both sides at different heights with and without an
   air jump. Follow each attempt to stable support, a ledge option or a KO.
   Include steering, early release, jump-off, interruption and repeat use
   of the car, chicken and shark. Count successful returns per attempt.
5. Play each seat against the other three. Repeat selected situations at
   lower and higher CPU levels. Compare reaction, choice, execution and
   available counterplay. Use the [fighter brain plan](../engine/fighter-brain.md)
   to review the difficulty ladder. Repeat a failed exchange with the same
   inputs after a fix, then change opponents or stage.

The checks for CPU engagement and move variety run again since 2026-12-22.
Neither check measures decision quality in a crowd.

### Follow-up passes

| Order | Work | What to check in play |
| --- | --- | --- |
| 2 | Shared motion and reactions | Check planted feet during short dashes, pivots, braking and reversals. Check shield impact, parry, shield break, spot dodge, both rolls, directional hits, tumble, wall and floor contact, techs, getups and aerial landings. The pose must show when control returns. Compare keyboard and physical stick input. |
| 3 | Distinct fighter kits | Use the fighter table below. Review standing and running grabs, tether and command grabs, holds, pummels and all throw directions. Check the attacker's grip and the defender's pose together. Give each move a readable start, useful range and a way to answer it. |
| 4 | Sound and visual effects | Compare a miss, block, light hit and finishing hit. Match trails and flashes to active contact. Check repeated cues, speech, effects and camera framing at four-seat scale. Keep the next threat visible and audible. |
| 5 | Rest of the roster | Apply the same review to Fia, Scout, Mary-O, the Polygons, Oiler, Roo Badely (Pirate Admiral), GNU-ton and George, then the remaining fighters. Check the [protected moves](moveset-reviews.md#1-current-design-constraints) before replacing a move. |
| 6 | Transfer to Ambition | Repeat the [room and group trials](../game/smash-fighters-in-ambition.md#play-review) with allies and enemies. Check the workshop raid, Void fights, GNU-ton's shoulder duel and the Director boss encounter. Verify peaceful travel, intervention, partner safety, defeat and return to peace. |

### Fighter priorities

| Fighter | Next review |
| --- | --- |
| Alice | Check polearm reach, aerial transitions, portal entry and exit, and replies after guard. Repeat the room trial where she held shield for about a third of the sample without dealing damage. Keep the current resident defaults during the comparison. |
| Bob | Check wrench weight and recoil, the final rivet pulse, approach and follow-up timing. Repeat the rescue from both sides. In one trial he prevented the fourth hit on Alice only from the left. |
| Officer | Check steering, landings, crashes and jump-offs in both forms. Measure when the CPU finds space to tear the shirt and whether the stronger hits justify slower travel. |
| Medic | Check wing motion, the grip and the release cue on repeated rides. Check the needle, sleep and wake-up cues. Can the CPU exploit sleep and can an opponent interrupt the lift? |
| Performer | Check the wire and ledge grip on both sides, both beats of Monologue, The Line on hit and miss, and the Trapdoor exit into guard. |
| Director | Check pen motion, seeker, train and Revision in a crowd. Repeat the shared poses on the Ambition boss with the microphone and keyboard. |

The patrol car used to turn toward the nearest edge after dismount.
`eb97475267` gives it a persistent heading, launch, gravity and frontal
impact damage. `d2b2febab8` uses the actor's parts for debris.
`a_patrol_car_keeps_its_course_and_lands_after_the_driver_jumps` checks
the unoccupied car. Verify that ordinary landings and falls off the edge
do not break it. Check a hard impact and damage to the car separately.

### Reuse and later work

- Share movement and reaction poses across rigs. Parameterize timing,
  contact points and limb placement. Compose specials from mount,
  transformation, projectile and status effects for both humans and CPUs.
- Use the [moveset inspector](../moveset-inspector.md) to assemble a
  repeatable review with pose sheets, hitbox comparisons, sound previews
  and CPU match reports. Automate the counts of opportunities, replies,
  distinct moves and recovery outcomes. Keep subjective feel in play review.
- Extend the [sprite resolution review](#sprite-resolution) to the rest
  of the character catalog, props and backgrounds. Compare quality tiers
  at the same world size and camera scale. Preserve gameplay geometry.
- After the combat passes, revisit moving platforms, stage variety, items,
  match presentation, victory animations, training tools and match rules
  in the [product plan](super-smash-siblings.md#product-checkpoints).

## Playtest follow-up

### Four-way fight with the Easter egg cast

`b889ae4127` gives each fighter a movement profile and attack times.
The sprite renderer uses the same Director poses for the fighter and
the Ambition boss (`5c95c60b`). The boss keeps the microphone and keyboard.
A bottom crop moved the Performer below the ledge. The renderer now
calculates the foot anchor again when the frame size changes, even if
the origin stays fixed (`551f5e53`). Keep the crop test and check the
grip in the game.

Use the flat stage with the Director, Officer, Medic and Performer.
Give each seat its own team. First use four level 8 CPUs. Then take
each seat against the other three. Check these actions in the crowd.

| Fighter | What to check |
| --- | --- |
| Director | Fire the seeker with neutral-B. Guide Train of Thought back into the Director with side-B. Check the star at the end of Revision. In Ambition, check the pen poses on the stage boss with the microphone and keyboard. |
| Officer | Check the grip below the barrel during neutral-B. Check the flash and the recoil in both directions. Start side-B beyond each ledge and release B as the car arrives. Check that the Officer stays aboard until he crosses the lip. Repeat with B held. Jump off the roof and use the double jump. Drive the bumper into a rival. Use up-B to rise and push without damage. Repeat after the shirt tear. Check the slower run and the stronger strikes. |
| Medic | Cancel the Adrenaline dash into an attack. Test Needle Jab against a shield and an exposed rival. Hit the sleeping rival to wake them. Tap up-B on the ground and offstage. Release B just after the catch. Land and repeat. Hold B for the next ride. Jump off the bird and then use the double jump. Check that the bird flies up alone. Spend the double jump first and check that only the jump from the bird remains. Hit the bird until it drops the Medic. Interrupt Field Dressing before the pulse. |
| Performer | Check both beats of Monologue. Land The Line and cancel it into an attack. Miss and check that the delay remains. Steer the wire near both edges. Check the exit from Trapdoor. |

Check the same jump rule on the Pirate Admiral's shark. The jump from
each mount uses its own upward speed. It leaves the air jump count unchanged.
A dodge, a hit that ends the ride, or the end of the ride timer gives no lift.

`be24a9c0d3` counts additional foes in the live parts of a swing. It
excludes allies, protected bodies and single catches. A form can set
`cpu_at_damage` on `smash.change_form`. The Officer can tear off his shirt
at 45% damage or more when all opponents are far enough away.
`090ae0c8e3` gives this action priority over a shot in neutral or
disadvantage. The test `a_form_change_needs_space_from_every_opponent`
includes a long attack and a second opponent. A human can change either way at
any damage. Check how often the CPU finds time in a full match.

All four CPUs used ground and air attacks in the flat stage check.
When fighters cross, their names can overlap. Check the labels and
speech at normal camera scale before you approve the presentation.

Edit the guards, foot placement and key poses in the sprite renderer
in `ambition_sprite2d_renderer/devtools/ensemble_keys.py`. The strike
specs give the contact frames. Run `python -m ambition_sprite2d_renderer.devtools.ensemble_keys`
in the renderer before publication. Set weight, speed, attack times
and percent damage in the fighter's `data/fighters` row. Keep the
Officer's two kits in `data/movesets/officer.ron`. Only the base form
gets a selection card. The buff form takes Disperse, Hot Pursuit and The Draw
from `officer` (`05810f3c41`). Change the timing and damage of the
punches in the two fighter files. A form can take a move that its
source authors directly, even if the source borrows other moves
(`592c9c8cef`). A chain of inherited moves is invalid.

Check short runs with a reversal every nine ticks. The first few
frames must show the foot moving back under the hips. The fighter
can stop before a timed loop reaches its second frame. Use the same
distance for the planted foot and the published `gait_cycle_px`.
The four rigs share the distances in `_ensemble_gait.py` (renderer
`7678fb9d`).

Check both roll directions from guard. The six old poses kept the
hips below the shoulders. `297301c51f` (renderer `34fda834`) gives the
four fighters and both Officer forms a full turn. Check the hand
plant, chin tuck, shoulder contact and return to guard. The pen must
stay clear of the floor. Keep the movement clock and travel unchanged.

An input away from guard turned the fighter before the roll began.
`9458f97f10` keeps the initial facing through recovery. The movement
test `a_roll_travels_the_same_distance_however_the_button_is_released`
checks the back roll with the stick held, released and reversed.

Down special could leave the Performer standing at crouch height.
`dd9ea34131` restores her base size with her feet on the floor when
she enters Trapdoor. The actor test
`a_crouched_entry_keeps_its_footing_and_surfaces_at_full_height`
checks the transition. End Trapdoor with a press, then let it time
out on the next use. After each landing, raise the shield. Check that
the bubble covers her and that her name stays above her head.

#### Sprite resolution

At the same zoom, the Performer lost more source detail than Emmy.
`af80441cc0` (renderer `e69988aa`) uses the measured body and the
standing height to retain more samples from the rig. The four
fighters, the second Officer form and the stage boss use this path.
The renderer test `test_close_view_keeps_stripes_and_the_same_pivot`
checks fine detail and placement. See
[the resolution guide](../../tools/generated-visual-tools.md#set-the-resolution-from-the-size-on-screen).

The Patent Clerk missed the opt-in path. Renderer `ea0a912d` sizes
part-first sheets from the catalog and the measured idle body.
`test_catalog_sizes_parts_without_moving_the_body` checks both size
directions, shared sheets and contact geometry. Use the
[catalog audit](../../tools/generated-visual-tools.md#audit-character-texture-sizes)
and the [pilot results](../../../dev/ambition_dev_measurements/summaries/character-density-2026-12-21.md)
for the rollout. Rebuild low-density parts in groups. Check page
memory and repeat the audit after each group. Review baked sources
and placement-dependent heights separately.

Compare the Performer and Emmy at Medium. Check a close view and a
four-seat view. Keep the size in world units, contacts, sockets,
attack geometry and distance per step fixed. Exclude frame padding
and attack trails from the body measurement.

### Views: 3/4 by default, profile for speed (2026-12-14)

See the [shared view rules and row report](../../tools/generated-visual-tools.md#character-views-in-ambition-and-smash).

Jon: fighters drawn in 3/4 read better. Standing, walking and the ordinary
grounded actions draw from the front-quarter view; sprint, dash, the dash
attack, a pivot, the aerials and the rolls stay in profile. Attacks keep
their own turn tracks (`chargen/combat_turn.py`).

- **Chargen fighters:** `chargen.motion.three_quarter_grounded` moves the
  grounded rows (`THREE_QUARTER_GROUNDED`) to the 3/4 drawing and restaggers
  planted feet for it (`quarter_stance`, Eve's rule). Mallory (all three
  forms), Eve and Fia (every look) use it.
- **SVG-rigged fighters** (Scout, the polygons, the Director and the other
  hand-rigged cast) have only side drawings for these rows. Each needs a 3/4
  drawing authored before it can follow the rule.

Rolls (same day): the roll row runs on the roll's progress across travel and
endlag, a back roll draws `roll_back`, and the travel eases out.

### Smash charge regression

The first input fix proved move selection. Alice, Mary-O, Bob, the PCA,
and Sanic could start a smash. The source audit found no charge policy
on any of their 15 smash strikes.
Scout already had a charge policy in Ambition. The right stick also
supplied an attack press without a hold or release.

After the moveset compiler resolves borrowed and overridden bindings,
an ordinary smash with a windup gets a 1.4 full-charge multiplier.
The existing charge policy derives the hold point from startup and uses
the one-second maximum. An explicit policy or multiplier takes priority.
An explicit policy with a zero maximum opts out. Attack, Strong Attack,
and the right stick in its attack modes use one hold level. Releasing the
last source sends the release edge.

A grounded smash aimed behind the body can use its authored back smash.
If the kit has no back smash, use the forward smash and turn at move
start. This makes the right stick's horizontal aim work in both directions.

The hosted test held Alice's forward smash through the attack button, the
dedicated strong button, and the right stick. The charge grew while the
windup stayed fixed. The strike started on release and carried more damage
and launch speed. The same right-stick test passed in Ambition. The roster
audit covered 102 smash bindings. See the
[charge measurements](../../../dev/ambition_dev_measurements/summaries/smash-playtest-follow-up-2026-12-08.md#smash-charge-regression).

`4819d71773` extends the hosted test to Alice's gamepad up smash from
the input buffer, Scout's keyboard down smash, and Mary-O's right-stick
down smash from a run. All three held the windup, gained charge without
a live strike, and dealt more damage and launch after release. The
same suite checks Alice's forward smash in both games. Playtest the
timing on physical devices.

### Combat after the charge repair

- `8ab74633c2` shares the responsive velocity step between live steering
  and the rollout's grounded drive. The step retains `e4fddb7d18`.
  Alice and Mary-O repeated their earlier trajectories. Both stood still
  at 0.08 steering. Improve small corrections and publish each walk and
  run cycle's travel with the poses. Measure foot slip against the support.
- `4c12e515b1` gives the CPU a running smash option when a live region
  can meet a committed target before another opponent can intervene.
  The option test finds the opening and the Dennis replay still records
  his damage against the raiders. A live running-smash hit remains open.
- `a555d95c1d` times Fia's Press Brake to the palm extension. The
  fixed-offset takes preserve its contact range. In three Fia–Alice
  bouts, Fia made 45 contacts and missed 31 times, from 33 and 45.
  The sample included two jab follow-ups and one up-smash contact.
  Fia did not choose Press Brake. Check its full exchange separately.
- `134dc203f8` lets GNU-ton finish a live strike if the player moves off
  the shoulder. In the main arena with direct pursuit, his opening smash
  reached its active window and a later jab hit. The standard 60 s run
  still had no scholar attacks in Phase 2. Improve access to exchanges
  in that phase and let the shared brain choose more of the scholar's
  actions within the encounter limits.

See the [input and encounter measurements](../../../dev/ambition_dev_measurements/summaries/smash-combat-charge-and-duel-2026-12-08.md).

### Ground control and contact prediction

- Live steering and the rollout use the same ground brake. Responsive
  bodies brake with run acceleration plus friction. Momentum bodies
  keep their own coast rate. A raised guard uses its own brake and
  preserves launch speed. Small resolved stick inputs now approach a
  nonzero walk speed. At 0.08, Alice and Mary-O now move at 20.8 px/s.
  Device noise still belongs to input mapping.
  The rollout uses full stick for its own approach and retreat. Keep
  crouch, initial dash and surge as separate states in live movement.
- An ordinary rooted move brakes during its commitment. The running
  smash query uses the resulting travel during each contact window and
  checks other opponents before it admits the move. The rollout applies
  the same ground brake each step. Moves with timed impulses or velocity
  holds keep their prior forecast. Check their paths separately.
  In the live drill, Mary-O chose Shell Kick from a run and Scout
  interrupted her windup. The CPU charge now reserves time until the
  strike opens. This change does not alter player charge timing.
- Dennis dealt four damage in the workshop replay, one short of the
  existing test. He chose a short hop on the same decision as his
  Quick Strike. The optional neutral hop now applies when no ground
  attack can reach. The hosted raider test passed after this change.
- The renderer publishes cycle travel from the planted foot segments
  of each authored walk and run. The gait clock uses travel from the
  movement sweep before platform carry. The pose reader and the sheet
  sample this clock. The run and walk share phase across the gait change.
  A portal crossing does not add its change of position to the gait.
  The stop uses the presentation pose blend. Share the stop phase with
  landmarks when it affects contact. Check both foot contacts at game
  scale, especially on the first step, at turns, and during braking.
- The full GNU-ton replay can aim for a rising portal with movement
  and jump inputs. The near entrance reduced the Phase 2 approach to
  about 95 px. Scout's held jump then peaked 5 px below the opening.
  Lowering it let him reach the upper portal. The open pair returned
  him to the floor about 0.28 s later. That pass closed the portal after use.
  In the full repeat Scout landed on the raised ground twice, dealt
  14 damage in Phase 2, and reached Enrage. GNU-ton attempted two jabs
  in Phase 2. Move more ordinary fighting decisions to the shared brain
  and check how giant actions interrupt the exchange.
- The Fia–Alice sample fell to 24 contacts and 41 misses for Fia.
  The repeat with timed contact regions for planted grabs gave 25 and
  40. One grab still began 213 px away with Alice 149 px above Fia.
  Check the age of the target observation, the aerial overlaps, and
  moves with a lunge. The repeat after the neutral hop change gave Fia
  29 contacts and 49 misses. She completed an up throw after one grab.
  The three bouts still give mixed results for sustained fighting.

See the [ground motion, gait and encounter measurements](../../../dev/ambition_dev_measurements/summaries/smash-ground-motion-and-shoulder-access-2026-12-08.md).

### Exchanges and stance

- Keep steering with a queued press through its emission frame. A jump,
  roll, blink, burst or guard chooses its own frame. Read the new stance
  before choosing an attack. Ground steering and an attack can share a frame.
- Test planted grabs against two plausible continuations of the delayed
  target observation. A free opponent can slow down during the delay.
  This check uses the same observation for both forecasts. An unseen
  portal crossing can still invalidate that observation.
- Use the move's active regions with the rooted-body forecast for running
  smash admission and for charge timing. Apply the start impulse only to
  the forecast for an attack that has yet to begin.
- Fia's Set Pin transfers weight into an open palm. The running strike
  uses a start impulse and a longer contact window. Both hit in the
  control takes. Fia did not choose Set Pin in the three reference
  bouts. The total fell from 56 to 50 contacts and 288 to 284 damage.
  Use individual exchanges to improve approach and follow-up.
- Give the gameplay gait priority over the combat walk and stop rows
  while the body still has a distance sample. Fia now stops in 30 px
  from a full run. Her walk at 130 px/s drops from 4.9 to 3.3 cycles/s.
  Check the first foot plant and loop seams in human play.
- Keep the existing Phase 2 route. Two tests deferred giant orders for
  the duel or for boarding. The first kept the same two jabs. The second
  left no Phase 2 scholar attacks. A change that kept the scholar on his
  shoulder after a grounded hit left one jab and more quiet time. All
  three changes were reverted. Check how the scholar approaches and
  regains contact with an opponent after both bodies move.

See the [stance and exchange measurements](../../../dev/ambition_dev_measurements/summaries/smash-stance-and-exchanges-2026-12-08.md).

### Portal recovery

- Alice and GNU-ton open the pair at the start of the cast. A 0.42 s
  opening gives the camera time to frame the apertures during the fall.
  One initial push makes a short arc when the floor or blast line is
  close. The ordinary fall law then carries the fighter through the
  entrance. A hit can end the cast. The usual recovery cost still applies.
- Neutral horizontal aim selects an available stage support. Directional aim
  can shift the exit along it. A buffered special keeps the aim of the press.
  The moves have no nominal recovery range in Smash. The CPU can plan a
  return from outside the old 235 px range. If the support search finds no
  clear aperture, use the stage spawn column above its highest surface.
  The CPU approximates this route as a return to support. Check its choices
  at the blast boundaries in live matches.
- The two mouths and the space below them enter the desired cast frame.
  Only the fighters require immediate containment. Aimed teleports such
  as Scout's Phase Shift use the same destination query for arrival and
  startup framing. Native blink execution, the aiming reticle and the
  camera use the same committed direction and swept destination query.
- A recovery pair in a match can guide a fitting body inward at a rim
  contact. The tangent move must be clear of solid geometry. Other
  held pairs keep solid rims unless they select the same response.
- Alice landed on Narrow after a far-left recovery. GNU-ton landed on
  Platforms after a low, aimed recovery with rim contact. The hosted
  tests use ordinary gamepad up-special inputs and check that the fighters
  keep their stocks. Check casting, sound and interruption in human matches.
- Alice's and GNU-ton's pairs stay open for 5.5 s after the opening. A hit
  can still stop the opening. Once a connection opens, any eligible body
  can use it. The camera frames both mouths during startup and includes
  them again when a fighter comes near an opening from the front.
- Onstage, the move first looks for a clear exit above a landing surface
  in the aimed direction, or ahead on neutral input. Offstage recovery
  retains the unlimited search and stage spawn fallback.
- If a body spans a portal and a later cut exceeds its material budget,
  the movement step keeps the admitted links. This lets the body withdraw
  without closing either pair. A focused test covers withdrawal from two
  nearby pairs. The reported jump and up-special trap may have a different
  cause.
- In a medium-quality match capture, the simultaneous jump and up-special
  started GNU-ton's cast offstage. He fell into the entrance, moved about
  104 px toward the stage at transit, and landed with both mouths open.
  The sampled camera center moved about 6 px between the frames on either
  side of transit. A separate press during hitstun did not start the cast.
  After landing recovery ended, a second jump entered the exit and returned
  through the same pair. Directional input then moved him away. A jump
  during landing recovery did not fire.
- Both fighters later had active pairs. The first expired while the second
  remained in use. Onstage neutral up-special moved GNU-ton 100 px forward
  in a take with a passive opponent. An opponent interrupted the opening
  in a separate match.

### Match reset and Scout's inputs

- Delete starts a new match from the prepared seats. It keeps the fighter
  selections and the human and CPU assignments. The match clock, stocks,
  fighters, and their owned combat objects start again. The cast camera
  clears its old frame when all its subjects change.
- The hosted test used Delete with two human seats, then with two human
  and two CPU seats. It checked a new match identity, stock restoration,
  and the same fighter forms and controller assignments.
- V uses Scout's exploration projectile slot. Smash excludes that slot
  through its rules. Authored move projectiles and Phase Shift use their
  existing inputs.

### Scout's blink

- Phase Shift uses the native digital departure and arrival, body warp,
  sounds and poses. Its Smash move still sets range, timing, ledge
  assistance and recovery commitment. Move playback sets the arrival
  pose from the transit event. The camera can finish its easing after the
  move ends. Native movement blink sets its arrival pose on the body.
- The quick-blink preview remains during the preparation after button
  release. The home camera starts tracking the resolved destination during
  preparation. Both Precision Blink and Contextual Blink remain available.
  The separate held-item blink and its shockwave are removed.
- Verify the original quick and precision inputs in Ambition and the
  Phase Shift recovery timing in Smash with a gamepad.

### Aerial coverage

- Scout's neutral aerial samples the blade as it passes the front, top,
  back and underside. The forward and backward cuts read local strike
  shapes from the articulated sword as each window opens. The sheet also
  has a combined shape for queries that need the full sweep. The forward
  and backward clips use 14 poses. The neutral and upward cuts still use
  regions from the moveset. A continuous strike can hit each target once.
- The neutral aerial contacted Goblin once in each of five takes. The
  target at the more distant rear offset took its hit during the third
  region. The directional aerials still need broader exchange evidence.
- Fia's Press Fit threatens the space from her shoulder through the thrust
  and stays active as the arm extends. Three hosted takes hit Alice. A
  fourth missed below the thrust by 3 px. It made contact in six of nine
  attempts in the repeat bouts. Overall damage fell to 260 from 284.
  Check rising and falling exchanges before widening the attack again.
- Fia's ground and air rising palms share a motion recipe. The first
  active region covers the forward scoop and the second covers the
  extension above her. The low sweep, rear heel and downward stamp use
  successive regions for the same reason. Each move can hit its target
  once across those regions.
- In a controlled exchange the low sweep beat Alice's tilt input and
  Set Pin hit her during the resulting hitstun. Fia's grab caught Scout
  during shield once the setup put his feet on the stage. In one CPU bout,
  Fia's rear heel made contact twice in three uses. Check whether CPUs can
  find the sweep and grab openings in a live bout.
- The brain now checks a segmented swing against the region that is active
  when the opponent can reach it. In one 40 s Alice–Fia bout, both of Fia's
  jabs landed in one string. Alice converted a grab into a pummel, up-throw,
  and Nonce Flick. Check this result across opponents and human play.

See the [shoulder combat and normal attack measurements](../../../dev/ambition_dev_measurements/summaries/smash-shoulder-combat-and-normals-2026-12-09.md).

See the [persistent portal and Scout aerial measurements](../../../dev/ambition_dev_measurements/summaries/smash-persistent-portals-and-scout-aerials-2026-12-09.md).

See the [sustained duel and strike-track measurements](../../../dev/ambition_dev_measurements/summaries/smash-sustained-duel-and-strike-tracks-2026-12-09.md).

See the [recovery, blink and aerial measurements](../../../dev/ambition_dev_measurements/summaries/smash-combat-follow-through-2026-12-09.md).

### Fighter control through GNU-ton's enrage, and the armed press

- The shared fighter now controls GNU-ton's scholar from the first
  Phase 2 handoff to the end of the fight. His body takes blows as a
  fighter while it does. See [GNU-ton as a fighter](../game/gnu-ton-fighter.md).
- An armed attack press holds a neutral stick until it is emitted, as
  its admission forecast assumes. In eight-run bouts Alice–Fia hits rose
  from 197 to 230 and Goblin's from 33 to 51.
- A fighter jumps onto the perceived support its foe stands on when no
  attack can reach it.
- Rejected: a forecast-spread admission rule that scales the accepted
  miss by perception age and commitment. It cut hits and kept misses.
  Most misses are short or behind the strike. Fia's neutral aerial is
  the brawler's forward box; give it a pose and region that cover both
  sides.
- Scout's Smash forward aerial now starts on frame 7 (it was 12).

See the [enrage and armed-press measurements](../../../dev/ambition_dev_measurements/summaries/gnu-ton-enrage-fighter-and-armed-press-2026-12-09.md).

### Phase 1 pursuit, the buck, and Fia's Flywheel

- GNU-ton's return pairs stay open for pursuit in every phase. The
  buck's throw volume now covers the rider on a reared back and stays
  over the back. See [GNU-ton as a fighter](../game/gnu-ton-fighter.md).
- Fia's neutral aerial is Flywheel, a split kick from the shared chargen
  recipe `split_kick()`: front and rear volumes measured from the posed
  feet, active from frame 3. Its misses are no longer behind her.
- A boarding jump is predicted as the steered jump the body makes.
- Rejected: an attack carriage that keeps the forecast's travel before
  and during the strike. The neutral hold before the press stays; it
  scored more hits in both reference bouts.
- The 19 hp loss was a live content reload during a replay, not damage.

See the [Phase 1 pursuit and Flywheel measurements](../../../dev/ambition_dev_measurements/summaries/gnu-ton-phase1-pursuit-and-flywheel-2026-12-09.md).

### Earlier playtest work

Work in this order. Restore smash inputs. Tune ground control on Alice
and Mary-O. Measure and correct the foot motion. Then use sustained
matches and GNU-ton's encounter to test attack selection. Extend the
rest of the roster after the reference fighters are good to control.

- An earlier change gave the running attack priority over a
  smash press. The dedicated strong input also supplied a strength hint
  without an attack edge. Keep ordinary, explicit tilt, and smash intent
  through the action buffer. For a smash with the normal attack button,
  accept a recent directional flick for six subsequent ticks. The stick
  rearms below 0.35 and the flick needs 0.8. The Smash layout also gives
  keyboard B and right-stick click a dedicated smash press. The right
  stick can still be set to Tilt Attack or Smash Attack.
  The hosted keyboard and gamepad test
  `smash_inputs_survive_running_and_buffering_on_the_host` covers the
  three stick gestures, the ordinary dash attack, both right-stick
  modes, and a dedicated press buffered through recovery.
- Before the change, `fighter_motion` measured 55 px and 0.33 s to
  stop Alice from a full run. The opposite stick let her travel 157 px
  farther and took 0.92 s to move back. The responsive ground law now
  uses traction to stop movement in both cases. Alice now travels 22 px
  and starts moving back in 0.15 s. Her held dash attack travels 55 px
  where it traveled 154 px before. The authoring
  pack that builds Mary-O now declares her fighter facet. Before this
  change, her Smash seat used the adventure movement law and reached
  300 px/s. Her current fighter tuning uses the responsive law and
  keeps her own jump and fall profile. From a full run, the release
  distance decreased from 112 px to 27 px. The two fighters still have
  different jump, drift, and run speeds. Check the shorter attack travel
  and Mary-O's shield and landing behavior in play.
- The foot motion also needs correction. Alice's old run clip uses a
  slow, sinusoidal foot path at full run speed. Use the shared humanoid
  sequence for touchdown, load, push-off, and flight. Keep her pole carry.
  Use the shared flat step for the walk. Start the stop pose at stick
  release while the body brakes. On the same stage and inputs, the pose
  started nine ticks earlier in the medium-quality capture. The later
  gait change makes the loop follow travel along the ground. The climb
  pose already uses distance along a surface. Check the stop
  and turn transitions at gameplay scale and over a range of speeds.
- Keep a contact region for each strike and its active interval. Use the
  joined bounds for broad scoring and use the active regions in the
  rollout. GNU-ton uses contact time to admit ordinary strikes and uses
  time to contact and duration to rank them. Check the full encounter
  with his conductor active. The rollout still uses bounds for each
  volume. Gameplay and prediction still sample each sprite strike at the
  start of its active window. Resolve bounds with the prepared moveset
  when it has the body and art sizes and the match move timings.

In three rung-5 bouts, Scout and Goblin started 129 moves and missed 50
attacks per live minute. The prior sample was 128 moves and 58 misses.
Damage per live minute increased from 243 to 287. Rung 5 does not use the
rollout. The trace shows more jabs that made contact and fewer grab
attempts. Some attacks still missed above and below the target.

In the repeat Fia–Alice sample, Fia used no Kickstarts. She made 33
contacts and missed 45 other moves, up from 30 contacts and 30 other
misses in the prior sample. Her six smashes all missed. Use these
exchanges to examine why she starts moves while Alice can leave their
contact regions.

The 28 s shoulder replay gave the same result with both admission
rules. In a 60 s run in the main arena, the scholar still chose only
two jabs. His jabs did no recorded damage. The player dealt one point
of damage across 41.5 s in Phase 2. This run still gives no evidence of
better exchanges with the scholar in the main encounter.

Boss construction reads its authored profile from the selected catalog
(`782a2717a3`). The boss entity owns its phase and reward state. The
startup copy of the profiles and its session reset are gone. The 60 s
main-arena replay produced the same report after this change.

The [follow-up measurements](../../../dev/ambition_dev_measurements/summaries/smash-playtest-follow-up-2026-12-08.md)
give the motion, art, and encounter probes.

Not playtested yet: input feel and control, visible
foot contact during transitions, the quality of sustained exchanges,
and GNU-ton's defense and punishment in the full encounter. The Scout
and Goblin match must show better exchanges, with meaningful attack
choices and ways to answer them. Use the contact and whiff counts to
locate exchanges to review.

## 1. The product target

Make a good fighter easy to author, fun to control and good to fight. A
shared humanoid rig must yield useful poses and attacks on another body
without a new animation system or extensive manual work. A CPU must be
able to use the same combat capabilities in a boss encounter, not only in
a stock match. GNU-ton on his giant is a primary customer, and adding Fia
is a concrete authoring test. Smash quality is important because it tests
these capabilities under controlled conditions.

A player must want to fight another round with the same fighter. The player
must be able to move with purpose, choose an attack for the situation, see
what happened, respond to the opponent and learn from a loss. A character
must have a reason to choose more than one attack. The opponent must have
an answer to its strongest options. A powerful move is useful if its cost
and counterplay are clear. Exact competitive balance can wait.

A good fighter is the combination of movement, normals, aerials, specials,
defense, recovery, reactions, sound and art. The combination must work in a
fight. A long list of executable specials, a good contact sheet or a CPU
win rate is not that proof. Keep Ambition's distinct movement rules and
explicit design constraints. Replace provisional mechanics and content
when a better solution exists.

### 1.1. Use a proven game as a reference, not as a specification

Super Smash Bros. Melee is an older game with good combat. Age is not a
reason to dismiss its solutions. Treat its source as primary evidence of
how its mechanics work and a strong reference when Ambition's behavior is
not yet good. It is not the authority on Ambition's intended behavior.
Aim for a modern platform fighter with responsive controls, readable
combat, useful movement, precise commitments and meaningful counterplay.
Do not require players to learn awkward inputs to get basic control.
Preserve a high skill ceiling through decisions, timing and movement.

The implementing agent often has a Melee checkout at
`/home/joncrall/code/melee`. Use the
[combat mechanics reference](../../related-work/smash-melee-combat-reference.md)
for source locations and the
[Ultimate reference](../../related-work/smash-ultimate-fighter-reference.md)
for modern movement and timing measurements. Compare a suitable fighter
or action, not only a roster average. Use the old source to understand
mechanical relationships and the newer game to inform control and tuning.
Neither reference sets Ambition's damage, speed, geometry or frame values.

Before a substantial change to movement, input, action transitions, attack
coverage, spacing, hit response, defense or recovery, or when a fighter
has a weak exchange:

1. Identify the actual problem in Ambition and the gameplay effect wanted.
2. Read the relevant Melee path when the checkout is available. Follow
   the transition and its callers, not only the matching function name.
   Check the modern reference when it gives relevant measurements or
   control behavior. Look for useful distinctions that Ambition omits.
3. Choose a disposition: adopt the behavior, adapt it to Ambition, retain
   a better existing solution, or defer it for a stated reason. A difference
   is not automatically a defect. A missing classic mechanic is not a task
   unless it helps a current fighter or exchange.
4. Implement through the existing body, action, movement and combat owners.
   Use ordinary inputs to compare the old and new Ambition behavior in a
   real exchange. Measure the relevant intervals or movement when needed.
   Record the reference path and revision, decision and result in the
   existing packet's review or commit. A few lines are enough.

Use a small first comparison during FQ1, especially ground movement into
an attack and an aerial attack into landing. Do not wait for a complete
Melee audit. Do not repeat a comparison for each art or data adjustment.
If the reference checkout is absent or a value depends on missing game
data, state the limit and continue with the available evidence. Do not
make Melee a build, test, runtime or submodule dependency. Do not copy
decompiled source, game data or assets into Ambition.

Modern control conveniences (such as a forgiving buffer or a convenient
short hop) are candidates, not automatic additions. Retain the tactical
cost of a committed action even if its input becomes easier. In particular,
separate animation length, action permission, motion, attack windows and
landing consequences. Do not require L-canceling, a particular dash dance
or other Melee-specific techniques as acceptance criteria. Keep portals,
local gravity, body-relative motion, time domains and game-specific rules
in the shared architecture. Do not translate a C motion-state table into a
new global body state machine.

## 2. Reference customers and redesign authority

The roster in `game/ambition_demo_smash/assets/data/smash_rules.ron` has 25
slots at the reviewed revision. Preparation filters by loaded content and
stand-in policy. Use the hosted composition. Inspect the effective body,
repertoire, facet, form and controller, not only the declared roster.

| Customer | Purpose |
| --- | --- |
| Scout (`player_robot_v3`) and Goblin (`goblin`) | Quick reference matchup for movement, ordinary attacks, exchanges and transfer to an ordinary enemy. |
| Alice (`npc_alice`) | Reference for chargen humanoid poses, locomotion, attacks and portal recovery. |
| GNU-ton (`npc_gnu_ton`) | Playable fighter and actual boss-duel customer. Improve his kit and CPU early. |
| Fia (`npc_fia`) | New fighter from an existing chargen body; prove authoring reuse and distinct combat without a bespoke rig or executor. |
| Mary-O (`mary_o_tall`) | Use Mario as a close mechanical and motion reference. Correct her current combat problems. |
| Oiler (`npc_oiler`, `npc_oiler_buff`) | Two styles with a form change; proof of distinct gameplay and reusable motion on different proportions. |
| Performer, Pirate Admiral, Projectile Polygon, Officer, PCA | Targeted witnesses for the protected concepts in [moveset reviews](moveset-reviews.md#1-current-design-constraints). |

Start a short Scout/Goblin baseline if useful, but do not wait to perfect
that pair before working on Alice and GNU-ton. Select the pair that exposes
the next shared problem. Use actual bouts early. Do not defer GNU-ton's boss
fight or the second chargen character until all the Smash cast is polished.

### 2.1. Authority to replace provisional work

The current protected concepts are the short list in
[moveset reviews](moveset-reviews.md#1-current-design-constraints). Almost
all existing attacks are provisional, including most with prior maintainer
feedback. Earlier comments and tests are evidence of past decisions, not a
requirement to keep their output. Preserve current protected concepts, known
character identity, narrative facts, deliberate game rules and architecture
invariants. The agent owns the remaining moveset and visual decisions.

The agent can replace entire moves, kits, choreography, poses, stances,
locomotion, attack and reaction animation, motion recipes, rig structure,
IK, proportions, equipment, effects, sounds and generated artwork. Change
button assignments, timing, geometry, damage and mechanics when useful,
except for a protected concept or explicit button assignment. Do not retain
an ineffective design because it has many existing assets or tests. Update
obsolete content-specific expectations with the intended replacement;
retain tests of actual capability, safety, shared semantics and protected
behavior. Do not delete a meaningful test merely to get a pass.

Author runtime art in code through the existing sprite, motion, rig and
publication owners. Improve or replace shared generation tools where they
prevent good results. Keep recognizable character designs and verify the
result at gameplay scale. No permission to copy Melee code or assets.
Do not ask for approval of each provisional art or move decision.

## 3. The fighter authoring loop

Do the following for one fighter, then play it against a different fighter.
Do not assign a whole roster of independently authored moves before a pair
has a good fight. Use the references to help find and correct weaknesses, not
to fill a checklist of borrowed mechanics.

1. **Design the game plan.** Write a short description: preferred distance,
   speed and movement, ways to enter and escape, ways to start and finish
   an exchange, aerial role, recovery limits, weaknesses and answers. Use
   the current moveset as evidence, not as a constraint except for the
   protected concepts in §2.1.
2. **Audit the real repertoire.** Seat the actual fighter under Smash rules.
   Record each intended input family: jab/string, tilts, dash attack,
   smashes, aerials, grab/throws, specials and recovery. Check the accepted
   move, selected clip, contact, cancellation, recovery and useful reach.
   Distinguish intentional omissions and fallback moves from broken input.
   A mobility move need not hit. Check relevant gear and form variants.
3. **Make movement and normals good first.** Tune walk/run/turn, jump and
   short hop, aerial drift, landing, buffering and actionable recovery as
   needed. Use §1.1 for important behavior changes and compare a suitable
   reference action. Give every ordinary attack a reason to be used: fast close
   pressure, a safe poke, an anti-air, an approach, a combo starter, an
   escape, a finisher or an edge threat. Do not make the same attack larger
   and stronger on every direction. Establish usable engagement ranges and
   forgiving, readable threat coverage using §4.1. Evaluate hit, shield and
   whiff separately.
4. **Make exchanges work.** Establish useful follow-ups at low damage,
   displacement and juggling at higher damage, a real finisher, and at
   least one escape or reversal. Check spacing, jump-in, shield/grab,
   dodge, landing pressure, launch, tech and ledge/recovery. A follow-up
   need not be guaranteed. Identify whether it is true, escapable, a read
   or a punish from the observed return of control, not a declared cancel.
   Check what the defender can do during hitlag, hitstun, launch and landing,
   not only what the attacker can chain.
5. **Make specials express the fighter.** Each special needs a purpose in
   the game plan or a justified expression of its identity. Check the
   complete occurrence: charge, launch, steering, hit or miss, end, return
   to control, interruption and cleanup. Keep only the protected concepts. Do not
   add a new mechanic merely to make the four buttons different.
6. **Author the complete action.** Use the existing rig, motion and part
   tools in code. Make anticipation, weight shift, contact, follow-through,
   return to stance and interruption readable. Use actual grip, limbs and
   body shape. Aerial attacks must show direction and momentum. Improve
   reusable motion recipes for the same physical action. Adapt them to
   anatomy, equipment and fighting style. Replace weak art and rigs. Inspect both facings,
   actual scale and the selected runtime row. Review the sound of both a
   miss and a hit. Separate light, heavy, shield, grab and launch cues.
7. **Play, measure, change, repeat.** First use a controlled scenario and
   then a real opponent. Make a small before/after capture. Repair the
   owner that failed. Do not compensate for a rejected action with larger
   art, for a stale forecast with more damage, or for a wrong clock with a
   longer active window. Iterate until the pair has a readable, useful
   exchange and the fighter has a distinct game plan.

A simple per-fighter review note can name the move, intent, observed
failure, change and evidence. Do not make a second authoritative moveset
catalog or add required metadata to every move. Keep authored facts in RON
and generated motion in their existing sources. The notes are for review.

## 4. Diagnose the whole exchange

Use the existing action and observation owners. The following are questions
for the current checkout, not claims that every older defect remains open.

| Question | Existing owner / evidence |
| --- | --- |
| Did the real press select the expected move? Was it buffered, refused, replaced or consumed? | ACT1, prepared repertoire, native action acceptance, `MovePlayback` instance and input trace. |
| Do freeze, charge, active time, recovery and reactions agree? Does a hit interrupt the old action? | ACT2, CR1, native reaction and action time. |
| Do the pose, effective volume and active interval agree after the Smash timing facet? | CLIP1–CLIP3, prepared source-motion binding, actual `CombatGeometryView`, rendered take. |
| Does the weapon, body part or effect show the extent of the threat? | The per-strike depiction and geometry rules in [character combat quality](../game/character-combat-quality.md). No generic fallback art as final quality. |
| Does a hit produce readable impact and a usable next state? | Native accepted reception, hitlag, launch, stun, landing, ACT3 floor episode, reaction and control. |
| Can the fighter return from an offstage state? | REC1–REC3; actual support after a recovery, not its start. |
| Does the CPU use what the human can use, and answer the other fighter? | Existing fighter brain, observation, forecast and ordinary controller input. |

Fix the shared mechanism for a concrete failed scenario. Do not add a
fighter-ID branch, a second damage clock, a second pose system or a separate
NPC attack executor. An authored attack can have generous visible reach.
Use the following early work slice to improve actual hit opportunities,
not just the numerical size of the hitboxes.

### 4.1. Attack coverage and engagement spacing (FQ1 priority)

The maintainer reports that attacks often feel too narrow or poorly spaced
and have little chance of hitting. A normal attack should be reasonably
forgiving within its intended situation, including against a smaller or
moving opponent. Deliberate whiffs, tipper rewards, directional weaknesses
and an opponent's ability to evade remain valuable. Do not expect pixel
accuracy from a player trying to land a sword swing or kick. Design the
threat region and its time course as gameplay, and make the art communicate
it. Do not accept an ineffective attack merely because the art and debug
geometry overlap. This is a shared combat problem with immediate Smash,
chargen and GNU-ton customers, not a late roster tuning pass.

**Starting evidence (static review at `fca2d7174774`, not current match
results):**

| Evidence | What to investigate |
| --- | --- |
| `scripts/measure/measure_strike_area_over_body.py` records a 2026-09-13 sample of 9 fighters and 141 moves: 67–100% of individual moves on the formerly stingy fighters had a peak strike bounding-box area below their own body area. `authored_coverage.rs::strike_region` also records the 2026-10-31 playtest: Alice's jab and up tilt passed over a nearly overlapping Pointed Polygon. | Reproduce using current effective geometry. The old area ratio is a warning, not a target or a current census; bounds can overstate the actual convex area. |
| `crates/ambition_characters/src/brain/fighter/options.rs`: `side_gap` subtracts both bodies' half-widths. `movement_options` compares it to `my_reach * 1.15`; `my_reach` is the maximum `Basic`/`Smash` frame reach. `crates/ambition_combat/src/authored_coverage.rs` sets that reach from the forward body-local bound. | The movement band mixes edge gap with center-relative reach. For aligned boxes with an attacker half-width of 15 px and a forward strike ending 50 px from its center, the geometric outer edge gap is 35 px, but this band treats gaps up to 57.5 px as in range. Check also `incoming_attack` and other readers of the two conventions. The magnitude in a real bout is unmeasured. |
| `options.rs`: `ADMISSION_SLACK_PX = 24.0`; `coverage_fit` scores radial distance against `extent_toward`'s far edge, while admission also uses near/far spans and led observations. | Check the reason for a selected whiff: spacing, prediction, near-side hole, far-edge score, legality or execution. Admission's slack is a separate center-relative forecast tolerance, not an extra 24 px of spacing-band error. Do not delete anticipation, widen admission globally or rewrite the brain on static suspicion. |
| Renderer `authoring/swing_effects.py` describes the hitbox as the trail. `game/ambition_demo_smash/assets/data/room_rules.ron` sets `art_hit_area_min: Some(0.5)` and `authored_coverage.rs::strike_region` joins art-derived volumes back to the root. | The minimum-size and root-join policies already compensate for stingy art. Measure their actual effect and what dead zones remain. Neither guarantees useful directional coverage; compare home rules, which need not have the same floor. |
| `crates/ambition_combat/src/moveset/strike_volume.rs::MoveStrikeBody::hitbox` samples sprite geometry at `clip_phase_at(window.start_s)`; `authored_coverage_of` shares the window-entry convention. | An animated swing can move away from its fixed local active shape. Check the live sweep, not just animation frames. Segmented active windows and explicit native volumes already exist. Distinguish motion of a whole body from motion of a limb within its attack. |

At the start of FQ1, the fighter kit used resolved coverage and the rollout
used forward reach and body heights. The rollout now uses the kit's bounds
(`7f76d01049`). GNU-ton's `duel_choices` used coverage from the fallback
shapes in `MoveSpec::frame_data`. Compare that decision with the live
exchange. Score commitment, spacing, and other tactical effects after the
geometry query. An attacker can have good contact in more than one part of a
strike region.

For aligned boxes, the set of target centers that can make contact is the
strike box expanded by the target half-extents. The geometry crate already
uses this construction for box sweeps. Use the same region for a point test
and a line query. Evaluate separate regions when a gap between strikes matters.
This can also give movement a set of useful positions. Intersect that set
with stage support before using it to choose an approach. For a convex strike,
use the atlas to find where the box approximation gives a wrong answer before
adding a more exact region.

**First playable implementation slice:**

1. Record a small baseline in the actual Smash composition: short jab/poke,
   sweeping tilt or weapon attack, anti-air and aerial on Alice, Scout,
   Goblin or GNU-ton. Include a smaller target (e.g. Pointed Polygon),
   different relative heights and a moving opponent. Reproduce a close-range
   miss and a range-selection miss if still present. Capture with geometry
   both on and off. Compare a corresponding Melee normal and moving strike
   via the [reference](../../related-work/smash-melee-combat-reference.md).
2. Fix confirmed spacing convention errors at the common brain owner. Use
   one documented body-relative convention for range comparisons, including
   target extent exactly once and the near side of a region where relevant.
   Preserve intentional stand-off margins and reaction delay. Test touching,
   overlapping, short/tall and differently sized bodies, both facings and
   local gravity. Trace the attack offer and actual movement at the boundary.
   A longest normal may be a useful rough bound, not a universal ideal
   distance. Use situationally legal, useful attacks, opponent movement and
   threat ranges to choose engagement distance; improve this incrementally
   with actual misses. Keep ranged zoning and mobility-only moves distinct.
3. Improve the authored attacks. Author coverage deliberately, with near
   and far reach, height, sweep thickness, active time, and attacker motion
   serving the game plan. Use multiple native volumes or motion-following
   shapes when appropriate. Shared punch/kick/weapon recipes can emit
   anatomy-aware gameplay volumes independently of exact render contours;
   a designer must be able to override them. Redo poses, footwork, effect
   trails or whole attacks if needed to make generous coverage readable.
   Don't globally inflate every volume or remove intentional holes. Check
   whether ordinary thrusts and sweeps need different root-join behavior.
4. For a demonstrated moving-strike failure, first try the existing
   segmented geometry/explicit volumes. If that is inadequate, improve
   the common resolution/track or sweep path and its cheap AI forecast
   together. Melee independently authors radius/offset/bone attachment,
   then updates the position and retains the preceding one. Study the
   distinction, not its C implementation. Retain correct empty samples,
   contact identity and rehit policy across shape updates; extra samples
   must not become extra damage pulses. Preserve committed facing, body
   transforms, portals, proper time and rollback. Do not tie collision to
   render frame rate or duplicate an NPC-only collision path. Prepare
   reusable geometry once where possible, and measure any hot-path cost.

**Attack coverage atlas:** extend the existing observatory only as needed
for an on-demand, small sweep of actual runtime contacts. Use the ordinary
input/acceptance road and current effective geometry, not a synthetic
rectangle-overlap simulator. For a representative move, sample valid
starting positions in attacker-local side/down coordinates (record the
initial and contact-time positions; bodies may move or collide). Reuse
existing spacing probes and add vertical placement or paired input schedules
only when needed. Record first/last active interval, actual accepted move,
contact/guard/avoidance, nearest miss and action consequences. Show a 2-D map
of hit/miss at sampled offsets, distinguishing invalid placements, rejected
inputs, intended non-damaging actions and protected/blocked contacts. A
static map says what can connect for that setup, not a probability. Repeat
selected cells with timing variation, approach, retreat, jump/fall and
posture to identify robust versus timing-sensitive opportunities. Use
coarse-to-fine probes around meaningful boundaries, not exhaustive per-move
or startup validation. Render representative misses and hits at game scale.

Use the same placement and input schedule for a take and its render. Add new
scenario inputs to `ambition_sim_harness` when a real exchange needs them.
For example, use a target's guard press to measure block and recovery from
the same initial offset as a passive-target take.

The first atlas used Alice and Pointed Polygon with regenerated art. Alice's
jab hit at forward offsets of 12, 32, and 54 px with the target 4 or 16 px
above her center. Her forward aerial hit at 54 px when the target started
16 px above her center. It missed from 12 and 32 px at that height. In the
32 px case, the bounds overlapped and the strike hull missed. The lower cut
in renderer revision `73f63a38` hits once for 8 damage from the same start.
The hit at 54 px and the miss at 12 px remain. On the first active tick of
the 32 px take, the old box bounds overlapped by 4.9 px. The strike and
hurtbox projections had a 6.9 px gap along one strike edge normal. The new
cut overlapped by 2.7 px on the limiting axis and did damage. A query can
cache the strike edge normals and the box axes. Expand each projected
interval by the target's projected half-extent to test contact. Use that
query to compare future forecasts against the recorded receipts.

Alice's Signature publishes a single hull for the full cut. A second
active window would still read that hull. The renderer can already publish
separate shapes for multiple named contacts. Use those shapes and contiguous
active windows when a strike needs several poses. The existing pulse keeps
one hit record across those windows. Measure how far the source geometry
moves between samples before adding a sweep for that motion.

The shoulder-platform baseline used `fight_discovery` in
`gnu_ton_shoulders`. In a 28 s aggressor run, the scholar used two jabs in
the first phase. With the shared strike resolver he used two down tilts
instead, on the same map and seed. Neither run recorded damage from his
fighter moves. Scout dealt 17 damage and took four hits in each run.

The center-to-edge spacing fix (`03939452ca`) made the CPU approach in the
controlled range test. The [FQ1 measurements](../../../dev/ambition_dev_measurements/summaries/smash-fq1-contact-2026-12-08.md)
show an increase in attack whiffs after that fix and a decrease after the
contact region score. The new median is still above the first. Rung 5 has
the rollout disabled. The rollout has a separate test for the projected
anti-air contact and the gap before a thrust.

The ground transition take started Scout's forward tilt and dash attack
from the same 64 px forward, 4 px up target offset. They hit Goblin once
for 6 and 8 damage, respectively. The earlier dash take lost its run
gesture when the recorder reduced stick deflection on the press tick.
The recorder now keeps full deflection. In the aerial transition take,
Scout landed on action tick 13 and buffered jab on tick 24. The jab
started on tick 27, at the end of the 14-tick landing lag.

**Acceptance for this slice:** show a before/after case where a normal
attack that ought to connect now does, including a near-range or vertical
coverage case; show the same move still whiffing or being defended when
appropriate. Show the CPU entering a usable attack range and executing a
contact or a plausible response in a live exchange; compare the existing
match-report attack-whiff causes/rates with the same scenario and repeated
seeds, not recovery or mobility misses. For a changed sweep, demonstrate
contact over its intended path without duplicate hits. Record the geometry,
spacing, art and timing changes and any remaining limitations. Do not gate
progress on a hit percentage, area ratio, universal minimum reach, exact
Melee dimensions or every move connecting. Carry the proven method into
Alice/Fia authoring, GNU-ton's boss duel and one home-rule NPC encounter.

## 5. Use the observatory for an exchange, not only an isolated move

The current tools already provide most of the fast iteration path:

- `moveset_takes --characters ID --verbs V --target ID --spacing PX`:
  record accepted moves, contacts, geometry and consequences. Choose a
  passive target to isolate the move and a real CPU to ask a different
  question. Use `--chain` and `--chain-at` for input timing probes. Use
  `--target-guard START:END` to hold guard through ordinary target input.
  Use `--target-press VERB@TICK` when the target needs to attack.
- `moveset_render --character ID --verb V --spacing PX --overlay on|off`:
  view the real draw with and without combat volumes. Use `--face-left`,
  `--view-width 0`, `--repress` and `--source-moveset` as applicable. Check
  published art. Use the same target inputs as the recorded take.
- `moveset_report.py`: compare identical scenarios and preserve provenance.
  Use causal resolution facts when the build permits them. Record true
  overlap, accepted contact and accepted reaction as different facts.
  The coverage atlas also reports the first capture and the guard state on
  that tick from the recorded body relationship.
- `smash_cpu_report` (in `ambition_app_tools`, with `game` feature): run
  `match-report` and `capture-probe` in the shipped composition. The
  standalone `smash_tool` has a thinner roster. Use the shipped ladder
  and clock, and the existing three-run median protocol for claims about
  changed CPU behavior. A single run is good evidence for a causal trace,
  not for a comparative rate.

For a representative fighter pair, add a small reusable two-actor scenario
input schedule to the existing harness only if the current tools cannot
express the needed exchange. The second actor must actually shield, jump,
attack, dodge or move through the ordinary control road. Reuse the existing
recorder and renderer; do not create a new match simulation. Example
scenarios: poke/whiff/punish, shield and grab, grounded-to-air follow-up,
landing punish, offstage return, and a directional cross-up. Begin with a
single missing scenario. Treat an output that shows a refused move or a
successful evasion as useful evidence, not as a tool failure.

Measure useful intervals where needed: press to accepted move, first/last
active tick, first accepted contact, first actionable tick for each body,
relative gap, and post-contact displacement. A shield result or invulnerable
contact is not a normal hit. A combo claim needs a real opponent response
attempt in the relevant interval. A move that lacks a damage volume can be
correct. Do not require all moves to connect at one spacing or all moves to
appear in one match. Review a few damage bands, opposing body sizes and
ranges when they change the answer. Do not make their Cartesian product CI.

## 6. Deliver in small playable packets

The packets are a suggested order, not gates that block useful work. Work
on a real fighter, then use another body and the boss to expose missing
shared behavior. Reorder within this scope when evidence warrants it.

| Packet | Work and review result |
| --- | --- |
| FQ1: establish combat, coverage and spacing | Record a short reference bout and a GNU-ton baseline. Prioritize §4.1: diagnose and improve engagement range, contact opportunity and ordinary attacks, including a usable coverage probe. Compare ground attack transitions, moving hit volumes and aerial landing with Melee. Deliver actual combat and counterplay improvements early. Begin Alice's motion work. Remove the [grab explosion and animate the catch](#grab-animation-and-variants). |
| FQ2: GNU-ton fight and CPU | Improve GNU-ton's fighter kit and use the resulting capabilities in his actual shoulder-platform duel against Scout. Trace, improve and exercise the shared fighter brain alongside content. Verify spacing, attack selection, follow-ups, defense, evasion, vulnerability and recovery under real encounter rules. |
| FQ3: chargen reuse | Improve Alice's shared humanoid pose and motion recipes, then add playable Fia using them where suitable. Prove that Fia has a distinct, usable kit, not just a different skin. Fix the authoring barriers that make the second body expensive. |
| FQ4: protected concepts and variety | Use Mario as Mary-O's close reference. Improve the protected specials with the relevant reference and actual play. Deliver [tether and command grabs](#grab-animation-and-variants). Develop both Oiler forms and other selected play styles. Improve presentation and the CPU as defects appear. |
| FQ5: expand and transfer | Review the reference bouts and actual GNU-ton and ordinary NPC encounters. Transfer proven body, weapon, effect and decision primitives to other chargen bodies and NPC-KIT-1/2 batches. Expand the cast incrementally without a new executor per fighter. |

FQ1 must deliver gameplay changes early. Reference study alone cannot close
it. FQ2 and FQ3 are first-class product deliverables, not optional stretch
goals. Do not wait for a perfect CPU ladder to improve the boss. Do not
finish every fighter to reach the Fia authoring test. Continue to use the
existing engine and art owners. Use cheap local checks and narrow regression
tests for real invariants. No startup validation or artwork-count gates.
A warning is sufficient for valid but incomplete authored content when
safe play can continue.

### Grab animation and variants

**FQ1 and FQ4 implementation, 2026-12-20.**

- `1628978a64` removed generic explosions from the capture recipe and
  the authored moves. An active reach used to play `smoke_burst` and
  its sound on a miss. Sound the grip only after pose admission. Keep
  contact and release cues separate.
- `88f33ee7c7` gave Alice and Bob separate running and standing reaches.
  An admitted catch selects the hold. Pummels and escapes can now show
  the captive's reaction. Check hand contact, the planted foot and the
  weapon through a pivot. Review all four throws against several heights.
- `462164ec7b` gave Projectile Polygon's two grounded grabs a line and
  a timed pull. Check the grip, tip, miss, wall and interruption. The
  aerial lash remains a strike. The ledge pull remains a recovery.
  Pugnacious Polygon already had a dedicated collar clip, travelling
  command grab and shared throws. Its start now requires ground contact.
  Compare guard, retreat and jump against the standard grab and the
  collar. Both can beat guard. The Goblin must land a hit to seize.

- `e03c2aa451` placed the wire at the wrist. The tether now pulls
  the opponent to a two-handed grip. Keep the two centers apart.
  `bdf30ee50d` lets the inspector press a second verb and trace sound
  requests between pictures.

**FQ5 transfer.** In the [Medium trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#medium-captures)
all six standing and running misses were silent. Both polygon variants
caught a grounded guard. In a 20 s CPU match the brawler started three
collars and two ordinary grabs. The match had two holds, two pummels
and two throws. The hosted void brawler caught Scout. Keep the
[room review](../game/smash-fighters-in-ambition.md) with these samples.

**Play review.** Face each variation. Check release on interruption
and a live escape. Repeat all four throws against different heights.
Listen to the game mix with a second fighter present. A grab must have
no blast. A miss must have no impact cue.

#### Projectile Polygon

`d06b784036` gives both ground grabs a cable and a claw. The ledge line keeps
the plain wire. The aerial lash still deals a hit.

The claw could stop at a bystander before the grab reached its
target. In `1689dadad2` the cast uses the same target selection
as the grab. The capture test puts an ally in front and then
moves the opponent off the floor. The render test checks the
length of the line with a bystander in its path. Keep the cast
as a preview. Only the active grab can start a hold.

A bystander could hide the captive during the pull. In
`2fbcdf619e` the captive stays in front of bystanders and
behind the claw. The depth test checks this order against a rider
on the same plane.

On a catch the jaws close, the cable changes color and the hand
stays at the same end of the line. On a miss the jaws fold before
the arm returns to rest.

The cast has a short spool sound. An early version used a hook
sound with a second metal strike even on a miss. Keep the grip
sound on the first accepted pose. In the Medium stage replay the
claw caught Alice at 82 px on tick 8. At 192 px the cast played
alone. The running grab facing left caught her on tick 10 from
a starting offset of 60 px. Use these offsets with a grounded
target. Alice needs a vertical offset of 1.55 px on this stage.

A backward press could turn a stationary captor and move the
captive across the body. `0a24290aa9` keeps the grip in place.
The captor control test checks the turn and attack channels.
`d907d3554f` raises the back throw so the captive lands behind
the captor. In the [guard comparison](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#throws-through-guard-in-both-directions)
all four throws used the requested clip. Each pair had the same
damage and landing relative to the caster. Keep the grip ahead
until the throw releases the target.

### 6.1. A second chargen fighter must be cheap

Alice is a first reference for humanlike chargen rigs. Locate the actual
pose, skeleton, equipment, IK, motion and publication owners before adding
another abstraction. Improve shared primitives for locomotion, footwork,
punches, kicks, weapon grips, casting, aerials, grabs, guard, reactions and
recovery where they have a second customer. Share physical intent, not
identical finished frames: use body-relative targets, anatomy-aware reach,
stance, handedness, timing, asymmetry, equipment and style parameters where
needed. Reuse deliberately authored threat geometry and its temporal recipe
where it fits, retuned for body proportions and attack intent (§4.1). Override
or author a unique action when a generic recipe is not good. Do not force
non-humanoids into a human rig.

Fia now uses her existing `npc_fia` row in the Smash roster. Her home
brain uses `stand_still` and her home action set uses `bare_hands`. She
borrows the brawler's directional normals and throws. The pack gives
her own jab, forward aerial, specials, and recovery. Her art uses the
same strike pose sequence as Alice, with a palm contact, free-arm guard,
and different foot targets. See the [chargen fighter steps](../../tools/generated-visual-tools.md#prepare-a-chargen-fighter).

At a starting offset of 36 px forward and 16 px up, Tap Check did 3
damage and its confirmed follow-up did 5. At 58 px the jab missed and
the follow-up did not start. When the target held guard at 36 px, it took
zero damage. The second press started another Tap Check after recovery.
Press Fit did 8 damage at both offsets.
Kickstart returned to the platform from 70 px out at lip height and
80 px below, and from 90 px out and 160 px below. The take began with
300 px/s downward velocity and steered toward the platform after the press.

In three 24 s CPU bouts against Alice, Fia used Kickstart 22 times. The
approach score counted the motion along the line to the opponent and lost
the distance across that line. The score now uses the distance left after
the full displacement. Fia used Kickstart twice in the repeated bouts.
Press Fit made contact in four of eight uses, up from zero of three. Fia
also missed more strikes in absolute terms once the hitless Kickstart
uses were excluded. The estimate uses the move's own displacement and
the observed opponent position. Landing, drift, and the first attack a
fighter can use after the motion are possible refinements. See the
[paired bout measurements](../../../dev/ambition_dev_measurements/summaries/smash-fq2-fq3-2026-12-08.md#fia-against-alice).

Review the rest of Fia's borrowed normals and throws in live matches.
Use these accepted moves and contact points when adapting poses or tuning
the kit.

### 6.2. GNU-ton is the real combat customer

See [GNU-ton as a fighter](../game/gnu-ton-fighter.md) and the existing boss
fight plan. The boss duel lowers a subset of fighter moves through
`game/ambition_content/src/bosses/gnu_ton/duel.rs`. The conductor reads
ground and air choices that can make contact during an active window.
These choices use the clip samples, art floor, and body-relative bounds
of his live strikes. A ground choice assumes the scholar stops to strike.
The query starts after the target's damage protection ends. The conductor
still controls movement, guarding, rolls, and attack timing. Count the
giant's pattern attacks and the scholar's fighter actions separately. See the
[shoulder and Fia probes](../../../dev/ambition_dev_measurements/summaries/smash-fq2-fq3-2026-12-08.md).

GNU-ton reads each active window in the opponent's committed facing frame.
The query expands each strike bound by the target extent, then checks when
relative motion can enter that region during the window. In the shoulder
duel he guarded Scout's slow forward smash and attacked during its recovery.
When Scout swung away nearby, GNU-ton attacked during the active window.
The forecast uses bounds and constant velocity. It can overestimate contact
for a thin hull or miss a change in velocity during startup.

At 25 px on the shoulder, GNU-ton chose two down tilts in the first
replay. His selection now uses the attack's commitment time and checks
whether the target's damage protection will expire before the strike.
At the same position, a jab did 1 damage and a later forward smash did 2.
The jab's immediate string is absent from the shoulder repertoire.
The home damage protection lasts longer than the fighter's jab cancel
window. The playable fighter keeps the hit-confirm string.

Use the existing fighter brain and ordinary body action path as the target
for the scholar's reusable combat decisions. Let the encounter conductor
own phase, platform bounds, scripted transitions, giant actions, home
health and permitted moves. Let the combat controller choose and execute
legal movement, spacing, defense, punishes, follow-ups and recovery inside
that envelope. Adapt observations, legal action set and support queries as
needed; do not create a second independent fighter brain or require Smash
seats, stock rules or blast zones in the boss fight. Replace obsolete
scripted combat choices incrementally when the shared path can serve the
actual encounter; retain authored boss beats and restrictions. No blanket
requirement to give the scholar every Smash move in the boss. In particular,
portal recovery must work for his playable fighter; choose an appropriate
portal return for the encounter without breaking its phase design.

Alice and GNU-ton can cross their authored portals and reach the Smash
ledge from 90 px out and 80 px below the lip with no side input. At that
starting position Alice previously crossed and fell past the ledge.
The exit rises 213 px and a side impulse carries the fighter toward the
platform. Alice also reached the ledge from 160 px below. GNU-ton's
longer startup left him too low from that depth.

In the first boss witness, the player must be able to bait an attack, dodge
or space it, punish the opening, and see GNU-ton react and adapt. He must
have useful attack choices at multiple ranges and heights, recover when
knocked away as allowed by the phase, and present real openings. Test that
he does not defend forever, attack the wrong space, or switch to a scripted
win merely because an opponent is nearby. Use ordinary inputs and a real
encounter capture. Compare the same fighter in Smash and the encounter;
explain intentional differences in health, movement, available actions and
AI constraints. Fix common failures at the common owner. A stronger bot
that simply ignores commitments or reads hidden inputs is not a better fight.

### 6.3. Mary-O's fireball

Mary-O's neutral special now releases a spark on action tick 8 and keeps
the throw's recovery. It uses the shared weapon and projectile path.
At starting offsets of 80, 136, and 190 px forward and 4 px up, the
spark dealt 5 damage to Goblin. It bounced before the two farther hits.
A Medium capture at 136 px shows the release beside the throwing hand.
See the [Mario reference](../../related-work/smash-melee-combat-reference.md#marios-fireball-and-cape).

Cape Spin has a forward reflection region from 0.12 s to 0.25 s.
The projectile resolver checks it at the same time as bodies and walls.
A returned shot credits the move that returned it. From 116 px away, a
spark launched from a press on tick 0 returned and dealt 5 damage to its
shooter. A press on tick 22 sent the spark through after the window closed
and dealt 5 damage to Mary-O. The cape uses the existing motion and effect
rows. Its forward rush was removed.

See the [special and home-rule measurements](../../../dev/ambition_dev_measurements/summaries/smash-fq4-fq5-2026-12-08.md)
for the fireball, the Oiler guard take, and the Coliseum inputs.

### 6.4. Other protected specials

The PCA's light charge launches an animated Conway glider. Higher
charges retain their larger Life patterns. The same light-charge input
hit Goblin for 7 from 130 px away before and after the visual change.
In separate takes, Officer drew and hit with his sidearm, Performer hit
on the return from her trapdoor, and the Admiral regained stage support
after riding the shark. Projectile Polygon banked her charge with guard
and spent the bank when she fired. See the
[protected special inputs and receipts](../../../dev/ambition_dev_measurements/summaries/smash-fq4-fq5-2026-12-08.md#other-protected-specials).

## 7. Acceptance and transfer

A reference fighter is ready for expansion when a reviewer can do the
following in a real match, with the intended control scheme and camera:

- Move, jump, turn, attack and defend without unexplained input loss or
  visually wrong transitions. Use the intended attacks in their situations.
- Read a missed attack, a blocked attack and a landed attack. Identify at
  least one meaningful opening, a useful follow-up and a way to answer it.
  Normal attacks have usable, distinct engagement ranges and meaningful
  height coverage; reasonable strikes connect against representative target
  sizes without requiring pixel-perfect positioning. Show misses and
  counterplay as well as hits (§4.1).
- Recover to actual stage support, or understand why the chosen recovery
  failed. See the end of hitstun, landing, tech or getup and resume control.
- Distinguish the two fighters' game plans from their motion and attack
  choices, not their names or damage values. Prefer an engaging match to
  equal damage or identical move counts.
- See the threat and its outcome without the debug overlay. Hear impact,
  defense and misses as distinct events. Review at normal game scale.

A headless trace proves mechanics only. A rendered take proves a selected
view and scenario only. Say "not playtested yet" where that is so. Report
unrun checks, reference limitations and open issues. A difference from Melee
needs a reason if it matters to a selected exchange, not a blanket parity
waiver. Do not claim a fighter is polished because an agent produced a green
suite or because it behaves like Melee. Use real matches to choose more changes.

Transfer only what fits the environmental creature's intended role. A goblin
NPC can use a subset of the fighter's actions and a slower tell or different
recovery under home rules. A drake need not learn a grab or air dodge. A
fridge can use the same threat and reaction contract with its own cold-air
art. Keep the same native body capability path, separate control policy and
appropriate game-specific tuning. The environmental campaign still owns
creature anatomy, disposition, encounter design and actual home play.

In `magical_void_coliseum`, body contact took health before the Void
Polygons' melee attacks could connect. The resulting invulnerability
prevented damage from the active moves. The three Void fighter rows now
deal damage through their actions. In the approach replay, Void Projectile
Polygon's dash attack and charge shot and Void Pointed Polygon's Falling
Edge took health. In a replay with attack input, the Robot defeated both
Polygons. The Pugnacious Polygon stayed out of this exchange.

The campaign succeeds when:

- A small reference cast produces readable, engaging human and CPU fights.
- GNU-ton's actual fighter phase is a better fight against Scout, with
  observable choices and counterplay from shared combat capabilities.
- Alice's improvements benefit Fia, and Fia is playable with a distinct
  kit through the ordinary authoring and runtime path. Report the remaining
  marginal authoring work; do not claim ease of expansion without this test.
- The current protected concepts work in real gameplay, including both
  portal recoveries, Mary-O's Mario-like combat, and the Oiler form change.
- At least one ordinary Ambition encounter benefits from the same combat
  improvements. Show the effect under home rules.

The agent can close implemented packets with reproducible input, rendered
and trace evidence. Jon plays the game and reports problems when he can;
no packet waits for that. Do not claim that a person approved the feel. More
stages, menus, a full-roster rewrite, complete balance, new mechanics for
their own sake, and a perfect CPU ladder are not prerequisites.
