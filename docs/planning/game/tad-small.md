# Dr. Tad Small, his laboratory and Tad Large

The story is in the story repository: `characters/tad-small.md`, and
`arcs/roo-and-zorlack.md` ("The super-secret ninja mission").

## What is built (2026-12-29)

- **Dr. Tad Small** (`npc_pirate_tad_small`), 99 cm. He holds a remote control
  with an antenna and one button (`robot_remote`, a held item).
- **Three rooms** past the Bamboo Pass, in `pirates_and_ninjas.ldtk`
  (generator `tad_lab`): `tad_crag`, `tad_laboratory`, `tad_hangar`. They are a
  loop: the front door, the laboratory, the hangar, the scrap chute. The high
  road and the low road both go from the laboratory to the hangar.
- **Tad Large** (`npc_tad_large`), 7.6 m without the horns. It stands in its
  cradle on the row `dormant` (`rest_row`).

### One Button

In the laboratory, Roo and Zorlack find each other at work on the same
machine. Scout can pull the fuse with Roo on the floor, put the pin back
with Zorlack on the upper walk, do both, or go straight to the hangar.
The first visit to the hangar after the meeting starts the demonstration.

Tad starts the robot and tries the stomp and the fire in order. The pin
stops the stomp. The fuse cuts the fire. The next press turns the robot
off. The demonstration causes no damage.
The doctor remembers the faults when Scout talks to him on the gantry.

The map change is `ec5b3cb`. The quest and scenes are in `3671218bbd`.
The app test `tad_small::each_route_disables_its_own_move` checks the two
exits and the moves of the robot. The quest stays open after the demonstration.

### The fight

Talk to Tad on the east gantry and select “Go on. Press it again.”
The lift on the right goes to the gantry. Tad Large punches, stamps and
fires in order. A disabled move leaves time to attack. At 60% health,
the robot takes flight inside the hangar. It dives and comes within
reach again. At low health it moves faster.

Tad docks the remote on the console for automatic flight. Hit the remote
or defeat the robot directly. Both routes use the boss defeat record.
Tad survives. His last scene completes the quest.

The map change is `7fa5872`. The attack rule is in `061a1d9f5f` and
the fight is in `b62b4a6d3f`. The app test
`tad_small::the_docked_remote_brings_down_the_flying_robot` checks the
attack cycle with the pin in place, takeoff, the remote and quest completion.
Scout has extra health for this check.

## Tad Large is the robot mode of the Mockingbird

Jon, 2026-12-28: "We should probably think of it as if the Mockingbird is a
transformed version of the robot, like it's the beast mode, and we're trying to
make the robot mode of it." If permission for the Mockingbird comes, the robot
can transform into it. So each piece of the bird has a place in the robot:

| In the Mockingbird | In Tad Large |
|---|---|
| Engine-heart and ribs | The chest |
| Hull | The back and the yoke, with the high collar |
| Steel neck | The waist |
| Hood of the skull | The near pauldron, closed: no eye and no fangs |
| Back spines | The horns of hair |
| Lower jaw | The goatee, on a hinge |
| Swept wings | The tails of the coat |
| Thruster | Split along its length: two legs, one bell for each foot |
| Rotors | Folded away, not shown (Jon: no propellers) |
| Claws | The far hand; the near one is a fist round it |

Without permission the robot is complete by itself. It shows no face and no
fangs of the bird.

Tad does not ride the robot. A chair on its shoulder was tried and did not work
(Jon). He stands apart and presses the button.

## Rows of the robot

`dormant`, `boot`, `rest`, `walk`, `punch`, `stomp`, `grab`, `heart` (fire from
the chest), `takeoff`, `fly`, `dash`, `hit`, `stunned`, `death`.

## Next

Add the crews and the Shadow Clan mission to the break-in. Keep the
letters on hold. The meeting does not grant Scout a rank in the clan.
The roof hatch is available for a later outdoor chase.
