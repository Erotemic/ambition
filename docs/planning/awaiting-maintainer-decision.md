# Awaiting a maintainer decision

This file holds only open maintainer and product questions. Engineering work
that can proceed without a ruling goes in [`queue.md`](queue.md).

- Give each question one unique `Q<number>`. Do not reuse a retired number.
- Use the heading shape `## Q<number> — <question>`. Other documents link to
  these anchors, so do not change the text of a heading.
- Each entry states the question, the context needed to choose, the owner, and
  what changes for each answer.
- A queue row that waits on a question names it in a `**Blocked by:**` field.
- When a question is answered, record the ruling in
  [`maintainer-decisions.md`](maintainer-decisions.md), update the owner plan or
  source, and delete the question here.
- Before you file a question, make sure that no ruling already decides it. A
  decided direction with unfinished implementation is a queue row, not a
  question.
- Do not file "nothing uses X: keep or delete?". Current usage is not a deletion
  criterion (Q74 ruling, 2026-10-03); ask about meaning, authority or cost.

## What actually blocks architecture work today

This is the blocking set, not the important set. A question can matter and
block nothing.

**The blocking set is empty (2026-11-26).** Q178, its last question, was
ruled on 2026-11-26 with the rest of Q171–Q187; Q179 and Q188 followed on
2026-11-27. A ruled question's remaining implementation is
a queue row, not a gate here.

| Question | Blocks |
|---|---|

`scripts/checks/check_blocking_set_names_every_gate.py` reads the queue's
`**Blocked by:**` fields and fails if a gate has no row in a table here. Each
table row links a `Q` that has a section on this page with at least two
options, written `* **(a) …`. Derive gates from the field, not from row prose.

## Open questions

Q171–Q178, Q180–Q183 and Q185–Q187 were ruled on 2026-11-26 and are
recorded in [`maintainer-decisions.md`](maintainer-decisions.md); their
implementation work is in [`queue.md`](queue.md). Q179 and Q188 were ruled on 2026-11-27 and are recorded there too.

## Q189 — After a reflecting portal pair, does the camera show the mirrored world or cut back to an unmirrored one?

**Context.** A reflecting pair (opposite walls under the reflecting map
convention) flips a tangent coordinate. The Continuous camera carries only a
roll (`CameraChartTransit`), and `camera_roll_for_portal_transit` returns zero
for such a pair. So the view keeps the camera's centre on the body across the
seam but presents the far side unmirrored: what the window showed mirrored
swaps left and right on screen at the crossing, with no stated cut. No
continuous easing can restore an unmirrored view (the basis determinant would
have to pass through zero), so the
[presentation plan](engine/portals-one-transit-for-every-mover.md#reflection-is-a-policy-boundary-not-an-angle)
(PV2) requires the policy to be chosen explicitly. Not blocking: the current
behaviour stands until this is ruled. Owner: PV2 in that plan; reader:
`ambition_portal2d_presentation` camera continuity.

* **(a) Transport the mirror.** The view keeps the reflected chart: the picture
  is continuous across the seam, and the world stays drawn mirrored until
  another reflecting crossing or an explicit reframe. Controls are never
  mirrored by the camera (only the body's own chirality, as now).
* **(b) Restore with an explicit transition.** At the crossing the view cuts or
  fades to the unmirrored chart, as a named transition (not easing); the swap
  is presented as a deliberate cut rather than an unannounced flip.
* **(c) A per-game setting**, with (a) or (b) as the default, as the house
  door's turn/dollhouse choice is per game.

What changes: (a) adds a parity bit to each view's chart and to every
reader that assumes a positive basis (windows, parallax, HUD anchoring);
(b) adds a transition to the continuity state and keeps the basis positive;
(c) does both and adds the setting.

## Q190 — Does the Noodly sanctum shut its way out while the monster is fought?

The temple's 2026-11-29 relayout (map `8fe4bc4`) replaced the sanctum's door,
which needs an Up press, with an edge passage at the room's west wall, which a
body enters by walking. The sanctum has no `LockWall`, unlike the scullery and
the reliquary, whose fights shut the room (`fight()` in
`generators/noodly_temple/make_specs.py`). A player chasing the Flying
Spaghetti Monster west now walks out into the nave mid-fight; the temple
walkthrough test did exactly that (2026-12-01), and its fight helper now walks
back in. Even so,
`the_noodly_temple::a_player_walks_in_takes_the_four_keys_and_beats_the_monster`
stays red: its player dies three times and leaves the monster at 46 of 48.
Swapping only the map data, with today's code, separated the causes:
- the world from before the relayout (`8fe4bc4^`) passes;
- the world from the relayout itself (`8fe4bc4`) fails;
- the current world with only the sanctum's old west wall and door put back
  passes.

So the open passage, not the room's new world offset, loses the fight. The
test stays red until this is ruled; (a) or (c) would make it pass again.
Nothing else waits on it.

* **(a) Shut it, as the other temple fights do.** A `LockWall` and an
  `EncounterTrigger` east of the passage; the fight starts once the player is
  in the hall, and the wall stands until the monster is beaten.
* **(b) Leave it open.** Walking out is a retreat; the encounter's own rules
  decide what leaving does to the fight.
* **(c) A door again**, as before the relayout: leaving needs an Up press.


## Q195 — What timing policy does the first fighter's floor recovery (tech and getup roll) follow?

**Context.** ACT1 and ACT2 have landed, so
[ACT3](engine/body-action-execution.md#act3--give-floor-recovery-its-own-episode)'s
technical precondition holds. Its acceptance needs authored values that no
ruling gives: for one fighter's floor tech and getup roll, the action
duration, the exit and cancel windows, the motion rule (how it brakes, what
leaving support does), and an invulnerability window that is independently
shorter or longer than the motion. Today one shared constant stands for all
four meanings, and ordinary steering can replace a roll's velocity on the
next step. Making the roll its own episode therefore changes how a getup
plays, even with today's numbers. The plan forbids importing a reference
game's frame table. Not blocking: ACT3 is also below flagship work by
selection, and today's recovery stands until this is ruled. Owner: ACT3.

* **(a) Keep today's numbers, own the motion.** The episode takes the shared
  constant for every window, and the roll keeps its velocity for that time
  (no steering takeover). The smallest feel change; the acceptance arm with
  an independent invulnerability window is deferred.
* **(b) Author one fighter's policy.** The maintainer names the fighter and
  its durations, windows and invulnerability (or approves values proposed in
  a headless trace and a capture), and ACT3 lands in full against them.
* **(c) Leave ACT3 below flagship work.** No episode until Smash floor
  recovery is selected; today's behaviour stays.

## Q196 — Does a one-shot fighter portal pair still close behind whoever used it?

**Context.** `close_on_transit` is a fighter portal pair that closes after one
crossing. Its witness
(`ambition_demo_smash` `portal::tests::a_one_shot_pair_closes_behind_whoever_used_it_and_an_ordinary_one_does_not`)
fails on main: after a transit, a one-shot pair leaves both ends open (2, not
0). 27ee925ec ("Keep fighter recovery portals open for pursuit", 2026-12-09)
deliberately gave the pair active time after its opening and let any body
cross it, and edited this test's helper in the same commit; later portal
commits (2f4bc0455, 547242e67) followed. Not blocking: nothing else waits on
it. Owner: the fighter recovery portal (`ambition_demo_smash_modules::portal`).

* **(a) One-shot still means one crossing.** The pair closes at the first
  transit, also during its pursuit window; the pursuit change keeps only the
  longer life of an unused pair.
* **(b) Pursuit wins.** A recovery pair stays open for its whole active time
  whoever crosses; `close_on_transit` no longer applies to recovery pairs, and
  the witness states that.

## Q197 — Does a Smash enemy press from its full reach, or from inside its strike band?

**Context.** `enemy_attacks_player::a_smash_enemy_swings_from_the_reach_of_its_own_move`
(app_it) requires the goblin brute to press within 4 px of its move's far
reach. Its reach is now read from the moveset's own answer
(`ActorMoveset::forward_strike_reach`, 1d82663b0): a band from 28 px (near
side) to 46 px (far side). The brute presses at 36.6 px, near the middle of
that band. The 2026-12-11 spacing work (`melee_backstep`, "Let melee backsteps
clear the turn band", "teach both defenders to make space") makes the brain
keep the near side clear, so where it presses now depends on both edges. The
36 px fallback band of a body with no attack move is close to that point, so
the witness can no longer tell "reads its move" from "reads none" by distance
alone. Not blocking. Owner: the Smash/state-machine brain approach.

* **(a) Full reach.** Enemies press from the far side as Q35 first ruled; the
  approach stops at the far side and the spacing work only backsteps out of
  the near side.
* **(b) Inside the band.** Pressing within `[near_side, far_side]` is the
  rule; the witness checks that, with a fixture whose band does not contain
  the 36 px fallback.

## Q198 — What does a session do when its starting character is not prepared?

**Context.** Q103 (2026-10-03) refuses to wear or instantiate a character
the prepared generation does not hold. Its reload remainder landed
2026-12-12 (1d598ece1): cast admission refuses a generation that drops a
worn id. Its other remainder is session start. When the session's starting
id is not in the prepared cast (a stale save, a mistyped `--character`, a
mod that was removed), `HomeBodyBundle` still builds the home body with an
empty kit named after the id and logs an error
(`crates/ambition_platformer2d_actor/src/avatar/bundles.rs`). The session
runs with a body that has no moves. Refusing it leaves the session with no
body to drive, so the choice is visible to the player. Not blocking.
Owner: session admission (`ambition_platformer2d_session::setup`).

* **(a) Keep the empty-kit body** and the error log. The session plays;
  the body cannot attack. Contradicts Q103's "no other road around
  preparation".
* **(b) Refuse the session at preparation.** The route's preparation fails
  with a diagnostic naming the id, and the shell shows the existing
  preparation-failure path. Nothing is instantiated.
* **(c) Refuse the selection earlier.** A start option, save or CLI
  argument that names an unprepared id is rejected before a session is
  requested; (b) remains the backstop.

Recommendation: (b), with (c) where a selection surface already lists ids.
It is the reading of Q103 without a fallback.
