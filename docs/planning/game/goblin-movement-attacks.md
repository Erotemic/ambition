# Goblin movement attack candidates

Status: authored and reviewed animation candidates; gameplay integration open.

These use the shared goblin part rig and locomotion vocabulary. The existing
selected Smash dash attack (rolling headbutt), forward air (overhead chop), and
aerial landing lag retain their identities and timings. Forward air and landing
lag now use the improved pose family. `air_land` is non-damaging. No catalog,
Rust, AI, or moveset changes are made by this pass.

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
relevant subset on the spear and hammer jobs. They are not bound to new action
roles yet. The selected fighter `air_forward` retains the authored contact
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
Full asset publication, Rust compilation and gameplay integration are not
verified. The test environment uses an import-only `resvg_py` stub that
rejects SVG rendering; the reviewed procedural goblin art does not use SVG.
