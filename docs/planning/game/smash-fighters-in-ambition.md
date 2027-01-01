# Smash fighters in Ambition

**State:** built. Alice and Bob start in peace, and use their full kits at level 5 when they
rally or are provoked. The [combat campaign](../demos/smash-combat-quality.md) owns the
fighters, and the [brain plan](../engine/fighter-brain.md) owns difficulty.

## Rules that differ at home

- **Several pulses, one attack.** Scout has 0.75 s of mercy after a hit. The
  later pulses of the same use of a move still land (Bob's Rivet Gun, Hash
  Collision). Another attack, a shot or a hazard waits. Worn armor and the
  wallet absorb the whole attack. The match is `HitEvent::strike_use` against
  `BodyCombat::damage_invuln_use`.
- **Guard.** Ambition's drivers do not raise the shield (Jon, 2026-12-22). The
  body keeps the ability, for a person who drives it. A policy opts in with
  `raises_guard: true`, as the Smash and versus seats do. 
- **Footwork.** Every Ambition actor keeps the facing that it jumped with, as
  Scout and a Smash fighter do, so a back air strikes behind. A roll owes
  0.2 s of recovery. The provider declares both
  (`CharacterCatalogFragment::with_actor_footwork`).
- **Tumble.** A launch of 255 px/s floors an actor whose catalog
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
  guard and an outlaw.

- **Gait and fall.** The brain predicts with the body's own tuning, so it does not assume
  the Smash body. A jump in Ambition is shorter because the fall is faster.
- **Health and percent.** A throw or a pummel that kills goes through the victim's damage
  system. A percent fight adds the damage of the throw before the launch.

## Trace one exchange

When a fighter does the wrong thing, find the first step that differs.

1. **Join.** Rally checks the room, the faction and the kit. Direct provocation sets
   `Hostile`.
2. **Target.** A policy with a notice time engages inside its radius. The nearest foe can
   differ from the attacker.
3. **Offers.** `attack_kit_of` tries each button and direction. The Attack and Special slots
   need `abilities.attack` and a move for the verb. A grab needs its grant and an empty hand.
4. **Choice.** The brain scores the offers from a delayed view. All the rungs have zero
   rollout, so look at the reactive choice.
5. **Press.** Reaction time, noise, the action budget and hitstun can delay or stop a press.
6. **Contact.** Compare the live shape with the hurt box at that tick. Keep a miss, a guard,
   an interruption and damage apart.

## Play review

When you compare a change, keep the equipment, the health, the terrain and the start places
the same. Change one thing.

| Trial | Change one thing | What would justify a change? |
|---|---|---|
| Resident | Compare the survey profile with an engaged level 5 fighter. Keep a positive notice time. | The fighter chooses useful attacks at more than one spacing and can stop fighting. Check if the survey policy's turn taking or retreat was lost. |
| Defense | Add dodge, shield and grab separately. Use an incoming projectile, a held shield and a missed heavy attack. | The new action answers a visible threat, leaves a reply and reaches playback. Remove a grant from the trial if it only extends a stall. |
| Ally | Attack a companion while a nearer foe stands idle. Then let the attacker retreat or fall. | The ally can interrupt danger, avoid obstructing a partner, change focus for a reason and return to the interrupted task. Record how long the companion remains exposed. |
| Enemy | Reverse factions. Repeat with two attackers on one side, then a second target. | The opponent can read the approach and escape or punish. Watch for synchronized attacks, repeated target changes and indefinite pursuit. |
| Terrain | Repeat on a step, below a platform, near a wall and across a gap. Break sight and restore it. | Distinguish a lost target, an unreachable target, a bad approach and a missed strike. Verify the landing and the route back. |
