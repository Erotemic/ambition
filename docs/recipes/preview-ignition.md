# Preview ignition on a body

Press **F3** and expand **Ignition** near the top right. Choose a visible body
or prop, enable **Preview fire**, then choose a look and set its intensity.
The panel shows the winning source, its requested intensity and the art the
renderer uses for the draw. Use **Frame / Time Control** to slow the animation
or advance it one frame at a time. Turn off the preview to remove its source.

On Low and Potato, generic fire can use a single rig part. Higher presets
can request four new composed frames at a time. Additional bodies can use
a part or a frame another effect already composed. To compare presets during
the preview, open **System → Video** and apply the new **Quality Profile**.

Take the Flame Lab door in the Sandbox hub basement. Compare the three crates
in still air. Select Scout and enable **Preview fire**. Run left and right
in the crosswind room. Pick up the portal gun to check the flame during a
portal transfer. The shark's **Flame on** and **Flame off** choices also work in the
Hall of Characters. Enable **Preview lightning aura** on an actor to compare
the two effects on the same body.

These commands use the game renderer at the Medium preset. Build the capture
tool once. Each subsequent command runs the live scene.

```bash
cargo build --locked -p ambition_app_tools --features game --bin capture_scene
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  breakable_wall_lab 745,175 crate.png 864x480 --at-tick 160 \
  --ignition breakable_wood_crate:fire:1.2
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  breakable_wall_lab player turn.png 864x480 --character horse \
  --ignition player:fire:1.2 --ignition player:cold_fire:1.2@108 \
  --player-holds right@60 --player-holds left@104 --player-holds none@132 \
  --at-tick 96 --frames 8 --stride 8
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  warden_yard player warden.png 864x480 --at-tick 150 \
  --project examples/projects/bridge_warden
```

## Add a look

Use the room's content pack. Add an entry with schema `ignition_looks` and
version `1` to its `pack.ron`. Put the looks and character bindings in the
file listed by that entry. The [Bridge Warden example](../../examples/projects/bridge_warden/content/ignition.ron)
has a palette and an always-active binding. To use orange fire on a character
already in your pack, add its catalog ID to `characters` with the binding
`()`. A binding without a look uses the pack default or `fire`. The other
built-in look is `cold_fire`. To bind a single-sprite prop, add its kind
from `data/prop_sheets/` to `props`, for example
`props: {"breakable_wood_crate": (look: Some("cold_fire"), intensity: 0.6)}`.
Each placement of that kind has its own flame. Use **Preview fire** to try
a new look before you add a binding. In a development session, save the pack
file to publish a valid change. The host prepares the current room with the new pack. An
invalid change reports the source and leaves the previous generation in use.

| Field | Default | Values |
| --- | --- | --- |
| `palette` | Orange | `edge`, `middle`, and `core` in linear RGB, each channel 0 to 1 |
| `direction` | `GravityUp` | `GravityUp`, `WorldUp`, `BodyUp`, or `Wake` (back along the flight of the body) |
| `reach` | 0.42 | 0.05 to 0.6 body heights at intensity 1 |
| `height` | None | 1 to 400 room units. It replaces `reach`, which changes with the size of the art |
| `tongue` | 0.74 | 0.2 to 2: the width of one tongue divided by its height |
| `crown` | 0 | 0 to 1: how much the fire falls from its middle to its ends |
| `form` | `Fire` | `Fire`, or `Candle` for one still flame on a wick. For a fire bed |
| `light` | 1 | 0 to 2 times the usual light that a fire bed gives to its room |
| `embers` | 1 | 0 to 2 times the usual embers |
| `lean` | 0 | −1.5 to 1.5 units sideways per unit of rise, before the effect of air speed |
| `flow_speed` | 1 | 0 to 4 times the usual animation speed |
| `rim_strength`, `body_glow` | 1 each | 0 to 2 times the usual strength |
| `rise_s`, `fade_s` | 0.625 each | 0 to 2 presentation seconds for an intensity change of 1 |

Use `prop_placements` to apply a binding to one prop placement ID. This
binding has priority over the binding for its prop kind. Set `air_velocity`
for all rooms in the pack or `room_air_velocity` for a named room. Give each
vector in room axes, in world units per second. A stationary body in still
air has zero wind.

A character binding can set `regions: AuthoredOnly` to keep its existing
flame art. Use intensity 0 if the binding only selects regions. A rig can
use `Mixed(generated_track: "head", authored_tracks: ["tail_fire"])` when
its art names those tracks and the fire regions are separate. The generated
fire uses the sampled frame and pivot of `head`. The animation still selects
and draws `tail_fire`.

Fire goes round the body and its clothes. It leaves alone what the body holds,
its wings and the effects in its art. The renderer reads this from the words
of each track's name (`TrackKind`, `blade_far`, `near_wing`, `hit_sparks`). If
a name does not tell, start it with the kind: `held:lantern`, `body:ring`,
`worn:`, `wing:` or `effect:`.

## Set a body on fire for a move

Do not draw a new sheet of flames. Give the character a binding with `during`,
and name the animation row of the move:

```ron
"npc_ninja_shadow_oni_leader": (look: Some("oni_fire"), intensity: 1.0, during: [(row: "smoke_fold", until: None)]),
```

`until` is the frame where the fire goes out. A look with `form: Aura(..)` is
drawn power in the look's own colours. `Surge` stands on the ground. `Soar` is
full fire for a body that flies. Give it `direction: Wake`: it streams back
along the flight, and rises when the body is slow. If no style is right, add one to
`power_aura.py` in the sprite renderer, so that every character can use it.

## Put a fire in a hearth

Draw the hearth with its logs but no flames. Then bind the prop kind to a
look with `regions: Beds`. Each bed is one fire, and a prop can have eight.

```ron
"pond_cottage_hearth": (look: Some("hearth"), regions: Beds([(at: (0.5, 0.923), width: 0.40)])),
```

`at` is the middle of the bed and `width` is its width. They are shares of the
drawn picture, from its top left corner. The publication trims empty borders,
so measure the trimmed picture. `size` changes the height of one fire against
the others. The game's looks for beds are `hearth`, `oven`, `cookfire`,
and `candle`. A bed is lit when the room opens.

Fire on a bed uses `depth: Own`: it covers its own art, and the things that the
room draws after that art cover the fire. Other fire uses `depth: Front`.
Set `depth` in a binding to change this. A character moves in its picture, so
it cannot have beds.

## Light, feed and put out a fire

A scene changes the fires of its room by prop name, from a level's
`while_live` line, a dialogue `<<command>>`, or a script's `story_command`.
All props that share the name burn together.

| Command | Result |
| --- | --- |
| `fire.light NAME SECONDS` | The fire catches from the middle of its bed and grows to its authored level |
| `fire.put_out NAME SECONDS` | The flames sink. The coals glow and smoke, then go dark |
| `fire.set NAME LEVEL SECONDS` | Turn it up or down: 0 is out, 1 is the authored fire, 2 roars |
| `fire.flare NAME LEVEL SECONDS` | The fire leaps to the level and settles again |
| `fire.look NAME LOOK` | Change its colours and shape. `authored` gives its own look again |

The condition `fire.is_lit NAME` is true while the fire burns or catches.
Set `unlit: true` in the prop's binding for a fire that waits for a scene to
light it. The state is on the live room (`RoomFires`), so a rewind restores
it. The room forgets it when it unloads.

A fire on a bed also lights its room: a glow that wavers with the flames, and
a light in dark rooms and at night. The light follows the level.

To film a command, give the capture tool the line and a tick:

```bash
target/debug/capture_scene magical_pond_cottage player fire.png 960x540 \
  --player-at 540,420 --command "fire.set pond_cottage_hearth 2 1.5@120" \
  --at-tick 110 --frames 8 --stride 8
```

## Change a body's fire from Rhai

Add `"ignition"` to the entry's `requests`. The `boss_conduct` and
`technique_execution` triggers can request fire on their own body.
For example, inside a declared `boss_conduct` entry, select cold fire below
10 health and release it when the boss dies.

```rhai
let boss = this.trigger;
let strength = if boss.alive && boss.health <= 10 { 1.35 } else { 0.0 };
this.requests.push(request("ignition", #{
    key: "rage", look: "cold_fire", intensity: strength,
}));
```

Intensity is 0 to 2. Refresh a positive request on each invocation. A zero
request releases its source. Two missed advancing input cuts release an
unrefreshed source. The strongest source wins. Identical strengths sort by
producer and key. A room pause stops the time used for this effect.
