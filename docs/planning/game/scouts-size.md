# Scout's size beside the cast

**State:** DEFERRED (Jon, 2026-12-24): "I don't want to make a huge character
size change, but eventually we'll need to." Do not start it without Jon.

**Result:** beside other people Scout reads as a short little robot, and not as
the widest body in the room.

## Now (measured in captures, 2026-12-24, in world units)

| Who | Drawn width | Drawn height | Width for each unit of height |
|---|---|---|---|
| Scout (robot v3) | 36 with the ear, 31 the head alone | 48, and 52 with the antenna | 0.75 |
| Oiler | 22 | 71 | 0.31 |
| Fia | 18 | 70 | 0.26 |

Scout is two thirds of Fia's height and two times her width. The head makes
the width: the body under it is about 22 wide. The short height is correct. The
width is the problem.

## Ways

1. **A narrower head on the same body (recommended).** Draw the head at 24 to 26
   wide, with the ear closer to it. The height, the feet, the body box and each
   jump stay the same, so no level changes. It costs a new drawing of the head
   in each pose and skin, and a check of the hurtbox insets
   (`characters/player_robot_v3.ron`), which are fractions of the sheet's box.
2. **A smaller Scout.** The same drawing at 40 units is 30 wide. It changes the
   body box, so it changes reach, the hurtbox, crawl spaces, ledges, carried items and
   the seat of each vehicle. Each room's test must run again.
3. **Larger people.** Do not do this. The furniture and the doors were just
   fitted to them ([scale](../../authoring/level-design-guide.md#scale)), and
   it makes Scout no narrower.

Try way 1 on the idle pose only, and put it beside Fia and Oiler in the
workshop before any other pose is drawn.
