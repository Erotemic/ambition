# Feet that fit the ground

**Status.** The six subjects passed the ground contact check. The [guide checks](leading-the-player.md) also cover the sprints of Bob, Geppetto and Fia. Check the other story rigs.
**Queue:** [cast and combat](../queues/cast-and-combat.md), item 16.

Jon, 2026-12-29:

> Gordon cricket and Sir Cumference have walk animations that are far too fast for how they are going. This is a problem for many characters. Why don't we have reliable walking animations that actually depend on how fast the characters are moving? Is that hard to do?

## The clock

`BodyPoseClock` advances the row by the distance the body moves.
`gait_cycle_px` gives the distance for one cycle in sheet pixels.
The same clock selects the hurt shapes.

## Step 1. Measure the stride of each sheet when it is published

In the sprite renderer, `publish_rig_flipbook` (`authoring/part_flipbook.py`) knows where each part is in each frame. When the caller gives no travel for `walk`, `run`, `sprint`, `item_walk`, `item_run` or `item_sprint`:

- Take the tracks with a word `foot`, `feet`, `boot`, `shoe`, `paw`, `hoof` or `toe` in the name. Give their pivots in each frame to `_planted_travel` (`authoring/motion_review.py`), which finds the frames where a foot is on the ground and
  how far it goes back. Multiply by the render scale, as `gait_cycle_travel` does.
- Take the mean of the feet that give an answer. If the answers differ by more than 25%, or are below 0.15 of the body's height, publish no travel and print the name of the row.
- A value from the caller wins.
- Do not measure a body that slides, hovers, rolls or crawls with no feet. It has no such track, so it gets no value.

Then publish all character sheets. The published `gait_cycle_px` of a sheet that stated one must not change.

Test: a figure with a known stride and no stated travel publishes that stride within 5%. A body with no feet publishes none.

## Step 2. Cadence limits

The legs moved too fast. `9c11c204b3` puts the limits in `GaitTuning`.
The walk, run and sprint limits are 1.2, 1.7 and 2.1 cycles per second
before adjustment for height. A missing walk stride uses 0.8 of the height.
The clock stops at rest. See `hurtbox_resolution::tests` and
`the_partys_legs_go_with_the_ground_when_it_keeps_up`.

## Step 3. A run that covers the ground

With the limit at 1.7 cycles, a body 80 px high at 210 px/s needs a run that covers 124 px in one cycle, 1.55 of its height. Below that the feet slide.

- For each character in the story, print walk, run and sprint travel as a part of the body's height, with its top speed. One time, in the scratch directory. It is not a check that stays.
- Where the run is below 1.4 of the height, make the stride longer in the rig: a flight phase (both feet off the ground) of 0.2 of the cycle, and not only wider legs. Start with the five of the mine party, Garrett, Alice, Bob, Fia and Oiler.
- Bob, Fia and both Oiler rigs now reach 1.49 to 1.59 body heights per run cycle (`79bc5749d9`). Jem and Dill reach 1.50 and 1.45 (renderer `ded05572`). Each planted boot reached its target in the run frames of both robots. See `PlayerMotion.pose` and `_cast/stride.py`.
- Light goblins ran with a short step. `9d3442be81` gives the run 100 frame units and keeps the walk at 50. See `test_goblin_locomotion.py`.
- A character with a walk and no run needs a run row if it ever goes over 1.15 times its walk limit. The townsfolk of the generator have one.

## Step 4. Walk at a walk

A resident on a daily round is in no hurry. A preset `stroll` (`run_speed: 90.0, move_style: Walk`) in `character_catalog.ron` for residents on their rounds. Company, guides and people sent somewhere keep `hall_walk`, and are drawn at a run.

- Do not change `hall_walk`: jumps, routes and the mine party use its speed.
- Use it for the walk of a life step only (`crates/ambition_npc_lives`), as a speed limit on level ground. A jump on the route takes the full speed.
- The [review of the resident days](resident-days-review.md) lists walks that take too long for their hours. Give a step with less than 1.3 times the time it needs the full speed, so that no visit is lost.

## The robot dogs

The walk had no travel. `87ce6fde08` sets the pace for Fetch. The trot
lost its flight phase when the renderer put the lowest paw on the floor
in each frame. `7548bf358d` keeps the flight phase. See
`test_robot_dog_gait.py`. Keep the pace of the other dogs.

## Ground contact

The test used Medium in 2.5D perspective. The film has a mark each 40 px.
At 36, 73 and 135 px/s, the largest distance that a foot moved on the
ground was less than 6 px for each subject. The subjects were Caper
(formerly Gordon), Cricket, Sir Cumference, a hen, Bolt and a goblin.
See `9c11c204b3`, `659fb0117c`, `9d3442be81` and `7548bf358d`.

## Slopes (T692)

On a ramp the uphill corner of a rectangular body held its boots above
the floor. `75cee8daa0` uses the support normal to turn both legs at the
pelvis for idle, walk and run. This applies to rigs with a near and a far
thigh and boot or upper leg and foot. Keep each boot at its authored size.
Keep the flight part of the stride. The pose does not move the collision box.

The pose check used each frame of Scout, Alice, Bob and Fia on grades
of 20% and 40% in both directions. The Medium perspective comparison at
Frontier Siding showed Scout at rest, on the ramp and on the landing.
