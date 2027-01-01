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

**The blocking set is empty.** When a question is ruled, its remaining work is a
queue row, not a gate here.

| Question | Blocks |
|---|---|

Each gate that a queue row names in its `**Blocked by:**` field has a row in this
table. Each table row links a `Q` that has a section on this page with at least two
options, written `* **(a) …`. Derive gates from the field, not from row prose.

## Open questions

None of these blocks work. Keep the current behaviour until Jon answers.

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

## Q205 — May the railway stage be split so that only the near stretches are live?

**Context.** `frontier_belt` is one room of 14 stretches, 57,344 px wide, and all of it is
live wherever the player stands. The smaller steps are built. A split would make a tick and
a frame cost what the near stretches cost. Trains, their timetable and people who travel
must still go through stretches that are not live. Not blocking. Owner:
[belt frame cost](engine/belt-frame-cost.md).

* **(a) Yes.** An agent designs how a stretch goes to sleep and wakes, then builds it.
* **(b) No.** The railway stays one live room, and the work goes to fewer systems and to
  loading art by distance.

## Q206 — Which cue marks an object that responds?

**Context.** Two props can look the same and only one responds. Today the copy that does
nothing is shaded, and the copy that responds keeps its full contrast. Jon accepted this for
now and has not chosen a second cue. Owner:
[things are not characters](engine/things-are-not-characters.md).

* **(a) Keep the shade only.**
* **(b) Add a second cue,** to be chosen from pictures of similar props side by side.

## Q207 — May three townspeople be published again with sleep rows?

**Context.** `capital_bookseller`, `capital_vendor` and `port_brine` have no published row
for sleep. A new build of each one changes the face slightly. Owner:
[resident lives](../systems/npc-lives.md).

* **(a) Yes.** Publish them; the small change is fine.
* **(b) No.** Keep the faces. These three do not sleep on screen.

## Q208 — Small questions

**Context.** Each one is a matter of taste, and each is small. Answer any of them alone. The
current behaviour is good until then.

| Question | Now |
|---|---|
| Keep "A Possible Morning" in the 11 outer rooms of Hobford and the mountain, or use the goblin music there too? | It plays |
| Should the public lever open both barriers of the Hobford outpost? If so, Bob's pass matters only for the lift. | It opens both |
| Base Fia shows a red field while she attacks. Is it acceptable? | It shows |
| Should the whole canyon river be deep, or only the fell? | Only the fell is deep |

* **(a) Keep what is there now.**
* **(b) Change the ones that Jon names.**
