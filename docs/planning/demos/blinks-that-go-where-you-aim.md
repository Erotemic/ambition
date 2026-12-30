# Blinks that go where you aim

**Status:** all steps are built and tested (2026-12-30). Jon has not felt them yet. The Director is crossed out with a red pencil and drawn again (`director_pencil_fx`). The mark is the ring of Scout's blink and a pale picture of the fighter.

> At least for the two blinks, the Director's and Scout's, the controls are really wonky. We need to make those blinks much better in terms of the feel and controllability of where they go and sort of how far they go, and if they will snap to the ledge if you're a little bit off.

Both are `smash.teleport` (`abilities/traversal/teleport.rs`): the Director's *Revision* and Scout's `phase_shift`.

| | Director | Scout |
|---|---|---|
| Time to aim after the press | 0.18 s | 0.14 s |
| Distance, always the full one | 250 | 210 |
| How the way is checked | a ray from the middle of the body (`blink_target`) | the whole body is swept (`swept_blink_arrival`) |
| Ledge assist | 44 | 44 |
| Catches an edge beside the arrival | **no** | yes (`ledge_catch: Snap`) |

## Why they feel wrong

1. **The nearest misses get no help (90%).** `ledge_assisted_arrival` skips each ledge that is lower than the **middle** of the body. If the feet are a few pixels under the lip, the middle is above it, so the
   assist refuses. It helps only a body whose middle is under the lip. The comment says that it refuses a fighter "who cleared the platform": it must compare the **feet**, not the middle.
2. **The Director can stay where he is (90%).** His way is a thin ray. When the ray misses a corner and his body would touch it, the "safety net" puts him back at the start. The move is
   spent and he falls. This happens at the edge of a stage, where the move matters.
3. **Letting go of the stick can turn the aim (75%).** Each tick with the stick over the dead zone replaces the aim. On the way back to the middle the stick gives a last weak and wrong direction, and that one wins.
4. **You cannot see where you will go, or choose how far.** There is no mark, and a half-tilted stick gives the full distance.
5. **8 to 11 frames is little time** to go from up (the button needs up) to a diagonal.

## The design

- **Tap: the full distance, that way.** As now, and nothing new to learn.
- **Hold B: aim.** After the startup he hangs for up to 0.6 s. A mark shows the place, with his outline in it, and the stick moves the mark at 700 px/s inside a circle of the full distance. Release to go. This is how
  Scout's held blink works in Ambition (the `precision` blink), so use its mark and its feel. While he hangs he can be hit.
- **What the mark shows is what happens.** Draw it from `forecast_directional_teleport`, which uses the same rule as the move. Show the outline standing on the ledge when the assist will take it.
- **A tap is forgiving:** the aim is the strongest tilt of the last 6 ticks, not the last one. Within 8° of straight, level or a diagonal it is made exact.
- **The ledge helps on both sides.** If the arrival is within 44 px of a standing place on a lip, by the **feet**, he stands on it. If he comes beside an edge within 32 px, he catches it. If a tap would miss a lip and a turn of 12° or less
  would reach it, turn it. A held aim gets no turn: the player chose that point.
- He never comes back to the start when there is a free place on the way.
- After the arrival he can steer in the air at once. Now `motion_scale` is 0 for 0.3 s.

All numbers are first guesses: **tune**.

## Steps, one commit each

1. **The two faults.** Compare the feet in `ledge_assisted_arrival`. Use `swept_blink_arrival` for each aimed teleport and delete the ray road for them. Add `ledge_catch: Snap` with its window (0.18, 0.48) to *Revision*. First write the
   tests that fail now: feet 1, 10 and 20 px under a lip; a corner that the ray misses.
2. **The aim of a tap.** Keep a short history beside `aimed_stick` in `MovePlayback`. It is rollback state. Then the exact angles.
3. **The turn to a lip** (`aim_assist_degrees: 12.0` in `TeleportParams`, default 0).
4. **Hold to aim**, `hold_to_aim_s: 0.6`. The move waits as a charged move does (`move_charge`). The mark is drawn from the forecast.
5. **CPU:** it taps, and `teleport_tracks_the_lip_until_transit` stays true.
6. **The look.** The Director's has two stock sparks (`four_point_glint`, `starburst`). His theme is film: a cut. He is crossed out with a red pencil line, and drawn again at the new place in rough strokes for 0.1 s. Scout's digital look stays.

**Tests:** the four of step 1; a stick that springs back does not change the aim; the mark and the arrival are the same point on 200 random starts; sideways and turned gravity; a rewind in the hold.

**What only a person can say:** if 0.6 s is too long in a match, if the turn of 12° feels like help or like theft, and if the mark is easy to see. Jon or a playtest agent tries it in Training after step 4.
