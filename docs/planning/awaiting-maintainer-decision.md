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

## Q191 — When a workshop walk cannot reach its mark, what does the scene do?

The intro's brute scene (`cutscenes/intro.ron`) sends Dennis to his impact
mark and the brute to his throw and departure marks. It then waits with
`WaitUntil(actor.arrived …)`. If the navigation answers NoRoute, or the walk
runs out of tries, that wait never ends, in normal or skipped play. The
scene, the raid and the case are stuck. Since 2026-12-01 the engine can tell
the two apart (TR4): `actor.walk_ended` ends the wait either way, and a
`Branch` on `actor.walk_failed` picks the arm. Every shipped run reaches its
marks today, so nothing is red. Not blocking: the waits stay as they are
until this is ruled. Owner: TR4 in
[scripted travel](engine/scripted-travel-and-navigation-execution.md#tr4--finish-story-work-from-native-results).

* **(a) Put the body on its mark.** The failed walk's body is placed at the
  mark and the scene goes on as if it had walked. The story always
  completes, with a visible jump where the walk failed.
* **(b) Retry once, then (a).** One more `actor.walk_to` to the same mark,
  then the placement.
* **(c) Abort the scene.** The scene ends unseen and the raid plays on
  without it. The case and Dennis' wound depend on the scene, so the
  intro's later facts would need their own fallback.

What changes: (a) and (b) need an `actor.place`-style command (none is
published today) and one `Branch` per required walk. (c) needs an abort
beat and the intro's follow-on facts to tolerate an unseen scene.

## Q193 — Is an attack pressed as the guard comes down delayed, or lost?

Letting go of the guard charges its drop lag (Smash `match_rules.ron`
0.1833 s, Ambition's default 0.18 s), and the drop lag holds every attack
back. The action buffer keeps a press for 0.1667 s. Measured on 2026-12-02
on a live Smash stage: a jab pressed on the tick the guard came down expired
one tick before the lock ended, and never started. So a press the raised
guard holds back is lost by about one tick, not delayed. Out-of-shield
options (`MoveAdmission::out_of_shield`) are unaffected. Not blocking:
nothing waits on it. Owner: ACT1 in
[body action execution](engine/body-action-execution.md).

* **(a) Keep it.** A press during drop lag is a mistimed input; the
  player learns to wait or to use an out-of-shield option.
* **(b) Delay it.** A press held back by the guard's drop lag lives until
  the lock ends: the buffer stops counting down while only drop lag holds
  the body, or it is at least as long as the drop lag.
* **(c) Shorten the drop lag** below the buffer in Ambition's defaults
  (Smash keeps its own numbers).

What changes: (a) nothing. (b) one rule in the trigger's buffer countdown.
(c) a tuning value.

## Q194 — What does an ordinary actor's death by the world leave behind?

Mary-O's castle kills its Void Lizard in the lava by writing
`health.current = 0` from the demo (`castle_end.rs`,
`the_lava_takes_the_boss`). O5 asks for that death to go through one owned
defeat request in the damage domain. Today four writers zero an ordinary
actor's health, each with its own consequences:
- a lethal hit: drops, bounty, death flag and death cue;
- a cutscene `Kill`: the death flag only, under the body's respawn policy;
- the extension `BodyDefeatPort`: despawns the body;
- an encounter's `ForceKill`: advances its phase.

The lava grants nothing. One owner needs a stated policy for a death the
world causes. Not blocking other work. Owner: O5 in
[authored gameplay logic](engine/authored-gameplay-logic-and-orchestration.md#o5---castle-completion-is-a-concrete-authored-domain-sequence).

* **(a) As the lava does today:** no drops, no bounty, no death flag. The
  owner states this as the "world" policy; nothing visible changes.
* **(b) As a hit:** drops, bounty and the death flag. Mary-O's ending gains
  a reward it does not show today.
* **(c) As a cutscene `Kill`:** the death flag under the body's respawn
  policy, no economy.

What changes: each option is one policy row in a typed defeat request.
The cutscene `Kill` and the castle then both send that request instead of
writing health. (a) is the only option with no visible change.

`Q168` and `Q170` were decided on 2026-11-06 and are recorded in
[`maintainer-decisions.md`](maintainer-decisions.md). Their remaining
engineering and content work is indexed in [`tracks.md`](tracks.md), not held
as a product-decision gate.
