---
status: current
last_verified: 2026-12-23
---

# Body action execution

An action request, the permission to start, the action in progress and its picture
are different facts. Each fact keeps its own owner. A body can be hurt, carried and
in a permitted move at the same time, so there is no global body-state enum. The
same rules apply to a player, a CPU, a boss and a script.

| Fact | Owner |
| --- | --- |
| Intent | `ActorControl` |
| Pending press | `BodyActionBuffer`. A refusal does not spend it; an acceptance spends it one time |
| Permission | The reaction and guard locks (`body_action_lock_timer`) and `MoveAdmission`, read at the cut that starts the action |
| Action in progress | `MovePlayback`, or the maneuver episode in the movement kernel |
| Time that the action can spend | `BodyActionStep` |
| Picture | A projection of the episode. Art length and invulnerability do not decide when control returns |

## Permission and selection

- The movement gate and the move trigger read the same lock. Soft hitstun alone does
  not refuse a move, which keeps Ambition's fight-back rule. A stricter game needs a
  declared policy, not a second gate.
- A landing settles before a new start is admitted. A press that waits for the lag
  starts once when the lag ends.
- `MoveRequest::select` and `resolve_press` resolve a press to a move, its cancel
  answer and its one-hop `when_refused` fallback, without spending. The trigger, the
  fighter's attack kit and the grab forecast all use them. ⛔ Do not reconstruct the
  selection in a reader. The kit offers no taunt, `fire` press or held-string
  continuation.
- An offer reserves nothing. Acceptance reads the current facts again, and only
  acceptance tears down, spends and starts.
- The kit computes the legality of each press before it merges presses that start the
  same move. A blocked press must not hide a permitted one.
- The guard's own drop lag does not age the buffered press (Q193). A lock that a hit
  imposes does.
- `OwnMoveFact` names the move that started, which can be a fallback. Compare the
  move identity, not only a new instance.

## Interruption and escapes

- `reaction_interrupts` decides whether an accepted hit ends the victim's move. A
  launch or an installed status does; absorbed armor, a gust and a damage-only tick
  do not. Do not use health change or the attacker's `connected_hit`.
- The hit result carries the interrupted move use. Teardown goes through
  `cancel_move_playback` and applies only to that use, so a late verdict cannot cancel
  a replacement move. Settled contacts and released projectiles stay.
- A jump or a burst ends a move, and a jump ends a tumble, only when the movement
  step spent that verb. A press alone ends nothing.
- An attack ends a tumble only through its accepted move. ⛔ Do not refuse moves in
  the tumble's helpless window: it was measured and made recovery worse. A saddle
  ends the rider's tumble instead, because the body is supported.

## A started move keeps its admission

- A move keeps its program, charge policy and emission source from its start.
  `RangedUse` carries the source, damage override, released charge and starting aim
  with the fire event. A weapon that is replaced during windup cannot fire under the
  old admission.
- Aim, muzzle position and worn modifiers resolve at the fire beat.
- A shot whose drawn weapon has left the hand is interrupted before it fires.
- `BufferedShot` is an unspent retry, and `StoredMoveCharge` keeps hold time. They
  are not paid actions, and they keep their own rules.

## Time

`advance_body_reactions` resolves the body's action time one time for each step,
before the timers decay. `BodyActionStep` holds the share of the step that the
action may spend. Travel, move time, charge, flow, the physical pose clock and floor
progress multiply their own interval by that share.

- Hitstop expires on the unscaled step, or a freeze would prevent its own end.
  Paralysis and recovery use the body's proper time, with room pace and
  `ClockDilation` applied one time each.
- `ProperTimeScale` (relativity) does not slow coordinate travel. `ClockDilation`
  (a gameplay status) does.
- A held move fires no event and runs no flow node. Its live strike volume, hit
  memory and sustain signal stay. A sustained effect gets the move's action interval
  as its cadence; a refresh is not another elapsed step.
- Tech press lifetime and lockout use the input clock (`control_dt`). Prone and
  getup progress use action time.
- A world freeze on a hit comes only from the room policy `world_freezes_on_hit`. ⛔ A
  human seat must not turn a per-body freeze into a world freeze.
- An input-dependent charge that loses its driver is a different case. See
  [the input contract](../planning/engine/participant-action-system.md).

## Floor recovery

A tech, a getup and a roll are one `floor_recovery` episode in the movement kernel.
`FloorRecoveryTuning` authors the action time, the invulnerability, the travel and
the jump exit as separate values. A game states them in its rules (Smash:
`match_rules.ron`).

- The episode holds control until its action time ends. A press on that tick acts.
- A launch, a new tumble, a collapse or an external pose owner (a captor, a saddle)
  ends it. A push or an armored hit does not.
- The kernel selects a getup or ledge attack, and combat admits it as an ordinary
  move (`attack_getup`, `attack_ledge`). With no such move, the ordinary attack
  answers. One press starts one move.
- During a ledge hang or lift, combat starts no other move.
- A grab does not catch a body that evades or lies in a knockdown. A shield is no
  defense against a grab.

## Witnesses

`a_hit_interrupts_a_move_and_a_press_waits_for_the_lock` and
`scripted_status_capabilities` in the app tests, and
`local_hitlag_holds_only_the_struck_bodies` in the Smash app tests, run these rules
through the real schedule.
