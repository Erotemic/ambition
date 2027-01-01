# Feet that fit the ground

**State:** the clock, the measured strides, the cadence limits, the stroll and the slopes
are built. The runs of some story rigs are open.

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

## Open: runs that cover the ground

At the cadence limit, a body 80 px high at 210 px/s needs a run of 124 px in a cycle, 1.55
of its height. Below that the feet slide.

- Done: Bob, Fia, both Oiler rigs, Jem, Dill, the goblins, the robot dogs and the generated
  townsfolk. Bob, Geppetto and Fia also have a sprint for a guide.
- Left: measure the other story rigs, such as Garrett, Alice and the rest of the mine party.
- Where a run is below 1.4 of the height, give the rig a longer stride: a part of 0.2 of
  the cycle with both feet off the ground, and not only wider legs. See
  `PlayerMotion.pose` and `_cast/stride.py`.
- A character with a walk and no run needs a run row if it goes faster than 1.15 times its
  walk limit.
