# Smash fighters in Ambition

Source review and playtest proposal, 2026-12-20. The source revision was
`5726883765`. This review makes no gameplay changes.

**First, give Alice and Bob a fair trial as fighters in an Ambition room.**
Both have a full move table. Neither normally uses the fighter decision
system when called to help. Changing how the Smash CPU scores a move
cannot fix that. Replay the same encounter with only the policy changed.
Then vary body abilities. Keep the peaceful start and the return to work.
Fix the first part of the exchange that fails.

The [combat campaign](../demos/smash-combat-quality.md) owns fighter
acceptance. The [brain plan](../engine/fighter-brain.md) owns difficulty
and evaluation. [Character combat quality](character-combat-quality.md)
owns the wider cast. This review connects those plans for two fighters
who must also work as residents, allies and opponents.

**First art task.** [Remove the grab explosion and animate both bodies](../demos/smash-combat-quality.md#grab-animation-and-variants).
The campaign also covers tether and command grabs.

**Bob's specials.** Review Bob's neutral and side specials together.
They have different mechanics and share the same first available animation.
The neutral special accounted for 52 damage in one CPU mirror fight.

## Which controller gets which moves?

| Situation | Decision and body | What to expect |
|---|---|---|
| Smash CPU seat | `duelist` or `duelist_lN` selects `Fighter`. Match rules grant a common set of abilities and limit what comes from home. | Engage at any distance if a target is available. The fighter must still close the gap. Damage builds percent. A ring-out costs a stock. |
| Human seat | Seat input supplies controls. The character, equipment and active rules determine the available actions. | A player can use the same move in two games with different speed, contact timing and consequences. Check each seat's actual grants. |
| Alice or Bob as a resident | Both use `patrol_peaceful`, `bare_hands`, 10 health and a defeat threshold of 1. Neither row states abilities. The provider supplies `classic_actor()`. | The default includes attack and air jump. It omits fast fall, shield, dodge and grab. The attack grant can also enable specials. |
| Alice or Bob after rally or provocation | For their usual melee equipment, `survey_skirmisher` and `survey_guard` both select `MeleeBrute`. | Approach, wait for a turn, correct a gap, press melee and withdraw. A running press can differ from a standing press. There is no fighter ranking of the full kit here. |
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

Alice notices in 0.20 s, has a 32 px attack range, a 1.25 s cooldown and
a 0.55 s retreat. Bob uses 0.34 s, 36 px, 1.05 s and 0.25 s respectively.
These are policy settings. The `bare_hands` swipe is an action description.
Neither gives the actual contact time or reach of a played strike. See
[`tick_melee_brute`](../../../crates/ambition_characters/src/brain/state_machine/mod.rs).

### A move offer can differ from an accepted control

Check the [action scheme](../../../crates/ambition_characters/src/action_scheme.rs)
and [control acceptance](../../../crates/ambition_platformer2d_actor/src/control/acceptance.rs).
The Attack and Special slots both require `abilities.attack` and a matching
move verb. The two directional flags do not decide these slots. Changing
those flags alone will not make a resident choose a special.

**Check grab first.** Both move tables have a grab. Neither default resident
has the grab grant. `capture_candidate` checks the move, capture parameters,
playback, [admission](../../../crates/ambition_combat/src/moveset/admission.rs)
and guard. It can report `Now` without checking the Grab slot. For a body
with empty hands, `resolve_control_slots` clears a grab press without that
slot. This is a source discrepancy. Its frequency in play is unknown.
Try a grounded shielded foe within reach with and without the grant.
Log the offer, choice, accepted frame and start. If they disagree in the
same state, reuse the action scheme when building offers. Preserve the
held-item exception and the distinction between a grab button and a
capture move bound to an attack.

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

These samples leave the mixed matchup, the two residents' actual ally
and enemy fights, and human feel open. The older local
`smash_cpu_report` could not load the current content schema. Rebuild
that hosted tool for paired runs with `match-report 30 npc_alice
--opponent npc_bob --level 5 --runs 3`, then swap the characters.
The standalone demo tool lacks the full roster.

### Bob's five special clips need review

I compared the 26 primary clip requests per fighter with the `animation`
rows in the local `game/ambition_content_library/generated/runtime/full/sprites/`
manifests. All of Alice's requests matched. Five of Bob's did not.
The [move clip order](../../../crates/ambition_sim_view/src/anim_index.rs)
gives these first available rows on `bob_spritesheet.ron`. This is a
manifest check. Confirm the displayed frame and live contact in a capture.

| Requested clip | First available fallback |
|---|---|
| `rivet_gun`, `piston_charge` | `attack_side` |
| `steam_lift` | `attack_up` |
| `bulkhead_drop` | `attack_down` |
| `bulkhead_dive` | `air_down` |

[Bob's rig](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/bob.py)
at `b9abe400` already names `packet_toss`, `torque_rush`, `antenna_launch`
and `receive` for specials. The sheet has all four. A thrown packet with
a projectile release would misrepresent four close strikes. First try a
dedicated rivet sequence with three short contacts and a distinct finish.
Test the existing rush against the side impulse. Review the mast and
counter poses against the intended actions before reuse. Choose a new
move only if its play purpose warrants the change. A row rename alone
cannot resolve a disagreement about what the move does.

## What to improve first

### 1. Establish what changes when a resident fights

Run the current encounter first. Use a temporary replay or fixture for
the alternatives. Keep each character's body, equipment, health, team,
room, opponent and initial positions fixed. Record the seed, effective
policy, grants, resolved action slots and actual move table. Repeat with
seats and approach sides reversed.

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

### 2. Make a good decision for this fight

- **Protect an ally.** Compare the nearest hostile with a visible threat
  to a companion. If an ally abandons a useful interception, carry the
  reason for engagement into target selection. Use observed commitment,
  time to reach, threat to the ally and the cost of switching. Keep the
  same target for aim, approach and contact prediction. Let a new danger
  or an invalid target end that choice. Apply the same rule to enemies
  with allies. Preserve perception delay.
- **Share space.** Check a simultaneous approach from one side and from
  opposite sides. If bodies crowd the same opening, let the second
  fighter cover a landing or approach from another angle. Use the
  partner's visible position and current attack. Avoid a universal
  one-attacker limit. A coordinated punish should still be possible.
- **Value the right outcome.** The fighter uses damage fraction and
  relative launch for a finishing attack. In a health fight compare a
  fast safe hit that ends the threat with a slow launch that cannot.
  Also try a rescue where displacement is valuable. If the rankings
  fail, derive the consequence from the actual defeat and damage rules.
  Keep launch valuable near a real hazard. Do not tune every CPU level
  to compensate for one encounter.
- **Close the gap.** If the actor never gets a legal opportunity, check
  pursuit and support access before changing attack weights. If it arrives
  but swings through the foe, compare predicted braking, timed impulses,
  target drift and active shapes. Fix shared motion or prediction when
  the two disagree. Change a move only when its actual coverage fails
  the intended use.

### 3. Make the exchange readable and good to play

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
for Alice and Bob. Many volumes still request `player.hit`. A shared cue
name alone gives no evidence of poor sound.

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
