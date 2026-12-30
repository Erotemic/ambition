# Room to hit the practice bag

**Status**  The bag stands on a clear floor. The player can move during the lesson and hit the bag while Garrett speaks (`581635a374`, `0406264881`). The lesson and bag tests pass. Check each attack from both sides.
**Queue:** [story spine](../queues/story-spine.md), item 19. Do it with [the workshop charger](workshop-charger.md) and [the dye press](bow-tie-and-dye-press.md): the three change one room.

Jon, 2026-12-29: "The layout of the workshop and tutorial needs to change so hitting the sandbag isn't so annoying."

## The cause

The bag stands in a pit (97%, from `workshop()` in `generators/intro/make_specs.py`; all x in px, the floor is y 1120):

| Thing | x | Height |
|---|---|---|
| Loft crate (solid) | 396 to 460 | 48 |
| **Practice bag** | 463 to 497 | 56 |
| Free floor | 497 to 540 | 43 px wide |
| Test plinth (solid) | 540 to 620 | 48 |
| Jar | 636 to 671 | 44 |
| Garrett's place, the cart | 700, 720 to 896 | |

The lesson says: land on the plinth, then hit the bag. From the plinth or the crate only 8 px of the bag are over Scout's feet, so a level attack goes over it. In the pit there is almost no room to stand, and none behind the bag.

A second fault (90%): a smash bursts the bag (`practice_sandbag.ron`). `lesson()` in `intro_training.rhai` returns when no bag is there, and the bag comes back only with `OnRoomReenter`. So the lesson then stops until Scout leaves the room.

## The new floor

The crate becomes the landing target. The plinth goes away.

| Thing | New x | Notes |
|---|---|---|
| `loft_crate` | 380 to 460 (80 wide) | The step to the loft, and the target. The mark `intro_training_landing` goes on its top, at 420 |
| Free floor | 460 to 720 | **260 px, flat** |
| Practice bag | 563 to 597 | about 100 px free on each side |
| Garrett's place (`intro_practice_station`) | 748, on the bed of the cart | He looks down at the lesson and is out of the swing |
| Jar | on the loft, at 210 | Away from the bag |
| The dye press | 318 to 372 | It needs 8 px between it and the wider crate. Make it 54 wide, or put it on the loft |

- `check_reach`: remove the plinth. Floor to crate is 48, as before, and crate to loft is 64.
- In the lesson, `can_speak` needs Garrett near his mark and Scout within `SPEAKING_DISTANCE`. Check that the crate (420) to the cart (748), 328 px, is inside it. If not, let him speak from the mark at any distance in the barn.
- `global::LANDING_RADIUS` must fit the 80 px top.
- The raid walks from the door to the cart. The free floor also gives that fight more room. Its marks do not move.

## The lesson

1. **The bag always comes back.** During the lesson a burst bag counts as a hit, and a new one drops from the beam after 1.5 s. Use the respawn rule that a room already has for a timed return; do not add one for this bag.
2. **Every attack counts,** from each side, in the air and on the ground. It already does, when it reaches.
3. **The bag does not walk.** It swings and returns to its place, so the third hit is as easy as the first. If knockback moves it now, give its body the anchor that keeps a body at its spawn.
4. **No press is lost.** `intro_training_combat` holds Scout. Let the player hit the bag during its line: a hit there also counts.

## Tests

- In the built room: the floor from 460 to 720 is flat and empty of solids, and the bag is at least 90 px from each solid.
- Scout, from the crate, walks right and uses the plain attack: it hits within 2 s. The same from the right side.
- A smash bursts the bag in the lesson, and the lesson ends.
- The tests of the lesson that name the plinth's place take the mark's place.

**Done when** a new player can walk up to the bag from either side and hit it with each attack.
