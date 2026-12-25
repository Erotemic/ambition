# Goblin movement attack candidates

The raid swordsman uses the running cut and the planted sword cut.
The spearman and brute each have a standing and a running attack.
The airborne and retreating NPC rows are animation candidates.
The Pipe Lookout plays `dirt_kick` for its planted boot strike and
`shiv_lunge` for its advancing thrust. Its boot and blade each have
one contact region. [Pipe Lookout takes](goblin-combat-progression.md#pipe-lookout).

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
The fighter's `air_forward` shows the cut on frames 2 and 3 of 8. A blade
region opens on the high cut, then follows the blade down. Both regions
belong to the same strike. The home and Smash clocks sample the same two
poses. The left-facing home take hit Scout once.

The jab draws the point forward on its first active frame. The rolling
dash opens its first strike at the forehead, then samples the next head
pose in the same strike. Both moves use the body's artwork for contact.
Across all three skins, the jab hit for 2 at 30 px and missed at 44 px.
The running dash hit for 6 at 44 px and missed at 188 px. A Medium
left-facing take shows the head leading the dash while the body travels
left through both active poses.

The forward tilt cuts high, then low. The rising tilt reaches above and
in front of the Goblin. The low tilt kicks with the sword held back.
Each attack uses the active pose for its contact region. Across all three
skins, the forward tilt hit for 4 at `(38, 0)`. The rising tilt hit for
4 at `(18, -32)`, and the kick hit for 3 at `(31, 0)`. All three missed
at `(86, 0)`. Medium takes show the two contact poses for each attack.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/moveset_takes \
  --characters goblin --skin goblin_raider --target player_robot_v3 \
  --verbs attack_forward,attack_up,attack_down \
  --target-offsets '38,0;18,-32;31,0;86,0' --out /tmp/goblin-tilts.json
```

The spearman and brute now have two stance bindings. The spear thrust and
shoulder check take the running press. The haft jab and maul take the
standing press. The haft cap is active from 0.22 to 0.32 seconds. The
shoulder is active from 0.26 to 0.40 seconds, with forward motion over the
same interval. The cap and shoulder plate supply their contact landmarks.

The Bruiser uses the running press for its low club sweep. One forward
step carries the stone through two contact regions as it drops. The
standing press uses a short forearm region.
[Live review](goblin-combat-progression.md#goblin-bruiser).
See the [Hard-mode takes](goblin-combat-progression.md#live-review).

The Cave Dagger uses the existing `shiv_lunge` pose when it runs. The
body steps during the thrust and stops before recovery. The planted
cut hits after the blade comes forward.
[Cave Dagger takes](goblin-combat-progression.md#cave-dagger).

The Frost Sword uses `retreating_slash` for its planted attack and
`running_cut` when it runs. The first cut starts a backward step after
contact opens. The second carries the body forward until the cut ends.
[Frost Sword takes](goblin-combat-progression.md#frost-sword).

The Desert Skirmisher pushes with the bow on frames 6 and 7. Its
backward step starts in recovery after the contact volume closes.
[Desert Skirmisher takes](goblin-combat-progression.md#desert-skirmisher).

The Shaman stops when it starts to draw the ward. The ward pulses
in the marked circle. The staff knock makes contact on frames 6
and 7 of the close swing.
[Goblin Shaman takes](goblin-combat-progression.md#goblin-shaman).

The fighter's flail, leap, and dive use their own rows across all three
skins. The flail is active on frames 4–7. The leap is active on frames
4–9, and the dive on frames 4–8. The flail advances its region with
each active frame. The leap uses the blade's upward reach. The dives
share a tight region at the leading boot.

## Ground smashes

The forward chop lands above the floor on frames 4 and 5. The rising
smash carries the blade overhead on frames 3 through 5. The low smash
cuts in front on frames 3 and 4, then behind on frames 5 and 6. It does
not add a damage region across the turn. The regions use one hit record
per move. A Medium take shows the low smash changing sides when faced left.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/moveset_takes \
  --characters goblin --skin goblin_raider --target player_robot_v3 \
  --verbs smash_forward,smash_up,smash_down \
  --target-offsets '42,0;2,-26;36,0;-36,0;100,0' --out /tmp/goblin-smashes.json
AMBITION_QUALITY_PROFILE=medium target/debug/moveset_render \
  --character goblin --skin goblin_raider --target player_robot_v3 \
  --verb smash_down --face-left --target-offset 36,0 --overlay strikes \
  --frames 58 --stride 2 --view-width 205 --out /tmp/goblin-smash-left
```

## Aerial attacks

The neutral spin moves its strike with the blade. The back attack uses
the two heels. The rising cut passes over the Goblin, and the stomp
strikes below it with both boots. The blade and boot regions follow the
active frames. Each move applies damage once per target.

With all three Smash skins, the spin hit at `(35, -56)` for 4. The
back kick hit at `(-42, -28)` for 9. The upward cut hit at `(9, -80)`
for 5. The stomp hit at `(8, -50)` for 8. The spin missed at
`(75, -55)`, the kick missed in front, and the stomp missed at
`(62, -53)`. A left-facing take hit Scout behind the Goblin at
`(-29, -39)`. The home-clock takes used both contact poses for the
back kick and stomp and dealt 9 and 8 damage.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/moveset_takes \
  --characters goblin --skin goblin_raider --target player_robot_v3 \
  --verbs attack_air,attack_air_back,attack_air_up,attack_air_down \
  --target-offsets '35,-56;-42,-28;9,-80;8,-50' --out /tmp/goblin-aerials.json
```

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
exercised for the raider, spear and brute candidate rows. The candidate
rows can publish one convex sweep. The selected fighter's wide aerial
and smash attacks use multiple active windows. The flail publishes one
shape per active frame. The runtime reads each shape at the start of its
window. [Fighter review](goblin-combat-progression.md#fighter-review).
The raider, spearman, and brute bundles passed the quality checks. The
workshop raid test passed. A combat test records a hit from the moor
spearman while Scout gives no input.
