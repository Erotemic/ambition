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
The first visit to the hangar after the meeting ends this part of the quest.

Tad starts the robot and tries the stomp and the fire in order. The pin
stops the stomp. The fuse cuts the fire. The next press turns the robot
off. These moves show what the robot can do. They cause no damage.
The doctor remembers the faults when Scout talks to him on the gantry.

The map change is `ec5b3cb`. The quest and scenes are in `3671218bbd`.
The app test `tad_small::each_route_disables_its_own_move` checks the two
exits, the moves of the robot and the end of the quest.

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

1. The fight: the floor of the hangar is empty for it, and the hatch in the roof
   is the way to the part in the air. The button does everything "in order", so
   the robot can go through its moves in one fixed order that a player learns.
   The remote is a target: Tad stands on the gantry in reach.
2. Add the crews and the Shadow Clan mission to the break-in. Keep the
   letters on hold. The meeting does not grant Scout a rank in the clan.
