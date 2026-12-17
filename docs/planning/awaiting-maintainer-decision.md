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
implementation work is in [`queue.md`](queue.md). Q179 and Q188 were ruled on 2026-11-27 and are recorded there too. Q190 was ruled on 2026-12-15 and is recorded there.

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

## Q199 — Does the world keep running for a player who sits at a table, and can a seated body be hurt?

**Context.** Today a seated poker player stops the world for every player
(`hold_the_world` sets `GameMode::Cutscene`). The
[minigame plan](engine/minigame-activities.md#d1-an-activity-is-a-claim-on-one-seat-not-a-game-mode)
(D1) makes sitting a claim on one seat, so the world keeps running for the
others. The seated body then stays in a live world. Not blocking: no queue
row yet. Owner: D1 and MG2 in that plan.

* **(a) The world runs; a table is safe.** A table stands only where no
  hostile can reach (the saloon in a safe town). The seated body cannot be
  hurt while it sits.
* **(b) The world runs; a seated body can be hurt.** A hit stands the body
  up: it folds the hand and keeps its chips.
* **(c) The world runs; the body leaves the world.** While the player sits,
  the body is out of the world (as through a door) and comes back when the
  player stands up.

What changes: (a) adds a placement rule for tables and no combat rule;
(b) adds a hit reaction that ends the activity; (c) needs a custody rule
for the body, as for room travel.

## Q200 — How do players who share one screen keep their hands private?

**Context.** Two local players at one poker table can see both halves of the
screen. A split screen does not hide a hand. The
[minigame plan](engine/minigame-activities.md#d4-hidden-information-on-one-screen)
(D4) shows one shared table view when all the local seated players sit at
one table. Not blocking. Owner: D4 and MG3 in that plan.

* **(a) Hold to look.** Hole cards stay face down in every view. The owner
  holds a button to lift them. The other player can look away.
* **(b) Open hands.** On a shared screen the hands are face up, as a friendly
  game. Online play keeps hands private.
* **(c) Pass the controller.** One local player acts at a time behind a
  cover screen ("pass to player 2").

What changes: (a) adds one control and a lifted-card pose; (b) adds a table
option and no control; (c) adds a cover screen and makes local turns
serial.

## Q201 — Online, what stops one player from holding a table without end?

**Context.** Online, a guest's menu cannot stop the table for the other
players (the online pause rule is not decided, and the hosted world's pause
needs every guest to agree). A player who leaves the table open and walks
away holds every other seat. Not blocking. Owner: D5 and MG4 in the
[minigame plan](engine/minigame-activities.md#d5-online-the-host-owns-the-table).

* **(a) A turn clock.** Each turn has a time limit. At the end of it, the
  seat checks if it can and folds if it cannot. Menus never stop the table.
* **(b) The table waits, and the others can vote.** The table waits for a
  player in a menu. The other seated players can vote to fold that seat for
  the hand.
* **(c) A table setting**, with (a) or (b) as the default.

What changes: (a) adds a clock to the table and its presentation; (b) adds
a vote and a stalled state; (c) adds both and the setting.

## Q202 — Can a rollback (GGRS) session offer a minigame with hidden information?

**Context.** In a rollback session every peer simulates every input, so
every peer holds the whole simulation. A poker table in the simulation lets
every peer's client know every card. The hosted world does not have this
problem: the host holds the table and sends each guest only that guest's
view. Smash keeps rollback. Not blocking. Owner: D5 in the
[minigame plan](engine/minigame-activities.md#d5-online-the-host-owns-the-table).

* **(a) No.** A minigame with hidden information is online only in the
  hosted world.
* **(b) Yes, among friends.** The table is in the simulation. Every client
  knows the deck, and a player can cheat only by reading memory. The game
  says so.
* **(c) Later, with a cryptographic shuffle** (mental poker), so that no peer
  knows a card it may not see.

What changes: (a) nothing to build for rollback; (b) puts the table under
the determinism rules (a seeded deck, registered rollback state);
(c) is a research project.
