---
status: current
related_docs:
  - docs/systems/parallax-backgrounds.md
  - docs/systems/room-looks.md
  - docs/tools/generated-visual-tools.md
---

# Art and ambiance

**State:** live direction. Jon, 2026-10-10: "Let's build a game with ambiance."

## Rules

- **Art is authored, and it lives in the authoring submodule**
  (`tools/ambition_sprite2d_renderer`). A shader composes art; it does not
  draw it.
- **A level must look good with shaders off.** The base look of a room is
  published textures. A shader adds motion, light and fog on top of it.
- **Nothing lowers quality for cost.**
- **Presentation never decides simulation.**
- Do not bake ground shadows into sprites. No game turns on `ground_shadows`.
- Keep a prop in the rig only if it is part of the character. A coconut is a held item,
  not a part of the swallow.
- A bird whose sexes look different has a drawing of each.
- Mary-O rooms use the `starlight`, `starless` and `void` biomes. A room has one biome.
- Each shot has a look of its own. The head of the shot is at the middle of its frame.

## What a biome is made of

| Part | Where it is authored | How the game draws it |
| --- | --- | --- |
| Four parallax layers | `backgrounds/scenes.py` in the submodule | `ambition_render` parallax panels |
| Foreground layer | `backgrounds/foregrounds.py` | the last parallax panel, in front of the play |
| Terrain skin (fill, cap, underside, side, one-way) | `terrain/skins.py` | `rendering/terrain_skin.rs` |
| Motes | `terrain/motes.py` | `rendering/ambient_motes.rs` |
| Ground shadow | `terrain/motes.py` | `rendering/ground_shadows.rs` |
| Door, ladder, water | `terrain/doors.py`, `terrain/fixtures.py` | `rendering/terrain_skin.rs` |

## What good depth looks like

Jon saw these things in Silksong (2026-12-15). They are estimates by eye. Adapt them to
Ambition's own art.

- **Walls do not show a naked straight edge.** A decorative layer often overlaps the
  edge of a wall. Keep a straight line where it shows construction. Keep climbable,
  dangerous and solid edges easy to read.
- **The furthest layers are soft.** They should be much more blurred than ours are now,
  and still visible. The actor, the ground and the hazards stay crisp. Blur is not the
  same as tint or haze.
- **Brightness is highest near the play.** It does not simply fall with distance.

| Band, from the camera | Layers | Look |
| --- | --- | --- |
| Foreground | 2 to 4 | Dark, and darkest nearest to the camera |
| Near the play | 2 to 3 | Bright and crisp |
| Near background | 2 to 3 | Crisp enough, and subdued |
| Far background | 2 to 3 | Strong softness, with silhouettes that show |

  The counts are for a dense room. A quiet room can have fewer.

- **The flip of a double jump is at its top.** It starts the fall. It is not at the
  press, and a single jump does not have it.
- **Things to break come often along a route, but not close together.** The break has a
  sound of its own.
- **A struck wall sounds like its material,** also when it cannot break.

## Looks that Jon settled

**Honey, Roadie and Bezoar** are Jon's three dogs. They roam in the test areas, not in
the central hub.

- **Honey** (35 lb) is "the smallest and shortest". The tip of her right ear has "a very
  minor flap", so she has a drawing of each side.
- **Roadie** (50 lb) is "bigger, but still only a medium sized dog".
- **Bezoar**, "Bea" (40 lb), is "taller but lanky". Her coat is "just slightly tanner"
  than Honey's. "Her ears only have the dark tips", and her muzzle blends in. She is
  "shorter than roadie but taller than honey".
- "The eyebrows for honey and beazor are important": pale on Honey, dark on Bezoar.
- The tongue lies on the lower jaw.

**The General** has "a normal officer hat" and many badges and medals. His nose is in
front of his far eye.

**The burning flying shark** is pale grey over white, not dark as an orca. Its fire is
one body of flame, not one small flame many times ("It looks tiled").

**The bubble shield** is authored art. A shader adds the honeycomb and the ring of a
blow.

**The giant gnu** has the chest of a centaur and the horns of a gnu. Its face has no
brows and no teeth. Moss shows where a body can stand.

## Open

- **Softness for the far layers.** The scenery cards have no softness control. Add one
  for a room and for a layer, with zero as the default. Try it in a room with two far
  layers.
- **Sounds for struck surfaces.** Terrain states no material for sound. Add one, with a
  plain sound as the fallback.
- **Dressed wall edges.** `side_trim` covers a wall edge where a skin has it. Give it to
  the skins that have none.
