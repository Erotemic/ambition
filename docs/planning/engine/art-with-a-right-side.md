# Art that must not be mirrored: the two bandits

**Status:** Plan. Read from the source on 2026-12-29. Nothing was built or run. The art needs a machine that publishes.
**Queue:** [cast and combat](../queues/cast-and-combat.md), item 25.

Jon, 2026-12-29: "One arm bandit/ multi arm bandit have the text / arm flip on left/right, so they need to be chiral."

## The cause

Their sheets have only one side (97%). When one goes left, the game flips the picture: JACKPOT and HIGH ROLLER read backwards, the reels too, and the one arm changes to the other side of the cabinet.

**The engine needs no change.** A sheet can have a second row for the left, `<row>~mirrored`, with `mirror_of` in its record. `CharacterAnimator::face` then draws that row and does not flip. Bob and Belle Bloom use it.
`build_sheet` takes `mirror_of`, and `facing_rows.py` makes the plan of rows. The two bandits call `build_sheet` with no second side.

## What the left side shows

The cabinet's face looks at us in both. Only the walk, the lean and the gaze turn.

| Part | One-armed | Multi-armed |
|---|---|---|
| Letters, reels, price | as on the right side, never reversed | the same |
| Lever arm | stays on **the same side of the cabinet** (the right of the picture). So on the left row it is behind him | the four arms: the near pair and the far pair change the lead, so that the fist in front strikes. Rings, scars and cuffs stay with their arm |
| Bolted panel of the empty side | stays on the left of the picture, now in front | none |
| Legs, boots, spurs | mirrored | mirrored |
| Hat | the tilt is mirrored. The nick in the brim stays on its side | the same |
| Eyes, gaze | mirrored | mirrored |
| Coins of `attack_side` | go left. They leave from the tray | the same |

The one arm behind him is right, and it is a good picture: in `windup` he reaches back over the cabinet and pulls the lever toward us.

## Steps

1. In both files give `render_frame` a `side` (1 or -1). Draw the legs, the gaze, the lean and the effects with `x * side`. Draw the cabinet's face, `text`, `draw_reels` and the arm roots with their own x. Do not draw the picture and flip it, and then letter it again: the rig's parts would not agree.
2. `ROWS` gets a `~mirrored` twin of each row, with `mirror_of`. The clock and the frame count are the same.
3. `pose_for` in the left `windup` and `attack_side` of the one-armed: the hand's targets go over the top of the cabinet and not across its face.
4. Keep the body box symmetrical about the feet, so that a turn does not move the body. `symmetric_horizontal_crop` is there for this.
5. Publish both, and look at a turn, a walk and an attack each way.

**The others.** These draw letters and have only one side: `carl_stargan`, `patent_clerk`, `paul_diracula` and the practice bag (from a search of the source; not all may show words in play). Look at each one going left. Give it a twin only when the words or a one-sided thing can be seen.

**Tests:** for each row of the two sheets the twin exists with the same frames and times. The pixels of the sign on the left row equal those on the right row, at rest.

**Done when** both bandits can be read both ways, and the lever never changes its side.
