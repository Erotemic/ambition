# Goblin movement attack candidates

The raid swordsman uses the running cut and the planted sword cut.
The other new rows are animation candidates.

These use the shared goblin part rig and locomotion vocabulary. The existing
selected Smash dash attack (rolling headbutt), forward air (overhead chop), and
aerial landing lag retain their identities and timings. Forward air and landing
lag use the improved pose family. `air_land` is non-damaging.

## Authored contact clocks

The ranges below are half-open frame intervals. The times are suggested clip
clocks, not existing gameplay windows. `MOVEMENT_ATTACKS` in `_goblin_motion.py`
is the source of these authored values. `attack_hitboxes` uses these intervals,
not trail or spark intensity.

| Clip | Frames x ms | Active frames | Start / active end (ms) | Intended users |
|---|---|---|---|---|
| `running_cut` | 12 x 40 | [4,6) | 160 / 240 | swordsman |
| `retreating_slash` | 12 x 45 | [3,5) | 135 / 225 | swordsman |
| `aerial_thrust` | 12 x 40 | [4,7) | 160 / 280 | swordsman, spearman |
| `jumping_overhead` | 12 x 50 | [6,8) | 300 / 400 | swordsman, brute |
| `landing_strike` | 12 x 45 | [2,4) | 90 / 180 | swordsman, brute |

The new rows publish on the three Smash skins, the intro raider, and the
relevant subset on the spear and hammer jobs. The raid swordsman's
`attack_dash` plays `running_cut` with contact from 0.16 to 0.24 seconds.
The move carries the swordsman forward during the first 0.24 seconds and
then stops. The sword occupies the lower lane in the contact frames.
Scout can step out and return during recovery.
The selected fighter `air_forward` retains the authored contact
frame 3 of 8; do not assume the runtime RON move windows are already in sync.

## Integration notes

- Keep root translation and jumping owned by simulation. `running_cut` needs
  forward movement and finishes in the same run-cycle entry pose.
  `retreating_slash` needs backward movement without reversing the attack lane.
- Use the ordinary jump squat and launch before an autonomous jumping attack.
  `jumping_overhead` and `aerial_thrust` are airborne poses, not a second jump.
- Gate `landing_strike` on actual floor contact and an explicit selected move.
  Do not turn every ordinary landing into an attack. Falling onto a ledge,
  interrupting in the air, and missing the landing need separate tests.
- Align active windows and generated weapon volumes with the runtime move
  clock, check collision coverage, and test playability on the challenging
  baseline before adjusting difficulty. Preserve existing Smash options until
  playtesting establishes which attacks are worth selecting.
- Brute keeps both hands on the hammer in the airborne and landing attacks.
  Spear thrust uses the spear point rather than the entire shaft.
- Left-facing anatomical identity migration remains deferred per the existing
  directional anatomy roadmap. Do not confuse the new attack poses with a fix
  for runtime mirrored chirality.

## Verification

25 focused movement, attack, and previous tier tests pass (including the nine
new tests). New candidate frames plus revised forward-air and landing-lag
frames were reviewed across all six jobs. Part recording and packing were
exercised for the raider, spear and brute candidate rows. The generated volumes
are still aggregate convex sweeps, not continuously updated runtime volumes.
The raider, spearman, and brute bundles passed the quality checks. The
workshop raid test passed. A combat test records a hit from the moor
spearman while Scout gives no input.
