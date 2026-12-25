# Smash fighters in Ambition

Source review at `5726883765` and implementation record, 2026-12-20.
The first two tables describe the baseline. The later sections give the results.

**Alice and Bob now use their full kits in Ambition.** At the start
of this review, both residents switched to a melee policy on rally
or provocation. A change to the fighter score could never reach them.
`6152a4a2dd` selects level 5 for the two survey profiles. It keeps
their different notice times and pursuit speeds. It adds dodge and grab
to the provider defaults for the residents. It leaves an explicit
ability list, the human home defaults and the Smash seat rules intact.
The residents still start in peace.

See the [room trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md).
Both fighters took a grab against a raised shield. Alice could evade
a repeated attack and reply. With her own shield she sometimes held
guard for a third of the sample without dealing damage. Keep shield
out of the resident defaults for now. The sample does not establish
a win rate.

The [combat campaign](../demos/smash-combat-quality.md) owns fighter
acceptance. The [brain plan](../engine/fighter-brain.md) owns difficulty
and evaluation. [Character combat quality](character-combat-quality.md)
owns the wider cast. This review connects those plans for two fighters
who must also work as residents, allies and opponents.

For the Director and the other Easter egg fighters, see the
[four-way fight checks](../demos/smash-combat-quality.md#four-way-fight-with-the-easter-egg-cast).
Check the shared Director poses in the Ambition boss encounter after
you change the fighter.

**Capture and motion.** See the [grab campaign](../demos/smash-combat-quality.md#grab-animation-and-variants).
The generic explosion is gone. Alice and Bob have separate running
reaches. The shared hold state controls grip, pummel and escape poses.
Projectile Polygon casts a claw from the gauntlet. The jaws close
on a catch and fold on a miss. The spool sound starts with the cast.
Only a catch plays the grip sound. `d06b784036` and `ecaf11899f`
keep the claw in front of the body and the ledge line behind it.
Pugnacious Polygon has a grounded command grab.

**Tether in Ambition.** The Void Projectile Polygon had throw
damage values but lacked Grab. `20c43bd11d` enables the tether.
Scout hid the jaws during the pull. `34d210a1a8` draws them above
both body layers. See the [Medium room trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#tether-in-the-void).
The enemy caught Scout through a shield. A jump or dodge at the
start of the cast escaped it. The [distance trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#tether-timing-and-the-first-shot)
showed grabs after a shot pushed Scout out of reach. In
`8996687b6d` the fighter checks the path of a visible shot
before a grab. In `850b44cba3` both fighters see the grab phase.
The attacker can finish the reach. The defender can choose a
dodge instead of a shield. The fighter and combat tests cover
the choice and the phase.

In the [dash grab trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#a-shot-before-a-dash-grab)
the enemy caught a guarding Scout from both sides. At 260 px
one sighting showed neither the shot nor the reaction. The
first grab missed. In `8658ef9ff9` the body supplies the
selected grab between decisions. The fighter checks the
latest delayed sighting before the press. The decision test
checks that a launch can cancel the input without using a press.
In the [repeat](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#a-launch-between-the-decision-and-the-press)
the fighter fired again at 260 px and still caught Scout at
240 px. Keep the observation delay and the recovery on a miss.

A lethal pummel or throw left Scout at zero health without a
respawn. `39f8c7aebf` sends HP damage to the victim's damage
system. The capture still owns the reaction. Keep one defense
check and one launch. The [room test](../../../game/ambition_app/tests/enemy_attacks_player.rs)
checks the release, death credit and return after a lethal pummel.
Percent fights still add throw damage before launch.

## Rules that differ at home

- **Several pulses, one attack.** Scout has 0.75 s of mercy after a hit. The
  later pulses of the same use of a move still land (Bob's Rivet Gun, Hash
  Collision). Another attack, a shot or a hazard waits. Worn armor and the
  wallet absorb the whole attack. The match is `HitEvent::strike_use` against
  `BodyCombat::damage_invuln_use`.
- **Guard.** Ambition's drivers do not raise the shield (Jon, 2026-12-22). The
  body keeps the ability, for a person who drives it. A policy opts in with
  `raises_guard: true`, as the Smash and versus seats do. The guard results
  below come from trials that added a shield to a resident.

- **Footwork.** Every Ambition actor keeps the facing that it jumped with, as
  Scout and a Smash fighter do, so a back air strikes behind. A roll owes
  0.2 s of recovery. The provider declares both
  (`CharacterCatalogFragment::with_actor_footwork`). Six paired 20 s trials
  against a moving Scout in two void rooms, 2026-12-22: turns in the air fell
  from 29 to 0, and total damage to Scout went from 82 to 89. The trials had
  only five rolls, so they do not show what the roll recovery does.
- **Tumble (2026-12-23).** A launch of 255 px/s floors an actor whose catalog
  row states `tumbles: true`: it tumbles, lies down and gets up, or techs. The
  provider declares the speed (`ActorFootwork::tumble_speed`). Every hit here
  throws at twice its authored speed, so Scout's jab and tilts (110 to 243) do
  not floor a body, and his smashes (260 to 308) do. The fighters whose sheet
  shows them on the floor state it: `prone_face_up` and `prone_face_down`, or
  `knockdown`, or a death that ends with the body on the floor (its last frame
  is the fallback). Do not set the flag on a character whose death fades,
  bursts or falls to pieces. The other fighters keep their feet: ghosts and
  other spirits, flyers, very large beasts, bosses, and the frontier robots,
  whose death is only a slump. `a_floored_fighter_gets_up.rs` floors a gate
  guard and an outlaw. Not playtested yet.
- **Gait and fall (compared 2026-12-23, from the authored numbers).** No
  change is needed. The fighter brain predicts with the body's own movement
  tuning, so it does not assume the Smash body.

  | | Ambition actor (Bob) | Default Smash body |
  |---|---:|---:|
  | Run speed | 200 px/s | 315 px/s |
  | Time to stop from a run | 0.31 s | 0.29 s |
  | Air acceleration | 650 px/s² | 860 px/s² |
  | Jump height | 93 px | 105 px |
  | Gravity | 1450 px/s² | 1150 px/s² |
  | Fall speed limit | 760 px/s | 310 px/s |

  The run speed is each character's own. The fast fall to the floor is the
  largest difference; it makes a jump in Ambition shorter, as Scout's is.

## Which controller got which moves at the start?

| Situation | Decision and body | What to expect |
|---|---|---|
| Smash CPU seat | `duelist` or `duelist_lN` selects `Fighter`. Match rules grant a common set of abilities and limit what comes from home. | Engage at any distance if a target is available. The fighter must still close the gap. Damage builds percent. A ring-out costs a stock. |
| Human seat | Seat input supplies controls. The character, equipment and active rules determine the available actions. | A player can use the same move in two games with different speed, contact timing and consequences. Check each seat's actual grants. |
| Alice or Bob as a resident | Both use `patrol_peaceful`, `bare_hands`, 10 health and a defeat threshold of 1. Neither row states abilities. The provider supplies `classic_actor()`. | The default includes attack and air jump. It omits fast fall, shield, dodge and grab. The attack grant can also enable specials. |
| Alice or Bob after rally or provocation | `survey_skirmisher` and `survey_guard` both select `Fighter` at level 5. | The fighter ranks the full kit that the body's grants admit. The bodies still have no dodge, fast fall or grab. |
| Garrett in the workshop (`npc_creator`) | `dennis_workshop_defender` selects level 5 on rally or provocation. The body has directional attacks, specials and dodge. | Existing ally example with a 0.15 s notice time and 460 px radius. Keep his civilian health and story outcome. |
| Three hostile void polygons | Each autonomous profile selects level 4. They add air jump, fast fall and shield to the attack and dodge options. | Existing enemy examples with different notice times and ranges. They fight for health in rooms without a ledge grab grant. |

Read the [home catalog](../../../game/ambition_content/assets/data/character_catalog.ron),
[provider defaults](../../../game/ambition_content/src/character_catalog.rs),
[prepared actor abilities](../../../crates/ambition_characters/src/prepared.rs)
and [ability definitions](../../../crates/ambition_platformer2d_core/src/abilities.rs)
together. Placement, possession, equipment and a scripted controller can
change the result. In particular, a ranged-only repertoire selects a
skirmisher on provocation. Verify the live binding before diagnosing a
particular scene.

The old survey policy gave Alice a notice time of 0.20 s, a 32 px attack range, a 1.25 s cooldown and
a 0.55 s retreat. Bob had 0.34 s, 36 px, 1.05 s and 0.25 s respectively.
These are policy settings. The `bare_hands` swipe is an action description.
Neither gives the actual contact time or reach of a played strike. See
[`tick_melee_brute`](../../../crates/ambition_characters/src/brain/state_machine/mod.rs).

### A move offer can differ from an accepted control

Check the [action scheme](../../../crates/ambition_characters/src/action_scheme.rs)
and [control acceptance](../../../crates/ambition_platformer2d_actor/src/control/acceptance.rs).
The Attack and Special slots both require `abilities.attack` and a matching
move verb. The two directional flags do not decide these slots. Changing
those flags alone will not make a resident choose a special.

**Grab eligibility.** The fighter used to offer a grab that the control
scheme could reject. `78a09af281` checks the Grab slot for an empty hand
in the shared offer builder. The scored move tests cover a body with
and without the grant. A special that captures still uses its own slot.
Keep the held item exception.

## Trace one exchange

1. **Join the fight.** [Rally](../../../crates/ambition_platformer2d_actor/src/body/rally.rs)
   checks room and faction eligibility. A resident can join an ally's
   fight or witness an attack. Rally uses the provoked policy and a
   grudge while retaining `RetaliatesWhenHit`. Direct provocation sets
   `Hostile`. Rally can restore the previous activity when danger ends.
   A journey retains its destination. Check pending errands separately.
2. **Acquire a target.** [Policy construction](../../../crates/ambition_platformer2d_actor_spawn/src/actor_spawn/brain_builders.rs)
   installs fighter engagement only for a positive `notice_s`. Zero also
   removes the radius gate. A hurt fighter can skip the notice pause.
   Once engaged, loss of visibility can produce pursuit toward a remembered
   position. Loss of the target clears engagement. [Perception](../../../crates/ambition_platformer2d_actor/src/body/perception.rs)
   resolves hostility from grudges, teams and factions. The closest
   perceived hostile can differ from the attacker who caused the rally.
3. **Find the available actions.** [Actor update](../../../crates/ambition_platformer2d_actor/src/body/actors/update.rs)
   builds `attack_kit_of` for a due fighter decision or charge check.
   It tries basic, smash and special in five directions, plus a grab.
   Running, ground contact, swimming, a held item and get-up state affect
   selection. The shared press resolver checks string continuation, cancel
   permission and fallback. The candidate carries its binding, frame data,
   legality and wear. A candidate can be blocked or refused.
4. **Choose.** [Dispatch](../../../crates/ambition_platformer2d_actor/src/brain_tick.rs)
   sends `Fighter` to [fighter decisions](../../../crates/ambition_combat/src/brain/fighter/decision.rs).
   The separate `Smash` state machine is a different policy. The fighter
   uses delayed observations, classifies neutral, advantage, disadvantage,
   edge guard or recovery, and scores [options](../../../crates/ambition_characters/src/brain/fighter/options.rs).
   It considers predicted contact, frame advantage, damage, launch, stage
   risk and capture. It can approach, retreat, jump, shield or dodge.
   A running smash also checks whether another foe can intervene.
   Recovery considers legal routes. Capture and hitstun have specific
   responses. Check the selected action and the later press separately.
5. **Issue controls.** The fighter holds movement between decisions.
   Reaction timing, execution noise, the action budget, hitstun and a
   change of state can delay or remove a press. It can hold a charge and
   release early if the target leaves. The [room ladder](../../../crates/ambition_combat/src/brain/fighter/ladder.rs)
   projects the authored profile. The [shared table](../../../game/ambition_content/assets/data/fighter_brain_ladder.ron)
   sets level 5 to 300 ms reaction, 200 actions per minute and 0.20 noise.
   **All nine rows set rollout depth and count to zero.** Start diagnosis
   with the reactive choice and its execution. An experimental rollout
   score cannot explain a normal decision under these rows.
6. **Execute and receive the hit.** Both controllers supply body control
   frames. [Moveset execution](../../../crates/ambition_combat/src/moveset/mod.rs)
   resolves the gesture relative to facing, including a pivot, buffers
   presses and checks the request against current playback. A move can
   start later, continue a string or fail. Check the actual move instance,
   charge release, motion events, active windows and landing lock.
   [Strike volumes](../../../crates/ambition_combat/src/moveset/strike_volume.rs)
   use the present body and the move geometry. For sprite strikes, compare
   the active shape with the hurtbox at that tick. A predicted overlap
   alone cannot establish contact. Separate a miss, guard, interruption
   and damage. Follow hitlag, launch, hitstun, escape and the first legal
   reply for **both** bodies.

The [Smash roster](../../../game/ambition_demo_smash/src/lib.rs) applies
[match rules](../../../game/ambition_demo_smash/assets/data/match_rules.ron)
for body contact, shield, evasions, stocks and a 100-point percent scale.
For example, a raised shield permits specific replies such as grab and
up special. Dropping it has a cost. A fighter facet can change movement,
weight, damage, move timing and base launch. Home combat uses its own
health, defeat and movement rules. A training test that forces a strike
can establish its effect. Only an unforced fight shows why the CPU used it.

## Alice and Bob as playable fighters

Compare [Alice's moves](../../../game/ambition_content/assets/data/movesets/alice.ron)
and [Bob's moves](../../../game/ambition_content/assets/data/movesets/bob.ron)
with their [Alice](../../../game/ambition_content/assets/data/fighters/npc_alice.ron)
and [Bob](../../../game/ambition_content/assets/data/fighters/npc_bob.ron)
Smash overrides. Each has 26 bindings including taunt, five aerials,
three smashes, a separate air down special, standing and dash grabs,
pummel and four throws.

**The stage removes one intended difference.** I matched each verb to its
move ID and compared the timing overrides. All 15 pairs match, including
the swing cue and landing lag where specified. This covers the jab, three
tilts, dash attack, three smashes, five aerials and two grabs. The table
gives first active time / total time in milliseconds, rounded, before a
charge hold, hitlag or interruption.

| Input | Alice at home | Bob at home | Both on stage |
|---|---:|---:|---:|
| Jab | 50 / 230 | 70 / 270 | 50 / 283 |
| Forward tilt | 80 / 320 | 100 / 370 | 83 / 483 |
| Forward smash | 170 / 540 | 230 / 620 | 250 / 767 |
| Standing grab | 60 / 290 | 90 / 390 | 100 / 567 |

The bodies still differ. Alice's stage run speed is 353.7 px/s and Bob's
is 285.1. Their ground friction values are 1750 and 641.1. Their forward
smash volumes state 13 and 16 damage. Bob can reach the same active tick
with a different slide, pose and result. Test whether Alice can probe and
escape and whether Bob can hold space and punish a commitment. Change a
clock only if the intended choice fails in play.

- **Alice.** Compare `challenge`, `cipher_sweep`, `signature` and
  `key_exchange` against a still target, an approaching target and a
  retreat. Look for a pole that passes behind the target before contact.
  The [earlier aerial takes](../../../dev/ambition_dev_measurements/summaries/smash-fq1-contact-2026-12-08.md)
  show why starting closer can miss. Preserve the [portal recovery intent](../demos/moveset-reviews.md).
  Current `elliptic_curve` declares a 0.42 s opening, 5.5 s lifetime and
  `close_on_transit: false`. Check entry, exit, reuse, interruption and a
  safe landing under a low ceiling. Test what a second body can do with
  the pair. The old single-transit capture cannot answer that.
- **Bob.** Compare `tap_test`, `wrench_swing`, `piston_charge` and
  `rivet_smash` after a stop or turn. Can the opponent see the commitment
  and punish a miss? `rivet_gun` has three 2-damage sprite strikes and a
  12-damage finish. Record which pulses connect, whether the target can
  escape and whether the last blow is clear. Do not infer a projectile
  from the name. `steam_lift` sets upward speed to 800 px/s at 90 ms,
  spends recovery and specifies 340 ms landing lag. Compare actual
  landings with Alice's portal and 240 ms lag.

## What the hosted fights showed

I ran [the hosted duel test](../../../game/ambition_app/tests/dev_checks/smash_cpus_damage_each_other.rs)
once per character at level 5. Each fought a copy of itself for about a
minute. Both seats in each fight dealt damage and entered hitstun.
The [measurements and repeat command](../../../dev/ambition_dev_measurements/summaries/alice-bob-duels-2026-12-20.md)
identify the existing test binary. Its source revision is unverified.

| Mirror fight | Starts across both seats | Damage to opposing seats | Exchange to replay |
|---|---:|---:|---|
| Alice | 68 | 169 | `one_time_pad` dealt 74 damage from 11 starts. Check the tell and escape against a defender who recognizes it. Neither Alice started a grab. Check for a real opening before changing grab utility. |
| Bob | 65 | 215 | `rivet_gun` dealt 48 damage from six starts on one side and four from four on the other. Compare spacing and interruption before the finish. `ground_anchor` dealt 65. One Bob also started a pummel and up throw. |

The same test binary passed three [buffer and landing checks](../../../game/ambition_app/tests/a_hit_interrupts_a_move_and_a_press_waits_for_the_lock.rs),
[Alice's controller charge in Ambition](../../../game/ambition_app/tests/smash_in_the_host.rs)
and the [workshop raid](../../../game/ambition_app/tests/intro_training.rs).
The raid checks that Garrett deals at least five damage to raiders and
survives the sample while a raider can still hit Scout. It establishes
a contribution. It cannot show whether Garrett protected the best target.

### Paired matches and recovery

I rebuilt the hosted report. Six 30 s level 5 matches with the seats
reversed produced 211 starts, 94 misses and 826 damage across both
seats. No sample contained a hold. See the [run totals](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#unforced-matches).
In the room test a CPU could read a guard, start a grab, pummel and
throw. Do not raise grab weight from the mixed match count alone.
Check whether the defender stayed within reach long enough to catch.

I sent one up special without lateral input from 90 px outside the
platform and 80 px below its top. Alice crossed on tick 31 and stood
on the platform on 42. A second body entered the same pair and crossed
on 68. Bob rose but came back down outside the edge. This is a visible
difference between an aimed portal and a vertical lift. A straight
lift needs an inward drift from that distance.

In the [roof and interruption trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#recovery-with-an-obstacle-or-a-hit),
Alice crossed above a low roof. Bob hit the underside and caught the
ledge. A jab on tick 2 stopped either recovery before it could carry
the fighter home.

### Room decisions

`ae7b8f5299` uses the same delayed target for the situation, aim,
movement, commitment and predicted contact. An immediate swing at
the fighter takes priority. An attack that can reach an ally can
justify up to one attack reach of extra travel. A personal grudge
can break a close choice. A partner ahead with a swing that already
covers the foe can make a second fighter give space. The second
fighter can still attack if a move reaches. The fighter tests cover
a threat that ends and an approach from the other side.

**Commitment during a special.** Alice could roll away one tick
after Key Exchange started its lunge. Her own view showed an idle
body. `f6f46efeea` gives a special with a strike volume a visible
attack phase. The melee animation still uses its own verb.
The swing test checks a strike, a special and a projectile cast.

`8fc66f1e25` keeps a nearby attack on a companion in the target
score through recovery. During startup and active frames the AI
keeps the lunge unless it sees a threat that can reach it. The
fighter tests check a direct threat, a swing away from the fighter
and the end of the opening for a reply.

Health fights cap the reward for damage at the amount left above
the scene floor or defeat threshold. A direct hit that can finish
gets credit. A delayed hazard must still land. A percent fight keeps
the stage launch calculation. This is a forecast. Armor, damage
modifiers and a scripted change of state can change the outcome.
The fighter tests compare a fast finishing strike with a slower launch.

A command grab now gets capture value from the move window. It keeps
its special input. The ordinary grab still needs its own legal slot.
The tests put both options against guard.

**Grabs after a challenge.** The AI could select a grab against a
guarding challenger. [Capture acquisition](../../../crates/ambition_combat/src/capture/systems.rs)
discarded the personal grudge. It rejected the same body a strike
could hit. `189ea49cd8` supplies the grudge to the shared relation
check. A test puts an uninvolved ally closer to the grab than the
challenger. Only the challenger enters the hold.

**Throw direction.** A second enemy could supply the damage value
for the throw. The [fighter decision](../../../crates/ambition_combat/src/brain/fighter/decision.rs)
now finds the captive by the hold identity in the delayed view.
It uses a forward throw if the view has no record of that captive.
At high damage in a percent fight it favors the nearer blast line.
Otherwise it throws away from a nearby grounded ally. With allies
on both sides it throws up. The tests cover a change of target,
both facings and sideways gravity. In the [guard trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#throws-near-an-ally)
both residents caught, pummeled and threw the challenger in all
12 runs. The partner stood still.

**Projectile defense.** Scout could hit residents who read the shot
as harmless. `fe904a743f` checks damage eligibility and projects
the delayed sighting across the fighter's path. The perception and
fighter tests cover a neutral shooter, an overhead miss and a late
arrival. In the [press trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#one-ranged-press),
each resident dodged a shot. Alice dropped an optional shield too
early. Keep the resident grants unchanged.

### Bob's five special clips

The old loose manifests indicated fallback on all five specials.
That comparison did not establish which clip a live build displayed.
`88f33ee7c7` binds the rush to `torque_rush` and the lift to
`antenna_launch`. The rig now has a four-beat `rivet_gun`, a grounded
`bulkhead_drop` and a separate `bulkhead_dive`. The wrench has metal
contact cues. Alice has cut cues. All 26 primary moves and four capture
reactions per fighter resolved by name in each published quality tier.
The [Medium captures](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#medium-captures)
show three light wrench impacts and the final gong at ticks 11, 15,
18 and 22. CPU Alice took all four at the tested spacing.
`ea0bd03c05` kept the first ring and gave the two inner hits a
short tap. This reduces overlap in the [cue comparison](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#separate-cue-comparison). Both forward
smashes missed against moving defenders at 61 px. The faster forward
attacks hit. Keep the different commitments.

### From observation to playback

`bdf30ee50d` adds running grabs and follow-up inputs to the inspector.
The manifest records play requests on each action tick, including the
ticks between pictures. Read the body with role `target`. The array
order depends on identity. Use this example to inspect both bodies.

```sh
AMBITION_QUALITY_PROFILE=medium target/debug/moveset_render \
  --character npc_bob --target npc_alice --target-offset 30,0 \
  --verb grab --repress attack@26,attack_up@48 --frames 26 --stride 3 \
  --overlay off --out /tmp/bob-hold
```

Use `--overlay art,hurtboxes,strikes` for the contact check. A press
can wait for recovery or expire. In the running Alice sample, an
early pummel press did not start a pummel. The later throw worked.
Without a follow-up, Alice released Bob by sample 96 with zero damage.

Two views of a single charge requested the same latch twice at tick
zero. `b6c4b602b4` uses the live source of the animation and parry
views for sound. Two different fighters can still latch together.

### Checks after the changes

In the Medium captures, each forward smash requested one latch on
tick zero. Alice caught a guarding Alice at 33 px. The catch cue
played on tick 5. The pummel did 3 damage on tick 39. The forward
throw released the target on tick 60 with 10 total damage. Neither
the catch nor the throw requested an explosion.

`d7d912e79b` separates the faces during a hold. Alice and Bob now
hold a captive 24 px ahead. Projectile Polygon pulls to 36 px.
The standing and running grabs keep their reach. Check the feet
before a shield trial. At an offset of (82, 0), Alice started
above the floor and the tether missed. At (82, 1.55), she started
on the floor. The same guard input from tick zero let the tether
catch her on tick 8. In a separate run with guard from tick 4,
the up throw released her on tick 60.

**Tether in a group.** The claw could aim at an ally before
it caught an opponent. In `1689dadad2` the cast and the grab
use the same eligibility and distance checks. The renderer uses
the published aim. In the [team trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#tether-through-a-group),
the cast passed Bob and caught Alice when Bob was an ally.
After a team change it caught Bob. Keep the target free to
evade during startup.

Bob could hide Alice as the claw pulled her past him. In
`2fbcdf619e` the renderer draws the captive in front of other
fighters on the same plane and the claw in front of the captive.
The depth test checks the lowest draw priority. The
[Medium comparison](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#claw-visibility-in-a-group)
shows the crossing and the catch after the team change.

The claw could close beside the captive. In `7b9ae2ace1` the
center of the jaws follows the captive during the pull. The
[claw comparison](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#claw-position-during-the-pull)
checks both teams at two camera distances. Keep the cast and
the wall limit independent of the closed jaw position.

**Approach against guard.** Alice could stop out of grab range
for four sweeps in succession. Each sweep cost the defender some
shield strength. In `e12fccad0d` the fighter can also continue
a short approach against a frequent guard. The range test checks
speed and grab permission. Keep the normal reach check at the
next decision. In the [guard trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#closing-on-a-shield),
Alice used standing and running grabs. The defender could drop
guard and hit her during the approach.

**Attack before a catch.** A jab could start inside a hold when
the shield release ended. In `aeae0ffb10` a control hold also
prevents queued moves from starting. The buffer test checks the
hold and a short release. Keep the clock on the queued press.
In the [counter trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#attack-queued-before-the-catch),
the early strike stopped the grab. The late input expired during
the hold.

**Grab recovery.** A struggling defender could leave the tether
before the first pummel. In `dc5e6fb9b2` Alice, Bob and both
polygons can start a pummel or throw during grab recovery.
This includes the running grabs and the collar. The control
test checks a miss, a pull in progress and a secure grip.
Keep the full recovery on a miss. In the
[struggle trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#struggle-during-grab-recovery),
Projectile Polygon pulled for nine ticks and completed a pummel
and throw against six presses per second. At ten presses per
second Alice escaped after the pummel. The collar beat both rates.
Check whether players can read and avoid the lunge.

**Back throw.** A back press turned a stationary captor. The
captive crossed the body before the forward throw started.
`0a24290aa9` clears the turn request during a stationary hold.
The captor control test checks that the throw input remains.
Keep walking and turning available during a carry.

The first back throw put Bob at the feet of Projectile Polygon.
`d907d3554f` raises the arc. See the
[throw comparison](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#tether-throws).
Use `--repress attack_back@39` in the grab exercise. The
[inspector](../moveset-inspector.md) accepts this follow-up and
reports the name of the cast sound in `9fe5bd07a4`.

Alice also landed the captive at her feet. `e93fca09a9` raises
her back throw without changing damage or strength. In the
[Medium comparison](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#alice-back-throw)
the two Alices finished 16.6 px apart. The first gap was 3.5 px.
Check the extra time in the air against a moving defender.

At 44 px, Bob's rivets requested a ring, two taps and a gong. Alice
took 17 damage. With guard up she took none. The four impact cues
were absent. These checks cover sound requests.

Repeated hits hid the bear's face and foreleg. `01db00d605` keeps
dark outlines visible in the impact and damage flashes. I compared
the Medium gate fight before and after the change. I listened to
the game mix with all three attackers and music. The metal hits
were distinct. The result does not establish a volume preference.

The [bear encounter](../../../game/ambition_app/tests/the_cartographers_go_home_by_halfway_siding.rs)
passed. Alice and Bob both targeted the bear. The test took the
bear to half health. It checked retreat and use of the gate. It
cannot tell us how quickly the pair can drive the bear away.
In a separate [fight with normal inputs](../../../game/ambition_app/tests/dev_checks/the_opening_is_played_to_the_inn.rs),
Scout and both residents hit the bear before its retreat. Run
`cargo test -p ambition_app --test app_it -- --ignored the_party_drives_off_the_bear`
for this check. The workshop raid, void brawler catch, witness
response and safe room checks also passed. The hosted input tests used simulated
keyboard and pad input. A player must still judge the timing.

**Workshop scene skip.** The wake scene could send Alice to
the workshop after Scout requested rest. She entered during
the raid and [intercepted the bomb](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#alice-in-the-throwing-lane).
In `513b873dd2` the wake scene checks for a rest request
before it starts her trip. The [brute scene test](../../../game/ambition_app/tests/the_raid_brute_takes_the_case.rs)
checks a skip with rollback. Only a wound from the bound bomb
can set the story flag.

## Play review

See the [combat review](../demos/smash-combat-quality.md#combat-review)
for the four-player comparison, fighter priorities and transfer to Ambition.

### 1. Repeat the room comparison

The [second trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#second-room-trial)
showed two failures at 100 px. Alice backed into a wall on the right.
On the left she reversed direction before a swing could reach.
`b2cf019717` lets a cornered walker take an open approach and checks
a still opponent against the timed regions of a move. A move with
only a rough envelope keeps its prediction margin. The fighter tests
check both walls, the braking distance, the aerial opening and the
ground approach.

In the [repeat](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#approach-and-challenge-after-the-correction),
both residents landed hits from both directions at 100 px. The
challenge stimulus installed the fighter policy for each. The same
seed gave Alice 17 damage from the left in 180 ticks after the
correction. She had dealt none in the earlier sample. Keep these
numbers as examples. The player and contact history can drift.

**Bob after a dodge.** Bob could roll past a stationary opponent
before the lift opened. In `e1789e71bb`, a grounded fighter checks
reach now and at the start of the strike against a grounded foe.
The fighter tests cover a crossing, equal speeds and the limit of
reach. Keep the route home available in the air.

In the [repeat](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#grounded-replies-and-steering),
Bob missed the first reply but stayed on the ground. He dealt damage
from both sides within 240 ticks. With steering, both fighters landed
from below the platform.

Bob could jump during a ground strike or roll in response to a
strike that had ended. In `cf1d0f7b90` the fighter checks the age
of an active strike and keeps its feet down unless it must evade
or recover. The reach estimate includes recoil once per melee
press. The fighter tests check each rule. Keep grabs and specials
free of melee recoil.

In the [clear floor trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#bob-under-pressure-on-clear-floor),
a short attack punished the missed slam. Two dodge presses let
the player escape and evade again. From the other side Bob's
charge hit on tick 49. A roll on 43 avoided it.

**Wrench contact.** Two effects at Bob's feet sounded on a miss.
In `1ddfe76f69` the stroke falls with the wrench. A brass spark
marks the floor contact. The [Medium trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#wrench-contact-on-the-floor)
checks the strike, miss, air dodge and block. Start guard after
landing to test a block.

**Aim during blade rise.** The wrench reached the movement box
but missed the hurt box for the full strike. In `74e4d1be75` a
fighter aims strikes at the hurt bounds from the same delayed
sighting. Keep the body box for grabs and movement. The fighter
test checks a change of pose in both directions. In the
[room repeat](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#aim-during-blade-rise)
Bob charged instead. A dodge beat either resident's lunge.
Both used grabs against a held shield. Alice opened with Key
Exchange in all five blade trials. In the
[retreat trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#retreat-before-the-grab)
she pursued an early retreat. A later retreat could evade her
grab. Keep the delay when the player changes direction.

Use the following matrix for play review. Keep the same equipment,
health, terrain and starting positions for each comparison.

| Trial | Change one thing | What would justify a change? |
|---|---|---|
| Resident | Compare the survey profile with an engaged level 5 fighter. Keep a positive notice time. | The fighter chooses useful attacks at more than one spacing and can stop fighting. Check if the survey policy's turn taking or retreat was lost. |
| Defense | Add dodge, shield and grab separately. Use an incoming projectile, a held shield and a missed heavy attack. | The new action answers a visible threat, leaves a reply and reaches playback. Remove a grant from the trial if it only extends a stall. |
| Ally | Attack a companion while a nearer foe stands idle. Then let the attacker retreat or fall. | The ally can interrupt danger, avoid obstructing a partner, change focus for a reason and return to the interrupted task. Record how long the companion remains exposed. |
| Enemy | Reverse factions. Repeat with two attackers on one side, then a second target. | The opponent can read the approach and escape or punish. Watch for synchronized attacks, repeated target changes and indefinite pursuit. |
| Terrain | Repeat on a step, below a platform, near a wall and across a gap. Break sight and restore it. | Distinguish a lost target, an unreachable target, a bad approach and a missed strike. Verify the landing and the route back. |

For each real opportunity, follow the target ID from perception through
choice, input, playback, contact and the next free action. Count opportunities
alongside choices, starts, interruptions, blocks, contacts and punishments.
Record time spent unable to approach and time spent idle within reach.
A recovery, a feint and an interrupted startup are different from an
unopposed swing that missed. Use traces for the first divergence and watch
the exchange at game speed before assigning a cause.

### 2. Check decisions in groups

In the [pair trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#two-residents),
both residents fought the named challenger from either formation.
A personal grudge did not extend to a second raptor. When both raptors
became hostile after fighting started, Bob switched first and Alice
followed after the first raptor left. Bob briefly selected the absent
raptor in his delayed view.

**Hostility before a challenge.** Target selection could mark a resident
hostile before the challenge installed the fighter brain. In
`e9d7941fbd`, targeting waits for a grudge in retaliation mode.
A rally supplies the grudge. A challenge or enough hits changes
the mode. The targeting test checks peace and acquisition. In the
[repeat](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#hostility-before-a-challenge),
both residents fought in either formation. Keep the default peace
between factions.

**Moving partner.** Alice could throw toward a partner who ran
behind her. `93cec69172` uses the observed velocity and the age of
the sighting to estimate the partner position. When the bodies
overlap, a fighter can throw up. Keep the ring out choice for a
high damage captive in a stock fight. The throw test checks both
facings and two gravity directions. In the
[crossing trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#a-partner-crosses-the-grip),
both residents threw up during a crossing. A raptor could still
interrupt Bob before the pummel.

**Reaction time.** A slower reaction could show Alice an idle
attacker after she saw the attack start. She changed targets twice
in two ticks. `d099726e79` drops older views as the fighter advances.
The delay test checks that the fighter keeps the last sighting while
the delay increases. Keep the body current and the world delayed.

- **Protect an ally.** In the [spacing trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#spacing-and-rescue),
  both observers selected the attacker after the first hit. In
  the [repeat](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#strike-timing-during-a-rescue),
  both hit the attacker from all four starting distances. The
  companion still took damage. Ground braking could erase a
  rising hit below the tumble threshold. `ba3f2efaf4` releases
  floor contact on lift. The movement test checks both directions.
  In the [lift trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#lift-from-the-floor),
  the attacker moved but remained close enough to attack again.
  A watcher used the fallback box even when the sprite supplied
  a longer strike. `c3125fe907` uses the strike resolver during
  playback. The perception test checks a missing row, a longer
  strike and an empty sample. In the [repeat](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#observed-reach),
  the reach changed from 48 to 94 px. Companion loss stayed the same.
- **Share space.** In the [two-threat trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#two-threats),
  the pair chose the same enemy from one side. From opposite
  sides they split up. Bob changed focus 21 ticks after his target
  left. Keep joint attacks possible.
- **Value the result.** In the [hazard comparison](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#rescue-near-a-hazard),
  both helpers defeated an attacker at one health after two hits on
  the companion. With full health and a hazard 5 px away, the attacker
  hit the companion a third time before death. Bob prevented one hit
  relative to the passive control. Alice prevented none. On a clear
  floor her strike moved the attacker into range of both residents.
  Bob rolled away from a strike in recovery. In `0cdce52597`
  the guard, floor check and dodge use the same strike window.
  The delayed sighting test checks the direction. In the
  [repeat from both sides](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#direction-after-the-first-hit),
  Bob hit the attacker again. The fourth hit on Alice came later.
- **Close the gap.** A fighter stopped to prepare a press that
  exceeded its action limit. In `87f539f4cb` it keeps moving.
  The combat tests use a jab in range to check the limit and
  movement. A roll could also reverse or extend a lunge. In
  `0b6abca2e7` the fighter checks swing direction and stopping
  distance. In `8066489a6b` the movement resolver tells the
  fighter if it can dodge in place. The fighter tests check
  both types of ground dodge. In the
  [rescue repeat](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#approach-during-a-rescue)
  both helpers hit earlier from the left. Both took an extra
  hit on clear ground. Bob lost his second counter.
- **Stop after the swing.** Bob slid past Scout and tried a
  follow-up during protection. In `9be18044bb` Bob plants his
  foot after the swing. The wrench gives a metal sound on contact.
  In `ddaaf8ae29` the fighter checks when protection ends. The
  delayed observation test checks an early and a late strike.
  In the [rescue and escape trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#bobs-dash-attack-and-the-next-opening)
  Bob prevented the fourth hit on Alice from the left. From
  the right she still took four hits. Scout could jump or dash
  before the grab.
- **Break free.** Even 20 presses per second could not beat
  Bob's throw. In `51dac581d4` a room without a combat override
  uses a flat 1.5 s hold. Keep the Smash damage curve and the
  versus stage rules. On escape Bob still played the throw
  sound and Projectile Polygon could start a tilt. In `016aa87b1b`
  escape stops the throw, clears its press and plays one scrape.
  The combat test checks the active throw and the queued press.
  In the [escape trials](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#escape-during-the-throw)
  ten presses per second beat Bob's throw. The tether throw
  was faster. Check whether players can see the reach, hear
  the release and avoid a second grab.

### 3. Make the exchange readable and good to play

**Sound and speech.** The two sides of Alice's down smash played
the ripple sound twice. In `ec30b7b7fa` the two effects share the
sound. The move tests check the next pulse and a second fighter.
Alice and Bob used peaceful warnings in a fight. In `8aefb31bc2`
the worn form can give a different reply for a hit and a block.
The body damage test checks both replies and the default line.
See the [CPU replay](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#sound-and-speech).

**Dash reversals.** The initial dash exceeded the speed limit for
body contact. `726f03f619` includes this speed and sets full
resistance in Smash. The movement test checks a dash and a slow
roll at contact. A landing or standing turn could hide the stride.
In `e9bef463b0` both pose histories keep the run during the dash.
The actor animation test covers a dash after landing. Alice and
Bob keep the leg motion during One Time Pad and Rivet Gun. The
[rendered trial](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#dash-and-roll-contact)
shows the two fighters keep their sides until the roll.

**Camera after an elimination.** The view could jump when a
fighter left play. In `e39990745a` the camera starts the move
from the last center on screen. This applied the combat
preset twice. `3e5398a4c2` removes the previous offset before
the pan. The Smash tests check the step at elimination, the
zoom rate and the visibility of each live fighter.

The [host input comparison](../../../dev/ambition_dev_measurements/summaries/survey-fighter-trials-2026-12-20.md#keyboard-and-pad-timing)
used both characters and both games. A two-tick jump led to the
intended aerial on all eight runs. A second press during the jab
started a new jab after playback ended. On a reversal, both Smash
fighters faced right but still moved left at release. The same
seven-tick press in Ambition moved both back the other way.
Check the stop and turn on a physical stick before tuning either.

Use the [moveset inspector](../moveset-inspector.md) for fixed offsets,
then repeat against a moving defender. In Smash and Ambition, play both
sides on controller and keyboard. Check a small walk correction, dash
stop, pivot, short hop, aerial landing, shield reply, charge release,
recovery and the first buffered input after a hit. Include a second
fighter in the final pass. Record the input tick, first visible response,
active interval, impact and first actionable tick. Ask the player to
predict where contact will occur and when the defender can reply.

Review Medium captures at normal game scale with sound, then step through
the same frames with strike and hurt geometry visible. Record the clip
actually resolved, including fallback. The catalog names separate
[attack sheets](../../../crates/ambition_render/src/rendering/slash_visuals.rs)
for Alice and Bob. Compare the sound of a miss with a guard and an impact. Listen for
a second cue on the same contact.

| Observed problem | Smallest useful experiment |
|---|---|
| A player cannot tell a poke from a committed strike before contact. | Restage Alice's pole extension or Bob's planted windup and recoil. Verify the hand, weapon tip and planted foot through the turn. Recheck sprite contact after any pose change. |
| The effect suggests a hit outside the active shape. | Align the arc or impact with the actual contact. Keep Alice's portal entry and exit distinct. Give Bob's rivet pulses a readable final accent. Check clutter in a group. |
| A miss, block and hit sound alike. | Separate the swing from the guard and impact cues. Try a light cut for Alice and a metal strike for Bob. Listen for repeated sounds during hitlag and multiple pulses. |
| No legal move answers a recurring situation even under human control. | Retune a redundant move first. If a real gap remains, prototype a new move with a visible tell, useful range, recovery and a counter. Verify that the CPU can select it through the same binding. |

Accept a change when a human can execute and explain the exchange, an
autonomous fighter can produce it without a scripted press, and the
opposing side has a credible answer. Repeat the workshop raid and a void
polygon fight to check transfer. Preserve peaceful travel, defeat and
post-fight behavior. Keep a permanent test only for a reproducible shared
contract. Move popularity, exact hit rates and subjective feel belong in
play review.
