# Feet that fit the ground

**State:** the clock, the measured strides, the cadence limits, the stroll and the slopes
are built. The story rigs have runs that cover the ground.

Jon, 2026-12-29:

> Gordon cricket and Sir Cumference have walk animations that are far too fast for how they are going. This is a problem for many characters. Why don't we have reliable walking animations that actually depend on how fast the characters are moving? Is that hard to do?

## How it works

- `BodyPoseClock` advances the row by the distance that the body moves. `gait_cycle_px` is
  the distance of one cycle in sheet pixels. The same clock selects the hurt shapes.
- The sprite publisher measures the stride from the planted feet (`_planted_travel` in
  `authoring/part_flipbook.py`). A value that the caller states wins. A body with no feet
  gets no value. A walk with no value uses 0.8 of the height.
- `GaitTuning` limits the cadence: 1.2, 1.7 and 2.1 cycles a second for a walk, a run and a
  sprint, before the change for height. The clock stops at rest.
- A resident on a daily round uses `stroll` in `npc_lives.ron` when the time allows it.
  Company, guides and people who are sent keep `hall_walk`. Do not change `hall_walk`:
  jumps, routes and the mine party use its speed.
- On a slope, the support normal turns both legs at the pelvis, and the boots keep their
  size. This is for rigs with a near and a far thigh and boot. The pose does not move the
  collision box.
- A dog that trots keeps the part of the stride with no paw on the ground.

## Runs that cover the ground

At the cadence limit, a body 80 px high at 210 px/s needs a run of 124 px in a cycle, 1.55
of its height. Below that the feet slide.

- A figure of the shared cast kit (`_cast/target.py`) sets `ground_steps=True`. Then
  `_cast/stride.py` gives the footfalls and the published travel from one table.
- A person of `_person_rig` uses `bound` for a run that leaves the ground, and states its
  travel in `Person.travel`.
- A goblin or a generated townsperson has its table in its own rig.
- Where a run is below 1.4 of the height, make the time in the air longer, and not only the
  legs wider. A short body can have a `sprint` row in place of that.
- Earl and the cast with a walk and no run stay as they are. They do not hurry. If one of
  them gets a road, give it a run.
