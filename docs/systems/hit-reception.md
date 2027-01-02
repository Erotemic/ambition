---
status: current
last_verified: 2026-12-23
---

# Hit reception

A strike has several results. Each result has its own owner, and they are published
together. Do not infer one result from another. For the authored values of a hit, see
[hit properties](hit-properties.md).

| Fact | Question | Why another fact is not sufficient |
| --- | --- | --- |
| Contact | Which physical surface did the strike reach? | Overlap does not prove accepted damage or a move confirm |
| Surface reception | Did that surface ignore, block or accept the strike? | A block and a protected impact can both change no health |
| Health reception | Which body accepted which injury? | The struck surface and the injured body can differ |
| Reaction | What launch, hitlag or status was applied? | A boss can lose health with no launch; a gust can move a body with no loss |
| Credit | Which move use connected, and for what amount? | One strike must not give two confirms |

## One finalizer

`BodyHitReporter::finalize` in `ambition_damage` derives the move outcome from the
resolution, for the actor receiver and the home receiver. A receiver cannot select its own
projection. A guard gives a block. An accepted hit gives one connect, with the applied
amount, also when it is lethal or has no launch. An ignored or protected hit, or one that
the armor took, gives nothing. ⛔ Do not use `damage > 0` as the connect rule.

- The reporter captures source, target, room, contact and move use while they are valid.
  Credit keeps that move use, so a late result cannot confirm a replacement move.
- `HitReactionResult` returns the hitlag that this hit earned. ⛔ Do not read
  `BodyCombat::hitstop_timer` back: it can hold an earlier hit's remainder.
- An authored zero damage stays zero through outgoing scaling and staling.
- `connected_hit` reads the accepted result. `landed_hit` is the earlier overlap fact.
  Overlap, first-contact staleness and on-hit effects stay separate from reception.

## One contact point

`HitEvent::contact_point` gives the point where a hit touches its recipient: the sampled
contact when the query has one, else `overlap_contact` of the two boxes. Each receiver takes
it once, before the hit moves the body. The guard, the recoil (`BodyCombat::struck_height`),
the spark and the sound use that point. The on-hit effects of a move use the same rule
through `LandedBodyHit::contact`. ⛔ Do not use the center of the strike volume, the camera
or the drawn sprite: a high recoil then plays with a low spark. The defeat effect belongs to
the body, and plays at its middle.

## Origin of a strike

A body strike is made with `StrikeOrigin::Move(use)` or `Independent`. A contact marks only
the named use. ⛔ Never recover the origin from the move that plays at reception. A strike
that stays after its move keeps its origin, its own lifetime and its own anchor.

## One attack with many pulses

The pulses of one attack share one use (`HitEvent::strike_use`). The time without
damage after a hit does not stop a later pulse of the same use
(`BodyCombat::damage_invuln_use`). It stops each other attack. Do not make that time
shorter to let a flurry or a beam land.

## Status and reaction

A status (paralyze, bury, freeze, crumple) is prepared data of the hit, and the accepted hit
installs it. An ignored, blocked or protected hit installs none, and armor that takes the
launch also takes the status. Burial and crumple replace the launch of a grounded body; in
the air the ordinary launch stays. A callback that names only a body cannot replace the
reaction of one hit. Pogo, capture and other procedural effects keep their own admission.
[Body action execution](body-action-execution.md#interruption-and-escapes) says when a hit
ends the victim's move.

## A defeat that no hit caused

`UnstruckDefeats` in the actor damage domain owns the death of an ordinary actor with no
strike: a scripted fall, or a world that takes the body. It sets health to zero and records
the death under the placement's respawn policy. It gives no bounty, drop or death cue,
because no body struck. Its presentation belongs to its cause. An encounter owns the deaths
of its own members, and a restored corpse is not a new defeat.

## Limits

- **Injury that a limb passes to another body.** The port behind `pass_limb_blows` has no
  customer since GNU-ton's duel changed. It reads missing health, heals the limb and
  subtracts from the other body directly, so it bypasses the health floor and the wallet
  shield and loses the attacker. ⛔ Do not use it for new content. When a creature next needs
  this, add a held relation from the open limb to the exact recipient, with a cap for each
  blow and one allowance for each opening. Route the injury through the common reception,
  publish one outcome that names both the surface and the recipient, and delete the health
  mailbox. A clash is a separate fact from the injury.
- Two witnesses are missing: a unit test of a lethal hit on the home body, and a
  phase-immunity control on a constructed boss.
