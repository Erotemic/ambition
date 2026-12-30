# Feet that fit the ground

**Status:** Plan. The rule is in the engine. Many sheets do not state their stride, and the limits are too high. From reading the source on 2026-12-29. Nothing was built or run.
**Queue:** [cast and combat](../queues/cast-and-combat.md), item 16.

Jon, 2026-12-29:

> Gordon cricket and Sir Cumference have walk animations that are far too fast for how they are going. This is a problem for many characters. Why don't we have reliable walking animations that actually depend on how fast the characters are moving? Is that hard to do?

## The answer

It is not hard, and the engine does it. `BodyPoseClock` (`ambition_combat/src/hurtbox_resolution.rs`) moves the walk row by the distance that the body went. It needs one number from the art: `gait_cycle_px`, the ground
that one cycle covers. Two things went wrong.

1. **The number was missing or wrong.** On 2026-12-29, after most of Jon's play, `8d5b0220a4` and `7fb0a835ce` landed: legs have a highest cadence, a walk becomes a run, Sir Cumference has new steps, and the step of a person
   with short legs is measured correctly. Look at Gordon, Cricket and Sir Cumference again on a build with these two and the published art. But a text search finds more than 200 art sources that have a walk row and state no
   travel. (Some get it from a shared kit.) For those the engine guesses 0.6 of the height and never plays slower than 0.4 of the row's own clock.
2. **The limits are higher than a person's legs.** (90%)

| | Now, cycles a second | A person | New limit |
|---|---|---|---|
| Walk | 1.7 (204 steps a minute) | about 1.0 | 1.2 |
| Run | 2.4 | about 1.5 | 1.7 |
| Sprint | 2.8 | about 2.0 | 2.1 |

These are for a body 80 px high. A shorter body goes faster by the square root: Gordon (47 px) may now walk at 2.2 cycles and run at 3.1, which is six steps a second.

The speed itself is also high. `hall_walk` is 210 px/s with the style `Walk`. For a body 80 px high and 1.7 m tall that is 4.5 m/s, a run. No walk row can look right at it.

## Step 1. Measure the stride of each sheet when it is published

In the sprite renderer, `publish_rig_flipbook` (`authoring/part_flipbook.py`) knows where each part is in each frame. When the caller gives no travel for `walk`, `run`, `sprint`, `item_walk`, `item_run` or `item_sprint`:

- Take the tracks with a word `foot`, `feet`, `boot`, `shoe`, `paw`, `hoof` or `toe` in the name. Give their pivots in each frame to `_planted_travel` (`authoring/motion_review.py`), which finds the frames where a foot is on the ground and
  how far it goes back. Multiply by the render scale, as `gait_cycle_travel` does.
- Take the mean of the feet that give an answer. If the answers differ by more than 25%, or are below 0.15 of the body's height, publish no travel and print the name of the row.
- A value from the caller wins.
- Do not measure a body that slides, hovers, rolls or crawls with no feet. It has no such track, so it gets no value.

Then publish all character sheets. The published `gait_cycle_px` of a sheet that stated one must not change.

Test: a figure with a known stride and no stated travel publishes that stride within 5%. A body with no feet publishes none.

## Step 2. Lower the limits, and change to a run sooner

- `WALK_CADENCE` 1.2, `RUN_CADENCE` 1.7, `SPRINT_CADENCE` 2.1 (tune). Limit the factor for height to 0.7 to 1.35.
- `HURRIES` stays 1.15. With the lower walk limit, an 80 px body with a good stride (0.85 of its height) runs from about 94 px/s.
- The guess for a sheet with no travel: use 0.8 of the height, let it go down to 0.15 of its own clock, and let it go up to the cadence limit. Now it cannot go faster than its own clock, so a fast body slides.
- These numbers go in the platformer defaults (`GaitTuning`, beside the locomotion values), so that a game can state its own. The defaults are the numbers above. Do not put them in `game_look`: the simulation reads them.
- Hurt shapes read the same clock. A strike must still meet the drawn leg: keep one clock, and do not add a second one for the picture.

Tests: extend `legs_go_with_the_ground_and_do_not_whirl`. An 80 px body at 60 px/s walks at less than 1.2 cycles, at 210 it runs at less than 1.7, and at 0 its legs stop. The test of the mine party's legs (`hobford_expedition`) uses the new limits.

## Step 3. A run that covers the ground

With the limit at 1.7 cycles, a body 80 px high at 210 px/s needs a run that covers 124 px in one cycle, 1.55 of its height. Below that the feet slide.

- For each character in the story, print walk, run and sprint travel as a part of the body's height, with its top speed. One time, in the scratch directory. It is not a check that stays.
- Where the run is below 1.4 of the height, make the stride longer in the rig: a flight phase (both feet off the ground) of 0.2 of the cycle, and not only wider legs. Start with the five of the mine party, Garrett, Alice, Bob, Fia and Oiler.
- Goblins: `GAITS` in `_goblin_moves.py` gives the walk 50 frame units and the run 68, almost the same step. Make the run 100 (support 0.36, half stride 18).
- A character with a walk and no run needs a run row if it ever goes over 1.15 times its walk limit. The townsfolk of the generator have one.

## Step 4. Walk at a walk

A resident on a daily round is in no hurry. A preset `stroll` (`run_speed: 90.0, move_style: Walk`) in `character_catalog.ron` for residents on their rounds. Company, guides and people sent somewhere keep `hall_walk`, and are drawn at a run.

- Do not change `hall_walk`: jumps, routes and the mine party use its speed.
- Use it for the walk of a life step only (`crates/ambition_npc_lives`), as a speed limit on level ground. A jump on the route takes the full speed.
- The [review of the resident days](resident-days-review.md) lists walks that take too long for their hours. Give a step with less than 1.3 times the time it needs the full speed, so that no visit is lost.

## The robot dogs

Item 13 of the [queue](../queues/cast-and-combat.md) has their pace and their turn. Jon asked again on 2026-12-29. Step 1 gives them a measured stride, so in item 13 only the longer steps, the slower Fetch and the turn stay.

## Done when

A film with a mark on the ground every 40 px shows Gordon, Cricket, Sir Cumference, a hen, Bolt and a goblin at three speeds. A foot on the ground moves less than 6 px.
