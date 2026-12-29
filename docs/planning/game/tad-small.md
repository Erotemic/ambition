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
  cradle. Only the resident placement has the `dormant` pose. A rest
  row on the character also overrides the attacks of the live boss.

### Through the Roof

Meet Zorlack at the crag and select “Count me in.” Scout can climb the
moustache and goggles to enter the roof vent. Blue Scarf takes the front
door. Zorlack goes to the foot release. A visit without the mission
leaves the laboratory and hangar open for inspection.

Stay on the upper walk and jump to the switch on the short bridge above
the coils. If Scout gets too close to the watch on the floor, Blue Scarf
stops the bell. Defeat the watch. Use the bench, horns and shelves to
get back to the bridge.

Cut the circuit to find Roo at the lower console. Pin the foot release
with Zorlack to stop the stomp. Pull the fuse with Roo to stop the fire.
Either action opens both ways east. Scout can do both before entry.

### The fight

Tad starts the robot when the team enters the hangar. Both side exits
and the scrap chute stay shut during the fight. The boss defeat record
opens all three exits. Use the steps or the lift on the right to get to the gantry.

Roo and Zorlack fight on Scout's side. They use their own moves and can
dodge or jump in the air. Each can yield at one health. When the robot
falls, the allies stand down.

Tad Large punches, stamps and fires in order. A disabled move leaves
time to attack. At 60% health, the robot takes flight inside the hangar.
It dives and comes within reach again. At low health it moves faster.

The punch, stomp, fire and dive each use one clip through the windup and
strike. Keep the timing of the strike in step with the pose. The part
renderer uses the fraction of the current frame between two poses.

Tad docks the remote on the console for automatic flight. Hit the remote
or defeat the robot directly. Tad survives. His last scene completes
the quest.

Maps `8c37ee0` and `ae5bae4`, quest `4f57df29e6`. The `tad_small` app tests cover the roof
route, alarm, sabotage, launch, shutters, takeoff and remote. Scout has
extra health for the boss check.

The robot paused between poses. Roo and Zorlack stood still.
The renderer now keeps the frame fraction (`5dfbf45e7d`). The rig has
more poses for startup and chest fire (`8edc93b8`). Both allies use their
fighter profiles (`30eeb668d8`). The robot has more health to give Scout
time to reach the remote. The remote test checks that both allies act.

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

Keep the letters on hold. The meeting does not grant Scout a rank in the clan.
The roof hatch is available for a later outdoor chase.
