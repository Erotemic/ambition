# Ledge interaction and recovery

**State:** built (L1 to L5, and the vault). Each value is data. Jon played it and answered on
2026-12-27; §9 has the result. Small items are in [Open](#open).
**Owner:** the platformer movement kernel, with the combat, authoring and navigation owners at
their boundaries. **Related:** [unified movement kernel](unified-movement-kernel.md),
[bodies at another scale](../../concepts/movement-collision.md#bodies-at-another-scale),
[navigation](platformer-navigation-and-reachability.md).

## 1. Goal

Ambition's adventure is a platform fighter in the spirit of Subspace Emissary. It shares combat
and traversal words with Smash. Relax single rules where they improve exploration. Do not
replace the vocabulary with a separate Metroidvania controller.

- A drop through a one-way platform must be predictable. It must not catch a near ledge.
- Ledge help must not turn a jump challenge into an automatic climb of stairs.
- A missed jump or a falling recovery stays forgiving.
- Climb, roll, attack, jump and release stay five different choices.
- A game can select other rules (strict grabs, mandatory mantles) with no edit of the kernel. No
  policy in the kernel reads `Smash`, `Adventure`, a character name or an input device.

## 2. The parts

| Label | Part | Where |
| --- | --- | --- |
| L1 | A deliberate descent vetoes each catch | `try_start_ledge_grab_clusters_in_frame` |
| L2 | `LedgeRules`: budget, hang limit, cooldown, protection, reach band, snap speed, grab dead zone, `refresh_on_catch` | `platformer_defaults.ron`, `match_rules.ron`, and the tuning inspector |
| L3 | A fast fall looks back along its leg and catches the earliest lip that it crossed. Both sides are ranked | `ledge_grab/runtime.rs` |
| L4 | `same_ledge_lockout`, `climb_on_toward`, `mantle`, `getup_protection`, contested catches | `LedgeRules`, `grant_the_catch`, `resolve_ledge_trumps` |
| L5 | A move's `gates.ledge_catch` (`Rules`, `Refuse`, `Snap`) and `ledge_catch_window` | `MoveLedgeCatch` in the move file |

`Snap` does not override the deliberate-descent veto, the catch budget or a release lockout. The
pilot is Scout's teleport recovery (`phase_shift`).

## 3. Rules of the mechanism

- Reach is simulation geometry in canonical units. The body's scale applies one time. It is not a
  bone or the extent of a sprite. Tolerances that match a lip to its block are world precision.
- Do not sweep across a teleport, a portal or refused motion. A moving lip is compared at its own
  time.
- A latch does not cross a blocker or an aperture. The getup path and its end use the same
  admission.
- A lip is its coordinate and its side, matched within `LEDGE_LATCH_TOL`. The carry, the release
  lockout and the latch share this. Do not use an iteration index, a body center or a renderer ID.
- A clip follows the contact and the phase. It does not decide reach or defense.

### 3.3 Eligibility and intent

The catch policy reads simulation facts. It does not infer intention from vertical velocity.

- A grounded body does not catch. A short loss of support at a seam or a step is not a jump.
- A step off a cliff can catch a lower edge. Do not require a jump, and do not add a global grace
  timer.
- `DeliberateDescent` is a veto for directed and automatic catches. A platform drop, an explicit
  release and held down give it.
- Input is resolved in the local gravity frame, and it is the same for controllers and AI.

### 3.4 Selection and the latch

- Rank the candidates of both sides: precise reach first, then the shorter snap, then the side
  that the body faces. The order of a loop or of loading never decides.
- A catch pays its grants (the budget count and the refill) on the first tick of the hang
  (`grant_the_catch`), not at the latch. `resolve_ledge_trumps` runs after the kernel in the same
  tick. A body that loses the edge there hangs for no tick and gets nothing.
- Occupancy (`Trump`, `Hog`, pop and lockout) belongs to combat. Do not add a second system.

## 4. Release, repeat and protection

A release lockout says "do not catch this again yet". A repeat budget says "this recovery is
worth less". Each is available without the other. With `same_ledge_lockout`, a released lip is out
of reach until the body leaves its reach or lands. Other lips catch after `release_cooldown`.

The budget resets on a landing or a hit, never on a catch. Zero catch protection is a normal
setting, and it does not turn off dodge, respawn or getup protection. Attachment gives no
protection against hazards of the stage (Q43). Damage and percent are not inputs of the kernel.

## 5. The two profiles

| | Adventure (`platformer_defaults.ron`) | Smash (`match_rules.ron`) |
| --- | --- | --- |
| Catch protection | none | earned, less for each repeat |
| Hang limit | none | yes |
| Same-ledge lockout | on, with a cooldown of 0.1 s | off, with a global cooldown of 0.25 s |
| Direct mantle | off | off |

Exact parity with Ultimate is not claimed. A repeat table for catch time, and modifiers from
damage or airtime, wait for a ruleset that asks.

## 9. The vault, and the wait for the hands

A ledge must make movement smoother, not stop it. Jon, 2026-12-27: "I want it to make the motion
more smooth". Both games use one mechanism, and each authors its own `LedgeRules`.

| Rule | Adventure | Smash |
|---|---|---|
| `fall_snap`: a fall with no input is caught | no | yes |
| `wait_for_hands`: the body's own motion brings the hands to the lip first | yes | yes |
| `vault_reach`: a body that holds toward a lip goes over it with no hang | 76 | off |
| `settle_time`: the body eases into the hang | 0.06 s | 0.05 s |
| `act_delay`, `toward_delay`: before a press, and a held stick, act | 0, 0.05 s | 0.06 s |
| `wall_climb_deadzone` (a movement tuning): up on the stick that climbs a wall | 0.5 | 0.25 |

- A rise that clears the lip is left alone. One that does not is taken over by the vault when it is
  no faster than the vault starts. The vault ends at the body's run speed.
- A fall faster than `vault_max_fall` hangs first. In Adventure this is the main way to a hang.
- A press during `act_delay` is held (`LedgeGrabState::queued`), not lost. A jump that leaves the
  ledge spends its press, so it does not also spend the air jump.
- The getup picture runs on `LedgeFacts::progress`, whatever time is authored.
- The hang's offset from the lip is geometry and is not authored: the identity of the edge is
  computed back from it.

`ledge_grab/feel_tests.rs` holds the approaches.

## 10. Speed through a vault

The catch keeps the local speed and shortens the vault. A flyer stays airborne. Ambition keeps the
full speed up to 900 units per second, with no boost. Release the stick to stop. The guard is
`a_vault_carries_the_speed_into_the_lip_only_while_the_stick_is_held`.

## Open

- **A drop leg and the short cooldown.** With Adventure's cooldown of 0.1 s, a drop leg of the
  navigation graph can catch its own lip again and not land. In `fantasy_mountain_pass` the graph
  then had no route from the spawn to the closed gallery. At 0.25 s it had one. A later change can
  have fixed it: first run `the_high_pass_winch_opens_the_lower_route_on_return_visits`. If it
  fails, give each leg driver one deliberate-descent input. To hold down is not that input: the
  app walker then also falls fast, and a brain does not. To press down only while a leg hangs
  broke a route in `central_hub_complex`.
- **Reach.** Jon reported on 2026-12-13 that the grab catches from too far. `wait_for_hands`,
  `fall_snap: false` and the vault came after that report. Do not tune the bands (28 up, 30 down,
  10 out) unless he reports it again. Then measure the gap with the real body, scale and gravity.

## When canonical state changes

Check `motion_codec/axis.rs`, its `state.rs`, `snapshot_impls.rs` and the rollback registration.
Navigation and AI read the same eligibility and reach facts. Do not copy a constant into a
planner. If reachability changes, measure the affected routes again.
