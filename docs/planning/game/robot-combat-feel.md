# The robot's blade in Ambition: Hollow Knight feel

**State:** built. Jon, 2026-10-12: "The base moveset of the robot should feel like
hollow knight." This page owns the rules. The numbers are in
`movesets/player_robot.ron`.

## The ruling

- A normal attack does not change the robot's speed. It walks, jumps and
  dashes through a swing. Ambition has no dash attack.
- The jab and the forward attack are the same attack: a 1-2 of an up swing
  and a down swing when the presses are close. The reach of the two is the
  same; the difference is the picture. After a pause, a press is the up swing
  again.
- Held forward (a walk): the string is the two swings, again and again.
- At rest, with no direction: a third strike follows, with more power.
- The air has the same attacks: neutral air is the jab, forward air is the
  forward attack, up air is the up attack.
- The down attack on the ground stays (Hollow Knight has none).
- A jump backward does not turn the robot (as in Smash). The back air is its
  own move, and as Marth's it turns the robot about: the same stick is then
  forward, and the next attack is the forward air.
- The smash attacks do not change.

## The moves

| Move | When | Timing (s) | Health |
|---|---|---|---|
| `blade_rise` | attack, forward attack | live 0.05 to 0.12; next from 0.24 | 1 |
| `blade_fall` | the second of the string | the same | 1 |
| `blade_thrust` | the third, at rest only | live 0.065 to 0.17; 0.5 long | 2 |
| `blade_overhead` | up attack | live 0.055 to 0.125 | 1 |
| `blade_low` | down attack, ground only | the frames of `tilt_down` | 1 |
| `blade_behind` | back attack, air only | live 0.088 to 0.15; turns at 0.31 | 1 |
| `air_down` | down attack, air | not changed (the pogo; landing lag) | 1 |

- **The time to press again is 0.5 s.** The picture of a swing ends before that, and a
  press is still the next of the string (`WindowTag::Settled`).
- A held attack goes through the string by itself.
- One move table serves the two games. Each game says which move a button plays
  (`verbs` in `data/fighters/player_robot_v3.ron`).
- **Legs under a swing.** `WindowTag::UpperBody` draws the walk under the swing. An NPC
  has it too.
- **No kick back on a press** (`slash_recoil` is 0).
- **Landing lag.** Ambition charges 0.25 of the lag that a move states
  (`landing_lag_share`).
- The thrust reaches as far as the two swings. Each of the three has its own sound.

## The art of a slash

Jon's rules, in his words:

- "I want more of the upward or downward motion and follow through visible
  in the slashes." "The symmetric parts at the end are what I don't like."
- "parts of the slash should not be visible until the slash has 'traveled
  through' that area."
- "any alpha parts you add fade to complete transparency before the sheet
  ends, so there isn't any discontinuity by overlaying on something."
- A sheet of very good slashes is his reference for quality, and it is not
  to be copied.

- A move says the direction of its swing with `slash_rise` or `slash_fall`.
- No frame has alpha at a side of its cell.

**The pogo.** The downward air attack is Stance I's sweeping pogo, in Ambition and in
Smash. Its volume is a wide arc under the body. Its reach at the side is the design, not
a defect. A narrow downward thrust can suit another stance, never Stance I. At home it
bounces, and in Smash it spikes.

**Scout in Smash** is as near the main game as he can be (Jon, 2026-12-27). Neutral
special is the fireball, side is the dash behind the blade, and up is the blink. Down is
a first idea: a bubble shield as a counter that bursts.

## The fireball

Jon, 2026-10-24: "The fireball should feel like a mario fireball in terms of how it
bounces".

- It leaves the hand angled down and hops low, at one height, for 1.2 s or eight hops
  (`room_rules.ron` `fireball`). It hits a body that stands anywhere in its range.
- It fires on the release. A press in the cooldown waits and is not lost.
- A tap deals 1, as one swing does. A charged shot deals 4 or 16.
- The shot starts at the hand of the first frame of `shoot`. The art paints no shot.
- It shows its end: a hit, a deflection by a guard, or a fizzle.
