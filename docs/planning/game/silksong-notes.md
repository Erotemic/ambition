# Scenery depth, wall edges and wall sounds: build rules

**State:** The game has wall ends, layer blur and sounds for five materials.
What Jon saw in Silksong, and the bands of depth, are in
[art and ambiance](art-and-ambiance.md#what-good-depth-looks-like). This page says how to
build it here.

## Dressed edges of walls

- Use the exposed spans that `terrain_skin.rs` finds, and publish through
  `RoomDressingPart`. Do not make a second terrain system.
- The picture can go a little past the wall. It adds no collision.
- Draw frontal pieces with no painted perspective: runs, ends, corners and joins, in a few
  lengths. Nature uses rock, roots and moss. Buildings use columns, masonry, beams and trim.
- Make a continuous edge first, then put larger irregular pieces over it. Do not repeat one
  ornament at equal steps. A piece stays in its place in the room when the camera moves.
- Keep `TerrainKeepOut`, explicit `EntityArt`, and the rebuild when terrain breaks.

The terrain skin draws the end of an exposed ledge. The sprite renderer
makes three root ends and three stone brackets. Check the trees in
`intro_woods` at (1090, 320) and the steps in `intro_barrow` at (620, 320).

## Blur of far layers

- Blur is a control of its own. Its default is zero. A room gives a default and a layer can
  change it.
- Set it as a radius on the screen, so that zoom does not change the look. Depth and
  position do not depend on it.
- Try mip levels or filtered textures first. Do not blur the full screen. Edges must not get
  halos, and atlas neighbours must not bleed. Look at cards that repeat and at portals.
- The code is in `crates/ambition_render/src/rendering/card_view/`.

The `backdrop_blur` of a room gives a radius in output pixels. The layer
names are `sky`, `far_backplate`, `near_background` and `foreground_atmosphere`.
A sharp card still takes one sample. A soft card combines nine samples by
opacity. In the Medium perspective view of `intro_woods`, the 1.2 pixel
radius kept more leaf detail than 3.5. The sky uses 1.6, the near trees
use 0.65 and the foreground stays sharp.

## Bands of depth

- Use the scenery cards and [room looks](../../systems/room-looks.md) that exist, with a
  preset for each band. Do not add a camera or a render pass for each layer.
- Keep foreground shapes at the edges and on selected frames. Routes, doors, enemies and
  hazards stay visible while Scout moves. Do not make each near layer black.

## Breakables and wall sounds

- Put single things or small groups along routes, at corners and in alcoves. A player does
  not have to break one to pass. Do not make all scenery into loot.
- Use `BreakableFeature` and its fracture profiles. Do not make a second life cycle.
- A wall that cannot break can still name its material. Do not read the material from the
  picture, its tint or a decoration over the wall.
- A strike gives one sound of the surface that it touched. The last break gives one break
  sound. Do not play the general sound as well.
- Give each common material a few short takes, and one general sound for the rest. Use the
  groups and voice limits that exist.

| Material | Strike | Break |
|---|---|---|
| Wood | Hollow knock | Crack, splinter |
| Stone | Hard clack | Crumble, rubble |
| Metal | Clang | Buckle, rattle |
| Ceramic | Brittle tap | Shatter |
| Plants | Soft thud | Snap, rustle |

In `frontier_capital_workshop`, strike the timber post at the left end and the
stone column at the right end. Both have the trigger `Never`. The jar and
crate near the column can break. Each material has three strike takes.
