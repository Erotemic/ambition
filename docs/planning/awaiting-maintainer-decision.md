# Awaiting a maintainer decision

This file holds only open maintainer and product questions. Engineering work
that can proceed without a ruling goes in the [work queues](queues/README.md).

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
implementation work is in [the work queues](queues/README.md). Q179 and Q188 were ruled on 2026-11-27 and are recorded in the [decisions](maintainer-decisions.md). Q190 was ruled on 2026-12-15 and is recorded there. Q199–Q202 were ruled on 2026-12-17 and are recorded there.

## Q189 — After a reflecting portal pair, does the camera show the mirrored world or cut back to an unmirrored one?

**Context.** A reflecting pair (opposite walls under the reflecting map
convention) flips a tangent coordinate. The Continuous camera carries only a
roll (`CameraChartTransit`), and `camera_roll_for_portal_transit` returns zero
for such a pair. So the view keeps the camera's centre on the body across the
seam but presents the far side unmirrored: what the window showed mirrored
swaps left and right on screen at the crossing, with no stated cut. No
continuous easing can restore an unmirrored view (the basis determinant would
have to pass through zero), so the
[presentation plan](engine/portal-parts-similarity-and-chirality.md#reflection-is-a-policy-boundary-not-an-angle)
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

## Q204 — Does a moving one-way platform in Ambition crush a body, or let it fall through?

**Context.** Ruling Q187 says that Mary-O keeps the escape (a body that a
one-way platform raises into a ceiling falls through the platform) and that
Ambition crushes. The Ambition data has `one_way_yields: true` in the `crush`
section of `platformer_defaults.ron`, so Ambition also lets the body fall
through. Solid platforms already crush. Not blocking: the current behaviour
stands until this is ruled. The rules are in
[obstruction and crushing](../systems/collision-geometry-and-secondary-physics.md#obstruction-and-crushing).

**Jon, 2026-12-23:** "I am uncertain what I want to do with moving platforms
and crushing". Keep the current behaviour. Do not treat the Ambition half of
Q187 as settled, and do not ask again unless new work depends on the answer.

* **(a) Crush, as Q187 says.** Set `one_way_yields: false` for Ambition and
  check each lift that has a one-way top.
* **(b) Let the body fall through.** Keep the data, and correct the Q187 row.
